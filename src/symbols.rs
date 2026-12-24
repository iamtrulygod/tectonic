//! What the fantasy map shows besides coasts and colours: where to draw mountains, trees, dunes and reeds. All of it follows
//! from the simulation, but for the ships and sea serpents. What grows in a place depends on its biome.
use crate::atlas::{Atlas, Cube, Water};
use crate::biome::Biome;
use crate::history::{Frame, F};
use crate::math::*;
use crate::planet::valleys::is_canyon;
use rayon::prelude::*;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(usize)]
pub enum Sign {
    Peak,
    Volcano,
    Hill,
    Broadleaf,
    Conifer,
    Palm,
    Dune,
    Reed,
    Tuft,
    Ice,
    Ship,
    Serpent,
    Acacia,
    Cypress,
    Cactus,
    Shrub,
    Mangrove,
    Mesa,
}
pub const SIGNS: usize = 18;
impl Sign {
    /// Room one takes on the paper, points.
    pub fn room(self) -> f32 {
        match self {
            Sign::Peak | Sign::Volcano => 19.0,
            Sign::Hill => 20.0,
            Sign::Broadleaf | Sign::Conifer | Sign::Palm => 7.6,
            Sign::Dune => 26.0,
            Sign::Reed => 17.0,
            Sign::Tuft => 40.0,
            Sign::Ice => 30.0,
            Sign::Ship | Sign::Serpent => 420.0,
            Sign::Acacia => 19.0,
            Sign::Cypress | Sign::Mangrove => 9.5,
            Sign::Cactus => 24.0,
            Sign::Shrub => 15.0,
            Sign::Mesa => 30.0,
        }
    }
}
/// What to draw where a biome covers the ground. `chance` mixes two kinds where two grow side by side.
fn grows(b: Biome, chance: f32) -> Option<Sign> {
    use Biome::*;
    let either = |x: Sign, share: f32, y: Sign| Some(if chance < share { x } else { y });
    match b {
        Rainforest | MonsoonForest | CloudForest | PeatSwamp | SeedlessForest => Some(Sign::Palm),
        DryForest => either(Sign::Palm, 0.5, Sign::Acacia),
        Broadleaf | Laurel | RiverForest => Some(Sign::Broadleaf),
        Mixed | ForestSteppe => either(Sign::Broadleaf, 0.5, Sign::Conifer),
        CoolRainforest | MountainForest | DarkTaiga | LightTaiga | DryPine => Some(Sign::Conifer),
        SwampForest => either(Sign::Broadleaf, 0.7, Sign::Reed),
        WinterRainWood => either(Sign::Cypress, 0.6, Sign::Broadleaf),
        Savanna | FernSavanna => either(Sign::Acacia, 0.7, Sign::Tuft),
        ThornScrub => either(Sign::Acacia, 0.3, Sign::Cactus),
        SemiDesert => Some(Sign::Cactus),
        WinterRainScrub => either(Sign::Cypress, 0.25, Sign::Shrub),
        ColdScrub | Heath | ShrubTundra | Paramo => Some(Sign::Shrub),
        ForestTundra => either(Sign::Conifer, 0.3, Sign::Shrub),
        TropicalGrass | Pampas | Prairie | Steppe | ColdSteppe | FernPrairie | AlpineMeadow | Puna | MossTundra | MossLand => Some(Sign::Tuft),
        Mangrove => Some(Sign::Mangrove),
        FloodedGrass | Marsh | SaltMarsh | Bog => Some(Sign::Reed),
        DuneSea => Some(Sign::Dune),
        RockyDesert => either(Sign::Mesa, 0.5, Sign::Hill),
        StonyDesert | ColdDesert | FogDesert if chance < 0.25 => Some(Sign::Dune),
        _ => None,
    }
}
/// The least distance between two symbols of a kind, radians.
pub const LEAST: f32 = 0.0042;
pub struct Symbol {
    pub at: V3,
    pub sign: Sign,
    /// Chooses among several drawings of the same thing.
    pub pick: u32,
    pub size: f32,
    /// Distance to the nearest more important one of its kind, radians. Showing those with room enough gives an even spread at any scale.
    pub clear: f32,
}

