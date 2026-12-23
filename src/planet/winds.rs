//! Prevailing winds: three circulation cells per hemisphere that follow the planet's spin, warmth and
//! seasons, and monsoons driven by land heating and cooling faster than sea.
use super::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// Half-year mean of a sine wave of unit height.
pub(super) const HALF_YEAR: f32 = 0.64;
/// Pressure fall over warm ground, Pa per degree, felt through the depth of air that holds vapour.
/// About 80 at the surface; aloft the flow returns, so less counts.
const PULL: f32 = 32.0;
/// Surface friction, 1/s, and Coriolis parameter at the pole for a 24 h day.
const DRAG: f32 = 1.5e-5;
const CORIOLIS: f32 = 1.458e-4;
/// Share of the vapour in a shallow outflow of cold air that is not brought back by air returning above.
const SHALLOW: f32 = 0.3;

/// Length of the day, hours. The Moon's tides slow the spin; it stalled near 19.5 h between 2 and 1
/// billion years ago (Mitchell & Kirscher 2023). The Archean values are extrapolated.
pub fn day_length(t: f32) -> f32 {
    const H: [(f32, f32); 6] = [(-4000.0, 12.5), (-2500.0, 17.0), (-2000.0, 19.3), (-1000.0, 19.5), (-620.0, 21.9), (0.0, 24.0)];
    let k = H.partition_point(|h| h.0 < t).clamp(1, H.len() - 1);
    let (a, b) = (H[k - 1], H[k]);
    a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0)
}

