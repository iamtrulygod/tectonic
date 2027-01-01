//! Erosion on land and sediment settling offshore. The rivers themselves are in `rivers`.
use super::books::*;
use super::glaciers;
use super::offshore::{self, SHELF, SHOAL};
use super::rivers::*;
use super::valleys::{self, Work};
use super::wetlands;
use super::*;

/// Erodibility, km/Myr per (km^3/yr)^0.5 of discharge and unit slope. Tuned so rivers bring the
/// sea about as much as today: 17.8 Gt/yr of sediment (Cohen et al. 2022). Sixteen planets bring 16, and their land
/// stands 690 m high on average (Earth 650), which wasn't tuned.
const K_RIVER: f32 = 2.7;
/// Every cell counts as one stretch of river, but holds a web of streams of its own. Small streams cut less, and finer grids show more of them, so there
/// land that rises as fast ends up higher: 1.2 times on cells half as wide, whether they were 480, 240 or 120 km, and for land 2600 or 5000 km across.
const STREAMS: f32 = 0.263;
/// How much harder rivers have to cut on cells `dx` km wide to wear land down as fast as on those of 240 km, for which `K_RIVER` is tuned.
pub(super) fn unseen_streams(dx: f32) -> f32 {
    (240.0 / dx).powf(STREAMS)
}
/// Loose rock that waves of the open ocean take from every km of real shore, km^3/Myr. Tuned for the share of continents
/// under shallow seas, 31% on Earth and 30% on four planets (10 to 42). Where the rock face is 50 m high (assumed) loose ground retreats by 9 cm a
/// year and hard rock by 2; real cliffs by 23 and 3 (medians in Premaillon et al. 2018). With 7.0 the sea covers 44%, and one of the four keeps 19% land.
const WAVES: f32 = 4.7;
/// Bays have bays of their own, so no grid shows all of the shore. A coast is longer by this power less one of how much
/// finer one looks: 1.02 for South Africa, 1.25 for the west of Britain (Mandelbrot 1967).
const RAGGED: f32 = 1.25;
/// Smallest bend that waves feel, km. Assumed: about the length of an ocean wave.
const BEND: f32 = 0.1;
/// Every grid looks at the open sea from this far, km, or from one cell if that is wider. Bends that only finer grids show are part
/// of the hidden shore. Counting them as well once made the 120 km grid lose 1.7 times as much to waves as the 240 km grid.
const RULER: f32 = 240.0;

/// Real shore behind every km that a ruler of this length finds, km.
fn hidden(ruler: f32) -> f32 {
    (ruler / BEND).powf(RAGGED - 1.0)
}

/// What a rule that keeps `share` of something in every 240 km keeps in one cell `dx` km wide.
pub(super) fn per_cell(share: f32, dx: f32) -> f32 {
    1.0 - (1.0 - share).powf(dx / 240.0)
}

/// How much faster slopes wear down per share of the year spent in the frost window. Assumed: a slope there
/// for three months a year wears down twice as fast.
const FROST: f32 = 4.0;
/// Share of runoff that rivers get evenly over the year. Groundwater feeds 49-77% of their flow, but 4-8% of what is stored drains each day, 27% in deserts
/// (medians by climate from 3394 catchments, Beck et al. 2013). So only 1-9% of a half-year's water is left for the other half, and twice that comes evenly:
/// 2-3% where it is dry, 8-19% elsewhere.
const GROUND: f32 = 0.13;
/// How open a coast is to ocean waves, from the share of land within ~1000 km: a straight coast has
/// half, an inland sea more.
fn exposed(shelter: f32) -> f32 {
    1.0 - smooth(0.6, 0.85, shelter)
}
/// Share of the open ocean's wave force left after crossing the shelves, for every sea cell. A coast
/// behind a wide shelf stops retreating; without this, coasts either ran inland or silted up.
fn swell(g: &Grid, sea: &[bool], depth: impl Fn(usize) -> f32 + Sync) -> Vec<f32> {
    let kept: Vec<f32> = (0..g.n).into_par_iter().with_min_len(1024).map(|i| if sea[i] { waves::kept(depth(i), g.dx) } else { 0.0 }).collect();
    let mut s: Vec<f32> = kept.iter().map(|&k| if k == 1.0 { 1.0 } else { 0.0 }).collect();
    // On land and over the deep sea nothing changes.
    let shelf: Vec<u32> = (0..g.n as u32).filter(|&i| kept[i as usize] != 0.0 && kept[i as usize] != 1.0).collect();
    let mut new = vec![0f32; shelf.len()];
    for _ in 0..(4.0 * waves::SHELF_LOSS / g.dx).ceil() as usize {
        new.par_iter_mut().with_min_len(1024).zip(&shelf).for_each(|(x, &i)| *x = kept[i as usize] * g.nb(i as usize).iter().map(|&j| s[j as usize]).fold(0.0, f32::max));
        let mut same = true;
        shelf.iter().zip(&new).for_each(|(&i, &x)| same &= std::mem::replace(&mut s[i as usize], x) == x);
        if same {
            break;
        }
    }
    s
}

