//! Making, reworking and floating the crust.
use super::*;
use std::collections::VecDeque;

/// Oceanic crust from decompression melting at a given potential temperature, km.
/// ~7 km at 1350 C, ~27 km at 1550 C (after McKenzie & Bickle 1988).
pub fn oceanic_thickness(tp: f32) -> f32 {
    let d = tp - 1350.0;
    (7.0 + 0.06 * d + 2.0e-4 * d * d.max(0.0)).clamp(4.0, 40.0)
}
/// Buoyancy fraction of the melt-depleted root left behind by crust formed at `tp`.
pub fn depletion(tp: f32) -> f32 {
    0.30 + 0.30 * smooth(1400.0, 1530.0, tp)
}
/// Oceanic plates stop thickening once small-scale convection sets in beneath them.
pub fn ocean_lith_max(tp: f32) -> f32 {
    104.0 * (1.0 - 0.0012 * (tp - 1350.0).max(0.0))
}

/// How long a plate's strength holds a crater's floor down, Myr. A guess: the ground below Chicxulub's fill is still
/// ~700 m lower inside the crater than outside after 66 Myr.
const DENT_LASTS: f32 = 150.0;
/// Seafloor under water sinks by rho_w / (rho_m - rho_w) of the depth measured in air.
pub const LOAD: f32 = 1.454;

/// A plate that goes down is bent below the level at which it would float. How much water a trench holds below the floor of the sea around it,
/// km3 for each km of its length. The same on any grid, or the sea would rise as cells get narrower.
const TRENCH: f32 = 60.0;

/// Per-column ageing that needs no neighbours.
#[inline(always)]
pub fn evolve(c: &mut Col, dt: f32, lith_max: f32, f: &Fades) {
    if c.cont() {
        // Conductive relaxation towards a thickness set by how depleted the root is.
        let eq = 40.0 + 270.0 * c.depl;
        c.lith += (eq - c.lith) * f.root;
    } else {
        // lith = 10 sqrt(age), written as growth of lith^2.
        if c.lith < lith_max {
            c.lith = (c.lith * c.lith + 100.0 * dt).sqrt().min(lith_max);
        }
    }
    c.weak *= f.weak;
    c.volc *= f.volc;
    c.imp *= f.imp;
    c.strain *= f.strain;
    c.dent *= f.dent;
}
/// What is left of each trace after a step, and how much of its way the root of a continent goes in that time.
pub struct Fades {
    root: f32,
    weak: f32,
    volc: f32,
    imp: f32,
    strain: f32,
    dent: f32,
}
impl Fades {
    pub fn new(dt: f32) -> Fades {
        let left = |lasts: f32| (-dt / lasts).exp();
        Fades { root: 1.0 - left(160.0), weak: left(700.0), volc: left(3.0), imp: left(220.0), strain: left(25.0), dent: left(DENT_LASTS) }
    }
}

/// Elevation (km) of a column in air, relative to the datum where a fresh 7 km thick mid-ocean
/// ridge sits 2.6 km under water. Densities: crust 2870/2900, sediment 2300, mantle 3300.
#[inline(always)]
pub fn float(c: &Col) -> f32 {
    // Depletion offsets most, not all, of a cold root's weight, so old cratons ride low.
    // Basalt at the base of a continent turns to dense garnet granulite (~3120 kg/m^3).
    let mafic = 0.1212 - 0.066 * smooth(8.0, 25.0, c.hc);
    0.1303 * c.hc + mafic * c.ho.min(45.0) + 0.303 * c.sed - 0.0238 * c.lith * (1.0 - 0.8 * c.depl) - 2.47
}

/// Volcanoes stand where the slab has come to a depth of about 100 km. That is 166 km behind the trench on average, 60 more or less (Gill 1981 †).
const BEHIND: f32 = 166.0;
const STRAYS: f32 = 60.0;
/// How far from the trench magma still comes up, km.
const ARC: f32 = 330.0;

/// Behind trenches the plate is 50 to 60 km thick over 250 to more than 900 km, against 150 to 300 under old cores of continents (Currie &
/// Hyndman 2006, Hyndman et al. 2005). Here it is worn down to `HOT_LITH` km, less so from 0.7 of `HOT_REACH` km on.
const HOT_LITH: f32 = 60.0;
const HOT_REACH: f32 = 700.0;
/// How long the wear takes, Myr. A guess.
const HOT_IN: f32 = 15.0;

