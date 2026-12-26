//! The finer finish. The last hundred million years, which shaped most of what one sees today, run on cells half as wide
//! and with steps half as long.
//!
//! Every cell of the old grid is also a cell of the new one, and each new cell lies midway between two old ones. So the plates keep
//! their columns, and the columns in between are the mean of their two neighbours. The mantle and the balance of heat keep their own coarse grid.
use super::*;

/// When the grid becomes finer, Myr.
pub const FINISH: f32 = -100.0;
/// The finest grid there is.
const FINEST: u32 = 8;

/// How many times as long a million years takes on the finer grid: four times the cells and twice the steps.
const SLOWER: f32 = 8.0;

/// The work left between two moments, as millions of years at the present speed.
pub fn myr_of_work(p: &Params, from: f32, to: f32) -> f32 {
    if !p.finish || p.level >= FINEST || p.t_start >= FINISH || from >= FINISH || to <= FINISH { to - from } else { FINISH - from + SLOWER * (to - FINISH) }
}

/// The two old cells beside each new cell.
fn parents(fine: &Grid, old: usize) -> Vec<[u32; 2]> {
    (old..fine.n)
        .map(|i| {
            let mut near = fine.nb(i).iter().copied().filter(|&j| (j as usize) < old);
            [near.next().unwrap(), near.next().unwrap()]
        })
        .collect()
}

impl Sim {
    /// The next step will be the first on the finer grid.
    pub fn due_finer(&self) -> bool {
        self.p.finish && !self.finer() && self.p.level < FINEST && self.p.t_start < FINISH && self.t as f32 >= FINISH
    }
    /// The finer grid is in use.
    pub fn finer(&self) -> bool {
        self.g.level > self.p.level.clamp(4, FINEST)
    }
    /// Myr between the moments kept for the replay.
    pub fn snap_every(&self) -> f32 {
        if self.finer() && self.g.level < FINEST { 5.0 } else { crate::history::snap_interval(self.p.level).min(if self.finer() { 10.0 } else { 99.0 }) }
    }

