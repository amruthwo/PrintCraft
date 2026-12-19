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
        if ui
            .add_enabled(
                *value > min,
                egui::Button::new(RichText::new("−").bold()).min_size(vec2(28.0, 26.0)),
            )
            .on_hover_text("One less")
            .clicked()
        {
            *value -= 1;
        }
        number(ui, value, min..=max, 1.0, |d| d.speed(0.2))
            .on_hover_text("Type a number, drag left and right, or scroll");
        if ui
            .add_enabled(
                *value < max,
                egui::Button::new(RichText::new("+").bold()).min_size(vec2(28.0, 26.0)),
            )
            .on_hover_text("One more")
            .clicked()
        {
            *value += 1;
        }
    });
    *value != before
}

/// A slider that also follows the mouse wheel or trackpad while the pointer
/// is over it, and the arrow keys once it has been clicked.
/// `style` adds the usual touches: `|s| s.text("Size").suffix(" pt")`.
pub fn slider<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    style: impl FnOnce(egui::Slider<'_>) -> egui::Slider<'_>,
) -> egui::Response {
    slider_on(ui, value, range, false, style)
}

/// The same, for a range where each step multiplies (sizes from ¼× to 4×).
pub fn slider_log<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    style: impl FnOnce(egui::Slider<'_>) -> egui::Slider<'_>,
) -> egui::Response {
    slider_on(ui, value, range, true, style)
}

fn slider_on<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    log: bool,
    style: impl FnOnce(egui::Slider<'_>) -> egui::Slider<'_>,
) -> egui::Response {
    let (lo, hi) = (range.start().to_f64(), range.end().to_f64());
    // A grey track (egui uses the box colour, white, which vanishes on
    // white), filled with the accent up to the handle.
    let mut resp = ui
        .scope(|ui| {
            let t = theme::tones(look(ui));
            ui.visuals_mut().widgets.inactive.bg_fill = t.button_press;
            ui.add(style(
                egui::Slider::new(value, range)
                    .trailing_fill(true)
                    .logarithmic(log)
                    .handle_shape(egui::style::HandleShape::Circle),
            ))
        })
        .inner;
    if resp.clicked() || resp.drag_started() {
        resp.request_focus();
    }
    let step = if N::INTEGRAL {
        ((hi - lo) / 50.0).round().max(1.0)
    } else {
        (hi - lo) / 50.0
    };
    let steps = wheel_steps(ui, &resp);
    if steps != 0.0 {
        let v = (value.to_f64() + steps * step).clamp(lo, hi);
        if v != value.to_f64() {
            *value = N::from_f64(v);
            resp.mark_changed();
        }
    }
    // Gestalt's handle: white with a soft shadow, over egui's where it sits.
    let thickness = ui
        .text_style_height(&egui::TextStyle::Body)
        .max(ui.spacing().interact_size.y);
    let rail = egui::Rect::from_min_size(
        resp.rect.left_top(),
        vec2(ui.spacing().slider_width, thickness),
    );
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
    p.circle_filled(
        c + vec2(0.0, 1.5),
        radius + 1.0,
        egui::Color32::from_black_alpha(if look(ui) == Look::Light { 45 } else { 110 }),
    );
    p.circle_filled(c, radius, egui::Color32::WHITE);
    p.circle_stroke(
        c,
        radius,
        egui::Stroke::new(
            1.0,
            if resp.hovered() || resp.dragged() {
                t.edge_hover
            } else {
                t.edge
            },
        ),
    );
    resp
}

