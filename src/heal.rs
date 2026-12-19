//! Touch Up: fills painted-over spots (a date stamp, a blemish, a stray
//! mark) from the picture around them.
//!
//! A patch-based fill, coarse to fine. At each size, every pixel of the
//! spot takes its color from the patches of untouched picture that best
//! match its surroundings. The matches are found with PatchMatch: random
//! guesses that spread to neighbors and are refined nearby. Each spot is
//! worked on inside a box around it, so the time follows the spot's size,
//! not the photo's.

use image::RgbaImage;

/// One brush stroke: points and brush radius as fractions of the original
/// (unturned, uncropped) photo; the radius is a fraction of its longer side.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub pts: Vec<(f32, f32)>,
    pub radius: f32,
}

/// Patch radius: patches are 7 × 7.
const R: i32 = 3;
/// Above this much work (patch pixels compared per pass), a size gets only
/// a quick pass, so very large spots on a full-size photo stay bounded.
const BUDGET: usize = 30_000_000;

type Px = [f32; 4];

/// Fill everything the strokes cover.
pub fn heal(img: &mut RgbaImage, strokes: &[Stroke]) {
    let (w, h) = img.dimensions();
    if strokes.is_empty() || w < 8 || h < 8 {
        return;
    }
    let mut hole = paint(w, h, strokes);
    for (x0, y0, x1, y1) in regions(&hole, w as i32, h as i32) {
        fill_region(img, &mut hole, x0, y0, x1, y1);
    }
}

