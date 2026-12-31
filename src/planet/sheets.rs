//! Glaciers and ice sheets, today's and those at the height of an ice age.
//!
//! Ice lies where it lay before, and starts anew where summer no longer melts the snow of the winter. It piles up until it flows, and spreads over ground where no ice could form by itself,
//! for its top stands high, where it is cold. How its whiteness cools the air is left to the balance of heat. It ends where its rim melts as fast as ice arrives, or breaks
//! off into deep water. Its snow is taken out of the rivers, which get back what melts. Ice sheets settle within a tenth of a time step, so each step finds the balanced state.
//! Ice this thick flows over its own surface, not along the valleys below, so the great sheets crossed Hudson Bay and the Baltic.
use super::glaciers::{balance, degree_days, snow_share, YIELD};
use super::*;
use std::collections::VecDeque;

/// Ice presses the ground down, so only this share of it stands above where the ground was.
const STANDS: f32 = 0.7;
/// Air cools by this much per km upwards, C.
const LAPSE: f32 = 6.0;
/// Over ice that stands higher less snow falls, as over any high ground (see `water::CLIMB`): e times less where the climb makes it so many degrees colder, or 3.3% per degree. In a model of the last ice age it
/// was 5.3% for the height of the ice and 2.5% per degree for all together (Yamagishi et al. 2005).
const DRIES: f32 = LAPSE * water::CLIMB;
/// The rock below takes this long to give way or to come back, years: 3000 to 5000 around Hudson Bay and the Baltic (from memory).
const SINKS: f32 = 4000.0;
/// Water in ice, by volume.
pub(super) const ICY: f32 = 0.9;
/// Ice sheets end where water is deeper than this, km: those of the last ice age came to the edges of the shelves (from memory).
const GROUNDS: f32 = 0.5;
/// The warmth of open ground reaches so far over the ice beside it, km. In west Greenland the ice melts as that says up to 140 km from its edge, as far as stakes stand.
const REACHES: f32 = 300.0;
/// Old shields wear down so much slower than what other glaciers slide over. Fitted so that the ice sheet of North America wears the land down as fast as the real one did, by 27 to 46 m per million years.
const HARD: f32 = 0.65;
/// Points across a cell at the rim of a sheet, where the ice thins out to nothing.
const RIM: usize = 4;
/// Growth ends when a round changes less than this share of the ice there is.
const DONE: f32 = 0.01;
/// What a cell gains is worked out again only if the air above it has changed by more than this, C. Far from the rim little changes from round to round.
const CLOSE: f32 = 0.05;

/// Climate of a place without its ice: yearly mean (C), what the warmest month adds, how much warmer the northern summer half of the year is, and the rain and snow of
/// both halves, m a year.
#[derive(Clone, Copy, Default)]
pub(super) struct Weather {
    pub temp: f32,
    pub swing: f32,
    /// The same for a plain wave that bends as much around the warmest month, see `orbit::crest`.
    pub bends: f32,
    pub lean: f32,
    /// Height of the ground, km.
    pub high: f32,
    pub sea: bool,
    pub falls: [f32; 2],
    /// More snow than this cannot turn to ice, m of water a year.
    pub most: f32,
    /// On steep ground ice slides off before it is thicker than this, km.
    pub thickest: f32,
    /// Dust in rain and snow, g per ton.
    pub dust: f32,
    /// Silt from meltwater, which only the low rims of ice get, in the same measure.
    pub silt: f32,
}
impl Weather {
    /// The weather of the same ground a share `part` of the way towards another place.
    fn towards(&self, o: &Weather, part: f32) -> Weather {
        let mix = |a: f32, b: f32| lerp(a, b, part);
        Weather {
            temp: mix(self.temp, o.temp + LAPSE * (o.high - self.high)), swing: mix(self.swing, o.swing), bends: mix(self.bends, o.bends), lean: mix(self.lean, o.lean), falls: [0, 1].map(|k| mix(self.falls[k], o.falls[k])),
            dust: mix(self.dust, o.dust), silt: mix(self.silt, o.silt), ..*self
        }
    }
    /// Ice gained in a year that is `cold` degrees colder, or lost if negative, m of water.
    fn gain(&self, cold: f32, rim: bool) -> f32 {
        let t = self.temp - cold;
        let snow = 0.5 * (self.falls[0] * snow_share(t + self.lean) + self.falls[1] * snow_share(t - self.lean)) * (-cold / DRIES).exp();
        balance(snow, warm_days(t + self.swing - self.bends, self.bends), self.dust + if rim { self.silt } else { 0.0 })
    }
}
/// Degree-days from a table. A growing sheet asks for them so often that working them out anew took a tenth of a step.
fn warm_days(temp: f32, swing: f32) -> f32 {
    // From -70 to 40 C by half a degree and up to 80 C from the mean to the warmest month by one.
    const COLD: f32 = -70.0;
    const WARM: usize = 221;
    const WIDE: usize = 81;
    static ALL: LazyLock<Vec<f32>> = LazyLock::new(|| (0..WIDE * WARM).map(|k| degree_days(COLD + 0.5 * (k % WARM) as f32, (k / WARM) as f32)).collect());
    let (x, y) = ((2.0 * (temp - COLD)).clamp(0.0, WARM as f32 - 1.01), swing.clamp(0.0, WIDE as f32 - 1.01));
    let (col, row) = (x as u32, y as u32);
    let (p, q) = (x - col as f32, y - row as f32);
    let at = row as usize * WARM + col as usize;
    let near = &ALL[at..at + WARM + 2];
    lerp(lerp(near[0], near[1], p), lerp(near[WARM], near[WARM + 1], p), q)
}

