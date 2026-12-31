//! Moving plates. Each plate keeps its columns on its own raster, which only ever rotates, so
//! geology is never smeared by repeated interpolation. Every step the world grid is rebuilt by
//! asking the plates what lies over each point:
//!   nobody       -> divergence: new seafloor, or stretched continental margin
//!   one plate    -> interior
//!   two or more  -> convergence: polarity decides which plate goes down
use super::*;

/// Why a cell came to be uncovered.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Gap {
    /// Plates part and new seafloor forms.
    Ridge,
    /// A continent is pulled apart.
    Rift,
    /// Rounding between grids; no real opening.
    Hole,
}


impl Sim {
    /// Does plate `a` (column ca) override plate `b` (column cb)?
    #[inline(always)]
    pub(crate) fn beats(over: &[bool], np: usize, a: usize, ca: &Col, b: usize, cb: &Col) -> bool {
        match (ca.cont(), cb.cont()) {
            (true, false) => true,
            (false, true) => false,
            _ => over[a * np + b],
        }
    }

    pub(crate) fn remap(&mut self) {
        let g = self.g.clone();
        let t = self.t as f32;
        for p in &mut self.plates {
            let dt = self.dt as f64;
            p.q = Quat::from_rotvec([p.w[0] * dt, p.w[1] * dt, p.w[2] * dt]).mul(p.q);
            p.m = p.q.mat();
        }
        let np = self.plates.len();
        // 1. Claims. Boundaries move less than one cell per step, so only plates that owned
        //    this cell or a neighbour can be here now.
        let (plates, old, over) = (&self.plates, &self.own, &self.over);
        let (mut claim, seen_at): (Vec<u16>, Vec<u32>) = (0..g.n)
            .into_par_iter()
            .with_min_len(512)
            .map(|i| {
                let mut cand = [NOPLATE; 7];
                cand[0] = old[i];
                let mut nc = 1;
                for &j in g.nb(i) {
                    let o = old[j as usize];
                    if !cand[..nc].contains(&o) {
                        cand[nc] = o;
                        nc += 1;
                    }
                }
                let mut best: Option<(usize, &Col, u32)> = None;
                for &c in &cand[..nc] {
                    let c = c as usize;
                    let y = g.nearest(plates[c].m.tmul(g.pos[i]));
                    if let Some(cc) = plates[c].get(y) {
                        best = match best {
                            Some((b, cb, yb)) if !Sim::beats(over, np, c, cc, b, cb) => Some((b, cb, yb)),
                            _ => Some((c, cc, y)),
                        };
                    }
                }
                best.map_or((NOPLATE, NONE), |b| (b.0 as u16, b.2))
            })
            .unzip();
        // Slots visible from above need no burial check in step 3.
        let mut visible: Vec<Vec<bool>> = self.plates.iter().map(|p| vec![false; p.cols.len()]).collect();
        for (&o, &y) in claim.iter().zip(&seen_at) {
            if o != NOPLATE {
                let p = &self.plates[o as usize];
                visible[o as usize][p.idx[y as usize] as usize] = true;
            }
        }

        // 2. Gaps.
        self.area_new = 0.0;
        let mut gaps: Vec<usize> = (0..g.n).filter(|&i| claim[i] == NOPLATE).collect();
        let ho_new = crust::oceanic_thickness(self.mantle.tp);
        for _pass in 0..40 {
            if gaps.is_empty() {
                break;
            }
            let mut fills = vec![];
            for &i in &gaps {
                if let Some(f) = self.fill_gap(i, &claim, ho_new, t) {
                    fills.push((i, f));
                }
            }
            let mut done = Vec::with_capacity(fills.len());
            for (i, (p, c, gap)) in fills {
                self.place(i, p, c, gap, &claim);
                done.push((i, p as u16));
            }
            done.iter().for_each(|&(i, p)| claim[i] = p);
            gaps.retain(|&i| claim[i] == NOPLATE);
        }
        self.own = claim;

        // 3. Columns carried entirely beneath another plate are consumed.
        let own = &self.own;
        let eaten: Vec<Vec<(u32, u32)>> = self
            .plates
            .par_iter()
            .enumerate()
            .map(|(k, p)| {
                let (seen, k) = (&visible[k], k as u16);
                p.loc
                    .iter()
                    .enumerate()
                    .filter(|(s, _)| !seen.get(*s).copied().unwrap_or(true))
                    .filter_map(|(_, &l)| {
                        let i = g.nearest(p.m.mul(g.pos[l as usize]));
                        (own[i as usize] != k && !g.nb(i as usize).iter().any(|&j| own[j as usize] == k)).then_some((l, i))
                    })
                    .collect()
            })
            .collect();
        self.area_sub = 0.0;
        for (k, list) in eaten.into_iter().enumerate() {
            for (l, i) in list {
                let c = *self.plates[k].get(l).unwrap();
                self.plates[k].remove(l);
                self.consume(c, g.area[l as usize], i as usize);
            }
        }
        self.look(&seen_at);
    }

