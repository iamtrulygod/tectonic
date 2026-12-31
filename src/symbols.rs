//! What the fantasy map shows besides coasts and colours: where to draw mountains, trees, dunes and reeds. All of it follows
//! from the simulation, but for the ships and sea serpents. What grows in a place depends on its biome.
use crate::atlas::{Atlas, Cube, Water, EIGHT};
use crate::biome::Biome;
use crate::history::{Frame, F};
use crate::math::*;
use crate::planet::valleys::is_canyon;
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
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
    Ship,
    Serpent,
    Acacia,
    Cypress,
    Cactus,
    Shrub,
    Mangrove,
    Mesa,
}
pub const SIGNS: usize = 16;
impl Sign {
    /// Kinds that share the ground make room for each other: all trees of a forest, and all plants of dry open country.
    fn like(self) -> Sign {
        match self {
            Sign::Conifer | Sign::Palm | Sign::Cypress | Sign::Mangrove => Sign::Broadleaf,
            Sign::Acacia | Sign::Cactus => Sign::Shrub,
            s => s,
        }
    }
    /// The least share of the land around it that a kind must cover to stand for that land. Ranges are narrow, but they bar the way.
    fn least(self) -> f32 {
        match self.like() {
            Sign::Volcano | Sign::Ship | Sign::Serpent => 0.0,
            Sign::Peak => 0.2,
            // Foothills are a narrow belt along a range.
            Sign::Hill => 0.15,
            Sign::Mesa | Sign::Reed => 0.3,
            _ => 0.4,
        }
    }
    /// Room one takes on the paper, points.
    pub fn room(self) -> f32 {
        match self {
            Sign::Peak => 19.0,
            // Landmarks: each stands by itself.
            Sign::Volcano => 44.0,
            Sign::Hill => 20.0,
            // Forests and jungle are hard to cross, so they stand close. Open country has few symbols, or none but its colour.
            Sign::Palm => 7.0,
            Sign::Broadleaf | Sign::Conifer => 7.6,
            Sign::Dune => 26.0,
            Sign::Reed => 17.0,
            Sign::Ship | Sign::Serpent => 420.0,
            Sign::Acacia => 25.0,
            Sign::Cypress | Sign::Mangrove => 9.5,
            Sign::Cactus => 32.0,
            Sign::Shrub => 28.0,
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
        Savanna | FernSavanna => Some(Sign::Acacia),
        ThornScrub => either(Sign::Acacia, 0.3, Sign::Cactus),
        SemiDesert => Some(Sign::Cactus),
        WinterRainScrub => either(Sign::Cypress, 0.25, Sign::Shrub),
        ColdScrub | Heath | ShrubTundra | Paramo => Some(Sign::Shrub),
        ForestTundra => either(Sign::Conifer, 0.3, Sign::Shrub),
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
    /// Height of a mountain or volcano, km.
    pub top: f32,
    /// The share of a mountain or volcano under snow and ice, as in the satellite view.
    pub snow: f32,
    /// Distance to the nearest more important one of its kind, radians. Showing those with room enough gives an even spread at any scale.
    pub clear: f32,
}

/// Spreads the keys of `Near`. The usual hash is safe against made-up keys and took most of the time.
#[derive(Default)]
struct Mix(u64);
impl Hasher for Mix {
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|&b| self.write_i32(b as i32));
    }
    fn write_i32(&mut self, x: i32) {
        self.0 = (self.0.rotate_left(21) ^ x as u32 as u64).wrapping_mul(0x9e3779b97f4a7c15);
    }
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 32
    }
}
/// Points on a sphere, found by place.
struct Near {
    size: f32,
    bins: HashMap<(i32, i32, i32), Vec<V3>, BuildHasherDefault<Mix>>,
}
impl Near {
    fn new(size: f32) -> Near {
        Near { size, bins: HashMap::default() }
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
/// Share of the land that a kind of symbol covers, on coarser and coarser cubes: the land in each pixel and how much of it the kind has.
struct Shares(Vec<(Cube, Vec<[f32; 2]>)>);
impl Shares {
    fn new(c: Cube, land: impl Fn(usize) -> bool + Sync, has: &HashSet<usize>) -> Shares {
        let mut all = vec![(c, (0..c.len()).into_par_iter().map(|i| [land(i) as u8 as f32, has.contains(&i) as u8 as f32]).collect::<Vec<_>>())];
        while all.last().unwrap().0.n >= 24 {
            let (c, v) = all.last().unwrap();
            let half = Cube::new(c.n / 2);
            let next = (0..half.len()).into_par_iter().map(|i| {
                let (f, x, y) = (i / (half.n * half.n), i % half.n, i / half.n % half.n);
                (0..4).fold([0.0; 2], |s, k| {
                    let p = v[(f * c.n + 2 * y + k / 2) * c.n + 2 * x + k % 2];
                    [s[0] + p[0], s[1] + p[1]]
                })
            }).collect();
            all.push((half, next));
        }
        Shares(all)
    }
    /// The widest circle around a place, radians, of whose land the kind covers at least that share.
    fn reach(&self, q: V3, share: f32) -> f32 {
        let wide = self.0.iter().rev().find(|(c, v)| {
            let i = c.at(q);
            let s = EIGHT.iter().map(|&(x, y)| v[c.step(i, x, y)]).fold(v[i], |s, p| [s[0] + p[0], s[1] + p[1]]);
            s[1] >= share * s[0]
        });
        wide.map_or(0.0, |(c, _)| 1.5 * 2.0 / c.n as f32)
    }
}

/// Spread points evenly at every scale, the best first: the distance within which each has no better one. Zero for those closer than `least`.
/// The third number of a point is the widest such distance it may have.
fn spread(points: &[(V3, f32, f32)], most: f32, least: f32) -> Vec<f32> {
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
            if r > points[i].2 || near.any(q, r) {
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

/// Lava and ash of the last few million years, km, that make a volcano worth drawing: about 1.5% of the land.
pub(crate) const ACTIVE: f32 = 0.5;

/// How the ground looks around each point of a coarser cube.
struct Sight {
    c: Cube,
    /// Mean height, km.
    high: Vec<f32>,
    /// From the valleys to the heights between them, km, as the simulation has them.
    rough: Vec<f32>,
    /// The simulation's cell there.
    cell: Vec<u32>,
    water: Vec<Water>,
}
fn sight(f: &Frame, a: &Atlas, part: usize) -> Sight {
    let (c, g) = (Cube::new(a.cube.n / part), &*f.grid);
    let z = |i: usize| f.get(F::Z, i).max(0.0);
    let relief: Vec<f32> = (0..g.n)
        .into_par_iter()
        .map(|i| if f.land(i) { g.nb(i).iter().map(|&j| (z(j as usize) - z(i)).abs()).fold(f.get(F::Valley, i).max(0.0), f32::max) } else { 0.0 })
        .collect();
    let v: Vec<(f32, f32, u32, Water)> = (0..c.len())
        .into_par_iter()
        .map(|i| {
            let (face, x, y) = (i / (c.n * c.n), i % c.n, i / c.n % c.n);
            let at = |dx: usize, dy: usize| (face * a.cube.n + y * part + dy) * a.cube.n + x * part + dx;
            let (mut sum, mut wet) = (0.0, 0);
            for k in 0..part * part {
                let j = at(k % part, k / part);
                sum += a.height[j].max(0.0);
                wet += (a.water[j] != Water::Land) as usize;
            }
            let mid = a.water[at(part / 2, part / 2)];
            let water = if wet * 2 > part * part { if mid == Water::Land { Water::Sea } else { mid } } else { Water::Land };
            let q = f.under(c.dir(i));
            let (id, w) = g.bary(q);
            (sum / (part * part) as f32, (0..3).map(|k| relief[id[k] as usize] * w[k]).sum(), g.nearest(q), water)
        })
        .collect();
    Sight { c, high: v.iter().map(|v| v.0).collect(), rough: v.iter().map(|v| v.1).collect(), cell: v.iter().map(|v| v.2).collect(), water: v.iter().map(|v| v.3).collect() }
}
/// Places on land where a symbol may stand: which one of its plate's own places it is, and where that lies now. They ride on the plates, so that
/// in the replay a mountain stays where it is on its continent.
fn places(f: &Frame, s: &Sight, dice: impl Fn(usize, u64) -> f32 + Sync) -> Vec<(usize, V3)> {
    let texel = 2.0 / s.c.n as f32;
    let plate = |i: usize| f.plate[s.cell[i] as usize] as usize;
    let mut seen = vec![vec![]; f.plates.len()];
    for i in (0..s.c.len()).filter(|&i| s.water[i] == Water::Land) {
        let k = plate(i);
        if seen[k].is_empty() {
            seen[k] = vec![false; s.c.len()];
        }
        let own = s.c.at(f.plates[k].1.tmul(s.c.dir(i)));
        seen[k][own] = true;
        EIGHT.iter().for_each(|&(x, y)| seen[k][s.c.step(own, x, y)] = true);
    }
    seen.into_par_iter()
        .enumerate()
        .flat_map_iter(|(k, seen)| {
            let mut on = vec![];
            for own in (0..seen.len()).filter(|&i| seen[i]) {
                let x = s.c.dir(own) + v3(dice(own, 1) - 0.5, dice(own, 2) - 0.5, dice(own, 3) - 0.5) * texel * 0.8;
                let q = f.plates[k].1.mul(x.norm());
                let i = s.c.at(q);
                if s.water[i] == Water::Land && plate(i) == k {
                    on.push((own, q));
                }
            }
            on
        })
        .collect()
}
/// Mountains are where valleys lie this far below the heights, km. That is a sixth of the land; on Earth mountains are 12% (GMBA) or 22% (Kapos) of it.
const STEEP: f32 = 0.75;
/// Hills stand here even in a forest, km.
const FOOT: f32 = 0.5;

/// How far a mountain reaches from its middle, radians: some 35 km. At the closest look a drawing is about as wide.
const REACH: f32 = 0.0055;
/// Pixels all over the land within some way of a place.
fn ground(a: &Atlas, q: V3, far: f32) -> impl Iterator<Item = usize> + '_ {
    let (u, v) = q.east_north();
    (-4..=4).flat_map(|x| (-4..=4).map(move |y| (x as f32 / 4.0, y as f32 / 4.0))).filter(|(x, y)| x * x + y * y <= 1.01)
        .map(move |(x, y)| a.cube.at((q + u * (x * far) + v * (y * far)).norm())).filter(|&i| a.water[i] == Water::Land)
}
/// The mountain that a symbol stands for: the highest ground near it, as its pixel and height in km. The place itself may lie on a slope or in a valley.
fn summit(a: &Atlas, q: V3) -> (usize, f32) {
    ground(a, q, LEAST).map(|i| (i, a.height[i])).fold((a.cube.at(q), 0.0), |s, x| if x.1 > s.1 { x } else { s })
}
/// The share of a mountain that is white in the satellite view.
fn white(a: &Atlas, summit: usize) -> f32 {
    let (sum, n) = ground(a, a.cube.dir(summit), REACH).fold((0.0, 0.0), |s, i| (s.0 + a.snow[i] as f32 / 255.0, s.1 + 1.0));
    if n > 0.0 { sum / n } else { 0.0 }
}

/// Every symbol there may be, those that show at the smallest scale first.
pub fn symbols(f: &Frame, a: &Atlas, seed: u64) -> Vec<Symbol> {
    let s = sight(f, a, (a.cube.n / 384).max(1));
    // In a fixed order, or those with the same claim would come out in another one on every run.
    let mut kinds: BTreeMap<Sign, Vec<(V3, f32, Sign, usize)>> = BTreeMap::new();
    let dice = |i: usize, k: u64| Rng::new(seed ^ (i as u64) << 8 ^ k).f();
    for (own, q) in places(f, &s, dice) {
        let i = s.c.at(q);
        let (j, c) = (a.cube.at(q), s.cell[i] as usize);
        let get = |x: F| f.get(x, c);
        if a.water[j] != Water::Land || !f.land(c) {
            continue;
        }
        let biome = Biome::of(a.biome[j]);
        let (high, rough, chance) = (s.high[i], s.rough[i], dice(own, 4));
        // The most active ground has the best claim. Volcanoes stand on low islands as well as on mountains.
        if get(F::Volc) > ACTIVE {
            kinds.entry(Sign::Volcano).or_default().push((q, get(F::Volc) + 0.3 * high.min(3.0) + 0.5 * chance, Sign::Volcano, own));
        }
        let (sign, worth) = if biome == Biome::IceSheet {
            // One white surface. The ice buries what lies below.
            continue;
        } else if rough > STEEP {
            // The highest summits first.
            (Sign::Peak, summit(a, q).1 + chance * 0.2)
        } else if biome == Biome::Glacier {
            continue;
        } else if is_canyon(get(F::Valley), get(F::Wide)) && get(F::Wood) < 0.4 && a.coast[j] > 15.0 {
            (Sign::Mesa, get(F::Valley) + chance * 0.2)
        } else if rough > FOOT && chance < 0.6 {
            (Sign::Hill, rough + 0.2 * chance)
        } else if let Some(sign) = grows(biome, chance).filter(|_| rough < 0.34 || biome.info().group == "Forests" || chance < 0.4) {
            // Keep marshes off the shore, or their reeds would stand in the sea.
            if sign == Sign::Reed && a.coast[j] < 8.0 {
                continue;
            }
            (sign, dice(own, 7) + get(F::Wood) * 0.5)
        } else if rough > 0.34 {
            (Sign::Hill, rough + 0.2 * chance)
        } else {
            continue;
        };
        kinds.entry(sign.like()).or_default().push((q, worth, sign, own));
    }
    // Ships and serpents keep to the open sea.
    for i in (0..s.c.len()).step_by(37).filter(|&i| s.water[i] == Water::Sea && s.c.dir(i).y.abs() < 0.8 && a.coast[a.cube.at(s.c.dir(i))] < -350.0) {
        let sign = if dice(i, 5) < 0.6 { Sign::Ship } else { Sign::Serpent };
        kinds.entry(sign).or_default().push((s.c.dir(i), dice(i, 6), sign, i));
    }
    let mut all: Vec<Symbol> = kinds
        .into_par_iter()
        .flat_map_iter(|(kind, points)| {
            // Each kind finds its own room. A few trees by a river once filled the desert around them with forest, and single peaks made
            // whole continents mountainous.
            let share = Shares::new(s.c, |i| s.water[i] == Water::Land, &points.iter().map(|p| s.c.at(p.0)).collect());
            let reach = |q: V3| if kind.least() == 0.0 { 9.0 } else { share.reach(q, kind.least()).max(1.25 * LEAST) };
            let clear = spread(&points.par_iter().map(|p| (p.0, p.1, reach(p.0))).collect::<Vec<_>>(), 1.2, LEAST);
            points.into_iter().zip(clear).filter(|p| p.1 > 0.0).map(|((at, worth, sign, own), clear)| {
                let pick = (own as u32).wrapping_mul(2654435761) >> 7;
                let size = match sign { Sign::Peak => 0.62 + 0.13 * worth.min(5.0), Sign::Volcano => 1.25, Sign::Mesa => 0.8 + 0.25 * worth.min(2.0), _ => 0.88 + 0.24 * (pick % 97) as f32 / 97.0 };
                let (top, snow) = if matches!(sign, Sign::Peak | Sign::Volcano) { let (i, top) = summit(a, at); (top, white(a, i)) } else { (0.0, 0.0) };
                Symbol { at, sign, pick, size, top, snow, clear }
            }).collect::<Vec<_>>()
        })
        .collect();
    // Nothing else crowds a volcano: it shows only at scales where there is room between the two.
    let fires: Vec<(V3, f32)> = all.iter().filter(|s| s.sign.like() == Sign::Volcano).map(|s| (s.at, s.clear)).collect();
    all.par_iter_mut().filter(|s| s.sign.like() != Sign::Volcano && s.sign.room() < 100.0).for_each(|s| {
        for &(at, clear) in &fires {
            let d = (at - s.at).len();
            // Half as wide as both drawings together, points.
            const APART: f32 = 34.0;
            // At scales where this one shows, is the volcano on the map too?
            if d < 0.2 && s.clear * APART / s.sign.room() > d && clear / Sign::Volcano.room() >= 0.5 * d / APART {
                s.clear = d * s.sign.room() / APART;
            }
        }
    });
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
        let points: Vec<(V3, f32, f32)> = (0..4000).map(|_| (r.dir(), r.f(), 9.0)).collect();
        let clear = spread(&points, 1.0, 0.02);
        for room in [0.5, 0.2, 0.08] {
            let on: Vec<V3> = points.iter().zip(&clear).filter(|p| *p.1 >= room).map(|p| p.0 .0).collect();
            let gap = |q: V3| on.iter().map(|p| (*p - q).len()).filter(|&d| d > 0.0).fold(9f32, f32::min);
            assert!(on.iter().all(|&q| gap(q) >= room * 0.999), "two stand closer than {room}");
            // Nowhere is there room for one more, give or take a step of the scale.
            assert!(points.iter().zip(&clear).filter(|p| *p.1 < room).all(|p| gap(p.0 .0) <= room * 1.23), "a gap at {room}");
        }
    }

    /// Trees along a few rivers once covered the deserts of the map, as each kind of symbol only made room for its own kind.
    #[test]
    fn rare_things_do_not_stand_for_the_land_around_them() {
        let c = Cube::new(192);
        let mut r = Rng::new(9);
        // One half is forest with some clearings, the other has a tree here and there.
        let tree: Vec<bool> = (0..c.len()).map(|i| r.f() < if c.dir(i).x > 0.0 { 0.9 } else { 0.05 }).collect();
        let share = Shares::new(c, |_| true, &(0..c.len()).filter(|&i| tree[i]).collect());
        let points: Vec<(V3, f32, f32)> = (0..c.len()).filter(|&i| tree[i]).map(|i| (c.dir(i), r.f(), share.reach(c.dir(i), 0.4).max(1.25 * LEAST))).collect();
        let clear = spread(&points, 1.2, LEAST);
        for room in [0.2, 0.08, 0.04] {
            let on: Vec<V3> = points.iter().zip(&clear).filter(|p| *p.1 >= room).map(|p| p.0 .0).collect();
            let (wood, open) = (on.iter().filter(|q| q.x > 0.25).count(), on.iter().filter(|q| q.x < -0.25).count());
            assert!(wood as f32 > 1.5 / (room * room) && open * 50 < wood, "with room {room} there are {wood} trees in the forest and {open} in the open");
        }
    }
}
