//! Small shared controls with clear, easy targets.

use crate::fonts::Bold as _;
use eframe::egui::{self, RichText, vec2};

/// A whole number with − and + buttons either side (arrow keys and typing
/// work in the middle box too). Returns true when it changed.
pub fn stepper(ui: &mut egui::Ui, value: &mut u32, min: u32, max: u32, label: &str) -> bool {
    let before = *value;
    ui.horizontal(|ui| {
        if !label.is_empty() {
            ui.label(label);
        }
        if ui.add_enabled(*value > min, egui::Button::new(RichText::new("−").bold()).min_size(vec2(28.0, 26.0))).on_hover_text("One less").clicked() {
            *value -= 1;
        }
        number(ui, value, min..=max, 1.0, |d| d.speed(0.2)).on_hover_text("Type a number, drag left and right, or scroll");
        if ui.add_enabled(*value < max, egui::Button::new(RichText::new("+").bold()).min_size(vec2(28.0, 26.0))).on_hover_text("One more").clicked() {
            *value += 1;
        }
    });
    *value != before
}

/// A slider that also follows the mouse wheel or trackpad while the pointer
/// is over it, and the arrow keys once it has been clicked.
/// `style` adds the usual touches: `|s| s.text("Size").suffix(" pt")`.
pub fn slider<N: egui::emath::Numeric>(ui: &mut egui::Ui, value: &mut N, range: std::ops::RangeInclusive<N>, style: impl FnOnce(egui::Slider<'_>) -> egui::Slider<'_>) -> egui::Response {
    slider_on(ui, value, range, false, style)
}

/// The same, for a range where each step multiplies (sizes from ¼× to 4×).
pub fn slider_log<N: egui::emath::Numeric>(ui: &mut egui::Ui, value: &mut N, range: std::ops::RangeInclusive<N>, style: impl FnOnce(egui::Slider<'_>) -> egui::Slider<'_>) -> egui::Response {
    slider_on(ui, value, range, true, style)
}

fn slider_on<N: egui::emath::Numeric>(ui: &mut egui::Ui, value: &mut N, range: std::ops::RangeInclusive<N>, log: bool, style: impl FnOnce(egui::Slider<'_>) -> egui::Slider<'_>) -> egui::Response {
    let (lo, hi) = (range.start().to_f64(), range.end().to_f64());
    // A gray track (egui uses the box color, white, which vanishes on
    // white), filled with the accent up to the handle.
    let mut resp = ui
        .scope(|ui| {
            let t = theme::tones(look(ui));
            ui.visuals_mut().widgets.inactive.bg_fill = t.edge;
            ui.add(style(egui::Slider::new(value, range).trailing_fill(true).logarithmic(log).handle_shape(egui::style::HandleShape::Circle)))
        })
        .inner;
    if resp.clicked() || resp.drag_started() {
        resp.request_focus();
    }
    let step = if N::INTEGRAL { ((hi - lo) / 50.0).round().max(1.0) } else { (hi - lo) / 50.0 };
    let steps = wheel_steps(ui, &resp);
    if steps != 0.0 {
        let v = (value.to_f64() + steps * step).clamp(lo, hi);
        if v != value.to_f64() {
            *value = N::from_f64(v);
            resp.mark_changed();
        }
    }
    // Gestalt's handle: white with a soft shadow, over egui's where it sits.
    let thickness = ui.text_style_height(&egui::TextStyle::Body).max(ui.spacing().interact_size.y);
    let rail = egui::Rect::from_min_size(resp.rect.left_top(), vec2(ui.spacing().slider_width, thickness));
    let radius = thickness / 2.5;
    let v = value.to_f64().clamp(lo, hi);
    let k = if hi <= lo {
        0.0
    } else if log && lo > 0.0 {
        ((v / lo).ln() / (hi / lo).ln()) as f32
    } else {
        ((v - lo) / (hi - lo)) as f32
    };
    let x = egui::lerp(rail.left() + radius..=rail.right() - radius, k);
    let c = egui::pos2(x, rail.center().y);
    let t = theme::tones(look(ui));
    let p = ui.painter();
    p.circle_filled(c + vec2(0.0, 1.5), radius + 1.0, egui::Color32::from_black_alpha(if look(ui) == Look::Light { 45 } else { 110 }));
    p.circle_filled(c, radius, egui::Color32::WHITE);
    p.circle_stroke(c, radius, egui::Stroke::new(1.0, if resp.hovered() || resp.dragged() { t.edge_hover } else { t.edge }));
    resp
}

/// One choice of several: egui's radio button, with Gestalt's chosen look
/// (a thick accent ring round a white middle).
pub fn radio_value<V: PartialEq>(ui: &mut egui::Ui, current: &mut V, value: V, text: impl Into<egui::WidgetText>) -> egui::Response {
    let chosen = *current == value;
    let resp = ui.radio_value(current, value, text.into());
    if chosen || resp.clicked() {
        let pal = theme::palette(look(ui));
        let size = ui.spacing().icon_width;
        let c = egui::pos2(resp.rect.left() + size / 2.0, resp.rect.center().y);
        let r = size / 2.0 + 1.0;
        let p = ui.painter();
        p.circle_filled(c, r, if resp.enabled() { pal.text } else { pal.muted });
        p.circle_filled(c, r * 0.42, pal.panel);
    }
    resp
}

/// A check box, filled with the text color and a panel-colored tick when ticked
/// (egui's own underneath, so keys and screen readers work as usual).
pub fn check(ui: &mut egui::Ui, checked: &mut bool, text: impl Into<egui::WidgetText>) -> egui::Response {
    let resp = ui.checkbox(&mut *checked, text.into());
    if *checked {
        let pal = theme::palette(look(ui));
        let size = ui.spacing().icon_width;
        let bx = egui::Rect::from_center_size(egui::pos2(resp.rect.left() + size / 2.0, resp.rect.center().y), vec2(size, size)).expand(1.0);
        let fill = if resp.enabled() { pal.text } else { pal.muted };
        let p = ui.painter();
        p.rect_filled(bx, egui::CornerRadius::same(4), fill);
        let tick = [egui::pos2(bx.left() + bx.width() * 0.24, bx.center().y + bx.height() * 0.02), egui::pos2(bx.left() + bx.width() * 0.43, bx.bottom() - bx.height() * 0.27), egui::pos2(bx.right() - bx.width() * 0.22, bx.top() + bx.height() * 0.27)];
        p.add(egui::Shape::line(tick.to_vec(), egui::Stroke::new(2.0, pal.panel)));
    }
    resp
}

/// A number box (drag left and right, or type) that also follows the
/// mouse wheel or trackpad while the pointer is over it.
pub fn number<N: egui::emath::Numeric>(ui: &mut egui::Ui, value: &mut N, range: std::ops::RangeInclusive<N>, step: f64, style: impl FnOnce(egui::DragValue<'_>) -> egui::DragValue<'_>) -> egui::Response {
    let (lo, hi) = (range.start().to_f64(), range.end().to_f64());
    let mut resp = ui.add(style(egui::DragValue::new(value).range(range)));
    let steps = wheel_steps(ui, &resp);
    if steps != 0.0 {
        let v = (value.to_f64() + steps * step).clamp(lo, hi);
        if v != value.to_f64() {
            *value = N::from_f64(v);
            resp.mark_changed();
        }
    }
    resp
}

/// Whole wheel "clicks" turned while the pointer is over `resp` (up or right
/// is more). Trackpads send many small movements, so they are added up.
/// The scroll is used up so the window around doesn't scroll as well.
pub fn wheel_steps(ui: &egui::Ui, resp: &egui::Response) -> f64 {
    if !resp.hovered() || !resp.enabled() {
        return 0.0;
    }
    // Wheel "clicks" this frame: a mouse wheel reports lines, a trackpad points.
    let amount: f32 = ui.input(|i| {
        i.events
            .iter()
            .map(|e| match e {
                egui::Event::MouseWheel { unit, delta, modifiers, .. } if !modifiers.command => {
                    let d = delta.y - delta.x;
                    match unit {
                        egui::MouseWheelUnit::Line => d,
                        egui::MouseWheelUnit::Page => d * 10.0,
                        egui::MouseWheelUnit::Point => d / 40.0,
                    }
                }
                _ => 0.0,
            })
            .sum()
    });
    // Keep the window around from scrolling while the wheel is over a control.
    ui.ctx().input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
    if amount == 0.0 {
        return 0.0;
    }
    let id = resp.id.with("wheel");
    let mut acc: f32 = ui.data(|m| m.get_temp(id).unwrap_or(0.0));
    acc += amount;
    let steps = acc.trunc();
    acc -= steps;
    ui.data_mut(|m| m.insert_temp(id, acc));
    steps as f64
}

// ---------------------------------------------------------------------------
// The component kit (Gestalt style). Plain `ui.button` is the everyday gray
// button; these cover the rest. All colors come from theme.rs, so they
// follow light/dark and the accent.

use crate::theme::{self, Look};
use egui::{Color32, CornerRadius, Rect, Response, Sense, Stroke, Vec2};

pub fn look(ui: &egui::Ui) -> Look {
    if ui.visuals().dark_mode { Look::Dark } else { Look::Light }
}

/// The one button that matters most in a window (OK, Print, Add): filled
/// with the accent.
pub fn primary(ui: &mut egui::Ui, text: &str) -> Response {
    let pal = theme::palette(look(ui));
    let b = egui::Button::new(RichText::new(text).bold().color(pal.accent_text)).fill(pal.accent).corner_radius(CornerRadius::same(18)).min_size(vec2(96.0, 36.0));
    let r = ui.add(b);
    if r.hovered() && r.enabled() {
        // a touch darker on hover
        ui.painter().rect_filled(r.rect, CornerRadius::same(18), Color32::from_black_alpha(28));
    }
    r
}

/// How wide a button with these words is (with an icon before them, or
/// not), for leaving it room before it's drawn.
pub fn button_width(ui: &egui::Ui, text: &str, bold: bool, icon: bool) -> f32 {
    let size = egui::TextStyle::Button.resolve(ui.style()).size;
    let font = if bold { egui::FontId::new(size, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())) } else { egui::FontId::proportional(size) };
    let words = ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER).size().x);
    let icon = if icon { 18.0 + ui.spacing().icon_spacing } else { 0.0 };
    (words + icon + 2.0 * ui.spacing().button_padding.x + 2.0).ceil()
}

/// A row with something at its right end that needs `end_width`. What's on
/// the left wraps before it gets there, so the two never overlap.
pub fn row_with_end(ui: &mut egui::Ui, end_width: f32, left: impl FnOnce(&mut egui::Ui), end: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        let room = (ui.available_width() - end_width - 12.0).max(60.0);
        ui.scope(|ui| {
            ui.set_max_width(room);
            left(ui);
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), end);
    });
}