#[derive(Clone, Default)]
pub(super) struct Sheets {
    /// Mean thickness, km, and ice that leaves each cell, km^3 of water a year.
    pub thick: Vec<f32>,
    pub flow: Vec<f32>,
    /// Snow that turns to ice in each cell, and ice that melts there beyond the snow that fell on it, m of water a year.
    pub gain: Vec<f32>,
    pub melt: Vec<f32>,
    /// All snow turned to ice, and all ice lost to melting and to the sea, km^3 of water a year.
    pub gained: f64,
    pub melted: f64,
    pub calved: f64,
}
impl Sheets {
    /// Rock ground off, km/Myr. It grows with sliding speed: about 0.1 mm/yr at 100 m/yr, and here `HARD` times that. Ice frozen to its bed hardly slides. `temp` is that on top of the ice. Its bed is warmer, as if the air reached down to
    /// it. That once held for the ice ages and not for the ice of today.
    pub fn grind(&self, i: usize, area: f32, temp: f32) -> f32 {
        if self.thick[i] < 0.01 {
            return 0.0;
        }
        let speed = self.flow[i] / (self.thick[i].max(0.1) * area.sqrt());
        HARD * speed.min(1.0) * smooth(-45.0, -8.0, temp + LAPSE * STANDS * self.thick[i])
    }
}