/// Which pixels the strokes cover, one pixel wider to catch soft edges.
pub fn paint(w: u32, h: u32, strokes: &[Stroke]) -> Vec<bool> {
    let (wf, hf) = (w as f32, h as f32);
    let mut out = vec![false; (w * h) as usize];
    for s in strokes {
        let r = (s.radius * wf.max(hf)).max(1.5) + 1.0;
        let pts: Vec<(f32, f32)> = s.pts.iter().map(|p| (p.0 * wf, p.1 * hf)).collect();
        let segs: Vec<((f32, f32), (f32, f32))> = if pts.len() == 1 { vec![(pts[0], pts[0])] } else { pts.windows(2).map(|p| (p[0], p[1])).collect() };
        for (a, b) in segs {
            let (x0, x1) = ((a.0.min(b.0) - r).floor().max(0.0) as u32, (a.0.max(b.0) + r).ceil().min(wf - 1.0) as u32);
            let (y0, y1) = ((a.1.min(b.1) - r).floor().max(0.0) as u32, (a.1.max(b.1) + r).ceil().min(hf - 1.0) as u32);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len2 = dx * dx + dy * dy;
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let t = if len2 > 0.0 { (((px - a.0) * dx + (py - a.1) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                    let (qx, qy) = (a.0 + t * dx - px, a.1 + t * dy - py);
                    if qx * qx + qy * qy <= r * r {
                        out[(y * w + x) as usize] = true;
                    }
                }
            }
        }
    }
    out
}

/// A box around each separate spot, with room around it to borrow from.
fn regions(hole: &[bool], w: i32, h: i32) -> Vec<(i32, i32, i32, i32)> {
    let mut seen = vec![false; hole.len()];
    let mut out = Vec::new();
    for start in 0..hole.len() {
        if !hole[start] || seen[start] {
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(i) = stack.pop() {
            let (x, y) = (i as i32 % w, i as i32 / w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                if nx >= 0 && ny >= 0 && nx < w && ny < h {
                    let j = (ny * w + nx) as usize;
                    if hole[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        let extent = (x1 - x0).max(y1 - y0) + 1;
        let m = (extent * 3 / 4).max(6 * R + 4);
        out.push(((x0 - m).max(0), (y0 - m).max(0), (x1 + m).min(w - 1), (y1 + m).min(h - 1)));
    }
    out
}

/// A small, repeatable random number source, so the preview and the
/// finished picture are filled the same way.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// One size of the picture inside the box: colors, and which are the spot.
struct Level {
    w: i32,
    h: i32,
    px: Vec<Px>,
    hole: Vec<bool>,
}

fn half(l: &Level) -> Level {
    let (w, h) = ((l.w + 1) / 2, (l.h + 1) / 2);
    let mut px = vec![[0.0; 4]; (w * h) as usize];
    let mut hole = vec![false; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let (mut sum, mut n, mut any_hole) = ([0.0f32; 4], 0.0, false);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (sx, sy) = ((2 * x + dx).min(l.w - 1), (2 * y + dy).min(l.h - 1));
                let i = (sy * l.w + sx) as usize;
                if l.hole[i] {
                    any_hole = true;
                } else {
                    for c in 0..4 {
                        sum[c] += l.px[i][c];
                    }
                    n += 1.0;
                }
            }
            let i = (y * w + x) as usize;
            hole[i] = any_hole;
            if n > 0.0 {
                px[i] = sum.map(|v| v / n);
            }
        }
    }
    Level { w, h, px, hole }
}

/// First guess for the coarsest size: grow the spot's colors in from its
/// edge, each pixel the average of its filled neighbors.
fn grow_in(l: &mut Level) {
    let mut todo = l.hole.clone();
    loop {
        let mut next = Vec::new();
        for y in 0..l.h {
            for x in 0..l.w {
                let i = (y * l.w + x) as usize;
                if !todo[i] {
                    continue;
                }
                let (mut sum, mut n) = ([0.0f32; 4], 0.0);
                for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1), (x - 1, y - 1), (x + 1, y + 1), (x - 1, y + 1), (x + 1, y - 1)] {
                    if nx >= 0 && ny >= 0 && nx < l.w && ny < l.h {
                        let j = (ny * l.w + nx) as usize;
                        if !todo[j] {
                            for c in 0..4 {
                                sum[c] += l.px[j][c];
                            }
                            n += 1.0;
                        }
                    }
                }
                if n > 0.0 {
                    next.push((i, sum.map(|v| v / n)));
                }
            }
        }
        if next.is_empty() {
            return;
        }
        for (i, v) in next {
            l.px[i] = v;
            todo[i] = false;
        }
    }
}

fn fill_region(img: &mut RgbaImage, hole: &mut [bool], x0: i32, y0: i32, x1: i32, y1: i32) {
    let iw = img.width() as i32;
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    if w < 2 * R + 2 || h < 2 * R + 2 {
        return;
    }
    let mut px = Vec::with_capacity((w * h) as usize);
    let mut sub_hole = Vec::with_capacity((w * h) as usize);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let p = img.get_pixel(x as u32, y as u32).0;
            px.push(p.map(|v| v as f32));
            sub_hole.push(hole[(y * iw + x) as usize]);
        }
    }
    // Every pixel of the spot must have untouched picture to borrow from.
    if sub_hole.iter().all(|&b| b) {
        return;
    }
    let mut levels = vec![Level { w, h, px, hole: sub_hole }];
    loop {
        let l = levels.last().unwrap();
        let (mut hx0, mut hy0, mut hx1, mut hy1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for (i, _) in l.hole.iter().enumerate().filter(|(_, b)| **b) {
            let (x, y) = (i as i32 % l.w, i as i32 / l.w);
            (hx0, hy0, hx1, hy1) = (hx0.min(x), hy0.min(y), hx1.max(x), hy1.max(y));
        }
        let extent = (hx1 - hx0).max(hy1 - hy0) + 1;
        if levels.len() >= 8 || extent <= 2 * R || (l.w + 1) / 2 < 6 * R || (l.h + 1) / 2 < 6 * R {
            break;
        }
        let next = half(l);
        if next.hole.iter().all(|&b| b) {
            break;
        }
        levels.push(next);
    }

    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut nnf_prev: Option<(i32, i32, Vec<i32>, Vec<(i32, i32)>)> = None;
    let coarsest = levels.len() - 1;
    for li in (0..levels.len()).rev() {
        // Start this size from the coarser one's result.
        if li == coarsest {
            grow_in(&mut levels[li]);
        } else {
            let (fine, coarse) = levels.split_at_mut(li + 1);
            let (l, coarse) = (&mut fine[li], &coarse[0]);
            for y in 0..l.h {
                for x in 0..l.w {
                    let i = (y * l.w + x) as usize;
                    if l.hole[i] {
                        l.px[i] = coarse.px[((y / 2).min(coarse.h - 1) * coarse.w + (x / 2).min(coarse.w - 1)) as usize];
                    }
                }
            }
        }
        let iters = if li == coarsest { 6 } else if li == 0 { 2 } else { 3 };
        nnf_prev = solve(&mut levels[li], nnf_prev.take(), iters, &mut rng);
    }

    let l = &levels[0];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if l.hole[i] {
                let p = l.px[i].map(|v| v.round().clamp(0.0, 255.0) as u8);
                img.put_pixel((x + x0) as u32, (y + y0) as u32, image::Rgba(p));
                hole[((y + y0) * iw + x + x0) as usize] = false;
            }
        }
    }
}

