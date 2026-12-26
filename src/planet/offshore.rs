//! Where the mud and sand that rivers bring to the sea settle.
//!
//! Plain diffusion, the usual model of a shelf, cannot build deep-sea deposits: mud crosses steep slopes and
//! runs far over gentle ones (Shobe et al. 2021). At cells of 60-480 km diffusion would not even leave the
//! first cell. So mud here settles over a travel distance instead:
//! - Waves and currents first spread it along the shelf. Most mud of large rivers stays on the shelf, in belts
//!   that run 600-1500 km from the mouth (Liu et al. 2009).
//! - It then runs downhill to every lower neighbour, and some settles in each cell it crosses.
//! - Mud that meets a hollow fills it first and spills over the lowest rim, also through straits narrower than
//!   a cell.
use super::rivers::H;
use super::surface::per_cell;
use super::*;
use std::collections::BinaryHeap;

/// How far mud spreads along the shelf: the standard deviation, km. Remote deposits centre 300-400 km from
/// the mouths of the Yangtze and the Mekong (Liu et al. 2009).
const ALONG: f32 = 300.0;
/// Water shallower than this is shelf, km.
pub(super) const SHELF: f32 = 0.4;
/// Rise of the sea floor when 1 km of mud settles; the rest is sinking under its weight.
pub(super) const SHOAL: f32 = 0.44;

/// Pass each shelf cell's loads, such as mud and the sand in it, to its shelf neighbours until they have spread `ALONG` km, on any grid.
pub(super) fn along_shelf<const N: usize>(g: &Grid, shelf: &[bool], loads: [&mut [f64]; N]) {
    let rounds = (ALONG * ALONG / (0.45 * g.dx * g.dx)).ceil();
    // Six neighbours taking a share c each spread a load by sqrt(3 c) cells.
    let c = (ALONG * ALONG / (3.0 * rounds * g.dx * g.dx)) as f64;
    // Only shelf cells take part, so leave out the rest of the planet.
    let cells: Vec<u32> = (0..g.n as u32).filter(|&i| shelf[i as usize]).collect();
    let mut at = vec![NONE; g.n];
    cells.iter().enumerate().for_each(|(k, &i)| at[i as usize] = k as u32);
    let ties: Vec<([(u32, f64); 6], usize)> = cells.par_iter().with_min_len(1024).map(|&i| {
        let (mut t, mut n) = ([(0, 0.0); 6], 0);
        for &j in g.nb(i as usize).iter().filter(|&&j| shelf[j as usize]) {
            t[n] = (at[j as usize], (g.area[i as usize] as f64).min(g.area[j as usize] as f64));
            n += 1;
        }
        (t, n)
    }).collect();
    let mut now: Vec<[f64; N]> = cells.iter().map(|&i| std::array::from_fn(|n| loads[n][i as usize])).collect();
    let mut deep = now.clone();
    for _ in 0..rounds as usize {
        // Load per area.
        deep.par_iter_mut().with_min_len(4096).zip(&now).zip(&cells).for_each(|((d, x), &i)| *d = x.map(|x| x / g.area[i as usize] as f64));
        now.par_iter_mut().with_min_len(1024).zip(&deep).zip(&ties).for_each(|((x, here), (t, n))| {
            let gain = t[..*n].iter().fold([0.0; N], |s, &(j, a)| {
                let there = &deep[j as usize];
                std::array::from_fn(|n| s[n] + (there[n] - here[n]) * a)
            });
            *x = std::array::from_fn(|n| x[n] + c * gain[n]);
        });
    }
    for (n, load) in loads.into_iter().enumerate() {
        cells.iter().zip(&now).for_each(|(&i, x)| load[i as usize] = x[n]);
    }
}

