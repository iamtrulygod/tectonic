//! Today's Earth, drawn roughly from memory, to compare the climate of real places with what this model makes of the same map.
use super::*;

/// Land in rows of 5 degrees from north to south, as ranges of longitude.
const LAND: [&[(f32, f32)]; 36] = [
    &[],
    &[(-90.0, -65.0), (-60.0, -25.0)],
    &[(-100.0, -65.0), (-65.0, -20.0), (12.0, 25.0), (95.0, 105.0)],
    &[(-125.0, -80.0), (-57.0, -20.0), (55.0, 62.0), (85.0, 115.0), (138.0, 145.0)],
    &[(-162.0, -70.0), (-53.0, -25.0), (15.0, 31.0), (45.0, 180.0)],
    &[(-167.0, -62.0), (-51.0, -38.0), (-22.0, -14.0), (11.0, 180.0)],
    &[(-162.0, -148.0), (-140.0, -94.0), (-78.0, -64.0), (-48.0, -43.0), (5.0, 18.0), (22.0, 163.0)],
    &[(-131.0, -80.0), (-79.0, -57.0), (-8.0, 0.0), (8.0, 14.0), (20.0, 137.0), (156.0, 162.0)],
    &[(-127.0, -56.0), (-5.0, 142.0)],
    &[(-124.0, -62.0), (-1.0, 29.0), (34.0, 50.0), (53.0, 137.0), (141.0, 145.0)],
    &[(-124.0, -73.0), (-9.0, 0.0), (15.0, 18.0), (20.0, 50.0), (53.0, 125.0), (139.0, 142.0)],
    &[(-121.0, -76.0), (-7.0, 11.0), (35.0, 120.0), (126.0, 129.0), (132.0, 140.0)],
    &[(-116.0, -81.0), (-10.0, 48.0), (51.0, 122.0)],
    &[(-111.0, -98.0), (-15.0, 50.0), (52.0, 57.0), (62.0, 120.0)],
    &[(-105.0, -96.0), (-91.0, -87.0), (-77.0, -69.0), (-17.0, 38.0), (41.0, 58.0), (73.0, 86.0), (94.0, 107.0)],
    &[(-97.0, -83.0), (-17.0, 40.0), (43.0, 50.0), (74.0, 80.0), (97.0, 109.0), (120.0, 122.0)],
    &[(-86.0, -83.0), (-76.0, -62.0), (-14.0, 50.0), (76.0, 80.0), (98.0, 100.0), (104.0, 107.0), (122.0, 126.0)],
    &[(-78.0, -51.0), (-9.0, 0.0), (6.0, 48.0), (96.0, 103.0), (114.0, 118.0)],
    &[(-80.0, -49.0), (9.0, 43.0), (99.0, 104.0), (109.0, 118.0), (120.0, 123.0), (131.0, 135.0)],
    &[(-81.0, -35.0), (12.0, 39.0), (103.0, 106.0), (106.0, 114.0), (120.0, 122.0), (135.0, 148.0)],
    &[(-78.0, -36.0), (13.0, 40.0), (142.0, 149.0)],
    &[(-76.0, -39.0), (12.0, 40.0), (47.0, 50.0), (125.0, 136.0), (142.0, 145.0)],
    &[(-70.0, -40.0), (13.0, 35.0), (44.0, 49.0), (119.0, 148.0)],
    &[(-70.0, -47.0), (15.0, 33.0), (44.0, 47.0), (114.0, 152.0)],
    &[(-71.0, -50.0), (17.0, 31.0), (115.0, 153.0)],
    &[(-72.0, -56.0), (18.0, 25.0), (116.0, 120.0), (136.0, 151.0)],
    &[(-73.0, -62.0), (144.0, 148.0), (174.0, 178.0)],
    &[(-74.0, -66.0), (168.0, 172.0)],
    &[(-74.0, -68.0)],
    &[(-71.0, -66.0)],
    &[],
    &[(-65.0, -58.0)],
    &[(-72.0, -62.0), (45.0, 160.0)],
    &[(-100.0, -62.0), (-20.0, 168.0)],
    &[(-150.0, -60.0), (-28.0, 162.0)],
    &[(-180.0, 180.0)],
];
/// Highlands: south, north, west, east, height in km.
const HIGH: [(f32, f32, f32, f32, f32); 13] = [
    (28.0, 37.0, 78.0, 102.0, 4.6), (37.0, 50.0, 68.0, 100.0, 1.5), (42.0, 52.0, 100.0, 120.0, 1.1), (28.0, 40.0, 44.0, 70.0, 1.2),
    (33.0, 50.0, -116.0, -104.0, 1.8), (17.0, 28.0, -105.0, -99.0, 1.8), (50.0, 62.0, -132.0, -116.0, 1.2), (-32.0, 8.0, -76.0, -66.0, 2.6),
    (-12.0, 12.0, 29.0, 40.0, 1.3), (-32.0, -12.0, 15.0, 31.0, 1.2), (-22.0, -12.0, -52.0, -42.0, 0.8), (55.0, 68.0, 110.0, 160.0, 0.7), (-26.0, -20.0, 125.0, 136.0, 0.5),
];
/// Latitude, longitude, height in km, then yearly mean and the swing from it to the warmest month (C) and rain (m a year). From memory.
pub(super) const PLACES: [(&str, f32, f32, f32, f32, f32, f32); 41] = [
    ("Bergen", 60.4, 5.3, 0.0, 7.7, 6.8, 2.25), ("London", 51.5, 0.0, 0.0, 11.0, 6.7, 0.6), ("Lisbon", 38.7, -9.1, 0.1, 17.5, 6.0, 0.75),
    ("Berlin", 52.5, 13.4, 0.0, 10.0, 9.5, 0.58), ("Moscow", 55.8, 37.6, 0.15, 5.5, 13.5, 0.7), ("Omsk", 55.0, 73.4, 0.1, 2.0, 18.5, 0.42),
    ("Irkutsk", 52.3, 104.3, 0.45, 0.5, 18.5, 0.47), ("Yakutsk", 62.0, 129.7, 0.1, -9.0, 29.0, 0.24), ("Vladivostok", 43.1, 131.9, 0.0, 5.0, 16.0, 0.84),
    ("Beijing", 39.9, 116.4, 0.05, 13.0, 15.0, 0.57), ("Shanghai", 31.2, 121.0, 0.0, 16.5, 12.0, 1.15), ("Seattle", 47.6, -122.3, 0.0, 11.3, 7.0, 0.95),
    ("Winnipeg", 49.9, -97.0, 0.24, 3.0, 18.5, 0.52), ("Halifax", 44.6, -64.0, 0.0, 7.0, 12.0, 1.4), ("Goose Bay", 53.3, -60.4, 0.0, 0.0, 16.5, 0.95),
    ("New York", 40.7, -74.0, 0.0, 12.5, 12.5, 1.2), ("Los Angeles", 34.0, -118.0, 0.1, 18.5, 4.5, 0.35), ("Atlanta", 33.7, -84.4, 0.3, 17.0, 10.0, 1.27),
    ("Fairbanks", 64.8, -147.7, 0.13, -2.5, 20.0, 0.28), ("Cairo", 30.0, 31.2, 0.0, 22.0, 7.5, 0.02), ("Khartoum", 15.6, 32.5, 0.38, 30.0, 5.5, 0.12),
    ("Niamey", 13.5, 2.1, 0.2, 29.5, 4.5, 0.54), ("Kinshasa", -4.3, 15.3, 0.24, 25.0, 2.0, 1.4), ("Manaus", -3.1, -60.0, 0.05, 27.0, 1.0, 2.3),
    ("Delhi", 28.6, 77.2, 0.2, 25.0, 10.0, 0.8), ("Mumbai", 19.0, 73.5, 0.0, 27.0, 3.0, 2.2), ("Singapore", 1.3, 103.0, 0.0, 27.5, 1.0, 2.3),
    ("Alice Springs", -23.7, 133.9, 0.55, 21.0, 8.5, 0.28), ("Perth", -31.9, 116.0, 0.0, 18.5, 5.5, 0.75), ("Sydney", -33.9, 150.5, 0.0, 18.0, 5.3, 1.2),
    ("Cape Town", -33.9, 18.8, 0.0, 17.0, 4.2, 0.52), ("Johannesburg", -26.2, 28.0, 1.7, 16.0, 5.5, 0.7), ("Buenos Aires", -34.6, -58.4, 0.0, 17.8, 6.7, 1.2),
    ("Vostok", -78.0, 107.0, 3.5, -55.0, 18.0, 0.02), ("Arctic Ocean", 86.0, 0.0, 0.0, -17.0, 16.0, 0.2), ("North Atlantic", 55.0, -30.0, 0.0, 9.0, 3.5, 1.1),
    ("North Pacific", 45.0, 180.0, 0.0, 7.0, 5.0, 1.1), ("Gulf Stream", 37.0, -55.0, 0.0, 20.0, 5.0, 1.2), ("Southern Ocean", -55.0, 90.0, 0.0, 2.0, 2.0, 1.0),
    ("Central Pacific", 0.0, -160.0, 0.0, 27.5, 0.7, 1.7), ("Peru current", -20.0, -78.0, 0.0, 19.5, 2.5, 0.05),
];
/// Whether this place is land, and how high it is, km.
fn ground(lat: f32, lon: f32) -> Option<f32> {
    let row = LAND[(((90.0 - lat) / 5.0) as usize).min(35)];
    let high = HIGH.iter().filter(|h| (h.0..h.1).contains(&lat) && (h.2..h.3).contains(&lon)).map(|h| h.4).fold(0.25, f32::max);
    row.iter().any(|r| (r.0..=r.1).contains(&lon)).then_some(high)
}
pub(super) fn earth(level: u32) -> Sim {
    let mut s = Sim::new(Params { level, seed: 1, t_start: 0.0, impact_flux: 0.0, known_impacts: false, ..Default::default() });
    s.sea_level = 0.0;
    for i in 0..s.g.n {
        let p = s.g.pos[i];
        let (lat, lon) = (p.y.clamp(-1.0, 1.0).asin().to_degrees(), p.x.atan2(p.z).to_degrees());
        let land = ground(lat, lon);
        s.sea[i] = land.is_none();
        s.z[i] = land.unwrap_or(-3.7);
        // Antarctica and Greenland.
        let sheet = land.is_some() && (lat < -63.0 || lat > 61.0 && (-56.0..-20.0).contains(&lon));
        s.ice[i] = if sheet { 2.3 } else { 0.0 };
        s.lake[i] = 0.0;
    }
    s
}
/// Let the climate settle with today's air.
pub(super) fn settle(s: &mut Sim, steps: usize) {
    for _ in 0..steps {
        (s.dt, s.clim.log_o2) = (1.0, 0.0);
        s.clim.hold(280.0);
        let ice = s.ice.clone();
        s.climate_step();
        // Sea ice follows the temperature, sheets stay.
        (0..s.g.n).filter(|&i| !s.sea[i]).for_each(|i| s.ice[i] = ice[i]);
        s.steps += 1;
    }
}