/// Match and fill at one size. Returns the matches (for the next, finer
/// size): width, height, target index per pixel, and each target's match.
fn solve(l: &mut Level, prev: Option<(i32, i32, Vec<i32>, Vec<(i32, i32)>)>, iters: usize, rng: &mut Rng) -> Option<(i32, i32, Vec<i32>, Vec<(i32, i32)>)> {
    let (w, h) = (l.w, l.h);
    if w < 2 * R + 1 || h < 2 * R + 1 {
        return None;
    }
    // How many spot pixels are in each patch, from running sums.
    let mut sums = vec![0i32; ((w + 1) * (h + 1)) as usize];
    for y in 0..h {
        for x in 0..w {
            let v = l.hole[(y * w + x) as usize] as i32;
            sums[((y + 1) * (w + 1) + x + 1) as usize] = v + sums[(y * (w + 1) + x + 1) as usize] + sums[((y + 1) * (w + 1) + x) as usize] - sums[(y * (w + 1) + x) as usize];
        }
    }
    let in_patch = |cx: i32, cy: i32| {
        let (a, b, c, d) = (cx - R, cy - R, cx + R + 1, cy + R + 1);
        sums[(d * (w + 1) + c) as usize] - sums[(b * (w + 1) + c) as usize] - sums[(d * (w + 1) + a) as usize] + sums[(b * (w + 1) + a) as usize]
    };
    let mut valid = vec![false; (w * h) as usize];
    let mut sources = Vec::new();
    let mut target_at = vec![-1i32; (w * h) as usize];
    let mut targets = Vec::new();
    for cy in R..h - R {
        for cx in R..w - R {
            let n = in_patch(cx, cy);
            if n == 0 {
                valid[(cy * w + cx) as usize] = true;
                sources.push((cx, cy));
            } else {
                target_at[(cy * w + cx) as usize] = targets.len() as i32;
                targets.push((cx, cy));
            }
        }
    }
    if sources.is_empty() || targets.is_empty() {
        return None;
    }
    let ok = |s: (i32, i32)| s.0 >= R && s.1 >= R && s.0 < w - R && s.1 < h - R && valid[(s.1 * w + s.0) as usize];
    let dist = |px: &[Px], t: (i32, i32), s: (i32, i32), best: f32| -> f32 {
        let mut d = 0.0;
        for dy in -R..=R {
            let (rt, rs) = ((t.1 + dy) * w, (s.1 + dy) * w);
            for dx in -R..=R {
                let (a, b) = (px[(rt + t.0 + dx) as usize], px[(rs + s.0 + dx) as usize]);
                d += (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2) + (a[3] - b[3]).powi(2);
            }
            if d >= best {
                return d;
            }
        }
        d
    };

    // First matches: grown up from the coarser size, or random.
    let mut nnf: Vec<(i32, i32)> = targets
        .iter()
        .map(|&(cx, cy)| {
            if let Some((pw, ph, pat, pm)) = &prev {
                let (px, py) = ((cx / 2).clamp(0, pw - 1), (cy / 2).clamp(0, ph - 1));
                let k = pat[(py * pw + px) as usize];
                if k >= 0 {
                    let m = pm[k as usize];
                    let s = (m.0 * 2 + (cx - px * 2), m.1 * 2 + (cy - py * 2));
                    if ok(s) {
                        return s;
                    }
                }
            }
            sources[rng.below(sources.len())]
        })
        .collect();
    let mut cost: Vec<f32> = targets.iter().zip(&nnf).map(|(&t, &s)| dist(&l.px, t, s, f32::MAX)).collect();
    let quick = targets.len() * ((2 * R + 1) * (2 * R + 1)) as usize * 8 > BUDGET;
    let iters = if quick { 1 } else { iters };

    for it in 0..iters {
        // Search: spread good matches to neighbors, then look nearby.
        for pass in 0..2 {
            let forward = pass % 2 == 0;
            let order: Box<dyn Iterator<Item = usize>> = if forward { Box::new(0..targets.len()) } else { Box::new((0..targets.len()).rev()) };
            let step = if forward { 1 } else { -1 };
            for k in order {
                let t = targets[k];
                for (nx, ny) in [(t.0 - step, t.1), (t.0, t.1 - step)] {
                    if nx < 0 || ny < 0 || nx >= w || ny >= h {
                        continue;
                    }
                    let j = target_at[(ny * w + nx) as usize];
                    if j < 0 {
                        continue;
                    }
                    let m = nnf[j as usize];
                    let s = (m.0 + (t.0 - nx), m.1 + (t.1 - ny));
                    if s != nnf[k] && ok(s) {
                        let d = dist(&l.px, t, s, cost[k]);
                        if d < cost[k] {
                            (nnf[k], cost[k]) = (s, d);
                        }
                    }
                }
                if !quick {
                    let mut radius = w.max(h);
                    while radius >= 1 {
                        let b = nnf[k];
                        let s = (b.0 + rng.below((2 * radius + 1) as usize) as i32 - radius, b.1 + rng.below((2 * radius + 1) as usize) as i32 - radius);
                        if ok(s) {
                            let d = dist(&l.px, t, s, cost[k]);
                            if d < cost[k] {
                                (nnf[k], cost[k]) = (s, d);
                            }
                        }
                        radius /= 2;
                    }
                }
            }
        }
        // Fill: each spot pixel is the weighted average of what the patches
        // over it say it should be; closer matches count for more.
        let n = ((2 * R + 1) * (2 * R + 1)) as f32;
        let mut typical: Vec<f32> = cost.iter().map(|c| c / n).collect();
        typical.sort_by(|a, b| a.total_cmp(b));
        let sigma2 = typical[typical.len() * 3 / 4].max(1.0);
        let mut acc = vec![[0.0f32; 5]; (w * h) as usize];
        for (k, &t) in targets.iter().enumerate() {
            let s = nnf[k];
            let wt = (-(cost[k] / n) / (2.0 * sigma2)).exp().max(1e-6);
            for dy in -R..=R {
                for dx in -R..=R {
                    let q = ((t.1 + dy) * w + t.0 + dx) as usize;
                    if !l.hole[q] {
                        continue;
                    }
                    let v = l.px[((s.1 + dy) * w + s.0 + dx) as usize];
                    let a = &mut acc[q];
                    for c in 0..4 {
                        a[c] += wt * v[c];
                    }
                    a[4] += wt;
                }
            }
        }
        for (q, a) in acc.iter().enumerate() {
            if a[4] > 0.0 {
                l.px[q] = [a[0] / a[4], a[1] / a[4], a[2] / a[4], a[3] / a[4]];
            }
        }
        if it + 1 < iters {
            for (k, &t) in targets.iter().enumerate() {
                cost[k] = dist(&l.px, t, nnf[k], f32::MAX);
            }
        }
    }
    Some((w, h, target_at, nnf))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A striped picture with a blot painted over: the fill should bring the
    /// stripes back, not leave the blot or a smudge.
    #[test]
    fn fills_a_spot_from_its_surroundings() {
        let (w, h) = (90u32, 70u32);
        let stripe = |x: u32| if (x / 6) % 2 == 0 { [40u8, 120, 200, 255] } else { [230, 220, 90, 255] };
        let clean = RgbaImage::from_fn(w, h, |x, _| image::Rgba(stripe(x)));
        let mut img = clean.clone();
        // A dark blot, like a stamped mark.
        for y in 28..42 {
            for x in 35..58 {
                img.put_pixel(x, y, image::Rgba([10, 10, 10, 255]));
            }
        }
        let stroke = Stroke { pts: vec![(36.0 / 90.0, 35.0 / 70.0), (57.0 / 90.0, 35.0 / 70.0)], radius: 8.0 / 90.0 };
        heal(&mut img, &[stroke]);
        let mut err = 0.0f64;
        let mut dark = 0;
        for y in 28..42 {
            for x in 35..58 {
                let (a, b) = (img.get_pixel(x, y).0, clean.get_pixel(x, y).0);
                err += (0..3).map(|c| (a[c] as f64 - b[c] as f64).abs()).sum::<f64>() / 3.0;
                if a[0] < 30 && a[1] < 30 && a[2] < 30 {
                    dark += 1;
                }
            }
        }
        let mean = err / (14.0 * 23.0);
        assert_eq!(dark, 0, "none of the blot should be left");
        assert!(mean < 40.0, "the stripes should come back (mean difference {mean:.1})");
        // Outside the strokes nothing changes.
        assert_eq!(img.get_pixel(5, 5), clean.get_pixel(5, 5));
    }

    #[test]
    fn a_stroke_covers_the_pixels_under_it() {
        let m = paint(100, 50, &[Stroke { pts: vec![(0.1, 0.5), (0.9, 0.5)], radius: 0.03 }]);
        assert!(m[(25 * 100 + 50) as usize]);
        assert!(!m[(5 * 100 + 50) as usize]);
    }
}

