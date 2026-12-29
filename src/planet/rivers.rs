//! Rivers and lakes over one snapshot of the terrain.
//!
//! * Water: each cell shares its water among up to three lower neighbours in proportion to slope^4, so rivers gather in
//!   valleys and fan out over plains and deltas. Hollows hold lakes (see `hollows`): one stays closed if evaporation uses up
//!   the inflow (Garcia-Castellanos 2006), otherwise it spills and cuts a gorge through its rim. Rivers end in closed lakes and
//!   leave full ones, always downhill.
//! * Rock: rivers cut at K Q^m S and drop load at G r Qs / Q, the erosion-deposition law of Davy &
//!   Lague (2009) and Yuan et al. (2019). Where a loaded river meets a gentle slope the second term
//!   wins and a plain builds up until it is steep enough to carry the load across. Solved
//!   implicitly from mouths upstream, iterating on the load as Yuan et al. do.
use super::books::{RHO, SEDIMENT};
use super::hollows::{Hollows, State};
use super::*;
use std::cmp::Ordering;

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
/// Most times the drainage is worked out: with full lakes, with the levels they turned out to have, and with the last gorges.
const PASSES: usize = 3;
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
        // As one number, which takes a single comparison.
        let key = |h: &H| (rising(h.0) as u64) << 32 | h.1 as u64;
        key(o).cmp(&key(self))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Lake {
    /// Cells whose ground is under water, from the outlet inwards. River valleys may join several parts of a lake.
    pub cells: Vec<u32>,
    /// The cell that all its water passes last: next to the outlet or, without one, where water gathers.
    pub mouth: u32,
    /// Nothing flows out: evaporation takes all the inflow.
    pub closed: bool,
    /// Water surface, km.
    #[cfg_attr(not(test), allow(dead_code))]
    pub level: f32,
    /// For a closed lake, all cells of the basin it lies in, lowest first.
    pub floor: Vec<u32>,
}

#[derive(Clone, Copy, Debug)]
pub struct Out {
    pub to: u32,
    pub share: f32,
    pub dist: f32,
}
pub(super) const NO_WAY: Out = Out { to: NONE, share: 0.0, dist: 1.0 };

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

