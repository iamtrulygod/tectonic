//! Valleys, canyons and fjords, all of them narrower than a cell.
//!
//! A cell's height is the mean of its ground. Rivers and glaciers cut along a line, many times faster than that mean
//! wears down, so each piece of crust also remembers its main valley: how deep the river runs, how much of the width the
//! valley takes up, and how far ice has dug below the river.
//! * Rivers cut down towards the level of whatever they flow into, at a rate measured in the Grand Canyon. Where land
//!   rises they fall behind and the valley deepens; where it stops rising, the walls retreat and the ground between
//!   wears down, until no valley is left.
//! * Ice is steered into troughs and cuts in proportion to its discharge, which is enough to make fjords (Kessler,
//!   Anderson & Briner 2008). Unlike a river it can dig below the sea, until it floats. The sea or a lake fills the
//!   trough when the ice has gone, and then mud does.
//!
//! None of this adds or removes rock. A valley only says where in the cell the rock was taken that the cell has lost,
//! and it may not be larger than that.
use super::rivers::Rivers;
use super::*;

/// How fast a river lowers its bed, km/Myr per (km^3/yr)^0.5 of discharge and unit slope. The Colorado carried about
/// 18 km^3 a year (from memory), falls 1.5 m per km in the Grand Canyon and cuts 100-160 m per Myr (Karlstrom et al.).
pub(super) const BED: f32 = 20.0;
/// Slope a river of 1 km^3/yr needs to move its mud along; larger ones need less, by the power 0.45. The lower Colorado falls
/// some 0.3 m per km, the lower Mississippi 0.06 and the Amazon 0.02 (from memory). No river cuts below that slope.
const GRADE: f32 = 1e-3;
/// Retreat of each valley wall in average rock, km/Myr. Cliffs of the Colorado Plateau retreat by 0.5-6.7. The Grand
/// Canyon became 16-29 km wide in 5-6 Myr.
const WALLS: f32 = 1.5;
/// Steepest slope from river to rim, 35 degrees. Anything steeper slides: the mean slopes of mountains seldom pass 35-40 degrees, however fast rivers
/// cut below them (DiBiase et al. 2012).
const STEEP: f32 = 0.7;
/// Troughs of ice are about this wide and this far apart, km, and take this share of the ice's work (assumed).
const TROUGH: f32 = 5.0;
const APART: f32 = 40.0;
const STEERED: f32 = 0.7;
/// Ice of density 0.917 floats in sea water (1.03) once its bed lies this many times deeper than its surface is high.
const FLOATS: f32 = 0.917 / (1.03 - 0.917);
/// Deepest basin that ice digs below a river, km. Below that meltwater no longer carries the debris up and out (assumed; the
/// deepest fjords go down 1.3-1.9 km).
const DEEPEST: f32 = 1.6;
/// Valleys under the sea or a lake silt up in about this long, Myr (assumed).
const SILT: f32 = 0.5;

/// Whether a valley is a canyon: deep, and narrow for its depth. The Grand Canyon is 10 to 18 times as wide as it is deep.
pub fn is_canyon(depth: f32, width: f32) -> bool {
    depth > 0.3 && width < 25.0 * depth
}

/// The main valley of a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Valley {
    /// How far the river runs below the mean height of the ground, km.
    pub cut: f32,
    /// Share of the cell's width between the rims.
    pub gape: f32,
    /// How far ice has dug below the river, km.
    pub scour: f32,
}
crate::fields!(Valley { cut, gape, scour });
impl Valley {
    pub fn of(c: &Col) -> Valley {
        Valley { cut: c.cut.max(0.0), gape: c.gape.clamp(0.0, 1.0), scour: c.scour.max(0.0) }
    }
    /// Depth from the rim down to the river, km. The missing rock makes the mean lower than the rim.
    pub fn depth(&self) -> f32 {
        self.cut / (1.0 - 0.5 * self.gape)
    }
    /// Missing rock as a thickness over the whole cell, km. The walls slope evenly down to the river; what ice has dug
    /// below it is about as wide as the ice was.
    pub fn void(&self) -> f32 {
        0.5 * self.gape * self.depth() + self.room()
    }
    /// Distance between the rims, km. A cell holds one main river, but a trough every 40 km where there is ice, or was in the
    /// last ice ages, `ice` km thick.
    pub fn width(&self, dx: f32, ice: f32) -> f32 {
        self.gape * if self.scour > 0.05 || ice > 0.05 { APART } else { dx }
    }
    /// Mud that would fill what ice has dug, as a thickness over the whole cell, km.
    pub(super) fn room(&self) -> f32 {
        self.scour * self.gape.clamp(0.02, TROUGH / APART)
    }
    fn faded(&self, x: f32) -> Valley {
        Valley { cut: self.cut * x, gape: self.gape * x, scour: self.scour * x }
    }
}

