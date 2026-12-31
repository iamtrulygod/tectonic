//! Climate and carbon. A zonal energy-balance model with ice-albedo feedback (North 1975) sets
//! temperature by latitude. CO2 follows from volcanic outgassing against continental and seafloor
//! weathering, in the form used by Krissansen-Totton et al. (2018), and against the carbon that life buries (carbon.rs).
use super::carbon::{self, Drive, Store};
use super::heat::Under;
use super::orbit::{self, Orbit, Year};
use super::shine::{Shine, VEIL};
use super::*;

const NB: usize = 48;
/// Present outgassing, Tmol C/yr (6-10 in Krissansen-Totton et al. 2018).
const F_OUT: f32 = 8.0;
/// Share of it that seafloor takes up today. Rocks on land take the rest, or CO2 would not have held steady before industry.
const SEAFLOOR: f32 = 0.22;
/// What `wland` adds up to on a map of today's Earth with 280 ppm, km2 of ground that weathers at the standard rate.
const ROCKS: f32 = 1.604e8;
/// Carbon in the present ocean + atmosphere, Tmol.
const M0: f32 = 3.2e6;

#[derive(Clone)]
pub struct Climate {
    /// Zonal mean sea-level temperature by equal-area latitude band, south to north, degC.
    pub band: Vec<f32>,
    pub gmst: f32,
    /// What dry ground, still air and the like add to the mean temperature of the surface without changing the planet's heat, C.
    pub local: f32,
    /// CO2, ppm.
    pub co2: f32,
    carbon: f32,
    /// log10 of O2 relative to the present atmosphere.
    pub log_o2: f32,
    /// Carbon from life in the rocks, Tmol, and how fast more is laid down than comes back to the air, Tmol/yr.
    pub fossil: f64,
    pub net_burial: f32,
    /// Extra CO2 this step, as million km^3 of flood basalt that release as much.
    pub(crate) pulse_co2: f32,
    /// Sunlight that impacts have kept from the ground since the last step, less the heat they brought, W yr/m^2.
    pub(crate) missed: f32,
    pub forcing: f32,
    pub solar: f32,
    pub orbit: orbit::Orbit,
    /// Heat that comes up from inside, W/m^2. Without a sun it would still keep the planet at some 35 K.
    pub inner: f32,
    /// Sunlight kept and heat radiated by the whole planet, W/m^2.
    pub kept: f32,
    pub lost: f32,
    pub outgas: f32,
    pub weathering: f32,
    pub snowball: bool,
    whiff: bool,
    /// Oxygen is plentiful now; it has been before.
    oxic: bool,
    rose: bool,
}
crate::fields!(Climate {
    band, gmst, local, co2, carbon, log_o2, fossil, net_burial, pulse_co2, missed, forcing, solar, orbit, inner, kept, lost, outgas, weathering, snowball,
    whiff, oxic, rose,
});

impl Climate {
    pub fn new(t: f32) -> Climate {
        let co2 = co2_for(238.0 * (1.0 - solar(t)));
        Climate {
            band: (0..NB).map(|i| 30.0 - 45.0 * x_of(i).powi(2)).collect(),
            gmst: 15.0, local: 0.0, co2, carbon: M0 * (co2 / 280.0).sqrt(), log_o2: -6.0, fossil: 0.0, net_burial: 0.0,
            pulse_co2: 0.0, missed: 0.0, forcing: 0.0, solar: 1.0, orbit: Default::default(), inner: 0.09, kept: 0.0, lost: 0.0, outgas: 1.0, weathering: 1.0,
            snowball: false, whiff: false, oxic: false, rose: false,
        }
    }
}
/// Area of land, of all ground and of land under ice by latitude band, and water in present-day oceans.
#[derive(Clone)]
pub(super) struct Bands {
    land: [f32; NB],
    tot: [f32; NB],
    lice: [f32; NB],
    /// Share of the other land under forest, which hides snow.
    wood: [f32; NB],
    /// Extra share of sunlight that land sends back and extra heat that its clouds keep in (W/m^2), as in shine.rs but over the whole band.
    glare: [f32; NB],
    kept: [f32; NB],
    pub ocean: f32,
}
impl Default for Bands {
    /// An Earth with its land spread evenly.
    fn default() -> Bands {
        Bands { tot: [1.0; NB], land: [0.29; NB], lice: [0.0; NB], wood: [0.0; NB], glare: [0.0; NB], kept: [0.0; NB], ocean: 1.0 }
    }
}
pub(super) const BANDS: usize = NB;
pub(super) fn band_of(y: f32) -> usize {
    (((y + 1.0) * 0.5 * NB as f32) as usize).min(NB - 1)
}
/// A value between the centres of the bands.
pub(super) fn along(v: &[f32], y: f32) -> f32 {
    let b = ((y + 1.0) * 0.5 * NB as f32 - 0.5).clamp(0.0, NB as f32 - 1.001);
    lerp(v[b as usize], v[b as usize + 1], b.fract())
}
/// Share of the year with snow on open ground where the yearly mean at sea level is `temp`.
pub(super) fn snowy(temp: f32) -> f32 {
    1.0 - smooth(-16.0, -4.0, temp)
}
/// Cooling by the clouds that today's algae seed, W/m^2: 1.7-2.0 (Fiddes et al. 2018; Mahajan et al. 2015). Bacteria are taken to seed none.
const SEEDS: f32 = 1.7;
/// Warming where fewer clouds form over the sea than today, W/m^2. `algae` is the share of the planet that is sea with algae in it, 0.71 today.
fn fewer_clouds(algae: f32) -> f32 {
    SEEDS * (1.0 - algae / 0.71)
}
/// Ground under plants today, km^2.
const GREEN: f32 = 1.0e8;
/// Carbon in a tonne of CO2, Tmol/Gt.
const TMOL: f32 = 1000.0 / 44.0;
/// Tmol of CO2 from a million km^3 of lava: ~1e18 mol per 4 million km^3.
const LAVA: f32 = 2.5e5;

/// Heat that warms the top 100 m of the sea by a degree, and all of today's sea if spread over the planet, W yr/m^2.
pub(super) const TOP: f32 = 13.2;
const DEEP: f32 = 350.0;
/// How fast warm water gives way to cold with depth, in units of 100 m. As the surface cools it sinks through ever more of it. Set so that
/// a Chicxulub cools the upper 1000 m by 11-15 C.
const WARM: f32 = 10.0;
/// Heat that winds carry from sea to land, W/m^2 per degree. In the dark, land gets 17 C colder than the sea in Bardeen et al. (2017) and
/// 32 C in Brugger et al. (2017); this gives ~22 C.
pub(super) const BREEZE: f32 = 8.5;
/// Heat the surface gives up to a deep sea that is colder than it used to be, W/m^2 per degree (about what the ocean takes up today).
const MIXING: f32 = 0.7;

