//! Sunlight through the year, and the snow that it melts.
//!
//! The tilt of the axis makes the seasons, and a path that is not quite round makes them stronger in one half of the planet and weaker in the other. Snow falls in
//! the cold months, lies until warmth has melted it, and as long as it lies the ground sends light back. All this holds for any orbit, climate and age.
use super::glaciers::{brightness, melts, snow_share, thaw, FRESH, ICE};
use super::lerp;
use std::sync::LazyLock;

/// Moments of the year that are looked at.
pub(super) const YEAR: usize = 24;
/// Sunlight that arrives above the air, averaged over the planet and the year, W/m^2.
const SUN: f32 = 340.2;
/// Yearly cycle of sunlight at the pole, W/m^2 (North 1975: 0.796 x 340), and the tilt for which that holds, degrees.
const CYCLE: f32 = 271.0;
const TODAY: f32 = 23.44;
/// Snow that hides half of the ground, m of water: grass and stones stick out of a thin cover.
const HIDES: f32 = 0.03;

/// What follows the year at a place, around its mean: how much in step with the northern summer and how much a quarter of a year late, and the same for a second wave, which has its crests at midsummer and at
/// midwinter. The second belongs to the long polar night and to an orbit that is not round: 127,000 years ago it brought half of the light that summers at 65 degrees north had beyond today's.
pub(super) type Year = [f32; 4];
/// How far the crest of a year lies above its mean, and how far that of a plain wave that bends as much there. Around its crest the year goes like that wave.
pub(super) fn crest(y: Year) -> [f32; 2] {
    let plain = y[0].hypot(y[1]);
    if y[2] == 0.0 && y[3] == 0.0 {
        return [plain; 2];
    }
    const N: usize = 12;
    static AT: LazyLock<[[f32; 4]; N]> = LazyLock::new(|| std::array::from_fn(|k| { let x = k as f32 * std::f32::consts::TAU / N as f32; [x.cos(), x.sin(), (2.0 * x).cos(), (2.0 * x).sin()] }));
    let waves = |k: usize| { let a = &AT[k % N]; (y[0] * a[0] + y[1] * a[1], y[2] * a[2] + y[3] * a[3]) };
    let all: [f32; N] = std::array::from_fn(|k| { let (a, b) = waves(k); a + b });
    let at = |k: usize| all[k % N];
    let top = (0..N).max_by(|&a, &b| at(a).total_cmp(&at(b))).unwrap();
    // A parabola through the highest moment and its neighbours.
    let (low, mid, high) = (at(top + N - 1), at(top), at(top + 1));
    let bend = (2.0 * mid - low - high).max(1e-6);
    let (first, second) = waves(top);
    let peak = mid + (high - low).powi(2) / (8.0 * bend);
    [peak, (first + 4.0 * second).max(0.3 * peak)]
}
/// Path of the planet around the Sun and the tilt of its axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    /// Degrees.
    pub tilt: f32,
    /// How much nearer the Sun is at northern midsummer than on average, as a share: -0.016 today, and never beyond 0.06 either way.
    pub near: f32,
}
crate::fields!(Orbit { tilt, near });
impl Default for Orbit {
    /// The average over many ice ages.
    fn default() -> Orbit {
        Orbit { tilt: TODAY, near: 0.0 }
    }
}
impl Orbit {
    #[cfg(test)]
    pub const NOW: Orbit = Orbit { tilt: TODAY, near: -0.016 };
    /// The Earth's orbit so many thousand years from now, before it if negative: the largest terms of Berger's series (1978). From 127,000 years ago until today they give the tilt to 0.03 degrees and the rest to
    /// 0.002. Beyond some million years no one can tell where in its swings the orbit was, only how far they went.
    pub fn at(ka: f64) -> Orbit {
        // Size, turns in arc seconds a year, and start in degrees.
        const TILT: [[f64; 3]; 8] = [[-2462.2214466, 31.609974, 251.9025], [-857.3232075, 32.620504, 280.8325], [-629.3231835, 24.172203, 128.3057], [-414.2804924, 31.983787, 292.7252],
            [-311.7632587, 44.828336, 15.3747], [308.9408604, 30.973257, 263.7951], [-162.5533601, 43.668246, 308.4258], [-116.1077911, 32.246691, 240.0099]];
        const PATH: [[f64; 3]; 8] = [[0.01860798, 4.207205, 28.620089], [0.01627522, 7.346091, 193.788772], [-0.01300660, 17.857263, 308.307024], [0.00988829, 17.220546, 320.199637],
            [-0.00336700, 16.846733, 279.376984], [0.00333077, 5.199079, 87.195000], [-0.00235400, 18.231076, 349.129677], [0.00140015, 26.216758, 128.443387]];
        let turn = |speed: f64, start: f64| (speed / 3600.0 * 1000.0 * ka + start).to_radians();
        let tilt = 23.320556 + TILT.iter().map(|[a, f, d]| a / 3600.0 * turn(*f, *d).cos()).sum::<f64>();
        // The axis turns too, and with it the season in which the Sun is nearest.
        let axis = turn(50.439273, 3.392506);
        let late = PATH.iter().map(|[a, f, d]| a * (turn(*f, *d) + axis).sin()).sum::<f64>();
        Orbit { tilt: tilt as f32, near: -late as f32 }
    }
    /// Yearly mean of sunlight at sine of latitude `y`, W/m^2, for a Sun as bright as today's: the start of a series for any tilt (Nadeau & McGehee 2017).
    pub fn mean(&self, y: f32) -> f32 {
        let two = |x: f32| 0.5 * (3.0 * x * x - 1.0);
        let four = |x: f32| 0.125 * ((35.0 * x * x - 30.0) * x * x + 3.0);
        let c = self.tilt.to_radians().cos();
        SUN * (1.0 - 5.0 / 8.0 * two(c) * two(y) - 9.0 / 64.0 * four(c) * four(y))
    }
    /// Its yearly cycle, in step with the northern summer.
    pub fn cycle(&self, y: f32) -> f32 {
        CYCLE * y * self.tilt.to_radians().sin() / TODAY.to_radians().sin() + 2.0 * self.near * self.mean(y)
    }
    /// The second wave of its year, with crests at midsummer and midwinter: fitted to `light`, from which it is 2 W/m^2 off.
    pub fn twice(&self, y: f32) -> f32 {
        let (tilt, x) = (self.tilt.to_radians().sin() / TODAY.to_radians().sin(), y * y);
        ((((594.1 * x - 810.2) * x + 367.3) * x - 20.5) * x - 16.9) * tilt * tilt + 2.0 * self.near * CYCLE * y * tilt
    }
    /// Sunlight at `YEAR` moments from northern midsummer on.
    pub fn light(&self, y: f32) -> [f32; YEAR] {
        let (tilt, cos, near) = (self.tilt.to_radians().sin(), (1.0 - y * y).max(0.0).sqrt(), self.near);
        std::array::from_fn(|k| {
            // Nearer the Sun the planet moves faster, so a stronger summer is shorter and the year as a whole gets no more light.
            let (sin, cos_k) = TURN[k];
            let c = (moment(k) + 2.0 * near * sin + 2.5 * near * near * sin * cos_k).cos();
            let down = tilt * c;
            let flat = (1.0 - down * down).sqrt();
            // Half of the day, as an angle.
            let half = (-y * down / (cos * flat).max(1e-6)).clamp(-1.0, 1.0).acos();
            4.0 * SUN / std::f32::consts::PI * (half * y * down + cos * flat * half.sin()).max(0.0) * ((1.0 + near * c) / (1.0 - near * near)).powi(2)
        })
    }
}
/// Angle travelled since northern midsummer.
fn moment(k: usize) -> f32 {
    (k as f32 + 0.5) * std::f32::consts::TAU / YEAR as f32
}
/// Its sine and cosine.
static TURN: LazyLock<[(f32, f32); YEAR]> = LazyLock::new(|| std::array::from_fn(|k| moment(k).sin_cos()));
static TWICE: LazyLock<[(f32, f32); YEAR]> = LazyLock::new(|| std::array::from_fn(|k| (2.0 * moment(k)).sin_cos()));