impl Sim {
    /// How much of the magma of the trenches near it each cell gets, compared with others. Volcanoes stand well behind the trench, and in groups
    /// some hundred km long with quiet stretches between, not in an even wall. The magma was once thickest in the trench itself, so every such coast had a smooth, steep rim, and island arcs were
    /// ribbons of constant width. Also gives the cells around every such trench cell and how far away they are.
    #[allow(clippy::type_complexity)]
    fn arcs(&self) -> (Vec<f32>, Vec<(usize, Vec<(u32, f32)>)>) {
        /// How far apart groups of volcanoes lie, half a wave, km, and how unequal they are, as a power of e.
        const GROUPS: f32 = 250.0;
        const UNEQUAL: f32 = 0.9;
        let g = &*self.g;
        let mut far = vec![f32::MAX; g.n];
        let trench: Vec<usize> = (0..g.n).filter(|&i| self.btype[i] == B_TRENCH && self.overriding[i]).collect();
        let around: Vec<_> = trench.into_par_iter().with_min_len(16).map(|i| (i, g.disc(g.pos[i], ARC.max(1.2 * g.dx)))).collect();
        for (i, disc) in &around {
            for &(j, d) in disc {
                if self.own[j as usize] == self.own[*i] {
                    far[j as usize] = far[j as usize].min(d);
                }
            }
        }
        // Coarse cells blur the arc.
        let wide = STRAYS.hypot(0.25 * g.dx);
        let share = far.par_iter()
            .with_min_len(1024)
            .enumerate()
            .map(|(i, &d)| {
                if d == f32::MAX {
                    return 0.0;
                }
                // The groups ride on the plate.
                let x = self.plates[self.own[i] as usize].m.tmul(g.pos[i]) * (R_EARTH / GROUPS);
                (-0.5 * ((d - BEHIND) / wide).powi(2) + UNEQUAL * fbm(x, self.p.seed as u32 ^ 77, 1) / 0.18).exp()
            })
            .collect();
        (share, around)
    }
    /// Felsic crust production at arcs, plume volcanism, melting of thick basalt.
    pub(crate) fn magmatism(&mut self) {
        let g = self.g.clone();
        let dt = self.dt;
        let tp = self.mantle.tp;
        let hot = sat((tp - 1350.0) / 250.0);
        self.volc_total = self.area_new * oceanic_thickness(tp);

        // Arcs: wet melting above the slab. They make good the 4.5 km^3 of crust lost each year (Clift et al. 2009, without
        // the 0.4 that dissolves, which is not lost here). Here 4.1 km^2 of seafloor sink a year, so that takes 1.1 km^3 per km^2. Young slabs
        // feed no volcanoes yet, so ripe ones make more. Subduction erosion takes back ~1.3 km^3/yr globally, ~0.4 per km^2.
        let make = 1.6;
        let (share, around) = self.arcs();
        for (i, disc) in around {
            let slab = self.col[i].slab;
            let len = 0.5 * g.elen[i][..g.nn[i] as usize].iter().zip(g.nb(i)).filter(|(_, &j)| self.own[j as usize] != self.own[i]).map(|e| e.0).sum::<f32>()
                + 0.25 * g.dx;
            let sub = self.conv[i].max(0.0) * len * dt; // km^2 subducted
            let ripe = smooth(70.0, 180.0, slab);
            let v = make * sub * ripe;
            let own = self.own[i];
            if v > 0.0 {
                self.volc_total += v;
                self.books.flow(Flow::Arcs, v);
                self.spread_over(disc, i, ARC, v, |s, j| {
                    if s.own[j] != own { 0.0 }
                    // Thick crust fills its own melt trap; magma stalls and spreads.
                    else { share[j] * (sat((60.0 - s.col[j].hc) / 25.0) + 0.05) }
                }, |d, h| {
                    d.hc += h;
                    d.juv += h;
                    d.volc += h * 0.8;
                    d.thin += h * 0.05;
                    d.weak += h * 0.02;
                    d.therm += (h * 0.5).min(1.0);
                });
            }
            let c = &self.col[i];
            if c.hc > 2.0 {
                let e = (0.5 * sub / g.area[i]).min(0.2 * c.hc);
                self.d[i].hc -= e;
                self.books.flow(Flow::Trenches, -e * g.area[i]);
            }
        }

        // Plumes.
        for k in 0..self.mantle.plumes.len() {
            let p = self.mantle.plumes[k];
            let own = self.own[g.nearest(p.pos) as usize];
            if p.head > 1.0 {
                // Heads empty over ~1.5 Myr. While they do, they thin the plate by a fixed amount in all, however many
                // steps that takes. A head of a million km^3 removes 40% of the plate, 50-80 km, and so lifts it by
                // up to a kilometre. At least 60 km went under Siberia (Sobolev 2010); a dome ~1000 m high is
                // what plume theory expects (He et al. 2003 infer that much under Emeishan; others dispute it).
                let v = p.head * (1.0 - (-dt / 0.7).exp());
                self.mantle.plumes[k].head -= v;
                self.volc_total += v;
                self.clim.pulse_co2 += v / 1e6;
                let i = g.nearest(p.pos) as usize;
                let hit = (0.5 * (p.size / 1e6).cbrt()).min(0.8) * v / p.size;
                self.spread(i, p.head_r, v, |_, _| 1.0, |d, h| {
                    d.ho += h;
                    d.volc += h * 1.5;
                    d.thin += hit;
                    d.weak += 2.0 * hit;
                    d.therm += 2.0 * hit;
                });
            } else {
                let i = g.nearest(p.pos) as usize;
                let lid = (70.0 / self.col[i].lith.max(20.0)).powi(2).min(2.0);
                let v = p.flux * lid * dt;
                self.volc_total += v;
                self.spread(i, 170.0, v, |s, j| if s.own[j] == own { 1.0 } else { 0.3 }, |d, h| {
                    d.ho += h;
                    d.volc += h;
                    d.thin += 0.012 * dt;
                    d.weak += 0.008 * dt;
                });
            }
        }

        // Thick mafic crust melts at its base to felsic (TTG) magma while the dense residue
        // founders. This built the first continents and shuts down as the mantle cools.
        let (col, sinks) = (&self.col, 1.0 - (-dt / 40.0).exp());
        let add: f32 = self
            .d
            .par_iter_mut()
            .with_min_len(512)
            .enumerate()
            .map(|(i, d)| {
                let c = &col[i];
                // Basalt ponded under continents turns to dense garnet granulite and founders sooner.
                let lim = if c.cont() { 4.5 } else { 24.0 };
                let x = c.ho - lim;
                if x <= 0.0 {
                    return 0.0;
                }
                let drip = x * sinks;
                let ttg = drip * 0.16 * (0.15 + 0.85 * hot);
                d.ho -= drip;
                d.hc += ttg;
                d.juv += ttg;
                d.volc += ttg * 0.5;
                ttg * g.area[i]
            })
            .fold_chunks(PORTION, || 0f32, |s, x| s + x)
            .collect::<Vec<_>>()
            .iter()
            .sum();
        self.volc_total += add;
        self.books.flow(Flow::Basalt, add);
    }

