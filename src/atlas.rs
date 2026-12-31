//! The finished planet in far more detail than its grid. Height, water and colour are worked out once, on six square pictures
//! that wrap the globe, and the satellite view and the fantasy map are drawn from them.
//!
//! What the simulation knows stays as it is: how high each cell lies, whether it is land, its climate, plants and rivers. What lies between is
//! made up to fit. Coasts are fractal, more ragged where ice shaped them and smooth where waves reach loose sand. Then water runs over the land, gathers into
//! rivers and digs valleys, while each cell keeps its mean height. Canyons get the depth and width that the simulation has for them, the sea comes
//! into the troughs that ice dug below it, deltas grow at river mouths, and swamps fill the wettest ground, each as large as the simulation says.
use crate::biome::{Biome, Site};
use crate::grid::{Grid, R_EARTH};
use crate::history::{Frame, F};
use crate::math::*;
use crate::planet::cloud;
use crate::sky::Sky;
use rayon::prelude::*;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};

/// Pixels along the edge of a face: some 8 km each.
pub const SIZE: usize = 1536;
/// While time passes there is only time for some 30 km each.
pub const QUICK: usize = 384;
pub(crate) const NONE: u32 = u32::MAX;
/// Distance to the shore is known up to this, km. Also in views.wgsl.
pub const FAR: f32 = 700.0;

/// A square piece of the planet to look at from close by, flat against the sphere at its middle.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Window {
    pub mid: V3,
    pub east: V3,
    pub north: V3,
    /// Half its width, as the tangent of the angle.
    pub half: f32,
}
impl Window {
    /// Place in it, from -1 to 1 from left to right and from top to bottom.
    fn find(&self, q: V3) -> (f32, f32) {
        let d = q.dot(self.mid).max(1e-3) * self.half;
        (q.dot(self.east) / d, -q.dot(self.north) / d)
    }
    /// Is the place at least the share `rim` of its width away from the edge?
    pub fn has(&self, q: V3, rim: f32) -> bool {
        let (u, v) = self.find(q);
        q.dot(self.mid) > 0.0 && u.abs().max(v.abs()) < 1.0 - 2.0 * rim
    }
}

/// Six faces of a cube, in the order and with the axes that graphics cards use. Or a window in place of them all.
#[derive(Clone, Copy)]
pub struct Cube {
    pub n: usize,
    pub window: Option<Window>,
}
impl Cube {
    pub fn new(n: usize) -> Cube {
        Cube { n, window: None }
    }
    pub fn len(&self) -> usize {
        if self.window.is_some() { self.n * self.n } else { 6 * self.n * self.n }
    }
    /// Width of a pixel in the middle of a face, radians.
    pub fn pixel(&self) -> f32 {
        2.0 * self.window.map_or(1.0, |w| w.half) / self.n as f32
    }
    /// `u` and `v` run from -1 to 1 across a face. Beyond that lies the next face.
    fn face(f: usize, u: f32, v: f32) -> V3 {
        match f {
            0 => v3(1.0, -v, -u),
            1 => v3(-1.0, -v, u),
            2 => v3(u, 1.0, v),
            3 => v3(u, -1.0, -v),
            4 => v3(u, -v, 1.0),
            _ => v3(-u, -v, -1.0),
        }
    }
    fn split(&self, i: usize) -> (usize, i32, i32) {
        // Divisions are slow, and this is asked for every neighbour of every pixel.
        let (i, n) = (i as u32, self.n as u32);
        let row = i / n;
        let f = row / n;
        (f as usize, (i - row * n) as i32, (row - f * n) as i32)
    }
    fn beside(&self, f: usize, x: i32, y: i32) -> V3 {
        let at = |x: i32| (x as f32 + 0.5) / self.n as f32 * 2.0 - 1.0;
        match &self.window {
            Some(w) => w.mid + w.east * (at(x) * w.half) - w.north * (at(y) * w.half),
            None => Cube::face(f, at(x), at(y)),
        }
    }
    pub fn dir(&self, i: usize) -> V3 {
        let (f, x, y) = self.split(i);
        self.beside(f, x, y).norm()
    }
    /// Face, and place on it from -1 to 1.
    fn find(&self, q: V3) -> (usize, f32, f32) {
        if let Some(w) = &self.window {
            let (u, v) = w.find(q);
            return (0, u, v);
        }
        let (ax, ay, az) = (q.x.abs(), q.y.abs(), q.z.abs());
        if ax >= ay && ax >= az {
            if q.x > 0.0 { (0, -q.z / ax, -q.y / ax) } else { (1, q.z / ax, -q.y / ax) }
        } else if ay >= az {
            if q.y > 0.0 { (2, q.x / ay, q.z / ay) } else { (3, q.x / ay, -q.z / ay) }
        } else if q.z > 0.0 {
            (4, q.x / az, -q.y / az)
        } else {
            (5, -q.x / az, -q.y / az)
        }
    }
    /// km^2. Pixels shrink towards the corners of a face.
    pub fn area(&self, i: usize) -> f32 {
        let q = self.dir(i);
        (self.pixel() * R_EARTH).powi(2) * self.window.map_or(q.x.abs().max(q.y.abs()).max(q.z.abs()), |w| q.dot(w.mid)).powi(3)
    }
    pub fn at(&self, q: V3) -> usize {
        let (f, u, v) = self.find(q);
        let k = |u: f32| (((u + 1.0) * 0.5 * self.n as f32) as usize).min(self.n - 1);
        (f * self.n + k(v)) * self.n + k(u)
    }
    /// The pixel a step away, on the next face if need be. A window ends at its edge.
    pub fn step(&self, i: usize, dx: i32, dy: i32) -> usize {
        let (f, x, y) = self.split(i);
        let (x, y, n) = (x + dx, y + dy, self.n as i32);
        if x >= 0 && y >= 0 && x < n && y < n { (f * self.n + y as usize) * self.n + x as usize } else { self.at(self.beside(f, x, y)) }
    }
    /// A value between pixels.
    pub fn read(&self, v: &[f32], q: V3) -> f32 {
        self.read_by(|i| v[i], q)
    }
    fn read_by(&self, v: impl Fn(usize) -> f32, q: V3) -> f32 {
        let ([a, b, c, d], s, t) = self.around(q);
        lerp(lerp(v(a), v(b), s), lerp(v(c), v(d), s), t)
    }
    /// The four pixels around a place, and how far it lies from the first to the second and to the third.
    pub fn around(&self, q: V3) -> ([usize; 4], f32, f32) {
        let (f, a, b) = self.find(q);
        let k = |u: f32| (u + 1.0) * 0.5 * self.n as f32 - 0.5;
        let (a, b) = (k(a), k(b));
        let (x, y) = (a.floor(), b.floor());
        let n = self.n as i32;
        let at = |x: i32, y: i32| if x >= 0 && y >= 0 && x < n && y < n { (f * self.n + y as usize) * self.n + x as usize } else { self.at(self.beside(f, x, y)) };
        let (x, y, s, t) = (x as i32, y as i32, a - x, b - y);
        ([at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)], s, t)
    }
}
pub(crate) const EIGHT: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];

/// `fbm` with each layer turned against the last. Else the lattice of the noise shows as boxes along the axes.
fn fractal(p: V3, seed: u32, octaves: u32) -> f32 {
    const TURN: M3 = M3([v3(0.0, 0.8, 0.6), v3(-0.8, 0.36, -0.48), v3(-0.6, -0.48, 0.64)]);
    let (mut q, mut amp, mut sum) = (TURN.mul(p), 1.0, 0.0);
    for o in 0..octaves {
        sum += fbm(q, seed + o * 131, 1) * amp;
        q = TURN.mul(q) * 2.0;
        amp *= 0.5;
    }
    sum
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Water {
    Land,
    Sea,
    Lake,
}

/// A river from its mouth to its source.
#[derive(Default)]
pub struct River {
    pub path: Vec<V3>,
    /// Water, km^3/yr, at each point. None where a lake or ice lies.
    pub flow: Vec<f32>,
    /// The pixels it runs through, and all the water there.
    bed: Vec<(u32, f32)>,
}

/// What of a detailed planet is on show. Its land, waters, biomes and snow are always worked out, the rest only for those who look at it.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Parts {
    /// The colours seen from orbit.
    pub orbit: bool,
    /// The clouds over them.
    pub clouds: bool,
    /// The paint of the fantasy map.
    pub map: bool,
}
impl Parts {
    pub const ALL: Parts = Parts { orbit: true, clouds: true, map: true };
    /// What is in this one and not in the other.
    pub fn without(self, o: Parts) -> Parts {
        Parts { orbit: self.orbit && !o.orbit, clouds: self.clouds && !o.clouds, map: self.map && !o.map }
    }
    pub fn and(self, o: Parts) -> Parts {
        Parts { orbit: self.orbit || o.orbit, clouds: self.clouds || o.clouds, map: self.map || o.map }
    }
    pub fn none(self) -> bool {
        self == Parts::default()
    }
}

/// What nobody has asked for is empty.
pub struct Atlas {
    pub t: f32,
    pub cube: Cube,
    /// Height above the sea, km; the surface of lakes, the bottom of the sea.
    pub height: Vec<f32>,
    /// Land that rivers have built out into the sea.
    pub(crate) delta: Vec<bool>,
    pub water: Vec<Water>,
    /// Distance to the nearest shore of sea or lake, km, positive on land.
    pub coast: Vec<f32>,
    /// What kind of country each pixel is, as a `Biome`.
    pub biome: Vec<u8>,
    /// What a camera in orbit sees, sRGB. The last value is how much it shines: 255 for the sea, 250 for lakes. It is there even if the colours are not, as it
    /// tells the fantasy map where ice lies on the sea.
    pub color: Vec<[u8; 4]>,
    /// How much of each pixel lies under snow or ice there: 255 for all of it.
    pub snow: Vec<u8>,
    /// Watercolours of the fantasy map, as what they leave of the paper's light, on a cube a quarter as fine. The last value has no meaning.
    pub wash: Vec<[u8; 4]>,
    /// On the same cube, how much of the land is grass, thick forest, sand and ice.
    pub cover: Vec<[u8; 4]>,
    /// How large the land with the nearest shore is, see `lands`.
    pub isles: Vec<u8>,
    pub rivers: Vec<River>,
    /// Clouds of a day, for the whole planet only, and on the cube of `wash` the share of the sky that they usually cover.
    pub sky: Sky,
    pub cloudy: Vec<u8>,
    /// What it takes to work out the colours later.
    pub(crate) kept: Option<Kept>,
}
/// See `Look`.
pub(crate) struct Kept {
    flow: Vec<f32>,
    dry: Vec<f32>,
    plain: Vec<f32>,
}

/// Where the land is, in one bit for each pixel. Lakes count as land.
pub struct Outline {
    cube: Cube,
    bits: Vec<u64>,
}
impl Outline {
    pub fn land(&self, q: V3) -> bool {
        let i = self.cube.at(q);
        self.bits[i / 64] >> (i % 64) & 1 == 1
    }
}
impl Atlas {
    pub fn outline(&self) -> Outline {
        Outline { cube: self.cube, bits: self.water.chunks(64).map(|c| c.iter().enumerate().fold(0, |b, (k, w)| b | ((*w != Water::Sea) as u64) << k)).collect() }
    }
}

/// The same with a spread of about 1. Each octave has `keep` times the height of the one before: 0.5 is smooth, 0.65 rough.
fn country(p: V3, seed: u32, octaves: u32, keep: f32) -> f32 {
    const TURN: M3 = M3([v3(0.0, 0.8, 0.6), v3(-0.8, 0.36, -0.48), v3(-0.6, -0.48, 0.64)]);
    let (mut q, mut amp, mut sum, mut all) = (TURN.mul(p), 1.0, 0.0, 0.0);
    for o in 0..octaves {
        sum += fbm(q, seed + o * 131, 1) * amp;
        all += amp * amp;
        q = TURN.mul(q) * 2.0;
        amp *= keep;
    }
    sum / (0.18 * all.sqrt())
}

/// A piece of ground as its plate knows it, for noise that travels with the rock: a place in the frame of the plate, which plate, and its share.
/// Near an edge two or three plates have a share, or the noise would tear there.
#[derive(Clone, Copy, Default)]
struct Rock {
    at: [(V3, u32, f32); 3],
    n: usize,
}
impl Rock {
    fn noise(&self, scale: f32, seed: u32, octaves: u32) -> f32 {
        self.at[..self.n].iter().map(|(x, _, w)| fractal(*x * scale, seed, octaves) * w).sum()
    }
    /// Noise of spread 1 with waves of so many km and shorter, whatever the size of the cells.
    fn country(&self, km: f32, seed: u32, octaves: u32, keep: f32) -> f32 {
        self.at[..self.n].iter().map(|(x, _, w)| country(*x * (R_EARTH / km), seed, octaves, keep) * w).sum()
    }
    /// Rock some way off.
    fn aside(&self, f: &Frame, way: V3) -> Rock {
        let mut r = *self;
        r.at[..self.n].iter_mut().for_each(|(x, k, _)| *x = *x + f.plates[*k as usize].1.tmul(way));
        r
    }
    /// Noise in all three directions.
    fn bend(&self, f: &Frame, scale: f32, seed: u32, octaves: u32) -> V3 {
        self.at[..self.n].iter().fold(V3::ZERO, |sum, &(x, k, w)| {
            let x = x * scale;
            sum + f.plates[k as usize].1.mul(v3(fractal(x, seed, octaves), fractal(x, seed + 1, octaves), fractal(x, seed + 2, octaves))) * w
        })
    }
}

/// What the picture takes from the grid.
struct Ground<'a> {
    f: &'a Frame,
    g: &'a Grid,
    /// 1 well inside land, -1 out at sea.
    shore: Vec<f32>,
    land: Vec<bool>,
    /// How ragged a coast is, and how rugged the ground, km.
    ragged: Vec<f32>,
    rugged: Vec<f32>,
    /// For each cell on land the nearest at sea, and the other way round.
    across: Vec<u32>,
    /// See `deep_sea` and `algae`.
    ocean: Vec<f32>,
    algae: Vec<f32>,
    seed: u32,
}
/// The three cells around a pixel, with their shares.
#[derive(Clone, Copy, Default)]
struct Spot {
    id: [u32; 3],
    w: [f32; 3],
}
impl Spot {
    fn mix(&self, v: impl Fn(usize) -> f32) -> f32 {
        (0..3).map(|k| v(self.id[k] as usize) * self.w[k]).sum()
    }
    /// The same over some of the cells only, if they have any share.
    fn mix_of(&self, on: impl Fn(usize) -> bool, v: impl Fn(usize) -> f32) -> Option<f32> {
        let (s, w) = (0..3).filter(|&k| on(self.id[k] as usize)).fold((0.0, 0.0), |t, k| (t.0 + v(self.id[k] as usize) * self.w[k], t.1 + self.w[k]));
        (w > 0.0).then(|| s / w)
    }
}

/// Coasts, measured as the real ones were: squares of 67 x 67 pixels of 7.5 km, apart from each other, with 30 to 70% sea and a shore in
/// the middle. For each the middle, how many sides of pixels part land from sea, and how many pieces the land has. Water of up to 300 pixels is
/// not the sea.
#[cfg(test)]
pub(crate) fn coasts(f: &Frame, seed: u32) -> Vec<(V3, usize, usize)> {
    const N: usize = 67;
    const TRIES: usize = 60_000;
    let ground = Ground::new(f, seed);
    let sea = |q: V3| {
        let r = ground.rock(f.under(q));
        ground.lie(&r, &ground.spot(q, &r)).1 == Water::Sea
    };
    // The pieces of one kind, each as the pixels it holds.
    let pieces = |m: &[bool], kind: bool| {
        let (mut seen, mut all) = (vec![false; N * N], vec![]);
        for s in 0..N * N {
            if m[s] != kind || seen[s] {
                continue;
            }
            seen[s] = true;
            let (mut piece, mut k) = (vec![s], 0);
            while k < piece.len() {
                let i = piece[k];
                k += 1;
                for (on, j) in [(i % N > 0, i.wrapping_sub(1)), (i % N + 1 < N, i + 1), (i >= N, i.wrapping_sub(N)), (i + N < N * N, i + N)] {
                    if on && m[j] == kind && !seen[j] {
                        seen[j] = true;
                        piece.push(j);
                    }
                }
            }
            all.push(piece);
        }
        all
    };
    let off = |q: V3, x: f32, y: f32| {
        let (e, n) = q.east_north();
        (q + (e * x + n * y) * (1.0 / R_EARTH)).norm()
    };
    let near: Vec<V3> = (0..TRIES).into_par_iter().map(|k| {
        let k = (k * 7919 % TRIES) as f32;
        let z = 1.0 - 2.0 * (k + 0.5) / TRIES as f32;
        let (r, t) = ((1.0 - z * z).sqrt(), k * 2.399_963);
        v3(r * t.cos(), z, r * t.sin())
    }).filter(|&q| {
        let here = sea(q);
        [(22.0, 0.0), (-22.0, 0.0), (0.0, 22.0), (0.0, -22.0)].iter().any(|&(x, y)| sea(off(q, x, y)) != here)
    }).collect();
    let mut all: Vec<(V3, usize, usize)> = vec![];
    for q in near {
        if all.iter().any(|x| x.0.dot(q) > (400.0 / R_EARTH).cos()) {
            continue;
        }
        let at = |i: usize| (i as f32 - (N / 2) as f32) * 7.5;
        let mut m: Vec<bool> = (0..N * N).into_par_iter().map(|i| sea(off(q, at(i % N), at(i / N)))).collect();
        pieces(&m, true).iter().filter(|p| p.len() <= 300).flatten().for_each(|&i| m[i] = false);
        let wet = m.iter().filter(|x| **x).count() as f32 / (N * N) as f32;
        if (0.3..=0.7).contains(&wet) {
            let shore = (0..N * N).map(|i| (i % N + 1 < N && m[i] != m[i + 1]) as usize + (i + N < N * N && m[i] != m[i + N]) as usize).sum();
            all.push((q, shore, pieces(&m, false).len()));
        }
    }
    all
}