/// The years after an impact.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Winter {
    /// Largest cooling of the planet, its land and its sea air, C.
    pub mean: f32,
    pub land: f32,
    pub sea: f32,
    /// Years until the planet is within 1 C of what it was.
    pub years: f32,
    /// Sunlight that did not reach the ground, less heat brought, W yr/m^2.
    pub missed: f32,
    /// The planet froze over and stays so.
    pub froze: bool,
}
impl Climate {
    /// Yearly mean sunlight at the top of the air, W/m^2, at sine of latitude `y`.
    pub(super) fn sun(&self, y: f32) -> f32 {
        self.solar * self.orbit.mean(y)
    }
    /// Heat held back, W/m^2, after the sea has taken up CO2 so that its logarithm changes by `change`.
    pub(super) fn colder_sea(&self, change: f32) -> f32 {
        self.forcing + co2_forcing(self.co2 * change.exp()) - co2_forcing(self.co2)
    }
    #[cfg(test)]
    pub(super) fn hold(&mut self, ppm: f32) {
        (self.co2, self.carbon) = (ppm, M0 * (ppm / 280.0).sqrt());
    }
    /// Add carbon from `gt` Gt of CO2; it stays until weathering takes it up.
    pub(super) fn add_co2(&mut self, gt: f32) {
        self.pulse_co2 += gt * TMOL / LAVA;
    }
    /// Warming while `gt` Gt of CO2 is all in the air, C. One ppm weighs 7.8 Gt.
    pub(super) fn warming(&self, gt: f32) -> f32 {
        (co2_forcing(self.co2 + gt / 7.8) - co2_forcing(self.co2)) / COOLING
    }
    /// Live through the years after an impact. `haze` is the logarithm of the light blocked at first, `stay` how fast that fades (years)
    /// and `heat` what the asteroid brought, W yr/m^2. The sea cools from the top and mixes ever deeper. Once its surface is as cold as
    /// the deep, the whole ocean has to cool, which keeps warm planets from freezing. If the cold outlasts that too, ice can lock the
    /// planet up.
    pub(super) fn winter(&mut self, b: &Bands, haze: f32, stay: f32, heat: f32) -> Winter {
        let start = self.band.clone();
        let mean = |x: &[f32]| x.iter().sum::<f32>() / NB as f32;
        let before = mean(&start);
        let share: Vec<f32> = (0..NB).map(|i| 1.0 - b.land[i] / b.tot[i].max(1.0)).collect();
        let dry = 1.0 - mean(&share);
        // The bands know nothing of coasts and winds, which heat.rs does. What they would do without any haze is taken off.
        let drift = gaining(self, b);
        // Deep water is ~1.5 C today. In the last ice age, 6 C colder at the surface, it was close to freezing (from memory).
        let deep0 = (1.5 + 0.5 * (before - 15.0)).max(FREEZES + 0.3);
        let mut deep = deep0;
        let mut w = Winter { missed: -heat, ..Default::default() };
        self.band.iter_mut().for_each(|t| *t += (heat / TOP).min((100.0 - *t).max(0.0)));
        // Coldest each band has been: it mixes deeper only while it cools beyond that.
        let mut least = start.clone();
        let mut t = 0.0;
        while t < 3000.0 {
            let dt = if t < 40.0 { 0.25 } else { 2.0 };
            let light = (-haze * (-(t + 0.5 * dt) / stay).exp()).exp();
            let old = self.band.clone();
            let open = |i: usize| share[i] * smooth(-9.0, -1.0, old[i]);
            let mixed = |i: usize| {
                let (warm, now) = ((start[i] - deep0).max(0.0), (old[i] - deep0).max(0.0));
                if old[i] > least[i] + 0.01 || warm < 0.1 { 1.0 } else { 1.0 + WARM * (warm / now.max(0.05 * warm)).ln().max(0.0) }
            };
            let sun = ebm(self, b, light, |i| (0.4 + TOP * mixed(i) * open(i)) / dt, |i| MIXING * (deep - deep0) * open(i) - drift[i]);
            let mut drawn = 0.0;
            for i in 0..NB {
                least[i] = least[i].min(old[i]);
                if old[i] > FREEZES && self.band[i] < deep {
                    drawn += (deep - self.band[i]) * TOP * open(i) / NB as f32;
                    self.band[i] = lerp(self.band[i], deep, open(i));
                }
            }
            deep = (deep - (drawn + MIXING * (deep - deep0) * mean(&share) * dt) / (DEEP * b.ocean.max(0.01))).max(FREEZES);
            t += dt;
            let dark = sun * (1.0 - light);
            w.missed += dark * dt;
            // Land has no store of heat, so it cools as far as winds from the sea allow.
            let (sea, air) = (before - mean(&self.band), mean(&self.band) + KELVIN);
            let land = air - settles(air, self.forcing, radiates(before + KELVIN, self.forcing).0 - dark, 0.0);
            let all = sea + dry * land;
            (w.mean, w.sea, w.land) = (w.mean.max(all), w.sea.max(sea), w.land.max(sea + land));
            if all > 1.0 {
                w.years = t;
            } else if t > 5.0 * stay && all.abs() < 0.5 {
                break;
            }
        }
        // Either it recovers, and the next step gets only the average, or it has found another balance.
        w.froze = !self.snowball && mean(&self.band) < before - 5.0;
        if !w.froze {
            self.band = start;
        }
        self.gmst = mean(&self.band);
        w
    }
}
/// Sea water freezes, C.
const FREEZES: f32 = -2.0;
/// How well air and sea spread heat, W/m^2 per degree over the planet's radius squared.
const MERIDIONAL: f32 = 0.58;
/// Heat radiated to space per degree, W/m^2: 3.20 for warmth alone, less 1.15 for the vapour that warmer air holds (Sherwood et al. 2020). And all of it at 0 C, so that today's Earth
/// radiates the 240 W/m^2 that satellites see (CERES; Loeb et al. 2018).
pub(super) const COOLING: f32 = 2.05;
const AT_ZERO: f32 = 211.4;
/// 0 C in kelvin.
pub(super) const KELVIN: f32 = 273.15;

/// Heat that a place at `k` kelvin radiates to space, W/m^2, and how much more it would per degree. `kept` is what greenhouse gases and
/// clouds hold back beyond today's. Over some 60 degrees around today's warmth water vapour makes this grow in a straight line, because
/// warmer air holds more of it (Koll & Cronin 2018). A line would pass below absolute zero. Colder air is dry, and there it follows the fourth power of
/// `k`, as any warm thing does. The two meet where they have the same height and slope, so nothing about the join is chosen. What
/// is left at 0 K is nothing, however thick the greenhouse.
pub(super) fn radiates(k: f32, kept: f32) -> (f32, f32) {
    let k = k.max(1e-3);
    let foot = (KELVIN - (AT_ZERO - kept) / COOLING).max(1.0);
    let join = foot * 4.0 / 3.0;
    if k > join {
        (COOLING * (k - foot), COOLING)
    } else {
        let heat = COOLING * (join - foot) * (k / join).powi(4);
        (heat, 4.0 * heat / k)
    }
}
/// Temperature at which a place gives off the `heat` it gets, W/m^2, to space and to winds that blow at `air`, both in kelvin. `drain` is
/// heat taken away in other ways while the place is as warm as `air`. Those too fade as it cools, at least as fast as light does: water
/// evaporates far more slowly in the cold. So a place that loses heat gets nearer to 0 K but never there.
pub(super) fn settles(air: f32, kept: f32, heat: f32, drain: f32) -> f32 {
    let mut k = air;
    // Every term curves upwards, so each guess after the first lies above the answer, and that above zero.
    for _ in 0..6 {
        let (out, more) = radiates(k, kept);
        let gone = drain * (k / air).powi(4);
        k -= (out + BREEZE * (k - air) + gone - heat.max(0.0)) / (more + BREEZE + 4.0 * gone / k);
    }
    k
}
/// How warm air is `km` up that has `k` kelvin by the sea. It loses 6 C per km up to where it is three quarters as warm (217 K
/// of 288 today), and no more above that.
pub(super) fn uphill(k: f32, km: f32) -> f32 {
    (k - 6.0 * km).max(0.75 * k)
}
/// By what share of its warmth in kelvin a place at `air` differs from it when it gets `extra` heat, W/m^2, or loses it if negative.
pub(super) fn place_warmth(air: f32, kept: f32, extra: f32) -> f32 {
    settles(air, kept, radiates(air, kept).0 + extra.max(0.0), (-extra).max(0.0)) / air - 1.0
}
/// How far the warmest and coldest months lie from a yearly mean of `k` kelvin where today's Sun would give `swing`. Cold ground has little
/// heat left to lose, so the coldest month stays above 0 K.
fn seasonal(k: f32, swing: f32) -> f32 {
    swing * k / swing.hypot(k)
}

