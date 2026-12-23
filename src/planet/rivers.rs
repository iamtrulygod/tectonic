//! Rivers and lakes over one snapshot of the terrain.
//!
//! * Water: drainage by priority-flood (Barnes et al. 2014). Each cell shares its water among up to
//!   three lower neighbours in proportion to slope^4, so rivers gather in valleys and fan out over
//!   plains and deltas. A hollow holds a lake; if evaporation over its full extent would use up the
//!   inflow it stays closed (Garcia-Castellanos 2006), otherwise it spills and cuts a gorge through its rim.
//!   Both change where water goes, so the drainage is worked out again around each closed lake and
//!   gorge until nothing changes. Rivers then end in closed lakes and leave full ones, always downhill.
//! * Rock: rivers cut at K Q^m S and drop load at G r Qs / Q, the erosion-deposition law of Davy &
//!   Lague (2009) and Yuan et al. (2019). Where a loaded river meets a gentle slope the second term
//!   wins and a plain builds up until it is steep enough to carry the load across. Solved
//!   implicitly from mouths upstream, iterating on the load as Yuan et al. do.
use super::books::{RHO, SEDIMENT};
use super::*;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// Removing 1 km of crust lowers the surface only this much once the root rebounds.
pub(super) const REBOUND: f32 = 0.1303;
pub(super) const REBOUND_SED: f32 = 0.303;
/// Runoff at which G is defined, m/yr: today's mean over land.
const R0: f64 = 0.25;
/// Share of eroded rock carried in solution (about 4 of 21 Gt/yr today).
pub(super) const DISSOLVED: f64 = 0.17;
/// Lakes hundreds of kilometres long catch nearly all sediment that enters.
const LAKE_TRAP: f64 = 0.95;
const ITERATIONS: usize = 6;
/// Most times the drainage is worked out again. Each round settles the hollows inside those of the last.
const ROUNDS: usize = 8;
/// A closed lake keeps its size while the water that reaches it stays within this factor of what it was sized for.
const FITS: f32 = 1.01;
/// Depth of the gorge that a lake's overflow cuts through its rim, km. A valley is far narrower than a cell,
/// so it is cut long before the rim as a whole wears down; big rivers deepen theirs by 100-300 m per
/// Myr (assumed). Hollows shallower than this drain and leave a plain.
const GORGE: f32 = 0.1;

/// Width of the ground a river keeps moist, km, for a flow of 1 km^3/yr on a plain. It grows with the flow to the
/// power 0.4: about 27 km for the Nile and 150 km for the Amazon, wider than they are because small streams
/// are not resolved. Tuned so floodplains cover about 5-6% of the land; the SHIFT data set maps 6.6%.
const PLAIN: f32 = 4.5;
/// Slope of a valley's walls that leaves the river half as much plain (assumed). The Grand Canyon's is about 0.15.
const WALLED: f32 = 0.02;
/// Floods wet the plain for about half the year (assumed); after that it dries.
const WET_TIME: f32 = 0.5;

/// Flow above which a river cuts its bed, relative to its yearly mean. Rivers that cut fast do so 6-20% of the
/// time (Lague et al. 2005); with exponentially distributed daily flows, twice the mean gives 14%.
const FLOOD: f32 = 2.0;
/// How much more a river cuts than one with the same water spread evenly over the year, when `share` of it
/// comes in one half-year. Daily flows scatter exponentially around each season's mean q, so what
/// rises above the threshold c adds up to q exp(-c/q).
pub(super) fn floods(share: f32) -> f32 {
    let half = |s: f32| s.max(0.01) * (-FLOOD / (2.0 * s.max(0.01))).exp();
    (half(share) + half(1.0 - share)) * FLOOD.exp()
}