/// What a step did in every cell.
pub(super) struct Work<'a> {
    pub z: &'a [f32],
    pub sl: f32,
    pub dt: f32,
    /// Rock and mud that left, and mud that settled, km.
    pub lost: &'a [f32],
    pub laid: &'a [f32],
    /// Part of that mud which the basins dug by ice caught, km.
    pub caught: &'a [f32],
    /// Softness of the rock, 1 for average.
    pub soft: &'a [f32],
    /// `BED` times softness, floods and the time step.
    pub bite: &'a [f32],
    /// Rock that ice removed, km, and the thickness of ice at its greatest, km.
    pub ground: &'a [f32],
    pub ice: &'a [f32],
}

/// The valleys at the end of a step, and the depth of the sea in those that it reaches, km.
pub(super) fn carve(g: &Grid, v: &Rivers, old: &[Valley], w: &Work) -> (Vec<Valley>, Vec<f32>) {
    let keep = (-w.dt / SILT).exp();
    let mut new: Vec<Valley> = old.iter().map(|o| if o.gape > 0.0 || o.cut > 0.0 { o.faded(keep) } else { *o }).collect();
    let mut fjord = vec![0f32; g.n];
    // Level of the river at the end of the step.
    let mut level: Vec<f32> = (0..g.n).map(|i| if v.sea[i] { w.sl } else { v.fill[i] }).collect();
    for &iu in &v.order {
        let i = iu as usize;
        if v.lake[i] != NONE {
            continue;
        }
        let (z, o) = (w.z[i], old[i]);
        // An overflowing lake may just have cut a gorge here.
        let start = Valley { cut: o.cut.max(v.gorge[i]), ..o };
        let bed = z - start.cut;
        let (mut a, mut b, mut base, mut down) = (0.0, 0.0, f32::MAX, f32::MAX);
        let grade = GRADE / v.q[i].max(0.01).powf(0.45);
        for out in v.out[i].iter().filter(|o| o.share > 0.0 && o.to != NONE) {
            let x = w.bite[i] * v.q[i].sqrt() * out.share / out.dist;
            let graded = level[out.to as usize] + grade * out.dist;
            a += x;
            b += x * graded;
            base = base.min(graded);
            down = down.min(level[out.to as usize]);
        }
        if base == f32::MAX {
            continue;
        }
        // Implicit, so a river never cuts below its grade. If what it flows into has risen, or it carries less water,
        // the valley fills up to the new grade as fast as there is mud for it.
        let mud = (w.lost[i] + w.laid[i]) / (0.5 * start.gape).max(0.02);
        let low = ((bed + b) / (1.0 + a)).min(bed).max(base.min(bed + mud));
        // The mean goes down with what left the cell. New mud settles beside the river first and raises its bed.
        let net = w.lost[i] - (w.laid[i] - w.caught[i]);
        let mut cut = start.cut + (bed - low) - net.max(0.0);
        if net < 0.0 {
            cut += net * (1.0 / (0.5 * start.gape).max(0.02) - 1.0);
        }
        let mut n = Valley { cut: cut.clamp(0.0, (z - low.min(base)).max(0.0)), ..start };
        // Where the land has sunk, what now lies below the river's mouth is a drowned valley, and silts up like any under water.
        n.cut -= (down - (z - n.cut)).clamp(0.0, n.cut) * (1.0 - keep);
        // Walls retreat, and slide where they are too steep.
        let back = 2.0 * WALLS * w.soft[i] * sat(n.depth() / 0.2) * w.dt / g.dx;
        n.gape = (n.gape + back).max(2.0 * n.depth() / (STEEP * g.dx)).min(1.0);
        if n.cut < 0.03 {
            n.gape *= (-w.dt).exp();
        }
        let ice = w.ice[i];
        if w.ground[i] > 0.0 {
            // The deeper the trough, the slower the same ice moves through it.
            let dig = w.ground[i] * STEERED * APART / TROUGH * ice / (ice + n.depth() + n.scour).max(0.01);
            let above = dig.min((z - n.cut - down).max(0.0));
            n.cut += above;
            n.gape = n.gape.max(TROUGH / APART).max(2.0 * n.depth() / (STEEP * APART)).min(1.0);
            // Ice digs on below the river, but no further than where it floats.
            let floats = (z - n.cut) - w.sl + FLOATS * (z + ice - w.sl);
            n.scour = (n.scour + dig - above).min(floats.clamp(0.0, DEEPEST));
        } else if n.scour > 0.0 {
            n.scour = (n.scour - w.caught[i] / o.gape.clamp(0.02, TROUGH / APART)).max(0.0);
        }
        // No more rock can be missing from the valley than the cell has lost.
        let most = o.void() + w.lost[i];
        if n.void() > most {
            let part = |m: f32| Valley { cut: lerp(o.cut, n.cut, m), gape: lerp(o.gape, n.gape, m), scour: lerp(o.scour, n.scour, m) };
            let (mut lo, mut hi) = (0.0, 1.0);
            for _ in 0..12 {
                let m = 0.5 * (lo + hi);
                if part(m).void() > most { hi = m } else { lo = m }
            }
            n = part(lo);
        }
        level[i] = (z - n.cut).max(down);
        // The sea comes in where the river has reached its level and ice has dug below it.
        let deep = w.sl - (level[i] - n.scour);
        let open = v.out[i].iter().any(|o| o.share > 0.0 && o.to != NONE && (v.sea[o.to as usize] || fjord[o.to as usize] > 0.0));
        if open && level[i] < w.sl + 0.05 && deep > 0.1 {
            fjord[i] = deep;
        }
        new[i] = n;
    }
    (new, fjord)
}

