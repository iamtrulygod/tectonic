//! Plate reorganisation: break-up, new subduction zones, suturing, and housekeeping.
use super::*;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

#[derive(PartialEq)]
struct Node(f32, u32, u8);
impl Eq for Node {}
impl Ord for Node {
    fn cmp(&self, o: &Self) -> Ordering {
        let key = |n: &Node| (rising(n.0) as u64) << 32 | n.1 as u64;
        key(o).cmp(&key(self))
    }
}
impl PartialOrd for Node {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// The shortest trench that begins, km.
const SHORTEST: f32 = 900.0;
/// The chance that old seafloor founders by itself in the open ocean where a trial finds that it could, at an age of 120 Myr, and how many times higher
/// it is for the oldest.
const QUIET_SEA: f32 = 0.08;
const OLDEST: f32 = 6.0;

/// What a trial crack is meant to be.
#[derive(Clone, Copy, PartialEq)]
enum Crack {
    /// The plate tears and its halves part.
    Tear,
    /// Old seafloor sinks of its own accord.
    Sink,
    /// A working trench runs on through old seafloor beside it.
    Run,
    /// A strip of the plate above a trench tears off, and a sea opens behind it.
    Strip,
}

impl Crack {
    /// One side goes down beneath the other.
    fn sinks(self) -> bool {
        matches!(self, Crack::Sink | Crack::Run)
    }
}

struct Split {
    plate: usize,
    side: Vec<(u32, bool)>,
    crack: Vec<u32>,
    margin: Vec<u32>,
    score: f32,
    kind: Crack,
    /// The seafloor sinks beside a continent, not in the open ocean.
    coastal: bool,
    continental: bool,
    at: V3,
}

/// Plates that move more slowly than this against each other are one, km/Myr. Africa and Eurasia are two, and close at 5-10.
const STALLED: f32 = 3.0;

/// How fast a trench tears its way along a weak coast, km/Myr, if the slab beside it is old and heavy (Zhou et al. 2020, a model of the
/// Banda and Puysegur trenches).
const RUN_ON: f32 = 170.0;
/// Time between two looks at which plates break, Myr.
pub(super) const REORG: f64 = 5.0;

const MIN_PLATE_KM2: f32 = 6.0e5;

/// How wide a strip behind a trench is, km, and at how many places one is tried each time. Volcanoes stand 166 km behind the trench, and seas open beside or behind them.
const STRIP: f32 = 300.0;
const STRIPS: usize = 8;

/// Felsic crust that stays, km, when a column is left beneath another plate. The rest sinks.
pub(super) fn welded(low: &Col) -> f32 {
    if low.cont() { 0.94 * low.hc + low.sed * books::LITHIFY } else { 0.85 * low.hc + 0.5 * low.sed * books::LITHIFY }
}

impl Sim {
    pub(crate) fn reorganise(&mut self) {
        self.split_fragments();
        self.absorb_and_suture();
        self.try_splits();
        self.rehome_craters();
        self.rebuild_polarity();
        self.refresh_view();
    }

    /// Give each disconnected piece of a plate its own identity.
    fn split_fragments(&mut self) {
        let g = self.g.clone();
        let mut label = vec![u32::MAX; g.n];
        let mut comps: Vec<(u16, f32, Vec<u32>)> = vec![];
        for s in 0..g.n {
            if label[s] != u32::MAX {
                continue;
            }
            let (o, id) = (self.own[s], comps.len() as u32);
            label[s] = id;
            let mut cells = vec![s as u32];
            let mut a = 0.0;
            let mut k = 0;
            while k < cells.len() {
                let i = cells[k] as usize;
                a += g.area[i];
                for &j in g.nb(i) {
                    if label[j as usize] == u32::MAX && self.own[j as usize] == o {
                        label[j as usize] = id;
                        cells.push(j);
                    }
                }
                k += 1;
            }
            comps.push((o, a, cells));
        }
        for p in 0..self.plates.len() {
            let mut mine: Vec<usize> = (0..comps.len()).filter(|&c| comps[c].0 as usize == p).collect();
            mine.sort_by(|&a, &b| comps[b].1.total_cmp(&comps[a].1));
            for &c in mine.iter().skip(1) {
                let (_, a, cells) = &comps[c];
                if *a > MIN_PLATE_KM2 * 1.5 {
                    let cells = cells.clone();
                    self.detach(p, &cells);
                } else {
                    let cells = cells.clone();
                    if let Some(to) = self.main_neighbour(&cells, p) {
                        self.transfer(p, to, &cells);
                    }
                }
            }
        }
    }

    fn main_neighbour(&self, cells: &[u32], not: usize) -> Option<usize> {
        let mut n = vec![0u32; self.plates.len()];
        for &c in cells {
            for &j in self.g.nb(c as usize) {
                n[self.own[j as usize] as usize] += 1;
            }
        }
        n[not] = 0;
        let (k, &m) = n.iter().enumerate().max_by_key(|e| e.1)?;
        (m > 0).then_some(k)
    }