/// A quiet button: text only, with a gray wash on hover (Cancel, Skip).
pub fn tertiary(ui: &mut egui::Ui, text: &str) -> Response {
    ui.add(egui::Button::new(text).frame_when_inactive(false).corner_radius(CornerRadius::same(18)).min_size(vec2(80.0, 36.0)))
}

/// A round icon button with a gray wash on hover, and the accent when `on`.
/// Give a drawn control its kind, name and state, for screen readers
/// (and the test sweep, which finds controls that way).
pub fn named(resp: &Response, kind: egui::WidgetType, selected: Option<bool>, label: &str) {
    let enabled = resp.enabled();
    resp.widget_info(|| match selected {
        Some(on) => egui::WidgetInfo::selected(kind, enabled, on, label),
        None => egui::WidgetInfo::labeled(kind, enabled, label),
    });
}

pub fn icon_button(ui: &mut egui::Ui, icon: crate::icons::Icon, on: bool, tip: &str) -> Response {
    let pal = theme::palette(look(ui));
    let t = theme::tones(look(ui));
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
    named(&resp, egui::WidgetType::Button, Some(on), tip);
    let fill = if on {
        pal.section_open
    } else if resp.is_pointer_button_down_on() {
        t.button_press
    } else if resp.hovered() {
        t.button_hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, CornerRadius::same(theme::RADIUS), fill);
    crate::icons::paint(ui.painter(), rect.shrink(7.0), icon, if on { pal.accent } else { pal.text });
    resp.on_hover_text(tip)
}

