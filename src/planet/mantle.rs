//! Mantle: a global heat budget plus a two-layer model of lateral temperature anomalies that
//! drives large-scale flow, dynamic topography and plumes.
//!
//! The planet's inside keeps one account of heat: what it started with + radioactivity + impacts - what leaves through the surface.
//! The core is a store of its own that warms the mantle from below as fast as the two differ. A plate that sinks takes its cold with
//! it, so it does not count as a loss: the heat left through the sea floor while the plate cooled.
use super::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct Plume {
    pub pos: V3,
    /// Magma flux when under thin lithosphere, km^3/Myr.
    pub flux: f32,
    pub born: f32,
    pub life: f32,
    /// Plume-head volume still to be erupted, km^3.
    pub head: f32,
    /// What the head held when it arrived, km^3.
    pub size: f32,
    pub head_r: f32,
}
crate::fields!(Plume { pos, flux, born, life, head, size, head_r });

#[derive(Clone)]
pub struct Mantle {
    /// Potential temperature, degC.
    pub tp: f32,
    /// Upper- and lower-mantle temperature anomalies on the coarse grid, K.
    pub up: Vec<f32>,
    pub lo: Vec<f32>,
    /// Horizontal flow beneath the plates, km/Myr.
    pub u: Vec<V3>,
    phi: Vec<f32>,
    /// Pending slab cooling, K.
    slab_in: Vec<f32>,
    pub plumes: Vec<Plume>,
    pub q_total: f32,
    pub q_mantle: f32,
    pub h_mantle: f32,
    /// Heat from core to mantle, TW.
    pub q_core: f32,
    /// Heat that melt carries up beyond what the plates let through, TW.
    pub pipe: f32,
    /// Temperature at the top of the core, degC.
    pub core: f32,
    pub heat: Heat,
    /// What the temperatures in 32 bits leave out, degC.
    small: [f64; 2],
}
crate::fields!(Mantle { tp, up, lo, u, phi, slab_in, plumes, q_total, q_mantle, h_mantle, q_core, pipe, core, heat, small });
/// The account of the planet's inside since the start, TW Myr.
#[derive(Clone, Copy, Debug, Default)]
pub struct Heat {
    /// Radioactive heat, of the crust as well.
    pub made: f64,
    /// Heat of impacts that stayed in the rock, and what of it has yet to reach the mantle.
    pub hits: f64,
    pub due: f64,
    pub lost: f64,
}
crate::fields!(Heat { made, hits, due, lost });

/// Heat that warms the mantle and the core by a degree, TW Myr. Rock and iron grow warmer with depth as they are squeezed, so a degree
/// at the top is 1.27 on average in the mantle and 1.17 in the core. Together 8.2e27 J, close to the 7.2e27 of van Hunen & Moyen (2012).
pub(super) const TW_MYR: f64 = 3.156e25;
const MANTLE: f64 = 4.0e24 * 1250.0 * 1.27 / TW_MYR;
const CORE: f64 = 1.93e24 * 840.0 * 1.17 / TW_MYR;
/// Heat from core to mantle at today's temperatures, TW: estimates run from 5 to 15.
const CORE_TODAY: f32 = 12.0;
/// How much warmer the core is at its top than the rock above it, C: today (from ~4000 K at the top of the core, 2600 K in the lower mantle) and at the start. The
/// latter is a choice.
const GAP: f32 = 1400.0;
const GAP0: f32 = 1540.0;
/// Temperature at the foot of the mantle, C, below rock that would have `tp` at the surface.
fn foot(tp: f32) -> f32 {
    (tp + 273.0) * 1.6 - 273.0
}
/// Heat that crosses from core to mantle, TW: a layer of rock at the boundary thins until it turns over, so the flow grows with the 4/3
/// power of the difference and with the cube root of how runny the hot rock is.
fn from_core(core: f32, tp: f32) -> f32 {
    let (gap, middle) = (core - foot(tp), 0.5 * (core + foot(tp)) + 273.0);
    CORE_TODAY * (gap.max(0.0) / GAP).powf(4.0 / 3.0) * ((middle - 3300.0) / 900.0).clamp(-2.0, 2.0).exp()
}

/// Radiogenic heat relative to today. Isotope shares of present heat from McDonough & Sun (1995).
pub fn radiogenic(t: f32) -> f32 {
    let iso = [(0.39, 4468.0), (0.017, 704.0), (0.42, 14050.0), (0.173, 1250.0)];
    iso.iter().map(|&(f, h): &(f32, f32)| f * 2f32.powf(-t / h)).sum()
}