    /// Rebuild the interpolated world view of the plates' columns.
    pub(crate) fn refresh_view(&mut self) {
        self.look(&[]);
    }
    /// The same, given the cells of their own plates that the cells of the world lie nearest to, as far as they are known.
    fn look(&mut self, seen_at: &[u32]) {
        let g = &*self.g;
        let (plates, own) = (&self.plates, &self.own);
        self.col.par_iter_mut().zip(&mut self.blur).with_min_len(512).enumerate().for_each(|(i, (out, blur))| {
            let p = &plates[own[i] as usize];
            let q = p.m.tmul(g.pos[i]);
            let (id, w) = g.bary_from(q, seen_at.get(i).copied().filter(|&y| y != NONE).unwrap_or_else(|| g.nearest(q)));
            let mut cs: [(&Col, f32); 3] = [(&EMPTY, 0.0); 3];
            let mut n = 0;
            for k in 0..3 {
                if let Some(c) = p.get(id[k]) {
                    cs[n] = (c, w[k].max(1e-4));
                    n += 1;
                }
            }
            if n > 0 {
                *out = Col::mix(&cs[..n]);
            }
            let ring = g.dist[i][..g.nn[i] as usize].iter().map(|d| d * d).sum::<f32>() / g.nn[i] as f32;
            *blur = (0..3).map(|k| w[k] * (g.pos[id[k] as usize] - q).len().powi(2)).sum::<f32>() * R_EARTH * R_EARTH / ring;
        });
        self.vel.par_iter_mut().with_min_len(512).enumerate().for_each(|(i, v)| {
            *v = plates[own[i] as usize].vel(g.pos[i]);
        });
        self.refresh_feet();
    }

    /// Put a new column under uncovered cell `i` and account for where its rock came from.
    fn place(&mut self, i: usize, p: usize, mut c: Col, gap: Gap, claim: &[u16]) {
        let g = self.g.clone();
        if gap != Gap::Hole {
            self.area_new += g.area[i];
        }
        let y = g.nearest(self.plates[p].m.tmul(g.pos[i]));
        if self.plates[p].get(y).is_some() {
            return;
        }
        let area = g.area[y as usize];
        if gap != Gap::Hole {
            c.sway = self.sway_beside(p, y);
        }
        match gap {
            Gap::Hole => {
                // The plate has stretched a little: its neighbouring columns share what they have.
                let nb: Vec<u32> = g.nb(y as usize).iter().copied().filter(|&j| self.plates[p].get(j).is_some()).collect();
                if nb.is_empty() {
                    (c.hc, c.sed) = (0.0, 0.0);
                    self.books.from_mantle(books::BASALT, (c.ho * area) as f64);
                } else {
                    for h in ROCK {
                        let have: f32 = nb.iter().map(|&j| *h(self.plates[p].get_mut(j).unwrap()) * g.area[j as usize]).sum();
                        let f = have / (have + *h(&mut c) * area).max(1e-9);
                        nb.iter().for_each(|&j| *h(self.plates[p].get_mut(j).unwrap()) *= f);
                        *h(&mut c) *= f;
                    }
                }
            }
            Gap::Ridge => self.books.from_mantle(books::BASALT, (c.ho * area) as f64),
            Gap::Rift => {
                // The opening is filled by thinning the crust on both sides. The deltas take this
                // off the neighbours, off each in proportion to the crust it has; enter the new column here.
                self.books.from_mantle(books::FELSIC, (c.hc * area) as f64);
                self.books.from_mantle(books::BASALT, (c.ho * area) as f64);
                let nb: Vec<usize> = g.nb(i).iter().map(|&j| j as usize).filter(|&j| claim[j] != NOPLATE).collect();
                let held = |j: usize| {
                    let p = &self.plates[claim[j] as usize];
                    p.get(g.nearest(p.m.tmul(g.pos[j]))).map_or(0.0, |c| c.hc).max(1e-3)
                };
                let has: Vec<f32> = nb.iter().map(|&j| held(j)).collect();
                let part = c.hc * area / nb.iter().zip(&has).map(|(&j, h)| g.area[j] * h).sum::<f32>();
                for (&j, h) in nb.iter().zip(has) {
                    self.d[j].hc -= part * h;
                    self.d[j].thin += 0.35;
                    self.d[j].weak += 0.5;
                    self.d[j].therm = 1.0;
                }
            }
        }
        self.plates[p].insert(y, c);
    }