    /// Water from the slab softens the mantle behind a trench. It churns, and wears the continent above down from below, as far as the next old core,
    /// whose dry root holds. So the ground there is hot, high and weak. Once the trench is gone it cools and thickens again, see `evolve`.
    pub(crate) fn hot_ground(&mut self) {
        let g = self.g.clone();
        // How far each cell lies behind the nearest trench of its plate, and that trench. Slabs give off water once they are deep.
        let mut near: Vec<(f32, u32)> = (0..g.n).into_par_iter().with_min_len(2048).map(|i| (if self.pulls(i, 200.0) { 0.0 } else { HOT_REACH }, i as u32)).collect();
        let mut todo: VecDeque<usize> = (0..g.n).filter(|&i| near[i].0 == 0.0).collect();
        while let Some(i) = todo.pop_front() {
            let from = near[i].1;
            for &j in g.nb(i) {
                let j = j as usize;
                if self.own[j] != self.own[i] || near[j].0 == 0.0 {
                    continue;
                }
                let d = (g.pos[j] - g.pos[from as usize]).len() * R_EARTH;
                if d < near[j].0 {
                    near[j] = (d, from);
                    todo.push_back(j);
                }
            }
        }
        let (dt, col) = (self.dt, &self.col);
        self.d.par_iter_mut().with_min_len(2048).zip(&near).zip(col).for_each(|((d, &(far, _)), c)| {
            if c.cont() && far < HOT_REACH {
                let soft = (1.0 - smooth(0.7, 1.0, far / HOT_REACH)) * (1.0 - smooth(0.42, 0.55, c.depl));
                d.thin += (c.lith / HOT_LITH).ln().max(0.0) * (1.0 - (-dt * soft / HOT_IN).exp());
            }
        });
    }