    /// Turn world cells of plate `p` into a new plate that initially moves with it.
    pub(super) fn detach(&mut self, p: usize, cells: &[u32]) -> usize {
        let g = self.g.clone();
        let mut is = vec![false; g.n];
        cells.iter().for_each(|&c| is[c as usize] = true);
        let mut q = self.new_plate();
        let src = &mut self.plates[p];
        (q.q, q.m, q.w) = (src.q, src.m, src.w);
        // Same reference frame, so columns move across without any resampling.
        let take: Vec<u32> = src.loc.iter().copied().filter(|&l| is[g.nearest(src.m.mul(g.pos[l as usize])) as usize]).collect();
        for l in take {
            let c = *src.get(l).unwrap();
            q.insert(l, c);
            src.remove(l);
        }
        self.plates.push(q);
        let k = self.plates.len() - 1;
        cells.iter().for_each(|&c| self.own[c as usize] = k as u16);
        k
    }

    /// Move world cells from plate `a` to plate `b`, resampling once into b's frame.
    pub(super) fn transfer(&mut self, a: usize, b: usize, cells: &[u32]) {
        let g = self.g.clone();
        let mut is = vec![false; g.n];
        cells.iter().for_each(|&c| is[c as usize] = true);
        let (ma, mb) = (self.plates[a].m, self.plates[b].m);
        let mut add: Vec<(u32, Col)> = vec![];
        let mut seen = std::collections::HashSet::new();
        for &c in cells {
            let y0 = g.nearest(mb.tmul(g.pos[c as usize]));
            for &y in std::iter::once(&y0).chain(g.nb(y0 as usize)) {
                if !seen.insert(y) {
                    continue;
                }
                let x = mb.mul(g.pos[y as usize]);
                if is[g.nearest(x) as usize] {
                    // At the rim the nearest column can be missing; the next one stands in for it.
                    let (from, pa) = (ma.tmul(x), &self.plates[a]);
                    let l = g.nearest(from);
                    let near = |&j: &u32| g.pos[j as usize].dot(from);
                    if let Some(col) = pa.get(l).or_else(|| g.nb(l as usize).iter().filter(|&&j| pa.get(j).is_some()).max_by(|p, q| near(p).total_cmp(&near(q))).and_then(|&j| pa.get(j))) {
                        add.push((y, *col));
                    }
                }
            }
        }
        let pa = &mut self.plates[a];
        let gone: Vec<u32> = pa.loc.iter().copied().filter(|&l| is[g.nearest(ma.mul(g.pos[l as usize])) as usize]).collect();
        // The two grids cut the rim differently, so the copies hold a little more or less rock. The columns along the
        // rim make that good. (Scaling all of them lifted whole continents at once.) Small slivers may have too
        // few copies to hold it all, or none; the rest goes to b's nearest columns.
        let copied: std::collections::HashSet<u32> = add.iter().map(|e| e.0).collect();
        let rim: Vec<bool> = add.iter().map(|e| g.nb(e.0 as usize).iter().any(|j| !copied.contains(j))).collect();
        let mut spare = [0f64; 3];
        for (k, h) in ROCK.into_iter().enumerate() {
            let have: f32 = gone.iter().map(|&l| *h(pa.get_mut(l).unwrap()) * g.area[l as usize]).sum();
            let copy: f32 = add.iter_mut().map(|(y, c)| *h(c) * g.area[*y as usize]).sum();
            let edge: f32 = add.iter_mut().zip(&rim).filter(|e| *e.1).map(|((y, c), _)| *h(c) * g.area[*y as usize]).sum();
            let f = if edge > 0.0 { (1.0 + (have - copy) / edge).clamp(0.5, 1.5) } else { 1.0 };
            add.iter_mut().zip(&rim).filter(|e| *e.1).for_each(|((_, c), _)| *h(c) *= f);
            spare[k] = (have - copy - edge * (f - 1.0)) as f64;
        }
        gone.into_iter().for_each(|l| pa.remove(l));
        for (y, mut c) in add {
            c.sway = mb.tmul(ma.mul(c.sway));
            // Plate b may already reach under this area.
            if let Some(low) = self.plates[b].get(y).copied() {
                self.underplate(&mut c, &low, 1.0, g.area[y as usize]);
                *self.plates[b].get_mut(y).unwrap() = c;
            } else {
                self.plates[b].insert(y, c);
            }
        }
        let at = g.nearest(mb.tmul(g.pos[cells[0] as usize]));
        for (k, km3) in spare.into_iter().enumerate() {
            if km3.abs() > 1e-3 {
                let lost = self.settle(b, at, k, km3);
                self.books.from_mantle(k, -lost);
            }
        }
        cells.iter().for_each(|&c| self.own[c as usize] = b as u16);
    }

    fn cells_of(&self, p: usize) -> Vec<u32> {
        (0..self.g.n as u32).filter(|&i| self.own[i as usize] as usize == p).collect()
    }

