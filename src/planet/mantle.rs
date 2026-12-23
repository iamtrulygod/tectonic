//! Mantle: a global heat budget plus a two-layer model of lateral temperature anomalies that
//! drives large-scale flow, dynamic topography and plumes.
use super::*;

#[derive(Clone, Copy, Debug)]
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
    pub q_core: f32,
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
            plumes: vec![], q_total: 60.0, q_mantle: 50.0, h_mantle: 45.0, q_core: 15.0,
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
            .reduce(|| (0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
        let m = &mut self.mantle;
        m.q_total = qt as f32;
        // Extra heat carried by melt when the mantle is far above its solidus (heat pipes and
        // intrusions). Set so a hot lid sheds its radiogenic heat near Tp ~1525 C at 4 Ga and
        // ~1475 C at 3 Ga, inside the 150-250 K Archean excess of van Hunen & Moyen (2012).
        let pipe = 5.0 * ((tp - 1450.0) / 45.0).exp();
        m.q_mantle = (qt - qc) as f32 + pipe;
        // Bulk silicate Earth makes ~20 TW today; continental crust holds its share.
        m.h_mantle = 20.0 * rad - qc as f32;
        m.q_core = 9.0 + 7.0 * smooth(0.0, -4500.0, t);
        // 7.2e27 J/K for the whole Earth (van Hunen & Moyen 2012); 1 TW over 1 Myr = 3.156e25 J.
        m.tp += (m.h_mantle + m.q_core - m.q_mantle) * 3.156e25 / 7.2e27 * dt;

        // Mean surface heat loss and lithosphere cover on the coarse grid.
        let mut qsum = vec![0f32; cg.n];
        let mut wsum = vec![0f32; cg.n];
        for i in 0..g.n {
            let (id, w) = &self.c2f[i];
            for k in 0..3 {
                let a = w[k] * g.area[i];
                let q = if col[i].cont() { self.heat[i] - 0.9 * col[i].hc * rad } else { self.heat[i] };
                qsum[id[k] as usize] += q.min(250.0) * a;
                wsum[id[k] as usize] += a;
            }
        }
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
        let want = 24.0 * (self.mantle.q_core / 9.0) * self.p.plumes;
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