/// Points on a sphere, found by place.
struct Near {
    size: f32,
    bins: HashMap<(i32, i32, i32), Vec<V3>>,
}
impl Near {
    fn new(size: f32) -> Near {
        Near { size, bins: HashMap::new() }
    }
    fn key(&self, q: V3) -> (i32, i32, i32) {
        let k = |x: f32| (x / self.size).floor() as i32;
        (k(q.x), k(q.y), k(q.z))
    }
    fn add(&mut self, q: V3) {
        self.bins.entry(self.key(q)).or_default().push(q);
    }
    /// Is there one nearer than `r`, which may not be more than the size of a bin?
    fn any(&self, q: V3, r: f32) -> bool {
        let (x, y, z) = self.key(q);
        (0..27).any(|k| self.bins.get(&(x + k % 3 - 1, y + k / 3 % 3 - 1, z + k / 9 - 1)).is_some_and(|b| b.iter().any(|p| (*p - q).len() < r)))
    }
}
/// Spread points evenly at every scale, the best first: the distance within which each has no better one. Zero for those closer than `least`.
fn spread(points: &[(V3, f32)], most: f32, least: f32) -> Vec<f32> {
    let mut order: Vec<usize> = (0..points.len()).collect();
    order.sort_by(|&a, &b| points[b].1.total_cmp(&points[a].1));
    let mut clear = vec![0f32; points.len()];
    let mut r = most;
    let mut taken: Vec<V3> = vec![];
    while r >= least && !order.is_empty() {
        let mut near = Near::new(r);
        taken.iter().for_each(|&q| near.add(q));
        order.retain(|&i| {
            let q = points[i].0;
            if near.any(q, r) {
                return true;
            }
            near.add(q);
            taken.push(q);
            clear[i] = r;
            false
        });
        r /= 1.22;
    }
    clear
}

/// How the ground looks around each point of a coarser cube.
struct Sight {
    c: Cube,
    /// Mean height and the range of heights nearby, km.
    high: Vec<f32>,
    rough: Vec<f32>,
    /// The simulation's cell there.
    cell: Vec<u32>,
    water: Vec<Water>,
}
fn sight(f: &Frame, a: &Atlas, part: usize) -> Sight {
    let c = Cube { n: a.cube.n / part };
    let v: Vec<(f32, f32, u32, Water)> = (0..c.len())
        .into_par_iter()
        .map(|i| {
            let (face, x, y) = (i / (c.n * c.n), i % c.n, i / c.n % c.n);
            let at = |dx: usize, dy: usize| (face * a.cube.n + y * part + dy) * a.cube.n + x * part + dx;
            let (mut s, mut lo, mut hi, mut wet) = (0.0, 99f32, -99f32, 0);
            for k in 0..part * part {
                let j = at(k % part, k / part);
                let h = a.height[j].max(0.0);
                (s, lo, hi) = (s + h, lo.min(h), hi.max(h));
                wet += (a.water[j] != Water::Land) as usize;
            }
            let mid = a.water[at(part / 2, part / 2)];
            let water = if wet * 2 > part * part { if mid == Water::Land { Water::Sea } else { mid } } else { Water::Land };
            (s / (part * part) as f32, hi - lo, f.grid.nearest(f.under(c.dir(i))), water)
        })
        .collect();
    Sight { c, high: v.iter().map(|v| v.0).collect(), rough: v.iter().map(|v| v.1).collect(), cell: v.iter().map(|v| v.2).collect(), water: v.iter().map(|v| v.3).collect() }
}