    /// Decide what fills an uncovered cell.
    fn fill_gap(&mut self, i: usize, claim: &[u16], ho_new: f32, t: f32) -> Option<(usize, Col, Gap)> {
        let g = self.g.clone();
        let x = g.pos[i];
        // Neighbouring plates and the mean direction towards each.
        let mut ps: Vec<(u16, u32, V3)> = vec![];
        for (k, &j) in g.nb(i).iter().enumerate() {
            let o = claim[j as usize];
            if o == NOPLATE {
                continue;
            }
            match ps.iter_mut().find(|e| e.0 == o) {
                Some(e) => {
                    e.1 += 1;
                    e.2 += g.dir[i][k];
                }
                None => ps.push((o, 1, g.dir[i][k])),
            }
        }
        if ps.is_empty() {
            return None;
        }
        ps.sort_by_key(|e| std::cmp::Reverse(e.1));
        let mean = |p: usize| -> Col {
            let mut cs: Vec<(&Col, f32)> = vec![];
            let y = g.nearest(self.plates[p].m.tmul(x));
            for &j in g.nb(y as usize) {
                if let Some(c) = self.plates[p].get(j) {
                    cs.push((c, 1.0));
                }
            }
            if cs.is_empty() {
                Col { ho: ho_new, lith: 20.0, t_sea: t, t_crust: t, t_therm: t, ..Default::default() }
            } else {
                Col::mix(&cs)
            }
        };
        let a = ps[0].0 as usize;
        if ps.len() == 1 {
            return Some((a, mean(a), Gap::Hole));
        }
        let b = ps[1].0 as usize;
        let open = (self.plates[a].vel(x) - self.plates[b].vel(x)).dot((ps[0].2 - ps[1].2).norm());
        if open < 1.0 {
            return Some((a, mean(a), Gap::Hole));
        }
        let pick = if ps[0].1 == ps[1].1 && self.rng.f() < 0.5 { b } else { a };
        let (ca, cb) = (mean(a), mean(b));
        let hm = 0.5 * (ca.hc + cb.hc);
        if ca.hc > 17.0 && cb.hc > 17.0 {
            // Crust thins by half over 240 km of margin, in more steps on finer grids.
            let share = hm * 0.5f32.powf(g.dx / 240.0);
            let c = Col {
                hc: share,
                ho: 0.4 * ho_new,
                lith: 35.0,
                depl: 0.5 * (ca.depl + cb.depl) * 0.6,
                t_sea: t,
                t_crust: 0.5 * (ca.t_crust + cb.t_crust),
                t_therm: t,
                weak: 1.0,
                volc: 0.3,
                ..Default::default()
            };
            return Some((pick, c, Gap::Rift));
        }
        let ho = ho_new * self.rng.range(0.93, 1.07);
        let c = Col {
            ho,
            lith: 8.0,
            t_sea: t,
            t_crust: t,
            t_therm: t,
            volc: 0.2,
            ..Default::default()
        };
        Some((pick, c, Gap::Ridge))
    }

    /// A column went down beneath world cell `i`.
    pub(super) fn consume(&mut self, c: Col, area: f32, i: usize) {
        let own = self.own[i];
        // The whole column leaves the surface; what is scraped off returns through the deltas.
        for (k, h) in [(books::FELSIC, c.hc), (books::BASALT, c.ho), (books::SEDIMENT, c.sed)] {
            self.books.from_mantle(k, -((h * area) as f64));
        }
        if c.cont() {
            // Continental collision: buoyant crust is not lost, it stacks up around the suture.
            // A little lower crust founders with the slab.
            let v = (c.hc * 0.94 + c.sed * books::LITHIFY) * area;
            self.books.flow(Flow::Collisions, -0.06 * c.hc * area);
            self.spread(i, 420.0, v, |s, j| {
                let k = &s.col[j];
                if k.cont() { sat((72.0 - k.hc) / 40.0) + 0.02 } else { 0.0 }
            }, |d, h| {
                d.hc += h;
                d.therm += (h * 0.4).min(1.0);
                d.strain += h * 0.25;
                d.weak += h * 0.05;
            });
            return;
        }
        self.area_sub += area;
        self.mantle.add_slab(&self.cg, self.g.pos[i], area, c.lith, c.ho);
        // Island arcs, plateaus and trench sediment are scraped off onto the overriding plate.
        let (arc, sed) = (0.85 * c.hc, 0.5 * c.sed * books::LITHIFY);
        let v = (arc + sed) * area;
        self.books.flow(Flow::Slivers, -0.15 * c.hc * area);
        self.books.flow(Flow::SunkMud, -sed * area);
        if v > 0.0 {
            self.spread(i, 260.0, v, |s, j| if s.own[j] == own { 1.0 } else { 0.0 }, |d, h| {
                d.hc += h;
                d.therm += (h * 0.3).min(1.0);
                d.strain += h * 0.1;
            });
        }
    }

