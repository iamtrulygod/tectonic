//! What becomes of sunlight over land: how much the ground and the clouds send back, and how much of the rest goes into
//! evaporating water instead of warming the air. Forests are dark, which warms, but they also water the air, which cools the
//! ground and feeds clouds. The amounts come from the plants and the water cycle, so nothing here is set by hand for an age.
//!
//! The energy balance of climate.rs already holds the land of today, averaged. Everything here is the difference from that.
use super::climate::*;
use super::heat::Under;
use super::*;

/// Share of sunlight that clear air sends back, what a full deck of cloud adds, and what air soaks up. In the one-layer model of
/// Donohoe & Battisti (2011) these give the 184-189 W/m^2 that reach land and the 136 that it keeps (Wild et al. 2015).
const AIR: f32 = 0.09;
const DECK: f32 = 0.26;
pub(super) const SOAK: f32 = 0.22;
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
pub(super) const SPREAD: f32 = COOLING + BREEZE;
/// Tall trees stir the air, which cools the ground by about this much, C, compared with grass (Davin & de Noblet-Ducoudre 2010: 0.29 C over
/// the planet, all of it on land). It takes sunshine: `SUNNY` is what today's land keeps, W/m^2.
const STIR: f32 = 1.0;
const SUNNY: f32 = 136.0;

