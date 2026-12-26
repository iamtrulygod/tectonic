//! Ocean currents and the heat they carry, on the coarse grid.
//!
//! Three kinds of flow, all driven by what the model already knows:
//!
//! - Gyres. Wind that turns water about sets whole basins circling: slowly through the interior, and back in a swift current along the
//!   western coast, because spin changes with latitude (Stommel 1948). One equation for the stream of water, solved as heat.rs solves warmth.
//! - Skimming. Wind drags the top of the sea along, turned aside by the spin (Ekman 1905). Trade winds so drive warm water away from the
//!   equator and from eastern coasts, and cool water wells up there.
//! - Overturning. Water sinks where the seas of each hemisphere are coldest. Surface water flows in from all connected seas, and cold water returns below. A slope of
//!   the sea's surface can only push water towards a pole along a coast, as the spin turns it aside elsewhere. So where the sea goes all the way round the
//!   planet none gets across, and what lies beyond stays cold, as Antarctica has since Drake Passage opened (Toggweiler & Samuels 1995).
//!
//! No water crosses a coast. What a current takes from one cell it brings to the next, so heat is conserved to the last digit.
//! Left out: currents that circle a whole continent, as around Antarctica, which carry hardly any heat across the parallels, and salt. A budget of salt
//! was tried (MODEL.md): it only sends water down in the right ocean if the rain on every ocean is right.
use super::heat::{self, Edges, Ties};
use super::*;
use std::f32::consts::PI;

/// Heat in 10^6 m^3/s of water for every degree, W, for a cell measured in km^2.
const WATER: f32 = 4.1e6;
/// Sea water freezes, C.
const FREEZES: f32 = -1.8;
/// Friction on the gyres, 1/s. It makes the western currents some 300 km wide, as narrow as the grid can show; real ones are 100. What they carry
/// follows from the wind and not from this.
const RUB: f32 = 6e-6;
/// Friction on the skimmed water, 1/s. It matters within 4 degrees of the equator, where the spin is not felt.
const CLING: f32 = 1e-5;
/// Share of the heat at the surface that a gyre carries, as it reaches deep into colder water.
const GYRE: f32 = 0.4;
/// Water that overturns when the seas are as much warmer than the places where it sinks as today, 10^6 m^3/s: some 18 sink in the North Atlantic and
/// 20 around Antarctica (Lumpkin & Speer 2007, from papers that cite them).
const DEEP: f32 = 40.0;
/// Water sinks where the sea is less than this much warmer than the coldest of its hemisphere, and a hemisphere whose sea is this much warmer than the
/// other's sinks nothing, C.
const SINKS: f32 = 4.0;
/// Distance over which water wells up again, km: nearly all over the seas.
const REACH: f32 = 12000.0;
/// Distance over which eddies carry warm water into a sea that is open all the way round the planet, km. Real ones mix water over some 100 to 300 km (from
/// memory). At 300 currents bring 0.14 PW across 58 S on the map of the Earth; about 0.3 are measured there, good to 0.15.
const EDDY: f32 = 300.0;
/// Depth down to which warm water is on its way to where it sinks, km: about the upper kilometre of the Atlantic (from memory).
const WARM: f32 = 1.0;

/// Push of a wind on the sea, N/m^2. `gust` is its speed with gusts.
pub(super) fn stress(wind: V3, gust: f32) -> V3 {
    wind * (1.2 * 1.3e-3 * gust)
}
pub(super) fn liquid(temp: f32) -> f32 {
    temp.max(FREEZES)
}

