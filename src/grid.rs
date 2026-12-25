//! Geodesic (icosahedral) grid. Level n has 10*4^n + 2 cells; each level's cells are the
//! first cells of every finer level.
use crate::math::*;
use rayon::prelude::*;
use std::collections::HashMap;

pub const R_EARTH: f32 = 6371.0;
pub const NONE: u32 = u32::MAX;

pub struct Grid {
    pub level: u32,
    pub n: usize,
    pub pos: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
    /// Neighbours in counter-clockwise order. Pentagons repeat their first entry in slot 5.
    pub ring: Vec<[u32; 6]>,
    pub nn: Vec<u8>,
    /// Length of the shared cell edge with each neighbour, km.
    pub elen: Vec<[f32; 6]>,
    /// Centre-to-centre distance, km.
    pub dist: Vec<[f32; 6]>,
    /// Unit tangent vector towards each neighbour.
    pub dir: Vec<[V3; 6]>,
    /// Cell area, km^2.
    pub area: Vec<f32>,
    /// Mean cell spacing, km.
    pub dx: f32,
    pub tab_n: usize,
    pub table: Vec<u32>,
}

/// Cells of a coarse grid and their shares in the value of a place between them.
pub type Blend = ([u16; 12], [f32; 12]);

impl Grid {
    pub fn new(level: u32) -> Grid {
        let p = (1.0 + 5f32.sqrt()) / 2.0;
        let mut pos: Vec<V3> = [
            (-1., p, 0.), (1., p, 0.), (-1., -p, 0.), (1., -p, 0.),
            (0., -1., p), (0., 1., p), (0., -1., -p), (0., 1., -p),
            (p, 0., -1.), (p, 0., 1.), (-p, 0., -1.), (-p, 0., 1.),
        ]
        .iter()
        .map(|&(x, y, z)| v3(x, y, z).norm())
        .collect();
        let mut tris: Vec<[u32; 3]> = vec![
            [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
            [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
            [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
            [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
        ];
        for _ in 0..level {
            let mut mid: HashMap<(u32, u32), u32> = HashMap::with_capacity(tris.len() * 2);
            let mut next = Vec::with_capacity(tris.len() * 4);
            for t in &tris {
                let mut m = [0u32; 3];
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    m[k] = *mid.entry((a.min(b), a.max(b))).or_insert_with(|| {
                        pos.push((pos[a as usize] + pos[b as usize]).norm());
                        pos.len() as u32 - 1
                    });
                }
                next.push([t[0], m[0], m[2]]);
                next.push([t[1], m[1], m[0]]);
                next.push([t[2], m[2], m[1]]);
                next.push([m[0], m[1], m[2]]);
            }
            tris = next;
        }
        let n = pos.len();
        let mut succ: Vec<Vec<(u32, u32)>> = vec![Vec::with_capacity(6); n];
        for t in &tris {
            for k in 0..3 {
                succ[t[k] as usize].push((t[(k + 1) % 3], t[(k + 2) % 3]));
            }
        }
        let mut ring = vec![[0u32; 6]; n];
        let mut nn = vec![0u8; n];
        for i in 0..n {
            let s = &succ[i];
            nn[i] = s.len() as u8;
            let mut c = s[0].0;
            for k in 0..s.len() {
                ring[i][k] = c;
                c = s.iter().find(|e| e.0 == c).unwrap().1;
            }
            if s.len() == 5 {
                ring[i][5] = ring[i][0];
            }
        }
        let mut elen = vec![[0f32; 6]; n];
        let mut dist = vec![[0f32; 6]; n];
        let mut dir = vec![[V3::ZERO; 6]; n];
        let mut area = vec![0f32; n];
        for i in 0..n {
            let m = nn[i] as usize;
            let cen: Vec<V3> = (0..m)
                .map(|k| {
                    // Voronoi corner: the circumcentre of each surrounding triangle.
                    let (a, b) = (pos[ring[i][k] as usize], pos[ring[i][(k + 1) % m] as usize]);
                    let c = (a - pos[i]).cross(b - pos[i]).norm();
                    if c.dot(pos[i]) < 0.0 { -c } else { c }
                })
                .collect();
            for k in 0..m {
                let a = cen[(k + m - 1) % m];
                let b = cen[k];
                let q = pos[ring[i][k] as usize];
                elen[i][k] = (b - a).len() * R_EARTH;
                dist[i][k] = (q - pos[i]).len() * R_EARTH;
                dir[i][k] = (q - pos[i]).tangent(pos[i]).norm();
                area[i] += 0.5 * (a - pos[i]).cross(b - pos[i]).len() * R_EARTH * R_EARTH;
            }
        }
        // Normalise so cell areas sum to the exact sphere area.
        let tot: f64 = area.iter().map(|&a| a as f64).sum();
        let f = (4.0 * std::f64::consts::PI * (R_EARTH as f64).powi(2) / tot) as f32;
        area.iter_mut().for_each(|a| *a *= f);
        let dx = (510.0e6 / n as f32 * 1.1547).sqrt();

        let tab_n = (2usize << level).clamp(16, 512);
        let mut g = Grid { level, n, pos, tris, ring, nn, elen, dist, dir, area, dx, tab_n, table: vec![] };
        g.table = (0..6 * tab_n)
            .into_par_iter()
            .flat_map_iter(|r| {
                let (face, j) = (r / tab_n, r % tab_n);
                let mut c = 0u32;
                let g = &g;
                (0..tab_n)
                    .map(move |i| {
                        let u = (i as f32 + 0.5) / tab_n as f32 * 2.0 - 1.0;
                        let v = (j as f32 + 0.5) / tab_n as f32 * 2.0 - 1.0;
                        c = g.walk(cube_dir(face, u, v).norm(), c);
                        c
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        g
    }
    #[inline(always)]
    pub fn nb(&self, i: usize) -> &[u32] {
        &self.ring[i][..self.nn[i] as usize]
    }
    /// Greedy descent to the nearest cell centre from a starting guess.
    #[inline]
    pub fn walk(&self, q: V3, start: u32) -> u32 {
        let mut c = start;
        let mut d = self.pos[c as usize].dot(q);
        loop {
            let mut best = c;
            for &k in self.nb(c as usize) {
                let e = self.pos[k as usize].dot(q);
                if e > d {
                    d = e;
                    best = k;
                }
            }
            if best == c {
                return c;
            }
            c = best;
        }
    }
    /// Cell whose centre is nearest to unit vector `q`.
    #[inline]
    pub fn nearest(&self, q: V3) -> u32 {
        let (ax, ay, az) = (q.x.abs(), q.y.abs(), q.z.abs());
        let (face, u, v) = if ax >= ay && ax >= az {
            ((q.x < 0.0) as usize, q.y / ax, q.z / ax)
        } else if ay >= az {
            (2 + (q.y < 0.0) as usize, q.x / ay, q.z / ay)
        } else {
            (4 + (q.z < 0.0) as usize, q.x / az, q.y / az)
        };
        let n = self.tab_n;
        let i = (((u + 1.0) * 0.5 * n as f32) as usize).min(n - 1);
        let j = (((v + 1.0) * 0.5 * n as f32) as usize).min(n - 1);
        self.walk(q, self.table[(face * n + j) * n + i])
    }
    /// Triangle around `q` with barycentric weights. The first vertex is the nearest cell.
    #[inline]
    pub fn bary(&self, q: V3) -> ([u32; 3], [f32; 3]) {
        let c = self.nearest(q);
        self.bary_from(q, c)
    }
    #[inline]
    pub fn bary_from(&self, q: V3, c: u32) -> ([u32; 3], [f32; 3]) {
        let i = c as usize;
        let m = self.nn[i] as usize;
        let d = q - self.pos[i];
        let (mut bk, mut bd) = (0, f32::MIN);
        for k in 0..m {
            let e = self.dir[i][k].dot(d);
            if e > bd {
                bd = e;
                bk = k;
            }
        }
        let a = self.ring[i][(bk + 1) % m];
        let b = self.ring[i][(bk + m - 1) % m];
        let k1 = self.ring[i][bk];
        let k2 = if self.pos[a as usize].dot(q) > self.pos[b as usize].dot(q) { a } else { b };
        let (p0, p1, p2) = (self.pos[i], self.pos[k1 as usize], self.pos[k2 as usize]);
        // Signed volumes give weights that vanish on the opposite great-circle edges.
        let w0 = q.dot(p1.cross(p2));
        let w1 = q.dot(p2.cross(p0));
        let w2 = q.dot(p0.cross(p1));
        let s = w0 + w1 + w2;
        let f = |w: f32| (w / s).clamp(0.0, 1.0);
        let (w0, w1, w2) = (f(w0), f(w1), f(w2));
        let t = 1.0 / (w0 + w1 + w2);
        ([c, k1, k2], [w0 * t, w1 * t, w2 * t])
    }
    /// Weights that carry a value from this coarse grid to `q` without a trace of its triangles: the mean of the weights of `bary` over a hexagon
    /// half as wide as the spacing of the cells is on either side. Between the corners of triangles alone, slopes jump at every edge.
    pub fn blend(&self, q: V3) -> Blend {
        const RINGS: i32 = 3;
        let c = self.nearest(q);
        let (e, n) = q.east_north();
        let step = 0.5 * self.dx / R_EARTH / (RINGS as f32 + 0.5);
        let mut sum = [(0u16, 0f32); 24];
        let mut used = 0;
        for a in -RINGS..=RINGS {
            for b in (-RINGS).max(-a - RINGS)..=RINGS.min(RINGS - a) {
                let p = (q + e * ((a as f32 + 0.5 * b as f32) * step) + n * (b as f32 * 0.75f32.sqrt() * step)).norm();
                let (id, w) = self.bary_from(p, self.walk(p, c));
                for (id, w) in id.into_iter().zip(w).filter(|x| x.1 > 0.0) {
                    let k = sum[..used].iter().position(|s| s.0 as u32 == id).unwrap_or(used);
                    if k == used {
                        used += 1;
                    }
                    sum[k] = (id as u16, sum[k].1 + w);
                }
            }
        }
        // The least of them hardly count.
        sum.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let all: f32 = sum[..12].iter().map(|s| s.1).sum();
        (std::array::from_fn(|k| sum[k].0), std::array::from_fn(|k| sum[k].1 / all))
    }
    /// Tangent gradient of a cell field, per km.
    #[inline]
    pub fn grad(&self, i: usize, f: impl Fn(usize) -> f32) -> V3 {
        let f0 = f(i);
        let mut g = V3::ZERO;
        for (k, &j) in self.nb(i).iter().enumerate() {
            g += self.dir[i][k] * ((f(j as usize) - f0) * 0.5 * self.elen[i][k]);
        }
        g * (1.0 / self.area[i])
    }
    /// All cells within `r_km` of `p`, with their distance in km.
    pub fn disc(&self, p: V3, r_km: f32) -> Vec<(u32, f32)> {
        let c = self.nearest(p);
        let mut out = vec![(c, (self.pos[c as usize] - p).len() * R_EARTH)];
        // A look through the list is quickest while it is short.
        let big = r_km > 1.5 * self.dx;
        let mut met = Met::new(if big { (4.0 * (r_km / self.dx).powi(2)).min(self.n as f32) as usize } else { 0 });
        met.add(c);
        let mut i = 0;
        while i < out.len() {
            for &k in self.nb(out[i].0 as usize) {
                let h = (self.pos[k as usize] - p).len() * 0.5;
                // The way over the ground is no shorter than the straight one through it.
                if 2.0 * h * R_EARTH > 1.001 * r_km || !big && out.iter().any(|o| o.0 == k) {
                    continue;
                }
                if big && !met.add(k) {
                    continue;
                }
                let d = 2.0 * h.min(1.0).asin() * R_EARTH;
                if d <= r_km {
                    out.push((k, d));
                }
            }
            i += 1;
        }
        out
    }
}

/// Cells met so far on a search around a place. Much quicker than the standard set, and than looking through a list.
pub struct Met {
    slots: Vec<u32>,
    n: usize,
}
impl Met {
    /// With room for about this many.
    pub fn new(cells: usize) -> Met {
        Met { slots: vec![u32::MAX; (3 * cells).next_power_of_two().max(16)], n: 0 }
    }
    pub fn clear(&mut self) {
        self.slots.fill(u32::MAX);
        self.n = 0;
    }
    /// Tells whether `cell` is new.
    #[inline]
    pub fn add(&mut self, cell: u32) -> bool {
        let last = self.slots.len() - 1;
        let mut k = (cell.wrapping_mul(0x9E37_79B1) >> 7) as usize & last;
        while self.slots[k] != u32::MAX {
            if self.slots[k] == cell {
                return false;
            }
            k = (k + 1) & last;
        }
        self.slots[k] = cell;
        self.n += 1;
        if 2 * self.n > self.slots.len() {
            let old = std::mem::replace(self, Met::new(2 * self.n));
            old.slots.into_iter().filter(|&c| c != u32::MAX).for_each(|c| _ = self.add(c));
        }
        true
    }
}

fn cube_dir(face: usize, u: f32, v: f32) -> V3 {
    match face {
        0 => v3(1.0, u, v),
        1 => v3(-1.0, u, v),
        2 => v3(u, 1.0, v),
        3 => v3(u, -1.0, v),
        4 => v3(u, v, 1.0),
        _ => v3(u, v, -1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lookup_and_geometry() {
        let g = Grid::new(4);
        assert_eq!(g.n, 2562);
        assert!((g.area.iter().sum::<f32>() / 510.06e6 - 1.0).abs() < 1e-3);
        let mut r = Rng::new(1);
        for _ in 0..3000 {
            let q = r.dir();
            let c = g.nearest(q);
            let best = (0..g.n).max_by(|&a, &b| g.pos[a].dot(q).total_cmp(&g.pos[b].dot(q))).unwrap();
            assert!((g.pos[c as usize].dot(q) - g.pos[best].dot(q)).abs() < 1e-6);
            let (id, w) = g.bary(q);
            let p = (g.pos[id[0] as usize] * w[0] + g.pos[id[1] as usize] * w[1] + g.pos[id[2] as usize] * w[2]).norm();
            assert!((p - q).len() < 2e-2, "bary reconstructs the point");
        }
        // Gradient of f = x is the tangent part of the x axis.
        for i in (0..g.n).step_by(97) {
            let e = v3(1.0, 0.0, 0.0).tangent(g.pos[i]) * (1.0 / R_EARTH);
            let err = (g.grad(i, |j| g.pos[j].x) - e).len() * R_EARTH;
            assert!(err < 0.03, "gradient error {err} at {i}");
        }
    }
    /// Small discs look through a list and large ones through a table of slots, which grows when it gets full. Both have to find every cell once.
    #[test]
    fn a_disc_holds_every_cell_within_reach_once() {
        let g = Grid::new(4);
        let mut r = Rng::new(2);
        for km in [100.0, 600.0, 900.0, 2500.0, 9000.0, 25_000.0] {
            for _ in 0..20 {
                let p = r.dir();
                let far = |i: usize| 2.0 * ((g.pos[i] - p).len() * 0.5).min(1.0).asin() * R_EARTH;
                let mut found: Vec<u32> = g.disc(p, km).iter().map(|c| c.0).collect();
                found.sort_unstable();
                assert!(found.windows(2).all(|w| w[0] < w[1]), "a cell twice within {km} km");
                // The nearest cell always counts, even where none lies within reach.
                let near = g.nearest(p);
                let all: Vec<u32> = (0..g.n as u32).filter(|&i| i == near || far(i as usize) <= km).collect();
                assert_eq!(found, all, "{km} km around {p:?}");
            }
        }
        let mut met = Met::new(1);
        for turn in 0..2 {
            assert!((0..500).all(|k| met.add(k * 37)) && (0..500).all(|k| !met.add(k * 37)), "turn {turn}");
            met.clear();
        }
    }
    #[test]
    fn rotations_and_solver() {
        let q = Quat::from_rotvec([0.0, std::f64::consts::FRAC_PI_2, 0.0]).mat();
        assert!((q.mul(v3(0., 0., 1.)) - v3(1., 0., 0.)).len() < 1e-6);
        assert!((q.tmul(q.mul(v3(0.3, 0.5, -0.2))) - v3(0.3, 0.5, -0.2)).len() < 1e-6);
        let mut a = vec![0.0, 2.0, 1.0, 1.0];
        let mut b = vec![4.0, 3.0];
        solve_dense(&mut a, &mut b, 2);
        assert!((b[0] - 1.0).abs() < 1e-12 && (b[1] - 2.0).abs() < 1e-12);
    }
}