/// Settle `load` (Gt arriving at each sea cell). `free` is the depth of water that waves keep open, km.
/// Returns what each cell gets and what found no room, Gt.
#[cfg(test)]
fn settle(g: &Grid, z: &[f32], sea: &[bool], sl: f32, free: &[f32], load: Vec<f64>) -> (Vec<f64>, f64) {
    let s = sort(g, z, sea, sl, &floor(g, z, sea, sl), free, load, vec![0.0; g.n]);
    (s.drop, s.left)
}
/// What settled in each cell and what found no room, Gt, and how much of both is sand.
pub(super) struct Settled {
    pub drop: Vec<f64>,
    pub left: f64,
    pub sand: Vec<f64>,
    pub left_sand: f64,
}
/// The sea floor as mud meets it.
pub(super) struct Floor {
    pub shelf: Vec<bool>,
    /// The level mud has to reach to leave a cell, and the cells in the order in which a flood from the deepest points reaches them.
    fill: Vec<f32>,
    order: Vec<u32>,
}
/// Flood the sea floor from its deepest point, always over the lowest rim. Seas that are cut off get their own deepest point.
pub(super) fn floor(g: &Grid, z: &[f32], sea: &[bool], sl: f32) -> Floor {
    let shelf: Vec<bool> = (0..g.n).map(|i| sea[i] && sl - z[i] < SHELF).collect();
    let mut fill = vec![f32::MAX; g.n];
    let mut order: Vec<u32> = vec![];
    let mut floor: Vec<u32> = (0..g.n as u32).filter(|&i| sea[i as usize]).collect();
    floor.par_sort_unstable_by(|&a, &b| z[a as usize].total_cmp(&z[b as usize]).then(a.cmp(&b)));
    let mut heap = BinaryHeap::new();
    for &s in &floor {
        if fill[s as usize] != f32::MAX {
            continue;
        }
        fill[s as usize] = z[s as usize];
        heap.push(H(z[s as usize], s));
        while let Some(H(h, i)) = heap.pop() {
            order.push(i);
            for &j in g.nb(i as usize) {
                let ju = j as usize;
                if fill[ju] == f32::MAX && (sea[ju] || sea[i as usize] && (sl..sl + crust::STRAIT).contains(&z[ju])) {
                    fill[ju] = z[ju].max(h + 1e-5);
                    heap.push(H(fill[ju], j));
                }
            }
        }
    }
    Floor { shelf, fill, order }
}
/// Settle `load` and the part of it that is sand, `grit`.
#[allow(clippy::too_many_arguments)]
pub(super) fn sort(g: &Grid, z: &[f32], sea: &[bool], sl: f32, floor: &Floor, free: &[f32], mut load: Vec<f64>, mut grit: Vec<f64>) -> Settled {
    let depth = |i: usize| sl - z[i];
    let Floor { shelf, fill, order } = floor;
    along_shelf(g, shelf, [&mut load, &mut grit]);
    let keeps = [per_cell(0.4, g.dx) as f64, per_cell(0.3, g.dx) as f64];
    let mut drop = vec![0f64; g.n];
    let mut laid = vec![0f64; g.n];
    let (mut left, mut left_sand) = (0.0, 0.0);
    for &iu in order.iter().rev() {
        let i = iu as usize;
        let f = load[i];
        if f <= 0.0 {
            continue;
        }
        let km = g.area[i] as f64 * books::RHO[books::SEDIMENT] / SHOAL as f64;
        // Mud only passes through a strait: it counts as land.
        let room = if sea[i] { (depth(i) - free[i]).max(0.0) as f64 * km } else { 0.0 };
        let hollow = ((fill[i] - z[i]) as f64 * km).min(room);
        let (mut ways, mut n) = ([(0, 0.0); 6], 0);
        for (k, j) in g.nb(i).iter().map(|&j| j as usize).enumerate() {
            // Two low land cells in a row are solid land, for mud as for water, so separate seas never exchange any.
            if (sea[i] || sea[j]) && fill[j] < fill[i] {
                ways[n] = (j, ((fill[i] - fill[j]) / g.dist[i][k] * g.elen[i][k]) as f64);
                n += 1;
            }
        }
        let w = &ways[..n];
        let all: f64 = w.iter().map(|w| w.1).sum();
        if all <= 0.0 {
            drop[i] = f.min(room);
            left += f - drop[i];
            laid[i] = sand::sift(drop[i], f, grit[i], sand::SEA);
            left_sand += grit[i] - laid[i];
            continue;
        }
        let keep = keeps[shelf[i] as usize];
        drop[i] = (f * keep).min(room * 0.6).max(f.min(hollow));
        laid[i] = sand::sift(drop[i], f, grit[i], sand::SEA);
        w.iter().for_each(|&(j, w)| {
            load[j] += (f - drop[i]) * w / all;
            grit[j] += (grit[i] - laid[i]) * w / all;
        });
    }
    Settled { drop, left, sand: laid, left_sand }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A straight margin: land, a shelf `wide` km across, a slope and a rough deep-sea floor.
    fn margin(g: &Grid, wide: f32) -> (Vec<f32>, Vec<bool>, Vec<f32>) {
        let mut r = Rng::new(5);
        let bumps: Vec<(V3, f32)> = (0..500).map(|_| (v3(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0)).norm(), r.range(-1.0, 1.0))).collect();
        let x: Vec<f32> = g.pos.iter().map(|p| p.x.clamp(-1.0, 1.0).acos() * R_EARTH - 5000.0).collect();
        let z = (0..g.n).map(|i| {
            // Hills and hollows about 600 km wide, the same on every grid.
            let rough: f32 = bumps.iter().map(|b| b.1 * (-((g.pos[i] - b.0).len() * R_EARTH / 300.0).powi(2)).exp()).sum();
            if x[i] < 0.0 { 0.5 } else if x[i] < wide { -0.2 - 0.1 * x[i] / wide + 0.05 * rough } else { (-0.3 - (x[i] - wide) * 0.01).max(-4.0) + 0.2 * rough }
        }).collect::<Vec<f32>>();
        let sea = x.iter().map(|&x| x >= 0.0).collect();
        (z, sea, x)
    }

    /// Shares of the mud from a coast's rivers that settle on the shelf, on the slope and in the deep, and how much
    /// found no room.
    fn shares(level: u32, wide: f32) -> [f64; 4] {
        let g = Grid::new(level);
        let (z, sea, x) = margin(&g, wide);
        // Rivers every 1500 km bring 0.2 km^3 a year each for a million years, about as much as today.
        let mut load = vec![0f64; g.n];
        let coast: Vec<usize> = (0..g.n).filter(|&i| sea[i] && x[i] < g.dx).collect();
        for k in 0..18 {
            let a = k as f32 / 18.0 * std::f32::consts::TAU;
            let m = v3(0.0, a.cos(), a.sin());
            let i = *coast.iter().max_by(|&&p, &&q| g.pos[p].dot(m).total_cmp(&g.pos[q].dot(m))).unwrap();
            load[i] += 2e5 * books::RHO[books::SEDIMENT];
        }
        let total: f64 = load.iter().sum();
        let (drop, left) = settle(&g, &z, &sea, 0.0, &vec![0.13; g.n], load);
        assert!(((drop.iter().sum::<f64>() + left) / total - 1.0).abs() < 1e-9, "mud was made or lost");
        let mut s = [0.0, 0.0, 0.0, left / total];
        for i in 0..g.n {
            s[if x[i] < wide { 0 } else if z[i] > -3.0 { 1 } else { 2 }] += drop[i] / total;
        }
        s
    }

    /// The sea reaches some basins through straits narrower than a cell. Their mud once had no way out and was
    /// spread over the deep sea.
    #[test]
    fn mud_leaves_a_full_basin_through_its_strait() {
        let g = Grid::new(5);
        let at = |i: usize, lon: f32| g.pos[i].dot(V3::from_lat_lon(0.0, lon)).clamp(-1.0, 1.0).acos() * R_EARTH;
        // A basin 1500 km across, then 5 m of land one cell wide, then the ocean.
        let z: Vec<f32> = (0..g.n).map(|i| if at(i, 0.0) < 750.0 { -0.2 } else if at(i, 0.0) < 750.0 + g.dx { 0.005 } else { -4.0 }).collect();
        let sea = crust::reached(&g, &z, 0.0);
        assert!((0..g.n).all(|i| sea[i] == (z[i] < 0.0)), "the ocean reaches the basin");
        let mut load = vec![0.0; g.n];
        let i = (0..g.n).min_by(|&a, &b| at(a, 0.0).total_cmp(&at(b, 0.0))).unwrap();
        let basin: f64 = (0..g.n).filter(|&i| sea[i] && z[i] > -1.0).map(|i| 0.07 / SHOAL as f64 * g.area[i] as f64 * books::RHO[books::SEDIMENT]).sum();
        load[i] = 3.0 * basin;
        // Far from the open ocean deltas build up to 10 m above the water.
        let free: Vec<f32> = z.iter().map(|&z| if z == -0.2 { 0.13 } else { -0.01 }).collect();
        let (drop, left) = settle(&g, &z, &sea, 0.0, &free, load);
        let inside: f64 = (0..g.n).filter(|&i| z[i] > -1.0).map(|i| drop[i]).sum();
        assert!(left < 1e-6 * basin, "{:.2} basins of mud found no place", left / basin);
        assert!((0.8..=1.001).contains(&(inside / basin)), "the basin holds {:.2} of its room", inside / basin);
        assert!((0..g.n).all(|i| sea[i] || drop[i] == 0.0), "mud settled on land");
        // Two cells of low land are a barrier, for mud as for water.
        let z: Vec<f32> = z.iter().enumerate().map(|(i, &z)| if z < -1.0 && at(i, 0.0) < 750.0 + 2.2 * g.dx { 0.005 } else { z }).collect();
        let reached = crust::reached(&g, &z, 0.0);
        assert!((0..g.n).all(|i| z[i] != -0.2 || !reached[i]), "the ocean cannot reach the basin");
        let sea: Vec<bool> = z.iter().map(|&z| z < 0.0).collect();
        let mut load = vec![0.0; g.n];
        load[i] = 3.0 * basin;
        let (drop, left) = settle(&g, &z, &sea, 0.0, &free, load);
        assert!((0..g.n).all(|i| z[i] == -0.2 || drop[i] == 0.0) && left > 1.9 * basin, "mud crossed the barrier");
    }

    /// Where straits of two separate seas touched, mud crossed into a cell already dealt with and was lost.
    #[test]
    fn no_mud_is_lost_among_islands_and_straits() {
        let g = Grid::new(5);
        let mut r = Rng::new(9);
        for _ in 0..20 {
            let z: Vec<f32> = g.pos.iter().map(|p| if p.x > 0.0 { r.range(-0.08, 0.07) } else { -4.0 }).collect();
            let sea = crust::reached(&g, &z, 0.0);
            // Half of what `reached` calls sea is cut off, so that separate seas are common.
            let sea: Vec<bool> = (0..g.n).map(|i| sea[i] && (g.pos[i].x <= 0.0 || r.f() < 0.5)).collect();
            let load: Vec<f64> = sea.iter().map(|&s| if s { r.range(0.0, 1e6) as f64 } else { 0.0 }).collect();
            let total: f64 = load.iter().sum();
            let (drop, left) = settle(&g, &z, &sea, 0.0, &vec![-0.01; g.n], load);
            let kept: f64 = (0..g.n).filter(|&i| sea[i]).map(|i| drop[i]).sum();
            assert!(((kept + left) / total - 1.0).abs() < 1e-9, "{:.2e} of the mud is lost", 1.0 - (kept + left) / total);
        }
    }

    /// Mud that met a full hollow on a shelf was once spread over the deep sea instead of spilling over the
    /// rim, and each river's mud kept to a trail one cell wide. Finer grids have more hollows
    /// and narrower cells, so they lost more mud to trenches and their continents shrank.
    #[test]
    fn mud_settles_in_the_same_places_on_any_grid() {
        let s: Vec<[f64; 4]> = [4, 5, 6].iter().map(|&l| shares(l, 1000.0)).collect();
        for a in &s {
            assert!(a[3] < 0.01, "mud without a place: {s:?}");
            for k in 0..3 {
                assert!((a[k] - s[1][k]).abs() < 0.12, "shelf, slope, deep: {s:?}");
            }
        }
        assert!(s[1][0] > 0.4, "a wide shelf keeps most mud: {s:?}");
        let narrow = shares(6, 150.0);
        println!("{s:?} narrow {narrow:?}");
        assert!(narrow[0] < 0.5 * s[2][0], "a narrow shelf keeps {:?}", narrow);
    }
}