/// One choice of several: egui's radio button, with Gestalt's chosen look
/// (a thick accent ring round a white middle).
pub fn radio_value<V: PartialEq>(
    ui: &mut egui::Ui,
    current: &mut V,
    value: V,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    let chosen = *current == value;
    let resp = ui.radio_value(current, value, text.into());
    if chosen || resp.clicked() {
        let pal = theme::palette(look(ui));
        let size = ui.spacing().icon_width;
        let c = egui::pos2(resp.rect.left() + size / 2.0, resp.rect.center().y);
        let r = size / 2.0 + 1.0;
        let p = ui.painter();
        p.circle_filled(
            c,
            r,
            if resp.enabled() {
                pal.accent
            } else {
                pal.muted
            },
        );
        p.circle_filled(c, r * 0.42, egui::Color32::WHITE);
    }
    resp
}

/// A check box, filled with the accent and a white tick when ticked
/// (egui's own underneath, so keys and screen readers work as usual).
pub fn check(
    ui: &mut egui::Ui,
    checked: &mut bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    let resp = ui.checkbox(&mut *checked, text.into());
    if *checked {
        let pal = theme::palette(look(ui));
        let size = ui.spacing().icon_width;
        let bx = egui::Rect::from_center_size(
            egui::pos2(resp.rect.left() + size / 2.0, resp.rect.center().y),
            vec2(size, size),
        )
        .expand(1.0);
        let fill = if resp.enabled() {
            pal.accent
        } else {
            pal.muted
        };
        let p = ui.painter();
        p.rect_filled(bx, egui::CornerRadius::same(4), fill);
        let tick = [
            egui::pos2(
                bx.left() + bx.width() * 0.24,
                bx.center().y + bx.height() * 0.02,
            ),
            egui::pos2(
                bx.left() + bx.width() * 0.43,
                bx.bottom() - bx.height() * 0.27,
            ),
            egui::pos2(
                bx.right() - bx.width() * 0.22,
                bx.top() + bx.height() * 0.27,
            ),
        ];
        p.add(egui::Shape::line(
            tick.to_vec(),
            egui::Stroke::new(2.0, pal.accent_text),
        ));
    }
    resp
}

/// A number box (drag left and right, or type) that also follows the
/// mouse wheel or trackpad while the pointer is over it.
pub fn number<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    step: f64,
    style: impl FnOnce(egui::DragValue<'_>) -> egui::DragValue<'_>,
) -> egui::Response {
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
                egui::Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } if !modifiers.command => {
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
    ui.ctx()
        .input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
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
// The component kit (Gestalt style). Plain `ui.button` is the everyday grey
// button; these cover the rest. All colours come from theme.rs, so they
// follow light/dark and the accent.

use crate::theme::{self, Look};
use egui::{Color32, CornerRadius, Rect, Response, Sense, Stroke, Vec2};

fn look(ui: &egui::Ui) -> Look {
    if ui.visuals().dark_mode {
        Look::Dark
    } else {
        Look::Light
    }
}

/// The one button that matters most in a window (OK, Print, Add): filled
/// with the accent.
pub fn primary(ui: &mut egui::Ui, text: &str) -> Response {
    let pal = theme::palette(look(ui));
    let b = egui::Button::new(RichText::new(text).bold().color(pal.accent_text))
        .fill(pal.accent)
        .corner_radius(CornerRadius::same(theme::RADIUS))
        .min_size(vec2(0.0, 32.0));
    let r = ui.add(b);
    if r.hovered() && r.enabled() {
        // a touch darker on hover
        ui.painter().rect_filled(
            r.rect,
            CornerRadius::same(theme::RADIUS),
            Color32::from_black_alpha(28),
        );
    }
    r
}

/// A quiet button: text only, with a grey wash on hover (Cancel, Skip).
pub fn tertiary(ui: &mut egui::Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(text)
            .frame_when_inactive(false)
            .min_size(vec2(0.0, 32.0)),
    )
}

/// A round icon button with a grey wash on hover, and the accent when `on`.
pub fn icon_button(ui: &mut egui::Ui, icon: crate::icons::Icon, on: bool, tip: &str) -> Response {
    let pal = theme::palette(look(ui));
    let t = theme::tones(look(ui));
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
    let fill = if on {
        pal.section_open
    } else if resp.is_pointer_button_down_on() {
        t.button_press
    } else if resp.hovered() {
        t.button_hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(theme::RADIUS), fill);
    crate::icons::paint(
        ui.painter(),
        rect.shrink(7.0),
        icon,
        if on { pal.accent } else { pal.text },
    );
    resp.on_hover_text(tip)
}