/// A land cell on the way of mud, see `links`.
pub struct Link {
    i: u32,
    lake: bool,
    to: [u32; 3],
    share: [f32; 3],
    all: f64,
    /// A river that carries this much arrives with 1.
    slows: f64,
    /// Mud that a lake or a basin dug by ice can still take, Gt.
    room: f64,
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

/// Water standing in a hollow.
struct Pool {
    level: f32,
    /// Cells whose river beds are under water, from where the water leaves or gathers upstream, and the way it takes there.
    cells: Vec<u32>,
    to: Vec<Out>,
    /// Those whose ground is under water too.
    under: Vec<u32>,
    /// All ground below the rim, lowest first.
    floor: Vec<u32>,
    /// Lowest cell of the rim, if it spills over it.
    exit: Option<u32>,
}

/// The lakes that `h` ends up with. `need` is what the air can take from each cell, km^3/yr.
fn pools(g: &Grid, z: &[f32], h: &Hollows, need: &[f64]) -> (Vec<Pool>, Vec<u32>) {
    let mut pool = vec![NONE; g.n];
    let mut all = vec![];
    for (m, l) in h.hollows.iter().enumerate().filter(|(_, l)| matches!(l.state, State::Filling | State::Full)) {
        let mut cells = h.all_cells(m as u32);
        let mut under: Vec<u32> = cells.iter().copied().filter(|&c| z[c as usize] < l.rim).collect();
        let by_height = |a: &u32, b: &u32| z[*a as usize].total_cmp(&z[*b as usize]).then(a.cmp(b));
        under.sort_unstable_by(by_height);
        let floor = under.clone();
        let mut level = l.rim;
        if l.state == State::Filling || l.spill == NONE {
            // The lake spreads to whatever ground is lowest next until the air takes up as much as comes in. Where it covers a
            // river, the banks take nothing any more.
            cells.sort_unstable_by(|&a, &b| h.bed[a as usize].total_cmp(&h.bed[b as usize]));
            let (mut left, mut beds) = (l.inflow, 0);
            for k in 0..under.len() {
                let c = under[k] as usize;
                while beds < cells.len() && h.bed[cells[beds] as usize] <= z[c] {
                    left += h.takes(cells[beds] as usize);
                    beds += 1;
                }
                level = z[c];
                if left <= need[c] {
                    // The last cell is only partly under water.
                    let next = under.get(k + 1).map_or(l.rim, |&j| z[j as usize]).min(cells.get(beds).map_or(f32::INFINITY, |&j| h.bed[j as usize]));
                    if need[c] > 0.0 && next.is_finite() {
                        level = lerp(level, next, (left / need[c]) as f32);
                    }
                    under.truncate(k + 1);
                    break;
                }
                left -= need[c];
            }
            cells.truncate(beds);
        }
        let k = all.len() as u32;
        cells.iter().for_each(|&c| pool[c as usize] = k);
        // A hollow with nothing but river valleys below its rim holds no lake.
        let spills = l.spill != NONE && l.state == State::Full && (under.is_empty() || l.inflow - l.demand > 1e-9 * l.demand);
        let (first, way) = if spills {
            let s = l.spill as usize;
            let (k, &c) = g.nb(s).iter().enumerate().filter(|(_, &j)| pool[j as usize] == k).min_by_key(|(_, &j)| h.rank[j as usize]).unwrap();
            (c, Out { to: l.spill, share: 1.0, dist: g.dist[s][k] })
        } else {
            (under[0], NO_WAY)
        };
        let (mut path, mut to) = (vec![first], vec![way]);
        pool[first as usize] = NONE;
        let mut at = 0;
        while at < path.len() {
            let i = path[at] as usize;
            for (d, &j) in g.nb(i).iter().enumerate() {
                if pool[j as usize] == k {
                    pool[j as usize] = NONE;
                    path.push(j);
                    to.push(Out { to: i as u32, share: 1.0, dist: g.dist[i][d] });
                }
            }
            at += 1;
        }
        debug_assert_eq!(path.len(), cells.len(), "a lake in two parts");
        path.iter().for_each(|&c| pool[c as usize] = k);
        all.push(Pool { level, cells: path, to, under, floor, exit: spills.then_some(l.spill) });
    }
    (all, pool)
}

/// Overflowing lakes cut down their rims, and what lies beyond until the ground is lower. No cell is cut by more than one gorge's
/// depth, however many lakes drain across it. Tells whether any was cut.
fn cut_gorges(z: &[f32], pools: &[Pool], h: &Hollows, need: &[f64], fill: &[f32], out: &[[Out; 3]], ends: impl Fn(usize) -> bool, bed: &mut [f32]) -> bool {
    let mut cut = false;
    for (p, s) in pools.iter().filter_map(|p| Some((p, p.exit?))) {
        let l = h.around(p.cells[0] as usize);
        let spare = h.hollows[l as usize].inflow - p.under.iter().map(|&j| need[j as usize]).sum::<f64>();
        let mut x = s as usize;
        let mut floor = z[x] - GORGE * sat((spare / 10.0) as f32);
        let mut path = vec![];
        while !ends(x) && bed[x] > floor + 5e-4 {
            floor = floor.max(z[x] - GORGE);
            path.push(x);
            x = out[x][0].to as usize;
        }
        // Rivers do not cut below the water they run into.
        if ends(x) {
            floor = floor.max(fill[x]);
        }
        path.retain(|&x| bed[x] > floor + 5e-4);
        if path.first() == Some(&(s as usize)) {
            // As the lake falls, the gorge cuts back through its floor. Otherwise that would be the next rim.
            path.reverse();
            let mut x = p.cells[0];
            while x != NONE && bed[x as usize] > floor + 5e-4 {
                path.push(x as usize);
                x = h.to[x as usize][0].to;
            }
            path.reverse();
        }
        for (k, &x) in path.iter().rev().enumerate() {
            bed[x] = bed[x].min(floor + 2e-5 * k as f32);
        }
        cut |= !path.is_empty();
    }
    cut
}

/// Height of the river beds, given the mean height of the ground and the main valley in it, km.
fn beds(z: &[f32], valley: &[Valley], sea: &[bool]) -> Vec<f32> {
    (0..z.len()).into_par_iter().with_min_len(2048).map(|i| if sea[i] { z[i] } else { z[i] - valley[i].cut }).collect()
}
/// The hollows that the ground alone gives, before any gorge is cut.
pub fn hollows<'a>(g: &'a Grid, z: &[f32], valley: &[Valley], sea: &'a [bool], sl: f32) -> Hollows<'a> {
    Hollows::new(g, z, &beds(z, valley, sea), sea, sl, None)
}

impl Rivers {
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(g: &Grid, z: &[f32], valley: &[Valley], sea: &[bool], sl: f32, runoff: &[f32], loss: &[f32], soak: &[f32]) -> Rivers {
        Rivers::run(g, z, valley, hollows(g, z, valley, sea, sl), sea, sl, runoff, loss, soak)
    }
    /// `z` is the mean height of the ground, `valley` the main valley in it, `first` what `hollows` made of them, `soak` the share of a cell that is
    /// swamp, `runoff` and `loss` (what open water evaporates beyond the land's own evaporation) are in m/yr.
    #[allow(clippy::too_many_arguments)]
    pub fn run(g: &Grid, z: &[f32], valley: &[Valley], first: Hollows, sea: &[bool], sl: f32, runoff: &[f32], loss: &[f32], soak: &[f32]) -> Rivers {
        let n = g.n;
        let cells = || (0..n).into_par_iter().with_min_len(2048);
        let mut bed = beds(z, valley, sea);
        let mut first = Some(first);
        // From m/yr to km^3/yr.
        let flow = |i: usize, x: f32| x as f64 * 1e-3 * g.area[i] as f64;
        let need: Vec<f64> = cells().map(|i| flow(i, loss[i])).collect();
        let rain: Vec<f64> = cells().map(|i| if sea[i] { 0.0 } else { flow(i, runoff[i]) }).collect();
        let mut seen: Option<Vec<f32>> = None;
        for pass in 1.. {
            let mut h = first.take().unwrap_or_else(|| Hollows::new(g, z, &bed, sea, sl, seen.as_deref()));
            h.dry(z, &need);
            // Floodplains take water from the river, so a river through a desert dwindles. Canyons have none, wide valleys do.
            // Swamps stay wet all year.
            let wide: Vec<(f32, f32)> = cells()
                .map(|i| {
                    let walls = 2.0 * (z[i] - bed[i]) / (valley[i].gape * g.dx).max(2.0);
                    (PLAIN / (1.0 + h.slope[i] / 0.002) / g.area[i].sqrt(), 1.0 / (1.0 + walls / WALLED))
                })
                .collect();
            let plain = |i: usize, p: f64| (wide[i].0 * (p as f32).powf(0.4)).min(0.5) * wide[i].1;
            // What the plain and swamps of a cell could take from a flow p, and what they get.
            let want = |i: usize, plain: f32| (WET_TIME * plain + soak[i]) as f64 * need[i];
            let gets = |want: f64, p: f64| p * (1.0 - (-want / p).exp());
            let takes = |i: usize, p: f64| if p > 0.0 { gets(want(i, plain(i, p)), p) } else { 0.0 };
            h.fill(&rain, &takes);
            let (pools, pool) = pools(g, z, &h, &need);
            let mut fill = h.bed.clone();
            let mut out: Vec<[Out; 3]> = cells().map(|i| if sea[i] || pool[i] != NONE { [NO_WAY; 3] } else { h.out(i) }).collect();
            for p in &pools {
                p.cells.iter().for_each(|&c| fill[c as usize] = p.level);
            }
            // Look again if gorges were cut, or if lakes are lower than they were taken for.
            let cut = pass < PASSES && cut_gorges(z, &pools, &h, &need, &fill, &out, |i| sea[i] || pool[i] != NONE, &mut bed);
            if cut || pass == 1 && pools.iter().any(|p| p.exit.is_none()) {
                seen = Some(fill);
                continue;
            }

            // Lakes come right after the cell they spill to, or before all others in their hollow if they spill nowhere.
            let turn = |p: &Pool| p.exit.map_or_else(|| p.cells.iter().map(|&c| 2 * h.rank[c as usize]).min().unwrap(), |s| 2 * h.rank[s as usize] + 1);
            let mut turns: Vec<(u32, usize)> = pools.iter().enumerate().map(|(k, p)| (turn(p), k)).collect();
            turns.sort_unstable();
            let mut turns = turns.into_iter().peekable();
            let mut order = Vec::with_capacity(h.ranked.len());
            for (r, &i) in h.ranked.iter().enumerate() {
                let r = 2 * (r as u32 + 1);
                while let Some((_, k)) = turns.next_if(|t| t.0 <= r) {
                    order.extend(&pools[k].cells);
                }
                if pool[i as usize] == NONE {
                    order.push(i);
                }
            }
            turns.for_each(|(_, k)| order.extend(&pools[k].cells));

            let mut lake = vec![NONE; n];
            let mut lakes = vec![];
            for p in &pools {
                p.cells.iter().zip(&p.to).for_each(|(&c, &to)| out[c as usize][0] = to);
                if p.under.is_empty() {
                    continue;
                }
                p.under.iter().for_each(|&c| lake[c as usize] = lakes.len() as u32);
                let cells = p.cells.iter().copied().filter(|&c| lake[c as usize] == lakes.len() as u32).collect();
                lakes.push(Lake { cells, mouth: p.cells[0], closed: p.exit.is_none(), level: p.level, floor: if p.exit.is_none() { p.floor.clone() } else { vec![] } });
            }
            let depth = cells().map(|i| if lake[i] == NONE { 0.0 } else { (fill[i] - z[i]).max(0.0) }).collect();

            // Water, from the divides down. All of a lake's inflow has arrived by its first cell.
            let mut q = rain.clone();
            let (mut to_sea, mut evaporated, mut inland) = (0.0, 0.0, 0.0);
            let (mut lake_evap, mut banks, mut plains, mut passes) = (vec![0f32; n], vec![0f32; n], vec![0f32; n], vec![0f32; n]);
            for &iu in order.iter().rev() {
                let i = iu as usize;
                let mut pass = q[i];
                if pool[i] == NONE {
                    let mut take = 0.0;
                    if pass > 0.0 {
                        plains[i] = plain(i, pass);
                        let all = want(i, plains[i]);
                        take = gets(all, pass);
                        banks[i] = if all > 0.0 { plains[i] * (take / all) as f32 } else { plains[i] };
                    }
                    lake_evap[i] = (take * 1e3 / g.area[i] as f64) as f32;
                    evaporated += take;
                    pass -= take;
                } else if pools[pool[i] as usize].cells[0] == iu {
                    let p = &pools[pool[i] as usize];
                    // Each cell under water gives off what the air takes up there, or the same part of it where less comes in.
                    let most: f64 = p.under.iter().map(|&j| need[j as usize]).sum();
                    let kept = if p.exit.is_none() { pass } else { most.min(pass) };
                    // Only on a planet without a sea can water be left that neither flows on nor evaporates.
                    let size: f64 = p.under.iter().map(|&j| g.area[j as usize] as f64).sum();
                    for j in p.under.iter().map(|&j| j as usize) {
                        lake_evap[j] = (if most > 0.0 { need[j] * kept / most * 1e3 / g.area[j] as f64 } else { kept * 1e3 / size }) as f32;
                    }
                    evaporated += kept;
                    pass -= kept;
                }
                passes[i] = pass as f32;
                for o in out[i].iter().filter(|o| o.share > 0.0 && o.to != NONE) {
                    q[o.to as usize] += pass * o.share as f64;
                    if sea[o.to as usize] {
                        to_sea += pass * o.share as f64;
                    }
                }
            }
            // Share of each cell's water that ends in a lake.
            let mut lost = vec![0f32; n];
            for i in order.iter().map(|&i| i as usize) {
                let ends = pool[i] != NONE && pools[pool[i] as usize].exit.is_none();
                lost[i] = if ends { 1.0 } else { out[i].iter().filter(|o| o.share > 0.0).map(|o| o.share * lost[o.to as usize]).sum() };
                inland += (lost[i] * g.area[i]) as f64;
            }
            let gorge = cells().map(|i| if sea[i] { 0.0 } else { (z[i] - fill[i]).max(0.0) }).collect();
            let q = cells().map(|i| if sea[i] { 0.0 } else { q[i] as f32 }).collect();
            return Rivers { order, out, fill, gorge, q, pass: passes, sea: sea.to_vec(), depth, lake, lakes, to_sea, evaporated, hold: vec![0.7; n], basin: vec![], lake_evap, plain: plains, banks, inland };
        }
        unreachable!()
    }