    /// Over-thickened crust flows sideways under its own weight. Plateaus stayed below ~2 km until
    /// continental lithosphere strengthened in the Neoarchean (Rey & Coltice 2008). Also turns deeply buried sediment into basement.
    pub(crate) fn crust_flow(&mut self) {
        let g = self.g.clone();
        let hmax = 64.0 - 28.0 * smooth(1430.0, 1540.0, self.mantle.tp);
        // Diffusion: the same 2000 km^2/Myr on any grid, up to what one explicit step can carry.
        let k = (2000.0 * self.dt / (g.dx * g.dx)).min(0.16);
        let (dt, t) = (self.dt, self.t as f32);
        let col = &self.col;
        let roots: f32 = self.d.par_iter_mut().with_min_len(512).enumerate().map(|(i, d)| {
            let mut root = 0.0;
            let c = &col[i];
            let ex = |c: &Col| {
                let lim = if t_soft(c) { hmax - 8.0 } else { hmax };
                (c.hc - lim).max(0.0) + 0.02 * (c.hc - 36.0).max(0.0)
            };
            {
                let mut f = 0.0;
                for &j in g.nb(i) {
                    let o = &col[j as usize];
                    // Over-thick crust also spills over its own margin onto the ocean floor.
                    if o.cont() || c.cont() {
                        f += (ex(o) - ex(c)) * g.area[i].min(g.area[j as usize]) / g.area[i];
                    }
                }
                d.hc += k * f;
            }
            // Dense lower crust peels off beneath thick or freshly heated orogens.
            // Tuned to ~1.1 km^3/yr globally (Clift et al. 2009).
            if c.hc > 42.0 {
                let hot = 0.35 + 0.65 * (-(t - c.t_therm).max(0.0) / 60.0).exp();
                root = (c.hc - 42.0) * (1.0 - (-dt * hot / 110.0).exp());
                d.hc -= root;
            }
            if c.sed > 7.0 {
                let m = (c.sed - 7.0) * (1.0 - (-dt / 12.0).exp());
                d.sed -= m;
                d.hc += m * books::LITHIFY;
            }
            root * g.area[i]
        }).fold_chunks(PORTION, || 0f32, |s, x| s + x).collect::<Vec<_>>().iter().sum();
        self.books.flow(Flow::Roots, -roots);
        fn t_soft(c: &Col) -> bool {
            c.lith < 90.0
        }
    }

    /// Crust of one plate carried beneath another, as thickness under each cell of the world, km. It is as much as
    /// welding the plates would add, so the ground has risen by the time they weld. It once rose only then, by up to
    /// 4 km in one step, and small plates jumped up whole.
    pub(crate) fn buried(&self) -> Vec<f32> {
        let (g, own) = (&*self.g, &self.own);
        let parts: Vec<Vec<(u32, f32)>> = self.plates.par_iter().enumerate().map(|(k, p)| {
            let mut out = vec![];
            for ((&l, c), &(id, w)) in p.loc.iter().zip(&p.cols).zip(&self.feet[k]) {
                let other = |q: usize| own[id[q] as usize] as usize != k;
                // Half of a column at the very edge reads as covered by the neighbour, though nothing covers it.
                let under: f32 = (0..3).filter(|&q| other(q)).map(|q| w[q]).sum();
                let share = (2.0 * under - 1.0).max(0.0);
                if share > 0.0 {
                    let km3 = share * reorg::welded(c) * g.area[l as usize];
                    out.extend((0..3).filter(|&q| other(q)).map(|q| (id[q], km3 * w[q] / under)));
                }
            }
            out
        }).collect();
        let mut h = vec![0.0; g.n];
        parts.iter().flatten().for_each(|&(i, km3)| h[i as usize] += km3 / g.area[i as usize]);
        h
    }

