//! Where heat goes. Every place keeps part of its sunlight, radiates to space, and trades heat with its neighbours through moving
//! air, so the planet's heat is starting heat + sunlight + what comes from inside - what space gets, and nothing else.
//!
//! This is the energy balance of North, Mengel & Short (1983) on a coarse global grid, for the yearly mean and for the cycle of the
//! year around it:  C dT/dt = sunlight kept - R(T) + div(D grad m) - div(u m).  The air carries warmth and vapour together, so m
//! counts both: heat that evaporation takes from one place comes out where the vapour rains out (Flannery 1984). Storms mix m, most where
//! warm air lies beside cold (D, water.rs), and the prevailing winds sweep it along, so west coasts of cool seas are mild and east coasts are
//! not. Ocean currents carry heat besides (currents.rs). What one place loses its neighbour gains, to the last digit.
//!
//! Air that rises in the tropics is left out on purpose. It gives off a great deal of heat as it rains, but carries nearly as much
//! away again at height, and the sum is small. So only vapour moved by storms and by winds along the parallels counts here, and the
//! little that is left over counts as mixing of dry warmth.
use super::climate::{keeps, radiates, Kept, BREEZE, KELVIN};
use super::orbit::{crest, Orbit, Year};
use super::shine::{even_out, SOAK};
use super::currents::Currents;
use super::winds::{self, Belts};
use super::*;

/// Dry warmth that storms mix, W/m^2 per degree over the planet's radius squared, for every 10^6 m^2/s by which they mix the air (water.rs).
/// This, `LAYER` and `SEA` were fitted to today's Earth: the yearly means and swings of 41 places and the means by latitude (earth.rs).
const MIX: f32 = 0.08;
/// Mixing of dry warmth where no storms blow, m^2/s: air that rises in the tropics and sinks beyond carries warmth outwards at height. It
/// carries no vapour that way, which hangs low and flows back with the trade winds, so vapour is mixed by storms alone. Were it mixed
/// like this too, it would seep from the wet tropics into every desert.
const TURNS: f32 = 1.0e6;
/// Warmth of the layer of air that the prevailing winds move, W yr/m^2 per degree: 2.5 km deep.
const LAYER: f32 = 0.08;
/// Heat of what follows the seasons, W yr/m^2 per degree: 55 m of sea (fitted, see earth.rs). Under sea ice a metre melts and freezes again each year, which holds back as much warmth again as air and vapour do
/// (roughly).
const SEA: f32 = 7.2;
const ICE: f32 = 0.8;
/// The same for a column of air that reaches down to the sea, and how high ground has to stand to have e times less air above it, km.
const COLUMN: f32 = 0.32;
const THINS: f32 = 7.5;
/// The same for the 2.6 m of soil that the warmth of a year reaches, for the water that freezes and thaws there, and for the snow on an ice sheet, which holds little and passes it on badly.
const SOIL: f32 = 0.13;
const FROST: f32 = 0.08;
const FIRN: f32 = 0.04;
/// Counted alone these parts give the middle of continents seasons 2.3 C too wide. The seasons of the real Earth want so many times as much; where the rest goes is not known.
const MORE: f32 = 1.7;
/// Heat that a degree takes over land. Thin, dry air over high ice holds little and swings widely, damp air by the equator much. One number for all land once gave the middle of Antarctica 5 C too little of a
/// season and the subtropics 3 C too much.
fn stores(u: &Under, mean: f32, wide: f32) -> f32 {
    let t = mean - 6.0 * u.top;
    let frost = smooth(6.0, -2.0, t - wide) * smooth(-2.0, 6.0, t + wide);
    MORE * (COLUMN * (-u.top / THINS).exp() + LATENT * MOIST * u.vapour + lerp(SOIL + FROST * frost, FIRN, u.sheet))
}
/// How much warmer than the air the ground gets in its season for every W/m^2 of sunlight that it keeps and does not spend on evaporation, C. That is somewhat more than what counts for the whole year, fitted to
/// the warmest months of coasts and of the far north.
pub(super) const SKIN: f32 = 1.3 / super::shine::SPREAD;
/// Warmest month on melting ice, C.
const OVER_ICE: f32 = 1.0;
/// Heat that turns a metre of water a year to vapour, W/m^2.
pub(super) const LATENT: f32 = 77.6;
/// Vapour in saturated air grows by this share per degree.
const MOIST: f32 = 0.062;

/// Edges of the cells of the coarse grid, as the operator needs them.
#[derive(Clone, Default)]
pub struct Edges {
    /// Latitude of the corner before and after each neighbour, counter-clockwise, 0 to 1 from pole to pole.
    ends: Vec<[(f32, f32); 6]>,
    /// Length over distance and area, times the radius of the planet squared.
    tie: Vec<[f32; 6]>,
}
impl Edges {
    /// Length of the edge to neighbour `k` of cell `i` over its distance and the cell's area, times the radius of the planet squared.
    pub(super) fn tie(&self, i: usize, k: usize) -> f32 {
        self.tie[i][k]
    }
    /// Sine of the latitude of the corners before and after neighbour `k` of cell `i`, counter-clockwise.
    pub(super) fn sines(&self, i: usize, k: usize) -> (f32, f32) {
        let y = |x: f32| ((x - 0.5) * std::f32::consts::PI).sin();
        (y(self.ends[i][k].0), y(self.ends[i][k].1))
    }
    pub fn new(g: &Grid) -> Edges {
        let mut e = Edges { ends: vec![[(0.0, 0.0); 6]; g.n], tie: vec![[0.0; 6]; g.n] };
        for i in 0..g.n {
            let m = g.nn[i] as usize;
            let corner = |k: usize| {
                let (a, b) = (g.pos[g.ring[i][k] as usize], g.pos[g.ring[i][(k + 1) % m] as usize]);
                let c = (a - g.pos[i]).cross(b - g.pos[i]).norm();
                let y = (if c.dot(g.pos[i]) < 0.0 { -c } else { c }).y;
                y.clamp(-1.0, 1.0).asin() / std::f32::consts::PI + 0.5
            };
            for k in 0..m {
                e.ends[i][k] = (corner((k + m - 1) % m), corner(k));
                e.tie[i][k] = g.elen[i][k] / (g.dist[i][k] * g.area[i]) * R_EARTH * R_EARTH;
            }
        }
        e
    }
}

