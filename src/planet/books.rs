//! Conservation of mass. Every kilogram of felsic crust, basalt and sediment is accounted for, along
//! with what the mantle gives and takes.
//!
//! Processes write their changes as deltas on the world grid. After each one the deltas are added up
//! in gigatonnes and entered here, so rock turning into sediment (or back) must balance even though
//! the two have different densities. Deltas are read back onto the plates' rotated rasters by
//! conservative remapping (`share_out`), and rock that a column cannot give or hold is settled with its
//! neighbours. What is left is rounding error; `reconcile` measures and removes it.
use super::*;

/// Densities in t/m^3, so thickness (km) x area (km^2) x density is in Gt.
pub const RHO: [f64; 3] = [2.87, 2.90, 2.30];
pub const FELSIC: usize = 0;
pub const BASALT: usize = 1;
pub const SEDIMENT: usize = 2;
/// Volume of felsic crust made by burying and cooking a volume of sediment of the same mass.
pub const LITHIFY: f32 = (RHO[SEDIMENT] / RHO[FELSIC]) as f32;

/// What makes continental rock (felsic crust and the sediment worn from it) and what takes it.
#[derive(Clone, Copy)]
pub enum Flow {
    /// Melting above slabs.
    Arcs,
    /// Melting of thick basalt.
    Basalt,
    /// The upper plate worn away from below at trenches.
    Trenches,
    /// Sediment carried down with the seafloor.
    SunkMud,
    /// Slivers of felsic crust that go down with the seafloor.
    Slivers,
    /// Lower crust lost where continents collide.
    Collisions,
    /// Dense roots of thick crust that peel off.
    Roots,
}
pub const FLOWS: [&str; 7] = ["arcs", "basalt", "trenches", "sunk mud", "slivers", "collisions", "roots"];

/// The rock in a column, in ledger order.
pub(crate) const ROCK: [fn(&mut Col) -> &mut f32; 3] = [|c| &mut c.hc, |c| &mut c.ho, |c| &mut c.sed];

#[derive(Clone, Debug, Default)]
pub struct Books {
    /// What each reservoir should hold, Gt.
    pub due: [f64; 3],
    /// Solid mass the mantle has gained since the start, Gt.
    pub mantle: f64,
    /// Everything at the start, Gt. `due` plus `mantle` always equals this.
    pub start: f64,
    /// Largest imbalance of a process that only moves mass, relative to all changes in that step.
    pub worst: f64,
    /// Rounding error removed so far, as a fraction of each reservoir: signed, then absolute.
    pub fixed: [f64; 3],
    pub fixed_abs: [f64; 3],
    seen: [f64; 3],
    /// Continental rock gained (negative: lost) in each way since the start, km^3 of felsic crust.
    pub flows: [f64; 7],
}
crate::fields!(Books { due, mantle, start, worst, fixed, fixed_abs, seen, flows });

impl Books {
    pub(super) fn flow(&mut self, f: Flow, km3: f32) {
        self.flows[f as usize] += km3 as f64;
    }
    /// Mass leaves the mantle and joins a reservoir (negative: the reverse).
    pub fn from_mantle(&mut self, to: usize, km3: f64) {
        self.due[to] += km3 * RHO[to];
        self.mantle -= km3 * RHO[to];
    }
}

