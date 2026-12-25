//! Tsunamis and submarine landslides set off by impacts. The water is calm again within days, but the mud they move stays where it
//! lands: Chicxulub sent ~200,000 km^3 into the deep Gulf of Mexico, several times what its ejecta held.
use super::impacts::{impactor_km, Struck};
use super::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Bottom flow that starts to lift mud, m/s, as in Range et al. (2022).
const LIFTS: f32 = 0.2;
/// Mud lifted at twice the threshold stress, kg/m^2/s (literature: 0.01-0.5 g), and how long the strongest flow lasts: a few waves of
/// about half an hour each, s (assumed).
const RATE: f32 = 1e-4;
const LASTS: f32 = 7500.0;
/// Mud that slides off a slope shaken hard, km. Set so that a Chicxulub moves ~200,000 km^3 (Sanford 2015).
const SLIDE: f32 = 0.2;
/// Slopes that fail lie above this depth, km; slides run out below it.
const FOOT: f32 = 2.0;
const G: f32 = 9.81;

#[derive(Clone, Copy, Debug, Default)]
pub struct Tsunami {
    /// Height in open water 1000 km away, m, and how far off the flow still lifts mud from a sea floor 4 km deep, km.
    pub high: f32,
    pub reach: f32,
    /// Mud moved, km^3.
    pub moved: f32,
}

/// Height (km) x distance (km) of the wave in deep water, for an asteroid `size` km wide striking water `deep` km deep (Wunnemann et al.
/// 2010, as given by Rumpf et al. 2017). It opens a hole in the water that is wider than the one in rock.
fn wave(size: f32, deep: f32) -> (f32, f32) {
    let hole = 1.365 * 3f32.cbrt() * (size * 1000.0).powf(0.78) * 20000f32.powf(0.44) * G.powf(-0.22) * 45f32.to_radians().sin().cbrt() / 1000.0;
    ((0.14 * hole).min(deep) * hole / 2.0, hole)
}
/// Flow (m/s) under a wave that is `a` km high in water 4 km deep, once it runs over a floor `h` km deep. It grows in shallow water until
/// it breaks.
fn flow(a: f32, h: f32) -> f32 {
    let a = (a * (4.0 / h).powf(0.25)).min(0.8 * h);
    a * 1000.0 * (G / (h * 1000.0)).sqrt()
}
/// Mud lifted by it, km.
fn scour(u: f32) -> f32 {
    RATE * LASTS * ((u / LIFTS).powi(2) - 1.0).max(0.0) / (RHO[books::SEDIMENT] as f32 * 1000.0) / 1000.0
}
/// Earthquake magnitude that would shake a place as hard from close by, `r` km from a strike of `e` joules (Collins et al. 2005, Eq. 40-41).
fn shaking(e: f32, r: f32) -> f32 {
    let m = 0.67 * e.max(1.0).log10() - 5.87;
    if r < 60.0 { m - 0.0238 * r } else if r < 700.0 { m - 0.0048 * r - 1.1644 } else { m - 1.66 * (r / R_EARTH).log10() - 6.399 }
}