    /// Distribute `vol` km^3 around cell `i`, weighted by `w`, calling `f(delta, thickness_km)`.
    pub(crate) fn spread(
        &mut self, i: usize, r_km: f32, vol: f32,
        w: impl Fn(&Sim, usize) -> f32, f: impl Fn(&mut Delta, f32),
    ) {
        let cells = self.g.disc(self.g.pos[i], r_km.max(self.g.dx * 1.2));
        self.spread_over(cells, i, r_km, vol, w, f);
    }
    /// The same, given the cells around with their distances.
    pub(crate) fn spread_over(
        &mut self, mut cells: Vec<(u32, f32)>, i: usize, r_km: f32, vol: f32,
        w: impl Fn(&Sim, usize) -> f32, f: impl Fn(&mut Delta, f32),
    ) {
        let g = self.g.clone();
        let mut s = 0.0;
        for (j, d) in cells.iter_mut() {
            let k = w(self, *j as usize) * (1.0 - 0.8 * *d / r_km.max(g.dx * 1.2));
            *d = k;
            s += k * g.area[*j as usize];
        }
        if s <= 0.0 {
            f(&mut self.d[i], vol / g.area[i]);
            return;
        }
        for (j, k) in cells {
            if k > 0.0 {
                f(&mut self.d[j as usize], vol * k / s);
            }
        }
    }

    /// Classify plate boundaries, grow slabs, and update subduction polarity.
    pub(crate) fn boundaries(&mut self) {
        let g = self.g.clone();
        let (own, col, plates, over, np) = (&self.own, &self.col, &self.plates, &self.over, self.plates.len());
        let dt = self.dt;
        let fades = (-dt / 12.0).exp() - 1.0;
        let r: Vec<(u8, f32, bool, f32)> = (0..g.n)
            .into_par_iter()
            .with_min_len(512)
            .map(|i| {
                let a = own[i];
                let slab = col[i].slab;
                let (mut c, mut sh, mut len, mut ov, mut cc) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
                let mut nb_slab = 0.0f32;
                for (k, &j) in g.nb(i).iter().enumerate() {
                    let j = j as usize;
                    if own[j] == a {
                        nb_slab = nb_slab.max(col[j].slab);
                        continue;
                    }
                    let v = plates[a as usize].vel(g.pos[i]) - plates[own[j] as usize].vel(g.pos[i]);
                    let (n, l) = (g.dir[i][k], g.elen[i][k]);
                    let vn = v.dot(n);
                    c += vn * l;
                    sh += (v - n * vn).len() * l;
                    len += l;
                    if Sim::beats(over, np, a as usize, &col[i], own[j] as usize, &col[j]) {
                        ov += l;
                    }
                    if col[i].cont() && col[j].cont() {
                        cc += l;
                    }
                }
                let decay = slab * fades;
                if len == 0.0 {
                    return (B_NONE, 0.0, false, decay);
                }
                let (c, sh) = (c / len, sh / len);
                let ov = ov > 0.5 * len;
                if c > 2.0f32.max(0.25 * sh) {
                    if cc > 0.5 * len {
                        return (B_COLLISION, c, ov, decay);
                    }
                    let ds = if ov { (slab.max(nb_slab * 0.95) + c * dt).min(700.0) - slab } else { decay };
                    (B_TRENCH, c, ov, ds)
                } else if c < -2.0f32.max(0.25 * sh) {
                    (B_RIDGE, c, ov, decay)
                } else {
                    (B_TRANSFORM, c, ov, decay)
                }
            })
            .collect();
        for (i, (b, c, o, s)) in r.into_iter().enumerate() {
            self.btype[i] = b;
            self.conv[i] = c;
            self.overriding[i] = o;
            self.d[i].slab += s;
        }
        self.rebuild_polarity();
    }

    /// Which plate of each pair overrides. An established slab fixes polarity; otherwise the
    /// younger, more buoyant side overrides.
    pub(crate) fn rebuild_polarity(&mut self) {
        let g = self.g.clone();
        let np = self.plates.len();
        // Per ordered pair (a facing b): slab length, lithosphere load, contact cells.
        let mut acc = vec![[0f32; 3]; np * np];
        for i in 0..g.n {
            let a = self.own[i] as usize;
            let mut last = usize::MAX;
            for &j in g.nb(i) {
                let b = self.own[j as usize] as usize;
                if b != a && b != last {
                    last = b;
                    let c = &self.col[i];
                    let e = &mut acc[a * np + b];
                    e[0] += c.slab;
                    e[1] += if c.cont() { 0.0 } else { c.lith };
                    e[2] += 1.0;
                }
            }
        }
        let mut pol = HashMap::new();
        self.over = vec![false; np * np];
        for a in 0..np {
            for b in a + 1..np {
                let (x, y) = (acc[a * np + b], acc[b * np + a]);
                let (ia, ib) = (self.plates[a].id, self.plates[b].id);
                let key = (ia.min(ib), ia.max(ib));
                let old = self.polarity.get(&key).map(|&v| if ia < ib { v } else { !v });
                let a_over = if x[2] == 0.0 || y[2] == 0.0 {
                    old.unwrap_or(ia < ib)
                } else {
                    let (sa, sb) = (x[0] / x[2], y[0] / y[2]);
                    if (sa - sb).abs() > 25.0 {
                        sa > sb
                    } else {
                        old.unwrap_or(x[1] / x[2] < y[1] / y[2])
                    }
                };
                if x[2] > 0.0 {
                    pol.insert(key, if ia < ib { a_over } else { !a_over });
                }
                self.over[a * np + b] = a_over;
                self.over[b * np + a] = !a_over;
            }
        }
        self.polarity = pol;
    }