/// One choice out of a few, side by side in a gray track; the chosen one
/// is a raised white pill (Gestalt's segmented control).
pub fn segmented(ui: &mut egui::Ui, value: &mut usize, choices: &[&str]) -> bool {
    if crate::phone::narrow(ui) {
        return segmented_wide(ui, value, choices);
    }
    let with: Vec<(Option<crate::icons::Icon>, &str)> = choices.iter().map(|c| (None, *c)).collect();
    segmented_icons(ui, value, &with)
}

/// `segmented` for fingers: as wide as there's room for, and taller.
pub fn segmented_wide(ui: &mut egui::Ui, value: &mut usize, choices: &[&str]) -> bool {
    let pal = theme::palette(look(ui));
    let t = theme::tones(look(ui));
    let (track, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
    ui.painter().rect_filled(track, CornerRadius::same(16), t.button);
    let w = (track.width() - 6.0) / choices.len() as f32;
    // all the same size, smaller if the longest needs it
    let longest = choices.iter().map(|c| ui.painter().layout_no_wrap(c.to_string(), egui::FontId::proportional(15.0), pal.text).size().x).fold(1.0, f32::max);
    let size = 15.0 * ((w - 10.0) / longest).clamp(0.7, 1.0);
    let mut changed = false;
    for (i, c) in choices.iter().enumerate() {
        let r = Rect::from_min_size(track.min + vec2(3.0 + i as f32 * w, 3.0), vec2(w, 42.0));
        let resp = ui.interact(r, ui.scope_id().with(("seg", c)), Sense::click());
        named(&resp, egui::WidgetType::RadioButton, Some(i == *value), c);
        if i == *value {
            ui.painter().rect_filled(r.translate(vec2(0.0, 1.0)), CornerRadius::same(13), Color32::from_black_alpha(18));
            ui.painter().rect_filled(r, CornerRadius::same(13), t.field);
        }
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, *c, egui::FontId::proportional(size), if i == *value { pal.text } else { pal.muted });
        if resp.clicked() && *value != i {
            *value = i;
            changed = true;
        }
    }
    changed
}

