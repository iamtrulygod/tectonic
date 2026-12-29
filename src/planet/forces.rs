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
/// Trenchward suction on the overriding plate, relative to slab pull. The fault at the trench takes half of it back, which leaves 1.1 TN/m,
/// 18% of the slab's pull. 15 to 20% of all force falls to the plate above, by Conrad & Lithgow-Bertelloni 2004.
const SUCTION: f32 = 0.35;
/// Resistance to continental collision, per km/Myr of convergence.
const COLLIDE: f32 = 0.45;
/// What faults hold with, TN per m of plate edge, however fast they slip. The mean stress is 7-15 MPa on most of eleven
/// trenches around the Pacific (Lamb 2006), on a contact some 100 km wide, and under 10 MPa on transform faults
/// (Hall & Gurnis 2005), which hold over some 30 km of depth.
const THRUST: f32 = 1.0;
const FAULT: f32 = 0.3;
/// Below this speed, km/Myr, faults give way in proportion to the push, so that plates pushed too weakly to slip come to a near standstill.
const CREEP: f32 = 2.0;
/// The edges between cells run in zigzags, on average 4/pi times as long as the boundary they stand for.
const ZIGZAG: f32 = 1.273;
/// Asthenospheric drag per km^2 beneath oceans, per km/Myr. That is a viscosity of 5e19 Pa s over 200 km. Set so that as much sea floor
/// sinks as on Earth; plates then go as fast as in reconstructions of the last 200 Myr (Zahirovic et al. 2015).
const DRAG: f32 = 8.0e-6;

pub fn slab_strength(tp: f32) -> f32 {
    // Hot mantle makes slabs weak: break-off is frequent once the mantle is more than ~150 K
    // hotter than today, and subduction fails above +200-250 K (van Hunen & Moyen 2012;
    // Sizova et al. 2010).
    0.10 + 0.90 * (1.0 - smooth(130.0, 245.0, tp - 1350.0))
}

/// What acts on a plate along one edge of a cell.
struct Edge {
    /// Pull across the edge, away from the plate, TN/m.
    pull: f32,
    /// Directions in which the two plates hold on to each other, and how hard, TN/m per km/Myr.
    hold: [(V3, f32); 2],
}

#[derive(Clone)]
struct Acc {
    t: Vec<[f64; 3]>,
    a: Vec<f64>,
}

impl Sim {
    /// The forces on the plate of cell `i` along its edge `k`, which is where another plate begins. The slab's pull is what is left of its weight once it
    /// has bent and stirred the mantle (Schellart 2004), so neither is taken off again.
    fn edge(&self, i: usize, k: usize, eff: f32) -> Edge {
        let g = &*self.g;
        let np = self.plates.len();
        let j = g.nb(i)[k] as usize;
        let (a, b, x, n) = (self.own[i] as usize, self.own[j] as usize, g.pos[i], g.dir[i][k]);
        let rel = self.plates[a].vel(x) - self.plates[b].vel(x);
        let (ci, cj) = (&self.col[i], &self.col[j]);
        let i_over = Sim::beats(&self.over, np, a, ci, b, cj);
        let (upper, lower) = if i_over { (ci, cj) } else { (cj, ci) };
        // Straight across the boundary, without the zigzag of the cells.
        let across = g.nb(i).iter().enumerate().filter(|(_, &o)| self.own[o as usize] as usize == b).fold(V3::ZERO, |m, (q, _)| m + g.dir[i][q] * g.elen[i][q]).norm();
        let along = across.cross(x).norm();
        let closing = rel.dot(across) > 0.0;
        let grip = |force: f32| force * slab_strength(self.mantle.tp) / ZIGZAG / rel.len().max(CREEP);
        if ci.cont() && cj.cont() {
            let crush = if rel.dot(n) > 0.0 { COLLIDE } else { 0.0 };
            return Edge { pull: 0.0, hold: [(n, crush), (along, grip(FAULT))] };
        }
        let slab = upper.slab > 1.0;
        let pull = if slab { SLAB_PULL * eff * (lower.lith / 95.0).powf(1.5) * (upper.slab / 660.0).min(1.0) } else { 0.0 };
        let f = grip(if slab && closing { THRUST } else { FAULT });
        // Nothing holds plates back that part: melt fills the gap.
        Edge { pull: if i_over { SUCTION * pull } else { pull }, hold: [(across, if closing { f } else { 0.0 }), (along, f)] }
    }