    /// Prepare the deltas to be read by the plates' rotated rasters so that every tonne arrives exactly
    /// once: conservative remapping, as climate models use between grids (Jones 1999).
    ///
    /// Each column reads a weighted mean of the cells around it, see `apply`. Added up, a cell may be
    /// read a little more or less than its own area, much more at plate edges, where hidden columns
    /// read it too. Dividing its rock by the total of those readings makes the transfer exact.
    ///
    /// Sediment does not cross the coast: what settles on land goes to columns on land, what settles in the sea to the sea floor.
    /// Returns the cells for which that is not possible, because hardly any column on their side reads them.
    fn share_out(&mut self) -> Vec<bool> {
        let g = self.g.clone();
        let (own, sea, plates, feet) = (&self.own, &self.sea, &self.plates, &self.feet);
        // Areas for which each cell is read, given the weight that a column with this home puts on it.
        let readings = |of: &(dyn Fn(usize, &dig::Foot, usize) -> [[f32; 3]; 2] + Sync)| -> Vec<[f64; 2]> {
            // Each thread sums on a sheet as wide as the planet, and hands in and wipes only the cells it wrote on: most plates are small.
            let parts: Vec<Vec<(u32, [f64; 2])>> = plates.par_iter().zip(feet).enumerate().map_init(|| vec![[0f64; 2]; g.n], |sum, (k, (p, f))| {
                let mut read = Vec::with_capacity(p.loc.len() + p.loc.len() / 4);
                for (&l, foot) in p.loc.iter().zip(f) {
                    let Some(home) = dig::home(own, k as u16, foot) else { continue };
                    let (w, a) = (of(k, foot, home), g.area[l as usize]);
                    for q in 0..3 {
                        let x = &mut sum[foot.0[q] as usize];
                        let was = *x;
                        *x = [was[0] + (w[0][q] * a) as f64, was[1] + (w[1][q] * a) as f64];
                        if was == [0.0; 2] && *x != was {
                            read.push((foot.0[q], [0.0; 2]));
                        }
                    }
                }
                read.iter_mut().for_each(|(i, x)| *x = std::mem::take(&mut sum[*i as usize]));
                read
            }).collect();
            let mut all = vec![[0f64; 2]; g.n];
            for &(i, y) in parts.iter().flatten() {
                let x = &mut all[i as usize];
                *x = [x[0] + y[0], x[1] + y[1]];
            }
            all
        };
        // Weights of the cells of plate `k` that pass `may`, adding up to one.
        let part = |k: usize, foot: &dig::Foot, may: &dyn Fn(usize) -> bool| -> [f32; 3] {
            let w: [f32; 3] = std::array::from_fn(|q| if own[foot.0[q] as usize] == k as u16 && may(foot.0[q] as usize) { foot.1[q] } else { 0.0 });
            let all: f32 = w.iter().sum();
            if all > 1e-3 { w.map(|w| w / all) } else { [0.0; 3] }
        };
        let both = readings(&|k, foot, home| [part(k, foot, &|_| true), std::array::from_fn(|q| {
            let i = foot.0[q] as usize;
            if own[i] == k as u16 && sea[i] == sea[home] { foot.1[q] } else { 0.0 }
        })]);
        let open: Vec<bool> = (0..g.n).map(|i| both[i][1] < 0.25 * g.area[i] as f64).collect();
        let settled: Vec<f64> = readings(&|k, foot, home| [part(k, foot, &|i| open[i] || sea[i] == sea[home]), [0.0; 3]]).iter().map(|x| x[0]).collect();
        let read: Vec<f64> = both.iter().map(|x| x[0]).collect();
        // A cell that hardly anyone reads passes its rock to neighbours that are read.
        let share = |i: usize| read[i] / g.area[i] as f64;
        for i in (0..g.n).filter(|&i| share(i) < 0.25) {
            let nb: Vec<usize> = g.nb(i).iter().map(|&j| j as usize).filter(|&j| share(j) >= 0.25).collect();
            let same: Vec<usize> = nb.iter().copied().filter(|&j| own[j] == own[i]).collect();
            let to = if same.is_empty() { nb } else { same };
            if to.is_empty() {
                continue;
            }
            let d = &mut self.d[i];
            let give = [&mut d.hc, &mut d.juv, &mut d.ho, &mut d.sed].map(|x| std::mem::take(x) * g.area[i] / to.len() as f32);
            let grit = std::mem::take(&mut d.grit) * g.area[i] / to.len() as f32;
            for j in to {
                let d = &mut self.d[j];
                d.grit += (grit + give[3] * (self.col[i].sand - self.col[j].sand)) / g.area[j];
                for (x, v) in [&mut d.hc, &mut d.juv, &mut d.ho, &mut d.sed].into_iter().zip(give) {
                    *x += v / g.area[j];
                }
            }
        }
        self.d.par_iter_mut().with_min_len(2048).enumerate().for_each(|(i, d)| {
            if read[i] > 0.0 {
                let f = (g.area[i] as f64 / read[i]) as f32;
                (d.hc, d.juv, d.ho) = (d.hc * f, d.juv * f, d.ho * f);
            }
            if settled[i] > 0.0 {
                let f = (g.area[i] as f64 / settled[i]) as f32;
                (d.sed, d.grit) = (d.sed * f, d.grit * f);
            }
        });
        open
    }

