//! Regression tests for behaviour that went wrong while the model was being built.
use super::*;
use std::sync::OnceLock;

/// A newborn planet after 500 Myr. Growing one takes minutes, so all tests of young planets look at the same two.
pub(super) struct Young {
    pub first: Sim,
    pub last: Sim,
    /// The largest share of all rock that the books missed after any step.
    rock_off: f64,
    /// The least that any reservoir of rock was due after any step, Gt.
    least_due: f64,
    eroded: f32,
    /// The largest shares by which the inner heat that reached the air, and that on the map, differed from what left the mantle.
    pub sky_off: f64,
    pub map_off: f64,
}

/// The first comes under heavy fire, the second is one as anybody would start it.
pub(super) fn young() -> &'static [Young] {
    static GROWN: OnceLock<Vec<Young>> = OnceLock::new();
    GROWN.get_or_init(|| [(1, 3.0), (2, Params::default().impact_flux)].into_par_iter().map(|(seed, impact_flux)| {
        let mut s = Sim::new(Params { level: 4, seed, impact_flux, ..Default::default() });
        // What is not a number is as wrong as can be.
        let worse = |a: f64, b: f64| a.max(if b.is_finite() { b.abs() } else { f64::INFINITY });
        let (first, mut rock_off, mut least_due, mut eroded, mut sky_off, mut map_off) = (s.clone(), 0.0, f64::MAX, 0.0, 0.0, 0.0);
        while s.t < -3500.0 {
            if seed == 1 && s.steps < 150 && s.steps % 40 == 5 {
                s.pending_impacts.push((s.g.pos[s.steps as usize], 2500.0));
            }
            s.step();
            eroded += s.sed_flux + s.sol_flux;
            let b = &s.books;
            rock_off = worse(rock_off, (b.due.iter().sum::<f64>() + b.mantle) / b.start - 1.0);
            least_due = b.due.iter().fold(least_due, |a, &x| if x.is_finite() { a.min(x) } else { f64::NEG_INFINITY });
            let left = s.mantle.q_total as f64;
            sky_off = worse(sky_off, s.clim.inner as f64 * 510.0 / left - 1.0);
            map_off = worse(map_off, s.heat.iter().zip(&s.g.area).map(|(q, a)| (q * a) as f64 * 1e-9).sum::<f64>() / left - 1.0);
        }
        Young { first, last: s, rock_off, least_due, eroded, sky_off, map_off }
    }).collect())
}

/// A planet without impacts after 150 steps, some 200 Myr old, grown once for all tests that start from one.
pub(super) fn quiet() -> Sim {
    static GROWN: OnceLock<Sim> = OnceLock::new();
    GROWN.get_or_init(|| {
        let mut s = Sim::new(Params { level: 4, impact_flux: 0.0, ..Default::default() });
        (0..150).for_each(|_| s.step());
        s
    }).clone()
}

/// Rock and sediment once leaked: buried sediment vanished, rifts got sediment from nowhere, rivers
/// carried rock that was never eroded and plankton rained out of nothing. Every gigatonne must now
/// sit in the crust or have been exchanged with the mantle.
#[test]
fn no_rock_is_made_or_lost() {
    for y in young() {
        assert!(y.rock_off < 1e-9, "the books do not balance: they are off by {:.1e} of all rock", y.rock_off);
        // Plates may trade cells after the books are settled, but only in the last step.
        assert!(y.least_due >= 0.0, "a reservoir was due {:.3e} Gt", y.least_due);
        assert!(y.eroded > 0.0, "nothing was eroded, so nothing was tested");
        // Rounding alone reaches 1.1e-8 in one planet of twelve, and is typically 6e-10.
        let mut s = y.last.clone();
        assert!(s.books.worst < 3e-8, "a process that only moves rock changed the total by {:.1e} of the step's changes", s.books.worst);
        s.reconcile();
        let have = s.mass();
        for k in 0..3 {
            assert!((have[k] / s.books.due[k] - 1.0).abs() < 1e-3, "reservoir {k} holds {:.4e} Gt, the books say {:.4e}", have[k], s.books.due[k]);
        }
        // What is corrected each step must be rounding error. It once hid real losses of 1 to 35 parts in
        // 10,000: columns asked for more rock than they held, and slivers lost when plates merged.
        for k in 0..3 {
            let per_step = s.books.fixed_abs[k] / s.steps as f64;
            assert!(per_step < 1e-7, "reservoir {k} drifts {per_step:.1e} per step");
        }
    }
}

/// The ocean once shrank or grew without the mantle noticing. Only space may add or take any.
#[test]
fn no_water_is_made_or_lost() {
    for Young { first, last: s, .. } in young() {
        let off = (s.water + s.deep_water + s.to_space - s.from_space) / (first.water + first.deep_water) - 1.0;
        assert!(off.abs() < 1e-9, "{off:.1e} of all water came from nowhere");
        assert!(s.from_space > 0.0 && s.to_space > 0.0, "nothing came from or went to space, so little was tested");
        assert!(s.lake_water >= 0.0 && s.lake_water < 0.05 * s.water, "lakes hold {:.1e} km3", s.lake_water);
    }
}

/// Water held by ice, lakes, soil and plants must be missing from the ocean.
#[test]
fn stored_water_leaves_the_ocean() {
    let mut s = young()[1].last.clone();
    let ocean = |s: &Sim| -> f64 { (0..s.g.n).filter(|&i| s.sea[i]).map(|i| ((s.sea_level - s.z[i]) * s.g.area[i]) as f64).sum() };
    let part = 0.05 * s.water;
    let mut left = Vec::new();
    for held in [[0.0; 3], [part, 0.0, 0.0], [0.0, part, 0.0], [0.0, 0.0, part]] {
        [s.lake_water, s.soil_water, s.plant_water] = held;
        s.isostasy();
        left.push(ocean(&s));
    }
    assert!(left[1..].iter().all(|l| ((left[0] - l) / part - 1.0).abs() < 0.01), "ocean {left:.0?} km3, taken {part:.0}");
}