/// Warmth of the air at sea level on the coarse grid.
#[derive(Clone, Default)]
pub struct Warmth {
    /// Yearly mean, C.
    pub mean: Vec<f32>,
    /// The year's cycle around it, C: the part in step with the northern summer, and, as a negative number, the part a quarter of a year behind.
    pub cycle: Vec<[f32; 2]>,
    /// The second wave of the year in the same way, see `orbit::Year`.
    pub(super) cycle2: Vec<[f32; 2]>,
    /// Share of the light over open ground that falls on snow.
    pub(super) snow: Vec<f32>,
    /// How much wider the year's cycle of open land is than that of the air above it, C, in the same two parts. Seas and ice have none of it.
    pub(super) ground: Vec<[f32; 2]>,
    pub(super) ground2: Vec<[f32; 2]>,
    /// Heat that melting ice takes up in summer and gives back as it freezes, W/m^2 per degree of the year's cycle.
    pub(super) melts: Vec<f32>,
    /// Mixing by storms, m^2/s, which follows the contrasts it wears down with a lag.
    pub(super) storms: Vec<f32>,
    pub(super) sea: Currents,
    /// Dust that settles in a year on open ground and the rims of ice, g/m^2.
    pub(super) dust: Vec<f32>,
    /// The part of it that ice ground from the rock, and that its meltwater laid out for the wind.
    pub(super) silt: Vec<f32>,
    /// Sunlight kept, heat from inside and heat radiated to space by the whole planet, W/m^2.
    pub books: [f32; 3],
}
crate::fields!(Warmth { mean, cycle, cycle2, snow, ground, ground2, melts, storms, sea, dust, silt, books });
/// Heights of the parts of an ice sheet that may melt, km above the sea.
pub(super) const RIMS: [f32; 3] = [0.25, 0.75, 1.5];
/// What lies under the air in each cell of the coarse grid.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Under {
    /// Share of land, and of land under ice sheets and under forest.
    pub land: f32,
    pub sheet: f32,
    pub wood: f32,
    /// Extra share of sunlight sent back and extra heat kept in, as in shine.rs but over the whole cell.
    pub glare: f32,
    pub kept: f32,
    /// Vapour above, m of water.
    pub vapour: f32,
    /// Height of ground and ice above the sea, km.
    pub top: f32,
    /// Land without a sheet of ice: rain and snow, m a year, and its height, km.
    pub falls: f32,
    pub high: f32,
    /// How much warmer than the air above it the open land here gets for every W/m^2 of light that it keeps, C.
    pub skin: f32,
    /// Dust that settles in a year, g/m^2.
    pub dust: f32,
    /// Shares of the ice sheets here whose top stands at the heights `RIMS`, and what falls there, m a year.
    pub rims: [f32; 3],
    pub snows: f32,
}

/// The year at the surface, C. Open land has wider seasons than the air by what the `ground` adds; `shares` tells how much of that the place gets, see `Sim::shares`. No sea gets warmer than melting ice in its
/// warmest month where ice covers such a share of it. `mean` is the year's mean, C.
///
/// Ice on land has no such limit: its surface stays at the freezing point just because it takes heat from warmer air, and that heat melts it. It once had one, and hardly any ice could melt.
pub(super) fn turns(air: Year, ground: Year, shares: f32, frozen: f32, mean: f32) -> Year {
    let keeps = if frozen > 0.0 { let ([wide, _], most) = (crest(air), (OVER_ICE - mean).max(OVER_ICE)); 1.0 - frozen * (1.0 - most / wide.max(most)) } else { 1.0 };
    [0, 1, 2, 3].map(|k| air[k] * keeps + ground[k] * shares)
}
/// Share of the ice of a sheet that lies within 2 km of the height of the sea and gets as much of the warmth of open ground as the land beside it. In west Greenland the ice melts at eight heights from 0.4 to 1.85 km
/// as the warmth of the tundra beside it says (van de Wal et al. 2012), see `glaciers::tests::ice_melts_as_the_land_beside_it_is_warm`.
pub(super) fn lowly(rims: [f32; 3]) -> f32 {
    rims.iter().sum()
}
/// Which ice sheet each cell belongs to, `u32::MAX` for none. Cells with ice that touch hold one sheet.
fn sheets(g: &Grid, under: &[Under]) -> Vec<u32> {
    let icy = |i: usize| under[i].land * under[i].sheet > 0.0;
    let (mut of, mut count, mut todo) = (vec![u32::MAX; g.n], 0, Vec::new());
    for i in 0..g.n {
        if !icy(i) || of[i] != u32::MAX {
            continue;
        }
        of[i] = count;
        todo.push(i);
        while let Some(i) = todo.pop() {
            for &j in g.nb(i) {
                if icy(j as usize) && of[j as usize] == u32::MAX {
                    of[j as usize] = count;
                    todo.push(j as usize);
                }
            }
        }
        count += 1;
    }
    of
}
/// Heat that the ice sheets move about, W/m^2. What melts at the rims of a sheet fell on it as snow, so it takes up no more heat than that snow gave off as it froze, and each sheet's account adds up to nothing. What
/// does not melt breaks off, and neither side of it is counted. `gains` tells what the rims of a cell give off by themselves, below 0 where more could melt than falls there.
/// When the rims alone were counted, a planet without a sun still got heat, from snow that froze and never melted. When their thirst had no limit and all the ice of the planet paid for it, warm rims heated the middle
/// of Antarctica, its rims melted too, and the temperatures ran off to infinity.
fn shared(g: &Grid, under: &[Under], sheet: &[u32], mut gains: impl FnMut(usize) -> f32) -> Vec<f32> {
    let count = sheet.iter().filter(|&&s| s != u32::MAX).max().map_or(0, |s| *s as usize + 1);
    let mut sums = vec![[0f64; 2]; count];
    // What freezes in each cell beyond what melts there, and what melts beyond what freezes.
    let mut own = vec![[0f32; 2]; g.n];
    for i in (0..g.n).filter(|&i| sheet[i] != u32::MAX) {
        let (u, rims) = (&under[i], gains(i));
        let middle = orbit::FREEZES * u.snows * u.land * u.sheet * (1.0 - u.rims.iter().sum::<f32>()).max(0.0);
        own[i] = [middle + rims.max(0.0), (-rims).max(0.0)];
        (0..2).for_each(|k| sums[sheet[i] as usize][k] += (own[i][k] * g.area[i]) as f64);
    }
    (0..g.n)
        .map(|i| {
            let Some([freezes, melts]) = sums.get(sheet[i] as usize) else { return 0.0 };
            let both = freezes.min(*melts);
            if both <= 0.0 { 0.0 } else { own[i][0] * (both / freezes) as f32 - own[i][1] * (both / melts) as f32 }
        })
        .collect()
}
/// How strongly each cell is tied to its neighbours.
pub(super) struct Ties {
    /// W/m^2 per degree in the neighbour, for each neighbour, and per degree here.
    near: Vec<[f32; 6]>,
    here: Vec<f32>,
    /// Heat that comes with the vapour there is, beyond what follows from the degrees, W/m^2.
    rest: Vec<f32>,
}
impl Ties {
    /// Ties of a quantity that only spreads, by `spread` on the unit sphere.
    pub(super) fn spreading(g: &Grid, e: &Edges, spread: f32) -> Ties {
        let near: Vec<[f32; 6]> = e.tie.iter().map(|t| t.map(|t| t * spread)).collect();
        Ties { here: near.iter().map(|t| t.iter().sum()).collect(), near, rest: vec![0.0; g.n] }
    }
    /// Let cell `i` depend on its neighbour `k` by `x` more.
    pub(super) fn add(&mut self, i: usize, k: usize, x: f32) {
        self.near[i][k] += x;
    }
    pub(super) fn set_here(&mut self, i: usize, x: f32) {
        self.here[i] = x;
    }
    /// `belts` for the winds along the parallels.
    fn new(g: &Grid, e: &Edges, belts: &Belts, under: &[Under], warm: &[f32], storms: &[f32], sea: &Currents) -> Ties {
        // Air that crosses an edge between two latitudes: the wind summed over the latitudes between. It flows in a closed ring, so as
        // much leaves a cell as enters.
        const N: usize = 180;
        let mut sum = [0f32; N + 1];
        for k in 0..N {
            let lat = (k as f32 + 0.5) / N as f32 * 180.0 - 90.0;
            sum[k + 1] = sum[k] + belts.along(lat) * std::f32::consts::PI / N as f32;
        }
        let through = |lat: f32| {
            let x = lat * N as f32;
            let k = (x as usize).min(N - 1);
            lerp(sum[k], sum[k + 1], x - k as f32)
        };
        const MS: f32 = 31557.0;
        let mut t = Ties { near: vec![[0.0; 6]; g.n], here: vec![0.0; g.n], rest: vec![0.0; g.n] };
        for i in 0..g.n {
            for (k, &j) in g.nb(i).iter().enumerate() {
                let j = j as usize;
                let (a, b) = e.ends[i][k];
                let flow = (through(b) - through(a)) * R_EARTH * MS / g.area[i];
                // High ground holds back storms and what they carry, as in water.rs.
                let hold = (-(under[i].top - under[j].top).abs() / water::CLIMB).exp();
                let storm = 0.5 * (storms[i] + storms[j]) * hold;
                // Only the air above the higher of the two can cross, and over a plateau 3 km high a third is missing. When it was not, the middle of Antarctica was 10 C too warm.
                let thin = (-under[i].top.max(under[j].top) / THINS).exp();
                let heat = thin * MIX * (hold * TURNS + storm) * 1e-6 * e.tie[i][k];
                // Winds bring vapour from the cell they come from, as in water.rs. The mean of both cells would do only where storms mix well: elsewhere
                // a damp place would cool its neighbours upwind, and the solver would hardly find an answer.
                let damp = LATENT * (storm * 31.557 / (R_EARTH * R_EARTH) * e.tie[i][k] + 0.5 * flow.abs());
                // Vapour follows the temperature within the step. Were it a step behind, hot planets would overshoot ever further.
                let (wi, wj) = (under[i].vapour, under[j].vapour);
                let carried = damp - 0.5 * LATENT * flow;
                t.near[i][k] = heat - 0.5 * LAYER * flow + carried * MOIST * wj;
                t.here[i] += heat + damp * MOIST * wi;
                t.rest[i] += carried * wj * (1.0 - MOIST * warm[j]) - damp * wi * (1.0 - MOIST * warm[i]);
                let (fixed, own, theirs) = sea.takes(g, i, k, warm[i], warm[j]);
                t.near[i][k] -= theirs;
                t.here[i] += own;
                t.rest[i] -= fixed;
            }
        }
        t
    }
}

