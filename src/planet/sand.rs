//! Sand. Of everything that sediment is made of, sand is what behaves differently at the scale of a cell: it settles first and
//! stays near the coast, and lets water drain away. Silt and clay travel and settle together, so here both are mud.
//!
//! Each column knows what share of its sediment is sand. Whatever takes sediment away takes both alike, so only what settles
//! can change that share: `Delta::grit` is the sand it holds beyond the local share, as a thickness.
//!
//! Sand is quartz, which lasts, and softer grains, mostly feldspar, which rot to clay whenever a warm and wet land wears old
//! sediment down again. One number for the planet, `Sim::soft_sand`, keeps account of how much of its sand can still rot.
use super::*;

/// Share of sand in average ground. Sandstone is some 30% of the sedimentary rock at the surface.
pub(super) const USUAL: f32 = 0.3;
/// How strongly rivers and the sea drop sand rather than mud, 1 for alike (assumed).
const RIVERS: f64 = 2.0;
pub(super) const SEA: f64 = 3.0;

/// Share of sand in what comes off fresh continental rock. Quartz survives any weather; feldspar turns to clay where it is warm
/// and wet. Both shares are tuned so that a fifth of what rivers bring to the sea is sand: 3.7 of 18.5 Gt/yr is bed material, the rest
/// wash load (Cohen et al. 2022).
pub(super) fn from_rock(temp: f32, runoff: f32) -> f32 {
    lerp(FRESH, QUARTZ, rots(temp, runoff))
}
const FRESH: f32 = 0.25;
pub(super) const QUARTZ: f32 = 0.125;
/// Share of the feldspar and other soft grains that rots to clay when ground is worn down here. Old sand rots too: where rivers
/// of the Orinoco basin rework their own plains, only quartz is left (Johnsson, Stallard & Lundberg 1991).
pub(super) fn rots(temp: f32, runoff: f32) -> f32 {
    smooth(0.0, 25.0, temp) * sat(runoff / 0.5)
}

/// Sand in a `drop` from a load of `all`, `sand` of which is sand. `first` is how much sooner sand settles than mud.
pub(super) fn sift(drop: f64, all: f64, sand: f64, first: f64) -> f64 {
    if sand <= 0.0 || all <= 0.0 {
        return 0.0;
    }
    let f = (sand / all).min(1.0);
    let s = drop * first * f / (1.0 + (first - 1.0) * f);
    // No more sand and no more mud than there is.
    s.max(drop - (all - sand)).min(sand).clamp(0.0, drop)
}
/// `sift` for rivers.
pub(super) fn sift_river(drop: f64, all: f64, sand: f64) -> f64 {
    sift(drop, all, sand, RIVERS)
}

/// Water that ground with this share of sand keeps for plants, 1 for average ground. Sands hold 6-10 cm in a metre, loams and
/// clays 12-21 (University of California).
pub(super) fn keeps(sand: f32) -> f32 {
    1.0 + 0.7 * (USUAL - sand)
}
/// How fast it lets water sink away, 1 for average ground (assumed; bare sand drains far faster, but swamps grow mats of peat).
pub(super) fn drains(sand: f32) -> f32 {
    0.5 + 0.5 * sand / USUAL
}