/// The planet as it should be: yearly means at the surface by 15 degrees of latitude from south to north, from memory.
const BELTS: [f32; 12] = [-45.0, -17.0, 2.0, 13.0, 22.5, 26.0, 27.0, 24.5, 14.5, 4.0, -7.0, -16.0];

#[cfg(test)]
mod tests {
    use super::*;

    /// Storms once handed a mountain all the vapour above the lowland beside it, even what hung kilometres below its top. Tibet got five times
    /// its rain, and a peak at -21 C got 13 m of snow a year.
    #[test]
    fn highlands_do_not_drain_the_air_of_the_lowlands() {
        // South, north, west, east, and yearly rain in m from memory.
        const REAL: [(&str, f32, f32, f32, f32, f32); 9] = [
            ("Tibet", 28.0, 37.0, 78.0, 102.0, 0.4), ("Central Asia", 37.0, 50.0, 68.0, 100.0, 0.25), ("Iran", 28.0, 40.0, 44.0, 70.0, 0.25),
            ("Rockies", 33.0, 50.0, -116.0, -104.0, 0.4), ("Mexico", 17.0, 28.0, -105.0, -99.0, 0.7), ("Andes", -32.0, 8.0, -76.0, -66.0, 1.1),
            ("East Africa", -12.0, 12.0, 29.0, 40.0, 1.0), ("Greenland", 61.0, 83.0, -56.0, -20.0, 0.4), ("Antarctica", -90.0, -70.0, -180.0, 180.0, 0.17),
        ];
        let mut s = earth(5);
        settle(&mut s, 60);
        let mut error = 0.0;
        for (name, south, north, west, east, real) in REAL {
            let here = |i: usize| {
                let p = s.g.pos[i];
                !s.sea[i] && (south..north).contains(&p.y.clamp(-1.0, 1.0).asin().to_degrees()) && (west..east).contains(&p.x.atan2(p.z).to_degrees())
            };
            let (rain, area) = (0..s.g.n).filter(|&i| here(i)).fold((0.0, 0.0), |a, i| (a.0 + s.precip[i] * s.g.area[i], a.1 + s.g.area[i]));
            let off = ((rain / area + 0.05) / (real + 0.05)).ln();
            eprintln!("{name:16} {real:5.2} {:5.2}", rain / area);
            assert!(off.abs() < 3f32.ln(), "{name} gets {} m a year, really {real}", rain / area);
            error += off * off / REAL.len() as f32;
        }
        let error = error.sqrt().exp();
        assert!(error < 1.7, "rain on highlands is typically off by a factor of {error}");
        assert!((s.rain_closure - 1.0).abs() < 0.01, "slopes make or lose vapour: {}", s.rain_closure);
    }