/// What the solver needs of a number: plain ones for the yearly mean, complex ones for the cycle. Both in double precision: where almost nothing
/// flows, single precision runs into numbers so small that the processor takes several times as long over them.
trait Number: Copy + Default + std::ops::Add<Output = Self> + std::ops::Sub<Output = Self> + std::ops::Mul<Output = Self> + std::ops::Div<Output = Self> {
    fn real(x: f64) -> Self;
    fn times(self, x: f64) -> Self;
    fn size(self) -> f64;
    /// Its part of a scalar product, a* b.
    fn dot(self, b: Self) -> Self;
}
impl Number for f64 {
    fn real(x: f64) -> f64 {
        x
    }
    fn times(self, x: f64) -> f64 {
        self * x
    }
    fn size(self) -> f64 {
        self.abs()
    }
    fn dot(self, b: f64) -> f64 {
        self * b
    }
}
#[derive(Clone, Copy, Debug, Default)]
struct Complex(f64, f64);
impl std::ops::Add for Complex {
    type Output = Complex;
    fn add(self, b: Complex) -> Complex {
        Complex(self.0 + b.0, self.1 + b.1)
    }
}
impl std::ops::Sub for Complex {
    type Output = Complex;
    fn sub(self, b: Complex) -> Complex {
        Complex(self.0 - b.0, self.1 - b.1)
    }
}
impl std::ops::Mul for Complex {
    type Output = Complex;
    fn mul(self, b: Complex) -> Complex {
        Complex(self.0 * b.0 - self.1 * b.1, self.0 * b.1 + self.1 * b.0)
    }
}
impl std::ops::Div for Complex {
    type Output = Complex;
    fn div(self, b: Complex) -> Complex {
        let d = b.0 * b.0 + b.1 * b.1;
        Complex((self.0 * b.0 + self.1 * b.1) / d, (self.1 * b.0 - self.0 * b.1) / d)
    }
}
impl Number for Complex {
    fn real(x: f64) -> Complex {
        Complex(x, 0.0)
    }
    fn times(self, x: f64) -> Complex {
        Complex(self.0 * x, self.1 * x)
    }
    fn size(self) -> f64 {
        (self.0 * self.0 + self.1 * self.1).sqrt()
    }
    fn dot(self, b: Complex) -> Complex {
        Complex(self.0 * b.0 + self.1 * b.1, self.0 * b.1 - self.1 * b.0)
    }
}

