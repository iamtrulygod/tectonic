//! Waves of the wind, and how deep they stir the floor of a sea.
//!
//! A sea stays open where storms stir its floor often enough to carry off the mud that rivers bring. Waves grow with the wind and with the stretch of open
//! water it blows over, so a narrow sea can silt up to shallower water than the shelf of an ocean.
use super::offshore::SHOAL;
use super::*;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

const G: f32 = 9.81;
/// How much faster the storms that shape the floor blow than the wind with its gusts that makes water evaporate. Fitted to the mean depths of nine real seas,
/// which come out within a factor of 1.33 (`real_seas_are_as_deep_as_their_storms_stir` in earth.rs). The other numbers here are measured.
const STORM: f32 = 1.3;
/// Water that moves this fast at the floor stirs up mud, m/s: 0.10 to 0.14 off northern California (Wiberg 2000).
const STIRS: f32 = 0.14;
/// Distance over which waves lose two thirds of their force on a shelf, km. Tuned so that about a quarter of the
/// continents lies under the sea; at 300 km shelves silted up and less than a sixth did.
pub(super) const SHELF_LOSS: f32 = 500.0;
/// Mud that waves carry off from a cell 240 km across on an open shelf, Gt/yr (assumed). Waves are one of the four things
/// that decide whether a river has a delta (Caldwell et al. 2019).
pub(super) const WASHED: f32 = 0.05;
/// Rivers build land up to this height above the water, km.
const BUILT: f32 = 0.01;
/// Time in which storms take two thirds of the loose ground that lies too shallow for them, such as land that the sea has flooded, Myr (assumed). Nothing
/// depends on it as long as it is short next to the many Myr in which land rises and sinks.
const STIRRED: f32 = 1.0;

/// Share of the force of waves that a shelf leaves them over `way` km of water `depth` km deep.
pub(super) fn kept(depth: f32, way: f32) -> f32 {
    (-(1.0 - smooth(0.1, 0.4, depth)) * way / SHELF_LOSS).exp()
}

/// Waves of a storm: height in m and period in s.
#[derive(Clone, Copy)]
pub(super) struct Waves {
    high: f32,
    long: f32,
}
impl Waves {
    /// Raised by a wind of so many m/s over `fetch` km of open water (Coastal Engineering Manual, eq. II-2-36 and 37).
    fn raised(wind: f32, fetch: f32) -> Waves {
        let pull = wind * (1e-3 * (1.1 + 0.035 * wind)).sqrt();
        let x = G * fetch * 1e3 / (pull * pull);
        Waves { high: (0.0413 * x.sqrt()).min(211.5) * pull * pull / G, long: (0.651 * x.cbrt()).min(239.8) * pull / G }
    }
    /// Those of storms of 15 m/s over an ocean.
    pub(super) fn ocean() -> Waves {
        Waves::raised(15.0, water::STIR)
    }
    /// How deep they stir mud, km. The water under a wave moves in circles that shrink with depth.
    pub(super) fn reach(self) -> f32 {
        let kd = (PI * self.high / (self.long * STIRS)).asinh();
        let w = TAU / self.long;
        kd * kd.tanh() * G / (w * w) * 1e-3
    }
    /// Power they bring to a shore. It is 1 for storms of 15 m/s over an ocean.
    pub(super) fn power(self) -> f32 {
        let sea = Waves::ocean();
        self.high * self.high * self.long / (sea.high * sea.high * sea.long)
    }
    /// Depth of water, km, that they keep open where `mud` Gt/yr arrive in a cell `wide` km across. The more of their power goes into carrying it off, the
    /// shallower they leave the sea, and what is more than they can carry builds land.
    ///
    /// Mud has spread over the shelf before, so a cell gets some in proportion to its area, and so must the waves carry it off. They once did in proportion to
    /// its width. On cells half as wide it then took twice as much mud to build land.
    pub(super) fn open(self, mud: f32, wide: f32) -> f32 {
        let washed = WASHED * self.power() * (wide / 240.0).powi(2);
        lerp(self.reach(), -BUILT, (mud / washed.max(1e-9)).min(1.0))
    }
}

