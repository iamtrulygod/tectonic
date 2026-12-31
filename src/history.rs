//! What the renderer needs from one moment, and a compact archive of past moments.
use crate::grid::{Grid, R_EARTH};
use crate::math::*;
use crate::params::{CONT, RIM};
use crate::planet::*;
use rayon::prelude::*;
use std::sync::Arc;

/// Per-cell quantities kept for display.
#[repr(usize)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum F {
    /// Elevation above sea level, km.
    Z,
    Hc,
    TSea,
    TCrust,
    TTherm,
    Ho,
    Sed,
    Lith,
    Depl,
    Heat,
    Up,
    Lo,
    Vx,
    Vy,
    Vz,
    Temp,
    Precip,
    /// log10(1 + discharge in km^3/yr).
    River,
    Erosion,
    Ice,
    Veg,
    Volc,
    Strain,
    Imp,
    Weak,
    /// Lake depth, km.
    Lake,
    /// Evaporation, m/yr.
    Evap,
    /// Share under forest.
    Wood,
    /// Prevailing wind towards east and north, m/s.
    WindE,
    WindN,
    /// Snowfall and glacier meltwater, m/yr of water.
    Snow,
    Melt,
    /// Share of the river's water that comes in the wetter half of the year.
    Peak,
    /// Humidity of the air, 0..1.
    Damp,
    /// Share of the ground that a river keeps moist.
    Banks,
    /// Depth of the main valley from its rim to the river, and its width, km.
    Valley,
    Wide,
    /// How far ice has dug below the river, and the depth of the sea where it comes in, km.
    Dug,
    Fjord,
    /// Shares of the ground that are swamp and river delta.
    Swamp,
    Delta,
    /// Share of the sediment that is sand.
    Sand,
    /// How much warmer a place is for what its ground and sky do with sunlight, C.
    Warmth,
    /// How far the warmest month lies above the yearly mean, C.
    Swing,
    /// Share of the year's rain that falls in the warmer half.
    Summer,
    /// Displacement of the ground on the maps, km, see `planet::coasts`.
    SwayX,
    SwayY,
    SwayZ,
    /// Thickness of the ice at its greatest, now or in the last ice ages, km.
    Glacial,
}
pub const NFIELD: usize = 49;
/// Water shallower than this, km, is not drawn as a lake.
const LAKE: f32 = 0.004;
/// Set in `marks` where dry land or a lake lies below sea level.
const SUNKEN: u8 = 8;
/// The first few fields span wide ranges and are archived with 16 bits, the rest with 8.
const WIDE: usize = 5;

#[cfg_attr(test, derive(Clone))]
pub struct Frame {
    pub t: f32,
    pub grid: Arc<Grid>,
    pub f: Vec<Vec<f32>>,
    pub plate: Vec<u8>,
    /// Boundary type in the low 3 bits, then whether land lies below sea level, then drainage direction.
    pub marks: Vec<u8>,
    pub plates: Vec<(u32, M3)>,
    pub craters: Vec<Crater>,
    /// Position, and whether its flood-basalt head is erupting.
    pub plumes: Vec<(V3, bool)>,
    pub o2: f32,
}