/// Whether the maps draw land at a point.
#[cfg(test)]
pub(crate) fn drawn(f: &Frame, seed: u32) -> impl Fn(V3) -> bool + Sync + '_ {
    let ground = Ground::new(f, seed);
    move |q| {
        let r = ground.rock(f.under(q));
        ground.lie(&r, &ground.spot(q, &r)).1 != Water::Sea
    }
}
/// Length of the shores of each `kind`, km, by rulers of several widths: the area within so many km of a shore, over twice that. Each place
/// counts for the nearest shore only, or short pieces of one kind between those of another would seem too long to a wide ruler. The shores are those of a map with
/// pixels of 0.6 degrees, on which most of 3 x 3 points decide. Water of less than 17,000 km^2 is not the sea.
#[cfg(test)]
pub(crate) fn rulers<const N: usize>(land: impl Fn(V3) -> bool + Sync, kind: impl Fn(V3) -> usize, wide: &[f32]) -> [Vec<f32>; N] {
    const W: usize = 600;
    const H: usize = 300;
    const POINTS: usize = 80_000;
    // Up to three pixels to each side, from the north pole and the date line.
    let at = |y: f32, x: f32| V3::from_lat_lon(90.0 - 0.6 * y, 0.6 * x - 180.0);
    let mut map: Vec<bool> = (0..W * H).into_par_iter().map(|i| (0..9).filter(|k| land(at((i / W) as f32 + (k / 3) as f32 / 3.0 + 1.0 / 6.0, (i % W) as f32 + (k % 3) as f32 / 3.0 + 1.0 / 6.0))).count() >= 5).collect();
    let mut seen = map.clone();
    for i in 0..W * H {
        if seen[i] {
            continue;
        }
        seen[i] = true;
        let (mut pond, mut k, mut area) = (vec![i], 0, 0.0);
        while k < pond.len() {
            let (y, x) = (pond[k] / W, pond[k] % W);
            area += (90.0 - 0.6 * (y as f32 + 0.5)).to_radians().cos() * (0.6f32.to_radians() * R_EARTH).powi(2);
            k += 1;
            for (go, j) in [(true, y * W + (x + 1) % W), (true, y * W + (x + W - 1) % W), (y > 0, (y * W + x).wrapping_sub(W)), (y + 1 < H, (y + 1) * W + x)] {
                if go && !seen[j] {
                    seen[j] = true;
                    pond.push(j);
                }
            }
        }
        if area < 17_000.0 {
            pond.iter().for_each(|&j| map[j] = true);
        }
    }
    let mut shore: Vec<(V3, usize)> = vec![];
    for i in 0..W * H {
        let (y, x) = (i / W, i % W);
        let side = (map[i] != map[y * W + (x + 1) % W]).then(|| at(y as f32 + 0.5, x as f32 + 1.0));
        let foot = (y + 1 < H && map[i] != map[(y + 1) % H * W + x]).then(|| at(y as f32 + 1.0, x as f32 + 0.5));
        side.into_iter().chain(foot).for_each(|q| shore.push((q, kind(q))));
    }
    let far: Vec<(f32, usize)> = (0..POINTS).into_par_iter().map(|k| {
        let z = 1.0 - 2.0 * (k as f32 + 0.5) / POINTS as f32;
        let (r, t) = ((1.0 - z * z).sqrt(), (k as f64 * 2.399_963_229_728_653 % std::f64::consts::TAU) as f32);
        let q = v3(r * t.cos(), z, r * t.sin());
        // The straight line through the Earth keeps its digits at short distances, unlike the angle.
        let (d, kind) = shore.iter().fold((4.0, 0), |best, s| {
            let d = (s.0 - q).dot(s.0 - q);
            if d < best.0 { (d, s.1) } else { best }
        });
        (2.0 * R_EARTH * (0.5 * d.sqrt()).min(1.0).asin(), kind)
    }).collect();
    let each = 2.0 * std::f32::consts::TAU * R_EARTH * R_EARTH / POINTS as f32;
    std::array::from_fn(|n| wide.iter().map(|&r| each * far.iter().filter(|x| x.1 == n && x.0 < r).count() as f32 / (2.0 * r)).collect())
}

/// How open the sea is off each cell: the share of sea around the openest place within 700 km. Waves need room to grow.
fn openness(g: &Grid, land: &[bool]) -> Vec<f32> {
    let mut open: Vec<f32> = land.iter().map(|&l| !l as u8 as f32).collect();
    let mut each = |rounds: f32, f: &(dyn Fn(&[f32], usize) -> f32 + Sync)| {
        for _ in 0..rounds.round().max(1.0) as usize {
            open = (0..g.n).into_par_iter().map(|i| f(&open, i)).collect();
        }
    };
    // Blurred by 233 km, as over a disc as large as a quarter of the ring from 360 to 1000 km around.
    each(2.0 * (233.0 / g.dx).powi(2), &|v, i| 0.5 * (v[i] + g.nb(i).iter().map(|&j| v[j as usize]).sum::<f32>() / g.nn[i] as f32));
    each(700.0 / g.dx, &|v, i| g.nb(i).iter().fold(v[i], |a, &j| a.max(v[j as usize])));
    open
}

/// How much of the surroundings, some 200 km, is deep sea.
fn deep_sea(f: &Frame) -> Vec<f32> {
    let g = &*f.grid;
    let mut v: Vec<f32> = (0..g.n).map(|i| if f.land(i) { 0.0 } else { smooth(0.15, 0.5, -f.get(F::Z, i)) }).collect();
    for _ in 0..(2.0 * (200.0 / g.dx).powi(2)).ceil() as usize {
        v = (0..g.n).into_par_iter().map(|i| 0.5 * (v[i] + g.nb(i).iter().map(|&j| v[j as usize]).sum::<f32>() / g.nn[i] as f32)).collect();
    }
    v
}

/// Algae in the sea, as the logarithm of mg of their green per m^3. They need what deep water and land bring them. So the sea is richest near land, where the wind
/// draws up deep water and where cold stirs it, and the middle of warm oceans is as empty as a desert. The numbers are fitted to a year of NASA's maps, over
/// a map of the Earth with simulated winds and warmth, see `seas_are_green_where_the_real_ones_are`. `across` gives the land nearest to each cell.
fn algae(f: &Frame, land: &[bool], across: &[u32]) -> Vec<f32> {
    let g = &*f.grid;
    let sea: Vec<bool> = land.iter().map(|l| !l).collect();
    let wind: Vec<V3> = (0..g.n).map(|i| { let (e, n) = g.pos[i].east_north(); e * f.get(F::WindE, i) + n * f.get(F::WindN, i) }).collect();
    let mut up = crate::planet::wells_up(g, &sea, &wind, 24.0 / crate::planet::day_length(f.t));
    // The fit was made with cells of 480 km.
    for _ in 0..(2.0 * (200.0 / g.dx).powi(2)).round() as usize {
        up = (0..g.n).into_par_iter().map(|i| {
            let (sum, n) = g.nb(i).iter().filter(|&&j| sea[j as usize]).fold((0.0, 0.0), |s, &j| (s.0 + up[j as usize], s.1 + 1.0));
            if n > 0.0 { 0.5 * (up[i] + sum / n) } else { up[i] }
        }).collect();
    }
    // Until some 660 million years ago there were hardly more than bacteria (a third as much is assumed).
    let young = 0.5 * smooth(-600.0, -720.0, f.t);
    (0..g.n).into_par_iter().map(|i| {
        let far = if across[i] == NONE { 1e4 } else { (g.pos[i].dot(g.pos[across[i] as usize]).clamp(-1.0, 1.0).acos() * R_EARTH - 0.5 * g.dx).max(30.0) };
        0.23 * smooth(20.0, 10.0, f.get(F::Temp, i)) + 0.15 * (up[i] / 28.5).tanh() + 0.89 * (-far / 1380.0).exp() - 1.42 - young
    }).collect()
}
#[cfg(test)]
pub(crate) fn sea_life(f: &Frame) -> Vec<f32> {
    Ground::new(f, 1).algae
}

impl<'a> Ground<'a> {
    fn new(f: &'a Frame, seed: u32) -> Ground<'a> {
        let g = &*f.grid;
        let land: Vec<bool> = (0..g.n).map(|i| f.land(i)).collect();
        let around = |i: usize, v: &dyn Fn(usize) -> f32| g.nb(i).iter().map(|&j| v(j as usize)).sum::<f32>() / g.nn[i] as f32;
        let sign = |i: usize| if land[i] { 1.0 } else { -1.0 };
        let shore = (0..g.n).map(|i| sign(i) * (0.55 + 0.45 * sign(i) * around(i, &sign)).max(0.2)).collect();
        let z = |i: usize| f.get(F::Z, i).max(-0.3);
        let rugged: Vec<f32> = (0..g.n).map(|i| around(i, &|j| (z(j) - z(i)).abs()) * 0.55 + f.get(F::Valley, i) * 0.45 + 0.02).collect();
        let mut across = vec![NONE; g.n];
        let mut edge: Vec<u32> = vec![];
        for i in 0..g.n {
            if let Some(&j) = g.nb(i).iter().find(|&&j| land[j as usize] != land[i]) {
                across[i] = j;
                edge.push(i as u32);
            }
        }
        while !edge.is_empty() {
            let mut next = vec![];
            for i in edge {
                for &j in g.nb(i as usize) {
                    if across[j as usize] == NONE {
                        across[j as usize] = across[i as usize];
                        next.push(j);
                    }
                }
            }
            edge = next;
        }
        let open = openness(g, &land);
        let algae = algae(f, &land, &across);
        let mut ground = Ground { f, g, shore, land, ragged: vec![], rugged, across, ocean: deep_sea(f), algae, seed };
        ground.ragged = (0..g.n).into_par_iter().map(|i| ground.crinkle(i, open[i])).collect();
        ground
    }
    /// How far the coast of a cell strays, as a share of the cell, about. The numbers are fitted so that the land of the real Earth, given in cells,
    /// gets coasts as crinkly as they really are, see `coasts_are_as_ragged_as_on_the_real_earth`. In 249 real squares of 500 km, seen in pixels
    /// of 7.5 km, the shore is 1.5 times as long where ice sheets lay, 1.4 times as long around seas closed in by land as on open ones, and no
    /// longer below mountains than below plains. Where waves come in from the open sea, sandy coasts are the smoothest: 92 pixels in 15 squares.
    fn crinkle(&self, i: usize, open: f32) -> f32 {
        let f = self.f;
        let iced = (0.9 * smooth(0.0, 0.6, f.get(F::Glacial, i))).max(sat(f.get(F::Fjord, i) * 4.0 + f.get(F::Dug, i) * 3.0));
        let sand = sat(f.get(F::Delta, i) * 2.0 + (f.get(F::Sand, i) - 0.25) * 2.5) * sat(f.get(F::Sed, i) / 0.3);
        let waves = smooth(0.7, 0.95, open);
        // Most of the spread goes with nothing that the simulation knows, only from one region to the next.
        let region = self.rock(self.g.pos[i]).country(1500.0, self.seed + 57, 2, 0.5);
        (0.6 * (1.0 + iced) * (0.9 * region).exp() * lerp(1.4, 1.0, waves) * (1.0 - 0.6 * waves * sand * (1.0 - iced))).min(4.0)
    }
    /// The rock at each pixel, and the cells around it.
    fn places(&self, c: Cube) -> (Vec<Rock>, Vec<Spot>) {
        let rocks: Vec<Rock> = (0..c.len()).into_par_iter().map(|i| self.rock(self.f.under(c.dir(i)))).collect();
        let spots = (0..c.len()).into_par_iter().map(|i| self.spot(c.dir(i), &rocks[i])).collect();
        (rocks, spots)
    }
    /// The rock at a place on the grid.
    fn rock(&self, p: V3) -> Rock {
        let (id, w) = self.g.bary(p);
        let mut r = Rock::default();
        for (&c, w) in id.iter().zip(w) {
            let k = self.f.plate[c as usize] as u32;
            if let Some(e) = r.at[..r.n].iter_mut().find(|e| e.1 == k) {
                e.2 += w;
            } else if w > 0.0 {
                r.at[r.n] = (self.f.plates[k as usize].1.tmul(p), k, w);
                r.n += 1;
            }
        }
        r
    }
    fn spot(&self, q: V3, r: &Rock) -> Spot {
        // Bend the grid's straight lines.
        let cell = self.g.dx / R_EARTH;
        let bend = r.bend(self.f, 0.45 / cell, self.seed + 1, 4);
        let (id, w) = self.g.bary((self.f.under(q) + bend * (cell * 0.75)).norm());
        let w = w.map(|w| w * w * (3.0 - 2.0 * w));
        let sum: f32 = w.iter().sum();
        Spot { id, w: w.map(|x| x / sum) }
    }
    /// Height before water shaped it, and what covers it.
    fn lie(&self, r: &Rock, s: &Spot) -> (f32, Water) {
        let seed = self.seed;
        let cell = self.g.dx / R_EARTH;
        let f = self.f;
        let octaves = 6;
        let edge = s.mix(|i| self.shore[i]);
        let rough = if edge.abs() < 1.0 { 0.32 * r.country(self.g.dx / 0.9, seed + 11, octaves, 0.75) } else { 0.0 };
        let edge = edge + rough * s.mix(|i| self.ragged[i]) * (1.0 - edge * edge).max(0.0).sqrt();
        let z = |i: usize| f.get(F::Z, i);
        if edge <= 0.0 {
            let deep = s.mix_of(|i| !self.land[i], z).unwrap_or(0.0).min(-0.004);
            let hills = r.noise(1.6 / cell, seed + 23, 5) * 0.35 * smooth(0.3, 3.0, -deep);
            return ((deep * sat(-edge * 1.6).powf(1.3) + hills * sat(-edge * 2.0)).min(-0.003), Water::Sea);
        }
        let full = |i: usize| f.get(F::Lake, i) > 0.004 && self.land[i];
        let lake = s.mix(|i| full(i) as u8 as f32);
        // Lakes fill the hollows of uneven ground, so their shores are as ragged as coasts.
        let bent = if lake > 0.0 && lake < 1.0 { 0.32 * r.country(self.g.dx / 0.9, seed + 12, octaves, 0.75) } else { 0.0 };
        if lake + 0.7 * bent > 0.42 {
            if let Some(level) = (0..3).map(|k| s.id[k] as usize).find(|&i| full(i)).map(|i| z(i) + f.get(F::Lake, i)) {
                return (level.max(0.002), Water::Lake);
            }
        }
        let high = s.mix_of(|i| self.land[i], z).unwrap_or(0.0).max(0.01);
        // Ridges: noise folded over at its middle.
        let folds = 0.55 - 2.2 * r.noise(0.8 / cell, seed + 37, octaves).abs();
        let bumps = r.noise(2.4 / cell, seed + 41, 5);
        let hills = s.mix(|i| self.rugged[i]) * (folds * 0.8 + bumps * 0.7);
        ((high * sat(edge * 1.7).powf(0.8) + hills * sat(edge * 2.0)).max(0.003), Water::Land)
    }
}

/// How water leaves each pixel, in an order in which every pixel comes after the one it drains to.
struct Drains {
    order: Vec<u32>,
    to: Vec<u32>,
}
/// Small bumps that turn water aside where the ground hardly slopes. They ride on the plate.
fn bumps(c: Cube, rocks: &[Rock], seed: u32) -> Vec<f32> {
    // The usual size of the noise is 0.18, here 1.
    rocks.par_iter().map(|r| r.noise(0.55 / c.pixel(), seed + 211, 1) / 0.18).collect()
}
/// Fill the land from the sea inwards, always at the lowest rim (Barnes et al. 2014). On an even slope the steepest way down is the same everywhere,
/// and rivers would run side by side as if drawn with a ruler. `bumps` decide between ways that are nearly as steep, so that they wind and join.
fn drain(c: Cube, h: &[f32], water: &[Water], sinks: &[u32], bumps: &[f32]) -> Drains {
    /// They are lower than this, km.
    const LOW: f32 = 0.01;
    let mut to = vec![NONE; c.len()];
    let mut seen: Vec<bool> = water.iter().map(|&w| w == Water::Sea).collect();
    let mut order = Vec::with_capacity(c.len() / 2);
    let key = |z: f32| (z * 1e5) as i32;
    let mut edge: BinaryHeap<Reverse<(i32, u32)>> = BinaryHeap::new();
    for &i in sinks {
        if !seen[i as usize] {
            seen[i as usize] = true;
            edge.push(Reverse((key(h[i as usize]), i)));
        }
    }
    let shores: Vec<(u32, u32)> = (0..c.len())
        .into_par_iter()
        .filter(|&i| water[i] != Water::Sea)
        .filter_map(|i| EIGHT.iter().map(|&(x, y)| c.step(i, x, y)).find(|&j| water[j] == Water::Sea).map(|j| (i as u32, j as u32)))
        .collect();
    for (i, j) in shores {
        if !seen[i as usize] {
            seen[i as usize] = true;
            to[i as usize] = j;
            edge.push(Reverse((key(h[i as usize]), i)));
        }
    }
    while let Some(Reverse((z, i))) = edge.pop() {
        order.push(i);
        for (x, y) in EIGHT {
            let j = c.step(i as usize, x, y);
            if !seen[j] {
                seen[j] = true;
                to[j] = i;
                let bump = 0.7 * bumps[j] * (h[j] - h[i as usize]).abs().min(LOW);
                // Across flat ground and filled hollows, where only the way counts, some steps are longer than others.
                let step = 1 + (8.0 * (bumps[j] + 1.5).clamp(0.0, 3.0)) as i32;
                edge.push(Reverse((key(h[j] + bump).max(z + step), j as u32)));
            }
        }
    }
    Drains { order, to }
}

impl Atlas {
    /// Everything there is to see.
    pub fn new(f: &Frame, n: usize, seed: u64) -> Atlas {
        Atlas::unless(f, n, seed, Parts::ALL, |_| true).unwrap()
    }
    /// `go_on` hears how far the work is, 0..1, and says whether it is still wanted.
    pub fn unless(f: &Frame, n: usize, seed: u64, parts: Parts, go_on: impl Fn(f32) -> bool + Sync) -> Option<Atlas> {
        let Land { ground, spots, rocks, nearest, shaped, rivers } = Land::unless(f, n, seed, &go_on)?;
        ground.finish(Cube::new(n), &spots, &rocks, &nearest, shaped, rivers, parts, go_on)
    }
    /// Work out parts that were left out before, the same as they would have been then. Nothing else is in the result.
    pub fn more(&self, f: &Frame, seed: u64, parts: Parts, go_on: impl Fn(f32) -> bool + Sync) -> Option<Atlas> {
        let (c, ground) = (self.cube, Ground::new(f, mixed(seed)));
        let mut color = vec![];
        if let (true, Some(k)) = (parts.orbit, &self.kept) {
            let (rocks, spots) = ground.places(c);
            if !go_on(0.3) {
                return None;
            }
            let look = Look { g: &ground, c, spots: &spots, rocks: &rocks, h: &self.height, water: &self.water, coast: &self.coast, flow: &k.flow, dry: &k.dry, plain: &k.plain, delta: &self.delta, seed: ground.seed, alive: alive(f) };
            let patches: Vec<[f32; 2]> = (0..c.len()).into_par_iter().map(|i| look.patches(i)).collect();
            if !go_on(0.5) {
                return None;
            }
            color = paint(&look, &patches, true).0;
        }
        if !go_on(0.8) {
            return None;
        }
        let rest = ground.rest(c, &self.biome, &self.water, parts);
        go_on(1.0).then_some(Atlas { color, ..rest })
    }
    /// Nothing but its size.
    pub(crate) fn empty(t: f32, cube: Cube) -> Atlas {
        Atlas {
            t, cube, height: vec![], delta: vec![], water: vec![], coast: vec![], biome: vec![], color: vec![], snow: vec![], wash: vec![], cover: vec![], isles: vec![], rivers: vec![],
            sky: Sky::clear(), cloudy: vec![], kept: None,
        }
    }
    /// The same planet seen from close by: a window of `n` by `n` pixels with all that the wide picture `a` shows, and what is too small for it.
    /// Its coasts, woods and hills have finer bends, and water digs small valleys on its way to the rivers that are already there.
    pub fn closer(f: &Frame, a: &Atlas, w: Window, n: usize, seed: u64, go_on: impl Fn(f32) -> bool + Sync) -> Option<Atlas> {
        let c = Cube { n, window: Some(w) };
        let seed = mixed(seed);
        let ground = Ground::new(f, seed);
        let (wide, fine) = (a.cube.pixel(), c.pixel());
        let all = |v: &(dyn Fn(usize) -> f32 + Sync)| (0..c.len()).into_par_iter().map(v).collect::<Vec<f32>>();
        let q: Vec<V3> = (0..c.len()).into_par_iter().map(|i| c.dir(i)).collect();
        let rocks: Vec<Rock> = q.par_iter().map(|&q| ground.rock(f.under(q))).collect();
        let spots: Vec<Spot> = q.par_iter().zip(&rocks).map(|(&q, r)| ground.spot(q, r)).collect();
        let nearest: Vec<u32> = q.par_iter().map(|&q| f.grid.nearest(f.under(q))).collect();
        if !go_on(0.2) {
            return None;
        }
        // Shift what the wide picture shows by up to one of its pixels. That turns their steps into bays and spurs.
        const WAVE: f32 = 3.0;
        let layers = (WAVE * wide / (2.0 * fine)).log2().ceil().clamp(1.0, 7.0) as u32;
        let from: Vec<V3> = q.par_iter().zip(&rocks).map(|(&q, r)| (q + r.bend(f, 1.0 / (WAVE * wide), seed + 101, layers) * (1.1 * wide)).norm()).collect();
        // Between two pixels the shore runs midway. Distances alone would shrink a bay or an island of a single pixel to a dot, because they are next to nothing there.
        let shore = all(&|i| {
            let (far, side) = (a.cube.read(&a.coast, from[i]), a.cube.read_by(|j| if a.water[j] == Water::Land { 1.0 } else { -1.0 }, from[i]));
            let least = side * 0.5 * wide * R_EARTH;
            if side > 0.0 { far.max(least) } else { far.min(least) }
        });
        let source: Vec<u32> = (0..c.len())
            .into_par_iter()
            .map(|i| {
                // The pixel of the wide picture that is like this one: on the same side of the shore.
                let j = a.cube.at(from[i]);
                let same = |j: usize| (a.water[j] == Water::Land) == (shore[i] > 0.0);
                let near = |j: usize| (a.cube.dir(j) - from[i]).len();
                if same(j) { j as u32 } else { EIGHT.iter().map(|&(x, y)| a.cube.step(j, x, y)).filter(|&j| same(j)).min_by(|&x, &y| near(x).total_cmp(&near(y))).unwrap_or(j) as u32 }
            })
            .collect();
        let water: Vec<Water> = source.par_iter().map(|&j| a.water[j as usize]).collect();
        let delta: Vec<bool> = source.iter().map(|&j| a.delta[j as usize]).collect();
        // Heights without the corners between the pixels, and how much they differ nearby.
        let (east, north) = (w.east * wide, w.north * wide);
        let around = |q: V3, r: f32| [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].map(|(x, y)| a.cube.read(&a.height, (q + east * (x * r) + north * (y * r)).norm()));
        let mut height = all(&|i| {
            let s = around(from[i], 0.5);
            let base = s.iter().map(|h| if water[i] == Water::Sea { h.min(0.0) } else { h.max(0.0) }).sum::<f32>() * 0.25;
            match water[i] {
                Water::Lake => a.height[source[i] as usize],
                Water::Sea => base.min(-0.003),
                Water::Land => {
                    let far = around(from[i], 1.5);
                    let rough = far.iter().map(|h| (h.max(0.0) - base).abs()).sum::<f32>() * 0.25;
                    let r = &rocks[i];
                    let folds = 0.42 - 2.0 * r.noise(1.0 / (1.6 * wide), seed + 107, layers).abs() + 0.5 * r.noise(1.0 / (0.6 * wide), seed + 111, layers.max(2) - 1);
                    (base + (0.012 + 0.9 * rough) * folds * smooth(0.0, 12.0, shore[i])).max(0.003)
                }
            }
        });
        if !go_on(0.4) {
            return None;
        }
        let before = height.clone();
        // Water may leave anywhere along the edge. Dry basins keep theirs.
        let dry = (0..f.grid.n).filter(|&i| ground.land[i] && (f.marks[i] >> 4) > 5).map(|i| f.shown(f.grid.pos[i])).filter(|&q| w.has(q, 0.0));
        let sinks: Vec<u32> = (0..n).flat_map(|k| [k, (n - 1) * n + k, k * n, k * n + n - 1]).chain(dry.map(|q| c.at(q))).filter(|&i| water[i] != Water::Sea).map(|i| i as u32).collect();
        // Rivers that come in from outside bring all their water to the lowest place near where they cross the edge.
        let mut comes = vec![0f32; c.len()];
        let inside = |j: u32| w.has(a.cube.dir(j as usize), 0.01);
        for r in &a.rivers {
            for b in r.bed.windows(2).filter(|b| inside(b[0].0) && !inside(b[1].0)) {
                let mid = c.at(a.cube.dir(b[0].0 as usize));
                let reach = (0.9 * wide / fine).ceil() as i32;
                let (x, y) = ((mid % n) as i32, (mid / n) as i32);
                let near = (-reach..=reach).flat_map(|dy| (-reach..=reach).map(move |dx| (x + dx, y + dy))).filter(|&(x, y)| x > 1 && y > 1 && x < n as i32 - 2 && y < n as i32 - 2);
                if let Some(j) = near.map(|(x, y)| y as usize * n + x as usize).min_by(|&i, &j| height[i].total_cmp(&height[j])) {
                    comes[j] += b[1].1;
                }
            }
        }
        let rain = ground.rain();
        let mut flow = vec![];
        let aside = bumps(c, &rocks, seed);
        const ROUNDS: usize = 3;
        for round in 0..ROUNDS {
            let Drains { order, to } = drain(c, &height, &water, &sinks, &aside);
            flow = all(&|i| if water[i] == Water::Sea { 0.0 } else { rain[nearest[i] as usize] * c.area(i) * 1e-3 + comes[i] });
            for &i in order.iter().rev() {
                let j = to[i as usize];
                if j != NONE && water[j as usize] != Water::Sea {
                    flow[j as usize] += flow[i as usize];
                }
            }
            if round + 1 == ROUNDS {
                break;
            }
            for &i in &order {
                let (i, j) = (i as usize, to[i as usize]);
                if j == NONE || water[i] == Water::Lake {
                    continue;
                }
                let j = j as usize;
                let k = 0.9 * (flow[i] * 2.0 + 0.004).sqrt() / ((q[i] - q[j]).len() * R_EARTH);
                let below = height[j].max(0.0);
                height[i] = ((height[i] + k * below) / (1.0 + k)).max(below + 1e-5).max(0.003);
            }
            // The land keeps the height that the wide picture gives it.
            let lost: Vec<f32> = before.par_iter().zip(&height).map(|(b, h)| b - h).collect();
            let lost = smear(n, &lost, (1.5 * wide / fine) as usize);
            height.par_iter_mut().zip(lost).enumerate().filter(|(i, _)| water[*i] == Water::Land).for_each(|(i, (h, l))| *h = (*h + l * smooth(0.0, 12.0, shore[i])).max(0.003));
            if !go_on(0.4 + 0.12 * (round + 1) as f32) {
                return None;
            }
        }
        // The window does not know shores beyond its edge, but the wide picture does.
        let near = shores(c, &water, FAR);
        let coast = all(&|i| if water[i] == Water::Land { near[i].min(shore[i].max(0.0) + wide * R_EARTH) } else { near[i].max(shore[i].min(0.0) - wide * R_EARTH) });
        ground.finish(c, &spots, &rocks, &nearest, Shaped { height, water, coast, flow, delta }, vec![], Parts { orbit: true, ..Default::default() }, go_on)
    }
}

/// Neighbouring seeds give quite different noise.
fn mixed(seed: u64) -> u32 {
    (seed as u32).wrapping_mul(2654435761) >> 8
}

/// The ground and its water, before it gets colours and a sky.
struct Land<'a> {
    ground: Ground<'a>,
    spots: Vec<Spot>,
    rocks: Vec<Rock>,
    /// The cell that each pixel lies in.
    nearest: Vec<u32>,
    shaped: Shaped,
    rivers: Vec<River>,
}