    /// Pull this step's changes back onto the plate rasters and age the lithosphere.
    pub(crate) fn apply(&mut self) {
        let g = self.g.clone();
        let sand = self.sand_due();
        // Each column pays for the wear itself. Only what else comes and goes is shared out.
        let (dug, toll) = (std::mem::take(&mut self.dug), std::mem::take(&mut self.toll));
        self.d.par_iter_mut().with_min_len(1024).zip(&self.col).zip(&dug).for_each(|((d, c), x)| {
            (d.sed, d.hc, d.ho) = (d.sed + x.sed, d.hc + x.hc, d.ho + x.ho);
            d.grit += x.sed * (x.sand - c.sand);
        });
        let open = self.share_out();
        // The sand in it, km. What leaves does so with the share that the ground has on the map, which need not be that of each column.
        let grit: Vec<f32> = self.d.par_iter().with_min_len(1024).zip(&self.col).map(|(d, c)| d.sed * c.sand + d.grit).collect();
        let (own, d, dt, t, tp) = (&self.own, &self.d, self.dt, self.t as f32, self.mantle.tp);
        let phi_new = crust::depletion(tp);
        let (lith_max, fades) = (crust::ocean_lith_max(tp), crust::Fades::new(dt));
        // How long the ground remembers water, for the map: 1.5 times as long as a picture stands for, up to 15 Myr.
        let memory = 1.5 * self.snap_every().min(10.0);
        let (sea, lake, feet, keep) = (&self.sea, &self.lake, &self.feet, (-dt / memory).exp());
        // Per plate: sediment asked for beyond what was there and the sand there was, km^3, and columns that ran out of rock or
        // cannot hold their sand.
        let ran_out: Vec<([f64; 2], Vec<(u32, [f32; 4])>)> = self.plates.par_iter_mut().enumerate().map(|(k, p)| {
            let toll = toll.get(k);
            assert_eq!(feet[k].len(), p.loc.len(), "columns came or went since `refresh_feet`");
            let k = k as u16;
            p.loc.par_iter().zip(p.cols.par_iter_mut()).zip(&feet[k as usize]).enumerate().map(|(slot, ((&l, c), foot))| {
                let pays = toll.map_or([0.0; 3], |t| t[slot]);
                let mut sums = [0.0, (c.sed * c.sand * g.area[l as usize]) as f64];
                let mut owed = [0f32; 4];
                let (id, w) = foot;
                let mut e = Delta::default();
                // Weights of its cells, of those whose sediment it takes, and that sediment and its sand.
                let (mut s, mut side, mut sed, mut sand) = (0.0, 0.0, 0.0, 0.0);
                let home = dig::home(own, k, foot);
                for q in 0..3 {
                    let i = id[q] as usize;
                    if own[i] == k {
                        e.axpy(&d[i], w[q]);
                        s += w[q];
                        if open[i] || home.is_some_and(|h| sea[h] == sea[i]) {
                            (side, sed, sand) = (side + w[q], sed + d[i].sed * w[q], sand + grit[i] * w[q]);
                        }
                    }
                }
                if s > 1e-3 {
                    let f = 1.0 / s;
                    let (sed, sand) = (sed / side - pays[0], sand / side - pays[0] * c.sand);
                    let (dh, juv) = (e.hc * f - pays[1], (e.juv * f).max(0.0));
                    if juv > 0.0 {
                        let w = juv / (c.hc.max(0.0) + juv);
                        c.t_crust += (t - c.t_crust) * w;
                        c.depl += (phi_new - c.depl) * w;
                    } else if dh > 0.0 && c.hc < CONT {
                        c.depl += (0.3 - c.depl) * dh / (c.hc + dh);
                    }
                    // Where the sediment runs out, erosion has cut into the rock beneath.
                    let lack = (-(c.sed + sed)).max(0.0);
                    let cut = (lack * books::LITHIFY).min((c.hc + dh).max(0.0));
                    sums[0] = (cut * g.area[l as usize]) as f64;
                    let (hc, ho) = (c.hc + dh - cut, c.ho + e.ho * f - pays[2]);
                    let sand = c.sed * c.sand + sand;
                    c.hc = hc.max(0.0);
                    c.ho = ho.max(0.0);
                    c.sed = (c.sed + sed).max(0.0);
                    let fits = sand.clamp(0.0, c.sed);
                    if c.sed > 0.0 {
                        c.sand = fits / c.sed;
                    }
                    let more = lack - cut / books::LITHIFY;
                    // Sediment that the neighbours give brings its own sand.
                    owed = [(-hc).max(0.0), (-ho).max(0.0), more, sand - fits + more * c.sand];
                    c.lith = (c.lith * (-e.thin * f).exp()).max(8.0);
                    c.weak = sat(c.weak + e.weak * f);
                    c.slab = (c.slab + e.slab * f).max(0.0);
                    c.volc += e.volc * f;
                    c.imp = sat(c.imp + e.imp * f);
                    c.dent += e.dent * f;
                    c.cut = (c.cut + e.cut * f).max(0.0);
                    c.gape = sat(c.gape + e.gape * f);
                    c.scour = (c.scour + e.scour * f).max(0.0);
                    c.strain = sat(c.strain + e.strain * f);
                    c.t_therm += (t - c.t_therm) * sat(e.therm * f);
                    let mut now = [0f32; 3];
                    for q in (0..3).filter(|&q| own[id[q] as usize] == k) {
                        let j = id[q] as usize;
                        let deep = if sea[j] || lake[j] < 0.004 { 0.0 } else { lake[j] };
                        now[0] += if sea[j] { w[q] * f } else { 0.0 };
                        now[1] += if deep > 0.0 { w[q] * f } else { 0.0 };
                        now[2] += deep * w[q] * f;
                    }
                    let new = 1.0 - keep;
                    c.known = c.known * keep + new;
                    c.under_sea = c.under_sea * keep + new * now[0];
                    c.under_lake = c.under_lake * keep + new * now[1];
                    c.lake_sum = c.lake_sum * keep + new * now[2];
                }
                crust::evolve(c, dt, lith_max, &fades);
                (sums, l, owed)
            }).fold_chunks(PORTION, Default::default, |mut a: ([f64; 2], Vec<_>), (sums, l, owed)| {
                a.0.iter_mut().zip(sums).for_each(|(a, b)| *a += b);
                if owed.iter().any(|h| h.abs() > 1e-7) {
                    a.1.push((l, owed));
                }
                a
            }).collect::<Vec<_>>().into_iter().fold(Default::default(), |mut a: ([f64; 2], Vec<_>), b| {
                a.0.iter_mut().zip(b.0).for_each(|(a, b)| *a += b);
                a.1.extend(b.1);
                a
            })
        }).collect();
        // Whoever was asked for more than they had borrows the rest from their neighbours.
        for (p, (_, list)) in ran_out.iter().enumerate() {
            for &(l, owed) in list {
                for k in 0..3 {
                    if owed[k] > 0.0 {
                        self.settle(p, l, k, -((owed[k] * g.area[l as usize]) as f64));
                    }
                }
                if owed[3] != 0.0 {
                    self.settle_sand(p, l, (owed[3] * g.area[l as usize]) as f64);
                }
            }
        }
        let short: f64 = ran_out.iter().map(|r| r.0[0]).sum();
        self.books.due[books::FELSIC] -= short * RHO[books::FELSIC];
        self.books.due[books::SEDIMENT] += short * RHO[books::FELSIC];
        self.reconcile();
        // What little is still off: rounding, and what no neighbour could take.
        let due = sand + ran_out.iter().map(|r| r.0[1]).sum::<f64>();
        let have = self.sand();
        if have > due {
            let f = (due / have).max(0.5) as f32;
            self.plates.par_iter_mut().for_each(|p| p.cols.par_iter_mut().with_min_len(2048).for_each(|c| c.sand *= f));
        } else {
            // More sand takes the place of mud, so ground that is all sand already gets none.
            let all: f64 = self.plates.par_iter().map(|p| p.loc.iter().zip(&p.cols).map(|(&l, c)| (c.sed * g.area[l as usize]) as f64).sum::<f64>()).collect::<Vec<_>>().iter().sum();
            let f = ((due - have) / (all - have).max(1.0)).min(0.5) as f32;
            self.plates.par_iter_mut().for_each(|p| p.cols.par_iter_mut().with_min_len(2048).for_each(|c| c.sand += (1.0 - c.sand) * f));
        }
    }
    /// Sand that this step's changes add, km^3.
    pub(crate) fn sand_due(&self) -> f64 {
        self.d.par_iter().with_min_len(2048).zip(&self.col).zip(&self.g.area).map(|((d, c), &a)| (d.sed * c.sand + d.grit) as f64 * a as f64).collect::<Vec<_>>().iter().sum()
    }
    /// All sand, km^3.
    pub(crate) fn sand(&self) -> f64 {
        self.plates.par_iter().map(|p| p.loc.iter().zip(&p.cols).map(|(&l, c)| (c.sand * c.sed * self.g.area[l as usize]) as f64).sum::<f64>()).collect::<Vec<_>>().iter().sum()
    }
}
static EMPTY: Col = Col {
    hc: 0., ho: 0., sed: 0., lith: 0., depl: 0., t_sea: 0., t_crust: 0., t_therm: 0.,
    weak: 0., slab: 0., volc: 0., imp: 0., strain: 0., dent: 0., known: 0., under_sea: 0., under_lake: 0., lake_sum: 0., cut: 0., gape: 0., scour: 0., sand: 0., sway: V3::ZERO,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Stretching a continent moves crust into the rift. It once added the rift's crust without
    /// recording it, and the volume correction then thinned every continent to compensate.
    /// Later all sides gave the same thickness, even one that had next to none.
    #[test]
    fn rifting_neither_makes_nor_loses_crust() {
        let mut s = Sim::new(Params { level: 4, impact_flux: 0.0, ..Default::default() });
        let g = s.g.clone();
        let i = g.nearest(v3(0.3, 0.2, 0.9).norm()) as usize;
        // Two plates of continental crust on either side of cell i, moving apart.
        let side = v3(1.0, 0.0, 0.0).tangent(g.pos[i]).norm();
        s.plates.truncate(0);
        for k in 0..2 {
            let p = s.new_plate();
            s.plates.push(p);
            s.plates[k].w = [0.0, if k == 0 { 0.01 } else { -0.01 }, 0.0];
        }
        let mut claim = vec![NOPLATE; g.n];
        for j in 0..g.n {
            let k = ((g.pos[j] - g.pos[i]).dot(side) < 0.0) as usize;
            if j != i {
                claim[j] = k as u16;
                s.plates[k].insert(j as u32, Col { hc: 36.0, lith: 120.0, ..Default::default() });
            }
        }
        let bare = g.nb(i)[0];
        s.plates[claim[bare as usize] as usize].get_mut(bare).unwrap().hc = 0.05;
        s.d.iter_mut().for_each(|d| *d = Delta::default());
        let before = s.books.clone();
        let (p, c, gap) = s.fill_gap(i, &claim, 7.0, 0.0).unwrap();
        s.place(i, p, c, gap, &claim);
        assert!(gap == Gap::Rift && c.hc > 5.0, "the rift is floored with stretched crust, got {} km", c.hc);
        let y = g.nearest(s.plates[p].m.tmul(g.pos[i])) as usize;
        let filled = (c.hc * g.area[y]) as f64;
        let taken: f64 = s.d.iter().zip(&g.area).map(|(d, a)| (d.hc * a) as f64).sum();
        assert!((filled + taken).abs() < 1e-3 * filled, "filled {filled}, taken {taken}");
        for &j in g.nb(i) {
            let (asked, has) = (-s.d[j as usize].hc, s.plates[claim[j as usize] as usize].get(j).unwrap().hc);
            assert!(asked < has, "a side with {has} km of crust is asked for {asked} km");
        }
        s.enter(None);
        let gain = s.books.due[books::FELSIC] - before.due[books::FELSIC];
        assert!(gain.abs() < 1e-3 * filled, "felsic crust changed by {gain} Gt");
        assert_eq!(c.sed, 0.0, "no sediment from nowhere");
    }

    /// Holes between grid cells were once patched with a copy of the crust next to them, and rock
    /// laid down beside a trench was also given to columns hidden under it.
    #[test]
    fn patches_and_plate_edges_conserve_rock() {
        let mut s = Sim::new(Params { level: 4, impact_flux: 0.0, ..Default::default() });
        for _ in 0..30 {
            s.step();
        }
        let g = s.g.clone();
        let total = |s: &Sim| s.mass().iter().sum::<f64>() + s.books.mantle;
        // Knock a hole in the thickest crust and patch it.
        let i = (0..g.n).max_by(|&a, &b| s.col[a].hc.total_cmp(&s.col[b].hc)).unwrap();
        let p = s.own[i] as usize;
        let y = g.nearest(s.plates[p].m.tmul(g.pos[i]));
        let c = *s.plates[p].get(y).unwrap();
        s.plates[p].remove(y);
        let before = total(&s);
        let claim = s.own.clone();
        s.place(i, p, c, Gap::Hole, &claim);
        let made = total(&s) - before;
        let size = (c.hc * g.area[y as usize]) as f64 * RHO[books::FELSIC];
        assert!(made.abs() < 1e-3 * size, "patching made {made:.3e} Gt of rock, the patch holds {size:.3e}");

        // Lay 1 km of sediment on every cell along a plate edge.
        s.refresh_view();
        s.d.iter_mut().for_each(|d| *d = Delta::default());
        let mut laid = 0.0;
        for i in 0..g.n {
            if g.nb(i).iter().any(|&j| s.own[j as usize] != s.own[i]) {
                s.d[i].sed = 1.0;
                laid += g.area[i] as f64 * RHO[books::SEDIMENT];
            }
        }
        s.books.due = s.mass();
        s.books.due[books::SEDIMENT] += laid;
        s.books.fixed = [0.0; 3];
        let due = s.books.due[books::SEDIMENT];
        s.apply();
        let error = s.books.fixed[books::SEDIMENT] * due / laid;
        assert!(error.abs() < 0.03, "{:.1}% too much sediment settled", error * 100.0);
    }
}