/// What an ice age adds to today's cold, C. The last one was 6 C colder than today over the whole planet (Tierney et
/// al. 2020), and about 14 C colder in the Arctic.
pub(super) fn ice_age(pos: V3) -> f32 {
    3.0 + 9.3 * pos.y * pos.y
}
/// Ice ages come and go tens of times in a step. Ice is at its greatest for this share of the time (assumed).
pub(super) const COLD: f32 = 0.5;

#[cfg(test)]
mod tests {
    use super::*;

    /// A place to cut valleys in, stepped by hand: heights stay as they are, as if land rose as fast as it wears down.
    struct Land {
        g: Grid,
        z: Vec<f32>,
        sea: Vec<bool>,
        run: Vec<f32>,
        valley: Vec<Valley>,
        fjord: Vec<f32>,
        lost: Vec<f32>,
        v: Option<Rivers>,
    }
    impl Land {
        /// Height from the distance to the middle of an island, km, and runoff in m/yr.
        fn new(level: u32, z: impl Fn(f32) -> f32, run: impl Fn(f32) -> f32) -> Land {
            let g = Grid::new(level);
            let far: Vec<f32> = g.pos.iter().map(|p| p.dot(V3::from_lat_lon(20.0, 30.0)).clamp(-1.0, 1.0).acos() * R_EARTH).collect();
            let z: Vec<f32> = far.iter().map(|&x| z(x)).collect();
            Land {
                sea: z.iter().map(|&z| z <= 0.0).collect(),
                run: far.iter().map(|&x| run(x)).collect(),
                valley: vec![Valley::default(); g.n],
                fjord: vec![],
                lost: vec![0.0; g.n],
                v: None,
                g,
                z,
            }
        }
        /// `wear` is what the cell loses, km/Myr, `ice` what of it glaciers take and their thickness, km.
        fn step(&mut self, dt: f32, wear: f32, ice: Option<(f32, f32)>, caught: f32) {
            let n = self.g.n;
            let none = vec![0.0; n];
            let v = Rivers::new(&self.g, &self.z, &self.valley, &self.sea, 0.0, &self.run, &none, &none);
            let land = |x: f32| -> Vec<f32> { self.sea.iter().map(|&s| if s { 0.0 } else { x }).collect() };
            let (lost, mud) = (land(wear * dt), land(caught));
            let (ground, thick) = ice.map_or((none.clone(), none.clone()), |(a, b)| (land(a * dt), land(b)));
            (self.valley, self.fjord) = carve(&self.g, &v, &self.valley, &Work {
                z: &self.z, sl: 0.0, dt, lost: &lost, laid: &mud, caught: &mud, soft: &vec![1.0; n], bite: &vec![BED * dt; n], ground: &ground, ice: &thick,
            });
            self.lost.iter_mut().zip(&lost).for_each(|(a, b)| *a += b);
            assert!((0..n).all(|i| self.valley[i].void() <= self.lost[i] * 1.001 + 1e-6), "more rock is missing from a valley than the cell has lost");
            self.v = Some(v);
        }
        fn mean(&self, on: impl Fn(usize) -> bool, f: impl Fn(&Valley) -> f32) -> f32 {
            let on: Vec<usize> = (0..self.g.n).filter(|&i| !self.sea[i] && on(i)).collect();
            assert!(!on.is_empty(), "nowhere to look");
            on.iter().map(|&i| f(&self.valley[i])).sum::<f32>() / on.len() as f32
        }
    }