    /// Float every column, bend the plate under narrow loads, then pour in the ocean.
    pub(crate) fn isostasy(&mut self) {
        let g = self.g.clone();
        let (col, bt, over) = (&self.col, &self.btype, &self.overriding);
        let (c2f, m) = (&self.c2f, &self.mantle);
        let buried = self.buried();
        let dip = TRENCH / LOAD / g.dx;
        let raw: Vec<f32> = (0..g.n)
            .into_par_iter()
            .with_min_len(512)
            .map(|i| {
                let c = &col[i];
                let (id, w) = &c2f[i];
                let a: f32 = (0..3).map(|k| w[k] * (m.up[id[k] as usize] + 0.6 * m.lo[id[k] as usize])).sum();
                let mut z = float(c) - c.dent + 0.1303 * buried[i] + (a * 0.0042).clamp(-1.0, 1.0);
                if bt[i] == B_TRENCH && !over[i] {
                    z -= dip;
                }
                z
            })
            .collect();
        self.z = bend(&g, raw, |i| col[i].lith, &self.blur, if self.finer() { HALVED } else { 0.0 });
        self.flood();
    }

    /// Find the sea level that holds the ocean's volume, then add the water load.
    fn flood(&mut self) {
        let g = self.g.clone();
        let ice: f64 = (0..g.n).into_par_iter().with_min_len(2048).map(|i| if self.col[i].cont() { (self.ice[i] * g.area[i]) as f64 * 0.92 } else { 0.0 }).collect::<Vec<_>>().iter().sum();
        let vol = (self.water - (ice + self.lake_water + self.plant_water + self.soil_water).min(self.water * 0.5)).max(0.0);
        let z = &self.z;
        let level = |sea: &[bool]| {
            // Height and area of all sea floor, in portions.
            let mut floor: Vec<Vec<(f32, f32)>> = z.par_chunks(PORTION).zip(g.area.par_chunks(PORTION)).zip(sea.par_chunks(PORTION))
                .map(|((z, a), sea)| z.iter().zip(a).zip(sea).filter(|x| *x.1).map(|((&z, &a), _)| (z, a)).collect()).collect();
            let (mut lo, mut hi) = (-12.0f32, 14.0f32);
            for _ in 0..22 {
                let m = 0.5 * (lo + hi);
                let volume = |f: &Vec<(f32, f32)>| f.iter().fold(0f64, |v, &(z, a)| v + ((m - z).max(0.0) * LOAD * a) as f64);
                if floor.par_iter().map(volume).collect::<Vec<_>>().iter().sum::<f64>() > vol {
                    hi = m;
                    // The sea will not stand higher, so ground above this holds none.
                    floor.par_iter_mut().for_each(|f| f.retain(|x| x.0 < m));
                } else {
                    lo = m;
                }
            }
            0.5 * (lo + hi)
        };
        // Hollows below sea level that the ocean cannot reach stay land, with a lake if rain fills them.
        // Leaving their volume out raises the sea a little, so look twice.
        let mut sl = level(&vec![true; g.n]);
        for _ in 0..2 {
            self.sea = reached(&g, z, sl);
            sl = level(&self.sea);
        }
        self.sea_level = sl;
        self.z.par_iter_mut().zip(&mut self.sea).for_each(|(z, sea)| {
            *sea &= *z <= sl;
            if *sea {
                *z = sl + (*z - sl) * LOAD;
            }
        });
    }
}

/// Three of four cells of a halved grid are new, and each is the mean of two old ones that lie one new cell away. That blurs the ground as much as
/// if every cell took this share of its neighbours' mean, see `blur`.
const HALVED: f32 = 0.75;