/// Snow that a look at the ground from above sees, m of water, and snow that has to melt there until it looks old.
const SKIN: f32 = 0.03;
const AGES: f32 = 0.01;
/// Heat that melts a metre of water's worth of snow in a year, W/m^2 (334 kJ/kg). Freezing gives it back.
pub(super) const FREEZES: f32 = 10.6;
/// Light that bare ground sends back.
const BARE: f32 = 0.2;

/// How much warmer than the mean of the year a moment is.
fn warmth(year: &Year, k: usize) -> f32 {
    let ((sin, cos), (sin2, cos2)) = (TURN[k], TWICE[k]);
    year[0] * cos + year[1] * sin + year[2] * cos2 + year[3] * sin2
}
/// Share of the ground that snow hides through the year, and how much more light it sends back than bare ground, against fresh snow that hides everything, where `falls` m of rain and snow fall evenly in a year with mean `temp` and a cycle of `now` in step with the
/// northern summer and `late` a quarter of a year behind, C.
pub(super) fn snow_cover(temp: f32, year: Year, falls: f32, dust: f32) -> [[f32; YEAR]; 3] {
    snow_where(temp, year, falls, dust, |_, t| thaw(t))
}
/// The same where `thaws` tells how warm above freezing each moment is, see `thaw`.
fn snow_where(temp: f32, year: Year, falls: f32, dust: f32, thaws: impl Fn(usize, f32) -> f32) -> [[f32; YEAR]; 3] {
    let swing = year[0].hypot(year[1]) + year[2].hypot(year[3]);
    if falls <= 0.0 || temp - swing > 12.0 {
        return [[0.0; YEAR]; 3];
    }
    // What falls and what could melt between two moments, m of water, and how much of the old snow still shows through what falls.
    let part = 1.0 / YEAR as f32;
    let steps: [(f32, f32, f32); YEAR] = std::array::from_fn(|k| {
        let t = temp + warmth(&year, k);
        let snow = falls * part * snow_share(t);
        (snow, 365.0 * part * thaws(k, t), if snow > 0.0 { (-snow / SKIN).exp() } else { 1.0 })
    });
    // Start in the warmest month, and look at the second year.
    let warmest = (0..YEAR).max_by(|&a, &b| steps[a].1.total_cmp(&steps[b].1)).unwrap();
    let (mut lies, mut cover, mut tops, mut heat) = (0f32, [0f32; YEAR], [(0f32, 0f32); YEAR], [0f32; YEAR]);
    // Dust in what falls, g per ton, and at the surface.
    let in_snow = dust / falls.max(0.01);
    let (mut dirt, mut fresh, mut lasts) = (in_snow, 1f32, true);
    for k in warmest..warmest + 2 * YEAR {
        let (snow, melt, old) = steps[k % YEAR];
        // Bare ground, or as good as.
        if lies + snow < 1e-6 {
            (lies, cover[k % YEAR], heat[k % YEAR]) = (0.0, 0.0, 0.0);
            if k + 1 == warmest + YEAR {
                lasts = false;
                break;
            }
            lasts &= k < warmest + YEAR;
            continue;
        }
        (dirt, fresh) = (lerp(in_snow, dirt, old), 1.0 - (1.0 - fresh) * old);
        // Look ahead to the middle of the step, since snow darkens fast while it melts.
        let goes = |fresh: f32, dirt: f32| (melt * melts(brightness(fresh, dirt))).min(lies + snow);
        let gone = if melt > 0.0 {
            let half = 0.5 * goes(fresh, dirt);
            goes(fresh * (-half / AGES).exp(), dirt + in_snow * half / SKIN)
        } else {
            0.0
        };
        lies = (lies + snow) - gone;
        // What was in the melted snow stays on top. Water hardly washes it away (Skiles & Painter 2017).
        if gone > 0.0 {
            dirt += in_snow * gone / SKIN;
            fresh *= (-gone / AGES).exp();
        }
        cover[k % YEAR] = lies / (lies + HIDES);
        tops[k % YEAR] = (fresh, dirt);
        heat[k % YEAR] = FREEZES * (snow - gone) / part;
        // Where none is left the next year is like the last.
        if k + 1 == warmest + YEAR && lies <= 0.0 {
            lasts = false;
            break;
        }
        lasts &= k < warmest + YEAR || lies > 0.0;
    }
    // What outlasts a summer has piled up for many years.
    if lasts {
        cover = [1.0; YEAR];
    }
    let light = std::array::from_fn(|k| if cover[k] > 0.0 { (brightness(tops[k].0, tops[k].1) - BARE) / (FRESH - BARE) * cover[k] } else { 0.0 });
    [cover, light, heat]
}
/// How much less light an ice sheet sends back through the year than under fresh snow, as a share of what fresh snow adds to that of bare ground, and the heat that freezing snow gives off and melting takes up, W/m^2.
/// As `snow_cover`, but there is ice below.
pub(super) fn ice_through_the_year(temp: f32, year: Year, falls: f32, dust: f32) -> [[f32; YEAR]; 2] {
    let warm: [f32; YEAR] = std::array::from_fn(|k| thaw(temp + warmth(&year, k)));
    let [cover, light, mut heat] = snow_where(temp, year, falls, dust, |k, _| warm[k]);
    let bare = brightness(0.0, 0.0).min(ICE);
    let dark = std::array::from_fn(|k| (1.0 - light[k] - (1.0 - cover[k]) * (bare - BARE) / (FRESH - BARE)).max(0.0));
    for k in 0..YEAR {
        // What the warmth could melt beyond the snow comes out of the ice.
        let left = 1.0 - cover[k];
        if left > 0.0 {
            heat[k] -= FREEZES * 365.0 * warm[k] * melts(bare) * left;
        }
    }
    [dark, heat]
}
/// Sunlight that falls on what is hidden for a share `cover` of the time: its yearly mean and its `Year`.
pub(super) fn falls_on(light: &[f32; YEAR], cover: &[f32; YEAR]) -> [f32; 5] {
    let mut sum = [0f32; 5];
    for (k, (l, c)) in light.iter().zip(cover).enumerate() {
        let ((sin, cos), (sin2, cos2)) = (TURN[k], TWICE[k]);
        let x = l * c / YEAR as f32;
        sum = [sum[0] + x, sum[1] + 2.0 * x * cos, sum[2] + 2.0 * x * sin, sum[3] + 2.0 * x * cos2, sum[4] + 2.0 * x * sin2];
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planet::glaciers::{balance, degree_days};
    const ORBITS: [Orbit; 4] = [Orbit { tilt: 23.44, near: 0.0 }, Orbit { tilt: 22.2, near: -0.045 }, Orbit { tilt: 24.4, near: 0.045 }, Orbit { tilt: 23.44, near: -0.016 }];

    /// The light of the year moment by moment and the two short formulas for its mean and its cycle must say the same.
    #[test]
    fn sunlight_through_the_year_adds_up() {
        for o in ORBITS {
            let (mut all, mut planet, mut miss) = (0.0, 0.0, 0.0);
            for k in 0..40 {
                let y = (k as f32 + 0.5) / 20.0 - 1.0;
                let [mean, now, late, twice, behind] = falls_on(&o.light(y), &[1.0; YEAR]);
                assert!((mean - o.mean(y)).abs() < 7.5, "{o:?} at {y:.2}: {mean:.1} and {:.1} W/m^2 over the year", o.mean(y));
                assert!((now - o.cycle(y)).abs() < 16.0 && late.abs() < 1.0, "{o:?} at {y:.2}: a cycle of {now:.1} and {:.1} W/m^2", o.cycle(y));
                assert!((twice - o.twice(y)).abs() < 8.0 && behind.abs() < 1.0, "{o:?} at {y:.2}: a second wave of {twice:.1} and {:.1} W/m^2", o.twice(y));
                (all, planet, miss) = (all + mean / 40.0, planet + o.mean(y) / 40.0, miss + (mean - o.mean(y)).powi(2) / 40.0);
            }
            // A shorter series, which gives the poles too much, misses by 5 to 6.
            assert!(miss.sqrt() < 2.5, "{o:?}: the two differ by {:.1} W/m^2 (RMS)", miss.sqrt());
            // Neither the tilt nor the time of the nearest Sun changes what the planet gets.
            assert!((all - 340.2).abs() < 1.0 && (planet - 340.2).abs() < 0.2, "{o:?}: the planet gets {all:.1} or {planet:.1} W/m^2");
        }
        // Midsummer at 65 degrees north: 480 W/m^2 today and some 440 when an ice age began 116,000 years ago (from memory).
        let summer = |o: &Orbit| o.light(65f32.to_radians().sin())[0];
        let (now, then) = (summer(&ORBITS[3]), summer(&Orbit { tilt: 22.5, near: -0.041 }));
        assert!((470.0..490.0).contains(&now) && (425.0..455.0).contains(&then), "{now:.0} and {then:.0} W/m^2");
    }
    /// Snow lies longer where more of it falls. It never lies in the tropics and always on the ice sheets.
    #[test]
    fn snow_lies_until_warmth_has_melted_it() {
        // Half a centimetre of water makes some 2 cm of snow, enough to count as a day with snow.
        let months = |temp: f32, swing: f32, falls: f32| snow_cover(temp, [swing, 0.3 * swing, 0.0, 0.0], falls, 0.0)[0].iter().filter(|&&c| c > 0.005 / (0.005 + HIDES)).count() as f32 / 2.0;
        let (siberia, quebec, moscow) = (months(-9.0, 27.0, 0.3), months(-4.0, 17.0, 0.9), months(4.0, 14.0, 0.7));
        eprintln!("snow lies for {siberia:.1} months in Siberia, {quebec:.1} in Quebec and {moscow:.1} in Moscow");
        assert!((5.5..8.5).contains(&siberia) && (5.5..8.5).contains(&quebec) && (3.0..6.0).contains(&moscow));
        assert_eq!((months(26.0, 2.0, 2.0), months(-40.0, 15.0, 0.1)), (0.0, 12.0));
        for (temp, swing) in [(-9.0, 27.0), (-4.0, 17.0), (4.0, 14.0), (-14.0, 15.0)] {
            assert!(months(temp, swing, 1.2) > months(temp, swing, 0.3) + 0.3, "more snow at {temp} C lies no longer");
        }
        // It outlasts the summer just where glaciers find that more falls in a year than melts.
        for (temp, swing, dirt) in [(-9.0, 14.0, 0.0), (-14.0, 17.0, 0.0), (-4.0, 10.0, 0.0), (-9.0, 14.0, 30.0), (-14.0, 17.0, 300.0), (-4.0, 10.0, 300.0)] {
            // Dust, g per ton of snow, makes more of it melt.
            let days = degree_days(temp, swing);
            let melts = (1..1000).map(|k| 0.01 * k as f32).find(|&falls| balance(falls, days, dirt) > 0.0).unwrap();
            let share = TURN.iter().map(|(_, cos)| snow_share(temp + swing * cos)).sum::<f32>() / YEAR as f32;
            let least = |falls: f32| snow_cover(temp, [swing, 0.0, 0.0, 0.0], falls / share, dirt * falls / share)[0].iter().fold(1f32, |a, &b| a.min(b));
            let first = (50..200).map(|k| 0.01 * k as f32).find(|k| least(k * melts) > 0.0).unwrap_or(f32::NAN);
            eprintln!("{melts:.2} m of snow with {dirt} g of dust per ton can melt in a year of {temp} +- {swing} C, by the seasons {:.2}", first * melts);
            assert!(least(0.8 * melts) == 0.0 && least(1.25 * melts) > 0.0, "{melts:.2} m of snow can melt in a year of {temp} +- {swing} C");
        }
        // High in the San Juan Mountains of Colorado the top 3 cm of the last snow held 0.83 to 4.8 g of dust per kg. That made it go 24 to 49 days sooner (Skiles et al. 2015).
        // Here so much rain and snow falls that some 0.9 m of water lie there as snow, and the mean of 21 places smooths out the steps of the year.
        let days = |on_snow: f32| (0..21).map(|k| {
            let temp = -2.0 + 0.1 * k as f32;
            let share = TURN.iter().map(|(_, cos)| snow_share(temp + 10.0 * cos)).sum::<f32>() / YEAR as f32;
            365.0 / YEAR as f32 / 21.0 * snow_cover(temp, [10.0, 0.0, 0.0, 0.0], 2.2, on_snow / share)[0].iter().filter(|&&c| c > 0.0).count() as f32
        }).sum::<f32>();
        let sooner = [25.0, 144.0].map(|x| days(0.0) - days(x));
        eprintln!("snow lies {:.0} days in Colorado if it is clean, {:.0} less with 0.8 g of dust per kg at the end and {:.0} with 4.8", days(0.0), sooner[0], sooner[1]);
        assert!((12.0..36.0).contains(&sooner[0]) && (25.0..60.0).contains(&sooner[1]), "dust makes snow go {sooner:.0?} days sooner");
        // What melts takes up as much heat as it gave off when it froze: 334 kJ/kg, so 0.5 m of water take 5.3 W/m^2 over a year, and far more in the few weeks of spring.
        let heat = snow_cover(-4.0, [17.0, 0.0, 0.0, 0.0], 0.6, 0.0)[2];
        let (gives, takes) = (heat.iter().map(|x| x.max(0.0)).sum::<f32>() / YEAR as f32, heat.iter().map(|x| x.min(0.0)).sum::<f32>() / YEAR as f32);
        let most = heat.iter().copied().fold(0.0, f32::min);
        eprintln!("snow gives off {gives:.2} W/m2 over the year as it freezes and takes up {takes:.2} as it melts, {most:.0} at most");
        assert!((gives + takes).abs() < 0.02 && (2.0..6.4).contains(&gives) && (-80.0..-15.0).contains(&most));
        // Snow that lasts has piled up and hides everything, even where little falls.
        assert_eq!(snow_cover(-40.0, [15.0, 0.0, 0.0, 0.0], 0.1, 0.0)[0], [1.0; YEAR]);
        // South of the equator the same comes half a year later.
        let (north, south) = (snow_cover(-4.0, [17.0, 5.0, 0.0, 0.0], 0.5, 1.0)[1], snow_cover(-4.0, [-17.0, -5.0, 0.0, 0.0], 0.5, 1.0)[1]);
        assert!((0..YEAR).all(|k| (north[k] - south[(k + YEAR / 2) % YEAR]).abs() < 1e-3));
    }
}
