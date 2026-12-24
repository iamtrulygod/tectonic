//! Asteroid and comet impacts. The size distribution and crater scaling follow Johnson et al.
//! (2016): impactors like the main belt, D_final from their Eq. 4, and a flux 20-40 times today's
//! at 3.2-3.5 Ga as recorded by Archean spherule beds. What a strike does to the crust follows Collins,
//! Melosh & Marcus (2005), "Earth Impact Effects Program".
use super::*;
use std::f32::consts::PI;

#[derive(Clone, Debug, Default)]
pub struct Crater {
    pub name: Option<&'static str>,
    /// Final rim diameter, km.
    pub d: f32,
    pub t: f32,
    pub plate: u32,
    /// Position on the plate's own raster.
    pub loc: V3,
    /// Present world position.
    pub pos: V3,
    /// Fraction of the original relief not yet eroded or buried.
    pub fresh: f32,
}
crate::fields!(Crater { name, d, t, plate, loc, pos, fresh });

/// What one strike did to the rock, for working out what it does next.
#[derive(Clone, Copy, Debug)]
pub(super) struct Struck {
    pub x: V3,
    /// Crater diameter, and what it would have been without water in the way, km.
    pub d: f32,
    pub whole: f32,
    /// Energy that reached rock, and all of it, J.
    pub e: f32,
    pub force: f32,
    /// Sediment there before, km.
    pub sed: f32,
    /// Rock dug and scattered, Gt.
    pub moved: f64,
}

/// Dated terrestrial craters >= ~50 km (Earth Impact Database ages and rim diameters):
/// name, age Myr, diameter km, estimated latitude then, on land or shelf.
pub const KNOWN: &[(&str, f32, f32, f32)] = &[
    ("Yarrabubba", 2229.0, 70.0, 20.0),
    ("Vredefort", 2023.0, 280.0, -25.0),
    ("Sudbury", 1849.0, 200.0, 40.0),
    ("Acraman", 580.0, 90.0, 10.0),
    ("Woodleigh", 364.0, 90.0, -30.0),
    ("Charlevoix", 450.0, 54.0, -25.0),
    ("Siljan", 377.0, 52.0, -10.0),
    ("Manicouagan", 214.0, 100.0, 25.0),
    ("Puchezh-Katunki", 195.0, 80.0, 55.0),
    ("Morokweng", 146.0, 70.0, -45.0),
    ("Tookoonooka", 125.0, 55.0, -65.0),
    ("Kara", 70.3, 65.0, 65.0),
    ("Chicxulub", 66.04, 180.0, 25.0),
    ("Popigai", 35.7, 100.0, 70.0),
    ("Chesapeake Bay", 35.0, 85.0, 38.0),
];

/// Impact rate relative to today. ~30x at 3.35 Ga and a few times today's at 2.56 Ga match the
/// spherule beds; the exponential is extended back to 4 Ga.
pub fn flux(t: f32) -> f32 {
    1.0 + 29.0 * ((-t - 3350.0) / 340.0).exp()
}
/// Craters >= 100 km per Myr on today's Earth.
const RATE_100: f32 = 0.025;
/// Cumulative slope of crater diameters: impactors ~L^-2.4 with D ~ L^0.88.
const SLOPE: f32 = 2.7;
const D_MIN: f32 = 60.0;

/// Impactor diameter (km) needed for a final crater diameter (km): Johnson et al. (2016) Eq. 4,
/// 45 degrees, 20 km/s, D_sc = 4 km, equal densities.
pub fn impactor_km(d: f32) -> f32 {
    let k = 1.52 * 20000f32.powf(0.5) * 9.81f32.powf(-0.25) * 4000f32.powf(-0.13) * 45f32.to_radians().sin().powf(0.38);
    (d * 1000.0 / k).powf(1.0 / 0.88) / 1000.0
}
/// Final crater diameter (km) dug by an impactor of the given diameter (km).
pub fn crater_km(l: f32) -> f32 {
    100.0 * (l / impactor_km(100.0)).powf(0.88)
}
/// Kinetic energy in joules.
pub fn energy(d: f32) -> f32 {
    let l = impactor_km(d) * 1000.0;
    0.5 * 3000.0 * std::f32::consts::PI / 6.0 * l.powi(3) * 20000f32.powi(2)
}