pub(super) struct H(pub f32, pub u32);
impl PartialEq for H {
    fn eq(&self, o: &Self) -> bool {
        self.0 == o.0 && self.1 == o.1
    }
}
impl Eq for H {}
impl PartialOrd for H {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for H {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Lake {
    /// Cells of the hollow; the first is next to the outlet.
    pub cells: Vec<u32>,
    /// Nothing flows out: evaporation takes all the inflow.
    pub closed: bool,
    /// Water surface, km.
    pub level: f32,
    /// For a closed lake, all cells of the basin it lies in, lowest first.
    pub floor: Vec<u32>,
    /// Water a closed lake was sized for, km^3/yr, and the height at which it would overflow, km.
    inflow: f32,
    rim: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Out {
    pub to: u32,
    pub share: f32,
    pub dist: f32,
}

pub struct Rivers {
    /// Land cells from river mouths upstream.
    pub order: Vec<u32>,
    /// Where each cell's water goes, largest share first.
    pub out: Vec<[Out; 3]>,
    /// The water's surface where it runs or stands, km: never rising along `out`. Rivers run below the ground
    /// around them where they cross a rim in a gorge.
    pub fill: Vec<f32>,
    /// How far the river runs below the mean height of the ground, km.
    pub gorge: Vec<f32>,
    /// Discharge, km^3/yr, water and ice together.
    pub q: Vec<f32>,
    /// What of it leaves the cell; less than `q` at the outlet of a lake.
    pub pass: Vec<f32>,
    pub sea: Vec<bool>,
    /// Lake depth, km.
    pub depth: Vec<f32>,
    pub lake: Vec<u32>,
    pub lakes: Vec<Lake>,
    /// km^3/yr reaching the sea and evaporating from lakes.
    pub to_sea: f64,
    #[cfg_attr(not(test), allow(dead_code))]
    pub evaporated: f64,
    /// Deposition coefficient G. Two thirds of natural rivers have G > 0.4 (Guerit et al. 2019).
    pub hold: Vec<f32>,
    /// Mud that basins dug by ice can still take, Gt. Empty if there are none.
    pub basin: Vec<f64>,
    /// What lakes evaporate, m/yr.
    pub lake_evap: Vec<f32>,
    /// Share of each cell that is floodplain, and the part of it the river can keep moist.
    pub plain: Vec<f32>,
    pub banks: Vec<f32>,
    /// Area whose rivers never reach the sea, km^2.
    pub inland: f64,
}

/// Where a load ended up, Gt.
pub struct Carried {
    /// Dropped on each land cell, including salts left by closed lakes.
    pub drop: Vec<f64>,
    /// The part of it caught by basins that ice has dug below the river.
    pub caught: Vec<f64>,
    /// Sediment arriving at each sea cell.
    pub sea: Vec<f64>,
    /// Dissolved load reaching the sea.
    pub solution: f64,
    /// How much of `drop` and `sea` is sand, if asked for.
    pub sand: Vec<f64>,
    pub sea_sand: Vec<f64>,
}

/// The lake that forms at the lowest of `cells`, a hollow whose rim is at `rim`, when it takes in `inflow`
/// (km^3/yr) and none leaves. It spreads until the air takes up as much as comes in.
fn pool(g: &Grid, z: &[f32], cells: &[u32], rim: f32, inflow: f32, thirst: impl Fn(u32) -> f32) -> Lake {
    let mut floor = cells.to_vec();
    floor.sort_by(|&a, &b| z[a as usize].total_cmp(&z[b as usize]).then(a.cmp(&b)));
    let mut open: std::collections::HashSet<u32> = floor.iter().copied().collect();
    let mut heap = BinaryHeap::from([H(z[floor[0] as usize], floor[0])]);
    open.remove(&floor[0]);
    let mut lake = Lake { closed: true, level: z[floor[0] as usize], inflow, rim, ..Default::default() };
    let mut left = inflow;
    while let Some(H(h, i)) = heap.pop() {
        lake.level = lake.level.max(h);
        lake.cells.push(i);
        for &j in g.nb(i as usize) {
            if open.remove(&j) {
                heap.push(H(z[j as usize], j));
            }
        }
        let use_ = thirst(i);
        if left <= use_ {
            // The last cell is only partly under water.
            let next = heap.peek().map_or(rim, |x| x.0).max(lake.level);
            lake.level = lerp(lake.level, next, if use_ > 0.0 { left / use_ } else { 0.0 });
            break;
        }
        left -= use_;
    }
    // Water gathers at the first cell, which must come before the others in the flood.
    lake.cells.sort_unstable();
    lake.floor = floor;
    lake
}

/// Lay `mass` (Gt) of sediment on `cells`, lowest first, so that it fills low ground up to one level.
fn level_out(g: &Grid, z: &[f32], cells: &[u32], mass: f64, drop: &mut [f64]) {
    // Rise of the surface times area, km^3.
    let volume = mass / RHO[SEDIMENT] * REBOUND_SED as f64;
    let (mut size, mut held, mut top) = (0.0, 0.0, f64::MAX);
    for (k, &i) in cells.iter().enumerate() {
        let a = g.area[i as usize] as f64;
        size += a;
        held += a * z[i as usize] as f64;
        top = (volume + held) / size;
        if cells.get(k + 1).is_none_or(|&j| z[j as usize] as f64 >= top) {
            break;
        }
    }
    let rise = |i: u32| (top - z[i as usize] as f64).max(0.0) * g.area[i as usize] as f64;
    let all: f64 = cells.iter().map(|&i| rise(i)).sum();
    if all > 0.0 {
        cells.iter().for_each(|&i| drop[i as usize] += mass * rise(i) / all);
    } else {
        drop[cells[0] as usize] += mass;
    }
}

impl Rivers {
    /// `z` is the mean height of the ground, `valley` the main valley in it, `soak` the share of a cell that is swamp,
    /// `runoff` and `loss` (what open water evaporates beyond the land's own evaporation) are in m/yr.
    #[allow(clippy::too_many_arguments)]
    pub fn new(g: &Grid, z: &[f32], valley: &[Valley], sea: &[bool], sl: f32, runoff: &[f32], loss: &[f32], soak: &[f32]) -> Rivers {
        // River beds. The closed lakes found so far.
        let mut bed: Vec<f32> = (0..g.n).map(|i| if sea[i] { z[i] } else { z[i] - valley[i].cut }).collect();
        let mut ends: Vec<Lake> = vec![];
        // Deepest cells of hollows that cannot hold what flows in. They overflow for good.
        let mut full: Vec<u32> = vec![];
        let (mut round, mut joined) = (1, 0);
        loop {
            let held = full.len() + joined;
            let (rivers, changed) = Rivers::route(g, z, valley, &mut bed, &mut ends, &mut full, &mut joined, sea, sl, runoff, loss, soak);
            // Never stop while a lake holds more water than the air takes from it.
            if !changed || round >= ROUNDS && full.len() + joined == held || round == 4 * ROUNDS {
                #[cfg(test)]
                tests::MOST.with(|m| m.set(m.get().max(round)));
                return rivers;
            }
            round += 1;
        }
    }