/// `segmented`, with an icon before some of the words (Tall and Wide
/// pages, the kinds of report).
pub fn segmented_icons(ui: &mut egui::Ui, value: &mut usize, choices: &[(Option<crate::icons::Icon>, &str)]) -> bool {
    let pal = theme::palette(look(ui));
    let t = theme::tones(look(ui));
    let font = egui::FontId::proportional(14.0);
    let widths: Vec<f32> = choices.iter().map(|(i, c)| ui.fonts_mut(|f| f.layout_no_wrap(c.to_string(), font.clone(), pal.text).size().x) + 28.0 + if i.is_some() { 22.0 } else { 0.0 }).collect();
    let total = widths.iter().sum::<f32>() + 6.0;
    let (track, _) = ui.allocate_exact_size(vec2(total, 34.0), Sense::hover());
    ui.painter().rect_filled(track, CornerRadius::same(theme::RADIUS + 2), t.button);
    let mut x = track.left() + 3.0;
    let mut changed = false;
    for (i, ((icon, c), w)) in choices.iter().zip(&widths).enumerate() {
        let r = Rect::from_min_size(egui::pos2(x, track.top() + 3.0), vec2(*w, 28.0));
        let resp = ui.interact(r, ui.scope_id().with(("seg", c)), Sense::click());
        named(&resp, egui::WidgetType::RadioButton, Some(i == *value), c);
        if i == *value {
            ui.painter().rect_filled(r.translate(vec2(0.0, 1.0)), CornerRadius::same(theme::RADIUS), Color32::from_black_alpha(18));
            ui.painter().rect_filled(r, CornerRadius::same(theme::RADIUS), t.field);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, CornerRadius::same(theme::RADIUS), t.button_hover);
        }
        let ink = if i == *value { pal.text } else { pal.muted };
        match icon {
            Some(icon) => {
                crate::icons::paint(ui.painter(), Rect::from_center_size(r.left_center() + vec2(23.0, 0.0), Vec2::splat(16.0)), *icon, ink);
                ui.painter().text(r.left_center() + vec2(36.0, 0.0), egui::Align2::LEFT_CENTER, *c, font.clone(), ink);
            }
            None => {
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, *c, font.clone(), ink);
            }
        }
        if resp.clicked() && *value != i {
            *value = i;
            changed = true;
        }
        x += w;
    }
    changed
}

/// A small pill that can be picked (filters, sizes, quick choices).
pub fn chip(ui: &mut egui::Ui, text: &str, on: bool) -> Response {
    let pal = theme::palette(look(ui));
    let t = theme::tones(look(ui));
    let font = egui::FontId::proportional(13.5);
    let w = ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), font.clone(), pal.text).size().x) + 26.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
    named(&resp, egui::WidgetType::Button, Some(on), text);
    let (fill, ink) = if on {
        (pal.text, pal.panel)
    } else if resp.hovered() {
        (t.button_hover, pal.text)
    } else {
        (t.button, pal.text)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(15), fill);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, font, ink);
    resp
}

/// An on/off switch, for settings that take effect at once.
pub fn switch(ui: &mut egui::Ui, on: &mut bool, label: &str) -> Response {
    let pal = theme::palette(look(ui));
    let t = theme::tones(look(ui));
    let resp = ui
        .horizontal(|ui| {
            let (rect, mut resp) = ui.allocate_exact_size(vec2(44.0, 24.0), Sense::click());
            named(&resp, egui::WidgetType::Switch, Some(*on), label);
            let k = ui.ctx().animate_bool(resp.id, *on);
            let track = if *on { pal.text } else { t.edge };
            ui.painter().rect_filled(rect, CornerRadius::same(12), track);
            let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, k);
            ui.painter().circle_filled(egui::pos2(x, rect.center().y), 9.0, if *on { pal.panel } else { Color32::WHITE });
            if !label.is_empty() {
                resp |= ui.add(egui::Label::new(label).sense(Sense::click()));
            }
            if resp.clicked() {
                *on = !*on;
                resp.mark_changed();
            }
            resp
        })
        .inner;
    resp
}

/// A search box: a gray pill with a magnifier (Gestalt's search field),
/// outlined in the accent while typing.
pub fn search(ui: &mut egui::Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let pal = theme::palette(look(ui));
    let t = theme::tones(look(ui));
    // A click anywhere on the pill, edges and icon too, starts typing.
    let (pill, whole) = ui.allocate_exact_size(vec2(width, 36.0), Sense::click());
    let id = ui.make_persistent_id(("search", hint));
    let typing = ui.ctx().memory(|m| m.has_focus(id));
    ui.painter().rect_filled(pill, CornerRadius::same(18), t.button);
    if typing {
        ui.painter().rect_stroke(pill, CornerRadius::same(18), Stroke::new(1.5, pal.accent), egui::StrokeKind::Inside);
    }
    crate::icons::paint(ui.painter(), egui::Rect::from_center_size(pill.left_center() + vec2(20.0, 0.0), Vec2::splat(18.0)), crate::icons::Icon::Search, pal.muted);
    let field = Rect::from_min_max(egui::pos2(pill.left() + 38.0, pill.top() + 4.0), egui::pos2(pill.right() - 14.0, pill.bottom() - 4.0));
    // In a Ui of its own: `ui.put` would move the row's cursor back inside
    // the pill, and whatever comes next would overlap its end.
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(field).layout(egui::Layout::centered_and_justified(egui::Direction::TopDown)));
    let r = inside.add(egui::TextEdit::singleline(text).id(id).hint_text(hint).frame(egui::Frame::NONE).vertical_align(egui::Align::Center));
    // Only after the field is drawn: a click outside its own small box makes
    // it give the keyboard up.
    if whole.clicked() {
        r.request_focus();
    }
    r.with_new_rect(pill)
}