/// Share of sunlight that land and its clouds send back without snow, over the whole planet, and how much more the poles do, where light comes in low and is turned away more easily.
/// These two, `SHEET` and `FLOE` were fitted to the light that five belts of today's Earth send back (CERES; Stephens et al. 2015), see `real_belts_send_back_their_real_sunlight`.
const CLEAR: f32 = 0.31;
/// Open sea is so much darker.
const DARKER: f32 = 0.016;
const LOW: f32 = 0.125;
/// The same for ice sheets, which stand high under thin, clear air, for the sea under ice, with its cracks, ponds and clouds, and for land that fresh snow hides.
const SHEET: f32 = 0.71;
const FLOE: f32 = 0.525;
const WHITE: f32 = 0.55;
/// Share of sunlight that clouds over a sea of 15 C send back (47 W/m^2 of 340 over the whole planet, CERES), and the warming that would leave e times fewer of them, C. Low clouds thin over warmer
/// water: that is worth 0.25 W/m^2 per degree in the tropics and 0.12 beyond them (Sherwood et al. 2020), or 1% of these clouds.
const DECKS: f32 = 0.15;
const THINS: f32 = 100.0;
/// Share of sunlight that a place without ice or snow sends back: land, and the open sea where the year averages `t`.
fn clear(y: f32, t: f32) -> [f32; 2] {
    let land = CLEAR + LOW * 0.5 * (3.0 * y * y - 1.0);
    [land, land - DARKER + DECKS * (((15.0 - t) / THINS).min(1.0).exp() - 1.0)]
}
/// Share of sunlight that a place sends back where the year averages `t` by the sea, but for the snow on its open land.
fn sends_back(y: f32, t: f32, u: &Under) -> f32 {
    let [land, sea] = clear(y, t);
    (1.0 - u.land) * lerp(FLOE, sea, smooth(-9.0, -1.0, t)) + u.land * lerp(land, SHEET, u.sheet) + u.glare
}
/// Share of sunlight that a place keeps where the year averages `t` by the sea.
pub(super) fn co_albedo(y: f32, t: f32, u: &Under) -> f32 {
    // Trees stand above the snow and keep the land dark.
    let snow = (snowy(t) - u.sheet).max(0.0) * (1.0 - VEIL * u.wood);
    1.0 - sends_back(y, t, u) - (WHITE - clear(y, t)[0]) * u.land * snow
}
/// What sunlight does at a place through the year, W/m^2.
#[derive(Clone, Copy, Default)]
pub(super) struct Kept {
    /// What the place keeps on average and the `Year` around it, with the heat that melting takes up and freezing gives off in the course of the year.
    pub all: [f32; 5],
    /// The same for its open land alone.
    pub open: [f32; 5],
    /// Share of the light over open ground that falls on snow.
    pub snow: f32,
    /// Heat that the rims of ice sheets give off over the year as snow freezes there, or take up if negative because more melts.
    pub freezes: f32,
}
/// What a place keeps of the sunlight where it averages `t` by the sea. `ground` is the year of open land, C, and `light` is worked out when first needed.
pub(super) fn keeps(y: f32, t: f32, ground: Year, u: &Under, orbit: &Orbit, solar: f32, light: &mut Option<[f32; orbit::YEAR]>) -> Kept {
    let comes = [orbit.mean(y), orbit.cycle(y), 0.0, orbit.twice(y), 0.0];
    let by = |u: &Under| comes.map(|x| x * (1.0 - sends_back(y, t, u)) * solar);
    let mut k = Kept { all: by(u), ..Default::default() };
    // Heat that ice takes up counts where and when it melts, and what snow gives off as it freezes.
    let evenly = [1.0; orbit::YEAR];
    let add = |to: &mut [f32; 5], x: [f32; 5], much: f32| to.iter_mut().zip(x).for_each(|(to, x)| *to += much * x);
    if u.land > 0.0 {
        k.open = by(&Under { land: 1.0, sheet: 0.0, ..*u });
        let [cover, bright, heat] = orbit::snow_cover(t - 6.0 * u.high, ground, u.falls, u.dust);
        if cover.iter().any(|&c| c > 0.0) {
            let light = light.get_or_insert_with(|| orbit.light(y));
            k.snow = orbit::falls_on(light, &cover)[0] / comes[0];
            // Trees stand above the snow and keep the land dark.
            let (back, whiter) = (orbit::falls_on(light, &bright), (WHITE - clear(y, t)[0]) * (1.0 - VEIL * u.wood) * solar);
            let [_, spent @ ..] = orbit::falls_on(&heat, &evenly);
            for (to, open) in [(&mut k.all, u.land * (1.0 - u.sheet)), (&mut k.open, 1.0)] {
                add(to, back, -whiter * open);
                add(to, [0.0, spent[0], spent[1], spent[2], spent[3]], open);
            }
        }
    }
    // The rims of ice sheets obey the same rule. Where the snow has melted, ice lies bare, which is darker. They once shone like the middle of Antarctica however fast they melted, and no summer could drive them back.
    let lift = SHEET - clear(y, t)[0];
    for (share, high) in u.rims.iter().zip(heat::RIMS) {
        if *share > 0.0 && u.land * u.sheet > 0.0 {
            let light = light.get_or_insert_with(|| orbit.light(y));
            let [dark, heat] = orbit::ice_through_the_year(t - 6.0 * high, ground, u.snows, u.dust);
            add(&mut k.all, orbit::falls_on(light, &dark), u.land * u.sheet * share * lift * solar);
            let [year, spent @ ..] = orbit::falls_on(&heat, &evenly);
            add(&mut k.all, [0.0, spent[0], spent[1], spent[2], spent[3]], u.land * u.sheet * share);
            k.freezes += u.land * u.sheet * share * year;
        }
    }
    k
}
/// Sine of latitude at the centre of band i.
fn x_of(i: usize) -> f32 {
    (i as f32 + 0.5) / NB as f32 * 2.0 - 1.0
}
/// Radiative forcing of CO2 relative to 280 ppm, W/m^2 (Byrne & Goldblatt 2014 fit).
fn co2_forcing(ppm: f32) -> f32 {
    let l = (ppm / 280.0).max(1e-3).ln();
    5.32 * l + 0.39 * l * l * l.signum().max(0.0)
}
/// CO2 that holds back this many W/m^2 more than today's, ppm. A planet starts with what makes up for its fainter Sun: rock weathers slowly in the
/// cold, so CO2 builds up until the planet is about as warm as today (Walker, Hays & Kasting 1981). It once started with the same 60,000 ppm at any
/// time. Four billion years ago that is so little that it all but froze, and after a small change to the clouds it did, for 400 million years.
fn co2_for(forcing: f32) -> f32 {
    280.0 * (((5.32f32.powi(2) + 4.0 * 0.39 * forcing.max(0.0)).sqrt() - 5.32) / (2.0 * 0.39)).exp()
}
pub fn solar(t: f32) -> f32 {
    // Gough (1981).
    1.0 / (1.0 + 0.4 * (-t).max(-1000.0) / 4570.0)
}