/// Solve (own + ties) x = rhs by stabilised biconjugate gradients (van der Vorst 1992), starting from `x`, until no row is off by more
/// than `close` in units of `x`. Returns how many rounds that took.
pub(super) fn solve(g: &Grid, t: &Ties, own: &[f32], rhs: &[f32], x: &mut [f32], close: f32) -> usize {
    let wide = |v: &[f32]| v.iter().map(|&x| x as f64).collect::<Vec<_>>();
    let mut y = wide(x);
    let rounds = iterate(g, t, &wide(own), &wide(rhs), &mut y, close as f64);
    x.iter_mut().zip(y).for_each(|(x, y)| *x = y as f32);
    rounds
}
/// A cell's neighbours and how much it takes from each. Pentagons take nothing from themselves as a sixth, so all rows are alike.
struct Row {
    near: [f64; 6],
    from: [u32; 6],
}
impl Row {
    #[inline(always)]
    fn sum<T: Number>(&self, v: &[T]) -> T {
        self.near.iter().zip(&self.from).fold(T::default(), |s, (&w, &j)| s + v[j as usize].times(w))
    }
}
fn iterate<T: Number>(g: &Grid, t: &Ties, own: &[T], rhs: &[T], x: &mut [T], close: f64) -> usize {
    let n = g.n;
    let zero = T::default();
    // Every row is divided by its own weight, which evens out sea and land.
    let one: Vec<T> = (0..n).map(|i| T::real(1.0) / (own[i] + T::real(t.here[i] as f64))).collect();
    let rows: Vec<Row> = (0..n)
        .map(|i| {
            let m = g.nn[i] as usize;
            Row { near: std::array::from_fn(|k| if k < m { t.near[i][k] as f64 } else { 0.0 }), from: std::array::from_fn(|k| if k < m { g.ring[i][k] } else { i as u32 }) }
        })
        .collect();
    let (rows, one, rhs) = (&rows[..n], &one[..n], &rhs[..n]);
    // The largest that any row is off. Never less than what is not a number.
    let worse = |m: f64, r: T| { let r = r.size(); if r.is_finite() { m.max(r) } else { f64::INFINITY } };
    let mut v = vec![zero; n];
    // Now and then the method loses its way and runs off to huge numbers. Then it starts afresh from the best answer so far, and never hands
    // back a worse one. (It once drove 158,000 million m^3/s of water through an ocean, and the planet froze to absolute zero.)
    let mut best = x.to_vec();
    let mut least = f64::INFINITY;
    let (mut round, mut tries) = (0, 0);
    while round < 400 {
        x.copy_from_slice(&best);
        let mut r: Vec<T> = (0..n).map(|i| rhs[i] * one[i] - (x[i] - rows[i].sum(x) * one[i])).collect();
        // What the search is measured against. The same again would only repeat the failure, so each new try weighs the cells differently.
        let r0: Vec<T> = r.iter().enumerate().map(|(i, r)| r.times(if tries == 0 { 1.0 } else { ((i * 7919 + tries * 104729) % 1000) as f64 / 500.0 })).collect();
        let (mut p, mut s, mut w) = (r.clone(), vec![zero; n], vec![zero; n]);
        let mut rho = r0.iter().zip(&r).fold(zero, |s, (a, &b)| s + a.dot(b));
        let mut off = r.iter().fold(0f64, |m, &r| worse(m, r));
        for turn in 0..60 {
            if off < least {
                least = off;
                best.copy_from_slice(x);
            }
            if off < close {
                return round;
            }
            if turn > 0 && !(off < 1e3 * least) || rho.size() < 1e-30 {
                break;
            }
            round += 1;
            // The sums over all cells are taken on the way. Each addition has to wait for the last, and here there is other work to do meanwhile.
            let mut sum = zero;
            for (((v, row), &one), (&at, &r0)) in v.iter_mut().zip(rows).zip(one).zip(p.iter().zip(&r0)) {
                *v = at - row.sum(&p) * one;
                sum = sum + r0.dot(*v);
            }
            let alpha = rho / sum;
            s.iter_mut().zip(&r).zip(&v).for_each(|((s, &r), &v)| *s = r - alpha * v);
            let (mut along, mut long) = (zero, zero);
            for (((w, row), &one), &at) in w.iter_mut().zip(rows).zip(one).zip(&s) {
                *w = at - row.sum(&s) * one;
                (along, long) = (along + w.dot(at), long + w.dot(*w));
            }
            let omega = along / T::real(long.size().max(1e-30));
            off = 0.0;
            let mut next = zero;
            for (((x, r), &r0), ((&p, &s), &w)) in x.iter_mut().zip(&mut r).zip(&r0).zip(p.iter().zip(&s).zip(&w)) {
                *x = *x + alpha * p + omega * s;
                *r = s - omega * w;
                off = worse(off, *r);
                next = next + r0.dot(*r);
            }
            let beta = next / rho * (alpha / omega);
            rho = next;
            p.iter_mut().zip(&r).zip(&v).for_each(|((p, &r), &v)| *p = r + beta * (*p - omega * v));
        }
        round += 1;
        tries += 1;
    }
    x.copy_from_slice(&best);
    #[cfg(test)]
    eprintln!("solver gave up, off by {least:.1e} where {close:.1e} was asked for");
    round
}

/// Mixing by storms in each cell where the air has these temperatures (C), m^2/s. A storm is some 4000 km from one low to the next and feels only
/// contrasts as wide as itself, not those of a single coast or mountain range: so take the slope of warmth averaged over `FEELS` km around.
pub(super) fn storms(g: &Grid, warm: &[f32], spin: f32) -> Vec<f32> {
    const FEELS: f32 = 1000.0;
    // A round in which each cell takes half from its neighbours spreads things by half a cell.
    let rounds = (2.0 * FEELS / g.dx).powi(2).round() as usize;
    let (mut warm, mut from) = (warm.to_vec(), warm.to_vec());
    for _ in 0..rounds {
        std::mem::swap(&mut warm, &mut from);
        warm.iter_mut().enumerate().for_each(|(i, w)| *w = 0.5 * from[i] + 0.5 * g.nb(i).iter().map(|&j| from[j as usize]).sum::<f32>() / g.nb(i).len() as f32);
    }
    (0..g.n).map(|i| water::storms(g.grad(i, |j| warm[j]).len(), g.pos[i].y, spin)).collect()
}