/// Ice of this thickness, km, lies so many km from its edge (Nye 1951).
fn thick(inward: f32) -> f32 {
    (2.0 * YIELD * inward.min(2000.0)).sqrt()
}
/// How far from the edge of the ice the parts of a rim cell lie, as shares of its width, from the outermost quarter of its ground to the innermost. `ends` has a bit for each neighbour without ice, in order around
/// the cell. Ice that ends on all sides is nowhere farther from its edge than half a cell. Each rim once counted as if it ended on one side only, so small patches stood too high, and the larger the cells the more
/// so: the sheets of an ice age covered twice as much on cells of 480 km as on 120.
fn within(ends: u8) -> &'static [f32; RIM] {
    static ALL: LazyLock<Vec<[f32; RIM]>> = LazyLock::new(|| {
        const FINE: i32 = 40;
        let side = |k: usize| (k as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
        (0..64u32).map(|ends| {
            let mut far = vec![];
            for (x, y) in (-FINE..=FINE).flat_map(|x| (-FINE..=FINE).map(move |y| (x, y))).map(|(x, y)| (0.6 * x as f32 / FINE as f32, 0.6 * y as f32 / FINE as f32)) {
                let to = |k: usize| { let (sin, cos) = side(k); 0.5 - x * cos - y * sin };
                if (0..6).all(|k| to(k) >= 0.0) {
                    far.push((0..6).filter(|k| ends >> k & 1 == 1).map(to).fold(1.0, f32::min));
                }
            }
            far.sort_unstable_by(f32::total_cmp);
            std::array::from_fn(|k| { let part = &far[k * far.len() / RIM..(k + 1) * far.len() / RIM]; part.iter().sum::<f32>() / part.len() as f32 })
        }).collect()
    });
    &ALL[ends as usize & 63]
}
struct Growth<'a, W> {
    g: &'a Grid,
    /// Weather is looked up when ice first comes near.
    look: W,
    weather: Vec<Option<Weather>>,
    on: Vec<bool>,
    /// The cells under ice.
    all: Vec<u32>,
    /// Distance to the edge of the ice, km.
    inward: Vec<f32>,
    into: Vec<f32>,
    flow: Vec<f32>,
    /// What snow adds to each cell or warmth takes from it, m of water a year.
    net: Vec<f32>,
    /// On which sides each cell had no ice beside it, and how much its height cooled the air, when that was worked out.
    seen: Vec<(u8, f32)>,
    /// Cells that have lost their ice.
    lost: Vec<bool>,
    /// How far the ground has sunk, km, if it had no time yet to come to rest.
    sunk: Option<&'a mut Vec<f32>>,
}
impl<W: Fn(usize) -> Weather> Growth<'_, W> {
    /// The sides on which a cell has no ice beside it, a bit for each. A pentagon has five.
    fn ends(&self, i: usize) -> u8 {
        self.g.nb(i).iter().enumerate().fold(0, |ends, (k, &j)| ends | (!self.on[j as usize] as u8) << k)
    }
    /// Ice that a cell gains in a year, m of water. At the rim of a sheet the ice thins out to nothing within
    /// the cell, towards the sides where it `ends`. It never takes more than there is, not by a rounding error either: a river with a hair less than no water once ran into a hollow and crashed.
    fn gain(&mut self, i: usize, ends: u8) -> f32 {
        let (look, inward, dx, low) = (&self.look, self.inward[i], self.g.dx, self.low(i, ends));
        let w = *self.weather[i].get_or_insert_with(|| look(i));
        let at = |w: &Weather, inward: f32| w.gain(LAPSE * (STANDS * thick(inward).min(w.thickest) - low), ends != 0);
        if ends == 0 {
            return at(&w, inward).min(w.most);
        }
        // The outer parts of a sheet melt as the open ground beside it is warm: on ice, melting itself holds the air near freezing, see `glaciers::tests::ice_melts_as_the_land_beside_it_is_warm`. When ice melted
        // only as the middle of its own cell is warm, no ice age ended, and sheets grew the larger the wider their cells.
        let (mut out, mut sides) = (w, 0.0);
        for (_, &j) in self.g.nb(i).iter().enumerate().filter(|(k, _)| ends >> k & 1 == 1) {
            // Open sea stays as cool as the ice.
            let o = self.weather[j as usize].get_or_insert_with(|| look(j as usize));
            if !o.sea {
                sides += 1.0;
                out = out.towards(o, 1.0 / sides);
            }
        }
        // The edge lies halfway between the two cells, and so do the warmth of the year and what falls. Only the seasons change at the edge itself. When all was taken from the middle of the next cell, ice covered a quarter
        // less on cells of 480 km than on those of 120.
        let edge = w.towards(&out, 0.5);
        let out = Weather { temp: edge.temp, falls: edge.falls, dust: edge.dust, silt: edge.silt, ..out };
        let part = sides / ends.count_ones() as f32;
        let near = |far: f32| (-(far * dx / REACHES).powi(2)).exp();
        (within(ends).iter().map(|far| at(&w.towards(&out, part * near(*far)), far * dx)).sum::<f32>() / RIM as f32).min(w.most)
    }
    /// Mean thickness of the ice in a cell, km.
    fn deep(&self, i: usize, ends: u8) -> f32 {
        if ends != 0 { within(ends).iter().map(|far| thick(far * self.g.dx)).sum::<f32>() / RIM as f32 } else { thick(self.inward[i]) }.min(self.weather[i].map_or(f32::MAX, |w| w.thickest))
    }
    /// How much lower the ground lies than it would come to rest under the ice above it, km.
    fn low(&self, i: usize, ends: u8) -> f32 {
        self.sunk.as_ref().map_or(0.0, |s| s[i] - (1.0 - STANDS) * self.deep(i, ends))
    }
    /// Water that covers a cell 1 m deep, km^3.
    fn size(&self, i: usize) -> f32 {
        1e-3 * self.g.area[i]
    }
    fn rim(&self, i: usize) -> bool {
        self.inward[i] <= 0.5 * self.g.dx
    }
    /// How far from the edge of its sheet each cell lies.
    fn measure(&mut self) {
        let g = self.g;
        self.all.iter().for_each(|&i| self.inward[i as usize] = f32::MAX);
        // Cells lie nearly evenly, so going from ring to ring few have to be looked at twice.
        let mut next: VecDeque<u32> = self.all.iter().copied().filter(|&i| g.nb(i as usize).iter().any(|&j| !self.on[j as usize])).collect();
        next.iter().for_each(|&i| self.inward[i as usize] = 0.5 * g.dx);
        while let Some(i) = next.pop_front() {
            let i = i as usize;
            for (k, &j) in g.nb(i).iter().enumerate() {
                let far = self.inward[i] + g.dist[i][k];
                if self.on[j as usize] && far < self.inward[j as usize] {
                    self.inward[j as usize] = far;
                    next.push_back(j);
                }
            }
        }
    }
    /// Let snow gather and flow from the middle out to the rim.
    fn run(&mut self) {
        let g = self.g;
        self.all.sort_unstable_by(|&a, &b| self.inward[b as usize].total_cmp(&self.inward[a as usize]).then(a.cmp(&b)));
        self.all.iter().for_each(|&i| self.into[i as usize] = 0.0);
        for k in 0..self.all.len() {
            let i = self.all[k] as usize;
            let ends = self.ends(i);
            let cold = if ends != 0 { 0.0 } else { LAPSE * STANDS * thick(self.inward[i]) } - LAPSE * self.low(i, ends);
            if self.seen[i].0 != ends || (self.seen[i].1 - cold).abs() > CLOSE {
                (self.net[i], self.seen[i]) = (self.gain(i, ends), (ends, cold));
            }
            self.flow[i] = (self.into[i] + self.net[i] * self.size(i)).max(0.0);
            let out = |j: &&u32| self.on[**j as usize] && self.inward[**j as usize] < self.inward[i];
            let ways = g.nb(i).iter().filter(out).count() as f32;
            g.nb(i).iter().filter(out).for_each(|&j| self.into[j as usize] += self.flow[i] / ways);
        }
    }
    /// Cover the cells beyond the rim to which more ice comes than melts there, and pass on what is left. `floats` tells where the water is too deep for ice. The ice
    /// behind grows thicker by this, and so gains more, which counts from the next round on.
    fn spread(&mut self, floats: impl Fn(usize) -> bool) -> usize {
        let g = self.g;
        let before = self.all.len();
        let mut front: Vec<u32> = self.all.iter().copied().filter(|&i| self.rim(i as usize)).collect();
        while !front.is_empty() {
            // Where ice goes and how much.
            let mut push: Vec<(u32, f32)> = vec![];
            for &i in &front {
                let i = i as usize;
                let ways = g.nb(i).iter().filter(|&&j| !self.on[j as usize]);
                let part = self.flow[i] / ways.clone().count().max(1) as f32;
                push.extend(ways.map(|&j| (j, part)));
            }
            push.sort_unstable_by_key(|p| p.0);
            front.clear();
            // The front moves on as a whole, so each new cell will have the others beside it.
            let next = |me: &Self, j: u32| me.on[j as usize] || push.binary_search_by_key(&j, |p| p.0).is_ok();
            for p in push.chunk_by(|a, b| a.0 == b.0) {
                let j = p[0].0 as usize;
                let comes: f32 = p.iter().map(|p| p.1).sum();
                if comes > 0.0 && !floats(j) {
                    let ends = g.nb(j).iter().enumerate().fold(0, |ends, (k, &n)| ends | (!next(self, n) as u8) << k);
                    let rest = comes + self.gain(j, ends) * self.size(j);
                    if rest > 0.0 {
                        self.flow[j] = rest;
                        front.push(j as u32);
                    }
                }
            }
            front.iter().for_each(|&j| self.on[j as usize] = true);
            self.all.extend(&front);
        }
        self.all.len() - before
    }
    /// Take away the rim where all the ice that comes melts. Where it has gone once and was covered again it stays: such cells come and go for ever, since the ice behind them is higher with them than without.
    fn retreat(&mut self) -> usize {
        let gone: Vec<usize> = self.all.iter().map(|&i| i as usize).filter(|&i| self.rim(i) && self.flow[i] <= 0.0 && !self.lost[i]).collect();
        gone.iter().for_each(|&i| (self.on[i], self.inward[i], self.lost[i]) = (false, f32::MAX, true));
        self.all.retain(|&i| self.on[i as usize]);
        gone.len()
    }
}