/// How far the water of the worst river rises from one cell to the next, m, and how many stretches there are.
fn worst_climb(s: &Sim) -> (f32, usize) {
    let top = |i: usize| if s.sea[i] { s.sea_level } else { s.z[i] + s.lake[i] - s.gorge[i] };
    let rivers = (0..s.g.n).filter(|&i| !s.sea[i] && s.discharge[i] > 1.0 && s.flow[i] < 6);
    rivers.fold((0f32, 0), |w, i| (w.0.max((top(s.g.nb(i)[s.flow[i] as usize] as usize) - top(i)) * 1e3), w.1 + 1))
}

/// One river stretch in twenty once climbed, some by over a kilometre: up to the rims of closed basins.
/// Later a few climbed into lakes in one step of twenty, which a look at every 25th step missed.
/// Checked at the end of each step, after erosion has changed the ground.
#[test]
fn rivers_never_climb() {
    let mut s = Sim::new(Params { level: 4, t_start: -3000.0, crust0: 0.8, ..Default::default() });
    let mut checked = 0;
    for k in 1..=600 {
        s.step();
        let (rise, all) = worst_climb(&s);
        assert!(rise < 1.0, "a river climbs {rise:.1} m at step {k}");
        checked += all;
    }
    // How much land so young a planet has is largely chance: 17 of them had 8,300 to 31,800 stretches.
    assert!(checked > 5_000, "only {checked} stretches were checked");
}

/// The ground of a moving plate looked rougher whenever its cells lined up with the grid, so shallow hollows and their
/// lakes blinked in and out.
#[test]
fn ground_stays_as_rough_while_a_plate_moves() {
    let mut s = Sim::new(Params { level: 5, impact_flux: 0.0, ..Default::default() });
    let g = s.g.clone();
    let mut r = Rng::new(11);
    // One plate with crust that varies from cell to cell.
    s.plates.truncate(0);
    let p = s.new_plate();
    s.plates.push(p);
    for i in 0..g.n {
        s.plates[0].insert(i as u32, Col { hc: 36.0 + r.range(-2.0, 2.0), lith: 110.0, ..Default::default() });
    }
    s.own.iter_mut().for_each(|o| *o = 0);
    s.btype.iter_mut().for_each(|b| *b = 0);
    let mut rough = |x: f32| {
        // Turned by x cells about an axis through a point far from the cells looked at.
        s.plates[0].m = Quat::from_rotvec([0.0, 0.0, (x * g.dx / R_EARTH) as f64]).mat();
        s.refresh_view();
        s.isostasy();
        let here: Vec<f32> = (0..g.n).filter(|&i| g.pos[i].z.abs() < 0.5).map(|i| s.z[i]).collect();
        let mean = here.iter().sum::<f32>() / here.len() as f32;
        (here.iter().map(|z| (z - mean).powi(2)).sum::<f32>() / here.len() as f32).sqrt()
    };
    let v: Vec<f32> = [0.0, 0.25, 0.5, 0.75, 1.0].iter().map(|&x| rough(x)).collect();
    let (lo, hi) = v.iter().fold((f32::MAX, 0f32), |a, &x| (a.0.min(x), a.1.max(x)));
    assert!(lo > 0.02 && hi / lo < 1.3, "roughness, km: {v:?}");
}

/// Every hollow below sea level once counted as ocean, and a fifth of the water on continents stood in
/// such pockets, which could never fill up.
#[test]
fn hollows_the_ocean_cannot_reach_are_land() {
    let g = Grid::new(5);
    let at = |i: usize, lon: f32| g.pos[i].dot(V3::from_lat_lon(0.0, lon)).clamp(-1.0, 1.0).acos() * R_EARTH;
    let sea = |rim: f32| {
        // Two basins 0.2 km deep in a wide continent, the second joined to the coast by a low channel.
        let z: Vec<f32> = (0..g.n)
            .map(|i| {
                let (lat, lon) = g.pos[i].lat_lon();
                if at(i, 0.0) > 4000.0 { -4.0 } else if at(i, -15.0) < 700.0 || at(i, 15.0) < 700.0 { -0.2 } else if lon > 15.0 && lat.abs() < 3.0 { rim } else { 0.5 }
            })
            .collect();
        let s = crust::reached(&g, &z, 0.0);
        let share = |lon: f32| (0..g.n).filter(|&i| at(i, lon) < 700.0 && s[i]).count();
        assert!((0..g.n).filter(|&i| z[i] < -1.0).all(|i| s[i]) && (0..g.n).filter(|&i| z[i] > 0.0).all(|i| !s[i]));
        (share(-15.0), share(15.0))
    };
    assert_eq!(sea(0.5), (0, 0), "both are cut off");
    let (closed, open) = sea(-0.05);
    assert!(closed == 0 && open > 10, "{closed} {open}");
}

/// Several rules once worked per cell, so finer grids had narrower margins, stiffer mountains and
/// coasts that waves hardly touched, and ended with a quarter less continent.
#[test]
fn finer_grids_follow_the_same_physics() {
    // A plateau 70 km thick spreads at the same speed.
    let spread = |level: u32| -> f32 {
        let mut s = Sim::new(Params { level, ..Default::default() });
        let g = s.g.clone();
        let c = V3::from_lat_lon(10.0, 20.0);
        let out = |i: usize| g.pos[i].dot(c).clamp(-1.0, 1.0).acos() * R_EARTH > 1500.0;
        for i in 0..g.n {
            s.col[i] = Col { hc: if out(i) { 35.0 } else { 70.0 }, lith: 150.0, t_therm: -1e4, ..Default::default() };
        }
        (s.dt, s.mantle.tp) = (0.5, 1350.0);
        for _ in 0..240 {
            s.d.iter_mut().for_each(|d| *d = Delta::default());
            s.crust_flow();
            (0..g.n).for_each(|i| s.col[i].hc += s.d[i].hc);
        }
        (0..g.n).filter(|&i| out(i)).map(|i| (s.col[i].hc - 35.0) * g.area[i]).sum::<f32>()
    };
    let (coarse, fine) = (spread(5), spread(6));
    assert!((fine / coarse - 1.0).abs() < 0.12, "spilled {coarse:.2e} and {fine:.2e} km3");
    // Mud settles over the same distance offshore.
    let left = |dx: f32| (1.0 - surface::per_cell(0.3, dx)).powf(960.0 / dx);
    assert!((left(240.0) - left(60.0)).abs() < 1e-4);
}