impl Warmth {
    pub fn new(g: &Grid) -> Warmth {
        Warmth { dust: vec![0.0; g.n], mean: g.pos.iter().map(|p| 30.0 - 45.0 * p.y * p.y).collect(), cycle: g.pos.iter().map(|p| [20.0 * p.y, 5.0 * p.y]).collect(), snow: vec![0.0; g.n], ground: vec![[0.0; 2]; g.n], cycle2: vec![[0.0; 2]; g.n], ground2: vec![[0.0; 2]; g.n], melts: vec![0.0; g.n], ..Default::default() }
    }
    /// The year of the air over cell `i`, C, and how much wider that of open land there is.
    pub(super) fn aloft(&self, i: usize) -> Year {
        Self::year(&self.cycle, &self.cycle2, i)
    }
    pub(super) fn above(&self, i: usize) -> Year {
        Self::year(&self.ground, &self.ground2, i)
    }
    fn year(one: &[[f32; 2]], two: &[[f32; 2]], i: usize) -> Year {
        // Files from before have no second wave.
        let [a, b] = [one, two].map(|x| x.get(i).copied().unwrap_or_default());
        [a[0], -a[1], b[0], -b[1]]
    }
    /// Move towards balance in `rounds` rounds. The sun gives `solar` times today's light, `forcing` W/m^2 are held back beyond today's
    /// and `inner` come from below.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn settle(&mut self, g: &Grid, e: &Edges, belts: &Belts, under: &[Under], orbit: Orbit, solar: f32, forcing: f32, inner: f32, rounds: usize) {
        // Ice that spreads makes the cold worse, so a round falls short of the answer and never overshoots it. A little less than a full
        // step keeps ice from flickering all the same.
        const LAG: f32 = 0.2;
        // Snow feels the year of the ground, whose seasons are wider than those of the air above, see `Sim::climate_step`.
        for x in [&mut self.cycle2, &mut self.ground2] {
            x.resize(g.n, [0.0; 2]);
        }
        let cycles: Vec<Year> = (0..g.n).map(|i| self.aloft(i)).collect();
        let turned: Vec<Year> = (0..g.n).map(|i| { let (a, b) = (cycles[i], self.above(i)); [0, 1, 2, 3].map(|k| a[k] + b[k]) }).collect();
        // What each place keeps, and the temperature for which it was worked out: in the last rounds little changes.
        let mut known = vec![(f32::MAX, Kept::default(), None); g.n];
        let look = |known: &mut Vec<(f32, Kept, Option<[f32; orbit::YEAR]>)>, x: &[f32]| {
            known.par_iter_mut().with_min_len(128).enumerate().for_each(|(i, (at, kept, light))| {
                if (*at - x[i]).abs() > 0.01 {
                    (*at, *kept) = (x[i], keeps(g.pos[i].y, x[i], turned[i], &under[i], &orbit, solar, light));
                }
            });
        };
        let now = storms(g, &self.mean, belts.spin);
        self.storms = if self.storms.len() == g.n { self.storms.iter().zip(&now).map(|(a, b)| 0.5 * (a + b)).collect() } else { now };
        let mut ties = Ties::new(g, e, belts, under, &self.mean, &self.storms, &self.sea);
        let sheet = sheets(g, under);
        let mut drawn = self.mean.clone();
        let mut x = self.mean.clone();
        for _ in 0..rounds {
            // Colder air holds less vapour. Follow the curve where the line drawn at the start no longer does.
            if x.iter().zip(&drawn).any(|(x, t)| (x - t).abs() > 3.0) {
                drawn.clone_from(&x);
                let now: Vec<Under> = under.iter().zip(drawn.iter().zip(&self.mean)).map(|(u, (t, was))| Under { vapour: u.vapour * (MOIST * (t - was).min(30.0)).exp(), ..*u }).collect();
                ties = Ties::new(g, e, belts, &now, &drawn, &self.storms, &self.sea);
            }
            let old = x.clone();
            look(&mut known, &x);
            let ice = shared(g, under, &sheet, |i| known[i].1.freezes);
            let (own, rhs): (Vec<f32>, Vec<f32>) = (0..g.n)
                .map(|i| {
                    let t = x[i];
                    let (out, more) = radiates(t + KELVIN, forcing + under[i].kept);
                    let light = known[i].1.all[0];
                    (more * (1.0 + LAG), light + ice[i] + inner + ties.rest[i] - out + more * (1.0 + LAG) * t)
                })
                .unzip();
            solve(g, &ties, &own, &rhs, &mut x, 1e-3);
            // Moving heat about changes nothing for the planet as a whole, so its mean must close the account by itself. The solver leaves
            // that for last, and on a planet that is nearly out of heat it would never get there.
            let (mut owed, mut per) = (0f64, 0f64);
            for i in 0..g.n {
                let a = g.area[i] as f64;
                owed += a * ((rhs[i] - ties.rest[i]) as f64 - (own[i] * x[i]) as f64);
                per += a * (own[i] * (x[i] + KELVIN)) as f64;
            }
            // As a share of kelvin, so that no place falls below zero.
            let share = (owed / per).max(-0.5) as f32;
            x.iter_mut().for_each(|x| *x += share * (*x + KELVIN));
            if x.iter().zip(&old).all(|(a, b)| (a - b).abs() < 0.02) {
                break;
            }
        }
        self.mean.iter_mut().zip(&x).for_each(|(t, x)| *t = x.max(-KELVIN + 1.0));
        look(&mut known, &self.mean);
        // The year's cycle. Its size and lag follow from how much heat the ground can store.
        const YEAR: f32 = 2.0 * std::f32::consts::PI;
        // The rays reach furthest north when `y` is positive, so the cycle is in step with the northern summer.
        let (mut own, mut rhs, mut own2, mut rhs2) = (Vec::with_capacity(g.n), Vec::with_capacity(g.n), Vec::with_capacity(g.n), Vec::with_capacity(g.n));
        for i in 0..g.n {
            let (u, t) = (&under[i], self.mean[i]);
            // Sea ice cuts the sea off from the air.
            let open = smooth(-9.0, -1.0, t);
            let (_, more) = radiates(t + KELVIN, forcing + u.kept);
            let holds = u.land * stores(u, t, cycles[i][0].hypot(cycles[i][1])) + (1.0 - u.land) * lerp(ICE, SEA, open);
            let [_, now, late, twice, behind] = known[i].1.all;
            self.snow[i] = known[i].1.snow;
            // Time runs as e^(it), so what comes late counts as negative. The second wave runs twice as fast, and leaves less time to warm up.
            own.push(Complex((more + self.melts[i]) as f64, (YEAR * holds) as f64));
            rhs.push(Complex(now as f64, -late as f64));
            own2.push(Complex((more + self.melts[i]) as f64, (2.0 * YEAR * holds) as f64));
            rhs2.push(Complex(twice as f64, -behind as f64));
        }
        // Light that the ground keeps and does not spend on evaporation makes it warmer than the air above in summer, and the lack of it colder in winter. Winds even that out
        // among the lands, as they do with the warmth of dry ground over the year, and the low rims of ice sheets get their part of it. The sea beside them has no share in it: when it had, every coast had the seasons of an island.
        let lit: Vec<[f32; 5]> = under.iter().enumerate().map(|(i, u)| {
            let land = u.land * (1.0 - u.sheet);
            if land <= 0.0 {
                return [0.0, 0.0, 0.0, 0.0, u.land * u.sheet * lowly(u.rims)];
            }
            let y = g.pos[i].y;
            let [_, now, late, twice, behind] = known[i].1.open;
            let (soaks, gets) = (SOAK * solar, land * u.skin);
            [(now - soaks * orbit.cycle(y)) * gets, -late * gets, (twice - soaks * orbit.twice(y)) * gets, -behind * gets, land + u.land * u.sheet * lowly(u.rims)]
        }).collect();
        let [now, late, twice, behind, land] = [0, 1, 2, 3, 4].map(|k| even_out(g, &lit.iter().map(|x| x[k]).collect::<Vec<_>>()));
        let over = |a: &[f32], b: &[f32]| -> Vec<[f32; 2]> { (0..g.n).map(|i| if land[i] > 1e-4 { [a[i] / land[i], b[i] / land[i]] } else { [0.0; 2] }).collect() };
        (self.ground, self.ground2) = (over(&now, &late), over(&twice, &behind));
        let wave = |waves: &mut [[f32; 2]], own: &[Complex], rhs: &[Complex]| {
            let mut x: Vec<Complex> = waves.iter().map(|c| Complex(c[0] as f64, c[1] as f64)).collect();
            iterate(g, &ties, own, rhs, &mut x, 1e-2);
            waves.iter_mut().zip(&x).for_each(|(c, x)| *c = [x.0 as f32, x.1 as f32]);
        };
        rayon::join(|| wave(&mut self.cycle, &own, &rhs), || wave(&mut self.cycle2, &own2, &rhs2));
        // Melting sea ice stays at the freezing point until it is gone, however much light there is and however warm the air above. It takes heat from that air as any ground does, but no more than keeps the warmest
        // month there. What it takes in summer it gives back in winter, when water freezes again. On land the account of the melting ice does the same, see `keeps`.
        for i in 0..g.n {
            let (u, t) = (&under[i], self.mean[i]);
            let ice = (1.0 - u.land) * (1.0 - smooth(-9.0, -1.0, t));
            let most = (OVER_ICE - t).max(OVER_ICE);
            let ties = (own[i].0 - self.melts[i] as f64 + ties.here[i] as f64).hypot(own[i].1) as f32;
            let [wide, _] = crest(self.aloft(i));
            let needs = if ice > 0.02 { ((ties + self.melts[i]) * (wide / most).powf(ice) - ties).clamp(0.0, BREEZE * ice) } else { 0.0 };
            // Halfway, or it would swing to and fro with the snow around it.
            self.melts[i] = 0.5 * (self.melts[i] + needs);
        }
        let (mut books, mut all) = ([0f64; 3], 0f64);
        for i in 0..g.n {
            let t = self.mean[i];
            let a = g.area[i] as f64;
            books[0] += a * known[i].1.all[0] as f64;
            books[2] += a * radiates(t + KELVIN, forcing + under[i].kept).0 as f64;
            all += a;
        }
        self.books = [(books[0] / all) as f32, inner, (books[2] / all) as f32];
    }
    /// How much warmer each place is this season than the rest of its latitude, C. `season` is +1 in the half-year around northern midsummer and
    /// -1 in the other.
    pub(super) fn beyond_latitude(&self, g: &Grid, season: f32) -> Vec<f32> {
        let now = Warmth { mean: self.mean.iter().zip(&self.cycle).map(|(m, c)| m + season * winds::HALF_YEAR * c[0]).collect(), ..Default::default() };
        let (_, band) = now.bands::<{ climate::BANDS }>(g);
        now.mean.iter().zip(&g.pos).map(|(t, p)| t - climate::along(&band, p.y)).collect()
    }
    /// Mean over the planet and over each latitude band, C.
    pub fn bands<const N: usize>(&self, g: &Grid) -> (f32, [f32; N]) {
        let (mut sum, mut all) = ([0f32; N], [0f32; N]);
        for i in 0..g.n {
            // A cell reaches into neighbouring bands.
            let (y, half) = (g.pos[i].y, 0.5 * g.dx / R_EARTH * (1.0 - g.pos[i].y.powi(2)).max(0.0).sqrt());
            let at = |y: f32| ((y + 1.0) * 0.5 * N as f32).clamp(0.0, N as f32 - 1e-3);
            let (a, b) = (at(y - half), at(y + half).max(at(y - half) + 1e-3));
            for k in a as usize..=(b as usize).min(N - 1) {
                let w = g.area[i] * ((b.min(k as f32 + 1.0) - a.max(k as f32)) / (b - a)).max(0.0);
                sum[k] += w * self.mean[i];
                all[k] += w;
            }
        }
        let mean = sum.iter().sum::<f32>() / all.iter().sum::<f32>();
        (mean, std::array::from_fn(|k| if all[k] > 0.0 { sum[k] / all[k] } else { mean }))
    }
}

