//! Ice sheets at the height of an ice age.
//!
//! A sheet starts where summer no longer melts the snow of the winter. It piles up until it flows, and spreads over ground where no ice could form by itself,
//! for its top stands high, where it is cold, and it is white, which cools the air above it further. It ends where its rim melts as fast as ice arrives, or breaks
//! off into deep water. Ice this thick flows over its own surface, not along the valleys below, so the great sheets crossed Hudson Bay and the Baltic.
use super::glaciers::{balance, degree_days, snow_share, YIELD};
use super::*;
use std::collections::VecDeque;

/// Ice presses the ground down, so only this share of it stands above where the ground was.
const STANDS: f32 = 0.7;
/// Air cools by this much per km upwards, C.
const LAPSE: f32 = 6.0;
/// How much colder the largest sheets make the air above them by sending sunlight back, C, and the area at which a sheet gets two thirds of that, million km^2.
/// By the heat balance of heat.rs, on the map of the Earth: sheets of 1.3, 3.2 and 12.4 million km^2 make 0.5, 1.2 and 4.3 C.
const WHITE: f32 = 6.0;
const LARGE: f32 = 10.0;
/// Air holds this much less rain and snow per degree of cold. In the same trial 0.72 to 0.87 of it was left over ice 9 to 13 C colder.
const DRIER: f32 = 0.025;
/// How far the sea falls in an ice age, km: 120 m in the last one.
const FALL: f32 = 0.12;
/// Ice ages come when the Earth's orbit gives cool summers. The seasons are weaker then by this share: at 65 degrees north the sun of midsummer has changed by a tenth
/// either way, and the seasons follow what it gives beyond the yearly mean.
const ORBIT: f32 = 0.2;
/// An ice age is this much colder at the poles than at the equator, where it is 3 C colder, away from its ice sheets. They make up the rest of the 6 C by which the whole
/// planet was colder in the last one (Tierney et al. 2020).
const POLAR: f32 = 4.0;
/// Points across a cell at the rim of a sheet, where the ice thins out to nothing.
const RIM: usize = 4;
/// Growth ends when a round adds less than this share of the ice there is.
const DONE: f32 = 0.01;

/// Climate of a place without its ice: yearly mean (C), what the warmest month adds, how much warmer the northern summer half of the year is, and the rain and snow of
/// both halves, m a year.
#[derive(Clone, Copy, Default)]
pub(super) struct Weather {
    pub temp: f32,
    pub swing: f32,
    pub lean: f32,
    pub falls: [f32; 2],
}
impl Weather {
    /// Ice gained in a year that is `cold` degrees colder, or lost if negative, m of water.
    fn gain(&self, cold: f32) -> f32 {
        let t = self.temp - cold;
        let snow = 0.5 * (self.falls[0] * snow_share(t + self.lean) + self.falls[1] * snow_share(t - self.lean)) * (-DRIER * cold).exp();
        balance(snow, warm_days(t, self.swing))
    }
}
/// Degree-days from a table. A growing sheet asks for them so often that working them out anew took a tenth of a step.
fn warm_days(temp: f32, swing: f32) -> f32 {
    // From -70 to 40 C and up to 80 C from the mean to the warmest month.
    const COLD: f32 = -70.0;
    const WARM: usize = 111;
    const WIDE: usize = 41;
    static ALL: LazyLock<Vec<f32>> = LazyLock::new(|| (0..WIDE * WARM).map(|k| degree_days(COLD + (k % WARM) as f32, 2.0 * (k / WARM) as f32)).collect());
    let (x, y) = ((temp - COLD).clamp(0.0, WARM as f32 - 1.01), (0.5 * swing).clamp(0.0, WIDE as f32 - 1.01));
    let (col, row) = (x as u32, y as u32);
    let (p, q) = (x - col as f32, y - row as f32);
    let at = row as usize * WARM + col as usize;
    let near = &ALL[at..at + WARM + 2];
    lerp(lerp(near[0], near[1], p), lerp(near[WARM], near[WARM + 1], p), q)
}

pub(super) struct Sheets {
    /// Mean thickness, km, and ice that leaves each cell, km^3 of water a year.
    pub thick: Vec<f32>,
    pub flow: Vec<f32>,
}

