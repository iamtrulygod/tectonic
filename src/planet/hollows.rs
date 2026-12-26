//! How full every hollow in the ground is, and which way water runs around it.
//!
//! The ground alone settles where water runs, from higher river beds to lower ones. Hollows form a tree: two that share a rim lie in
//! a larger one (depression hierarchy, Barnes, Callaghan & Wickert 2020). Water then only ever adds up. A hollow that gets more than the
//! air takes from it fills to its rim and spills into whatever lies beyond; when all sides of a rim are full, they join into one lake
//! (Fill-Spill-Merge, Barnes, Callaghan & Wickert 2021, with evaporation in place of the volume of water). As no lake acts back on the
//! rivers above it, one sweep from the divides down is enough, plus the overflow of each lake.
use super::*;
use rivers::{NO_WAY, Out};
use std::collections::BinaryHeap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    /// The hollows inside it have not joined yet.
    Apart,
    Filling,
    Full,
    /// Part of the lake in the hollow around it.
    Joined,
}

pub struct Hollow {
    /// The hollow around it, if beyond the rim water does not lead to the sea.
    pub parent: u32,
    /// Lowest cell of its rim and the height of the river bed there. A planet without a sea has one hollow without a rim.
    pub spill: u32,
    pub rim: f32,
    pub kids: Vec<u32>,
    /// Its cells that are in none of its kids, lowest bed first.
    pub cells: Vec<u32>,
    pub state: State,
    /// What the air can take from it when it is full, km^3/yr, and whether any ground is under water then.
    pub demand: f64,
    pub floods: bool,
    /// Water that reaches its lake, and what rivers in `cells` lose on their way there.
    pub inflow: f64,
    taken: f64,
}

/// A cell where hollows meet: for each of its neighbours the hollow it lies in (NONE leads to the sea) and what it was sent.
struct Saddle {
    side: [u32; 6],
    gave: [f64; 6],
}

pub struct Hollows<'a> {
    g: &'a Grid,
    sea: &'a [bool],
    /// Height of the water in river beds, km: the bed, or the sea's level where that reaches inland.
    pub bed: Vec<f32>,
    /// Land from low to high, and each cell's place in it, counted from 1. The sea has 0.
    pub ranked: Vec<u32>,
    pub rank: Vec<u32>,
    pub hollows: Vec<Hollow>,
    /// The smallest hollow that a cell lies in, or NONE.
    home: Vec<u32>,
    /// Where water runs from each cell, as far as the ground decides it, and how steeply.
    pub to: Vec<[Out; 3]>,
    pub slope: Vec<f32>,
    saddles: Vec<Saddle>,
    saddle: Vec<u32>,
    /// Water that has reached each cell, what it has lost to its banks, and what it has sent on, km^3/yr.
    q: Vec<f64>,
    take: Vec<f64>,
    sent: Vec<f64>,
    drowned: Vec<bool>,
    /// Cells with news to pass on, by rank, and hollows to look at.
    news: BinaryHeap<u32>,
    told: Vec<bool>,
    judge: Vec<u32>,
}