/// A planet with land spread evenly over it.
#[cfg(test)]
pub(super) struct Even {
    pub air: Warmth,
    pub under: Vec<Under>,
    edges: Edges,
}
#[cfg(test)]
impl Even {
    pub fn new(g: &Grid) -> Even {
        // Vapour as over today's Earth, about 25 mm (from memory), most of it in the tropics.
        let under = g.pos.iter().map(|p| Under { land: 0.29, vapour: 0.045 * (-3.0 * p.y * p.y).exp(), ..Default::default() }).collect();
        Even { air: Warmth::new(g), under, edges: Edges::new(g) }
    }
    pub fn settle(&mut self, g: &Grid, c: &Climate, rounds: usize) {
        self.air.settle(g, &self.edges, &Belts::new(24.0, 14.0, 0.0), &self.under, c.orbit, c.solar, c.forcing, c.inner, rounds);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planet::climate::Climate;

    /// A patchwork of lands, ice, forest and vapour.
    fn patchwork(g: &Grid) -> Vec<Under> {
        g.pos.iter().map(|&p| {
            let x = |k: u32| (0.5 + 1.2 * fbm(p * 1.7, k, 4)).clamp(0.0, 1.0);
            let land = x(3);
            Under { dust: 0.0, rims: [0.0; 3], snows: 0.3, land, sheet: if p.y > 0.85 { 0.8 } else { 0.0 }, wood: x(4), glare: 0.1 * (x(5) - 0.5), kept: 10.0 * (x(6) - 0.5), top: 3.0 * (x(8) - 0.5).max(0.0), falls: x(9), high: 3.0 * (x(8) - 0.5).max(0.0), skin: 0.05, vapour: 0.05 * x(7) * (-2.5 * p.y * p.y).exp() }
        }).collect()
    }
    /// Storms feed on the contrast between warm and cold belts, not on that of a single island or bay.
    #[test]
    fn storms_feel_only_wide_contrasts() {
        let g = Grid::new(4);
        let belts: Vec<f32> = g.pos.iter().map(|p| 28.0 - 50.0 * p.y * p.y).collect();
        let island = V3::from_lat_lon(45.0, 0.0);
        let near = |p: V3, km: f32| (p - island).len() * R_EARTH < km;
        let spot: Vec<f32> = (0..g.n).map(|i| belts[i] + if near(g.pos[i], 300.0) { 20.0 } else { 0.0 }).collect();
        let (calm, now) = (storms(&g, &belts, 1.0), storms(&g, &spot, 1.0));
        let most = |s: &[f32]| (0..g.n).filter(|&i| near(g.pos[i], 1500.0)).map(|i| s[i]).fold(0.0, f32::max);
        assert!(most(&calm) > 1.0e6 && most(&now) < 1.6 * most(&calm), "storms mix by {} m^2/s around the island and {} without it", most(&now), most(&calm));
        // Where it is equally warm everywhere, no storm blows and no vapour is mixed.
        assert!(storms(&g, &vec![15.0; g.n], 1.0).iter().all(|&s| s < 1.0));
    }
    /// What winds, storms and rain take from one place they must bring to another.
    #[test]
    fn heat_that_leaves_one_place_arrives_in_another() {
        let g = Grid::new(4);
        let (e, under) = (Edges::new(&g), patchwork(&g));
        let warm: Vec<f32> = g.pos.iter().map(|p| 28.0 - 50.0 * p.y * p.y + 10.0 * fbm(*p * 2.0, 9, 3)).collect();
        let mut sea = Currents::default();
        let land: Vec<f32> = under.iter().map(|u| u.land).collect();
        let push: Vec<V3> = g.pos.iter().map(|&p| Belts::new(24.0, 14.0, 0.0).wind(p) * 0.015).collect();
        sea.follow(&g, &e, &push, &warm, &land, &currents::walls(&g, |i| if land[i] > 0.5 { 0.0 } else { -4.0 }), 1.0);
        for season in [0.0, 1.0] {
            let t = Ties::new(&g, &e, &Belts::new(24.0, 14.0, season), &under, &warm, &storms(&g, &warm, 1.0), &sea);
            let gets: Vec<f64> = (0..g.n)
                .map(|i| {
                    let from: f64 = g.nb(i).iter().enumerate().map(|(k, &j)| (t.near[i][k] * warm[j as usize]) as f64).sum();
                    (from - (t.here[i] * warm[i]) as f64 + t.rest[i] as f64) * g.area[i] as f64
                })
                .collect();
            let (net, moved) = (gets.iter().sum::<f64>(), gets.iter().map(|x| x.abs()).sum::<f64>());
            eprintln!("{:.2} PW change places, {:.1e} of that is lost", moved * 0.5e-9, net / moved);
            assert!(moved * 0.5e-9 > 5.0, "hardly any heat moves");
            assert!((net / moved).abs() < 1e-4, "{net} of {moved}");
        }
        // Air that is equally warm and damp everywhere has nothing to trade.
        let even = vec![Under { vapour: 0.03, ..Default::default() }; g.n];
        let warm = vec![15.0; g.n];
        let t = Ties::new(&g, &e, &Belts::new(24.0, 14.0, 0.0), &even, &warm, &storms(&g, &warm, 1.0), &Currents::default());
        for i in 0..g.n {
            let from: f32 = g.nb(i).iter().enumerate().map(|(k, &j)| t.near[i][k] * warm[j as usize]).sum();
            assert!((from - t.here[i] * warm[i] + t.rest[i]).abs() < 0.05, "a wind along the parallels piles up heat");
        }
    }
    /// Winds took vapour from both sides of an edge alike, which goes wrong where no storms mix it.
    #[test]
    fn vapour_brings_heat_only_from_upwind() {
        let g = Grid::new(4);
        let (e, damp) = (Edges::new(&g), patchwork(&g));
        let dry: Vec<Under> = damp.iter().map(|u| Under { vapour: 0.0, ..*u }).collect();
        let warm: Vec<f32> = g.pos.iter().map(|p| 28.0 - 50.0 * p.y * p.y + 10.0 * fbm(*p * 2.0, 9, 3)).collect();
        let ties = |u: &[Under], s: &[f32]| Ties::new(&g, &e, &Belts::new(24.0, 14.0, 0.0), u, &warm, s, &Currents::default());
        let calm = vec![0.0; g.n];
        let (with, without) = (ties(&damp, &calm), ties(&dry, &calm));
        let least = (0..g.n).flat_map(|i| (0..g.nb(i).len()).map(move |k| (i, k))).map(|(i, k)| with.near[i][k] - without.near[i][k]).fold(0.0, f32::min);
        assert!(least > -1e-3, "a damp place cools its neighbour by {least} W/m^2 per degree");
        for storms in [calm, storms(&g, &warm, 1.0)] {
            let t = ties(&damp, &storms);
            let mut x = vec![0.0; g.n];
            let rounds = solve(&g, &t, &vec![2.0; g.n], &(0..g.n).map(|i| 2.0 * warm[i] + t.rest[i]).collect::<Vec<_>>(), &mut x, 1e-3);
            eprintln!("solved in {rounds} rounds");
            assert!(rounds < 150, "{rounds} rounds to solve it");
        }
    }
    /// Sunlight + heat from inside = heat radiated to space, once settled.
    #[test]
    fn a_settled_planet_gives_to_space_what_it_gets() {
        let g = Grid::new(4);
        let (e, under) = (Edges::new(&g), patchwork(&g));
        for (solar, forcing, inner) in [(1.0, 0.0, 0.09), (0.75, 40.0, 0.2), (0.7, 0.0, 0.1), (0.0, 0.0, 0.1)] {
            let mut w = Warmth::new(&g);
            // Near the point where ice takes over a planet, it creeps: go on until no place changes any more, and that for two rounds.
            let (mut still, mut rounds) = (0, 0);
            while still < 2 && rounds < 100 {
                let was = w.mean.clone();
                w.settle(&g, &e, &Belts::new(24.0, 14.0, 0.0), &under, Orbit::default(), solar, forcing, inner, 50);
                let most = w.mean.iter().zip(&was).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
                still = if most < 0.05 { still + 1 } else { 0 };
                rounds += 1;
                if rounds % 4 == 0 {
                    eprintln!("    after {rounds}: {:+.3} W/m2, some place changed by {most:.2} C", w.books[0] + w.books[1] - w.books[2]);
                }
            }
            let [light, inner, out] = w.books;
            let mean = w.bands::<48>(&g).0;
            eprintln!("sun {solar}: {light:.2} + {inner:.2} in, {out:.2} W/m2 out, {mean:.1} C after {rounds} rounds");
            assert!(still == 2, "never settles");
            assert!((light + inner - out).abs() < 0.02 + 1e-3 * out, "{light} + {inner} come in, {out} go out");
            assert!(w.mean.iter().all(|t| *t > -KELVIN), "colder than absolute zero");
        }
    }
    /// The solver once ran off to huge numbers where a system was all but singular, and handed them on. Seas cut into pockets do that, when
    /// water has to spread out from each and hardly any can leave. Without its safeguards all of these end up worse than they began.
    #[test]
    fn the_solver_never_makes_things_worse() {
        let g = Grid::new(4);
        let e = Edges::new(&g);
        for seed in [32, 39, 43, 46, 47, 62, 63] {
            let open: Vec<bool> = g.pos.iter().map(|p| fbm(*p * 3.0, seed, 3) > -0.1 + 0.05 * (seed % 5) as f32).collect();
            let mut t = Ties::spreading(&g, &e, 0.0);
            for i in (0..g.n).filter(|&i| open[i]) {
                let mut here = 0.0;
                for (k, _) in g.nb(i).iter().enumerate().filter(|(_, &j)| open[j as usize]) {
                    t.add(i, k, e.tie[i][k] * 1e-3);
                    here += e.tie[i][k] * 1e-3;
                }
                t.set_here(i, here);
            }
            let own = vec![1e-6; g.n];
            let rhs: Vec<f32> = (0..g.n).map(|i| if open[i] { t.here[i].max(1e-6) * 20.0 * fbm(g.pos[i] * 5.0, 9, 2) } else { 0.0 }).collect();
            let off = |x: &[f32]| (0..g.n).map(|i| {
                let from: f32 = g.nb(i).iter().zip(&t.near[i]).map(|(&j, w)| w * x[j as usize]).sum();
                ((rhs[i] + from) / (own[i] + t.here[i]) - x[i]).abs()
            }).fold(0f32, f32::max);
            let mut x = vec![0.0; g.n];
            let start = off(&x);
            solve(&g, &t, &own, &rhs, &mut x, 1e-3);
            assert!(x.iter().all(|x| x.is_finite()) && off(&x) <= start, "seed {seed}: {} off, {start} before", off(&x));
        }
    }
    /// The rims of an ice sheet melt only what fell on the same sheet, however warm they are, and the heat of it adds up to nothing. A sheet that hardly melts lets the rest break off.
    #[test]
    fn an_ice_sheet_melts_only_its_own_snow() {
        let g = Grid::new(4);
        let under: Vec<Under> = g.pos.iter().map(|p| Under { land: 1.0, sheet: if p.y.abs() > 0.85 { 0.8 } else { 0.0 }, snows: 0.3, rims: if p.y.abs() < 0.92 { [0.2; 3] } else { [0.0; 3] }, ..Default::default() }).collect();
        let sheet = sheets(&g, &under);
        assert_eq!((sheet.iter().filter(|&&s| s == u32::MAX).count() > g.n / 2, sheet.iter().filter(|&&s| s != u32::MAX).max()), (true, Some(&1)), "two sheets, one at each pole");
        // The north could melt a hundred times what falls there, the south a little.
        let heat = shared(&g, &under, &sheet, |i| if under[i].rims[0] == 0.0 { 0.0 } else if g.pos[i].y > 0.0 { -300.0 } else { -0.5 });
        for north in [true, false] {
            let cap = || (0..g.n).filter(|&i| sheet[i] != u32::MAX && (g.pos[i].y > 0.0) == north);
            let sum = |of: &dyn Fn(f32) -> f32| cap().map(|i| (of(heat[i]) * g.area[i]) as f64).sum::<f64>();
            let falls = cap().map(|i| (orbit::FREEZES * 0.3 * 0.8 * g.area[i]) as f64).sum::<f64>();
            let (net, given) = (sum(&|x| x) / falls, sum(&|x| x.max(0.0)) / falls);
            assert!(net.abs() < 1e-3, "north {north}: {net} of the heat of its snow is left over");
            assert!(if north { given > 0.3 && given <= 1.0 } else { given > 0.0 && given < 0.3 }, "north {north}: {given} of its snow melts");
        }
        assert!((0..g.n).all(|i| heat[i] < orbit::FREEZES * 0.3 * 0.8 * 1.001 && (sheet[i] != u32::MAX || heat[i] == 0.0)));
    }
    /// Rain gives back the heat that evaporation took, so a place with damp air next to a dry one is warmed by it.
    #[test]
    fn rain_brings_the_heat_that_evaporation_took() {
        let g = Grid::new(4);
        let e = Edges::new(&g);
        let c = Climate::new(0.0);
        let wet = |p: V3| p.x > 0.0;
        let run = |vapour: &dyn Fn(V3) -> f32| {
            let under: Vec<Under> = g.pos.iter().map(|&p| Under { vapour: vapour(p), ..Default::default() }).collect();
            let mut w = Warmth::new(&g);
            w.settle(&g, &e, &Belts::new(24.0, 14.0, 0.0), &under, c.orbit, c.solar, 0.0, 0.0, 100);
            w
        };
        let side = |w: &Warmth, on: bool| {
            let pick = || (0..g.n).filter(|&i| wet(g.pos[i]) == on);
            pick().map(|i| w.mean[i] * g.area[i]).sum::<f32>() / pick().map(|i| g.area[i]).sum::<f32>()
        };
        let (even, split) = (run(&|_| 0.025), run(&|p| if wet(p) { 0.04 } else { 0.01 }));
        // The sea on the damp side evaporates more than falls back on it, and the dry side gets the rest as rain.
        let warmer = |w: &Warmth| side(w, false) - side(w, true);
        assert!(warmer(&split) > warmer(&even) + 1.0, "{} {}", warmer(&split), warmer(&even));
        assert!((split.bands::<48>(&g).0 - even.bands::<48>(&g).0).abs() < 1.0, "moving heat about should hardly change the planet's mean");
    }
}