/// Rock that waves would take from every land cell if it were loose and nothing but shelves sheltered it, km/Myr. Each cell near
/// the sea looks a `RULER` away, and what it sees there falls on the shore in front of it.
fn surf(g: &Grid, swell: &[f32], sea: &[bool]) -> Vec<f32> {
    let rings = (RULER / g.dx).round().max(1.0) as usize;
    // Land cells by their distance from the sea.
    let mut far: Vec<usize> = sea.iter().map(|&s| if s { 0 } else { usize::MAX }).collect();
    let mut rows: Vec<Vec<usize>> = vec![(0..g.n).filter(|&i| sea[i]).collect()];
    for d in 1..=rings {
        let mut row = vec![];
        for &i in &rows[d - 1] {
            for j in g.nb(i).iter().map(|&j| j as usize) {
                if far[j] == usize::MAX {
                    far[j] = d;
                    row.push(j);
                }
            }
        }
        rows.push(row);
    }
    let sees = |(met, edge, next): &mut (Met, Vec<u32>, Vec<u32>), i: usize| -> f32 {
        met.clear();
        met.add(i as u32);
        edge.clear();
        edge.push(i as u32);
        for _ in 0..rings {
            next.clear();
            next.extend(edge.iter().flat_map(|&k| g.nb(k as usize)).filter(|&&j| met.add(j)));
            std::mem::swap(edge, next);
        }
        edge.sort_unstable();
        edge.iter().map(|&j| swell[j as usize]).sum::<f32>() / edge.len() as f32
    };
    let mut open = vec![0f32; g.n];
    for row in &rows[1..] {
        let seen: Vec<f32> = row.par_iter().with_min_len(64).map_init(|| (Met::new(3 * rings * (rings + 1) + 1), vec![], vec![]), |r, &i| sees(r, i)).collect();
        row.iter().zip(seen).for_each(|(&i, s)| open[i] = s);
    }
    for d in (2..=rings).rev() {
        for &i in &rows[d] {
            let to = || g.nb(i).iter().map(|&j| j as usize).filter(|&j| far[j] == d - 1);
            let part = open[i] * g.area[i] / to().count() as f32;
            to().for_each(|j| open[j] += part / g.area[j]);
            open[i] = 0.0;
        }
    }
    // Around a cell as wide as the ruler runs a shore of 4 km for every km of ruler and km^2 of land.
    let ruler = rings as f32 * g.dx;
    open.iter_mut().for_each(|o| *o *= WAVES * hidden(ruler) * 4.0 / ruler);
    open
}

/// The ground that water, waves and mud meet in this step.
pub(super) struct Lie {
    g: Arc<Grid>,
    z: Vec<f32>,
    sea: Vec<bool>,
    sl: f32,
    valley: Vec<Valley>,
}
/// What the ground alone decides about them. The climate has no say in this, so `step` works it out while that is reckoned: much of either keeps
/// only one core busy.
pub(super) struct Ways<'a> {
    hollows: hollows::Hollows<'a>,
    surf: Vec<f32>,
    floor: offshore::Floor,
}
impl Lie {
    pub fn ways(&self) -> Ways<'_> {
        let Lie { g, z, sea, sl, valley } = self;
        let swell = swell(g, sea, |i| sl - z[i]);
        Ways { hollows: rivers::hollows(g, z, valley, sea, *sl), surf: surf(g, &swell, sea), floor: offshore::floor(g, z, sea, *sl) }
    }
}

