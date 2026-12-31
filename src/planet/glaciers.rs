//! What snow and ice need: cold enough for snow to fall, warmth that melts it, and frost that splits rock. How ice spreads is in sheets.rs.
use super::*;

/// Melt per degree-day, m of water: 3 mm for snow (Huybrechts et al. 1991) and 7 for ice. With their 8 mm the ice of west Greenland lost half a metre a year more than stakes there tell, see
/// `ice_melts_as_the_land_beside_it_is_warm`. Light counted by itself does no better there.
pub(super) const MELT_SNOW: f32 = 0.003;
const MELT_ICE: f32 = 0.007;
/// Share of sunlight that fresh snow, clean snow that melts, and ice send back.
pub(super) const FRESH: f32 = 0.82;
const OLD: f32 = 0.65;
pub(super) const ICE: f32 = 0.40;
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

/// Mean warmth above freezing where the season has `temp`, C. Days scatter around it by 2 to 3.5 C (standard deviation) in summer near melting ice (Krebs-Kanzow et al. 2018).
/// The 5 C of Reeh (1991), which is that of the whole year, were used here once. Snow lines then lay 230 m too high on average and 400 m in the Arctic, and Baffin Island could not keep the ice that it has.
/// Scatter that follows the seasons does no better on the snow lines of fifteen glaciers.
pub(super) fn thaw(temp: f32) -> f32 {
    // Mean warmth above freezing follows a softened corner of this width.
    const WIDE: f32 = 0.576 * 2.75;
    let x = temp / WIDE;
    WIDE * if x > 20.0 { x } else if x < -12.0 { 0.0 } else { x.exp().ln_1p() }
}
/// Degree-days above freezing in a year with mean `temp` and warmest month `swing` above it.
pub(super) fn degree_days(temp: f32, swing: f32) -> f32 {
    const N: usize = 6;
    static SUN: LazyLock<[f32; N]> = LazyLock::new(half_year);
    365.0 / N as f32 * SUN.iter().map(|c| thaw(temp + swing * c)).sum::<f32>()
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

    /// Stakes on the ice of west Greenland at 67 N, 1990 to 2010: height, km, and what the ice gains in a year, m of water (van de Wal et al. 2012). At Kangerlussuaq beside it, at 50 m, the year averages -5.7 C and July
    /// 10.7 (from memory), and 0.35 m fall (from memory). The model once took the warmth above the ice itself, which melting holds near freezing, and Greenland lost hardly any water.
    #[test]
    fn ice_melts_as_the_land_beside_it_is_warm() {
        const STAKES: [(f32, f32); 8] = [(0.383, -4.22), (0.49, -3.65), (0.71, -3.10), (1.01, -1.58), (1.11, -1.45), (1.26, -0.64), (1.52, -0.03), (1.85, 0.27)];
        let off: Vec<f32> = STAKES.iter().map(|&(high, really)| {
            let temp = -5.7 - 6.0 * (high - 0.05);
            // Rain and snow fall alike in all seasons.
            let snow = 0.35 * (0..24).map(|k| snow_share(temp + 16.4 * ((k as f32 + 0.5) * std::f32::consts::PI / 24.0).cos())).sum::<f32>() / 24.0;
            let ours = balance(snow, degree_days(temp, 16.4), 0.0);
            eprintln!("at {high} km the ice gains {ours:+.2} m of water a year, really {really:+.2}");
            ours - really
        }).collect();
        let (mean, rms) = (off.iter().sum::<f32>() / 8.0, (off.iter().map(|x| x * x).sum::<f32>() / 8.0).sqrt());
        eprintln!("SCORE melt in west Greenland misses by {rms:.2} m of water a year (RMS), {mean:+.2} on average");
        assert!(mean.abs() < 0.3 && rms < 0.4, "ice in west Greenland gains {mean} m of water a year too much, {rms} RMS");
    }
    /// Ice sheets once covered any land averaging below -4 C and locked away a tenth of the ocean.
    #[test]
    fn ice_needs_cold_summers_and_snow() {
        let net = |mean: f32, lat: f32, land: f32, snow: f32| balance(snow, degree_days(mean, winds::swing(lat.to_radians().sin(), land)), 0.0);
        assert!(net(-10.0, 65.0, 0.9, 0.4) < -1.0, "Siberia's summers melt its snow");
        assert!(net(-22.0, 72.0, 0.4, 0.3) > 0.1, "Greenland's interior keeps it");
        assert!(net(-40.0, 80.0, 0.9, 0.0) <= 0.0, "no snowfall, no ice");
    }

    /// How high the snow line lies by this rule in the climates of real places, and how high it does on glaciers near by, km. Place, height of its station, yearly mean, what the warmest month adds (normals of
    /// 1961-1990, from memory), rain and snow on the glacier (roughly), snow line. The heights are those of Devon (mean of 1961-2003, Koerner 2005), Gulkana and Broegger (WGMS) and Hintereisferner
    /// (Braithwaite 2015); the others are from memory.
    #[test]
    fn snow_lasts_above_its_real_heights() {
        let mut miss = vec![];
        for (place, high, temp, swing, falls, real) in [("Devon Island", 0.07, -16.4, 20.7, 0.25, 1.10), ("Axel Heiberg", 0.01, -19.7, 25.4, 0.30, 0.97), ("Baffin", 0.03, -12.8, 17.2, 0.45, 0.95),
            ("Svalbard", 0.03, -6.7, 12.6, 0.6, 0.30), ("Lyngen", 0.1, 2.5, 9.3, 1.6, 1.0), ("Svartisen", 0.01, 4.6, 8.2, 2.8, 1.16), ("Alfotbreen", 0.04, 7.6, 6.9, 3.8, 1.2), ("Storglaciaren", 0.45, -1.7, 13.7, 1.5, 1.46),
            ("Hofsjokull", 0.05, 4.3, 6.5, 2.0, 1.27), ("Hintereisferner", 0.58, 8.5, 9.7, 1.4, 2.92), ("Gulkana", 0.48, -2.8, 15.2, 1.7, 1.77), ("Tuyuksu", 0.85, 9.2, 14.2, 1.0, 3.8),
            ("West Greenland", 0.05, -5.7, 16.4, 0.35, 1.5), ("Patagonia", 0.04, 6.0, 4.5, 4.0, 1.1), ("Antisana", 2.8, 13.5, 0.3, 1.1, 5.05)] {
            let snow = |t: f32| falls / 12.0 * (0..12).map(|k| snow_share(t + swing * ((k as f32 + 0.5) / 12.0 * std::f32::consts::TAU).cos())).sum::<f32>();
            let gains = |km: f32| { let t = temp - 6.0 * (km - high); balance(snow(t), degree_days(t, swing), 0.0) };
            let line = (0..700).map(|k| high + 0.01 * k as f32).find(|&km| gains(km) > 0.0).unwrap_or(7.0);
            eprintln!("{place}: snow lasts above {line:.2} km, really {real:.2}");
            miss.push(line - real);
        }
        let n = miss.len() as f32;
        let (mean, rms) = (miss.iter().sum::<f32>() / n, (miss.iter().map(|x| x * x).sum::<f32>() / n).sqrt());
        eprintln!("SCORE snow lines miss by {rms:.2} km (RMS), {mean:+.2} on average");
        assert!(mean.abs() < 0.12 && rms < 0.32, "snow lines miss by {rms:.2} km (RMS), {mean:+.2} on average");
    }
    #[test]
    fn frost_splits_rock_where_winters_are_cold_but_not_polar() {
        let (tropics, alps, siberia, pole) = (frost(25.0, 3.0), frost(-3.0, 9.0), frost(-9.0, 26.0), frost(-40.0, 15.0));
        assert!(tropics < 0.01 && pole < 0.01 && alps > 2.0 * siberia && siberia > 0.05, "{tropics} {alps} {siberia} {pole}");
    }
}
