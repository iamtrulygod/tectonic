//! How far the ground lies from where the grid has it. A coast bends at every scale, but a grid can only hold the bends that are wider than its
//! cells, and plates carry their loads too evenly for narrower ones to form in the model. The maps draw such bends from noise. They once did
//! so in proportion to the cells alone, so a coast on cells half as wide was half as ragged. Now bends of the same widths, from 600 km down
//! to a pixel, are on every grid: the wide ones here, those of about a cell and less by the maps.
//!
//! Each column keeps its own displacement for good, so coasts travel with their plates and do not change when plates weld or split. It moves all
//! that a map shows together: coasts, mountains, rivers and borders. Nothing in the physics depends on it.
use super::*;

/// Width of the widest bends, km. Wider shapes come from the plates themselves.
const WIDEST: f32 = 600.0;
/// Usual displacement as a share of the width of a bend, about the same as in the noise of the maps.
const BENDS: f32 = 0.07;
/// Bends of fewer cells than this belong to the maps.
const CELLS: f32 = 4.0;
/// Over this distance, km, new ground forgets how the ground beside it lies.
const FORGETS: f32 = 200.0;

/// Displacement of the ground at `x` in the frame of a plate, km. Only bends that cells `dx` wide can hold, but not those that cells `held` wide
/// can hold as well.
fn sway(x: V3, dx: f32, held: f32, seed: u64) -> V3 {
    const TURN: M3 = M3([v3(0.0, 0.8, 0.6), v3(-0.8, 0.36, -0.48), v3(-0.6, -0.48, 0.64)]);
    // `fbm` with one layer has a usual size of 0.18.
    const USUAL: f32 = 0.18;
    let (mut sum, mut wide, mut y) = (V3::ZERO, WIDEST, TURN.mul(x));
    let mut s = (seed as u32).wrapping_mul(0x9e3779b1) >> 4;
    while wide >= CELLS * dx {
        if wide < CELLS * held {
            let p = y * (R_EARTH / wide);
            sum += v3(fbm(p, s + 1, 1), fbm(p, s + 2, 1), fbm(p, s + 3, 1)) * (wide * BENDS / USUAL);
        }
        (wide, y, s) = (wide * 0.5, TURN.mul(y), s + 10);
    }
    sum
}

impl Sim {
    /// Displacement for a new column at local cell `y` of plate `p`: like that of its neighbours, but less and less so.
    pub(super) fn sway_beside(&self, p: usize, y: u32) -> V3 {
        let g = &self.g;
        let own = sway(g.pos[y as usize], g.dx, f32::MAX, self.p.seed);
        let (sum, n) = g.nb(y as usize).iter().filter_map(|&j| self.plates[p].get(j)).fold((V3::ZERO, 0.0), |s, c| (s.0 + c.sway, s.1 + 1.0));
        if n > 0.0 { own + (sum * (1.0 / n) - own) * (-g.dx / FORGETS).exp() } else { own }
    }
    /// Displace all ground, or only by the bends that the cells could not hold when they were `held` km wide.
    pub fn sway_all(&mut self, held: f32) {
        let (g, seed) = (self.g.clone(), self.p.seed);
        for p in &mut self.plates {
            p.loc.par_iter().zip(&mut p.cols).with_min_len(256).for_each(|(&l, c)| c.sway += sway(g.pos[l as usize], g.dx, held, seed));
        }
    }
    /// The same on the globe, evened out where plates meet, or the map would tear there.
    pub(crate) fn swayed(&self) -> Vec<V3> {
        /// How far from the edge of a plate its ground gives way, km.
        const GIVES: f32 = 200.0;
        let g = &*self.g;
        let mut v: Vec<V3> = (0..g.n).map(|i| self.plates[self.own[i] as usize].m.mul(self.col[i].sway)).collect();
        let mut near: Vec<bool> = (0..g.n).map(|i| g.nb(i).iter().any(|&j| self.own[j as usize] != self.own[i])).collect();
        let mut edge: Vec<u32> = (0..g.n as u32).filter(|&i| near[i as usize]).collect();
        let mut zone = edge.clone();
        let cells = (GIVES / g.dx).round().max(1.0) as usize;
        for _ in 1..cells {
            let mut next = vec![];
            for i in edge {
                for &j in g.nb(i as usize) {
                    if !std::mem::replace(&mut near[j as usize], true) {
                        next.push(j);
                    }
                }
            }
            zone.extend(&next);
            edge = next;
        }
        for _ in 0..cells * cells / 2 + 1 {
            let even: Vec<V3> = zone
                .par_iter()
                .with_min_len(512)
                .map(|&i| {
                    let nb = g.nb(i as usize);
                    (v[i as usize] * 2.0 + nb.iter().fold(V3::ZERO, |s, &j| s + v[j as usize])) * (1.0 / (nb.len() + 2) as f32)
                })
                .collect();
            zone.iter().zip(even).for_each(|(&i, x)| v[i as usize] = x);
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far coasts wander once grew with the cells, so coasts on fine grids were too smooth.
    #[test]
    fn a_finer_grid_adds_narrow_bends_and_keeps_the_wide_ones() {
        let g = Grid::new(5);
        let usual = |dx: f32, held: f32| (g.pos.iter().map(|&x| sway(x, dx, held, 1)).map(|v| v.dot(v)).sum::<f32>() / g.n as f32 / 3.0).sqrt();
        let all = usual(30.0, f32::MAX);
        assert!((30.0..70.0).contains(&all), "the ground lies {all} km off");
        assert!(usual(120.0, f32::MAX) > 0.7 * all);
        for x in g.pos.iter().step_by(97) {
            let both = sway(*x, 120.0, f32::MAX, 1) + sway(*x, 30.0, 120.0, 1);
            assert!((both - sway(*x, 30.0, f32::MAX, 1)).len() < 1e-2);
        }
    }
    /// Were it to change when plates weld, coasts would jump in the replay.
    #[test]
    fn ground_keeps_its_place_when_plates_weld() {
        let mut s = Sim::new(Params { level: 5, ..Default::default() });
        for _ in 0..40 {
            s.step();
        }
        let (a, b) = (0, 1);
        let before: Vec<V3> = (0..s.g.n).map(|i| s.plates[s.own[i] as usize].m.mul(s.col[i].sway)).collect();
        assert!(s.plates[a].m.mul(V3::from_lat_lon(0.0, 0.0)).dot(s.plates[b].m.mul(V3::from_lat_lon(0.0, 0.0))) < 0.99999, "the plates have not turned apart");
        let cells: Vec<u32> = (0..s.g.n as u32).filter(|&i| s.own[i as usize] as usize == a).collect();
        s.transfer(a, b, &cells);
        cells.iter().for_each(|&i| s.own[i as usize] = b as u16);
        s.refresh_view();
        let inner: Vec<usize> = cells.iter().map(|&i| i as usize).filter(|&i| s.g.nb(i).iter().all(|j| cells.contains(j))).collect();
        let off = inner.iter().map(|&i| (s.plates[b].m.mul(s.col[i].sway) - before[i]).len()).sum::<f32>() / inner.len() as f32;
        assert!(inner.len() > 50 && off < 12.0, "{} cells moved by {off} km", inner.len());
    }
}