impl Season {
    /// What the air could take from leaves in this half-year, m/yr.
    fn thirst(&self, i: usize) -> f32 {
        self.need[i] * water::drying(self.damp[i], self.air.wind[i].len())
    }
}
impl Sim {
    /// The winds of the northern summer (`sign` 1) or winter half of the year on the coarse grid: those of the belts, what warm land and cold ice add, m/s, with the part of it that air returning above undoes,
    /// and how strongly storms mix. `icy` is the share of ice around each cell, and `press` goes on from the last state.
    pub(super) fn blows(&self, sign: f32, gmst: f32, icy: &[f32], press: &mut Vec<f32>) -> (Belts, Vec<(V3, V3)>, Vec<f32>) {
        let cg = &*self.cg;
        let belts = Belts::new(day_length(self.t as f32), gmst, sign);
        let cold = winds::off_ice(cg, icy, belts.spin);
        let driven = winds::driven(cg, &self.edges, &self.air.beyond_latitude(cg, sign), belts.spin, press);
        let push = driven.iter().zip(&cold).map(|(v, c)| (*v + *c, *c * winds::RETURNS)).collect();
        let warm: Vec<f32> = (0..cg.n).map(|i| self.air.mean[i] + sign * winds::HALF_YEAR * self.air.cycle[i][0]).collect();
        let storms = heat::storms(cg, &warm, belts.spin);
        (belts, push, storms)
    }
    /// Height of ground and ice above the sea, km. Ice presses the ground down.
    pub(super) fn tops(&self) -> Vec<f32> {
        (0..self.g.n).into_par_iter().with_min_len(2048).map(|i| (self.z[i] - self.sea_level).max(0.0) + self.ice[i] * 0.7).collect()
    }
    /// Work out the warmth of every place from that of the air at sea level. `near` is the share of land around each cell of the coarse grid. Returns how much warmer the ground makes each place, times its area,
    /// and how much warmer the northern summer half of the year is, see `lean`.
    pub(super) fn feel(&mut self, near: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let top = self.tops();
        let shares: Vec<f32> = (0..self.g.n).into_par_iter().with_min_len(2048).map(|i| self.shares(i)).collect();
        let coarse: Vec<[f32; 10]> = (0..self.cg.n).map(|c| {
            let (a, b) = (self.air.aloft(c), self.air.above(c));
            [self.air.mean[c], near[c], a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]]
        }).collect();
        let (g, blend, warmth, sea) = (&*self.g, &self.blend, &self.warmth, &self.sea);
        self.temp.par_iter_mut().zip(&mut self.shelter).zip(&mut self.swing).with_min_len(1024).enumerate().map(|(i, ((temp, shelter), swing))| {
            let [mean, near, year @ ..] = shine::blended_all(&blend[i], &coarse);
            let k = uphill((mean + KELVIN) * (1.0 + warmth[i]), top[i]);
            let year = heat::turns([0, 1, 2, 3].map(|k| year[k]), [4, 5, 6, 7].map(|k| year[k]), shares[i], shine::frozen(sea[i], mean), k - KELVIN);
            let [wide, _] = orbit::crest(year);
            (*temp, *shelter, *swing) = (k - KELVIN, near, seasonal(k, wide));
            ((mean + KELVIN) * warmth[i] * g.area[i], winds::HALF_YEAR * *swing * year[0] / wide.max(1e-6))
        }).unzip()
    }
    /// The plants of a place where the northern summer half of the year is `lean` warmer, and which gets `wet` times the rain of this step in air that takes up `dries` times as much in each half.
    pub(super) fn grows(&self, i: usize, lean: f32, wet: f32, dries: [f32; 2], biota: &life::Biota) -> Cover {
        // Nothing grows under the sea, ice or a lake.
        if self.sea[i] || self.ice[i] > 0.05 || self.lake[i] > 0.002 {
            return Cover::default();
        }
        let [a, b] = &self.seasons;
        let halves = if lean >= 0.0 { [(a, dries[0]), (b, dries[1])] } else { [(b, dries[1]), (a, dries[0])] };
        biota.grow(&life::Site {
            temp: self.temp[i],
            swing: self.swing[i],
            rain: halves.map(|(s, _)| s.rain[i] * wet),
            thirst: halves.map(|(s, dries)| s.thirst(i) * dries),
            banks: 1.0 - (1.0 - self.banks[i]) * (1.0 - self.swamp[i]),
            sand: self.col[i].sandy(),
        })
    }
    /// A year's rain over what the air could take from leaves: under 0.2 is desert, over 1 can carry forest.
    pub fn wetness(&self, i: usize) -> f32 {
        let [a, b] = &self.seasons;
        (a.rain[i] + b.rain[i]) / (a.thirst(i) + b.thirst(i)).max(0.02)
    }
    /// Share of a year's rain that falls in the warmer half.
    pub fn warm_rain(&self, i: usize) -> f32 {
        let rain = |s: &Season| s.rain.get(i).copied().unwrap_or(0.0);
        let [a, b] = [rain(&self.seasons[0]), rain(&self.seasons[1])];
        if a + b <= 0.0 { 0.5 } else if self.lean(i) >= 0.0 { a / (a + b) } else { b / (a + b) }
    }
    /// Rain that plants return to the air and bare ground would let run off, km^3/yr.
    pub fn extra_evaporation(&self) -> f64 {
        let [a, b] = &self.seasons;
        let more = |i: usize| {
            let need = 0.5 * (a.need[i] + b.need[i]);
            let share = |c: Cover| water::evaporated_share(self.precip[i], need, c.reach());
            self.precip[i] * (share(self.cover[i]) - share(Cover::default()))
        };
        (0..self.g.n).filter(|&i| !self.sea[i]).map(|i| (more(i) * 1e-3 * self.g.area[i]) as f64).sum()
    }
    /// Land and ice cover by latitude.
    pub(super) fn bands(&self, shine: &[Shine]) -> Bands {
        let g = &self.g;
        let zero = [0.0; NB];
        let mut x = Bands { land: zero, tot: zero, lice: zero, wood: zero, glare: zero, kept: zero, ocean: 1.0 };
        for i in 0..g.n {
            let b = band_of(g.pos[i].y);
            x.glare[b] += g.area[i] * shine[i].glare;
            x.kept[b] += g.area[i] * shine[i].kept;
            x.tot[b] += g.area[i];
            if !self.sea[i] {
                x.land[b] += g.area[i];
                if self.ice[i] > 0.05 {
                    x.lice[b] += g.area[i];
                } else {
                    x.wood[b] += g.area[i] * self.cover[i].wood;
                }
            }
        }
        for b in 0..NB {
            x.wood[b] /= (x.land[b] - x.lice[b]).max(1.0);
            x.glare[b] /= x.tot[b].max(1.0);
            x.kept[b] /= x.tot[b].max(1.0);
        }
        x
    }
    pub(crate) fn climate_step(&mut self) {
        let g = self.g.clone();
        let lost = self.regrow();
        let shine = self.shine();
        self.dry_out(&shine);
        self.air.dust = self.dust();
        let under = self.under(&shine);
        let (dt, t, sl) = (self.dt, self.t as f32, self.sea_level);
        let z = &self.z;
        let plants: f32 = (0..g.n).map(|i| self.cover[i].green() * g.area[i]).sum();
        let c = &mut self.clim;
        c.solar = solar(t) * self.p.solar;
        // Biogenic methane warmed the anoxic Earth; it collapses once oxygen rises.
        let ch4 = 11.0 * smooth(-3700.0, -3300.0, t) * (1.0 - smooth(-5.2, -3.6, c.log_o2)) + 1.5 * smooth(-3.6, -2.0, -c.log_o2.abs());
        // Years of darkness after impacts, averaged over the step.
        let algae = smooth(-659.0, -560.0, t);
        let sea_frac = (0..g.n).filter(|&i| self.sea[i]).map(|i| g.area[i]).sum::<f32>() / g.area.iter().sum::<f32>();
        c.forcing = co2_forcing(c.co2) + ch4 + fewer_clouds(algae * sea_frac) - std::mem::take(&mut c.missed) / (dt * 1e6);
        c.inner = self.mantle.q_total / 510.0;
        let year = Belts::new(day_length(t), c.gmst, 0.0);
        let land: Vec<f32> = under.iter().map(|u| u.land).collect();
        let [a, b] = &self.seasons;
        let push: Vec<V3> = (0..self.cg.n).map(|i| if self.steps == 0 { currents::stress(year.wind(self.cg.pos[i]), 10.0) } else { (a.push[i] + b.push[i]) * 0.5 }).collect();
        let wall = currents::walls(&g, |i| z[i] - sl);
        let heat::Warmth { mean, sea, .. } = &mut self.air;
        sea.follow(&self.cg, &self.edges, &push, mean, &land, &wall, year.spin);
        self.air.settle(&self.cg, &self.edges, &year, &under, c.orbit, c.solar, c.forcing, c.inner, if self.steps == 0 { 80 } else { 10 });
        let (mean, band) = self.air.bands::<NB>(&self.cg);
        (c.gmst, c.band) = (mean, band.to_vec());
        [c.kept, _, c.lost] = self.air.books;

        // Outgassing scales with ridge, arc and plume activity.
        let ridge = self.area_new / dt / 3.4e6;
        let sub = self.area_sub / dt / 3.4e6;
        let heat = (self.mantle.q_total / 46.0).clamp(0.3, 4.0);
        let raw = 0.35 * ridge + 0.35 * sub + 0.30 * heat.powf(1.3);
        c.outgas += (raw * self.p.outgassing - c.outgas) * (1.0 - (-dt / 6.0).exp());
        let lip = LAVA * c.pulse_co2;
        c.pulse_co2 = 0.0;

        // Weathering: land by runoff, relief and temperature; seafloor by spreading.
        let (tmp, er, cover) = (&self.temp, &self.erosion, &self.cover);
        let run = |i: usize| self.spare[i];
        let wland: f32 = (0..g.n)
            .into_par_iter()
            .with_min_len(2048)
            .map(|i| {
                if self.sea[i] || self.ice[i] > 0.3 {
                    return 0.0;
                }
                // Supply limited where erosion is slow.
                let fresh = (er[i].max(0.0) / 0.05 + 0.05).powf(0.45).min(4.0);
                g.area[i] * (run(i) / 0.27).powf(0.65) * ((tmp[i] - 15.0) / 17.0).exp().min(6.0) * fresh * cover[i].weathers()
            })
            .collect::<Vec<_>>()
            .iter()
            .sum::<f32>()
            / ROCKS;
        // Life. Food for the sea is weathered off the land, and little grows under ice.
        let last = self.stats.last();
        let drive = Drive {
            life: smooth(-3300.0, -2800.0, t) * if c.snowball { 0.15 } else { 1.0 },
            algae,
            food: (0.25 + 0.75 * ((1.0 - sea_frac) / 0.27).min(1.3)) * (0.6 + 0.4 * c.weathering.clamp(0.2, 2.0)),
            green: plants / GREEN,
            erosion: last.map_or(0.0, |k| k.sed_flux / 20.0),
            coal: self.coal,
            outgas: c.outgas,
            subducts: sub,
            mantle: self.mantle.tp,
        };
        let mut store = Store { air: carbon::AIR * 10f64.powf(c.log_o2 as f64), rock: c.fossil };
        let flows = store.step(&drive, dt as f64 * 1e6);
        (c.log_o2, c.fossil) = ((store.air / carbon::AIR).log10() as f32, store.rock);
        c.net_burial = (flows.buried - flows.burnt) as f32;
        let laid = dt * 1e6 * c.net_burial;

        let r = c.co2 / 280.0;
        let deep = ((c.gmst.max(-2.0) - 15.0) / 14.0).exp().min(8.0);
        let co2dep = |r: f32| r.powf(0.30);
        let sens = 5.32 / COOLING; // K per e-fold of CO2 before ice feedback
        let sea0 = SEAFLOOR * c.outgas.max(0.2).powf(0.8) * deep * r.powf(-0.0);
        // Implicit step: find carbon M with (M - M_old)/dt = sources - sinks(M).
        let old = c.carbon;
        let frozen = c.snowball;
        let f = |m: f32| -> f32 {
            let rn = (m / M0).powi(2);
            let dl = (rn / r).ln().clamp(-3.0, 3.0);
            let w = (1.0 - SEAFLOOR) * wland * co2dep(rn) * (sens * dl / 17.0).exp() + sea0 * rn.powf(0.12) * (sens * dl / 14.0).exp() * if frozen { 0.15 } else { 1.0 };
            old + (dt * 1e6 * F_OUT * (c.outgas - w)) + lip - laid - m
        };
        let (mut lo, mut hi) = (M0 * 0.45, M0 * 60.0);
        for _ in 0..40 {
            let m = (lo * hi).sqrt();
            if f(m) > 0.0 {
                lo = m;
            } else {
                hi = m;
            }
        }
        let m = (lo * hi).sqrt();
        // Ease large swings so temperature and CO2 stay in step.
        let l = ((m / old).ln()).clamp(-0.35, 0.35);
        c.carbon = old * l.exp();
        // From the carbon that is really left, so that the account adds up.
        c.weathering = c.outgas - (c.carbon - old - lip + laid) / (dt * 1e6 * F_OUT);
        c.co2 = 280.0 * (c.carbon / M0).powi(2);

        let mut notes = vec![];
        if !c.whiff && c.log_o2 > -4.5 {
            c.whiff = true;
            notes.push("First whiffs of free oxygen, soon used up again by volcanic gases");
        }
        if !c.oxic && c.log_o2 > -3.0 {
            c.oxic = true;
            notes.push(if c.rose { "Oxygen builds up again and the methane greenhouse fades" } else { "Great Oxidation: oxygen builds up in the air, and the methane greenhouse collapses" });
            c.rose = true;
        } else if c.oxic && c.log_o2 < -4.2 {
            c.oxic = false;
            notes.push("Volcanic gases use the oxygen up again, and the methane greenhouse returns");
        }
        let eq = 0.5 * (c.band[NB / 2] + c.band[NB / 2 - 1]);
        if !c.snowball && eq < -8.0 {
            c.snowball = true;
            notes.push("Snowball Earth begins: ice reaches the equator");
        } else if c.snowball && eq > 2.0 {
            c.snowball = false;
            notes.push("Snowball Earth ends: volcanic CO\u{2082} melts the ice");
        }

        // Local climate: temperature, the water cycle in each season, then what grows and freezes.
        let gmst = self.clim.gmst;
        let cg = &*self.cg.clone();
        let sums = self.gather.sum(|i, w| if self.sea[i] { [w, 0.0, 0.0] } else { [w, w, w * sat(self.ice[i] / 0.5)] });
        let (dry, icy): (Vec<f32>, Vec<f32>) = sums.into_iter().map(|[all, dry, icy]| (dry / all.max(1e-6), icy / all.max(1e-6))).unzip();
        let (near, icy) = (winds::landness(cg, &dry), winds::landness(cg, &icy));
        let blend = self.blend.clone();
        let to_fine = |v: &(dyn Fn(usize) -> f32 + Sync), i: usize| shine::blended(&blend[i], v);
        let top = self.tops();
        let (extra, lean) = self.feel(&near);
        self.clim.local = extra.iter().sum::<f32>() / g.area.iter().sum::<f32>();
        // One season per step; both settle within a few steps because they start from the last state.
        let first = self.steps == 0;
        for s in 0..2 {
            if !first && self.steps % 2 != s as u64 {
                continue;
            }
            let sign = [1.0, -1.0][s];
            let mut press = std::mem::take(&mut self.press[s]);
            let (belts, push, storms) = self.blows(sign, gmst, &icy, &mut press);
            self.press[s] = press;
            let (own, o) = (&self.seasons[s], &self.seasons[1 - s]);
            let ground: Vec<water::Ground> = (0..g.n)
                .into_par_iter()
                .with_min_len(1024)
                .map(|i| {
                    let sea = self.sea[i];
                    let warmer = sign * lean[i];
                    // The air has narrower seasons than the ground.
                    let (temp, air) = (self.temp[i] + warmer, self.temp[i] + sign * winds::HALF_YEAR * to_fine(&|c| self.air.cycle[c][0], i));
                    let ice = if sea { smooth(-1.5, -7.0, temp) } else { sat(self.ice[i] / 0.5) };
                    let other = (!o.rain.is_empty()).then(|| (o.rain[i], o.need[i]));
                    let (reach, hold) = (self.cover[i].reach(), self.cover[i].soil(1.0));
                    let kept = if sea || own.rain.is_empty() || o.rain.is_empty() { (0.0, 0.0) } else { water::kept_over([own.rain[i], o.rain[i]], [own.need[i], o.need[i]], reach, hold) };
                    water::Ground { temp, air, sea, ice, reach, lakes: self.lake_evap[i], kept, other }
                })
                .collect();
            let e = &mut self.seasons[s];
            e.push = (0..cg.n)
                .map(|i| {
                    let wind = belts.wind(cg.pos[i]) + push[i].0;
                    currents::stress(wind, water::gust(wind, storms[i]))
                })
                .collect();
            let push: Vec<[f32; 6]> = push.iter().map(|(a, b)| [a.x, a.y, a.z, b.x, b.y, b.z]).collect();
            let storms: Vec<f32> = (0..g.n).into_par_iter().with_min_len(1024).map(|i| to_fine(&|c| storms[c], i)).collect();
            e.air = water::Air::new(&g, &belts, &top, &storms, |i| {
                let [a, b, c, d, e, f] = shine::blended_all(&blend[i], &push);
                (v3(a, b, c), v3(d, e, f))
            });
            water::follow(&mut e.vapour, &mut e.warm, &ground);
            let w = water::cycle(&g, &e.air, &mut e.vapour, &ground, gmst, if first { 800 } else { 8 });
            self.rain_closure = w.closure;
            (e.rain, e.evap, e.need, e.damp) = (w.rain, w.evap, w.need, w.damp);
            e.spare = ground.par_iter().with_min_len(2048).enumerate().map(|(i, x)| if x.sea { 0.0 } else { e.rain[i] - e.evap[i] + x.lakes }).collect();
        }
        let biota = life::Biota::at(t, self.clim.log_o2, self.p.life);
        let rate = 1.0 - (-dt / 0.4).exp();
        let [a, b] = &self.seasons;
        let each = |f: &(dyn Fn(usize) -> f32 + Sync)| (0..g.n).into_par_iter().with_min_len(2048).map(f).collect::<Vec<f32>>();
        self.precip = each(&|i| 0.5 * (a.rain[i] + b.rain[i]));
        self.evap = each(&|i| 0.5 * (a.evap[i] + b.evap[i]));
        // A coast that has just risen from the sea keeps no memory of the sea's evaporation.
        self.spare = each(&|i| (0.5 * (a.spare[i] + b.spare[i])).max(0.0));
        self.damp = each(&|i| 0.5 * (a.damp[i] + b.damp[i]));
        self.wind = a.air.wind.par_iter().zip(&b.air.wind).with_min_len(2048).map(|(a, b)| (*a + *b) * 0.5).collect();
        let snow = |i: usize, s: &Season, sign: f32| s.rain[i] * glaciers::snow_share(self.temp[i] + sign * lean[i]);
        self.snow = each(&|i| 0.5 * (snow(i, a, 1.0) + snow(i, b, -1.0)));
        // Sea ice. Ice on land is worked out with the rivers.
        let ice = each(&|i| self.ice[i] + if self.sea[i] { (if self.temp[i] < -7.0 { 0.06 } else { 0.0 } - self.ice[i]) * rate } else { 0.0 });
        self.ice = ice;
        let grown: Vec<(Cover, f32, f32)> = (0..g.n).into_par_iter().with_min_len(1024).map(|i| {
            let (sea, half) = (self.sea[i], lean[i]);
            let mut cover = self.grows(i, half, 1.0, [1.0; 2], &biota);
            #[cfg(test)]
            if let (Some(c), true) = (self.planted, !sea && self.ice[i] <= 0.05) {
                cover = c;
            }
            if let Some(&x) = lost.get(i) {
                cover.fell(x);
            }
            if sea || self.ice[i] > 0.05 {
                return (cover, 0.0, 0.0);
            }
            let wet = self.precip[i] / (0.5 * (a.need[i] + b.need[i])).max(0.02);
            (cover, cover.sap() * 1e-3 * g.area[i], cover.soil(wet) * 1e-3 * g.area[i])
        }).collect();
        (self.plant_water, self.soil_water) = grown.iter().fold((0.0, 0.0), |s, x| (s.0 + x.1 as f64, s.1 + x.2 as f64));
        self.veg = grown.par_iter().with_min_len(2048).map(|x| x.0.green()).collect();
        self.cover = grown.into_iter().map(|x| x.0).collect();
        while let Some(&(from, air, text)) = life::STAGES.get(self.life_stage) {
            if t < from || air && self.clim.log_o2 < -3.0 || self.p.life <= 0.0 {
                break;
            }
            self.life_stage += 1;
            self.log(EventKind::Life, text.into(), None);
        }

        for s in notes {
            self.log(EventKind::Climate, s.into(), None);
        }

        // Deep water cycle: slabs carry water down, melting returns it. Hotter slabs dewater
        // early, so the ocean shrinks slowly as the planet cools (Korenaga et al. 2017).
        let down = 1.6 * (self.area_sub as f64 / 1e6) / 3.4 * smooth(1620.0, 1350.0, self.mantle.tp) as f64;
        // Melting releases water in proportion to how much the mantle holds.
        let upw = (self.area_new as f64 / 1e6) / 3.4 * self.deep_water / OCEAN_KM3;
        // km^3 per Myr scaled so the net loss is ~0.2 ocean since the Archean.
        let sink = ((down - upw) * 2.0e5).clamp(-self.deep_water, self.water);
        self.water -= sink;
        self.deep_water += sink;
        self.space();
        self.pass_ages(&near, &lean);
    }
}