/// Rock that a column cannot hold or supply was once dropped. Its neighbours must take part.
#[test]
fn neighbours_settle_what_a_column_cannot() {
    let mut s = Sim::new(Params { level: 4, impact_flux: 0.0, ..Default::default() });
    let p = (0..s.plates.len()).max_by_key(|&p| s.plates[p].cols.len()).unwrap();
    let l = s.plates[p].loc[0];
    for (kind, km3) in [(books::BASALT, 4.0e6), (books::BASALT, -4.0e6), (books::FELSIC, 5.0e5), (books::SEDIMENT, 3.0e3)] {
        let before = s.mass()[kind];
        assert_eq!(s.settle(p, l, kind, km3), 0.0, "nowhere to put it");
        let change = (s.mass()[kind] - before) / RHO[kind];
        assert!((change / km3 - 1.0).abs() < 2e-3, "asked for {km3:.1e} km3, moved {change:.1e}");
        assert!(s.plates[p].cols.iter().all(|c| c.hc >= 0.0 && c.ho >= 0.0 && c.sed >= 0.0));
    }
    // More than the whole plate has cannot be taken, and must be reported, not lost.
    assert_eq!(s.settle(p, l, books::BASALT, -1e12), -1e12);
}

/// Hot early settings once froze the planet into a single motionless lid for good.
#[test]
fn young_planet_keeps_its_plates_moving() {
    for (seed, Young { last: s, .. }) in (1..).zip(young()) {
        let late: Vec<&Stat> = s.stats.iter().filter(|k| k.t > -3700.0).collect();
        let v = late.iter().map(|k| k.v_rms).sum::<f32>() / late.len() as f32;
        println!("seed {seed}: plates at {v:.1} mm/yr, {:.2} of today's crust", s.crust_volume() / CRUST_KM3);
        assert!(v > 10.0, "seed {seed}: plates crawl at {v:.1} mm/yr");
        assert!(late.iter().any(|k| k.subduct_rate > 0.5), "seed {seed}: nothing subducts");
        assert!(s.events.iter().any(|e| e.kind == EventKind::Subduction), "seed {seed}: no new trench ever formed");
        assert!(s.crust_volume() > 1.5 * 0.12 * CRUST_KM3, "seed {seed}: continents do not grow");
    }
}

/// The flooded share of the continents was once worked out from the areas of land and continent. Every island arc
/// then hid as much flooded continent.
#[test]
fn island_arcs_do_not_hide_flooded_continents() {
    let mut s = quiet();
    let sum = |s: &Sim, f: &dyn Fn(usize) -> bool| (0..s.g.n).filter(|&i| f(i)).map(|i| s.g.area[i]).sum::<f32>();
    // Look at ten moments with an arc above the sea. At any single one there may be none.
    let mut shown = 0;
    while shown < 10 {
        s.step();
        assert!(s.t < -3300.0, "an arc stood above the sea at only {shown} moments, so this shows little");
        let cont = |i: usize| s.col[i].cont();
        if s.t < -3800.0 || sum(&s, &|i| !cont(i) && !s.sea[i]) == 0.0 {
            continue;
        }
        shown += 1;
        let k = s.stats.last().unwrap();
        let real = sum(&s, &|i| cont(i) && s.sea[i]) / sum(&s, &cont);
        assert!((k.flooded - real).abs() < 1e-3, "{} is not {real}", k.flooded);
    }
    println!("ten moments with an arc above the sea by {:.0} Myr", s.t);
}

/// Welding once scaled a whole plate up to make good the rock its rim lost in the move to the other plate's grid,
/// so small continents jumped up by most of a kilometre, all at once.
#[test]
fn welding_does_not_lift_a_whole_continent() {
    let mut worst = (0.0f32, 0.0f32);
    for seed in 1..=3 {
        let mut s = Sim::new(Params { level: 5, seed, impact_flux: 0.0, ..Default::default() });
        for _ in 0..3 {
            s.step();
        }
        let g = s.g.clone();
        // A round continent of 35 km crust on a plate of its own, in a gap of the plate around it.
        let mid = V3::from_lat_lon(20.0, 40.0);
        let inside = |x: V3| x.dot(mid) > (1300.0 / R_EARTH).cos();
        let disc: Vec<u32> = (0..g.n as u32).filter(|&i| inside(g.pos[i as usize])).collect();
        let host = s.own[disc[0] as usize] as usize;
        let small = s.detach(host, &disc);
        for (k, p) in s.plates.iter_mut().enumerate() {
            if k == host {
                // Let the two frames drift apart, or nothing needs resampling.
                p.q = Quat::from_rotvec([0.3 * seed as f64, -0.2, 0.25]).mul(p.q);
                p.m = p.q.mat();
            }
            let m = p.m;
            let gone: Vec<u32> = p.loc.iter().copied().filter(|&l| disc.contains(&g.nearest(m.mul(g.pos[l as usize])))).collect();
            gone.iter().for_each(|&l| p.remove(l));
        }
        let m = s.plates[small].m;
        for l in (0..g.n as u32).filter(|&l| disc.contains(&g.nearest(m.mul(g.pos[l as usize])))) {
            s.plates[small].insert(l, Col { hc: 35.0, ho: 2.0, sed: 1.0, lith: 120.0, ..Default::default() });
        }
        disc.iter().for_each(|&i| s.own[i as usize] = small as u16);
        let rock = |s: &Sim| s.plates.iter().map(|p| p.loc.iter().zip(&p.cols).map(|(&l, c)| (c.hc * g.area[l as usize]) as f64).sum::<f64>()).sum::<f64>();
        let before = rock(&s);
        s.transfer(small, host, &disc);
        let (big, inner) = (&s.plates[host], (900.0 / R_EARTH).cos());
        let lift = big.loc.iter().zip(&big.cols).filter(|(&l, c)| c.cont() && big.m.mul(g.pos[l as usize]).dot(mid) > inner).map(|(_, c)| (c.hc / 35.0 - 1.0).abs()).fold(0.0, f32::max);
        worst = (worst.0.max(lift), worst.1.max(((rock(&s) / before - 1.0) as f32).abs()));
    }
    assert!(worst.0 < 0.002, "crust far from the seam changed by {:.1}%", worst.0 * 100.0);
    assert!(worst.1 < 1e-4, "welding changed the rock by {:.4}%", worst.1 * 100.0);
}