/// Loose ground, km, that storms take in `dt` Myr from a floor `depth` km deep, if they keep `open` km clear.
pub(super) fn stirred(depth: f32, open: f32, dt: f32) -> f32 {
    (open - depth).max(0.0) / SHOAL * (1.0 - (-dt / STIRRED).exp())
}

/// Directions that storms come from.
const FROM: usize = 12;
/// Move of a way that stays in its cell. Smaller ones lead to a neighbour, greater ones to the cell beyond the edge between two of them.
const STAY: u8 = 6;

/// Straight ways out of each cell, as moves from neighbour to neighbour. They only depend on the grid, so those of a cell are worked out when they are first
/// needed and then kept: finding them anew took a fifth of every step on cells 120 km wide, and half as wide cells need eight times as long.
pub(crate) struct Ways {
    /// Sine and cosine of the angle after each step of half a cell.
    turn: Vec<(f32, f32)>,
    /// Two moves to a byte, one direction after the other.
    moves: Vec<OnceLock<Box<[u8]>>>,
}
impl Ways {
    pub(crate) fn new(g: &Grid) -> Ways {
        let step = 0.5 * g.dx;
        let most = ((water::STIR + 2.0 * SHELF_LOSS) / step).ceil() as usize;
        Ways { turn: (1..=most).map(|d| (d as f32 * step / R_EARTH).sin_cos()).collect(), moves: vec![OnceLock::new(); g.n] }
    }
    /// Where a move from `at` leads.
    #[inline(always)]
    fn go(g: &Grid, at: usize, m: u8) -> usize {
        if m > STAY {
            return Ways::beyond(g, at, (m - STAY - 1) as usize);
        }
        // Whether a way stays is as good as chance to the processor, so it had better not have to guess.
        let next = g.ring[at][m.min(STAY - 1) as usize] as usize;
        if m == STAY { at } else { next }
    }
    #[cold]
    fn beyond(g: &Grid, at: usize, k: usize) -> usize {
        let nb = g.nb(at);
        let (a, b) = (nb[k % nb.len()] as usize, nb[(k + 1) % nb.len()] as usize);
        g.nb(a).iter().map(|&j| j as usize).find(|&j| j != at && g.nb(b).contains(&(j as u32))).unwrap()
    }
    /// The moves from `i` in one of the directions. Where the cells are small, a step can cut a corner.
    fn out<'a>(&'a self, g: &'a Grid, i: usize, k: usize) -> impl Iterator<Item = u8> + 'a {
        let (east, north) = g.pos[i].east_north();
        let (s, c) = (TAU * (k as f32 + 0.5) / FROM as f32).sin_cos();
        let along = east * s + north * c;
        let mut at = i as u32;
        self.turn.iter().map(move |&(s, c)| {
            let from = at;
            at = g.walk(g.pos[i] * c + along * s, from);
            if at == from { STAY } else { (0..2 * STAY + 1).find(|&m| Ways::go(g, from as usize, m) == at as usize).unwrap() }
        })
    }
    /// Open water that the waves at `i` have crossed, km, less what shelves took from them: `kept` is the share that a cell leaves them on half its width, and
    /// negative on land. Storms come from everywhere, and the half of all directions with the longest way counts. No storm raises waves over a longer stretch than
    /// its own size.
    fn fetch(&self, g: &Grid, kept: &[f32], i: usize) -> f32 {
        let (step, row) = (0.5 * g.dx, self.turn.len().div_ceil(2));
        let moves = self.moves[i].get_or_init(|| {
            let mut all = vec![0; FROM * row];
            all.chunks_mut(row).enumerate().for_each(|(k, to)| self.out(g, i, k).enumerate().for_each(|(d, m)| to[d / 2] |= m << (4 * (d % 2))));
            all.into()
        });
        // What each step leaves of the waves, and nothing beyond the end of a way.
        let mut left = vec![[0.0; FROM]; self.turn.len()];
        for from in 0..FROM {
            let (mut at, mut deep) = (i, 0.0);
            for (d, left) in left.iter_mut().enumerate() {
                let k = kept[at];
                if k < 0.0 {
                    break;
                }
                left[from] = k;
                // Waves that have come this far over the open ocean do not grow any more.
                deep = if k == 1.0 { deep + step } else { 0.0 };
                if deep >= water::STIR {
                    break;
                }
                at = Ways::go(g, at, moves[from * row + d / 2] >> (4 * (d % 2)) & 15);
            }
        }
        let mut all = [0f32; FROM];
        left.iter().rev().for_each(|left| all.iter_mut().zip(left).for_each(|(f, k)| *f = (*f + step).min(water::STIR) * k));
        all.sort_unstable_by(f32::total_cmp);
        all[FROM / 2..].iter().sum::<f32>() / (FROM / 2) as f32
    }
    /// Waves of storms on every sea cell where `near` holds. Elsewhere they are those of an ocean. `wind` is the root mean square of its speed, m/s.
    pub(super) fn storms(&self, g: &Grid, sea: &[bool], depth: impl Fn(usize) -> f32 + Sync, wind: impl Fn(usize) -> f32 + Sync, near: impl Fn(usize) -> bool + Sync) -> Vec<Option<Waves>> {
        let kept: Vec<f32> = (0..g.n).into_par_iter().with_min_len(1024).map(|i| if sea[i] { kept(depth(i), 0.5 * g.dx) } else { -1.0 }).collect();
        (0..g.n).into_par_iter().with_min_len(256).map(|i| (sea[i] && near(i)).then(|| Waves::raised(STORM * wind(i), self.fetch(g, &kept, i)))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The depth is worked out in one step. Here the length of the waves is found by trial, and with it how fast the water moves on that floor.
    #[test]
    fn waves_stir_mud_as_deep_as_they_reach() {
        for wind in [8.0, 15.0, 20.0] {
            let all: Vec<Waves> = [30.0, 100.0, 300.0, 1000.0].iter().map(|&f| Waves::raised(wind, f)).collect();
            for w in &all {
                let (mut lo, mut hi) = (0.0f32, 1.0f32);
                for _ in 0..40 {
                    let k = 0.5 * (lo + hi);
                    if k * (k * w.reach() * 1e3).tanh() * G < (TAU / w.long).powi(2) { lo = k } else { hi = k }
                }
                let speed = PI * w.high / (w.long * (lo * w.reach() * 1e3).sinh());
                assert!((speed - STIRS).abs() < 0.01, "waves of {:.1} m and {:.1} s move at {speed} on a floor {} km deep", w.high, w.long, w.reach());
            }
            eprintln!("{wind} m/s over 30, 100, 300 and 1000 km stirs {:.0?} m deep", all.iter().map(|w| w.reach() * 1000.0).collect::<Vec<_>>());
            assert!(all.windows(2).all(|w| w[0].reach() < w[1].reach() && w[0].power() <= w[1].power()));
        }
        // An ocean's storm waves are 8 m high and come every 12 seconds or so.
        let w = Waves::raised(15.0, 1000.0);
        assert!((6.0..10.0).contains(&w.high) && (10.0..14.0).contains(&w.long), "{} m, {} s", w.high, w.long);
    }

    /// The remembered ways pass the cells that are really nearest.
    #[test]
    fn remembered_ways_are_straight() {
        for level in 3..=8 {
            let g = Grid::new(level);
            let ways = Ways::new(&g);
            // Every cell of the finest grids takes more than a minute, and all of them are fine.
            let skip = match level { 7 => 7, 8 => 101, _ => 1 };
            let cut: usize = (0..g.n / skip).into_par_iter().map(|i| {
                let i = i * skip;
                let (east, north) = g.pos[i].east_north();
                (0..FROM).map(|k| {
                    let (s, c) = (TAU * (k as f32 + 0.5) / FROM as f32).sin_cos();
                    let mut at = i;
                    ways.out(&g, i, k).zip(&ways.turn).filter(|&(m, &(sin, cos))| {
                        at = Ways::go(&g, at, m);
                        let q = g.pos[i] * cos + (east * s + north * c) * sin;
                        // Halfway between two cells either will do.
                        assert!(g.pos[at].dot(q) > g.pos[g.nearest(q) as usize].dot(q) - 3e-7);
                        m > STAY
                    }).count()
                }).sum::<usize>()
            }).sum();
            eprintln!("level {level}: {:.4}% of all steps cut a corner", 100.0 * cut as f32 / (g.n / skip * FROM * ways.turn.len()) as f32);
        }
    }

    /// The same river once built land on cells of 240 km and none on finer ones.
    #[test]
    fn a_river_silts_up_as_much_sea_on_any_grid() {
        let at = V3::from_lat_lon(0.0, 0.0);
        // Depth that waves keep open at some distances from the mouth, m.
        let open = |level: u32, mud: f64| -> Vec<f32> {
            let g = Grid::new(level);
            let shelf: Vec<bool> = g.pos.iter().map(|p| p.y.asin().abs() * R_EARTH < 1500.0).collect();
            // The river has several mouths, as far apart on any grid.
            let mut load = vec![0f64; g.n];
            let near: Vec<usize> = (0..g.n).filter(|&i| shelf[i] && (g.pos[i] - at).len() * R_EARTH < 500.0).collect();
            let all: f64 = near.iter().map(|&i| g.area[i] as f64).sum();
            near.iter().for_each(|&i| load[i] = mud * g.area[i] as f64 / all);
            super::super::offshore::along_shelf(&g, &shelf, [&mut load]);
            [0.0, 400.0, 800.0].iter().map(|km| {
                let ring: Vec<usize> = (0..g.n).filter(|&i| shelf[i] && ((g.pos[i] - at).len() * R_EARTH - km).abs() < 200.0).collect();
                1e3 * ring.iter().map(|&i| Waves::ocean().open(load[i] as f32, g.dx)).sum::<f32>() / ring.len() as f32
            }).collect()
        };
        for mud in [0.1, 0.5, 1.5] {
            let coarse = open(5, mud);
            for level in [6, 7] {
                let fine = open(level, mud);
                println!("{mud} Gt a year, level {level} against 5: {fine:.0?} and {coarse:.0?} m");
                assert!(fine.iter().zip(&coarse).all(|(a, b)| (a - b).abs() < 10.0), "with {mud} Gt a year waves keep {fine:.0?} m of water open on level {level}, {coarse:.0?} on 5");
            }
        }
    }
    /// Mud could once fill any sea far from the open ocean up to its surface.
    #[test]
    fn enclosed_seas_stay_open_except_where_much_mud_comes() {
        for level in 5..=6 {
            let g = Grid::new(level);
            let ways = Ways::new(&g);
            let mid = V3::from_lat_lon(0.0, 0.0);
            let far = |i: usize| g.pos[i].dot(mid).clamp(-1.0, 1.0).acos() * R_EARTH;
            // Three round seas 500, 1000 and 1500 km across, and an ocean.
            let i = g.nearest(mid) as usize;
            let mut last = 0.0;
            for r in [250.0, 500.0, 750.0, 9000.0] {
                let sea: Vec<bool> = (0..g.n).map(|i| far(i) < r).collect();
                let start = std::time::Instant::now();
                let w = ways.storms(&g, &sea, |_| if r > 5000.0 { 4.0 } else { 0.05 }, |_| 11.5, |_| true)[i].unwrap();
                let took = start.elapsed().as_secs_f32() * 1e3;
                // As much mud for every km2 on both grids.
                let cell = (g.dx / 240.0).powi(2);
                let (small, great) = (w.open(0.002 * cell, g.dx), w.open(cell, g.dx));
                eprintln!("level {level}, {r} km: {:.0} m, power {:.2}, with a small river {:.0} m, with a great one {:.0} m, worked out in {took:.1} ms", w.reach() * 1e3, w.power(), small * 1e3, great * 1e3);
                assert!(small > last && great < 0.02 && (r > 5000.0 || great < 0.0));
                last = small;
            }
            assert!((0.09..0.14).contains(&last), "{last}");
        }
    }
}