impl Sim {
    /// Mass in the plates' own rasters, Gt.
    pub fn mass(&self) -> [f64; 3] {
        let g = &*self.g;
        let v = self
            .plates
            .par_iter()
            .map(|p| {
                p.loc.iter().zip(&p.cols).fold([0f64; 3], |s, (&l, c)| {
                    let a = g.area[l as usize] as f64;
                    [s[0] + c.hc as f64 * a, s[1] + c.ho as f64 * a, s[2] + c.sed as f64 * a]
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .fold([0.0; 3], |a, b| [a[0] + b[0], a[1] + b[1], a[2] + b[2]]);
        std::array::from_fn(|k| v[k] * RHO[k])
    }
    pub(crate) fn open_books(&mut self) {
        let due = self.mass();
        self.books = Books { due, start: due.iter().sum(), ..Default::default() };
    }
    /// Sum of this step's deltas so far, Gt.
    pub(crate) fn tally(&self) -> [f64; 3] {
        let v = self
            .d
            .par_iter()
            .zip(&self.g.area)
            .fold_chunks(PORTION, || [0f64; 3], |s, (d, &a)| [s[0] + d.hc as f64 * a as f64, s[1] + d.ho as f64 * a as f64, s[2] + d.sed as f64 * a as f64])
            .collect::<Vec<_>>()
            .into_iter()
            .fold([0.0; 3], |a, b| [a[0] + b[0], a[1] + b[1], a[2] + b[2]]);
        std::array::from_fn(|k| v[k] * RHO[k])
    }
    /// Enter the deltas written since the last call. `moved` is the mass shifted by a process that
    /// neither makes nor destroys any; without it, the difference is exchange with the mantle.
    pub(crate) fn enter(&mut self, moved: Option<f64>) {
        let now = self.tally();
        let b = &mut self.books;
        let mut net = 0.0;
        for k in 0..3 {
            let x = now[k] - b.seen[k];
            b.due[k] += x;
            net += x;
        }
        b.seen = now;
        b.mantle -= net;
        if let Some(m) = moved {
            // Deltas are single precision, so their own size sets the rounding error.
            let size: f64 = now.iter().map(|x| x.abs()).sum();
            b.worst = b.worst.max(net.abs() / (m + size).max(1.0));
        }
    }
    /// Add rock (km^3; negative to take it) to the columns of plate `p` around its own cell `l`,
    /// widening the circle until they can hold or supply it. Returns what could not be placed.
    pub(crate) fn settle(&mut self, p: usize, l: u32, kind: usize, km3: f64) -> f64 {
        // Take no more than a third of what is there, and add no more than 2 km.
        let enough = |stock: f64, area: f64| if km3 < 0.0 { stock >= -3.0 * km3 } else { km3 <= 2.0 * area };
        let Some((cells, stock, area)) = self.circle(p, l, |c| *ROCK[kind](c), enough) else { return km3 };
        for j in cells {
            let h = ROCK[kind](self.plates[p].get_mut(j).unwrap());
            *h = if km3 < 0.0 { *h * (1.0 + km3 / stock) as f32 } else { *h + (km3 / area) as f32 };
        }
        0.0
    }
    /// The same for sand, in exchange for as much mud: a column that is given more sand than it has sediment passes it on and gets mud for it.
    pub(crate) fn settle_sand(&mut self, p: usize, l: u32, km3: f64) -> f64 {
        let gives = |c: &mut Col| c.sed * if km3 < 0.0 { c.sand } else { 1.0 - c.sand };
        let Some((cells, stock, _)) = self.circle(p, l, gives, |stock, _| stock >= 3.0 * km3.abs()) else { return km3 };
        let f = (km3.abs() / stock) as f32;
        for j in cells {
            let c = self.plates[p].get_mut(j).unwrap();
            c.sand += if km3 < 0.0 { -c.sand } else { 1.0 - c.sand } * f;
        }
        0.0
    }
    /// Cells of plate `p` in a circle around its cell `l` that widens until there is `enough`, given all that they `hold` in km^3 and their area.
    fn circle(&mut self, p: usize, l: u32, hold: impl Fn(&mut Col) -> f32, enough: impl Fn(f64, f64) -> bool) -> Option<(Vec<u32>, f64, f64)> {
        let (g, plate) = (&self.g, &mut self.plates[p]);
        let mut ring = vec![l];
        let mut near = std::collections::HashSet::from([l]);
        let (mut cells, mut stock, mut area) = (vec![], 0f64, 0f64);
        for _ in 0..16 {
            for &j in &ring {
                if let Some(c) = plate.get_mut(j) {
                    let a = g.area[j as usize] as f64;
                    stock += hold(c) as f64 * a;
                    area += a;
                    cells.push(j);
                }
            }
            if !cells.is_empty() && enough(stock, area) {
                return Some((cells, stock, area));
            }
            ring = ring.iter().flat_map(|&i| g.nb(i as usize)).copied().filter(|&j| near.insert(j)).collect();
        }
        None
    }
    /// Make the rasters hold exactly what the books say.
    pub(crate) fn reconcile(&mut self) {
        let have = self.mass();
        let g = self.g.clone();
        // Thin felsic slivers on the seafloor are left alone; continents take up the difference.
        let cont: f64 = self.plates.par_iter().map(|p| p.loc.iter().zip(&p.cols).filter(|e| e.1.cont()).map(|(&l, c)| (c.hc * g.area[l as usize]) as f64).sum::<f64>()).collect::<Vec<_>>().iter().sum::<f64>() * RHO[FELSIC];
        let base = [cont, have[1], have[2]];
        let mut f = [1f32; 3];
        for k in 0..3 {
            let off = self.books.due[k] - have[k];
            if base[k] > 1.0 {
                f[k] = (1.0 + off / base[k]).clamp(0.5, 2.0) as f32;
            }
            let rel = -off / self.books.due[k].max(1.0);
            self.books.fixed[k] += rel;
            self.books.fixed_abs[k] += rel.abs();
        }
        self.plates.par_iter_mut().for_each(|p| {
            for c in &mut p.cols {
                if c.cont() {
                    c.hc *= f[0];
                }
                c.ho *= f[1];
                c.sed *= f[2];
            }
        });
        self.books.seen = [0.0; 3];
    }
}
