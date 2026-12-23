//! What becomes of sunlight over land: how much the ground and the clouds send back, and how much of the rest goes into
//! evaporating water instead of warming the air. Forests are dark, which warms, but they also water the air, which cools the
//! ground and feeds clouds. The amounts come from the plants and the water cycle, so nothing here is set by hand for an age.
//!
//! The energy balance of climate.rs already holds the land of today, averaged. Everything here is the difference from that.
use super::climate::*;
use super::*;

/// Share of sunlight that clear air sends back, what a full deck of cloud adds, and what air soaks up. In the one-layer model of
/// Donohoe & Battisti (2011) these give the 184-189 W/m^2 that reach land and the 136 that it keeps (Wild et al. 2015).
const AIR: f32 = 0.09;
const DECK: f32 = 0.26;
const SOAK: f32 = 0.22;
/// Heat that a full deck of cloud keeps in, W/m^2: ~26 for today's two thirds.
const BLANKET: f32 = 39.0;
/// Today's land: what it reflects without snow, its cloud, and evaporation over what the air could take up (0.5 m of ~1.1 m a year).
const LAND: f32 = 0.20;
const CLOUD: f32 = 0.55;
const WET: f32 = 0.45;
const WOOD: f32 = 0.4;
/// Heat that turns a metre of water to vapour in a year, W/m^2.
const LATENT: f32 = 77.6;
/// Snow on open ground and under trees (0.23-0.26 for snowy needle forest in a MODIS study known only from a search summary; open snow from memory).
const SNOW: f32 = 0.70;
const SNOWY_WOOD: f32 = 0.25;
/// Share of snow's extra glare that a forest hides, from the values above under average cloud.
pub(super) const VEIL: f32 = 0.75;
/// Heat that a degree of extra warmth on land sends to space and to the sea, W/m^2.
const SPREAD: f32 = COOLING + BREEZE;
/// Tall trees stir the air, which cools the ground by about this much, C, compared with grass (Davin & de Noblet-Ducoudre 2010: 0.29 C over
/// the planet, all of it on land). It takes sunshine: `SUNNY` is what today's land keeps, W/m^2.
const STIR: f32 = 1.0;
const SUNNY: f32 = 136.0;

/// Humidity of the air over land in water.rs when the planet is like today's, and in it a sky as cloudy as today's. Its deserts have 0.5
/// and its rainforests 0.9, which get 15-20% and ~80% of cloud, as the Sahara and the Congo do (from memory).
const DAMP: f32 = 0.745;
/// Cloud cover from the humidity of the whole column of air.
pub fn cloud(damp: f32) -> f32 {
    (CLOUD + 1.55 * (damp - DAMP)).clamp(0.05, 0.95)
}

/// Share of sunlight that goes back to space, and the share that arrives at the ground, counting light that bounces between the two.
fn sky(ground: f32, cloud: f32) -> (f32, f32) {
    let air = AIR + DECK * cloud;
    let through = 1.0 - air - SOAK;
    let bounce = 1.0 / (1.0 - ground * air);
    (air + ground * through * through * bounce, through * bounce)
}
/// Heat that the ground radiates away for good, W/m^2 (FAO-56, eq. 39). `clear` is sunlight over that of a clear sky. The formula was
/// made for today's climates; in hotter, damper air it would turn round and heat the ground, so it stops short of that.
fn glow(temp: f32, damp: f32, clear: f32) -> f32 {
    // Below -150 C there is no vapour to speak of, and its formula breaks down.
    let vapour = damp * 0.6108 * (17.27 * temp / (temp + 237.3)).min(9.0).exp() * smooth(-150.0, -140.0, temp);
    5.67e-8 * (temp + KELVIN).max(0.0).powi(4) * (0.34 - 0.14 * vapour.sqrt()).max(0.05) * (1.35 * clear.min(1.0) - 0.35).max(0.05)
}