/// The bowl a strike opens before its walls collapse into a wider, shallower crater `d` km across, km wide
/// (Collins et al. Eq. 27, with the 4 km that Johnson et al. use for where collapse starts).
fn bowl_km(d: f32) -> f32 {
    (d * 4f32.powf(0.13) / 1.17).powf(1.0 / 1.13)
}
/// Rock that lands beyond the rim, km^3. The bowl throws out rock to a tenth of its width deep and pushes the rest
/// aside. Ejecta thins as the cube of distance, so the share landing beyond the rim is bowl width / crater width.
fn thrown_out(d: f32) -> f32 {
    let b = bowl_km(d);
    PI / 8.0 * 0.1 * b.powi(3) * (b / d).min(1.0)
}
/// Share of its speed an asteroid keeps through `deep` km of water, at 45 degrees (Collins et al. Eq. 65).
fn slowed(size: f32, deep: f32) -> f32 {
    (-3.0 * 0.877 * deep.max(0.0) / (2.0 * 3.0 * size * 45f32.to_radians().sin())).exp()
}
/// How far the mantle rises to make up for rock missing from a crater, 0..1. The rest is held by the plate, bending as
/// an elastic sheet a third as thick as the cold plate (down to ~450 C). Small craters are held, wide ones float.
fn floats(d: f32, lith: f32) -> f32 {
    let stiff = 7e10 * (lith / 3.0 * 1000.0).powi(3) / (12.0 * (1.0 - 0.25 * 0.25));
    1.0 / (1.0 + stiff * (PI / (d * 1000.0)).powi(4) / (3300.0 * 9.81))
}
/// The share of random impacts of size `d` that dated ones stand in for. The random rate already counts every impact, so
/// adding the dated ones on top counted them twice.
fn stood_in(d: f32, flux_mul: f32) -> f32 {
    const SIZES: [f32; 5] = [D_MIN, 75.0, 95.0, 150.0, 300.0];
    let Some(k) = (0..4).find(|&k| (SIZES[k]..SIZES[k + 1]).contains(&d)) else { return 0.0 };
    let since = KNOWN.iter().map(|c| c.1).fold(0.0, f32::max);
    // The integral of `flux` from then to now.
    let time = since + 29.0 * 340.0 * (((since - 3350.0) / 340.0).exp() - (-3350.0f32 / 340.0).exp());
    let random = RATE_100 * ((100.0 / SIZES[k]).powf(SLOPE) - (100.0 / SIZES[k + 1]).powf(SLOPE)) * time * flux_mul;
    let dated = KNOWN.iter().filter(|c| (SIZES[k]..SIZES[k + 1]).contains(&c.2)).count() as f32;
    (dated / random.max(1e-6)).min(1.0)
}
/// Sizes of the random craters that form in `dt` Myr around time `t`.
fn random_sizes(rng: &mut Rng, p: &Params, t: f32, dt: f32) -> Vec<f32> {
    let mean = RATE_100 * (100.0 / D_MIN).powf(SLOPE) * flux(t) * p.impact_flux * dt;
    let dated = p.known_impacts && KNOWN.iter().any(|c| t >= -c.1);
    (0..rng.poisson(mean))
        .filter_map(|_| {
            let d = (D_MIN * (1.0 - rng.f()).max(1e-7).powf(-1.0 / SLOPE)).min(2600.0);
            (!dated || rng.f() >= stood_in(d, p.impact_flux)).then_some(d)
        })
        .collect()
}