/// Let ice shrink or grow from where it `was` until it does neither. `floor` is the depth of the water that it would have to push away, km, and 0 or less on land.
pub(super) fn grow(g: &Grid, floor: impl Fn(usize) -> f32 + Sync, weather: impl Fn(usize) -> Weather + Sync, was: impl Fn(usize) -> bool + Sync) -> Sheets {
    let n = g.n;
    let floats = |i: usize| floor(i) > GROUNDS;
    let all: Vec<u32> = (0..n as u32).into_par_iter().with_min_len(1024).filter(|&i| was(i as usize) || floor(i as usize) <= 0.0 && weather(i as usize).gain(0.0, false) > 0.0).collect();
    let mut on = vec![false; n];
    all.iter().for_each(|&i| on[i as usize] = true);
    let mut s = Growth { g, look: weather, weather: vec![None; n], on, all, inward: vec![f32::MAX; n], into: vec![0.0; n], flow: vec![0.0; n], net: vec![0.0; n], seen: vec![(0, f32::MAX); n], lost: vec![false; n], sunk: None };
    loop {
        s.measure();
        s.run();
        // The rim goes ring by ring, since the ice behind it is lower once it has gone.
        let new = s.retreat() + s.spread(floats);
        if new as f32 <= DONE * s.all.len() as f32 {
            // The last cells to be covered have not been looked at yet.
            s.measure();
            s.run();
            break;
        }
    }
    s.sheets(floats)
}
/// Let ice flow and melt for so many `years` from where it lay (`was`). `part` tells for each cell beyond the edge how much of the ice that it takes to cover it has come, and for each at the edge how much is left.
///
/// When the edge of a sheet moves out by a step, the slope behind it keeps its shape, so the sheet grows by a slice as thick as its middle. The edge so moves by what is left over in a year, or missing, over the
/// thickness in the middle (Weertman 1961, Oerlemans 1981). A sheet needs tens of thousands of years to spread over a continent, and the orbit does not wait for it.
pub(super) fn creep(g: &Grid, floor: impl Fn(usize) -> f32 + Sync, weather: impl Fn(usize) -> Weather + Sync, was: impl Fn(usize) -> bool + Sync, part: &mut Vec<f32>, sunk: &mut Vec<f32>, years: f32) -> Sheets {
    let n = g.n;
    let floats = |i: usize| floor(i) > GROUNDS;
    // Ice that no longer reaches the ground breaks up at once.
    let on: Vec<bool> = (0..n).into_par_iter().with_min_len(1024).map(|i| was(i) && !floats(i)).collect();
    if part.len() != n {
        *part = on.iter().map(|&on| on as u8 as f32).collect();
    }
    // Where snow outlasts the summer without a sheet near by.
    let low = std::mem::replace(sunk, vec![0.0; n]);
    if low.len() == n {
        *sunk = low;
    } else {
        // Ice of unknown age has pressed its ground down for long.
        *sunk = vec![f32::NAN; n];
    }
    // What is known of the weather is not asked for again. A cell counts as looked at only once ice comes near, see `deep`.
    let known: Vec<Option<Weather>> = (0..n).into_par_iter().with_min_len(1024).map(|i| (floor(i) <= 0.0).then(|| weather(i))).collect();
    let snowy: Vec<u32> = (0..n as u32).into_par_iter().with_min_len(1024).filter(|&i| known[i as usize].is_some_and(|w| w.gain(0.0, false) > 0.0)).collect();
    let weather = |i: usize| known[i].unwrap_or_else(|| weather(i));
    let all = (0..n as u32).filter(|&i| on[i as usize]).collect();
    let mut s = Growth { g, look: weather, weather: vec![None; n], on, all, inward: vec![f32::MAX; n], into: vec![0.0; n], flow: vec![0.0; n], net: vec![0.0; n], seen: vec![(0, f32::MAX); n], lost: vec![false; n], sunk: Some(sunk) };
    // An edge crosses some 100 km in a thousand years at most.
    let rounds = (years / 1000.0 * 100.0 / g.dx).ceil().max(1.0);
    let time = years / rounds;
    let mut middle = vec![0f32; n];
    for _ in 0..rounds as usize {
        s.measure();
        s.sink(time);
        s.owe(&mut middle);
        let mut push: Vec<(u32, f32, f32)> = snowy.iter().filter(|&&i| !s.on[i as usize]).map(|&i| (i, 0.0, thick(0.5 * g.dx))).collect();
        for &i in &s.all {
            let i = i as usize;
            if !s.rim(i) {
                continue;
            }
            let ways = || g.nb(i).iter().copied().filter(|&j| !s.on[j as usize]);
            let share = s.flow[i] / ways().count().max(1) as f32;
            if share > 0.0 {
                push.extend(ways().map(|j| (j, share, middle[i])));
            }
            part[i] = (part[i] + s.flow[i] * time / (g.area[i] * middle[i] * ICY)).min(1.0);
        }
        push.sort_unstable_by_key(|p| p.0);
        let gone: Vec<usize> = s.all.iter().map(|&i| i as usize).filter(|&i| part[i] <= 0.0).collect();
        let mut new = vec![];
        for p in push.chunk_by(|a, b| a.0 == b.0) {
            let j = p[0].0 as usize;
            if floats(j) {
                part[j] = 0.0;
                continue;
            }
            let next = |j: u32| s.on[j as usize] || push.binary_search_by_key(&j, |p| p.0).is_ok();
            let ends = g.nb(j).iter().enumerate().fold(0, |ends, (k, &n)| ends | (!next(n) as u8) << k);
            let rest = p.iter().map(|p| p.1).sum::<f32>() + s.gain(j, ends) * s.size(j);
            part[j] = (part[j] + rest * time / (g.area[j] * p.iter().map(|p| p.2).fold(0.0, f32::max) * ICY)).max(0.0);
            if part[j] >= 1.0 {
                part[j] = 1.0;
                new.push(j as u32);
            }
        }
        for &i in &gone {
            (s.on[i], s.inward[i], part[i]) = (false, f32::MAX, 0.0);
        }
        new.iter().for_each(|&j| s.on[j as usize] = true);
        s.all.retain(|&i| s.on[i as usize]);
        s.all.extend(new);
    }
    // A heap that is no longer fed melts.
    for i in 0..n {
        if part[i] > 0.0 && !s.on[i] && !g.nb(i).iter().any(|&j| s.on[j as usize]) && snowy.binary_search(&(i as u32)).is_err() {
            part[i] = 0.0;
        }
    }
    s.measure();
    s.run();
    s.sheets(floats)
}
impl<W: Fn(usize) -> Weather> Growth<'_, W> {
    /// Gather snow from the middle out to the rim like `run`, but let what more could melt than there is pass on too, so that each rim cell knows what its whole slope gains or loses in a year. `middle` is the
    /// thickness of the ice where that slope begins, km.
    fn owe(&mut self, middle: &mut [f32]) {
        self.run();
        let g = self.g;
        self.all.iter().for_each(|&i| (self.into[i as usize], middle[i as usize]) = (0.0, 0.0));
        for k in 0..self.all.len() {
            let i = self.all[k] as usize;
            self.flow[i] = self.into[i] + self.net[i] * self.size(i);
            middle[i] = middle[i].max(thick(self.inward[i]).min(self.weather[i].map_or(f32::MAX, |w| w.thickest)));
            let out = |j: &&u32| self.on[**j as usize] && self.inward[**j as usize] < self.inward[i];
            let ways = g.nb(i).iter().filter(out).count() as f32;
            for &j in g.nb(i).iter().filter(out) {
                self.into[j as usize] += self.flow[i] / ways;
                middle[j as usize] = middle[j as usize].max(middle[i]);
            }
        }
    }
    /// Let the ground sink or rise for so many `years` towards where it would come to rest.
    fn sink(&mut self, years: f32) {
        let Some(sunk) = self.sunk.take() else { return };
        let rest: Vec<f32> = (0..self.g.n).map(|i| if self.on[i] { (1.0 - STANDS) * self.deep(i, self.ends(i)) } else { 0.0 }).collect();
        let part = 1.0 - (-years / (SINKS)).exp();
        sunk.iter_mut().zip(&rest).for_each(|(s, rest)| *s = if s.is_nan() { *rest } else { *s + (rest - *s) * part });
        self.sunk = Some(sunk);
    }
    /// What there is now.
    fn sheets(self, floats: impl Fn(usize) -> bool) -> Sheets {
    let (g, n) = (self.g, self.g.n);
    let s = self;
    let mut all = Sheets { thick: vec![0.0; n], gain: vec![0.0; n], melt: vec![0.0; n], ..Default::default() };
    for &i in &s.all {
        let i = i as usize;
        all.thick[i] = if s.rim(i) { within(s.ends(i)).iter().map(|far| thick(far * g.dx)).sum::<f32>() / RIM as f32 } else { thick(s.inward[i]) }.min(s.weather[i].map_or(f32::MAX, |w| w.thickest));
        all.gain[i] = s.net[i].max(0.0);
        let gain = all.gain[i] * s.size(i);
        let melt = s.into[i] + gain - s.flow[i];
        all.gained += gain as f64;
        (all.melt[i], all.melted) = (all.melt[i] + melt / s.size(i), all.melted + melt as f64);
        // Over the rim it goes to land where it melts, or into the sea.
        if s.rim(i) && s.flow[i] > 0.0 {
            let ways = || g.nb(i).iter().map(|&j| j as usize).filter(|&j| !s.on[j]);
            let part = s.flow[i] / ways().count() as f32;
            for j in ways() {
                if floats(j) {
                    all.calved += part as f64;
                } else {
                    all.melt[j] += part / s.size(j);
                    all.melted += part as f64;
                }
            }
        }
    }
    all.flow = s.flow;
    all
    }
}