/// One choice out of a few, side by side in a grey track; the chosen one
/// is a raised white pill (Gestalt's segmented control).
pub fn segmented(ui: &mut egui::Ui, value: &mut usize, choices: &[&str]) -> bool {
    let pal = theme::palette(look(ui));
    let t = theme::tones(look(ui));
    let font = egui::FontId::proportional(14.0);
    let widths: Vec<f32> = choices
        .iter()
        .map(|c| {
            ui.fonts_mut(|f| {
                f.layout_no_wrap(c.to_string(), font.clone(), pal.text)
                    .size()
                    .x
            }) + 28.0
        })
        .collect();
    let total = widths.iter().sum::<f32>() + 6.0;
    let (track, _) = ui.allocate_exact_size(vec2(total, 34.0), Sense::hover());
    ui.painter()
        .rect_filled(track, CornerRadius::same(theme::RADIUS + 2), t.button);
    let mut x = track.left() + 3.0;
    let mut changed = false;
    for (i, (c, w)) in choices.iter().zip(&widths).enumerate() {
        let r = Rect::from_min_size(egui::pos2(x, track.top() + 3.0), vec2(*w, 28.0));
        let resp = ui.interact(r, ui.scope_id().with(("seg", c)), Sense::click());
        if i == *value {
            ui.painter().rect_filled(
                r.translate(vec2(0.0, 1.0)),
                CornerRadius::same(theme::RADIUS),
                Color32::from_black_alpha(18),
            );
            ui.painter()
                .rect_filled(r, CornerRadius::same(theme::RADIUS), t.field);
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(r, CornerRadius::same(theme::RADIUS), t.button_hover);
        }
        let ink = if i == *value { pal.text } else { pal.muted };
        ui.painter().text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            *c,
            font.clone(),
            ink,
        );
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
    let w = ui.fonts_mut(|f| {
        f.layout_no_wrap(text.to_string(), font.clone(), pal.text)
            .size()
            .x
    }) + 26.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
    let (fill, ink) = if on {
        (pal.accent, pal.accent_text)
    } else if resp.hovered() {
        (t.button_hover, pal.text)
    } else {
        (t.button, pal.text)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(15), fill);
    ui.painter()
        .text(rect.center(), egui::Align2::CENTER_CENTER, text, font, ink);
    resp
}