/// For looking at the fill by eye: HEAL_OUT=<folder> cargo test --release
/// heal_picture -- --ignored. Stamps a mark and a date on the sample photo,
/// fills them at the preview and the finished size, and saves both.
#[cfg(test)]
#[test]
#[ignore]
fn heal_picture() {
    let Ok(dir) = std::env::var("HEAL_OUT") else { return };
    let src = crate::photo::load(&crate::sample::test_photo(), 4000).expect("sample photo");
    for side in [700u32, 3000] {
        let mut img = src.resize(side, side, image::imageops::FilterType::Triangle).to_rgba8();
        let (w, h) = (img.width() as f32, img.height() as f32);
        // A see-through white scrawl across the middle, and a date stamp.
        let marks = [
            Stroke { pts: vec![(0.30, 0.42), (0.38, 0.55), (0.46, 0.42), (0.54, 0.55), (0.62, 0.42), (0.70, 0.55)], radius: 0.008 },
            Stroke { pts: vec![(0.74, 0.88), (0.95, 0.88)], radius: 0.025 },
        ];
        let iw = img.width();
        let stamp = paint(iw, img.height(), &marks);
        for (i, p) in img.pixels_mut().enumerate() {
            if stamp[i] {
                let k = if (i as u32 % iw) as f32 / w > 0.72 && (i as u32 / iw) as f32 / h > 0.8 { 0.0 } else { 0.55 };
                for c in 0..3 {
                    p.0[c] = (p.0[c] as f32 * k + if k == 0.0 { [250.0, 140.0, 30.0][c] } else { 255.0 * (1.0 - k) }) as u8;
                }
            }
        }
        img.save(format!("{dir}/heal-{side}-before.png")).unwrap();
        let t = std::time::Instant::now();
        heal(&mut img, &marks);
        eprintln!("{side}px: {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
        img.save(format!("{dir}/heal-{side}-after.png")).unwrap();
    }
}