impl Sim {
    /// The climate of a place without its ice, where `runoff` is left of the rain and snow, m a year: what the air takes back never turns to ice.
    fn weather_left(&self, i: usize, runoff: &[f32]) -> Weather {
        let stays = runoff[i] / self.precip[i].max(1e-6);
        let w = self.weather(i);
        Weather { falls: w.falls.map(|x| x * stays), most: runoff[i], ..w }
    }
    /// The ice that lies in balance with the average climate. It takes its snow out of the water that is left for the rivers, `runoff`. Shelves are left to the ice ages.
    pub(super) fn ice_today(&self, runoff: &[f32]) -> Sheets {
        grow(&self.g, |i| if self.sea[i] { f32::MAX } else { 0.0 }, |i| self.weather_left(i, runoff), |i| !self.sea[i] && self.ice[i] > 0.05)
    }
    /// What becomes of the ice there is within so many `years`, see `creep`. `floor` is the depth of the water that it would have to push away, km, and 0 or less on land.
    pub(super) fn ice_after(&self, years: f32, runoff: &[f32], floor: impl Fn(usize) -> f32 + Sync, part: &mut Vec<f32>, sunk: &mut Vec<f32>) -> Sheets {
        creep(&self.g, floor, |i| self.weather_left(i, runoff), |i| self.ice[i] > 0.05, part, sunk, years)
    }
    /// Shares of the ice in a cell whose top stands at the heights `heat::RIMS`.
    pub(super) fn rims(&self, i: usize) -> [f32; 3] {
        let mut shares = [0.0; 3];
        if self.ice[i] <= 0.05 {
            return shares;
        }
        let ends = self.g.nb(i).iter().enumerate().fold(0u8, |ends, (k, &j)| ends | ((self.ice[j as usize] <= 0.05) as u8) << k);
        let tall = if ends == 0 { [1.0; RIM] } else { within(ends).map(|far| thick(far * self.g.dx)) };
        let scale = self.ice[i] * RIM as f32 / tall.iter().sum::<f32>();
        for tall in tall {
            let top = (self.z[i] - self.sea_level).max(0.0) + STANDS * tall * scale;
            if let Some(k) = [0.5, 1.0, 2.0].iter().position(|&x| top < x) {
                shares[k] += 1.0 / RIM as f32;
            }
        }
        shares
    }
    /// Steepest way down from a cell, km per km.
    fn steep(&self, i: usize) -> f32 {
        let g = &self.g;
        g.nb(i).iter().enumerate().map(|(k, &j)| (self.z[i] - self.z[j as usize].max(self.sea_level)) / g.dist[i][k]).fold(0.0, f32::max)
    }
    /// The climate of a place as it would be if its ice were gone.
    pub(super) fn weather(&self, i: usize) -> Weather {
        // The temperature is that on top of the ice there is now.
        let up = if self.sea[i] { 0.0 } else { LAPSE * STANDS * self.ice[i] };
        let [a, b] = [0, 1].map(|k| self.seasons[k].rain[i]);
        let falls = self.precip[i] * (up / DRIES).exp();
        let near = self.blend[i].0[0] as usize;
        // In the ice ages less falls than the seasons say.
        let part = falls / (0.5 * (a + b)).max(1e-9);
        let year = self.year(i);
        let [wide, bends] = orbit::crest(year);
        // As `lean` says, but the year is known already.
        let lean = winds::HALF_YEAR * self.swing[i] * year[0] / wide.max(1e-6);
        let bends = if wide > 1e-3 { self.swing[i] * bends / wide } else { self.swing[i] };
        Weather { temp: self.temp[i] + up, swing: self.swing[i], bends, high: (self.z[i] - self.sea_level).max(0.0), sea: self.sea[i], lean, falls: [a * part, b * part], most: f32::MAX, thickest: YIELD / self.steep(i).max(1e-6), dust: self.air.dust[near] / falls.max(0.01), silt: self.air.silt.get(near).copied().unwrap_or(0.0) / falls.max(0.01) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table must say what the formula says.
    #[test]
    fn warm_days_come_from_the_table_as_from_the_formula() {
        for k in 0..2000 {
            let (temp, swing) = (-60.0 + (k * 37 % 950) as f32 * 0.1, (k * 53 % 400) as f32 * 0.1);
            let (a, b) = (warm_days(temp, swing), degree_days(temp, swing));
            assert!((a - b).abs() < 8.0 + 0.01 * b, "{a} warm days instead of {b} at {temp} C and {swing} C to the warmest month");
        }
    }
    /// Ice with hardly any melting covers an island up to deep water, takes in as much snow as it lets go, and stands as high as the theory of Nye says. Where the island is
    /// warm, no ice begins.
    #[test]
    fn a_sheet_fills_its_island_and_lets_go_what_it_gains() {
        let g = Grid::new(5);
        let far: Vec<f32> = g.pos.iter().map(|p| p.dot(V3::from_lat_lon(70.0, 0.0)).clamp(-1.0, 1.0).acos() * R_EARTH).collect();
        // Land, then a shelf 100 m deep, then the deep sea.
        let floor = |i: usize| if far[i] < 1200.0 { 0.0 } else if far[i] < 1600.0 { 0.1 } else { 3.0 };
        let at = |temp: f32| grow(&g, floor, |i| Weather { temp: if far[i] < 600.0 { temp } else { temp + 5.0 }, swing: 10.0, bends: 10.0, high: 0.0, sea: false, lean: 6.0, falls: [0.5, 0.5], most: f32::MAX, thickest: f32::MAX, dust: 0.0, silt: 0.0 }, |_| false);
        let cold = at(-15.0);
        let on = |i: usize| cold.thick[i] > 0.0;
        assert!((0..g.n).all(|i| on(i) == (floor(i) < 1.0)), "the ice should end at deep water");
        let top = cold.thick.iter().fold(0f32, |a, &b| a.max(b));
        assert!((top / thick(1600.0) - 1.0).abs() < 0.1, "{top} km thick");
        // At -15 C and less nothing melts for long, so what falls on the whole sheet leaves over its rim. Its top is some 12 C colder, and a third less snow reaches it.
        let rim: f32 = (0..g.n).filter(|&i| on(i) && g.nb(i).iter().any(|&j| !on(j as usize))).map(|i| cold.flow[i]).sum();
        let snow: f32 = (0..g.n).filter(|&i| on(i)).map(|i| 0.5e-3 * g.area[i]).sum();
        let falls = cold.gained as f32;
        assert!((0.5..0.85).contains(&(falls / snow)) && (rim / falls - 1.0).abs() < 0.1, "{rim} km3 a year leave the ice, {falls} fall on it, and {snow} would without it");
        assert!(at(12.0).thick.iter().all(|&x| x == 0.0), "ice on a warm island");
        // Where it is a little too warm around the middle for ice to form, it comes from there.
        let mild = at(-13.0);
        let reach = (0..g.n).filter(|&i| mild.thick[i] > 0.0).map(|i| far[i]).fold(0.0, f32::max);
        eprintln!("the ice of the colder middle reaches {reach:.0} km out");
        assert!(reach > 900.0, "the ice of the colder middle reaches only {reach:.0} km out");
    }
    /// An island 1200 km from its middle to the coast, in the deep sea, with ice on it where `was` says so. It holds ice `thickest` km thick at most.
    fn island(level: u32, thickest: f32, temp: impl Fn(f32) -> f32 + Sync, was: impl Fn(f32) -> bool + Sync) -> (Grid, Vec<f32>, Sheets) {
        let g = Grid::new(level);
        let far: Vec<f32> = g.pos.iter().map(|p| p.dot(V3::from_lat_lon(70.0, 0.0)).clamp(-1.0, 1.0).acos() * R_EARTH).collect();
        let weather = |i: usize| Weather { temp: temp(far[i]), swing: 10.0, bends: 10.0, high: 0.0, sea: false, lean: 6.0, falls: [0.5, 0.5], most: 0.4, thickest, dust: 0.0, silt: 0.0 };
        let sheets = grow(&g, |i| if far[i] < 1200.0 { 0.0 } else { 3.0 }, weather, |i| far[i] < 1200.0 && was(far[i]));
        (g, far, sheets)
    }
    /// Snow on glaciers once ran off as if it were rain. All that turns to ice must melt or break off, and rivers must neither lose nor win water by it.
    #[test]
    fn ice_gives_back_all_its_snow() {
        for level in [4, 5] {
            // Cold to the coast; warm around a cold middle, so that all of it melts on land; and hot lowlands.
            for (k, warmer) in [0.0, 14.0, 22.0].into_iter().enumerate() {
                let (g, far, s) = island(level, f32::MAX, |far| -16.0 + if far > 600.0 { warmer } else { 0.0 }, |_| false);
                assert!(s.gained > 100.0 && ((s.melted + s.calved) / s.gained - 1.0).abs() < 1e-4, "{:.0} km3 a year turn to ice, {:.0} melt and {:.0} break off", s.gained, s.melted, s.calved);
                let all = |v: &[f32]| v.iter().zip(&g.area).map(|(x, a)| (x * 1e-3 * a) as f64).sum::<f64>();
                assert!((all(&s.gain) / s.gained - 1.0).abs() < 1e-4 && (all(&s.melt) - s.melted).abs() < 1e-4 * s.gained, "the map says otherwise than the sums");
                assert!(s.gain.iter().all(|&x| (0.0..=0.4).contains(&x)) && s.melt.iter().all(|&x| x >= 0.0), "more ice than snow fell");
                assert!((0..g.n).all(|i| far[i] < 1200.0 || s.thick[i] + s.gain[i] + s.melt[i] == 0.0), "ice on the deep sea");
                match k {
                    0 => assert!(s.melted < 0.05 * s.gained, "{:.0} of {:.0} km3 melt in the cold", s.melted, s.gained),
                    _ => assert!(s.calved == 0.0, "ice reaches the sea through warm land"),
                }
            }
        }
    }
    /// A sheet stands high in cold air, so it lasts where the bare ground is too warm for a new one. Where it is warmer still it goes. On steep ground it never gets that high.
    #[test]
    fn ice_lasts_where_none_would_begin() {
        let covered = |temp: f32, was: bool| { let (g, _, s) = island(5, f32::MAX, |_| temp, |_| was); (0..g.n).filter(|&i| s.thick[i] > 0.0).map(|i| g.area[i] / 1e6).sum::<f32>() };
        let old: Vec<(f32, f32, f32)> = (0..16).map(|k| -12.0 + k as f32).map(|t| (t, covered(t, false), covered(t, true))).collect();
        eprintln!("million km2 of ice that began anew, and that had been there: {old:.1?}");
        assert!(old.iter().all(|x| x.2 >= x.1), "old ice covers less than new: {old:.1?}");
        assert!(old.iter().filter(|x| x.1 == 0.0 && x.2 > 3.0).count() >= 2, "ice does not last at its height: {old:.1?}");
        assert!(old.last().unwrap().2 == 0.0, "ice that never goes: {old:.1?}");
        let (_, _, steep) = island(5, 0.1, |_| -6.0, |_| true);
        let (_, _, cold) = island(5, 0.1, |_| -16.0, |_| true);
        assert!(steep.gained == 0.0 && cold.gained > 100.0 && cold.thick.iter().all(|&x| x <= 0.1), "steep ground holds {:.0} and {:.0} km3 a year", steep.gained, cold.gained);
    }
    /// Ice on land around the pole that reaches `coast` km from it, in a climate that warms by 0.8 C with every 100 km. It has an old sheet as large as itself or none.
    fn polar(level: u32, coast: f32, pole: f32, old: bool, dust: f32) -> f32 {
        let g = Grid::new(level);
        let far: Vec<f32> = g.pos.iter().map(|p| p.dot(V3::from_lat_lon(70.0, 0.0)).clamp(-1.0, 1.0).acos() * R_EARTH).collect();
        let s = grow(&g, |i| if far[i] < coast { 0.0 } else { 3.0 }, |i| Weather { temp: pole + 0.008 * far[i], swing: 14.0, bends: 14.0, high: 0.0, sea: false, lean: 9.0, falls: [0.5, 0.3], most: f32::MAX, thickest: f32::MAX, dust, silt: 0.0 }, |i| old && far[i] < coast);
        (0..g.n).filter(|&i| s.thick[i] > 0.0).map(|i| g.area[i] / 1e6).sum()
    }
    /// Every rim once counted as if it ended on one side only. Small patches then stood too high, and the more so the larger the cells.
    #[test]
    fn ice_covers_as_much_on_cells_of_any_size() {
        for coast in [3000.0, 900.0] {
            let on = [4, 5, 6].map(|level| (0..7).map(|k| polar(level, coast, -26.0 + 2.0 * k as f32, true, 0.0)).collect::<Vec<f32>>());
            eprintln!("land to {coast} km, million km2 of ice on cells of 480, 240 and 120 km as it warms by 2 C at a time: {on:.1?}");
            let all = on.each_ref().map(|v| v.iter().sum::<f32>());
            assert!((0..2).all(|k| (all[k] / all[2] - 1.0).abs() < 0.15), "ice covers {all:.1?} million km2 in all on cells of 480, 240 and 120 km");
        }
    }
}