    /// Work out the drainage once. Adds newly found closed lakes to `ends`, fits those it knows to the water that reaches them, moves
    /// them to `full` if they cannot evaporate it, joins those that meet, and cuts gorges into `bed`. Tells whether it did any of this.
    #[allow(clippy::too_many_arguments)]
    fn route(g: &Grid, z: &[f32], valley: &[Valley], bed: &mut [f32], ends: &mut Vec<Lake>, full: &mut Vec<u32>, joined: &mut usize, sea: &[bool], sl: f32, runoff: &[f32], loss: &[f32], soak: &[f32]) -> (Rivers, bool) {
        let n = g.n;
        let wet = |i: usize| sea[i];
        let mut changed = false;
        // Flood inland from the coast and from closed lakes, always from the lowest open cell.
        let mut fill = vec![f32::MAX; n];
        let mut to = vec![NONE; n];
        let mut order: Vec<u32> = Vec::with_capacity(n / 2);
        let mut heap = BinaryHeap::with_capacity(n / 4);
        for i in 0..n {
            if wet(i) {
                fill[i] = sl;
                if g.nb(i).iter().any(|&j| !wet(j as usize)) {
                    heap.push(H(sl, i as u32));
                }
            }
        }
        // The lake each cell belongs to. All cells of a closed lake pass their water to its first.
        let mut lake = vec![NONE; n];
        let mut lakes = ends.clone();
        for (k, l) in ends.iter().enumerate() {
            for &c in &l.cells {
                lake[c as usize] = k as u32;
                fill[c as usize] = l.level;
                to[c as usize] = if c == l.cells[0] { NONE } else { l.cells[0] };
                heap.push(H(l.level, c));
            }
        }
        let closed = ends.len() as u32;
        let (mut over, mut gone) = (vec![], vec![]);
        if heap.is_empty() {
            if let Some(i) = (0..n).filter(|&i| !wet(i)).min_by(|&a, &b| z[a].total_cmp(&z[b])) {
                fill[i] = z[i];
                heap.push(H(z[i], i as u32));
            }
        }
        while let Some(H(h, i)) = heap.pop() {
            if !wet(i as usize) {
                order.push(i);
            }
            for &j in g.nb(i as usize) {
                let ju = j as usize;
                if fill[ju] == f32::MAX {
                    fill[ju] = bed[ju].max(h + 1e-5);
                    to[ju] = i;
                    heap.push(H(fill[ju], j));
                }
            }
        }

        // Hollows, and each cell's share of water for its lower neighbours.
        let mut out = vec![[Out { to: NONE, share: 0.0, dist: 1.0 }; 3]; n];
        for &iu in &order {
            let i = iu as usize;
            let t = to[i];
            if lake[i] < closed {
                out[i][0] = Out { to: t, share: 1.0, dist: g.dx };
                continue;
            }
            // Water that backs up in a valley without reaching the ground around it is still a river.
            if t == NONE || fill[i] > z[i] + 2e-5 {
                let k = if t != NONE && lake[t as usize] != NONE && lake[t as usize] >= closed {
                    lake[t as usize]
                } else {
                    lakes.push(Lake::default());
                    lakes.len() as u32 - 1
                };
                lake[i] = k;
                lakes[k as usize].cells.push(iu);
                let k = g.nb(i).iter().position(|&j| j == t);
                out[i][0] = Out { to: t, share: 1.0, dist: k.map_or(g.dx, |k| g.dist[i][k]) };
                continue;
            }
            let mut best = [(0f32, NONE, 1f32); 3];
            for (k, &j) in g.nb(i).iter().enumerate() {
                let s = (fill[i] - fill[j as usize]) / g.dist[i][k];
                if s > best[2].0 {
                    best[2] = (s, j, g.dist[i][k]);
                    best.sort_by(|a, b| b.0.total_cmp(&a.0));
                }
            }
            let w = best.map(|b| (b.0 / best[0].0).powi(4)).map(|w| if w < 0.05 { 0.0 } else { w });
            let sum: f32 = w.iter().sum();
            out[i] = std::array::from_fn(|k| Out { to: best[k].1, share: w[k] / sum, dist: best[k].2 });
        }

        // Water, from the divides down. All of a lake's inflow has arrived by its outlet cell.
        let mut q: Vec<f32> = vec![0.0; n];
        let mut depth = vec![0f32; n];
        order.iter().for_each(|&i| q[i as usize] = runoff[i as usize] * 1e-3 * g.area[i as usize]);
        let (mut to_sea, mut evaporated) = (0.0, 0.0);
        let mut lake_evap = vec![0f32; n];
        let (mut plain, mut banks) = (vec![0f32; n], vec![0f32; n]);
        let mut passes = vec![0f32; n];
        for &iu in order.iter().rev() {
            let i = iu as usize;
            let mut pass = q[i];
            if lake[i] != NONE && lakes[lake[i] as usize].cells[0] == iu {
                let known = lake[i] < closed;
                let l = &mut lakes[lake[i] as usize];
                let thirst = |j: u32| loss[j as usize] * 1e-3 * g.area[j as usize];
                let all: f32 = l.cells.iter().map(|&j| thirst(j)).sum();
                // Cells under water, if the lake does not fill its hollow.
                let mut pond = None;
                if known && (pass > l.inflow * FITS || pass < l.inflow / FITS) {
                    // Lakes and gorges found since have sent it more water, or less.
                    let k = lake[i];
                    let free: Vec<u32> = l.floor.iter().copied().filter(|&j| lake[j as usize] == NONE || lake[j as usize] == k).collect();
                    let mut met: Vec<u32> = l.floor.iter().map(|&j| lake[j as usize]).filter(|&m| m < closed && m != k).collect();
                    if pass < free.iter().map(|&j| thirst(j)).sum() {
                        let fit = Lake { floor: std::mem::take(&mut l.floor), ..pool(g, z, &free, l.rim, pass, thirst) };
                        // This round's water has already come to the old first cell.
                        l.level = fit.level;
                        l.cells = std::iter::once(iu).chain(fit.cells.iter().copied().filter(|&j| j != iu)).collect();
                        l.cells.iter().for_each(|&j| lake[j as usize] = k);
                        ends[k as usize] = fit;
                    } else if met.is_empty() {
                        over.push(k);
                    } else {
                        // It reaches others in the same hollow, and they become one.
                        gone.append(&mut met);
                    }
                    changed = true;
                }
                if !known {
                    l.closed = to[i] == NONE || pass < all && !full.iter().any(|j| l.cells.contains(j));
                    l.level = fill[i];
                    if l.closed {
                        let end = pool(g, z, &l.cells, fill[i], pass, thirst);
                        l.level = end.level;
                        pond = Some(end.cells.clone());
                        ends.push(end);
                        changed = true;
                    } else {
                        // Cut the rim down, and what lies beyond it until the ground is lower. No cell is cut by
                        // more than one gorge's depth, however many lakes drain across it.
                        let mut x = to[i];
                        let mut floor = z[x as usize] - GORGE * sat((pass - all) / 10.0);
                        let mut path = vec![];
                        while x != NONE && !wet(x as usize) && lake[x as usize] >= closed && bed[x as usize] > floor + 5e-4 {
                            floor = floor.max(z[x as usize] - GORGE);
                            path.push(x as usize);
                            x = to[x as usize];
                        }
                        path.retain(|&x| bed[x] > floor + 5e-4);
                        for (k, &x) in path.iter().rev().enumerate() {
                            bed[x] = bed[x].min(floor + 2e-5 * k as f32);
                        }
                        changed |= !path.is_empty();
                    }
                }
                l.cells.iter().for_each(|&j| depth[j as usize] = (l.level - z[j as usize]).max(0.0));
                // Each cell under water gives off what the air takes up there, or the same part of it where less comes in.
                let under = pond.as_ref().map_or_else(|| l.cells.iter().copied().filter(|&j| l.closed || depth[j as usize] > 0.0).collect(), |p| p.clone());
                let most: f32 = under.iter().map(|&j| thirst(j)).sum();
                let kept = if l.closed { pass } else { most.min(pass) };
                evaporated += kept as f64;
                if most > 0.0 {
                    under.iter().for_each(|&j| lake_evap[j as usize] = loss[j as usize] * kept / most);
                } else {
                    // Only on a planet without a sea can water be left that neither flows on nor evaporates.
                    let size: f32 = under.iter().map(|&j| g.area[j as usize]).sum();
                    under.iter().for_each(|&j| lake_evap[j as usize] = kept * 1e3 / size.max(1.0));
                }
                pass -= kept;
            } else if lake[i] == NONE && pass > 0.0 {
                // Floodplains take water from the river, so a river through a desert dwindles. Canyons
                // have none, wide valleys do.
                let slope = out[i].iter().filter(|o| o.share > 0.0 && o.to != NONE).map(|o| o.share * (fill[i] - fill[o.to as usize]) / o.dist).sum::<f32>();
                let walls = 2.0 * (z[i] - bed[i]) / (valley[i].gape * g.dx).max(2.0);
                plain[i] = (PLAIN * pass.powf(0.4) / (1.0 + slope / 0.002) / g.area[i].sqrt()).min(0.5) / (1.0 + walls / WALLED);
                // Swamps stay wet all year.
                let want = (WET_TIME * plain[i] + soak[i]) * loss[i] * 1e-3 * g.area[i];
                let take = pass * (1.0 - (-want / pass).exp());
                banks[i] = if want > 0.0 { plain[i] * take / want } else { plain[i] };
                lake_evap[i] = take * 1e3 / g.area[i];
                evaporated += take as f64;
                pass -= take;
            }
            passes[i] = pass;
            for o in &out[i] {
                if o.share > 0.0 && o.to != NONE {
                    q[o.to as usize] += pass * o.share;
                    if wet(o.to as usize) {
                        to_sea += (pass * o.share) as f64;
                    }
                }
            }
        }
        full.extend(over.iter().map(|&k| ends[k as usize].floor[0]));
        *joined += gone.len();
        gone.append(&mut over);
        gone.sort_unstable();
        gone.dedup();
        gone.iter().rev().for_each(|&k| drop(ends.remove(k as usize)));
        let mut lost = vec![0f32; n];
        let mut inland = 0.0;
        for &i in &order {
            let i = i as usize;
            lost[i] = if lake[i] != NONE && lakes[lake[i] as usize].closed {
                1.0
            } else {
                out[i].iter().filter(|o| o.share > 0.0 && o.to != NONE).map(|o| o.share * lost[o.to as usize]).sum()
            };
            inland += (lost[i] * g.area[i]) as f64;
        }
        let gorge = (0..n).map(|i| if wet(i) { 0.0 } else { (z[i] - fill[i]).max(0.0) }).collect();
        (Rivers { order, out, fill, gorge, q, pass: passes, sea: sea.to_vec(), depth, lake, lakes, to_sea, evaporated, hold: vec![0.7; n], basin: vec![], lake_evap, plain, banks, inland }, changed)
    }

