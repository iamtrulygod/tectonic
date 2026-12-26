//! What rivers, slopes, waves and ice take from the ground.
//!
//! Wear is worked out on the map, but the rock belongs to columns that ride on the plates and never line up with the map's
//! cells. So a cell asks for a thickness of ground, and the columns in it answer: all that stand on dry land are lowered by the
//! same depth. One that runs out of sediment lies bare, and the others make up for it. Each gives the mix of sand and mud that it
//! holds, so the river knows what it carries before it sets out. Columns on the sea floor give nothing to rivers, and those on land nothing to
//! the waves that stir up the sea floor.
use super::*;

/// Where a column stands on the map: the three cells around it and their weights.
pub(crate) type Foot = ([u32; 3], [f32; 3]);

/// Most of the sediment and of the rock in a cell that one step can take. Some soil always stays.
const SOIL: f32 = 0.6;
const ROCK: f32 = 0.5;

/// What a column in a cell can give: the area it stands for, km^2, its sediment, crust and basalt, km, and its share of sand.
#[derive(Clone, Copy, Default)]
struct Payer {
    area: f32,
    sed: f32,
    hc: f32,
    ho: f32,
    sand: f32,
}
/// What a cell gives, km over its area.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Dug {
    pub sed: f32,
    pub hc: f32,
    pub ho: f32,
    /// Share of sand in `sed`.
    pub sand: f32,
    /// How far its columns are lowered through each, km.
    depth: [f32; 3],
}
impl Dug {
    pub fn all(&self) -> f32 {
        self.sed + self.hc + self.ho
    }
}

/// Depth, km, to which all must dig to give `want` km^3 together. Whoever holds less gives all of it.
fn level(l: &[Payer], want: f32, hold: impl Fn(&Payer) -> f32) -> f32 {
    if want <= 0.0 {
        return 0.0;
    }
    let mut depth = 0.0;
    // Each round finds at least one more that runs out, or is the last.
    for _ in 0..=l.len() {
        let (got, open) = l.iter().fold((0.0, 0.0), |(got, open), p| if hold(p) <= depth { (got + p.area * hold(p), open) } else { (got, open + p.area) });
        let next = if open > 0.0 { (want - got) / open } else { depth };
        if next <= depth {
            break;
        }
        depth = next;
    }
    depth
}

/// The cell of its own plate that a column is nearest to.
pub(super) fn home(own: &[u16], k: u16, (id, w): &Foot) -> Option<usize> {
    (0..3).filter(|&q| own[id[q] as usize] == k).max_by(|&a, &b| w[a].total_cmp(&w[b])).map(|q| id[q] as usize)
}

impl Sim {
    /// Work out where the plates' columns stand. Needed whenever plates have moved or columns have come or gone.
    pub(crate) fn refresh_feet(&mut self) {
        let (g, plates) = (&self.g, &self.plates);
        self.feet = plates.par_iter().map(|p| p.loc.par_iter().with_min_len(1024).map(|&l| g.bary(p.m.mul(g.pos[l as usize]))).collect()).collect();
    }

