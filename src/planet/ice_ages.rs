//! The ice ages: what the planet goes through while its orbit swings.
//!
//! The tilt of the axis and the path around the Sun swing many times within a step, and ice comes and goes with them. A step works out the average climate, and beside it the planet walks on through its swings,
//! `TICK` by tick: five thousand years with each step, under the orbit of that time. A tick swaps in the ice, sea, plants and warmth that the last one left, and the same functions as always work out heat, plants,
//! dust and ice. Nothing in them knows of ice ages. Whether there are any, how cold they get, how far the sea falls and where the ice goes all follow from the planet itself. A step sees only one moment of
//! its swings, but the ice changes slowly, and over the steps every moment has its turn.
//!
//! Only the water cycle is too slow to go through twice on all cells. It runs on the coarse grid instead, for the average climate and for the tick, and what falls less there falls less everywhere around. So an ice
//! sheet takes the snow out of the air for the lands behind it, as any mountains do.
use super::orbit::Orbit;
use super::sheets::Sheets;
use super::winds::Belts;
use super::*;

/// What a degree of cooling takes from the logarithm of all greenhouse gases, counted as CO2. A sea 2.5 C colder takes up 44 of 277 ppm of CO2 (Khatiwala et al. 2019), and the sea cools 0.8 times as much as
/// all air at sea level: 0.055. Methane and nitrous oxide fall with the cold too, from 280 and 189 ppm of CO2 to what 280 and 165 would do (ice cores), when that air was 4.7 C colder: 0.031.
/// It is not all that CO2 fell by. Iron in dust fed plankton, which took another 26 ppm, and the rest is not settled. Once all of it was laid to the cold. Then the gases fell just enough to cool the planet as much
/// again as it had cooled, and nothing held it: with a tenth more the map of today's Earth froze to the equator.
pub(super) const GASES: f32 = 0.055 + 0.031;
/// Water in ice, by volume.
const WATER: f64 = 0.9;
/// So many thousand years pass there with every step.
const TICK: f64 = 5.0;

/// What differs from the average climate, as the last tick left it.
#[derive(Clone, Default)]
pub struct IceAges {
    /// Ice on land and on shallow sea floor, km.
    pub ice: Vec<f32>,
    /// Yearly mean at the top of ice and ground, C, and what the warmest month adds.
    pub temp: Vec<f32>,
    pub swing: Vec<f32>,
    /// Rain and snow, m a year.
    pub precip: Vec<f32>,
    /// How many times the average rain falls, on the coarse grid.
    pub(super) wet: Vec<f32>,
    /// The water cycle on the coarse grid, on average and now.
    pub(super) rains: [Rains; 2],
    pub cover: Vec<Cover>,
    pub sea: Vec<bool>,
    pub air: heat::Warmth,
    /// Height of the sea on the map, km.
    pub sea_level: f32,
    /// How much warmer the planet is than the average climate says, C.
    pub warmer: f32,
    /// The same as a mean over the last swings of the orbit, and how many ticks went into it.
    pub(super) usual: f32,
    pub(super) ticks: f32,
    /// Where the orbit is in its swings, thousand years from today, and how much of its ice each cell at the edge of a sheet has, see `sheets::creep`.
    pub clock: f64,
    pub(super) part: Vec<f32>,
    /// How far the ground has sunk under the ice, km.
    pub(super) sunk: Vec<f32>,
    /// The ice of this step and how it moves.
    pub(super) sheets: Sheets,
}
crate::fields!(IceAges { ice, temp, swing, precip, wet, rains, cover, sea, air, sea_level, warmer, usual, ticks, clock, part, sunk } leave { sheets });

/// A water cycle on the coarse grid, in the halves of the year around northern midsummer and midwinter.
#[derive(Clone, Default)]
pub struct Rains {
    /// Vapour in the air, m, and the pressure that drives the winds, see `winds::driven`.
    vapour: [Vec<f32>; 2],
    press: [Vec<f32>; 2],
    /// How warm the air was then, C.
    warm: [Vec<f32>; 2],
    /// Rain, and what the air could take up, m a year.
    rain: [Vec<f32>; 2],
    need: [Vec<f32>; 2],
}
crate::fields!(Rains { vapour, press, warm, rain, need });