    /// Share of each river's water that comes in the northern summer half of the year, given that share
    /// for the runoff of every cell. Lakes even out the flow.
    pub fn summer_flow(&self, g: &Grid, runoff: &[f32], share: &[f32]) -> Vec<f32> {
        let mut had: Vec<f32> = (0..g.n).map(|i| runoff[i] * share[i] * 1e-3 * g.area[i]).collect();
        let mut out = vec![0.5; g.n];
        for &iu in self.order.iter().rev() {
            let i = iu as usize;
            let mut s = if self.q[i] > 0.0 { sat(had[i] / self.q[i]) } else { share[i] };
            if self.lake[i] != NONE && self.lakes[self.lake[i] as usize].cells[0] == iu {
                let l = &self.lakes[self.lake[i] as usize];
                let holds: f32 = l.cells.iter().map(|&j| self.depth[j as usize] * g.area[j as usize]).sum();
                // Half a year's flow is what separates the seasons.
                s = lerp(0.5, s, (-holds / (0.5 * self.q[i]).max(1e-6)).exp());
            }
            out[i] = s;
            for o in self.out[i].iter().filter(|o| o.share > 0.0 && o.to != NONE) {
                had[o.to as usize] += self.pass[i] * o.share * s;
            }
        }
        out
    }

    /// Carry each cell's eroded and dissolved mass (Gt) downstream. Nothing is made or lost.
    pub fn carry(&self, g: &Grid, z: &[f32], solid: &[f64], dissolved: &[f64]) -> Carried {
        self.sort(g, z, solid, dissolved, &[])
    }
    /// The same, and keep track of the part of `solid` that is `sand`. An empty list saves the work.
    pub fn sort(&self, g: &Grid, z: &[f32], solid: &[f64], dissolved: &[f64], sand: &[f64]) -> Carried {
        let (mut load, mut sol, mut grit) = (solid.to_vec(), dissolved.to_vec(), sand.to_vec());
        let (mut drop, mut caught, mut laid) = (vec![0f64; g.n], vec![0f64; g.n], vec![0f64; sand.len()]);
        let sorted = !sand.is_empty();
        for &iu in self.order.iter().rev() {
            let i = iu as usize;
            let a = g.area[i] as f64;
            let mut pass = load[i];
            load[i] = 0.0;
            let mut salt = std::mem::take(&mut sol[i]);
            let had = pass;
            let mut coarse = if sorted { std::mem::take(&mut grit[i]) } else { 0.0 };
            if self.lake[i] != NONE {
                let l = &self.lakes[self.lake[i] as usize];
                let room = ((self.fill[i] - z[i]) / REBOUND_SED).max(0.0) as f64 * a * RHO[SEDIMENT];
                let d = (pass * LAKE_TRAP).min(room);
                drop[i] += d;
                pass -= d;
                if l.closed && l.cells[0] == iu {
                    // Mud and salt that cannot leave level the lowest ground of the basin.
                    let floor = if l.floor.is_empty() { &l.cells } else { &l.floor };
                    if sorted {
                        let s = sand::sift_river(had - pass, had, coarse);
                        laid[i] += s;
                        let was: Vec<f64> = floor.iter().map(|&j| drop[j as usize]).collect();
                        level_out(g, z, floor, pass + salt, &mut drop);
                        let part = (coarse - s) / (pass + salt).max(1e-9);
                        floor.iter().zip(was).for_each(|(&j, w)| laid[j as usize] += (drop[j as usize] - w) * part);
                        continue;
                    }
                    level_out(g, z, floor, pass + salt, &mut drop);
                    (pass, salt) = (0.0, 0.0);
                }
            } else {
                if let Some(&room) = self.basin.get(i) {
                    caught[i] = (pass * LAKE_TRAP).min(room);
                    drop[i] += caught[i];
                    pass -= caught[i];
                }
                // Discharge as an area of average runoff.
                let reach = (self.q[i] as f64 * 1e3 / R0).max(0.02 * a);
                let rest = pass / (1.0 + self.hold[i] as f64 * a / reach);
                drop[i] += pass - rest;
                pass = rest;
            }
            if sorted {
                let s = sand::sift_river(had - pass, had, coarse);
                laid[i] += s;
                coarse -= s;
            }
            // Single-precision shares add up to one only to seven digits.
            let all: f64 = self.out[i].iter().map(|o| o.share as f64).sum();
            for o in &self.out[i] {
                if o.share > 0.0 && o.to != NONE {
                    load[o.to as usize] += pass * o.share as f64 / all;
                    sol[o.to as usize] += salt * o.share as f64 / all;
                    if sorted {
                        grit[o.to as usize] += coarse * o.share as f64 / all;
                    }
                }
            }
        }
        // Only sea cells still hold anything.
        Carried { drop, caught, solution: sol.iter().sum(), sea: load, sand: laid, sea_sand: grit }
    }