/// Latitudes looked at, one for each degree.
const RINGS: usize = 180;
/// How much stands in the way of water that would circle the planet, 0..1, at each degree of latitude from the south pole on. `height` is that of the
/// ground above the sea, km. Beside a coast a slope of the sea's surface can push water towards a pole; where the sea is open all the way round, nothing
/// holds such a slope. Over a shallow passage only the top of the water gets round.
pub(super) fn walls(g: &Grid, height: impl Fn(usize) -> f32) -> Vec<f32> {
    let mut wall = vec![0f32; RINGS];
    let half = 0.5 * (g.dx / R_EARTH).to_degrees();
    for i in 0..g.n {
        let high = (1.0 + height(i) / WARM).clamp(0.0, 1.0);
        if high > 0.0 {
            let y = g.pos[i].y.clamp(-1.0, 1.0).asin().to_degrees() + 90.0;
            for r in (y - 1.5 * half).max(0.0) as usize..=((y + 1.5 * half) as usize).min(RINGS - 1) {
                // It fades out over a quarter of a cell beyond its edge, as land does not end in line with its cells.
                let off = ((r as f32 + 0.5 - y).abs() - half) / (0.5 * half);
                wall[r] = wall[r].max(high * (1.0 - off).clamp(0.0, 1.0));
            }
        }
    }
    wall
}
/// Water that overturns, 10^6 m^3/s, where the seas have `mean` warmth and sink at `cold`, C. Contrast drives it, but water must also be mixed down
/// again elsewhere, which leaves the cube root (Bryan 1987). Today it is 19 C.
fn overturns(mean: f32, cold: f32) -> f32 {
    DEEP * ((mean - cold).max(0.0) / 19.0).cbrt()
}

