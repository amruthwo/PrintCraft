//! A small sample sign used for the check picture and as a demo.

use crate::kinds::Kind;
use crate::model::*;

pub fn poster() -> Project {
    let mut p = Project::new(Kind::Sign, false);
    let mut add = |p: &mut Project, frame: Frame, content: Content, f: &dyn Fn(&mut Item)| {
        let id = p.fresh_id();
        let mut it = Item::new(id, frame, content);
        f(&mut it);
        p.panels[0].items.push(it);
    };
    p.panels[0].background = Rgba::hex("#fffaf0");
    add(&mut p, Frame::new(0.3, 0.3, 7.9, 10.4), Content::Border { style: 2 }, &|i| {
        i.stroke = Rgba::hex("#2f6fb0");
        i.fill = Rgba::hex("#f2b631");
    });
    add(&mut p, Frame::new(2.6, 1.3, 3.3, 3.3), Content::Shape { outline: Outline::Burst }, &|i| {
        i.fill = Rgba::hex("#f9d36b");
        i.stroke = Rgba::hex("#e08a1e");
        i.stroke_pt = 2.0;
    });
    let look = TextLook { color: Rgba::hex("#d1495b"), bold: true, align: Align::Center, ..Default::default() };
    add(
        &mut p,
        Frame::new(0.9, 4.6, 6.7, 1.9),
        Content::Headline { text: "Spring Bake Sale".into(), look, flair: Flair::BlendDown, warp: Warp::ArchUp, second: Rgba::hex("#7b2cbf"), outline: Rgba::hex("#3a1450"), stretch: false, bend: 1.0, bulge: 0.0 },
        &|_| {},
    );
    let body = TextLook { size: 20.0, align: Align::Center, color: Rgba::hex("#2b2d42"), ..Default::default() };
    add(
        &mut p,
        Frame::new(1.4, 6.8, 5.7, 1.6),
        Content::Text { text: "Saturday, 10 am to 2 pm\nCommunity Hall\nPies, cookies and fresh bread".into(), look: body, shape: None, fit: false, runs: Vec::new() },
        &|_| {},
    );
    for (x, c) in [(1.0, "#ef476f"), (6.6, "#06d6a0")] {
        add(&mut p, Frame::new(x, 8.9, 0.9, 0.9), Content::Shape { outline: Outline::Heart }, &move |i| {
            i.fill = Rgba::hex(c);
            i.shadow = Some(Shadow { softness: 0.5, ..Shadow::new(Rgba(0, 0, 0, 90)) });
        });
    }
    let small = TextLook { size: 14.0, italic: true, align: Align::Center, valign: VAlign::Middle, ..Default::default() };
    add(&mut p, Frame::new(2.4, 8.7, 3.7, 1.3), Content::Text { text: "Everyone welcome! Bring a friend".into(), look: small, shape: Some(Outline::Balloon), fit: true, runs: Vec::new() }, &|i| {
        i.fill = Rgba::WHITE;
        i.stroke = Rgba::hex("#2b2d42");
        i.stroke_pt = 1.5;
    });
    // Two guidelines from the rulers, to show they're there (they never print).
    p.panels[0].guides = vec![Guide { vertical: true, at: 4.25 }, Guide { vertical: false, at: 4.5 }];
    p
}

/// Text boxes with each kind of paragraph setting, for checking by eye.
pub fn paragraphs() -> Project {
    use crate::paragraph::Para;
    let mut p = Project::new(Kind::Sign, false);
    let words = "Bring your favorite cookies, pies or bread to share, and stay for the music.";
    let mut add = |x: f32, y: f32, h: f32, align: Align, text: String, paras: Vec<Para>| {
        let id = p.fresh_id();
        let mut look = TextLook { size: 13.0, align, ..Default::default() };
        look.set_paras(paras);
        let mut it = Item::new(id, Frame::new(x, y, 3.6, h), Content::Text { text, look, shape: None, fit: false, runs: Vec::new() });
        it.stroke = Rgba::hex("#2a9d8f");
        it.stroke_pt = 1.0;
        p.panels[0].items.push(it);
    };
    let plain = Para::default();
    let mixed = vec![plain, Para { line: 1.5, before: 12.0, after: 12.0, left: 0.3, right: 0.3, ..plain }, Para { first: 0.3, ..plain }, Para { first: -0.3, line: 1.15, before: 8.0, ..plain }];
    add(0.5, 0.5, 5.0, Align::Left, format!("PLAIN. {words}\nSPACED AND INDENTED. {words}\nFIRST LINE. {words}\nHANGING. {words}"), mixed);
    for (k, line) in [1.0, 1.15, 1.35, 2.0].into_iter().enumerate() {
        add(4.4, 0.5 + 1.25 * k as f32, 1.2, Align::Left, format!("{line:.2}: {words}"), vec![Para { line, ..plain }]);
    }
    for (k, align) in [Align::Center, Align::Right, Align::Justify].into_iter().enumerate() {
        add([0.5, 4.4, 0.5][k], [6.0, 6.0, 8.2][k], 2.0, align, format!("{words}\n{words}"), vec![Para { line: 1.35, after: 10.0, left: 0.4, right: 0.2, first: 0.4, ..plain }]);
    }
    p
}

