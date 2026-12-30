//! Glaciers. Snow that outlasts the summer turns to ice, flows downhill and either melts lower down,
//! where it feeds rivers and lakes, or breaks off into the sea. Ice sheets settle within a tenth of
//! a time step, so each step finds the balanced state.
use super::rivers::*;
use super::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Melt per degree-day, m of water: 3 mm for snow, 8 mm for ice (Huybrechts et al. 1991).
pub(super) const MELT_SNOW: f32 = 0.003;
const MELT_ICE: f32 = 0.008;
/// Ice yields at 0.5-1 bar; 0.55 bar over its weight gives this height, km.
pub(super) const YIELD: f32 = 0.0061;

#[derive(Default)]
pub struct Glaciers {
    /// Ice leaving each land cell, km^3 of water per year.
    pub flow: Vec<f32>,
    /// Ice melting in each cell beyond the snow that fell there, m of water per year.
    pub melt: Vec<f32>,
    /// Mean thickness, km.
    pub thick: Vec<f32>,
    /// Snow turned to ice, and ice lost to melting and to the sea, km^3 of water per year.
    pub gained: f64,
    pub melted: f64,
    pub calved: f64,
}

/// Share of precipitation falling as snow at a season's mean temperature.
pub(super) fn snow_share(temp: f32) -> f32 {
    1.0 - smooth(-5.0, 7.0, temp)
}

/// Degree-days above freezing in a year with mean `temp` and warmest month `swing` above it. Days
/// scatter around the season with a standard deviation near 5 C (Reeh 1991).
pub(super) fn degree_days(temp: f32, swing: f32) -> f32 {
    const N: usize = 6;
    static SUN: LazyLock<[f32; N]> = LazyLock::new(half_year);
    let day = |c: &f32| {
        let x = (temp + swing * c) / 2.88;
        2.88 * if x > 20.0 { x } else { x.exp().ln_1p() }
    };
    365.0 / N as f32 * SUN.iter().map(day).sum::<f32>()
}

/// Ice gained in a year where `snow` m falls, or lost there if negative.
pub(super) fn balance(snow: f32, degree_days: f32) -> f32 {
    let spare = degree_days - snow / MELT_SNOW;
    if spare < 0.0 { -spare * MELT_SNOW } else { -spare * MELT_ICE }
}

/// Share of the year in which the ground is between -8 and -3 C. Ice then grows in cracks and splits the rock
/// (Anderson 1998); warmer it does not form, colder no water reaches it.
pub(super) fn frost(temp: f32, swing: f32) -> f32 {
    const N: usize = 12;
    static SUN: LazyLock<[f32; N]> = LazyLock::new(half_year);
    // Days scatter around the season, so the window has soft edges.
    SUN.iter().map(|c| temp + swing * c).map(|t| smooth(-11.0, -5.0, t) * (1.0 - smooth(-6.0, 0.0, t))).sum::<f32>() / N as f32
}

impl Glaciers {
    /// `balance` in m/yr. Ice follows the same paths as water and takes its share of it: `v.pass`.
    pub fn new(g: &Grid, v: &Rivers, balance: &[f32]) -> Glaciers {
        let n = g.n;
        let mut gl = Glaciers { flow: vec![0.0; n], melt: vec![0.0; n], thick: vec![0.0; n], ..Default::default() };
        let mut into = vec![0f32; n];
        let mut share = vec![0f32; n];
        for &iu in v.order.iter().rev() {
            let i = iu as usize;
            let a = 1e-3 * g.area[i];
            let net = balance[i] * a;
            let have = into[i] + net.max(0.0);
            if have <= 0.0 {
                continue;
            }
            let on = v.out[i].iter().any(|o| o.share > 0.0 && o.to != NONE);
            let out = if on { (into[i] + net).clamp(0.0, v.pass[i]) } else { 0.0 };
            share[i] = if net > 1e-3 * a { 1.0 } else { sat(into[i] / (-net).max(1e-3 * a)) };
            gl.flow[i] = out;
            gl.melt[i] = (have - out) / a;
            gl.gained += net.max(0.0) as f64;
            gl.melted += (have - out) as f64;
            for o in v.out[i].iter().filter(|o| o.share > 0.0 && o.to != NONE) {
                let x = out * o.share;
                into[o.to as usize] += x;
                if v.sea[o.to as usize] {
                    gl.calved += x as f64;
                }
            }
        }
        // A plastic sheet thickens with the square root of the distance from its edge (Nye 1951);
        // on a steep bed it slides off sooner.
        let mut inward = vec![f32::MAX; n];
        let mut heap = BinaryHeap::new();
        for &iu in &v.order {
            let i = iu as usize;
            if share[i] > 0.0 && (share[i] < 1.0 || g.nb(i).iter().any(|&j| share[j as usize] <= 0.0)) {
                inward[i] = 0.5 * g.dx * share[i];
                heap.push(Reverse((inward[i].to_bits(), iu)));
            }
        }
        while let Some(Reverse((d, iu))) = heap.pop() {
            let i = iu as usize;
            if f32::from_bits(d) > inward[i] {
                continue;
            }
            for (k, &j) in g.nb(i).iter().enumerate() {
                let (ju, l) = (j as usize, inward[i] + g.dist[i][k]);
                if share[ju] > 0.0 && l < inward[ju] {
                    inward[ju] = l;
                    heap.push(Reverse((l.to_bits(), j)));
                }
            }
        }
        for &iu in &v.order {
            let i = iu as usize;
            if share[i] > 0.0 {
                let o = &v.out[i][0];
                let slope = if o.to == NONE { 0.0 } else { (v.fill[i] - v.fill[o.to as usize]) / o.dist };
                gl.thick[i] = share[i] * (2.0 * YIELD * inward[i].min(2000.0)).sqrt().min(YIELD / slope.max(1e-6));
            }
        }
        gl
    }