/// Elastic plates share loads with their surroundings: stiffer where the lithosphere is thick. They do so over the same distance
/// in km on any grid, so finer grids take more rounds of sharing between neighbours. The view of a moving
/// plate is blurred by up to a third of a cell already, depending on how its cells line up with the grid. Smoothing
/// by the rest keeps the ground as rough from step to step; hollows, and the lakes in them, once came and went.
/// `done` is what halving the cells has smoothed for good, in the same measure as `blur`. Without it continents sank by 25 m at that moment.
fn bend(g: &Grid, mut z: Vec<f32>, lith: impl Fn(usize) -> f32 + Sync, blur: &[f32], done: f32) -> Vec<f32> {
    let cells = (240.0 / g.dx).powi(2);
    let rounds = cells.round().max(1.0);
    let share: Vec<f32> = (0..g.n).into_par_iter().with_min_len(2048).map(|i| ((0.11 * (lith(i) / 110.0).min(1.2) * cells / rounds + 1.0 / 6.0).max(1.0 / 3.0) - (blur[i] + done) / rounds).max(0.0)).collect();
    let mut from = vec![0f32; g.n];
    for _ in 0..rounds as usize {
        std::mem::swap(&mut z, &mut from);
        z.par_iter_mut().with_min_len(512).enumerate().for_each(|(i, z)| {
            let around = g.nb(i).iter().map(|&j| from[j as usize]).sum::<f32>() / g.nn[i] as f32;
            *z = from[i] + (around - from[i]) * share[i];
        });
    }
    z
}

/// Low ground a cell wide does not cut a sea off if it rises less than this above the water, km: straits like
/// the Bosporus and Gibraltar are far narrower than a cell.
pub(super) const STRAIT: f32 = 0.03;

