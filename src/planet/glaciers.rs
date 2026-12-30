//! What snow and ice need: cold enough for snow to fall, warmth that melts it, and frost that splits rock. How ice spreads is in sheets.rs.
use super::*;

/// Melt per degree-day, m of water: 3 mm for snow, 8 mm for ice (Huybrechts et al. 1991).
pub(super) const MELT_SNOW: f32 = 0.003;
const MELT_ICE: f32 = 0.008;
/// Share of sunlight that fresh snow, clean snow that melts, and ice send back.
pub(super) const FRESH: f32 = 0.82;
const OLD: f32 = 0.65;
const ICE: f32 = 0.40;
/// Sunlight that snow sends back where a share `fresh` of it is new, with `dust` in it, g per ton. Snow darkens as its grains grow, and dust shows more among large ones: a kilogram per ton takes 15 to 25% from new
/// snow, and leaves old snow less than 0.4 (Willeit & Ganopolski 2018). Several kilograms leave 0.3 (Skiles & Painter 2017).
pub(super) fn brightness(fresh: f32, dust: f32) -> f32 {
    (lerp(OLD, FRESH, fresh) - lerp(0.065, 0.038, fresh) * (dust / 15.0).ln_1p()).max(0.2)
}
/// Melt per degree-day of snow or ice that sends back so much light, m of water. What it takes in instead melts more of it: the two rates above differ as snow and ice do.
pub(super) fn melts(bright: f32) -> f32 {
    MELT_SNOW + (MELT_ICE - MELT_SNOW) * ((OLD - bright) / (OLD - ICE)).max(0.0)
}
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

/// Ice gained in a year where `snow` m falls, or lost there if negative, with so many g of dust per ton. Dust makes clean snow melt faster by as much as it does on average in seven climates
/// where the seasons are followed (`orbit::snow_cover`).
pub(super) fn balance(snow: f32, degree_days: f32, dust: f32) -> f32 {
    let rate = MELT_SNOW * (1.0 + 0.4 * (dust / 1.6).ln_1p());
    let spare = degree_days - snow / rate;
    if spare < 0.0 { -spare * rate } else { -spare * MELT_ICE }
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
        let net = |mean: f32, lat: f32, land: f32, snow: f32| balance(snow, degree_days(mean, winds::swing(lat.to_radians().sin(), land)), 0.0);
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