    /// Column `low` is left behind beneath `top`, and its plate is gone. What floats is welded on, the
    /// rest sinks. `share` is the ratio of their cell areas; `area` is that of `top`.
    fn underplate(&mut self, top: &mut Col, low: &Col, share: f32, area: f32) {
        let gain = share * welded(low);
        for (k, h) in [(books::FELSIC, low.hc), (books::BASALT, low.ho), (books::SEDIMENT, low.sed)] {
            self.books.from_mantle(k, -((h * share * area) as f64));
        }
        self.books.from_mantle(books::FELSIC, (gain * area) as f64);
        top.hc += gain;
        if gain > 3.0 {
            top.t_therm = self.t as f32;
        }
    }

    pub(super) fn drop_plate(&mut self, p: usize) {
        // Parts still hidden beneath other plates stay there.
        let g = self.g.clone();
        let rest: Vec<(u32, Col)> = self.plates[p].loc.iter().copied().zip(self.plates[p].cols.iter().copied()).collect();
        for (l, low) in rest {
            let x = self.plates[p].m.mul(g.pos[l as usize]);
            let q = self.own[g.nearest(x) as usize] as usize;
            let y = g.nearest(self.plates[q].m.tmul(x));
            let above = if q == p { None } else { self.plates[q].get(y).copied() };
            if let Some(mut top) = above {
                let area = g.area[y as usize];
                self.underplate(&mut top, &low, g.area[l as usize] / area, area);
                *self.plates[q].get_mut(y).unwrap() = top;
            } else {
                for (k, h) in [(books::FELSIC, low.hc), (books::BASALT, low.ho), (books::SEDIMENT, low.sed)] {
                    self.books.from_mantle(k, -((h * g.area[l as usize]) as f64));
                }
            }
        }
        self.plates.remove(p);
        for o in &mut self.own {
            if *o as usize > p {
                *o -= 1;
            }
        }
    }

    /// Remove tiny plates and weld together all plates that have stopped moving relative to each other.
    fn absorb_and_suture(&mut self) {
        let g = self.g.clone();
        let mut p = 0;
        while p < self.plates.len() && self.plates.len() > 2 {
            let cells = self.cells_of(p);
            let a: f32 = cells.iter().map(|&c| g.area[c as usize]).sum();
            if a < MIN_PLATE_KM2 {
                if let Some(to) = self.main_neighbour(&cells, p) {
                    self.transfer(p, to, &cells);
                }
                self.drop_plate(p);
            } else {
                p += 1;
            }
        }
        while self.weld_slowest() {}
    }

    /// Weld the pair of plates that is closest to a standstill, if any has nearly stopped.
    fn weld_slowest(&mut self) -> bool {
        let g = self.g.clone();
        // Mean relative speed and contact character of every adjacent pair.
        let np = self.plates.len();
        let mut acc = vec![[0f32; 4]; np * np];
        for i in 0..g.n {
            let a = self.own[i] as usize;
            for (k, &j) in g.nb(i).iter().enumerate() {
                let b = self.own[j as usize] as usize;
                if a < b {
                    let l = g.elen[i][k];
                    let v = (self.plates[a].vel(g.pos[i]) - self.plates[b].vel(g.pos[i])).len();
                    let e = &mut acc[a * np + b];
                    e[0] += l;
                    e[1] += v * l;
                    if self.col[i].cont() && self.col[j as usize].cont() {
                        e[2] += l;
                    }
                    e[3] += self.col[i].slab.max(self.col[j as usize].slab) * l;
                }
            }
        }
        let mut best: Option<(f32, usize, usize, bool)> = None;
        for a in 0..np {
            for b in a + 1..np {
                let e = acc[a * np + b];
                if e[0] < 300.0 {
                    continue;
                }
                let (v, cc) = (e[1] / e[0], e[2] / e[0]);
                let young = self.t as f32 - self.plates[a].born.max(self.plates[b].born) < 15.0;
                if v < STALLED && !young && best.map_or(true, |x| v < x.0) {
                    best = Some((v, a, b, cc > 0.25));
                }
            }
        }
        let Some((_, a, b, cc)) = best else { return false };
        let (ca, cb) = (self.cells_of(a), self.cells_of(b));
        let (small, big, cells) = if ca.len() < cb.len() { (a, b, ca) } else { (b, a, cb) };
        // Remember the suture as a weak zone and note where it is.
        let (mut at, mut n) = (V3::ZERO, 0);
        for &c in &cells {
            let i = c as usize;
            if self.col[i].cont() && g.nb(i).iter().any(|&j| self.own[j as usize] as usize == big && self.col[j as usize].cont()) {
                at += g.pos[i];
                n += 1;
                let pl = &mut self.plates[small];
                let y = g.nearest(pl.m.tmul(g.pos[i]));
                let s = pl.idx[y as usize];
                if s != NONE {
                    pl.cols[s as usize].weak = pl.cols[s as usize].weak.max(0.8);
                }
            }
        }
        let area = cells.iter().map(|&c| g.area[c as usize]).sum::<f32>();
        self.transfer(small, big, &cells);
        self.drop_plate(small);
        if cc && n as f32 * g.dx > 1500.0 {
            self.log(EventKind::Collision, format!("Continents welded along {:.0} km ({:.0}M km\u{b2} plate)", n as f32 * g.dx, area / 1e6), Some(at.norm()));
        }
        true
    }