/// The pattern of winds in one season.
#[derive(Clone, Debug)]
pub struct Belts {
    /// Latitude where the trade winds meet, degrees, in sectors of longitude. Over sea it strays a
    /// few degrees into the summer half; over land it follows the heat, as far as 25 N in Asia.
    pub meet: [f32; SECTORS],
    /// Seasonal shift of the outer edges, degrees.
    shift: f32,
    /// Poleward edges of the Hadley and Ferrel cells on the equinoxes, degrees.
    pub hadley: f32,
    pub ferrel: f32,
    /// Spin relative to today.
    pub spin: f32,
}
const SECTORS: usize = 36;
/// How far from the equator the trades can be made to meet, degrees: over sea, and more over land.
const STRAY: (f32, f32) = (6.0, 20.0);
const BELT_REACH: f32 = STRAY.0 + STRAY.1;
impl Belts {
    /// `season` is +1 in northern summer, -1 in southern, 0 for the mean. A faster spin narrows the
    /// cells: in proportion to 1/spin in the theory of Held & Hou (1980), more weakly in full
    /// circulation models; the square root lies between. Warmth widens them 0.7% per degree.
    pub fn new(day: f32, gmst: f32, season: f32) -> Belts {
        let spin = 24.0 / day;
        let k = spin.powf(-0.5) * (1.0 + 0.007 * (gmst - 14.0)).clamp(0.8, 1.25);
        Belts { meet: [STRAY.0 * season; SECTORS], shift: 3.0 * season, hadley: (30.0 * k).min(45.0), ferrel: (62.0 * k).min(75.0), spin }
    }
    /// Draw the meeting line over land heated by the summer sun. `land` is its share around each cell.
    pub(super) fn follow_land(mut self, cg: &Grid, land: &[f32], season: f32) -> Belts {
        let mut hot = [0f32; SECTORS];
        let mut all = [1e-6f32; SECTORS];
        for i in 0..cg.n {
            let lat = cg.pos[i].y.clamp(-1.0, 1.0).asin().to_degrees() * season.signum();
            if (10.0..45.0).contains(&lat) {
                let s = (sector(cg.pos[i]) + 0.5) as usize % SECTORS;
                hot[s] += land[i];
                all[s] += 1.0;
            }
        }
        // Continents 40 degrees wide act as one.
        for s in 0..SECTORS {
            let near = |v: &[f32; SECTORS]| (0..5).map(|k| v[(s + SECTORS + k - 2) % SECTORS]).sum::<f32>();
            self.meet[s] += season * STRAY.1 * near(&hot) / near(&all);
        }
        self
    }
    fn meet_at(&self, x: V3) -> f32 {
        let s = sector(x);
        let k = s as usize;
        lerp(self.meet[k % SECTORS], self.meet[(k + 1) % SECTORS], s.fract())
    }
    /// Hemisphere of the circulation (+1 north of where the trades meet) and position in its
    /// cells: 0..1 Hadley, 1..2 Ferrel, 2..3 polar.
    fn cell(&self, lat: f32, meet: f32) -> (f32, f32) {
        let h = if lat >= meet { 1.0 } else { -1.0 };
        let shift = self.shift * h;
        let (e1, e2) = (self.hadley + shift, self.ferrel + shift);
        let (l, m) = (lat * h, meet * h);
        let x = if l < e1 { (l - m) / (e1 - m) } else if l < e2 { 1.0 + (l - e1) / (e2 - e1) } else { 2.0 + (l - e2) / (90.0 - e2) };
        (h, x)
    }
    /// Wind to the east and away from where the trades meet, m/s, and the hemisphere.
    fn blow(&self, lat: f32, meet: f32) -> (f32, f32, f32) {
        let (h, c) = self.cell(lat, meet);
        let (zonal, merid) = if c < 1.0 {
            // Trades that cross the equator are turned the other way: the south-west monsoon.
            let turn = (lat * h / 5.0).clamp(-0.6, 1.0);
            (-6.0 * (c * FRAC_PI_2).cos() * turn, -(c * PI).sin())
        } else if c < 2.0 {
            (7.0 * ((c - 1.0) * PI).sin(), 0.8 * ((c - 1.0) * PI).sin())
        } else {
            (-2.5 * ((c - 2.0) * PI).sin(), -0.7 * ((c - 2.0) * PI).sin())
        };
        (zonal, merid, h)
    }
    /// Mean wind along a parallel, m/s to the east.
    pub(super) fn along(&self, lat: f32) -> f32 {
        self.blow(lat, self.meet.iter().sum::<f32>() / SECTORS as f32).0
    }
    /// Low-level wind, m/s: trades, westerlies, polar easterlies.
    pub fn wind(&self, x: V3) -> V3 {
        let (e, n) = x.east_north();
        let (zonal, merid, h) = self.blow(x.y.clamp(-1.0, 1.0).asin().to_degrees(), self.meet_at(x));
        e * zonal + n * (merid * h)
    }
    /// Part of the wind that is undone by air returning above it. The cold outflow from the poles is
    /// shallow, so it takes little vapour away; storms bring in far more.
    pub fn undone(&self, x: V3) -> V3 {
        let lat = x.y.clamp(-1.0, 1.0).asin().to_degrees();
        let (h, c) = self.cell(lat, self.meet_at(x));
        let merid = if c < 2.0 { 0.0 } else { -0.7 * ((c - 2.0) * PI).sin() };
        x.east_north().1 * (merid * h * (1.0 - SHALLOW))
    }
    /// Rising air rains out faster, sinking air slower. Over the poles air sinks too, but it has cooled on
    /// the way there and storms lift it: vapour stays up some 11 days (0.2 m/yr falls from 6 mm).
    pub fn rise(&self, x: V3) -> f32 {
        let lat = x.y.clamp(-1.0, 1.0).asin().to_degrees();
        let meet = self.meet_at(x);
        let (_, c) = self.cell(lat, meet);
        0.2 + (-((lat - meet) / 11.0).powi(2)).exp() + 0.7 * (-((c - 1.65) / 0.52).powi(2)).exp() + 0.6 * smooth(1.9, 2.5, c)
    }
}

/// Longitude in units of a sector, 0 to `SECTORS`.
fn sector(x: V3) -> f32 {
    (x.x.atan2(x.z) / (2.0 * PI)).rem_euclid(1.0).min(0.999_999) * SECTORS as f32
}

/// How warm the warmest month is above the yearly mean, degC, from latitude and the share of land
/// within ~1000 km: a rough rule for tests. The simulation works it out in heat.rs.
#[cfg(test)]
pub(super) fn swing(y: f32, land: f32) -> f32 {
    y.abs() * (5.0 + 26.0 * land.powf(1.5))
}