    /// Take `ask` km of ground from each cell, on the sea floor only sediment. On land that comes first, then basalt, which wears away there before the felsic
    /// crust under it. Returns what each really gives, and what every column of every plate owes: sediment, crust and basalt, km. `apply` collects it.
    pub(crate) fn dig(&self, ask: &[f32]) -> (Vec<Dug>, Vec<Vec<[f32; 3]>>) {
        let g = &self.g;
        let (own, sea, plates, feet) = (&self.own, &self.sea, &self.plates, &self.feet);
        // Only columns near a cell that asks for something matter, a third of all or fewer. Does each stand in the sea?
        let near: Vec<Vec<(u32, bool)>> = feet.par_iter().enumerate().map(|(k, f)| {
            let k = k as u16;
            f.par_iter().enumerate().with_min_len(1024).filter(|(_, (id, _))| id.iter().any(|&i| ask[i as usize] > 0.0 && own[i as usize] == k))
                .map(|(slot, foot)| (slot as u32, home(own, k, foot).is_some_and(|i| sea[i]))).collect()
        }).collect();
        // Land without a column of its own is fed by those around it, and so is the sea floor.
        let mut fed = vec![false; g.n];
        for (k, (f, list)) in feet.iter().zip(&near).enumerate() {
            for (slot, wet) in list {
                f[*slot as usize].0.iter().map(|&i| i as usize).filter(|&i| own[i] as usize == k && sea[i] == *wet).for_each(|i| fed[i] = true);
            }
        }
        // The share of each such column in the cells that it pays to.
        let shares: Vec<Vec<(u32, [f32; 3])>> = near.par_iter().zip(feet).enumerate().map(|(k, (list, f))| {
            list.par_iter().with_min_len(1024).map(|&(slot, wet)| {
                let (id, w) = &f[slot as usize];
                let mine = |q: usize| own[id[q] as usize] == k as u16;
                let all: f32 = (0..3).filter(|&q| mine(q)).map(|q| w[q]).sum();
                (slot, std::array::from_fn(|q| {
                    let i = id[q] as usize;
                    if all > 1e-3 && mine(q) && ask[i] > 0.0 && (wet == sea[i] || !fed[i]) { w[q] / all } else { 0.0 }
                }))
            }).collect()
        }).collect();
        // Sort them by cell.
        let mut start = vec![0u32; g.n + 1];
        for (f, s) in feet.iter().zip(&shares) {
            s.iter().for_each(|(slot, s)| (0..3).filter(|&q| s[q] > 0.0).for_each(|q| start[f[*slot as usize].0[q] as usize + 1] += 1));
        }
        (0..g.n).for_each(|i| start[i + 1] += start[i]);
        let mut next = start.clone();
        let mut payers = vec![Payer::default(); start[g.n] as usize];
        for ((p, f), s) in plates.iter().zip(feet).zip(&shares) {
            for (slot, s) in s {
                let slot = *slot as usize;
                let (c, a, id) = (&p.cols[slot], g.area[p.loc[slot] as usize], &f[slot].0);
                for q in (0..3).filter(|&q| s[q] > 0.0) {
                    let at = &mut next[id[q] as usize];
                    payers[*at as usize] = Payer { area: s[q] * a, sed: c.sed, hc: c.hc, ho: c.ho, sand: c.sand };
                    *at += 1;
                }
            }
        }
        let dug: Vec<Dug> = (0..g.n).into_par_iter().with_min_len(256).map(|i| {
            let l = &payers[start[i] as usize..start[i + 1] as usize];
            if l.is_empty() {
                return Dug::default();
            }
            let a = g.area[i];
            let hold = l.iter().fold([0f32; 3], |t, p| [t[0] + p.area * p.sed, t[1] + p.area * p.hc, t[2] + p.area * p.ho]).map(|v| v / a);
            let sed = ask[i].min(hold[0] * SOIL);
            let ho = if hold[1] < 5.0 && !sea[i] { (ask[i] - sed).min(hold[2] * ROCK) } else { 0.0 };
            let hc = if sea[i] { 0.0 } else { (ask[i] - sed - ho).min(hold[1] * ROCK) };
            let depth = [level(l, sed * a, |p| p.sed), level(l, hc * a, |p| p.hc), level(l, ho * a, |p| p.ho)];
            let (all, sand) = l.iter().fold((0f32, 0f32), |t, p| {
                let v = p.area * p.sed.min(depth[0]);
                (t.0 + v, t.1 + v * p.sand)
            });
            Dug { sed, hc, ho, sand: if all > 0.0 { sand / all } else { 0.0 }, depth }
        }).collect();
        let toll = plates.par_iter().zip(feet).zip(&shares).map(|((p, f), s)| {
            let mut toll = vec![[0f32; 3]; p.cols.len()];
            for (slot, s) in s {
                let slot = *slot as usize;
                let (c, id) = (&p.cols[slot], &f[slot].0);
                toll[slot] = (0..3).filter(|&q| s[q] > 0.0).fold([0f32; 3], |t, q| {
                    let d = &dug[id[q] as usize].depth;
                    [t[0] + s[q] * c.sed.min(d[0]), t[1] + s[q] * c.hc.min(d[1]), t[2] + s[q] * c.ho.min(d[2])]
                });
            }
            toll
        }).collect();
        (dug, toll)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_runs_out_leaves_the_rest_to_the_others() {
        let l = [(1.0, 0.0), (1.0, 0.2), (2.0, 3.0)].map(|(area, sed)| Payer { area, sed, ..Default::default() });
        for (want, depth) in [(0.0, 0.0), (0.3, 0.1), (2.2, 1.0), (6.2, 3.0)] {
            let d = level(&l, want, |p| p.sed);
            assert!((d - depth).abs() < 1e-5, "{want} km3 should take {depth} km, not {d}");
        }
    }

    /// A share of what rivers wore away once came from the sea floor next to the coast, and columns without sediment lost
    /// rock instead, though the river had taken mud.
    #[test]
    fn rivers_dig_dry_ground_and_only_what_is_there() {
        let mut s = Sim::new(Params { level: 4, impact_flux: 0.0, known_impacts: false, t_start: -300.0, crust0: 0.8, water0: 0.25, ..Default::default() });
        while s.t < -150.0 {
            s.step();
        }
        let ask: Vec<f32> = s.sea.iter().map(|&w| if w { 0.0 } else { 0.4 }).collect();
        // Every second column that rivers dig is left with a tenth of the mud they take from it, so that it runs out on any planet.
        let (_, first) = s.dig(&ask);
        let mut thin = 0;
        for (c, x) in s.plates.iter_mut().zip(&first).flat_map(|(p, t)| p.cols.iter_mut().zip(t)).filter(|(_, x)| x[0] > 0.0).step_by(2) {
            c.sed = 0.1 * x[0];
            thin += 1;
        }
        let (dug, toll) = s.dig(&ask);
        let a = &s.g.area;
        let (mut paid, mut sand, mut wet, mut short) = ([0f64; 3], 0f64, 0f64, 0);
        for (k, p) in s.plates.iter().enumerate() {
            for (((&l, c), x), foot) in p.loc.iter().zip(&p.cols).zip(&toll[k]).zip(&s.feet[k]) {
                assert!(x[0] <= c.sed * 1.0001 && x[1] <= c.hc * 1.0001 && x[2] <= c.ho * 1.0001, "a column with {} km of sediment owes {}", c.sed, x[0]);
                (0..3).for_each(|q| paid[q] += (x[q] * a[l as usize]) as f64);
                sand += (x[0] * c.sand * a[l as usize]) as f64;
                wet += if home(&s.own, k as u16, foot).is_some_and(|i| s.sea[i]) { (x[0] * a[l as usize]) as f64 } else { 0.0 };
                // Rivers want more mud than it has in one of the cells that it lies under.
                short += (x[0] > 0.0 && foot.0.iter().any(|&i| dug[i as usize].depth[0] > c.sed)) as u32;
            }
        }
        let given = |f: &dyn Fn(&Dug) -> f32| dug.iter().zip(a).map(|(d, a)| (f(d) * a) as f64).sum::<f64>();
        for (paid, given) in [(paid[0], given(&|d| d.sed)), (paid[1], given(&|d| d.hc)), (paid[2], given(&|d| d.ho)), (sand, given(&|d| d.sed * d.sand))] {
            assert!((paid - given).abs() < 1e-4 * given.max(1.0), "rivers got {given:.0} km3, the ground paid {paid:.0}");
        }
        assert!(paid[0] > 1e6 && short > thin / 2, "{:.0} km3 of sediment and {short} of {thin} columns that run out are too little to tell", paid[0]);
        eprintln!("{:.1}% came from the sea floor, where land has no column of its own", 100.0 * wet / paid[0]);
        assert!(wet < 0.05 * paid[0]);
        // Rivers may only dig in the sea floor, and waves on land, where a cell has no ground of its own.
        let stir: Vec<f32> = s.sea.iter().map(|&w| if w { 0.05 } else { 0.0 }).collect();
        for (who, sea, toll) in [("rivers", false, toll), ("waves", true, s.dig(&stir).1)] {
            let feet = || s.feet.iter().enumerate().flat_map(|(k, f)| f.iter().enumerate().map(move |(slot, foot)| (k, slot, foot)));
            let own = |k: usize, foot: &Foot| foot.0.map(|i| i as usize).into_iter().filter(|&i| s.own[i] as usize == k && s.sea[i] == sea).collect::<Vec<_>>();
            let right = |k: usize, foot: &Foot| home(&s.own, k as u16, foot).is_some_and(|i| s.sea[i]) == sea;
            let mut fed = vec![false; s.g.n];
            feet().filter(|(k, _, foot)| right(*k, foot)).for_each(|(k, _, foot)| own(k, foot).into_iter().for_each(|i| fed[i] = true));
            let spared: Vec<bool> = feet().filter(|(k, _, foot)| !right(*k, foot)).map(|(k, slot, foot)| (toll[k][slot][0], own(k, foot)))
                .filter(|(_, at)| !at.is_empty() && at.iter().all(|&i| fed[i])).map(|(x, _)| x == 0.0).collect();
            let wrong = spared.iter().filter(|&&s| !s).count();
            eprintln!("{who} spared {} columns on the other side of the shore", spared.len() - wrong);
            assert!(spared.len() > 30 && wrong == 0, "{who} took ground from {wrong} columns of {} that they must leave alone", spared.len());
        }
    }
}