    /// Lithospheric strength of a cell in tension, TN/m.
    fn strength(&self, i: usize) -> f32 {
        let c = &self.col[i];
        let hot = self.anomaly(i).0.max(0.0) / 250.0;
        let s = if c.cont() { 6.0 * (c.lith / 120.0).powf(1.5) } else { 11.0 * (c.lith / 95.0).powf(1.5) };
        s * (1.0 - 0.8 * c.weak) * (1.0 - 0.5 * hot).max(0.3) * self.p.strength
    }

    /// Could seafloor `sea` founder beneath cell `i`? True at continental margins and beside
    /// seafloor weakened or thinned by plumes, impacts or old fracture zones.
    fn yields_to(&self, i: usize, sea: usize) -> bool {
        let (a, b) = (&self.col[i], &self.col[sea]);
        !b.cont() && (a.cont() || a.weak > 0.35 || a.lith < 0.6 * b.lith)
    }

    /// Does the plate of `c` sink into a working trench within a cell or two of it?
    fn beside_trench(&self, c: u32) -> bool {
        let g = &*self.g;
        let own = self.own[c as usize];
        g.disc(g.pos[c as usize], 1.9 * g.dx).iter().any(|&(k, _)| {
            let k = k as usize;
            self.own[k] != own && self.btype[k] == B_TRENCH && self.overriding[k] && self.col[k].slab > 200.0
                && g.nb(k).iter().any(|&j| self.own[j as usize] == own && !self.col[j as usize].cont())
        })
    }

    /// One of `cells` from each group of them that hangs together.
    fn one_of_each(&mut self, cells: &[u32]) -> Vec<u32> {
        let g = self.g.clone();
        let mut left: std::collections::HashSet<u32> = cells.iter().copied().collect();
        let mut out = vec![];
        for &c in cells {
            if !left.remove(&c) {
                continue;
            }
            let (mut group, mut k) = (vec![c], 0);
            while k < group.len() {
                group.extend(g.nb(group[k] as usize).iter().filter(|j| left.remove(j)));
                k += 1;
            }
            out.push(group[self.rng.below(group.len())]);
        }
        out
    }