    /// Share of each river's water that comes in the northern summer half of the year, given that share
    /// for the runoff of every cell. Lakes even out the flow.
    pub fn summer_flow(&self, g: &Grid, runoff: &[f32], share: &[f32]) -> Vec<f32> {
        let mut had: Vec<f32> = (0..g.n).map(|i| runoff[i] * share[i] * 1e-3 * g.area[i]).collect();
        let mut out = vec![0.5; g.n];
        let mut mouth = vec![NONE; g.n];
        self.lakes.iter().enumerate().for_each(|(k, l)| mouth[l.mouth as usize] = k as u32);
        for &iu in self.order.iter().rev() {
            let i = iu as usize;
            let mut s = if self.q[i] > 0.0 { sat(had[i] / self.q[i]) } else { share[i] };
            if mouth[i] != NONE {
                let l = &self.lakes[mouth[i] as usize];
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

    /// What `sort` needs of every land cell, in the order in which it takes them. Rivers run through cells that lie far apart in memory, and mud
    /// is carried down them many times a step.
    pub fn links(&self, g: &Grid, z: &[f32]) -> Vec<Link> {
        self.order.par_iter().with_min_len(1024).map(|&iu| {
            let i = iu as usize;
            let (a, lake) = (g.area[i] as f64, self.lake[i] != NONE);
            let mut l = Link { i: iu, lake, to: [NONE; 3], share: [0.0; 3], all: 0.0, slows: 1.0, room: 0.0 };
            for (k, o) in self.out[i].iter().enumerate() {
                l.all += o.share as f64;
                if o.share > 0.0 && o.to != NONE {
                    (l.to[k], l.share[k]) = (o.to, o.share);
                }
            }
            if lake {
                l.room = ((self.fill[i] - z[i]) / REBOUND_SED).max(0.0) as f64 * a * RHO[SEDIMENT];
            } else {
                l.room = self.basin.get(i).copied().unwrap_or(0.0);
                // Discharge as an area of average runoff.
                let reach = (self.q[i] as f64 * 1e3 / R0).max(0.02 * a);
                l.slows = 1.0 + self.hold[i] as f64 * a / reach;
            }
            l
        }).collect()
    }
    /// Carry each cell's eroded and dissolved mass (Gt) downstream. Nothing is made or lost.
    #[cfg(test)]
    pub fn carry(&self, g: &Grid, z: &[f32], solid: &[f64], dissolved: &[f64]) -> Carried {
        self.sort(g, z, &self.links(g, z), solid.to_vec(), dissolved.to_vec(), vec![])
    }
    /// The same, and keep track of the part of `load` that is sand, `grit`. An empty list saves the work, as it does for the dissolved mass, `sol`.
    pub fn sort(&self, g: &Grid, z: &[f32], links: &[Link], mut load: Vec<f64>, mut sol: Vec<f64>, mut grit: Vec<f64>) -> Carried {
        let (mut drop, mut caught, mut laid) = (vec![0f64; g.n], vec![0f64; if self.basin.is_empty() { 0 } else { g.n }], vec![0f64; grit.len()]);
        let (salty, sorted) = (!sol.is_empty(), !grit.is_empty());
        for l in links.iter().rev() {
            let i = l.i as usize;
            let mut pass = std::mem::take(&mut load[i]);
            let mut salt = if salty { std::mem::take(&mut sol[i]) } else { 0.0 };
            let had = pass;
            let mut coarse = if sorted { std::mem::take(&mut grit[i]) } else { 0.0 };
            if l.lake {
                let lake = &self.lakes[self.lake[i] as usize];
                let d = (pass * LAKE_TRAP).min(l.room);
                drop[i] += d;
                pass -= d;
                if lake.closed && lake.mouth == l.i {
                    // Mud and salt that cannot leave level the lowest ground of the basin.
                    let floor = if lake.floor.is_empty() { &lake.cells } else { &lake.floor };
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
                if l.room > 0.0 {
                    caught[i] = (pass * LAKE_TRAP).min(l.room);
                    drop[i] += caught[i];
                    pass -= caught[i];
                }
                let rest = pass / l.slows;
                drop[i] += pass - rest;
                pass = rest;
            }
            if sorted {
                let s = sand::sift_river(had - pass, had, coarse);
                laid[i] += s;
                coarse -= s;
            }
            // Single-precision shares add up to one only to seven digits.
            for (&to, &share) in l.to.iter().zip(&l.share).filter(|x| *x.0 != NONE) {
                load[to as usize] += pass * share as f64 / l.all;
                if salty {
                    sol[to as usize] += salt * share as f64 / l.all;
                }
                if sorted {
                    grit[to as usize] += coarse * share as f64 / l.all;
                }
            }
        }
        caught.resize(g.n, 0.0);
        // Only sea cells still hold anything.
        Carried { drop, caught, solution: sol.iter().sum(), sea: load, sand: laid, sea_sand: grit }
    }

    /// Thickness (km) each land cell loses, before anything settles there. `k` is erodibility times
    /// the time step, `rebound` and `rho` belong to the rock at the surface, and `other` is what
    /// hillslopes and glaciers remove.
    #[allow(clippy::too_many_arguments)]
    pub fn incise(&self, g: &Grid, z: &[f32], links: &[Link], sl: f32, k: &[f32], rebound: &[f32], rho: &[f32], other: &[f32]) -> Vec<f32> {
        let mut e = vec![0f32; g.n];
        let mut settled = vec![0f32; g.n];
        let mut zn: Vec<f32> = (0..g.n).map(|i| if self.sea[i] { sl } else { z[i] + self.depth[i] }).collect();
        // How hard each river cuts towards each place it runs to stays the same throughout.
        struct Cut {
            i: u32,
            to: [u32; 3],
            pull: [f32; 3],
            all: f32,
        }
        let cuts: Vec<Cut> = self.order.par_iter().with_min_len(1024).filter(|&&i| self.lake[i as usize] == NONE).map(|&iu| {
            let i = iu as usize;
            let c = k[i] * self.q[i].sqrt() * rebound[i];
            let mut cut = Cut { i: iu, to: [iu; 3], pull: [0.0; 3], all: 0.0 };
            for (k, o) in self.out[i].iter().enumerate().filter(|(_, o)| o.share > 0.0) {
                (cut.to[k], cut.pull[k]) = (o.to, c * o.share / o.dist);
                cut.all += cut.pull[k];
            }
            cut
        }).collect();
        let cells = || (0..g.n).into_par_iter().with_min_len(2048);
        for _ in 0..ITERATIONS {
            for &Cut { i, to, pull, all } in &cuts {
                let i = i as usize;
                let b = pull.iter().zip(to).fold(0.0, |s, (x, j)| s + x * zn[j as usize]);
                // Count what settles as its weight in surface rock. Were it to raise the bed more
                // than cutting the same mass lowers it, erosion would feed itself.
                let top = z[i] + (settled[i] * RHO[SEDIMENT] as f32 / rho[i] - other[i]) * rebound[i];
                zn[i] = ((top + b) / (1.0 + all)).min(top);
                e[i] = other[i] + (top - zn[i]) / rebound[i];
            }
            let solid: Vec<f64> = cells().map(|i| (e[i] * g.area[i]) as f64 * rho[i] as f64 * (1.0 - DISSOLVED)).collect();
            let drop = self.sort(g, z, links, solid, vec![], vec![]).drop;
            settled = cells().map(|i| (drop[i] / (g.area[i] as f64 * RHO[SEDIMENT])) as f32).collect();
        }
        e
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
            let e = v.incise(&g, &z, &v.links(&g, &z), 0.0, &k, &reb, &rho, &no);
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

    /// Finer grids show more small streams, which cut less. The same land under the same uplift once ended up 1.2 times as high on cells half as wide,
    /// so 120 km cells wore a planet down a sixth more slowly than 240 km cells.
    #[test]
    fn rivers_wear_land_down_alike_on_any_grid() {
        let height = |level: u32, size: f32| {
            let g = Grid::new(level);
            let n = g.n;
            let mut z: Vec<f32> = island(&g, |x| x).iter().zip(&g.pos).map(|(&x, &p)| if x + 300.0 * fbm(p * 5.0, 3, 5) < size { 0.2 + 0.1 * fbm(p * 4.0, 9, 7).abs() } else { -1.0 }).collect();
            // Soft rock that rises fast, so that both are in balance soon. How high the land gets depends only on the one over the other.
            let (up, hard) = (0.02, 80.0 * surface::unseen_streams(g.dx));
            let (run, loss, k, reb, rho, no) = (vec![0.25; n], vec![0.0; n], vec![hard; n], vec![REBOUND; n], vec![RHO[0] as f32; n], vec![0.0; n]);
            let mut left = (0f64, 0f64);
            for _ in 0..100 {
                let v = rivers(&g, &z, &below(&z), 0.0, &run, &loss);
                let e = v.incise(&g, &z, &v.links(&g, &z), 0.0, &k, &reb, &rho, &no);
                let m: Vec<f64> = (0..n).map(|i| (e[i] * g.area[i]) as f64 * RHO[0]).collect();
                let c = v.carry(&g, &z, &m.iter().map(|m| m * (1.0 - DISSOLVED)).collect::<Vec<_>>(), &m.iter().map(|m| m * DISSOLVED).collect::<Vec<_>>());
                for &i in &v.order {
                    let i = i as usize;
                    z[i] += (up - e[i] + (c.drop[i] / (g.area[i] as f64 * RHO[0])) as f32) * REBOUND;
                }
                left = (c.sea.iter().sum::<f64>() + c.solution, v.order.iter().map(|&i| (up * g.area[i as usize]) as f64 * RHO[0]).sum());
            }
            assert!((left.0 / left.1 - 1.0).abs() < 0.05, "level {level} is not in balance: {:.0} of {:.0} Gt leave", left.0, left.1);
            let land: Vec<usize> = (0..n).filter(|&i| z[i] > 0.0).collect();
            1e3 * land.iter().map(|&i| z[i] * g.area[i]).sum::<f32>() / land.iter().map(|&i| g.area[i]).sum::<f32>()
        };
        for size in [1300.0, 2500.0] {
            let high = [4, 5, 6].map(|l| height(l, size));
            println!("land {:.0} km across is {high:.0?} m high on cells of 480, 240 and 120 km", 2.0 * size);
            assert!(high.iter().all(|h| (h / high[1] - 1.0).abs() < 0.05), "{high:?} m");
        }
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
            let e = v.incise(&g, &z, &v.links(&g, &z), 0.0, &k, &vec![REBOUND_SED; n], &vec![RHO[SEDIMENT] as f32; n], &vec![0.0; n]);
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
            let c = v.sort(&g, &z, &v.links(&g, &z), mass.clone(), salt.clone(), sand.clone());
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
        assert!(worst.0 < 1.02, "cell {} of planet {} evaporates {} times what the air takes up", worst.2, worst.1, worst.0);
    }

    /// Forty rough planets full of hollows, some places wet and some dry, with rivers in valleys, so their water can lie below the shore
    /// of a lake.
    fn rough_planets(look: impl FnMut(&Grid, u32, &[f32], &Rivers, &World)) {
        rough(0.6, 1.0, look);
    }
    struct World {
        z: Vec<f32>,
        run: Vec<f32>,
        loss: Vec<f32>,
    }
    fn rough(height: f32, dry: f32, mut look: impl FnMut(&Grid, u32, &[f32], &Rivers, &World)) {
        let g = Grid::new(4);
        for seed in 0..40 {
            let z: Vec<f32> = g.pos.iter().map(|&p| height + 1.6 * fbm(p * 5.0, seed, 4)).collect();
            let valley: Vec<Valley> = g.pos.iter().map(|&p| Valley { cut: (0.4 * fbm(p * 9.0, seed ^ 5, 2)).max(0.0), gape: 0.1, scour: 0.0 }).collect();
            let run: Vec<f32> = g.pos.iter().map(|&p| (0.25 + 0.9 * fbm(p * 3.0, seed ^ 91, 3)).max(0.0)).collect();
            let loss: Vec<f32> = g.pos.iter().map(|p| dry * (0.2 + 1.8 * (1.0 - p.y * p.y))).collect();
            let v = Rivers::new(&g, &z, &valley, &below(&z), 0.0, &run, &loss, &vec![0.0; g.n]);
            // The water as the map shows it: on the ground, or deep in a canyon.
            let top: Vec<f32> = (0..g.n).map(|i| if z[i] <= 0.0 { 0.0 } else { z[i] + v.depth[i] - v.gorge[i] }).collect();
            look(&g, seed, &top, &v, &World { z, run, loss });
        }
    }

    /// The last lakes to be fitted rose while the rivers that enter them stayed where they were, up to 79 m lower. No river may
    /// climb to its lake.
    #[test]
    fn rivers_do_not_climb_into_lakes_that_have_grown() {
        rough_planets(|g, seed, top, v, _| {
            for i in (0..g.n).filter(|&i| !v.sea[i] && v.q[i] > 0.0) {
                for o in v.out[i].iter().filter(|o| o.share > 0.0 && o.to != NONE) {
                    let up = top[o.to as usize] - top[i];
                    assert!(up < 1e-3, "a river of planet {seed} climbs {:.1} m", up * 1e3);
                }
            }
        });
    }

    /// A growing lake left out the small lakes on its own floor and rose instead, up to 1.7 km above water right beside it. Water
    /// runs down: whatever touches a closed lake must be at least as high as the lake.
    #[test]
    fn no_lake_stands_above_what_lies_beside_it() {
        let mut shores = 0;
        rough_planets(|g, seed, top, v, _| {
            for (k, l) in v.lakes.iter().enumerate().filter(|(_, l)| l.closed) {
                for &i in l.cells.iter().filter(|&&i| v.depth[i as usize] > 0.0) {
                    for &j in g.nb(i as usize).iter().filter(|&&j| v.lake[j as usize] != k as u32) {
                        let over = l.level - top[j as usize].max(v.fill[j as usize]);
                        assert!(over < 1e-3, "a lake of planet {seed} stands {:.1} m above cell {j} beside it", over * 1e3);
                        shores += 1;
                    }
                }
            }
        });
        assert!(shores > 1000, "only {shores} shores were checked");
    }

    /// Lakes were once fitted to their water in rounds. Some that had overflowed in an early round stayed full to the brim although
    /// too little reached them later. A lake must cover just the ground from which the air takes up what comes in.
    #[test]
    fn every_lake_is_as_large_as_its_water_allows() {
        let (mut ends, mut heads) = (0, 0);
        rough_planets(|g, seed, _, v, w| {
            for l in &v.lakes {
                let comes = v.q[l.mouth as usize] as f64;
                let need = |cells: &[u32]| cells.iter().map(|&i| (w.loss[i as usize] * 1e-3 * g.area[i as usize]) as f64).sum::<f64>();
                let mut cells = l.cells.clone();
                cells.sort_by(|&a, &b| w.z[a as usize].total_cmp(&w.z[b as usize]));
                let (most, least) = (need(&cells), need(&cells[..cells.len() - 1]));
                if l.closed {
                    ends += 1;
                    assert!(comes <= most * 1.0001 && comes >= least * 0.9999, "a lake of planet {seed} gets {comes} km3 and should get {least} to {most}");
                } else {
                    heads += 1;
                    assert!(comes > most * 0.9999, "a lake of planet {seed} overflows with {comes} of {most} km3");
                }
            }
        });
        assert!(ends > 1000 && heads > 500, "{ends} lakes end rivers, {heads} feed them");
    }

    /// Water, mud and salt around lakes in valleys, and on planets without any sea, where all water must evaporate, even if the air
    /// can hardly take it up.
    #[test]
    fn nothing_is_lost_around_lakes() {
        for (height, dry) in [(0.6, 1.0), (3.0, 1.0), (3.0, 0.02)] {
            let mut land = 0;
            rough(height, dry, |g, seed, _, v, w| {
                let mut place = vec![usize::MAX; g.n];
                v.order.iter().enumerate().for_each(|(k, &i)| place[i as usize] = k);
                for &i in &v.order {
                    let i = i as usize;
                    let ways: Vec<&Out> = v.out[i].iter().filter(|o| o.share > 0.0 && o.to != NONE).collect();
                    assert!(ways.is_empty() || (ways.iter().map(|o| o.share).sum::<f32>() - 1.0).abs() < 1e-5);
                    assert!(ways.iter().all(|o| v.sea[o.to as usize] || place[o.to as usize] < place[i]), "water runs in a circle on planet {seed}");
                    assert!(!ways.is_empty() || v.lake[i] != NONE && v.lakes[v.lake[i] as usize].closed, "water vanishes on planet {seed}");
                }
                land += v.order.len();
                assert_eq!(v.order.len(), v.sea.iter().filter(|s| !**s).count());
                let fell: f64 = v.order.iter().map(|&i| (w.run[i as usize] * 1e-3 * g.area[i as usize]) as f64).sum();
                assert!(((v.to_sea + v.evaporated) / fell - 1.0).abs() < 1e-5, "{} + {} of {fell} km3 are left", v.to_sea, v.evaporated);
                let gone: f64 = (0..g.n).map(|i| (v.lake_evap[i] * 1e-3 * g.area[i]) as f64).sum();
                assert!((gone / v.evaporated - 1.0).abs() < 1e-5, "{gone} of {} km3 evaporate somewhere", v.evaporated);
                let mass: Vec<f64> = (0..g.n).map(|i| if v.sea[i] { 0.0 } else { g.area[i] as f64 }).collect();
                let c = v.carry(g, &w.z, &mass, &mass);
                let end = c.drop.iter().sum::<f64>() + c.sea.iter().sum::<f64>() + c.solution;
                assert!((end / mass.iter().sum::<f64>() / 2.0 - 1.0).abs() < 1e-9, "{end} Gt are left on planet {seed}");
            });
            assert!((land == 40 * 2562) == (height > 2.0), "{land} cells of land");
        }
    }

    /// Mud that a river brings to a small lake in a wide dry basin levels the lowest ground of the basin, not just the lake.
    #[test]
    fn mud_levels_the_floor_of_a_dry_basin() {
        let g = Grid::new(5);
        let z = island(&g, |x| if x < 1500.0 { 0.5 + x * 2e-4 } else if x < 2500.0 { 0.8 - (x - 1500.0) * 5e-4 } else { -2.0 });
        let v = rivers(&g, &z, &below(&z), 0.0, &vec![0.05; g.n], &vec![3.0; g.n]);
        let l = v.lakes.iter().filter(|l| l.closed).max_by_key(|l| l.floor.len()).unwrap();
        assert!(l.floor.len() > 8 * l.cells.len(), "the basin has {} cells, its lake {}", l.floor.len(), l.cells.len());
        let mass: Vec<f64> = (0..g.n).map(|i| if v.sea[i] { 0.0 } else { 0.05 * g.area[i] as f64 * RHO[SEDIMENT] }).collect();
        let c = v.carry(&g, &z, &mass, &vec![0.0; g.n]);
        // Rivers also drop mud on their way, so look at the lowest ground only.
        let after = |i: u32| z[i as usize] + (c.drop[i as usize] / (g.area[i as usize] as f64 * RHO[SEDIMENT])) as f32 * REBOUND_SED;
        let low = &l.floor[..2 * l.cells.len()];
        let (least, most) = low.iter().map(|&i| after(i)).fold((9f32, 0f32), |(a, b), h| (a.min(h), b.max(h)));
        assert!(most - least < 0.02, "the lowest ground is left with {:.0} m of relief", (most - least) * 1e3);
    }

    /// The sea once ran through any valley that reached just below its level, and filled a dry basin behind it. The valley then silted up,
    /// and the basin was dry again in the next step.
    #[test]
    fn a_valley_does_not_let_the_sea_into_a_dry_basin() {
        let g = Grid::new(5);
        let z = island(&g, |x| if x < 1200.0 { -0.4 + x * 1e-4 } else if x < 2000.0 { 0.2 } else { -2.0 });
        let sea = super::super::crust::reached(&g, &z, 0.0);
        let lake = |bed: f32| {
            let valley: Vec<Valley> = z.iter().map(|&z| Valley { cut: (z - bed).max(0.0), gape: 0.1, scour: 0.0 }).collect();
            let v = Rivers::new(&g, &z, &valley, &sea, 0.0, &vec![0.1; g.n], &vec![2.0; g.n], &vec![0.0; g.n]);
            let wide = v.lakes.iter().max_by_key(|l| l.cells.len()).unwrap();
            assert!(wide.closed && wide.level < -0.2, "the basin's lake stands at {:.0} m", wide.level * 1e3);
            wide.level
        };
        let (above, below) = (lake(0.01), lake(-0.01));
        assert!((above - below).abs() < 0.02, "a few metres of valley should not matter: {above} and {below} km");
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