impl Mantle {
    pub fn new(cg: &Grid, p: &Params, rng: &mut Rng) -> Mantle {
        let s = rng.u64() as u32;
        let up: Vec<f32> = cg.pos.iter().map(|&x| 90.0 * fbm(x * 1.4, s, 3)).collect();
        let lo = cg.pos.iter().map(|&x| 90.0 * fbm(x * 1.1, s ^ 77, 3)).collect();
        Mantle {
            tp: p.tp0, up, lo, u: vec![V3::ZERO; cg.n], phi: vec![0.0; cg.n], slab_in: vec![0.0; cg.n],
            plumes: vec![], q_total: 60.0, q_mantle: 50.0, h_mantle: 45.0, q_core: 15.0, pipe: 0.0, core: foot(p.tp0) + GAP0,
            heat: Heat::default(), small: [0.0; 2],
        }
    }
    /// Heat in mantle and core above 0 C, TW Myr.
    pub fn stored(&self) -> f64 {
        (self.tp as f64 + self.small[0]) * MANTLE + (self.core as f64 + self.small[1]) * CORE
    }
    fn warm(&mut self, mantle: f64, core: f64) {
        let [a, b] = &mut self.small;
        for (t, small, by) in [(&mut self.tp, a, mantle / MANTLE), (&mut self.core, b, core / CORE)] {
            let new = *t as f64 + *small + by;
            *t = new as f32;
            *small = new - *t as f64;
        }
    }
    pub(crate) fn add_slab(&mut self, cg: &Grid, x: V3, area: f32, lith: f32, ho: f32) {
        // Mean slab deficit is half the potential temperature; basaltic crust sinks as eclogite.
        let dt = 0.5 * self.tp * (area * lith) * (1.0 + 0.003 * ho);
        let (id, w) = cg.bary(x);
        for k in 0..3 {
            let c = id[k] as usize;
            self.slab_in[c] += dt * w[k] / (cg.area[c] * 660.0);
        }
    }
}