/// What each band gains when it warms, and what it gets: the terms of S(1-a) - R(T) + H + d/dx[D (1-x^2) dT/dx] on equal-area bands,
/// with R from `radiates`, H from inside and a share `light` of the sunlight. Also the sunlight that a clear sky would give the ground.
struct Rows {
    lo: [f32; NB],
    di: [f32; NB],
    up: [f32; NB],
    rhs: [f32; NB],
    sun: f32,
}
fn rows(c: &Climate, b: &Bands, light: f32) -> Rows {
    let dx = 2.0 / NB as f32;
    let zero = [0f32; NB];
    let mut r = Rows { lo: zero, di: zero, up: zero, rhs: zero, sun: 0.0 };
    for i in 0..NB {
        let x = x_of(i);
        let land = b.land[i] / b.tot[i].max(1.0);
        let u = Under { land, sheet: b.lice[i] / b.land[i].max(1e-6), wood: b.wood[i], glare: b.glare[i], ..Default::default() };
        let sun = c.sun(x) * co_albedo(x, c.band[i], &u);
        r.sun += sun / NB as f32;
        let ke = MERIDIONAL * (1.0 - (x + 0.5 * dx).powi(2)).max(0.0) / (dx * dx);
        let kw = MERIDIONAL * (1.0 - (x - 0.5 * dx).powi(2)).max(0.0) / (dx * dx);
        let (ke, kw) = (if i + 1 < NB { ke } else { 0.0 }, if i > 0 { kw } else { 0.0 });
        let (out, more) = radiates(c.band[i] + KELVIN, c.forcing + b.kept[i]);
        (r.lo[i], r.up[i], r.di[i]) = (-kw, -ke, more + ke + kw);
        r.rhs[i] = sun * light + c.inner - (out - more * c.band[i]);
    }
    r
}
/// Heat that each band would gain now, W/m^2.
fn gaining(c: &Climate, b: &Bands) -> [f32; NB] {
    let r = rows(c, b, 1.0);
    std::array::from_fn(|i| r.rhs[i] - r.di[i] * c.band[i] - if i > 0 { r.lo[i] * c.band[i - 1] } else { 0.0 } - if i + 1 < NB { r.up[i] * c.band[i + 1] } else { 0.0 })
}
/// One implicit step of C dT/dt = all of the above. `lag` is C/dt and `gain` is extra heat, W/m^2.
fn ebm(c: &mut Climate, b: &Bands, light: f32, lag: impl Fn(usize) -> f32, gain: impl Fn(usize) -> f32) -> f32 {
    let Rows { lo, mut di, up, mut rhs, sun } = rows(c, b, light);
    for i in 0..NB {
        let m = lag(i);
        di[i] += m;
        rhs[i] += gain(i) + m * c.band[i];
    }
    for i in 1..NB {
        let f = lo[i] / di[i - 1];
        di[i] -= f * up[i - 1];
        rhs[i] -= f * rhs[i - 1];
    }
    c.band[NB - 1] = rhs[NB - 1] / di[NB - 1];
    for i in (0..NB - 1).rev() {
        c.band[i] = (rhs[i] - up[i] * c.band[i + 1]) / di[i];
    }
    sun
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Without sunlight nothing is left of the year but snow, which takes up heat in spring and gives it off in autumn and winter.
    #[test]
    fn melting_snow_takes_up_heat_in_spring() {
        let under = |sheet: f32| Under { land: 1.0, falls: 0.6, sheet, ..Default::default() };
        let of = |sheet: f32| keeps(0.85, -4.0, [17.0, 0.0, 0.0, 0.0], &under(sheet), &Orbit::default(), 0.0, &mut None).all;
        let [mean, now, late, ..] = of(0.0);
        eprintln!("{mean:.2} W/m2 over the year, {now:.1} more in midsummer and {late:.1} in autumn");
        assert!(mean == 0.0 && (-15.0..-1.0).contains(&now) && (2.0..15.0).contains(&late));
        assert_eq!(of(1.0)[1..3], [0.0, 0.0], "an ice sheet has its own account");
    }
    #[test]
    fn present_day_and_snowball_states() {
        let g = Grid::new(4);
        let mut e = heat::Even::new(&g);
        let mut c = Climate::new(0.0);
        let mut mean = |solar: f32, forcing: f32| {
            (c.solar, c.forcing) = (solar, forcing);
            e.settle(&g, &c, 120);
            e.air.bands::<NB>(&g).0
        };
        let now = mean(1.0, 0.0);
        assert!((11.0..18.0).contains(&now), "present GMST {now}");
        // Dim sun without extra greenhouse freezes over...
        let frozen = mean(0.80, 0.0);
        assert!(frozen < -20.0, "snowball {frozen}");
        // ...and stays frozen when the sun returns to normal (hysteresis).
        let still = mean(0.94, 0.0);
        assert!(still < -10.0, "hysteresis {still}");
    }

    /// Heat loss was once a straight line in temperature, which goes on below absolute zero.
    #[test]
    fn heat_loss_ends_at_absolute_zero() {
        for kept in [-30.0, 0.0, 40.0, 90.0] {
            let mut last = 0.0;
            for i in 1..3500 {
                let k = i as f32 * 0.1;
                let (heat, more) = radiates(k, kept);
                assert!(heat > last && more > 0.0, "{k} K radiates {heat} W/m2, less than when colder ({last})");
                assert!(kept < 0.0 || heat < 5.67e-8 * k.powi(4) * 1.0001 + 1e-9, "{k} K radiates {heat} W/m2, more than anything can");
                let slope = (radiates(k + 0.05, kept).0 - radiates(k - 0.05, kept).0) / 0.1;
                assert!((slope - more).abs() < 0.03 * more + 0.01, "at {k} K the slope is {slope}, not {more}");
                last = heat;
            }
            assert!(radiates(0.01, kept).0 < 1e-9);
        }
        // Today's climates are as before.
        for c in [-40.0, -10.0, 15.0, 30.0] {
            assert!((radiates(c + KELVIN, 0.0).0 - (AT_ZERO + COOLING * c)).abs() < 1e-3, "{c} C");
        }
    }
    #[test]
    fn a_place_drained_of_heat_nears_absolute_zero_but_never_gets_there() {
        for air in [3.0, 40.0, 150.0, 288.0f32] {
            let mut last = air;
            for drain in [0.1, 10.0, 1e3, 1e5, 1e7, 1e9] {
                let k = settles(air, 0.0, 0.0, drain);
                assert!(k > 0.0 && k <= last, "{air} K less {drain} W/m2: {k} K");
                last = k;
                assert!(place_warmth(air, 0.0, -drain) > -1.0);
                if drain < 100.0 {
                    // What comes in from the winds goes out again.
                    let (wind, out) = (BREEZE * (air - k), radiates(k, 0.0).0 + drain * (k / air).powi(4));
                    assert!((wind - out).abs() < 0.01 * out, "at {k} K {wind} W/m2 come in and {out} go out");
                }
            }
            assert!(last < 0.3 * air, "it hardly cooled: {last} K");
            assert!((settles(air, 0.0, radiates(air, 0.0).0, 0.0) - air).abs() < 1e-3 * air);
            assert!(uphill(air, 9.0) > 0.0 && seasonal(air, 31.0) < air);
        }
        // Small changes are as before: so many W/m2 per degree.
        for extra in [-20.0, 20.0] {
            let c = 288.0 * place_warmth(288.0, 0.0, extra);
            assert!((c / (extra / (COOLING + BREEZE)) - 1.0).abs() < 0.04, "{extra} W/m2 changes it by {c} C");
        }
    }
    /// A planet whose Sun goes out has only the heat of its inside. Less what radioactivity makes and impacts bring, that can only fall, and by
    /// as much as the planet radiates into space.
    #[test]
    fn a_planet_without_a_sun_stays_above_absolute_zero() {
        let mut s = Sim::new(crate::params::Params { level: 3, seed: 2, t_start: -400.0, crust0: 0.8, water0: 0.25, ..Default::default() });
        for _ in 0..5 {
            s.step();
        }
        s.p.solar = 0.0;
        // Worse than anything real: ground that once lost all the heat it could.
        s.warmth.iter_mut().for_each(|w| *w = -0.9);
        s.pending_impacts.push((s.g.pos[0], 180.0));
        for k in 0..250 {
            // Heat inside that has not come in since the start, TW Myr. Ground and air hold next to none.
            let own = |s: &Sim| s.mantle.stored() - s.mantle.heat.made - s.mantle.heat.hits;
            let (had, since) = (own(&s), s.t);
            s.step();
            let (fell, out) = (had - own(&s), s.clim.lost as f64 * 510.0 * (s.t - since) as f64);
            // In the first steps the air still has the Sun's warmth to lose.
            let near = if k < 5 { 0.03 } else { 0.001 };
            assert!(fell > 0.0 && (out / fell - 1.0).abs() < near, "step {k}: the inside lost {fell} TW Myr, and {out} went into space");
            for i in 0..s.g.n {
                let coldest = s.temp[i] - s.swing[i] + KELVIN;
                assert!(coldest > 0.0, "step {k}: {coldest} K at {i}");
            }
            assert!(s.clim.band.iter().all(|c| c + KELVIN > 5.0) && s.clim.local.is_finite(), "step {k}: {:?}", s.clim.band);
            if k % 50 == 49 {
                let now = s.clim.gmst + KELVIN;
                eprintln!("{k} {now} K, inner heat {} W/m2", s.clim.inner);
            }
        }
        // The same shock, now that there is little left to lose.
        s.warmth.iter_mut().for_each(|w| *w = -0.9);
        s.step();
        assert!(s.temp.iter().zip(&s.swing).all(|(t, w)| t - w + KELVIN > 0.0), "a cold planet's ground fell below absolute zero");
        let (last, floor) = (s.clim.gmst + KELVIN, (s.clim.inner / 5.67e-8).powf(0.25));
        assert!(last > floor && last < 2.0 * floor, "{last} K, where inner heat alone keeps up {floor} K");
        assert!(s.precip.iter().chain(&s.evap).chain(&s.ice).all(|x| x.is_finite() && *x >= 0.0));
    }

    #[test]
    fn a_sea_without_algae_has_fewer_clouds() {
        assert!(fewer_clouds(0.71).abs() < 1e-6 && (1.5..2.1).contains(&fewer_clouds(0.0)) && fewer_clouds(0.8) < 0.0);
    }
    /// The Earth had seas 4 billion years ago. How much CO2 the planet is given at first must not matter for long.
    #[test]
    fn young_planets_have_open_seas() {
        assert!((co2_forcing(co2_for(60.0)) - 60.0).abs() < 0.1 && (Climate::new(0.0).co2 - 280.0).abs() < 1.0);
        let warmth: Vec<[f32; 3]> = [1u64, 2].into_par_iter().map(|seed| [0.5, 1.0, 2.0].map(|part| {
            let mut s = Sim::new(crate::params::Params { level: 4, seed, ..Default::default() });
            s.clim.hold(s.clim.co2 * part);
            while s.t < -3930.0 {
                s.step();
                let ice = s.stats.last().unwrap().ice;
                assert!(ice < 0.3 && s.clim.gmst > 0.0, "{} C with {ice} under ice at {} Myr", s.clim.gmst, s.t);
            }
            s.clim.gmst
        })).collect();
        println!("{warmth:?}");
        assert!(warmth.iter().all(|w| (w[0] - w[2]).abs() < 2.0), "after 70 million years the first air still matters: {warmth:?}");
    }
    /// Carbon that life buries is taken from the air, and old remains that burn give it back.
    #[test]
    fn burying_carbon_lowers_co2_and_cools() {
        let end = |seed: u64, fossil: f64| {
            let mut s = Sim::new(crate::params::Params { level: 4, seed, t_start: -60.0, crust0: 0.8, water0: 0.25, impact_flux: 0.0, known_impacts: false, dt_max: 1.0, ..Default::default() });
            for k in 0..30 {
                (s.clim.fossil, s.clim.log_o2) = (fossil, 0.0);
                let had = s.clim.carbon;
                s.climate_step();
                let c = &s.clim;
                let gained = s.dt * 1e6 * (F_OUT * (c.outgas - c.weathering) - c.net_burial);
                assert!((c.carbon - had - gained).abs() < 0.01 * had, "step {k}: {} Tmol came, {} stayed", gained, c.carbon - had);
                s.step();
            }
            (s.clim.co2, s.clim.gmst, s.clim.net_burial, s.stats.last().unwrap().sed_flux)
        };
        // Where nothing erodes, nothing old can burn.
        let (buries, burns) = (1..=10).map(|k| (end(k, 0.0), end(k, 5.0 * carbon::ROCK))).find(|(a, b)| a.3.min(b.3) > 1.0).expect("a planet with land to erode");
        eprintln!("CO2, temperature, net burial: {buries:?} {burns:?}");
        assert!(buries.2 > burns.2 + 0.5, "{buries:?} {burns:?}");
        assert!(buries.0 < 0.95 * burns.0 && buries.1 < burns.1, "{buries:?} {burns:?}");
    }

    /// A climate settled at a mean near `goal`, by its CO2.
    fn settled(goal: f32) -> (Climate, Bands) {
        let g = Grid::new(4);
        let (mut lo, mut hi) = (-40f32, 40f32);
        let mut c = Climate::new(0.0);
        for _ in 0..12 {
            c.forcing = 0.5 * (lo + hi);
            let mut e = heat::Even::new(&g);
            e.settle(&g, &c, 60);
            let (mean, band) = e.air.bands::<NB>(&g);
            (c.gmst, c.band) = (mean, band.to_vec());
            if mean < goal { lo = c.forcing } else { hi = c.forcing }
        }
        (c, Bands::default())
    }

    /// Studies of Chicxulub find 15-27 C of cooling, 11-15 C at sea and 28-47 C on land, and 15 to over 30 years of recovery.
    #[test]
    fn an_impact_winter_is_as_cold_as_studies_find() {
        let (mut c, b) = settled(20.0);
        let before = c.band.clone();
        let w = c.winter(&b, 10.0, 2.1, 1.5);
        eprintln!("{w:?}");
        assert!((13.0..28.0).contains(&w.mean) && (9.0..17.0).contains(&w.sea) && (24.0..48.0).contains(&w.land), "{w:?}");
        assert!((8.0..60.0).contains(&w.years), "{w:?}");
        assert!(!w.froze && c.band == before, "a warm planet should recover");
        // Averaged over a step this is next to nothing.
        assert!((500.0..2500.0).contains(&w.missed) && w.missed / 0.6e6 < 0.005, "{w:?}");
        // No haze, no winter.
        let calm = c.winter(&b, 0.0, 2.1, 0.0);
        assert!(calm.mean < 0.05 && calm.missed == 0.0 && !calm.froze, "{calm:?}");
    }

    #[test]
    #[ignore = "prints a table"]
    fn which_climates_tip_over() {
        for goal in [5.0, 7.0, 9.0, 11.0, 13.0, 15.0, 18.0, 25.0] {
            for (haze, stay) in [(5.0, 2.1), (10.0, 2.1), (12.0, 2.1), (20.0, 2.1), (10.0, 4.3), (10.0, 10.6)] {
                let (mut c, b) = settled(goal);
                let from = c.gmst;
                let w = c.winter(&b, haze, stay, 1.5);
                eprintln!("from {from:5.1} haze {haze:4.0} stay {stay:4.1}: mean {:5.1} sea {:5.1} years {:6.1} {}", w.mean, w.sea, w.years, if w.froze { "FROZE" } else { "" });
            }
        }
    }

    /// Fu et al. (2024): the same impact freezes a cold planet over, but not a warm one.
    #[test]
    fn only_a_cold_planet_freezes_over() {
        let end = |goal: f32, stay: f32| {
            let (mut c, b) = settled(goal);
            let w = c.winter(&b, 10.0, stay, 1.5);
            assert!(w.froze == (c.gmst < -20.0) && (w.froze || c.gmst > goal - 1.0), "{w:?} left {}", c.gmst);
            w
        };
        assert!([25.0, 18.0, 15.0, 9.0].iter().all(|&t| !end(t, 2.1).froze));
        assert!(end(5.0, 4.3).froze && end(7.0, 4.3).froze && !end(15.0, 4.3).froze && !end(18.0, 4.3).froze);
        // In Brugger et al. an 18 C planet starts to run away if the haze lingers for 10.6 years, but turns back.
        let slow = end(18.0, 10.6);
        assert!(!slow.froze && slow.years > 60.0, "{slow:?}");
    }
}