impl Col {
    /// Share of sand in the soil. Where there is next to no sediment, the soil is made of the rock itself.
    pub(super) fn sandy(&self) -> f32 {
        lerp(USUAL, self.sand, sat(self.sed / 0.05))
    }
}
impl Delta {
    /// Note that `h` km of sediment settled, a share `sand` of which is sand, where the ground has a share `here`.
    pub(super) fn sort(&mut self, h: f32, sand: f32, here: f32) {
        self.grit += h * (sand - here);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sifting_never_makes_sand_or_mud() {
        for (drop, all, sand) in [(1.0, 10.0, 3.0), (9.9, 10.0, 3.0), (10.0, 10.0, 3.0), (5.0, 10.0, 0.0), (5.0, 10.0, 10.0), (0.0, 1.0, 0.5), (2.0, 10.0, 1.0)] {
            let s = sift(drop, all, sand, SEA);
            assert!(s >= 0.0 && s <= sand + 1e-12 && drop - s <= all - sand + 1e-12 && s <= drop, "{s} of {sand} sand in {drop} of {all}");
        }
        assert!(sift(1.0, 10.0, 3.0, SEA) > 0.5, "sand settles first");
        assert!((sift(10.0, 10.0, 3.0, SEA) - 3.0).abs() < 1e-12, "all of a load has the sand of all of it");
    }

    #[test]
    fn mixed_ground_holds_the_sand_of_its_parts() {
        let col = |sed: f32, sand: f32| Col { sed, sand, ..Default::default() };
        let (a, b, bare) = (col(1.0, 0.6), col(3.0, 0.2), col(0.0, 1.0));
        let m = Col::mix(&[(&a, 0.25), (&b, 0.25)]);
        assert!((m.sed - 2.0).abs() < 1e-6 && (m.sand - 0.3).abs() < 1e-6, "{} km with {} sand", m.sed, m.sand);
        assert!((Col::mix(&[(&a, 0.1), (&bare, 0.9)]).sand - 0.6).abs() < 1e-6, "bare rock brings no sand");
        // Next to no sediment must not end in dividing nothing by nothing.
        for sed in [0.0, 1e-45, 1e-40, 1e-30] {
            let m = Col::mix(&[(&col(sed, 0.5), 0.3), (&col(0.0, 0.5), 0.3), (&col(sed, 0.5), 0.4)]);
            assert!((0.0..=1.0).contains(&m.sand), "{sed} km of sediment came out with {} sand", m.sand);
        }
    }

    /// Sand on its way from the plates through rivers and sea and back: none may appear or go missing.
    #[test]
    fn sand_is_only_moved_and_the_deep_sea_gets_little() {
        let mut s = Sim::new(Params { level: 5, impact_flux: 0.0, ..Default::default() });
        // Earlier there is hardly any land, and a few cells decide.
        for _ in 0..300 {
            s.step();
        }
        assert!(s.plates.iter().flat_map(|p| &p.cols).all(|c| (0.0..=1.0).contains(&c.sand)));
        // One step of wear by hand, then its way back onto the plates.
        s.d.iter_mut().for_each(|d| *d = Default::default());
        let before = s.sand();
        // Old sand that rots is a test of its own, below.
        let mut other = s.clone();
        s.soft_sand = 0.0;
        s.surface();
        let (mut out, mut back, mut rock) = (0f64, 0f64, 0f64);
        for i in 0..s.g.n {
            let (a, d) = (s.g.area[i], &s.d[i]);
            out += (d.sed * s.col[i].sand * a) as f64 + (d.grit * a) as f64;
            back += (d.grit.abs() * a) as f64;
            rock += (-d.hc * a) as f64;
        }
        assert!(rock > 0.0 && back > 0.0);
        // Wear only adds the sand of fresh rock: 14 to 25% of what does not dissolve.
        let part = out / rock * (RHO[books::SEDIMENT] / RHO[books::FELSIC]);
        assert!((0.09..0.26).contains(&part), "{part:.2} of the worn rock became sand");
        s.enter(None);
        s.apply();
        let gain = s.sand() - before;
        assert!((gain - out).abs() < 0.002 * back.max(out), "{out:.0} km3 of sand settled, the plates gained {gain:.0}");
        let mean = |on: &dyn Fn(usize) -> bool| {
            let (a, b) = (0..s.g.n).filter(|&i| on(i)).fold((0f64, 0f64), |x, i| (x.0 + (s.col[i].sed * s.g.area[i] * s.col[i].sand) as f64, x.1 + (s.col[i].sed * s.g.area[i]) as f64));
            a / b
        };
        let (land, deep) = (mean(&|i| !s.sea[i]), mean(&|i| s.sea[i] && s.sea_level - s.z[i] > 3.0));
        assert!(land > 1.5 * deep, "{land:.2} of the sediment on land is sand, {deep:.2} in the deep sea");
        // Soft grains rot, quartz never does: there is only as much more of it as fresh rock brings.
        let s = &mut other;
        let (soft, quartz) = (s.soft_sand, (1.0 - s.soft_sand as f64) * before);
        // Sand of fresh rock is half quartz at least, and a hot and wet young planet rots much of the rest. Whole histories must come to a third, as in today's sandstone.
        println!("{soft:.2} of the sand is not quartz at {:.0} Ma and {:.0} C", -s.t, s.temp.iter().zip(&s.g.area).map(|(t, a)| t * a).sum::<f32>() / s.g.area.iter().sum::<f32>());
        assert!(soft > 0.02 && soft < 1.0 - QUARTZ / FRESH, "{soft:.2} of the sand is not quartz");
        s.surface();
        let rock: f64 = s.dug.iter().zip(&s.g.area).map(|(d, a)| (d.hc * a) as f64).sum::<f64>() * RHO[books::FELSIC] / RHO[books::SEDIMENT] * (1.0 - rivers::DISSOLVED);
        let due: f64 = (0..s.g.n).filter(|&i| !s.sea[i]).map(|i| (s.dug[i].sed * s.dug[i].sand * soft * rots(s.temp[i], s.spare[i]) * s.g.area[i]) as f64).sum();
        s.apply();
        let gain = (1.0 - s.soft_sand as f64) * s.sand() - quartz;
        assert!((gain / (rock * QUARTZ as f64) - 1.0).abs() < 0.05, "{:.0} km3 of quartz came from rock, there is {gain:.0} more", rock * QUARTZ as f64);
        // What is missing is the soft part of the old sand that was worn down where it is warm and wet.
        let (lost, least) = (out - (s.sand() - before), 1e-3 * back);
        assert!(due > least && (lost / due - 1.0).abs() < 0.05, "{lost:.0} km3 of sand rotted, it should be {due:.0}");
    }

    /// Ground that was given more sand than it has sediment once lost the rest, and later all the planet's mud made up for it.
    #[test]
    fn sand_that_does_not_fit_stays_nearby() {
        let mut s = Sim::new(Params { level: 5, impact_flux: 0.0, ..Default::default() });
        for _ in 0..5 {
            s.step();
        }
        // The same half kilometre of sediment everywhere.
        let ground = |c: &mut Col| (c.sed, c.sand) = (0.5, 0.3);
        s.plates.iter_mut().for_each(|p| p.cols.iter_mut().for_each(ground));
        s.col.iter_mut().for_each(ground);
        s.books.due = s.mass();
        let near = |i: usize, l: usize| s.g.pos[i].dot(s.g.pos[l]) > (700f32 / R_EARTH).cos();
        let l = (0..s.g.n).find(|&i| (0..s.g.n).all(|j| !near(j, i) || s.own[j] == s.own[i])).expect("a place well inside a plate");
        for grit in [2.0, -2.0] {
            s.d.iter_mut().for_each(|d| *d = Default::default());
            s.d[l].grit = grit * s.col[l].sed;
            let (due, have) = (s.sand_due(), s.sand());
            let was: Vec<Vec<f32>> = s.plates.iter().map(|p| p.cols.iter().map(|c| c.sand).collect()).collect();
            s.apply();
            let gain = s.sand() - have;
            assert!((gain / due - 1.0).abs() < 0.02, "{due:.0} km3 of sand came, {gain:.0} arrived");
            for (k, p) in s.plates.iter().enumerate() {
                for (q, (&y, c)) in p.loc.iter().zip(&p.cols).enumerate() {
                    let far = p.m.mul(s.g.pos[y as usize]).dot(s.g.pos[l]) < (2500f32 / R_EARTH).cos();
                    assert!(!far || (c.sand - was[k][q]).abs() < 1e-4, "sand far away went from {} to {}", was[k][q], c.sand);
                }
            }
        }
    }

    #[test]
    fn sandy_ground_is_drier() {
        assert!((keeps(USUAL) - 1.0).abs() < 1e-6 && (drains(USUAL) - 1.0).abs() < 1e-6);
        assert!((0.4..0.65).contains(&(keeps(0.95) / keeps(0.1))), "sand holds about half the water of loam");
        // A savanna climate with a dry season: more trees grow where the ground carries water through it.
        let trees = |sand: f32| {
            let site = life::Site { temp: 22.0, swing: 3.0, rain: [2.0, 0.4], thirst: [1.3; 2], banks: 0.0, sand };
            life::Biota::at(0.0, 0.0, 1.0).grow(&site)
        };
        assert!(trees(0.1).wood > 1.15 * trees(0.9).wood, "{} trees on loam, {} on sand", trees(0.1).wood, trees(0.9).wood);
        assert!(trees(0.1).reach() > trees(0.9).reach() && trees(0.1).soil(1.0) > trees(0.9).soil(1.0));
        assert!(wetlands::swamp(0.3, 1e-4, 0.0, 20.0, 0.0, 0.1) > 1.2 * wetlands::swamp(0.3, 1e-4, 0.0, 20.0, 0.0, 0.9), "sand should drain swamps");
    }
}