    pub(crate) fn forces(&mut self) {
        let g = self.g.clone();
        let np = self.plates.len();
        let tp = self.mantle.tp;
        let eff = slab_strength(tp) * self.p.slab_pull;
        // Weaker asthenosphere in a hotter mantle.
        let visc = self.p.viscosity * (-(tp - 1350.0) / 260.0).exp();
        let (own, col) = (&self.own, &self.col);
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
        let this = &*self;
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
                for (kk, &j) in g.nb(i).iter().enumerate() {
                    let b = own[j as usize] as usize;
                    if b == a {
                        continue;
                    }
                    let l = g.elen[i][kk];
                    let e = this.edge(i, kk, eff);
                    // `dir` points from this cell to the other side.
                    add(&mut s.t[a], x.cross(g.dir[i][kk]), e.pull * l);
                    // What holds the plates together, half from either side of the edge.
                    for (dirv, c) in e.hold.into_iter().filter(|h| h.1 > 0.0) {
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
            // Nothing on Earth is known to have exceeded ~20 cm/yr for long. This holds small plates that turn on the spot back too much. To limit
            // the ground itself changed nothing but the length of the steps (docs/results.md).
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
        let mut load = std::mem::take(&mut self.fcell);
        let this = &*self;
        load.par_iter_mut().with_min_len(512).enumerate().for_each(|(i, f)| {
            let a = this.own[i] as usize;
            for (k, &j) in g.nb(i).iter().enumerate() {
                let b = this.own[j as usize] as usize;
                if a != b {
                    let (e, l) = (this.edge(i, k, eff), g.elen[i][k]);
                    *f += g.dir[i][k] * (e.pull * l);
                    // Half as seen from either side of the edge, as in the balance above.
                    let j = j as usize;
                    let back = g.nb(j).iter().position(|&o| o as usize == i).unwrap();
                    for (y, hold) in [(i, e.hold), (j, this.edge(j, back, eff).hold)] {
                        let rel = this.plates[a].vel(g.pos[y]) - this.plates[b].vel(g.pos[y]);
                        hold.into_iter().for_each(|(d, c)| *f += d * (-0.5 * c * l * rel.dot(d)));
                    }
                }
            }
        });
        self.fcell = load;
        let (plates, own) = (&self.plates, &self.own);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A planet like today's with trenches at work.
    fn planet() -> Sim {
        let mut s = Sim::new(Params { level: 4, impact_flux: 0.0, known_impacts: false, t_start: -700.0, tp0: 1350.0, crust0: 1.0, ..Default::default() });
        (0..20).for_each(|_| s.step());
        s
    }

    /// The test for break-up once left out friction, so plates tore under other forces than those that moved them.
    #[test]
    fn the_forces_that_tear_a_plate_are_those_that_move_it() {
        let mut s = planet();
        // Without any motion the plates settle to the speeds at which all forces cancel.
        s.dt = 1.0;
        (0..100).for_each(|_| s.forces());
        let np = s.plates.len();
        let (mut left, mut all) = (vec![V3::ZERO; np], vec![0f32; np]);
        for i in 0..s.g.n {
            let (p, x) = (s.own[i] as usize, s.g.pos[i]);
            left[p] += x.cross(s.fcell[i] - s.vel[i] * s.drag[i]);
            all[p] += s.fcell[i].len();
        }
        assert!(np > 4, "only {np} plates");
        for p in 0..np {
            assert!(left[p].len() < 0.02 * all[p], "plate {p}: {:.1}% of the force on it is left over", 100.0 * left[p].len() / all[p]);
        }
    }

    /// Friction once grew with speed, so it held fast plates back and let slow ones creep, and it even held plates that part.
    #[test]
    fn faults_hold_as_hard_at_any_speed_and_not_where_plates_part() {
        let mut s = planet();
        let g = s.g.clone();
        let (mut met, mut kinds) = (0, [0; 2]);
        for i in 0..g.n {
            let Some(k) = g.nb(i).iter().position(|&j| s.own[j as usize] != s.own[i]) else { continue };
            let j = g.nb(i)[k] as usize;
            if s.col[i].cont() && s.col[j].cont() {
                continue;
            }
            met += 1;
            let (a, b) = (s.own[i] as usize, s.own[j] as usize);
            let across = (0..g.nb(i).len()).filter(|&q| s.own[g.nb(i)[q] as usize] as usize == b).fold(V3::ZERO, |m, q| m + g.dir[i][q] * g.elen[i][q]).norm();
            // The force between the two when plate a moves at `v` towards the other.
            let mut force = |v: f32| {
                let w = g.pos[i].cross(across) * (v / R_EARTH);
                s.plates[a].w = [w.x as f64, w.y as f64, w.z as f64];
                s.plates[b].w = [0.0; 3];
                let rel = s.plates[a].vel(g.pos[i]);
                s.edge(i, k, 1.0).hold.iter().fold(V3::ZERO, |m, h| m + h.0 * (h.1 * rel.dot(h.0))).len()
            };
            let (slow, fast, apart) = (force(10.0), force(80.0), force(-40.0));
            assert!((slow / fast - 1.0).abs() < 1e-3, "{slow} TN/m at 10 mm a year, {fast} at 80");
            assert!(apart < 1e-3 * slow, "{apart} TN/m hold plates that part");
            let trench = slow > 0.5 * (THRUST + FAULT) / ZIGZAG;
            kinds[trench as usize] += 1;
            assert!((slow * ZIGZAG - if trench { THRUST } else { FAULT }).abs() < 1e-3);
        }
        assert!(met > 50 && kinds[0] > 0 && kinds[1] > 0, "{met} edges, {kinds:?}");
    }
}