#[derive(Clone, Default)]
pub struct Currents {
    /// Stream of the gyres and pull of the sinking water in each cell, 10^6 m^3/s.
    stream: Vec<f32>,
    pull: Vec<f32>,
    /// Share of the overturning water that sinks in each cell. It follows the cold with a lag.
    sinks: Vec<f32>,
    /// Water that crosses to each neighbour, 10^6 m^3/s: in gyres, skimmed off the top and on its way to sink.
    pub(super) round: Vec<[f32; 6]>,
    pub(super) skim: Vec<[f32; 6]>,
    pub(super) deep: Vec<[f32; 6]>,
    /// Temperature of the water that returns below the last two, C.
    pub(super) below: [f32; 2],
}
crate::fields!(Currents { stream, pull, sinks, round, skim, deep, below });
impl Currents {
    /// Follow the `push` of the wind on the sea (N/m^2) and the `warm`th above it (C). `land` is its share in each cell.
    pub(super) fn follow(&mut self, g: &Grid, e: &Edges, push: &[V3], warm: &[f32], land: &[f32], wall: &[f32], spin: f32) {
        if self.stream.len() != g.n {
            (self.stream, self.pull, self.sinks) = (vec![0.0; g.n], vec![0.0; g.n], vec![0.0; g.n]);
        }
        let sea: Vec<bool> = land.iter().map(|&l| l < 0.5).collect();
        let f = |y: f32| 4.0 * PI / 86164.0 * spin * y;
        let toward = |i: usize, j: usize| (g.pos[j] - g.pos[i]).norm();
        let shape = |i: usize, k: usize| g.elen[i][k] / g.dist[i][k];

        // Neither the gyres nor the overturning asks what the other does.
        let Currents { stream, pull, sinks, round, skim, deep, below: [mixed, cold_below] } = self;
        let gyres = || {
            // Gyres: friction and the change of spin balance the curl of the push. In units of 1/s times 10^6 m^3/s. Land stands still.
            let (mut ties, mut own, mut rhs) = (Ties::spreading(g, e, 0.0), vec![0.0; g.n], vec![0.0; g.n]);
            for i in 0..g.n {
                let mut here = 0.0;
                for (k, &j) in g.nb(i).iter().enumerate() {
                    let j = j as usize;
                    let (a, b) = e.sines(i, k);
                    ties.add(i, k, RUB * shape(i, k) + 0.5 * (f(b) - f(a)));
                    here += RUB * shape(i, k);
                    let along = g.pos[i].cross(toward(i, j));
                    // N/m^2 km / (kg/m^3) = m^3/s^2.
                    rhs[i] += ((push[i] + push[j]) * 0.5).dot(along) * g.elen[i][k] * 1e3 / 1025.0 * 1e-6;
                }
                ties.set_here(i, here);
                if !sea[i] {
                    (own[i], rhs[i]) = (1e6 * here, 0.0);
                }
            }
            heat::solve(g, &ties, &own, &rhs, stream, 5e-2);
            let s = &*stream;
            let corner = |i: usize, j: usize, l: usize| if sea[i] && sea[j] && sea[l] { (s[i] + s[j] + s[l]) / 3.0 } else { 0.0 };
            *round = (0..g.n)
                .map(|i| {
                    let m = g.nn[i] as usize;
                    let at = |k: usize| corner(i, g.ring[i][k % m] as usize, g.ring[i][(k + 1) % m] as usize);
                    std::array::from_fn(|k| if k < m { GYRE * (at(k) - at(k + m - 1)) } else { 0.0 })
                })
                .collect();

            // Skimming.
            *skim = skimmed(g, &sea, push, spin);
            // It sinks where it runs together, and that water comes up again elsewhere.
            let (mut sum, mut all) = (0.0, 1e-9);
            for i in (0..g.n).filter(|&i| sea[i]) {
                let sinks = -skim[i].iter().sum::<f32>();
                if sinks > 0.0 {
                    sum += sinks * liquid(warm[i]);
                    all += sinks;
                }
            }
            *mixed = sum / all;
        };
        let overturning = || {
            // Overturning. Each hemisphere sends down its own coldest water, and the one with the colder sea more of it. How large its cold sea is does not
            // matter: a wide one needs only sink more slowly. (Shared out by area, 70% sank around Antarctica, and the Atlantic carried half the heat it should.)
            let sum = |v: &dyn Fn(usize) -> f32| (0..g.n).filter(|&i| sea[i]).map(|i| g.area[i] * v(i)).sum::<f32>();
            let mean = sum(&|i| liquid(warm[i])) / sum(&|_| 1.0).max(1e-9);
            let half = |i: usize| (g.pos[i].y > 0.0) as usize;
            let coldest = [0, 1].map(|h| {
                let mut cold: Vec<(f32, f32)> = (0..g.n).filter(|&i| sea[i] && half(i) == h).map(|i| (liquid(warm[i]), g.area[i])).collect();
                cold.sort_by(|a, b| a.0.total_cmp(&b.0));
                let (area, mut seen) = (cold.iter().map(|c| c.1).sum::<f32>(), 0.0);
                cold.iter().find(|c| { seen += c.1; seen > 0.02 * area }).map_or(f32::INFINITY, |c| c.0)
            });
            let mut weight: Vec<f32> = (0..g.n).map(|i| if sea[i] { g.area[i] * (coldest[half(i)] + SINKS - liquid(warm[i])).max(0.0) } else { 0.0 }).collect();
            let share = coldest.map(|c| (coldest[0].min(coldest[1]) + SINKS - c).max(0.0));
            let whole = [0, 1].map(|h| (0..g.n).filter(|&i| half(i) == h).map(|i| weight[i]).sum::<f32>().max(1e-9));
            weight.iter_mut().enumerate().for_each(|(i, w)| *w *= share[half(i)] / whole[half(i)]);
            let all = weight.iter().sum::<f32>().max(1e-9);
            for i in 0..g.n {
                sinks[i] = if sea[i] { 0.5 * (sinks[i] + weight[i] / all) } else { 0.0 };
            }
            let all = sinks.iter().sum::<f32>().max(1e-9);
            sinks.iter_mut().for_each(|w| *w /= all);
            *cold_below = (0..g.n).map(|i| sinks[i] * liquid(warm[i])).sum::<f32>();
            let flow = overturns(mean, *cold_below);
            let mut ties = Ties::spreading(g, e, 0.0);
            let own: Vec<f32> = g.area.iter().map(|a| a / (REACH * REACH)).collect();
            // How far it is across all latitudes south of each, in degrees. Where the sea is open all the way round only eddies carry water, so that way counts for
            // much more. This once was a matter of yes or no, for rings 2 degrees wide: a cape that drifted by froze one pole and thawed the other.
            const STEP: f32 = 180.0 / RINGS as f32;
            let mut far = [0f32; RINGS + 1];
            (0..RINGS).for_each(|r| far[r + 1] = far[r] + STEP / lerp((EDDY / REACH).powi(2), 1.0, wall[r]));
            let lat: Vec<f32> = g.pos.iter().map(|p| p.y.clamp(-1.0, 1.0).asin().to_degrees()).collect();
            let upto = |y: f32| {
                let r = ((y + 90.0) / STEP).clamp(0.0, RINGS as f32 - 1e-3);
                lerp(far[r as usize], far[r as usize + 1], r.fract())
            };
            let ease = |i: usize, j: usize| {
                let (a, b) = (lat[i].min(lat[j]), lat[i].max(lat[j]));
                if b - a < 1e-3 {
                    return 1.0;
                }
                // Along a parallel nothing stands in the way.
                let across = ((b - a).to_radians() / (g.pos[j] - g.pos[i]).len()).min(1.0).powi(2);
                1.0 / lerp(1.0, (upto(b) - upto(a)) / (b - a), across)
            };
            for i in 0..g.n {
                let mut here = 0.0;
                for (k, &j) in g.nb(i).iter().enumerate() {
                    if sea[i] && sea[j as usize] {
                        let x = ease(i, j as usize) * shape(i, k);
                        ties.add(i, k, x);
                        here += x;
                    }
                }
                ties.set_here(i, here);
            }
            let rhs: Vec<f32> = sinks.iter().map(|w| flow * w).collect();
            // Solved less closely, a tenth of the water never came up again: errors of single cells were small, but all of one sign.
            heat::solve(g, &ties, &own, &rhs, pull, 5e-4);
            let p = &*pull;
            *deep = across(g, &sea, |i, j, k| (p[j] - p[i]) * ease(i, j) * shape(i, k));
        };
        rayon::join(gyres, overturning);
    }
    /// Hand the heat that the water carries to `add(cell, neighbour, water that leaves, C below)`.
    pub(super) fn each(&self, i: usize, k: usize) -> [(f32, f32); 3] {
        [(self.round[i][k], f32::NEG_INFINITY), (self.skim[i][k], self.below[0]), (self.deep[i][k], self.below[1])]
    }
    /// Heat in W/m^2 that `i` loses to its neighbour `k`, whose sea is `there` warm and its own `here`, as (constant, per degree here, per degree there).
    pub(super) fn takes(&self, g: &Grid, i: usize, k: usize, here: f32, there: f32) -> (f32, f32, f32) {
        if self.round.len() != g.n {
            return (0.0, 0.0, 0.0);
        }
        let mut sum = (0.0, 0.0, 0.0);
        for (water, below) in self.each(i, k) {
            let c = water * WATER / g.area[i];
            let from = if water > 0.0 { here } else { there };
            // What a gyre brings it also takes. Water that returns below is never warmer than what lies above it.
            let below = if below == f32::NEG_INFINITY { 0.0 } else if liquid(from) > below { below } else { continue };
            if from <= FREEZES {
                sum.0 += c * (FREEZES - below);
            } else {
                sum.0 -= c * below;
                if water > 0.0 { sum.1 += c } else { sum.2 += c }
            }
        }
        sum
    }
}
#[cfg(test)]
impl Currents {
    /// Heat carried north across a latitude (sine `y`), 10^15 W, in gyres, skimmed water and overturning water. `at` picks the cells.
    pub(super) fn north(&self, g: &Grid, warm: &[f32], y: f32, at: impl Fn(V3) -> bool) -> [f32; 3] {
        let mut sum = [0.0; 3];
        for i in (0..g.n).filter(|&i| g.pos[i].y < y && at(g.pos[i])) {
            for (k, &j) in g.nb(i).iter().enumerate().filter(|(_, &j)| g.pos[j as usize].y >= y) {
                for (s, (water, below)) in sum.iter_mut().zip(self.each(i, k)) {
                    let from = liquid(warm[if water > 0.0 { i } else { j as usize }]);
                    let below = if below == f32::NEG_INFINITY { 0.0 } else { below };
                    *s += water * WATER * 1e-9 * (from - below).max(if below == 0.0 { -99.0 } else { 0.0 });
                }
            }
        }
        sum
    }
}
/// Water that the wind pushes off across each edge, 10^6 m^3/s.
fn skimmed(g: &Grid, sea: &[bool], push: &[V3], spin: f32) -> Vec<[f32; 6]> {
    let top: Vec<V3> = (0..g.n)
        .map(|i| {
            let f = 4.0 * PI / 86164.0 * spin * g.pos[i].y;
            (push[i] * CLING + push[i].cross(g.pos[i]) * f) * (1.0 / (1025.0 * (CLING * CLING + f * f)))
        })
        .collect();
    // m^2/s km = 10^3 m^3/s.
    across(g, sea, |i, j, k| ((top[i] + top[j]) * 0.5).dot((g.pos[j] - g.pos[i]).norm()) * g.elen[i][k] * 1e-3)
}
/// How fast water rises from the deep to take the place of what a `wind`, m/s, pushes off, m/yr. Below zero it sinks.
pub(crate) fn wells_up(g: &Grid, sea: &[bool], wind: &[V3], spin: f32) -> Vec<f32> {
    let push: Vec<V3> = wind.iter().map(|&w| stress(w, 9.0)).collect();
    skimmed(g, sea, &push, spin).iter().zip(&g.area).map(|(s, a)| s.iter().sum::<f32>() / a * 3.156e7).collect()
}
/// The same flow seen from both sides of each edge between two seas.
fn across(g: &Grid, sea: &[bool], flow: impl Fn(usize, usize, usize) -> f32) -> Vec<[f32; 6]> {
    (0..g.n).map(|i| std::array::from_fn(|k| if k < g.nn[i] as usize && sea[i] && sea[g.ring[i][k] as usize] { flow(i, g.ring[i][k] as usize, k) } else { 0.0 })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(p: V3) -> (f32, f32) {
        (p.y.clamp(-1.0, 1.0).asin().to_degrees(), p.x.atan2(p.z).to_degrees())
    }
    /// Currents under Earth's belts of wind over a sea between two meridians, with a cap of land in the far south.
    fn flow(g: &Grid, land: impl Fn(f32, f32) -> bool) -> (Currents, Vec<f32>, Vec<f32>) {
        let e = Edges::new(g);
        let land: Vec<f32> = g.pos.iter().map(|&p| { let (a, b) = at(p); land(a, b) as u8 as f32 }).collect();
        let warm: Vec<f32> = g.pos.iter().map(|p| 28.0 - 34.0 * p.y * p.y).collect();
        let belts = super::super::winds::Belts::new(24.0, 14.0, 0.0);
        let push: Vec<V3> = g.pos.iter().map(|&p| stress(belts.wind(p), 9.0)).collect();
        let mut c = Currents::default();
        for _ in 0..12 {
            c.follow(g, &e, &push, &warm, &land, &walls(g, |i| if land[i] > 0.5 { 0.0 } else { -4.0 }), 1.0);
        }
        (c, warm, land)
    }
    fn basin(lat: f32, lon: f32) -> bool {
        lat < -70.0 || !(-60.0..20.0).contains(&lon)
    }

    #[test]
    fn no_water_crosses_a_coast_or_gets_lost() {
        let g = Grid::new(4);
        let (c, warm, land) = flow(&g, |lat, lon| basin(lat, lon) || (lat - 10.0).hypot(lon + 20.0) < 9.0);
        let mut most = [0f32; 3];
        for i in 0..g.n {
            let out: f32 = c.round[i].iter().sum();
            assert!(out.abs() < 1e-3, "a gyre leaves {out} million m3/s behind");
            for (k, &j) in g.nb(i).iter().enumerate() {
                let back = g.nb(j as usize).iter().position(|&x| x as usize == i).unwrap();
                for (n, (here, there)) in c.each(i, k).iter().zip(c.each(j as usize, back)).enumerate() {
                    assert!((here.0 + there.0).abs() < 1e-2, "{} leaves one cell and {} enters the next", here.0, -there.0);
                    assert!(here.0 == 0.0 || land[i] < 0.5 && land[j as usize] < 0.5, "water runs ashore");
                    most[n] = most[n].max(here.0.abs());
                }
            }
        }
        assert!(most.iter().all(|m| (0.05..80.0).contains(m)), "strongest currents {most:?}");
        // All the water that sinks wells up again.
        let sea = |v: &dyn Fn(usize) -> f32| (0..g.n).filter(|&i| land[i] < 0.5).map(|i| (g.area[i] * v(i)) as f64).sum::<f64>();
        let down = overturns((sea(&|i| liquid(warm[i])) / sea(&|_| 1.0)) as f32, c.below[1]) as f64;
        let up = sea(&|i| c.pull[i]) / (REACH * REACH) as f64;
        assert!((up / down - 1.0).abs() < 0.02, "{down} million m3/s sink and {up} well up");
    }
    /// Trade winds and westerlies set northern seas turning clockwise, and what drifts south over the whole basin comes back along its western coast.
    #[test]
    fn gyres_return_along_western_coasts() {
        let g = Grid::new(4);
        let (c, _, _) = flow(&g, basin);
        for (lat, sign) in [(30.0f32, 1.0), (-30.0, -1.0)] {
            // Water that crosses this latitude towards the pole, by longitude.
            let y = lat.to_radians().sin();
            let mut lanes = [0f32; 8];
            for i in (0..g.n).filter(|&i| g.pos[i].y < y) {
                for (k, &j) in g.nb(i).iter().enumerate().filter(|(_, &j)| g.pos[j as usize].y >= y) {
                    let lon = at((g.pos[i] + g.pos[j as usize]).norm()).1;
                    if (-60.0..20.0).contains(&lon) {
                        lanes[((lon + 60.0) / 10.0) as usize] += sign * c.round[i][k];
                    }
                }
            }
            assert!(lanes[..2].iter().sum::<f32>() > 2.0 && lanes[3..].iter().sum::<f32>() < -2.0, "at {lat}: {lanes:?}");
            assert!(lanes.iter().sum::<f32>().abs() < 0.1, "as much must return as leaves: {lanes:?}");
        }
    }
    /// Trade winds part the water along the equator and cold water wells up.
    #[test]
    fn the_equator_is_cooled_from_below() {
        let g = Grid::new(4);
        let (mut c, warm, land) = flow(&g, basin);
        // Without the other two, which also take heat past here.
        (c.round, c.deep) = (vec![[0.0; 6]; g.n], vec![[0.0; 6]; g.n]);
        let gain = |lo: f32, hi: f32| {
            let on: Vec<usize> = (0..g.n).filter(|&i| land[i] < 0.5 && (lo..hi).contains(&at(g.pos[i]).0.abs())).collect();
            let sum: f32 = on.iter().flat_map(|&i| g.nb(i).iter().enumerate().map(move |(k, &j)| (i, k, j as usize))).map(|(i, k, j)| {
                let (fixed, own, theirs) = c.takes(&g, i, k, warm[i], warm[j]);
                -(fixed + own * warm[i] + theirs * warm[j]) * g.area[i]
            }).sum();
            sum / on.iter().map(|&i| g.area[i]).sum::<f32>()
        };
        let (middle, sides) = (gain(0.0, 6.0), gain(12.0, 40.0));
        assert!(middle < -15.0 && sides > 1.0, "currents bring {middle} W/m2 to the equator and {sides} beyond");
    }
    /// A wide cold sea does not take the sinking water away from a narrow one at the other pole, but a warm one gets none.
    #[test]
    fn water_sinks_in_the_cold_of_both_hemispheres() {
        let g = Grid::new(4);
        let e = Edges::new(&g);
        let land: Vec<f32> = g.pos.iter().map(|&p| { let (lat, lon) = at(p); (lat > 40.0 && !(-120.0..0.0).contains(&lon)) as u8 as f32 }).collect();
        let north = |north_pole: f32| {
            let warm: Vec<f32> = g.pos.iter().map(|p| 28.0 - (28.0 - if p.y > 0.0 { north_pole } else { -6.0 }) * p.y * p.y).collect();
            let mut c = Currents::default();
            for _ in 0..12 {
                c.follow(&g, &e, &vec![V3::ZERO; g.n], &warm, &land, &walls(&g, |i| if land[i] > 0.5 { 0.0 } else { -4.0 }), 1.0);
            }
            assert!((c.sinks.iter().sum::<f32>() - 1.0).abs() < 1e-4);
            (0..g.n).filter(|&i| g.pos[i].y > 0.0).map(|i| c.sinks[i]).sum::<f32>()
        };
        let (cold, mild, warm) = (north(-6.0), north(-2.0), north(8.0));
        assert!((cold - 0.5).abs() < 0.05 && (0.02..0.45).contains(&mild) && warm < 1e-3, "{cold}, {mild} and {warm} of the water sink in the north");
    }
    /// Seas that run all the way round keep warm water from the pole, the wider they are the better, and a bridge of land lets it through. It must not take a
    /// mere degree to shut the way: that once made the ice at the poles come and go.
    #[test]
    fn an_open_ring_of_sea_cuts_off_the_pole() {
        let g = Grid::new(4);
        let e = Edges::new(&g);
        let land: Vec<f32> = g.pos.iter().map(|&p| { let (lat, lon) = at(p); (lat < -72.0 || lat > -50.0 && basin(lat, lon) || lat < 0.0 && (-75.0..-60.0).contains(&lon)) as u8 as f32 }).collect();
        let warm: Vec<f32> = g.pos.iter().map(|p| 28.0 - 34.0 * p.y * p.y).collect();
        // Heat that overturning water brings across 50 S when there is no land over some degrees south of it, PW.
        let past = |open: usize| {
            let wall: Vec<f32> = (0..RINGS).map(|r| if (40 - open..40).contains(&r) { 0.0 } else { 1.0 }).collect();
            let mut c = Currents::default();
            for _ in 0..12 {
                c.follow(&g, &e, &vec![V3::ZERO; g.n], &warm, &land, &wall, 1.0);
            }
            -c.north(&g, &warm, (-50f32).to_radians().sin(), |_| true)[2]
        };
        let heat = [0, 1, 2, 4, 8, 16].map(past);
        eprintln!("heat past open rings of 0, 1, 2, 4, 8 and 16 degrees: {heat:.3?} PW");
        assert!(heat.windows(2).all(|w| w[1] < w[0]) && heat[0] > 0.05, "{heat:?}");
        assert!(heat[1] > 0.2 * heat[0] && heat[5] < 0.1 * heat[0], "{heat:?}");
    }
    /// Shallow straits let little water round the planet, and land shuts the way only at its own latitudes.
    #[test]
    fn walls_stand_where_the_sea_is_shallow() {
        let g = Grid::new(5);
        let wall = |deep: f32| walls(&g, |i| if g.pos[i].y > 0.0 { -4.0 } else if g.pos[i].z > 0.0 && g.pos[i].x.abs() < 0.07 { -deep } else { -4.0 });
        let (dry, shallow, deep) = (wall(0.0), wall(0.3), wall(2.0));
        assert!(dry[5..88].iter().all(|&w| w > 0.7) && dry[93..].iter().all(|&w| w == 0.0), "{dry:?}");
        assert!(shallow[5..88].iter().zip(&dry[5..88]).all(|(s, d)| (s - 0.7 * d).abs() < 1e-3) && deep.iter().all(|&w| w == 0.0), "{shallow:?} {deep:?}");
    }
}