/// A continent hidden beneath another once weighed nothing until the plates were welded. Then the ground above it
/// rose by up to 4 km in one step.
#[test]
fn hidden_continents_lift_the_ground_before_they_are_welded() {
    let mut s = Sim::new(Params { level: 4, impact_flux: 0.0, ..Default::default() });
    (0..3).for_each(|_| s.step());
    let g = s.g.clone();
    let mid = V3::from_lat_lon(20.0, 40.0);
    let near = |x: V3, km: f32| x.dot(mid) > (km / R_EARTH).cos();
    let disc: Vec<u32> = (0..g.n as u32).filter(|&i| near(g.pos[i as usize], 2000.0)).collect();
    let host = s.own[g.nearest(mid) as usize] as usize;
    let land = Col { hc: 35.0, ho: 2.0, sed: 1.0, lith: 120.0, ..Default::default() };
    // The same continent twice: in sight on one plate, and under it on a plate of its own.
    let low = s.detach(host, &disc);
    for p in [host, low] {
        let m = s.plates[p].m;
        for l in (0..g.n as u32).filter(|&l| near(m.mul(g.pos[l as usize]), 2000.0)) {
            s.plates[p].remove(l);
            s.plates[p].insert(l, land);
        }
    }
    disc.iter().for_each(|&i| s.own[i as usize] = host as u16);
    let heights = |s: &mut Sim| -> Vec<f32> {
        s.refresh_view();
        s.isostasy();
        (0..g.n).filter(|&i| near(g.pos[i], 1000.0)).map(|i| s.z[i]).collect()
    };
    let before = heights(&mut s);
    s.drop_plate(low);
    let after = heights(&mut s);
    let jump = before.iter().zip(&after).map(|(a, b)| (b - a).abs()).fold(0.0, f32::max);
    let thick = (0..g.n).filter(|&i| near(g.pos[i], 1000.0)).map(|i| s.col[i].hc).fold(f32::MAX, f32::min);
    assert!(thick > 60.0, "the plates were not welded: {thick} km");
    assert!(jump < 0.3, "welding lifted the ground by {jump} km");
}

/// A plume head once thinned the plate by a fixed amount per step, so by more on finer grids, whose steps are shorter.
#[test]
fn a_plume_thins_the_plate_as_much_whatever_the_step() {
    let mut s = Sim::new(Params { level: 4, impact_flux: 0.0, ..Default::default() });
    (0..3).for_each(|_| s.step());
    let i = s.g.nearest(V3::from_lat_lon(10.0, 20.0)) as usize;
    let mut thinned = |steps: usize, head: f32| {
        s.mantle.plumes = vec![mantle::Plume { pos: s.g.pos[i], flux: 0.0, born: s.t as f32, life: 100.0, head, size: head, head_r: 700.0 }];
        s.dt = 8.0 / steps as f32;
        (0..steps).map(|_| {
            s.d.iter_mut().for_each(|d| *d = Delta::default());
            s.magmatism();
            s.d[i].thin
        }).sum::<f32>()
    };
    let (long, short) = (thinned(8, 2.0e6), thinned(64, 2.0e6));
    assert!((long / short - 1.0).abs() < 0.01, "{long} in long steps, {short} in short ones");
    assert!((0.55..0.7).contains(&long), "a large plume removed {long} of the plate");
}

/// Rain once fell without having evaporated anywhere. What falls must have risen, and what the
/// land does not evaporate must reach the sea or a lake.
#[test]
fn the_water_cycle_closes() {
    let mut s = quiet();
    let sum = |f: &dyn Fn(usize) -> f32| (0..s.g.n).map(|i| (f(i) * 1e-3 * s.g.area[i]) as f64).sum::<f64>();
    let (rain, evap) = (sum(&|i| s.precip[i]), sum(&|i| s.evap[i]));
    assert!((rain / evap - 1.0).abs() < 1e-4, "rain {rain:.0}, evaporation {evap:.0} km3/yr");
    assert!((s.rain_closure - 1.0).abs() < 0.02, "vapour is out of balance: {}", s.rain_closure);
    // Coasts that had just risen from the sea once lost their rain to evaporation from the time they were
    // under water.
    let (mut gain, mut sent) = (0.0, 0.0);
    // Each half-year is worked out every other step, with the coast, lakes and floodplains as they were then.
    let mut sea = [s.sea.clone(), s.sea.clone()];
    let mut lakes = [s.lake_evap.clone(), s.lake_evap.clone()];
    for k in 0..32 {
        let turn = (s.steps % 2) as usize;
        lakes[turn] = s.lake_evap.clone();
        s.step();
        sea[turn] = s.sea.clone();
        if k < 2 {
            continue;
        }
        for i in (0..s.g.n).filter(|&i| !s.sea[i]) {
            let kept: f32 = (0..2).filter(|&h| !sea[h][i]).map(|h| s.seasons[h].rain[i] - s.seasons[h].evap[i] + lakes[h][i]).sum();
            gain += (0.5 * kept * 1e-3 * s.g.area[i]) as f64;
            // Rivers bring it to the sea, or lakes and floodplains give it back to the air.
            sent += (s.lake_evap[i] * 1e-3 * s.g.area[i]) as f64;
        }
        sent += s.runoff as f64;
    }
    assert!((gain / sent - 1.0).abs() < 1e-4, "land kept {gain:.0} km3, rivers delivered {sent:.0}");
}

/// Life must arrive on schedule, change the ground, and stay away when switched off.
#[test]
fn life_arrives_unless_switched_off() {
    let run = |life: f32| {
        let mut s = Sim::new(Params { level: 4, t_start: -3220.0, crust0: 0.6, impact_flux: 0.0, life, ..Default::default() });
        while s.t < -3000.0 {
            s.step();
        }
        let news: Vec<f32> = s.events.iter().filter(|e| e.kind == EventKind::Life).map(|e| e.t).collect();
        (news, s.cover.iter().map(|c| c.mats).fold(0.0, f32::max), s.veg.iter().fold(0f32, |a, &b| a.max(b)))
    };
    let (news, mats, green) = run(1.0);
    assert!(news.len() == 1 && (news[0] + 3200.0).abs() < 2.0, "microbial mats should be the only news: {news:?}");
    assert!(mats > 0.05 && green == 0.0, "mats cover {mats}, plants {green}");
    let (news, mats, _) = run(0.0);
    assert!(news.is_empty() && mats == 0.0, "life appeared on a lifeless planet");
}