impl Sim {
    /// Lift the mud that a strike's waves and quakes set moving and add it to `load` (Gt per cell, and how much of that is
    /// sand), where it starts to settle from.
    pub(super) fn tsunami(&mut self, hit: &Struck, load: &mut [Vec<f64>; 2]) -> Tsunami {
        let g = self.g.clone();
        let sl = self.sea_level;
        let size = impactor_km(hit.whole);
        let depth = |s: &Sim, i: usize| if s.sea[i] { (sl - s.z[i]).max(0.0) } else { 0.0 };
        // The mean depth of water that the asteroid meets, counting land as none.
        let (_, hole) = wave(size, 1.0);
        let mut near: Vec<usize> = g.disc(hit.x, 0.5 * hole).into_iter().map(|c| c.0 as usize).collect();
        near.push(g.nearest(hit.x) as usize);
        let deep = near.iter().map(|&i| depth(self, i)).sum::<f32>() / near.len() as f32;
        let strong = wave(size, deep).0;

        // Waves go around land, not through it.
        let mut far = vec![f32::MAX; g.n];
        let mut heap = BinaryHeap::new();
        if deep > 0.01 {
            for &i in near.iter().filter(|&&i| self.sea[i]) {
                far[i] = g.pos[i].dot(hit.x).clamp(-1.0, 1.0).acos() * R_EARTH;
                heap.push(Reverse((far[i].to_bits(), i as u32)));
            }
        }
        while let Some(Reverse((d, i))) = heap.pop() {
            let i = i as usize;
            if f32::from_bits(d) > far[i] {
                continue;
            }
            for (k, &j) in g.nb(i).iter().enumerate() {
                let (j, r) = (j as usize, far[i] + g.dist[i][k]);
                if self.sea[j] && r < far[j] {
                    far[j] = r;
                    heap.push(Reverse((r.to_bits(), j as u32)));
                }
            }
        }

        let mut moved = 0f64;
        for i in (0..g.n).filter(|&i| self.sea[i]) {
            let h = depth(self, i).max(0.02);
            let swept = if far[i] < f32::MAX { scour(flow(strong / far[i].max(0.5 * hole), h)) } else { 0.0 };
            let slid = if h < FOOT {
                let r = g.pos[i].dot(hit.x).clamp(-1.0, 1.0).acos() * R_EARTH;
                SLIDE * smooth(4.5, 6.5, shaking(hit.e, r))
            } else {
                0.0
            };
            let have = (self.col[i].sed + self.d[i].sed).max(0.0);
            let take = (swept + slid).min(0.5 * have);
            if take <= 0.0 {
                continue;
            }
            // Count what single precision really took.
            let was = self.d[i].sed;
            self.d[i].sed -= take;
            let gt = (was - self.d[i].sed) as f64 * g.area[i] as f64 * RHO[books::SEDIMENT];
            moved += gt;
            let slides = (slid / (swept + slid)) as f64;
            let kinds = [gt, gt * self.col[i].sand as f64];
            load.iter_mut().zip(kinds).for_each(|(l, gt)| l[i] += gt * (1.0 - slides));
            if slides > 0.0 {
                // A slide runs down to the foot of its slope.
                let mut at = i;
                while depth(self, at) < FOOT {
                    let low = g.nb(at).iter().map(|&j| j as usize).filter(|&j| self.sea[j]).min_by(|&a, &b| self.z[a].total_cmp(&self.z[b]));
                    match low {
                        Some(j) if self.z[j] < self.z[at] => at = j,
                        _ => break,
                    }
                }
                load.iter_mut().zip(kinds).for_each(|(l, gt)| l[at] += gt * slides);
            }
        }
        // Flow falls with distance, so the farthest place it lifts mud follows from the threshold.
        let reach = strong * 1000.0 * (G / 4000.0).sqrt() / LIFTS;
        Tsunami { high: strong, reach: reach.min(std::f32::consts::PI * R_EARTH), moved: (moved / RHO[books::SEDIMENT]) as f32 }
    }

