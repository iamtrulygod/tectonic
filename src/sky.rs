//! The weather of a single day, for the clouds of the satellite view.
//!
//! The simulation knows how cloudy each place is on average, how warm and damp, and how hard storms stir the air there, but not where a storm stands
//! today. So a day is made up to fit. Storms stand where warmth changes fastest, as strong as `planet::storms` has them, and drift with
//! the wind. Then the air above every place is followed back along its way for some days. Air from warmer country has cooled, so its vapour
//! condenses and a front of clouds forms; air from colder country has warmed and clears up. That theory explains how damp the real air is between
//! the tropics and the poles (Pierrehumbert, Brogniez & Roca 2007, from memory). It also winds the clouds up around each storm.
//!
//! The day decides where clouds stand, never how many: every region keeps the cloud that its climate has. Nothing here acts on the climate.
use crate::atlas::{Cube, EIGHT};
use crate::grid::{Grid, R_EARTH};
use crate::history::{Frame, F};
use crate::math::*;
use rayon::prelude::*;
use std::f32::consts::PI;

/// Pixels along the edge of a face: some 30 km each. The shader adds what is smaller.
pub const SIZE: usize = 384;
/// While time passes.
pub const QUICK: usize = 96;
/// How long the air is followed back, hours, and in what steps.
const BACK: f32 = 108.0;
const STEP: f32 = 3.0;
const STEPS: usize = (BACK / STEP) as usize;
/// Winds at the height of the clouds, some 4 km up: between there and the ground they grow with the change of warmth from south to north.
const HIGH: f32 = 4000.0;
/// Mixing by storms at 50 degrees today, m^2/s, and the wind around a full-grown storm there, m/s (from memory).
const TODAY: f32 = 4.6e6;
const GALE: f32 = 24.0;
/// Distance between neighbouring centres of high and low pressure along a parallel, km, and the reach of their strongest winds.
const APART: f32 = 2300.0;
const REACH: f32 = 850.0;
/// Smaller whirls between the storms: their width from one to the next, km, and mean speed, m/s, which grows with width^(1/3) (Nastrom & Gage 1985,
/// Lindborg 1999, from memory). What more there is in wide ones belongs to the storms.
const WHIRLS: [(f32, f32); 4] = [(1600.0, 3.4), (800.0, 2.7), (400.0, 2.1), (200.0, 1.7)];
/// How long they last, hours: after that, others have taken their place.
const LAST: f32 = 36.0;
/// Clouds last for most of a day, and drift that far from where they formed, hours.
const DRIFT: f32 = 18.0;
/// Large shapes are combed and wound up by the wind of all that time. Small eddies do not live as long, so smaller ones are by that of these last hours.
const COMB: f32 = 12.0;