/// Cells below sea level that the ocean reaches.
pub(super) fn reached(g: &Grid, z: &[f32], sl: f32) -> Vec<bool> {
    let cells = || (0..g.n).into_par_iter().with_min_len(2048);
    let deepest = (0..g.n).min_by(|&a, &b| z[a].total_cmp(&z[b])).unwrap();
    let mut seen: Vec<bool> = cells().map(|i| i == deepest || z[i] < sl - 3.0 && !g.nb(i).iter().any(|&j| z[j as usize] > sl)).collect();
    let leads = |i: usize, j: usize| z[j] <= sl || z[i] <= sl && z[j] < sl + STRAIT;
    // The deep sea is all seen already, so the search begins at its rim.
    let mut todo: Vec<usize> = cells().filter(|&i| seen[i] && g.nb(i).iter().any(|&j| !seen[j as usize] && leads(i, j as usize))).collect();
    while let Some(i) = todo.pop() {
        for j in g.nb(i).iter().map(|&j| j as usize) {
            if !seen[j] && leads(i, j) {
                seen[j] = true;
                todo.push(j);
            }
        }
    }
    seen.par_iter_mut().with_min_len(4096).zip(z).for_each(|(s, &z)| *s &= z <= sl);
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Halving the cells smooths the ground. Bending once smoothed it as much as ever on top of that, and continents sank into the sea.
    #[test]
    fn halving_the_cells_leaves_continents_as_high() {
        let ground = |p: V3| if fbm(p * 3.0, 11, 4) > 0.02 { 0.4 } else { -4.0 };
        // A plate has turned away from the grid of the map, which reads its columns from between their cells.
        let turn = Quat::from_rotvec([0.31, 0.17, 0.23]).mat();
        let seen = |g: &Grid, plate: &[f32]| -> (Vec<f32>, Vec<f32>) {
            g.pos.iter().enumerate().map(|(i, &x)| {
                let q = turn.tmul(x);
                let (id, w) = g.bary(q);
                let ring = g.dist[i][..g.nn[i] as usize].iter().map(|d| d * d).sum::<f32>() / g.nn[i] as f32;
                let off = (0..3).map(|k| w[k] * (g.pos[id[k] as usize] - q).len().powi(2)).sum::<f32>() * R_EARTH * R_EARTH;
                ((0..3).map(|k| w[k] * plate[id[k] as usize]).sum::<f32>(), off / ring)
            }).unzip()
        };
        for level in [5, 6] {
            let (old, new) = (Grid::new(level), Grid::new(level + 1));
            let plate: Vec<f32> = old.pos.iter().map(|&p| ground(p)).collect();
            let mut halved = plate.clone();
            for i in old.n..new.n {
                let of: Vec<f32> = new.nb(i).iter().filter(|&&j| (j as usize) < old.n).map(|&j| plate[j as usize]).collect();
                halved.push(0.5 * (of[0] + of[1]));
            }
            // Mean height of the continents, m.
            let high = |g: &Grid, plate: &[f32], done: f32| {
                let (z, blur) = seen(g, plate);
                let z = bend(g, z, |_| 110.0, &blur, done);
                let on: Vec<usize> = (0..g.n).filter(|&i| ground(turn.tmul(g.pos[i])) > 0.0).collect();
                1e3 * on.iter().map(|&i| z[i] * g.area[i]).sum::<f32>() / on.iter().map(|&i| g.area[i]).sum::<f32>()
            };
            let (a, b) = (high(&old, &plate, 0.0), high(&new, &halved, HALVED));
            println!("cells of {:.0} km: {a:.0} m, halved: {b:.0} m", old.dx);
            assert!((b - a).abs() < 40.0, "continents on cells of {:.0} km stood {a:.0} m high, and {b:.0} m once these were halved", old.dx);
        }
    }

    /// Trenches were once one cell wide and as deep on any grid. On 240 km cells they held nine times as much water as real ones.
    #[test]
    fn trenches_hold_as_much_water_on_any_grid() {
        for level in [4, 5, 6] {
            let mut s = Sim::new(Params { level, impact_flux: 0.0, ..Default::default() });
            while s.t < -3990.0 {
                s.step();
            }
            let g = s.g.clone();
            let sinks = |i: usize| s.btype[i] == B_TRENCH && !s.overriding[i];
            // Edges of cells run in zigzags, 1.273 times as long as the line that they follow.
            let long = |i: usize| (0..g.nb(i).len()).filter(|&k| s.own[g.nb(i)[k] as usize] != s.own[i] && s.overriding[g.nb(i)[k] as usize]).map(|k| g.elen[i][k] / 1.273).sum::<f32>();
            let length: f32 = (0..g.n).filter(|&i| sinks(i)).map(long).sum();
            // The ground as it would stand without the weight of the sea.
            let bare = |s: &Sim| (0..g.n).map(|i| (g.area[i] * if s.sea[i] { s.sea_level + (s.z[i] - s.sea_level) / LOAD } else { s.z[i] }) as f64).sum::<f64>();
            let mut flat = s.clone();
            flat.btype.fill(B_NONE);
            flat.isostasy();
            s.isostasy();
            let holds = (bare(&flat) - bare(&s)) as f32 * LOAD / length;
            println!("{:.0} km cells: {length:.0} km of trench hold {holds:.0} km3 a km", g.dx);
            assert!((holds / TRENCH - 1.0).abs() < 0.15, "level {level}: {holds} km3 for each km");
        }
    }

    /// Magma was once thickest at the trench, and a smooth rim stood on every coast beside one.
    #[test]
    fn volcanoes_stand_behind_the_trench_in_groups() {
        for level in [5, 6] {
            let mut s = Sim::new(Params { level, impact_flux: 0.0, t_start: -60.0, crust0: 1.0, tp0: 1350.0, ..Default::default() });
            while s.t < -50.0 {
                s.step();
            }
            let g = s.g.clone();
            // Where the magma of one step goes, against the distance from the trench.
            s.d.iter_mut().for_each(|d| *d = Delta::default());
            s.mantle.plumes.clear();
            let had = s.books.flows[Flow::Arcs as usize];
            s.magmatism();
            let made = (s.books.flows[Flow::Arcs as usize] - had) as f32;
            let trench: Vec<usize> = (0..g.n).filter(|&i| s.btype[i] == B_TRENCH && s.overriding[i]).collect();
            let far = |i: usize| trench.iter().filter(|&&j| s.own[j] == s.own[i]).map(|&j| (g.pos[i] - g.pos[j]).len() * R_EARTH).fold(f32::MAX, f32::min);
            let (mut sum, mut all) = (0.0, 0.0);
            for i in (0..g.n).filter(|&i| s.d[i].thin > 0.0) {
                let v = s.d[i].thin / 0.05 * g.area[i];
                (sum, all) = (sum + far(i) * v, all + v);
            }
            let mean = sum / all;
            assert!(made > 0.0 && (all / made - 1.0).abs() < 0.01, "{all} km3 of {made} came up");
            assert!((120.0..230.0).contains(&mean), "level {level}: volcanoes stand {mean:.0} km behind the trench");
        }
    }
    /// The plate behind trenches was 90 km thick, against 50 to 60 on Earth.
    #[test]
    fn ground_behind_trenches_is_worn_thin_except_under_old_cores() {
        let mut s = Sim::new(Params { level: 5, impact_flux: 0.0, ..Default::default() });
        (0..20).for_each(|_| s.step());
        let g = s.g.clone();
        // Continents everywhere, half of them with old cores.
        let core = |i: usize| g.pos[i].z > 0.0;
        for i in 0..g.n {
            (s.col[i].hc, s.col[i].lith, s.col[i].depl) = (35.0, 120.0, if core(i) { 0.6 } else { 0.34 });
            s.col[i].slab = if s.overriding[i] { 500.0 } else { 0.0 };
        }
        let trench: Vec<usize> = (0..g.n).filter(|&i| s.btype[i] == B_TRENCH && s.overriding[i]).collect();
        s.dt = 1.0;
        for _ in 0..60 {
            s.d.iter_mut().for_each(|d| *d = Delta::default());
            s.hot_ground();
            for i in 0..g.n {
                s.col[i].lith *= (-s.d[i].thin).exp();
            }
        }
        let far = |i: usize| trench.iter().filter(|&&j| s.own[j] == s.own[i]).map(|&j| (g.pos[i] - g.pos[j]).len() * R_EARTH).fold(f32::MAX, f32::min);
        let mean = |old: bool, from: f32, to: f32| {
            let l: Vec<f32> = (0..g.n).filter(|&i| core(i) == old && (from..to).contains(&far(i))).map(|i| s.col[i].lith).collect();
            assert!(l.len() > 20, "only {} cells there", l.len());
            l.iter().sum::<f32>() / l.len() as f32
        };
        let (near, old, away) = (mean(false, 0.0, 450.0), mean(true, 0.0, 450.0), mean(false, 750.0, f32::MAX));
        assert!((50.0..70.0).contains(&near), "60 Myr after a trench began the plate behind it is {near:.0} km thick");
        assert!(old > 115.0 && away > 119.9, "old cores went from 120 to {old:.0} km, ground far from trenches to {away:.0}");
    }
    /// Plates once shared loads between neighbouring cells, so on finer grids over a shorter distance. Mountains stood
    /// sharper there and their valleys were deeper.
    #[test]
    fn plates_bend_over_the_same_distance_on_any_grid() {
        // A range of mountains around the equator, and how much wider bending makes it, km^2.
        let wider = |level: u32, lith: f32| {
            let g = Grid::new(level);
            let far = |i: usize| g.pos[i].y.clamp(-1.0, 1.0).asin() * R_EARTH;
            let spread = |z: &[f32]| {
                let (s, m) = (0..g.n).fold((0f64, 0f64), |t, i| (t.0 + (z[i] * g.area[i]) as f64 * (far(i) as f64).powi(2), t.1 + (z[i] * g.area[i]) as f64));
                s / m
            };
            let raw: Vec<f32> = (0..g.n).map(|i| 4.0 * (-(far(i) / 400.0).powi(2)).exp()).collect();
            (spread(&bend(&g, raw.clone(), |_| lith, &vec![0.0; g.n], 0.0)) - spread(&raw)) as f32
        };
        for lith in [60.0, 250.0] {
            let coarse = wider(5, lith);
            assert!(coarse > 5000.0, "only {coarse:.0} km2 wider");
            for level in 6..=7 {
                let fine = wider(level, lith);
                println!("plate {lith} km thick, level {level} against 5: {:.3} times as much wider", fine / coarse);
                assert!((fine / coarse - 1.0).abs() < 0.1, "a plate {lith} km thick spreads its load {:.2} times as much on level {level}", fine / coarse);
            }
        }
    }
}
