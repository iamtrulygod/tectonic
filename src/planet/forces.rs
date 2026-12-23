//! Plate driving forces. Each plate is rigid and inertia-free, so the torques on it must sum to
//! zero. All forces are linear in the unknown angular velocities, which gives one dense linear
//! system for every plate at once.
//!
//! Units: line forces TN/m (1e12 N/m), lengths km, velocities km/Myr.
use super::*;

/// Net slab pull reaching the surface plate for a full-length, 95 km thick slab. The slab's whole
/// weight is ~33 TN/m (van Hunen & Moyen 2012); most is supported by the mantle, leaving a net
/// 4.1-6.1 TN/m, about twice ridge push (Schellart 2004).
const SLAB_PULL: f32 = 6.0;
/// Trenchward suction on the overriding plate, relative to slab pull.
const SUCTION: f32 = 0.18;
/// Resistance to bending the slab, per km/Myr of convergence.
const BEND: f32 = 0.02;
/// Resistance to continental collision, per km/Myr of convergence.
const COLLIDE: f32 = 0.45;
/// Friction on every plate boundary, per km/Myr of relative motion.
const FRICTION: f32 = 0.008;
/// Asthenospheric drag per km^2 beneath oceans, per km/Myr.
const DRAG: f32 = 1.15e-5;

pub fn slab_strength(tp: f32) -> f32 {
    // Hot mantle makes slabs weak: break-off is frequent once the mantle is more than ~150 K
    // hotter than today, and subduction fails above +200-250 K (van Hunen & Moyen 2012;
    // Sizova et al. 2010).
    0.10 + 0.90 * (1.0 - smooth(130.0, 245.0, tp - 1350.0))
}

#[derive(Clone)]
struct Acc {
    t: Vec<[f64; 3]>,
    a: Vec<f64>,
}

