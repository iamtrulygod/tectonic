//! The water cycle: evaporation from sea, land and lakes, carried by winds until it rains out.
//!
//! The vapour held above each cell, W, is in balance between transport by the mean winds and
//! storms, evaporation and rain:  div(v W - D grad W) = E - P.  Hardly any rain falls from dry air, and the more the nearer it is to
//! saturation, so moist air climbing a mountain loses its water and the far side stays dry. It also grows where winds
//! run together and where storms lift the air. Most vapour hangs low, so high ground gets only what is carried over its height. Every
//! cubic kilometre that falls has evaporated somewhere, and what land does not evaporate runs off.
use super::winds::Belts;
use super::*;

/// 1 m/s in km/yr.
const MS: f32 = 31557.0;
/// How far storms carry air before it mixes, km: about their own size. Fitted with `MIX` (heat.rs) to the Earth's temperatures by latitude.
pub(super) const STIR: f32 = 850.0;
/// Mixing by storms, m^2/s, where warmth changes by `slope` C/km. Storms feed on that contrast: they grow at 0.31 g / (N T) times the slope
/// (Eady 1949), about once a day and a half at 50 degrees, and mix as far as they reach. They are N H / f wide, some 1000 km halfway to the poles and more
/// where the spin is felt less, and cannot feed on contrasts that are no wider than themselves. `y` is the sine of latitude.
pub fn storms(slope: f32, y: f32, spin: f32) -> f32 {
    const WIDE: f32 = 2000.0;
    let growth = 0.31 * 9.8 / (0.01 * 280.0) * slope * 1e-3;
    let size = 685.0 / (spin * y.abs()).max(1e-3);
    growth * (STIR * 1e3).powi(2) / (1.0 + (size / WIDE).powi(2))
}
/// How many times a year all vapour would rain out: `DAMP` in saturated air and less in proportion to its humidity, `LIFT` more for every 1/day by
/// which low winds run together (the air must rise), `FRONTS` more for every 10^6 m^2/s of mixing by storms (their fronts lift it), and `DRY` less, as
/// clouds do not form or their drops dry up on the way. The form is that of Stassen, Dommenget & Loveday (2019). The numbers were fitted to
/// the Earth's measured rain, given the measured vapour, warmth and winds of every place in both halves of the year.
const DAMP: f32 = 110.0;
const LIFT: f32 = 82.0;
const FRONTS: f32 = 5.4;
const DRY: f32 = 40.0;
/// Some rain falls from air that is too dry on average: weather varies, by about this much in the same measure.
const VARIES: f32 = 8.0;
/// Evaporation from the sea: share of the missing vapour that a wind of 1 m/s supplies in a year. Gusts blow even where the mean wind is nil, m/s, and
/// more with storms, m/s for every 10^6 m^2/s. Fitted to the Earth's seas, but `SWEEP` came out at 6.6 there and stands
/// higher for as much rain as really falls.
const SWEEP: f32 = 8.0;
const GUSTS: f32 = 7.7;
const SQUALLS: f32 = 2.6;
/// Over this climb, km, air loses all but 1/e of the vapour that would enter flat land. Vapour thins out over about 2 km, but slope winds and
/// storms lift some of the low air. Tuned to rain on Earth's highlands, see `earth.rs`.
pub(super) const CLIMB: f32 = 5.0;

/// Speed of a mean wind with its gusts, m/s, where storms mix by `storms` m^2/s.
pub(super) fn gust(wind: V3, storms: f32) -> f32 {
    wind.len().hypot(GUSTS + SQUALLS * storms * 1e-6)
}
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
/// Air holds this much more vapour, as a share, for every degree that it is warmer.
const HOLDS: f32 = 0.062;
/// Water in a saturated column of air, m.
pub(super) fn capacity(temp: f32) -> f32 {
    0.065 * (HOLDS * (temp.min(45.0) - 27.0)).exp()
}
/// Rain from a column of `w` m of vapour that could hold `full`, m/yr, and how fast it grows with `w`. For `wring` see `Air`.
fn pours(w: f32, full: f32, wring: f32) -> (f32, f32) {
    // On a frozen world the air holds next to nothing, and this would grow past all numbers.
    let damp = DAMP * (w / full).min(10.0);
    let x = damp + wring;
    let root = (x * x + VARIES * VARIES).sqrt();
    // It never quite stops: x where x is large, next to nothing where it is far below 0.
    let rate = 0.5 * (x + root);
    (rate * w, rate + 0.5 * damp * (1.0 + x / root))
}
/// Share of rain that evaporates where it falls (Zhang et al. 2001). `w` is how much soil water
/// plants can reach: about 2 for forest, 0.5 for grass, 0.1 for bare ground.
pub(super) fn evaporated_share(rain: f32, demand: f32, w: f32) -> f32 {
    let p = demand / rain.max(1e-5);
    (1.0 + w * p) / (1.0 + w * p + 1.0 / p)
}