/// Ice of this thickness, km, lies so many km from its edge (Nye 1951).
fn thick(inward: f32) -> f32 {
    (2.0 * YIELD * inward.min(2000.0)).sqrt()
}
struct Growth<'a, W> {
    g: &'a Grid,
    /// Weather is looked up when ice first comes near.
    look: W,
    weather: Vec<Option<Weather>>,
    on: Vec<bool>,
    /// The cells under ice.
    all: Vec<u32>,
    /// How much its whiteness cools each cell of a sheet, C.
    white: Vec<f32>,
    /// Distance to the edge of the ice, km.
    inward: Vec<f32>,
    into: Vec<f32>,
    flow: Vec<f32>,
}
impl<W: Fn(usize) -> Weather> Growth<'_, W> {
    /// Ice that a cell gains in a year with its surface `up` km high and air so many degrees colder for its whiteness, km^3 of water.
    fn gain(&mut self, i: usize, up: f32, white: f32) -> f32 {
        let look = &self.look;
        self.weather[i].get_or_insert_with(|| look(i)).gain(LAPSE * STANDS * up + white) * 1e-3 * self.g.area[i]
    }
    /// The same at the rim of a sheet, where the ice thins out to nothing within the cell.
    fn at_rim(&mut self, i: usize, white: f32) -> f32 {
        (0..RIM).map(|k| self.gain(i, thick((k as f32 + 0.5) / RIM as f32 * self.g.dx), white)).sum::<f32>() / RIM as f32
    }
    fn rim(&self, i: usize) -> bool {
        self.inward[i] <= 0.5 * self.g.dx
    }
    /// How large every sheet is, and how far from its edge each cell lies.
    fn measure(&mut self) {
        let g = self.g;
        self.all.iter().for_each(|&i| (self.white[i as usize], self.inward[i as usize]) = (-1.0, f32::MAX));
        for k in 0..self.all.len() {
            if self.white[self.all[k] as usize] >= 0.0 {
                continue;
            }
            let (mut sheet, mut k) = (vec![self.all[k]], 0);
            self.white[sheet[0] as usize] = 0.0;
            while k < sheet.len() {
                for &j in g.nb(sheet[k] as usize) {
                    if self.on[j as usize] && self.white[j as usize] < 0.0 {
                        self.white[j as usize] = 0.0;
                        sheet.push(j);
                    }
                }
                k += 1;
            }
            let area = sheet.iter().map(|&i| g.area[i as usize]).sum::<f32>() * 1e-6;
            sheet.iter().for_each(|&i| self.white[i as usize] = WHITE * (1.0 - (-area / LARGE).exp()));
        }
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
            let gain = if self.rim(i) { self.at_rim(i, self.white[i]) } else { self.gain(i, thick(self.inward[i]), self.white[i]) };
            self.flow[i] = (self.into[i] + gain).max(0.0);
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
            // Where ice goes, how much, and how much colder the sheet is for its whiteness.
            let mut push: Vec<(u32, f32, f32)> = vec![];
            for &i in &front {
                let i = i as usize;
                let ways = g.nb(i).iter().filter(|&&j| !self.on[j as usize]);
                let part = self.flow[i] / ways.clone().count().max(1) as f32;
                push.extend(ways.map(|&j| (j, part, self.white[i])));
            }
            push.sort_unstable_by_key(|p| p.0);
            front.clear();
            for p in push.chunk_by(|a, b| a.0 == b.0) {
                let (j, white) = (p[0].0 as usize, p.iter().map(|p| p.2).fold(0.0, f32::max));
                let comes: f32 = p.iter().map(|p| p.1).sum();
                if comes > 0.0 && !floats(j) {
                    let rest = comes + self.at_rim(j, white);
                    if rest > 0.0 {
                        (self.flow[j], self.white[j]) = (rest, white);
                        front.push(j as u32);
                    }
                }
            }
            front.iter().for_each(|&j| self.on[j as usize] = true);
            self.all.extend(&front);
        }
        self.all.len() - before
    }
}

