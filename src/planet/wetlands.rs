//! River deltas, swamps, and the peat that swamps bury. Like valleys, most are narrower than a cell, so each cell holds
//! the share of it that they cover.
use super::books::{RHO, SEDIMENT};
use super::rivers::H;
use super::*;
use std::collections::BinaryHeap;

/// How long the sea stands still enough for a delta to grow, years. Today's began 7,000 years ago (from memory), when the ice
/// of the last ice age had melted. The Earth's orbit keeps the sea from resting much longer than that.
const STILL: f64 = 7000.0;
/// Share of a river's mud that stays in its delta where no waves reach it; the rest goes further out. Tuned so that all
/// deltas together cover about 0.85 million km^2 (Edmonds et al. 2020).
const STAYS: f64 = 0.25;
/// Mud that waves carry off from the mouth of a river on an open coast, Gt/yr (assumed). Waves are one of the four things
/// that decide whether a river has a delta (Caldwell et al. 2019).
const WASHED: f64 = 0.05;
/// Seabeds are never flatter than this.
const FLAT: f32 = 2e-4;

/// Share of each cell under river deltas. `flux` is the mud that reached each sea cell during `dt`, Gt, and `waves` how
/// strong they are there, 0..1.
///
/// Mud builds a half-disc out from the coast over a seabed of slope s. Up to a radius R that takes 2/3 s R^3 of it, so the
/// delta's area grows with (mud / s)^(2/3): with more mud and a flatter seabed, as deltas do (Caldwell et al.).
pub(super) fn deltas(g: &Grid, z: &[f32], sea: &[bool], sl: f32, ice: &[f32], waves: &[f32], flux: &[f64], dt: f32) -> Vec<f32> {
    let mut share = vec![0f32; g.n];
    // A river that brings next to nothing builds nothing, and dividing nothing by nothing would build without end.
    for m in (0..g.n).filter(|&i| flux[i] > 1e-3) {
        let load = flux[m] / (dt as f64 * 1e6);
        let kept = STAYS * load / (load + WASHED * waves[m] as f64);
        // Fresh mud is looser than the mean of a whole sediment pile.
        let km3 = load * kept * STILL / (0.7 * RHO[SEDIMENT]);
        let slope = ((sl - z[m]) / (0.5 * g.dx)).max(FLAT) as f64;
        let mut left = (0.5 * std::f64::consts::PI * (1.5 * km3 / slope).powf(2.0 / 3.0)) as f32;
        // Cover low ground and shallow water, nearest first.
        let mut seen = vec![m as u32];
        let mut heap = BinaryHeap::from([H(0.0, m as u32)]);
        while let Some(H(_, i)) = heap.pop() {
            let i = i as usize;
            let take = left.min((0.95 - share[i]).max(0.0) * g.area[i]);
            share[i] += take / g.area[i];
            left -= take;
            if left <= 1.0 {
                break;
            }
            for &j in g.nb(i) {
                let ju = j as usize;
                let low = if sea[ju] { sl - z[ju] < 0.2 } else { z[ju] - sl < 0.05 && ice[ju] < 0.05 };
                if low && !seen.contains(&j) {
                    seen.push(j);
                    heap.push(H((g.pos[ju] - g.pos[m]).len(), j));
                }
            }
        }
    }
    share
}

/// Largest share of a cell that turns to swamp, the rain left over that makes ground half as wet as it can get, m/yr, and
/// the slope that drains half of it. The slope is tuned to bring swamps closer to the 6-10% of the
/// land they cover; they reach about 5%.
const MOST: f32 = 0.5;
const SOAKED: f32 = 0.15;
const DRAINS: f32 = 4e-4;
/// Half of a delta is swamp (assumed).
const DELTA: f32 = 0.5;

/// Share of a cell that is swamp, bog or marsh. Ground stays wet where more rain is left over than its slope can drain:
/// TOPMODEL (Beven & Kirkby 1979), which climate models use for wetlands, boiled down to one cell. `relief` is the depth
/// of the valley that drains it, km, and `summer` the temperature of the warmest month, as frozen ground is no swamp.
/// `sand` is the share of sand in the ground, which lets water sink away.
pub(super) fn swamp(spare: f32, slope: f32, relief: f32, summer: f32, delta: f32, sand: f32) -> f32 {
    let steep = (slope + relief / 100.0) * sand::drains(sand);
    let wet = MOST * spare / (spare + SOAKED) / (1.0 + steep / DRAINS);
    (1.0 - (1.0 - wet) * (1.0 - DELTA * delta)) * smooth(0.0, 6.0, summer)
}