impl Sim {
    pub(crate) fn forces(&mut self) {
        let g = self.g.clone();
        let np = self.plates.len();
        let tp = self.mantle.tp;
        let eff = slab_strength(tp) * self.p.slab_pull;
        // Weaker asthenosphere in a hotter mantle.
        let visc = self.p.viscosity * (-(tp - 1350.0) / 260.0).exp();
        let (own, col, over) = (&self.own, &self.col, &self.over);
        let (c2f, mu) = (&self.c2f, &self.mantle.u);

        // Body forces: ridge push and plateau collapse from gradients of gravitational
        // potential energy, and traction from the convecting mantle.
        let body: Vec<(V3, f32)> = (0..g.n)
            .into_par_iter()
            .with_min_len(512)
            .map(|i| {
                let c = &col[i];
                let gpe = |j: usize| {
                    let k = &col[j];
                    if own[j] != own[i] || k.cont() != c.cont() {
                        return f32::NAN;
                    }
                    if k.cont() { 2.0e-3 * k.hc * k.hc } else { -3.2e-4 * k.lith * k.lith }
                };
                let f0 = gpe(i);
                let push = g.grad(i, |j| {
                    let f = gpe(j);
                    if f.is_nan() { f0 } else { f }
                }) * -g.area[i];
                let keel = if c.cont() { 1.5 + 2.5 * smooth(120.0, 190.0, c.lith) } else { 1.0 };
                let k = DRAG * visc * keel * g.area[i];
                let (id, w) = &c2f[i];
                let u = mu[id[0] as usize] * w[0] + mu[id[1] as usize] * w[1] + mu[id[2] as usize] * w[2];
                (push + u.tangent(g.pos[i]) * k, k)
            })
            .collect();

        let n3 = np * 3;
        let zero = Acc { t: vec![[0.0; 3]; np], a: vec![0.0; n3 * n3] };
        let plates = &self.plates;
        let chunks: Vec<Acc> = (0..g.n)
            .into_par_iter()
            .fold_chunks(8192, || zero.clone(), |mut s: Acc, i: usize| {
                let a = own[i] as usize;
                let x = g.pos[i];
                let (f, k) = body[i];
                let tq = x.cross(f);
                add(&mut s.t[a], tq, 1.0);
                // Drag torque = k R (I - x x^T) w
                let kr = (k * R_EARTH) as f64;
                let xv = [x.x as f64, x.y as f64, x.z as f64];
                for r in 0..3 {
                    for c in 0..3 {
                        s.a[(a * 3 + r) * n3 + a * 3 + c] += kr * ((r == c) as u8 as f64 - xv[r] * xv[c]);
                    }
                }
                let ci = &col[i];
                for (kk, &j) in g.nb(i).iter().enumerate() {
                    let j = j as usize;
                    let b = own[j] as usize;
                    if b == a {
                        continue;
                    }
                    let (n, l, cj) = (g.dir[i][kk], g.elen[i][kk], &col[j]);
                    let rel = plates[a].vel(x) - plates[b].vel(x);
                    let vn = rel.dot(n);
                    let i_over = Sim::beats(over, np, a, ci, b, cj);
                    let (upper, lower) = if i_over { (ci, cj) } else { (cj, ci) };
                    let mut damp = FRICTION;
                    if ci.cont() && cj.cont() {
                        if vn > 0.0 {
                            damp = COLLIDE;
                        }
                    } else if upper.slab > 1.0 {
                        let pull = SLAB_PULL * eff * (lower.lith / 95.0).powf(1.5) * (upper.slab / 660.0).min(1.0);
                        // `n` points from this cell to the other side of the trench.
                        let s_ = if i_over { SUCTION } else { 1.0 };
                        add(&mut s.t[a], x.cross(n), pull * s_ * l);
                        if vn > 0.0 {
                            damp += BEND * (lower.lith / 95.0).powi(2);
                        }
                    }
                    // Normal and tangential resistance, each half from either side of the edge.
                    let tang = n.cross(x).norm();
                    for (dirv, c) in [(n, damp), (tang, FRICTION)] {
                        let e = x.cross(dirv);
                        let ev = [e.x as f64, e.y as f64, e.z as f64];
                        let k = (0.5 * c * l * R_EARTH) as f64;
                        for r in 0..3 {
                            for q in 0..3 {
                                let m = k * ev[r] * ev[q];
                                s.a[(a * 3 + r) * n3 + a * 3 + q] += m;
                                s.a[(b * 3 + r) * n3 + b * 3 + q] += m;
                                s.a[(a * 3 + r) * n3 + b * 3 + q] -= m;
                                s.a[(b * 3 + r) * n3 + a * 3 + q] -= m;
                            }
                        }
                    }
                }
                s
            })
            .collect();
        let mut s = zero;
        for c in chunks {
            for (x, y) in s.a.iter_mut().zip(&c.a) {
                *x += y;
            }
            for (x, y) in s.t.iter_mut().zip(&c.t) {
                for k in 0..3 {
                    x[k] += y[k];
                }
            }
        }
        let mut b: Vec<f64> = s.t.iter().flatten().copied().collect();
        for i in 0..n3 {
            s.a[i * n3 + i] *= 1.0 + 1e-9;
        }
        solve_dense(&mut s.a, &mut b, n3);
        // Slabs and collisions evolve over a few Myr; ease towards the new balance.
        let f = 1.0 - (-(self.dt as f64) / 2.5).exp();
        for (k, p) in self.plates.iter_mut().enumerate() {
            for q in 0..3 {
                p.w[q] += (b[k * 3 + q] - p.w[q]) * f;
            }
            // Nothing on Earth is known to have exceeded ~20 cm/yr for long.
            let v = (p.w[0].powi(2) + p.w[1].powi(2) + p.w[2].powi(2)).sqrt() * R_EARTH as f64;
            if v > 200.0 {
                p.w.iter_mut().for_each(|w| *w *= 200.0 / v);
            }
        }
        // Keep per-cell loads for the break-up test in reorg.rs.
        for (i, (f, k)) in body.into_iter().enumerate() {
            self.fcell[i] = f;
            self.drag[i] = k;
        }
        let plates = &self.plates;
        let (own, col, over, fc) = (&self.own, &self.col, &self.over, &mut self.fcell);
        fc.par_iter_mut().with_min_len(512).enumerate().for_each(|(i, f)| {
            let a = own[i] as usize;
            for (k, &j) in g.nb(i).iter().enumerate() {
                let j = j as usize;
                let b = own[j] as usize;
                if a == b {
                    continue;
                }
                let (n, l) = (g.dir[i][k], g.elen[i][k]);
                let i_over = Sim::beats(over, np, a, &col[i], b, &col[j]);
                let (up, lo) = if i_over { (&col[i], &col[j]) } else { (&col[j], &col[i]) };
                let vn = (plates[a].vel(g.pos[i]) - plates[b].vel(g.pos[i])).dot(n);
                if up.cont() && lo.cont() {
                    *f += n * (-COLLIDE * vn.max(0.0) * l);
                } else {
                    let pull = SLAB_PULL * eff * (lo.lith / 95.0).powf(1.5) * (up.slab / 660.0).min(1.0);
                    let s = if i_over { SUCTION } else { 1.0 };
                    *f += n * ((pull * s - BEND * (lo.lith / 95.0).powi(2) * vn.max(0.0)) * l);
                }
            }
        });
        self.vel.par_iter_mut().with_min_len(512).enumerate().for_each(|(i, v)| {
            *v = plates[own[i] as usize].vel(g.pos[i]);
        });
    }
}

#[inline(always)]
pub(super) fn add(t: &mut [f64; 3], v: V3, s: f32) {
    t[0] += (v.x * s) as f64;
    t[1] += (v.y * s) as f64;
    t[2] += (v.z * s) as f64;
}