impl<'a> Land<'a> {
    fn unless(f: &'a Frame, n: usize, seed: u64, go_on: &(impl Fn(f32) -> bool + Sync)) -> Option<Land<'a>> {
        let cube = Cube::new(n);
        let seed = mixed(seed);
        let ground = Ground::new(f, seed);
        let g = &*f.grid;
        let (rocks, spots) = ground.places(cube);
        if !go_on(0.15) {
            return None;
        }
        let (mut height, mut water): (Vec<f32>, Vec<Water>) = (0..cube.len()).into_par_iter().map(|i| ground.lie(&rocks[i], &spots[i])).unzip();
        if !go_on(0.3) {
            return None;
        }

        // Rivers. Follow the simulated ones where they run, so dig a shallow bed for them first.
        let size = |i: usize| cube.area(i);
        for i in (0..g.n).filter(|&i| ground.land[i] && f.get(F::River, i) > 0.5) {
            let to = (f.marks[i] >> 4) as usize;
            if to < g.nn[i] as usize {
                let (a, b) = (g.pos[i], g.pos[g.nb(i)[to] as usize]);
                let steps = (g.dx / (cube.pixel() * R_EARTH) * 1.5) as usize + 1;
                for k in 0..=steps {
                    let p = a + (b - a) * (k as f32 / steps as f32);
                    let x = p * (1.1 * R_EARTH / g.dx);
                    let p = p + v3(fractal(x, seed + 51, 4), fractal(x, seed + 52, 4), fractal(x, seed + 53, 4)) * (0.5 * g.dx / R_EARTH);
                    let j = cube.at(f.shown(p.norm()));
                    if water[j] == Water::Land {
                        height[j] = (height[j] * 0.6).max(0.003);
                    }
                }
            }
        }
        // Water in dry basins goes nowhere.
        let sinks: Vec<u32> = (0..g.n).filter(|&i| ground.land[i] && (f.marks[i] >> 4) > 5).map(|i| cube.at(f.shown(g.pos[i])) as u32).collect();
        let nearest: Vec<u32> = (0..cube.len()).into_par_iter().map(|i| g.nearest(f.under(cube.dir(i)))).collect();
        let mean = |h: &[f32], water: &[Water]| {
            let mut m = vec![(0f64, 0f64); g.n];
            for i in (0..h.len()).filter(|&i| water[i] == Water::Land) {
                let c = &mut m[nearest[i] as usize];
                (c.0, c.1) = (c.0 + (h[i] * size(i)) as f64, c.1 + size(i) as f64);
            }
            m.into_iter().map(|(h, a)| if a > 0.0 { (h / a) as f32 } else { f32::NAN }).collect::<Vec<f32>>()
        };
        let rain = ground.rain();
        let first: Vec<f32> = mean(&height, &water);
        let mut flow = vec![0f32; 0];
        let mut drains = Drains { order: vec![], to: vec![] };
        let aside = bumps(cube, &rocks, seed);
        const ROUNDS: usize = 4;
        for round in 0..ROUNDS {
            drains = drain(cube, &height, &water, &sinks, &aside);
            let Drains { order, to } = &drains;
            flow = (0..cube.len()).into_par_iter().map(|i| if water[i] == Water::Sea { 0.0 } else { rain[nearest[i] as usize] * size(i) * 1e-3 }).collect();
            for &i in order.iter().rev() {
                let j = to[i as usize];
                if j != NONE && water[j as usize] != Water::Sea {
                    flow[j as usize] += flow[i as usize];
                }
            }
            // Rivers cut down towards the level of the ground they run to, the faster the more water they carry (Braun and Willett 2013).
            for &i in order {
                let (i, j) = (i as usize, to[i as usize]);
                if j == NONE || water[i] == Water::Lake {
                    continue;
                }
                let j = j as usize;
                let far = (cube.dir(i) - cube.dir(j)).len() * R_EARTH;
                let k = 2.2 * (flow[i] * 2.0 + 0.1).sqrt() / far;
                let below = height[j].max(0.0);
                height[i] = ((height[i] + k * below) / (1.0 + k)).max(below + 1e-5).max(0.003);
            }
            if round + 2 >= ROUNDS {
                ground.carve(cube, &drains, &flow, &nearest, &spots, &water, &mut height);
            }
            // The land rises again to the height it had.
            if round + 1 < ROUNDS {
                let now = mean(&height, &water);
                let lift: Vec<f32> = (0..g.n).map(|i| if first[i].is_nan() || now[i].is_nan() { 1.0 } else { (first[i] / now[i].max(1e-3)).clamp(0.5, 3.0) }).collect();
                height.par_iter_mut().enumerate().filter(|(i, _)| water[*i] == Water::Land).for_each(|(i, h)| *h *= spots[i].mix(|c| lift[c]));
            }
            if !go_on(0.3 + 0.1 * (round + 1) as f32) {
                return None;
            }
        }
        // Ponds a pixel wide are noise.
        for i in 0..cube.len() {
            if water[i] == Water::Sea && EIGHT.iter().all(|&(x, y)| water[cube.step(i, x, y)] != Water::Sea) {
                (water[i], height[i]) = (Water::Land, 0.003);
            }
        }
        ground.drown(cube, &drains, &flow, &nearest, &rain, &rocks, &mut water, &mut height);
        let (new, branches) = ground.deltas(cube, &drains, &mut flow, &nearest, &rocks, &mut water, &mut height);
        let mut delta = vec![false; cube.len()];
        new.iter().for_each(|&i| delta[i as usize] = true);
        let coast = shores(cube, &water, FAR);
        if !go_on(0.75) {
            return None;
        }
        let mut rivers = trace(cube, &drains, &flow, &water, &coast);
        rivers.extend(branches);
        Some(Land { spots, rocks, nearest, shaped: Shaped { height, water, coast, flow, delta }, rivers, ground })
    }
}

/// Mean over squares of 2 `r` + 1 pixels, twice over, on one square picture.
fn smear(n: usize, v: &[f32], r: usize) -> Vec<f32> {
    // Along the rows, then turned over, so that four times is twice each way.
    let once = |v: Vec<f32>| -> Vec<f32> {
        let rows: Vec<Vec<f32>> = v
            .par_chunks(n)
            .map(|row| {
                let mut sum = vec![0f64; n + 1];
                (0..n).for_each(|i| sum[i + 1] = sum[i] + row[i] as f64);
                (0..n).map(|i| {
                    let (a, b) = (i.saturating_sub(r), (i + r + 1).min(n));
                    ((sum[b] - sum[a]) / (b - a) as f64) as f32
                }).collect()
            })
            .collect();
        (0..n * n).into_par_iter().map(|k| rows[k % n][k / n]).collect()
    };
    once(once(once(once(v.to_vec()))))
}

/// The land after water has shaped it.
struct Shaped {
    height: Vec<f32>,
    water: Vec<Water>,
    coast: Vec<f32>,
    flow: Vec<f32>,
    delta: Vec<bool>,
}
impl Ground<'_> {
    /// Water that each cell sheds, m/yr.
    fn rain(&self) -> Vec<f32> {
        (0..self.g.n).map(|i| (self.f.get(F::Precip, i) - self.f.get(F::Evap, i)).max(0.0) + 0.003).collect()
    }
    /// Work out what grows on the land and paint it.
    #[allow(clippy::too_many_arguments)]
    fn finish(&self, cube: Cube, spots: &[Spot], rocks: &[Rock], nearest: &[u32], s: Shaped, mut rivers: Vec<River>, parts: Parts, go_on: impl Fn(f32) -> bool + Sync) -> Option<Atlas> {
        let Shaped { height, water, coast, flow, delta } = s;
        let plain = plains(cube, &flow, &water, &height);
        let mut look = Look { g: self, c: cube, spots, rocks, h: &height, water: &water, coast: &coast, flow: &flow, dry: &[], plain: &plain, delta: &delta, seed: self.seed, alive: alive(self.f) };
        let dry = look.rank(nearest);
        look.dry = &dry;
        if !go_on(0.8) {
            return None;
        }
        let (biome, patches): (Vec<u8>, Vec<[f32; 2]>) = (0..cube.len()).into_par_iter().map(|i| {
            let p = look.patches(i);
            (look.site(i, p).biome() as u8, p)
        }).unzip();
        if !go_on(0.88) {
            return None;
        }
        // Ice fills the valleys below it. Only its own gentle slopes show.
        let icy = |i: usize| matches!(Biome::of(biome[i]), Biome::IceSheet | Biome::Glacier);
        // Nor does open water run on top of it.
        for r in &mut rivers {
            r.path.iter().zip(&mut r.flow).filter(|(q, _)| icy(cube.at(**q))).for_each(|(_, w)| *w = 0.0);
        }
        let mut smooth: Vec<f32> = (0..cube.len()).into_par_iter().map(|i| if icy(i) { 0.15 * height[i] + 0.85 * look.on(F::Z, i).max(0.0) } else { height[i] }).collect();
        for _ in 0..4 {
            smooth = (0..cube.len()).into_par_iter().map(|i| if icy(i) { 0.2 * smooth[i] + 0.1 * EIGHT.iter().map(|&(x, y)| smooth[cube.step(i, x, y)].max(0.0)).sum::<f32>() } else { smooth[i] }).collect();
        }
        look.h = &smooth;
        let (color, snow) = paint(&look, &patches, parts.orbit);
        let rest = self.rest(cube, &biome, &water, parts);
        if !go_on(1.0) {
            return None;
        }
        let kept = (!parts.orbit).then_some(Kept { flow, dry, plain });
        Some(Atlas { height: smooth, delta, water, coast, biome, color, snow, rivers, kept, ..rest })
    }
    /// The clouds and the paint of the fantasy map, as far as `parts` asks for them.
    fn rest(&self, c: Cube, biome: &[u8], water: &[Water], parts: Parts) -> Atlas {
        let mut a = Atlas::empty(self.f.t, c);
        if parts.map {
            (a.wash, a.cover) = tint(c, biome, water);
            a.isles = lands(c, water);
        }
        if parts.clouds {
            a.sky = Sky::new(self.f, if c.n > QUICK { crate::sky::SIZE } else { crate::sky::QUICK }, self.seed as u64);
            let (small, damp) = (Cube::new(c.n / 4), |k: usize| self.f.get(F::Damp, k));
            a.cloudy = (0..small.len()).into_par_iter().map(|i| small.dir(i)).map(|q| (sat(cloud(self.spot(q, &self.rock(self.f.under(q))).mix(damp))) * 255.0) as u8).collect();
        }
        a
    }
}