/// A folded card with words on several pages, for trying the every-page view.
pub fn card() -> Project {
    let mut p = Project::new(Kind::CardQuarter, false);
    let n = p.panels.len();
    for (k, words) in ["Happy Birthday!", "Wishing you a wonderful year", "Made with love"].iter().enumerate().take(n) {
        let id = p.fresh_id();
        let look = TextLook { size: 26.0, bold: k == 0, align: Align::Center, valign: VAlign::Middle, color: Rgba::hex("#d1495b"), ..Default::default() };
        let (w, h) = (p.width, p.height);
        p.panels[k].items.push(Item::new(id, Frame::new(0.4, h * 0.35, w - 0.8, h * 0.3), Content::Text { text: (*words).into(), look, shape: None, fit: false, runs: Vec::new() }));
    }
    p.panels[0].background = Rgba::hex("#fff4e8");
    p.panels[0].guides = vec![Guide { vertical: true, at: p.width / 2.0 }];
    p
}

/// A made-up photo (sky, sun, hills and two balls) for checking the Photo
/// Editor's look: see `PRINTCRAFT_OPEN=photo` in docs/DEVELOPING.md.
pub fn test_photo() -> Vec<u8> {
    let (w, h) = (600u32, 400u32);
    let img = image::RgbaImage::from_fn(w, h, |x, y| {
        let (fx, fy) = (x as f32, y as f32);
        let ball = |cx: f32, cy: f32, r: f32| (fx - cx).hypot(fy - cy) < r;
        let c: [u8; 3] = if ball(200.0, 285.0, 58.0) {
            [214, 52, 64]
        } else if ball(392.0, 300.0, 42.0) {
            [52, 102, 214]
        } else if ball(480.0, 88.0, 46.0) {
            [250, 206, 60]
        } else if fy > 250.0 + 30.0 * (fx / 90.0).sin() {
            [72, 160 - (fy as u32 / 8) as u8, 82]
        } else {
            let t = fy / 260.0;
            [(150.0 + 80.0 * t) as u8, (200.0 + 40.0 * t) as u8, 245]
        };
        image::Rgba([c[0], c[1], c[2], 255])
    });
    crate::photo::to_png(&image::DynamicImage::ImageRgba8(img))
}

/// Gradients and tables, for checking how they draw
/// (PRINTCRAFT_SAMPLE=blends).
pub fn blends() -> Project {
    use crate::gradient::{Gradient, READY, Style};
    let mut p = Project::new(Kind::Sign, false);
    let mut add = |p: &mut Project, frame: Frame, content: Content, f: &dyn Fn(&mut Item)| {
        let id = p.fresh_id();
        let mut it = Item::new(id, frame, content);
        f(&mut it);
        p.panels[0].items.push(it);
    };
    let ready = |k: usize, style: Style, angle: f32| {
        let mut g = Gradient::of(&READY[k].1.iter().map(|c| Rgba::hex(c)).collect::<Vec<_>>());
        g.set_style(style);
        g.angle = angle;
        g
    };
    let mut paper = Gradient::of(&["#fff6e0", "#e3f2fb", "#fdebf0", "#eefae6"].map(Rgba::hex));
    paper.set_style(Style::Corners);
    p.panels[0].blend = Some(paper);
    let look = TextLook { family: crate::fonts::SCRIPT_FAMILY.into(), align: Align::Center, ..Default::default() };
    add(&mut p, Frame::new(0.5, 0.3, 7.5, 1.4), Content::Headline { text: "Summer Fair".into(), look, flair: Flair::Plain, warp: Warp::Straight, second: Rgba::NONE, outline: Rgba::NONE, stretch: false, bend: 1.0, bulge: 0.0 }, &|i| i.blend = Some(ready(9, Style::Straight, 0.0)));
    for (k, (outline, g)) in [(Outline::Rounded, ready(5, Style::Straight, 90.0)), (Outline::Star, ready(7, Style::Straight, 45.0)), (Outline::Ellipse, ready(0, Style::Round, 0.0)), (Outline::Heart, ready(10, Style::Corners, 0.0))].into_iter().enumerate() {
        add(&mut p, Frame::new(0.5 + 1.9 * k as f32, 1.9, 1.75, 1.75), Content::Shape { outline }, &move |i| i.blend = Some(g.clone()));
    }
    let words = TextLook { size: 16.0, align: Align::Center, valign: VAlign::Middle, ..Default::default() };
    add(&mut p, Frame::new(0.5, 3.9, 7.5, 0.7), Content::Text { text: "A text box can have one too".into(), look: words, shape: None, fit: false, runs: Vec::new() }, &|i| i.blend = Some(ready(3, Style::Straight, 0.0)));
    let table = |rows: &[&[&str]]| {
        let mut t = crate::table::Table::new(rows.len(), rows[0].len(), TextLook { size: 13.0, valign: VAlign::Middle, ..Default::default() });
        for (c, w) in t.cells.iter_mut().zip(rows.iter().flat_map(|r| r.iter())) {
            c.text = w.to_string();
        }
        t
    };
    let mut prices = table(&[&["Baked goods", "Each", "Dozen"], &["Chocolate chip cookies", "$1.00", "$10.00"], &["Blueberry muffins", "$2.50", "$25.00"], &["Cinnamon rolls", "$3.00", "$30.00"], &["Whole pies: ask at the table", "", ""]]);
    prices.cols = vec![2.4, 1.0, 1.0];
    prices.merge((4, 0, 4, 2));
    for i in 0..prices.cells.len() {
        if prices.place(i).1 > 0 {
            prices.cells[i].look.align = Align::Right;
        }
    }
    prices.cells[12].look.align = Align::Center;
    prices.cells[12].look.italic = true;
    add(&mut p, Frame::new(0.5, 4.9, 7.5, 2.0), Content::Table(Box::new(prices)), &|i| crate::table::dress(i, 3, Rgba::hex("#2f6fb0")));
    let mut times = table(&[&["Morning", "9:00", "Doors open"], &["", "10:30", "Face painting"], &["Afternoon", "1:00", "Pie contest"], &["", "3:00", "Raffle"]]);
    times.merge((0, 0, 1, 0));
    times.merge((2, 0, 3, 0));
    add(&mut p, Frame::new(0.5, 7.2, 3.6, 1.7), Content::Table(Box::new(times.clone())), &|i| {
        crate::table::dress(i, 0, Rgba::BLACK);
        i.line_style = 1;
    });
    add(&mut p, Frame::new(4.4, 7.2, 3.6, 1.7), Content::Table(Box::new(times)), &|i| crate::table::dress(i, 4, Rgba::hex("#c2427f")));
    for k in 0..READY.len() {
        let g = ready(k, Style::Straight, 0.0);
        add(&mut p, Frame::new(0.5 + 1.27 * (k % 6) as f32, 9.2 + 0.75 * (k / 6) as f32, 1.15, 0.6), Content::Shape { outline: Outline::Rounded }, &move |i| i.blend = Some(g.clone()));
    }
    p
}