/// The land of one cell against the average land of today in the same place.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Shine {
    /// Extra share of sunlight sent back to space.
    pub glare: f32,
    /// Extra heat kept in by clouds, W/m^2.
    pub kept: f32,
    /// Extra sunlight kept by the ground here less extra heat radiated away, W/m^2.
    pub gains: f32,
    /// Heat that drier ground and stiller air leave to warm the place, W/m^2. That warmth stays on land and costs the planet nothing, so
    /// neither does it cool the sea.
    pub dries: f32,
}
/// `snow` is the share of the year with snow, `need` what the air could take up and `evap` what it got, m/yr.
#[derive(Clone, Copy, Debug)]
pub(super) struct Place {
    pub cover: Cover,
    pub sun: f32,
    pub temp: f32,
    pub snow: f32,
    pub damp: f32,
    pub rain: f32,
    pub need: f32,
    pub evap: f32,
}
impl Place {
    /// Share of sunlight that the ground reflects, over the year.
    fn ground(&self) -> f32 {
        let bare = self.cover.reflects(self.rain / self.need.max(0.02));
        let snowy = lerp(SNOW, SNOWY_WOOD, self.cover.wood);
        lerp(bare, snowy, self.snow)
    }
    /// Sunlight kept by the ground, heat radiated away and heat left for the air, W/m^2.
    fn budget(&self) -> [f32; 3] {
        let (ground, cloud) = (self.ground(), cloud(self.damp));
        let down = sky(ground, cloud).1;
        let kept = self.sun * (1.0 - ground) * down;
        let lost = glow(self.temp, self.damp, down / sky(ground, 0.0).1);
        [kept, lost, kept - lost - LATENT * self.evap]
    }
    pub fn shine(&self) -> Shine {
        let (ground, over) = (self.cover.reflects(self.rain / self.need.max(0.02)), cloud(self.damp));
        let [kept, lost, _] = self.budget();
        // Today's average land in the same sunlight, warmth and snow.
        let old = lerp(LAND, lerp(SNOW, SNOWY_WOOD, WOOD), self.snow);
        let down = sky(old, CLOUD).1;
        let usual = self.sun * (1.0 - old) * down - glow(self.temp, DAMP, down / sky(old, 0.0).1);
        Shine {
            glare: sky(ground, over).0 - sky(LAND, CLOUD).0,
            kept: BLANKET * (over - CLOUD),
            gains: kept - lost - usual,
            dries: LATENT * (WET * self.need - self.evap) + SPREAD * STIR * (WOOD - self.cover.wood) * (kept / SUNNY).min(1.5),
        }
    }
}

impl Cover {
    /// Share of sunlight reflected without snow (MODIS: Myhre et al. 2005; Gao et al. 2005). Deserts reflect 0.35, but wet soil and rock
    /// about half that; moss and crusts of microbes are dark too (assumed). `wet` is rain over what the air could take up.
    pub fn reflects(&self, wet: f32) -> f32 {
        let bare = lerp(0.35, 0.19, smooth(0.0, 0.6, wet));
        let left = (1.0 - self.wood - self.herb - self.moss - self.mats).max(0.0);
        0.12 * self.wood + 0.175 * self.herb + 0.16 * self.moss + bare.min(0.2) * self.mats + bare * left
    }
}

/// How far air goes before it has taken on the warmth of the ground below, km: a layer 1.5 km deep (1800 kJ/m^2 per degree) in a wind of
/// 5 m/s loses its own warmth at `SPREAD` in two days.
const CARRY: f32 = 800.0;
/// Winds carry warmth to cooler places near by: own = w - CARRY^2 d2w/dx2. None is gained or lost.
fn even_out(g: &Grid, own: &[f32]) -> Vec<f32> {
    let reach = CARRY * CARRY;
    let mut w = own.to_vec();
    for _ in 0..60 {
        w = (0..g.n)
            .map(|i| {
                let (mut from, mut ties) = (own[i], 1.0);
                for (k, &j) in g.nb(i).iter().enumerate() {
                    let tie = reach * g.elen[i][k] / (g.dist[i][k] * g.area[i]);
                    from += tie * w[j as usize];
                    ties += tie;
                }
                from / ties
            })
            .collect();
    }
    w
}