/// A color to pick: a round swatch, ringed when chosen.
pub fn swatch(ui: &mut egui::Ui, color: Color32, on: bool, tip: &str) -> Response {
    let pal = theme::palette(look(ui));
    let t = theme::tones(look(ui));
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    named(&resp, egui::WidgetType::Button, Some(on), tip);
    let c = rect.center();
    if on {
        ui.painter().circle_stroke(c, 13.5, Stroke::new(2.0, pal.text));
    } else if resp.hovered() {
        ui.painter().circle_stroke(c, 13.5, Stroke::new(2.0, t.edge));
    }
    ui.painter().circle_filled(c, 10.5, color);
    // an edge, so white shows on light and black on dark
    ui.painter().circle_stroke(c, 10.5, Stroke::new(1.0, t.edge));
    resp.on_hover_text(tip)
}

/// A small label pill ("New", "2 pages").
pub fn badge(ui: &mut egui::Ui, text: &str) -> Response {
    let pal = theme::palette(look(ui));
    let font = egui::FontId::proportional(12.0);
    let w = ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), font.clone(), pal.text).size().x) + 14.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(10), pal.accent);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, font, pal.accent_text);
    resp
}

/// One setting or group: a title, a line saying what it does, then its
/// controls, on a softly outlined card.
pub fn card(ui: &mut egui::Ui, title: &str, about: &str, add: impl FnOnce(&mut egui::Ui)) {
    let t = theme::tones(look(ui));
    let fill = ui.visuals().window_fill;
    egui::Frame::new().fill(fill).stroke(Stroke::new(1.0, t.line)).corner_radius(CornerRadius::same(theme::RADIUS_CARD)).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).size(16.0).bold());
        if !about.is_empty() {
            ui.label(RichText::new(about).color(theme::palette(look(ui)).muted));
        }
        ui.add_space(10.0);
        add(ui);
    });
    ui.add_space(12.0);
}

/// A small gray note under a control.
pub fn hint(ui: &mut egui::Ui, text: &str) {
    ui.add_space(2.0);
    ui.label(RichText::new(text).color(theme::palette(look(ui)).muted).size(12.0));
}

/// A sidebar section's heading: a tinted circle with the section's icon,
/// the title and a chevron. Open, it heads a soft card (see `tool_row`).
pub fn section_bar(ui: &mut egui::Ui, icon: crate::icons::Icon, hue: Color32, title: &str, open: bool) -> Response {
    let pal = theme::palette(look(ui));
    let t = theme::tones(look(ui));
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    named(&resp, egui::WidgetType::Button, Some(open), title);
    if !open && resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(14), t.button);
    }
    let (fill, ink) = theme::chip_colors(look(ui), hue);
    let c = rect.left_center() + vec2(22.0, 0.0);
    ui.painter().circle_filled(c, 15.0, fill);
    crate::icons::paint(ui.painter(), Rect::from_center_size(c, Vec2::splat(18.0)), icon, ink);
    ui.painter().text(rect.left_center() + vec2(48.0, 0.0), egui::Align2::LEFT_CENTER, title, egui::FontId::new(15.5, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())), pal.text);
    crate::icons::paint(ui.painter(), Rect::from_center_size(rect.right_center() - vec2(18.0, 0.0), Vec2::splat(16.0)), if open { crate::icons::Icon::ChevronUp } else { crate::icons::Icon::ChevronDown }, pal.muted);
    resp
}

/// One tool in an open sidebar section: its icon and name, with a white
/// pill on hover. Unavailable tools are grayed.
pub fn tool_row(ui: &mut egui::Ui, icon: crate::icons::Icon, label: &str, enabled: bool) -> Response {
    let pal = theme::palette(look(ui));
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), if enabled { Sense::click() } else { Sense::hover() });
    named(&resp, egui::WidgetType::Button, None, label);
    if enabled && resp.hovered() {
        let fill = if resp.is_pointer_button_down_on() { theme::tones(look(ui)).button_hover } else { pal.panel };
        ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
    }
    let ink = if enabled { pal.text } else { ui.visuals().weak_text_color() };
    crate::icons::paint(ui.painter(), Rect::from_center_size(rect.left_center() + vec2(20.0, 0.0), Vec2::splat(18.0)), icon, ink);
    ui.painter().text(rect.left_center() + vec2(40.0, 0.0), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(14.5), ink);
    resp
}