/// Clouds are made of four kinds. Each has a margin: how much more than needed for a cloud there is, in units of how much the day varies.
pub struct Sky {
    pub cube: Cube,
    /// Margins of fronts and layers, of towers, of low sheets, and of the cells in cold air over warmer sea, see `pack`.
    pub kinds: Vec<[u8; 4]>,
    /// How far the margins must sink on a day with half the clouds, compared with what `sinks` says.
    pub ease: f32,
    /// Where the air came from.
    #[cfg(test)]
    from: Vec<V3>,
}
/// Margins run from -3 to 3.
fn pack(x: f32) -> u8 {
    (sat(0.5 + x / 6.0) * 255.0 + 0.5) as u8
}
/// How far from the mean the edge of a cloud lies if clouds cover the share `c`, in units of the spread.
fn edge(c: f32) -> f32 {
    let c = c.clamp(0.004, 0.996);
    (c / (1.0 - c)).ln() / 1.702
}
/// Spread of all noise in each kind. The day makes up the rest of a spread of 1.
const NOISE: [f32; 4] = [0.40, 0.80, 0.75, 0.90];
/// What part of that the shader adds, in shapes too small to be held here. It must add as much, see `clouds` in views.wgsl.
const SMALL: [f32; 4] = [0.48, 0.43, 0.66, 0.79];
/// Noise as rough as real clouds, with a spread of about 1. Their detail fades by only a fifth from one scale to the next one half as large, a spectrum of
/// k^-5/3 (Cahalan & Snider 1989, from memory). It starts from shapes `wide` radians across and leaves out what is finer than `px`. From layer `puffy` on
/// it swells into round heads with creases between.
fn fluff(q: V3, wide: f32, px: f32, most: u32, puffy: u32) -> f32 {
    const TURN: M3 = M3([v3(0.0, -0.8, -0.6), v3(0.8, 0.36, -0.48), v3(0.6, -0.48, 0.64)]);
    let (mut q, mut amp, mut fine) = (TURN.mul(q) * (1.0 / wide), 1.0f32, 1.0 / wide);
    let (mut sum, mut all) = (0.0, 0.0);
    for o in 0..most {
        all += amp * amp;
        let seen = smooth(1.0, 0.35, fine * px);
        if seen > 0.0 {
            let v = 2.0 * fbm(q, 500 + o, 1);
            sum += amp * seen * if o < puffy { v } else { ((v * v + 0.012).sqrt() - 0.31) * 1.75 };
        }
        q = TURN.mul(q) * 2.03;
        fine *= 2.03;
        amp *= 0.79;
    }
    sum / (0.35 * all.sqrt())
}
/// The share of the sky that clouds with these margins cover, given how much noise the shader adds to each kind, and how fast it grows with the margins.
fn covers(margin: [f32; 4]) -> (f32, f32) {
    let (mut clear, mut grows) = (1.0, 0.0);
    for k in 0..4 {
        let sharp = 1.702 / (NOISE[k] * SMALL[k]);
        let share = 1.0 / (1.0 + (-sharp * margin[k]).exp());
        clear *= 1.0 - share;
        grows += sharp * share;
    }
    (1.0 - clear, clear * grows)
}
/// How far margins must sink so that clouds cover only this share of the sky that they usually cover, if they are spread like a bell curve with a spread of
/// 1. Kinds of clouds overlap; two of them, equally common, stand for all four. The same as in `fewer` in views.wgsl.
fn sinks(usual: f32, share: f32) -> f32 {
    let usual = usual.clamp(0.02, 0.98);
    // Where the edges of clouds lie on the curve (Tukey's lambda).
    let at = |c: f32| { let clear = (1.0 - c).sqrt(); (clear.powf(0.135) - (1.0 - clear).powf(0.135)) / 0.1975 };
    at(usual * share) - at(usual)
}
/// Vapour that air can hold, relative to 0 C.
fn holds(temp: f32) -> f32 {
    (17.27 * temp / (temp.max(-90.0) + 237.3)).exp()
}

/// A centre of low or high pressure.
struct Storm {
    at: V3,
    /// Drift to the east, radians an hour.
    turn: f32,
    /// Reach of its strongest wind, radians, and that wind, m/s, counterclockwise seen from above.
    reach: f32,
    wind: f32,
    /// Days since it began.
    age: f32,
}
/// Move a place along its parallel.
fn turned(q: V3, by: f32) -> V3 {
    let (s, c) = by.sin_cos();
    v3(q.x * c + q.z * s, q.y, q.z * c - q.x * s)
}
/// Where the storms stood `back` hours ago, with 1/reach^2 and their strength then.
fn stood(storms: &[Storm], back: f32) -> Vec<(V3, f32, f32)> {
    let all = storms.iter().map(|s| {
        let age = s.age - back / 24.0;
        (turned(s.at, -s.turn * back), s.reach.powi(-2), s.wind / s.reach * smooth(0.0, 2.5, age) * smooth(9.0, 6.0, age))
    });
    all.filter(|s| s.2 != 0.0).collect()
}
/// Wind around them: counterclockwise around the centre, fastest at its reach.
fn swirl(q: V3, stood: &[(V3, f32, f32)]) -> V3 {
    stood.iter().fold(V3::ZERO, |sum, &(c, reach, wind)| {
        let x = 2.0 * (1.0 - q.dot(c)) * reach;
        if x > 12.0 { sum } else { sum + c.cross(q) * (wind * (0.5 * (1.0 - x)).exp()) }
    })
}

/// What the air above a place has been through.
struct Way {
    /// Where it was at first, and `COMB` hours ago.
    from: V3,
    lately: V3,
    /// By how much its warmth has grown within a day, as the share of the vapour that it can hold now.
    chill: f32,
    /// 1 for saturated, and more for what has condensed on the way.
    damp: f32,
    /// The climate that it has crossed of late, see `Air::climate`.
    climate: [f32; 4],
}

