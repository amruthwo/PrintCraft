//! Dragging things into PrintCraft on Linux under X11.
//!
//! winit answers drags on X11 itself, and only takes files. The drag
//! protocol (XDND) lets a window name a proxy that gets its drag messages
//! instead: this sets XdndProxy on our window, pointing at a hidden window
//! of our own on a second connection, so drags arrive here on our own
//! thread. Then it reads what's offered (files, the picture itself, the web
//! address, the page's HTML, words) and hands it to drop.rs.

use crate::drop::Dropped;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt, CreateWindowAux, EventMask, PropMode, Window,
    WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        XdndAware, XdndProxy, XdndEnter, XdndPosition, XdndStatus, XdndLeave, XdndDrop,
        XdndFinished, XdndSelection, XdndActionCopy, XdndTypeList, INCR,
        PRINTCRAFT_DROP,
        UriList: b"text/uri-list",
        MozUrl: b"text/x-moz-url",
        Html: b"text/html",
        Utf8Text: b"text/plain;charset=utf-8",
        UTF8_STRING,
        Png: b"image/png",
        Jpeg: b"image/jpeg",
        Gif: b"image/gif",
        Bmp: b"image/bmp",
    }
}

/// A drag in progress over our window.
#[derive(Default)]
struct Drag {
    source: Window,
    types: Vec<u32>,
    at: Option<(i16, i16)>,
}

struct Target {
    conn: RustConnection,
    atoms: Atoms,
    /// Our hidden window, which receives the drag messages.
    proxy: Window,
    /// PrintCraft's window, which the drag is over.
    main: Window,
    root: Window,
}

impl Target {
    fn picture_types(&self) -> [u32; 4] {
        [
            self.atoms.Png,
            self.atoms.Jpeg,
            self.atoms.Gif,
            self.atoms.Bmp,
        ]
    }

    fn text_types(&self) -> [u32; 5] {
        [
            self.atoms.UriList,
            self.atoms.MozUrl,
            self.atoms.Html,
            self.atoms.Utf8Text,
            self.atoms.UTF8_STRING,
        ]
    }

    fn usable(&self, d: &Drag) -> bool {
        d.types
            .iter()
            .any(|t| self.picture_types().contains(t) || self.text_types().contains(t))
    }

    fn send(&self, to: Window, kind: u32, data: [u32; 5]) {
        let ev = ClientMessageEvent::new(32, to, kind, data);
        let _ = self.conn.send_event(false, to, EventMask::NO_EVENT, ev);
        let _ = self.conn.flush();
    }

    /// One format of the dragged data (waits for the source to send it).
    fn fetch(&self, ty: u32, time: u32) -> Option<Vec<u8>> {
        let a = &self.atoms;
        self.conn
            .convert_selection(self.proxy, a.XdndSelection, ty, a.PRINTCRAFT_DROP, time)
            .ok()?;
        self.conn.flush().ok()?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        // wait for the answer
        loop {
            if std::time::Instant::now() > deadline {
                return None;
            }
            match self.conn.poll_for_event().ok()? {
                Some(Event::SelectionNotify(e)) if e.requestor == self.proxy => {
                    if e.property == x11rb::NONE {
                        return None;
                    }
                    break;
                }
                Some(_) => {}
                None => std::thread::sleep(std::time::Duration::from_millis(5)),
            }
        }
        let reply = self
            .conn
            .get_property(
                true,
                self.proxy,
                a.PRINTCRAFT_DROP,
                AtomEnum::ANY,
                0,
                u32::MAX / 4,
            )
            .ok()?
            .reply()
            .ok()?;
        if reply.type_ != a.INCR {
            return Some(reply.value);
        }
        // Big data comes in pieces: each piece is a new property value, and
        // an empty one ends it.
        let mut out = Vec::new();
        loop {
            if std::time::Instant::now() > deadline + std::time::Duration::from_secs(25) {
                return None;
            }
            match self.conn.poll_for_event().ok()? {
                Some(Event::PropertyNotify(e))
                    if e.window == self.proxy
                        && e.atom == a.PRINTCRAFT_DROP
                        && e.state == x11rb::protocol::xproto::Property::NEW_VALUE =>
                {
                    let part = self
                        .conn
                        .get_property(
                            true,
                            self.proxy,
                            a.PRINTCRAFT_DROP,
                            AtomEnum::ANY,
                            0,
                            u32::MAX / 4,
                        )
                        .ok()?
                        .reply()
                        .ok()?;
                    if part.value.is_empty() {
                        return Some(out);
                    }
                    out.extend_from_slice(&part.value);
                }
                Some(_) => {}
                None => std::thread::sleep(std::time::Duration::from_millis(5)),
            }
        }
    }