/// What a toggle shows: an icon or a few letters.
pub enum Face<'a> {
    Icon(crate::icons::Icon),
    Text(RichText),
    Words(&'a str),
    /// An icon with a word or two after it (the Photo Editor's tools).
    IconWords(crate::icons::Icon, &'a str),
}

/// How wide `toggle` is with these words on it.
pub fn words_width(ui: &egui::Ui, words: &str) -> f32 {
    ui.fonts_mut(|f| f.layout_no_wrap(words.to_string(), egui::FontId::proportional(15.0), Color32::WHITE).size().x) + 32.0
}

/// A toggle inside a gray pill group (Bold, alignment...): filled with the
/// text color and drawn in the panel color when on, as in Gestalt.
pub fn toggle(ui: &mut egui::Ui, face: Face<'_>, on: bool, tip: &str) -> Response {
    let pal = theme::palette(look(ui));
    let t = theme::tones(look(ui));
    let enabled = ui.is_enabled();
    let width = match &face {
        Face::Icon(_) | Face::Text(_) => 36.0,
        Face::Words(w) => words_width(ui, w),
        Face::IconWords(_, w) => ui.fonts_mut(|f| f.layout_no_wrap(w.to_string(), egui::FontId::proportional(15.0), pal.text).size().x) + 56.0,
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    named(&resp, egui::WidgetType::Button, Some(on), tip);
    let fill = if on {
        if enabled { pal.text } else { pal.muted }
    } else if enabled && resp.is_pointer_button_down_on() {
        t.button_press
    } else if enabled && resp.hovered() {
        t.button_hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, CornerRadius::same(15), fill);
    let ink = if on { pal.panel } else if enabled { pal.text } else { pal.muted };
    match face {
        Face::Icon(icon) => crate::icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(19.0)), icon, ink),
        Face::Text(rt) => {
            let g = egui::WidgetText::from(rt.color(ink)).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
            ui.painter().galley(rect.center() - g.size() / 2.0, g, ink);
        }
        Face::Words(w) => {
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, w, egui::FontId::proportional(15.0), ink);
        }
        Face::IconWords(icon, w) => {
            crate::icons::paint(ui.painter(), Rect::from_center_size(rect.left_center() + vec2(24.0, 0.0), Vec2::splat(18.0)), icon, ink);
            ui.painter().text(rect.left_center() + vec2(40.0, 0.0), egui::Align2::LEFT_CENTER, w, egui::FontId::proportional(15.0), ink);
        }
    }
    resp.on_hover_text(tip)
}

/// The gray pill that holds a set of toggles side by side.
pub fn pill_group<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let t = theme::tones(look(ui));
    egui::Frame::new()
        .fill(t.button)
        .corner_radius(CornerRadius::same(18))
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                add(ui)
            })
            .inner
        })
        .inner
}

/// A toggle showing an icon, for use outside a pill group too.
pub fn icon_toggle(ui: &mut egui::Ui, icon: crate::icons::Icon, on: bool, tip: &str) -> Response {
    toggle(ui, Face::Icon(icon), on, tip)
}

/// A drop-down's button: white with a fine edge and a chevron, like a
/// text field (font, size, style).
pub fn field_button(ui: &mut egui::Ui, text: RichText, width: f32) -> Response {
    let pal = theme::palette(look(ui));
    let t = theme::tones(look(ui));
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());
    named(&resp, egui::WidgetType::ComboBox, None, text.text());
    let enabled = ui.is_enabled();
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let edge = if open { pal.accent } else if enabled && resp.hovered() { t.edge_hover } else { t.edge };
    ui.painter().rect_filled(rect, CornerRadius::same(12), t.field);
    ui.painter().rect_stroke(rect, CornerRadius::same(12), Stroke::new(if open { 1.5 } else { 1.0 }, edge), egui::StrokeKind::Inside);
    let ink = if enabled { pal.text } else { pal.muted };
    let room = width - 52.0;
    let g = egui::WidgetText::from(text.color(ink)).into_galley(ui, Some(egui::TextWrapMode::Truncate), room, egui::TextStyle::Button);
    ui.painter().galley(egui::pos2(rect.left() + 14.0, rect.center().y - g.size().y / 2.0), g, ink);
    crate::icons::paint(ui.painter(), Rect::from_center_size(rect.right_center() - vec2(20.0, 0.0), Vec2::splat(16.0)), crate::icons::Icon::ChevronDown, ink);
    resp
}