/// Let ice grow from nothing until it spreads no more. `floor` is the depth of the water that it would have to push away, km, and 0 or less on land.
pub(super) fn grow(g: &Grid, floor: impl Fn(usize) -> f32 + Sync, weather: impl Fn(usize) -> Weather + Sync) -> Sheets {
    let n = g.n;
    let edge = (0..RIM).map(|k| thick((k as f32 + 0.5) / RIM as f32 * g.dx)).sum::<f32>() / RIM as f32;
    // In deeper water ice of the thickness it has at a rim swims, and breaks off.
    let floats = |i: usize| floor(i) > 0.89 * edge;
    let all: Vec<u32> = (0..n as u32).into_par_iter().with_min_len(1024).filter(|&i| floor(i as usize) <= 0.0 && weather(i as usize).gain(0.0) > 0.0).collect();
    let mut on = vec![false; n];
    all.iter().for_each(|&i| on[i as usize] = true);
    let mut s = Growth { g, look: weather, weather: vec![None; n], on, all, white: vec![0.0; n], inward: vec![f32::MAX; n], into: vec![0.0; n], flow: vec![0.0; n] };
    loop {
        s.measure();
        s.run();
        let new = s.spread(floats);
        if new as f32 <= DONE * s.all.len() as f32 {
            // The last cells to be covered have not been looked at yet.
            s.measure();
            s.run();
            break;
        }
    }
    let mut deep = vec![0f32; n];
    s.all.iter().for_each(|&i| deep[i as usize] = if s.rim(i as usize) { edge } else { thick(s.inward[i as usize]) });
    Sheets { thick: deep, flow: s.flow }
}

impl Sim {
    /// The ice at its greatest, with ice ages of a strength between 0 and 1.
    pub(super) fn ice_sheets(&self, ages: f32) -> Sheets {
        let floor = |i: usize| if self.sea[i] { self.sea_level - self.z[i] - FALL * ages } else { 0.0 };
        grow(&self.g, floor, |i| self.ice_age_weather(i, ages))
    }
    fn ice_age(&self, i: usize, ages: f32) -> f32 {
        ages * (3.0 + POLAR * self.g.pos[i].y.powi(2))
    }
    /// Temperature in an ice age at the height of today's ground or ice, C.
    pub(super) fn ice_age_temp(&self, i: usize, ages: f32) -> f32 {
        self.temp[i] - self.ice_age(i, ages)
    }
    fn ice_age_weather(&self, i: usize, ages: f32) -> Weather {
        // The temperature is that on top of the ice there is now.
        let up = if self.sea[i] { 0.0 } else { LAPSE * STANDS * self.ice[i] };
        let cool = self.ice_age(i, ages);
        let (mild, dry) = (1.0 - ORBIT * ages, (DRIER * (up - cool)).exp());
        Weather { temp: self.temp[i] + up - cool, swing: self.swing[i] * mild, lean: self.lean(i) * mild, falls: [0, 1].map(|k| self.seasons[k].rain[i] * dry) }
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
        let at = |temp: f32| grow(&g, floor, |i| Weather { temp: if far[i] < 600.0 { temp } else { temp + 5.0 }, swing: 10.0, lean: 6.0, falls: [0.5, 0.5] });
        let cold = at(-15.0);
        let on = |i: usize| cold.thick[i] > 0.0;
        assert!((0..g.n).all(|i| on(i) == (floor(i) < 1.0)), "the ice should end at deep water");
        let top = cold.thick.iter().fold(0f32, |a, &b| a.max(b));
        assert!((top / thick(1600.0) - 1.0).abs() < 0.1, "{top} km thick");
        // At -15 C and less nothing melts for long, so what falls on the whole sheet leaves over its rim.
        let rim: f32 = (0..g.n).filter(|&i| on(i) && g.nb(i).iter().any(|&j| !on(j as usize))).map(|i| cold.flow[i]).sum();
        let snow: f32 = (0..g.n).filter(|&i| on(i)).map(|i| 0.5e-3 * g.area[i]).sum();
        assert!(rim > 0.5 * snow && rim < snow, "{rim} km3 a year leave the ice, {snow} fall on it");
        assert!(at(12.0).thick.iter().all(|&x| x == 0.0), "ice on a warm island");
        // Where it is a little too warm around the middle for ice to form, it comes from there.
        let mild = at(-13.0);
        let reach = (0..g.n).filter(|&i| mild.thick[i] > 0.0).map(|i| far[i]).fold(0.0, f32::max);
        eprintln!("the ice of the colder middle reaches {reach:.0} km out");
        assert!(reach > 900.0, "the ice of the colder middle reaches only {reach:.0} km out");
    }
}
