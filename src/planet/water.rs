//! The water cycle: evaporation from sea, land and lakes, carried by winds until it rains out.
//!
//! The vapour held above each cell, W, is in balance between transport by the mean winds and
//! storms, evaporation and rain:  div(v W - D grad W) = E - P.  Rain grows steeply as the air nears
//! saturation, so moist air climbing a mountain loses its water and the far side stays dry. Most vapour
//! hangs low, so high ground gets only what is carried over its height. Every
//! cubic kilometre that falls has evaporated somewhere, and what land does not evaporate runs off.
use super::winds::Belts;
use super::*;

/// 1 m/s in km/yr.
const MS: f32 = 31557.0;
/// Mixing by storms, m^2/s.
pub(super) const EDDY: f32 = 2.0e6;
/// Rain-out rate at 70% saturation, 1/yr: vapour stays up about nine days.
const RAINOUT: f32 = 40.0;
const FULL: f32 = 0.7;
/// Over this climb, km, air loses all but 1/e of the vapour that would enter flat land. Vapour thins out over about 2 km, but slope winds and
/// storms lift some of the low air. Tuned to rain on Earth's highlands, see `earth.rs`.
const CLIMB: f32 = 5.0;

/// Evaporation from a wet surface, m/yr, with the temperature dependence of Turc (1954). Warmth
/// varies with sunlight from place to place, but a warmer planet evaporates only ~2.5% more per
/// degree because sunlight must supply the heat; so only part of the global change counts.
pub(super) fn demand(temp: f32, gmst: f32) -> f32 {
    let t = (temp - 0.65 * (gmst - 14.0)).min(40.0);
    ((300.0 + 25.0 * t + 0.05 * t * t * t) * 1e-3).max(0.02)
}
/// How much faster than usual the air dries leaves, from its humidity (0..1) and the wind (m/s). In Penman's
/// formula sunlight drives one part of evaporation and dry moving air the other, which grows with
/// 1 + 0.54 u. The second part is about 30% (assumed) in air at 70% humidity and a wind of 3 m/s.
pub(super) fn drying(damp: f32, wind: f32) -> f32 {
    const AIR: f32 = 0.3;
    // Gusts and storms blow even where the mean wind is nil.
    let u = wind.hypot(2.0);
    1.0 - AIR + AIR * (1.0 + 0.54 * u) / (1.0 + 0.54 * 3.0) * (1.0 - damp).clamp(0.0, 1.0) / 0.3
}
/// Water in a saturated column of air, m.
fn capacity(temp: f32) -> f32 {
    0.065 * (0.062 * (temp.min(45.0) - 27.0)).exp()
}
/// Share of rain that evaporates where it falls (Zhang et al. 2001). `w` is how much soil water
/// plants can reach: about 2 for forest, 0.5 for grass, 0.1 for bare ground.
pub(super) fn evaporated_share(rain: f32, demand: f32, w: f32) -> f32 {
    let p = demand / rain.max(1e-5);
    (1.0 + w * p) / (1.0 + w * p + 1.0 / p)
}

/// Transport between cells in one season.
#[derive(Clone, Default)]
pub struct Air {
    pub wind: Vec<V3>,
    /// Vapour received from each neighbour per unit held there, 1/yr.
    into: Vec<[f32; 6]>,
    out: Vec<f32>,
    rise: Vec<f32>,
}
impl Air {
    /// `extra` is added to the wind of the belts, m/s, with the part of it that air returning above undoes. `top` is the height of ground
    /// and ice above the sea, km.
    pub fn new(g: &Grid, belts: &Belts, top: &[f32], extra: impl Fn(usize) -> (V3, V3) + Sync) -> Air {
        let cells = || (0..g.n).into_par_iter().with_min_len(1024);
        let (wind, net): (Vec<V3>, Vec<V3>) = cells()
            .map(|i| {
                let (more, undone) = extra(i);
                let wind = belts.wind(g.pos[i]) + more.tangent(g.pos[i]);
                (wind, wind - belts.undone(g.pos[i]) - undone.tangent(g.pos[i]))
            })
            .unzip();
        let (into, out) = cells()
            .map(|i| {
                let (mut into, mut out) = ([0.0; 6], 0.0);
                for (k, &j) in g.nb(i).iter().enumerate() {
                    let j = j as usize;
                    let u = ((net[i] + net[j]) * (0.5 * MS)).dot((g.pos[j] - g.pos[i]).norm());
                    let mix = EDDY * 31.557 / g.dist[i][k];
                    // Both cells must agree on what passes, or water would be made or lost.
                    let over = (-(top[i] - top[j]).abs() / CLIMB).exp();
                    let (there, back) = if top[j] > top[i] { (over, 1.0) } else { (1.0, over) };
                    out += g.elen[i][k] * (u.max(0.0) + mix) * there / g.area[i];
                    into[k] = g.elen[i][k] * ((-u).max(0.0) + mix) * back / g.area[i];
                }
                (into, out)
            })
            .unzip();
        Air { rise: cells().map(|i| belts.rise(g.pos[i])).collect(), wind, into, out }
    }
}