/// Half the width of the flat ground that a river floods, km, from its flow in km^3 a year: some 5 km along the Nile, 8 along the Volga, 11 along the
/// Mississippi and 30 along the Amazon (measured in the Blue Marble).
fn flooded(flow: f32) -> f32 {
    0.9 * flow.powf(0.4)
}
/// Share of each pixel that rivers flood. From space one sees this ground rather than the water. It ends where the land rises, 100 m within 10 km.
fn plains(c: Cube, flow: &[f32], water: &[Water], h: &[f32]) -> Vec<f32> {
    let px = c.pixel() * R_EARTH;
    let key = |left: f32| (left * 1000.0) as i32;
    let mut share: Vec<f32> = (0..c.len()).into_par_iter().map(|i| if water[i] == Water::Land { (2.0 * flooded(flow[i]) / px).min(1.0) } else { 0.0 }).collect();
    let mut left = vec![-0.5 * px; c.len()];
    let mut edge = BinaryHeap::new();
    for i in (0..c.len()).filter(|&i| water[i] == Water::Land && flooded(flow[i]) > 0.5 * px) {
        left[i] = flooded(flow[i]);
        edge.push((key(left[i]), i as u32, i as u32));
    }
    while let Some((l, i, from)) = edge.pop() {
        let (i, from) = (i as usize, from as usize);
        if l < key(left[i]) {
            continue;
        }
        share[i] = share[i].max(sat(left[i] / px + 0.5));
        for (x, y) in EIGHT {
            let j = c.step(i, x, y);
            let l = flooded(flow[from]) - (c.dir(j) - c.dir(from)).len() * R_EARTH - 100.0 * (h[j] - h[from]).max(0.0);
            if water[j] == Water::Land && l > left[j] + 0.01 {
                left[j] = l;
                edge.push((key(l), j as u32, from as u32));
            }
        }
    }
    share
}

/// Distance to the nearest of some pixels, up to `most` km, and which one it is. Each pixel hands on what it knows to its neighbours.
fn reach(c: Cube, start: Vec<u32>, most: f32) -> (Vec<f32>, Vec<u32>) {
    let mut from = vec![NONE; c.len()];
    let mut far = vec![most; c.len()];
    let bin = 0.5 * R_EARTH * c.pixel();
    let mut bins: Vec<Vec<u32>> = vec![vec![]; (most / bin) as usize + 2];
    for &i in &start {
        (from[i as usize], far[i as usize]) = (i, 0.0);
    }
    bins[0] = start;
    for b in 0..bins.len() {
        while let Some(i) = bins[b].pop() {
            let i = i as usize;
            if (far[i] / bin) as usize != b {
                continue;
            }
            let nearest = c.dir(from[i] as usize);
            for (x, y) in EIGHT {
                let j = c.step(i, x, y);
                let d = (c.dir(j) - nearest).len() * R_EARTH;
                if d < far[j] - 0.01 {
                    (far[j], from[j]) = (d, from[i]);
                    bins[((d / bin) as usize).max(b)].push(j as u32);
                }
            }
        }
    }
    (far, from)
}
/// Distance to the nearest place where land and water meet, up to `most` km, negative on water.
pub(crate) fn shores(c: Cube, water: &[Water], most: f32) -> Vec<f32> {
    let sea = |i: usize| water[i] != Water::Land;
    let start: Vec<u32> = (0..c.len()).into_par_iter().filter(|&i| [(1, 0), (0, 1), (-1, 0), (0, -1)].iter().any(|&(x, y)| sea(c.step(i, x, y)) != sea(i))).map(|i| i as u32).collect();
    let (far, _) = reach(c, start, most);
    // Half a pixel lies between the shore and the middle of the pixels beside it.
    let half = 0.25 * R_EARTH * c.pixel();
    let mut d: Vec<f32> = (0..c.len()).into_par_iter().map(|i| if sea(i) { -(far[i] + half).min(most) } else { (far[i] + half).min(most) }).collect();
    // Round the steps between pixels, but keep fjords and spits a pixel wide.
    for _ in 0..2 {
        d = (0..c.len()).into_par_iter().map(|i| {
            let x = 0.4 * d[i] + 0.075 * EIGHT.iter().map(|&(x, y)| d[c.step(i, x, y)]).sum::<f32>();
            if (x > 0.0) == (d[i] > 0.0) { x } else { 0.5 * d[i] }
        }).collect();
    }
    d
}

/// How large the island or continent is whose shore lies nearest, as the radius of a disc with its area: 0 for nothing, 255 for 4096 km, and in between by
/// its logarithm. The fantasy map draws fewer lines around small ones. On a cube of at most `QUICK` pixels, as only distances of many pixels matter.
/// Also in views.wgsl.
pub(crate) fn lands(c: Cube, water: &[Water]) -> Vec<u8> {
    let part = (c.n / QUICK).max(1);
    let small = Cube::new(c.n / part);
    // Lakes belong to the land around them.
    let dry: Vec<f32> = (0..small.len()).into_par_iter().map(|i| {
        let (f, x, y) = small.split(i);
        (0..part * part).map(|k| (f * c.n + y as usize * part + k / part) * c.n + x as usize * part + k % part).filter(|&j| water[j] != Water::Sea).map(|j| c.area(j)).sum()
    }).collect();
    let mut size = vec![0u8; small.len()];
    let mut seen = vec![false; small.len()];
    for i in 0..small.len() {
        if dry[i] == 0.0 || seen[i] {
            continue;
        }
        seen[i] = true;
        let (mut all, mut k) = (vec![i], 0);
        while k < all.len() {
            for (x, y) in EIGHT {
                let j = small.step(all[k], x, y);
                if dry[j] > 0.0 && !seen[j] {
                    seen[j] = true;
                    all.push(j);
                }
            }
            k += 1;
        }
        let radius = (all.iter().map(|&j| dry[j]).sum::<f32>() / std::f32::consts::PI).sqrt();
        let code = (255.0 * (1.0 + radius / 2.0).ln() / 2049f32.ln()).round().min(255.0) as u8;
        all.iter().for_each(|&j| size[j] = code);
    }
    let (_, from) = reach(small, (0..small.len()).filter(|&i| dry[i] > 0.0).map(|i| i as u32).collect(), FAR);
    from.iter().map(|&i| if i == NONE { 0 } else { size[i as usize] }).collect()
}

impl Ground<'_> {
    /// Give each cell's main river the valley that the simulation dug there, as deep from rim to river and as wide.
    #[allow(clippy::too_many_arguments)]
    fn carve(&self, c: Cube, d: &Drains, flow: &[f32], nearest: &[u32], spots: &[Spot], water: &[Water], h: &mut [f32]) {
        let mut most = vec![0f32; self.g.n];
        for &i in d.order.iter().filter(|&&i| water[i as usize] == Water::Land) {
            let m = &mut most[nearest[i as usize] as usize];
            *m = m.max(flow[i as usize]);
        }
        let on = |x: F, i: usize| spots[i].mix_of(|k| self.land[k], |k| self.f.get(x, k)).unwrap_or(0.0);
        let mut main = vec![];
        for &i in &d.order {
            let (i, j) = (i as usize, d.to[i as usize]);
            if j == NONE || water[i] != Water::Land || flow[i] < 0.35 * most[nearest[i] as usize] {
                continue;
            }
            let deep = on(F::Valley, i);
            if deep < 0.05 {
                continue;
            }
            // The mean height of a cell lies below the rims, because the valley is part of it.
            let cut = deep * (1.0 - 0.5 * (on(F::Wide, i) / self.g.dx).min(1.0));
            let low = h[j as usize].max(0.0) + 1e-5;
            h[i] = h[i].min((on(F::Z, i) - cut).max(low)).max(0.003);
            main.push(i as u32);
        }
        let (far, from) = reach(c, main, 60.0);
        let bed = h.to_vec();
        h.par_iter_mut().enumerate().filter(|(i, _)| from[*i] != NONE && from[*i] != *i as u32 && water[*i] == Water::Land).for_each(|(i, h)| {
            let s = from[i] as usize;
            let half = (0.5 * on(F::Wide, s)).max(5.0);
            if far[i] < half {
                *h = h.min(bed[s] + on(F::Valley, s) * far[i] / half);
            }
        });
    }
    /// Let the sea into the troughs that ice has dug below it, and fresh water into some of those inland. The simulation has a trough
    /// every 40 km, so each stream that drains some 1100 km^2 lies in one. Where pixels are so large that such a stream is no wider than a few of
    /// them, only larger ones count, or the sea would take all of the coast.
    #[allow(clippy::too_many_arguments)]
    fn drown(&self, c: Cube, d: &Drains, flow: &[f32], nearest: &[u32], rain: &[f32], rocks: &[Rock], water: &mut [Water], h: &mut [f32]) {
        for &i in &d.order {
            let (i, j) = (i as usize, d.to[i as usize]);
            if j == NONE || water[i] != Water::Land {
                continue;
            }
            let k = nearest[i] as usize;
            let get = |x: F| self.f.get(x, k);
            let dug = get(F::Dug).max(get(F::Fjord));
            if dug < 0.1 || get(F::Ice) > 0.05 || flow[i] < rain[k] * (9.0 * c.area(i)).max(1100.0) * 1e-3 {
                continue;
            }
            if get(F::Fjord) > 0.1 && h[i] < dug && water[j as usize] == Water::Sea {
                (water[i], h[i]) = (Water::Sea, (h[i] - dug).min(-0.02));
            } else if dug > 0.15 && water[j as usize] != Water::Sea && rocks[i].noise(70.0, self.seed + 61, 2) > 0.10 {
                water[i] = Water::Lake;
            }
        }
    }
    /// Build deltas out into the sea, as large as the simulation has them, each at the largest river mouth nearby. Returns the new land and the
    /// branches of the rivers on it.
    #[allow(clippy::too_many_arguments)]
    fn deltas(&self, c: Cube, d: &Drains, flow: &mut [f32], nearest: &[u32], rocks: &[Rock], water: &mut [Water], h: &mut [f32]) -> (Vec<u32>, Vec<River>) {
        let seed = self.seed;
        let mut mouths: HashMap<u32, u32> = HashMap::new();
        for &i in &d.order {
            let j = d.to[i as usize];
            if j != NONE && water[i as usize] == Water::Land && water[j as usize] == Water::Sea && flow[i as usize] > 2.0 {
                for k in [nearest[i as usize], nearest[j as usize]] {
                    let m = mouths.entry(k).or_insert(i);
                    if flow[i as usize] > flow[*m as usize] {
                        *m = i;
                    }
                }
            }
        }
        let mut size: BTreeMap<u32, f32> = BTreeMap::new();
        for k in (0..self.g.n).filter(|&k| !self.land[k] && self.f.get(F::Delta, k) > 0.02) {
            let near = std::iter::once(k as u32).chain(self.g.nb(k).iter().copied()).filter_map(|x| mouths.get(&x).copied());
            if let Some(m) = near.max_by(|&a, &b| flow[a as usize].total_cmp(&flow[b as usize]).then(a.cmp(&b))) {
                *size.entry(m).or_default() += self.f.get(F::Delta, k) * self.g.area[k];
            }
        }
        let (mut all, mut rivers) = (vec![], vec![]);
        for (m, mut left) in size {
            let at = c.dir(m as usize);
            let key = |j: usize| ((c.dir(j) - at).len() * (1.0 + 0.9 * rocks[j].noise(110.0, seed + 91, 3)) * 1e7) as i64;
            let first = d.to[m as usize] as usize;
            let mut edge = BinaryHeap::from([Reverse((key(first), first))]);
            let mut seen = HashSet::from([first]);
            let mut land: Vec<usize> = vec![];
            while let Some(Reverse((_, j))) = edge.pop().filter(|_| left > 0.0) {
                // Rivers do not fill the deep sea.
                if water[j] != Water::Sea || h[j] < -0.5 {
                    continue;
                }
                (water[j], h[j]) = (Water::Land, 0.003);
                left -= c.area(j);
                land.push(j);
                for (x, y) in EIGHT {
                    let k = c.step(j, x, y);
                    if seen.insert(k) {
                        edge.push(Reverse((key(k), k)));
                    }
                }
            }
            // The river fans out into branches that end at the new shore.
            let most = 2 + (land.len() as f32).sqrt() as usize / 4;
            let mut tips: Vec<V3> = vec![];
            for &j in land.iter().rev().take(land.len() / 2) {
                let to = (c.dir(j) - at).norm();
                if tips.len() < most.min(6) && tips.iter().all(|t| (*t - at).norm().dot(to) < 0.88) {
                    tips.push(c.dir(j));
                }
            }
            let part = flow[m as usize] / tips.len().max(1) as f32;
            for (b, tip) in tips.iter().enumerate() {
                let along = at - *tip;
                let across = along.cross(at).norm() * along.len();
                let path: Vec<V3> = (0..=16).map(|k| k as f32 / 16.0).map(|t| {
                    let bend = fractal(v3(t * 2.5, b as f32 * 3.7, m as f32 * 0.013), seed + 95, 3) * (t * std::f32::consts::PI).sin();
                    (*tip + along * t + across * (0.35 * bend)).norm()
                }).collect();
                for w in path.windows(2) {
                    for s in 0..8 {
                        let j = c.at((w[0] + (w[1] - w[0]) * (s as f32 / 8.0)).norm());
                        flow[j] = flow[j].max(part);
                    }
                }
                rivers.push(River { flow: vec![part; path.len()], path, bed: vec![] });
            }
            all.extend(land.into_iter().map(|j| j as u32));
        }
        (all, rivers)
    }
}