/// Peat becomes coal only where the ground sinks and mud buries it (Nelsen et al. 2016). Coal then makes up about this share of
/// what settles in a swamp (assumed), and holds 1 Gt of carbon per km^3.
const COAL: f64 = 0.02;
/// Carbon buried by swamps, Tmol/yr, where a share `swamp` of `area` km^2 with plant cover `green` gains `mud` km in `dt` Myr.
pub(super) fn coal(area: f32, swamp: f32, green: f32, mud: f32, dt: f32) -> f64 {
    const TMOL: f64 = 1e15 / 12.0 / 1e12; // per Gt of carbon
    (area * swamp * green * mud.max(0.0)) as f64 * COAL * TMOL / (dt as f64 * 1e6)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mud a year (Gt), depth of the sea floor half a cell out (km) and strength of the waves; the delta in thousand km^2.
    fn delta(level: u32, gt: f64, depth: f32, waves: f32) -> f32 {
        let g = Grid::new(level);
        let x: Vec<f32> = g.pos.iter().map(|p| p.x.clamp(-1.0, 1.0).acos() * R_EARTH - 5000.0).collect();
        // The coast is a straight line, with a plain behind it and a floor that falls evenly in front.
        let z: Vec<f32> = x.iter().map(|&x| if x < 0.0 { 0.02 } else { -depth * (x / 60.0).max(0.5) }).collect();
        let sea: Vec<bool> = x.iter().map(|&x| x >= 0.0).collect();
        let m = (0..g.n).filter(|&i| sea[i]).min_by(|&a, &b| x[a].total_cmp(&x[b])).unwrap();
        let mut flux = vec![0.0; g.n];
        flux[m] = gt * 1e6;
        let d = deltas(&g, &z, &sea, 0.0, &vec![0.0; g.n], &vec![waves; g.n], &flux, 1.0);
        assert!(d.iter().all(|&d| (0.0..=0.95001).contains(&d)));
        (0..g.n).map(|i| d[i] * g.area[i]).sum::<f32>() / 1e3
    }

    /// Mud and size of real deltas, rounded and from memory. On average they should come out right; single ones differ by
    /// up to six times, small ones on open coasts most.
    #[test]
    fn rivers_build_deltas_of_about_their_real_size() {
        let mut off = vec![];
        for (name, gt, depth, waves, real) in [
            ("Ganges and Brahmaputra", 1.0, 0.03, 0.5, 100.0),
            ("Mississippi", 0.4, 0.04, 0.5, 29.0),
            ("Mekong", 0.16, 0.02, 0.5, 60.0),
            ("Nile", 0.12, 0.05, 0.5, 22.0),
            ("Rhone", 0.04, 0.05, 0.6, 1.7),
            ("Ebro", 0.02, 0.05, 0.6, 0.33),
        ] {
            let d = delta(6, gt, depth, waves);
            println!("{name}: {d:.1} of {real} thousand km2");
            assert!((real / 4.0..real * 7.0).contains(&d), "{name}: {d} thousand km2 instead of {real}");
            off.push((d / real).ln());
        }
        let off = (off.iter().sum::<f32>() / off.len() as f32).exp();
        assert!((0.5..1.5).contains(&off), "deltas are {off} times as large as real ones");
        assert!(delta(6, 0.1, 0.05, 0.0) > 1.3 * delta(6, 0.1, 0.05, 1.0), "waves carry mud away");
        assert!(delta(6, 0.1, 0.05, 0.5) > 5.0 * delta(6, 0.1, 2.0, 0.5), "deep water swallows a delta");
        let (coarse, fine) = (delta(5, 1.0, 0.03, 0.5), delta(6, 1.0, 0.03, 0.5));
        assert!((0.5..2.0).contains(&(coarse / fine)), "{coarse} on a coarse grid, {fine} on a fine one");
    }

    /// Rain left over (m/yr), slope over 100 km, valley depth (km), warmest month (C); the share of wet ground to expect.
    /// Values are rounded and from memory.
    #[test]
    fn swamps_lie_where_real_ones_do() {
        for (name, spare, slope, relief, summer, lo, hi) in [
            ("Congo basin", 0.4, 1e-4, 0.0, 26.0, 0.15, 0.35),
            ("Amazon lowlands", 1.1, 1e-4, 0.01, 28.0, 0.12, 0.35),
            ("West Siberia", 0.22, 6e-5, 0.0, 17.0, 0.15, 0.45),
            ("Borneo", 1.5, 4e-4, 0.0, 28.0, 0.08, 0.3),
            ("Iowa before drains", 0.25, 3e-4, 0.02, 23.0, 0.03, 0.2),
            ("Appalachians", 0.5, 4e-3, 0.3, 22.0, 0.0, 0.03),
            ("Colorado Plateau", 0.02, 2e-3, 1.2, 25.0, 0.0, 0.002),
            ("Sahara", 0.0, 1e-4, 0.0, 38.0, 0.0, 0.0),
            ("Antarctica", 0.2, 1e-4, 0.0, -15.0, 0.0, 0.0),
        ] {
            let s = swamp(spare, slope, relief, summer, 0.0, sand::USUAL);
            assert!((lo..=hi).contains(&s), "{name}: {s} is wet, not {lo} to {hi}");
        }
        assert!(swamp(0.05, 1e-3, 0.0, 25.0, 0.9, sand::USUAL) > 0.4, "deltas are wet even in dry country");
    }

    #[test]
    fn coal_needs_plants_and_sinking_ground() {
        assert!(coal(1e4, 0.5, 1.0, 0.05, 1.0) > 0.0);
        assert_eq!(coal(1e4, 0.5, 0.0, 0.05, 1.0), 0.0);
        assert_eq!(coal(1e4, 0.5, 1.0, -0.05, 1.0), 0.0);
        assert!((coal(1e4, 0.5, 1.0, 0.05, 1.0) / coal(1e4, 0.5, 1.0, 0.025, 0.5) - 1.0).abs() < 1e-6, "the length of a step should not matter");
    }
}