impl<'a> Hollows<'a> {
    /// `z` is the mean height of the ground, `bed` that of the river in it. `seen` are the levels of lakes as far as they are known; otherwise hollows look full from higher ground.
    pub fn new(g: &'a Grid, z: &[f32], bed: &[f32], sea: &'a [bool], sl: f32, seen: Option<&[f32]>) -> Self {
        let n = g.n;
        let mut bed = bed.to_vec();
        // The sea backs up into valleys that lie below its level, but does not run through them into basins: whatever ground it
        // floods is sea already.
        let mut far = vec![u32::MAX; n];
        bed.par_iter_mut().zip(&mut far).with_min_len(4096).zip(sea).for_each(|((bed, far), sea)| if *sea { (*bed, *far) = (sl, 0) });
        let mut coast: Vec<u32> = (0..n as u32).into_par_iter().with_min_len(2048).filter(|&i| sea[i as usize] && g.nb(i as usize).iter().any(|&j| !sea[j as usize])).collect();
        for step in 1.. {
            let mut next = vec![];
            for &i in &coast {
                for &j in g.nb(i as usize) {
                    if far[j as usize] == u32::MAX && bed[j as usize] <= sl && z[j as usize] > sl {
                        next.push(j);
                        (far[j as usize], bed[j as usize]) = (step, sl);
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            coast = next;
        }
        // From the lowest bed up, then from the sea inland.
        let key = |i: u32| ((rising(bed[i as usize]) as u64) << 32 | far[i as usize] as u64, i);
        let mut keys: Vec<(u64, u32)> = (0..n as u32).into_par_iter().with_min_len(2048).filter(|&i| !sea[i as usize]).map(key).collect();
        keys.par_sort_unstable();
        let ranked: Vec<u32> = keys.into_iter().map(|k| k.1).collect();
        let mut rank = vec![0; n];
        ranked.iter().enumerate().for_each(|(k, &i)| rank[i as usize] = k as u32 + 1);

        let mut s = Hollows {
            g,
            sea,
            bed,
            ranked,
            rank,
            hollows: vec![],
            home: vec![NONE; n],
            to: vec![[NO_WAY; 3]; n],
            slope: vec![0.0; n],
            saddles: vec![],
            saddle: vec![NONE; n],
            q: vec![0.0; n],
            take: vec![0.0; n],
            sent: vec![0.0; n],
            drowned: vec![false; n],
            news: BinaryHeap::new(),
            told: vec![false; n],
            judge: vec![],
        };
        s.nest();
        let ways: Vec<_> = s.ranked.par_iter().with_min_len(1024).map(|&i| s.point(i as usize, seen)).collect();
        for (&i, way) in s.ranked.iter().zip(ways) {
            (s.to[i as usize], s.slope[i as usize]) = way;
        }
        s
    }
    /// Note what the air can take from each hollow when it is full, given what it can take from open water on each cell, km^3/yr.
    pub fn dry(&mut self, z: &[f32], need: &[f64]) {
        for i in (0..z.len()).filter(|&i| self.home[i] != NONE) {
            // The smallest hollow that puts this ground under water.
            let mut m = self.home[i];
            while m != NONE && z[i] >= self.hollows[m as usize].rim {
                m = self.hollows[m as usize].parent;
            }
            if m != NONE {
                self.hollows[m as usize].demand += need[i];
                self.hollows[m as usize].floods = true;
            }
        }
        for k in 0..self.hollows.len() {
            let (p, demand, floods) = (self.hollows[k].parent, self.hollows[k].demand, self.hollows[k].floods);
            if p != NONE {
                self.hollows[p as usize].demand += demand;
                self.hollows[p as usize].floods |= floods;
            }
        }
    }

    /// Build the tree of hollows, adding cells from the lowest up.
    fn nest(&mut self) {
        // The largest hollow found so far around each, or NONE once it touches ground that leads to the sea.
        let mut up: Vec<u32> = vec![];
        fn top(up: &mut [u32], mut m: u32) -> u32 {
            while m != NONE && up[m as usize] != m {
                let next = up[m as usize];
                if next != NONE {
                    up[m as usize] = up[next as usize];
                }
                m = next;
            }
            m
        }
        for k in 0..self.ranked.len() {
            let iu = self.ranked[k];
            let i = iu as usize;
            let mut side = [NONE; 6];
            let (mut met, mut n) = ([NONE; 6], 0);
            let mut leads_out = false;
            for (k, &j) in self.g.nb(i).iter().enumerate().filter(|(_, &j)| self.rank[j as usize] < self.rank[i]) {
                side[k] = top(&mut up, self.home[j as usize]);
                leads_out |= side[k] == NONE;
                if side[k] != NONE && !met[..n].contains(&side[k]) {
                    met[n] = side[k];
                    n += 1;
                }
            }
            let met = &met[..n];
            if met.len() + leads_out as usize > 1 {
                self.saddle[i] = self.saddles.len() as u32;
                self.saddles.push(Saddle { side, gave: [0.0; 6] });
                met.iter().for_each(|&m| (self.hollows[m as usize].spill, self.hollows[m as usize].rim) = (iu, self.bed[i]));
            }
            if leads_out {
                met.iter().for_each(|&m| up[m as usize] = NONE);
                continue;
            }
            if let &[m] = met {
                self.home[i] = m;
                self.hollows[m as usize].cells.push(iu);
                continue;
            }
            let new = self.hollows.len() as u32;
            self.home[i] = new;
            up.push(new);
            for &m in met {
                up[m as usize] = new;
                self.hollows[m as usize].parent = new;
            }
            let state = if met.is_empty() { State::Filling } else { State::Apart };
            self.hollows.push(Hollow { parent: NONE, spill: NONE, rim: f32::INFINITY, kids: met.to_vec(), cells: vec![iu], state, demand: 0.0, floods: false, inflow: 0.0, taken: 0.0 });
        }
    }

    /// How high the water in cell `j` looks from its higher neighbour `i`.
    fn height(&self, i: usize, j: usize, seen: Option<&[f32]>) -> f32 {
        let (mut h, mut m) = (self.bed[j], self.home[j]);
        while m != NONE {
            let l = &self.hollows[m as usize];
            if l.spill == NONE || self.rank[l.spill as usize] >= self.rank[i] {
                break;
            }
            (h, m) = (l.rim, l.parent);
        }
        seen.map_or(h, |s| h.min(s[j].max(self.bed[j])))
    }

    /// Share the water of a cell among up to three lower neighbours in proportion to slope^4. Also gives the mean slope.
    fn point(&self, i: usize, seen: Option<&[f32]>) -> ([Out; 3], f32) {
        let mut best = [(0f32, NONE, 1f32); 3];
        for (k, &j) in self.g.nb(i).iter().enumerate().filter(|(_, &j)| self.rank[j as usize] < self.rank[i]) {
            let s = (self.bed[i] - self.height(i, j as usize, seen)).max(1e-6) / self.g.dist[i][k];
            if s > best[2].0 {
                best[2] = (s, j, self.g.dist[i][k]);
                best.sort_by(|a, b| b.0.total_cmp(&a.0));
            }
        }
        if best[0].1 == NONE {
            return ([NO_WAY; 3], 0.0);
        }
        let w = best.map(|b| (b.0 / best[0].0).powi(4)).map(|w| if w < 0.05 { 0.0 } else { w });
        let sum: f32 = w.iter().sum();
        (std::array::from_fn(|k| Out { to: best[k].1, share: w[k] / sum, dist: best[k].2 }), (0..3).map(|k| w[k] / sum * best[k].0).sum())
    }

    /// The hollow whose lake covers a drowned cell or a pit.
    pub fn around(&self, i: usize) -> u32 {
        let mut m = self.home[i];
        while m != NONE && self.hollows[m as usize].state == State::Joined {
            m = self.hollows[m as usize].parent;
        }
        m
    }
    fn is_pit(&self, i: usize) -> bool {
        self.to[i][0].to == NONE
    }

    /// Let `runoff` (km^3/yr from each cell) run down until every hollow is full or evaporates what it gets. `takes(i, p)` is what the banks
    /// take from a flow p.
    pub fn fill(&mut self, runoff: &[f64], takes: &impl Fn(usize, f64) -> f64) {
        for k in (0..self.ranked.len()).rev() {
            let i = self.ranked[k] as usize;
            self.q[i] += runoff[i];
            if self.is_pit(i) {
                self.hollows[self.home[i] as usize].inflow += self.q[i];
                continue;
            }
            self.lose(i, takes(i, self.q[i]));
            self.sent[i] = self.q[i] - self.take[i];
            for o in self.to[i].iter().filter(|o| o.share > 0.0) {
                let part = self.sent[i] * o.share as f64;
                self.q[o.to as usize] += part;
                if self.saddle[i] != NONE {
                    self.saddles[self.saddle[i] as usize].gave[self.g.nb(i).iter().position(|&j| j == o.to).unwrap()] += part;
                }
            }
        }
        self.judge = (0..self.hollows.len() as u32).rev().filter(|&m| self.hollows[m as usize].state == State::Filling).collect();
        loop {
            // Whether a hollow is full can only be told when no water is still on its way.
            while let Some(r) = self.news.pop() {
                let i = self.ranked[r as usize - 1] as usize;
                self.told[i] = false;
                if self.drowned[i] {
                    continue;
                }
                if self.saddle[i] != NONE {
                    self.meet(i, takes);
                    continue;
                }
                self.lose(i, takes(i, self.q[i]));
                let more = self.q[i] - self.take[i] - self.sent[i];
                self.sent[i] += more;
                for o in self.to[i].into_iter().filter(|o| o.share > 0.0) {
                    self.give(o.to as usize, more * o.share as f64);
                }
            }
            let Some(m) = self.judge.pop() else { break };
            let l = &mut self.hollows[m as usize];
            let water = l.inflow + l.taken;
            if l.state == State::Filling && water >= l.demand && (water > 0.0 || !l.floods) {
                l.state = State::Full;
                // Rivers and plains in it are under water now, so they take nothing.
                (l.inflow, l.taken) = (water, 0.0);
                for &c in &l.cells {
                    self.drowned[c as usize] = true;
                    self.take[c as usize] = 0.0;
                }
                let spill = l.spill;
                self.tell(spill);
            }
        }
    }

    fn lose(&mut self, i: usize, take: f64) {
        if self.home[i] != NONE {
            self.hollows[self.home[i] as usize].taken += take - self.take[i];
        }
        self.take[i] = take;
    }
    fn tell(&mut self, i: u32) {
        if i != NONE && !std::mem::replace(&mut self.told[i as usize], true) {
            self.news.push(self.rank[i as usize]);
        }
    }
    /// More water reaches cell `i`.
    fn give(&mut self, i: usize, more: f64) {
        if self.sea[i] {
            return;
        }
        if !self.drowned[i] && !self.is_pit(i) {
            self.q[i] += more;
            self.tell(i as u32);
            return;
        }
        let m = self.around(i);
        let l = &mut self.hollows[m as usize];
        l.inflow += more;
        if l.state == State::Full {
            let spill = l.spill;
            self.tell(spill);
        } else {
            self.judge.push(m);
        }
    }

    /// Water a full hollow at saddle `s` gets from elsewhere, less what it evaporates.
    fn surplus(&self, s: &Saddle, m: u32) -> f64 {
        let own: f64 = (0..6).filter(|&k| s.side[k] == m).map(|k| s.gave[k]).sum();
        let l = &self.hollows[m as usize];
        l.inflow - own - l.demand
    }
    fn is_full(&self, m: u32) -> bool {
        m != NONE && self.hollows[m as usize].state == State::Full
    }

    /// Share `left` among the neighbours of saddle `i` as the ground has it, but give full hollows no more than they still
    /// evaporate. None if all sides are full.
    fn allot(&self, i: usize, mut left: f64) -> Option<[f64; 6]> {
        let s = &self.saddles[self.saddle[i] as usize];
        let nb = self.g.nb(i);
        let low = |k: usize| self.rank[nb[k] as usize] < self.rank[i];
        let mut part = [0f64; 6];
        nb.iter().enumerate().for_each(|(k, j)| part[k] = self.to[i].iter().find(|o| o.to == *j).map_or(0.0, |o| o.share as f64));
        let mut done = [false; 6];
        let mut give = [0f64; 6];
        loop {
            let mut open: Vec<usize> = (0..nb.len()).filter(|&k| part[k] > 0.0 && !done[k]).collect();
            if open.is_empty() {
                let k = (0..nb.len()).filter(|&k| low(k) && !done[k]).min_by(|&a, &b| self.bed[nb[a] as usize].total_cmp(&self.bed[nb[b] as usize]))?;
                part[k] = 1.0;
                open.push(k);
            }
            let sum: f64 = open.iter().map(|&k| part[k]).sum();
            let over = open.iter().copied().filter(|&k| self.is_full(s.side[k])).find_map(|k| {
                let gets = left * open.iter().filter(|&&j| s.side[j] == s.side[k]).map(|&j| part[j]).sum::<f64>() / sum;
                let room = (-self.surplus(s, s.side[k])).max(0.0);
                (gets >= room).then_some((k, room))
            });
            if let Some((k, room)) = over {
                give[k] += room;
                left -= room;
                (0..nb.len()).filter(|&j| s.side[j] == s.side[k] && low(j)).for_each(|j| done[j] = true);
                continue;
            }
            for &k in &open {
                // A full hollow takes it all in one place, so that no more than three ways lead from here.
                let k_ = if self.is_full(s.side[k]) { *open.iter().find(|&&j| s.side[j] == s.side[k]).unwrap() } else { k };
                give[k_] += left * part[k] / sum;
            }
            return Some(give);
        }
    }

    /// Water at a cell where hollows meet: its own and what the full ones among them spill.
    fn meet(&mut self, i: usize, takes: &impl Fn(usize, f64) -> f64) {
        let at = self.saddle[i] as usize;
        let s = &self.saddles[at];
        let mut full: Vec<u32> = s.side.iter().copied().filter(|&m| self.is_full(m)).collect();
        full.sort_unstable();
        full.dedup();
        let water = self.q[i] + full.iter().map(|&m| self.surplus(s, m).max(0.0)).sum::<f64>();
        let take = takes(i, water);
        let Some(give) = self.allot(i, water - take) else {
            // All sides are full. They join, and this cell is under water too.
            let all = self.q[i] + full.iter().map(|&m| self.surplus(s, m) + self.hollows[m as usize].demand).sum::<f64>();
            self.lose(i, 0.0);
            self.drowned[i] = true;
            full.iter().for_each(|&m| self.hollows[m as usize].state = State::Joined);
            let p = &mut self.hollows[self.home[i] as usize];
            (p.state, p.inflow) = (State::Filling, all);
            self.judge.push(self.home[i]);
            return;
        };
        let side = s.side;
        self.lose(i, take);
        let gave = std::mem::replace(&mut self.saddles[at].gave, give);
        for k in 0..self.g.nb(i).len() {
            if self.is_full(side[k]) {
                self.hollows[side[k] as usize].inflow += give[k] - gave[k];
            } else if give[k] > gave[k] {
                self.give(self.g.nb(i)[k] as usize, give[k] - gave[k]);
            }
        }
    }

    /// Where the water of a cell runs in the end, unless it is under water.
    pub fn out(&self, i: usize) -> [Out; 3] {
        if self.saddle[i] == NONE {
            return self.to[i];
        }
        let gave = self.saddles[self.saddle[i] as usize].gave;
        let give = if gave.iter().sum::<f64>() > 0.0 { gave } else { self.allot(i, 1.0).unwrap_or(gave) };
        let mut ways: Vec<usize> = (0..self.g.nb(i).len()).filter(|&k| give[k] > 0.0).collect();
        ways.sort_by(|&a, &b| give[b].total_cmp(&give[a]));
        debug_assert!((1..=3).contains(&ways.len()), "{} ways lead from cell {i}", ways.len());
        let sum: f64 = give.iter().sum();
        std::array::from_fn(|k| ways.get(k).map_or(NO_WAY, |&w| Out { to: self.g.nb(i)[w], share: (give[w] / sum) as f32, dist: self.g.dist[i][w] }))
    }
    pub fn takes(&self, i: usize) -> f64 {
        self.take[i]
    }

    /// All cells of a hollow, including those of the hollows inside it.
    pub fn all_cells(&self, m: u32) -> Vec<u32> {
        let (mut cells, mut open) = (vec![], vec![m]);
        while let Some(m) = open.pop() {
            cells.extend(&self.hollows[m as usize].cells);
            open.extend(&self.hollows[m as usize].kids);
        }
        cells
    }
}