/// An on/off switch, for settings that take effect at once.
pub fn switch(ui: &mut egui::Ui, on: &mut bool, label: &str) -> Response {
    let pal = theme::palette(look(ui));
    let t = theme::tones(look(ui));
    let resp = ui
        .horizontal(|ui| {
            let (rect, mut resp) = ui.allocate_exact_size(vec2(44.0, 24.0), Sense::click());
            let k = ui.ctx().animate_bool(resp.id, *on);
            let track = if *on { pal.accent } else { t.button_press };
            ui.painter()
                .rect_filled(rect, CornerRadius::same(12), track);
            let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, k);
            ui.painter()
                .circle_filled(egui::pos2(x, rect.center().y), 9.0, Color32::WHITE);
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

/// A rounded search box with a magnifier.
pub fn search(ui: &mut egui::Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let pal = theme::palette(look(ui));
    let r = ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .desired_width(width - 36.0)
            .margin(egui::Margin {
                left: 32,
                right: 10,
                top: 6,
                bottom: 6,
            }),
    );
    let glass =
        egui::Rect::from_center_size(r.rect.left_center() + vec2(17.0, 0.0), Vec2::splat(14.0));
    ui.painter().circle_stroke(
        glass.center() - vec2(1.5, 1.5),
        5.0,
        Stroke::new(1.6, pal.muted),
    );
    ui.painter().line_segment(
        [
            glass.center() + vec2(2.0, 2.0),
            glass.center() + vec2(6.0, 6.0),
        ],
        Stroke::new(1.8, pal.muted),
    );
    r
}

/// A colour to pick: a round swatch, ringed when chosen.
pub fn swatch(ui: &mut egui::Ui, colour: Color32, on: bool, tip: &str) -> Response {
    let pal = theme::palette(look(ui));
    let t = theme::tones(look(ui));
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    let c = rect.center();
    if on {
        ui.painter()
            .circle_stroke(c, 13.5, Stroke::new(2.0, pal.text));
    } else if resp.hovered() {
        ui.painter()
            .circle_stroke(c, 13.5, Stroke::new(2.0, t.edge));
    }
    ui.painter().circle_filled(c, 10.5, colour);
    // an edge, so white shows on light and black on dark
    ui.painter()
        .circle_stroke(c, 10.5, Stroke::new(1.0, t.edge));
    resp.on_hover_text(tip)
}

/// A small label pill ("New", "2 pages").
pub fn badge(ui: &mut egui::Ui, text: &str) -> Response {
    let pal = theme::palette(look(ui));
    let font = egui::FontId::proportional(12.0);
    let w = ui.fonts_mut(|f| {
        f.layout_no_wrap(text.to_string(), font.clone(), pal.text)
            .size()
            .x
    }) + 14.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(10), pal.section_open);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font,
        pal.accent,
    );
    resp
}

/// One setting or group: a title, a line saying what it does, then its
/// controls, on a softly outlined card.
pub fn card(ui: &mut egui::Ui, title: &str, about: &str, add: impl FnOnce(&mut egui::Ui)) {
    let t = theme::tones(look(ui));
    let fill = ui.visuals().window_fill;
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, t.line))
        .corner_radius(CornerRadius::same(theme::RADIUS_CARD))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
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

/// A small grey note under a control.
pub fn hint(ui: &mut egui::Ui, text: &str) {
    ui.add_space(2.0);
    ui.label(
        RichText::new(text)
            .color(theme::palette(look(ui)).muted)
            .size(12.0),
    );
}

/// A sidebar section bar: a coloured badge with its icon, the title, and a
/// chevron; when open, tinted with the accent and marked with a bar.
pub fn section_bar(
    ui: &mut egui::Ui,
    icon: crate::icons::Icon,
    hue: Color32,
    title: &str,
    open: bool,
) -> Response {
    let pal = theme::palette(look(ui));
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let fill = if open {
        pal.section_open
    } else if resp.hovered() {
        pal.section_open.gamma_multiply(0.6)
    } else {
        pal.section
    };
    ui.painter().rect_filled(rect, CornerRadius::same(12), fill);
    if open {
        let bar = Rect::from_min_size(
            rect.left_top() + vec2(0.0, 8.0),
            vec2(4.0, rect.height() - 16.0),
        );
        ui.painter().rect_filled(bar, 2.0, pal.accent);
    }
    let badge = Rect::from_center_size(rect.left_center() + vec2(20.0, 0.0), vec2(28.0, 28.0));
    ui.painter().circle_filled(
        badge.center(),
        14.0,
        hue.gamma_multiply(if open { 1.0 } else { 0.3 }),
    );
    crate::icons::paint(
        ui.painter(),
        badge.shrink(5.0),
        icon,
        if open { Color32::WHITE } else { pal.text },
    );
    ui.painter().text(
        rect.left_center() + vec2(42.0, 0.0),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(14.5),
        pal.text,
    );
    ui.painter().text(
        rect.right_center() - vec2(12.0, 0.0),
        egui::Align2::CENTER_CENTER,
        if open { "▴" } else { "▾" },
        egui::FontId::proportional(14.0),
        pal.muted,
    );
    resp
}
