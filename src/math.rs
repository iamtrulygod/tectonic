//! Small vector maths and a deterministic random number generator.
use std::ops::{Add, AddAssign, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
crate::fields!(V3 { x, y, z });
pub const fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}
impl V3 {
    pub const ZERO: V3 = v3(0.0, 0.0, 0.0);
    #[inline(always)]
    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    #[inline(always)]
    pub fn cross(self, o: V3) -> V3 {
        v3(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn norm(self) -> V3 {
        let l = self.len();
        if l > 1e-20 {
            self * (1.0 / l)
        } else {
            self
        }
    }
    /// Component tangent to the unit sphere at `p`.
    pub fn tangent(self, p: V3) -> V3 {
        self - p * self.dot(p)
    }
    /// Unit vectors pointing east and north at this point of the unit sphere (y is the spin axis).
    pub fn east_north(self) -> (V3, V3) {
        let e = v3(self.z, 0.0, -self.x);
        let e = if e.len() < 1e-6 { v3(1.0, 0.0, 0.0) } else { e.norm() };
        (e, self.cross(e))
    }
    pub fn from_lat_lon(lat_deg: f32, lon_deg: f32) -> V3 {
        let (la, lo) = (lat_deg.to_radians(), lon_deg.to_radians());
        v3(la.cos() * lo.sin(), la.sin(), la.cos() * lo.cos())
    }
    /// (latitude, longitude) in degrees.
    pub fn lat_lon(self) -> (f32, f32) {
        (
            self.y.clamp(-1.0, 1.0).asin().to_degrees(),
            self.x.atan2(self.z).to_degrees(),
        )
    }
}
impl Add for V3 {
    type Output = V3;
    #[inline(always)]
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl AddAssign for V3 {
    #[inline(always)]
    fn add_assign(&mut self, o: V3) {
        *self = *self + o
    }
}
impl Sub for V3 {
    type Output = V3;
    #[inline(always)]
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f32> for V3 {
    type Output = V3;
    #[inline(always)]
    fn mul(self, s: f32) -> V3 {
        v3(self.x * s, self.y * s, self.z * s)
    }
}
impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        v3(-self.x, -self.y, -self.z)
    }
}

/// Row-major rotation matrix.
#[derive(Clone, Copy, Debug)]
pub struct M3(pub [V3; 3]);
crate::wraps!(M3);
impl Default for M3 {
    fn default() -> M3 {
        M3::ID
    }
}
impl M3 {
    pub const ID: M3 = M3([v3(1., 0., 0.), v3(0., 1., 0.), v3(0., 0., 1.)]);
    #[inline(always)]
    pub fn mul(&self, v: V3) -> V3 {
        v3(self.0[0].dot(v), self.0[1].dot(v), self.0[2].dot(v))
    }
    /// The rotation a share `w` of the way from this one to another nearby.
    pub fn towards(&self, to: &M3, w: f32) -> M3 {
        let row = |k: usize| self.0[k] * (1.0 - w) + to.0[k] * w;
        let x = row(0).norm();
        let y = row(1).tangent(x).norm();
        M3([x, y, x.cross(y)])
    }
    /// Multiply by the transpose (= inverse for rotations).
    #[inline(always)]
    pub fn tmul(&self, v: V3) -> V3 {
        self.0[0] * v.x + self.0[1] * v.y + self.0[2] * v.z
    }
}

/// Unit quaternion (w, x, y, z) in double precision, so 4 Gyr of small rotations stay exact.
#[derive(Clone, Copy, Debug)]
pub struct Quat(pub [f64; 4]);
crate::wraps!(Quat);
impl Quat {
    pub const ID: Quat = Quat([1., 0., 0., 0.]);
    pub fn from_rotvec(w: [f64; 3]) -> Quat {
        let a = (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt();
        if a < 1e-15 {
            return Quat::ID;
        }
        let s = (a * 0.5).sin() / a;
        Quat([(a * 0.5).cos(), w[0] * s, w[1] * s, w[2] * s])
    }
    pub fn mul(self, o: Quat) -> Quat {
        let (a, b) = (self.0, o.0);
        let q = [
            a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
            a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
            a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
            a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
        ];
        let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        Quat([q[0] / n, q[1] / n, q[2] / n, q[3] / n])
    }
    pub fn mat(self) -> M3 {
        let [w, x, y, z] = self.0;
        let f = |v: f64| v as f32;
        M3([
            v3(f(1. - 2. * (y * y + z * z)), f(2. * (x * y - w * z)), f(2. * (x * z + w * y))),
            v3(f(2. * (x * y + w * z)), f(1. - 2. * (x * x + z * z)), f(2. * (y * z - w * x))),
            v3(f(2. * (x * z - w * y)), f(2. * (y * z + w * x)), f(1. - 2. * (x * x + y * y))),
        ])
    }
}

/// xoshiro256++ seeded through splitmix64.
#[derive(Clone, Debug)]
pub struct Rng([u64; 4]);
crate::wraps!(Rng);
impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mut s = seed.wrapping_add(0x9E3779B97F4A7C15);
        let mut n = || {
            s = s.wrapping_add(0x9E3779B97F4A7C15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
            z ^ (z >> 31)
        };
        Rng([n(), n(), n(), n()])
    }
    pub fn u64(&mut self) -> u64 {
        let s = &mut self.0;
        let r = s[0].wrapping_add(s[3]).rotate_left(23).wrapping_add(s[0]);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        r
    }
    pub fn f(&mut self) -> f32 {
        ((self.u64() >> 40) as f32) / (1u64 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.u64() % n.max(1) as u64) as usize
    }
    pub fn poisson(&mut self, mean: f32) -> u32 {
        if mean <= 0.0 {
            return 0;
        }
        if mean > 30.0 {
            // Normal approximation.
            let g = (-2.0 * (1.0 - self.f()).ln()).sqrt() * (std::f32::consts::TAU * self.f()).cos();
            return (mean + g * mean.sqrt()).round().max(0.0) as u32;
        }
        let (l, mut k, mut p) = ((-mean).exp(), 0, 1.0);
        loop {
            p *= self.f();
            if p <= l {
                return k;
            }
            k += 1;
        }
    }
    pub fn dir(&mut self) -> V3 {
        let y = self.range(-1.0, 1.0);
        let a = self.range(0.0, std::f32::consts::TAU);
        let r = (1.0 - y * y).max(0.0).sqrt();
        v3(r * a.cos(), y, r * a.sin())
    }
}

#[inline(always)]
pub fn sat(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}
#[inline(always)]
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = sat((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}
#[inline(always)]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Solve A x = b in place with partial pivoting; A is n*n row-major.
pub fn solve_dense(a: &mut [f64], b: &mut [f64], n: usize) {
    for c in 0..n {
        let mut p = c;
        for r in c + 1..n {
            if a[r * n + c].abs() > a[p * n + c].abs() {
                p = r;
            }
        }
        if a[p * n + c].abs() < 1e-300 {
            continue;
        }
        if p != c {
            for k in c..n {
                a.swap(p * n + k, c * n + k);
            }
            b.swap(p, c);
        }
        let inv = 1.0 / a[c * n + c];
        for r in c + 1..n {
            let f = a[r * n + c] * inv;
            if f != 0.0 {
                for k in c..n {
                    a[r * n + k] -= f * a[c * n + k];
                }
                b[r] -= f * b[c];
            }
        }
    }
    for c in (0..n).rev() {
        let mut s = b[c];
        for k in c + 1..n {
            s -= a[c * n + k] * b[k];
        }
        let d = a[c * n + c];
        b[c] = if d.abs() < 1e-300 { 0.0 } else { s / d };
    }
}

/// Value noise on the sphere, fractal sum, roughly in -1..1.
pub fn fbm(p: V3, seed: u32, octaves: u32) -> f32 {
    fn h(x: i32, y: i32, z: i32, s: u32) -> f32 {
        let mut n = (x as u32).wrapping_mul(0x8da6b343)
            ^ (y as u32).wrapping_mul(0xd8163841)
            ^ (z as u32).wrapping_mul(0xcb1ab31f)
            ^ s.wrapping_mul(0x9e3779b9);
        n = (n ^ (n >> 15)).wrapping_mul(0x2c1b3c6d);
        n = (n ^ (n >> 12)).wrapping_mul(0x297a2d39);
        n ^= n >> 15;
        n as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
    let (mut a, mut f, mut s) = (0.5, 1.0, 0.0);
    for o in 0..octaves {
        let q = p * f + v3(17.3, 5.7, 31.1) * (o as f32 + 1.0);
        let (ix, iy, iz) = (q.x.floor(), q.y.floor(), q.z.floor());
        let w = |t: f32| t * t * (3.0 - 2.0 * t);
        let (fx, fy, fz) = (w(q.x - ix), w(q.y - iy), w(q.z - iz));
        let g = |a: i32, b: i32, c: i32| h(ix as i32 + a, iy as i32 + b, iz as i32 + c, seed + o * 131);
        let l = lerp;
        let v = l(
            l(l(g(0, 0, 0), g(1, 0, 0), fx), l(g(0, 1, 0), g(1, 1, 0), fx), fy),
            l(l(g(0, 0, 1), g(1, 0, 1), fx), l(g(0, 1, 1), g(1, 1, 1), fx), fy),
            fz,
        );
        s += v * a;
        a *= 0.5;
        f *= 2.0;
    }
    s
}
