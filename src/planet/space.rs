//! Water gained from and lost to space.
//!
//! Most of Earth's water came while the planet formed, before 4 Ga, and is part of the starting ocean.
//! Asteroids, comets and dust have added a little since. More has left: sunlight splits water high in
//! the air and the hydrogen escapes, fastest before there was oxygen, when hydrogen and methane were common.
use super::impacts::{flux, impactor_km};
use super::*;

/// Share of water in an average asteroid, by mass (used by Martin & Livio 2021).
const WET: f64 = 0.10;
/// Dust entering the air today, Gt/Myr: 15,000 t a year (Rojas et al. 2021). Assumed as wet as asteroids.
const DUST: f64 = 0.015;
/// Loss today, km^3/Myr: a layer of 1 m of ocean per billion years (Zahnle et al. 2013).
const ESCAPE_NOW: f64 = 510.0;
/// Loss in air without oxygen. Estimates for all of history run from 0.13 to 2 oceans; this gives
/// about 0.15.
const ESCAPE_ANOXIC: f64 = 1.2e5;

/// Water in the impactor that leaves a crater `d` km wide, km^3.
pub fn carried(d: f32) -> f64 {
    let l = impactor_km(d) as f64;
    // 3 t/m^3 of rock; a tonne of water is a cubic metre.
    3.0 * std::f64::consts::PI / 6.0 * l.powi(3) * WET
}

impl Sim {
    pub(crate) fn space(&mut self) {
        let dt = self.dt as f64;
        let dust = DUST * WET * (flux(self.t as f32) * self.p.impact_flux) as f64 * dt;
        let anoxic = smooth(-2.0, -4.0, self.clim.log_o2) as f64;
        let lost = ((ESCAPE_NOW + (ESCAPE_ANOXIC - ESCAPE_NOW) * anoxic) * dt).min(self.water * 0.5);
        self.water += dust - lost;
        self.from_space += dust;
        self.to_space += lost;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What falls after 4 Ga is a small share of an ocean, and a single giant can still matter.
    #[test]
    fn impactors_bring_water_by_size() {
        let km = |l: f32| carried(impacts::crater_km(l));
        assert!((km(10.0) / 157.0 - 1.0).abs() < 0.02, "a 10 km asteroid holds {} km3", km(10.0));
        let giant = km(500.0) / OCEAN_KM3;
        assert!((0.01..0.02).contains(&giant), "a 500 km one holds {giant} oceans");
    }
}