impl Sim {
    pub(crate) fn mantle_step(&mut self) {
        let (g, cg) = (self.g.clone(), self.cg.clone());
        let (dt, t) = (self.dt, self.t as f32);
        let tp = self.mantle.tp;

        // Surface heat flow: half-space cooling under oceans (Stein & Stein 1992 calibration),
        // conduction plus crustal radioactivity under continents.
        let rad = radiogenic(t) * self.p.radiogenic;
        let col = &self.col;
        self.heat.par_iter_mut().with_min_len(512).enumerate().for_each(|(i, q)| {
            let c = &col[i];
            *q = if c.cont() {
                let mantle = 3.0 * (tp / 1350.0) * 1000.0 * 1350.0 / (c.lith.max(30.0) * 1000.0) * 0.72;
                mantle + 0.9 * c.hc * rad
            } else {
                // lith = 10 sqrt(age): q = 510/sqrt(age) mW/m^2
                (510.0 * 10.0 / c.lith.max(12.0)).max(48.0) * (tp / 1350.0)
            } + 25.0 * c.volc.min(20.0);
        });
        let (qt, qc) = (0..g.n)
            .into_par_iter()
            .map(|i| {
                let a = (self.heat[i] * g.area[i]) as f64;
                let crustal = if col[i].cont() { (0.9 * col[i].hc * rad * g.area[i]) as f64 } else { 0.0 };
                (a * 1e-9, crustal * 1e-9)
            })
            .fold_chunks(PORTION, || (0f64, 0f64), |a, b| (a.0 + b.0, a.1 + b.1))
            .collect::<Vec<_>>()
            .into_iter()
            .fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
        let m = &mut self.mantle;
        // Extra heat carried by melt when the mantle is far above its solidus (heat pipes and
        // intrusions). Set so a hot lid sheds its radiogenic heat near Tp ~1525 C at 4 Ga and
        // ~1475 C at 3 Ga, inside the 150-250 K Archean excess of van Hunen & Moyen (2012).
        m.pipe = 5.0 * ((tp - 1470.0) / 45.0).exp();
        m.q_total = qt as f32 + m.pipe;
        m.q_mantle = (qt - qc) as f32 + m.pipe;
        // Bulk silicate Earth makes ~20 TW today; continental crust holds its share.
        let made = 20.0 * rad;
        m.h_mantle = made - qc as f32;
        m.q_core = from_core(m.core, tp);
        let dt64 = dt as f64;
        let hits = std::mem::take(&mut m.heat.due);
        m.warm((made as f64 + m.q_core as f64 - qt - m.pipe as f64) * dt64 + hits, -(m.q_core as f64) * dt64);
        m.heat.made += made as f64 * dt64;
        m.heat.hits += hits;
        m.heat.lost += (qt + m.pipe as f64) * dt64;

        // The melt's heat leaves where the plates let most through.
        let more = (m.pipe as f64 / (qt - qc).max(1.0)) as f32;
        let crustal = |i: usize| if col[i].cont() { 0.9 * col[i].hc * rad } else { 0.0 };

        // Mean surface heat loss and lithosphere cover on the coarse grid.
        let mut qsum = vec![0f32; cg.n];
        let mut wsum = vec![0f32; cg.n];
        for i in 0..g.n {
            let (id, w) = &self.c2f[i];
            for k in 0..3 {
                let a = w[k] * g.area[i];
                let q = self.heat[i] - crustal(i);
                qsum[id[k] as usize] += q.min(250.0) * a;
                wsum[id[k] as usize] += a;
            }
        }
        self.heat.par_iter_mut().with_min_len(1024).enumerate().for_each(|(i, q)| *q += more * (*q - crustal(i)));
        let qbar: f32 = qsum.iter().sum::<f32>() / wsum.iter().sum::<f32>();

        // Anomaly budget: slabs cool, thick plates insulate, everything sinks/rises and mixes.
        let sink = 1.0 / 45.0;
        let (up0, lo0) = (m.up.clone(), m.lo.clone());
        for c in 0..cg.n {
            let q = qsum[c] / wsum[c].max(1.0);
            let ins = ((qbar - q) * 0.018).clamp(-1.2, 1.3);
            let (mut lu, mut ll, mut au, mut al) = (0.0, 0.0, 0.0, 0.0);
            for (k, &j) in cg.nb(c).iter().enumerate() {
                let j = j as usize;
                let e = cg.elen[c][k] / cg.area[c];
                lu += (up0[j] - up0[c]) * e / cg.dist[c][k];
                ll += (lo0[j] - lo0[c]) * e / cg.dist[c][k];
                let un = (m.u[c] + m.u[j]).dot(cg.dir[c][k]) * 0.5;
                // Upwind advection; the lower layer returns the flow at a third of the speed.
                au -= un.min(0.0) * (up0[j] - up0[c]) * e;
                al -= (-0.33 * un).min(0.0) * (lo0[j] - lo0[c]) * e;
            }
            let s = std::mem::take(&mut m.slab_in[c]);
            m.up[c] += dt * (ins + 900.0 * lu + au - sink * up0[c]) - s;
            m.lo[c] += dt * (600.0 * ll + al + 0.35 * sink * up0[c] - lo0[c] / 160.0);
        }
        // Plumes feed hot material into the upper mantle, which spreads beneath the plates.
        for p in &m.plumes {
            let (id, w) = cg.bary(p.pos);
            for k in 0..3 {
                m.up[id[k] as usize] += w[k] * 4.0 * dt * (p.flux / 8.0e4).min(3.0);
            }
        }
        let mean = |v: &[f32]| v.iter().zip(&cg.area).map(|(a, b)| a * b).sum::<f32>() / 510.06e6;
        let (mu, ml) = (mean(&m.up), mean(&m.lo));
        for c in 0..cg.n {
            m.up[c] = (m.up[c] - mu).clamp(-450.0, 250.0);
            m.lo[c] = (m.lo[c] - ml).clamp(-450.0, 250.0);
        }

        // Flow converges on cold regions and diverges from hot ones: div u = k * buoyancy,
        // u = grad(phi). Conjugate-gradient-free relaxation from the previous solution.
        let visc = ((tp - 1350.0) / 260.0).exp();
        let k = 1.6e-4 * visc.min(3.0);
        let src: Vec<f32> = (0..cg.n).map(|c| k * (m.up[c] + 0.8 * m.lo[c])).collect();
        for _ in 0..12 {
            for c in 0..cg.n {
                let (mut s, mut d) = (0.0, 0.0);
                for (q, &j) in cg.nb(c).iter().enumerate() {
                    let e = cg.elen[c][q] / cg.dist[c][q];
                    s += e * m.phi[j as usize];
                    d += e;
                }
                let f = (s - src[c] * cg.area[c]) / d;
                m.phi[c] += 1.6 * (f - m.phi[c]);
            }
        }
        let pm = mean(&m.phi);
        m.phi.iter_mut().for_each(|p| *p -= pm);
        for c in 0..cg.n {
            let v = cg.grad(c, |j| m.phi[j]);
            let s = v.len();
            m.u[c] = if s > 120.0 { v * (120.0 / s) } else { v };
        }

        // Plumes rise from hot lower mantle.
        let life = 110.0;
        let want = 24.0 * (self.mantle.q_core / CORE_TODAY) * self.p.plumes;
        for _ in 0..self.rng.poisson(want / life * dt) {
            let mut best = (V3::ZERO, f32::MIN);
            for _ in 0..12 {
                let x = self.rng.dir();
                let (id, w) = cg.bary(x);
                let v: f32 = (0..3).map(|q| w[q] * (self.mantle.lo[id[q] as usize] + 0.5 * self.mantle.up[id[q] as usize])).sum();
                let v = v + self.rng.range(0.0, 70.0);
                if v > best.1 {
                    best = (x, v);
                }
            }
            let big = self.rng.f();
            let hot = 1.0 + (tp - 1350.0).max(0.0) / 150.0;
            // Roughly one large igneous province per 20-30 Myr (Ernst & Buchan 2001).
            let head = if big < 0.20 { self.rng.range(0.8, 3.0) + if big < 0.02 { 14.0 } else { 0.0 } } else { 0.05 } * 1e6 * hot * self.p.plumes;
            let pl = Plume {
                pos: best.0,
                flux: self.rng.range(2.0e4, 1.5e5) * hot,
                born: t,
                life: life * self.rng.range(0.4, 1.7),
                head,
                size: head,
                head_r: 350.0 + 350.0 * (head / 1e6).cbrt(),
            };
            if head > 5e5 {
                let c = &self.col[self.g.nearest(pl.pos) as usize];
                let name = if c.cont() { "Flood basalt" } else { "Oceanic plateau" };
                self.log(EventKind::Lip, format!("{name} eruption begins: {:.1} million km\u{b3}", head / 1e6), Some(pl.pos));
            }
            self.mantle.plumes.push(pl);
        }
        let u = &self.mantle.u;
        for p in &mut self.mantle.plumes {
            let (id, w) = cg.bary(p.pos);
            let v = u[id[0] as usize] * w[0] + u[id[1] as usize] * w[1] + u[id[2] as usize] * w[2];
            p.pos = (p.pos + v * (0.12 * dt / R_EARTH)).norm();
        }
        self.mantle.plumes.retain(|p| t - p.born < p.life);
    }
    /// Mantle anomaly beneath a fine-grid cell, K (upper, lower).
    #[inline]
    pub fn anomaly(&self, i: usize) -> (f32, f32) {
        let (id, w) = &self.c2f[i];
        let f = |v: &[f32]| v[id[0] as usize] * w[0] + v[id[1] as usize] * w[1] + v[id[2] as usize] * w[2];
        (f(&self.mantle.up), f(&self.mantle.lo))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The core's heat was once set by a formula of time and came from nowhere, and the heat of melt went nowhere.
    #[test]
    fn inner_heat_is_what_it_was_plus_what_came_less_what_left() {
        let mut s = Sim::new(Params { level: 4, seed: 3, ..Default::default() });
        let (start, core) = (s.mantle.stored(), s.mantle.core);
        for k in 0..150 {
            if k % 40 == 5 {
                s.pending_impacts.push((s.g.pos[k], 2500.0));
            }
            s.step();
            let from_sky = s.clim.inner * 510.0 / s.mantle.q_total;
            assert!((from_sky - 1.0).abs() < 1e-3, "{} TW leave the ground, {} reach the air", s.mantle.q_total, s.clim.inner * 510.0);
            let shown: f64 = s.heat.iter().zip(&s.g.area).map(|(q, a)| (q * a) as f64 * 1e-9).sum();
            assert!((shown / s.mantle.q_total as f64 - 1.0).abs() < 1e-3, "{shown} TW on the map, {} in all", s.mantle.q_total);
        }
        let (now, h) = (s.mantle.stored(), s.mantle.heat);
        let off = now - start - (h.made + h.hits - h.lost);
        eprintln!("{h:?} stored {start:.0} -> {now:.0}, off by {off:.4}, core {core:.0} -> {:.0} C, {:.1} TW", s.mantle.core, s.mantle.q_core);
        assert!(h.made > 0.0 && h.hits > 0.0 && h.lost > 0.0);
        assert!(off.abs() < 1e-6 * h.lost, "{off} TW Myr came from nowhere");
        assert!(s.mantle.core < core, "a core that warms the mantle has to cool");
    }
    #[test]
    fn a_core_as_cold_as_the_rock_above_gives_no_heat() {
        assert!((from_core(foot(1350.0) + GAP, 1350.0) / CORE_TODAY - 1.0).abs() < 0.03);
        assert!(from_core(foot(1350.0), 1350.0) == 0.0 && from_core(2000.0, 1500.0) == 0.0);
        assert!((15.0..28.0).contains(&from_core(foot(1570.0) + GAP0, 1570.0)), "{}", from_core(foot(1570.0) + GAP0, 1570.0));
    }
}