    /// Halve the cells.
    pub fn refine(&mut self) {
        let have = self.mass();
        let g = Arc::new(Grid::new(self.g.level + 1));
        let old = std::mem::replace(&mut self.g, g.clone());
        let of = parents(&g, old.n);
        self.c2f = Arc::new(g.pos.par_iter().map(|&x| self.cg.bary(x)).collect());
        self.gather = Arc::new(shine::Gather::new(self.cg.n, &self.c2f));
        self.blend = Arc::new(g.pos.par_iter().map(|&x| self.cg.blend(x)).collect());
        self.ways = Arc::new(waves::Ways::new(&g));

        // Plates. A new column at a plate's edge has one neighbour in it and one beyond. It belongs to the plate if the map shows the plate there.
        let own = &self.own;
        self.plates = self
            .plates
            .par_iter()
            .enumerate()
            .map(|(k, p)| {
                let mut q = Plate { idx: vec![NONE; g.n], loc: vec![], cols: vec![], ..p.clone() };
                p.loc.iter().zip(&p.cols).for_each(|(&l, &c)| q.insert(l, c));
                for (i, &[a, b]) in of.iter().enumerate() {
                    let l = old.n + i;
                    let c = match (p.get(a), p.get(b)) {
                        (Some(a), Some(b)) => Col::mix(&[(a, 1.0), (b, 1.0)]),
                        (Some(&c), None) | (None, Some(&c)) if own[old.nearest(p.m.mul(g.pos[l])) as usize] as usize == k => c,
                        _ => continue,
                    };
                    q.insert(l as u32, c);
                }
                q
            })
            .collect();
        // Edges are drawn a little differently now, so each kind of rock is off by a trifle.
        let now = self.mass();
        for p in &mut self.plates {
            for c in &mut p.cols {
                for (k, h) in ROCK.iter().enumerate() {
                    *h(c) *= (have[k] / now[k].max(1.0)) as f32;
                }
            }
        }

        self.sway_all(old.dx);

        // The map.
        let half = |v: &mut Vec<f32>| {
            if v.len() == old.n {
                v.extend(of.iter().map(|&[a, b]| 0.5 * (v[a as usize] + v[b as usize])).collect::<Vec<_>>());
            }
        };
        let halfway = |v: &mut Vec<V3>| {
            if v.len() == old.n {
                v.extend(of.iter().map(|&[a, b]| (v[a as usize] + v[b as usize]) * 0.5).collect::<Vec<_>>());
            }
        };
        [
            &mut self.z, &mut self.conv, &mut self.drag, &mut self.temp, &mut self.precip, &mut self.evap, &mut self.spare, &mut self.damp, &mut self.banks, &mut self.plain,
            &mut self.lake_evap, &mut self.swing, &mut self.warmth, &mut self.snow, &mut self.melt, &mut self.felled, &mut self.ice, &mut self.discharge, &mut self.lake, &mut self.gorge,
            &mut self.fjord, &mut self.swamp, &mut self.delta, &mut self.ice_age, &mut self.blur, &mut self.shelter, &mut self.summer_flow, &mut self.erosion, &mut self.heat, &mut self.veg,
        ]
        .into_iter()
        .for_each(half);
        [&mut self.vel, &mut self.fcell, &mut self.wind].into_iter().for_each(halfway);
        for s in &mut self.seasons {
            [&mut s.vapour, &mut s.rain, &mut s.evap, &mut s.need, &mut s.spare, &mut s.damp].into_iter().for_each(half);
            halfway(&mut s.air.wind);
        }
        let own: Vec<u16> = (0..g.n).into_par_iter().map(|i| self.own[old.nearest(g.pos[i]) as usize]).collect();
        // What cannot be halved comes from the neighbour on the same plate.
        let from: Vec<u32> = of.iter().enumerate().map(|(i, &[a, b])| if self.own[a as usize] == own[old.n + i] { a } else { b }).collect();
        fn copy<T: Copy>(v: &mut Vec<T>, from: &[u32]) {
            v.extend(from.iter().map(|&j| v[j as usize]).collect::<Vec<_>>());
        }
        copy(&mut self.btype, &from);
        copy(&mut self.overriding, &from);
        copy(&mut self.sea, &from);
        copy(&mut self.col, &from);
        copy(&mut self.cover, &from);
        copy(&mut self.valley, &from);
        self.own = own;
        // Rivers find their way anew.
        self.flow = vec![6; g.n];
        self.d = vec![Delta::default(); g.n];
        self.refresh_view();
        self.isostasy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn old_planet(seed: u64, water0: f32) -> Sim {
        let mut s = Sim::new(Params { level: 4, seed, finish: true, t_start: -160.0, crust0: 0.8, water0, ..Default::default() });
        while !s.due_finer() {
            s.step();
        }
        s
    }

    /// Halving the cells may neither make nor lose rock, and the map must look as before.
    #[test]
    fn a_finer_grid_keeps_the_planet() {
        let old = old_planet(1, 0.9);
        let mut s = old.clone();
        s.refine();
        assert_eq!(s.g.n, 4 * old.g.n - 6);
        assert!(s.finer() && !s.due_finer());
        for (a, b) in old.mass().iter().zip(s.mass()) {
            assert!((b / a - 1.0).abs() < 1e-6, "{a} Gt of rock became {b}");
        }
        // Every plate still covers what it covered.
        let area = |s: &Sim, k: usize| s.plates[k].loc.iter().map(|&l| s.g.area[l as usize]).sum::<f32>();
        for k in 0..old.plates.len() {
            let (a, b) = (area(&old, k), area(&s, k));
            assert!((b - a).abs() < 0.03 * a + 1.5e6, "plate {k} went from {a:.2e} to {b:.2e} km2");
        }
        let bare = (0..s.g.n).filter(|&i| {
            let p = &s.plates[s.own[i] as usize];
            p.get(s.g.nearest(p.m.tmul(s.g.pos[i]))).is_none()
        });
        assert!(bare.count() < s.g.n / 50, "plates came apart");
        // Old cells are cells of the new grid, so the ground there can be compared directly.
        let off = (0..old.g.n).map(|i| (s.z[i] - s.sea_level - old.z[i] + old.sea_level).abs()).sum::<f32>() / old.g.n as f32;
        let turned = (0..old.g.n).filter(|&i| s.sea[i] != old.sea[i]).count();
        assert!(off < 0.12, "the ground moved by {off:.3} km on average");
        assert!(turned < old.g.n / 40, "{turned} of {} old cells changed between land and sea", old.g.n);
    }

    /// Climate, rivers and life go on where they were. The same planets on the old grid show what would have come anyway. Three of them, because each has
    /// so little land that chance alone changes its rain by a third.
    #[test]
    fn a_planet_lives_on_after_the_grid_is_halved() {
        let what: [(&str, fn(&Stat) -> f32, f32); 6] = [
            ("temperature", |k| k.temp, 1.0),
            ("land, %", |k| k.land * 100.0, 2.0),
            ("ice, %", |k| k.ice * 100.0, 3.0),
            ("rain on land, m", |k| k.rain, 0.2),
            ("forest, %", |k| k.forest * 100.0, 8.0),
            ("crust, % of today's", |k| k.crust_vol * 100.0, 1.0),
        ];
        let both: Vec<[[f32; 6]; 2]> = [1, 2, 3].into_par_iter().map(|seed| {
            let mut s = old_planet(seed, 0.4);
            let mut plain = s.clone();
            plain.p.finish = false;
            let before = s.books.fixed_abs;
            let (mut most, mut longest) = (0f64, 0f32);
            while s.t < -85.0 {
                s.step();
                (most, longest) = (most.max(s.books.worst), longest.max(s.dt));
            }
            while plain.t < -85.0 {
                plain.step();
            }
            assert!(longest <= 0.5, "a step of {longest} Myr");
            assert!(most < 1e-5, "rock was made or lost: {most:e}");
            // The books put right what rounding loses, so a grid that lost rock would show up here.
            let mended = (0..3).map(|k| (s.books.fixed_abs[k] - before[k]) / 30.0).fold(0f64, f64::max);
            assert!(mended < 1e-3, "{mended:e} of all rock had to be put back in each step");
            assert!((s.water / plain.water - 1.0).abs() < 0.01);
            [&plain, &s].map(|s| {
                let late: Vec<&Stat> = s.stats.iter().filter(|k| k.t > -93.0).collect();
                what.map(|(_, f, _)| late.iter().map(|k| f(k)).sum::<f32>() / late.len() as f32)
            })
        }).collect();
        for (k, (name, _, most)) in what.into_iter().enumerate() {
            let [a, b] = [0, 1].map(|w| both.iter().map(|x| x[w][k]).sum::<f32>() / both.len() as f32);
            println!("{name}: {b:.3} on the finer grid, {a:.3} without");
            assert!((a - b).abs() < most, "{name}: {b} on the finer grid, {a} without");
        }
    }
}