impl Sim {
    fn ground_at(&self, i: usize) -> Place {
        let y = self.g.pos[i].y;
        let [a, b] = &self.seasons;
        let need = (0.5 * (a.need[i] + b.need[i])).max(0.02);
        // The water cycle is a step behind and may still hold what evaporated when this was sea, so work out what land evaporates in the
        // same rain. It cannot be more than the air takes up.
        let evap = self.precip[i] * water::evaporated_share(self.precip[i], need, self.cover[i].reach()) + self.lake_evap[i];
        Place {
            cover: self.cover[i],
            sun: self.clim.sun(y),
            temp: self.temp[i],
            snow: self.clim.snowy(y),
            damp: self.damp[i],
            rain: self.precip[i],
            need,
            evap: evap.min(need),
        }
    }
    /// Ground without a sheet of ice.
    fn open(&self, i: usize) -> bool {
        !self.sea[i] && self.ice[i] <= 0.05
    }
    /// How the land differs from today's, for the bands of the energy balance and for each place.
    pub(super) fn shine(&self) -> Vec<Shine> {
        if self.steps == 0 {
            return vec![Shine::default(); self.g.n];
        }
        (0..self.g.n).into_par_iter().with_min_len(1024).map(|i| if self.open(i) { self.ground_at(i).shine() } else { Shine::default() }).collect()
    }
    /// Ease `warmth` towards the balance of each place. What the band gains as a whole belongs to climate.rs, so of that only the spread
    /// within the band counts here.
    pub(super) fn spread_heat(&mut self, shine: &[Shine]) {
        let mut mean = vec![(0f32, 0f32); BANDS];
        for i in 0..self.g.n {
            let m = &mut mean[band_of(self.g.pos[i].y)];
            *m = (m.0 + self.g.area[i] * shine[i].gains, m.1 + self.g.area[i]);
        }
        let mean: Vec<f32> = mean.iter().map(|m| m.0 / m.1.max(1.0)).collect();
        // Gather on the coarse grid, let winds even it out, and give it back.
        let (cg, c2f) = (self.cg.clone(), self.c2f.clone());
        let (mut own, mut all) = (vec![0f32; cg.n], vec![0f32; cg.n]);
        for i in 0..self.g.n {
            let extra = shine[i].dries + shine[i].gains - along(&mean, self.g.pos[i].y);
            for (&c, w) in c2f[i].0.iter().zip(c2f[i].1) {
                own[c as usize] += w * extra * self.g.area[i];
                all[c as usize] += w * self.g.area[i];
            }
        }
        own.iter_mut().zip(&all).for_each(|(x, a)| *x /= a.max(1.0));
        // As a share of warmth in kelvin, which stays above -1 however it is averaged or eased.
        let air: Vec<f32> = even_out(&cg, &own)
            .iter()
            .zip(&cg.pos)
            .map(|(&heat, p)| place_warmth(along(&self.clim.band, p.y) + KELVIN, self.clim.forcing, heat))
            .collect();
        // Slowly enough for the water cycle to follow: each acts on what the other did a step ago.
        let rate = 1.0 - (-self.dt / 2.0).exp();
        for i in 0..self.g.n {
            let goal: f32 = (0..3).map(|k| air[c2f[i].0[k] as usize] * c2f[i].1[k]).sum();
            self.warmth[i] += (goal - self.warmth[i]) * rate;
        }
    }
    /// How much warmer the ground makes this place than others at its latitude, C.
    pub fn ground_warmth(&self, i: usize) -> f32 {
        (along(&self.clim.band, self.g.pos[i].y) + KELVIN) * self.warmth[i]
    }
    pub(super) fn mean_warmth(&self) -> f32 {
        (0..self.g.n).map(|i| self.ground_warmth(i) * self.g.area[i]).sum::<f32>() / self.g.area.iter().sum::<f32>()
    }
    /// Averages over land without ice: reflectivity of the ground, cloud, humidity, evaporation over need, and in W/m^2 sunlight kept,
    /// heat radiated, evaporation and heat left for the air; then extra glare, heat kept by clouds and local warmth.
    pub fn land_heat(&self) -> [f32; 11] {
        let shine = self.shine();
        let (mut sum, mut all) = ([0f32; 11], 0.0);
        for i in (0..self.g.n).filter(|&i| self.open(i)) {
            let p = self.ground_at(i);
            let b = p.budget();
            let x = [p.ground(), cloud(p.damp), p.damp, p.evap / p.need, b[0], b[1], LATENT * p.evap, b[2], shine[i].glare, shine[i].kept, (shine[i].dries + shine[i].gains) / SPREAD];
            sum.iter_mut().zip(x).for_each(|(s, x)| *s += x * self.g.area[i]);
            all += self.g.area[i];
        }
        sum.map(|s| s / all.max(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planet::life::Biota;

    #[test]
    fn winds_even_out_warmth_and_lose_none() {
        let g = Grid::new(4);
        let spot = v3(0.3, 0.5, 0.8).norm();
        // A desert 1100 km across the middle, 10 C too warm.
        let own: Vec<f32> = g.pos.iter().map(|p| if p.dot(spot) > 0.985 { 10.0 } else { 0.0 }).collect();
        let w = even_out(&g, &own);
        let sum = |v: &[f32]| v.iter().zip(&g.area).map(|(x, a)| x * a).sum::<f32>();
        assert!((sum(&w) / sum(&own) - 1.0).abs() < 0.02, "{} of {}", sum(&w), sum(&own));
        let at = |km: f32| w[g.nearest((spot + spot.east_north().0 * (km / R_EARTH)).norm()) as usize];
        assert!((3.0..8.0).contains(&at(0.0)) && at(1500.0) < 0.5 * at(0.0) && at(6000.0) < 0.02 * at(0.0), "{} {} {}", at(0.0), at(1500.0), at(6000.0));
        let flat = even_out(&g, &vec![3.0; g.n]);
        assert!(flat.iter().all(|x| (x - 3.0).abs() < 1e-3));
    }
    /// The energy balance of the bands has already warmed a band that keeps more sunlight. The ground may only share that out.
    #[test]
    fn sunlight_is_not_counted_twice() {
        let mut s = Sim::new(crate::params::Params { level: 4, seed: 1, ..Default::default() });
        s.dt = 50.0;
        let east = |i: usize, s: &Sim| s.g.pos[i].x > 0.0;
        let light: Vec<Shine> = (0..s.g.n).map(|i| Shine { gains: if east(i, &s) { 50.0 } else { 0.0 }, ..Default::default() }).collect();
        s.spread_heat(&light);
        assert!(s.mean_warmth().abs() < 0.05, "light added {} C", s.mean_warmth());
        assert!((0..s.g.n).any(|i| s.ground_warmth(i) > 1.5), "one side should still be warmer");
        // Dry ground, on the other hand, warms the surface at no cost to the planet.
        let dry: Vec<Shine> = (0..s.g.n).map(|i| Shine { dries: if east(i, &s) { 2.0 * SPREAD } else { 0.0 }, ..Default::default() }).collect();
        s.spread_heat(&dry);
        assert!((s.mean_warmth() - 1.0).abs() < 0.05, "{}", s.mean_warmth());
    }
    /// A coast fresh from the sea once kept the sea's evaporation, and a sudden cold wrung water from the air that counted as more of it.
    #[test]
    fn land_never_evaporates_more_than_the_air_takes_up() {
        let mut s = Sim::new(crate::params::Params { level: 3, seed: 1, t_start: -20.0, ..Default::default() });
        s.step();
        for i in 0..s.g.n {
            (s.evap[i], s.precip[i]) = (20000.0, [0.0, 0.5, 40.0][i % 3]);
            let p = s.ground_at(i);
            assert!((0.0..=p.need).contains(&p.evap) && p.need < 6.0, "{p:?}");
            let x = p.shine();
            assert!((x.dries + x.gains).abs() < 40.0 * SPREAD, "{x:?}");
        }
    }
    fn pure(wood: f32, herb: f32) -> Cover {
        Cover { wood, herb, flowers: 1.0, ..Default::default() }
    }
    /// The planet's mean temperature and that of land by band when all of it carries `cover`. `part` keeps some of what cover does.
    fn planted(cover: Cover, part: impl Fn(Shine, Shine) -> Shine) -> (f32, Vec<f32>) {
        let forest = pure(1.0, 0.0);
        Climate::on_even_land(0.0, |c, y, temp| {
            let need = water::demand(temp, 14.0);
            let rain = 1.1 * need;
            let one = |cover: Cover| {
                let evap = rain * water::evaporated_share(rain, need, cover.reach());
                Place { cover, sun: c.sun(y), temp, snow: c.snowy(y), damp: DAMP, rain, need, evap }.shine()
            };
            (part(one(cover), one(forest)), cover.wood)
        })
    }
    /// Davin & de Noblet-Ducoudre (2010) turned all forests into grass in a model of air, sea and land. The planet cooled by 1.0 C: 1.36 C from
    /// more reflected sunlight, less 0.24 C from less evaporation and 0.29 C from smoother ground. The tropics warmed by 0.5-1 C.
    #[test]
    fn clearing_every_forest_cools_the_planet_but_warms_the_tropics() {
        let all = |a: Shine, _: Shine| a;
        let (forest, before) = planted(pure(1.0, 0.0), all);
        let (grass, after) = planted(pure(0.0, 1.0), all);
        let (bare, _) = planted(Cover::default(), all);
        let light = planted(pure(0.0, 1.0), |a, wood| Shine { dries: wood.dries, ..a }).0 - forest;
        // Bands have equal areas: the middle third lies within 20 degrees of the equator.
        let mean = |v: &[f32], pick: &dyn Fn(f32) -> bool| {
            let v: Vec<f32> = v.iter().enumerate().filter(|(i, _)| pick((((*i as f32 + 0.5) / BANDS as f32) * 2.0 - 1.0).abs())).map(|x| *x.1).collect();
            v.iter().sum::<f32>() / v.len() as f32
        };
        let change = |pick: &dyn Fn(f32) -> bool| mean(&after, pick) - mean(&before, pick);
        let (low, high) = (change(&|y| y < 0.342), change(&|y| y > 0.77));
        eprintln!("forest {forest:.2} grass {:+.2} (by light {light:+.2}) bare {:+.2} tropics {low:+.2} beyond 50 degrees {high:+.2}", grass - forest, bare - forest);
        assert!((11.0..18.0).contains(&forest));
        assert!((-1.6..-0.5).contains(&(grass - forest)) && (-2.0..-0.9).contains(&light), "{} {light}", grass - forest);
        assert!((0.1..1.3).contains(&low) && (-4.5..-1.0).contains(&high), "{low} {high}");
    }
    /// The ground once heated itself in hot damp air, until the temperature had no value.
    #[test]
    fn heat_leaves_the_ground_in_any_climate() {
        // Bitterly cold air holds no vapour that could keep heat in.
        for k in [5.0, 20.0, 40.0, 100.0f32] {
            let share = glow(k - KELVIN, 1.0, 1.0) / (5.67e-8 * k.powi(4));
            assert!((0.33..0.35).contains(&share), "{k} K: {share}");
        }
        for temp in [-90.0, -20.0, 15.0, 40.0, 60.0, 120.0] {
            for damp in [0.02, 0.5, 1.0] {
                for clear in [0.0, 0.5, 1.0] {
                    let lost = glow(temp, damp, clear);
                    assert!(lost > 0.0 && lost < 250.0, "{temp} C, humidity {damp}, sun {clear}: {lost} W/m2");
                }
            }
        }
    }
    /// A whole history on a coarse grid, about a minute.
    fn grown(seed: u64) -> Sim {
        let mut s = Sim::new(crate::params::Params { level: 4, seed, ..Default::default() });
        while s.t < 0.0 {
            s.step();
            // Cooling once wrung water from the air, which counted as more evaporation and more cooling, to -106,000 C.
            let far = (0..s.g.n).fold(0f32, |m, i| m.max(s.ground_warmth(i).abs()));
            assert!(far < 12.0 && s.clim.gmst.is_finite(), "{} Myr: the ground makes a place {far} C warmer or colder", s.t);
        }
        s
    }
    #[test]
    #[ignore = "prints a table"]
    fn what_each_kind_of_land_does() {
        let mut s = grown(1);
        let (base, ppm) = (s.clim.gmst + s.clim.local, s.clim.co2);
        let k = s.stats.last().unwrap();
        eprintln!("land {:.2} T {:.1} rain {:.2} forest {:.2} green {:.2} ice {:.2}", k.land, k.temp, k.rain, k.forest, k.green, k.ice);
        eprintln!("ground cloud damp evap/need kept lost evap left | glare kept warm  (Earth: 0.25 0.55 - 0.45 136 66 38 32)");
        eprintln!("as grown  {:?} humidity at sea {:.2}", s.land_heat().map(|x| (x * 1000.0).round() / 1000.0), (0..s.g.n).filter(|&i| s.sea[i]).map(|i| s.damp[i]).sum::<f32>() / s.sea.iter().filter(|x| **x).count() as f32);
        let mut damp: Vec<f32> = (0..s.g.n).filter(|&i| s.open(i)).map(|i| s.damp[i]).collect();
        damp.sort_by(f32::total_cmp);
        eprintln!("humidity of land, tenths: {:?}", (0..=10).map(|k| (damp[(damp.len() - 1) * k / 10] * 100.0).round()).collect::<Vec<_>>());
        for i in (0..s.g.n).filter(|&i| s.open(i)).step_by(67) {
            let p = s.ground_at(i);
            eprintln!("lat {:4.0} T {:5.1} rain {:4.2} need {:4.2} evap {:4.2} damp {:4.2} wood {:4.2} herb {:4.2} snow {:4.2} glare {:6.3} warms {:6.2} warmth {:5.2}", s.g.pos[i].y.asin().to_degrees(), p.temp, p.rain, p.need, p.evap, p.damp, p.cover.wood, p.cover.herb, p.snow, p.shine().glare, p.shine().dries / SPREAD, s.ground_warmth(i));
        }
        let grown = Biota::at(0.0, 0.0, 1.0);
        let wet = grown.grow(&crate::planet::life::Site { temp: 20.0, swing: 2.0, rain: [3.0; 2], thirst: [1.0; 2], banks: 0.0, sand: 0.3 });
        let grass = Cover { wood: 0.0, herb: 1.0, ..wet };
        let mut run = |name: &str, c: Option<Cover>| {
            s.planted = c;
            for _ in 0..12 {
                s.clim.log_o2 = 0.0;
                s.clim.hold(ppm);
                s.climate_step();
            }
            let land = |f: &dyn Fn(usize) -> f32| (0..s.g.n).filter(|&i| !s.sea[i]).map(|i| f(i) * s.g.area[i]).sum::<f32>() / (0..s.g.n).filter(|&i| !s.sea[i]).map(|i| s.g.area[i]).sum::<f32>();
            let part = |a: f32, b: f32, f: &dyn Fn(usize) -> f32| { let on = |i: &usize| !s.sea[*i] && s.ice[*i] <= 0.05 && (a..b).contains(&s.g.pos[*i].y.abs()); (0..s.g.n).filter(on).map(|i| f(i) * s.g.area[i]).sum::<f32>() / (0..s.g.n).filter(on).map(|i| s.g.area[i]).sum::<f32>() };
            let low = |f: &dyn Fn(usize) -> f32| (0..s.g.n).filter(|&i| !s.sea[i] && s.g.pos[i].y.abs() < 0.35).map(|i| f(i) * s.g.area[i]).sum::<f32>() / (0..s.g.n).filter(|&i| !s.sea[i] && s.g.pos[i].y.abs() < 0.35).map(|i| s.g.area[i]).sum::<f32>();
            eprintln!("{name:9} T {:+.2} north {:.2} land {:.2} tropics {:.2} rain {:.2} evap {:.2} {:?}", s.clim.gmst + s.clim.local - base, part(0.5, 0.94, &|i| s.temp[i]), land(&|i| s.temp[i]), low(&|i| s.temp[i]), land(&|i| s.precip[i]), land(&|i| s.evap[i]), s.land_heat().map(|x| (x * 1000.0).round() / 1000.0));
        };
        run("as grown", None);
        run("forest", Some(wet));
        run("grass", Some(grass));
        run("bare", Some(Cover::default()));
        run("as grown", None);
    }
}