impl Frame {
    pub fn of(s: &Sim) -> Frame {
        let sl = s.sea_level;
        let c = &s.col;
        // The map shows the water that lasts, not what a single step happened to leave.
        let sea = |i: usize| c[i].lasting_water().map_or(s.sea[i], |w| w.0);
        let lake = |i: usize| if sea(i) { 0.0 } else { c[i].lasting_water().map_or(s.lake[i], |w| w.1) };
        // Land that is under water for this step only still has the plants of the land around it. It was once shown bare.
        let wet = |i: usize| s.sea[i] || s.lake[i] > 0.002;
        let plants = |i: usize, of: &dyn Fn(usize) -> f32| {
            if !wet(i) || sea(i) || lake(i) > 0.0 {
                return of(i);
            }
            let (sum, n) = s.g.nb(i).iter().map(|&j| j as usize).filter(|&j| !wet(j)).fold((0.0, 0.0), |t, j| (t.0 + of(j), t.1 + 1.0));
            if n > 0.0 { sum / n } else { of(i) }
        };
        let height = |i: usize| if sea(i) { (s.z[i] - sl).min(-0.004) } else { s.z[i] - sl };
        let get = |k: usize| -> Vec<f32> {
            let g = |f: &(dyn Fn(usize) -> f32 + Sync)| (0..s.g.n).map(f).collect::<Vec<f32>>();
            match k {
                x if x == F::Z as usize => g(&height),
                x if x == F::Hc as usize => g(&|i| c[i].hc),
                x if x == F::TSea as usize => g(&|i| c[i].t_sea),
                x if x == F::TCrust as usize => g(&|i| c[i].t_crust),
                x if x == F::TTherm as usize => g(&|i| c[i].t_therm),
                x if x == F::Ho as usize => g(&|i| c[i].ho),
                x if x == F::Sed as usize => g(&|i| c[i].sed),
                x if x == F::Sand as usize => g(&|i| c[i].sand),
                x if x == F::Lith as usize => g(&|i| c[i].lith),
                x if x == F::Depl as usize => g(&|i| c[i].depl),
                x if x == F::Heat as usize => g(&|i| s.heat[i]),
                x if x == F::Up as usize => g(&|i| s.anomaly(i).0),
                x if x == F::Lo as usize => g(&|i| s.anomaly(i).1),
                x if x == F::Vx as usize => g(&|i| s.vel[i].x),
                x if x == F::Vy as usize => g(&|i| s.vel[i].y),
                x if x == F::Vz as usize => g(&|i| s.vel[i].z),
                x if x == F::Temp as usize => g(&|i| s.temp[i]),
                x if x == F::Precip as usize => g(&|i| s.precip[i]),
                x if x == F::River as usize => g(&|i| if s.sea[i] { 0.0 } else { (1.0 + s.discharge[i]).log10() }),
                x if x == F::Erosion as usize => g(&|i| s.erosion[i] * 1000.0),
                x if x == F::Ice as usize => g(&|i| s.ice[i]),
                x if x == F::Veg as usize => g(&|i| plants(i, &|j| s.veg[j])),
                x if x == F::Volc as usize => g(&|i| c[i].volc),
                x if x == F::Strain as usize => g(&|i| c[i].strain),
                x if x == F::Imp as usize => g(&|i| c[i].imp),
                x if x == F::Weak as usize => g(&|i| c[i].weak),
                x if x == F::Lake as usize => g(&lake),
                x if x == F::Evap as usize => g(&|i| s.evap[i]),
                x if x == F::Wood as usize => g(&|i| plants(i, &|j| s.cover[j].wood)),
                x if x == F::WindE as usize => g(&|i| s.wind[i].dot(s.g.pos[i].east_north().0)),
                x if x == F::WindN as usize => g(&|i| s.wind[i].dot(s.g.pos[i].east_north().1)),
                x if x == F::Snow as usize => g(&|i| s.snow[i]),
                x if x == F::Damp as usize => g(&|i| s.damp[i]),
                x if x == F::Banks as usize => g(&|i| s.banks[i]),
                x if x == F::Valley as usize => g(&|i| if sea(i) { 0.0 } else { s.valley[i].depth() }),
                x if x == F::Wide as usize => g(&|i| if sea(i) { 0.0 } else { s.valley[i].width(s.g.dx, s.ice_age[i]) }),
                x if x == F::Dug as usize => g(&|i| if sea(i) { 0.0 } else { s.valley[i].scour }),
                x if x == F::Fjord as usize => g(&|i| s.fjord[i]),
                x if x == F::Swamp as usize => g(&|i| s.swamp[i]),
                x if x == F::Delta as usize => g(&|i| s.delta[i]),
                x if x == F::Warmth as usize => g(&|i| s.out_of_place(i)),
                x if x == F::Swing as usize => g(&|i| s.swing[i]),
                x if x == F::Glacial as usize => g(&|i| s.ice_age[i]),
                x if x == F::Summer as usize => g(&|i| s.warm_rain(i)),
                x if x == F::Peak as usize => g(&|i| s.summer_flow[i].max(1.0 - s.summer_flow[i])),
                _ => g(&|i| s.melt[i]),
            }
        };
        let sway = s.swayed();
        let get = |k: usize| match k {
            x if x == F::SwayX as usize => sway.iter().map(|v| v.x).collect(),
            x if x == F::SwayY as usize => sway.iter().map(|v| v.y).collect(),
            x if x == F::SwayZ as usize => sway.iter().map(|v| v.z).collect(),
            _ => get(k),
        };
        let t = s.t as f32;
        let mut craters: Vec<Crater> = s.craters.clone();
        craters.sort_by(|a, b| (b.d * b.fresh).total_cmp(&(a.d * a.fresh)));
        craters.truncate(400);
        Frame {
            t,
            grid: s.g.clone(),
            f: (0..NFIELD).into_par_iter().map(get).collect(),
            plate: s.own.iter().map(|&p| p as u8).collect(),
            marks: (0..s.g.n).map(|i| s.btype[i] | if !sea(i) && s.z[i] <= sl { SUNKEN } else { 0 } | s.flow[i] << 4).collect(),
            plates: s.plates.iter().map(|p| (p.id, p.m)).collect(),
            craters,
            plumes: s.mantle.plumes.iter().map(|p| (p.pos, p.head > 2e5)).collect(),
            o2: s.clim.log_o2,
        }
    }
    /// Not covered by the ocean.
    pub fn land(&self, i: usize) -> bool {
        self.get(F::Z, i) > 0.0 || self.marks[i] & SUNKEN != 0
    }
    pub fn boundary(&self, i: usize) -> u8 {
        self.marks[i] & 7
    }
    #[inline(always)]
    pub fn get(&self, f: F, i: usize) -> f32 {
        self.f[f as usize][i]
    }
    pub fn vel(&self, i: usize) -> V3 {
        v3(self.get(F::Vx, i), self.get(F::Vy, i), self.get(F::Vz, i))
    }
    /// How far the maps displace what lies in cell `i`, on the unit sphere.
    pub fn sway(&self, i: usize) -> V3 {
        v3(self.get(F::SwayX, i), self.get(F::SwayY, i), self.get(F::SwayZ, i)) * (1.0 / R_EARTH)
    }
    fn off(&self, q: V3) -> V3 {
        let (id, w) = self.grid.bary(q);
        (0..3).fold(V3::ZERO, |s, k| s + self.sway(id[k] as usize) * w[k])
    }
    /// The place on the grid whose ground a map shows at `q`.
    pub fn under(&self, q: V3) -> V3 {
        (q + self.off(q)).norm()
    }
    /// Where a map shows the ground that lies at `p` on the grid.
    pub fn shown(&self, p: V3) -> V3 {
        (0..5).fold(p, |q, _| (p - self.off(q)).norm())
    }
    pub fn cont(&self, i: usize) -> bool {
        self.get(F::Hc, i) > CONT
    }
    /// Whether this is real sea floor, made at a ridge.
    pub fn sea_floor(&self, i: usize) -> bool {
        self.get(F::Hc, i) < RIM
    }

