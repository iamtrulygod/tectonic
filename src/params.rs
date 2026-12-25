//! User-adjustable inputs. Defaults describe Earth.

#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    pub seed: u64,
    /// Geodesic grid level: 5 = 10k cells (~240 km), 6 = 41k (~120 km), 7 = 164k (~60 km).
    pub level: u32,
    /// Run the last 100 Myr on cells half as wide and with steps half as long, see `planet::finer`.
    pub finish: bool,
    /// Start time in Myr relative to the present (negative = past).
    pub t_start: f32,
    /// Longest time step, Myr. Fast plates shorten it further.
    pub dt_max: f32,
    /// Initial mantle potential temperature, degC.
    pub tp0: f32,
    /// Multiplies bulk-silicate-Earth radiogenic heating.
    pub radiogenic: f32,
    /// Initial surface water in present-day ocean volumes.
    pub water0: f32,
    /// Felsic crust present at the start, as a fraction of today's volume.
    pub crust0: f32,
    /// Multiplies slab pull.
    pub slab_pull: f32,
    /// Multiplies asthenospheric viscosity (basal drag).
    pub viscosity: f32,
    /// Multiplies lithospheric strength against rifting.
    pub strength: f32,
    /// Multiplies bedrock erodibility.
    pub erosion: f32,
    /// Multiplies the impact flux. 0 disables random impacts.
    pub impact_flux: f32,
    /// Include Earth's dated large impacts.
    pub known_impacts: bool,
    /// Multiplies plume volcanism.
    pub plumes: f32,
    /// Multiplies CO2 outgassing.
    pub outgassing: f32,
    /// Multiplies solar luminosity.
    pub solar: f32,
    /// How fully life covers the land, 0 (never) to 1.
    pub life: f32,
}
crate::fields!(Params {
    seed, level, finish, t_start, dt_max, tp0, radiogenic, water0, crust0, slab_pull, viscosity, strength, erosion, impact_flux, known_impacts, plumes,
    outgassing, solar, life,
});

impl Default for Params {
    fn default() -> Self {
        Params {
            seed: 1,
            level: 6,
            // Most tests look at one process on one grid. Those of the finer finish switch it on.
            finish: !cfg!(test),
            t_start: -4000.0,
            dt_max: 1.0,
            tp0: 1570.0,
            radiogenic: 1.0,
            water0: 1.26,
            crust0: 0.12,
            slab_pull: 1.0,
            viscosity: 1.0,
            strength: 1.0,
            erosion: 1.0,
            impact_flux: 1.0,
            known_impacts: true,
            plumes: 1.0,
            outgassing: 1.0,
            solar: 1.0,
            life: 1.0,
        }
    }
}

/// Present-day ocean volume, km^3.
pub const OCEAN_KM3: f64 = 1.335e9;
/// Present-day continental crust volume, km^3.
pub const CRUST_KM3: f64 = 7.2e9;
/// Felsic crust thicker than this behaves as continent (does not subduct), km.
pub const CONT: f32 = 15.0;
/// Under deep water, felsic crust thicker than this is no sea floor but the stretched rim of a continent or an island arc, km.
/// It is far older than the sea floor beside it, so it is left out wherever the age of the sea floor is meant.
pub const RIM: f32 = 2.0;