/// Thin land bridges once made scattered continents count as a supercontinent for billions of years.
#[test]
fn narrow_necks_do_not_join_continents() {
    let g = Grid::new(6);
    let (a, b) = (V3::from_lat_lon(0.0, -25.0), V3::from_lat_lon(0.0, 25.0));
    let mut hc = vec![0.0; g.n];
    for c in [a, b] {
        g.disc(c, 2000.0).iter().for_each(|&(i, _)| hc[i as usize] = 36.0);
    }
    let apart = largest_continent(&g, &hc);
    assert!((0.45..0.55).contains(&apart), "{apart}");
    for lon in -25..=25 {
        g.disc(V3::from_lat_lon(0.0, lon as f32), 100.0).iter().for_each(|&(i, _)| hc[i as usize] = 36.0);
    }
    let neck = largest_continent(&g, &hc);
    assert!((0.45..0.55).contains(&neck), "a 200 km neck joined them: {neck}");
    for lon in -25..=25 {
        g.disc(V3::from_lat_lon(0.0, lon as f32), 700.0).iter().for_each(|&(i, _)| hc[i as usize] = 36.0);
    }
    assert!(largest_continent(&g, &hc) > 0.99, "a 1400 km isthmus should join them");
}

/// Snow on ice sheets once ran straight off to the sea. It must be stored, then melt or calve.
#[test]
fn glaciers_give_back_their_snow() {
    let mut s = Sim::new(Params { level: 4, impact_flux: 0.0, known_impacts: false, solar: 0.89, t_start: -200.0, crust0: 0.8, water0: 0.25, ..Default::default() });
    let mut iced = 0;
    while s.t < 0.0 {
        s.step();
        if s.ice_gain > 1.0 {
            iced += 1;
            let lost = s.ice_melt + s.calved;
            assert!((lost / s.ice_gain - 1.0).abs() < 1e-3, "{} km3/yr of ice forms, {lost} is lost", s.ice_gain);
            assert!(s.calved <= s.runoff * 1.001, "more icebergs than fresh water");
        }
    }
    println!("{iced} steps had glaciers");
    assert!(iced > 50, "only {iced} steps had glaciers, so little was tested");
}

/// Four billion years must end near Earth: `cargo test --release --lib -- --ignored`
#[test]
#[ignore = "runs four full histories, 10 minutes"]
fn full_history_ends_near_earth() {
    ends_near_earth(5, 4);
}

/// The app starts with this grid. It once lost a third of its continents while only the 240 km grid was checked.
/// One planet was too few: of 57 sound ones on record 18 miss one limit or another by luck, so the alarm was false every third time.
#[test]
#[ignore = "runs four full histories on the fine grid, over an hour on four cores"]
fn full_history_on_the_fine_grid_ends_near_earth() {
    ends_near_earth(6, 4);
}

/// Length of trenches in twelve whole histories on 240 km cells, thousand km: mean, and standard deviation from planet to planet. The Earth has 53-63.
/// They are too long here, which is known; the test is there to notice if they grow longer still.
const TRENCHES: (f32, f32) = (87.0, 12.4);

/// Share of the continents under the sea on 64 whole histories, on cells of 240 and 120 km: mean, and standard deviation from planet to planet.
/// The Earth has 0.31. The first 28 had 0.334, and a limit set by them failed sound planets of later versions, which are flooded a little less.
const FLOODED: (f32, f32) = (0.274, 0.119);

/// When oxygen is first seen on 55 whole histories, of 15 versions, on cells of 240 and 120 km, billion years ago: mean, and standard deviation
/// from planet to planet. The Earth has 2.4-2.9, so it comes late here, which is known; the test is there to notice if it comes later still.
const FIRST_OXYGEN: (f32, f32) = (2.12, 0.17);