impl Sim {
    pub(super) fn lie(&self) -> Lie {
        let valley = self.col.par_iter().with_min_len(1024).map(Valley::of).collect();
        Lie { g: self.g.clone(), z: self.z.clone(), sea: self.sea.clone(), sl: self.sea_level, valley }
    }
    /// Erode, carry and deposit. Returns the mass moved, Gt. All loads are in Gt because rock swells
    /// by a quarter when it turns into loose sediment.
    /// The share of its water that each cell lets go in the northern summer half of the year: what the ground does not give back to the air. Snow waits for
    /// the warm half of the year and then runs off at once.
    pub(super) fn first_half(&self) -> Vec<f32> {
        let [a, b] = &self.seasons;
        (0..self.g.n)
            .into_par_iter()
            .with_min_len(1024)
            .map(|i| {
                let half = self.lean(i);
                let (sa, sb) = (glaciers::snow_share(self.temp[i] + half).powi(2) * a.spare[i].max(0.0), glaciers::snow_share(self.temp[i] - half).powi(2) * b.spare[i].max(0.0));
                let late = if half > 0.0 { sa + sb } else { 0.0 };
                lerp(sat((a.spare[i] - sa + late) / (a.spare[i] + b.spare[i]).max(1e-6)), 0.5, GROUND)
            })
            .collect()
    }
    #[cfg(test)]
    pub(crate) fn surface(&mut self) -> f64 {
        let lie = self.lie();
        self.wear(&lie, lie.ways())
    }
    pub(super) fn wear(&mut self, lie: &Lie, ways: Ways) -> f64 {
        let Ways { hollows, surf, floor } = ways;
        debug_assert!(self.z == lie.z && self.sea == lie.sea, "the ground has moved");
        let g = self.g.clone();
        let area = |i: usize| g.area[i] as f64;
        let (n, dt, sl) = (g.n, self.dt, self.sea_level);
        let z = &self.z;
        let sea = &self.sea;
        let wet = |i: usize| sea[i];
        let cells = || (0..n).into_par_iter().with_min_len(1024);

        // Rain the land did not evaporate. Open water evaporates more than land does.
        let gmst = self.clim.gmst;
        let (runoff, loss): (Vec<f32>, Vec<f32>) =
            cells().map(|i| (self.spare[i], if self.ice[i] > 0.05 { 0.0 } else { (water::demand(self.temp[i], gmst) - (self.precip[i] - self.spare[i])).max(0.0) })).unzip();
        // Snow that lasts turns to ice, which gives its water back where it melts.
        let gl = self.ice_today(&runoff);
        self.air.silt = self.silt(&gl);
        // The orbit swings many times within a step, and the ice comes and goes with it, see ice_ages.rs. So the ice of its swings digs, not that of the average climate, and also where there is none now, as in Norway.
        let ages = std::mem::take(&mut self.ages);
        let swings = (ages.sheets.thick.len() == n).then_some(&ages.sheets);
        let water: Vec<f32> = cells().map(|i| runoff[i] - gl.gain[i] + gl.melt[i]).collect();
        // Rivers follow their valley floors, so they can hold their course through land that rises across it.
        let old = &lie.valley;
        let mut v = Rivers::run(&g, z, old, hollows, sea, sl, &water, &loss, &self.swamp);
        let timing = v.summer_flow(&g, &water, &self.first_half());
        let mostly = |i: usize| swings.map_or(gl.thick[i], |p| p.thick[i].max(gl.thick[i]));
        let ground: Vec<f32> = cells().map(|i| dt * self.p.erosion * swings.map_or_else(|| gl.grind(i, g.area[i], self.temp[i]), |p| p.grind(i, g.area[i], ages.temp[i]))).collect();
        v.hold = self.cover.par_iter().with_min_len(1024).map(|c| c.holds()).collect();

        // What the surface is made of, and how fast hillslopes and ice wear it down.
        let cuts = K_RIVER * unseen_streams(g.dx);
        let mut k = vec![0f32; n];
        let mut rebound = vec![REBOUND; n];
        let mut rho = vec![RHO[FELSIC] as f32; n];
        let mut other = vec![0f32; n];
        let (mut soft, mut bite) = (vec![1f32; n], vec![0f32; n]);
        k.par_iter_mut().zip(&mut rebound).zip(&mut rho).zip(&mut other).zip(&mut soft).zip(&mut bite).with_min_len(1024).enumerate().for_each(|(i, (((((k, rebound), rho), other), soft), bite))| {
            if wet(i) {
                return;
            }
            let c = &self.col[i];
            let loose = sat(c.sed / 0.3);
            // Fresh orogens are fractured and steep; shields are hard and sealed.
            let age = self.t as f32 - c.t_therm;
            let rock = lerp(0.55 + 0.9 * (-age / 250.0).exp(), 1.6, loose);
            *soft = rock;
            *bite = valleys::BED * self.p.erosion * rock * dt * floods(timing[i]);
            *k = cuts * self.p.erosion * rock * self.cover[i].erodible() * dt * floods(timing[i]);
            *rebound = lerp(REBOUND, REBOUND_SED, loose);
            *rho = lerp(RHO[FELSIC] as f32, RHO[SEDIMENT] as f32, loose);
            // Hillslopes and weathering strip relief even far from big rivers.
            let frost = if self.ice[i] > 0.05 { 0.0 } else { glaciers::frost(self.temp[i], self.swing[i]) * sat(self.precip[i] / 0.3) };
            let creep = 0.016 * (z[i] - sl).max(0.0) * (1.0 + FROST * frost) * dt;
            // Waves cut back coasts that rivers do not feed, loose ground fastest.
            let waves = surf[i] * exposed(self.shelter[i]) * lerp(0.2, 1.0, loose) * dt;
            *other = (creep + waves) * self.p.erosion + ground[i];
        });
        // What ice has dug below the river catches mud once the ice has gone for good.
        let dug = |i: usize| !wet(i) && old[i].scour > 0.0 && mostly(i) < 0.05;
        if (0..n).any(dug) {
            v.basin = cells().map(|i| if dug(i) { old[i].room() as f64 * area(i) * RHO[SEDIMENT] } else { 0.0 }).collect();
        }
        let links = v.links(&g, z);
        let mut e = v.incise(&g, z, &links, sl, &k, &rebound, &rho, &other);

        // Waves keep the sea open, less so where it is narrow or where much mud from rivers has drifted to. How much they bring is not known for certain before the
        // ground has been dug, but well enough for this.
        let load: Vec<f64> = cells().map(|i| if wet(i) { 0.0 } else { (e[i] * rho[i]) as f64 * area(i) }).collect();
        let mut mud = v.sort(&g, z, &links, load, vec![]).sea;
        mud.iter_mut().for_each(|m| *m *= 1.0 - DISSOLVED);
        offshore::along_shelf(&g, &floor.shelf, [&mut mud]);
        let [a, b] = &self.seasons;
        let storms = self.ways.storms(&g, sea, |i| sl - z[i], |i| a.air.gust(i).hypot(b.air.gust(i)) * 0.5f32.sqrt(), |i| floor.shelf[i] || mud[i] > 0.0);
        let deepest = waves::Waves::ocean().reach();
        let (free, waves): (Vec<f32>, Vec<f32>) = cells().map(|i| storms[i].map_or((deepest, 1.0), |w| (w.open((mud[i] / dt as f64 / 1e6) as f32, g.dx), w.power()))).unzip();
        e.par_iter_mut().with_min_len(1024).enumerate().filter(|&(i, _)| wet(i)).for_each(|(i, e)| *e = waves::stirred(sl - z[i], free[i], dt));

        // Take the rock. Only what is really there joins the river.
        (self.dug, self.toll) = self.dig(&e);
        let (mut young, mut rotten, mut fresh) = (0f64, 0f64, 0f64);
        let (mut load, mut coarse) = (vec![0f64; n], vec![0f64; n]);
        let mut moved = 0.0;
        let cols = &self.col;
        let (soft_sand, temp) = (self.soft_sand, &self.temp);
        let took: Vec<[f64; 4]> = self.d.par_iter_mut().zip(&mut self.erosion).zip(&self.dug).zip(&mut load).zip(&mut coarse).with_min_len(1024).enumerate().map(|(i, ((((d, wear), x), load), coarse))| {
            if wet(i) {
                return [0.0; 4];
            }
            d.sed -= x.sed;
            d.ho -= x.ho;
            d.hc -= x.hc;
            d.grit -= x.sed * (x.sand - cols[i].sand);
            let m = (x.sed as f64 * RHO[SEDIMENT] + x.ho as f64 * RHO[BASALT] + x.hc as f64 * RHO[FELSIC]) * area(i);
            *load = m;
            // Sand itself hardly dissolves, but what is not quartz rots. Basalt makes none.
            let old = (x.sed * x.sand) as f64 * RHO[SEDIMENT] * area(i);
            let gone = old * (soft_sand * sand::rots(temp[i], runoff[i])) as f64;
            let rock = x.hc as f64 * RHO[FELSIC] * (1.0 - DISSOLVED) * area(i);
            let new = rock * sand::from_rock(temp[i], runoff[i]) as f64;
            *coarse = (old - gone + new).min(m);
            *wear = x.all() / dt;
            [m, new, rock * sand::QUARTZ as f64, gone]
        }).collect();
        for &i in &v.order {
            let [m, new, quartz, gone] = took[i as usize];
            moved += m;
            (fresh, young, rotten) = (fresh + new, young + new - quartz, rotten + gone);
        }
        let all = self.sand() * RHO[SEDIMENT];
        self.soft_sand = ((self.soft_sand as f64 * all + young - rotten) / (all + fresh - rotten).max(1.0)).clamp(0.0, 1.0) as f32;
        let Carried { drop, caught, sea: mut flux, sand: laid_sand, mut sea_sand } = v.sort(&g, z, &links, load, coarse);
        // What reaches the sea has lost its dissolved part on the way. That comes out of the mud, for quartz hardly dissolves.
        let mut solution = 0.0;
        for (all, sand) in flux.iter_mut().zip(&sea_sand).filter(|x| *x.0 > 0.0) {
            let gone = (*all * DISSOLVED).min(*all - sand).max(0.0);
            solution += gone;
            *all -= gone;
        }
        self.sand_flux = (sea_sand.iter().sum::<f64>() / flux.iter().sum::<f64>().max(1e-9)) as f32;
        let km = |mass: &[f64]| -> Vec<f32> { cells().map(|i| (mass[i] / (area(i) * RHO[SEDIMENT])) as f32).collect() };
        let (laid, caught) = (km(&drop), km(&caught));
        let lost: Vec<f32> = (0..n).map(|i| if wet(i) { 0.0 } else { self.erosion[i] * dt }).collect();
        self.ice_wear = (ground.iter().zip(&g.area).map(|(h, a)| (h * a) as f64).sum::<f64>() / lost.iter().zip(&g.area).map(|(h, a)| (h * a) as f64).sum::<f64>().max(1.0)) as f32;
        let ice: Vec<f32> = (0..n).map(mostly).collect();
        self.sed_flux = (flux.iter().sum::<f64>() / dt as f64 / 1e6) as f32;
        self.sol_flux = (solution / dt as f64 / 1e6) as f32;
        self.delta = wetlands::deltas(&g, z, sea, sl, &gl.thick, &waves, &flux, dt);
        // What storms stir up travels on with the mud of the rivers.
        for i in (0..n).filter(|&i| wet(i)) {
            let x = &self.dug[i];
            let m = x.sed as f64 * area(i) * RHO[SEDIMENT];
            flux[i] += m;
            sea_sand[i] += m * x.sand as f64;
            moved += m;
        }
        let work = Work { z, sl, dt, lost: &lost, laid: &laid, caught: &caught, soft: &soft, bite: &bite, ground: &ground, ice: &ice };
        let ((valley, fjord), settled) = rayon::join(|| valleys::carve(&g, &v, old, &work), || offshore::sort(&g, z, sea, sl, &floor, &free, flux, sea_sand));
        self.coal = v.order.par_iter().with_min_len(1024).map(|&i| i as usize).map(|i| wetlands::coal(g.area[i], self.swamp[i], self.veg[i], laid[i] - lost[i], dt)).collect::<Vec<_>>().iter().sum();
        let cols = &self.col;
        self.d.par_iter_mut().zip(&mut self.erosion).zip(valley.par_iter().zip(old)).with_min_len(1024).enumerate().for_each(|(i, ((d, wear), (new, old)))| {
            (d.cut, d.gape, d.scour) = (new.cut - old.cut, new.gape - old.gape, new.scour - old.scour);
            if wet(i) {
                return;
            }
            let h = laid[i];
            d.sed += h;
            if drop[i] > 0.0 {
                d.sort(h, (laid_sand[i] / drop[i]) as f32, cols[i].sand);
            }
            *wear -= h / dt;
        });

        // Dissolved rock settles as shells: on sunlit shelves, and since the Mesozoic also in the deep.
        let km = |i: usize| area(i) * RHO[SEDIMENT];
        let space = |i: usize| if wet(i) && sl - z[i] < SHELF { ((sl - z[i] - free[i].max(0.05)).max(0.0) / SHOAL) as f64 * km(i) * 0.5 } else { 0.0 };
        let shelves: f64 = cells().map(space).collect::<Vec<_>>().iter().sum();
        let lime = solution * life::Biota::at(self.t as f32, self.clim.log_o2, self.p.life).shelf as f64;
        let fit = (lime / shelves.max(1e-9)).min(1.0);
        self.swamp = cells()
            .map(|i| {
                if wet(i) || v.depth[i] > 0.002 || gl.thick[i] > 0.05 {
                    return 0.0;
                }
                let fall = |(k, &j): (usize, &u32)| (z[i] - z[j as usize].max(sl)).abs() / g.dist[i][k];
                let slope = g.nb(i).iter().enumerate().map(fall).sum::<f32>() / g.nn[i] as f32;
                wetlands::swamp(runoff[i], slope, valley[i].depth(), self.temp[i] + self.swing[i], self.delta[i], self.col[i].sandy())
            })
            .collect();
        let offshore::Settled { drop: mud, left, sand: sea_sand, left_sand } = settled;
        let abyss = solution - shelves * fit + left;
        let deep: f64 = (0..n).filter(|&i| wet(i) && sl - z[i] > 1.0).map(area).sum();
        // Spread the rest evenly, over deep water if there is any, else over every cell.
        let everywhere = deep <= 0.0;
        let total = if everywhere { (0..n).map(area).sum() } else { deep };
        let ooze = (abyss / RHO[SEDIMENT] / total) as f32;
        let ooze_sand = (left_sand / RHO[SEDIMENT] / total) as f32;
        self.d.par_iter_mut().zip(&mut self.erosion).zip(&self.dug).with_min_len(1024).enumerate().for_each(|(i, ((d, wear), x))| {
            if wet(i) {
                let h = ((mud[i] + space(i) * fit) / km(i)) as f32;
                d.sed -= x.sed;
                d.grit -= x.sed * (x.sand - cols[i].sand);
                d.sed += h;
                d.grit += (sea_sand[i] / km(i)) as f32 - h * cols[i].sand;
                *wear = (x.sed - h) / dt;
            }
            if everywhere || wet(i) && sl - z[i] > 1.0 {
                d.sed += ooze;
                d.grit += ooze_sand - ooze * cols[i].sand;
                *wear -= ooze / dt;
            }
        });
        // Mud has raised the floors of lakes. One that filled up is a plain by the end of the step.
        for i in 0..n {
            if v.depth[i] <= 0.0 {
                continue;
            }
            let rise = ((drop[i] / km(i)) as f32 * REBOUND_SED).min(v.depth[i]);
            self.z[i] += rise;
            v.depth[i] -= rise;
        }
        // Water also fills what ice has dug, once the ice has gone.
        self.lake_water = (0..n).map(|i| (v.depth[i] + if wet(i) || gl.thick[i] > 0.05 { 0.0 } else { valley[i].room() }) as f64 * area(i)).sum();
        self.runoff = (v.to_sea + gl.calved) as f32;
        self.inland = v.inland;
        self.flow = cells().map(|i| g.nb(i).iter().position(|&j| j == v.out[i][0].to).unwrap_or(6) as u8).collect();
        let rate = 1.0 - (-dt / 0.4).exp();
        for &i in &v.order {
            let i = i as usize;
            self.ice[i] += (gl.thick[i] - self.ice[i]) * rate;
        }
        self.melt = gl.melt;
        (self.ice_gain, self.ice_melt, self.calved) = (gl.gained as f32, gl.melted as f32, gl.calved as f32);
        self.summer_flow = timing;
        self.lake = v.depth;
        self.gorge = v.gorge;
        (self.valley, self.fjord) = (valley, fjord);
        // What ice did to a coast wears off within some two million years (assumed), so the maps do not change at once when an edge of the ice moves.
        let fades = (-dt / 2.0).exp();
        self.ice_age.par_iter_mut().with_min_len(2048).zip(&ice).for_each(|(old, new)| *old = lerp(*new, *old, fades));
        self.lake_evap = v.lake_evap;
        (self.banks, self.plain) = (v.banks, v.plain);
        self.discharge = v.q;
        self.ages = ages;
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dry hollows deeper than 1 km once got deep-sea mud that no river had brought.
    #[test]
    fn deep_sea_mud_stays_in_the_sea() {
        let mut s = crate::planet::tests::quiet();
        let hollow: Vec<usize> = (0..s.g.n).filter(|&i| s.z[i] < s.sea_level - 2.0).step_by(40).collect();
        assert!(hollow.len() > 10);
        hollow.iter().for_each(|&i| s.sea[i] = false);
        s.d.iter_mut().for_each(|d| *d = Default::default());
        let moved = s.surface();
        let net: f64 = s.tally().iter().sum();
        assert!(moved > 0.0 && net.abs() / moved < 1e-6, "{net:.2e} Gt appeared while {moved:.2e} Gt moved");
    }

    /// Mud once lost a sixth of itself to solution each time that a river picked it up, however often it had been laid down on the way. Of what reached the sea, 31% was dissolved.
    #[test]
    fn rock_dissolves_once_on_its_way_to_the_sea() {
        let mut s = crate::planet::tests::quiet();
        s.d.iter_mut().for_each(|d| *d = Default::default());
        s.surface();
        // Waves dig as well, in the sea.
        let dug: f64 = s.dug.iter().zip(&s.g.area).zip(&s.sea).filter(|x| !*x.1).map(|((x, &a), _)| (x.sed as f64 * RHO[SEDIMENT] + x.ho as f64 * RHO[BASALT] + x.hc as f64 * RHO[FELSIC]) * a as f64).sum();
        let (mud, gone) = (s.sed_flux as f64, s.sol_flux as f64);
        let (share, left) = (gone / (mud + gone), (mud + gone) * s.dt as f64 * 1e6 / dug);
        println!("{share:.4} of what leaves the land is dissolved, and {left:.2} of what rivers pick up leaves it");
        assert!(left < 0.95, "too little settles on the way to tell");
        // A load that is nearly all sand has less to lose.
        assert!((share / DISSOLVED - 1.0).abs() < 0.01, "{share:.3} of what leaves the land is dissolved");
    }

    /// A lake that filled with mud within a step was still reported full of water. Such lakes popped up all over
    /// the plains and were gone a step later.
    #[test]
    fn a_lake_full_of_mud_is_a_plain() {
        let mut s = Sim::new(Params { level: 5, ..Default::default() });
        s.step();
        // A wet continent 10,000 km across, rough on the scale of a cell.
        let (g, mut r) = (s.g.clone(), Rng::new(7));
        for i in 0..g.n {
            let land = g.pos[i].x > 0.7;
            s.sea[i] = !land;
            s.z[i] = s.sea_level + if land { 0.6 + r.range(0.0, 0.15) } else { -4.0 };
            s.col[i] = Col { hc: if land { 36.0 } else { 0.0 }, ho: 7.0, sed: 0.5, lith: 120.0, ..Default::default() };
            (s.precip[i], s.spare[i]) = (1.0, 0.4);
        }
        // The same ground on the plates, which give the rivers their load.
        for k in 0..s.plates.len() {
            let (m, plate) = (s.plates[k].m, &mut s.plates[k]);
            plate.loc.iter().zip(&mut plate.cols).for_each(|(&l, c)| *c = s.col[g.nearest(m.mul(g.pos[l as usize])) as usize]);
        }
        s.d.iter_mut().for_each(|d| *d = Default::default());
        let before = s.z.clone();
        s.surface();
        let (mut filled, mut lakes) = (0, 0);
        for i in (0..g.n).filter(|&i| !s.sea[i]) {
            let (rise, mud) = (s.z[i] - before[i], s.d[i].sed * REBOUND_SED);
            if s.lake[i] > 0.0 {
                lakes += 1;
                assert!((rise - mud).abs() < 1e-4, "{mud} km of mud should raise a lake's floor as much, not {rise}");
            } else if rise > 0.0 {
                filled += 1;
                assert!(rise <= mud + 1e-4, "ground rose {rise} km under {mud} km of mud");
            }
        }
        assert!(lakes > 5 && filled > 2, "{lakes} lakes and {filled} filled ones are too few to tell");
    }

    /// Lowland that the sea flooded once stayed a few metres deep for good: storms kept new mud from settling, but left the old ground alone.
    #[test]
    fn storms_deepen_land_that_the_sea_has_flooded() {
        let mut s = Sim::new(Params { level: 5, ..Default::default() });
        s.step();
        // A continent with a flooded rim 5 m deep and 2500 km wide.
        let g = s.g.clone();
        let rim = |i: usize| (0.35..0.7).contains(&g.pos[i].x);
        for i in 0..g.n {
            let land = g.pos[i].x >= 0.7;
            s.sea[i] = !land;
            s.z[i] = s.sea_level + if land { 0.4 } else if rim(i) { -0.005 } else { -4.0 };
            s.col[i] = Col { hc: if land || rim(i) { 33.0 } else { 0.0 }, ho: 7.0, sed: 1.0, lith: 120.0, ..Default::default() };
            (s.precip[i], s.spare[i]) = (1.0, 0.3);
        }
        for k in 0..s.plates.len() {
            let (m, plate) = (s.plates[k].m, &mut s.plates[k]);
            plate.loc.iter().zip(&mut plate.cols).for_each(|(&l, c)| *c = s.col[g.nearest(m.mul(g.pos[l as usize])) as usize]);
        }
        s.d.iter_mut().for_each(|d| *d = Default::default());
        let moved = s.surface();
        let net: f64 = s.tally().iter().sum();
        assert!(moved > 0.0 && net.abs() / moved < 1e-6, "{net:.2e} Gt appeared while {moved:.2e} Gt moved");
        // Out of reach of the mud that rivers bring.
        let far: Vec<f32> = (0..g.n).filter(|&i| (0.4..0.5).contains(&g.pos[i].x)).map(|i| -1000.0 * SHOAL * s.d[i].sed).collect();
        let fall = far.iter().sum::<f32>() / far.len() as f32;
        let gain: f64 = (0..g.n).filter(|&i| g.pos[i].x < 0.35).map(|i| (s.d[i].sed * g.area[i]) as f64).sum();
        eprintln!("in {:.1} Myr storms lower {} flooded cells by {fall:.0} m, and the deep sea gains {gain:.0} km3", s.dt, far.len());
        assert!((10.0..110.0).contains(&fall) && gain > 0.0, "the floor fell by {fall} m, the deep sea gained {gain} km3");
        assert!((0..g.n).all(|i| !s.sea[i] || s.d[i].hc == 0.0 && s.d[i].ho == 0.0), "storms took hard rock");
    }

    /// Coasts once felt the full ocean however wide their shelf, so a small change in wave strength
    /// decided between drowned continents and none under water at all.
    #[test]
    fn wide_shelves_shelter_the_coast() {
        let at_coast = |level: u32, width: f32| {
            let g = Grid::new(level);
            let x: Vec<f32> = g.pos.iter().map(|p| p.x.clamp(-1.0, 1.0).acos() * R_EARTH - 5000.0).collect();
            let sea: Vec<bool> = x.iter().map(|&x| x > 0.0).collect();
            let s = swell(&g, &sea, |i| if x[i] < width { 0.05 } else { 4.0 });
            let coast: Vec<f32> = (0..g.n).filter(|&i| sea[i] && x[i] < g.dx * 0.7).map(|i| s[i]).collect();
            assert!((0..g.n).all(|i| sea[i] || s[i] == 0.0));
            coast.iter().sum::<f32>() / coast.len() as f32
        };
        let force: Vec<f32> = [0.0, 500.0, 1000.0].iter().map(|&w| at_coast(5, w)).collect();
        assert!(force[0] == 1.0 && force[1] < 0.5 && force[2] < 0.5 * force[1], "{force:?}");
        let fine = at_coast(6, 500.0);
        assert!((fine / force[1] - 1.0).abs() < 0.35, "a finer grid gives {fine}, not {}", force[1]);
    }

    /// Finer grids show more bays and headlands. All of them once felt the full ocean, so waves took 1.7 times as much rock
    /// from the same planet on the 120 km grid as on the 240 km grid.
    #[test]
    fn waves_take_as_much_from_a_ragged_coast_on_any_grid() {
        let taken = |level: u32, land: &dyn Fn(V3) -> f32| -> (f32, f32) {
            let g = Grid::new(level);
            let sea: Vec<bool> = g.pos.iter().map(|&p| land(p) < 0.0).collect();
            let open: Vec<f32> = sea.iter().map(|&s| s as u8 as f32).collect();
            let rock = surf(&g, &open, &sea);
            assert!((0..g.n).all(|i| rock[i] == 0.0 || !sea[i] && g.nb(i).iter().any(|&j| sea[j as usize])), "waves break inland");
            let shore: f32 = (0..g.n).filter(|&i| !sea[i]).map(|i| g.nb(i).iter().enumerate().filter(|(_, &j)| sea[j as usize]).map(|(k, _)| g.elen[i][k]).sum::<f32>()).sum();
            (rock.iter().zip(&g.area).map(|(r, a)| r * a).sum(), shore)
        };
        // Bends of half the size are 0.7 times as deep, which makes a coast of fractal dimension 1.5.
        let ragged = |p: V3| p.x - 0.3 + (0..8).map(|o| 1.4 * 0.7f32.powi(o) * fbm(p * 2f32.powi(o + 1), 4 + o as u32, 1)).sum::<f32>();
        let round = |p: V3| p.x - 0.3;
        for (name, land, bends) in [("ragged", &ragged as &dyn Fn(V3) -> f32, 1.2), ("round", &round, 0.9)] {
            let (all, shore) = taken(5, land);
            for level in 6..=7 {
                let (rock, long) = taken(level, land);
                println!("{name} coast, level {level} against 5: {:.3} times as long, loses {:.3} times as much", long / shore, rock / all);
                assert!((rock / all - 1.0).abs() < 0.12, "{name} coast: level {level} loses {:.2} times as much as level 5", rock / all);
                assert!(long / shore > bends, "{name} coast: only {:.2} times as long on level {level}", long / shore);
            }
        }
        // Wider cells hide more of the shore.
        let (wide, _) = taken(4, &round);
        assert!((wide / taken(5, &round).0 / hidden(480.0) * hidden(240.0) - 1.0).abs() < 0.12);
    }
}