/// Humidity of the whole column of air over today's land, and in it a sky as cloudy as today's. Cloud grows about as fast as humidity: the air over the
/// Sahara holds 0.27 of what it could and has 18% of cloud, over the Amazon 0.82 and 74% (NCEP/NCAR reanalysis, 1991-2020).
const DAMP: f32 = 0.63;
/// Cloud cover from the humidity of the whole column of air.
pub fn cloud(damp: f32) -> f32 {
    (CLOUD + damp - DAMP).clamp(0.05, 0.95)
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
    /// Heat that drier ground and stiller air leave to warm the place, W/m^2. That warmth stays on land and costs the planet nothing, so
    /// neither does it cool the sea.
    pub dries: f32,
}
/// `snow` is the share of the year with snow, `need` what the air could take up, `normal` the same if the ground were no warmer than the
/// air, and `evap` what it got, m/yr.
#[derive(Clone, Copy, Debug)]
pub(super) struct Place {
    pub cover: Cover,
    pub sun: f32,
    pub temp: f32,
    pub snow: f32,
    pub damp: f32,
    pub rain: f32,
    pub need: f32,
    pub normal: f32,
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
        // What usual land would spend on evaporation here. That land would not be as hot as dry ground is, and the sun must pay for it.
        let usual = (LATENT * WET * self.normal).min((kept - lost).max(0.0));
        Shine {
            glare: sky(ground, over).0 - sky(LAND, CLOUD).0,
            kept: BLANKET * (over - CLOUD),
            dries: usual - LATENT * self.evap + SPREAD * STIR * (WOOD - self.cover.wood) * (kept / SUNNY).min(1.5),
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

/// How far air goes before it has taken on the warmth of the ground below, km. A layer 1.5 km deep (1800 kJ/m^2 per degree) loses its own warmth at `SPREAD` in two days,
/// in which a wind of 5 m/s would go 800 km, but winds turn. This is what suits the seasons of the real Earth best, and what the tropics gain without their forests.
const CARRY: f32 = 350.0;
/// Winds carry warmth to cooler places near by: own = w - CARRY^2 d2w/dx2. None is gained or lost.
pub(super) fn even_out<const N: usize>(g: &Grid, own: &[[f32; N]]) -> Vec<[f32; N]> {
    carried(g, own, &vec![0.0; g.n], CARRY)
}
/// Dust that winds raise from bare, dry ground in a year, g/m^2, so that all of the Earth's comes to 5,000 million tons (Kok et al. 2021), and how far they carry it on average, km, so that
/// 7 to 24 mg/m^2 come down on Greenland.
const RAISED: f32 = 160.0;
const FLIES: f32 = 600.0;
/// Silt that wind raises again for every m^3 of meltwater from ice sheets, g. The water brings a kilogram of it: rivers from the ice of Greenland carry 0.9 thousand million tons a year (Overeem et al. 2017).
/// How much of that the wind takes is known only roughly: a third to a half on the plains of Iceland, about a hundredth on the Copper River in Alaska.
const SILT: f32 = 100.0;
/// Spread out what winds carry so many km on average, and lose none. It hangs low, as vapour does, so less of it gets up to high ground; `top` is the height of ground and ice, km.
pub(super) fn carried<const N: usize>(g: &Grid, own: &[[f32; N]], top: &[f32], reach: f32) -> Vec<[f32; N]> {
    let reach = reach * reach;
    // The ties stay the same all the while, and a pentagon has none to a sixth neighbour.
    let ties: Vec<([f32; 6], f32)> = (0..g.n)
        .map(|i| {
            let (mut tie, mut all) = ([0.0; 6], 1.0);
            for (k, &j) in g.nb(i).iter().enumerate() {
                let (up, both) = (top[j as usize] - top[i], reach * g.elen[i][k] / (g.dist[i][k] * g.area[i]));
                let climbs = |up: f32| if up > 0.0 { (-up / water::CLIMB).exp() } else { 1.0 };
                tie[k] = both * climbs(-up);
                all += both * climbs(up);
            }
            (tie, all)
        })
        .collect();
    let (mut w, mut old) = (own.to_vec(), own.to_vec());
    for _ in 0..60 {
        std::mem::swap(&mut w, &mut old);
        for ((w, &own), (ring, (tie, all))) in w.iter_mut().zip(own).zip(g.ring.iter().zip(&ties)) {
            // Several quantities at once cost hardly more than one.
            let mut sum = own;
            for (&j, t) in ring.iter().zip(tie) {
                sum.iter_mut().zip(&old[j as usize]).for_each(|(s, old)| *s += t * old);
            }
            *w = sum.map(|s| s / all);
        }
    }
    w
}

/// Which cells of the map each coarse cell draws on and how much of each, in rising order. So sums over them come out to the last bit as if one walked
/// through the whole map, while many cores work on them.
pub(crate) struct Gather {
    from: Vec<u32>,
    list: Vec<(u32, f32)>,
}
impl Gather {
    /// `c2f` gives the three coarse cells around each of the map and their weights.
    pub fn new(coarse: usize, c2f: &[([u32; 3], [f32; 3])]) -> Gather {
        let mut from = vec![0u32; coarse + 1];
        c2f.iter().flat_map(|(id, _)| id).for_each(|&c| from[c as usize + 1] += 1);
        (0..coarse).for_each(|c| from[c + 1] += from[c]);
        let (mut next, mut list) = (from.clone(), vec![(0, 0.0); 3 * c2f.len()]);
        for (i, (id, w)) in c2f.iter().enumerate() {
            for (&c, &w) in id.iter().zip(w) {
                list[next[c as usize] as usize] = (i as u32, w);
                next[c as usize] += 1;
            }
        }
        Gather { from, list }
    }
    /// Sums of what `f` makes of a cell and its weight, for every coarse cell.
    pub fn sum<const N: usize>(&self, f: impl Fn(usize, f32) -> [f32; N] + Sync) -> Vec<[f32; N]> {
        self.from.par_windows(2).with_min_len(64).map(|w| {
            let mut s = [0f32; N];
            for &(i, w) in &self.list[w[0] as usize..w[1] as usize] {
                s.iter_mut().zip(f(i as usize, w)).for_each(|(s, x)| *s += x);
            }
            s
        }).collect()
    }
}

pub(super) fn blended(b: &Blend, v: impl Fn(usize) -> f32) -> f32 {
    b.0.iter().zip(&b.1).map(|(&c, w)| v(c as usize) * w).sum()
}
/// Share of the sea that ice covers all year where the year averages `mean` at its level.
pub(super) fn frozen(sea: bool, mean: f32) -> f32 {
    if sea { 1.0 - smooth(-9.0, -1.0, mean) } else { 0.0 }
}
/// Several values of the coarse grid at once, which the processor can do side by side.
pub(super) fn blended_all<const N: usize>(b: &Blend, v: &[[f32; N]]) -> [f32; N] {
    let mut s = [0f32; N];
    for (&c, w) in b.0.iter().zip(&b.1) {
        s.iter_mut().zip(&v[c as usize]).for_each(|(s, v)| *s += v * w);
    }
    s
}
impl Sim {
    fn ground_at(&self, i: usize) -> Place {
        let y = self.g.pos[i].y;
        let [a, b] = &self.seasons;
        let need = (0.5 * (a.need[i] + b.need[i])).max(0.02);
        // The water cycle is a step behind and may still hold what evaporated when this was sea, so work out what land evaporates in the
        // same rain. It cannot be more than the air takes up.
        let evap = self.precip[i] * water::evaporated_share(self.precip[i], need, self.cover[i].reach()) + self.lake_evap[i];
        let demand = |temp: f32| water::demand(temp, self.clim.gmst);
        Place {
            cover: self.cover[i],
            sun: self.clim.sun(y),
            temp: self.temp[i],
            snow: self.fine(&self.air.snow, i),
            damp: self.damp[i],
            rain: self.precip[i],
            need,
            normal: need * demand(self.temp[i] - self.ground_warmth(i)) / demand(self.temp[i]),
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
    /// A value of the coarse grid between its cells.
    pub(super) fn fine(&self, v: &[f32], i: usize) -> f32 {
        blended(&self.blend[i], |c| v[c])
    }
    /// How much warmer than the air above it the ground gets for every W/m^2 of sunlight that the place keeps, C: less where water evaporates. In summer the ground is
    /// warmer than the air by this, and in winter colder, so its seasons are wider.
    fn skin_at(&self, i: usize) -> f32 {
        let spent = self.evap.get(i).map_or(0.0, |e| sat(LATENT * e / SUNNY));
        if self.sea[i] || self.ice[i] > 0.05 { 0.0 } else { heat::SKIN * (1.0 - spent) }
    }
    /// How much a place gets of the warmth that the ground gives to the air above it: all on open land, none at sea and high on an ice sheet, and the low rims of ice in between.
    pub(super) fn shares(&self, i: usize) -> f32 {
        if self.sea[i] { 0.0 } else if self.ice[i] > 0.05 { heat::lowly(self.rims(i)) } else { 1.0 }
    }
    /// How much warmer the half-year around northern midsummer is than the year, C: negative in the south, and little where the year's cycle
    /// lags far behind the Sun.
    pub(super) fn lean(&self, i: usize) -> f32 {
        let year = self.year(i);
        winds::HALF_YEAR * self.swing[i] * year[0] / orbit::crest(year)[0].max(1e-6)
    }
    /// The year at a place, C, before cold ground runs out of heat to lose, see `climate::seasonal`.
    pub(super) fn year(&self, i: usize) -> orbit::Year {
        let mut both = [[0f32; 4]; 2];
        for (&c, w) in self.blend[i].0.iter().zip(&self.blend[i].1) {
            for (both, of) in both.iter_mut().zip([self.air.aloft(c as usize), self.air.above(c as usize)]) {
                both.iter_mut().zip(of).for_each(|(a, b)| *a += w * b);
            }
        }
        heat::turns(both[0], both[1], self.shares(i), frozen(self.sea[i], self.fine(&self.air.mean, i)), self.temp[i])
    }
    /// Share of the ground from which wind raises dust: dry, and held neither by plants nor by snow.
    pub(super) fn loose(&self, i: usize) -> f32 {
        (1.0 - smooth(0.1, 0.4, self.wetness(i))) * sat(1.0 - self.cover[i].green()) * (1.0 - self.fine(&self.air.snow, i))
    }
    /// Silt that wind raises from the plains where the meltwater of `ice` leaves it, and drops again in the same cell of the coarse grid, g/m^2 a year.
    pub(super) fn silt(&self, ice: &sheets::Sheets) -> Vec<f32> {
        self.gather.sum(|i, w| [w * self.g.area[i], if self.sea[i] { 0.0 } else { w * self.g.area[i] * ice.melt[i] }]).iter().map(|[all, melt]| SILT * melt / all.max(1.0)).collect()
    }
    /// Dust that settles in each cell of the coarse grid on open ground and the rims of ice, g/m^2 a year. Winds raise it from dry ground that no plant holds, and carry it on until it falls or is washed out.
    /// Which way they blow is left out.
    pub(super) fn dust(&self) -> Vec<f32> {
        if self.steps == 0 {
            return vec![0.0; self.cg.n];
        }
        // Three cells of the coarse grid draw on each cell of the map.
        let loose: Vec<f32> = (0..self.g.n).into_par_iter().with_min_len(1024).map(|i| if !self.sea[i] && self.ice[i] <= 0.05 && self.lake[i] <= 0.002 { self.loose(i) } else { 0.0 }).collect();
        let own = self.gather.sum(|i, w| {
            let top = (self.z[i] - self.sea_level).max(0.0) + self.ice[i] * 0.7;
            let w = w * self.g.area[i];
            [w, w * loose[i], w * top]
        });
        let (raised, top): (Vec<[f32; 1]>, Vec<f32>) = own.iter().map(|[all, loose, top]| ([RAISED * loose / all.max(1.0)], top / all.max(1.0))).unzip();
        // Silt is coarse and falls near the ground that it was raised from: if it went 100 km on average, the middle of Greenland would get 15 times the dust that its ice holds. It once rose from all cold bare
        // ground, and dropped 20 to 70 g a year on each m^2 of Baffin and Ellesmere Island, a thousand times what the ice there holds. No ice age could begin.
        carried(&self.cg, &raised, &top, FLIES).into_iter().flatten().collect()
    }
    /// What lies in each cell of the coarse grid, for the balance of heat.
    pub(super) fn under(&self, shine: &[Shine]) -> Vec<Under> {
        let [a, b] = &self.seasons;
        let steps: Vec<[f32; 3]> = (0..self.g.n).into_par_iter().with_min_len(2048).map(|i| if self.sea[i] { [0.0; 3] } else { self.rims(i) }).collect();
        let sums = self.gather.sum(|i, w| {
            let w = w * self.g.area[i];
            let (land, icy) = (!self.sea[i], self.ice[i] > 0.05);
            [
                w,
                w * shine[i].glare,
                w * shine[i].kept,
                w * 0.5 * (a.vapour[i] + b.vapour[i]),
                w * ((self.z[i] - self.sea_level).max(0.0) + self.ice[i] * 0.7),
                if land { w } else { 0.0 },
                if land && icy { w } else { 0.0 },
                if land && !icy { w * self.cover[i].wood } else { 0.0 },
                if land && !icy { w * self.precip[i] } else { 0.0 },
                if land && !icy { w * (self.z[i] - self.sea_level).max(0.0) } else { 0.0 },
                w * self.skin_at(i),
                if land && icy { w * self.precip[i] } else { 0.0 },
                if land && icy { w * steps[i][0] } else { 0.0 },
                if land && icy { w * steps[i][1] } else { 0.0 },
                if land && icy { w * steps[i][2] } else { 0.0 },
            ]
        });
        sums.into_iter()
            .zip(&self.air.dust)
            .enumerate()
            .map(|(c, ([all, glare, kept, vapour, top, land, sheet, wood, falls, high, skin, snows, low, mid, up], &dust))| {
                let dust = dust + self.air.silt.get(c).unwrap_or(&0.0);
                let (all, open) = (all.max(1.0), (land - sheet).max(1.0));
                Under { dust, snows: snows / sheet.max(1.0), rims: [low, mid, up].map(|x| x / sheet.max(1.0)), land: land / all, sheet: sheet / land.max(1.0), wood: wood / open, falls: falls / open, high: high / open, skin: skin / open, glare: glare / all, kept: kept / all, vapour: vapour / all, top: top / all }
            })
            .collect()
    }
    /// Ease `warmth` towards what dry ground and still air make of each place.
    pub(super) fn dry_out(&mut self, shine: &[Shine]) {
        // Gather on the coarse grid, let winds even it out, and give it back.
        let sums = self.gather.sum(|i, w| [w * shine[i].dries * self.g.area[i], w * self.g.area[i]]);
        let own: Vec<[f32; 1]> = sums.iter().map(|[x, all]| [x / all.max(1.0)]).collect();
        // As a share of warmth in kelvin, which stays above -1 however it is averaged or eased.
        let air: Vec<f32> =
            even_out(&self.cg, &own).iter().zip(&self.air.mean).map(|(&[heat], t)| place_warmth(t + KELVIN, self.clim.forcing, heat)).collect();
        // Slowly enough for the water cycle to follow: each acts on what the other did a step ago.
        let rate = 1.0 - (-self.dt / 2.0).exp();
        for i in 0..self.g.n {
            self.warmth[i] += (self.fine(&air, i) - self.warmth[i]) * rate;
        }
    }
    /// How much warmer this place would be than others at its latitude if both lay by the sea, C: from winds, coasts, clouds and the ground.
    pub fn out_of_place(&self, i: usize) -> f32 {
        self.fine(&self.air.mean, i) - along(&self.clim.band, self.g.pos[i].y) + self.ground_warmth(i)
    }
    /// How much warmer dry ground and still air make the surface here than the air above would, C.
    pub fn ground_warmth(&self, i: usize) -> f32 {
        (self.fine(&self.air.mean, i) + KELVIN) * self.warmth[i]
    }
    #[cfg(test)]
    pub(super) fn mean_warmth(&self) -> f32 {
        (0..self.g.n).into_par_iter().with_min_len(1024).map(|i| self.ground_warmth(i) * self.g.area[i]).collect::<Vec<_>>().iter().sum::<f32>() / self.g.area.iter().sum::<f32>()
    }
    /// Averages over land without ice: reflectivity of the ground, cloud, humidity, evaporation over need, and in W/m^2 sunlight kept,
    /// heat radiated, evaporation and heat left for the air; then extra glare, heat kept by clouds and local warmth.
    pub fn land_heat(&self) -> [f32; 11] {
        let shine = self.shine();
        let (mut sum, mut all) = ([0f32; 11], 0.0);
        for i in (0..self.g.n).filter(|&i| self.open(i)) {
            let p = self.ground_at(i);
            let b = p.budget();
            let x = [p.ground(), cloud(p.damp), p.damp, p.evap / p.need, b[0], b[1], LATENT * p.evap, b[2], shine[i].glare, shine[i].kept, shine[i].dries / SPREAD];
            sum.iter_mut().zip(x).for_each(|(s, x)| *s += x * self.g.area[i]);
            all += self.g.area[i];
        }
        sum.map(|s| s / all.max(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planet::earth;
    use crate::planet::life::Biota;

    /// Down to the last bit, because the same seed has to give the same planet whichever way the sums are made.
    #[test]
    fn sums_for_coarse_cells_are_those_of_a_walk_through_the_map() {
        let (g, cg) = (Grid::new(5), Grid::new(3));
        let c2f: Vec<_> = g.pos.iter().map(|&x| cg.bary(x)).collect();
        let f = |i: usize| (i as f32 * 0.37).sin() * 1e3;
        let mut walk = vec![[0f32; 2]; cg.n];
        for i in 0..g.n {
            for (&c, w) in c2f[i].0.iter().zip(c2f[i].1) {
                walk[c as usize][0] += w * f(i);
                walk[c as usize][1] += w;
            }
        }
        assert_eq!(Gather::new(cg.n, &c2f).sum(|i, w| [w * f(i), w]), walk);
    }

    /// Dry ground is warmer because it spends no heat on evaporation. That heat was once worked out from how warm the ground already was, so a
    /// dry supercontinent on the equator warmed itself to 43 C, with 157 W/m^2 where the sun left 85.
    #[test]
    fn ground_warmed_by_drought_saves_no_more_heat_for_it() {
        let mut s = earth::earth(4);
        earth::settle(&mut s, 60);
        let i = s.g.nearest(V3::from_lat_lon(22.0, 10.0)) as usize;
        let (before, gmst) = (s.ground_at(i).shine().dries, s.clim.gmst);
        assert!(before > 2.0 * SPREAD, "the Sahara should be dry: {before}");
        // Ten degrees warmer, and the air takes up as much more as such warmth allows.
        let more = water::demand(s.temp[i] + 10.0, gmst) / water::demand(s.temp[i], gmst);
        s.warmth[i] += 10.0 / (s.fine(&s.air.mean, i) + KELVIN);
        s.temp[i] += 10.0;
        s.seasons.iter_mut().for_each(|x| x.need[i] *= more);
        let after = s.ground_at(i).shine().dries;
        // Hotter ground glows more, so a little less is left to save.
        assert!((-0.3 * SPREAD..0.05 * SPREAD).contains(&(after - before)), "10 C of warmth turned {before} W/m2 into {after}");
    }
    /// In a hot climate the air could take up more water than the sun can turn to vapour.
    #[test]
    fn dry_ground_saves_no_more_heat_than_the_sun_brings() {
        let bare = Cover { wood: 0.0, herb: 0.0, moss: 0.0, mats: 0.0, ..Default::default() };
        let desert = |temp: f32| {
            let need = water::demand(temp, 17.0);
            Place { cover: bare, sun: 390.0, temp, snow: 0.0, damp: 0.2, rain: 0.005, need, normal: need, evap: 0.005 }
        };
        for t in 0..60 {
            let p = desert(t as f32);
            let ([kept, lost, _], still) = (p.budget(), SPREAD * STIR * WOOD * 1.5);
            assert!(p.shine().dries <= kept - lost + still, "at {t} C dry ground saves {} of {} W/m2", p.shine().dries, kept - lost);
        }
        // The Sahara lies well within its means.
        let p = desert(28.0);
        assert!((p.shine().dries - LATENT * (WET * p.need - p.evap)).abs() < SPREAD, "{p:?}");
    }

    #[test]
    fn winds_even_out_warmth_and_lose_none() {
        let g = Grid::new(4);
        let spot = v3(0.3, 0.5, 0.8).norm();
        // A desert 1100 km across the middle, 10 C too warm.
        let own: Vec<[f32; 1]> = g.pos.iter().map(|p| [if p.dot(spot) > 0.985 { 10.0 } else { 0.0 }]).collect();
        let w = even_out(&g, &own);
        let sum = |v: &[[f32; 1]]| v.iter().zip(&g.area).map(|([x], a)| x * a).sum::<f32>();
        assert!((sum(&w) / sum(&own) - 1.0).abs() < 0.02, "{} of {}", sum(&w), sum(&own));
        let at = |km: f32| w[g.nearest((spot + spot.east_north().0 * (km / R_EARTH)).norm()) as usize][0];
        // The middle of a round spot on flat ground keeps 1 - x K1(x) of its warmth, where x is its radius over the reach of the winds and K1 a Bessel function.
        let x = 0.985f32.acos() * R_EARTH / CARRY;
        let bessel = (0..200).map(|k| 0.05 * k as f32 + 0.025).map(|t| 0.05 * (-x * t.cosh()).exp() * t.cosh()).sum::<f32>();
        let exact = 10.0 * (1.0 - x * bessel);
        assert!((at(0.0) - exact).abs() < 0.5, "{:.2} C in the middle instead of {exact:.2}", at(0.0));
        assert!(at(1500.0) < 0.5 * at(0.0) && at(6000.0) < 0.02 * at(0.0), "{} {} {}", at(0.0), at(1500.0), at(6000.0));
        let flat = even_out(&g, &vec![[3.0]; g.n]);
        assert!(flat.iter().all(|[x]| (x - 3.0).abs() < 1e-3));
    }
    /// Dry ground warms the surface at no cost to the planet.
    #[test]
    fn dry_ground_warms_the_surface() {
        let mut s = Sim::new(crate::params::Params { level: 4, seed: 1, ..Default::default() });
        s.dt = 50.0;
        let east = |i: usize, s: &Sim| s.g.pos[i].x > 0.0;
        let dry: Vec<Shine> = (0..s.g.n).map(|i| Shine { dries: if east(i, &s) { 2.0 * SPREAD } else { 0.0 }, ..Default::default() }).collect();
        s.dry_out(&dry);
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
            assert!(x.dries.abs() < 40.0 * SPREAD, "{x:?}");
        }
    }
    /// Davin & de Noblet-Ducoudre (2010) turned all forests into grass in a model of air, sea and land. The planet cooled by 1.0 C: 1.36 C from
    /// more reflected sunlight, less 0.24 C from less evaporation and 0.29 C from smoother ground. The tropics warmed by 0.5-1 C and the far north
    /// cooled by up to 3-4 C. As long as snow did not follow the seasons, the planet and the north responded by a third of that. The tropics warm by 0.5 C here.
    #[test]
    fn clearing_every_forest_cools_the_planet_but_warms_the_tropics() {
        // Each world starts from the same state. One after another, they differed by 0.15 C with the order.
        let under = |(wood, herb): (f32, f32)| {
            let mut s = earth::earth(4);
            s.planted = Some(Cover { wood, herb, flowers: 1.0, ..Default::default() });
            earth::settle(&mut s, 60);
            let mean = |f: &dyn Fn(usize) -> bool| {
                let on = || (0..s.g.n).filter(|&i| f(i));
                on().map(|i| s.temp[i] * s.g.area[i]).sum::<f32>() / on().map(|i| s.g.area[i]).sum::<f32>()
            };
            let land = |from: f32, to: f32| mean(&|i| s.open(i) && (from..to).contains(&s.g.pos[i].y.abs()));
            [s.clim.gmst + s.clim.local, land(0.0, 0.342), land(0.77, 0.94)]
        };
        let worlds: Vec<[f32; 3]> = [(1.0, 0.0), (0.0, 1.0), (0.0, 0.0)].into_par_iter().map(under).collect();
        let (forest, grass, bare) = (worlds[0], worlds[1], worlds[2]);
        let [all, low, high] = [0, 1, 2].map(|k| grass[k] - forest[k]);
        eprintln!("forest {forest:.2?} grass {all:+.2} tropics {low:+.2} beyond 50 degrees {high:+.2}, bare {:+.2?}", [0, 1, 2].map(|k| bare[k] - forest[k]));
        assert!((11.0..18.0).contains(&forest[0]));
        // Less cloud over drier land makes up for part of the lost sunlight.
        assert!((-1.6..-0.7).contains(&all), "{all}");
        assert!((0.35..1.1).contains(&low) && (-4.3..-2.3).contains(&high), "{low} {high}");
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
            eprintln!("lat {:4.0} T {:5.1} rain {:4.2} need {:4.2} evap {:4.2} damp {:4.2} wood {:4.2} herb {:4.2} snow {:4.2} glare {:6.3} warms {:6.2} warmth {:5.2}", s.g.pos[i].y.asin().to_degrees(), p.temp, p.rain, p.need, p.evap, p.damp, p.cover.wood, p.cover.herb, p.snow, p.shine().glare, p.shine().dries / SPREAD, s.out_of_place(i));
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