    /// The planet between two archived frames on the same grid. Each point is traced along its plate's motion back
    /// to `a` and on to `b`, so continents glide rather than cross-fade.
    pub fn between(a: &Frame, b: &Frame, t: f32) -> Frame {
        let g = &a.grid;
        let w = sat((t - a.t) / (b.t - a.t).max(1e-6));
        let (back, on) = ((t - a.t) / R_EARTH, (b.t - t) / R_EARTH);
        // The plates both moments know: how they lay then, and how they lie now if they turned evenly.
        let turned: Vec<(u32, M3, M3, M3)> = a.plates.iter().filter_map(|&(id, ma)| {
            let mb = b.plates.iter().find(|p| p.0 == id)?.1;
            Some((id, ma, mb, ma.towards(&mb, w)))
        }).collect();
        let known = |f: &Frame| -> Vec<Option<usize>> { f.plates.iter().map(|p| turned.iter().position(|q| q.0 == p.0)).collect() };
        let (known_a, known_b) = (known(a), known(b));
        let st: Vec<_> = (0..g.n)
            .into_par_iter()
            .map(|i| {
                let x = g.pos[i];
                let (qa, qb) = ((x - a.vel(i) * back).norm(), (x + b.vel(i) * on).norm());
                let (ca, cb) = (g.walk(qa, i as u32), g.walk(qb, i as u32));
                let (on_a, on_b) = (|c: u32| known_a[a.plate[c as usize] as usize], |c: u32| known_b[b.plate[c as usize] as usize]);
                // Draw the rock that is in view at both moments. If none is, plates have closed or opened here: draw rock
                // that is in view at one of them, as it was then. The speed of whatever lay here at one moment misses
                // the edge of a plate that rides over another, and arcs came and went halfway between the moments.
                let mut once = None;
                for k in [on_a(ca), on_b(cb), on_a(i as u32), on_b(i as u32)].into_iter().flatten() {
                    let (_, ma, mb, now) = &turned[k];
                    let rock = now.tmul(x);
                    let (pa, pb) = (ma.mul(rock), mb.mul(rock));
                    let (da, db) = (g.walk(pa, ca), g.walk(pb, cb));
                    let (seen_a, seen_b) = (on_a(da) == Some(k), on_b(db) == Some(k));
                    let found = (g.bary_from(pa, da), g.bary_from(pb, db), if seen_a && seen_b { w } else { seen_b as u32 as f32 });
                    if seen_a && seen_b {
                        return found;
                    }
                    if (seen_a || seen_b) && (once.is_none() || seen_b == (w >= 0.5)) {
                        once = Some(found);
                    }
                }
                // A plate that only one moment knows was born or welded on in between. Its speed is all there is to go by.
                let guess = (g.bary_from(qa, ca), g.bary_from(qb, cb), w);
                if on_a(ca).is_none() || on_b(cb).is_none() { guess } else { once.unwrap_or(guess) }
            })
            .collect();
        let mut f: Vec<Vec<f32>> = a
            .f
            .par_iter()
            .zip(&b.f)
            .map(|(fa, fb)| {
                st.iter()
                    .map(|((ia, wa), (ib, wb), w)| {
                        let p: f32 = (0..3).map(|k| fa[ia[k] as usize] * wa[k]).sum();
                        let q: f32 = (0..3).map(|k| fb[ib[k] as usize] * wb[k]).sum();
                        lerp(p, q, *w)
                    })
                    .collect()
            })
            .collect();
        // Land or water. Blending heights would let the deep sea beside a steep coast drown it whenever the cells of
        // the two grids do not line up. So land counts for 60-100 m and sea for as much, however high or deep.
        let shore = |f: &Frame| -> Vec<f32> { (0..g.n).map(|i| if f.land(i) { f.get(F::Z, i).clamp(0.06, 0.1) } else { f.get(F::Z, i).clamp(-0.1, -0.06) }).collect() };
        let (sa, sb) = (shore(a), shore(b));
        let dry: Vec<bool> = st.iter().map(|((ia, wa), (ib, wb), w)| {
            let read = |s: &[f32], id: &[u32; 3], w: &[f32; 3]| (0..3).map(|k| s[id[k] as usize] * w[k]).sum::<f32>();
            lerp(read(&sa, ia, wa), read(&sb, ib, wb), *w) > 0.0
        }).collect();
        f[F::Z as usize].iter_mut().zip(&dry).for_each(|(z, &dry)| if !dry { *z = z.min(-0.001) });
        // A lake or none. Blending depths gave every neighbour of a lake a little water, so lakes swelled to more than twice
        // their size and shrank back at each stored moment. At this limit a lake of a single cell keeps its size too.
        let full = |f: &Frame, i: u32| f.get(F::Lake, i as usize) > LAKE;
        f[F::Lake as usize] = st.iter().zip(&dry).map(|(((ia, wa), (ib, wb), w), &dry)| {
            let read = |f: &Frame, id: &[u32; 3], w: &[f32; 3]| (0..3).filter(|&k| full(f, id[k])).fold((0.0, 0.0), |s, k| (s.0 + w[k], s.1 + w[k] * f.get(F::Lake, id[k] as usize)));
            let (p, q) = (read(a, ia, wa), read(b, ib, wb));
            let (share, deep) = (lerp(p.0, q.0, *w), lerp(p.1, q.1, *w));
            if dry && share > 0.42 { deep / share } else { 0.0 }
        }).collect();
        // Things that cannot be blended come from whichever frame is nearer in time.
        let near = if w < 0.5 { a } else { b };
        let src = |i: usize| if st[i].2 < 0.5 { (a, st[i].0 .0[0] as usize) } else { (b, st[i].1 .0[0] as usize) };
        let marks = (0..g.n)
            .into_par_iter()
            .map(|i| {
                let (from, s) = src(i);
                let m = from.marks[s] & !SUNKEN | if dry[i] && f[F::Z as usize][i] <= 0.0 { SUNKEN } else { 0 };
                let k = (m >> 4) as usize;
                if k >= 6 {
                    return m;
                }
                // Cells number their neighbours differently, so carry the drainage direction over.
                let d = g.pos[g.nb(s)[k] as usize] - g.pos[s];
                let to = |j: u32| (g.pos[j as usize] - g.pos[i]).norm().dot(d);
                let nb = g.nb(i);
                let k = (0..nb.len()).max_by(|&x, &y| to(nb[x]).total_cmp(&to(nb[y]))).unwrap();
                m & 15 | (k as u8) << 4
            })
            .collect();
        let plates: Vec<(u32, M3)> = near
            .plates
            .iter()
            .map(|&(id, m)| {
                let at = |f: &Frame| f.plates.iter().find(|p| p.0 == id).map_or(m, |p| p.1);
                let (ma, mb) = (at(a), at(b));
                (id, ma.towards(&mb, w))
            })
            .collect();
        // The same plate can have another number in the other frame.
        let numbers = |f: &Frame| -> Vec<u8> { f.plates.iter().map(|p| near.plates.iter().position(|q| q.0 == p.0).unwrap_or(0) as u8).collect() };
        let (na, nb) = (numbers(a), numbers(b));
        let number = |f: &Frame| if std::ptr::eq(f, a) { &na } else { &nb };
        // The later frame knows every crater so far; drop those still to come.
        let mut craters: Vec<Crater> = b.craters.iter().filter(|c| c.t <= t).cloned().collect();
        for c in &mut craters {
            if let Some(p) = plates.iter().find(|p| p.0 == c.plate) {
                c.pos = p.1.mul(c.loc).norm();
            }
        }
        Frame {
            t, grid: g.clone(), f, plate: (0..g.n).map(|i| { let (from, s) = src(i); number(from)[from.plate[s] as usize] }).collect(), marks, plates, craters,
            plumes: near.plumes.clone(), o2: lerp(a.o2, b.o2, w),
        }
    }
}