/// A small tinted label with an icon that says what kind of thing is
/// selected ("T Text").
pub fn context_chip(ui: &mut egui::Ui, icon: crate::icons::Icon, hue: Color32, text: &str, active: bool) -> Response {
    let pal = theme::palette(look(ui));
    let font = egui::FontId::new(15.0, egui::FontFamily::Name(crate::fonts::UI_BOLD.into()));
    let w = ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), font.clone(), pal.text).size().x) + 50.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
    let (fill, ink) = if active { theme::chip_colors(look(ui), hue) } else { (theme::tones(look(ui)).button, pal.muted) };
    ui.painter().rect_filled(rect, CornerRadius::same(15), fill);
    crate::icons::paint(ui.painter(), Rect::from_center_size(rect.left_center() + vec2(20.0, 0.0), Vec2::splat(18.0)), icon, ink);
    ui.painter().text(rect.left_center() + vec2(36.0, 0.0), egui::Align2::LEFT_CENTER, text, font, ink);
    resp
}

/// An everyday gray button with an icon before its words.
pub fn icon_text_button(ui: &mut egui::Ui, icon: crate::icons::Icon, text: &str) -> Response {
    let id = egui::IdSalt::new(("icon-text", text));
    let r = egui::Button::new((egui::Atom::custom(id, Vec2::splat(18.0)), text)).corner_radius(CornerRadius::same(theme::RADIUS + 6)).min_size(vec2(0.0, 36.0)).atom_ui(ui);
    if let Some(rect) = r.rect(id) {
        let ink = if r.response.enabled() { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
        crate::icons::paint(ui.painter(), rect, icon, ink);
    }
    r.response
}

/// The accent button with an icon before its words (Print).
pub fn primary_icon(ui: &mut egui::Ui, icon: crate::icons::Icon, text: &str) -> Response {
    let pal = theme::palette(look(ui));
    let id = egui::IdSalt::new(("primary-icon", text));
    let b = egui::Button::new((egui::Atom::custom(id, Vec2::splat(18.0)), RichText::new(text).bold().color(pal.accent_text))).fill(pal.accent).corner_radius(CornerRadius::same(theme::RADIUS + 6)).min_size(vec2(0.0, 36.0));
    let r = b.atom_ui(ui);
    if r.response.hovered() && r.response.enabled() {
        ui.painter().rect_filled(r.response.rect, CornerRadius::same(theme::RADIUS + 6), Color32::from_black_alpha(28));
    }
    if let Some(rect) = r.rect(id) {
        crate::icons::paint(ui.painter(), rect, icon, pal.accent_text);
    }
    r.response
}

/// A round gray button holding a short word or mark ("?").
pub fn round_text_button(ui: &mut egui::Ui, text: &str) -> Response {
    let t = theme::tones(look(ui));
    let pal = theme::palette(look(ui));
    let (rect, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
    named(&resp, egui::WidgetType::Button, None, text);
    let fill = if resp.is_pointer_button_down_on() { t.button_press } else if resp.hovered() { t.button_hover } else { t.button };
    ui.painter().circle_filled(rect.center(), 18.0, fill);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::new(16.0, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())), pal.text);
    resp
}

/// The background of a picture tile (a project kind, a border, a look):
/// gray, a shade darker on hover, and ringed in the text color when it's
/// the chosen one, like the chosen toggles.
pub fn chosen_tile(ui: &egui::Ui, rect: egui::Rect, radius: f32, on: bool, hovered: bool) {
    let t = theme::tones(look(ui));
    ui.painter().rect_filled(rect, radius, if hovered { t.button_hover } else { t.button });
    if on {
        ui.painter().rect_stroke(rect, radius, egui::Stroke::new(2.5, ui.visuals().text_color()), egui::StrokeKind::Inside);
    }
}

/// A row in a window's side navigation (Settings, Pictures, Photo Editor):
/// an icon and a name, filled in the text color when chosen.
pub fn nav_item(ui: &mut egui::Ui, icon: crate::icons::Icon, name: &str, on: bool) -> Response {
    let pal = theme::palette(look(ui));
    let t = theme::tones(look(ui));
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
    named(&resp, egui::WidgetType::Tab, Some(on), name);
    let fill = if on {
        if resp.hovered() { theme::mix(pal.text, pal.panel, 0.12) } else { pal.text }
    } else if resp.hovered() {
        t.button
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(r, CornerRadius::same(12), fill);
    let ink = if on { pal.panel } else { pal.text };
    let icon_r = Rect::from_center_size(r.left_center() + vec2(24.0, 0.0), vec2(22.0, 22.0));
    crate::icons::paint(ui.painter(), icon_r, icon, ink);
    let font = if on { egui::FontId::new(15.5, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())) } else { egui::FontId::proportional(15.5) };
    ui.painter().text(r.left_center() + vec2(46.0, 0.0), egui::Align2::LEFT_CENTER, name, font, ink);
    ui.add_space(2.0);
    resp
}

/// A heading inside a window, for one step or group ("Paper", "Start with").
pub fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(16.0).bold());
    ui.add_space(4.0);
}