    fn try_splits(&mut self) {
        let g = self.g.clone();
        let np = self.plates.len();
        let tot = 510.0e6;
        let old_lith = 0.86 * crust::ocean_lith_max(self.mantle.tp);
        let mut jobs = vec![];
        for p in 0..np {
            let cells = self.cells_of(p);
            let a: f32 = cells.iter().map(|&c| g.area[c as usize]).sum();
            if a < 0.03 * tot || cells.len() < 60 || self.t as f32 - self.plates[p].born < 12.0 {
                continue;
            }
            let tries = 3 + (a / tot * 8.0) as usize;
            // Ocean cells touching old passive margins can become trenches.
            let old: Vec<u32> = cells
                .iter()
                .copied()
                .filter(|&c| {
                    let c = c as usize;
                    !self.col[c].cont() && self.col[c].lith > old_lith
                        && g.nb(c).iter().any(|&j| self.own[j as usize] as usize == p && self.yields_to(j as usize, c))
                })
                .collect();
            let land: Vec<u32> = cells.iter().copied().filter(|&c| self.col[c as usize].cont()).collect();
            // A trench may run on wherever it touches such seafloor, so each of those places is tried, not a few at random.
            let beside: Vec<u32> = old.iter().copied().filter(|&c| self.beside_trench(c)).collect();
            let ends = self.one_of_each(&beside);
            for k in 0..tries + ends.len() {
                if k >= tries || k % 2 == 1 && !old.is_empty() {
                    let (s, kind) = if k >= tries { (ends[k - tries], Crack::Run) } else { (old[self.rng.below(old.len())], Crack::Sink) };
                    let land = g.nb(s as usize).iter().copied().find(|&j| self.own[j as usize] as usize == p && self.yields_to(j as usize, s as usize)).unwrap();
                    // Start on either side of the margin, a little way in.
                    let dir = (g.pos[s as usize] - g.pos[land as usize]).norm();
                    let r = self.rng.range(300.0, 1500.0) / R_EARTH;
                    let a = g.nearest((g.pos[s as usize] + dir * r).norm());
                    let b = g.nearest((g.pos[land as usize] - dir * r).norm());
                    let ok = |c: u32| self.own[c as usize] as usize == p;
                    jobs.push((p, if ok(a) { a } else { s }, if ok(b) { b } else { land }, kind));
                } else {
                    // Half the trial cracks cross a continent, half fall anywhere on the plate.
                    let pool = if k % 4 == 0 && land.len() > 40 { &land } else { &cells };
                    let a = pool[self.rng.below(pool.len())];
                    let b = pool[self.rng.below(pool.len())];
                    if g.pos[a as usize].dot(g.pos[b as usize]) < 0.97 {
                        jobs.push((p, a, b, Crack::Tear));
                    }
                }
            }
        }
        let this = &*self;
        let stren: Vec<f32> = (0..g.n).into_par_iter().with_min_len(2048).map(|i| this.strength(i)).collect();
        let mut out: Vec<Split> = jobs.par_iter().filter_map(|&(p, a, b, s)| this.evaluate_split(&stren, p, a, b, s)).collect();
        let trench: Vec<u32> = (0..g.n as u32).filter(|&i| self.pulls(i as usize, 300.0)).collect();
        if !trench.is_empty() {
            let places: Vec<(u32, f32)> = (0..STRIPS).map(|_| (trench[self.rng.below(trench.len())], self.rng.range(600.0, 2000.0))).collect();
            let this = &*self;
            out.extend(places.par_iter().filter_map(|&(i, reach)| this.strip(&stren, i, reach)).collect::<Vec<_>>());
        }
        out.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut used = vec![false; np];
        let mut done = 0;
        for s in out {
            if used[s.plate] || self.plates.len() >= 40 || done >= 3 && s.kind != Crack::Strip {
                continue;
            }
            used[s.plate] = true;
            done += (s.kind != Crack::Strip) as usize;
            let part: Vec<u32> = s.side.iter().filter(|e| e.1).map(|e| e.0).collect();
            self.detach(s.plate, &part);
            for (list, slab) in [(&s.crack, 0.0), (&s.margin, 170.0)] {
                for &c in list {
                    let i = c as usize;
                    let own = self.own[i] as usize;
                    let pl = &mut self.plates[own];
                    let y = g.nearest(pl.m.tmul(g.pos[i]));
                    let k = pl.idx[y as usize];
                    if k != NONE {
                        let q = &mut pl.cols[k as usize];
                        q.slab = q.slab.max(slab);
                        if slab == 0.0 {
                            q.weak = q.weak.max(0.8);
                            if !s.kind.sinks() {
                                q.lith *= 0.75;
                            }
                        }
                    }
                }
            }
            if s.kind == Crack::Strip {
                self.log(EventKind::Rift, format!("A strip of plate tears off behind a trench, {:.0} km long", s.crack.len() as f32 * 0.5 * g.dx), Some(s.at));
            } else if s.kind.sinks() {
                let what = match (s.kind, s.coastal) {
                    (Crack::Run, true) => "A subduction zone spreads along a coast",
                    (Crack::Run, false) => "A subduction zone spreads through old seafloor",
                    (_, true) => "New subduction zone along a quiet coast",
                    (_, false) => "New subduction zone in the open ocean",
                };
                self.log(EventKind::Subduction, format!("{what}, {:.0} km long", s.margin.len() as f32 * g.dx), Some(s.at));
            } else if s.continental {
                self.log(EventKind::Rift, format!("Continental rift opens, {:.0} km long", s.crack.len() as f32 * 0.5 * g.dx), Some(s.at));
            }
        }
    }

    /// Grow two regions from a pair of seeds so they meet along weak ground, then ask whether the
    /// torques on the halves would really part them.
    fn evaluate_split(&self, stren: &[f32], p: usize, a: u32, b: u32, kind: Crack) -> Option<Split> {
        let g = &*self.g;
        let subduction = kind.sinks();
        // Most trials for a trench fail by chance alone, so draw first.
        let luck = (a.wrapping_mul(0x9E3779B1) ^ (self.steps as u32).wrapping_mul(0x85EBCA6B)) >> 16;
        let odds = if kind == Crack::Run { RUN_ON * REORG as f32 / SHORTEST } else { QUIET_SEA * OLDEST };
        if subduction && luck as f32 / 65536.0 > odds {
            return None;
        }
        let ow = p as u16;
        let mut lab = vec![0u8; g.n];
        let mut order: Vec<(u32, u8)> = vec![];
        let mut heap = BinaryHeap::new();
        heap.push(Node(0.0, a, 1));
        heap.push(Node(0.0, b, 2));
        let salt = (a ^ b.rotate_left(9)) & 0xffff;
        while let Some(Node(c, i, l)) = heap.pop() {
            if lab[i as usize] != 0 {
                continue;
            }
            lab[i as usize] = l;
            order.push((i, l));
            let ci = &self.col[i as usize];
            for &j in g.nb(i as usize) {
                if self.own[j as usize] != ow || lab[j as usize] != 0 {
                    continue;
                }
                let cj = &self.col[j as usize];
                // Crossing weak ground is slow, so the fronts tend to meet there.
                let mut w = 1.0 + 5.0 * cj.weak + 2.0 * sat(1.0 - stren[j as usize] / 8.0);
                if ci.cont() != cj.cont() {
                    w += if subduction { 14.0 } else { 3.0 };
                }
                w *= 0.75 + 0.5 * (((j ^ salt).wrapping_mul(0x9E3779B1) >> 24) as f32 / 255.0);
                heap.push(Node(c + w, j, l));
            }
        }
        let n1 = order.iter().filter(|e| e.1 == 1).count();
        let min = (MIN_PLATE_KM2 * 2.5 / (g.dx * g.dx * 0.866)).max(12.0) as usize;
        if n1 < min || order.len() - n1 < min {
            return None;
        }
        self.judge(stren, p, &lab, &order, kind, luck)
    }