/// Rounds in which the warmth of a tick settles. Each takes away five sixths of what is left, and the next tick goes on from there.
const ROUNDS: usize = 4;
/// Ticks after which the mean over the swings forgets, two hundred thousand years: as long as rocks take to bring the CO2 of the air back to where volcanoes and weather balance.
const FORGETS: f32 = 40.0;
impl IceAges {
    /// By how much the logarithm of the greenhouse gases differs from its mean over the swings, which is the CO2 of the planet at large. Colder seas take gas up and warmer ones give it back, so what they take in the
    /// cold ends of the swings must come back in the warm ones. It was once counted from the climate without the ice of the ice ages. Then the seas only ever took gas up, warm spells had 230 ppm and not 280, and no
    /// ice age ended.
    pub(super) fn gases(&self) -> f32 {
        GASES * (self.warmer - self.usual)
    }
}

impl Sim {
    /// Work out the winds and rain of both halves of the year on the coarse grid, by the rules of `climate_step`. `lean` is how much warmer the northern summer half is, and in `rounds` the vapour finds its new
    /// balance.
    fn rains(&self, r: &mut Rains, lean: &[f32], gmst: f32, rounds: usize) {
        let cg = &*self.cg;
        let new = r.vapour[0].len() != cg.n;
        if new {
            *r = Rains { vapour: std::array::from_fn(|_| vec![0.02; cg.n]), ..Default::default() };
        }
        let top = self.tops();
        let cells = self.gather.sum(|i, w| {
            let on = if self.sea[i] { 0.0 } else { w };
            [w, w * self.temp[i], w * lean[i], w * top[i], on, on * sat(self.ice[i] / 0.5), on * self.cover[i].reach(), on * self.cover[i].soil(1.0), on * self.lake_evap[i]]
        });
        let icy = winds::landness(cg, &cells.iter().map(|c| c[5] / c[4].max(1e-6)).collect::<Vec<_>>());
        let top: Vec<f32> = cells.iter().map(|c| c[3] / c[0].max(1e-6)).collect();
        // One half of the year with each step, as in `climate_step`.
        for (s, sign) in [(0, 1.0), (1, -1.0)] {
            if !new && self.steps % 2 != s as u64 {
                continue;
            }
            let (belts, push, storms) = self.blows(sign, gmst, &icy, &mut r.press[s]);
            let past = |i: usize| (!r.rain[s].is_empty() && !r.rain[1 - s].is_empty()).then(|| ([r.rain[s][i], r.rain[1 - s][i]], [r.need[s][i], r.need[1 - s][i]]));
            let ground: Vec<water::Ground> = cells.iter().enumerate().map(|(i, &[all, temp, lean, _, land, ice, reach, hold, lakes])| {
                let (all, on, sea) = (all.max(1e-6), land.max(1e-6), land < 0.5 * all);
                let (temp, reach, hold) = (temp / all, reach / on, hold / on);
                let (own, air) = (temp + sign * lean / all, temp + sign * winds::HALF_YEAR * self.air.cycle[i][0]);
                water::Ground {
                    temp: own, air, sea, reach,
                    ice: if sea { smooth(-1.5, -7.0, own) } else { ice / on },
                    lakes: if sea { 0.0 } else { lakes / on },
                    kept: past(i).filter(|_| !sea).map_or((0.0, 0.0), |(rain, need)| water::kept_over(rain, need, reach, hold)),
                    other: (!r.rain[1 - s].is_empty()).then(|| (r.rain[1 - s][i], r.need[1 - s][i])),
                }
            }).collect();
            water::follow(&mut r.vapour[s], &mut r.warm[s], &ground);
            let w = water::cycle(cg, &water::Air::new(cg, &belts, &top, &storms, |i| push[i]), &mut r.vapour[s], &ground, gmst, if new { 800 } else { rounds });
            (r.rain[s], r.need[s]) = (w.rain, w.need);
        }
    }
    /// Put the values of the ice ages in the place of the average ones, or back again.
    pub(super) fn swap(&mut self, c: &mut IceAges) {
        use std::mem::swap;
        let IceAges { ice, temp, swing, precip, cover, sea, air, sea_level, .. } = c;
        for (a, b) in [(&mut self.ice, ice), (&mut self.temp, temp), (&mut self.swing, swing), (&mut self.precip, precip)] {
            swap(a, b);
        }
        swap(&mut self.cover, cover);
        swap(&mut self.sea, sea);
        swap(&mut self.air, air);
        swap(&mut self.sea_level, sea_level);
    }
    /// Let the planet go through the next `TICK` of its swings, from the average climate of this step and from the ice that the last tick left. `near` is the share of land around each cell of the coarse grid, and
    /// `now` how much warmer the northern summer half of the year is on average.
    pub(super) fn pass_ages(&mut self, near: &[f32], now: &[f32]) {
        let g = self.g.clone();
        let n = g.n;
        let cells = || (0..n).into_par_iter().with_min_len(2048);
        let mut c = std::mem::take(&mut self.ages);
        let new = c.temp.len() != n || c.wet.len() != self.cg.n;
        if new {
            // A planet just begun, read from an old file or with its cells just halved: begin with the ice that went before.
            c = IceAges {
                ice: cells().map(|i| if self.sea[i] && self.ice_age[i] < 0.1 { 0.0 } else { self.ice[i].max(self.ice_age[i]) }).collect(),
                temp: self.temp.clone(),
                swing: self.swing.clone(),
                cover: self.cover.clone(),
                wet: vec![1.0; self.cg.n],
                air: self.air.clone(),
                ..c
            };
        }
        let gmst = self.clim.gmst;
        // The sea falls by the water that lies on land as ice and does not on average.
        let more = cells().map(|i| ((c.ice[i] - if self.sea[i] { 0.0 } else { self.ice[i] }) * g.area[i]) as f64).collect::<Vec<_>>().iter().sum::<f64>();
        let ocean = (0..n).filter(|&i| self.sea[i]).map(|i| g.area[i] as f64).sum::<f64>();
        c.sea_level = self.sea_level - (WATER * more / ocean.max(1e6)).max(0.0) as f32;
        c.sea = cells().map(|i| self.sea[i] && c.ice[i] <= 0.05 && self.z[i] < c.sea_level).collect();
        c.precip = cells().map(|i| self.precip[i] * self.fine(&c.wet, i)).collect();
        self.rains(&mut c.rains[0], now, gmst, 8);
        // Currents and warmth change little from step to step.
        c.air.sea.clone_from(&self.air.sea);

        self.swap(&mut c);
        let shine = self.shine();
        self.air.dust = self.dust();
        let mut under = self.under(&shine);
        // As much vapour as the last tick left. It was once guessed from how much colder the ice age is. When a sun went out the average planet froze first, and by that guess the air held a million times too much.
        let [usual, there] = &c.rains;
        if !there.vapour[0].is_empty() {
            under.iter_mut().enumerate().for_each(|(i, u)| u.vapour *= (there.vapour[0][i] + there.vapour[1][i]) / (usual.vapour[0][i] + usual.vapour[1][i]).max(1e-12));
        }
        // At first the gases must fit the ice before it may move.
        for _ in 0..if new { 5 } else { 1 } {
            let year = Belts::new(day_length(self.t as f32), gmst + c.warmer, 0.0);
            self.air.settle(&self.cg, &self.edges, &year, &under, Orbit::at(c.clock), self.clim.solar, self.clim.colder_sea(c.gases()), self.clim.inner, if new { 30 } else { ROUNDS });
            c.warmer = self.air.bands::<{ climate::BANDS }>(&self.cg).0 - gmst;
        }
        (c.usual, c.ticks) = (c.usual + (c.warmer - c.usual) / (c.ticks + 1.0).min(FORGETS), c.ticks + 1.0);
        let lean = self.feel(near).1;
        self.rains(&mut c.rains[1], &lean, gmst + c.warmer, 16);
        let [usual, there] = &c.rains;
        c.wet = (0..self.cg.n).map(|i| (there.rain[0][i] + there.rain[1][i] + 1e-4) / (usual.rain[0][i] + usual.rain[1][i] + 1e-4)).collect();
        // The average rain is what was swapped out.
        self.precip = cells().map(|i| c.precip[i] * self.fine(&c.wet, i)).collect();
        let biota = life::Biota::at(self.t as f32, self.clim.log_o2, self.p.life);
        // Colder air also takes up less, from leaves and from snow.
        let dries = |i: usize| {
            let need = |t: f32, gmst: f32, half: f32| [half, -half].map(|x| water::demand(t + x, gmst));
            let (then, now) = (need(self.temp[i], gmst + c.warmer, lean[i]), need(c.temp[i], gmst, now[i]));
            [then[0] / now[0], then[1] / now[1]]
        };
        let dries: Vec<[f32; 2]> = cells().map(dries).collect();
        self.cover = cells().map(|i| self.grows(i, lean[i], self.fine(&c.wet, i), dries[i], &biota)).collect();
        // Snow that the air takes back never turns to ice.
        let left: Vec<f32> = cells().map(|i| {
            let ([a, b], [x, y], ice) = (&self.seasons, dries[i], if self.ice[i] > 0.05 { 0.4 } else { 1.0 });
            let rain = self.precip[i];
            rain * (1.0 - water::evaporated_share(rain, (0.5 * (a.need[i] * x + b.need[i] * y) * ice).max(0.02), self.cover[i].reach()))
        }).collect();
        let floor = |i: usize| if c.sea[i] { self.sea_level - self.z[i] } else { 0.0 };
        let sheets = self.ice_after(1e3 * TICK as f32, &left, floor, &mut c.part, &mut c.sunk);
        self.air.silt = self.silt(&sheets);
        c.clock += TICK;
        self.swap(&mut c);

        c.ice.clone_from(&sheets.thick);
        c.sheets = sheets;
        self.ages = c;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A tick after the planet has cooled by 1 C, more than the orbit ever does in that time, rain and snow fall as they would if the weather had all the time to follow.
    #[test]
    fn rain_keeps_up_with_the_cold() {
        let mut s = earth::tests::real_outlines(4);
        earth::settle(&mut s, 30);
        let lean: Vec<f32> = (0..s.g.n).map(|i| 0.6 * s.swing[i] * s.g.pos[i].y.signum()).collect();
        let (mut r, gmst) = (Rains::default(), s.clim.gmst);
        s.rains(&mut r, &lean, gmst, 0);
        // The two halves of the year feed each other, so let both come to rest.
        let rest = |s: &mut Sim, r: &mut Rains, gmst: f32, times: usize, rounds: usize| (0..times).for_each(|_| { s.rains(r, &lean, gmst, rounds); s.steps += 1; });
        rest(&mut s, &mut r, gmst, 12, 100);
        let warm = r.clone();
        s.temp.iter_mut().chain(&mut s.air.mean).for_each(|t| *t -= 1.0);
        let mut settled = r.clone();
        rest(&mut s, &mut settled, gmst - 1.0, 12, 100);
        // One tick for each half of the year.
        rest(&mut s, &mut r, gmst - 1.0, 2, 16);
        let fell = |r: &Rains, k: usize| r.rain[0][k] + r.rain[1][k];
        let off = |a: &Rains| {
            let (sum, all) = (0..s.cg.n).fold((0f64, 0f64), |(s2, w), k| (s2 + (((fell(a, k) - fell(&settled, k)) / fell(&settled, k).max(0.1)).powi(2) * s.cg.area[k]) as f64, w + s.cg.area[k] as f64));
            (sum / all).sqrt()
        };
        eprintln!("after 1 C of cooling rain is off by {:.2}% (RMS), {:.2}% if it did not follow at all", 100.0 * off(&r), 100.0 * off(&warm));
        assert!(off(&r) < 0.25 * off(&warm), "rain is off by {} after a tick, and by {} had it not followed the cold", off(&r), off(&warm));
    }
}