/// Smooth share of land around each coarse cell.
pub(super) fn landness(cg: &Grid, land: &[f32]) -> Vec<f32> {
    let mut a = land.to_vec();
    for _ in 0..2 {
        a = (0..cg.n).map(|i| (a[i] * 2.0 + cg.nb(i).iter().map(|&j| a[j as usize]).sum::<f32>()) / (2 + cg.nb(i).len()) as f32).collect();
    }
    a
}

/// Wind between air masses of unequal warmth, m/s, on the coarse grid: towards continents in summer,
/// away from them in winter, and always off ice sheets (`icy`, share covered). `warm` is how much warmer each
/// place is this season than others at its latitude, C, beyond how it differs all year. The flow balances
/// `PULL` against drag and spin. The second value is the part undone above, as in `Belts::undone`.
///
/// Heated land in the tropics is left out. There it already moves the line where the trades meet
/// (`Belts::follow_land`), and that is the monsoon; pulling on the air as well would count it twice.
pub(super) fn thermal(cg: &Grid, warm: &[f32], icy: &[f32], spin: f32) -> Vec<(V3, V3)> {
    (0..cg.n)
        .map(|i| {
            let outside = smooth(BELT_REACH, BELT_REACH + 14.0, cg.pos[i].y.clamp(-1.0, 1.0).asin().to_degrees().abs());
            let f = CORIOLIS * spin * cg.pos[i].y;
            let flow = |warmer: V3| {
                let push = warmer * (PULL / 1.1 / 1000.0);
                (push * DRAG + push.cross(cg.pos[i]) * f) * (1.0 / (DRAG * DRAG + f * f))
            };
            let off_ice = flow(cg.grad(i, |j| icy[j]) * -10.0);
            let v = flow(cg.grad(i, |j| warm[j]) * outside) + off_ice;
            let gust = 8.0 / v.len().max(8.0);
            (v * gust, off_ice * (gust * (1.0 - SHALLOW)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn thermal(cg: &Grid, land: &[f32], icy: &[f32], season: f32, spin: f32) -> Vec<(V3, V3)> {
        let warm = |i: usize| season * cg.pos[i].y.signum() * HALF_YEAR * (swing(cg.pos[i].y, land[i]) - swing(cg.pos[i].y, 0.0));
        super::thermal(cg, &(0..cg.n).map(warm).collect::<Vec<_>>(), icy, spin)
    }
    fn east(w: V3, p: V3) -> f32 {
        w.dot(p.east_north().0)
    }
    fn north(w: V3, p: V3) -> f32 {
        w.dot(p.east_north().1)
    }

    /// The wind belts were once off by 15 degrees, with westerlies over the Sahara.
    #[test]
    fn winds_blow_the_right_way() {
        let b = Belts::new(24.0, 14.0, 0.0);
        for s in [1.0, -1.0] {
            let at = |lat: f32| V3::from_lat_lon(lat * s, 50.0);
            assert!(east(b.wind(at(12.0)), at(12.0)) < -3.0, "trades blow from the east");
            assert!(east(b.wind(at(45.0)), at(45.0)) > 3.0, "mid-latitude winds blow from the west");
            assert!(east(b.wind(at(76.0)), at(76.0)) < -1.0, "polar winds blow from the east");
            assert!(north(b.wind(at(15.0)), at(15.0)) * s < -0.5, "trades converge on the equator");
            assert!(north(b.wind(at(45.0)), at(45.0)) * s > 0.5, "westerlies lean poleward");
        }
        assert!(b.rise(V3::from_lat_lon(0.0, 0.0)) > 3.0 * b.rise(V3::from_lat_lon(26.0, 0.0)), "air should sink over the subtropics");
    }

    #[test]
    fn cells_follow_spin_warmth_and_season() {
        assert!((day_length(0.0) - 24.0).abs() < 1e-3 && (day_length(-1500.0) - 19.4).abs() < 0.2 && day_length(-4000.0) < 13.0);
        assert!((day_length(300.0) - 24.0).abs() < 2.0, "the future continues smoothly");
        let edge = |day, gmst| Belts::new(day, gmst, 0.0).hadley;
        assert!((edge(24.0, 14.0) - 30.0).abs() < 1e-3);
        assert!((19.0..25.0).contains(&edge(12.5, 14.0)), "young Earth's tropics were narrower");
        assert!(edge(24.0, 24.0) > 31.5);
        assert!(Belts::new(24.0, 14.0, 1.0).meet[0] > 3.0 && Belts::new(24.0, 14.0, -1.0).meet[0] < -3.0);
    }

    #[test]
    fn summer_monsoon_blows_onto_a_warm_continent() {
        let cg = Grid::new(4);
        // Land north of 20 N between 60 and 130 E, like Asia.
        let land: Vec<f32> = cg.pos.iter().map(|p| (p.y.asin().to_degrees() > 20.0 && (60.0..130.0).contains(&p.x.atan2(p.z).to_degrees())) as u8 as f32).collect();
        let l = landness(&cg, &land);
        let p = V3::from_lat_lon(17.0, 95.0);
        let i = cg.nearest(p) as usize;
        let none = vec![0.0; cg.n];
        // The winds as the simulation adds them.
        let wind = |season: f32| Belts::new(24.0, 14.0, season).follow_land(&cg, &l, season).wind(cg.pos[i]) + thermal(&cg, &l, &none, season, 1.0)[i].0;
        let (summer, winter) = (wind(1.0), wind(-1.0));
        assert!(north(summer, cg.pos[i]) > 0.0 && east(summer, cg.pos[i]) > 1.0, "summer wind should come from the south-west: {} E {} N", east(summer, cg.pos[i]), north(summer, cg.pos[i]));
        // Halfway to the equator the air is still streaming north, across it.
        let gulf = V3::from_lat_lon(7.0, 95.0);
        let flow = Belts::new(24.0, 14.0, 1.0).follow_land(&cg, &l, 1.0).wind(gulf);
        assert!(north(flow, gulf) > 0.7 && east(flow, gulf) > 1.0, "{} E {} N", east(flow, gulf), north(flow, gulf));
        assert!(north(winter, cg.pos[i]) < -0.5 && east(winter, cg.pos[i]) < -1.0, "winter wind should blow from the north-east");
        // The Pacific keeps its trade winds all year.
        let far = V3::from_lat_lon(17.0, -120.0);
        assert!(east(Belts::new(24.0, 14.0, 1.0).follow_land(&cg, &l, 1.0).wind(far), far) < -2.0);
        assert!(thermal(&cg, &none, &none, 1.0, 1.0).iter().all(|v| v.0.len() < 1e-3), "no land, no pull");
        // The monsoon was once counted twice: by the shifted belts and by the pull of the land.
        let pull = thermal(&cg, &l, &none, 1.0, 1.0);
        let lat = |i: usize| cg.pos[i].y.asin().to_degrees();
        assert!((0..cg.n).filter(|&i| lat(i).abs() < BELT_REACH).all(|i| pull[i].0.len() < 1e-3), "the land pulls where the belts already carry the monsoon");
        let hottest = (0..SECTORS).map(|s| Belts::new(24.0, 14.0, 1.0).follow_land(&cg, &vec![1.0; cg.n], 1.0).meet[s]).fold(0.0, f32::max);
        assert!(hottest <= BELT_REACH + 1e-3, "the belts reach {hottest}, beyond where the pull starts");
        // Beyond the belts it does act: air flows onto the continent in summer and off it in winter.
        let inward = |season: f32| -> f32 {
            let v = thermal(&cg, &l, &none, season, 1.0);
            (0..cg.n).filter(|&i| lat(i) > 42.0 && (0.2..0.8).contains(&l[i])).map(|i| v[i].0.dot(cg.grad(i, |j| l[j]).norm())).sum()
        };
        assert!(inward(1.0) > 1.0 && inward(-1.0) < -1.0, "summer {}, winter {}", inward(1.0), inward(-1.0));
        // Air sinks over an ice sheet and flows out on all sides.
        let p = V3::from_lat_lon(72.0, 0.0);
        let ice = landness(&cg, &cg.pos.iter().map(|x| (x.dot(p) > 0.985) as u8 as f32).collect::<Vec<_>>());
        let out = thermal(&cg, &none, &ice, 1.0, 1.0);
        let rim: f32 = (0..cg.n).filter(|&i| (0.96..0.985).contains(&cg.pos[i].dot(p))).map(|i| out[i].0.dot((cg.pos[i] - p).tangent(cg.pos[i]).norm())).sum();
        assert!(rim > 0.0, "cold air should flow off the ice");
    }
}