#[derive(Clone, Default)]
struct Packed {
    lo: f32,
    step: f32,
    wide: Vec<u16>,
    thin: Vec<u8>,
}
crate::fields!(Packed { lo, step, wide, thin });

/// A frame quantised to roughly a third of its size.
pub struct Snap {
    pub t: f32,
    /// The last 100 Myr may have a finer grid than what came before.
    pub grid: Arc<Grid>,
    f: Vec<Packed>,
    plate: Vec<u8>,
    marks: Vec<u8>,
    plates: Vec<(u32, M3)>,
    craters: Vec<Crater>,
    plumes: Vec<(V3, bool)>,
    o2: f32,
}
crate::fields!(Snap { t, f, plate, marks, plates, craters, plumes, o2 } leave { grid });

/// Names of the quantities in a frame, in their order.
pub fn quantities() -> Vec<String> {
    // F is repr(usize) and counts up from 0 to NFIELD - 1.
    (0..NFIELD).map(|k| format!("{:?}", unsafe { std::mem::transmute::<usize, F>(k) })).collect()
}

impl Snap {
    /// One to be filled from a file.
    pub(crate) fn blank(grid: Arc<Grid>) -> Snap {
        Snap { t: 0.0, grid, f: vec![], plate: vec![], marks: vec![], plates: vec![], craters: vec![], plumes: vec![], o2: 0.0 }
    }
    /// Put the quantities of a file, which has them in the order of `names`, in today's order. Those it lacks are 0 everywhere.
    pub(crate) fn arranged(mut self, names: &[String]) -> Option<Snap> {
        let n = self.grid.n;
        if self.f.len() != names.len() || self.plate.len() != n || self.marks.len() != n || self.plate.iter().any(|&k| k as usize >= self.plates.len()) {
            return None;
        }
        let mut have: Vec<Option<Packed>> = self.f.into_iter().map(Some).collect();
        self.f = quantities().iter().map(|q| {
            let old = names.iter().position(|x| x == q).and_then(|k| have[k].take());
            old.unwrap_or(Packed { lo: 0.0, step: 0.0, wide: vec![], thin: vec![0; n] })
        }).collect();
        self.f.iter().all(|p| p.wide.len() + p.thin.len() == n).then_some(self)
    }
    pub fn pack(fr: &Frame) -> Snap {
        let f = fr
            .f
            .par_iter()
            .enumerate()
            .map(|(k, v)| {
                let (lo, hi) = v.iter().fold((f32::MAX, f32::MIN), |a, &x| (a.0.min(x), a.1.max(x)));
                let top = if k < WIDE { 65535.0 } else { 255.0 };
                let step = ((hi - lo) / top).max(1e-12);
                let q = |x: f32| ((x - lo) / step + 0.5).clamp(0.0, top);
                if k < WIDE {
                    Packed { lo, step, wide: v.iter().map(|&x| q(x) as u16).collect(), thin: vec![] }
                } else {
                    Packed { lo, step, wide: vec![], thin: v.iter().map(|&x| q(x) as u8).collect() }
                }
            })
            .collect();
        Snap {
            t: fr.t, grid: fr.grid.clone(), f, plate: fr.plate.clone(), marks: fr.marks.clone(), plates: fr.plates.clone(),
            craters: fr.craters.clone(), plumes: fr.plumes.clone(), o2: fr.o2,
        }
    }
    pub fn unpack(&self) -> Frame {
        Frame {
            t: self.t,
            grid: self.grid.clone(),
            f: self
                .f
                .par_iter()
                .map(|p| {
                    if p.thin.is_empty() {
                        p.wide.iter().map(|&q| p.lo + q as f32 * p.step).collect()
                    } else {
                        p.thin.iter().map(|&q| p.lo + q as f32 * p.step).collect()
                    }
                })
                .collect(),
            plate: self.plate.clone(), marks: self.marks.clone(), plates: self.plates.clone(),
            craters: self.craters.clone(), plumes: self.plumes.clone(), o2: self.o2,
        }
    }
}