/// Everything known about the finished land, for working out biomes and colours.
struct Look<'a> {
    g: &'a Ground<'a>,
    c: Cube,
    spots: &'a [Spot],
    rocks: &'a [Rock],
    h: &'a [f32],
    water: &'a [Water],
    coast: &'a [f32],
    flow: &'a [f32],
    /// Place of each pixel in its cell, from the wettest, 0, to the driest, 1.
    dry: &'a [f32],
    /// See `plains`.
    plain: &'a [f32],
    delta: &'a [bool],
    seed: u32,
    /// How much of what could be green is, and how much of what could be forest.
    alive: [f32; 2],
}
/// How far the rain goes: all that falls in a year next to what plants need where it is so warm, after Koeppen's border of the dry climates.
fn moisture(temp: f32, rain: f32, summer: f32) -> f32 {
    rain.max(0.002) / (0.02 * temp.max(0.0) + 0.28 * sat((summer - 0.3) / 0.4) + 0.04)
}
/// The share of the ground that plants hide where the rain goes so far. Fitted to the colours of 22,000 places in NASA's Blue Marble.
fn greened(moist: f32) -> f32 {
    1.0 - (-moist / 0.75).exp()
}
/// Life may be young or poor: how green the wet lands are, and how wooded the wettest, next to those of today.
fn alive(f: &Frame) -> [f32; 2] {
    let (mut green, mut wood) = ((0.0, 1e-3), (0.0, 1e-3));
    for i in (0..f.grid.n).filter(|&i| f.land(i) && f.get(F::Ice, i) < 0.01 && f.get(F::Temp, i) + f.get(F::Swing, i) > 11.0) {
        let x = moisture(f.get(F::Temp, i), f.get(F::Precip, i), f.get(F::Summer, i));
        if x > 1.0 {
            green = (green.0 + f.get(F::Veg, i), green.1 + greened(x));
        }
        if x > 2.0 {
            wood = (wood.0 + f.get(F::Wood, i), wood.1 + smooth(0.9, 3.0, x));
        }
    }
    [sat(green.0 / green.1), sat(wood.0 / wood.1)]
}
/// Where `key` stands among the land of its cell, from 0 for the lowest to 1. Between cells it passes over from the order in one to the order in the next, or
/// the borders of cells would show. Water gets 1.
fn order_in_cells(n: usize, spots: &[Spot], nearest: &[u32], land: impl Fn(usize) -> bool + Sync, key: &[f32]) -> Vec<f32> {
    let mut all: Vec<(u32, f32)> = (0..key.len()).into_par_iter().filter(|&i| land(i)).map(|i| (nearest[i], key[i])).collect();
    all.par_sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut cells = vec![(0, 0); n];
    let mut at = 0;
    for cell in all.chunk_by(|a, b| a.0 == b.0) {
        cells[cell[0].0 as usize] = (at, at + cell.len());
        at += cell.len();
    }
    let order = |k: usize, x: f32| {
        let cell = &all[cells[k].0..cells[k].1];
        (cell.partition_point(|a| a.1 < x) as f32 + 0.5) / cell.len() as f32
    };
    (0..key.len()).into_par_iter().map(|i| {
        if !land(i) {
            return 1.0;
        }
        spots[i].mix_of(|k| cells[k].1 > cells[k].0, |k| order(k, key[i])).unwrap_or_else(|| order(nearest[i] as usize, key[i]))
    }).collect()
}
impl Look<'_> {
    fn slope(&self, i: usize) -> f32 {
        let step = |x: i32, y: i32| self.h[self.c.step(i, x, y)].max(0.0);
        let far = 2.0 * R_EARTH * self.c.pixel();
        (step(1, 0) - step(-1, 0)).hypot(step(0, 1) - step(0, -1)) / far
    }
    /// How dry each pixel is next to the rest of its cell, from 0 to 1. Water gathers on gentle slopes (as in the wetness index of Beven and Kirkby 1979) and
    /// where rivers flood.
    fn rank(&self, nearest: &[u32]) -> Vec<f32> {
        let (c, land) = (self.c, |i: usize| self.water[i] == Water::Land);
        let mut key: Vec<f32> = (0..c.len()).into_par_iter()
            .map(|i| if land(i) { (self.slope(i) + 0.002).ln() - 5.0 * self.plain[i] - 1.5 * self.rocks[i].noise(60.0, self.seed + 67, 3) } else { 0.0 })
            .collect();
        // Soils stay moist some km around, not in lines a pixel wide.
        for _ in 0..(1.5 * (3.0 / (c.pixel() * R_EARTH)).powi(2)).clamp(1.0, 16.0) as usize {
            key = (0..c.len()).into_par_iter().map(|i| {
                if !land(i) {
                    return 0.0;
                }
                let (sum, n) = EIGHT.iter().map(|&(x, y)| c.step(i, x, y)).filter(|&j| land(j)).fold((key[i], 1.0), |s, j| (s.0 + key[j], s.1 + 1.0));
                sum / n
            }).collect();
        }
        order_in_cells(self.g.g.n, self.spots, nearest, land, &key)
    }
    fn on(&self, x: F, i: usize) -> f32 {
        self.on_of(|k| self.g.f.get(x, k), i)
    }
    fn on_of(&self, v: impl Fn(usize) -> f32, i: usize) -> f32 {
        let s = &self.spots[i];
        let same = |k: usize| self.g.land[k] == (self.water[i] != Water::Sea);
        // New land at sea, such as a delta, has the soil and plants of the land beside it.
        s.mix_of(same, &v).unwrap_or_else(|| s.mix(|k| v(if self.g.across[k] == NONE { k } else { self.g.across[k] as usize })))
    }
    /// What varies from place to place within a cell: its grain, and how well the soil holds water, in patches of all sizes up to some 700 km.
    fn patches(&self, i: usize) -> [f32; 2] {
        [self.rocks[i].noise(1.3 * R_EARTH / self.g.g.dx, self.seed + 71, 6), self.rocks[i].country(700.0, self.seed + 91, 7, 0.60)]
    }
    /// The cell's climate and plants, laid out over its hills and valleys.
    fn site(&self, i: usize, [grain, soil]: [f32; 2]) -> Site {
        let on = |x: F| self.on(x, i);
        let (f, h, k) = (self.g.f, self.h[i], self.spots[i].id[0] as usize);
        let sea = self.water[i] == Water::Sea;
        let lake = if self.water[i] == Water::Lake { on(F::Lake).max(0.02) } else { 0.0 };
        let above = if sea { 0.0 } else { h - on(F::Z).max(0.0) };
        let temp = on(F::Temp) - 6.0 * above + 1.2 * grain;
        let swing = on(F::Swing);
        // Swamps fill the wettest ground, then comes what the river keeps moist. Plants crowd there first, so that the mean over the cell stays.
        let (swamp, banks) = (on(F::Swamp), on(F::Banks));
        let wet = 1.0 - (1.0 - swamp) * (1.0 - banks);
        let by_water = self.dry[i] < wet;
        let place = |all: f32| {
            let near = if wet > 1e-3 { (all / wet).min(1.0) } else { 0.0 };
            if by_water { near } else { ((all - wet * near) / (1.0 - wet).max(0.05)).clamp(0.0, 1.0) }
        };
        // Some soils and rocks hold water better than others. It matters most where rain is neither short nor plenty.
        let held = (0.42 * soil).exp();
        let shift = |share: f32| if share > 0.0 && share < 1.0 { 1.0 / (1.0 + (1.0 / share - 1.0) * (-1.5 * soil).exp()) } else { share };
        // High ground above the cell's mean may lie above the trees.
        let warm = temp + swing;
        let (trees, grass) = if above > 0.0 { (smooth(6.5, 9.5, warm), smooth(1.0, 6.0, warm)) } else { (1.0, 1.0) };
        let rough = 0.5 * self.g.rugged[k] + 25.0 * self.slope(i);
        let ice = on(F::Ice);
        Site {
            t: f.t, o2: f.o2, sea, high: h, rough, temp, swing, rain: on(F::Precip) * (1.0 + 0.25 * grain) * held, summer: on(F::Summer), damp: on(F::Damp),
            veg: sat(shift(place(on(F::Veg))) * (1.0 + 0.5 * grain) * grass), wood: sat(shift(place(on(F::Wood))) * (1.0 + 0.7 * grain) * trees),
            swamp: (self.dry[i] < swamp) as u8 as f32, delta: if sea { on(F::Delta) * smooth(140.0, 20.0, -self.coast[i]) } else { self.delta[i] as u8 as f32 }, banks: (by_water && banks > 0.02) as u8 as f32,
            // Ice too thin to cover its cell lies on the high ground.
            ice: if ice > 0.01 { ice + (0.5 * above).clamp(-0.4, 0.4) + 0.35 * grain - 0.08 } else { 0.0 },
            lake, sed: on(F::Sed), sand: on(F::Sand) + 0.06 * grain, shut: (f.marks[k] >> 4) > 5 && (lake > 0.0 || self.dry[i] < 0.3),
            coast: self.g.shore[k].abs() < 0.95 && self.coast[i].abs() < 60.0, volc: on(F::Volc) * (1.0 + 1.5 * grain).max(0.0), hit: on(F::Imp),
        }
    }
    /// Bare ground: the rock and mud that lie there, and what air, rain and warmth have made of them.
    fn ground(&self, i: usize, s: &Site, grain: f32, slope: f32) -> V3 {
        let on = |x: F| self.on(x, i);
        let air = smooth(-4.0, -2.0, s.o2);
        // Iron rusts once there is oxygen. Before that all ground is grey.
        let rust = |old: V3, new: V3| mix(old, new, air);
        let hot = smooth(14.0, 24.0, s.temp);
        // Granite and gneiss from grey to pink, the oldest darker with greenstone. Basalt is nearly black, and weathers red where it is hot and wet.
        let granite = rust(v3(134.0, 131.0, 128.0), mix(v3(140.0, 132.0, 124.0), v3(166.0, 138.0, 120.0), 0.5 + grain));
        let granite = mix(granite, v3(112.0, 110.0, 102.0), smooth(2300.0, 3300.0, s.t - on(F::TCrust)) * 0.6);
        let black = rust(v3(76.0, 74.0, 74.0), mix(v3(78.0, 68.0, 62.0), v3(128.0, 74.0, 52.0), hot * smooth(0.5, 1.4, s.rain)));
        let rock = mix(granite, black, smooth(0.35, 0.8, self.basalt(i) + 0.2 * grain).max(smooth(0.4, 3.0, s.volc)));
        // Layers of mud and sand, which show as bands on steep walls.
        let band = fractal(v3(self.h[i] * 7.0, 0.37, 0.71), self.seed + 81, 3) * smooth(0.02, 0.06, slope);
        let mud = rust(v3(118.0, 115.0, 110.0), mix(v3(158.0, 134.0, 108.0), v3(122.0, 114.0, 104.0), 0.5 + 1.2 * grain + band));
        let sands = rust(v3(150.0, 146.0, 137.0), mix(v3(216.0, 184.0, 140.0), v3(198.0, 146.0, 102.0), 0.5 + 1.1 * grain - band));
        let bed = mix(mud, sands, smooth(0.18, 0.46, s.sand + 0.25 * band));
        let buried = smooth(0.03, 0.45, s.sed * (1.0 + 0.9 * grain)) * (1.0 - 0.5 * smooth(0.05, 0.12, slope));
        // Soil: dark with humus where it is mild, red where it is hot and wet, grey where it is cold.
        let soil = rust(v3(112.0, 107.0, 100.0), mix(mix(v3(116.0, 104.0, 90.0), v3(102.0, 82.0, 60.0), smooth(0.0, 9.0, s.temp)), v3(152.0, 86.0, 56.0), hot));
        mix(mix(rock, bed, buried), soil, 0.7 * smooth(0.35, 1.0, s.rain) * smooth(0.06, 0.015, slope))
    }
    /// How many octaves waves of so many km need to reach down to the pixels.
    fn down(&self, km: f32) -> u32 {
        ((km / (2.0 * self.c.pixel() * R_EARTH)).log2().ceil() as u32).clamp(3, 13)
    }
    /// Share of basalt in the crust.
    fn basalt(&self, i: usize) -> f32 {
        let (felsic, basalt) = (self.on(F::Hc, i), self.on(F::Ho, i));
        basalt / (felsic + basalt).max(0.1)
    }
    fn weathered(&self, i: usize, s: &Site) -> f32 {
        smooth(1500.0, 3000.0, s.t - self.on(F::TCrust, i)) * smooth(13.0, 22.0, s.temp)
    }
    /// Bare ground in warm country, from dark varnished rock to pale sand: the five colours are those of the hot deserts in the Blue Marble, by brightness.
    /// `own` is the colour of the rock or mud itself, which shows where no sand hides it.
    fn desert(&self, i: usize, s: &Site, own: V3) -> V3 {
        const SHADES: [V3; 5] = [v3(104.0, 74.0, 50.0), v3(143.0, 115.0, 82.0), v3(176.0, 145.0, 108.0), v3(193.0, 163.0, 122.0), v3(206.0, 180.0, 140.0)];
        let (on, seed) = (|x: F| self.on(x, i), self.seed);
        let rock = &self.rocks[i];
        let hard = rock.country(1300.0, seed + 111, self.down(1300.0), 0.63);
        // Sand lies on low and even ground where the wind finds enough of it, some 100 m in the uppermost 300. Its share alone says little: where no mud lies,
        // there is no sand either.
        let thick = self.on_of(|k| (self.g.f.get(F::Sed, k).min(0.3) * self.g.f.get(F::Sand, k)).max(0.003).ln(), i);
        let sand = sat(0.5 + 0.5 * (rock.country(900.0, seed + 141, self.down(900.0), 0.62) + 0.8 * (thick - 0.1f32.ln()).clamp(-2.0, 1.5) - 3.0 * smooth(0.1, 0.6, s.rough)));
        // The wind draws it out in streaks, and from close by one sees the ridges of its dunes.
        let drawn = |wide: f32, seed: u32| {
            let (east, north) = self.g.f.under(self.c.dir(i)).east_north();
            let wind = east * on(F::WindE) + north * on(F::WindN);
            let step = wind * (0.4 * wide / R_EARTH / wind.len().max(0.01));
            (-4..=4).map(|k| rock.aside(self.g.f, step * k as f32).country(wide, seed, 2, 0.5)).sum::<f32>() / 3.6
        };
        let near = smooth(1.5, 0.6, self.c.pixel() * R_EARTH);
        let streak = if sand > 0.05 { 0.12 * drawn(110.0, seed + 151) + if near > 0.0 { 0.10 * near * drawn(4.0, seed + 152) } else { 0.0 } } else { 0.0 };
        // Weathered massifs and bare basalt are nearly black, and what the rare floods wash out of rock lies pale in its valleys.
        let black = (smooth(0.35, 0.8, self.basalt(i)) * smooth(0.45, 0.03, s.sed)).max(0.7 * smooth(0.3, 3.0, s.volc));
        // Mud hides such rock where the ground is flat.
        let massif = smooth(0.4, 0.03, s.sed).max(smooth(0.15, 0.4, s.rough)) * smooth(0.85, 1.25, -hard);
        let dark = 0.30 * smooth(0.15, 0.7, s.rough) + 0.50 * black + 0.20 * massif * (1.0 - sand);
        let k = 4.0 * sat(0.70 + 0.25 * hard + 0.22 * (sand - 0.5) + streak * sand + (0.18 + 0.20 * massif) * (0.5 - self.dry[i]) * (1.0 - sand) - dark);
        let shade = mix(mix(SHADES[k as usize], SHADES[(k as usize + 1).min(4)], k.fract()), own, 0.3 * (1.0 - sand));
        // Old sand is red with rust, and most of all the ground of old continents, which has weathered longest.
        let red = 0.25 * rock.country(1500.0, seed + 161, 4, 0.5).clamp(-0.3, 1.6) + 0.5 * self.weathered(i, s);
        v3(shade.x, shade.y * (1.0 - 0.30 * red), shade.z * (1.0 - 0.48 * red))
    }
    /// Land from above. It asks for no biome: its colour follows rain, warmth, plants, rock, sand, wind and slope, all of which change gradually, each in its
    /// own way. When every biome had a colour, the picture was a map of zones with sharp borders.
    fn land(&self, i: usize, s: &Site, grain: f32, fine: f32) -> V3 {
        let (seed, slope, warm) = (self.seed, self.slope(i), s.temp + s.swing);
        let rock = &self.rocks[i];
        // Valleys keep more of the rain than ridges.
        let moist = moisture(s.temp, s.rain, s.summer) * (0.6 * (0.5 - self.dry[i])).exp();
        let warmth = if warm < 16.0 { smooth(0.0, 11.0, warm + 1.2 * rock.country(300.0, seed + 171, 4, 0.5)) } else { smooth(56.0, 46.0, warm) };
        // Nothing grows on fresh lava or where an asteroid fell.
        let (lava, scar) = (smooth(2.0, 7.0, s.volc) * (1.0 - s.wood), smooth(0.3, 0.9, s.hit));
        // Basins without an outlet have a floor of salt.
        let basin = self.spots[i].mix(|k| (self.g.land[k] && (self.g.f.marks[k] >> 4) > 5) as u8 as f32);
        let salt = if basin > 0.2 {
            // Some are white with it, others hardly.
            let much = smooth(-0.5, 1.5, rock.country(500.0, seed + 232, 3, 0.5));
            much * smooth(0.45, 1.0, basin + 0.30 * rock.country(90.0, seed + 231, self.down(90.0), 0.65)) * smooth(0.5, 0.2, moist) * smooth(0.30, 0.10, s.rough)
        } else {
            0.0
        };
        // Even closed forest has clearings.
        let gaps = 0.30 * smooth(0.6, 2.3, rock.country(420.0, seed + 181, self.down(420.0), 0.68));
        let mut cover = self.alive[0] * greened(moist) * warmth * (1.0 - gaps);
        if s.banks > 0.0 {
            cover = cover.max(0.5 * smooth(0.04, 0.55, s.veg));
        }
        cover *= (1.0 - 0.9 * lava) * (1.0 - scar) * (1.0 - salt);

        // Trees are dark, grass is paler, and what grows in the cold is brown.
        let trees = (0.8 * s.wood).max(self.alive[1] * smooth(0.9, 4.0, moist));
        let forest = mix(v3(28.0, 43.0, 13.0), v3(38.0, 53.0, 19.0), smooth(5.0, 9.0, s.temp) * smooth(21.0, 15.0, s.temp));
        let mut leaf = mix(v3(58.0, 62.0, 30.0), forest, trees);
        leaf = mix(leaf, v3(62.0, 60.0, 36.0), smooth(9.0, 3.0, warm));
        leaf = mix(leaf, v3(42.0, 47.0, 28.0), 0.5 * s.swamp);
        let kind = rock.country(600.0, seed + 191, self.down(600.0), 0.64).clamp(-1.5, 3.0);
        leaf = leaf * ((1.0 + 0.13 * kind) * (1.0 + 0.15 * fine) * (1.0 - 0.45 * s.wood * (sat(0.5 + 2.5 * fine) - 0.5)));

        // Fires leave pale scars in forests that are dry for part of the year.
        let burnt = if s.wood > 0.1 && moist < 4.5 { s.wood * smooth(4.5, 2.0, moist) * smooth(1.1, 1.3, rock.country(130.0, seed + 211, 4, 0.55)) } else { 0.0 };
        leaf = mix(leaf, v3(66.0, 67.0, 40.0), 0.5 * burnt);

        let mut bare = self.ground(i, s, grain, slope);
        let hot = smooth(2.0, 13.0, s.temp) * smooth(-4.0, -2.0, s.o2);
        if hot > 0.0 && cover < 0.97 {
            // Soil is darker than sand, and red where it is hot.
            let soil = mix(v3(112.0, 88.0, 62.0), v3(140.0, 80.0, 50.0), 0.4 * smooth(16.0, 25.0, s.temp) + 0.5 * self.weathered(i, s));
            bare = mix(bare, mix(self.desert(i, s, bare), soil, 0.7 * smooth(0.4, 1.6, moist)), hot);
        }
        // Before there were plants, microbes darkened wet ground.
        let crust = 0.45 * (1.0 - self.alive[0]) * smooth(-3000.0, -2600.0, s.t) * smooth(0.4, 1.0, s.rain) * smooth(0.42, 0.2, s.rough) * smooth(2.0, 8.0, warm);
        bare = mix(bare, v3(106.0, 95.0, 76.0), crust);
        bare = mix(bare, v3(125.0, 90.0, 70.0), 0.45 * smooth(46.0, 56.0, warm));
        bare = mix(bare, v3(57.0, 49.0, 48.0), 0.85 * lava);
        bare = mix(bare, v3(75.0, 68.0, 64.0), 0.85 * scar);
        bare = mix(bare, v3(213.0, 204.0, 184.0), 0.85 * salt);
        let mut col = mix(bare, leaf, cover);
        // Frost and old ice sheets left cold flat ground full of ponds and lakes, too small for the simulation.
        let mut ponds = 0.16 * smooth(5.0, -3.0, s.temp) * smooth(0.30, 0.08, s.rough) * smooth(0.7, 1.4, moist);
        if self.dry[i] < ponds {
            ponds *= smooth(-0.6, 1.0, rock.country(800.0, seed + 221, 3, 0.5));
        }
        if self.dry[i] < ponds {
            col = mix(col, v3(24.0, 44.0, 58.0), 0.8 * smooth(1.0, 0.6, self.dry[i] / ponds));
        }

        // Meadows and reeds on ground that rivers flood have the same green in all climates: 58/65/37 along the Nile, 57/63/30 along the Volga, 58/63/29 along
        // the Mississippi. In a desert that is a dark ribbon and in a dark forest a pale one. Where nothing grows it is mud.
        let green = mix(v3(112.0, 98.0, 72.0), v3(57.0, 62.0, 30.0), self.alive[0] * smooth(-4.0, 4.0, warm));
        // Brooks flood hardly anything, and rivers in gorges neither.
        let floods = self.plain[i] * smooth(0.05, 0.01, slope) * smooth(0.2, 3.0, self.flow[i].max(3.0 * self.plain[i]));
        let col = mix(col, green, floods * (0.9 - 0.4 * cover));
        mix(col, v3(26.0, 32.0, 17.0), 0.9 * self.stream(i)) * (1.0 + 0.10 * grain + 0.05 * fine)
    }
    /// Share of the pixel under the water of a river, some 0.05 km wide for the root of each km^3 a year.
    fn stream(&self, i: usize) -> f32 {
        sat(0.05 * self.flow[i].sqrt() / (self.c.pixel() * R_EARTH))
    }
    fn sea(&self, i: usize, s: &Site) -> V3 {
        let (deep, patch) = (-self.h[i], self.rocks[i].country(500.0, self.seed + 201, 5, 0.6));
        let murk = 1.0 - self.clear(i, s.temp + 1.5 * patch, 0.1 * patch);
        // Over shelves the mud of the floor feeds algae too.
        let algae = self.spots[i].mix(|k| self.g.algae[k]) + 0.12 * patch + 0.5 * murk * smooth(0.25, 0.02, deep);
        through(deep * 1000.0 * (0.2 * patch).exp(), murk, mix(v3(186.0, 182.0, 156.0), MUD, murk), tinted(algae))
    }
    /// Rivers, waves and algae make shallow seas between lands murky and green, like the north of the Caspian. The water over warm shallows beside the open
    /// ocean, like those of the Bahamas, is clear.
    fn clear(&self, i: usize, temp: f32, more: f32) -> f32 {
        smooth(14.0, 22.0, temp) * smooth(0.2, 0.5, self.spots[i].mix(|k| self.g.ocean[k]) + more) * (1.0 - sat(3.0 * self.on(F::Delta, i)))
    }
    fn lake(&self, i: usize, s: &Site) -> V3 {
        let patch = self.rocks[i].country(120.0, self.seed + 202, self.down(120.0), 0.6);
        // Real lakes of the same depth differ a lot by the silt and algae in them, which the simulation does not know.
        let kind = self.rocks[i].country(700.0, self.seed + 203, 2, 0.5);
        // The floor falls away from the shore.
        let deep = 1000.0 * self.on(F::Lake, i).max(0.002) * 1.2 * (1.0 - (self.coast[i] / 12.0).exp()) * (0.4 * patch + 0.5 * kind).exp();
        through(deep, 1.0, MUD, mix(DEEP_LAKE[1], DEEP_LAKE[0], smooth(0.4, 0.8, s.rain)))
    }
}
/// Water of so many m from above: what its floor and the mud stirred up from it send back, and its `own` colour where the floor is too deep for that. Red light
/// is lost within 3 m, blue within 5 and green within 9, so shallow lakes are green. Fitted to 40 lakes of known depth in the Blue Marble, see
/// `lakes_have_the_colours_of_real_ones`. In clear seas, `murk` 0, blue and green go some 10 m deep, which makes banks of sand turquoise.
fn through(deep: f32, murk: f32, floor: V3, own: V3) -> V3 {
    let lost = mix(v3(0.40, 0.10, 0.08), v3(0.30, 0.11, 0.19), murk) * -deep;
    let seen = |own: f32, floor: f32, lost: f32| own + (floor - own) * lost.exp();
    v3(seen(own.x, floor.x, lost.x), seen(own.y, floor.y, lost.y), seen(own.z, floor.z, lost.z))
}
/// The colour of deep water by its algae. They take away blue light and leave green: MODIS sees 14/18/39 in the empty middle of the oceans, 15/20/33 where the
/// logarithm of the algae is -0.8 and 16/24/31 where it is -0.2 (clear days of July, at least 200 km from land). About 10 of that is haze, which is not drawn on
/// the ground. What is left is made a third brighter here.
fn tinted(algae: f32) -> V3 {
    let (empty, some, much, full) = (v3(4.0, 12.0, 39.0), v3(5.0, 15.0, 32.0), v3(8.0, 21.0, 29.0), v3(14.0, 32.0, 29.0));
    mix(mix(mix(empty, some, (algae + 1.5) / 0.8), much, (algae + 0.7) / 0.7), full, algae / 0.6)
}
/// Mud on the floor of a lake, and deep lakes: those of wet country are brown from rotting leaves, those of dry country blue.
const MUD: V3 = v3(142.0, 107.0, 72.0);
const DEEP_LAKE: [V3; 2] = [v3(3.0, 4.0, 6.0), v3(0.0, 11.0, 16.0)];
fn mix(a: V3, b: V3, t: f32) -> V3 {
    a + (b - a) * sat(t)
}