    /// Thickness (km) each land cell loses, before anything settles there. `k` is erodibility times
    /// the time step, `rebound` and `rho` belong to the rock at the surface, and `other` is what
    /// hillslopes and glaciers remove.
    pub fn incise(&self, g: &Grid, z: &[f32], sl: f32, k: &[f32], rebound: &[f32], rho: &[f32], other: &[f32]) -> Vec<f32> {
        let mut e = vec![0f32; g.n];
        let mut settled = vec![0f32; g.n];
        let mut zn: Vec<f32> = (0..g.n).map(|i| if self.sea[i] { sl } else { z[i] + self.depth[i] }).collect();
        let none = vec![0f64; g.n];
        for _ in 0..ITERATIONS {
            for &iu in &self.order {
                let i = iu as usize;
                if self.lake[i] != NONE {
                    continue;
                }
                let c = k[i] * self.q[i].sqrt() * rebound[i];
                let (mut a, mut b) = (0.0, 0.0);
                for o in self.out[i].iter().filter(|o| o.share > 0.0) {
                    let x = c * o.share / o.dist;
                    a += x;
                    b += x * zn[o.to as usize];
                }
                // Count what settles as its weight in surface rock. Were it to raise the bed more
                // than cutting the same mass lowers it, erosion would feed itself.
                let top = z[i] + (settled[i] * RHO[SEDIMENT] as f32 / rho[i] - other[i]) * rebound[i];
                zn[i] = ((top + b) / (1.0 + a)).min(top);
                e[i] = other[i] + (top - zn[i]) / rebound[i];
            }
            let solid: Vec<f64> = (0..g.n).map(|i| (e[i] * g.area[i]) as f64 * rho[i] as f64 * (1.0 - DISSOLVED)).collect();
            let c = self.carry(g, z, &solid, &none);
            settled = (0..g.n).map(|i| (c.drop[i] / (g.area[i] as f64 * RHO[SEDIMENT])) as f32).collect();
        }
        e
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    thread_local! {
        /// Most rounds that any drainage took in this test.
        pub static MOST: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }
    /// Rivers on ground without valleys or swamps.
    fn rivers(g: &Grid, z: &[f32], sea: &[bool], sl: f32, runoff: &[f32], loss: &[f32]) -> Rivers {
        let none = vec![0.0; g.n];
        Rivers::new(g, z, &vec![Valley::default(); g.n], sea, sl, runoff, loss, &none)
    }
    fn below(z: &[f32]) -> Vec<bool> {
        z.iter().map(|&z| z <= 0.0).collect()
    }

    /// A round island, `f` giving its height from the distance to the centre in km.
    fn island(g: &Grid, f: impl Fn(f32) -> f32) -> Vec<f32> {
        let c = V3::from_lat_lon(20.0, 30.0);
        g.pos.iter().map(|p| f(p.dot(c).clamp(-1.0, 1.0).acos() * R_EARTH)).collect()
    }

    /// Water that comes in one season cuts deeper. Erosion once saw only the yearly mean.
    #[test]
    fn floods_cut_more_than_steady_flow() {
        assert!((floods(0.5) - 1.0).abs() < 1e-5);
        assert!((1.8..2.6).contains(&floods(0.9)) && (floods(0.1) - floods(0.9)).abs() < 1e-5, "monsoon river {}", floods(0.9));
        // Two halves of an island with opposite seasons: rivers keep their timing and add up.
        let g = Grid::new(4);
        let z = island(&g, |x| if x < 2500.0 { 1.0 - x / 2600.0 } else { -1.0 });
        let run = vec![0.3; g.n];
        let v = rivers(&g, &z, &below(&z), 0.0, &run, &vec![0.0; g.n]);
        let share: Vec<f32> = g.pos.iter().map(|p| if p.x > 0.0 { 0.9 } else { 0.2 }).collect();
        let s = v.summer_flow(&g, &run, &share);
        let total = |f: &dyn Fn(usize) -> f32| v.order.iter().map(|&i| f(i as usize) as f64).sum::<f64>();
        let fell = total(&|i| run[i] * share[i] * 1e-3 * g.area[i]);
        let came: f64 = v.order.iter().map(|&i| i as usize).map(|i| v.out[i].iter().filter(|o| o.to != NONE && v.sea[o.to as usize]).map(|o| (v.pass[i] * o.share * s[i]) as f64).sum::<f64>()).sum();
        assert!((came / fell - 1.0).abs() < 1e-3, "{fell} km3 fell in the first half-year and {came} reached the sea");
    }

    /// Under steady uplift U and even runoff, theory gives slope = (1 + G') U / (K Q^m), where G' is G
    /// corrected for the dissolved share and the density change (Yuan et al. 2019, eq. 7).
    #[test]
    fn slopes_reach_the_theoretical_steady_state() {
        let g = Grid::new(5);
        let n = g.n;
        let mut r = Rng::new(3);
        let mut z = island(&g, |x| if x < 2500.0 { 0.2 } else { -1.0 });
        z.iter_mut().filter(|z| **z > 0.0).for_each(|z| *z += r.range(0.0, 0.05));
        let up = 0.02; // km of rock per Myr
        const HARD: f32 = 80.0; // soft enough to reach balance within the run
        let (run, loss, k, reb, rho, no) = (vec![0.25; n], vec![0.0; n], vec![HARD; n], vec![REBOUND; n], vec![RHO[0] as f32; n], vec![0.0; n]);
        let as_rock = (RHO[SEDIMENT] / RHO[0]) as f32;
        let mut left = (0.0, 0.0);
        for step in 0..4000 {
            let v = rivers(&g, &z, &below(&z), 0.0, &run, &loss);
            let e = v.incise(&g, &z, 0.0, &k, &reb, &rho, &no);
            let m: Vec<f64> = (0..n).map(|i| (e[i] * g.area[i]) as f64 * RHO[0]).collect();
            let c = v.carry(&g, &z, &m.iter().map(|m| m * (1.0 - DISSOLVED)).collect::<Vec<_>>(), &m.iter().map(|m| m * DISSOLVED).collect::<Vec<_>>());
            for &i in &v.order {
                let i = i as usize;
                let d = (c.drop[i] / (g.area[i] as f64 * RHO[SEDIMENT])) as f32;
                z[i] += (up - e[i] + d * as_rock) * REBOUND;
            }
            if step == 3999 {
                left = (c.sea.iter().sum::<f64>() + c.solution, v.order.iter().map(|&i| (up * g.area[i as usize]) as f64 * RHO[0]).sum());
                let mut worst = 0f32;
                // The rivers' work is done before the next increment of uplift.
                let cut = |i: usize| if z[i] > 0.0 { z[i] - up * REBOUND } else { 0.0 };
                for &iu in &v.order {
                    let i = iu as usize;
                    if v.lake[i] != NONE {
                        continue;
                    }
                    let s: f32 = v.out[i].iter().filter(|o| o.share > 0.0).map(|o| o.share * (cut(i) - cut(o.to as usize)) / o.dist).sum();
                    let d = (c.drop[i] / (g.area[i] as f64 * RHO[SEDIMENT])) as f32;
                    let want = (up + d * as_rock) / (HARD * v.q[i].sqrt());
                    worst = worst.max((s / want - 1.0).abs());
                }
                assert!(worst < 0.03, "slope off by {worst}");
            }
        }
        assert!((left.0 / left.1 - 1.0).abs() < 0.02, "rivers deliver {:.0} of {:.0} Gt uplifted", left.0, left.1);
    }

    /// Rivers once only cut. A loaded river must build up a gentle plain; a clear one cuts into it.
    #[test]
    fn loaded_rivers_build_plains_and_clear_rivers_cut() {
        let g = Grid::new(5);
        let n = g.n;
        // Mountains 3 km high dropping to a nearly flat plain.
        let z = island(&g, |x| if x < 1200.0 { 3.0 - x * 1e-4 } else if x < 2600.0 { 0.10 - (x - 1200.0) * 4e-5 } else { -1.0 });
        let v = rivers(&g, &z, &below(&z), 0.0, &vec![0.3; n], &vec![0.0; n]);
        let net = |hard: f32| {
            let k: Vec<f32> = z.iter().map(|&z| if z > 1.0 { hard } else { 8.0 }).collect();
            let e = v.incise(&g, &z, 0.0, &k, &vec![REBOUND_SED; n], &vec![RHO[SEDIMENT] as f32; n], &vec![0.0; n]);
            let m: Vec<f64> = (0..n).map(|i| (e[i] * g.area[i]) as f64 * RHO[SEDIMENT]).collect();
            let c = v.carry(&g, &z, &m, &vec![0.0; n]);
            (0..n).filter(|&i| z[i] > 0.0 && z[i] < 1.0).map(|i| c.drop[i] - m[i]).sum::<f64>()
        };
        assert!(net(8.0) > 0.0, "the plain should grow");
        assert!(net(0.0) < 0.0, "without a load the rivers should cut into it");
    }

    /// Lakes used to pass on all their water, however dry the climate.
    #[test]
    fn dry_basins_close_and_wet_ones_spill() {
        let g = Grid::new(5);
        let n = g.n;
        // A plateau with a hollow in the middle.
        let z = island(&g, |x| if x < 900.0 { 0.5 + x * 5e-4 } else if x < 2500.0 { 1.0 - (x - 900.0) * 5e-4 } else { -2.0 });
        let run = vec![0.1; n];
        let rain: f64 = (0..n).filter(|&i| z[i] > 0.0).map(|i| (0.1e-3 * g.area[i]) as f64).sum();
        let mass: Vec<f64> = (0..n).map(|i| if z[i] > 0.0 { g.area[i] as f64 } else { 0.0 }).collect();
        let salt: Vec<f64> = mass.iter().map(|m| m * 0.2).collect();
        let supply: f64 = mass.iter().sum::<f64>() * 1.2;
        let mut depths = vec![];
        for loss in [0.0, 0.5, 4.0] {
            let mut v = rivers(&g, &z, &below(&z), 0.0, &run, &vec![loss; n]);
            assert!(((v.to_sea + v.evaporated) / rain - 1.0).abs() < 1e-4, "water is conserved");
            let l = v.lakes.iter().max_by_key(|l| l.cells.len()).unwrap();
            assert_eq!(l.closed, loss > 0.0);
            assert_eq!(v.inland > 0.0, l.closed);
            depths.push(v.depth.iter().fold(0f32, |a, &b| a.max(b)));
            let c = v.carry(&g, &z, &mass, &salt);
            let end = c.drop.iter().sum::<f64>() + c.sea.iter().sum::<f64>() + c.solution;
            assert!((end / supply - 1.0).abs() < 1e-9, "mass is conserved: {end} of {supply}");
            assert!((0..n).all(|i| z[i] <= 0.0 || c.sea[i] == 0.0), "no load is left on land");
            // The same with basins dug by ice, which catch mud on its way, and with sand counted.
            v.basin = mass.iter().map(|m| m * 0.5).collect();
            let sand: Vec<f64> = (0..n).map(|i| mass[i] * (i % 3) as f64 * 0.2).collect();
            let c = v.sort(&g, &z, &mass, &salt, &sand);
            let end = c.drop.iter().sum::<f64>() + c.sea.iter().sum::<f64>() + c.solution;
            assert!(c.caught.iter().sum::<f64>() > 0.01 * supply, "basins should catch mud");
            assert!((end / supply - 1.0).abs() < 1e-9, "basins make or lose mud: {end} of {supply}");
            let (had, kept) = (sand.iter().sum::<f64>(), c.sand.iter().sum::<f64>() + c.sea_sand.iter().sum::<f64>());
            assert!((kept / had - 1.0).abs() < 1e-9, "rivers make or lose sand: {kept} of {had}");
            assert!((0..n).all(|i| c.sand[i] <= c.drop[i] * (1.0 + 1e-9) && c.sea_sand[i] <= c.sea[i] * (1.0 + 1e-9)), "more sand than there is sediment");
        }
        assert!(depths[0] > depths[1] && depths[1] > depths[2] && depths[2] > 0.0, "drier lakes are shallower: {depths:?}");
    }

    /// A lake without an outlet once evaporated whatever reached it, however small it was. Closing one lake can send more water to the
    /// next, which was not looked at again. Its vapour fell as rain on the same land, came back as a larger river, and so on up to
    /// 7e14 m a year, which crashed the program.
    #[test]
    fn lakes_never_evaporate_more_than_the_air_takes_up() {
        let g = Grid::new(4);
        let (mut closed, mut worst) = (0, (0f32, 0, 0));
        for seed in 0..40 {
            let far = |i: usize| g.pos[i].y;
            // Rough land with hollows of every size, wet in some places and dry in others.
            let z: Vec<f32> = g.pos.iter().map(|&p| 0.6 + 1.6 * fbm(p * 5.0, seed, 4)).collect();
            let run: Vec<f32> = g.pos.iter().map(|&p| (0.25 + 0.9 * fbm(p * 3.0, seed ^ 91, 3)).max(0.0)).collect();
            let loss: Vec<f32> = (0..g.n).map(|i| 0.2 + 1.8 * (1.0 - far(i) * far(i))).collect();
            let v = rivers(&g, &z, &below(&z), 0.0, &run, &loss);
            let rain: f64 = (0..g.n).filter(|&i| z[i] > 0.0).map(|i| (run[i] * 1e-3 * g.area[i]) as f64).sum();
            assert!(((v.to_sea + v.evaporated) / rain - 1.0).abs() < 1e-4, "water is made or lost: {} + {} of {rain}", v.to_sea, v.evaporated);
            closed += v.lakes.iter().filter(|l| l.closed).count();
            for i in 0..g.n {
                let over = v.lake_evap[i] / loss[i];
                if over > worst.0 {
                    worst = (over, seed, i);
                }
            }
        }
        assert!(closed > 100, "only {closed} closed lakes");
        eprintln!("rounds {} closed {closed} worst {worst:?}", MOST.get());
        assert!(worst.0 < 1.02, "cell {} of planet {} evaporates {} times what the air takes up", worst.2, worst.1, worst.0);
    }

    /// A river through a desert once watered nothing and lost nothing on its way.
    #[test]
    fn rivers_water_the_deserts_they_cross() {
        let g = Grid::new(5);
        let c = V3::from_lat_lon(20.0, 30.0);
        let far = |i: usize| g.pos[i].dot(c).clamp(-1.0, 1.0).acos() * R_EARTH;
        let z = island(&g, |x| if x < 3000.0 { 1.5 - x * 4e-4 } else { -2.0 });
        // Rain falls only on the middle; the air could take up 2 m a year elsewhere.
        let run: Vec<f32> = (0..g.n).map(|i| if far(i) < 1000.0 { 0.4 } else { 0.0 }).collect();
        let v = rivers(&g, &z, &below(&z), 0.0, &run, &(0..g.n).map(|i| if far(i) < 1000.0 { 0.0 } else { 2.0 }).collect::<Vec<_>>());
        let fell: f64 = (0..g.n).map(|i| (run[i] * 1e-3 * g.area[i]) as f64).sum();
        assert!(((v.to_sea + v.evaporated) / fell - 1.0).abs() < 1e-4, "water is conserved");
        assert!((0.2..0.8).contains(&(v.evaporated / fell)), "{:.0}% is lost on the way", v.evaporated / fell * 100.0);
        let desert: Vec<usize> = (0..g.n).filter(|&i| (1200.0..2800.0).contains(&far(i)) && v.lake[i] == NONE).collect();
        assert!(desert.iter().all(|&i| (v.banks[i] > 0.0) == (v.q[i] > 0.0) && v.banks[i] <= v.plain[i] * 1.0001));
        let big = desert.iter().copied().max_by(|&a, &b| v.q[a].total_cmp(&v.q[b])).unwrap();
        let least = desert.iter().map(|&i| v.banks[i]).fold(1.0, f32::min);
        assert!(v.banks[big] > 0.03 && least < 0.6 * v.banks[big], "big rivers should water more: {} and {least}", v.banks[big]);
    }

    #[test]
    fn canyons_have_no_floodplain() {
        let g = Grid::new(5);
        let z = island(&g, |x| if x < 3000.0 { 1.5 - x * 4e-4 } else { -2.0 });
        let none = vec![0.0; g.n];
        let plains = |gape: f32| -> f32 {
            let valley: Vec<Valley> = z.iter().map(|&z| Valley { cut: if gape > 0.0 { 0.5 * z.max(0.0) } else { 0.0 }, gape, scour: 0.0 }).collect();
            Rivers::new(&g, &z, &valley, &below(&z), 0.0, &vec![0.4; g.n], &none, &none).plain.iter().sum()
        };
        let (open, canyon, wide) = (plains(0.0), plains(0.03), plains(1.0));
        assert!(open > 0.0 && canyon < 0.4 * open, "canyons keep {:.0}% of their floodplain", canyon / open * 100.0);
        assert!(wide > 0.7 * open, "wide valleys should keep theirs, not {:.0}%", wide / open * 100.0);
    }

    /// Rivers in closed basins once ran on across the lake and up to a rim that its water never reached.
    #[test]
    fn rivers_run_downhill_and_may_start_and_end_in_lakes() {
        let g = Grid::new(5);
        // Rough country full of hollows of all sizes, dry in one half of the world and wet in the other.
        let bump = |p: V3, f: f32, k: f32| ((p.x * f + k).sin() + (p.y * f * 1.3 + 2.0 * k).sin() + (p.z * f * 0.9 + 3.0 * k).sin()) / 3.0;
        let z: Vec<f32> = g.pos.iter().map(|&p| 0.5 + 1.2 * bump(p, 4.0, 1.0) + 0.6 * bump(p, 13.0, 2.0) + 0.4 * bump(p, 40.0, 3.0)).collect();
        let (run, loss): (Vec<f32>, Vec<f32>) = g.pos.iter().map(|p| if p.x > 0.0 { (0.5, 0.3) } else { (0.03, 1.5) }).unzip();
        let sea = super::super::crust::reached(&g, &z, 0.0);
        let v = rivers(&g, &z, &sea, 0.0, &run, &loss);
        let land = |i: usize| !sea[i];
        // What one sees: the ground, or the lake on it. A river may cross higher ground in a gorge.
        let top = |i: usize| if land(i) { z[i] + v.depth[i] } else { 0.0 };
        let mut stretches = 0;
        for &i in &v.order {
            let i = i as usize;
            for o in v.out[i].iter().filter(|o| o.share > 0.0 && o.to != NONE) {
                let j = o.to as usize;
                stretches += 1;
                assert!(v.fill[j] <= v.fill[i], "water climbs from {} to {}", v.fill[i], v.fill[j]);
                assert!((v.fill[i] - top(i)).max(top(j) - top(i)) < GORGE + 0.01, "a river climbs {:.0} m", (top(j) - top(i)) * 1e3);
            }
        }
        assert!(stretches > 3000);
        // Rivers end in some lakes and leave others.
        let (mut ends, mut heads) = (0, 0);
        for (k, l) in v.lakes.iter().enumerate() {
            let inside = |j: u32| v.lake[j as usize] == k as u32;
            let leaves = l.cells.iter().any(|&i| v.pass[i as usize] > 0.0 && v.out[i as usize].iter().any(|o| o.share > 0.0 && o.to != NONE && !inside(o.to)));
            assert_eq!(leaves, !l.closed, "closed lakes keep their water and full ones send it on");
            assert!(l.cells.iter().all(|&i| v.depth[i as usize] > 0.0 || z[i as usize] > l.level - 0.01), "dry ground is above the lake");
            if l.closed { ends += 1 } else { heads += 1 }
        }
        assert!(ends > 20 && heads > 20, "{ends} lakes end rivers, {heads} feed them");
        let fell: f64 = (0..g.n).filter(|&i| land(i)).map(|i| (run[i] * 1e-3 * g.area[i]) as f64).sum();
        assert!(((v.to_sea + v.evaporated) / fell - 1.0).abs() < 1e-4, "water is conserved");
        let mass: Vec<f64> = (0..g.n).map(|i| if land(i) { g.area[i] as f64 } else { 0.0 }).collect();
        let c = v.carry(&g, &z, &mass, &mass);
        let end = c.drop.iter().sum::<f64>() + c.sea.iter().sum::<f64>() + c.solution;
        assert!((end / mass.iter().sum::<f64>() / 2.0 - 1.0).abs() < 1e-9, "mass is conserved");
    }

    /// Every dent in a plain once stayed a lake for good, and a tenth of all continents lay under them.
    #[test]
    fn overflowing_lakes_cut_a_way_out() {
        let g = Grid::new(5);
        let deepest = |dent: f32, rain: f32| {
            let z = island(&g, |x| if x < 900.0 { 1.0 - dent * (1.0 - x / 900.0) } else if x < 2500.0 { 1.0 - (x - 900.0) * 5e-4 } else { -2.0 });
            let v = rivers(&g, &z, &below(&z), 0.0, &vec![rain; g.n], &vec![0.0; g.n]);
            let fell: f64 = (0..g.n).filter(|&i| z[i] > 0.0).map(|i| (rain * 1e-3 * g.area[i]) as f64).sum();
            assert!((v.to_sea / fell - 1.0).abs() < 1e-4, "water is conserved");
            v.depth.iter().fold(0f32, |a, &b| a.max(b))
        };
        assert_eq!(deepest(0.06, 0.5), 0.0, "a shallow hollow drains");
        assert!(deepest(0.06, 1e-4) > 0.02, "a trickle cuts no gorge");
        let d = deepest(0.5, 0.5);
        assert!((0.25..0.41).contains(&d), "a deep lake falls by one gorge: {d}");
    }
}