/// A window's bottom bar: a fine line, then `left` (quiet extras such as
/// Save as PDF), and at the right Cancel and the main button. For windows
/// that can be resized: call it before the window's other panels so it
/// keeps its place at the bottom. (Windows that size themselves to what's
/// in them use `footer_end` instead.) Returns (main clicked, cancel clicked).
pub fn footer(ui: &mut egui::Ui, id: &str, main: &str, main_enabled: bool, cancel: Option<&str>, left: impl FnOnce(&mut egui::Ui)) -> (bool, bool) {
    egui::Panel::bottom(egui::Id::new(("footer", id)))
        .resizable(false)
        .show_separator_line(true)
        .frame(egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 0, top: 12, bottom: 0 }))
        .show(ui, |ui| footer_row(ui, main, main_enabled, cancel, left))
        .inner
}

/// The same bar as `footer`, drawn where it's called: last thing in a
/// window that sizes itself to what's in it.
pub fn footer_end(ui: &mut egui::Ui, main: &str, main_enabled: bool, cancel: Option<&str>, left: impl FnOnce(&mut egui::Ui)) -> (bool, bool) {
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);
    footer_row(ui, main, main_enabled, cancel, left)
}

fn footer_row(ui: &mut egui::Ui, main: &str, main_enabled: bool, cancel: Option<&str>, left: impl FnOnce(&mut egui::Ui)) -> (bool, bool) {
    let mut out = (false, false);
    let mut left = Some(left);
    if crate::phone::narrow(ui) {
        // What's on the left gets a line of its own, if there's anything.
        let mut line = ui.new_child(egui::UiBuilder::new().max_rect(ui.available_rect_before_wrap()).layout(egui::Layout::left_to_right(egui::Align::TOP)));
        if let Some(f) = left.take() {
            f(&mut line);
        }
        let used = line.min_rect();
        if used.width() > 2.0 {
            ui.allocate_rect(used, Sense::hover());
            ui.add_space(8.0);
        }
    }
    ui.horizontal(|ui| {
        if let Some(f) = left.take() {
            f(ui);
        }
        // At least as wide as its buttons: in a window too narrow for the
        // whole bar they'd run over what's on the left. This way the
        // window grows to fit instead.
        let gap = ui.spacing().item_spacing.x;
        let need = button_width(ui, main, true, false).max(96.0) + cancel.map_or(0.0, |c| button_width(ui, c, false, false).max(80.0) + gap);
        let size = vec2(ui.available_width().max(need), 36.0);
        ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            out.0 = ui.add_enabled_ui(main_enabled, |ui| primary(ui, main)).inner.clicked();
            if let Some(c) = cancel {
                out.1 = tertiary(ui, c).clicked();
            }
        });
    });
    out
}

/// A big choice in a short question (what to do with a dropped picture,
/// how to start): an icon in a soft circle, a bold title and a line under
/// it, on a gray card that darkens on hover.
pub fn choice_card(ui: &mut egui::Ui, icon: crate::icons::Icon, title: &str, sub: &str) -> Response {
    let pal = theme::palette(look(ui));
    let t = theme::tones(look(ui));
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 68.0), Sense::click());
    named(&resp, egui::WidgetType::Button, None, title);
    let fill = if resp.is_pointer_button_down_on() { t.button_press } else if resp.hovered() { t.button_hover } else { t.button };
    ui.painter().rect_filled(r, CornerRadius::same(theme::RADIUS_CARD), fill);
    let c = r.left_center() + vec2(34.0, 0.0);
    ui.painter().circle_filled(c, 20.0, pal.panel);
    crate::icons::paint(ui.painter(), Rect::from_center_size(c, vec2(22.0, 22.0)), icon, pal.text);
    let bold = egui::FontId::new(15.5, egui::FontFamily::Name(crate::fonts::UI_BOLD.into()));
    ui.painter().text(r.left_center() + vec2(66.0, -10.0), egui::Align2::LEFT_CENTER, title, bold, pal.text);
    let mut job = egui::text::LayoutJob::simple_singleline(sub.to_string(), egui::FontId::proportional(13.0), pal.muted);
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 104.0);
    let g = ui.painter().layout_job(job);
    ui.painter().galley(r.left_center() + vec2(66.0, 11.0 - g.size().y / 2.0), g, pal.muted);
    crate::icons::paint(ui.painter(), Rect::from_center_size(r.right_center() - vec2(22.0, 0.0), vec2(18.0, 18.0)), crate::icons::Icon::ChevronRight, pal.muted);
    ui.add_space(4.0);
    resp
}

/// A button that destroys something (Delete): red with white words.
pub fn danger(ui: &mut egui::Ui, text: &str) -> Response {
    let red = Color32::from_rgb(0xC4, 0x2B, 0x1C);
    let b = egui::Button::new(RichText::new(text).bold().color(Color32::WHITE)).fill(red).corner_radius(CornerRadius::same(18)).min_size(vec2(96.0, 36.0));
    let r = ui.add(b);
    if r.hovered() && r.enabled() {
        ui.painter().rect_filled(r.rect, CornerRadius::same(18), Color32::from_black_alpha(28));
    }
    r
}