/// What the painter of the fantasy map lays under the ink: the wash of each biome and what covers it, on land without the sea beside it, and
/// the other way round.
fn tint(c: Cube, biome: &[u8], water: &[Water]) -> (Vec<[u8; 4]>, Vec<[u8; 4]>) {
    let small = Cube::new(c.n / 4);
    let block = |i: usize| {
        let (f, x, y) = small.split(i);
        (0..16).map(move |k| (f * c.n + y as usize * 4 + k / 4) * c.n + x as usize * 4 + k % 4)
    };
    // Three colours and four kinds of cover, and how many pixels they are the sum of.
    type Sum = ([f32; 7], f32);
    let add = |s: Sum, v: [f32; 7]| (std::array::from_fn(|k| s.0[k] + v[k]), s.1 + 1.0);
    let mean = |s: Sum| (s.1 > 0.0).then(|| s.0.map(|x| x / s.1));
    let of = |i: usize, sea: bool| {
        mean(block(i).filter(|&j| (water[j] == Water::Sea) == sea).fold(([0.0; 7], 0.0), |s, j| {
            let b = Biome::of(biome[j]);
            let (w, on) = (b.info().wash, b.cover());
            add(s, std::array::from_fn(|k| if k < 3 { w[k] as f32 } else { on[k - 3] * 255.0 }))
        }))
    };
    let mut all: Vec<Option<[f32; 7]>> = (0..small.len()).into_par_iter().map(|i| of(i, false)).collect();
    // The colours of the land run on a little way under the sea, so that none of the sea's shows on the shore.
    for _ in 0..3 {
        all = (0..small.len()).into_par_iter().map(|i| all[i].or_else(|| mean(EIGHT.iter().filter_map(|&(x, y)| all[small.step(i, x, y)]).fold(([0.0; 7], 0.0), add)))).collect();
    }
    (0..small.len())
        .into_par_iter()
        .map(|i| {
            let v = all[i].or_else(|| of(i, true)).unwrap().map(|x| x as u8);
            ([v[0], v[1], v[2], 0], [v[3], v[4], v[5], v[6]])
        })
        .unzip()
}

/// Length of a line walked with a ruler of `wide` km, and the rest at its end. The shorter the ruler, the more bends count, so lines can only be
/// compared when the same ruler measured both.
#[cfg(test)]
pub(crate) fn walked(path: &[V3], wide: f32) -> f32 {
    let far = |a: V3, b: V3| (a - b).len() * R_EARTH;
    let (mut at, mut sum) = (path[0], 0.0);
    for w in path.windows(2) {
        // The line may leave the circle around `at` several times between these two points.
        let (mut a, b) = (w[0], w[1]);
        while far(at, b) > wide {
            let (mut lo, mut hi) = (0f32, 1f32);
            for _ in 0..20 {
                let m = 0.5 * (lo + hi);
                if far(at, a + (b - a) * m) < wide { lo = m } else { hi = m }
            }
            (at, sum) = (a + (b - a) * hi, sum + wide);
            a = at;
        }
    }
    sum + far(at, path[path.len() - 1])
}

/// The rivers that a map of `n` pixels shows.
#[cfg(test)]
pub(crate) fn rivers(f: &Frame, n: usize, seed: u64) -> Vec<River> {
    Land::unless(f, n, seed, &|_| true).unwrap().rivers
}

/// How many times longer than the straight line rivers are, for all whose ends lie `from` to `to` km apart, the straightest first.
#[cfg(test)]
pub(crate) fn winding(rivers: &[River], wide: f32, from: f32, to: f32) -> Vec<f32> {
    let mut all: Vec<f32> = rivers.iter().filter_map(|r| {
        let straight = (r.path[0] - r.path[r.path.len() - 1]).len() * R_EARTH;
        (from..to).contains(&straight).then(|| walked(&r.path, wide) / straight)
    }).collect();
    all.sort_by(f32::total_cmp);
    all
}

/// Rivers as lines, the largest first. At each fork the larger branch carries on.
fn trace(c: Cube, d: &Drains, flow: &[f32], water: &[Water], coast: &[f32]) -> Vec<River> {
    const LEAST: f32 = 4.0;
    let mut main = vec![NONE; c.len()];
    let runs = |i: usize| flow[i] >= LEAST && water[i] != Water::Sea;
    for &i in &d.order {
        let (i, j) = (i as usize, d.to[i as usize]);
        if j == NONE || !runs(i) {
            continue;
        }
        let m = &mut main[j as usize];
        if water[j as usize] != Water::Sea && (*m == NONE || flow[*m as usize] < flow[i]) {
            *m = i as u32;
        }
    }
    let mut mouths: Vec<usize> = d
        .order
        .iter()
        .map(|&i| i as usize)
        .filter(|&i| runs(i) && (d.to[i] == NONE || water[d.to[i] as usize] == Water::Sea || main[d.to[i] as usize] != i as u32))
        .collect();
    mouths.sort_by(|&a, &b| flow[b].total_cmp(&flow[a]));
    let mut out = vec![];
    for m in mouths.into_iter().take(4000) {
        let (mut path, mut size, mut bed) = (vec![], vec![], vec![]);
        if d.to[m] != NONE {
            path.push(c.dir(d.to[m] as usize));
            size.push(flow[m]);
        }
        let mut i = m;
        loop {
            path.push(c.dir(i));
            size.push(if water[i] == Water::Lake { 0.0 } else { flow[i] });
            bed.push((i as u32, flow[i]));
            if main[i] == NONE {
                break;
            }
            i = main[i] as usize;
        }
        if path.len() < 6 {
            continue;
        }
        // Take the pixels' corners off.
        for _ in 0..3 {
            let old = path.clone();
            (1..path.len() - 1).for_each(|k| path[k] = (old[k - 1] + old[k] * 2.0 + old[k + 1]).norm());
        }
        // Over flat ground water runs dead straight from pixel to pixel. Real rivers wind. How far one strays depends on the place alone, so that
        // rivers still meet at forks, and fades out towards the shore.
        for q in path.iter_mut() {
            let free = (c.read(coast, *q).abs() / 60.0).min(1.0);
            let wind = |wide: f32, s: u32| v3(fractal(*q * (R_EARTH / wide), s, 2), fractal(*q * (R_EARTH / wide), s + 1, 2), fractal(*q * (R_EARTH / wide), s + 2, 2)) * (wide * 0.22 / R_EARTH);
            *q = (*q + (wind(170.0, 301) + wind(55.0, 311)) * free).norm();
        }
        out.push(River { path, flow: size, bed });
    }
    out
}