    /// The Colorado carries 18 km^3 a year through a plateau some 2 km high, and in 5-6 Myr has cut a canyon 1.6 km deep and
    /// 16-29 km wide. Such narrow valleys were once missing altogether.
    #[test]
    fn a_river_through_a_high_plateau_cuts_a_grand_canyon() {
        let cut = |level: u32| {
            // Rain falls in the middle; the plateau around it is a desert 2.2 km high that ends in a steep edge.
            let mut s = Land::new(level, |x| if x < 1500.0 { 2.3 - x * 1e-4 } else { -0.2 }, |x| if x < 700.0 { 0.12 } else { 0.0 });
            (0..12).for_each(|_| s.step(0.5, 0.04, None, 0.0));
            let v = s.v.as_ref().unwrap();
            let far = |i: usize| (2.3 - s.z[i]) * 1e4;
            let on = |i: usize| (900.0..1300.0).contains(&far(i)) && (10.0..40.0).contains(&v.q[i]) && v.lake[i] == NONE;
            let mut dry: Vec<f32> = (0..s.g.n).filter(|&i| !s.sea[i] && far(i) > 700.0 && v.q[i] < 0.01).map(|i| s.valley[i].depth()).collect();
            dry.sort_by(f32::total_cmp);
            (s.mean(on, |v| v.depth()), s.mean(on, |v| v.width(s.g.dx, 0.0)), dry[dry.len() / 2])
        };
        for level in [5, 6] {
            let (deep, wide, dry) = cut(level);
            assert!((0.9..2.1).contains(&deep), "level {level}: {deep} km deep");
            assert!((8.0..32.0).contains(&wide), "level {level}: {wide} km wide");
            // A few rivers move and leave a dry canyon behind, as the Colorado left Unaweep Canyon. Most dry ground has none.
            assert!(dry < 0.01, "level {level}: {dry} km deep where no river runs");
        }
    }

