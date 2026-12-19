//! Dragging things into PrintCraft on Linux under Wayland.
//!
//! winit has no drag and drop on Wayland at all. This opens a second
//! connection on winit's own Wayland display (the way egui's clipboard
//! does), listens on its own thread for drags over our window, and reads
//! what's offered: files (text/uri-list), the picture itself (image/png,
//! image/jpeg…), the page's HTML and the web address. Then it hands them to
//! drop.rs.
//!
//! Under X11 winit's own drop handling (files only) stays in charge.

use crate::drop::Dropped;
use smithay_client_toolkit::data_device_manager::data_device::{DataDevice, DataDeviceHandler};
use smithay_client_toolkit::data_device_manager::data_offer::{DataOfferHandler, DragOffer};
use smithay_client_toolkit::data_device_manager::data_source::DataSourceHandler;
use smithay_client_toolkit::data_device_manager::{DataDeviceManagerState, WritePipe};
use smithay_client_toolkit::reexports::client::globals::registry_queue_init;
use smithay_client_toolkit::reexports::client::protocol::wl_data_device::WlDataDevice;
use smithay_client_toolkit::reexports::client::protocol::wl_data_device_manager::DndAction;
use smithay_client_toolkit::reexports::client::protocol::wl_data_source::WlDataSource;
use smithay_client_toolkit::reexports::client::protocol::wl_seat::WlSeat;
use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;
use smithay_client_toolkit::reexports::client::{Connection, Proxy, QueueHandle};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::{
    delegate_data_device, delegate_registry, delegate_seat, registry_handlers,
};
use std::io::Read;
use std::path::PathBuf;
use wayland_backend::client::{Backend, ObjectId};

/// What we look for in a drag, best first.
const PICTURES: [&str; 5] = [
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/bmp",
    "image/x-bmp",
];
const TEXTS: [&str; 6] = [
    "text/uri-list",
    "text/x-moz-url",
    "text/html",
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
];

struct State {
    registry: RegistryState,
    seats: SeatState,
    manager: DataDeviceManagerState,
    devices: Vec<DataDevice>,
    /// Our window's surface; drags over other windows of ours are ignored.
    ours: ObjectId,
    /// Where the drag was last seen over our window (its own units).
    at: Option<(f32, f32)>,
}

impl State {
    fn offer(device: &WlDataDevice) -> Option<DragOffer> {
        device
            .data::<smithay_client_toolkit::data_device_manager::data_device::DataDeviceData>()?
            .drag_offer()
    }

    /// The first format we'd use, to tell the source we can take it.
    fn wanted(offer: &DragOffer) -> Option<String> {
        offer.with_mime_types(|types| {
            PICTURES
                .iter()
                .chain(TEXTS.iter())
                .find(|m| types.iter().any(|t| t == *m))
                .map(|m| m.to_string())
        })
    }

    fn accept(&self, device: &WlDataDevice) {
        let Some(offer) = Self::offer(device) else {
            return;
        };
        if offer.surface.id() != self.ours {
            return;
        }
        let want = Self::wanted(&offer);
        crate::drop::set_hover(want.is_some());
        offer.accept_mime_type(offer.serial, want.clone());
        if want.is_some() {
            offer.set_actions(DndAction::Copy, DndAction::Copy);
        } else {
            offer.set_actions(DndAction::empty(), DndAction::empty());
        }
    }
}

/// Text from a drag: UTF-8, or UTF-16 (Firefox sends some of its formats so).
pub(crate) fn text(bytes: &[u8]) -> String {
    let utf16 =
        bytes.starts_with(&[0xFF, 0xFE]) || (bytes.len() >= 4 && bytes[1] == 0 && bytes[3] == 0);
    if utf16 {
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
            .trim_start_matches('\u{feff}')
            .trim_end_matches('\0')
            .to_string()
    } else {
        String::from_utf8_lossy(bytes)
            .trim_end_matches('\0')
            .to_string()
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Files and web addresses from a text/uri-list.
pub(crate) fn uri_list(list: &str, d: &mut Dropped) {
    for line in list
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        if let Some(path) = line.strip_prefix("file://") {
            // file://host/path: drop the host part if there is one
            let path = if path.starts_with('/') {
                path
            } else {
                path.find('/').map_or(path, |i| &path[i..])
            };
            d.files.push(PathBuf::from(percent_decode(path)));
        } else if d.url.is_none() {
            d.url = Some(line.to_string());
        }
    }
}

impl DataDeviceHandler for State {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        device: &WlDataDevice,
        x: f64,
        y: f64,
        _surface: &WlSurface,
    ) {
        self.at = Some((x as f32, y as f32));
        self.accept(device);
    }

    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _device: &WlDataDevice) {
        crate::drop::set_hover(false);
    }

    fn motion(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        device: &WlDataDevice,
        x: f64,
        y: f64,
    ) {
        self.at = Some((x as f32, y as f32));
        self.accept(device);
    }

    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _device: &WlDataDevice) {}

    fn drop_performed(&mut self, conn: &Connection, _: &QueueHandle<Self>, device: &WlDataDevice) {
        let Some(offer) = Self::offer(device) else {
            return;
        };
        if offer.surface.id() != self.ours {
            return;
        }
        let types: Vec<String> = offer.with_mime_types(|t| t.to_vec());
        let has = |m: &str| types.iter().any(|t| t == m);
        // Ask for everything we might use, then read it all.
        let mut asks: Vec<&str> = Vec::new();
        if let Some(pic) = PICTURES.iter().find(|m| has(m)) {
            asks.push(pic);
        }
        for t in ["text/uri-list", "text/x-moz-url", "text/html"] {
            if has(t) {
                asks.push(t);
            }
        }
        if let Some(t) = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"]
            .iter()
            .find(|m| has(m))
        {
            asks.push(t);
        }
        let pipes: Vec<(&str, _)> = asks
            .iter()
            .filter_map(|m| offer.receive(m.to_string()).ok().map(|p| (*m, p)))
            .collect();
        let _ = conn.flush();
        let mut d = Dropped::default();
        for (mime, mut pipe) in pipes {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            if bytes.is_empty() {
                continue;
            }
            match mime {
                m if m.starts_with("image/") => {
                    let ext = m.trim_start_matches("image/").trim_start_matches("x-");
                    d.picture = Some((format!("Dropped picture.{ext}"), bytes));
                }
                "text/uri-list" => uri_list(&text(&bytes), &mut d),
                // address, then the title on the next line
                "text/x-moz-url" => {
                    if d.url.is_none() {
                        d.url = text(&bytes)
                            .lines()
                            .next()
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty());
                    }
                }
                "text/html" => d.html = Some(text(&bytes)),
                _ => {
                    let t = text(&bytes);
                    if t.lines().any(|l| l.trim().starts_with("file://")) {
                        uri_list(&t, &mut d);
                    } else {
                        let trimmed = t.trim();
                        if (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
                            && !trimmed.contains(char::is_whitespace)
                        {
                            if d.url.is_none() {
                                d.url = Some(trimmed.to_string());
                            }
                        } else if !trimmed.is_empty() {
                            d.text = Some(t.replace("\r\n", "\n"));
                        }
                    }
                }
            }
        }
        d.at = self.at.take().or(Some((offer.x as f32, offer.y as f32)));
        offer.finish();
        offer.destroy();
        crate::drop::push(d);
    }
}