    /// Rock ground off, km/Myr. It grows with sliding speed: about 0.1 mm/yr at 100 m/yr. Ice frozen
    /// to its bed hardly slides.
    pub fn grind(&self, i: usize, area: f32, temp: f32) -> f32 {
        if self.thick[i] < 0.01 {
            return 0.0;
        }
        let speed = self.flow[i] / (self.thick[i].max(0.1) * area.sqrt());
        speed.min(1.0) * smooth(-45.0, -8.0, temp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn below(z: &[f32]) -> Vec<bool> {
        z.iter().map(|&z| z <= 0.0).collect()
    }

    /// Ice sheets once covered any land averaging below -4 C and locked away a tenth of the ocean.
    #[test]
    fn ice_needs_cold_summers_and_snow() {
        let net = |mean: f32, lat: f32, land: f32, snow: f32| balance(snow, degree_days(mean, winds::swing(lat.to_radians().sin(), land)));
        assert!(net(-10.0, 65.0, 0.9, 0.4) < -1.0, "Siberia's summers melt its snow");
        assert!(net(-22.0, 72.0, 0.4, 0.3) > 0.1, "Greenland's interior keeps it");
        assert!(net(-40.0, 80.0, 0.9, 0.0) <= 0.0, "no snowfall, no ice");
    }

    #[test]
    fn frost_splits_rock_where_winters_are_cold_but_not_polar() {
        let (tropics, alps, siberia, pole) = (frost(25.0, 3.0), frost(-3.0, 9.0), frost(-9.0, 26.0), frost(-40.0, 15.0));
        assert!(tropics < 0.01 && pole < 0.01 && alps > 2.0 * siberia && siberia > 0.05, "{tropics} {alps} {siberia} {pole}");
    }

    /// Glaciers used to sit where they formed, and their snow ran off as if it were rain.
    #[test]
    fn ice_flows_out_melts_and_returns_all_its_water() {
        let g = Grid::new(5);
        let n = g.n;
        let c = V3::from_lat_lon(70.0, 0.0);
        let far: Vec<f32> = g.pos.iter().map(|p| p.dot(c).clamp(-1.0, 1.0).acos() * R_EARTH).collect();
        let z: Vec<f32> = far.iter().map(|&x| if x < 2400.0 { 1.0 - x * 3e-4 } else { -2.0 }).collect();
        let run = vec![0.3; n];
        let v = Rivers::new(&g, &z, &vec![Valley::default(); n], &below(&z), 0.0, &run, &vec![0.0; n], &vec![0.0; n]);
        let sheet = |melt: f32| Glaciers::new(&g, &v, &far.iter().map(|&x| if x < 1200.0 { 0.3 } else { -melt }).collect::<Vec<_>>());
        for melt in [0.5, 8.0, 0.0] {
            let gl = sheet(melt);
            assert!(gl.gained > 0.0);
            assert!(((gl.melted + gl.calved) / gl.gained - 1.0).abs() < 1e-4, "gained {}, lost {} + {}", gl.gained, gl.melted, gl.calved);
            assert!((0..n).all(|i| gl.flow[i] <= v.pass[i] && gl.flow[i] >= 0.0), "more ice than water passes");
            let edge = (0..n).filter(|&i| gl.thick[i] > 0.05).map(|i| far[i]).fold(0.0, f32::max);
            let top = gl.thick.iter().fold(0f32, |a, &b| a.max(b));
            let theory = (2.0 * YIELD * edge).sqrt();
            assert!((top / theory - 1.0).abs() < 0.1, "{top} km thick, theory says {theory}");
            match melt {
                0.5 => assert!((1300.0..2100.0).contains(&edge) && gl.calved == 0.0, "the ice should reach past its snowfield: {edge}"),
                8.0 => assert!(edge < 1550.0 && gl.calved == 0.0, "hot lowlands should stop it: {edge}"),
                _ => assert!(gl.melted < 0.01 * gl.gained, "with nothing to melt it, all must reach the sea"),
            }
        }
    }
}
