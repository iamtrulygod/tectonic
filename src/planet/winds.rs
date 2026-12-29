//! Prevailing winds. The mean along each parallel comes from three circulation cells per hemisphere that follow the planet's spin, warmth and
//! seasons. All that differs along a parallel, monsoons included, comes from one balance of forces driven by the temperature map.
//!
//! The standing highs and lows of the tropics are left out. Worked out from the heat that the air has to spare (Neelin & Held 1987, Gill
//! 1980), they made neither rain nor temperature any better on a map of the Earth, and its winds slightly worse.
use super::heat::{self, Edges, Ties};
use super::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// Half-year mean of a sine wave of unit height.
pub(super) const HALF_YEAR: f32 = 0.64;
/// Push of the pressure under warm air, m^2/s^2 per degree: the weight that a layer 2.6 km deep loses, felt by half of it on average. Lindzen & Nigam
/// (1987) take a layer 3 km deep.
const PULL: f32 = 45.0;
/// Days in which friction and mixing would stop the low air. Off an ice sheet the flow is shallow and drags harder.
const DRAG: f32 = 2.5;
const ICE_DRAG: f32 = 0.77;
/// Speed at which pressure evens out where air piles up, m/s.
const WAVES: f32 = 40.0;
/// Coriolis parameter at the pole for a 24 h day, 1/s.
const CORIOLIS: f32 = 1.458e-4;
/// How much colder the air low over an ice sheet is than its surroundings, C.
const CHILL: f32 = 10.0;
const DAY: f32 = 86400.0;
/// Share of the vapour in a shallow outflow of cold air that air returning above brings back.
pub(super) const RETURNS: f32 = 0.7;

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
    /// Latitude where the trade winds meet, degrees. It strays into the summer half.
    pub meet: f32,
    /// Seasonal shift of the outer edges, degrees.
    shift: f32,
    /// Poleward edges of the Hadley and Ferrel cells on the equinoxes, degrees.
    pub hadley: f32,
    pub ferrel: f32,
    /// Spin relative to today.
    pub spin: f32,
}
/// How far from the equator the trades can be made to meet, degrees.
const STRAY: f32 = 6.0;
impl Belts {
    /// `season` is +1 in northern summer, -1 in southern, 0 for the mean. A faster spin narrows the
    /// cells: in proportion to 1/spin in the theory of Held & Hou (1980), more weakly in full
    /// circulation models; the square root lies between. Warmth widens them 0.7% per degree.
    pub fn new(day: f32, gmst: f32, season: f32) -> Belts {
        let spin = 24.0 / day;
        let k = spin.powf(-0.5) * (1.0 + 0.007 * (gmst - 14.0)).clamp(0.8, 1.25);
        Belts { meet: STRAY * season, shift: 3.0 * season, hadley: (30.0 * k).min(45.0), ferrel: (62.0 * k).min(75.0), spin }
    }
    /// Hemisphere of the circulation (+1 north of where the trades meet) and position in its
    /// cells: 0..1 Hadley, 1..2 Ferrel, 2..3 polar.
    fn cell(&self, lat: f32) -> (f32, f32) {
        let meet = self.meet;
        let h = if lat >= meet { 1.0 } else { -1.0 };
        let shift = self.shift * h;
        let (e1, e2) = (self.hadley + shift, self.ferrel + shift);
        let (l, m) = (lat * h, meet * h);
        let x = if l < e1 { (l - m) / (e1 - m) } else if l < e2 { 1.0 + (l - e1) / (e2 - e1) } else { 2.0 + (l - e2) / (90.0 - e2) };
        (h, x)
    }
    /// Wind to the east and away from where the trades meet, m/s, and the hemisphere.
    fn blow(&self, lat: f32) -> (f32, f32, f32) {
        let (h, c) = self.cell(lat);
        let (zonal, merid) = if c < 1.0 {
            // The spin turns them less near the equator, but the wind there blows from the east all the same.
            // It must not
            // jump where the trades meet: one side of that line once blew twice as hard, and a row of cells there got odd rain.
            let turn = (lat.abs() / 5.0).clamp(0.5, 1.0);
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
        self.blow(lat).0
    }
    /// Low-level wind, m/s: trades, westerlies, polar easterlies.
    pub fn wind(&self, x: V3) -> V3 {
        let (e, n) = x.east_north();
        let (zonal, merid, h) = self.blow(x.y.clamp(-1.0, 1.0).asin().to_degrees());
        e * zonal + n * (merid * h)
    }
    /// The same, and the part of it that is undone by air returning above it. The cold outflow from the poles is
    /// shallow, so it takes little vapour away; storms bring in far more.
    pub fn wind_and_undone(&self, x: V3) -> (V3, V3) {
        let (e, n) = x.east_north();
        let lat = x.y.clamp(-1.0, 1.0).asin().to_degrees();
        let (zonal, merid, h) = self.blow(lat);
        let back = if self.cell(lat).1 < 2.0 { 0.0 } else { merid };
        (e * zonal + n * (merid * h), n * (back * h * RETURNS))
    }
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

/// Wind that the push `force`, m/s^2, keeps up against friction, `drag` per second, while the spin turns it aside.
fn turned(force: V3, up: V3, drag: f32, spin: f32) -> V3 {
    let f = CORIOLIS * spin * up.y;
    (force * drag + force.cross(up) * f) * (1.0 / (drag * drag + f * f))
}

/// Wind between places of unequal warmth, m/s, on the coarse grid: monsoons, the pull of rainy continents, and the flow onto warm water. `warm` is how
/// much warmer each place is in this season than the rest of its latitude, C.
///
/// Three forces are in balance: pressure, friction and the turning of the planet, e v + f k x v = -grad p. Pressure is low under warm air and high
/// where air piles up, p = -PULL warm - K div v (Lindzen & Nigam 1987; the same equations as Gill 1980). Putting the wind of the first into the second
/// leaves one equation for `press`, p over `PULL`, C, which starts from the last state.
pub(super) fn driven(g: &Grid, e: &Edges, warm: &[f32], spin: f32, press: &mut Vec<f32>) -> Vec<V3> {
    let drag = 1.0 / (DRAG * DAY);
    let radius = R_EARTH * 1000.0;
    // 1 / K, times the planet's radius squared, 1/s.
    let back = drag * (radius / WAVES).powi(2);
    let slip = |y: f32| 1.0 / (drag * drag + (CORIOLIS * spin * y).powi(2));
    let mut ties = Ties::spreading(g, e, 0.0);
    for i in 0..g.n {
        let m = g.nn[i] as usize;
        let mut here = 0.0;
        for k in 0..m {
            let y = 0.5 * (g.pos[i].y + g.pos[g.ring[i][k] as usize].y);
            // Air crosses an edge down the slope of the pressure, and along it where the pressure differs between the edge's two ends. Each end is
            // the mean of the three cells that meet there. Both cells reckon the same, so what one loses the other gains.
            let down = drag * slip(y) * e.tie(i, k);
            let aside = CORIOLIS * spin * y * slip(y) * R_EARTH * R_EARTH / g.area[i] / 3.0;
            ties.add(i, k, down);
            ties.add(i, (k + 1) % m, aside);
            ties.add(i, (k + m - 1) % m, -aside);
            here += down;
        }
        ties.set_here(i, here);
    }
    if press.len() != g.n {
        *press = vec![0.0; g.n];
    }
    let rhs: Vec<f32> = warm.iter().map(|t| -back * t).collect();
    // A row that is hardly off can hide a broad pattern that is far off: at 0.01 C the wind came out half as strong as it should.
    heat::solve(g, &ties, &vec![back; g.n], &rhs, press, 1e-4);
    (0..g.n).map(|i| turned(g.grad(i, |j| press[j]) * (-PULL / 1000.0), g.pos[i], drag, spin)).collect()
}

/// Cold air that flows off ice sheets (`icy`, share covered), m/s, on the coarse grid.
pub(super) fn off_ice(cg: &Grid, icy: &[f32], spin: f32) -> Vec<V3> {
    (0..cg.n)
        .map(|i| {
            let v = turned(cg.grad(i, |j| icy[j]) * (-CHILL * PULL / 1000.0), cg.pos[i], 1.0 / (ICE_DRAG * DAY), spin);
            v * (8.0 / v.len().max(8.0))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn blown(cg: &Grid, warm: impl Fn(usize) -> f32, spin: f32) -> Vec<V3> {
        driven(cg, &Edges::new(cg), &(0..cg.n).map(warm).collect::<Vec<_>>(), spin, &mut vec![])
    }
    /// Wind that `land` causes when it warms and cools more than the sea.
    fn monsoon(cg: &Grid, land: &[f32], season: f32) -> Vec<V3> {
        blown(cg, |i| season * cg.pos[i].y.signum() * HALF_YEAR * (swing(cg.pos[i].y, land[i]) - swing(cg.pos[i].y, 0.0)), 1.0)
    }
    fn east(w: V3, p: V3) -> f32 {
        w.dot(p.east_north().0)
    }
    fn north(w: V3, p: V3) -> f32 {
        w.dot(p.east_north().1)
    }

    #[test]
    fn winds_do_not_jump_from_one_latitude_to_the_next() {
        for season in [-1.0, 0.0, 1.0] {
            let b = Belts::new(24.0, 14.0, season);
            let at = |k: i32| b.wind(V3::from_lat_lon(k as f32 * 0.02, 50.0));
            for k in -4400..4400 {
                let jump = (at(k + 1) - at(k)).len();
                assert!(jump < 0.1, "the wind changes by {jump} m/s within 2 km at latitude {}", k as f32 * 0.02);
            }
        }
    }
    /// Rain follows how fast winds run together. Taken from the corners of coarse triangles alone, that jumped at every edge, and the triangles showed
    /// on the map of plants.
    #[test]
    fn the_triangles_of_the_coarse_grid_do_not_show() {
        let (cg, g) = (Grid::new(4), Grid::new(7));
        let mut rng = Rng::new(3);
        let warm: Vec<f32> = (0..cg.n).map(|_| rng.range(-8.0, 8.0)).collect();
        let wind = blown(&cg, |i| warm[i], 1.0);
        // The largest jump of the convergence between neighbours, over its usual size.
        let jump = |fine: Vec<V3>| {
            let meets: Vec<f32> = (0..g.n)
                .map(|i| g.nb(i).iter().enumerate().map(|(k, &j)| -g.elen[i][k] * ((fine[i] + fine[j as usize]) * 0.5).dot((g.pos[j as usize] - g.pos[i]).norm())).sum::<f32>() / g.area[i])
                .collect();
            let size = (meets.iter().map(|x| x * x).sum::<f32>() / g.n as f32).sqrt();
            let jumps: f64 = (0..g.n).flat_map(|i| g.nb(i).iter().map(move |&j| (i, j as usize))).map(|(i, j)| ((meets[i] - meets[j]) / size).powi(4) as f64).sum();
            (jumps / (6 * g.n) as f64).powf(0.25)
        };
        let corners = jump(g.pos.iter().map(|&x| { let (c, w) = cg.bary(x); (0..3).fold(V3::ZERO, |s, k| s + wind[c[k] as usize] * w[k]) }).collect());
        let blend = jump(g.pos.iter().map(|&x| { let (c, w) = cg.blend(x); (0..12).fold(V3::ZERO, |s, k| s + wind[c[k] as usize] * w[k]) }).collect());
        println!("jumps between neighbours: {corners:.2} from the corners of triangles, {blend:.2} blended");
        assert!(blend < 0.6 * corners, "{blend} against {corners}");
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
        // Trades that cross into the summer half were once turned all the way round, on every ocean and not just where a monsoon blows.
        for season in [-1.0, -0.5, 0.0, 0.5, 1.0] {
            let (b, x) = (Belts::new(24.0, 14.0, season), V3::from_lat_lon(0.0, 50.0));
            println!("on the equator the wind blows {:.1} m/s to the east in season {season}", east(b.wind(x), x));
            assert!(east(b.wind(x), x) < -1.0, "on the equator the wind blows {:.1} m/s to the east in season {season}", east(b.wind(x), x));
        }
    }

    #[test]
    fn cells_follow_spin_warmth_and_season() {
        assert!((day_length(0.0) - 24.0).abs() < 1e-3 && (day_length(-1500.0) - 19.4).abs() < 0.2 && day_length(-4000.0) < 13.0);
        assert!((day_length(300.0) - 24.0).abs() < 2.0, "the future continues smoothly");
        let edge = |day, gmst| Belts::new(day, gmst, 0.0).hadley;
        assert!((edge(24.0, 14.0) - 30.0).abs() < 1e-3);
        assert!((19.0..25.0).contains(&edge(12.5, 14.0)), "young Earth's tropics were narrower");
        assert!(edge(24.0, 24.0) > 31.5);
        assert!(Belts::new(24.0, 14.0, 1.0).meet > 3.0 && Belts::new(24.0, 14.0, -1.0).meet < -3.0);
    }

    /// Without spin, warmth in proportion to the sine of latitude has an exact answer: p = -warm / (1 + 2 K / (e R^2)), and the wind is -grad p / e.
    #[test]
    fn balance_of_forces_matches_an_exact_solution() {
        let cg = Grid::new(4);
        let edges = Edges::new(&cg);
        let mut press = vec![];
        let v = driven(&cg, &edges, &cg.pos.iter().map(|p| 10.0 * p.y).collect::<Vec<_>>(), 0.0, &mut press);
        let (e, r) = (1.0 / (DRAG * DAY), R_EARTH * 1000.0);
        let p = 10.0 / (1.0 + 2.0 * (WAVES / (e * r)).powi(2));
        let most = PULL * p / (e * r);
        for i in 0..cg.n {
            let y = cg.pos[i].y;
            assert!((press[i] + p * y).abs() < 0.01 * p, "pressure {} instead of {}", press[i], -p * y);
            // The slope of a map read from six neighbours is good to some 6%.
            let off = (north(v[i], cg.pos[i]) - most * (1.0 - y * y).max(0.0).sqrt()).hypot(east(v[i], cg.pos[i]));
            assert!(off < 0.07 * most, "wind is {off} m/s off, the strongest is {most}");
        }
        // The spin alone does no work: what the pressure gives, friction takes. So the wind blows towards low pressure everywhere on a turning planet too,
        // and as much air streams together as apart.
        let warm: Vec<f32> = cg.pos.iter().map(|p| 10.0 * (3.0 * p.x).sin() * p.z).collect();
        let v = driven(&cg, &edges, &warm, 1.0, &mut press);
        assert!((0..cg.n).all(|i| v[i].dot(cg.grad(i, |j| press[j])) <= 1e-9));
        let (sum, size) = (0..cg.n).fold((0f64, 0f64), |(s, a), i| {
            let x = ((press[i] + warm[i]) * cg.area[i]) as f64;
            (s + x, a + x.abs())
        });
        assert!(sum.abs() < 0.01 * size, "air is made or lost: {sum} of {size}");
    }

    /// Warm ground on the equator draws in easterlies from a long way off and westerlies from a shorter way. Beside it the air drifts towards the poles,
    /// and on its western side a low turns on either half of the planet (Gill 1980).
    #[test]
    fn warm_equator_draws_wind_in_from_both_sides() {
        let cg = Grid::new(4);
        let v = blown(&cg, |i| 5.0 * (-(cg.pos[i] - V3::from_lat_lon(0.0, 0.0)).len().powi(2) / 0.06).exp(), 1.0);
        let at = |lat: f32, lon: f32| {
            let i = cg.nearest(V3::from_lat_lon(lat, lon)) as usize;
            (east(v[i], cg.pos[i]), north(v[i], cg.pos[i]))
        };
        assert!(at(0.0, 25.0).0 < -0.5 && at(0.0, -25.0).0 > 0.5, "{:?} {:?}", at(0.0, 25.0), at(0.0, -25.0));
        assert!(-at(0.0, 60.0).0 > 1.5 * at(0.0, -60.0).0, "{:?} {:?}", at(0.0, 60.0), at(0.0, -60.0));
        for s in [1.0, -1.0] {
            assert!(s * at(12.0 * s, 5.0).1 > 0.1 && s * at(12.0 * s, -40.0).1 < -0.1, "{:?} {:?}", at(12.0 * s, 5.0), at(12.0 * s, -40.0));
        }
    }

    #[test]
    fn summer_monsoon_blows_onto_a_warm_continent() {
        let cg = Grid::new(4);
        // Land north of 20 N between 60 and 130 E, like Asia.
        let land: Vec<f32> = cg.pos.iter().map(|p| (p.y.asin().to_degrees() > 20.0 && (60.0..130.0).contains(&p.x.atan2(p.z).to_degrees())) as u8 as f32).collect();
        let l = landness(&cg, &land);
        let p = V3::from_lat_lon(17.0, 95.0);
        let i = cg.nearest(p) as usize;
        // The winds as the simulation adds them.
        let wind = |season: f32| Belts::new(24.0, 14.0, season).wind(cg.pos[i]) + monsoon(&cg, &l, season)[i];
        let (summer, winter) = (wind(1.0), wind(-1.0));
        let turn = summer - winter;
        assert!(north(turn, cg.pos[i]) > 0.5, "summer should turn the wind towards the land: {} E {} N", east(turn, cg.pos[i]), north(turn, cg.pos[i]));
        assert!(north(winter, cg.pos[i]) < -0.5 && east(winter, cg.pos[i]) < -1.0, "winter wind should blow from the north-east");
        // The Pacific keeps its trade winds all year.
        let far = V3::from_lat_lon(17.0, -120.0);
        assert!(east(Belts::new(24.0, 14.0, 1.0).wind(far), far) < -2.0);
        assert!(monsoon(&cg, &vec![0.0; cg.n], 1.0).iter().all(|v| v.len() < 1e-3), "no land, no pull");
        // Air flows onto the continent in summer and off it in winter, all along its edge.
        let inward = |season: f32| -> f32 {
            let v = monsoon(&cg, &l, season);
            let over = |i: usize, k: usize| cg.elen[i][k] * ((v[i] + v[cg.nb(i)[k] as usize]) * 0.5).dot((cg.pos[cg.nb(i)[k] as usize] - cg.pos[i]).norm());
            (0..cg.n).filter(|&i| land[i] > 0.5).map(|i| (0..cg.nb(i).len()).map(|k| -over(i, k)).sum::<f32>()).sum()
        };
        assert!(inward(1.0) > 0.0 && inward(-1.0) < 0.0, "summer {}, winter {}", inward(1.0), inward(-1.0));
        // Air sinks over an ice sheet and flows out on all sides.
        let p = V3::from_lat_lon(72.0, 0.0);
        let ice = landness(&cg, &cg.pos.iter().map(|x| (x.dot(p) > 0.985) as u8 as f32).collect::<Vec<_>>());
        let out = off_ice(&cg, &ice, 1.0);
        let rim: f32 = (0..cg.n).filter(|&i| (0.96..0.985).contains(&cg.pos[i].dot(p))).map(|i| out[i].dot((cg.pos[i] - p).tangent(cg.pos[i]).norm())).sum();
        assert!(rim > 0.0, "cold air should flow off the ice");
    }
}