    /// Reads everything useful from a drop.
    fn collect(&self, d: &Drag, time: u32) -> Dropped {
        let a = &self.atoms;
        let mut out = Dropped::default();
        let has = |t: u32| d.types.contains(&t);
        if let Some(&pic) = self.picture_types().iter().find(|t| has(**t))
            && let Some(bytes) = self.fetch(pic, time)
        {
            let ext = if pic == a.Png {
                "png"
            } else if pic == a.Jpeg {
                "jpeg"
            } else if pic == a.Gif {
                "gif"
            } else {
                "bmp"
            };
            out.picture = Some((format!("Dropped picture.{ext}"), bytes));
        }
        if has(a.UriList)
            && let Some(b) = self.fetch(a.UriList, time)
        {
            crate::waydrop::uri_list(&crate::waydrop::text(&b), &mut out);
        }
        if out.url.is_none()
            && has(a.MozUrl)
            && let Some(b) = self.fetch(a.MozUrl, time)
        {
            out.url = crate::waydrop::text(&b)
                .lines()
                .next()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
        }
        if has(a.Html) {
            out.html = self.fetch(a.Html, time).map(|b| crate::waydrop::text(&b));
        }
        if let Some(&t) = [a.Utf8Text, a.UTF8_STRING].iter().find(|t| has(**t))
            && let Some(b) = self.fetch(t, time)
        {
            let t = crate::waydrop::text(&b);
            let trimmed = t.trim();
            if t.lines().any(|l| l.trim().starts_with("file://")) {
                if out.files.is_empty() {
                    crate::waydrop::uri_list(&t, &mut out);
                }
            } else if (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
                && !trimmed.contains(char::is_whitespace)
            {
                if out.url.is_none() {
                    out.url = Some(trimmed.to_string());
                }
            } else if !trimmed.is_empty() {
                out.text = Some(t);
            }
        }
        // where it was let go, in the window's own units
        if let Some((x, y)) = d.at
            && let Ok(Ok(r)) = self
                .conn
                .translate_coordinates(self.root, self.main, x, y)
                .map(|c| c.reply())
        {
            let k = crate::drop::window_scale();
            out.at = Some((r.dst_x as f32 / k, r.dst_y as f32 / k));
        }
        out
    }

    fn run(&self) {
        let a = &self.atoms;
        let mut drag = Drag::default();
        loop {
            let Ok(ev) = self.conn.wait_for_event() else {
                return;
            };
            let Event::ClientMessage(m) = ev else {
                continue;
            };
            let data = m.data.as_data32();
            let t = m.type_;
            if t == a.XdndEnter {
                drag = Drag {
                    source: data[0],
                    ..Default::default()
                };
                drag.types = if data[1] & 1 == 1 {
                    // more than three types: they're in a list on the source
                    self.conn
                        .get_property(false, drag.source, a.XdndTypeList, AtomEnum::ATOM, 0, 1024)
                        .ok()
                        .and_then(|c| c.reply().ok())
                        .and_then(|r| r.value32().map(|v| v.collect()))
                        .unwrap_or_default()
                } else {
                    data[2..5].iter().copied().filter(|&x| x != 0).collect()
                };
            } else if t == a.XdndPosition {
                drag.source = data[0];
                drag.at = Some(((data[2] >> 16) as i16, (data[2] & 0xffff) as i16));
                let ok = self.usable(&drag);
                crate::drop::set_hover(ok);
                self.send(
                    drag.source,
                    a.XdndStatus,
                    [
                        self.main,
                        ok as u32,
                        0,
                        0,
                        if ok { a.XdndActionCopy } else { 0 },
                    ],
                );
            } else if t == a.XdndLeave {
                crate::drop::set_hover(false);
                drag = Drag::default();
            } else if t == a.XdndDrop {
                let source = data[0];
                let time = data[2];
                let ok = self.usable(&drag);
                let got = if ok {
                    self.collect(&drag, time)
                } else {
                    Dropped::default()
                };
                self.send(
                    source,
                    a.XdndFinished,
                    [
                        self.main,
                        ok as u32,
                        if ok { a.XdndActionCopy } else { 0 },
                        0,
                        0,
                    ],
                );
                crate::drop::push(got);
                drag = Drag::default();
            }
        }
    }
}

/// Sets up a proxy for `main` and listens for drags on it, on its own
/// thread. Returns false if it couldn't.
fn listen(main: Window) -> bool {
    let Ok((conn, screen)) = x11rb::connect(None) else {
        return false;
    };
    let root = conn.setup().roots[screen].root;
    let Ok(Ok(atoms)) = Atoms::new(&conn).map(|c| c.reply()) else {
        return false;
    };
    let Ok(proxy) = conn.generate_id() else {
        return false;
    };
    if conn
        .create_window(
            0,
            proxy,
            root,
            -10,
            -10,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
        )
        .is_err()
    {
        return false;
    }
    // Version 5; a proxy names itself, and our window names the proxy.
    let _ = conn.change_property32(
        PropMode::REPLACE,
        proxy,
        atoms.XdndAware,
        AtomEnum::ATOM,
        &[5],
    );
    let _ = conn.change_property32(
        PropMode::REPLACE,
        proxy,
        atoms.XdndProxy,
        AtomEnum::WINDOW,
        &[proxy],
    );
    let _ = conn.change_property32(
        PropMode::REPLACE,
        main,
        atoms.XdndProxy,
        AtomEnum::WINDOW,
        &[proxy],
    );
    let _ = conn.change_property32(
        PropMode::REPLACE,
        main,
        atoms.XdndAware,
        AtomEnum::ATOM,
        &[5],
    );
    if conn.flush().is_err() {
        return false;
    }
    let target = Target {
        conn,
        atoms,
        proxy,
        main,
        root,
    };
    std::thread::Builder::new()
        .name("drag-and-drop".into())
        .spawn(move || target.run())
        .is_ok()
}

/// Starts listening for drags on our window (X11 only).
pub fn install(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = cc.window_handle() else {
        return;
    };
    let main = match handle.as_raw() {
        RawWindowHandle::Xlib(h) => h.window as Window,
        RawWindowHandle::Xcb(h) => h.window.get(),
        _ => return,
    };
    if listen(main) {
        crate::gfx::log("Drag and drop: ready for files and pictures from web browsers.");
    } else {
        crate::gfx::log("Drag and drop: couldn't set up ours; files only.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use x11rb::protocol::xproto::{SelectionNotifyEvent, SelectionRequestEvent};

    /// Plays a web browser dragging a picture onto a stand-in window: offers
    /// the picture, its address and the page's HTML, and answers requests.
    /// Needs an X display (CI runs it under Xvfb); skipped without one.
    #[test]
    fn takes_a_picture_dragged_from_a_browser() {
        let Ok((src, screen)) = x11rb::connect(None) else {
            eprintln!("no X display; skipped");
            return;
        };
        let root = src.setup().roots[screen].root;
        let atoms = Atoms::new(&src).unwrap().reply().unwrap();
        let mk = |c: &RustConnection| {
            let w = c.generate_id().unwrap();
            c.create_window(
                0,
                w,
                root,
                0,
                0,
                200,
                200,
                0,
                WindowClass::INPUT_OUTPUT,
                x11rb::COPY_FROM_PARENT,
                &CreateWindowAux::new(),
            )
            .unwrap();
            w
        };
        let main = mk(&src);
        let source = mk(&src);
        src.flush().unwrap();
        assert!(listen(main), "the proxy should start");
        // the proxy is now named on the main window
        let proxy = src
            .get_property(false, main, atoms.XdndProxy, AtomEnum::WINDOW, 0, 1)
            .unwrap()
            .reply()
            .unwrap()
            .value32()
            .unwrap()
            .next()
            .unwrap();
        let png = b"\x89PNG\r\n\x1a\nnot really".to_vec();
        let html = b"<img src=\"https://example.com/cat.png\">".to_vec();
        src.set_selection_owner(source, atoms.XdndSelection, x11rb::CURRENT_TIME)
            .unwrap();
        src.change_property32(
            PropMode::REPLACE,
            source,
            atoms.XdndTypeList,
            AtomEnum::ATOM,
            &[atoms.Png, atoms.MozUrl, atoms.Html, atoms.UTF8_STRING],
        )
        .unwrap();
        let msg = |kind: u32, data: [u32; 5]| {
            src.send_event(
                false,
                proxy,
                EventMask::NO_EVENT,
                ClientMessageEvent::new(32, main, kind, data),
            )
            .unwrap();
            src.flush().unwrap();
        };
        msg(atoms.XdndEnter, [source, (5 << 24) | 1, 0, 0, 0]);
        msg(
            atoms.XdndPosition,
            [source, 0, (20 << 16) | 30, 0, atoms.XdndActionCopy],
        );
        msg(atoms.XdndDrop, [source, 0, 0, 0, 0]);
        // answer the requests until the drop is finished
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut accepted = false;
        let mut finished = false;
        while !finished && std::time::Instant::now() < deadline {
            match src.poll_for_event().unwrap() {
                Some(Event::SelectionRequest(SelectionRequestEvent {
                    requestor,
                    selection,
                    target,
                    property,
                    time,
                    ..
                })) => {
                    let data: Vec<u8> = if target == atoms.Png {
                        png.clone()
                    } else if target == atoms.Html {
                        html.clone()
                    } else if target == atoms.MozUrl {
                        "https://example.com/cat.png\nA cat"
                            .encode_utf16()
                            .flat_map(|u| u.to_le_bytes())
                            .collect()
                    } else {
                        b"https://example.com/cat.png".to_vec()
                    };
                    src.change_property8(PropMode::REPLACE, requestor, property, target, &data)
                        .unwrap();
                    src.send_event(
                        false,
                        requestor,
                        EventMask::NO_EVENT,
                        SelectionNotifyEvent {
                            response_type: x11rb::protocol::xproto::SELECTION_NOTIFY_EVENT,
                            sequence: 0,
                            time,
                            requestor,
                            selection,
                            target,
                            property,
                        },
                    )
                    .unwrap();
                    src.flush().unwrap();
                }
                Some(Event::ClientMessage(m)) if m.type_ == atoms.XdndStatus => {
                    accepted |= m.data.as_data32()[1] & 1 == 1
                }
                Some(Event::ClientMessage(m)) if m.type_ == atoms.XdndFinished => finished = true,
                Some(_) => {}
                None => std::thread::sleep(std::time::Duration::from_millis(5)),
            }
        }
        assert!(accepted, "the drag should be accepted");
        assert!(finished, "the drop should finish");
        let got = crate::drop::take();
        let d = got.last().expect("a drop");
        assert_eq!(d.picture.as_ref().map(|p| p.1.clone()), Some(png));
        assert_eq!(d.url.as_deref(), Some("https://example.com/cat.png"));
        assert_eq!(
            d.picture_addresses().first().map(String::as_str),
            Some("https://example.com/cat.png")
        );
        assert!(d.at.is_some());
    }
}