    /// The heat balance knows nothing of these places; only its few constants were fitted to them as a whole. With temperature worked out by
    /// latitude alone, the errors were 5.3 C for the yearly mean, 4.8 C for the swing and 8.3 C by latitude. What is left is mostly the
    /// North Atlantic, which a current that is not modelled keeps some 9 C warmer.
    #[test]
    fn real_places_have_about_their_real_climates() {
        let mut s = earth(5);
        settle(&mut s, 40);
        let area = |f: &dyn Fn(usize) -> bool, v: &dyn Fn(usize) -> f32| {
            let on = || (0..s.g.n).filter(|&i| f(i));
            on().map(|i| v(i) * s.g.area[i]).sum::<f32>() / on().map(|i| s.g.area[i]).sum::<f32>()
        };
        eprintln!("{:16} {:>13} {:>13} {:>13}", "", "mean C", "swing C", "rain m/yr");
        let mut sum = [0f32; 7];
        let mut swings = HashMap::new();
        for (name, lat, lon, high, mean, swing, rain) in PLACES {
            let i = s.g.nearest(V3::from_lat_lon(lat, lon)) as usize;
            // Compare at the real height, since cells average over hills.
            let t = s.temp[i] + 6.0 * ((s.z[i]).max(0.0) + 0.7 * if s.sea[i] { 0.0 } else { s.ice[i] } - high);
            eprintln!("{name:16} {mean:6.1} {t:6.1} {swing:6.1} {:6.1} {rain:6.2} {:6.2} {}", s.swing[i], s.precip[i], if s.sea[i] { "sea" } else { "" });
            let log = ((s.precip[i] + 0.05) / (rain + 0.05)).ln();
            for (a, x) in sum.iter_mut().zip([t - mean, (t - mean).powi(2), s.swing[i] - swing, (s.swing[i] - swing).powi(2), log, log * log, 1.0]) {
                *a += x / PLACES.len() as f32;
            }
            swings.insert(name, s.swing[i]);
        }
        let (mean, swing) = (sum[1].sqrt(), sum[3].sqrt());
        eprintln!("mean: off by {:+.1}, typical error {mean:.1} C; swing: {:+.1}, {swing:.1} C; rain: x{:.2}, typical factor {:.2}", sum[0], sum[2], sum[4].exp(), sum[5].sqrt().exp());
        let globe = s.clim.gmst + s.clim.local;
        eprintln!("planet {globe:.1} C, rain on land {:.2} (0.8), at sea {:.2} (1.1), land evaporates {:.2} (0.5)", area(&|i| !s.sea[i], &|i| s.precip[i]), area(&|i| s.sea[i], &|i| s.precip[i]), area(&|i| !s.sea[i], &|i| s.evap[i]));
        let belts = BELTS.map(|_| 0.0f32);
        let belts: Vec<f32> = (0..belts.len()).map(|k| area(&|i| ((s.g.pos[i].y.asin().to_degrees() + 90.0) / 15.0) as usize == k, &|i| s.temp[i])).collect();
        eprintln!("by latitude: {}", belts.iter().map(|t| format!("{t:.0}")).collect::<Vec<_>>().join(" "));
        let belt = (belts.iter().zip(BELTS).map(|(a, b)| (a - b).powi(2)).sum::<f32>() / 12.0).sqrt();
        assert!(mean < 5.2 && sum[0].abs() < 1.5, "yearly means are typically {mean} C off");
        assert!(swing < 3.7 && sum[2].abs() < 1.5, "swings are typically {swing} C off");
        assert!(belt < 5.6 && (13.0..16.0).contains(&globe), "belts are {belt} C off, the planet has {globe} C");
        // Winds from the sea keep western coasts mild; eastern coasts get their winds from the land.
        for (west, east) in [("London", "Goose Bay"), ("Seattle", "Halifax"), ("Lisbon", "Beijing"), ("Los Angeles", "Shanghai")] {
            assert!(swings[west] < 0.8 * swings[east], "{west} {} {east} {}", swings[west], swings[east]);
        }
        assert!(swings["Yakutsk"] > 20.0 && swings["Southern Ocean"] < 7.0 && swings["Singapore"] < 2.0);
    }
}