/// Tells tests how long each part takes.
struct Clock(std::time::Instant);
impl Clock {
    fn new() -> Clock {
        Clock(std::time::Instant::now())
    }
    fn tick(&mut self, _what: &str) {
        #[cfg(test)]
        eprintln!("{:6.2} s for {_what}", self.0.elapsed().as_secs_f32());
        self.0 = std::time::Instant::now();
    }
}

/// The averages that the day is made from, and the wind at the height of the clouds.
struct Air {
    cube: Cube,
    /// Vapour that the air can hold, what it does hold on average, how fast the ground makes up for missing vapour, 1/h, and the climate: shares of the sky
    /// under any clouds, under towers and under low sheets, and whether this is sea.
    ground: Vec<[f32; 7]>,
    /// Wind now, `STEP` hours ago, and so on, m/s.
    wind: Vec<Vec<V3>>,
}
const ROWS: usize = 36;
/// Wind to the east aloft at a height `y` above the plane of the equator.
fn along(aloft: &[f32; ROWS], y: f32) -> f32 {
    let x = (y.clamp(-1.0, 1.0).asin() / PI + 0.5) * ROWS as f32 - 0.5;
    let k = (x.max(0.0) as usize).min(ROWS - 2);
    lerp(aloft[k], aloft[k + 1], sat(x - k as f32))
}
/// How fast weather there drifts to the east, radians an hour. It goes with the wind some way below.
fn drift(aloft: &[f32; ROWS], y: f32) -> f32 {
    along(aloft, y) * 0.75 * 3.6 / (R_EARTH * (1.0 - y * y).max(0.04).sqrt())
}
/// A set of whirls: wind that turns around the hills and dales of noise, and so piles up nowhere.
fn whirls(cube: &Cube, seed: u32) -> Vec<V3> {
    let mut sum = vec![V3::ZERO; cube.len()];
    let mut r = Rng::new(seed as u64);
    for (k, &(wide, speed)) in WHIRLS.iter().enumerate() {
        if wide < 3.5 * cube.pixel() * R_EARTH {
            continue;
        }
        let fine = 2.5 * R_EARTH / wide;
        // Two lattices at odd angles. A single one would line the whirls up, and notch a front like a saw.
        let [a, b] = [0, 1].map(|_| Quat::from_rotvec(std::array::from_fn(|_| r.range(-3.0, 3.0) as f64)).mat());
        let s = seed + 977 * k as u32;
        let noise = |q: V3| fbm(a.mul(q) * (fine * 0.9), s, 1) + fbm(b.mul(q) * (fine * 1.15), s + 1, 1);
        let turning: Vec<V3> = (0..cube.len())
            .into_par_iter()
            .map(|i| {
                let q = cube.dir(i);
                let ((e, n), h) = (q.east_north(), 0.1 / fine);
                n * (noise(q + e * h) - noise(q - e * h)) - e * (noise(q + n * h) - noise(q - n * h))
            })
            .collect();
        let mean = (turning.iter().map(|v| v.dot(*v)).sum::<f32>() / cube.len() as f32).sqrt();
        sum.iter_mut().zip(&turning).for_each(|(s, v)| *s += *v * (speed / mean));
    }
    sum
}
/// The pixels around a place, and the wind there.
type Spot = ([usize; 4], f32, f32);
fn blow(v: &[V3], &([a, b, c, d], s, t): &Spot) -> V3 {
    (v[a] * (1.0 - s) + v[b] * s) * (1.0 - t) + (v[c] * (1.0 - s) + v[d] * s) * t
}
/// Values blended with those around them, some `far` km wide.
fn spread<const N: usize>(g: &Grid, mut v: Vec<[f32; N]>, far: f32) -> Vec<[f32; N]> {
    for _ in 0..((far / g.dx).powi(2) * 2.0).ceil() as usize {
        v = (0..g.n)
            .into_par_iter()
            .map(|i| {
                let nb = g.nb(i);
                std::array::from_fn(|k| 0.5 * v[i][k] + 0.5 * nb.iter().map(|&j| v[j as usize][k]).sum::<f32>() / nb.len() as f32)
            })
            .collect();
    }
    v
}
/// Centres of low and high pressure, for warmth at sea level `at` each place and winds `aloft`.
fn storms(at: impl Fn(V3) -> f32, aloft: &[f32; ROWS], spin: f32, seed: u64) -> Vec<Storm> {
    // Rows of storms and of the calm highs between them, in turn. Whether one grows depends on the contrast of warmth across it.
    let mut r = Rng::new(seed ^ 0x5b7);
    let mut storms = vec![];
    for (row, lat) in [-74.0f32, -60.0, -46.0, -32.0, 32.0, 46.0, 60.0, 74.0].into_iter().enumerate() {
        let around = 2.0 * PI * lat.to_radians().cos() * R_EARTH;
        let n = ((around / APART / 2.0).round() as usize * 2).max(4);
        let start = r.f() * 360.0;
        for k in 0..n {
            let low = (k + row) % 2 == 0;
            let lat = lat + r.range(-5.0, 5.0) + if low { 2.0 } else { -2.0 } * lat.signum();
            let q = V3::from_lat_lon(lat, start + (k as f32 + r.range(-0.3, 0.3)) * 360.0 / n as f32);
            let (luck, wide, age) = (r.range(0.45, 1.15), r.range(0.75, 1.25), r.range(1.5, 7.0));
            let (e, up) = q.east_north();
            const FAR: f32 = 0.11;
            let across = |d: V3| (at((q + d * FAR).norm()) - at((q - d * FAR).norm())) / (2.0 * FAR * R_EARTH);
            let stir = crate::planet::storms(across(e).hypot(across(up)), q.y, spin);
            let grown = (stir / TODAY).min(1.6) * luck;
            if grown < 0.12 {
                continue;
            }
            // Lows are smaller and fiercer than highs.
            let (size, wind) = if low { (1.0, 1.0) } else { (1.35, -0.55) };
            storms.push(Storm {
                at: q, turn: drift(aloft, q.y), reach: REACH * wide * size / spin.powf(0.7) / R_EARTH,
                wind: GALE * grown * wind * lat.signum(), age: if low { age } else { 5.0 },
            });
        }
    }
    storms
}
impl Air {
    fn new(f: &Frame, n: usize, seed: u64) -> Air {
        let g = &*f.grid;
        let spin = 24.0 / crate::planet::day_length(f.t);
        // Warmth at sea level by latitude, and from it the winds aloft.
        const N: usize = ROWS;
        let level = |i: usize| f.get(F::Temp, i) + 6.5 * f.get(F::Z, i).max(0.0);
        let mut bands = [(0.0f32, 0.0f32); N];
        for i in 0..g.n {
            let b = &mut bands[(((g.pos[i].y.clamp(-1.0, 1.0).asin() / PI + 0.5) * N as f32) as usize).min(N - 1)];
            *b = (b.0 + level(i) * g.area[i], b.1 + g.area[i]);
        }
        let warm = bands.map(|b| b.0 / b.1.max(1e-9));
        let aloft: [f32; N] = std::array::from_fn(|k| {
            let (a, b) = (k.max(1) - 1, (k + 1).min(N - 1));
            let slope = (warm[b] - warm[a]) / ((b - a) as f32 * PI / N as f32 * R_EARTH * 1e3);
            let y = ((k as f32 + 0.5) / N as f32 - 0.5) * PI;
            let turning = 1.458e-4 * spin * y.sin().abs().max(0.35) * y.signum();
            (-9.8 / (turning * (warm[k] + 273.15)) * slope * HIGH).clamp(-5.0, 35.0)
        });
        let mean = (0..g.n)
            .map(|i| {
                let (e, n) = g.pos[i].east_north();
                let v = e * (f.get(F::WindE, i) + along(&aloft, g.pos[i].y)) + n * f.get(F::WindN, i);
                [v.x, v.y, v.z]
            })
            .collect();
        // Air this high up feels only the broad shape of land and mountains, some 500 km wide, and much of it flows around them, so they lift and cool it by
        // half their height (assumed).
        let mean = spread(g, mean, 500.0);
        let felt = spread(g, (0..g.n).map(|i| [0.5 * (f.get(F::Temp, i) + level(i))]).collect(), 500.0);
        let ground: Vec<[f32; 7]> = (0..g.n)
            .map(|i| {
                let sea = !f.land(i) as u8 as f32;
                let all = crate::planet::cloud(f.get(F::Damp, i));
                let lat = g.pos[i].y.clamp(-1.0, 1.0).asin().abs().to_degrees();
                let towers = all * 0.75 * smooth(17.0, 25.0, f.get(F::Temp, i)) * sat(f.get(F::Precip, i) / 2.2).sqrt();
                // Low sheets lie where the sea is cooler than the air above it, which is about as warm as usual for its latitude.
                let sheets = (all * 0.9 * sea * sat(0.22 - 0.14 * f.get(F::Warmth, i)) * smooth(4.0, 12.0, lat) * smooth(75.0, 50.0, lat)).min(1.0 - (1.0 - all) / (1.0 - towers));
                let full = holds(felt[i][0]);
                [full, full * f.get(F::Damp, i), 1.0 / if f.land(i) { 100.0 } else { 40.0 }, all, towers, sheets, sea]
            })
            .collect();
        // Air also mixes sideways. Else the outline of single cells would show in the clouds that drift off a coast.
        let ground = spread(g, ground, 200.0);
        let at = |q: V3| { let (id, w) = g.bary(q); (0..3).map(|k| level(id[k] as usize) * w[k]).sum::<f32>() };
        let storms = storms(at, &aloft, spin, seed);
        let cube = Cube::new(n);
        let sets: Vec<Vec<V3>> = (0..(BACK / LAST) as u32 + 2).map(|k| whirls(&cube, seed as u32 ^ (0x51ab + 31 * k))).collect();
        // From the cells of the grid to pixels.
        let (ground, still): (Vec<[f32; 7]>, Vec<(V3, f32)>) = (0..cube.len())
            .into_par_iter()
            .map(|i| {
                let q = cube.dir(i);
                let (id, w) = g.bary(q);
                let mean = (0..3).fold(V3::ZERO, |v, k| { let m = mean[id[k] as usize]; v + v3(m[0], m[1], m[2]) * w[k] });
                (std::array::from_fn(|j| (0..3).map(|k| ground[id[k] as usize][j] * w[k]).sum()), (mean, drift(&aloft, q.y)))
            })
            .unzip();
        let wind = (0..=STEPS).map(|k| {
            let back = k as f32 * STEP;
            let stood = stood(&storms, back);
            // The smaller whirls drift with the weather too, and each set fades into the next.
            let set = (back / LAST) as usize;
            let part = back / LAST - set as f32;
            let whirl = |k: usize, q: V3, drift: f32| blow(&sets[k], &cube.around(turned(q, drift * (back - k as f32 * LAST))));
            let all = still.par_iter().enumerate().map(|(i, &(mean, drift))| {
                let q = cube.dir(i);
                let v = whirl(set, q, drift) * (1.0 - part).sqrt() + whirl(set + 1, q, drift) * part.sqrt();
                mean + swirl(q, &stood) + v - q * v.dot(q)
            });
            all.collect()
        });
        let wind = wind.collect();
        Air { cube, ground, wind }
    }
    /// Follow the air above a place back, then carry its vapour here again.
    fn follow(&self, q: V3) -> Way {
        // m/s for a step on the unit sphere.
        const FAR: f32 = 3.6 / R_EARTH * STEP;
        let mut way = [[0.0f32; 7]; STEPS + 1];
        let below = |&([a, b, c, d], s, t): &Spot| -> [f32; 7] {
            let g = &self.ground;
            std::array::from_fn(|j| lerp(lerp(g[a][j], g[b][j], s), lerp(g[c][j], g[d][j], s), t))
        };
        let (mut p, mut lately) = (q, q);
        for k in 0..STEPS {
            if k == (COMB / STEP) as usize {
                lately = p;
            }
            let here = self.cube.around(p);
            way[k] = below(&here);
            let v = blow(&self.wind[k], &here);
            let v = v + blow(&self.wind[k + 1], &self.cube.around((p - v * FAR).norm()));
            p = (p - v * (0.5 * FAR)).norm();
        }
        way[STEPS] = below(&self.cube.around(p));
        let mut wet = way[STEPS][1];
        let mut drops = 0.0;
        for &[full, usual, gives, ..] in way[..STEPS].iter().rev() {
            wet += (usual - wet) * (STEP * gives);
            let more = (wet - full).max(0.0);
            wet -= more;
            // Drops fall as rain within half a day, sooner where the air is dry again.
            drops = (drops + more / full) * (-STEP / 12.0 * (1.0 + 4.0 * (1.0 - wet / full).max(0.0))).exp();
        }
        let of_late = &way[..=(DRIFT / STEP) as usize];
        let climate = std::array::from_fn(|j| of_late.iter().map(|g| g[3 + j]).sum::<f32>() / of_late.len() as f32);
        let full = way[0][0];
        Way { from: p, lately, chill: 1.0 - way[(24.0 / STEP) as usize][0] / full, damp: (wet / full).min(1.0) + drops.min(1.0), climate }
    }
}