/// Myr between archived frames, chosen to keep a full history near half a gigabyte.
pub fn snap_interval(level: u32) -> f32 {
    match level {
        0..=5 => 5.0,
        6 => 10.0,
        _ => 40.0,
    }
}
/// Myr between full simulation checkpoints, from which history can be re-run differently.
pub fn checkpoint_interval(level: u32) -> f32 {
    if level >= 7 { 200.0 } else { 100.0 }
}

pub const EONS: &[(&str, f32, f32)] = &[
    ("Hadean", -4600.0, -4031.0),
    ("Archean", -4031.0, -2500.0),
    ("Proterozoic", -2500.0, -538.8),
    ("Phanerozoic", -538.8, 0.0),
];
const PERIODS: &[(&str, f32)] = &[
    ("Hadean", -4600.0), ("Eoarchean", -4031.0), ("Paleoarchean", -3600.0), ("Mesoarchean", -3200.0),
    ("Neoarchean", -2800.0), ("Paleoproterozoic", -2500.0), ("Mesoproterozoic", -1600.0),
    ("Neoproterozoic", -1000.0), ("Cambrian", -538.8), ("Ordovician", -485.4), ("Silurian", -443.8),
    ("Devonian", -419.2), ("Carboniferous", -358.9), ("Permian", -298.9), ("Triassic", -251.9),
    ("Jurassic", -201.4), ("Cretaceous", -145.0), ("Paleogene", -66.0), ("Neogene", -23.0), ("Future", 0.5),
];
pub fn period(t: f32) -> &'static str {
    PERIODS.iter().rev().find(|p| t >= p.1).map_or("Hadean", |p| p.0)
}
pub fn when(t: f32) -> String {
    if t > 0.5 {
        format!("+{:.0} Myr", t)
    } else if t <= -1000.0 {
        format!("{:.2} Ga", -t / 1000.0)
    } else if t < -0.5 {
        format!("{:.0} Ma", -t)
    } else {
        "Present".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Params;
    #[test]
    fn archive_round_trip_and_determinism() {
        let run = || {
            let mut s = Sim::new(Params { level: 4, ..Default::default() });
            for _ in 0..25 {
                s.step();
            }
            s
        };
        let (a, b) = (run(), run());
        assert_eq!(a.z, b.z, "same seed gives the same planet");
        let fr = Frame::of(&a);
        let back = Snap::pack(&fr).unpack();
        for i in 0..a.g.n {
            assert!((fr.get(F::Z, i) - back.get(F::Z, i)).abs() < 0.001);
            assert!((fr.get(F::Temp, i) - back.get(F::Temp, i)).abs() < 0.6);
        }
        assert_eq!(fr.plate, back.plate);
        assert!(a.z.iter().chain(&a.temp).all(|v| v.is_finite()));
    }

    /// Between two stored moments the ground must travel with its plate. Blending the two pictures where they are would smear every coast.
    /// One slow planet was once enough for this test, and it passed because hardly anything moved.
    #[test]
    fn between_two_moments_the_ground_moves_with_its_plate() {
        let sums: Vec<[f32; 4]> = [1, 2, 3, 4].into_par_iter().map(|seed| {
            let mut s = Sim::new(Params { level: 4, seed, ..Default::default() });
            let mut after = |steps: usize| {
                (0..steps).for_each(|_| s.step());
                Frame::of(&s)
            };
            let (a, mid, b) = (after(25), after(6), after(6));
            let est = Frame::between(&a, &b, mid.t);
            let w = (mid.t - a.t) / (b.t - a.t);
            let mut sum = [0f32; 4];
            for i in 0..mid.grid.n {
                // Which plate holds a cell at an edge is known only when the moment is stored, so edges say little.
                let inside = mid.grid.nb(i).iter().all(|&j| mid.plate[j as usize] == mid.plate[i]) as usize;
                let z = |f: &Frame| f.get(F::Z, i);
                sum[2 * inside] += (z(&est) - z(&mid)).powi(2);
                sum[2 * inside + 1] += (lerp(z(&a), z(&b), w) - z(&mid)).powi(2);
            }
            sum
        }).collect();
        let off = |k: usize| (sums.iter().map(|s| s[k]).sum::<f32>() / sums.iter().map(|s| s[k + 1]).sum::<f32>()).sqrt();
        println!("the error is {:.2} of that of plain blending inside plates and {:.2} at their edges; {sums:?}", off(2), off(0));
        assert!(off(2) < 0.9 && off(0) < 1.2, "the error is {:.2} of that of plain blending inside plates and {:.2} at their edges", off(2), off(0));
    }

    /// Ground below sea level was always drawn as sea, however far from the ocean.
    #[test]
    fn hollows_below_sea_level_show_as_land() {
        let mut s = Sim::new(Params { level: 4, ..Default::default() });
        s.step();
        let deep = |s: &Sim, i: usize| s.z[i] < s.sea_level - 0.1;
        let at: Vec<usize> = (0..s.g.n).filter(|&i| deep(&s, i)).step_by(7).collect();
        at.iter().for_each(|&i| s.sea[i] = false);
        let a = Frame::of(&s);
        let back = Snap::pack(&a).unpack();
        let same = Frame::between(&a, &a, a.t);
        for f in [&a, &back, &same] {
            for i in (0..s.g.n).filter(|&i| deep(&s, i)) {
                assert_eq!(f.land(i), !s.sea[i]);
                assert_eq!(f.boundary(i), s.btype[i]);
            }
        }
        assert!(at.len() > 50);
    }

    /// Between stored moments the replay blurred steep coasts and switched all land below sea level at once, so
    /// coasts and islands blinked, most of all at and halfway between the stored moments.
    #[test]
    fn replay_does_not_make_coasts_blink() {
        // Some planets blink ten times as much as others, by luck, so count on eight. Their mantle is as cool as today's: a hot one makes so thick a sea floor
        // that all land is islets at the height of the sea, which hide the difference.
        let (blinks, lands) = (1..=8u64).into_par_iter().map(|seed| {
            let mut s = Sim::new(Params { level: 5, seed, t_start: -600.0, tp0: 1350.0, crust0: 1.0, water0: 1.0, impact_flux: 0.0, ..Default::default() });
            let mut kept = vec![];
            while kept.len() < 5 {
                s.step();
                if s.t > -500.0 + 10.0 * kept.len() as f64 {
                    kept.push(Frame::of(&s));
                }
            }
            let land = |f: &Frame| (0..s.g.n).map(|i| f.land(i)).collect::<Vec<bool>>();
            let area = |on: &dyn Fn(usize) -> bool| (0..s.g.n).filter(|&i| on(i)).map(|i| s.g.area[i] as f64).sum::<f64>();
            // Two million years a frame, as on screen.
            let shots: Vec<Vec<bool>> = kept.windows(2).flat_map(|k| (0..5).map(|j| land(&Frame::between(&k[0], &k[1], k[0].t + (k[1].t - k[0].t) * j as f32 / 5.0))).collect::<Vec<_>>()).collect();
            let blink = shots.windows(3).map(|w| area(&|i| w[0][i] == w[2][i] && w[1][i] != w[0][i])).sum::<f64>();
            (blink, shots.windows(3).map(|w| area(&|i| w[1][i])).sum::<f64>())
        }).reduce(|| (0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
        println!("{:.5} of the land blinks", blinks / lands);
        // It is 0.002, and 0.0085 if the deep sea around low islands may drown them between stored moments, as it once did. On any four of twelve planets
        // it was under 0.004 and over 0.007. What is left is on coasts where plates merge or split between two moments.
        assert!(lands > 0.0 && blinks < 0.0045 * lands, "{:.5} of the land blinks", blinks / lands);
    }

    /// A plate turned about the poles.
    fn spin(angle: f32) -> M3 {
        M3([v3(angle.cos(), -angle.sin(), 0.0), v3(angle.sin(), angle.cos(), 0.0), v3(0.0, 0.0, 1.0)])
    }

    /// Two moments, 10 Myr apart, of a plate that covers the planet and moves by a cell and a half. It carries one large
    /// patch and many of a single cell. `paint` gives height and lake depth, km, inside a patch and outside.
    fn carried(paint: [(f32, f32); 2]) -> (Frame, Frame) {
        let s = Sim::new(Params { level: 5, ..Default::default() });
        let g = s.g.clone();
        let mut small: Vec<usize> = vec![];
        for i in (0..g.n).filter(|&i| g.pos[i].z.abs() < 0.7 && g.pos[i].x < 0.5) {
            if small.iter().all(|&j| g.pos[i].dot(g.pos[j]) < 0.98) {
                small.push(i);
            }
        }
        assert!(small.len() > 40, "only {} small patches", small.len());
        let turn = 1.5 * g.dx / R_EARTH;
        let at = |angle: f32| {
            let mut f = Frame::of(&s);
            f.t = angle / turn * 10.0;
            f.plates = vec![(1, spin(angle))];
            f.plate.fill(0);
            f.marks.iter_mut().for_each(|m| *m &= !SUNKEN);
            for (i, &x) in g.pos.iter().enumerate() {
                let home = spin(angle).tmul(x);
                let inside = home.x > 0.97 || small.contains(&(g.nearest(home) as usize));
                let (z, lake) = paint[!inside as usize];
                let v = v3(0.0, 0.0, 1.0).cross(x) * (turn * R_EARTH / 10.0);
                for (k, value) in [(F::Z, z), (F::Lake, lake), (F::Vx, v.x), (F::Vy, v.y), (F::Vz, v.z)] {
                    f.f[k as usize][i] = value;
                }
            }
            f
        };
        (at(0.0), at(turn))
    }
    fn area(f: &Frame, on: impl Fn(usize) -> bool) -> f32 {
        (0..f.grid.n).filter(|&i| on(i)).map(|i| f.grid.area[i]).sum()
    }

    /// The front of a plate that rides over another was cut off until halfway to the next stored moment, and then
    /// appeared at once. Island arcs came and went with it.
    #[test]
    fn an_arc_stays_whole_as_it_rides_over_the_ocean_floor() {
        let s = Sim::new(Params { level: 5, ..Default::default() });
        let g = s.g.clone();
        let (turn, cell) = (2.5 * g.dx / R_EARTH, g.dx / R_EARTH);
        // Plate 7 reaches from 60 degrees west to the equator's zero point, with an arc two and a half cells wide at its front.
        let ahead = |x: V3, angle: f32| { let home = spin(angle).tmul(x); home.y.atan2(home.x) };
        let at = |angle: f32| {
            let mut f = Frame::of(&s);
            f.t = angle / turn * 10.0;
            f.plates = vec![(3, M3::ID), (7, spin(angle))];
            f.marks.iter_mut().for_each(|m| *m &= !SUNKEN);
            for (i, &x) in g.pos.iter().enumerate() {
                let lon = ahead(x, angle);
                let ours = lon > -1.0 && lon < 0.0;
                let v = if ours { v3(0.0, 0.0, 1.0).cross(x) * (turn * R_EARTH / 10.0) } else { V3::ZERO };
                f.plate[i] = ours as u8;
                for (k, value) in [(F::Z, if ours && lon > -2.5 * cell { 0.3 } else { -5.0 }), (F::Lake, 0.0), (F::Vx, v.x), (F::Vy, v.y), (F::Vz, v.z)] {
                    f.f[k as usize][i] = value;
                }
            }
            f
        };
        let (a, b) = (at(0.0), at(turn));
        for t in 0..=10 {
            let f = Frame::between(&a, &b, t as f32);
            let near = |i: &usize| g.pos[*i].z.abs() < 0.5;
            let heart: Vec<usize> = (0..g.n).filter(near).filter(|&i| (ahead(g.pos[i], turn * t as f32 / 10.0) / cell + 1.25).abs() < 0.4).collect();
            let gone = heart.iter().filter(|&&i| !f.land(i)).count();
            let astray = (0..g.n).filter(near).filter(|&i| f.land(i) && (ahead(g.pos[i], turn * t as f32 / 10.0) / cell + 1.25).abs() > 2.6).count();
            assert!(heart.len() > 5, "only {} cells to look at", heart.len());
            assert!(gone == 0 && astray == 0, "at {t} Myr {gone} of {} cells of the arc are missing and {astray} are out of place", heart.len());
        }
    }

    /// Between stored moments every neighbour of a lake once held a little of its water, so all lakes swelled to about
    /// twice their size and shrank back, four times a second.
    #[test]
    fn lakes_keep_their_size_between_stored_moments() {
        let (a, b) = carried([(0.5, 0.4), (0.5, 0.0)]);
        let lakes = |f: &Frame| area(f, |i| f.get(F::Lake, i) > LAKE);
        for t in 1..10 {
            let f = Frame::between(&a, &b, t as f32);
            let deep = f.f[F::Lake as usize].iter().copied().fold(0.0, f32::max);
            assert!((0.8..1.25).contains(&(lakes(&f) / lakes(&a))), "lakes cover {:.2} times their area at {t}", lakes(&f) / lakes(&a));
            assert!((deep - 0.4).abs() < 0.01, "a lake 400 m deep became {:.0} m", deep * 1e3);
        }
    }

    /// Lakes and islands that lasted a single step filled the map and blinked, a quarter or more of the lakes in every
    /// stored moment.
    #[test]
    fn the_map_shows_water_that_lasts() {
        // Many planets of this size have next to no lakes, and which ones do changes with the climate. So go on until there are enough. Over 48 planets 13 to 15% of blinks
        // reach the map. On six planets it once was a quarter, by chance.
        let mut all: Vec<[u32; 4]> = vec![];
        let sum = |all: &[[u32; 4]]| -> [u32; 4] { std::array::from_fn(|k| all.iter().map(|a| a[k]).sum()) };
        for some in [1, 2, 8, 13, 14, 18, 3, 4, 5, 6, 7, 9, 10, 11, 12, 15, 16, 17, 19, 20, 21, 22, 23, 24].chunks(12) {
            all.extend(some.par_iter().map(|&seed| lasting_water(seed)).collect::<Vec<_>>());
            let [lakes, blinks, ..] = sum(&all);
            if blinks > 100 && lakes > 300 {
                break;
            }
        }
        let [lakes, blinks, kept, still] = sum(&all);
        eprintln!("{} planets: {lakes} lake cells, {kept} on the map; {blinks} blinks, {still} on the map", all.len());
        assert!(blinks > 100 && lakes > 300, "too few to tell: {blinks} blinks, {lakes} lake cells");
        assert!(4 * still < blinks, "{still} of {blinks} blinks reach the map");
        assert!((0.5..1.6).contains(&(kept as f32 / lakes as f32)), "the map shows {kept} lake cells of {lakes}");
    }
    /// Coasts right at sea level were shown as bare strips whenever the last step had flooded them.
    #[test]
    fn a_flood_of_one_step_leaves_no_bare_ground_on_the_map() {
        let mut s = Sim::new(Params { level: 4, seed: 7, t_start: -60.0, crust0: 1.0, water0: 0.2, impact_flux: 0.0, ..Default::default() });
        s.clim.log_o2 = 0.0;
        for _ in 0..12 {
            s.step();
        }
        let f = Frame::of(&s);
        let green = |i: usize| f.land(i) && f.get(F::Lake, i) == 0.0 && f.get(F::Veg, i) > 0.5;
        let i = (0..s.g.n).find(|&i| green(i) && !s.sea[i] && s.g.nb(i).iter().all(|&j| green(j as usize) && !s.sea[j as usize])).expect("no green land");
        (s.sea[i], s.veg[i], s.cover[i]) = (true, 0.0, Default::default());
        let after = Frame::of(&s);
        assert!(after.land(i), "the map should go on showing land");
        assert!(after.get(F::Veg, i) > 0.4, "the map shows {} of the ground under plants, {} before the flood", after.get(F::Veg, i), f.get(F::Veg, i));
    }
    /// Lake cells and blinks in 150 steps of the planet, then on its map.
    fn lasting_water(seed: u64) -> [u32; 4] {
        let mut s = Sim::new(Params { level: 4, seed, t_start: -600.0, crust0: 1.0, water0: 0.14, impact_flux: 0.0, ..Default::default() });
        let g = s.g.clone();
        let (mut real, mut shown) = (vec![], vec![]);
        for k in 0..220 {
            s.step();
            if k >= 70 {
                let f = Frame::of(&s);
                let own: Vec<(M3, u32)> = s.own.iter().map(|&p| (s.plates[p as usize].m, s.plates[p as usize].id)).collect();
                let mut water: Vec<u8> = (0..g.n).map(|i| if s.sea[i] { 1 } else if s.lake[i] > 0.004 { 2 } else { 0 }).collect();
                // A piece of ocean cut off for a few steps is no lake, and the map rightly goes on showing sea. No lake is as large as
                // 4 million km2, ten times the Caspian.
                for i in 0..g.n {
                    let mut body = vec![i];
                    let mut k = 0;
                    while water[i] == 2 && k < body.len() {
                        for &j in g.nb(body[k]) {
                            if water[j as usize] == 2 && !body.contains(&(j as usize)) {
                                body.push(j as usize);
                            }
                        }
                        k += 1;
                    }
                    if body.iter().map(|&c| g.area[c]).sum::<f32>() > 4e6 {
                        body.iter().for_each(|&c| water[c] = 1);
                    }
                }
                real.push((own.clone(), water));
                shown.push((own, (0..g.n).map(|i| if !f.land(i) { 1 } else if f.get(F::Lake, i) > 0.004 { 2 } else { 0 }).collect::<Vec<u8>>()));
            }
        }
        // Lakes and land seen in one step, but nowhere near that spot on the plate in the step before or after.
        let count = |v: &[(Vec<(M3, u32)>, Vec<u8>)]| {
            let (mut lakes, mut blinks) = (0, 0);
            for w in v.windows(3) {
                for i in (0..g.n).filter(|&i| w[1].1[i] != 1) {
                    let (m, id) = w[1].0[i];
                    let l = m.tmul(g.pos[i]);
                    let gone = |f: &(Vec<(M3, u32)>, Vec<u8>)| f.0.iter().find(|p| p.1 == id).is_some_and(|p| {
                        let j = g.nearest(p.0.mul(l)) as usize;
                        f.1[j] != w[1].1[i] && g.nb(j).iter().all(|&q| f.1[q as usize] != w[1].1[i])
                    });
                    lakes += (w[1].1[i] == 2) as u32;
                    blinks += (gone(&w[0]) && gone(&w[2])) as u32;
                }
            }
            (lakes, blinks)
        };
        let ((lakes, blinks), (kept, still)) = (count(&real), count(&shown));
        println!("planet: {lakes} lake cells, {blinks} blinks; map: {kept} lake cells, {still} blinks");
        [lakes, blinks, kept, still]
    }

    /// A crater used to stay hidden until halfway to the next archived frame.
    #[test]
    fn craters_appear_the_moment_they_form() {
        let mut s = Sim::new(Params { level: 4, impact_flux: 0.0, ..Default::default() });
        for _ in 0..3 {
            s.step();
        }
        let a = Frame::of(&s);
        s.pending_impacts.push((V3::from_lat_lon(10.0, 40.0), 900.0));
        for _ in 0..8 {
            s.step();
        }
        let b = Frame::of(&s);
        let hit = b.craters[0].t;
        assert!(hit - a.t < 0.4 * (b.t - a.t));
        assert!(Frame::between(&a, &b, hit - 0.1).craters.is_empty());
        let soon = Frame::between(&a, &b, hit + 0.1);
        assert_eq!(soon.craters.len(), 1);
        assert!((soon.craters[0].pos - V3::from_lat_lon(10.0, 40.0)).len() < 0.05);
    }
}