    /// When land stops rising, its canyons widen and the ground between them wears down until no canyon is left.
    #[test]
    fn canyons_do_not_last_forever() {
        let mut s = Land::new(5, |x| if x < 1500.0 { 2.3 - x * 1e-4 } else { -0.2 }, |_| 0.05);
        (0..12).for_each(|_| s.step(0.5, 0.04, None, 0.0));
        let top = (0..s.g.n).max_by(|&a, &b| s.valley[a].depth().total_cmp(&s.valley[b].depth())).unwrap();
        let young = s.valley[top];
        let sink = |s: &mut Land, steps: usize| (0..steps).for_each(|_| {
            for i in (0..s.g.n).filter(|&i| !s.sea[i]) {
                s.z[i] = (s.z[i] - 0.04).max(0.01);
            }
            s.step(1.0, 0.04, None, 0.0);
        });
        sink(&mut s, 10);
        let old = s.valley[top];
        assert!(young.depth() > 0.8 && old.cut < 0.95 * young.cut && old.gape > 1.5 * young.gape, "{young:?} became {old:?}");
        sink(&mut s, 60);
        assert!(s.valley[top].depth() < 0.02, "{:?} is left", s.valley[top]);
    }

    /// A canyon whose river dries up once filled at once, with mud from nowhere.
    #[test]
    fn a_dry_canyon_fills_only_with_the_mud_there_is() {
        let mut s = Land::new(5, |x| if x < 1500.0 { 2.3 - x * 1e-4 } else { -0.2 }, |_| 0.05);
        (0..12).for_each(|_| s.step(0.5, 0.04, None, 0.0));
        let top = (0..s.g.n).max_by(|&a, &b| s.valley[a].depth().total_cmp(&s.valley[b].depth())).unwrap();
        let before = s.valley[top].cut;
        s.run.iter_mut().for_each(|r| *r = 0.0);
        s.step(0.5, 0.0, None, 0.0);
        assert!(s.valley[top].cut > 0.999 * before, "{before} km became {} without any mud", s.valley[top].cut);
        s.step(0.5, 0.01, None, 0.0);
        assert!(s.valley[top].cut < before, "debris from the walls should begin to fill it");
        // Once it is full, nothing is left of it, or the next river there would start out in a valley of its width.
        (0..80).for_each(|_| s.step(0.5, 0.05, None, 0.0));
        assert!(s.valley[top].cut < 0.03 && s.valley[top].gape < 0.02, "a filled canyon left {:?}", s.valley[top]);
    }

    /// Where a high plateau sank, its canyons kept their depth, and their floors came to lie up to a kilometre below the sea.
    #[test]
    fn canyons_in_sinking_land_do_not_stay_below_the_sea() {
        let mut s = Land::new(5, |x| if x < 1500.0 { 2.3 - x * 1e-4 } else { -0.2 }, |_| 0.05);
        (0..12).for_each(|_| s.step(0.5, 0.04, None, 0.0));
        let deepest = s.valley.iter().map(|v| v.cut).fold(0.0, f32::max);
        assert!(deepest > 1.0, "no canyon to sink: {deepest} km");
        (0..s.g.n).filter(|&i| !s.sea[i]).for_each(|i| s.z[i] -= 1.8);
        (0..8).for_each(|_| s.step(0.5, 0.002, None, 0.0));
        let floor = (0..s.g.n).filter(|&i| !s.sea[i]).map(|i| s.z[i] - s.valley[i].cut).fold(f32::MAX, f32::min);
        assert!(floor > -0.05, "a canyon floor lies {:.2} km below the sea", -floor);
    }