/// Every symbol there may be, those that show at the smallest scale first.
pub fn symbols(f: &Frame, a: &Atlas, seed: u64) -> Vec<Symbol> {
    let s = sight(f, a, (a.cube.n / 384).max(1));
    let texel = 2.0 / s.c.n as f32;
    let mut kinds: HashMap<Sign, Vec<(V3, f32)>> = HashMap::new();
    let dice = |i: usize, k: u64| Rng::new(seed ^ (i as u64) << 8 ^ k).f();
    for i in (0..s.c.len()).filter(|&i| s.water[i] == Water::Land) {
        let q = (s.c.dir(i) + v3(dice(i, 1) - 0.5, dice(i, 2) - 0.5, dice(i, 3) - 0.5) * texel * 0.8).norm();
        let (j, c) = (a.cube.at(q), s.cell[i] as usize);
        let get = |x: F| f.get(x, c);
        if a.water[j] != Water::Land || !f.land(c) {
            continue;
        }
        let biome = Biome::of(a.biome[j]);
        let (high, rough, chance) = (s.high[i], s.rough[i], dice(i, 4));
        // Not every peak of a volcanic range is a volcano.
        let (sign, worth) = if get(F::Volc) > 3.0 && rough > 0.5 && high > 0.6 && dice(i, 9) < 0.35 {
            (Sign::Volcano, get(F::Volc) + high)
        } else if matches!(biome, Biome::IceSheet | Biome::Glacier) {
            (Sign::Ice, high + chance)
        } else if rough > 0.75 && high > 0.7 {
            (Sign::Peak, high + rough * 0.8 + chance * 0.2)
        } else if is_canyon(get(F::Valley), get(F::Wide)) && get(F::Wood) < 0.4 && a.coast[j] > 15.0 {
            (Sign::Mesa, get(F::Valley) + chance * 0.2)
        } else if let Some(sign) = grows(biome, chance).filter(|_| rough < 0.34 || biome.info().group == "Forests" || chance < 0.4) {
            // Keep marshes off the shore, or their reeds would stand in the sea.
            if sign == Sign::Reed && a.coast[j] < 8.0 {
                continue;
            }
            (sign, dice(i, 7) + get(F::Wood) * 0.5)
        } else if rough > 0.34 {
            (Sign::Hill, rough + 0.2 * chance)
        } else {
            continue;
        };
        kinds.entry(sign).or_default().push((q, worth));
    }
    // Ships and serpents keep to the open sea.
    for i in (0..s.c.len()).step_by(37).filter(|&i| s.water[i] == Water::Sea && s.c.dir(i).y.abs() < 0.8 && a.coast[a.cube.at(s.c.dir(i))] < -350.0) {
        let sign = if dice(i, 5) < 0.6 { Sign::Ship } else { Sign::Serpent };
        kinds.entry(sign).or_default().push((s.c.dir(i), dice(i, 6)));
    }
    let mut all: Vec<Symbol> = kinds
        .into_par_iter()
        .flat_map_iter(|(sign, points)| {
            let clear = spread(&points, 1.2, LEAST);
            points.into_iter().zip(clear).filter(|p| p.1 > 0.0).map(move |((at, worth), clear)| {
                let pick = (at.x.to_bits() ^ at.y.to_bits().rotate_left(9) ^ at.z.to_bits().rotate_left(17)).wrapping_mul(2654435761) >> 7;
                let size = match sign { Sign::Peak => 0.72 + 0.14 * worth.min(5.0), Sign::Volcano => 1.25, Sign::Mesa => 0.8 + 0.25 * worth.min(2.0), _ => 0.88 + 0.24 * (pick % 97) as f32 / 97.0 };
                Symbol { at, sign, pick, size, clear }
            }).collect::<Vec<_>>()
        })
        .collect();
    // The same order on every run.
    all.sort_by(|a, b| b.clear.total_cmp(&a.clear).then(a.at.x.total_cmp(&b.at.x)));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_are_spread_evenly_at_every_scale() {
        let mut r = Rng::new(5);
        let points: Vec<(V3, f32)> = (0..4000).map(|_| (r.dir(), r.f())).collect();
        let clear = spread(&points, 1.0, 0.02);
        for room in [0.5, 0.2, 0.08] {
            let on: Vec<V3> = points.iter().zip(&clear).filter(|p| *p.1 >= room).map(|p| p.0 .0).collect();
            let gap = |q: V3| on.iter().map(|p| (*p - q).len()).filter(|&d| d > 0.0).fold(9f32, f32::min);
            assert!(on.iter().all(|&q| gap(q) >= room * 0.999), "two stand closer than {room}");
            // Nowhere is there room for one more, give or take a step of the scale.
            assert!(points.iter().zip(&clear).filter(|p| *p.1 < room).all(|p| gap(p.0 .0) <= room * 1.23), "a gap at {room}");
        }
    }
}