    /// Is cell `i` the rim of a plate above a working trench whose slab is longer than `slab` km?
    pub(super) fn pulls(&self, i: usize, slab: f32) -> bool {
        self.btype[i] == B_TRENCH && self.overriding[i] && self.col[i].slab > slab
    }

    /// Does the pull of the slab tear off the strip of ground behind the trench at `i`, up to `reach` km along it either way? It does where that ground is thin
    /// and hot, see `hot_ground`. A sea then opens behind the strip, as behind Japan and the Marianas.
    fn strip(&self, stren: &[f32], i: u32, reach: f32) -> Option<Split> {
        let g = &*self.g;
        let p = self.own[i as usize];
        // The trench cells that hang together with this one, then all of the plate that is near them.
        let mut seen = vec![false; g.n];
        seen[i as usize] = true;
        let (mut run, mut k) = (vec![i], 0);
        while k < run.len() {
            for &j in g.nb(run[k] as usize) {
                let near = g.pos[j as usize].dot(g.pos[i as usize]) > (reach / R_EARTH).cos();
                if near && self.own[j as usize] == p && self.pulls(j as usize, 200.0) && !std::mem::replace(&mut seen[j as usize], true) {
                    run.push(j);
                }
            }
            k += 1;
        }
        if run.len() as f32 * g.dx < 700.0 {
            return None;
        }
        let mut lab = vec![2u8; g.n];
        for &k in &run {
            g.disc(g.pos[k as usize], STRIP.max(1.2 * g.dx)).iter().for_each(|&(j, _)| lab[j as usize] = 1);
        }
        let order: Vec<(u32, u8)> = (0..g.n).filter(|&k| self.own[k] == p).map(|k| (k as u32, lab[k])).collect();
        let part = order.iter().filter(|e| e.1 == 1).count();
        if part as f32 * g.dx * g.dx * 0.866 < 1.2 * MIN_PLATE_KM2 || order.len() < 3 * part {
            return None;
        }
        self.judge(stren, p as usize, &lab, &order, Crack::Strip, 0)
    }