impl Sky {
    /// An empty sky.
    pub fn clear() -> Sky {
        let cube = Cube::new(1);
        Sky { cube, kinds: vec![[0; 4]; 6], ease: 1.0, #[cfg(test)] from: vec![V3::ZERO; 6] }
    }
    pub fn new(f: &Frame, n: usize, seed: u64) -> Sky {
        let mut clock = Clock::new();
        let (cube, air) = (Cube::new(n), Air::new(f, n / 2, seed));
        clock.tick("winds");
        let ways: Vec<Way> = (0..cube.len()).into_par_iter().map(|i| air.follow(cube.dir(i))).collect();
        clock.tick("ways of the air");
        // Noise is drawn where the air came from, and so comes out combed and wound up. What the way here has drawn out too thin for the pixels is left out.
        let pull = |i: usize, from: &dyn Fn(usize) -> V3| {
            let q = cube.dir(i);
            let far = |&(x, y): &(i32, i32)| { let j = cube.step(i, x, y); (from(j) - from(i)).len() / (cube.dir(j) - q).len() };
            [(1, 0), (0, 1), (-1, 0), (0, -1)].iter().map(far).fold(1.0, f32::max) * 3.0 / n as f32
        };
        let print: Vec<[f32; 4]> = (0..cube.len())
            .into_par_iter()
            .map(|i| {
                let (past, late) = (pull(i, &|i| ways[i].from), pull(i, &|i| ways[i].lately));
                let broad = fluff(ways[i].from + v3(3.0, 3.0, 3.0), 0.30, past, 5, 9);
                let fibres = fluff(ways[i].lately + v3(7.0, 7.0, 7.0), 0.09, late, 6, 9);
                let swarm = fluff(ways[i].lately + v3(23.0, 23.0, 23.0), 0.22, late, 6, 2);
                [0.50 * broad + 0.72 * fibres, 0.90 * swarm, 0.60 * broad + 0.45 * fibres, 0.62 * fibres]
            })
            .collect();
        clock.tick("large print");
        let small = Cube::new(16);
        let k = n / 16;
        // Means around each place, `wide` times spread out by some 450 km more.
        let around = |wide: usize, v: &(dyn Fn(usize) -> f32 + Sync)| {
            let block = |i: usize| (0..k * k).map(move |j| (i / 256 * n + i / 16 % 16 * k + j / k) * n + i % 16 * k + j % k);
            let mut on: Vec<f32> = (0..small.len()).into_par_iter().map(|i| block(i).map(v).sum::<f32>() / (k * k) as f32).collect();
            for _ in 0..wide * wide {
                on = (0..small.len()).map(|i| 0.2 * on[i] + 0.1 * EIGHT.iter().map(|&(x, y)| on[small.step(i, x, y)]).sum::<f32>()).collect();
            }
            on
        };
        // The day is compared with what is usual nearby.
        let (mean, square) = (around(2, &|i| ways[i].damp), around(2, &|i| ways[i].damp.powi(2)));
        let (margins, all): (Vec<[f32; 4]>, Vec<f32>) = (0..cube.len())
            .into_par_iter()
            .map(|i| {
                let q = cube.dir(i);
                let m = small.read(&mean, q);
                let day = ((ways[i].damp - m) / (small.read(&square, q) - m * m).max(0.0).sqrt().max(0.05)).clamp(-2.5, 2.5);
                // How much of the sky each kind covers. Together they make what the climate has.
                let [all, towers, sheets, sea] = ways[i].climate;
                // Cold air over a warmer sea boils up in small cells.
                let rest = 1.0 - (1.0 - all) / ((1.0 - towers) * (1.0 - sheets));
                let cells = rest * 0.8 * sea * smooth(0.02, 0.25, ways[i].chill);
                let layers = 1.0 - (1.0 - rest) / (1.0 - cells);
                let share = [layers, towers, sheets, cells];
                (std::array::from_fn(|k| (1.0 - NOISE[k] * NOISE[k]).sqrt() * if k == 3 { -0.5 * day } else { day } + NOISE[k] * print[i][k] + edge(share[k])), all)
            })
            .unzip();
        clock.tick("kinds of clouds");
        // Kinds of clouds overlap, and days are mostly dry or mostly damp in some places, so the sky is measured and set right. That goes for wide regions
        // and for each belt around the planet: within a storm, one side is overcast and the other clear.
        const BELTS: usize = 24;
        let belts = |v: &(dyn Fn(usize) -> f32 + Sync)| {
            let mut sum = [(0.0f32, 0.0f32); BELTS];
            for i in (0..cube.len()).step_by(7) {
                let (b, a) = (&mut sum[((cube.dir(i).y * 0.5 + 0.5) * BELTS as f32) as usize % BELTS], cube.area(i));
                *b = (b.0 + v(i) * a, b.1 + a);
            }
            sum.map(|b| b.0 / b.1.max(1e-9))
        };
        let (goal, level) = (around(4, &|i| all[i]), belts(&|i| all[i]));
        let (mut shift, mut lift) = (vec![0.0; small.len()], [0.0f32; BELTS]);
        let moved = |shift: &[f32], lift: &[f32; BELTS], i: usize| {
            let q = cube.dir(i);
            let y = ((q.y * 0.5 + 0.5) * BELTS as f32 - 0.5).clamp(0.0, BELTS as f32 - 1.0);
            let k = (y as usize).min(BELTS - 2);
            let d = small.read(shift, q) + lerp(lift[k], lift[k + 1], y - k as f32);
            margins[i].map(|m| m + d)
        };
        // Where clouds have sharp edges a small step changes a lot. Steps that did not allow for that swung back and forth, further each time.
        let step = |goal: f32, (cover, grows): (f32, f32)| (goal - cover) / grows.max(1.702 * goal * (1.0 - goal)).max(0.05);
        let now = |shift: &[f32], lift: &[f32; BELTS]| -> Vec<(f32, f32)> { (0..cube.len()).into_par_iter().map(|i| covers(moved(shift, lift, i))).collect() };
        for _ in 0..4 {
            let on = now(&shift, &lift);
            let (got, grows) = (around(4, &|i| on[i].0), around(4, &|i| on[i].1));
            (0..small.len()).for_each(|k| shift[k] += step(goal[k], (got[k], grows[k])));
            let on = now(&shift, &lift);
            let (got, grows) = (belts(&|i| on[i].0), belts(&|i| on[i].1));
            (0..BELTS).for_each(|k| lift[k] += step(level[k], (got[k], grows[k])));
        }
        clock.tick("setting the cover right");
        // Days are not spread by exactly 1, and less so in coarse pictures, which lack the smallest shapes. So it is measured how far margins must sink until
        // half the clouds are gone.
        let under = |ease: f32| -> f32 {
            (0..cube.len() / 7).into_par_iter().map(|i| 7 * i).map(|i| cube.area(i) * covers(moved(&shift, &lift, i).map(|m| m - ease * sinks(all[i], 0.5))).0).sum()
        };
        let half = 0.5 * under(0.0);
        let (mut a, mut b) = (0.1, 2.0);
        for _ in 0..10 {
            let mid = 0.5 * (a + b);
            if under(mid) > half { a = mid } else { b = mid }
        }
        clock.tick("half the clouds");
        let kinds = (0..cube.len()).into_par_iter().map(|i| moved(&shift, &lift, i).map(pack)).collect();
        Sky { cube, kinds, ease: 0.5 * (a + b), #[cfg(test)] from: ways.iter().map(|w| w.from).collect() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Params;
    use crate::planet::Sim;

    /// A planet of today's warmth with some weather in it.
    fn frame() -> Frame {
        let mut s = Sim::new(Params { level: 5, seed: 3, t_start: -100.0, ..Default::default() });
        (0..3).for_each(|_| s.step());
        Frame::of(&s)
    }
    fn cover(k: [u8; 4]) -> f32 {
        covers(k.map(|b| b as f32 / 255.0 * 6.0 - 3.0)).0
    }

    /// cargo test --release --lib how_long_a_sky_takes -- --ignored --nocapture
    #[test]
    #[ignore]
    fn how_long_a_sky_takes() {
        let f = frame();
        for n in [QUICK, QUICK, SIZE] {
            let start = std::time::Instant::now();
            Sky::new(&f, n, 5);
            eprintln!("a sky of {n} pixels took {:.2} s on {} threads", start.elapsed().as_secs_f32(), rayon::current_num_threads());
        }
    }
    /// The day moves clouds about, but may not make them many or few where the climate says otherwise.
    #[test]
    fn every_region_is_as_cloudy_as_its_climate() {
        let f = frame();
        // The weather of several days, since a fault in some belt may show on one and not on another.
        for day in 5..9 {
            let s = Sky::new(&f, 96, day);
            let mut bands = [[0.0f32; 3]; 12];
            for i in 0..s.cube.len() {
                let q = s.cube.dir(i);
                let b = &mut bands[((q.y * 0.5 + 0.5) * 11.999) as usize];
                let a = s.cube.area(i);
                let real = crate::planet::cloud(f.get(F::Damp, f.grid.nearest(q) as usize));
                (b[0], b[1], b[2]) = (b[0] + a * cover(s.kinds[i]), b[1] + a * real, b[2] + a);
            }
            let off = bands.map(|[drawn, real, area]| (drawn - real) / area);
            eprintln!("day {day}: clouds too many or too few by belt, % of the sky: {}", off.map(|x| format!("{:+.1}", x * 100.0)).join(" "));
            assert!(off.iter().all(|x| x.abs() < 0.04), "on day {day} some belt has the wrong share of clouds");
        }
    }
    /// Lows turn counterclockwise in the north and clockwise in the south, highs the other way.
    #[test]
    fn storms_turn_the_right_way() {
        let storms = storms(|q| 28.0 - 50.0 * q.y * q.y, &[8.0; ROWS], 1.0, 5);
        assert!(storms.len() > 12, "only {} storms", storms.len());
        for north in [true, false] {
            assert!(storms.iter().any(|s| (s.at.y > 0.0) == north && s.wind > 0.0) && storms.iter().any(|s| (s.at.y > 0.0) == north && s.wind < 0.0));
        }
        let one = |lat: f32, wind: f32| {
            let at = V3::from_lat_lon(lat, 40.0);
            let east = (at + at.east_north().0 * 0.12).norm();
            swirl(east, &stood(&[Storm { at, turn: 0.0, reach: 0.12, wind, age: 4.0 }], 0.0)).dot(east.east_north().1)
        };
        // East of a low the air comes from the equator: northward in the north, southward in the south.
        assert!((one(50.0, 20.0) - 20.0).abs() < 1.0 && (one(-50.0, -20.0) + 20.0).abs() < 1.0);
    }
    /// Between the tropics and the poles, clouds stand where the air came from warmer country.
    #[test]
    fn air_from_the_tropics_brings_the_clouds() {
        let f = frame();
        let s = Sky::new(&f, 64, 5);
        let (mut warm, mut cold) = ([0.0f32; 2], [0.0f32; 2]);
        for i in 0..s.cube.len() {
            let q = s.cube.dir(i);
            let climb = (q.y.abs() - s.from[i].y.abs()) * R_EARTH;
            if (0.6..0.85).contains(&q.y.abs()) && climb.abs() > 400.0 {
                let of = if climb > 0.0 { &mut warm } else { &mut cold };
                *of = [of[0] + cover(s.kinds[i]), of[1] + 1.0];
            }
        }
        let (warm, cold) = (warm[0] / warm[1], cold[0] / cold[1]);
        eprintln!("clouds cover {warm:.2} where the air came from warmer country and {cold:.2} where it came from colder");
        assert!(warm > cold + 0.12);
    }
}
