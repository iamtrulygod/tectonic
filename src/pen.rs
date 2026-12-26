//! Draws the ink of the fantasy map: mountains, trees, ships and rivers, the frame and the compass rose. Coasts and colours come from
//! views.wgsl. Each symbol is drawn by code a few times over with a little chance in every line, once, onto one sheet of small pictures.
use eframe::egui::*;
use rayon::prelude::*;
use std::f32::consts::PI;
use std::sync::Arc;
use tectonic::atlas::{Outline, River};
use tectonic::math::{Rng, V3};
use tectonic::render::{Projection, View};
use tectonic::symbols::{Sign, Symbol, LEAST, SIGNS};

const INK: [f32; 3] = [0.17, 0.105, 0.06];
/// Drawings of each kind of symbol.
const KINDS: usize = 10;
/// Width and height of a drawing in points. It stands on the ground a little above its lower edge.
const BOX: [(f32, f32); SIGNS] = [
    (46.0, 42.0), (54.0, 52.0), (30.0, 17.0), (12.0, 15.0), (10.0, 17.0), (14.0, 14.0), (36.0, 15.0), (18.0, 14.0), (42.0, 42.0), (66.0, 32.0),
    (20.0, 15.0), (8.0, 18.0), (13.0, 15.0), (15.0, 9.0), (15.0, 14.0), (34.0, 21.0),
];
/// The part of a drawing that must lie on land, as a line around it in shares of its width and height from the middle of its foot, and whether it
/// may shrink to fit. A tree may lean out over the water, but a mountain on an island ends where the island does.
fn ground(s: Sign) -> (&'static [(f32, f32)], bool) {
    match s {
        Sign::Peak => (&[(-0.48, 0.0), (0.48, 0.0), (0.24, 0.48), (0.0, 0.88), (-0.24, 0.48)], true),
        // Its smoke may drift out to sea.
        Sign::Volcano => (&[(-0.46, 0.0), (0.46, 0.0), (0.17, 0.50), (-0.17, 0.50)], true),
        Sign::Hill | Sign::Dune | Sign::Mesa => (&[(-0.48, 0.0), (0.48, 0.0), (0.38, 0.75), (-0.38, 0.75)], true),
        Sign::Ship | Sign::Serpent => (&[], false),
        _ => (&[(-0.25, 0.0), (0.25, 0.0), (0.0, 0.55)], false),
    }
}
/// Move a drawing a little, or make it smaller, until it keeps to the land. `None` if there is no room for it. On a narrow island a mountain
/// gives up width before height. Returns its foot and how much wide and high it is drawn.
fn fit(land: impl Fn(Pos2) -> bool, q: Pos2, sign: Sign, size: f32) -> Option<(Pos2, Vec2)> {
    let (line, shrinks) = ground(sign);
    let (w, h) = BOX[sign as usize];
    // Mostly down the sheet, so that the drawing covers the place it stands for.
    #[rustfmt::skip]
    const MOVES: [(f32, f32); 13] = [
        (0.0, 0.0), (0.0, 0.2), (0.0, 0.42), (0.13, 0.1), (-0.13, 0.1), (0.13, 0.32), (-0.13, 0.32), (0.27, 0.15), (-0.27, 0.15), (0.0, 0.65), (0.2, 0.65), (-0.2, 0.65), (0.0, 0.9),
    ];
    let clear = |foot: Pos2, s: Vec2| {
        // The ink of the coast is as wide as this.
        let edge = if shrinks { 0.7 } else { 0.0 };
        let at = |k: usize| {
            let (x, y) = line[k % line.len()];
            foot + vec2(x * (w * s.x + 2.0 * edge), if y > 0.0 { -y * h * s.y } else { edge })
        };
        (0..line.len()).all(|k| {
            let (a, b) = (at(k), at(k + 1));
            let n = ((b - a).length() / 4.0).ceil().max(1.0);
            (0..n as usize).all(|t| land(a + (b - a) * (t as f32 / n)))
        })
    };
    if !shrinks {
        return clear(q, vec2(size, size)).then_some((q, vec2(size, size)));
    }
    for wide in [1.0, 0.87, 0.75, 0.65, 0.56, 0.48, 0.41, 0.35] {
        for tall in [1.5, 1.25, 1.0] {
            let high = f32::min(wide * tall, 1.0);
            // At full height there is no need to try the same again.
            if high == 1.0 && wide * tall > 1.0 && wide * tall / 1.25 >= 1.0 {
                continue;
            }
            let s = vec2(wide, high) * size;
            if let Some(foot) = MOVES.iter().map(|&(x, y)| q + vec2(x * w * s.x, y * h * s.y)).find(|&foot| clear(foot, s)) {
                return Some((foot, s));
            }
        }
    }
    None
}
/// Space between map and edge of the panel, points. Also in views.wgsl.
pub const MARGIN: Vec2 = vec2(20.0, 48.0);