    /// Would the torques on parts 1 and 2 of plate `p`, as marked in `lab` and listed in `order`, really pull them apart, or push one under the other?
    fn judge(&self, stren: &[f32], p: usize, lab: &[u8], order: &[(u32, u8)], kind: Crack, luck: u32) -> Option<Split> {
        let g = &*self.g;
        let (ow, subduction) = (p as u16, kind.sinks());
        let old_lith = 0.86 * crust::ocean_lith_max(self.mantle.tp);
        // Torque and drag matrix of half 1; the crack's torque per unit tension.
        let (mut tq, mut m, mut nv) = ([0f64; 3], [0f64; 9], [0f64; 3]);
        let (mut t2, mut m2) = ([0f64; 3], [0f64; 9]);
        let (mut crack, mut margin) = (vec![], vec![]);
        let (mut s_sum, mut l_sum, mut cont_len) = (0.0, 0.0, 0.0);
        let (mut age, mut ages, mut coast) = (0f64, 0f64, 0f64);
        let mut at = V3::ZERO;
        for &(i, l) in order {
            let iu = i as usize;
            let x = g.pos[iu];
            let (t_, m_) = if l == 1 { (&mut tq, &mut m) } else { (&mut t2, &mut m2) };
            super::forces::add(t_, x.cross(self.fcell[iu]), 1.0);
            let k = (self.drag[iu] * R_EARTH) as f64;
            let xv = [x.x as f64, x.y as f64, x.z as f64];
            for r in 0..3 {
                for c in 0..3 {
                    m_[r * 3 + c] += k * ((r == c) as u8 as f64 - xv[r] * xv[c]);
                }
            }
            let mut on = false;
            for (k, &j) in g.nb(iu).iter().enumerate() {
                if self.own[j as usize] == ow && lab[j as usize] != l {
                    on = true;
                    let e = g.elen[iu][k];
                    if l == 1 {
                        super::forces::add(&mut nv, x.cross(g.dir[iu][k]), e);
                        s_sum += e * 0.5 * (stren[iu] + stren[j as usize]);
                        l_sum += e;
                        at += x;
                        if self.col[iu].cont() && self.col[j as usize].cont() {
                            cont_len += e;
                        }
                    } else if self.col[j as usize].lith > old_lith && self.yields_to(iu, j as usize) {
                        margin.push(i);
                        age += (self.t as f32 - self.col[j as usize].t_sea) as f64;
                        ages += 1.0;
                        coast += self.col[iu].cont() as u8 as f64;
                    }
                }
            }
            if on {
                crack.push(i);
            }
        }
        if l_sum < 600.0 {
            return None;
        }
        // Force the joint plate currently transmits across the crack.
        let w = self.plates[p].w;
        let mut f12 = [0f64; 3];
        for r in 0..3 {
            f12[r] = tq[r] - (0..3).map(|c| m[r * 3 + c] * w[c]).sum::<f64>();
        }
        let nn = nv.iter().map(|v| v * v).sum::<f64>().max(1e-9);
        let tension = -(f12[0] * nv[0] + f12[1] * nv[1] + f12[2] * nv[2]) / nn;
        let strength = (s_sum / l_sum) as f64;
        let at = at.norm();
        if subduction {
            let len = margin.len() as f32 * g.dx;
            if len < SHORTEST || kind == Crack::Run && !margin.iter().any(|&c| self.beside_trench(c)) {
                return None;
            }
            // Old seafloor wants to sink; compression across the margin helps start it.
            let push = -tension + 5.0 * super::forces::slab_strength(self.mantle.tp) as f64 * self.p.slab_pull as f64;
            let score = push / (0.55 * strength).max(1.0);
            // Quiet coasts nearly always survive: none has turned into a trench of its own accord in the last 66 Myr
            // (Cloetingh et al. 2021), so it happens less than 4.5 times in 100 Myr. In the open ocean more than a dozen trenches
            // began in the last 100 Myr (Crameri et al. 2020). Older seafloor is heavier and founders more readily.
            // Beside a working trench nothing has to begin: its slab already pulls, and it tears its way along. A plate is cut in one go here,
            // so the cut comes after as long, on average, as the trench needs to run the whole way.
            let coast = (coast / ages.max(1.0)) as f32;
            let odds = if kind == Crack::Run {
                RUN_ON * REORG as f32 / len
            } else {
                lerp(QUIET_SEA, 0.008, coast) * (age / ages.max(1.0) / 120.0).powi(2).clamp(0.4, OLDEST as f64) as f32
            };
            let luck = luck as f32 / 65536.0;
            if score > 1.0 && luck < odds {
                return Some(Split { plate: p, side: order.iter().map(|e| (e.0, e.1 == 1)).collect(), crack, margin, score: score as f32, kind, coastal: coast > 0.5, continental: false, at });
            }
            return None;
        }
        let score = tension / strength.max(0.3);
        if score < 1.0 {
            return None;
        }
        // The halves must actually separate once cut.
        let (mut w1, mut w2) = (tq, t2);
        solve_dense(&mut m, &mut w1, 3);
        solve_dense(&mut m2, &mut w2, 3);
        let open: f64 = -(0..3).map(|k| (w1[k] - w2[k]) * nv[k]).sum::<f64>() * R_EARTH as f64 / l_sum as f64;
        if open < 5.0 {
            return None;
        }
        Some(Split {
            plate: p, side: order.iter().map(|e| (e.0, e.1 == 1)).collect(), crack, margin: vec![],
            score: score as f32, kind, coastal: false, continental: cont_len > 1500.0, at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only one pair of plates could once weld every 5 Myr, and the others had to wait.
    #[test]
    fn all_plates_that_have_stopped_weld_at_once() {
        let mut s = Sim::new(Params { level: 4, impact_flux: 0.0, ..Default::default() });
        (0..3).for_each(|_| s.step());
        let had = s.plates.len();
        // Every plate turns about an axis of its own at 600 mm a year.
        for (k, p) in s.plates.iter_mut().enumerate() {
            let axis = V3::from_lat_lon(50.0 * (k as f32).sin(), 137.5 * k as f32) * 0.1;
            (p.w, p.born) = ([axis.x as f64, axis.y as f64, axis.z as f64], -1e4);
        }
        assert!(!s.weld_slowest(), "plates in motion were welded");
        s.plates.iter_mut().for_each(|p| p.w = [0.0; 3]);
        s.absorb_and_suture();
        assert!(had > 4 && s.plates.len() == 1, "{} of {had} plates are left although none moves", s.plates.len());
        assert!(s.own.iter().all(|&p| p == 0), "a cell belongs to a plate that is gone");
    }

    /// Continents were once welded as soon as they closed at less than 9 mm a year. That would make one plate of Africa and
    /// Eurasia, and it ended collisions so early that continents stayed thin, low and flooded.
    #[test]
    fn continents_that_still_collide_slowly_stay_two_plates() {
        let left = |speed: f32| {
            let mut s = Sim::new(Params { level: 4, impact_flux: 0.0, ..Default::default() });
            (0..3).for_each(|_| s.step());
            s.col.iter_mut().for_each(|c| c.hc = 35.0);
            s.plates.iter_mut().for_each(|p| (p.w, p.born) = ([0.0; 3], -1e4));
            // The largest plate moves over the others, which stand still.
            let big = (0..s.plates.len()).max_by_key(|&p| s.cells_of(p).len()).unwrap();
            let mid = s.cells_of(big).iter().fold(V3::ZERO, |m, &c| m + s.g.pos[c as usize]).norm();
            let axis = mid.cross(v3(0.3, 0.5, 0.8)).norm() * (speed / R_EARTH);
            s.plates[big].w = [axis.x as f64, axis.y as f64, axis.z as f64];
            s.absorb_and_suture();
            s.plates.len()
        };
        assert_eq!(left(7.0), 2, "two continents that close as fast as Africa and Eurasia");
        assert_eq!(left(1.0), 1, "two continents that have all but stopped");
    }

    /// Strips of plate tear off behind trenches where the ground is hot and weak, not where it is cold and thick. They never did, so small plates were few.
    #[test]
    fn strips_tear_off_behind_trenches_where_the_ground_is_hot() {
        // Planets made this way soon weld into one plate, so they are taken while they have many.
        let torn: Vec<[usize; 4]> = [1, 2, 3, 4, 5, 6].into_par_iter().map(|seed| {
            let mut s = Sim::new(Params { level: 5, seed, impact_flux: 0.0, known_impacts: false, t_start: -700.0, tp0: 1400.0, crust0: 1.0, finish: false, ..Default::default() });
            (0..10).for_each(|_| s.step());
            // Every trench gets a slab of full length.
            (0..s.g.n).for_each(|i| s.col[i].slab = if s.btype[i] == B_TRENCH && s.overriding[i] { 660.0 } else { 0.0 });
            s.forces();
            let trench: Vec<u32> = (0..s.g.n as u32).filter(|&i| s.pulls(i as usize, 300.0)).collect();
            let mut count = |lith: f32, weak: f32| {
                s.col.iter_mut().for_each(|c| (c.hc, c.lith, c.weak) = (35.0, lith, weak));
                let stren: Vec<f32> = (0..s.g.n).map(|i| s.strength(i)).collect();
                trench.iter().filter_map(|&i| s.strip(&stren, i, 1500.0)).inspect(|x| assert!(x.kind == Crack::Strip && x.crack.len() > 3 && x.margin.is_empty())).count()
            };
            [count(60.0, 0.8), count(110.0, 0.4), count(200.0, 0.0), trench.len()]
        }).collect();
        println!("strips that tear off where it is hot, as usual and cold, and trench cells tried: {torn:?}");
        let [hot, usual, cold, all] = [0, 1, 2, 3].map(|k| torn.iter().map(|t| t[k]).sum::<usize>());
        assert!(all > 200 && hot * 20 > all && usual * 5 < hot && cold == 0, "of {all} places {hot} tear where the ground is hot, {usual} where it is as usual and {cold} where it is cold");
    }

    /// Quiet coasts once turned into trenches 17 to 19 times in 100 Myr, and each one cut a plate in two. Earth has
    /// not seen it once in 66 Myr. Where a trench is at work beside them they do go under, or the sea floor there grows too old.
    #[test]
    fn quiet_coasts_seldom_sink_unless_a_trench_runs_on_along_them() {
        let all: Vec<[f32; 4]> = [1, 2, 3, 4].into_par_iter().map(|seed| {
            // With the mantle of a newborn planet, 1570 °C, slabs were too weak to pull, and hardly a plate moved.
            let mut s = Sim::new(Params { level: 4, seed, impact_flux: 0.0, known_impacts: false, t_start: -700.0, tp0: 1400.0, crust0: 1.0, ..Default::default() });
            while s.t < -400.0 {
                s.step();
            }
            let (from, old, start) = (s.t, s.events.len(), s.stats.len());
            while s.t < 0.0 {
                s.step();
            }
            let new = |w| s.events[old..].iter().filter(|e| e.kind == EventKind::Subduction && e.text.contains(w)).count() as f32 / (s.t - from) as f32 * 100.0;
            let age = s.stats[start..].iter().map(|k| k.seafloor_age).sum::<f32>() / (s.stats.len() - start) as f32;
            [new("quiet coast"), new("open ocean"), new("spreads"), age]
        }).collect();
        let [coast, ocean, runs, age] = [0, 1, 2, 3].map(|k| all.iter().map(|a| a[k]).sum::<f32>() / 4.0);
        // One planet has 2.4 to 5.8 and four of them still differ by chance, so a mean only counts as too high when it is by more than twice its error.
        let error = (all.iter().map(|a| (a[0] - coast).powi(2)).sum::<f32>() / 3.0 / 4.0).sqrt();
        println!("new trenches in 100 Myr, coast, ocean and beside an old one, and age of the sea floor: {all:.1?}, mean {coast:.1} +- {error:.1}, {ocean:.1}, {runs:.1} and {age:.0}");
        assert!(coast - 2.0 * error < 4.5 && coast < 6.0 && ocean > 0.5, "in 100 Myr {coast:.1} coasts sank and {ocean:.1} trenches began in the open ocean");
        // Single planets have 3.5 to 14.5.
        assert!((2.0..18.0).contains(&runs), "trenches ran on through seafloor beside them {runs:.1} times in 100 Myr");
    }
}