/// Every line style on shapes, a script headline with an outline, and every
/// flourish: for checking how they draw (PRINTCRAFT_SAMPLE=lines).
pub fn lines() -> Project {
    let mut p = Project::new(Kind::Sign, false);
    let mut add = |p: &mut Project, frame: Frame, content: Content, f: &dyn Fn(&mut Item)| {
        let id = p.fresh_id();
        let mut it = Item::new(id, frame, content);
        f(&mut it);
        p.panels[0].items.push(it);
    };
    for i in 0..9u8 {
        let (x, y) = (0.4 + (i % 3) as f32 * 2.7, 0.4 + (i / 3) as f32 * 1.25);
        add(&mut p, Frame::new(x, y, 2.3, 0.95), Content::Shape { outline: Outline::Rounded }, &move |it| {
            it.fill = Rgba::hex("#eef4fb");
            it.stroke = Rgba::hex("#2f6fb0");
            it.stroke_pt = 2.5;
            it.line_style = i;
        });
    }
    add(&mut p, Frame::new(0.6, 4.3, 7.3, 0.3), Content::Line, &|it| {
        it.stroke = Rgba::hex("#d1495b");
        it.stroke_pt = 3.0;
        it.line_style = 6;
    });
    let look = TextLook { color: Rgba::hex("#e8743b"), family: crate::fonts::SCRIPT_FAMILY.into(), align: Align::Center, ..Default::default() };
    add(&mut p, Frame::new(0.5, 4.7, 7.5, 1.5), Content::Headline { text: "Headline".into(), look, flair: Flair::BlendDown, warp: Warp::Wave, second: Rgba::hex("#d1495b"), outline: Rgba::hex("#111111"), stretch: false, bend: 1.0, bulge: 0.0 }, &|_| {});
    for i in 0..12u8 {
        let (x, y) = (0.4 + (i % 2) as f32 * 4.0, 6.4 + (i / 2) as f32 * 0.75);
        add(&mut p, Frame::new(x, y, 3.6, 0.6), Content::Ornament { style: i }, &|it| {
            it.stroke = Rgba::hex("#333333");
            it.fill = Rgba::hex("#c9a227");
            it.stroke_pt = 2.0;
        });
    }
    p
}

#[cfg(test)]
mod tests {
    /// Gradients and tables come back from a saved file as they were.
    #[test]
    fn blends_and_tables_save_and_open() {
        let p = super::blends();
        let again = crate::model::Project::from_json(p.to_json().unwrap().as_ref()).unwrap();
        assert!(p == again);
        // Projects without them are saved as before.
        let json = super::poster().to_json().unwrap();
        assert!(!String::from_utf8_lossy(json.as_ref()).contains("\"blend\""));
    }
}