/// Planets differ by luck, so the limits hold for the mean of `many` planets, and a single one may miss them by half of what lies between them.
/// Trenches and flooded continents differ most, and the fewer the planets, the more their mean depends on luck: it may lie two standard errors off.
/// Limits for any number of planets failed one sound planet in four on its trenches (95), and one in six on its flooded continents (0.45).
/// Oxygen may come three standard errors late: a limit of 1.8 for any number failed 3 sound planets of 55, and so would two standard errors.
fn ends_near_earth(level: u32, many: u64) {
    let all: Vec<Vec<(&str, f32, f32, f32)>> = (1..=many).into_par_iter().map(|seed| history_against_earth(level, seed)).collect();
    let mut bad = vec![];
    for (k, &(what, _, low, high)) in all[0].iter().enumerate() {
        let each: Vec<f32> = all.iter().map(|c| c[k].1).collect();
        let mean = each.iter().sum::<f32>() / many as f32;
        // Where polar land has summers like those of Siberia, it stays as bare in ice ages as Siberia did. One sound planet has 0.21.
        let spare = if what.starts_with("shores beyond 55 degrees") { 0.5 } else { 0.5 * (high - low) };
        let luck = |(mean, sd): (f32, f32)| [-2.0, 2.0].map(|k| mean + k * sd / (many as f32).sqrt());
        let [low, high] = match what {
            w if w.starts_with("length of trenches") => [low, luck(TRENCHES)[1]],
            w if w.starts_with("continent under sea") => luck(FLOODED),
            w if w.starts_with("oxygen first seen") => [FIRST_OXYGEN.0 - 3.0 * FIRST_OXYGEN.1 / (many as f32).sqrt(), high],
            _ => [low, high],
        };
        println!("{mean:>9.3}  {what} [{low} to {high}] {each:.3?}");
        if !(low..=high).contains(&mean) || each.iter().any(|x| !(low - spare..=high + spare).contains(x)) {
            bad.push(format!("{what}: {mean:.2} not in {low}..{high}, or one of {each:.2?} far off"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// What it is and is on Earth, what it is here, and between which limits it should lie.
fn history_against_earth(level: u32, seed: u64) -> Vec<(&'static str, f32, f32, f32)> {
    let mut s = Sim::new(Params { level, seed, ..Default::default() });
    // How high crust 15-22 km thick stands, every 10 Myr: a sea that falls for a while lifts all land above it for a while.
    let (mut heights, mut next) = (vec![], -250.0);
    // Share of land with a deep valley, just as often.
    let mut deep: Vec<f32> = vec![];
    // Share of land where the maps show volcanoes, and of land that is dry.
    let (mut fires, mut arid) = (vec![], vec![]);
    // Length of trenches, km, and km2 a year that close there.
    let (mut trench, mut closed) = (0f32, 0f32);
    let mut local = 0f32;
    while s.t < 0.0 {
        s.step();
        local = (0..s.g.n).fold(local, |m, i| m.max(s.ground_warmth(i).abs()));
        assert!(s.temp.iter().zip(&s.swing).all(|(t, w)| t - w > -273.15), "a place below absolute zero at {} Myr", s.t);
        if s.t >= next {
            next += 10.0;
            let thin: Vec<f32> = (0..s.g.n).filter(|&i| (15.0..22.0).contains(&s.col[i].hc)).map(|i| s.z[i] - s.sea_level).collect();
            heights.push(thin.iter().sum::<f32>() / thin.len().max(1) as f32);
            let dry = |f: &dyn Fn(usize) -> bool| (0..s.g.n).filter(|&i| !s.sea[i] && f(i)).map(|i| s.g.area[i]).sum::<f32>();
            deep.push(dry(&|i| s.valley[i].depth() > 1.0) / dry(&|_| true));
            fires.push(dry(&|i| s.col[i].volc > crate::symbols::ACTIVE) / dry(&|_| true));
            arid.push(dry(&|i| s.precip[i] < 0.25) / dry(&|_| true));
            for (i, k) in (0..s.g.n).flat_map(|i| (0..s.g.nb(i).len()).map(move |k| (i, k))) {
                let j = s.g.nb(i)[k] as usize;
                let closing = (s.vel[i] - s.vel[j]).dot(s.g.dir[i][k]);
                if s.own[i] != s.own[j] && s.overriding[i] && !s.overriding[j] && s.col[i].slab > 1.0 && !s.col[j].cont() && closing > 0.0 {
                    trench += s.g.elen[i][k] / 1.273;
                    closed += s.g.elen[i][k] / 1.273 * closing;
                }
            }
        }
    }
    let thin_z = heights.iter().sum::<f32>() / heights.len() as f32;
    let late: Vec<&Stat> = s.stats.iter().filter(|k| k.t > -250.0).collect();
    let mean = |f: fn(&Stat) -> f32| late.iter().map(|k| f(k)).sum::<f32>() / late.len() as f32;
    let old: Vec<f32> = s.stats.iter().filter(|k| (k.t + 3000.0).abs() < 50.0).map(|k| k.crust_vol).collect();
    let part = |f: &dyn Fn(usize) -> bool| {
        let sum = |f: &dyn Fn(usize) -> bool| (0..s.g.n).filter(|&i| s.col[i].cont() && f(i)).map(|i| s.g.area[i]).sum::<f32>();
        sum(f) / sum(&|_| true)
    };
    let (rise, rivers) = worst_climb(&s);
    let on_land = |f: &dyn Fn(usize) -> f32| {
        let (x, a) = (0..s.g.n).filter(|&i| !s.sea[i]).fold((0.0, 0.0), |t, i| (t.0 + f(i) * s.g.area[i], t.1 + s.g.area[i]));
        x / a
    };
    let breath = s.stats.iter().find(|k| k.o2 > -4.0).map_or(0.0, |k| -k.t / 1000.0);
    // Forest, then grass on all open land under the same air.
    let under = |c: Cover| {
        let (mut s, ppm) = (s.clone(), s.clim.co2);
        s.planted = Some(c);
        for _ in 0..12 {
            s.clim.hold(ppm);
            s.climate_step();
        }
        s.clim.gmst + s.clim.local
    };
    let forest = Cover { wood: 1.0, herb: 0.0, moss: 0.0, mats: 0.0, ..s.cover[0] };
    let cleared = under(Cover { wood: 0.0, herb: 1.0, ..forest }) - under(forest);
    let sea_where = |f: &dyn Fn(usize) -> bool| (0..s.g.n).filter(|&i| s.sea[i] && f(i)).map(|i| s.g.area[i]).sum::<f32>();
    let shoal = sea_where(&|i| s.sea_level - s.z[i] < 0.01) / sea_where(&|_| true);
    let bends = crate::atlas::winding(&crate::atlas::rivers(&crate::history::Frame::of(&s), 1024, seed), 50.0, 300.0, 1e5);
    // Real shores beyond 55 degrees that lay under ice: all but those of Alaska's north and Siberia, 92% (counted in cells of 60 km).
    let frame = crate::history::Frame::of(&s);
    let [shores, _] = crate::atlas::rulers(crate::atlas::drawn(&frame, seed as u32), |q| (frame.get(crate::history::F::Glacial, frame.grid.nearest(frame.under(q)) as usize) > 0.1) as usize, &[60.0, 480.0]);
    let north: Vec<bool> = (0..s.g.n).filter(|&i| !s.sea[i] && s.g.pos[i].lat_lon().0.abs() > 55.0 && s.g.nb(i).iter().any(|&j| s.sea[j as usize])).map(|i| s.ice_age[i] > 0.1).collect();
    let iced = north.iter().filter(|x| **x).count() as f32 / north.len().max(1) as f32;
    assert!(s.books.worst < 1e-7, "a process that only moves rock changed the total by {:.1e} of the step's changes", s.books.worst);
    vec![
        ("steepest climb of a river, m (0)", rise, 0.0, 3.0),
        // Ground rises by over 1.1 km within half a degree on 21% of land (over 40 per mille of half a cell, Meybeck et al. 2001). At one moment it was
        // 10 to 29% on 28 planets, so this is a mean over time.
        ("cells with a valley over 1 km deep, share of land (0.21)", deep.iter().sum::<f32>() / deep.len() as f32, 0.08, 0.35),
        // The maps once had a symbol for volcanoes that never showed, as it asked for more lava than nearly any place has.
        ("ground with volcanoes on the map, share of land (no real figure)", fires.iter().sum::<f32>() / fires.len() as f32, 0.004, 0.05),
        // Dry land and closed basins differ most from planet to planet: 0 to 30% and 0 to 25%, with means of about 14%, on 68 histories.
        ("land with less than 0.25 m of rain a year, share of land (0.2-0.33)", arid.iter().sum::<f32>() / arid.len() as f32, 0.03, 0.40),
        ("floodplains, share of land (0.066)", on_land(&|i| s.plain[i]), 0.02, 0.10),
        ("depth of the oceans, m (3700)", mean(|k| k.ocean_depth), 2900.0, 4400.0),
        ("river water to the sea, thousand km3/yr (36-46)", mean(|k| k.runoff), 25.0, 62.0),
        ("dissolved rock to the sea, Gt/yr (2.9)", mean(|k| k.sol_flux), 1.5, 5.8),
        // 280 before people burnt coal, and more for most of the last 250 million years.
        // The means go over 250 million years, and for three quarters of them the Earth had some 1000 ppm (Landwehrs et al. 2021), not the 280 before people burnt coal.
        // The limit once was 750, which the real Earth would have failed. CO2 warms by its ratio, so both ends are off by a factor of 1.4.
        ("CO2, ppm (280 to 1000)", mean(|k| k.co2), 200.0, 1400.0),
        // Bird (2003) counts 52, of which 14 are large.
        ("plates (14-52)", mean(|k| k.plates), 14.0, 45.0),
        // Without the ice sheets the Earth's land stands about 650 m high on average; the 800 m in books include the ice.
        ("height of land without ice, m (650)", mean(|k| k.land_elev), 350.0, 1050.0),
        ("land that drains to no sea, share of land (0.2)", mean(|k| k.inland), 0.04, 0.35),
        // Half of 374 real rivers over 300 km across are longer than this, by the courses of Natural Earth, walked with the same ruler.
        ("length of rivers over the straight line, with a ruler of 50 km (1.19)", bends[bends.len() / 2], 1.14, 1.24),
        ("length of shores that never lay under ice, with a ruler of 120 km over one of 960 km (1.42)", shores[0] / shores[1], 1.15, 1.7),
        ("shores beyond 55 degrees that ice has shaped, share (0.92)", iced, 0.5, 1.0),
        ("swamps, share of land (0.06-0.1)", on_land(&|i| s.swamp[i]), 0.02, 0.15),
        ("sand in what rivers bring to the sea (0.2)", s.sand_flux, 0.12, 0.32),
        ("share of sand that is not quartz (a third in sandstone)", s.soft_sand, 0.2, 0.45),
        ("river deltas, million km2 (0.85)", (0..s.g.n).map(|i| s.delta[i] * s.g.area[i]).sum::<f32>() / 1e6, 0.3, 2.0),
        ("river stretches", rivers as f32, 500.0, 20000.0),
        ("mantle temperature, C (1350)", mean(|k| k.tp), 1300.0, 1400.0),
        ("heat loss, TW (46)", mean(|k| k.q_total), 34.0, 56.0),
        ("plate speed, mm/yr (40)", mean(|k| k.v_rms), 25.0, 65.0),
        // Reconstructions have 53 to 63 over the last 200 Myr (Zahirovic et al. 2015). Friction that grew with speed made it 88, at 35 mm a year.
        ("length of trenches, thousand km (53-63)", trench / heights.len() as f32 / 1e3, 45.0, 95.0),
        ("closing at trenches, mm/yr (55)", closed / trench, 36.0, 75.0),
        ("continental area (0.41)", mean(|k| k.cont_area), 0.33, 0.50),
        ("crust volume (1.0)", mean(|k| k.crust_vol), 0.75, 1.30),
        ("land (0.29)", mean(|k| k.land), 0.18, 0.45),
        ("temperature, C (14)", mean(|k| k.temp), 9.0, 20.0),
        ("log oxygen (0)", mean(|k| k.o2), -0.6, 0.2),
        ("oxygen first seen, billion years ago (2.4-2.9)", breath, 1.8, 3.1),
        ("carbon from life in rock, million Gt (15)", mean(|k| k.fossil), 5.0, 30.0),
        // Davin & de Noblet-Ducoudre (2010) find -1.0.
        ("grass instead of forest, C (-1.0)", cleared, -2.0, -0.3),
        // Once ran away to -106,000.
        ("most that ground warms or cools a place, C", local, 1.0, 9.0),
        ("seafloor age, Myr (64; single planets 47-102)", mean(|k| k.seafloor_age), 35.0, 115.0),
        ("ridge production, km2/yr (3.4)", mean(|k| k.ridge_rate), 2.0, 5.5),
        ("erosion, m/Myr (50)", mean(|k| k.erosion), 20.0, 90.0),
        ("ocean volume (1.0)", mean(|k| k.water), 0.8, 1.2),
        ("ice cover (0.10)", mean(|k| k.ice), 0.01, 0.2),
        ("rain on land, m/yr (0.8)", mean(|k| k.rain), 0.6, 1.2),
        ("sediment to the sea, Gt/yr (17.8)", mean(|k| k.sed_flux), 9.0, 32.0),
        ("forest, share of land (0.4)", mean(|k| k.forest), 0.2, 0.65),
        ("crust by 3 Ga (0.6-0.8)", old.iter().sum::<f32>() / old.len() as f32, 0.5, 0.95),
        // Rivers once buried thin crust until it stood above the sea.
        ("elevation of thin crust, km (< 0)", thin_z, -4.0, 0.25),
        // Hollows once dotted every continent with lakes and pockets of sea.
        // The oceans must do without the water that plants and soil hold: about 500 and 16,500 km3 today.
        ("water in plants, km3 (500-800)", s.plant_water as f32, 200.0, 1500.0),
        ("water in soil, km3 (16,500)", s.soil_water as f32, 6000.0, 35000.0),
        ("continent under lakes (0.02)", mean(|k| k.lakes), 0.0, 0.05),
        ("continent under sea (0.3)", mean(|k| k.flooded), 0.08, 0.45),
        // Land that the sea had flooded once stayed as shallow for good: 0.039 and 0.056 at the end of two planets.
        ("sea less than 10 m deep, share of the sea (roughly 0.01)", shoal, 0.0, 0.02),
        ("continent under inland sea (< 0.01)", part(&|i| s.sea[i] && s.shelter[i] > 0.65), 0.0, 0.03),
    ]
}

/// The stretched, drowned rims of continents once counted as sea floor. They are far older, and raised its mean age by a third.
#[test]
fn rims_of_continents_are_no_sea_floor() {
    let mut s = Sim::new(Params { level: 3, impact_flux: 0.0, ..Default::default() });
    s.step();
    let old = s.stats.last().unwrap().seafloor_age;
    let floor: Vec<usize> = (0..s.g.n).filter(|&i| s.col[i].sea_floor()).collect();
    assert!(floor.len() > 100, "only {} cells of sea floor", floor.len());
    // A third of the floor becomes the rim of a continent, a billion years old.
    let t = s.t as f32;
    for &i in floor.iter().step_by(3) {
        (s.col[i].hc, s.col[i].t_sea) = (8.0, t - 1000.0);
    }
    s.record();
    let new = s.stats.last().unwrap().seafloor_age;
    assert!((new - old).abs() < 0.3 * old.max(10.0), "the sea floor is {new:.0} Myr old on average, and was {old:.0} before");
}

/// Turning a planet by half a cell changes nothing but where its cells lie. Coasts and islands that change all the same come from the grid
/// alone, and flicker in the replay while plates move over it. World Orogen has a test like this one.
#[test]
fn a_planet_looks_the_same_wherever_its_cells_lie() {
    // Young planets have little land, so this one is made up: continents on two fifths of the globe, rough at every width.
    let made_up = |seed: u32| {
        let mut s = Sim::new(Params { level: 5, seed: seed as u64, impact_flux: 0.0, ..Default::default() });
        let g = s.g.clone();
        let high = |x: V3| fbm(x * 1.7, 5 + seed, 9);
        let mut all: Vec<f32> = g.pos.iter().map(|&x| high(x)).collect();
        all.sort_by(f32::total_cmp);
        let coast = all[g.n * 6 / 10];
        for (&l, c) in s.plates.iter_mut().flat_map(|p| p.loc.iter().zip(&mut p.cols)) {
            let h = high(g.pos[l as usize]) - coast;
            *c = if h > 0.0 { Col { hc: 28.0 + 50.0 * h, lith: 130.0, depl: 0.6, ..Default::default() } } else { Col { ho: 7.0, lith: 80.0, ..Default::default() } };
        }
        // Nor does the mantle lift anything, for it has a grid of its own.
        s.mantle.up.fill(0.0);
        s.mantle.lo.fill(0.0);
        s
    };
    /// Land at points four times as close as cells, on a planet turned by `by` (a rotation vector). `crude` reads the nearest column instead of
    /// a mean of the three around.
    fn land(s: &Sim, fine: &Grid, by: V3, crude: bool) -> Vec<bool> {
        let (mut s, by) = (s.clone(), [by.x as f64, by.y as f64, by.z as f64]);
        // All plates turn as one, so none moves against another.
        s.plates.iter_mut().for_each(|p| p.w = by);
        s.dt = 1.0;
        s.remap();
        s.btype.fill(B_NONE);
        if crude {
            for i in 0..s.g.n {
                let p = &s.plates[s.own[i] as usize];
                if let Some(&c) = p.get(s.g.nearest(p.m.tmul(s.g.pos[i]))) {
                    s.col[i] = c;
                }
            }
        }
        s.isostasy();
        let turn = Quat::from_rotvec(by).mat();
        fine.pos.par_iter().map(|&x| {
            let (id, w) = s.g.bary(turn.mul(x));
            (0..3).map(|k| w[k] * (s.z[id[k] as usize] - s.sea_level)).sum::<f32>() > 0.0
        }).collect()
    }
    let measure = |crude: bool| {
        let all: Vec<[f32; 5]> = [1, 2, 3, 4].into_par_iter().map(|seed| {
            let s = made_up(seed);
            let (dx, fine) = (s.g.dx, Grid::new(s.g.level + 2));
            let views = [v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0), v3(0.0, 0.0, 1.0), v3(-0.6, -0.6, -0.5)].map(|axis| land(&s, &fine, axis * (0.5 * dx / R_EARTH), crude));
            let mut sum = [0f32; 5];
            for (a, b) in [(0, 1), (1, 2), (2, 3), (3, 0)].map(|(a, b)| (&views[a], &views[b])) {
                let mut seen = vec![false; fine.n];
                for i in 0..fine.n {
                    sum[0] += if a[i] != b[i] { fine.area[i] } else { 0.0 };
                    sum[1] += if a[i] { fine.area[i] } else { 0.0 };
                    sum[2] += dx * fine.nb(i).iter().zip(&fine.elen[i]).filter(|e| a[i] && !a[*e.0 as usize]).map(|e| *e.1).sum::<f32>();
                    if !a[i] || seen[i] {
                        continue;
                    }
                    let (mut todo, mut kept) = (vec![i], false);
                    seen[i] = true;
                    while let Some(i) = todo.pop() {
                        kept |= b[i];
                        for &j in fine.nb(i) {
                            if a[j as usize] && !std::mem::replace(&mut seen[j as usize], true) {
                                todo.push(j as usize);
                            }
                        }
                    }
                    sum[3] += 1.0;
                    sum[4] += !kept as u8 as f32;
                }
            }
            sum
        }).collect();
        let [change, land, coast, islands, gone] = std::array::from_fn(|k| all.iter().map(|a| a[k]).sum::<f32>());
        println!("land {:.0}%, {:.1}% of it changes, the coast moves by {:.3} cells, {gone} of {islands} islands go", land / 16.0 / 5.1e6, 100.0 * change / land, change / coast);
        (land / 16.0 / 510e6, change / coast, gone / islands)
    };
    let (land, coast, gone) = measure(false);
    let (_, worse, lost) = measure(true);
    assert!((0.2..0.4).contains(&land), "land on {land:.2} of the globe");
    assert!(coast < 0.1 && gone < 0.2, "turned by half a cell, the coast moves by {coast:.3} cells and {:.0}% of the islands go", 100.0 * gone);
    assert!(worse > 1.5 * coast, "the test does not see a cruder view: {worse:.3} cells and {lost:.2}");
}