impl Sim {
    pub(crate) fn impacts(&mut self) {
        let t = self.t as f32;
        let mut hits: Vec<(V3, f32, Option<&'static str>)> = self.pending_impacts.drain(..).map(|(p, d)| (p, d, None)).collect();
        let asked = hits.len();
        for d in random_sizes(&mut self.rng, &self.p, t, self.dt) {
            hits.push((self.rng.dir(), d, None));
        }
        if self.p.known_impacts {
            for (k, &(name, age, d, lat)) in KNOWN.iter().enumerate() {
                if t >= -age && t - self.dt < -age && self.p.t_start < -age && self.known_done & (1 << k) == 0 {
                    self.known_done |= 1 << k;
                    hits.push((self.site(lat), d, Some(name)));
                }
            }
        }
        if !hits.is_empty() {
            let mut melt = vec![];
            let mut mud = [vec![0f64; self.g.n], vec![0f64; self.g.n]];
            let mut moved = 0.0;
            for (k, (x, d, name)) in hits.into_iter().enumerate() {
                let hit = self.strike(x, d, name, &mut melt);
                let mut after = self.aftermath(&hit);
                after.tsunami = self.tsunami(&hit, &mut mud);
                moved += hit.moved + after.tsunami.moved as f64 * RHO[books::SEDIMENT];
                self.report(&hit, name, &after, k < asked);
            }
            self.resettle(mud);
            // Digging, scattering and mud flows move rock; only the melt comes from the mantle.
            self.enter(Some(moved));
            for (j, h) in melt {
                self.d[j].ho += h;
                self.d[j].volc += h;
            }
        }
        // Craters ride their plates, wear down, and vanish when the crust under them does.
        let g = self.g.clone();
        let ids: HashMap<u32, usize> = self.plates.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
        let (plates, ero, dt) = (&self.plates, &self.erosion, self.dt);
        self.craters.retain_mut(|c| {
            let Some(&k) = ids.get(&c.plate) else { return false };
            let p = &plates[k];
            if p.get(g.nearest(c.loc)).is_none() {
                return false;
            }
            c.pos = p.m.mul(c.loc);
            let i = g.nearest(c.pos) as usize;
            // Structural relief is ~a tenth of the diameter for these basins, up to ~10 km.
            let deep = (0.06 * c.d).clamp(3.0, 14.0);
            c.fresh -= ero[i].abs() * dt / deep + dt / 6000.0;
            c.fresh > 0.02
        });
    }

    /// A spot of emergent or shallow continental crust near the given latitude.
    fn site(&mut self, lat: f32) -> V3 {
        let g = self.g.clone();
        let mut best = (f32::MAX, self.rng.dir());
        for _ in 0..4000 {
            let i = self.rng.below(g.n);
            if self.col[i].hc < 25.0 || self.z[i] < self.sea_level - 0.3 {
                continue;
            }
            let e = (g.pos[i].lat_lon().0 - lat).abs();
            if e < best.0 {
                best = (e, g.pos[i]);
            }
            if e < 4.0 {
                break;
            }
        }
        best.1
    }

    /// Where `n` points around `x` fall, as a share of them per cell. `r` gives the distance (km) of the point that a
    /// share `u` of the others lie inside of, so any grid gets the same amount in the same places.
    fn scatter(&self, x: V3, n: f32, r: impl Fn(f32) -> f32) -> Vec<(usize, f32)> {
        let g = &self.g;
        let n = n.clamp(400.0, 30000.0) as usize;
        let (e, m) = x.east_north();
        let mut cells = std::collections::BTreeMap::new();
        for k in 0..n {
            let a = r((k as f32 + 0.5) / n as f32) / R_EARTH;
            let way = (k as f64 * 2.399963229728653 % std::f64::consts::TAU) as f32;
            let p = (x * a.cos() + (e * way.cos() + m * way.sin()) * a.sin()).norm();
            *cells.entry(g.nearest(p) as usize).or_insert(0u32) += 1;
        }
        cells.into_iter().map(|(j, k)| (j, k as f32 / n as f32)).collect()
    }

    /// One impact. Rock is dug from the inner half of the crater, where gravity finds the crust thinned under the
    /// Moon's basins (Neumann et al. 2015), and lands outside the rim. Adds the basalt that melted mantle leaves behind to `melt`,
    /// km per cell.
    fn strike(&mut self, x: V3, d: f32, name: Option<&'static str>, melt: &mut Vec<(usize, f32)>) -> Struck {
        let g = self.g.clone();
        let t = self.t as f32;
        let size = impactor_km(d);
        self.impacts_total += 1;
        let force = energy(d);
        self.impact_energy += force;
        // What the air and the sea do not get stays in the rock.
        self.mantle.heat.due += (1.0 - aftermath::HEAT as f64) * force as f64 / mantle::TW_MYR;
        self.water += space::carried(d);
        self.from_space += space::carried(d);
        let c0 = g.nearest(x) as usize;
        let sea = self.sea[c0];
        // Deep water or ice slows a small asteroid before it reaches rock. Dated craters are the size they are.
        let wet = if sea { self.sea_level - self.z[c0] } else { self.ice[c0] + self.lake[c0] };
        let slow = if name.is_none() { slowed(size, wet) } else { 1.0 };
        let (whole, d, e) = (d, d * slow.sqrt(), force * slow * slow);
        let r = 0.5 * d;
        let here = self.col[c0];

        // Dig, from the top down, but leave a tenth of the crust: below it the mantle flows back.
        let hole = PI * (0.5 * r).powi(2);
        let deep = thrown_out(d) / hole;
        let inner = self.scatter(x, 40.0 * hole / g.area[c0], |u| 0.5 * r * u.sqrt());
        let sink = |c: &Col, h: [f32; 3]| {
            // What strength holds up needs no buoyancy, and carries the water in it too.
            let held = (1.0 - floats(d, c.lith)) / if sea { crust::LOAD } else { 1.0 };
            held * ((1.0 - 0.303) * h[0] + (1.0 - 0.1303) * h[1] + (1.0 - 0.1212) * h[2])
        };
        let (mut out, mut sand) = ([0f64; 3], 0f64);
        for &(j, w) in &inner {
            let (c, now) = (self.col[j], &mut self.d[j]);
            let part = (w * hole / g.area[j]).min(1.0);
            let have = [c.sed + now.sed, c.hc + now.hc, c.ho + now.ho].map(|h| h.max(0.0));
            let mut left = deep.min(0.9 * have.iter().sum::<f32>());
            let h = have.map(|h| {
                let take = h.min(left);
                left -= take;
                take * part
            });
            now.dent += sink(&c, h);
            // Count what single precision really took, so that exactly this lands again.
            for (k, x) in [&mut now.sed, &mut now.hc, &mut now.ho].into_iter().enumerate() {
                let was = *x;
                *x -= h[k];
                let took = (was - *x) as f64 * g.area[j] as f64;
                out[k] += took;
                if k == 0 {
                    sand += took * c.sand as f64;
                }
            }
        }
        // It lands beyond the rim, thinning as the cube of distance. What falls closer slides back in (Collins et al. 2005).
        let near = r / (6.0 * r).min(9000.0);
        let sandy = (sand / out[0].max(1e-9)) as f32;
        let (mut owed, mut rest) = (out, 1f64);
        for (j, w) in self.scatter(x, 10.0 * PI * (6.0 * r).powi(2) / g.area[c0], |u| r / (near + (1.0 - near) * u)) {
            // Each cell takes its share of what is left, which passes rounding error on instead of adding it up.
            let h = owed.map(|v| (v * (w as f64 / rest).min(1.0)) as f32 / g.area[j]);
            rest -= w as f64;
            let (c, now) = (self.col[j], &mut self.d[j]);
            for (k, x) in [&mut now.sed, &mut now.hc, &mut now.ho].into_iter().enumerate() {
                let was = *x;
                *x += h[k];
                owed[k] -= (*x - was) as f64 * g.area[j] as f64;
            }
            now.sort(h[0], sandy, c.sand);
            now.dent -= sink(&c, h);
            let blanket = h.iter().sum::<f32>();
            now.imp += (blanket * 2.5).min(0.5);
            // A metre of it buries a forest.
            if self.cover[j].wood > 0.0 {
                self.felled.resize(g.n, 0.0);
                self.felled[j] = self.felled[j].max(sat(blanket / 0.001));
            }
        }

        // The shock melts a half-ball of rock. The part of it below the crust is mantle, up to a quarter of which is
        // basalt (Ringwood's pyrolite). The plate loses as much of its cold thickness as melts. Whether a giant impact
        // also sets off lasting eruptions is disputed; Ivanov & Melosh (2003) find it does not at 250-300 km.
        let melted = 8.9e-12 * e * 45f32.to_radians().sin() / 1e9;
        let ball = (1.5 * melted / PI).cbrt();
        let top = ((here.hc + here.ho + here.sed) / ball).min(1.0);
        let basalt = 0.25 * melted * (1.0 - 1.5 * top + 0.5 * top.powi(3));
        for &(j, w) in &inner {
            let part = (w * hole / g.area[j]).min(1.0);
            self.d[j].thin -= (1.0 - (part * melted / hole / self.col[j].lith.max(8.0)).min(0.8)).ln();
            melt.push((j, w * basalt / g.area[j]));
        }
        // Everything inside the rim is shattered and heated.
        for (j, w) in self.scatter(x, 160.0 * hole / g.area[c0], |u| r * u.sqrt()) {
            let part = (w * PI * r * r / g.area[j]).min(1.0);
            self.d[j].weak += part * 0.3;
            self.d[j].therm += part;
            self.d[j].imp += if j == c0 { part.max(0.25) } else { part };
            if self.cover[j].wood > 0.0 {
                self.felled.resize(g.n, 0.0);
                self.felled[j] = self.felled[j].max(part);
            }
        }
        let p = &self.plates[self.own[c0] as usize];
        self.craters.push(Crater { name, d, t, plate: p.id, loc: p.m.tmul(x), pos: x, fresh: 1.0 });
        let moved = out[0] * RHO[books::SEDIMENT] + out[1] * RHO[books::FELSIC] + out[2] * RHO[books::BASALT];
        Struck { x, d, whole, e, force, sed: here.sed, moved }
    }

    /// Put an impact in the log. Only the largest are worth a line during the heavy early bombardment, unless one froze the planet
    /// or someone asked for it.
    fn report(&mut self, hit: &Struck, name: Option<&'static str>, after: &Aftermath, asked: bool) {
        let t = self.t as f32;
        let bar = if t < -3000.0 { 700.0 } else if t < -2400.0 { 300.0 } else { 100.0 };
        if name.is_some() || asked || hit.d >= bar || after.froze {
            let what = if self.col[self.g.nearest(hit.x) as usize].cont() { "continent" } else { "ocean" };
            let n = name.map_or(String::new(), |n| format!("{n}: "));
            let text = format!("{n}{:.0} km crater, {:.0} km asteroid, {what}, {:.0e} Mt", hit.d, impactor_km(hit.whole), hit.force / 4.184e15);
            self.log(EventKind::Impact, text, Some(hit.x));
            self.events.last_mut().unwrap().after = after.tell();
        }
    }

    pub(crate) fn rehome_craters(&mut self) {
        let g = self.g.clone();
        for c in &mut self.craters {
            let p = &self.plates[self.own[g.nearest(c.pos) as usize] as usize];
            c.plate = p.id;
            c.loc = p.m.tmul(c.pos);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crater_scaling_matches_johnson_2016() {
        // They need a 13.2 km impactor at 22 km/s for a 160 km crater; ours is at 20 km/s.
        let l = impactor_km(160.0) * (20f32 / 22.0).powf(0.5 / 0.88);
        assert!((l - 13.2).abs() < 0.7, "{l}");
        assert!((20.0..40.0).contains(&flux(-3350.0)));
        assert!(flux(-2560.0) < 10.0);
    }

    /// A planet with a wide continent and wide seafloor, and the middle of each.
    fn planet(level: u32) -> (Sim, [usize; 2]) {
        let mut s = Sim::new(Params { level, seed: 2, impact_flux: 0.0, known_impacts: false, t_start: -1000.0, crust0: 0.8, water0: 0.5, ..Default::default() });
        (0..4).for_each(|_| s.step());
        let g = s.g.clone();
        let at = [true, false].map(|land| {
            let same = |i: usize| if land { (28.0..45.0).contains(&s.col[i].hc) } else { s.col[i].hc < 1.0 };
            let clear = |i: usize| g.disc(g.pos[i], 1500.0).iter().filter(|c| !same(c.0 as usize) || s.own[c.0 as usize] != s.own[i]).map(|c| c.1).fold(1500.0, f32::min);
            (0..g.n).step_by((g.n / 2500).max(1)).filter(|&i| same(i)).max_by(|&a, &b| clear(a).total_cmp(&clear(b))).unwrap()
        });
        (s, at)
    }
    /// Height and crust thickness over the inner part of a crater `d` km wide, on a struck planet minus the same one left alone.
    fn change(s: &Sim, at: usize, d: f32) -> [f32; 2] {
        let (mut hit, mut calm) = (s.clone(), s.clone());
        hit.pending_impacts.push((s.g.pos[at], d));
        (0..2).for_each(|_| { hit.step(); calm.step() });
        let on = s.g.disc(s.g.pos[at], 0.3 * d);
        let mean = |f: &dyn Fn(&Sim, usize) -> f32| on.iter().map(|c| f(&hit, c.0 as usize) - f(&calm, c.0 as usize)).sum::<f32>() / on.len() as f32;
        [mean(&|s, i| s.z[i]), mean(&|s, i| s.col[i].hc + s.col[i].ho + s.col[i].sed)]
    }

    /// Big craters once rose into domes up to 3 km high, because a strike thinned the plate far more than it could melt.
    /// The seafloor was never dug at all.
    #[test]
    fn craters_are_hollows_on_land_and_seafloor() {
        let (s, at) = planet(6);
        for (i, what) in at.into_iter().zip(["land", "seafloor"]) {
            for d in [180.0, 400.0, 1000.0] {
                let [z, crust] = change(&s, i, d);
                assert!(z < -0.1, "a {d} km crater moved the {what} by {z:+.2} km");
                assert!(crust < -0.5, "a {d} km crater changed the {what}'s crust by {crust:+.2} km");
            }
        }
    }

    /// Craters near the size of a cell once lost up to half of their hole, and grids disagreed about the rest.
    #[test]
    fn every_grid_digs_the_same_hole_and_loses_no_rock() {
        for level in [4, 5, 6] {
            let (mut s, [land, _]) = planet(level);
            (0..s.g.n).for_each(|i| (s.col[i].sed, s.col[i].sand) = (0.3, if i % 2 == 0 { 0.6 } else { 0.1 }));
            for d in [70.0, 130.0, 180.0, 200.0, 400.0] {
                for off in [0.0, 0.4] {
                    s.d.iter_mut().for_each(|d| *d = Delta::default());
                    let x = (s.g.pos[land] + s.g.pos[s.g.nb(land)[0] as usize] * off).norm();
                    // A name stands for a crater of known size, which water does not shrink.
                    let moved = s.strike(x, d, Some("Test"), &mut vec![]).moved;
                    let left: f64 = s.tally().iter().sum();
                    assert!(left.abs() < 1e-5 * moved, "{left:.1e} of {moved:.1e} Gt went missing");
                    let km3 = moved / RHO[books::FELSIC];
                    assert!(s.sand_due().abs() < 1e-4 * km3, "{:.1} of {km3:.0} km3 turned to sand", s.sand_due());
                    assert!((km3 / thrown_out(d) as f64 - 1.0).abs() < 0.12, "level {level} digs {km3:.0} km3 for a {d} km crater, not {:.0}", thrown_out(d));
                }
            }
        }
    }

    /// Chicxulub: ~1 km deep, with the crust's base 1.5-2 km higher under the middle (Christeson et al. 2009), so ~3 km thinner.
    #[test]
    fn a_crater_like_chicxulub_is_as_deep_as_the_real_one() {
        let hole = thrown_out(180.0) / (PI * 45f32.powi(2));
        assert!((2.5..4.0).contains(&hole), "the crust thins by {hole:.1} km");
        let mean = thrown_out(180.0) / (PI * 90f32.powi(2));
        assert!((0.7..1.3).contains(&mean), "the hollow is {mean:.1} km deep on average");
        // The plate holds it down; a basin 1000 km wide floats.
        assert!(floats(180.0, 130.0) < 0.6 && floats(1000.0, 130.0) > 0.98);
    }

    #[test]
    fn deep_water_shields_the_seafloor_from_small_asteroids() {
        assert!(slowed(1.0, 4.0) < 0.1 && slowed(15.0, 4.0) > 0.8);
        let (mut s, [land, sea]) = planet(4);
        (s.sea[land], s.sea[sea]) = (false, true);
        s.z[sea] = s.sea_level - 4.0;
        for i in [land, sea] {
            s.strike(s.g.pos[i], 60.0, None, &mut vec![]);
        }
        assert!(s.craters[0].d == 60.0 && s.craters[1].d < 50.0, "{} and {} km", s.craters[0].d, s.craters[1].d);
    }

    /// Dated impacts were added on top of a random rate that already counts them.
    #[test]
    fn dated_impacts_replace_random_ones() {
        let count = |known: bool| {
            let p = Params { known_impacts: known, ..Default::default() };
            let mut rng = Rng::new(5);
            let mut n = [0f32; 2];
            for _ in 0..400 {
                for t in (-2235..0).step_by(5) {
                    for d in random_sizes(&mut rng, &p, t as f32, 5.0) {
                        n[(d >= 150.0) as usize] += 1.0 / 400.0;
                    }
                }
            }
            n
        };
        let (all, rest) = (count(false), count(true));
        for (k, small) in [(0, true), (1, false)] {
            let dated = KNOWN.iter().filter(|c| c.2 >= D_MIN && (c.2 < 150.0) == small).count() as f32;
            let gap = all[k] - rest[k];
            assert!((gap - dated).abs() < 0.15 * dated + 0.4 * small as u8 as f32, "{dated} dated impacts replace {gap:.1} of {:.1}", all[k]);
        }
    }
}