/// What the ground offers the air in one cell.
#[derive(Clone, Copy)]
pub(super) struct Ground {
    /// Season's temperature of the ground, and of the air column above, which swings less.
    pub temp: f32,
    pub air: f32,
    pub sea: bool,
    /// Share covered by ice.
    pub ice: f32,
    /// Rain and demand in the other season, m/yr. Soil carries water from one to the next, so what
    /// evaporates follows from the whole year.
    pub other: Option<(f32, f32)>,
    /// Soil water within reach, see `evaporated_share`.
    pub reach: f32,
    /// Evaporation from lakes, m/yr.
    pub lakes: f32,
}
impl Ground {
    fn share(&self, rain: f32, need: f32) -> f32 {
        let (r, d) = self.other.unwrap_or((rain, need));
        evaporated_share(0.5 * (rain + r), 0.5 * (need + d), self.reach)
    }
}
pub(super) struct Weather {
    pub need: Vec<f32>,
    pub rain: Vec<f32>,
    pub evap: Vec<f32>,
    /// Vapour held over what the air could hold.
    pub damp: Vec<f32>,
    /// Correction needed to close the budget exactly; 1 once `vapour` has converged.
    pub closure: f32,
}

/// Move `vapour` towards balance and return the year's rain and evaporation, m/yr.
pub(super) fn cycle(g: &Grid, air: &Air, vapour: &mut Vec<f32>, ground: &[Ground], gmst: f32, sweeps: usize) -> Weather {
    // Constants of each cell: demand, saturation, rain-out rate at saturation^3.
    let cell: Vec<(f32, f32, f32)> = (0..g.n)
        .into_par_iter()
        .with_min_len(1024)
        .map(|i| {
            let s = &ground[i];
            let need = demand(s.temp, gmst) * (1.0 - if s.sea { 0.9 } else { 0.6 } * s.ice);
            let full = capacity(s.air);
            (need, full, RAINOUT * air.rise[i] / (FULL * full).powi(3))
        })
        .collect();
    // Bulk formula: evaporation from the sea falls to nothing as the air saturates.
    const DRY: f32 = 1.25 / (1.0 - FULL);
    let mut next = vapour.clone();
    for _ in 0..sweeps {
        let w = &*vapour;
        next.par_iter_mut().with_min_len(1024).enumerate().for_each(|(i, x)| {
            let (need, full, rain) = cell[i];
            let from: f32 = g.nb(i).iter().zip(&air.into[i]).map(|(&j, a)| a * w[j as usize]).sum();
            let r = rain * w[i] * w[i] * w[i];
            // Newton step on rain ~ W^4, implicit in this cell.
            *x = if ground[i].sea {
                (from + need * DRY + 3.0 * r * w[i]) / (air.out[i] + need * DRY / full + 4.0 * r)
            } else {
                let keep = 1.0 - ground[i].share(r * w[i], need);
                (from + ground[i].lakes + 3.0 * r * keep * w[i]) / (air.out[i] + 4.0 * r * keep).max(1e-6)
            };
        });
        std::mem::swap(vapour, &mut next);
    }
    let budget = |w: &[f32]| {
        let rain: Vec<f32> = (0..g.n).map(|i| cell[i].2 * w[i].powi(4)).collect();
        let share: Vec<f32> = (0..g.n).map(|i| if ground[i].sea { 0.0 } else { ground[i].share(rain[i], cell[i].0) }).collect();
        let open: Vec<f32> = (0..g.n).map(|i| if ground[i].sea { (cell[i].0 * DRY * (1.0 - w[i] / cell[i].1)).max(0.0) } else { ground[i].lakes }).collect();
        let (mut up, mut down) = (0f64, 0f64);
        for i in 0..g.n {
            up += (open[i] * g.area[i]) as f64;
            down += (rain[i] * (1.0 - share[i]) * g.area[i]) as f64;
        }
        ((up / down.max(1e-9)).clamp(0.2, 5.0) as f32, rain, share, open)
    };
    // The total in the air settles slowest, so set it right directly. Rain grows with its 4th power.
    let off = budget(vapour).0.powf(0.2);
    vapour.iter_mut().for_each(|w| *w *= off);
    let (closure, mut rain, share, open) = budget(vapour);
    rain.iter_mut().for_each(|r| *r *= closure);
    let evap = (0..g.n).map(|i| open[i] + rain[i] * share[i]).collect();
    let damp = (0..g.n).map(|i| sat(vapour[i] / cell[i].1)).collect();
    Weather { need: cell.iter().map(|c| c.0).collect(), rain, evap, damp, closure }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(g: &Grid, land: impl Fn(V3) -> Option<f32>) -> Vec<Ground> {
        g.pos
            .iter()
            .map(|&p| {
                let z = land(p);
                let temp = 28.0 - 45.0 * p.y * p.y - 6.0 * z.unwrap_or(0.0);
                Ground { temp, air: temp, sea: z.is_none(), ice: 0.0, reach: 1.0, lakes: 0.0, other: None }
            })
            .collect()
    }
    fn settle(g: &Grid, s: &[Ground]) -> (Weather, Vec<f32>) {
        let mut w: Vec<f32> = s.iter().map(|s| 0.6 * capacity(s.temp)).collect();
        (cycle(g, &Air::new(g, &Belts::new(24.0, 14.0, 0.0), &vec![0.0; g.n], |_| (V3::ZERO, V3::ZERO)), &mut w, s, 14.0, 1500), w)
    }
    fn mean(g: &Grid, v: &[f32], pick: impl Fn(usize) -> bool) -> f32 {
        let (mut s, mut a) = (0.0, 0.0);
        (0..g.n).filter(|&i| pick(i)).for_each(|i| {
            s += v[i] * g.area[i];
            a += g.area[i];
        });
        s / a
    }

    #[test]
    fn earthlike_planet_gets_earthlike_rain() {
        let g = Grid::new(5);
        // Thirty percent land: three continents reaching from 35 S to 65 N.
        let s = world(&g, |p| {
            let (lat, lon) = (p.y.asin().to_degrees(), p.x.atan2(p.z).to_degrees());
            ((-35.0..65.0).contains(&lat) && (lon + 180.0) % 120.0 < 46.0).then_some(0.5)
        });
        let (w, vapour) = settle(&g, &s);
        assert!((w.closure - 1.0).abs() < 0.01, "not converged: {}", w.closure);
        let (r, e) = (mean(&g, &w.rain, |_| true), mean(&g, &w.evap, |_| true));
        assert!((r / e - 1.0).abs() < 1e-4, "rain {r} and evaporation {e} differ");
        assert!((0.8..1.25).contains(&r), "global rain {r} m/yr");
        let (rl, el) = (mean(&g, &w.rain, |i| !s[i].sea), mean(&g, &w.evap, |i| !s[i].sea));
        assert!((0.55..1.05).contains(&rl), "land rain {rl} m/yr");
        assert!((0.5..0.75).contains(&(el / rl)), "land evaporates {} of its rain", el / rl);
        let v = mean(&g, &vapour, |_| true) * 1000.0;
        assert!((17.0..33.0).contains(&v), "the air holds {v} mm, on Earth 25");
        // Wet equator, dry subtropics, wet middle latitudes.
        let belt = |a: f32, b: f32| mean(&g, &w.rain, |i| (a..b).contains(&g.pos[i].y.asin().to_degrees().abs()));
        assert!(belt(0.0, 8.0) > 1.7 * belt(20.0, 30.0) && belt(42.0, 55.0) > 1.15 * belt(20.0, 30.0), "{} {} {}", belt(0.0, 8.0), belt(20.0, 30.0), belt(42.0, 55.0));
    }

    /// The cold wind off the poles once carried away all the vapour that storms brought, leaving 2 cm of
    /// snow a year and polar continents without ice sheets. Earth's polar caps get 10 to 30 cm.
    #[test]
    fn storms_bring_snow_to_the_poles() {
        let g = Grid::new(5);
        // Mean air temperature every 15 degrees from the equator to the pole, winter and summer.
        const WINTER: [f32; 7] = [26.0, 25.0, 14.0, -1.0, -16.0, -29.0, -34.0];
        const SUMMER: [f32; 7] = [26.0, 28.0, 27.0, 21.0, 14.0, 4.0, 0.0];
        for land in [false, true] {
            let season = |north: &[f32; 7], south: &[f32; 7], sign: f32| {
                let s: Vec<Ground> = (0..g.n)
                    .map(|i| {
                        let y = g.pos[i].y;
                        let x = (y.abs().min(1.0).asin().to_degrees() / 15.0).min(5.999);
                        let at = |v: &[f32; 7]| v[x as usize] + (v[x as usize + 1] - v[x as usize]) * x.fract();
                        let (now, then) = if y > 0.0 { (at(north), at(south)) } else { (at(south), at(north)) };
                        let mean = 0.5 * (now + then);
                        let sea = !(land && y > 0.94);
                        Ground { temp: now, air: mean + 0.6 * (now - mean), sea, ice: smooth(-1.5, -7.0, now), reach: 1.0, lakes: 0.0, other: None }
                    })
                    .collect();
                let mut w: Vec<f32> = s.iter().map(|s| 0.6 * capacity(s.air)).collect();
                cycle(&g, &Air::new(&g, &Belts::new(24.0, 14.0, sign), &vec![0.0; g.n], |_| (V3::ZERO, V3::ZERO)), &mut w, &s, 14.0, 1500).rain
            };
            let (a, b) = (season(&SUMMER, &WINTER, 1.0), season(&WINTER, &SUMMER, -1.0));
            let snow = 0.5 * (mean(&g, &a, |i| g.pos[i].y > 0.966) + mean(&g, &b, |i| g.pos[i].y > 0.966));
            assert!((0.1..0.3).contains(&snow), "{snow} m/yr beyond 75 N, land: {land}");
        }
    }

    #[test]
    fn mountains_cast_rain_shadows_and_interiors_are_dry() {
        let g = Grid::new(5);
        // A continent across the westerlies with a north-south range near its western coast.
        let at = |p: V3| (p.y.asin().to_degrees(), p.x.atan2(p.z).to_degrees());
        let rain = |high: f32| {
            let s = world(&g, |p| {
                let (lat, lon) = at(p);
                ((35.0..62.0).contains(&lat) && lon.abs() < 45.0).then(|| if (-38.0..-30.0).contains(&lon) { high } else { 0.3 })
            });
            settle(&g, &s).0.rain
        };
        let (flat, range) = (rain(0.3), rain(3.0));
        let strip = |r: &[f32], a: f32, b: f32| mean(&g, r, |i| (40.0..56.0).contains(&at(g.pos[i]).0) && (a..b).contains(&at(g.pos[i]).1));
        assert!(strip(&range, -28.0, -14.0) < 0.8 * strip(&flat, -28.0, -14.0), "no rain shadow");
        assert!(strip(&range, -44.0, -30.0) > strip(&flat, -44.0, -30.0), "no extra rain on the windward side");
        assert!(strip(&flat, 0.0, 20.0) < 0.85 * strip(&flat, -45.0, -35.0), "the interior should be drier than the windward coast");
    }

    /// Congo, Seine, Sahara, Lena: rain (m/yr), mean temperature, soil reach, observed runoff.
    #[test]
    fn runoff_matches_known_climates() {
        for (rain, temp, w, lo, hi) in [(1.5, 24.0, 2.0, 0.25, 0.5), (0.75, 11.0, 1.0, 0.15, 0.33), (0.05, 25.0, 0.1, 0.0, 0.005), (0.38, -9.0, 1.0, 0.2, 0.38)] {
            let run = rain * (1.0 - evaporated_share(rain, demand(temp, 14.0), w));
            assert!((lo..=hi).contains(&run), "rain {rain}, {temp} C: runoff {run}");
        }
    }
}