/// What the first half of the year evaporates of the water that the soil kept from the second, m/yr, and which share of its own it keeps for the second
/// instead: one of the two is 0. What evaporates in a year is shared out by what the air can take up in each half, as far as the soil can `hold` it, m. In Siberia the snow and rain of the cold half so go up
/// in summer and fall again as summer rain. When each half gave back a share of its own rain, snow evaporated at 20 below zero, and 14% of the Earth's
/// land was cold with dry summers, where under 1% really is.
pub(super) fn kept_over(rain: [f32; 2], need: [f32; 2], reach: f32, hold: f32) -> (f32, f32) {
    let share = evaporated_share(0.5 * (rain[0] + rain[1]), 0.5 * (need[0] + need[1]), reach);
    let due = share * (rain[0] + rain[1]) * need[0] / (need[0] + need[1]).max(1e-6);
    let own = share * rain[0];
    // Half a year is what separates the halves.
    let moved = (due - own).clamp(-2.0 * hold, 2.0 * hold);
    // A share of what falls now, since a fixed amount could be more than that where rain fades from one step to the next.
    (moved.max(0.0), sat(-moved / own.max(1e-6)))
}

/// Transport between cells in one season.
#[derive(Clone, Default)]
pub struct Air {
    pub wind: Vec<V3>,
    /// Vapour received from each neighbour per unit held there, 1/yr.
    into: Vec<[f32; 6]>,
    out: Vec<f32>,
    /// How many times a year all vapour would rain out, but for the part that grows with its humidity. Below 0 where the air sinks.
    wring: Vec<f32>,
    /// Wind with its gusts, m/s.
    gust: Vec<f32>,
}
crate::fields!(Air { wind, into, out, wring, gust });
impl Air {
    /// Speed of the wind with its gusts, m/s.
    pub(super) fn gust(&self, i: usize) -> f32 {
        self.gust.get(i).copied().unwrap_or(GUSTS)
    }
    /// `storms` is how strongly they mix, m^2/s. `extra` is added to the wind of the belts, m/s, with the part of it that air returning above undoes. `top` is the height of ground
    /// and ice above the sea, km.
    pub fn new(g: &Grid, belts: &Belts, top: &[f32], storms: &[f32], extra: impl Fn(usize) -> (V3, V3) + Sync) -> Air {
        let cells = || (0..g.n).into_par_iter().with_min_len(1024);
        let (wind, net): (Vec<V3>, Vec<V3>) = cells()
            .map(|i| {
                let (more, undone) = extra(i);
                let (wind, back) = belts.wind_and_undone(g.pos[i]);
                let wind = wind + more.tangent(g.pos[i]);
                (wind, wind - back - undone.tangent(g.pos[i]))
            })
            .unzip();
        let ((into, out), (wring, gust)) = cells()
            .map(|i| {
                let (mut into, mut out, mut leaves) = ([0.0; 6], 0.0, 0.0);
                for (k, &j) in g.nb(i).iter().enumerate() {
                    let j = j as usize;
                    let toward = (g.pos[j] - g.pos[i]).norm();
                    leaves += g.elen[i][k] * ((wind[i] + wind[j]) * 0.5).dot(toward);
                    let u = ((net[i] + net[j]) * (0.5 * MS)).dot(toward);
                    let mix = 0.5 * (storms[i] + storms[j]) * 31.557 / g.dist[i][k];
                    // Both cells must agree on what passes, or water would be made or lost.
                    let over = if top[i] == top[j] { 1.0 } else { (-(top[i] - top[j]).abs() / CLIMB).exp() };
                    let (there, back) = if top[j] > top[i] { (over, 1.0) } else { (1.0, over) };
                    out += g.elen[i][k] * (u.max(0.0) + mix) * there / g.area[i];
                    into[k] = g.elen[i][k] * ((-u).max(0.0) + mix) * back / g.area[i];
                }
                // 1 m/s is 86.4 km a day.
                let wring = FRONTS * storms[i] * 1e-6 - LIFT * 86.4 * leaves / g.area[i] - DRY;
                ((into, out), (wring, self::gust(wind[i], storms[i])))
            })
            .unzip();
        Air { wring, gust, wind, into, out }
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
    /// See `kept_over`, m/yr and a share.
    pub kept: (f32, f32),
}
impl Ground {
    fn share(&self, rain: f32, need: f32) -> f32 {
        let (r, d) = self.other.unwrap_or((rain, need));
        evaporated_share(0.5 * (rain + r), 0.5 * (need + d), self.reach) * (1.0 - self.kept.1)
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

/// Air that has cooled since the last step holds less vapour, and warmer air more. `cycle` passes vapour from cell to cell in too few rounds to find that out by itself: rain once lagged behind the cold, and fed ice as if it
/// were still warmer, a third too much in the ice ages. `warm` is how warm the air was then. This is a first guess, and no better than none after an impact or when a sun goes out.
pub(super) fn follow(vapour: &mut [f32], warm: &mut Vec<f32>, ground: &[Ground]) {
    for ((v, x), was) in vapour.iter_mut().zip(ground).zip(&*warm) {
        *v *= (capacity(x.air) / capacity(*was)).clamp(0.5, 2.0);
    }
    warm.clear();
    warm.extend(ground.iter().map(|x| x.air));
}
/// Move `vapour` towards balance and return the year's rain and evaporation, m/yr.
pub(super) fn cycle(g: &Grid, air: &Air, vapour: &mut Vec<f32>, ground: &[Ground], gmst: f32, sweeps: usize) -> Weather {
    // Constants of each cell: demand (from the sea into dry air), saturation, rain-out rate, and what leaves in proportion to the vapour there is.
    let cell: Vec<(f32, f32, f32, f32)> = (0..g.n)
        .into_par_iter()
        .with_min_len(1024)
        .map(|i| {
            let s = &ground[i];
            // Sunlight must supply the heat, so a warmer planet evaporates only ~2.5% more per degree, like `demand`.
            let need = if s.sea { SWEEP * air.gust[i] * capacity(s.temp - 0.6 * (gmst - 14.0)) * (1.0 - 0.9 * s.ice) } else { demand(s.temp, gmst) * (1.0 - 0.6 * s.ice) };
            let full = capacity(s.air);
            (need, full, air.wring[i], if s.sea { air.out[i] + need / full } else { air.out[i] })
        })
        .collect();
    let mut next = vapour.clone();
    for _ in 0..sweeps {
        let w = &*vapour;
        next.par_iter_mut().with_min_len(1024).enumerate().for_each(|(i, x)| {
            let (need, full, wring, out) = cell[i];
            // A pentagon gets nothing from a sixth neighbour.
            let from: f32 = g.ring[i].iter().zip(&air.into[i]).map(|(&j, a)| a * w[j as usize]).sum();
            let (r, more) = pours(w[i], full, wring);
            // Newton step on the rain, implicit in this cell. Evaporation from the sea falls to nothing as the air saturates.
            *x = if ground[i].sea {
                (from + need + more * w[i] - r) / (out + more)
            } else {
                let keep = 1.0 - ground[i].share(r, need);
                (from + ground[i].lakes + ground[i].kept.0 + keep * (more * w[i] - r)) / (out + more * keep).max(1e-6)
            };
        });
        std::mem::swap(vapour, &mut next);
    }
    let budget = |w: &[f32]| {
        let rain: Vec<f32> = (0..g.n).into_par_iter().with_min_len(1024).map(|i| pours(w[i], cell[i].1, cell[i].2).0).collect();
        let share: Vec<f32> = (0..g.n).into_par_iter().with_min_len(1024).map(|i| if ground[i].sea { 0.0 } else { ground[i].share(rain[i], cell[i].0) }).collect();
        let open: Vec<f32> = (0..g.n).map(|i| if ground[i].sea { (cell[i].0 * (1.0 - w[i] / cell[i].1)).max(0.0) } else { ground[i].lakes + ground[i].kept.0 }).collect();
        let (mut up, mut down) = (0f64, 0f64);
        for i in 0..g.n {
            up += (open[i] * g.area[i]) as f64;
            down += (rain[i] * (1.0 - share[i]) * g.area[i]) as f64;
        }
        ((up / down.max(1e-9)).clamp(0.2, 5.0) as f32, rain, share, open)
    };
    // The total in the air settles slowest, so set it right directly. Rain grows with about its cube.
    let off = budget(vapour).0.powf(0.25);
    vapour.iter_mut().for_each(|w| *w *= off);
    let (closure, mut rain, share, open) = budget(vapour);
    rain.iter_mut().for_each(|r| *r *= closure);
    let evap = (0..g.n).map(|i| open[i] + rain[i] * share[i]).collect();
    let damp = (0..g.n).map(|i| sat(vapour[i] / cell[i].1)).collect();
    // What ground would lose there, even where it is sea now: the sea may fall and leave it dry.
    let need = (0..g.n).into_par_iter().with_min_len(1024).map(|i| if ground[i].sea { demand(ground[i].temp, gmst) } else { cell[i].0 }).collect();
    Weather { need, rain, evap, damp, closure }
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
                Ground { temp, air: temp, sea: z.is_none(), ice: 0.0, reach: 1.0, lakes: 0.0, kept: (0.0, 0.0), other: None }
            })
            .collect()
    }
    #[test]
    fn dry_air_keeps_its_vapour_and_damp_air_does_not() {
        // Humidity, how fast low winds run together (1/day), mixing by storms (10^6 m^2/s) and how often a year all vapour rained out, as measured
        // (NCEP/NCAR and GPCP): the Sahara, the storm belts at sea and the Amazon.
        for (damp, meets, storms, really) in [(0.29, -0.04, 1.93, 5.1), (0.74, 0.01, 3.26, 70.7), (0.81, 0.133, 0.23, 53.3)] {
            let w = 0.02 * damp;
            let often = pours(w, 0.02, FRONTS * storms + LIFT * meets - DRY).0 / w;
            assert!((often / really).ln().abs() < 1.5f32.ln(), "all vapour rains out {often} times a year, really {really}");
        }
        // The solver steps along the slope of the law, so that must be right, also far below zero.
        for wring in [-300.0, -60.0, -20.0, 30.0] {
            for w in [0.0005, 0.004, 0.01, 0.025] {
                let slope = (pours(w * 1.01, 0.02, wring).0 - pours(w * 0.99, 0.02, wring).0) / (0.02 * w);
                let (rain, said) = pours(w, 0.02, wring);
                assert!(rain >= 0.0 && (said - slope).abs() < 0.02 * slope.abs() + 0.01, "{said} instead of {slope} at {w}, {wring}");
            }
        }
    }
    #[test]
    fn soil_keeps_the_water_of_winter_for_summer() {
        // Rain and demand of Yakutsk, of Rome and of a rainforest, summer first, m/yr.
        let halves = |rain: [f32; 2], need: [f32; 2], reach: f32, hold: f32| {
            let share = evaporated_share(0.5 * (rain[0] + rain[1]), 0.5 * (need[0] + need[1]), reach);
            let [a, b] = [kept_over(rain, need, reach, hold), kept_over([rain[1], rain[0]], [need[1], need[0]], reach, hold)];
            let out = [share * rain[0] * (1.0 - a.1) + a.0, share * rain[1] * (1.0 - b.1) + b.0];
            assert!((out[0] + out[1] - share * (rain[0] + rain[1])).abs() < 1e-6, "what one half saves the other must spend");
            out
        };
        let [warm, cold] = halves([0.35, 0.15], [0.75, 0.02], 1.5, 0.16);
        assert!(cold < 0.03 && warm > 0.3 && warm < 0.75, "Yakutsk evaporates {warm} in summer and {cold} in winter");
        let ([warm, cold], [more, _]) = (halves([0.4, 1.0], [1.3, 0.5], 0.5, 0.08), halves([0.4, 1.0], [1.3, 0.5], 0.5, 1.0));
        assert!(warm < cold && more > 1.3 * warm, "Rome evaporates {warm} in summer and {cold} in winter, as its soil holds only so much, or {more} with deep soil");
        let [warm, cold] = halves([2.0, 2.0], [1.2, 1.2], 2.0, 0.2);
        assert!((warm - cold).abs() < 1e-6, "a forest without seasons has none");
    }
    /// Storms on a planet that is as much colder towards the poles as the Earth.
    fn earthly(g: &Grid) -> Vec<f32> {
        g.pos.iter().map(|p| storms(90.0 * p.y.abs() * (1.0 - p.y * p.y).sqrt() / R_EARTH, p.y, 1.0)).collect()
    }
    fn settle(g: &Grid, s: &[Ground]) -> (Weather, Vec<f32>) {
        let mut w: Vec<f32> = s.iter().map(|s| 0.6 * capacity(s.temp)).collect();
        (cycle(g, &Air::new(g, &Belts::new(24.0, 14.0, 0.0), &vec![0.0; g.n], &earthly(g), |_| (V3::ZERO, V3::ZERO)), &mut w, s, 14.0, 1500), w)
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
                        Ground { temp: now, air: mean + 0.6 * (now - mean), sea, ice: smooth(-1.5, -7.0, now), reach: 1.0, lakes: 0.0, kept: (0.0, 0.0), other: None }
                    })
                    .collect();
                let mut w: Vec<f32> = s.iter().map(|s| 0.6 * capacity(s.air)).collect();
                cycle(&g, &Air::new(&g, &Belts::new(24.0, 14.0, sign), &vec![0.0; g.n], &earthly(&g), |_| (V3::ZERO, V3::ZERO)), &mut w, &s, 14.0, 1500).rain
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