    /// Let the mud in `load` run downhill and settle.
    pub(super) fn resettle(&mut self, [load, grit]: [Vec<f64>; 2]) {
        let g = self.g.clone();
        // Storm waves keep shelves this deep open.
        let free = vec![0.18; g.n];
        let (mut left, mut left_sand): (f64, f64) = (load.iter().sum(), grit.iter().sum());
        let offshore::Settled { drop, sand, .. } = offshore::sort(&g, &self.z, &self.sea, self.sea_level, &offshore::floor(&g, &self.z, &self.sea, self.sea_level), &free, load, grit);
        let mut lay = |s: &mut Sim, i: usize, gt: f64| {
            let km = g.area[i] as f64 * RHO[books::SEDIMENT];
            let was = s.d[i].sed;
            s.d[i].sed += (gt / km) as f32;
            let h = s.d[i].sed - was;
            left -= h as f64 * km;
            left_sand -= sand[i];
            s.d[i].sort(h, (sand[i] / gt) as f32, s.col[i].sand);
        };
        (0..g.n).filter(|&i| drop[i] > 0.0).for_each(|i| lay(self, i, drop[i]));
        // What found no room, and rounding, spreads over the whole sea, or over everything if there is none.
        let wide = |s: &Sim, i: usize| s.sea[i] || s.water <= 0.0;
        let area: f64 = (0..g.n).filter(|&i| wide(self, i)).map(|i| g.area[i] as f64).sum();
        let [rest, sand] = [left, left_sand].map(|gt| (gt / area.max(1.0) / RHO[books::SEDIMENT]) as f32);
        for i in 0..g.n {
            if wide(self, i) {
                self.d[i].sed += rest;
                self.d[i].grit += sand - rest * self.col[i].sand;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Range et al. (2022) find flows over 20 cm/s more than 12,000 km from Chicxulub, which struck 1 km of water, and waves of ~10 m at
    /// far coasts of the Atlantic.
    #[test]
    fn a_chicxulub_tsunami_reaches_across_the_planet() {
        let (strong, _) = wave(impactor_km(180.0), 1.0);
        let at = |r: f32| flow(strong / r, 4.0);
        assert!(at(12000.0) > LIFTS && at(12000.0) < 3.0 * LIFTS, "{} m/s", at(12000.0));
        assert!((5.0..30.0).contains(&(strong / 6000.0 * 1000.0)), "{} m high 6000 km away", strong / 6.0);
        // They find 3.9e19 J in it after four hours, when it is ~2000 km away. A ring one wavelength (two holes) wide holds this:
        let (r, long) = (2.0e6, 2.0 * wave(impactor_km(180.0), 1.0).1 * 1000.0);
        let joules = 0.5 * 1000.0 * G * (strong / 2000.0 * 1000.0).powi(2) * 2.0 * std::f32::consts::PI * r * long;
        assert!((1e19..1.5e20).contains(&joules), "the wave holds {joules:.1e} J");
    }

    /// A gulf like that of Mexico: a wide shelf thick with mud around deep water, struck in the shallows.
    fn gulf(level: u32) -> (Sim, V3) {
        let mut s = Sim::new(Params { level, impact_flux: 0.0, ..Default::default() });
        let mid = V3::from_lat_lon(25.0, -90.0);
        for i in 0..s.g.n {
            let r = s.g.pos[i].dot(mid).clamp(-1.0, 1.0).acos() * R_EARTH;
            s.z[i] = s.sea_level + if r < 700.0 { -3.6 } else if r < 1000.0 { -0.4 - 0.9 * (1000.0 - r) / 300.0 } else if r < 2500.0 { 0.5 } else { -4.0 };
            s.sea[i] = s.z[i] < s.sea_level;
            s.col[i].sed = if s.sea[i] && s.z[i] > s.sea_level - 2.0 { 3.0 } else { 0.4 };
        }
        (s, mid)
    }

    /// Mud that a strike moves has to end up somewhere, and about as much of it as in the real Gulf of Mexico.
    #[test]
    fn a_chicxulub_fills_its_gulf_with_mud_and_loses_none() {
        for level in [5, 6] {
            let (mut s, mid) = gulf(level);
            let (e, _) = mid.east_north();
            let x = (mid + e * (850.0 / R_EARTH)).norm();
            let hit = Struck { x, d: 180.0, whole: 180.0, e: impacts::energy(180.0), force: impacts::energy(180.0), sed: 3.0, moved: 0.0 };
            // Sandy shelves over a muddy deep, so that sand moves from one to the other.
            (0..s.g.n).for_each(|i| s.col[i].sand = if s.z[i] > s.sea_level - 1.0 { 0.6 } else { 0.05 });
            let mut load = [vec![0.0; s.g.n], vec![0.0; s.g.n]];
            let w = s.tsunami(&hit, &mut load);
            assert!((0.8e5..4e5).contains(&w.moved), "level {level} moves {:.0} km3, Sanford (2015) found 200,000", w.moved);
            // Land closes this gulf, so the ocean outside stays calm.
            let outside = (0..s.g.n).filter(|&i| s.g.pos[i].dot(mid).clamp(-1.0, 1.0).acos() * R_EARTH > 2500.0).map(|i| s.d[i].sed.abs()).fold(0.0, f32::max);
            assert!(outside == 0.0, "the wave crossed 1500 km of land and took {outside} km of mud");
            s.resettle(load);
            let net: f64 = (0..s.g.n).map(|i| s.d[i].sed as f64 * s.g.area[i] as f64).sum();
            assert!(net.abs() < 1e-5 * w.moved as f64, "{net:.2} of {:.0} km3 went missing", w.moved);
            assert!(s.sand_due().abs() < 1e-4 * w.moved as f64, "{:.2} of {:.0} km3 turned to sand", s.sand_due(), w.moved);
            let deep: f64 = (0..s.g.n).filter(|&i| s.z[i] < s.sea_level - 3.0 && s.g.pos[i].dot(mid).acos() * R_EARTH < 700.0).map(|i| (s.d[i].sed * s.g.area[i]) as f64).sum();
            assert!(deep > 0.6 * w.moved as f64, "level {level}: only {deep:.0} of {:.0} km3 reached the deep gulf", w.moved);
        }
    }

    #[test]
    fn a_strike_on_dry_land_makes_no_wave() {
        let (mut s, mid) = gulf(4);
        let (e, _) = mid.east_north();
        let x = (mid + e * (1750.0 / R_EARTH)).norm();
        let hit = Struck { x, d: 60.0, whole: 60.0, e: impacts::energy(60.0), force: impacts::energy(60.0), sed: 0.4, moved: 0.0 };
        let w = s.tsunami(&hit, &mut [vec![0.0; s.g.n], vec![0.0; s.g.n]]);
        assert!(w.high == 0.0 && w.reach == 0.0, "{w:?}");
    }
}