impl DataOfferHandler for State {
    fn source_actions(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        offer: &mut DragOffer,
        _actions: DndAction,
    ) {
        offer.set_actions(DndAction::Copy, DndAction::Copy);
    }
    fn selected_action(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _offer: &mut DragOffer,
        _actions: DndAction,
    ) {
    }
}

// We never start drags, but the data device needs these.
impl DataSourceHandler for State {
    fn accept_mime(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataSource,
        _: Option<String>,
    ) {
    }
    fn send_request(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataSource,
        _: String,
        _: WritePipe,
    ) {
    }
    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}

impl SeatHandler for State {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: WlSeat) {
        self.devices.push(self.manager.get_data_device(qh, &seat));
    }
    fn new_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat, _: Capability) {}
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: WlSeat,
        _: Capability,
    ) {
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
}

impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![SeatState];
}

delegate_registry!(State);
delegate_seat!(State);
delegate_data_device!(State);

/// Starts listening for drags on our window (Wayland only).
pub fn install(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
    let (Ok(display), Ok(window)) = (cc.display_handle(), cc.window_handle()) else {
        return;
    };
    let (RawDisplayHandle::Wayland(d), RawWindowHandle::Wayland(w)) =
        (display.as_raw(), window.as_raw())
    else {
        return;
    };
    // Raw pointers aren't Send; they stay valid while the window lives.
    let display_ptr = d.display.as_ptr() as usize;
    let surface_ptr = w.surface.as_ptr() as usize;
    std::thread::Builder::new()
        .name("drag-and-drop".into())
        .spawn(move || {
            let backend = unsafe { Backend::from_foreign_display(display_ptr as *mut _) };
            let conn = Connection::from_backend(backend);
            let Ok((globals, mut queue)) = registry_queue_init::<State>(&conn) else {
                return;
            };
            let qh = queue.handle();
            let Ok(manager) = DataDeviceManagerState::bind(&globals, &qh) else {
                crate::gfx::log("Drag and drop: this desktop doesn't offer it.");
                return;
            };
            let Ok(ours) =
                (unsafe { ObjectId::from_ptr(WlSurface::interface(), surface_ptr as *mut _) })
            else {
                return;
            };
            let seats = SeatState::new(&globals, &qh);
            let devices = seats
                .seats()
                .map(|s| manager.get_data_device(&qh, &s))
                .collect();
            let mut state = State {
                registry: RegistryState::new(&globals),
                seats,
                manager,
                devices,
                ours,
                at: None,
            };
            crate::gfx::log("Drag and drop: ready for files and pictures from web browsers.");
            while queue.blocking_dispatch(&mut state).is_ok() {}
            // The display is gone (PrintCraft is closing): releasing our
            // objects on it now would crash, and the process is ending anyway.
            std::mem::forget(state);
            std::mem::forget(queue);
            std::mem::forget(conn);
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_uri_lists() {
        let mut d = Dropped::default();
        uri_list(
            "# comment\r\nfile:///srv/My%20Pictures/cat.png\r\nfile://host/tmp/a.png\r\n",
            &mut d,
        );
        assert_eq!(
            d.files,
            vec![
                PathBuf::from("/srv/My Pictures/cat.png"),
                PathBuf::from("/tmp/a.png")
            ]
        );
        let mut d = Dropped::default();
        uri_list("https://example.com/cat.jpg\n", &mut d);
        assert_eq!(d.url.as_deref(), Some("https://example.com/cat.jpg"));
    }

    #[test]
    fn reads_utf16_text() {
        let bytes: Vec<u8> = "\u{feff}https://a/b\nTitle"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        assert_eq!(text(&bytes), "https://a/b\nTitle");
        assert_eq!(text(b"plain"), "plain");
    }
}
