//! What snow and ice need: cold enough for snow to fall, warmth that melts it, and frost that splits rock. How ice spreads is in sheets.rs.
use super::*;

/// Melt per degree-day, m of water: 3 mm for snow, 8 mm for ice (Huybrechts et al. 1991).
pub(super) const MELT_SNOW: f32 = 0.003;
const MELT_ICE: f32 = 0.008;
/// Ice yields at 0.5-1 bar; 0.55 bar over its weight gives this height, km.
pub(super) const YIELD: f32 = 0.0061;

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