/// How much of a pixel lies under snow or ice, and how much it shines, see `Atlas::color`.
fn glare(l: &Look, i: usize, s: &Site, grain: f32, fine: f32) -> (f32, f32) {
    if s.sea {
        let ice = smooth(0.0, 0.02, l.on(F::Ice, i)).max(smooth(-6.0, -8.0, s.temp)) * smooth(-0.5, -5.0, s.temp + grain * 3.0);
        let floes = sat(ice * 1.6 - 0.25 * (1.0 - (fine * 5.0).abs().min(1.0)));
        (floes, 255.0 * (1.0 - floes))
    } else if s.lake > 0.004 {
        let frozen = smooth(-6.0, -8.0, s.temp);
        // A little less than the sea, so that no chart of the sea floor is laid over lakes that lie below its level.
        (frozen, 250.0 - 210.0 * frozen)
    } else {
        // Snow lies where the year is cold, first on high ground, unless a warm summer melts it.
        let snow = smooth(-5.0, -10.0, s.temp + grain * 4.0) * smooth(13.0, 8.0, s.temp + s.swing) * smooth(0.0, 0.05, s.rain) * (1.0 - 0.8 * smooth(0.15, 0.6, s.veg));
        let white = smooth(0.03, 0.07, s.ice).max(snow);
        (white, 90.0 * l.stream(i) * (1.0 - white))
    }
}
/// Colours of a clear day in the growing season, close to those of cloud-free satellite pictures: the ground's own, under the plants of its biome. And how
/// white the land is. Without `all` the colours stay black, and only how much each pixel shines is worked out.
fn paint(l: &Look, patches: &[[f32; 2]], all: bool) -> (Vec<[u8; 4]>, Vec<u8>) {
    let c = l.c;
    let cell = l.g.g.dx / R_EARTH;
    let (color, snow): (Vec<[u8; 4]>, Vec<u8>) = (0..c.len())
        .into_par_iter()
        .map(|i| {
            let grain = patches[i][0];
            let s = l.site(i, patches[i]);
            let fine = if all || s.sea { l.rocks[i].noise(9.0 / cell, l.seed + 72, 3) } else { 0.0 };
            let (white, shine) = glare(l, i, &s, grain, fine);
            let col = if !all {
                V3::ZERO
            } else if s.sea {
                let deep = -l.h[i];
                let mut col = l.sea(i, &s);
                // Coral wants warm, clear water: it lines the edges of shelves and rings islands, and leaves muddy bays alone.
                let coral = smooth(16.0, 19.0, s.temp - s.swing) * smooth(35.0, 32.0, s.temp + s.swing) * smooth(0.06, 0.02, deep) * l.clear(i, s.temp, 0.0);
                if coral > 0.0 {
                    // Patches and rings of coral just below the surface.
                    let gaps = sat(0.35 + 3.0 * l.rocks[i].noise(70.0 / cell, l.seed + 73, 4));
                    let ring = smooth(0.06, 0.0, (fine - 0.05).abs()) * smooth(0.06, 0.02, deep) * gaps;
                    col = mix(mix(col, v3(50.0, 140.0, 150.0), 0.35 * coral), v3(116.0, 196.0, 190.0), 0.55 * ring * coral);
                }
                // Mud off river mouths.
                let mud = l.on(F::Delta, i) * 3.0 * smooth(120.0, 0.0, -l.coast[i] + grain * 80.0);
                mix(mix(col, v3(120.0, 103.0, 64.0), mud * 0.7), v3(226.0, 234.0, 240.0), white * 0.95)
            } else if s.lake > 0.004 {
                mix(l.lake(i, &s), v3(216.0, 226.0, 234.0), white)
            } else {
                mix(l.land(i, &s, grain, fine), v3(236.0, 241.0, 246.0) * (1.0 - 0.04 * sat(fine + 0.5)), white)
            };
            let b = |x: f32| x.clamp(0.0, 255.0) as u8;
            ([b(col.x), b(col.y), b(col.z), b(shine)], if l.water[i] == Water::Land { b(white * 255.0) } else { 0 })
        })
        .unzip();
    if !all {
        return (color, snow);
    }
    // A pixel at the water's edge shows some of both sides, or shores look cut out with scissors.
    let wet = |i: usize| l.water[i] != Water::Land;
    let soft = (0..c.len()).into_par_iter().map(|i| {
        if ![(1, 0), (0, 1), (-1, 0), (0, -1)].iter().any(|&(x, y)| wet(c.step(i, x, y)) != wet(i)) {
            return color[i];
        }
        let near = |k: usize| EIGHT.iter().map(|&(x, y)| color[c.step(i, x, y)][k] as f32).sum::<f32>() / 8.0;
        let mut out = color[i];
        (0..3).for_each(|k| out[k] = (0.5 * color[i][k] as f32 + 0.5 * near(k)) as u8);
        out
    }).collect();
    (soft, snow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;
    use crate::params::Params;
    use crate::planet::Sim;

    #[test]
    fn faces_of_the_cube_meet() {
        let c = Cube::new(32);
        let texel = 2.0 / 32.0;
        for i in 0..c.len() {
            assert_eq!(c.at(c.dir(i)), i);
            for (x, y) in EIGHT {
                let d = (c.dir(c.step(i, x, y)) - c.dir(i)).len();
                assert!(d > 0.0 && d < 1.6 * texel, "a step from {i} by {x},{y} goes {d:.3}");
            }
        }
        // A smooth quantity reads the same from either side of an edge.
        let v: Vec<f32> = (0..c.len()).map(|i| c.dir(i).x + 2.0 * c.dir(i).y - c.dir(i).z).collect();
        let mut r = Rng::new(4);
        for _ in 0..4000 {
            let q = r.dir();
            assert!((c.read(&v, q) - (q.x + 2.0 * q.y - q.z)).abs() < 0.03, "{q:?}");
        }
        assert!(((0..c.len()).map(|i| c.area(i)).sum::<f32>() / 5.1006e8 - 1.0).abs() < 2e-3);
    }

    /// Pixels on the line between two cells at sea counted as land of a third one that has no share there, and got no rain, no warmth and no plants: a dashed
    /// pink line beside a river's mouth.
    #[test]
    fn a_cell_without_a_share_has_no_say() {
        let s = Spot { id: [0, 1, 2], w: [0.0, 0.4, 0.6] };
        assert_eq!(s.mix_of(|k| k == 0, |_| 5.0), None);
        assert_eq!(s.mix_of(|k| k < 2, |k| [5.0, 7.0, 9.0][k]), Some(7.0));
    }

    /// Wetness was ranked within each cell alone, so it jumped from dry to wet at every border, and the hexagons of the grid showed as patches.
    #[test]
    fn order_passes_over_gradually_from_cell_to_cell() {
        let f = Frame::of(&Sim::new(Params { level: 4, seed: 2, ..Default::default() }));
        let ground = Ground::new(&f, 1);
        let c = Cube::new(512);
        let (spots, nearest): (Vec<Spot>, Vec<u32>) = (0..c.len()).into_par_iter().map(|i| {
            let q = c.dir(i);
            (ground.spot(q, &ground.rock(f.under(q))), f.grid.nearest(f.under(q)))
        }).unzip();
        // Every cell has its wet end in the north, next to the dry end of the one before.
        let key: Vec<f32> = (0..c.len()).map(|i| c.dir(i).lat_lon().0).collect();
        let dry = order_in_cells(f.grid.n, &spots, &nearest, |_| true, &key);
        let mut step = [(0.0, 0.0f32); 2];
        for i in (0..c.len()).filter(|&i| key[i].abs() < 60.0) {
            for j in [c.step(i, 1, 0), c.step(i, 0, 1)] {
                let k = &mut step[(nearest[i] != nearest[j]) as usize];
                (k.0, k.1) = (k.0 + (dry[i] - dry[j]).powi(2), k.1 + 1.0);
            }
        }
        let [inside, across] = step.map(|k: (f32, f32)| (k.0 / k.1).sqrt());
        eprintln!("from pixel to pixel the order changes by {inside:.3} inside cells and {across:.3} from one cell to the next");
        assert!(across < 2.0 * inside, "{inside:.3} inside, {across:.3} across");
    }

    /// Of all that is painted, nothing may follow the grid. How much colours change differs from planet to planet, so this takes many. To show that it
    /// would notice, it looks once more at the same pictures with half of the cells a little brighter, by 3 of 255.
    #[test]
    fn borders_of_cells_do_not_show() {
        let all: Vec<[(f32, f32, f32); 2]> = (1..=18).into_par_iter().map(|seed| {
            let mut s = Sim::new(Params { level: 4, seed, t_start: -60.0, crust0: 0.8, water0: 0.19, impact_flux: 0.0, ..Default::default() });
            while s.t < -50.0 {
                s.step();
            }
            let f = Frame::of(&s);
            let a = Atlas::new(&f, 256, 3);
            let cell: Vec<usize> = (0..a.cube.len()).map(|i| f.grid.nearest(f.under(a.cube.dir(i))) as usize).collect();
            let light = |i: usize| (a.water[i] == Water::Land && a.snow[i] < 25 && a.coast[i] > 60.0).then(|| a.color[i][..3].iter().map(|&x| x as f32).sum::<f32>() / 3.0);
            let fault = |i: usize| if noise(cell[i] as u32) { 3.0 } else { 0.0 };
            let mut one = [(0.0, 0.0, 0.0); 2];
            for (i, j) in (0..a.cube.len()).flat_map(|i| [(i, a.cube.step(i, 1, 0)), (i, a.cube.step(i, 0, 1))]) {
                if let (Some(x), Some(y)) = (light(i), light(j)) {
                    let k = &mut one[(cell[i] != cell[j]) as usize];
                    *k = (k.0 + (x - y).powi(2), k.1 + (x + fault(i) - y - fault(j)).powi(2), k.2 + 1.0);
                }
            }
            one
        }).collect();
        let sum = |k: usize| all.iter().fold((0.0, 0.0, 0.0), |t, o| (t.0 + o[k].0, t.1 + o[k].1, t.2 + o[k].2));
        let (inside, across) = (sum(0), sum(1));
        let (still, moved) = ((across.0 / across.2 / (inside.0 / inside.2)).sqrt(), (across.1 / across.2 / (inside.1 / inside.2)).sqrt());
        eprintln!("from one cell to the next the brightness changes {still:.3} times as much as inside cells, with a fault {moved:.3} times, {} pairs", across.2);
        assert!(across.2 > 3000.0 && still < 1.2, "{still:.2} times as much across borders, {} pairs", across.2);
        assert!(moved > 1.2, "a fault would go unnoticed: {moved:.2}");
    }
    /// Half of all cells, in no order.
    fn noise(i: u32) -> bool {
        (i.wrapping_mul(0x9E37_79B1) >> 16) & 1 == 1
    }

    #[test]
    fn each_shore_knows_how_large_its_land_is() {
        for n in [96, 768] {
            let c = Cube::new(n);
            // Discs of 250, 900 and 2500 km, one of them across the corner of a face, and the largest with a lake.
            let isles = [(5.0, 10.0, 250.0f32), (35.0, 135.0, 900.0), (-50.0, -80.0, 2500.0)].map(|(a, b, r)| (V3::from_lat_lon(a, b), r));
            let off = |q: V3, m: V3| q.dot(m).clamp(-1.0, 1.0).acos() * R_EARTH;
            let water: Vec<Water> = (0..c.len()).map(|i| c.dir(i)).map(|q| if off(q, isles[2].0) < 300.0 { Water::Lake } else if isles.iter().any(|m| off(q, m.0) < m.1) { Water::Land } else { Water::Sea }).collect();
            let v = lands(c, &water);
            let small = Cube::new((v.len() / 6).isqrt());
            for i in 0..small.len() {
                let q = small.dir(i);
                let near = isles.iter().map(|m| (off(q, m.0) - m.1, m.1)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                let is = 2.0 * (2049f32.powf(v[i] as f32 / 255.0) - 1.0);
                if near.0 < 500.0 {
                    // A cap of a sphere has a little less ground than a flat disc.
                    assert!((is / near.1 - 1.0).abs() < 0.08, "{:.0} km off a disc of {} km the map takes it for {is:.0} km", near.0, near.1);
                } else if near.0 > 800.0 {
                    assert_eq!(v[i], 0);
                }
            }
        }
    }

    /// The detail is made up, but it may not contradict the simulation.
    #[test]
    fn detail_agrees_with_the_simulation() {
        let mut s = Sim::new(Params { level: 4, seed: 2, t_start: -60.0, crust0: 0.8, water0: 0.19, impact_flux: 0.0, ..Default::default() });
        while s.t < -50.0 {
            s.step();
        }
        let f = Frame::of(&s);
        let a = Atlas::new(&f, 256, 1);
        let g = &f.grid;
        // The middle of a cell is land or sea as the simulation says, unless its neighbours all but outvote it.
        let same = (0..g.n).filter(|&i| (a.water[a.cube.at(g.pos[i])] != Water::Sea) == f.land(i)).count();
        assert!(same as f32 > 0.93 * g.n as f32, "{same} of {} cells agree", g.n);
        let share = |v: &dyn Fn(usize) -> bool, w: &dyn Fn(usize) -> f32, n: usize| (0..n).filter(|&i| v(i)).map(w).sum::<f32>() / (0..n).map(w).sum::<f32>();
        let (real, drawn) = (share(&|i| f.land(i), &|i| g.area[i], g.n), share(&|i| a.water[i] != Water::Sea, &|i| a.cube.area(i), a.cube.len()));
        assert!((real - drawn).abs() < 0.03, "land covers {real:.3} of the planet and {drawn:.3} of its picture");
        // So is its height, inland where no shore pulls it down.
        let (mut off, mut all) = (0.0, 0.0);
        let mut sum = vec![(0f32, 0f32); g.n];
        (0..a.cube.len()).filter(|&i| a.water[i] == Water::Land).for_each(|i| {
            let c = &mut sum[g.nearest(a.cube.dir(i)) as usize];
            (c.0, c.1) = (c.0 + a.height[i], c.1 + 1.0);
        });
        for i in (0..g.n).filter(|&i| f.land(i) && g.nb(i).iter().all(|&j| f.land(j as usize)) && sum[i].1 > 0.0) {
            off += (sum[i].0 / sum[i].1 - f.get(F::Z, i)).abs();
            all += f.get(F::Z, i).abs();
        }
        assert!(off < 0.35 * all, "heights differ by {:.0}%", off / all * 100.0);
        // Water runs down, and to the sea's side of each coast distances are negative.
        for r in &a.rivers {
            for w in r.path.windows(2) {
                assert!((w[1] - w[0]).len() < 0.05, "a river jumps");
            }
        }
        assert!(a.rivers.len() > 5, "only {} rivers", a.rivers.len());
        assert!((0..a.cube.len()).all(|i| a.coast[i].abs() < 60.0 || (a.coast[i] > 0.0) == (a.water[i] == Water::Land)));
    }

    fn world() -> Frame {
        planet(2)
    }
    /// Several tests look at the same planets, 1 to 8, so each is made once. Ask for them before the work is shared among threads: one that waits
    /// here for a planet cannot help to make it, and all could wait for each other.
    fn planet(seed: u64) -> Frame {
        static MADE: [OnceLock<Frame>; 9] = [const { OnceLock::new() }; 9];
        MADE[seed as usize].get_or_init(|| grow(seed)).clone()
    }
    fn grow(seed: u64) -> Frame {
        let mut s = Sim::new(Params { level: 4, seed, t_start: -60.0, crust0: 0.8, water0: 0.19, impact_flux: 0.0, ..Default::default() });
        while s.t < -57.0 {
            s.step();
        }
        let mut f = Frame::of(&s);
        for x in [F::Dug, F::Fjord, F::Delta, F::Swamp, F::Banks, F::Valley, F::Ice, F::Lake, F::Imp, F::Volc] {
            f.f[x as usize].fill(0.0);
        }
        for i in 0..f.grid.n {
            f.f[F::Temp as usize][i] = 12.0;
            f.f[F::Swing as usize][i] = 8.0;
            f.f[F::Precip as usize][i] = 1.0;
            f.f[F::Evap as usize][i] = 0.5;
            f.f[F::Veg as usize][i] = 0.6;
            f.f[F::Wood as usize][i] = 0.0;
        }
        // Air as today, or no plants would grow.
        (f.t, f.o2) = (0.0, 0.0);
        f
    }
    /// On plains that slope evenly rivers once ran side by side, dead straight, over hundreds of kilometres.
    #[test]
    fn rivers_wind_and_join_on_even_slopes() {
        let mid = V3::from_lat_lon(20.0, 30.0);
        let (east, north) = mid.east_north();
        let c = Cube { n: 128, window: Some(Window { mid, east, north, half: 0.1 }) };
        // The sea lies in the south, and the land rises 100 m from there to the north.
        let water: Vec<Water> = (0..c.len()).map(|i| if i / c.n >= c.n - 3 { Water::Sea } else { Water::Land }).collect();
        let slope: Vec<f32> = (0..c.len()).map(|i| 0.1 + 0.5 * c.dir(i).dot(north) + 0.1 * c.dir(i).dot(east)).collect();
        let flat = vec![0.1; c.len()];
        let bumps: Vec<f32> = (0..c.len()).map(|i| fractal(c.dir(i) * (0.55 / c.pixel()), 5, 1) / 0.18).collect();
        // Share of the land that sends its water the most usual way, and the share where rivers join.
        let look = |h: &[f32], bumps: &[f32]| {
            let d = drain(c, h, &water, &[], bumps);
            let (mut ways, mut into) = (std::collections::HashMap::new(), vec![0; c.len()]);
            for &i in &d.order {
                *ways.entry(d.to[i as usize] as i32 - i as i32).or_insert(0) += 1;
                into[d.to[i as usize] as usize] += 1;
            }
            let all = d.order.len() as f32;
            (*ways.values().max().unwrap() as f32 / all, into.iter().zip(&water).filter(|&(&k, &w)| k > 1 && w == Water::Land).count() as f32 / all)
        };
        assert!(look(&slope, &vec![0.0; c.len()]).0 > 0.8, "without bumps the water should run straight, or this test shows nothing");
        for (what, h) in [("slope", &slope), ("flat ground", &flat)] {
            let (same, join) = look(h, &bumps);
            println!("{what}: {same:.2} of the land drains the same way and rivers join on {join:.2}");
            assert!(same < 0.6 && join > 0.1, "{what}: {same:.2} of the land drains the same way and rivers join on {join:.2}");
        }
    }
    /// While time passes the map is drawn on fewer pixels. Once it stands still a finer one takes its place, and nothing may move then.
    #[test]
    fn a_quick_map_shows_the_same_land_as_a_fine_one() {
        let f = world();
        let (quick, fine) = (Atlas::new(&f, 96, 3), Atlas::new(&f, 384, 3));
        let (mut same, mut all) = (0.0, 0.0);
        for i in 0..fine.cube.len() {
            let j = quick.cube.at(fine.cube.dir(i));
            let a = fine.cube.area(i);
            all += a;
            same += if (quick.water[j] == Water::Sea) == (fine.water[i] == Water::Sea) { a } else { 0.0 };
        }
        assert!(same / all > 0.96, "only {:.3} of the planet is the same", same / all);
        assert!(Atlas::unless(&f, 96, 3, Parts::ALL, |x| x < 0.5).is_none(), "the work goes on though nobody wants it");
    }
    /// The app works out only what the view on screen shows, and adds the rest when another one is chosen. No order may change a picture.
    #[test]
    fn what_is_added_later_is_the_same() {
        let mut f = world();
        for i in 0..f.grid.n {
            // Ice at the poles and lakes in a third of the land.
            let y = f.grid.pos[i].y;
            f.f[F::Temp as usize][i] = 26.0 - 50.0 * y * y;
            f.f[F::Ice as usize][i] = if y.abs() > 0.85 { 1.0 } else { 0.0 };
            f.f[F::Lake as usize][i] = if i % 3 == 0 && f.land(i) { 0.05 } else { 0.0 };
        }
        let all = Atlas::new(&f, 96, 3);
        let (orbit, clouds, map) = (Parts { orbit: true, ..Default::default() }, Parts { clouds: true, ..Default::default() }, Parts { map: true, ..Default::default() });
        assert!(all.color.iter().any(|c| c[3] < 40 && c[0] > 200) && all.sky.kinds.iter().any(|k| k[0] > 100) && all.isles.iter().any(|&x| x > 0), "too little to see for a test");
        for order in [[map, orbit.and(clouds)], [orbit, map.and(clouds)], [orbit.and(clouds), map], [clouds, orbit.and(map)]] {
            let first = Atlas::unless(&f, 96, 3, order[0], |_| true).unwrap();
            let shine = |a: &Atlas| a.color.iter().map(|c| c[3]).collect::<Vec<_>>();
            assert!(first.height == all.height && first.biome == all.biome && first.snow == all.snow && shine(&first) == shine(&all), "{order:?}: another land");
            let more = first.more(&f, 3, order[1], |_| true).unwrap();
            for (a, has) in [(&first, order[0]), (&more, order[1])] {
                assert!(if has.orbit { a.color == all.color } else { a.color.iter().all(|c| c[..3] == [0; 3]) }, "{order:?}: other colours");
                assert!(if has.clouds { a.sky.kinds == all.sky.kinds && a.sky.ease == all.sky.ease && a.cloudy == all.cloudy } else { a.sky.kinds.is_empty() && a.cloudy.is_empty() }, "{order:?}: other clouds");
                assert!(if has.map { a.wash == all.wash && a.cover == all.cover && a.isles == all.isles } else { a.wash.is_empty() && a.cover.is_empty() && a.isles.is_empty() }, "{order:?}: another map");
            }
            assert!(first.more(&f, 3, order[1], |_| false).is_none(), "the work goes on though nobody wants it");
        }
    }
    /// A closer look adds what is too small for the wide picture. It may not move what is already on it, or the land would jump as one zooms in.
    #[test]
    fn a_closer_look_adds_detail_to_the_same_land() {
        // The shore of all three planets together: how far one island moves is chance.
        let (mut near, mut moved, mut far) = (0, 0, 0);
        for f in [1, 2, 3].map(planet) {
            let a = Atlas::new(&f, 256, 3);
            // Where the largest river reaches the sea.
            let r = a.rivers.iter().max_by(|x, y| x.bed[0].1.total_cmp(&y.bed[0].1)).unwrap();
            let mid = a.cube.dir(r.bed[4].0 as usize);
            let (east, north) = mid.east_north();
            let w = Window { mid, east, north, half: 0.12 };
            let c = Atlas::closer(&f, &a, w, 384, 3, |_| true).unwrap();
            assert_eq!((c.cube.len(), c.color.len(), c.height.len()), (384 * 384, 384 * 384, 384 * 384));
            assert!((0..c.cube.len()).step_by(77).all(|i| c.cube.at(c.cube.dir(i)) == i));
            let (mut same, mut all, mut off, mut high, mut land) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for i in (0..c.cube.len()).filter(|&i| w.has(c.cube.dir(i), 0.05)) {
                let (j, k) = (a.cube.at(c.cube.dir(i)), c.cube.area(i));
                all += k;
                same += if a.water[j] == c.water[i] { k } else { 0.0 };
                if a.water[j] == Water::Land && c.water[i] == Water::Land {
                    (off, high, land) = (off + (c.height[i] - a.height[j]) * k, high + a.height[j] * k, land + k);
                }
                assert!((c.water[i] == Water::Land) == (c.coast[i] > 0.0) || c.coast[i].abs() < 8.0);
            }
            println!("{:.3} the same, height off by {:.0} m of {:.0}", same / all, 1000.0 * off / land, 1000.0 * high / land);
            assert!(same / all > 0.9, "only {:.2} of the land and sea are the same", same / all);
            assert!((off / high).abs() < 0.15, "the land stands {:.0} m higher than before, on {:.0} m", 1000.0 * off / land, 1000.0 * high / land);
            // Between the pixels of the wide picture the shore wanders, but by less than one of them. Its length tells little, since that of the wide picture is mostly the teeth of its pixels.
            for i in (0..c.cube.len()).filter(|&i| w.has(c.cube.dir(i), 0.05)) {
                let side = |q: V3| a.cube.read_by(|j| if a.water[j] == Water::Land { 1.0 } else { -1.0 }, q);
                let (q, px) = (c.cube.dir(i), a.cube.pixel());
                if (side(q) > 0.0) != (c.water[i] == Water::Land) {
                    moved += 1;
                    far += ![(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)].iter().any(|&(x, y)| (side((q + (east * x + north * y) * px).norm()) > 0.0) == (c.water[i] == Water::Land)) as u32;
                }
                near += (side(q).abs() < 0.99) as u32;
            }
            assert!(Atlas::closer(&f, &a, w, 64, 3, |_| false).is_none());
        }
        println!("of {near} pixels near the shore {moved} changed sides, {far} of them far from it");
        assert!(moved * 20 > near && moved * 2 < near && far * 25 < moved, "of {near} pixels near the shore {moved} changed sides, {far} of them far from it");
    }
    /// Fjords, canyons, deltas and swamps are narrower than a cell. The simulation only says how deep, wide or large they are, and so they must
    /// come out in the picture.
    #[test]
    fn narrow_landforms_come_out_as_large_as_simulated() {
        let plain = world();
        let g = plain.grid.clone();
        let land: Vec<bool> = (0..g.n).map(|i| plain.land(i)).collect();
        let shore = |i: usize| g.nb(i).iter().any(|&j| land[j as usize] != land[i]);
        let with = |x: &[(F, f32)], on: &dyn Fn(usize) -> bool| {
            let mut f = world();
            for i in (0..g.n).filter(|&i| on(i)) {
                x.iter().for_each(|&(x, v)| f.f[x as usize][i] = v);
                // Water leaves every cell. Those that were sea before have no way out.
                f.marks[i] &= 15;
            }
            Atlas::new(&f, 192, 3)
        };
        let none = with(&[], &|_| false);
        let area = |a: &Atlas, on: &dyn Fn(usize) -> bool| (0..a.cube.len()).filter(|&i| on(i)).map(|i| a.cube.area(i)).sum::<f32>();
        let near: Vec<usize> = (0..none.cube.len()).map(|i| g.nearest(none.cube.dir(i)) as usize).collect();

        // The sea comes in along streams, far from the old shore, but takes little land.
        let a = with(&[(F::Fjord, 0.6), (F::Dug, 0.6)], &|i| land[i] && shore(i));
        let new: Vec<usize> = (0..a.cube.len()).filter(|&i| a.water[i] == Water::Sea && none.water[i] == Water::Land).collect();
        let coast = |a: &Atlas| area(a, &|i| land[near[i]] && shore(near[i]) && a.water[i] == Water::Land);
        // Ice makes the open coast more ragged too, which gives land here and takes it there.
        let lost = 1.0 - coast(&a) / coast(&none);
        let inland = new.iter().map(|&i| none.coast[i]).fold(0.0, f32::max);
        assert!((0.01..0.25).contains(&lost) && inland > 60.0, "fjords take {lost:.3} of the coast and reach {inland:.0} km inland");
        // The raggedness reaches a little into the cells beside, but nothing far from the old shore is drowned where there are no troughs.
        let stray = new.iter().filter(|&&i| none.coast[i] >= 100.0 && !(land[near[i]] && shore(near[i]))).count();
        assert!(new.iter().all(|&i| a.height[i] < 0.0) && stray * 50 < new.len(), "{stray} of {} pixels of new sea lie far from any trough", new.len());

        // Deltas have the area they should, next to land that was there before.
        let share = 0.2;
        let a = with(&[(F::Delta, share)], &|i| !land[i] && shore(i) && plain.get(F::Z, i) > -0.6);
        let (made, asked) = (area(&a, &|i| a.water[i] == Water::Land && none.water[i] == Water::Sea), (0..g.n).filter(|&i| !land[i] && shore(i) && plain.get(F::Z, i) > -0.6).map(|i| share * g.area[i]).sum::<f32>());
        assert!(asked > 0.0 && (0.4..1.2).contains(&(made / asked)), "deltas cover {made:.0} km2, not {asked:.0}");
        assert!(a.rivers.len() > none.rivers.len(), "no river branches");

        // Rivers end where ice covers the ground.
        let a = with(&[(F::Ice, 1.5), (F::Temp, -20.0)], &|i| land[i] && g.pos[i].x > 0.0);
        let runs = |a: &Atlas, ice: bool| a.rivers.iter().flat_map(|r| r.path.iter().zip(&r.flow)).filter(|(q, w)| **w > 0.0 && ice == matches!(Biome::of(a.biome[a.cube.at(**q)]), Biome::IceSheet | Biome::Glacier)).count();
        assert!(runs(&a, true) == 0 && runs(&a, false) > 10 && runs(&a, false) < runs(&none, false) * 9 / 10, "{} on ice, {} off it, {} before", runs(&a, true), runs(&a, false), runs(&none, false));

        // Swamps cover their share of the land.
        let a = with(&[(F::Swamp, 0.3)], &|i| land[i]);
        let dry = area(&a, &|i| a.water[i] == Water::Land);
        let wet = area(&a, &|i| Biome::of(a.biome[i]).info().group == "Wetlands") / dry;
        assert!((wet - 0.3).abs() < 0.05, "swamps cover {wet:.2} of the land, not 0.3");

        // A canyon is as deep as simulated: from the river up to the ground some way off. Look at a tableland.
        let table = |i: usize| g.pos[i].x > 0.8;
        let high = |i: usize| g.pos[i].x > 0.88;
        let none = with(&[(F::Z, 1.2)], &table);
        let a = with(&[(F::Z, 1.2), (F::Valley, 0.45), (F::Wide, 150.0)], &table);
        let drop = |a: &Atlas| {
            let mut all = vec![];
            for i in (0..g.n).filter(|&i| high(i)) {
                let mut h: Vec<f32> = (0..a.cube.len()).filter(|&k| near[k] == i && a.water[k] == Water::Land).map(|k| a.height[k]).collect();
                h.sort_by(f32::total_cmp);
                if h.len() > 20 {
                    all.push(h[h.len() / 2] - h[h.len() / 40]);
                }
            }
            assert!(all.len() > 50, "only {} cells", all.len());
            all.iter().sum::<f32>() / all.len() as f32
        };
        let (cut, uncut) = (drop(&a), drop(&none));
        assert!(cut > uncut + 0.05 && cut > 0.2, "canyons of 450 m lie {cut:.2} km deep, without them {uncut:.2}");
    }

    /// Bare ground takes its colour from what it is made of.
    #[test]
    fn rock_sand_and_mud_have_their_own_colours() {
        let look = |x: &[(F, f32)]| {
            let a = Atlas::new(&desert(2, x), 64, 3);
            let on: Vec<[u8; 4]> = (0..a.cube.len()).filter(|&i| a.water[i] == Water::Land).map(|i| a.color[i]).collect();
            [0, 1, 2].map(|k| on.iter().map(|c| c[k] as f32).sum::<f32>() / on.len() as f32)
        };
        let granite = look(&[(F::Sed, 0.0), (F::Hc, 35.0), (F::Ho, 1.0)]);
        let basalt = look(&[(F::Sed, 0.0), (F::Hc, 0.0), (F::Ho, 10.0)]);
        let sand = look(&[(F::Sed, 2.0), (F::Sand, 0.6), (F::Hc, 35.0), (F::Ho, 1.0)]);
        let mud = look(&[(F::Sed, 2.0), (F::Sand, 0.05), (F::Hc, 35.0), (F::Ho, 1.0)]);
        let light = |c: [f32; 3]| c.iter().sum::<f32>() / 3.0;
        let warm = |c: [f32; 3]| c[0] - c[2];
        let said = format!("granite {granite:.0?}, basalt {basalt:.0?}, sand {sand:.0?}, mud {mud:.0?}");
        assert!(light(basalt) < 0.75 * light(granite), "{said}");
        // The shades of the real deserts differ by no more than 17 in this, from the darkest to the palest.
        assert!(warm(sand) > warm(mud) + 7.0 && light(sand) > light(mud) + 10.0, "{said}");
        assert!(warm(mud) > warm(granite), "{said}");
        // Where no mud lies, it cannot matter that nearly all of it is sand.
        let [none, all] = [0.05, 0.95].map(|x| light(look(&[(F::Hc, 35.0), (F::Ho, 1.0), (F::Sed, 0.0), (F::Sand, x)])));
        assert!((none - all).abs() < 2.0, "ground without sand has a brightness of {none:.0} or {all:.0}");
    }
    /// Planet `seed` as a desert of the given ground.
    fn desert(seed: u64, x: &[(F, f32)]) -> Frame {
        let mut f = planet(seed);
        for &(x, v) in [(F::Veg, 0.0), (F::Precip, 0.1), (F::Temp, 22.0), (F::TCrust, -1000.0)].iter().chain(x) {
            f.f[x as usize].fill(v);
        }
        f
    }
    /// A flat of clay was once dotted with dark rock, though it lay under half a kilometre of mud. So where bare rock is darkest,
    /// mud must brighten it more than elsewhere.
    #[test]
    fn mud_hides_the_dark_rock_beneath_it() {
        let grounds: Vec<[Frame; 2]> = (1..=8).map(|seed| [0.0, 0.5].map(|sed| desert(seed, &[(F::Hc, 35.0), (F::Ho, 1.0), (F::Sand, 0.13), (F::Sed, sed)]))).collect();
        let all: Vec<[f32; 3]> = grounds.par_iter().map(|two| {
            let [rock, clay] = [0, 1].map(|k| Atlas::new(&two[k], 64, 3));
            let light = |a: &Atlas, i: usize| a.color[i][..3].iter().map(|&x| x as f32).sum::<f32>() / 3.0;
            let mut on: Vec<(f32, f32)> = (0..rock.cube.len()).filter(|&i| rock.water[i] == Water::Land && clay.water[i] == Water::Land)
                .map(|i| (light(&rock, i), light(&clay, i) - light(&rock, i))).collect();
            on.sort_by(|a, b| a.0.total_cmp(&b.0));
            let dark = on.len() / 20;
            let lift = |on: &[(f32, f32)]| on.iter().map(|x| x.1).sum::<f32>() / on.len().max(1) as f32;
            [dark as f32, dark as f32 * lift(&on[..dark]), dark as f32 * lift(&on)]
        }).collect();
        eprintln!("spots, how much mud brightens them and all, planet by planet: {:.1?}", all.iter().map(|x| [x[0], x[1] / x[0], x[2] / x[0]]).collect::<Vec<_>>());
        let [n, dark, usual] = [0, 1, 2].map(|k| all.iter().map(|x| x[k]).sum::<f32>());
        let (dark, usual) = (dark / n, usual / n);
        eprintln!("mud brightens the darkest rock by {dark:.1} and all rock by {usual:.1}");
        assert!(n > 50.0 && dark > usual + 3.0, "mud brightens the darkest rock by {dark:.1} and all rock by {usual:.1}, {n} spots");
    }
    /// Depth in m (†) and colour of the middle of 40 lakes in NASA's Blue Marble of 2004, at 500 m a pixel. Turkana is left out: 30 m deep, and
    /// olive all over (70, 74, 31) from one muddy river.
    #[test]
    fn lakes_have_the_colours_of_real_ones() {
        // Victoria, Tanganyika, Malawi, Superior, Michigan, Erie centre, Erie west, St Clair, Nicaragua, Winnipeg north, Winnipeg south, Manitoba,
        // Ladoga, Vanern, Peipus, Okeechobee, Tai, Khanka, Athabasca, Great Slave.
        let wet = [
            (40.0, [0.0, 9.0, 4.0]), (570.0, [0.0, 1.0, 5.0]), (292.0, [0.0, 1.0, 6.0]), (147.0, [0.0, 3.0, 8.0]), (85.0, [1.0, 3.0, 7.0]),
            (19.0, [1.0, 7.0, 5.0]), (7.0, [20.0, 53.0, 30.0]), (3.4, [9.0, 54.0, 41.0]), (13.0, [7.0, 19.0, 6.0]), (13.0, [20.0, 41.0, 12.0]),
            (10.0, [41.0, 44.0, 17.0]), (4.0, [47.0, 82.0, 40.0]), (52.0, [0.0, 6.0, 6.0]), (27.0, [2.0, 8.0, 5.0]), (7.0, [6.0, 13.0, 5.0]),
            (2.7, [20.0, 16.0, 6.0]), (1.9, [101.0, 102.0, 68.0]), (4.5, [91.0, 87.0, 56.0]), (20.0, [1.0, 8.0, 4.0]), (40.0, [13.0, 30.0, 15.0]),
        ];
        // Titicaca, Caspian north, Caspian south, Aral east, Aral west, Aral north, Balkhash west, Balkhash east, Urmia, Issyk-Kul, Van, Qinghai,
        // Great Salt, Nam Co, Alakol, Sasykkol, Tengiz, Chad pool, Pyramid, Mar Chiquita.
        let dry = [
            (107.0, [0.0, 2.0, 1.0]), (5.0, [7.0, 49.0, 25.0]), (325.0, [0.0, 3.0, 4.0]), (3.0, [127.0, 134.0, 98.0]), (20.0, [0.0, 19.0, 8.0]),
            (13.0, [3.0, 32.0, 12.0]), (5.0, [11.0, 58.0, 37.0]), (8.0, [16.0, 72.0, 57.0]), (5.0, [39.0, 80.0, 52.0]), (278.0, [1.0, 4.0, 19.0]),
            (171.0, [1.0, 8.0, 13.0]), (20.0, [0.0, 19.0, 24.0]), (4.5, [29.0, 68.0, 17.0]), (40.0, [0.0, 23.0, 40.0]), (22.0, [1.0, 33.0, 28.0]),
            (3.3, [103.0, 114.0, 78.0]), (2.5, [33.0, 54.0, 12.0]), (1.5, [90.0, 91.0, 52.0]), (60.0, [2.0, 25.0, 19.0]), (5.0, [42.0, 50.0, 27.0]),
        ];
        let real: Vec<(f32, [f32; 3], V3)> = wet.iter().map(|w| (w.0, w.1, DEEP_LAKE[0])).chain(dry.iter().map(|d| (d.0, d.1, DEEP_LAKE[1]))).collect();
        let mut off = 0.0;
        for (from, to) in [(0.0, 5.5), (5.5, 9.0), (9.0, 15.0), (15.0, 30.0), (30.0, 1e4)] {
            let some: Vec<_> = real.iter().filter(|l| l.0 > from && l.0 <= to).collect();
            let (mut is, mut has) = (v3(0.0, 0.0, 0.0), v3(0.0, 0.0, 0.0));
            for (deep, c, own) in &some {
                let (a, b) = (v3(c[0], c[1], c[2]), through(*deep, 1.0, MUD, *own));
                off += (a - b).dot(a - b) / 3.0 / real.len() as f32;
                (is, has) = (is + a * (1.0 / some.len() as f32), has + b * (1.0 / some.len() as f32));
            }
            let d = has - is;
            eprintln!("{:2} lakes of {from} to {to} m: {:3.0} {:3.0} {:3.0}, really {:3.0} {:3.0} {:3.0}", some.len(), has.x, has.y, has.z, is.x, is.y, is.z);
            assert!(d.x.abs().max(d.y.abs()).max(d.z.abs()) < 14.0, "lakes of {from} to {to} m are off by {:.0} {:.0} {:.0} of 255", d.x, d.y, d.z);
        }
        // Single lakes differ by the silt and algae in them. If all had the same colour, it would be 31 off.
        assert!(off.sqrt() < 21.0, "off by {:.1} of 255", off.sqrt());
        // Shelf seas 40 m deep look like the ocean, clear or murky. Banks of sand 5 m deep shine: 0, 94, 126 west of Andros in the Bahamas.
        let (sand, none) = (v3(186.0, 182.0, 156.0), v3(0.0, 0.0, 0.0));
        for murk in [0.0, 1.0] {
            let c = through(40.0, murk, sand, none);
            assert!(c.x.max(c.y).max(c.z) < 8.0, "{:.0} {:.0} {:.0}", c.x, c.y, c.z);
        }
        assert!(through(5.0, 0.0, sand, none).y > 90.0);
    }
    /// Rivers here once seemed far too straight, because the real ones had been measured with every small bend.
    #[test]
    fn a_shorter_ruler_finds_more_bends() {
        // A wave 100 km long and 30 km high along the equator, and a straight line.
        let line = |high: f32| -> Vec<V3> {
            (0..=2000).map(|k| k as f32).map(|x| V3::from_lat_lon((high * (x * std::f32::consts::TAU / 100.0).sin() / R_EARTH).to_degrees(), (x / R_EARTH).to_degrees())).collect()
        };
        let long = |high: f32, wide: f32| walked(&line(high), wide) / 2000.0;
        assert!([5.0, 50.0, 400.0].iter().all(|&w| (long(0.0, w) - 1.0).abs() < 0.01), "a straight line is as long with any ruler");
        // The arc length of that wave is 1.62 times its base, by numerical integration.
        let l = [2.0, 25.0, 40.0, 430.0].map(|w| long(30.0, w));
        println!("{l:.3?}");
        assert!((l[0] - 1.62).abs() < 0.02 && l[0] > l[1] && l[1] > l[2] && l[2] > 1.05 && l[3] < 1.03, "{l:.3?}");
    }
    /// Half of 374 real rivers over 300 km across are at least this much longer than the straight line, with rulers of 25, 50 and 100 km. Measured on the
    /// courses of Natural Earth, joined over gaps of up to 40 km.
    #[test]
    fn rivers_wind_about_as_much_as_real_ones() {
        const REAL: [(f32, f32); 3] = [(25.0, 1.253), (50.0, 1.192), (100.0, 1.134)];
        let rivers: Vec<River> = (1..=4).flat_map(|seed| super::rivers(&planet(seed), 768, seed)).collect();
        let ours = REAL.map(|(w, _)| { let l = winding(&rivers, w, 300.0, 1e5); (l.len(), l[l.len() / 2]) });
        let bends = ours.iter().zip(REAL).map(|(x, (_, real))| (x.1 - 1.0) / (real - 1.0)).sum::<f32>() / 3.0;
        println!("{} rivers, {:.3?} times the straight line, really {REAL:.3?}: {bends:.2} of the real bends", ours[0].0, ours.map(|x| x.1));
        assert!(ours[0].0 > 150, "only {} rivers", ours[0].0);
        // 0.79 here, give or take 0.05 by chance, and 0.67 when nothing turns water aside on even ground. Whole planets, see `history_against_earth`, come closer.
        assert!((0.7..1.3).contains(&bends), "rivers wind {bends:.2} times as much as real ones");
    }
    /// `PLANET` names a saved planet, `PICTURES` a folder. Draws it as it looks from orbit, without a window.
    #[test]
    #[ignore]
    fn draws_a_saved_planet_from_orbit() {
        use crate::render::{offscreen, Overlays, Pictures, Projection::*, View};
        let dir = std::env::var("PICTURES").unwrap_or("out/orbit".into());
        std::fs::create_dir_all(&dir).unwrap();
        let planet = crate::saved::read(std::env::var("PLANET").expect("PLANET names no file").as_ref(), |_| ()).unwrap();
        let (f, begun) = (Frame::of(&planet.now), std::time::Instant::now());
        let a = Atlas::new(&f, 1024, planet.info.p.seed);
        eprintln!("worked out in {:.1} s", begun.elapsed().as_secs_f32());
        let mut lakes: Vec<_> = (0..f.grid.n).filter(|&i| f.land(i) && f.get(F::Lake, i) > 0.004).map(|i| (f.grid.pos[i].lat_lon(), f.get(F::Lake, i) * 1000.0, f.marks[i] >> 4, f.get(F::Precip, i))).collect();
        lakes.sort_by(|a, b| a.1.total_cmp(&b.1));
        if std::env::var("LAKES").is_ok() { lakes.iter().for_each(|l| eprintln!("lake {:.0?} {:.0} m, shut {} rain {:.2}", l.0, l.1, l.2, l.3)); }
        let p = std::sync::Arc::new(Pictures::new(&a));
        for (name, kind, lat, lon, zoom, w, h) in [
            ("map", Equirect, 0.0, 30.0, 1.0, 2048, 1024), ("globe", Globe, -10.0, 110.0, 1.0, 1152, 1152), ("north", Globe, 45.0, 60.0, 1.0, 1152, 1152),
            ("desert", Region, -28.0, 112.0, 2.2, 1408, 896), ("range", Region, 28.0, 118.0, 2.2, 1408, 896), ("forest", Region, 55.0, 20.0, 2.2, 1408, 896),
            ("sand", Region, -22.0, 105.0, 12.0, 1408, 896), ("edge", Region, -36.0, 112.0, 12.0, 1408, 896), ("woods", Region, 52.0, 25.0, 12.0, 1408, 896),
            ("clay", Region, -27.0, 150.0, 2.2, 1408, 896),
        ] {
            if std::env::var("ONLY").is_ok_and(|v| !v.split(',').any(|v| v == name)) {
                continue;
            }
            let show = Overlays { boundaries: false, rivers: false, graticule: false, coast: false, detail: true, relief: 1.0, floor: std::env::var("FLOOR").map_or(0.5, |v| v.parse().unwrap()), clouds: 0.0 };
            // Closer up the app works out the part in view again.
            let close = (zoom > 3.0).then(|| {
                let mid = V3::from_lat_lon(lat, lon);
                let (east, north) = mid.east_north();
                let w = Window { mid, east, north, half: 1.6 / zoom };
                let begun = std::time::Instant::now();
                let c = Atlas::closer(&f, &a, w, 1024, planet.info.p.seed, |_| true).unwrap();
                eprintln!("{name} worked out in {:.1} s, {:.1} km a pixel", begun.elapsed().as_secs_f32(), c.cube.pixel() * R_EARTH);
                std::sync::Arc::new(crate::render::Close::new(&c).unwrap())
            });
            let Some(px) = offscreen::closer(p.clone(), close, crate::layers::Kind::Satellite, View { kind, lon, lat, zoom }, show, w, h) else { return };
            let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(format!("{dir}/{name}.png")).unwrap()), w, h);
            e.set_color(png::ColorType::Rgba);
            let px: Vec<u8> = px.chunks(4).flat_map(|c| [c[0], c[1], c[2], 255]).collect();
            e.write_header().unwrap().write_image_data(&px).unwrap();
        }
    }
}