    /// A range that rises across a river once always turned it aside. A river that cuts faster than the land rises
    /// keeps its course, as the Colorado, the Indus and the Brahmaputra did.
    #[test]
    fn rivers_hold_their_course_through_rising_land() {
        let crossed = |rise: f32| {
            // Rain in the middle, a coast 2200 km away, and a ring of hills that rises around the rivers.
            let mut s = Land::new(5, |x| if x < 2200.0 { 3.4 - x * 1.5e-3 } else { -0.2 }, |x| if x < 900.0 { 0.5 } else { 0.0 });
            let ring: Vec<usize> = (0..s.g.n).filter(|&i| (1100.0..1500.0).contains(&((3.4 - s.z[i]) / 1.5e-3)) && !s.sea[i]).collect();
            // Rivers first have to gather in valleys of their own.
            (0..10).for_each(|_| s.step(0.5, 0.05, None, 0.0));
            let before: Vec<usize> = ring.iter().copied().filter(|&i| s.v.as_ref().unwrap().q[i] > 25.0).collect();
            for _ in 0..20 {
                ring.iter().for_each(|&i| s.z[i] += rise * 0.5);
                s.step(0.5, 0.05, None, 0.0);
            }
            let v = s.v.as_ref().unwrap();
            assert!(before.len() > 4);
            let lakes = v.depth.iter().filter(|&&d| d > 0.02).count();
            (before.iter().filter(|&&i| v.q[i] > 15.0).count() as f32 / before.len() as f32, lakes)
        };
        // Some change course even where nothing rises.
        let (usual, _) = crossed(0.0);
        let (kept, lakes) = crossed(0.1);
        assert!(kept > 0.6 && kept > usual - 0.25 && lakes == 0, "{kept} of the rivers crossed slowly rising hills, {usual} without any, and {lakes} cells were flooded");
        let (kept, lakes) = crossed(4.0);
        assert!(kept < 0.3 && lakes > 20, "{kept} of the rivers crossed a wall that rose 4 km per Myr, with {lakes} cells flooded");
    }

    /// Kessler et al. (2008) find fjords a kilometre deep within a million years. Rivers cannot cut below the sea at all.
    #[test]
    fn ice_digs_fjords_and_rivers_do_not() {
        let coast = || Land::new(5, |x| if x < 1500.0 { 0.8 - x * 2e-4 } else { -0.3 }, |_| 0.5);
        let mut wet = coast();
        (0..20).for_each(|_| wet.step(0.5, 0.1, None, 0.0));
        assert!(wet.fjord.iter().all(|&f| f == 0.0) && (0..wet.g.n).all(|i| wet.sea[i] || wet.z[i] - wet.valley[i].cut > -1e-4), "a river cut below the sea");

        let mut s = coast();
        (0..3).for_each(|_| s.step(0.5, 0.25, Some((0.2, 0.9)), 0.0));
        let deepest = s.fjord.iter().fold(0f32, |a, &b| a.max(b));
        let trough = s.valley.iter().map(|v| v.depth() + v.scour).fold(0.0, f32::max);
        assert!(deepest > 0.3 && (0.8..1.8).contains(&trough), "troughs {trough} km deep, {deepest} of it below the sea");
        let shore = |s: &Land, i: usize| s.g.nb(i).iter().any(|&j| s.sea[j as usize]);
        let (all, with) = (0..s.g.n).filter(|&i| !s.sea[i] && shore(&s, i)).fold((0, 0), |a, i| (a.0 + 1, a.1 + (s.fjord[i] > 0.0) as i32));
        assert!(with * 2 > all, "{with} of {all} coastal cells have fjords");
        // However long it digs, ice never goes deeper than where it floats.
        (0..60).for_each(|_| s.step(0.5, 0.25, Some((0.2, 0.9)), 0.0));
        assert!((0..s.g.n).all(|i| s.fjord[i] <= FLOATS * (s.z[i] + 0.9) + 1e-3 && s.valley[i].scour <= DEEPEST + 1e-3));
        // Without ice, mud fills them, and only mud does.
        let dug = |s: &Land| s.mean(|_| true, |v| v.scour);
        let before = dug(&s);
        (0..12).for_each(|_| s.step(0.5, 0.05, None, 0.0));
        assert!(before > 0.3 && dug(&s) > 0.95 * before, "troughs {before} km deep became {} without any mud", dug(&s));
        (0..12).for_each(|_| s.step(0.5, 0.05, None, 0.02));
        assert!(s.fjord.iter().all(|&f| f == 0.0) && dug(&s) < 0.05 * before, "fjords were never filled");
    }
}