/// A small picture to draw on, in points.
struct Pad {
    k: f32,
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}
type P = (f32, f32);
impl Pad {
    fn new(size: P, k: f32) -> Pad {
        let (w, h) = ((size.0 * k).ceil() as usize, (size.1 * k).ceil() as usize);
        Pad { k, w, h, px: vec![[0.0; 4]; w * h] }
    }
    fn put(&mut self, i: usize, c: [f32; 3], a: f32) {
        let p = &mut self.px[i];
        (0..3).for_each(|k| p[k] = c[k] * a + p[k] * (1.0 - a));
        p[3] = a + p[3] * (1.0 - a);
    }
    /// Fill an outline. `alpha` can vary over the picture.
    fn fill(&mut self, v: &[P], c: [f32; 3], alpha: impl Fn(f32, f32) -> f32) {
        let mut cuts: [Vec<f32>; 4] = Default::default();
        for y in 0..self.h {
            // Where the outline crosses each of four lines through this row. A point is inside if an odd number of crossings lies to its right.
            for (k, cut) in cuts.iter_mut().enumerate() {
                let y = (y as f32 + k as f32 * 0.25 + 0.125) / self.k;
                cut.clear();
                for i in 0..v.len() {
                    let (a, b) = (v[i], v[(i + 1) % v.len()]);
                    if (a.1 > y) != (b.1 > y) {
                        cut.push(a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0));
                    }
                }
            }
            if cuts.iter().all(|c| c.is_empty()) {
                continue;
            }
            for x in 0..self.w {
                let at = |s: usize| (x as f32 + s as f32 * 0.25 + 0.125) / self.k;
                let hits = (0..16).filter(|s| cuts[s / 4].iter().filter(|&&c| at(s % 4) < c).count() % 2 == 1).count();
                if hits > 0 {
                    let a = alpha((x as f32 + 0.5) / self.k, (y as f32 + 0.5) / self.k).clamp(0.0, 1.0);
                    self.put(y * self.w + x, c, a * hits as f32 / 16.0);
                }
            }
        }
    }
    /// A stroke whose width runs from `a` to `b` points.
    fn stroke(&mut self, v: &[P], a: f32, b: f32, c: [f32; 3], dark: f32) {
        let n = (v.len() - 1).max(1) as f32;
        // Only pixels that the pen can touch.
        let off = a.max(b) * 0.5 + 1.0 / self.k;
        let span = |of: fn(&P) -> f32, most: usize| {
            let (lo, hi) = v.iter().map(of).fold((f32::MAX, f32::MIN), |s, x| (s.0.min(x), s.1.max(x)));
            (((lo - off) * self.k).floor().max(0.0) as usize).min(most)..(((hi + off) * self.k).ceil().max(0.0) as usize).min(most)
        };
        let (across, down) = (span(|p| p.0, self.w), span(|p| p.1, self.h));
        for i in down.flat_map(|y| across.clone().map(move |x| (x, y))).map(|(x, y)| y * self.w + x).collect::<Vec<_>>() {
            let (x, y) = (((i % self.w) as f32 + 0.5) / self.k, ((i / self.w) as f32 + 0.5) / self.k);
            let mut most = 0f32;
            for (s, w) in v.windows(2).enumerate() {
                let (p, q) = (w[0], w[1]);
                let (dx, dy) = (q.0 - p.0, q.1 - p.1);
                let t = (((x - p.0) * dx + (y - p.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
                let d = (x - p.0 - t * dx).hypot(y - p.1 - t * dy);
                let wide = a + (b - a) * (s as f32 + t) / n;
                most = most.max(((wide * 0.5 - d) * self.k + 0.5).clamp(0.0, 1.0).min(wide * self.k));
            }
            if most > 0.0 {
                self.put(i, c, most * dark);
            }
        }
    }
    fn ink(&mut self, v: &[P], a: f32, b: f32) {
        self.stroke(v, a, b, INK, 0.92);
    }
}
fn arc(c: P, r: P, from: f32, to: f32, n: usize) -> Vec<P> {
    (0..=n).map(|k| (from + (to - from) * k as f32 / n as f32).to_radians()).map(|a| (c.0 + r.0 * a.cos(), c.1 - r.1 * a.sin())).collect()
}

/// Drawn bare or all `white`; `capped` puts the two together.
fn mountain(p: &mut Pad, r: &mut Rng, size: P, white: bool) {
    let (w, base) = (size.0, size.1 - 4.0);
    let top = (w * r.range(0.44, 0.55), r.range(3.0, 11.0));
    let flank = |r: &mut Rng, from: P| -> Vec<P> {
        // From the foot up to the top, hollow like a tent, with crags.
        let bend = r.range(1.1, 1.45);
        (0..=7).map(|k| k as f32 / 7.0).map(|t| {
            let j = if t > 0.0 && t < 1.0 { 1.1 } else { 0.0 };
            (from.0 + (top.0 - from.0) * t + r.range(-j, j), from.1 + (top.1 - from.1) * t.powf(bend) + r.range(-j, j))
        }).collect()
    };
    let (a, b) = (r.range(1.5, 5.0), w - r.range(1.5, 5.0));
    let (left, right) = (flank(r, (a, base)), flank(r, (b, base)));
    let lean = r.range(1.0, 6.0);
    let ridge: Vec<P> = (0..=6).map(|k| k as f32 / 6.0).enumerate().map(|(k, t)| {
        let zig = if k == 0 { 0.0 } else if k % 2 == 0 { -1.0 } else { 1.0 } * r.range(0.8, 2.4);
        (top.0 + lean * t + zig, top.1 + (base - 3.0 - top.1) * t)
    }).collect();
    let foot = move |a: f32| move |_: f32, y: f32| a * ((base + 0.5 - y) / 7.0).clamp(0.0, 1.0);
    let mut all = left.clone();
    all.extend(right.iter().rev());
    let mut dark = ridge.clone();
    dark.extend(right.iter());
    if white {
        // Blue in the shade. No rock below, or it would show where the foot fades into the ground.
        p.fill(&all, [0.950, 0.960, 0.962], foot(1.0));
        p.fill(&dark, [0.56, 0.66, 0.74], foot(0.62));
    } else {
        p.fill(&all, [0.900, 0.825, 0.665], foot(1.0));
        p.fill(&all, [0.74, 0.62, 0.47], foot(0.40));
        p.fill(&dark, [0.43, 0.33, 0.25], foot(0.62));
    }
    // Hatching down the shaded side, a few strokes at the lit foot.
    for k in 0..9 {
        let t = 0.10 + 0.085 * k as f32 + r.range(-0.02, 0.02);
        let i = (t * 6.0) as usize;
        let u = t * 6.0 - i as f32;
        let (a, b) = (ridge[i], ridge[i + 1]);
        let from = (a.0 + (b.0 - a.0) * u + 0.8, a.1 + (b.1 - a.1) * u);
        let len = (1.0 + 11.0 * t) * r.range(0.65, 1.0);
        let to = (from.0 + len, (from.1 + len * r.range(0.75, 1.05)).min(base - 1.0));
        // Fewer lines on snow.
        if white && k % 3 > 0 {
            continue;
        }
        p.stroke(&[from, ((from.0 + to.0) / 2.0 + 0.5, (from.1 + to.1) / 2.0 - 0.4), to], 1.0, 0.35, INK, 0.72);
    }
    for _ in 0..3 {
        let t = r.range(0.15, 0.5);
        let q = (left[0].0 + (top.0 - left[0].0) * t + 3.0, base - (base - top.1) * t * 0.62);
        p.stroke(&[q, (q.0 - r.range(1.5, 3.0), q.1 + r.range(3.0, 5.0))], 0.7, 0.3, INK, 0.55);
    }
    p.ink(&ridge[..5], 1.0, 0.5);
    p.ink(&left, 0.6, 1.5);
    p.ink(&right, 0.8, 1.9);
}
/// A dark, even cone with its top blown off, fire in the crater and running down its side, and a cloud of ash above. Nothing else on the map is
/// red or smokes, and no other mountain is flat on top.
fn volcano(p: &mut Pad, r: &mut Rng, size: P, white: bool) {
    let (w, base) = (size.0, size.1 - 4.0);
    let (mid, top, half) = (w * 0.5, size.1 * 0.46, w * 0.135);
    // Both sides from the foot to the rim, steeper and steeper.
    let side = |r: &mut Rng, s: f32| -> Vec<P> {
        (0..=9).map(|k| k as f32 / 9.0).map(|t| {
            let j = if t > 0.0 && t < 1.0 { 0.5 } else { 0.0 };
            (mid + s * (half + (w * 0.46 - half) * (1.0 - t).powf(1.9)) + r.range(-j, j), base + (top - base) * t)
        }).collect()
    };
    let (left, right) = (side(r, -1.0), side(r, 1.0));
    let foot = move |a: f32| move |_: f32, y: f32| a * ((base + 0.5 - y) / 7.0).clamp(0.0, 1.0);
    // Ash first, so that the cone stands before it: puffs that grow as they rise and drift.
    let puffs: Vec<(f32, f32, f32)> = (0..6).map(|k| k as f32 / 5.0).map(|t| (mid + 1.0 + t * w * 0.20 + r.range(-1.0, 1.0), top - 3.0 - t * (top - 9.5), 3.4 + 4.6 * t)).collect();
    let round = |(x, y, d): (f32, f32, f32), from: f32, to: f32| -> Vec<P> { (0..=14).map(|k| from + (to - from) * k as f32 / 14.0).map(|a| (x + d * 1.12 * a.cos(), y - d * 0.88 * a.sin())).collect() };
    for &(x, y, d) in &puffs {
        p.fill(&round((x, y, d + 0.5), 0.0, 6.2832), [0.36, 0.32, 0.30], |_, _| 0.95);
        p.fill(&round((x - 0.18 * d, y - 0.20 * d, d * 0.74), 0.0, 6.2832), [0.66, 0.61, 0.56], |_, _| 0.85);
    }
    for (k, &q) in puffs.iter().enumerate() {
        let turn = if k % 2 == 0 { 0.3 } else { 1.7 };
        p.stroke(&round((q.0, q.1, q.2 * 0.62), turn, turn + 2.6), 0.9, 0.4, INK, 0.70);
    }
    let mut all = left.clone();
    all.extend(right.iter().rev());
    let mut dark = vec![(mid + 1.0, base), (mid + half * 0.35, top)];
    dark.extend(right.iter().rev());
    if white {
        p.fill(&all, [0.950, 0.960, 0.962], foot(1.0));
        p.fill(&dark, [0.56, 0.66, 0.74], foot(0.60));
    } else {
        p.fill(&all, [0.52, 0.41, 0.34], foot(1.0));
        p.fill(&dark, [0.24, 0.17, 0.15], foot(0.72));
    }
    // Gullies down the flanks.
    for k in 0..8 {
        let x = -0.86 + 0.245 * k as f32 + r.range(-0.03, 0.03);
        if x.abs() < 0.2 {
            continue;
        }
        let at = |t: f32| (mid + x * (half + (w * 0.46 - half) * (1.0 - t).powf(1.9)), base + (top - base) * t);
        let from = r.range(0.78, 0.92);
        p.stroke(&[at(from), at(from * 0.6), at(r.range(0.10, 0.2))], if x > 0.0 { 1.0 } else { 0.7 }, 0.3, INK, if x > 0.0 { 0.75 } else { 0.5 });
    }
    // The crater, and lava in two streams.
    let rim: Vec<P> = (0..=16).map(|k| k as f32 / 16.0 * 6.2832).map(|a| (mid + half * a.cos(), top + 2.3 * a.sin())).collect();
    p.fill(&rim, [0.86, 0.25, 0.06], |_, _| 1.0);
    p.fill(&rim.iter().map(|q| (mid + (q.0 - mid) * 0.6, top + (q.1 - top) * 0.5)).collect::<Vec<_>>(), [1.0, 0.74, 0.22], |_, _| 0.95);
    for (dx, long, wide) in [(-0.35, 0.80, 2.6), (0.45, 0.52, 2.1)] {
        let run: Vec<P> = (0..=7).map(|k| k as f32 / 7.0).map(|t| (mid + dx * half * (1.0 + 2.2 * t * t) + 1.3 * (t * 7.0 + dx).sin() * t, top + 1.5 + (base - top) * long * t)).collect();
        p.stroke(&run, wide + 1.0, 1.2, [0.55, 0.10, 0.03], 0.95);
        p.stroke(&run, wide, 0.7, [0.93, 0.32, 0.07], 1.0);
    }
    p.ink(&rim, 0.9, 0.9);
    p.ink(&left, 0.7, 1.5);
    p.ink(&right, 0.8, 1.9);
}
/// The shares of a mountain under snow that there are drawings for. Those below the first are bare.
const SNOW: [f32; 12] = [0.02, 0.05, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0];
/// Does a pixel show snow? White and its blue shade are the only colours with as much blue as red; ink, rock, smoke and fire are all brownish.
fn is_snow(c: &[f32; 4]) -> bool {
    c[3] > 0.05 && c[2] >= c[0] && c[2] > 0.5 * c[3]
}
/// The same mountain or volcano with ever more snow, bare first. The white covers the given share of what can be seen of it between the lines, from the
/// top down to a ragged edge with tongues in the gullies. Only the edge moves, so as the climate changes a mountain keeps its shape.
fn capped(sign: Sign, seed: u64, k: f32) -> Vec<Pad> {
    let size = BOX[sign as usize];
    let draw = |white: bool| {
        let (mut p, mut r) = (Pad::new(size, k), Rng::new(seed));
        if sign == Sign::Volcano { volcano(&mut p, &mut r, size, white) } else { mountain(&mut p, &mut r, size, white) };
        p
    };
    let (bare, white) = (draw(false), draw(true));
    // Where snow shows once all of the mountain is white, and how much: the foot fades into the ground.
    let body: Vec<f32> = white.px.iter().map(|c| if is_snow(c) { c[3] } else { 0.0 }).collect();
    let mut r = Rng::new(seed ^ 0x5704);
    let edge: Vec<f32> = (0..=12).map(|k| if k % 2 == 0 { 1.0 } else { -1.0 } * r.range(1.0, 3.2)).collect();
    let above = |i: usize, low: f32| {
        let (x, y) = (((i % bare.w) as f32 + 0.5) / k, ((i / bare.w) as f32 + 0.5) / k);
        let t = (x / size.0 * 12.0).clamp(0.0, 11.99);
        let (a, b) = (edge[t as usize], edge[t as usize + 1]);
        ((low + a + (b - a) * t.fract() + 0.10 * (x - size.0 * 0.5).abs() - y) * 1.6 + 0.5).clamp(0.0, 1.0)
    };
    let on: Vec<usize> = (0..body.len()).filter(|&i| body[i] > 0.0).collect();
    let all: f32 = on.iter().map(|&i| body[i]).sum();
    let snowy = SNOW.map(|share| {
        let (mut lo, mut hi) = (-10.0, size.1 + 10.0);
        for _ in 0..12 {
            let mid = 0.5 * (lo + hi);
            if on.iter().map(|&i| body[i] * above(i, mid)).sum::<f32>() < share * all { lo = mid } else { hi = mid }
        }
        let px = (0..bare.px.len()).map(|i| {
            let m = above(i, hi);
            std::array::from_fn(|c| bare.px[i][c] + (white.px[i][c] - bare.px[i][c]) * m)
        }).collect();
        Pad { px, ..bare }
    });
    [bare].into_iter().chain(snowy).collect()
}
/// Which drawing shows a symbol: first some of each kind, then the peaks and the volcanoes with snow on them, from little to all.
fn drawing(s: &Symbol) -> usize {
    let near = SNOW.iter().map(|x| (x - s.snow).abs()).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    let block = match s.sign {
        Sign::Peak | Sign::Volcano if near.1 < s.snow => SIGNS + (s.sign == Sign::Volcano) as usize * SNOW.len() + near.0,
        _ => s.sign as usize,
    };
    block * KINDS + s.pick as usize % KINDS
}
/// What a drawing shows.
fn shows(drawing: usize) -> Sign {
    let block = drawing / KINDS;
    if block < SIGNS { SIGNS_IN_ORDER[block] } else if block < SIGNS + SNOW.len() { Sign::Peak } else { Sign::Volcano }
}
fn tree(p: &mut Pad, r: &mut Rng, size: P, sign: Sign) {
    let (mid, base) = (size.0 / 2.0, size.1 - 2.0);
    if sign == Sign::Conifer {
        let top = r.range(0.8, 3.0);
        let wide = r.range(3.0, 3.9);
        let (mut l, mut rt) = (vec![(mid, top)], vec![]);
        for k in 1..=3 {
            let t = k as f32 / 3.0;
            let y = top + (base - 2.5 - top) * t;
            l.extend([(mid - wide * t, y + 0.4), (mid - wide * t * 0.55, y - 0.4)]);
            rt.extend([(mid + wide * t, y + 0.4), (mid + wide * t * 0.55, y - 0.4)]);
        }
        l.extend(rt.into_iter().rev());
        p.fill(&l, [0.34, 0.42, 0.29], |_, _| 0.95);
        p.fill(&l, [0.16, 0.20, 0.15], move |x, _| ((x - mid) * 0.5).clamp(0.0, 0.6));
        l.push(l[0]);
        p.stroke(&l, 0.75, 0.75, INK, 0.85);
        return p.ink(&[(mid, base - 2.5), (mid, base)], 1.0, 0.8);
    }
    let jungle = sign == Sign::Palm;
    let rad = if jungle { r.range(4.6, 5.6) } else { r.range(3.8, 4.7) };
    let c = (mid, base - 3.0 - rad * 0.8);
    let (turn, lobes) = (r.range(0.0, 6.0), if jungle { 8.0 } else { 6.0 });
    let mut crown: Vec<P> = (0..40).map(|k| k as f32 / 40.0 * std::f32::consts::TAU).map(|a| {
        let q = rad * (0.88 + 0.14 * (a * lobes * 0.5 + turn).sin().abs());
        (c.0 + q * a.cos(), c.1 + q * 0.86 * a.sin())
    }).collect();
    p.ink(&[(mid, c.1 + rad * 0.6), (mid + 0.3, base)], 1.3, 1.0);
    p.fill(&crown, if jungle { [0.36, 0.46, 0.22] } else { [0.49, 0.54, 0.30] }, |_, _| 0.97);
    p.fill(&crown, [0.17, 0.22, 0.11], move |x, y| ((x - c.0 + y - c.1) / rad * 0.42).clamp(0.0, 0.6));
    crown.push(crown[0]);
    p.stroke(&crown, 0.75, 0.75, INK, 0.85);
    for k in 0..2 {
        let a = r.range(-70.0, 10.0) - 20.0 * k as f32;
        p.stroke(&arc((c.0 + 0.6, c.1 + 0.5), (rad * 0.55, rad * 0.5), a, a + 70.0, 5), 0.6, 0.3, INK, 0.6);
    }
}
fn draw(sign: Sign, r: &mut Rng, k: f32) -> Pad {
    let size = BOX[sign as usize];
    let mut pad = Pad::new(size, k);
    let p = &mut pad;
    let (w, base) = (size.0, size.1 - 2.0);
    match sign {
        Sign::Peak | Sign::Volcano => unreachable!("see `capped`"),
        Sign::Broadleaf | Sign::Conifer | Sign::Palm => tree(p, r, size, sign),
        Sign::Hill => {
            // Two low swells, one behind the other. The ground shows through, so they take on its colour.
            let side = if r.f() < 0.5 { -1.0 } else { 1.0 };
            let near = (w * 0.5 - side * 3.6, r.range(8.5, 10.5), r.range(6.5, 8.5), base);
            let far = (w * 0.5 + side * r.range(5.0, 6.5), r.range(7.0, 8.5), r.range(5.5, 7.0), base - r.range(1.6, 2.6));
            // How high a swell is at `x`: round on top, running out at its foot.
            let high = |(c, rx, ry, foot): (f32, f32, f32, f32), x: f32| foot - ry * (0.5 + 0.5 * (((x - c) / rx).clamp(-1.0, 1.0) * PI).cos()).powf(0.8);
            for (k, h) in [far, near].into_iter().enumerate() {
                let (c, rx, _, foot) = h;
                let line: Vec<P> = (0..=16).map(|t| c + rx * (t as f32 / 8.0 - 1.0)).map(|x| (x, high(h, x) + r.range(-0.15, 0.15))).filter(|&(x, y)| k == 1 || (x - near.0).abs() > near.1 || y < high(near, x)).collect();
                if line.len() < 3 {
                    continue;
                }
                let down = move |y: f32| ((foot + 0.5 - y) / 5.0).clamp(0.0, 1.0);
                p.fill(&line, [0.93, 0.87, 0.68], move |x, y| 0.42 * down(y) * (0.6 - (x - c) / rx).clamp(0.0, 1.0));
                p.fill(&line, [0.40, 0.31, 0.19], move |x, y| 0.60 * down(y) * ((x - c) / rx + 0.1).clamp(0.0, 0.8));
                p.stroke(&line, 0.6, 1.3, INK, 0.85);
                for i in 0..3 {
                    let x = c + rx * (0.16 + 0.19 * i as f32);
                    let y = high(h, x);
                    if k == 1 || (x - near.0).abs() > near.1 || y + 3.0 < high(near, x) {
                        p.stroke(&[(x, y + 1.2), (x + 1.5, y + r.range(2.8, 4.2))], 0.7, 0.3, INK, 0.55);
                    }
                }
            }
        }
        Sign::Dune => {
            for i in 0..3 {
                let (x, y) = (7.0 + 9.5 * i as f32 + r.range(-1.5, 1.5), base - 1.0 - [0.0, 4.5, 1.0][i] + r.range(-0.8, 0.8));
                let v = [(x - 6.5, y), (x - 2.0, y - 3.4), (x + 1.5, y - 4.2), (x + 5.0, y - 2.2), (x + 8.0, y + 0.3)];
                p.fill(&[v[2], v[3], v[4], (x + 2.5, y - 0.6)], [0.62, 0.46, 0.26], |_, _| 0.45);
                p.stroke(&v, 0.5, 1.1, INK, 0.75);
                p.stroke(&[v[2], (x + 2.0, y - 2.0), (x + 4.5, y - 0.2)], 0.7, 0.3, INK, 0.5);
            }
        }
        Sign::Acacia => {
            // A flat crown on a forked trunk.
            let (m, top) = (w / 2.0, base - r.range(8.0, 10.0));
            let wide = r.range(6.5, 8.5);
            for s in [-0.45, 0.4] {
                p.ink(&[(m, base), (m + 0.3, base - 3.5), (m + wide * s, top + 1.0)], 1.2, 0.6);
            }
            let mut crown = arc((m, top + 1.0), (wide, 3.4), 180.0, 0.0, 12);
            crown.extend([(m + wide * 0.4, top + 2.0), (m - wide * 0.5, top + 1.8)]);
            p.fill(&crown, [0.50, 0.52, 0.25], |_, _| 0.97);
            p.fill(&crown, [0.18, 0.21, 0.10], move |x, _| ((x - m) / wide * 0.5).clamp(0.0, 0.5));
            crown.push(crown[0]);
            p.stroke(&crown, 0.75, 0.75, INK, 0.85);
        }
        Sign::Cypress => {
            let (m, top, wide) = (w / 2.0, r.range(1.0, 3.5), r.range(1.9, 2.6));
            let mut v = vec![(m, top), (m + wide * 0.7, top + 5.0), (m + wide, base - 4.5), (m + wide * 0.4, base - 1.8), (m - wide * 0.4, base - 1.8), (m - wide, base - 4.5), (m - wide * 0.7, top + 5.0)];
            p.fill(&v, [0.33, 0.40, 0.24], |_, _| 0.97);
            p.fill(&v, [0.14, 0.18, 0.11], move |x, _| ((x - m) / wide * 0.6).clamp(0.0, 0.6));
            v.push(v[0]);
            p.stroke(&v, 0.75, 0.75, INK, 0.85);
            p.ink(&[(m, base - 1.8), (m, base)], 1.0, 0.8);
        }
        Sign::Cactus => {
            let (m, top) = (w / 2.0, base - r.range(8.0, 11.0));
            let green = [0.45, 0.50, 0.30];
            for (line, wide) in [
                (vec![(m, base), (m, top)], 2.6),
                (vec![(m, base - 3.5), (m - 3.3, base - 4.0), (m - 3.4, base - r.range(6.0, 7.5))], 1.8),
                (vec![(m, base - 5.0), (m + 3.2, base - 5.4), (m + 3.4, base - r.range(7.5, 9.0))], 1.8),
            ] {
                p.stroke(&line, wide + 1.1, wide + 1.1, INK, 0.85);
                p.stroke(&line, wide, wide, green, 1.0);
            }
            p.stroke(&[(m + 0.7, base - 0.5), (m + 0.7, top + 0.5)], 0.6, 0.4, INK, 0.45);
        }
        Sign::Shrub => {
            for (x, s) in [(w * 0.30, r.range(2.4, 3.2)), (w * 0.66, r.range(2.8, 3.8))] {
                let mut v = arc((x, base - 0.4), (s, s * 1.25), 180.0, 0.0, 9);
                p.fill(&v, [0.55, 0.55, 0.35], |_, _| 0.9);
                p.fill(&v, [0.22, 0.22, 0.13], move |a, _| ((a - x) / s * 0.45).clamp(0.0, 0.45));
                v.push(v[0]);
                p.stroke(&v, 0.65, 0.65, INK, 0.72);
            }
        }
        Sign::Mangrove => {
            let m = w / 2.0;
            for x in [-4.5, -2.0, 0.6, 3.2, 5.2] {
                p.ink(&[(m + x * 0.35, base - 5.5), (m + x * 0.85, base - 3.2), (m + x, base - 0.8)], 0.9, 0.5);
            }
            let mut crown = arc((m, base - 5.8), (r.range(5.0, 6.2), r.range(4.6, 5.8)), 190.0, -10.0, 12);
            p.fill(&crown, [0.38, 0.48, 0.32], |_, _| 0.97);
            p.fill(&crown, [0.15, 0.21, 0.13], move |x, _| ((x - m) / 6.0 * 0.5).clamp(0.0, 0.5));
            crown.push(crown[0]);
            p.stroke(&crown, 0.75, 0.75, INK, 0.85);
            p.stroke(&[(1.0, base - 0.4), (w - 1.0, base - 0.4)], 0.6, 0.6, [0.20, 0.33, 0.36], 0.8);
        }
        Sign::Mesa => {
            // Table mountains with bands of rock, and a gap where the river runs.
            let gap = w * r.range(0.50, 0.60);
            for (a, b, h) in [(2.5, gap - 1.6, r.range(10.0, 15.0)), (gap + 1.6, w - 2.0, r.range(7.5, 12.0))] {
                let v = [(a, base), (a + 2.2, base - h * 0.45), (a + 2.6, base - h), (b - 0.9, base - h + 0.4), (b - 0.6, base - h * 0.45), (b, base)];
                p.fill(&v, [0.87, 0.68, 0.48], move |_, y| (base + 0.5 - y) / 4.0);
                p.fill(&[(b - 3.4, base), (b - 3.6, base - h + 0.3), v[3], v[4], v[5]], [0.42, 0.24, 0.15], move |_, y| 0.6 * ((base - y) / 4.0).min(1.0));
                for t in [0.45, 0.72] {
                    p.stroke(&[(a + 2.4, base - h * t), ((a + b) / 2.0, base - h * t - 0.5), (b - 0.8, base - h * t)], 0.6, 0.6, [0.45, 0.20, 0.11], 0.8);
                }
                p.ink(&v, 0.8, 1.2);
            }
        }
        Sign::Reed => {
            for i in 0..5 {
                let x = w / 2.0 + (i as f32 - 2.0) * 1.7;
                p.ink(&[(x, base - 1.5), (x + (i as f32 - 2.0) * 0.9 + r.range(-0.5, 0.5), base - r.range(5.5, 10.0))], 0.95, 0.4);
            }
            for (a, b, y) in [(1.5, 7.0, 0.0), (9.0, 16.5, 0.2), (4.5, 12.5, 1.6)] {
                p.stroke(&[(a, base - 1.0 + y), (b, base - 1.0 + y)], 0.6, 0.6, [0.20, 0.33, 0.36], 0.8);
            }
        }
        Sign::Ship => {
            let (m, y) = (w / 2.0, base - 6.0);
            let hull = [(m - 13.0, y - 4.0), (m + 12.0, y - 4.5), (m + 15.0, y - 7.0), (m + 10.5, y + 2.0), (m - 9.0, y + 2.0), (m - 12.0, y - 0.5)];
            p.fill(&hull, [0.47, 0.32, 0.20], |_, _| 0.95);
            let mut line = hull.to_vec();
            line.push(hull[0]);
            p.ink(&line, 1.1, 1.1);
            p.ink(&[(m - 9.0, y - 1.5), (m + 11.0, y - 2.0)], 0.6, 0.6);
            for (x, h, s) in [(m - 5.0, 21.0, 0.85), (m + 4.0, 27.0, 1.0)] {
                p.ink(&[(x, y - 4.0), (x, y - 4.0 - h)], 1.1, 0.8);
                for (a, b) in [(0.18, 0.55), (0.60, 0.88)] {
                    let (t, u) = (y - 4.0 - h * b, y - 4.0 - h * a);
                    let sail = [(x - 4.6 * s, t), (x + 5.0 * s, t), (x + 7.4 * s, (t + u) / 2.0), (x + 5.4 * s, u), (x - 5.0 * s, u), (x - 2.6 * s, (t + u) / 2.0)];
                    p.fill(&sail, [0.94, 0.88, 0.74], |_, _| 0.98);
                    p.fill(&sail[1..4], [0.55, 0.43, 0.30], |_, _| 0.35);
                    let mut v = sail.to_vec();
                    v.push(sail[0]);
                    p.ink(&v, 0.8, 0.8);
                }
                p.fill(&[(x, y - 5.0 - h), (x - 5.0, y - 3.2 - h), (x, y - 1.8 - h)], [0.62, 0.10, 0.06], |_, _| 0.95);
            }
            waves(p, r, w, base);
        }
        Sign::Serpent => {
            let y = base - 4.0;
            let skin = [0.37, 0.47, 0.40];
            for (c, rx, ry) in [(20.0, 7.5, 12.0), (37.0, 6.5, 9.5), (51.0, 4.5, 6.5)] {
                let mut v = arc((c, y), (rx, ry), 180.0, 0.0, 14);
                v.extend(arc((c, y), (rx * 0.48, ry * 0.52), 0.0, 180.0, 12));
                p.fill(&v, skin, |_, _| 0.97);
                p.fill(&v, [0.13, 0.20, 0.17], move |x, _| ((x - c) / rx * 0.6).clamp(0.0, 0.55));
                p.ink(&arc((c, y), (rx, ry), 180.0, 0.0, 14), 1.0, 1.3);
                p.ink(&arc((c, y), (rx * 0.48, ry * 0.52), 180.0, 0.0, 12), 0.7, 0.7);
                for a in [150.0f32, 125.0, 100.0, 75.0, 50.0] {
                    let (s, k) = a.to_radians().sin_cos();
                    p.ink(&[(c + rx * k, y - ry * s), (c + (rx + 1.6) * k, y - (ry + 2.2) * s)], 0.9, 0.4);
                }
            }
            // Neck, head and tail.
            let neck = [(12.0, y), (9.5, y - 7.0), (10.5, y - 14.0), (8.5, y - 18.0), (3.0, y - 16.5), (1.5, y - 18.5), (5.5, y - 21.5), (11.0, y - 22.0), (14.0, y - 17.5), (13.5, y - 9.0), (15.5, y)];
            p.fill(&neck, skin, |_, _| 0.98);
            let mut v = neck.to_vec();
            v.push(neck[0]);
            p.ink(&v[..11], 1.0, 1.0);
            p.fill(&arc((8.6, y - 19.6), (0.8, 0.8), 0.0, 360.0, 10), INK, |_, _| 1.0);
            p.stroke(&[(1.8, y - 17.0), (0.4, y - 15.0)], 0.7, 0.5, [0.62, 0.10, 0.06], 0.95);
            p.ink(&[(57.0, y), (59.5, y - 5.0), (63.5, y - 7.5), (61.5, y - 3.5), (64.0, y - 2.0)], 1.8, 0.6);
            waves(p, r, w, base);
        }
    }
    pad
}
fn waves(p: &mut Pad, r: &mut Rng, w: f32, base: f32) {
    for k in 0..4 {
        let (x, y) = (r.range(0.0, 0.2) * w + k as f32 * w * 0.22, base - 2.5 + (k % 2) as f32 * 2.0);
        p.stroke(&[(x, y), (x + 2.5, y - 1.3), (x + 5.0, y), (x + 7.5, y - 1.3), (x + 10.0, y)], 0.7, 0.5, [0.20, 0.32, 0.36], 0.8);
    }
}

/// All drawings on one picture, and where each lies on it.
struct Sheet {
    tex: TextureHandle,
    uv: Vec<Rect>,
    ppp: f32,
}
fn sheet(ctx: &Context, ppp: f32) -> Sheet {
    // A little larger than needed, as some symbols are drawn larger than others.
    let k = ppp * 1.15;
    let seed = |i: usize| 77 + i as u64 * 1009;
    let mut pads: Vec<Option<Pad>> = (0..(SIGNS + 2 * SNOW.len()) * KINDS)
        .into_par_iter()
        .map(|i| (i < SIGNS * KINDS && !matches!(shows(i), Sign::Peak | Sign::Volcano)).then(|| draw(shows(i), &mut Rng::new(seed(i)), k)))
        .collect();
    let mountains: Vec<Vec<Pad>> = (0..2 * KINDS).into_par_iter().map(|i| capped(if i < KINDS { Sign::Peak } else { Sign::Volcano }, seed(i), k)).collect();
    for (i, all) in mountains.into_iter().enumerate() {
        let (sign, pick) = (if i < KINDS { Sign::Peak } else { Sign::Volcano }, (i % KINDS) as u32);
        for (step, p) in all.into_iter().enumerate() {
            let snow = if step == 0 { 0.0 } else { SNOW[step - 1] };
            pads[drawing(&Symbol { at: V3::default(), sign, pick, size: 1.0, top: 0.0, snow, clear: 0.0 })] = Some(p);
        }
    }
    let pads: Vec<Pad> = pads.into_iter().map(|p| p.unwrap()).collect();
    let w = (KINDS * (66.0 * k).ceil() as usize + 2 * KINDS + 2).max(64);
    let (mut at, mut row, mut tall) = ((1usize, 1usize), vec![], 0);
    for p in &pads {
        if at.0 + p.w + 1 > w {
            at = (1, at.1 + tall + 1);
            tall = 0;
        }
        row.push(at);
        (at.0, tall) = (at.0 + p.w + 1, tall.max(p.h));
    }
    let h = at.1 + tall + 1;
    let mut img = vec![Color32::TRANSPARENT; w * h];
    let mut uv = vec![];
    for (p, &(x, y)) in pads.iter().zip(&row) {
        for (i, c) in p.px.iter().enumerate() {
            img[(y + i / p.w) * w + x + i % p.w] = Color32::from_rgba_premultiplied((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, (c[3] * 255.0) as u8);
        }
        uv.push(Rect::from_min_max(pos2(x as f32 / w as f32, y as f32 / h as f32), pos2((x + p.w) as f32 / w as f32, (y + p.h) as f32 / h as f32)));
    }
    Sheet { tex: ctx.load_texture("symbols", ColorImage::new([w, h], img), TextureOptions::LINEAR), uv, ppp }
}
const SIGNS_IN_ORDER: [Sign; SIGNS] = [
    Sign::Peak, Sign::Volcano, Sign::Hill, Sign::Broadleaf, Sign::Conifer, Sign::Palm, Sign::Dune, Sign::Reed, Sign::Ship, Sign::Serpent,
    Sign::Acacia, Sign::Cypress, Sign::Cactus, Sign::Shrub, Sign::Mangrove, Sign::Mesa,
];

#[derive(Default)]
pub struct Pen {
    sheet: Option<Sheet>,
    /// The last picture, kept while nothing moves.
    last: Option<(View, Rect, Arc<Vec<Symbol>>, Vec<Shape>)>,
}
impl Pen {
    /// Draw all that lies on the paper, and the frame around it.
    pub fn draw(&mut self, ui: &Ui, rect: Rect, area: Rect, v: &View, symbols: &Arc<Vec<Symbol>>, rivers: &[River], outline: &Outline) {
        let ppp = ui.ctx().pixels_per_point();
        if self.sheet.as_ref().is_none_or(|s| s.ppp != ppp) {
            self.sheet = Some(sheet(ui.ctx(), ppp));
            self.last = None;
        }
        let inner = rect.shrink2(MARGIN);
        if self.last.as_ref().is_none_or(|l| (l.0, l.1) != (*v, rect) || !Arc::ptr_eq(&l.2, symbols)) {
            let mut all = streams(v, area, inner, rivers);
            all.push(self.figures(v, area, inner, symbols, outline));
            self.last = Some((*v, rect, symbols.clone(), all));
        }
        ui.painter_at(inner).extend(self.last.as_ref().unwrap().3.iter().cloned());
        let p = ui.painter_at(rect);
        frame(&p, inner);
        rose(&p, inner.left_bottom() + vec2(74.0, -76.0), 50.0);
    }
    fn figures(&self, v: &View, area: Rect, inner: Rect, symbols: &[Symbol], outline: &Outline) -> Shape {
        let sheet = self.sheet.as_ref().unwrap();
        let mut on = places(v, area, inner.expand(40.0), symbols, |q| outline.land(q));
        // What stands further down the sheet stands in front.
        on.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
        let mut m = Mesh::with_texture(sheet.tex.id());
        for (q, i, size) in on {
            let (w, h) = BOX[shows(i) as usize];
            let r = Rect::from_min_size(q + vec2(-0.5 * w, -h + 3.0) * size, vec2(w, h) * size);
            m.add_rect_with_uv(r, sheet.uv[i], Color32::WHITE);
        }
        Shape::mesh(m)
    }
}

/// On flat maps the paint runs out before the poles, see `fantasy` in views.wgsl. Nothing is drawn on the bare paper beyond.
fn painted(v: &View, q: V3) -> bool {
    !matches!(v.kind, Projection::Equirect | Projection::Mollweide) || q.y.abs() < 0.982
}

/// Which symbols to draw: where, which drawing, and how much wide and high. They are equally large and equally close all over the sheet, however
/// the projection stretches the ground.
fn places(v: &View, area: Rect, seen: Rect, symbols: &[Symbol], land: impl Fn(V3) -> bool) -> Vec<(Pos2, usize, Vec2)> {
    let k = v.scale(area);
    // On a small planet full-sized mountains would hide the land they stand on.
    let small = (0.5 + k / 800.0).min(1.0);
    let mut on: Vec<(Pos2, &Symbol, f32, f32)> = vec![];
    for s in symbols.iter().filter(|s| painted(v, s.at)) {
        let free = s.sign.room() > 100.0;
        let small = if free { 1.0 } else { small };
        let room = s.sign.room() * small;
        // Past the scale where all of them are in view, they grow with the map.
        let grow = if free { 1.0 } else { (k * LEAST / room).clamp(1.0, 2.2) };
        let stretch = v.stretch(s.at);
        // At the rim of the globe there is no room to stand.
        if s.clear * k * stretch.sqrt() < room * grow || stretch < 0.2 {
            continue;
        }
        // Those a little way off count as neighbours, or ranges would end where the sheet does.
        if let Some(q) = v.project(area, s.at).filter(|q| seen.expand(90.0).contains(*q)) {
            on.push((q, s, s.size * small * grow, room * grow));
        }
    }
    let peaks: Vec<usize> = (0..on.len()).filter(|&i| on[i].1.sign == Sign::Peak).collect();
    for (&i, k) in peaks.iter().zip(crests(&peaks.iter().map(|&i| (on[i].0, on[i].3, on[i].1.top)).collect::<Vec<_>>())) {
        on[i].2 *= k;
    }
    on.into_iter()
        .filter(|s| seen.contains(s.0))
        .filter_map(|(q, s, size, _)| {
            let (q, size) = fit(|p| v.unproject(area, p).is_some_and(&land), q, s.sign, size)?;
            Some((q, drawing(s), size))
        })
        .collect()
}
/// How large to draw each mountain of a sheet, given its place, the room it takes and its height. The highest are the largest, compared with those around, so
/// that a map shows where the snowy crest of a range is and where its foothills. And a range runs out a little towards its sides and ends: a mountain is
/// larger the more others stand around it, learned from how Nortantis groups mountains into ranges.
fn crests(peaks: &[(Pos2, f32, f32)]) -> Vec<f32> {
    let mut order: Vec<usize> = (0..peaks.len()).collect();
    order.sort_by(|&a, &b| peaks[a].0.x.total_cmp(&peaks[b].0.x));
    // Calls `f` with every pair no farther apart than so many times their room, and how near they are, from 0 to 1.
    let pairs = |reach: f32, f: &mut dyn FnMut(usize, usize, f32)| {
        for (n, &i) in order.iter().enumerate() {
            let (q, wide) = (peaks[i].0, reach * peaks[i].1);
            for &j in order[n + 1..].iter().take_while(|&&j| peaks[j].0.x - q.x < wide) {
                let d = (peaks[j].0 - q).length_sq() / (wide * wide);
                if d < 1.0 {
                    f(i, j, 1.0 - d);
                }
            }
        }
    };
    let mut around = vec![1.0f32; peaks.len()];
    pairs(3.4, &mut |i, j, near| {
        around[i] += near;
        around[j] += near;
    });
    let (mut most, mut top) = (around.clone(), peaks.iter().map(|p| p.2.max(0.1)).collect::<Vec<_>>());
    pairs(3.4, &mut |i, j, _| {
        most[i] = most[i].max(around[j]);
        most[j] = most[j].max(around[i]);
    });
    // A summit counts for less the farther off it is. With one hard limit the foothills just beyond it would rise again.
    pairs(5.5, &mut |i, j, near| {
        let k = 0.4 + 0.6 * near;
        top[i] = top[i].max(k * peaks[j].2);
        top[j] = top[j].max(k * peaks[i].2);
    });
    let share = |own: f32, best: f32| ((own / best - 0.4) / 0.6).clamp(0.0, 1.0);
    (0..peaks.len()).map(|i| (0.55 + 0.67 * share(peaks[i].2.max(0.1), top[i])) * (0.85 + 0.15 * share(around[i], most[i]))).collect()
}

/// Rivers in blue-grey ink, wider towards the sea. The closer one looks, the smaller those that show.
fn streams(v: &View, area: Rect, inner: Rect, rivers: &[River]) -> Vec<Shape> {
    let k = v.scale(area);
    let km = 6371.0 / k;
    let step = ((2.6 * km / 8.0) as usize).max(1);
    let mut out = vec![];
    let ink = Color32::from_rgb(58, 74, 82);
    for r in rivers {
        let most = r.flow.iter().fold(0f32, |a, &b| a.max(b));
        let long = r.path.len() as f32 * 8.0 / km;
        if long < 16.0 || most < 1.1 * km {
            continue;
        }
        let mut run: Vec<Pos2> = vec![];
        let mut wide = 0.0;
        let mut flush = |run: &mut Vec<Pos2>, wide: f32| {
            if run.len() > 1 && run.iter().any(|q| inner.contains(*q)) {
                out.push(Shape::line(run.clone(), Stroke::new(wide, ink)));
            }
            let last = run.last().copied();
            run.clear();
            run.extend(last);
        };
        for i in (0..r.path.len()).step_by(step).chain([r.path.len() - 1]) {
            let q = v.project(area, r.path[i]).filter(|_| painted(v, r.path[i]));
            // Lakes break the line, and so do the edge of the map and that of the paint.
            let broken = q.is_none() || r.flow[i] <= 0.0 || run.last().is_some_and(|l| l.distance(q.unwrap()) > 60.0);
            if broken {
                flush(&mut run, wide);
                run.clear();
                if r.flow[i] <= 0.0 || q.is_none() {
                    continue;
                }
            }
            run.push(q.unwrap());
            let now = (0.45 + 0.55 * (r.flow[i] / (1.1 * km)).max(1.0).log10()).min(2.6) * (1.0 - 0.55 * i as f32 / r.path.len() as f32).max(0.45) * 1.25;
            if run.len() == 2 {
                wide = now;
            } else if (now - wide).abs() > 0.18 {
                flush(&mut run, wide);
                wide = now;
            }
        }
        flush(&mut run, wide);
    }
    out
}

fn shade(c: [f32; 3], a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, (a * 255.0) as u8)
}
/// A frame of light and dark lengths between two lines, as on old sea charts.
fn frame(p: &Painter, r: Rect) {
    let ink = shade(INK, 0.92);
    let paper = Color32::from_rgb(226, 206, 163);
    let wide = 6.0;
    p.rect_stroke(r, 0.0, Stroke::new(1.0, ink), StrokeKind::Middle);
    p.rect_stroke(r.expand(wide), 0.0, Stroke::new(1.0, ink), StrokeKind::Middle);
    p.rect_stroke(r.expand(wide + 3.0), 0.0, Stroke::new(2.0, ink), StrokeKind::Middle);
    for (n, from, along, out) in [
        ((r.width() / 38.0) as usize, r.left_top(), vec2(r.width(), 0.0), vec2(0.0, -wide)), ((r.width() / 38.0) as usize, r.left_bottom(), vec2(r.width(), 0.0), vec2(0.0, wide)),
        ((r.height() / 38.0) as usize, r.left_top(), vec2(0.0, r.height()), vec2(-wide, 0.0)), ((r.height() / 38.0) as usize, r.right_top(), vec2(0.0, r.height()), vec2(wide, 0.0)),
    ] {
        let n = n.max(2) | 1;
        for k in 0..n {
            let a = from + along * (k as f32 / n as f32) + out * 0.12;
            let b = from + along * ((k + 1) as f32 / n as f32) + out * 0.88;
            p.rect_filled(Rect::from_two_pos(a, b), 0.0, if k % 2 == 0 { ink } else { paper });
        }
    }
    for c in [r.left_top() + vec2(-wide, -wide), r.right_top() + vec2(0.0, -wide), r.left_bottom() + vec2(-wide, 0.0), r.right_bottom()] {
        p.rect_filled(Rect::from_min_size(c, vec2(wide, wide)), 0.0, paper);
        p.circle_filled(c + vec2(wide, wide) * 0.5, 1.7, Color32::from_rgb(150, 34, 20));
    }
}
fn rose(p: &Painter, c: Pos2, r: f32) {
    let ink = shade(INK, 0.92);
    let paper = Color32::from_rgb(236, 220, 182);
    let red = Color32::from_rgb(150, 34, 20);
    let at = |deg: f32, d: f32| c + vec2(deg.to_radians().sin(), -deg.to_radians().cos()) * d;
    let ring = |d: f32, w: f32| p.circle_stroke(c, d, Stroke::new(w, ink));
    p.circle_filled(c, r * 0.80, Color32::from_rgba_unmultiplied(236, 220, 182, 120));
    ring(r * 0.80, 1.4);
    ring(r * 0.74, 0.7);
    ring(r * 0.40, 0.7);
    for k in 0..32 {
        let a = k as f32 * 11.25;
        p.line_segment([at(a, r * 0.74), at(a, r * 0.80)], Stroke::new(0.7, ink));
    }
    // Points in two halves, one light and one dark: the smaller ones first.
    for (from, count, long, wide) in [(22.5, 8, 0.60, 0.13), (45.0, 4, 0.72, 0.17), (0.0, 4, 1.0, 0.20)] {
        for k in 0..count {
            let a = from + k as f32 * 360.0 / count as f32;
            let tip = at(a, r * long);
            let north = from == 0.0 && k == 0;
            let half = 180.0 / if from == 0.0 { 4.0 } else { count as f32 };
            for (side, c2) in [(-half, paper), (half, if north { red } else { ink })] {
                p.add(Shape::convex_polygon(vec![c, at(a + side, r * wide), tip], c2, Stroke::new(0.8, ink)));
            }
        }
    }
    p.circle_filled(c, r * 0.07, paper);
    p.circle_stroke(c, r * 0.07, Stroke::new(0.9, ink));
    // A lily marks the north.
    let n = at(0.0, r * 1.06);
    p.add(Shape::convex_polygon(vec![n + vec2(0.0, -11.0), n + vec2(2.8, -4.5), n + vec2(0.0, 1.0), n + vec2(-2.8, -4.5)], red, Stroke::new(0.7, ink)));
    for s in [-1.0, 1.0] {
        p.add(Shape::line(vec![n + vec2(0.0, 0.5), n + vec2(3.5 * s, -2.0), n + vec2(6.0 * s, -5.5), n + vec2(4.5 * s, -7.5)], Stroke::new(1.3, red)));
    }
    p.line_segment([n + vec2(-4.0, 1.0), n + vec2(4.0, 1.0)], Stroke::new(1.2, red));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Towards the poles of the rectangular map symbols once stood far apart, and at the rim of the globe they were smaller and crowded.
    #[test]
    fn symbols_are_as_large_and_as_close_all_over_the_sheet() {
        let mut r = tectonic::math::Rng::new(3);
        let mut symbols: Vec<Symbol> = vec![];
        for _ in 0..6000 {
            let at = r.dir();
            let clear = symbols.iter().map(|s| (s.at - at).len()).fold(2.0, f32::min);
            symbols.push(Symbol { at, sign: Sign::Peak, pick: 0, size: 1.0, top: 0.0, snow: 0.0, clear });
        }
        let area = Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 800.0));
        for (kind, zoom) in [(Projection::Globe, 1.0), (Projection::Equirect, 1.6), (Projection::Mollweide, 1.6), (Projection::Region, 0.75)] {
            let v = View { kind, lon: 20.0, lat: 0.0, zoom };
            let all = places(&v, area, area, &symbols, |_| true);
            // Away from the middle, by the way the projection squeezes or stretches.
            let far = |q: V3| if matches!(kind, Projection::Globe | Projection::Region) { q.dot(v.axes().2).acos().to_degrees() } else { q.lat_lon().0.abs() };
            // Mountains differ in size with their place in a range, but on average they are as large here as there. Right at the edge they shrink to stay on
            // the map.
            let size = |from: f32, to: f32| {
                let on: Vec<f32> = all.iter().filter(|p| (from..to).contains(&far(v.unproject(area, p.0).unwrap()))).map(|p| p.2.x).collect();
                on.iter().sum::<f32>() / on.len() as f32
            };
            assert!((size(30.0, 60.0) / size(0.0, 30.0) - 1.0).abs() < 0.08, "{kind:?}: symbols differ in size: {} and {}", size(0.0, 30.0), size(30.0, 60.0));
            let crowd = |from: f32, to: f32| {
                let inside = |p: Pos2| v.unproject(area, p).is_some_and(|q| (from..to).contains(&far(q)));
                let room = (0..700).flat_map(|x| (0..400).map(move |y| pos2(x as f32 * 2.0, y as f32 * 2.0))).filter(|&p| inside(p)).count() as f32 * 4.0;
                all.iter().filter(|p| inside(p.0)).count() as f32 / room * 1e4
            };
            let (near, off) = (crowd(0.0, 35.0), crowd(50.0, 70.0));
            assert!(near > 0.0 && (off / near - 1.0).abs() < 0.3, "{kind:?}: {near:.1} symbols in 100 x 100 points in the middle, {off:.1} farther out");
        }
    }

    /// Snow once came in three steps, by a rule of its own: the map could show a white peak where the satellite view had bare rock.
    #[test]
    fn a_mountain_wears_as_much_snow_as_it_has() {
        for sign in [Sign::Peak, Sign::Volcano] {
            for seed in 0..4 {
                let all = capped(sign, seed, 2.0);
                let white = |p: &Pad| p.px.iter().filter(|c| is_snow(c)).map(|c| c[3]).sum::<f32>();
                let full = white(&all[SNOW.len()]);
                assert!(full > 100.0 && white(&all[0]) < 0.01 * full, "{sign:?}: {} white pixels in full snow, {} when bare", full, white(&all[0]));
                for (p, share) in all[1..].iter().zip(SNOW) {
                    let is = white(p) / full;
                    assert!((is - share).abs() < 0.03, "{sign:?} {seed}: {:.0}% white, not {:.0}%", is * 100.0, share * 100.0);
                }
            }
            // And the nearest drawing is chosen, always of the same mountain.
            for (snow, step) in [(0.0, 0), (0.005, 0), (0.02, 1), (0.34, 5), (0.97, 12), (1.0, 12)] {
                let i = drawing(&Symbol { at: V3::default(), sign, pick: 13, size: 1.0, top: 0.0, snow, clear: 0.0 });
                let first = if step == 0 { sign as usize } else { SIGNS + (sign == Sign::Volcano) as usize * SNOW.len() + step - 1 };
                assert!(i == first * KINDS + 3 && shows(i) == sign, "{sign:?} with {snow} snow shows drawing {i}");
            }
        }
    }

    /// The paint of flat maps runs out before the poles. Trees once stood on the bare paper beyond, and rivers ran across it as straight lines.
    #[test]
    fn nothing_is_drawn_on_the_bare_paper_near_the_poles() {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 800.0));
        let symbols: Vec<Symbol> = (0..180).map(|k| Symbol { at: V3::from_lat_lon(k as f32 - 89.5, 20.0), sign: Sign::Conifer, pick: 0, size: 1.0, top: 0.0, snow: 0.0, clear: 2.0 }).collect();
        let mut river = River::default();
        river.path = (0..500).map(|k| V3::from_lat_lon(50.0 + k as f32 * 0.079, 20.0)).collect();
        river.flow = vec![1e4; river.path.len()];
        for (kind, bare) in [(Projection::Equirect, true), (Projection::Mollweide, true), (Projection::Globe, false), (Projection::Region, false)] {
            let v = View { kind, lon: 20.0, lat: if bare { 0.0 } else { 70.0 }, zoom: 1.0 };
            let trees = places(&v, area, area, &symbols, |_| true).into_iter().map(|p| p.0);
            let mut lines = vec![];
            for s in streams(&v, area, area, std::slice::from_ref(&river)) {
                if let Shape::Path(p) = s {
                    lines.extend(p.points);
                }
            }
            for (what, on) in [("trees", trees.collect::<Vec<_>>()), ("rivers", lines)] {
                let top = on.iter().map(|&p| v.unproject(area, p).unwrap().y.abs()).fold(0.0, f32::max);
                assert!(if bare { (0.9..0.983).contains(&top) } else { top > 0.99 }, "{kind:?}: {what} up to {:.1} degrees", top.asin().to_degrees());
            }
        }
    }

    /// The fantasy map of a planet from a file and the same places from orbit, to look at. No window is needed.
    /// `PLANET=some.planet PICTURES=out/map cargo test --release --bin tectonic draws_a_saved_planet -- --ignored`
    #[test]
    #[ignore]
    fn draws_a_saved_planet() {
        use tectonic::{atlas::Atlas, history::Frame, layers::{Kind, LAYERS}, render, saved, symbols::symbols};
        let (file, dir) = (std::env::var("PLANET").expect("PLANET names no file"), std::env::var("PICTURES").unwrap_or("out/map".into()));
        std::fs::create_dir_all(&dir).unwrap();
        let start = std::time::Instant::now();
        let told = |what: &str| eprintln!("{what} after {:.1} s", start.elapsed().as_secs_f32());
        let planet = saved::read(file.as_ref(), |_| ()).unwrap();
        told("read");
        let (f, seed) = (Frame::of(&planet.now), planet.info.p.seed);
        let a = Atlas::new(&f, 768, seed);
        let (signs, pictures, outline) = (Arc::new(symbols(&f, &a, seed)), Arc::new(render::Pictures::new(&a)), a.outline());
        told("worked out");
        // How much snow the mountains wear, next to how much of the ground around them is white from orbit.
        let peaks: Vec<&Symbol> = signs.iter().filter(|s| matches!(s.sign, Sign::Peak | Sign::Volcano)).collect();
        let mut parts = [0; 4];
        peaks.iter().for_each(|s| parts[(s.snow > 0.01) as usize + (s.snow > 0.33) as usize + (s.snow > 0.9) as usize] += 1);
        eprintln!("{} mountains and volcanoes: {} bare, {} up to a third white, {} up to nine tenths, {} more", peaks.len(), parts[0], parts[1], parts[2], parts[3]);
        let show = render::Overlays { boundaries: false, rivers: false, graticule: false, coast: false, detail: true, relief: 1.0, floor: 0.0, clouds: 0.0 };
        use Kind::{Fantasy, Satellite};
        // The app does this once, when the map first shows.
        let begun = std::time::Instant::now();
        sheet(&Context::default(), 1.5);
        eprintln!("{:.2} s for the sheet of symbols", begun.elapsed().as_secs_f32());
        for (name, what, kind, lat, lon, zoom) in [
            ("map", Fantasy, Projection::Equirect, 0.0, 30.0, 1.0), ("region", Fantasy, Projection::Region, 20.0, 30.0, 1.0), ("close", Fantasy, Projection::Region, 38.0, 25.0, 3.0),
            ("globe", Fantasy, Projection::Globe, 30.0, 60.0, 1.0), ("map_orbit", Satellite, Projection::Equirect, 0.0, 30.0, 1.0), ("close_orbit", Satellite, Projection::Region, 38.0, 25.0, 3.0),
        ] {
            let layer = LAYERS.iter().find(|l| l.kind == what).unwrap();
            let scene = Arc::new(render::Painter::default().scene(&f, layer));
            let (v, mut pen) = (View { kind, lat, lon, zoom }, Pen::default());
            let (w, h) = (1408, 1152);
            if what == Fantasy {
                let sheet = Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32) / 1.5);
                let mut on: Vec<(f32, bool)> = places(&v, sheet.shrink2(vec2(10.0, 44.0)), sheet, &signs, |q| outline.land(q)).into_iter()
                    .filter(|p| shows(p.1) == Sign::Peak).map(|p| (p.2.y, p.1 >= SIGNS * KINDS)).collect();
                on.sort_by(|a, b| b.0.total_cmp(&a.0));
                let white = |part: &[(f32, bool)]| 100.0 * part.iter().filter(|p| p.1).count() as f32 / part.len().max(1) as f32;
                let (n, all) = (on.len(), on.iter().filter(|p| p.1).count());
                let mean = |snow: bool| on.iter().filter(|p| p.1 == snow).map(|p| p.0).sum::<f32>() / on.iter().filter(|p| p.1 == snow).count().max(1) as f32;
                eprintln!("mountains and snow, {name}: {all} of {n} have some. Of as many of the tallest {:.0}% do. Mean size {:.2} with snow, {:.2} without", white(&on[..all]), mean(true), mean(false));
            }
            let px = render::offscreen::window(w, h, 1.5, |ui| {
                let rect = ui.max_rect();
                let area = rect.shrink2(vec2(10.0, 44.0));
                render::paint(ui, rect, area, scene.clone(), Some((what, pictures.clone())), None, v, show, None);
                if what == Fantasy {
                    pen.draw(ui, rect, area, &v, &signs, &a.rivers, &outline);
                }
            }).expect("no graphics card");
            let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(format!("{dir}/{name}.png")).unwrap()), w, h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&px).unwrap();
        }
        told("drawn");
    }

    /// Mountains were all alike once, a pattern and not a range. Then they were large in the middle of a range, whether high or not, and bare foothills stood as
    /// tall as the snowy summits beside them.
    #[test]
    fn the_highest_mountains_are_the_largest() {
        // A range five mountains wide and thirty long with its crest off the middle, and one mountain that stands alone.
        let height = |i: usize| [2.0, 2.6, 3.3, 5.0, 3.0][i % 5];
        let mut peaks: Vec<(Pos2, f32, f32)> = (0..150).map(|i| (pos2(24.0 * (i / 5) as f32, 24.0 * (i % 5) as f32 + 9.0 * (i / 5 % 2) as f32), 19.0, height(i))).collect();
        peaks.push((pos2(2000.0, 0.0), 19.0, 1.2));
        let k = crests(&peaks);
        for row in k[..150].chunks(5) {
            assert!(row[3] > 1.0 && row[3] > 1.35 * row[2] && row[2] > row[1] && row[1] > row[0], "{row:?}");
        }
        assert!(k[3] < 0.96 * k[15 * 5 + 3], "a range is as high at its end, {}, as in the middle, {}", k[3], k[15 * 5 + 3]);
        // Nothing nearby is higher than one that stands alone.
        assert!(k[150] > 1.15);
    }

    /// Mountains once stood out over the coasts of small islands.
    #[test]
    fn mountains_keep_to_their_islands() {
        let middle = pos2(300.0, 200.0);
        for (radius, least) in [(200.0, 1.0), (32.0, 0.6), (18.0, 0.0)] {
            let land = |p: Pos2| p.distance(middle) < radius;
            for sign in [Sign::Peak, Sign::Volcano, Sign::Hill, Sign::Mesa] {
                let Some((q, s)) = fit(land, middle, sign, 1.0) else {
                    assert!(least == 0.0, "no room for {sign:?} on an island {radius} wide");
                    continue;
                };
                assert!(s.x >= least && s.y >= s.x, "{sign:?} shrank to {s:?} on an island {radius} wide");
                let (w, h) = BOX[sign as usize];
                for (x, y) in ground(sign).0 {
                    assert!(land(q + vec2(x * w, -y * h) * s), "{sign:?} hangs over the coast of an island {radius} wide");
                }
            }
        }
        // At the tip of a cape it moves inland or shrinks.
        let cape = |p: Pos2| p.y > 200.0;
        let (q, _) = fit(cape, pos2(300.0, 204.0), Sign::Peak, 1.0).unwrap();
        assert!(q.y > 210.0);
        // A narrow island leaves a mountain more of its height than of its width.
        let (_, s) = fit(|p: Pos2| (p.x - 300.0).abs() < 13.0, middle, Sign::Peak, 1.0).unwrap();
        assert!(s.y > 1.3 * s.x && s.x > 0.4, "{s:?}");
        assert!(fit(|_| false, middle, Sign::Peak, 1.0).is_none() && fit(|_| false, middle, Sign::Ship, 1.0).is_some());
    }
}
