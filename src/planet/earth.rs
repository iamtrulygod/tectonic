//! Today's Earth, its coasts and highlands drawn roughly from memory, to compare its measured climate with what this model makes of the same map.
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
/// Latitude, longitude, height in km, then yearly mean, half the difference between summer and winter (C) and rain (m a year). Heights and
/// temperatures: NASA POWER, 2001-2025, for squares of some 50 km. Rain: GPCP, see `RAIN`.
pub(super) const PLACES: [(&str, f32, f32, f32, f32, f32, f32); 41] = [
    ("Bergen", 60.4, 5.3, 0.12, 7.45, 6.7, 2.02), ("London", 51.5, 0.0, 0.07, 10.39, 6.9, 0.85), ("Lisbon", 38.7, -9.1, 0.02, 16.54, 4.0, 0.67),
    ("Berlin", 52.5, 13.4, 0.05, 9.68, 10.6, 0.79), ("Moscow", 55.8, 37.6, 0.18, 4.28, 14.8, 0.87), ("Omsk", 55.0, 73.4, 0.1, 1.44, 19.6, 0.53),
    ("Irkutsk", 52.3, 104.3, 0.54, 0.32, 20.3, 0.48), ("Yakutsk", 62.0, 129.7, 0.17, -8.4, 29.3, 0.37),
    ("Vladivostok", 43.1, 131.9, 0.04, 6.44, 14.8, 0.82), ("Beijing", 39.9, 116.4, 0.22, 11.61, 16.0, 0.52),
    ("Shanghai", 31.2, 121.0, 0.0, 16.89, 11.8, 1.51), ("Seattle", 47.6, -122.3, 0.11, 10.51, 7.2, 1.55),
    ("Winnipeg", 49.9, -97.0, 0.24, 3.26, 18.9, 0.6), ("Halifax", 44.6, -64.0, 0.03, 7.44, 10.6, 1.47),
    ("Goose Bay", 53.3, -60.4, 0.22, -2.25, 16.9, 0.93), ("New York", 40.7, -74.0, 0.01, 12.26, 11.5, 1.34),
    ("Los Angeles", 34.0, -118.0, 0.4, 17.36, 6.1, 0.34), ("Atlanta", 33.7, -84.4, 0.27, 16.66, 10.8, 1.44),
    ("Fairbanks", 64.8, -147.7, 0.37, -2.83, 18.1, 0.51), ("Cairo", 30.0, 31.2, 0.14, 21.82, 8.9, 0.07),
    ("Khartoum", 15.6, 32.5, 0.41, 29.36, 5.2, 0.21), ("Niamey", 13.5, 2.1, 0.24, 28.74, 3.9, 0.59), ("Kinshasa", -4.3, 15.3, 0.44, 25.05, 0.4, 1.58),
    ("Manaus", -3.1, -60.0, 0.05, 27.05, 1.4, 2.52), ("Delhi", 28.6, 77.2, 0.21, 25.6, 10.0, 0.75), ("Mumbai", 19.0, 73.5, 0.59, 24.22, 3.6, 1.4),
    ("Singapore", 1.3, 103.0, 0.01, 27.56, 0.7, 2.44), ("Alice Springs", -23.7, 133.9, 0.69, 21.98, 8.7, 0.27),
    ("Perth", -31.9, 116.0, 0.21, 17.68, 7.4, 0.56), ("Sydney", -33.9, 150.5, 0.28, 15.96, 6.9, 0.83),
    ("Cape Town", -33.9, 18.8, 0.21, 16.53, 4.9, 0.53), ("Johannesburg", -26.2, 28.0, 1.54, 17.08, 5.8, 0.66),
    ("Buenos Aires", -34.6, -58.4, 0.01, 18.0, 6.6, 1.21), ("Vostok", -78.0, 107.0, 3.47, -52.37, 15.2, 0.01),
    ("Arctic Ocean", 86.0, 0.0, 0.0, -12.84, 12.0, 0.19), ("North Atlantic", 55.0, -30.0, 0.0, 8.15, 3.4, 1.32),
    ("North Pacific", 45.0, 180.0, 0.0, 8.13, 4.8, 1.49), ("Gulf Stream", 37.0, -55.0, 0.0, 20.46, 4.9, 1.74),
    ("Southern Ocean", -55.0, 90.0, 0.0, 1.03, 1.7, 1.18), ("Central Pacific", 0.0, -160.0, 0.0, 26.77, 0.4, 0.62),
    ("Peru current", -20.0, -78.0, 0.0, 18.51, 2.9, 0.04),
];
/// Whether this place is land, and how high it is, km.
fn ground(lat: f32, lon: f32) -> Option<f32> {
    // Rows of 5 degrees are too coarse for the strait around Antarctica, whose width matters: South America ends at 56.0 S, and the peninsula across
    // begins at 63.2 S (from memory).
    let row: &[(f32, f32)] = match lat {
        -63.2..=-56.0 => &[],
        -65.0..-63.2 => &[(-62.0, -56.0)],
        _ => LAND[(((90.0 - lat) / 5.0) as usize).min(35)],
    };
    let high = HIGH.iter().filter(|h| (h.0..h.1).contains(&lat) && (h.2..h.3).contains(&lon)).map(|h| h.4).fold(0.25, f32::max);
    row.iter().any(|r| (r.0..=r.1).contains(&lon)).then_some(high)
}
pub(super) fn earth(level: u32) -> Sim {
    let mut s = Sim::new(Params { level, seed: 1, t_start: 0.0, impact_flux: 0.0, known_impacts: false, ..Default::default() });
    s.sea_level = 0.0;
    s.clim.orbit = orbit::Orbit::NOW;
    for i in 0..s.g.n {
        let p = s.g.pos[i];
        let (lat, lon) = (p.y.clamp(-1.0, 1.0).asin().to_degrees(), p.x.atan2(p.z).to_degrees());
        let land = ground(lat, lon);
        s.sea[i] = land.is_none();
        // Antarctica and Greenland, which stand 2.1 and 1.8 km high (NCEP/NCAR reanalysis).
        let sheet = land.is_some() && (lat < -63.0 || lat > 61.0 && (-56.0..-20.0).contains(&lon));
        s.z[i] = land.unwrap_or(-3.7) + if sheet && lat < 0.0 { 0.27 } else { 0.0 };
        s.ice[i] = if sheet { 2.3 } else { 0.0 };
        s.lake[i] = 0.0;
    }
    s
}
/// Let the climate settle with today's air.
pub(super) fn settle(s: &mut Sim, steps: usize) {
    settle_with(s, steps, 280.0);
}
/// The same with so much CO2, ppm.
fn settle_with(s: &mut Sim, steps: usize, ppm: f32) {
    for _ in 0..steps {
        (s.dt, s.clim.log_o2) = (1.0, 0.0);
        s.clim.hold(ppm);
        let ice = s.ice.clone();
        s.climate_step();
        // Sea ice follows the temperature, sheets stay.
        (0..s.g.n).filter(|&i| !s.sea[i]).for_each(|i| s.ice[i] = ice[i]);
        s.air.silt = s.silt(&s.ice_today(&s.precip));
        s.steps += 1;
    }
}

/// Yearly means at the surface by 15 degrees of latitude from south to north: NCEP/NCAR reanalysis, 1991-2020, from NOAA PSL.
const BELTS: [f32; 12] = [-35.2, -12.3, 4.4, 14.8, 22.1, 25.5, 26.4, 23.7, 13.5, 3.4, -6.7, -14.5];
/// Rain and snow as satellites and gauges measured them: GPCP 2.3, 1991-2020, from NOAA PSL. Squares of 5 degrees, from north to south and from
/// 180 W to 180 E. Each digit in base 36 is 17 times the root of the metres that fall in a year.
#[cfg(test)]
const RAIN: [&str; 36] = [
    "777777777777777777777777777777777777777777777888777777777777777777777777",
    "7777777777766666766766677777789a9988899a99999999998888888877777777777777",
    "7777777766667777777788776666779ba9acdddccccbbbbbbbaa99aaa998888888877777",
    "99988888877777778788899aaa9978ccdefffffffeeeddccbccceedcba99aa99a9998888",
    "eccbbaaaa99988888899a9acddcdhhiihihhhhlheeffeeffffeffgecbaaaaa99aaaaabcd",
    "feeddfhgdccbaaaaaabccbcehhhijjjklkljkmgefggffffgffffffecbbbaaaaabbcccdee",
    "hhhhgklmomfcbbccccdddcefijjkjjjjjjmjjkgfgggggfffddeeeedcbbccddceefeegggg",
    "iijiiiijkooeecbcceeeffgghjklkkkjjkkighffffffeeddbccbdecbcabbddffffghhhhh",
    "kkjjkkkjjjmldcbceghghiiklkkmmlkjihgggjjggeefebaa99aab978999acefghhijjjjj",
    "mmllllkjihghaaacfhihiklnonnnlkigfeifgggiffgghd9789ba8655579bdfgijklmmmmm",
    "nmllkkihfdbd99bchjkjjmppomljifedcbeccccefeddccb88bc855679acefkjlmqqqppon",
    "jjiiihfeca8889achllklmkkjihgedba98a8658898976a9679efaadfgghiknpooonnmlkj",
    "fffeedcb977658ebgjjkihhhgfedca97755434333224578768afikmlhjlnmonlkjihhggf",
    "ddccbaa9888888fdhegihffeddcb987544344422212464468bgiknrkkmolnlkjiigffedd",
    "ccccdbbbbbcdefhikolihgifdbba997778877744435775569cjgknqompknonmljihfedcc",
    "gghhiiijkmnpqqponmlngfdfeeffffeehjhgfgddecehb779bfmjjnpoopmoqqqonlkihggg",
    "ssttstttututtssrrqquvpoomjloqrqpoqljjmljkjhjc8aegikllnononoomqrtttssrrrr",
    "nmlkihhgfffeedeefghhwsvpoqlmppomkiiijpmmmnjcc9chjlmnoqrtqnwrlnortuutsrqo",
    "jhfeccbaaaaaa9aaa99aqvusqpqkiigca99adimmnniedcfjnopprstttpvqmmqwutsrronl",
    "qonkifecba9988888995jqqqqomgffa7654458flljhhdgkmoopqrrrrpqnljilrtsuuuusr",
    "qqpomkheca8655444444amnnnmkff965443334biiiijiiiijjkklklkigfghikjkjmoqqrr",
    "mnnnmlkihec97654444438gijlkigc865444448eeeghgngffeefedcccccdfgefhihijmmo",
    "llmmmmmmljhfca876654429fkllkhhea8765554abcedclgeddccbaa9999aaaa9beffgijk",
    "jklmmmmnnnlkigeca976549gmoljlljgec976556aegdcfhgedcccba9999999879cgffghi",
    "iijkklllmmmmlkigfdba89bhkllmmmmkihfca989afhgfghggfeedccbbbbcbba99chhhghh",
    "hhiiiijjjkkkkjjihgfdbhdfikllmmmlkjihfedefghjjjiiihggffeeeddfddccdghiihij",
    "ghhhhhhhiiijjjjiiihggladgjjkkkkkkkjjiihhhhijjjjkjjihhhggggfffgffgighhmkh",
    "gggggggghhhhhhhhhhhhifbfghiijiijiiiiiiiiiiijjjjjjiiiiihhhhhhhhhgggghikgg",
    "hhhhhhhhhhhhhhhhiiiikjfhhhhhjiiiiiiiiiiiijjjjjjjjiiiiiiiiiiiiiiiiihhhhhh",
    "iiiiiiiiiiiiiiiiiiiijjijjiiihhhhhhhhhhhhhiijjjjjjjiiiiiiijjjjkkkjjjjjjii",
    "hhhggggggghhhhhhhhhhhhhhhfeeeeeeeeeeeeeeefffggggfffeefffffgghhhhhhggghhh",
    "cccccccdddddeeeeeeeeeffedcbbbbbbbbbbbbbbbbccccbaaaaabaaa9abbbcbabbabbccc",
    "baabbbbcccccddcdddcddedecbbaaaaaaba9898899876544577654444444444445679abb",
    "999aabccccbbcddcccccbcbaaaa999998766544443333223333333322222222233457899",
    "777788999999999999999998888777766554444333333222333222222223333344566777",
    "888989999999888877777777666666555555554444444444444444445555555556666777",
];
/// The same at one place, m a year.
#[cfg(test)]
pub(super) fn real_rain(lat: f32, lon: f32) -> f32 {
    let row = ((90.0 - lat) / 5.0).clamp(0.0, 35.0) as usize;
    (RAIN[row].as_bytes()[((lon + 180.0) / 5.0) as usize % 72] as char).to_digit(36).map_or(0.0, |d| (d as f32 / 17.0).powi(2))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Rocks once took up only 0.8 of what volcanoes give off, even on a map of the Earth, so every planet ended with too much CO2.
    #[test]
    fn earths_rocks_take_up_what_its_volcanoes_give_off() {
        let mut s = settled(5).0;
        // Ground wears away with the root of its runoff, as river beds do here, 7.5 times faster in mountains than on plains, and by 50 m
        // per million years on average. Rock weathers fastest where wear and water meet, so the map must have them meet.
        let wear: Vec<f32> = (0..s.g.n).map(|i| if s.sea[i] { 0.0 } else { (if s.z[i] > 0.45 { 7.5 } else { 1.0 }) * s.spare[i].max(0.0).sqrt() }).collect();
        let sum = |f: &dyn Fn(usize) -> f32| (0..s.g.n).filter(|&i| !s.sea[i]).map(|i| f(i) * s.g.area[i]).sum::<f32>();
        let mean = sum(&|i| wear[i]) / sum(&|_| 1.0);
        s.erosion = wear.iter().map(|w| 0.05 * w / mean).collect();
        // A step so short that CO2 stays at 280 ppm.
        s.dt = 1e-3;
        s.clim.hold(280.0);
        s.clim.outgas = 1.0;
        s.climate_step();
        let (up, co2) = (s.clim.weathering, s.clim.co2);
        println!("{up:.3} of the volcanic CO2 is taken up at {co2:.0} ppm");
        assert!((co2 - 280.0).abs() < 1.0 && (up - 1.0).abs() < 0.1, "{up:.2} of the volcanic CO2 is taken up at {co2:.0} ppm");
    }

    /// Storms once handed a mountain all the vapour above the lowland beside it, even what hung kilometres below its top. Tibet got five times
    /// its rain, and a peak at -21 C got 13 m of snow a year.
    #[test]
    fn highlands_do_not_drain_the_air_of_the_lowlands() {
        // South, north, west, east, and yearly rain in m on land, from the map that `RAIN` was made of.
        const REAL: [(&str, f32, f32, f32, f32, f32); 9] = [
            ("Tibet", 28.0, 37.0, 78.0, 102.0, 0.54), ("Central Asia", 37.0, 50.0, 68.0, 100.0, 0.25), ("Iran", 28.0, 40.0, 44.0, 70.0, 0.28),
            ("Rockies", 33.0, 50.0, -116.0, -104.0, 0.38), ("Mexico", 17.0, 28.0, -105.0, -99.0, 0.77), ("Andes", -32.0, 8.0, -76.0, -66.0, 1.87),
            ("East Africa", -12.0, 12.0, 29.0, 40.0, 1.03), ("Greenland", 61.0, 83.0, -56.0, -20.0, 0.53), ("Antarctica", -90.0, -70.0, -180.0, 180.0, 0.13),
        ];
        let s = settled(5).0;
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
        eprintln!("RMS factor {error:.2}");
        assert!(error < 1.7, "rain on highlands is off by a factor of {error} (RMS)");
        assert!((s.rain_closure - 1.0).abs() < 0.01, "slopes make or lose vapour: {}", s.rain_closure);
    }

    /// The map of the Earth with its climate and plants, and as a moment to draw.
    /// Ten tests look at the same Earth, so it is made once. Each gets a copy, and may change that.
    pub(in crate::planet) fn settled(level: u32) -> (Sim, crate::history::Frame) {
        type Made = std::sync::OnceLock<(Sim, crate::history::Frame)>;
        static MADE: [Made; 8] = [const { Made::new() }; 8];
        MADE[level as usize].get_or_init(|| work_out(level)).clone()
    }
    fn work_out(level: u32) -> (Sim, crate::history::Frame) {
        use crate::history::{Frame, F};
        let mut s = earth(level);
        settle(&mut s, 60);
        let mut f = Frame::of(&s);
        // The ground is that of some other planet. Give it the ordinary kind, with sand where it is dry.
        for i in 0..s.g.n {
            let dry = s.precip[i] < 0.3;
            for (x, v) in [(F::Sed, 1.0), (F::Sand, if dry { 0.5 } else { 0.25 }), (F::Volc, 0.0), (F::Imp, 0.0), (F::Swamp, 0.0), (F::Delta, 0.0), (F::Banks, 0.0), (F::Valley, 0.0), (F::Lake, 0.0)] {
                f.f[x as usize][i] = v;
            }
            f.marks[i] = 0;
        }
        (s, f)
    }
    /// Dust that settles in a year on some places, g/m^2.
    #[test]
    fn dust_settles_where_it_does() {
        let (s, _) = settled(5);
        let dust = &s.air.dust;
        let all: f64 = dust.iter().zip(&s.cg.area).map(|(d, a)| (d * a) as f64).sum::<f64>() * 1e-6;
        let at = |lat: f32, lon: f32| dust[s.cg.nearest(V3::from_lat_lon(lat, lon)) as usize];
        eprintln!("{all:.0} million tons of dust a year; Sahara {:.1}, Atlantic beside it {:.1}, Siberia {:.2}, Yakutsk {:.2}, Alaska {:.2}, Quebec {:.2}, Greenland {:.3}, Antarctica {:.4}, North Pacific {:.2}, China {:.1}, Colorado {:.1}",
            at(23.0, 5.0), at(18.0, -28.0), at(60.0, 90.0), at(62.0, 130.0), at(65.0, -148.0), at(54.0, -70.0), at(72.0, -40.0), at(-78.0, 100.0), at(40.0, 180.0), at(36.0, 112.0), at(38.0, -106.0));
        let silt = s.air.silt.iter().zip(&s.cg.area).map(|(d, a)| (d * a) as f64).sum::<f64>() * 1e-6;
        eprintln!("ice sheets give {silt:.0} million tons of it; Baffin {:.3}, Ellesmere {:.3}, east coast of Greenland {:.3}, its south {:.3}; silt {:.3?}", at(67.0, -66.0), at(80.0, -78.0), at(71.0, -26.0), at(62.0, -46.0), [(67.0, -66.0), (80.0, -78.0), (71.0, -26.0), (62.0, -46.0)].map(|(a, b)| s.air.silt[s.cg.nearest(V3::from_lat_lon(a, b)) as usize]));
        // Some 5,000 million tons (Kok et al. 2021), 7 to 24 mg/m^2 on Greenland (cores of its ice), and 2 to 64 g/m^2 on the snow of Colorado's mountains.
        assert!((3500.0..7000.0).contains(&all), "{all:.0} million tons of dust a year");
        assert!((0.003..0.06).contains(&at(72.0, -40.0)) && (2.0..64.0).contains(&at(38.0, -106.0)), "dust settles in the wrong places");
    }
    /// Pictures of the Earth from orbit, to set beside real ones. They go to the folder `PICTURES`, or to out/earth.
    /// `cargo test --release --lib draws_the_earth -- --ignored`
    #[test]
    #[ignore]
    fn draws_the_earth() {
        use crate::render::{offscreen, Overlays, Pictures, Projection, View};
        let dir = std::env::var("PICTURES").unwrap_or("out/earth".into());
        std::fs::create_dir_all(&dir).unwrap();
        let (_, f) = settled(6);
        let began = std::time::Instant::now();
        let a = crate::atlas::Atlas::new(&f, 768, 1);
        eprintln!("drawn in {:.1} s", began.elapsed().as_secs_f32());
        // The colours of the ground alone, without light and air, to compare with a real picture.
        let (w, h) = (2400u32, 1200u32);
        let px: Vec<u8> = (0..w * h).flat_map(|i| {
            let q = V3::from_lat_lon(90.0 - ((i / w) as f32 + 0.5) * 180.0 / h as f32, ((i % w) as f32 + 0.5) * 360.0 / w as f32 - 180.0);
            let c = a.color[a.cube.at(q)];
            [c[0], c[1], c[2]]
        }).collect();
        let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(format!("{dir}/ground.png")).unwrap()), w, h);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&px).unwrap();
        let p = std::sync::Arc::new(Pictures::new(&a));
        // With `AGAIN` naming a file, draw again whenever that file changes, until it is gone.
        let again = std::env::var("AGAIN").ok();
        let stamp = || again.as_ref().and_then(|f| std::fs::metadata(f).ok()?.modified().ok());
        let mut last = stamp();
        loop {
            for (name, kind, lat, lon, zoom, clouds) in [
                ("atlantic", Projection::Globe, 25.0, -30.0, 1.0, 1.0), ("pacific", Projection::Globe, 5.0, -140.0, 1.0, 1.0), ("africa", Projection::Globe, 0.0, 30.0, 1.0, 1.0),
                ("south", Projection::Globe, -55.0, 20.0, 1.0, 1.0), ("north", Projection::Globe, 50.0, -40.0, 2.6, 1.0), ("map", Projection::Mollweide, 0.0, 0.0, 1.0, 1.0),
                ("clear", Projection::Mollweide, 0.0, 0.0, 1.0, 0.0), ("half", Projection::Globe, 25.0, -30.0, 1.0, 0.5), ("quarter", Projection::Globe, 25.0, -30.0, 1.0, 0.25), ("flat", Projection::Equirect, 0.0, 0.0, 1.0, 1.0),
            ] {
                let show = Overlays { boundaries: false, rivers: false, graticule: false, coast: false, detail: true, relief: 1.0, floor: 0.0, clouds };
                let (w, h) = match kind { Projection::Globe => (1024, 1024), Projection::Equirect => (2048, 1024), _ => (1536, 800) };
                let Some(px) = offscreen::view(p.clone(), crate::layers::Kind::Satellite, View { kind, lon, lat, zoom }, show, w, h) else { return };
                let file = std::io::BufWriter::new(std::fs::File::create(format!("{dir}/{name}.png")).unwrap());
                let mut e = png::Encoder::new(file, w, h);
                e.set_color(png::ColorType::Rgba);
                let px: Vec<u8> = px.chunks(4).flat_map(|c| [c[0], c[1], c[2], 255]).collect();
                e.write_header().unwrap().write_image_data(&px).unwrap();
            }
            eprintln!("drawn");
            while last.is_some() && stamp() == last { std::thread::sleep(std::time::Duration::from_millis(300)); }
            last = stamp();
            if last.is_none() { break; }
        }
    }
    /// Green in the water, as the logarithm of mg of chlorophyll per m^3: means of 36 days of 2005, seen by MODIS on Aqua, in boxes of latitude and longitude.
    #[test]
    fn seas_are_green_where_the_real_ones_are() {
        let (_, f) = settled(5);
        let algae = crate::atlas::sea_life(&f);
        let real = [
            ("South Pacific, middle", -30, -18, -130, -95, -1.74), ("North Pacific, middle", 15, 28, 150, 175, -1.46), ("North Atlantic, middle", 20, 32, -70, -45, -1.38),
            ("South Atlantic, middle", -25, -12, -32, -15, -1.52), ("Indian Ocean, middle", -30, -18, 65, 100, -1.43), ("Pacific, equator", -3, 3, -140, -95, -0.80),
            ("Pacific, warm pool", -4, 4, 150, 170, -1.23), ("Peru", -16, -6, -86, -76, -0.42), ("Chile", -38, -28, -78, -71, -0.38), ("Benguela", -28, -18, 7, 14, -0.45),
            ("Canary", 14, 26, -22, -16, -0.34), ("California", 28, 40, -128, -118, -0.74), ("Arabian Sea", 14, 22, 54, 62, -0.26), ("Bay of Bengal", 8, 18, 83, 93, -0.78),
            ("North Atlantic", 48, 58, -35, -18, -0.53), ("Norwegian Sea", 64, 72, -5, 10, -0.51), ("Labrador Sea", 54, 62, -55, -45, -0.40), ("North Pacific", 44, 52, -175, -145, -0.61),
            ("Bering Sea", 55, 62, -178, -165, -0.27), ("South of India", -52, -45, 60, 110, -0.84), ("Southern Ocean", -58, -50, -150, -100, -0.89), ("Patagonia", -50, -40, -65, -58, -0.13),
            ("Gulf of Guinea", -4, 4, -5, 7, -0.66), ("Off Japan", 36, 44, 145, 160, -0.62), ("Mediterranean", 32, 38, 15, 33, -0.99), ("Red Sea", 16, 26, 35, 41, -0.60),
            ("Indonesia", -8, 2, 105, 130, -0.55), ("Coral Sea", -20, -12, 150, 165, -1.16),
        ];
        let mut both: Vec<(f32, f32)> = vec![];
        for (name, south, north, west, east, is) in real {
            let (sum, all) = (0..f.grid.n).filter(|&i| !f.land(i)).fold((0.0, 0.0), |s, i| {
                let (lat, lon) = f.grid.pos[i].lat_lon();
                let on = lat >= south as f32 && lat <= north as f32 && lon >= west as f32 && lon <= east as f32;
                if on { (s.0 + algae[i] * f.grid.area[i], s.1 + f.grid.area[i]) } else { s }
            });
            if all > 0.0 {
                eprintln!("{name:24} {:5.2}, really {is:5.2}", sum / all);
                both.push((sum / all, is));
            }
        }
        let n = both.len() as f32;
        let (a, b) = both.iter().fold((0.0, 0.0), |s, x| (s.0 + x.0 / n, s.1 + x.1 / n));
        let (ab, aa, bb) = both.iter().fold((0.0, 0.0, 0.0), |s, x| (s.0 + (x.0 - a) * (x.1 - b), s.1 + (x.0 - a).powi(2), s.2 + (x.1 - b).powi(2)));
        let off = (both.iter().map(|x| (x.0 - x.1).powi(2)).sum::<f32>() / n).sqrt();
        eprintln!("{n} seas: likeness {:.2}, off by {off:.2}", ab / (aa * bb).sqrt());
        assert!(n > 24.0 && ab / (aa * bb).sqrt() > 0.75 && off < 0.3, "likeness {:.2}, off by {off:.2}, {n} seas", ab / (aa * bb).sqrt());
    }
    /// Shallow seas are about as deep as storms stir up their mud: south, north, west and east, and the mean depth in m (Wikipedia, and the Statistical Yearbook
    /// of China for the seas beside it). Carpentaria and Arafura have the middle of the range that is given for most of them.
    #[test]
    fn real_seas_are_as_deep_as_their_storms_stir() {
        let (s, _) = settled(5);
        let [a, b] = &s.seasons;
        let f = real_land(7);
        let g = &f.grid;
        let seas = [
            ("North Sea", 52, 60, -2, 8, 95.0), ("Baltic", 54, 66, 13, 30, 55.0), ("Hudson Bay", 52, 63, -95, -78, 100.0), ("Persian Gulf", 24, 30, 48, 56, 50.0),
            ("Yellow Sea", 33, 39, 120, 126, 44.0), ("Gulf of Thailand", 7, 13, 100, 105, 58.0), ("Java Sea", -7, -3, 107, 116, 46.0), ("Carpentaria", -17, -11, 136, 141, 60.0),
            ("Arafura", -11, -8, 132, 140, 65.0), ("Bohai", 37, 41, 117, 121, 18.0),
        ];
        let inside: Vec<Option<usize>> = (0..g.n).map(|i| {
            let (lat, lon) = g.pos[i].lat_lon();
            seas.iter().position(|x| lat >= x.1 as f32 && lat <= x.2 as f32 && lon >= x.3 as f32 && lon <= x.4 as f32).filter(|_| !f.land(i))
        }).collect();
        let sea: Vec<bool> = (0..g.n).map(|i| !f.land(i)).collect();
        let wind = |i: usize| { let j = s.g.nearest(g.pos[i]) as usize; a.air.gust(j).hypot(b.air.gust(j)) * 0.5f32.sqrt() };
        let w = waves::Ways::new(g).storms(g, &sea, |i| if inside[i].is_some() { 0.06 } else { 3.0 }, wind, |i| inside[i].is_some());
        let mut off = vec![];
        for (k, x) in seas.iter().enumerate() {
            let on: Vec<usize> = (0..g.n).filter(|&i| inside[i] == Some(k)).collect();
            let mean = |f: &dyn Fn(usize) -> f32| on.iter().map(|&i| f(i)).sum::<f32>() / on.len() as f32;
            let deep = 1000.0 * mean(&|i| w[i].unwrap().reach());
            eprintln!("{:17} {:3} cells, wind {:4.1} m/s, power {:.2}: {deep:3.0} m, really {:3.0}", x.0, on.len(), mean(&wind), mean(&|i| w[i].unwrap().power()), x.5);
            // The Yellow River fills the Bohai.
            if x.0 != "Bohai" { off.push((deep / x.5).ln()); }
        }
        let n = off.len() as f32;
        let (bias, rms) = (off.iter().sum::<f32>() / n, (off.iter().map(|x| x * x).sum::<f32>() / n).sqrt());
        eprintln!("{:.2} times as deep as they are, off by a factor of {:.2}", bias.exp(), rms.exp());
        assert!(rms.exp() < 1.45, "off by a factor of {:.2}", rms.exp());
    }
    /// The satellite view had one colour for each biome, with a sharp border around it and hardly any variety inside.
    #[test]
    fn ground_changes_colour_as_gradually_and_as_much_as_on_the_real_earth() {
        use crate::atlas::{Atlas, Water};
        let (_, f) = settled(5);
        let a = Atlas::new(&f, 384, 1);
        let n = a.cube.n;
        // Brightness of land that is neither snow nor beside water.
        let light = |i: usize| (a.water[i] == Water::Land && a.snow[i] < 25 && a.coast[i] > 40.0).then(|| a.color[i][..3].iter().map(|&x| x as f32).sum::<f32>() / 3.0);
        // From one pixel to the next, where the biome changes and where it does not.
        let mut step = [(0.0, 0.0); 2];
        for i in (0..a.cube.len()).filter(|i| i % n + 1 < n) {
            if let (Some(x), Some(y)) = (light(i), light(i + 1)) {
                let k = &mut step[(a.biome[i] != a.biome[i + 1]) as usize];
                (k.0, k.1) = (k.0 + (x - y).abs(), k.1 + 1.0);
            }
        }
        let [inside, across] = step.map(|k| k.0 / k.1);
        // Between squares of some 120 km, one, two and four apart.
        const SIDE: usize = 5;
        let m = n / SIDE;
        let squares: Vec<Option<f32>> = (0..6 * m * m).map(|k| {
            let (face, y, x) = (k / (m * m), k / m % m, k % m);
            let all: Vec<f32> = (0..SIDE * SIDE).filter_map(|j| light(face * n * n + (y * SIDE + j / SIDE) * n + x * SIDE + j % SIDE)).collect();
            (all.len() > SIDE * SIDE * 9 / 10).then(|| all.iter().sum::<f32>() / all.len() as f32)
        }).collect();
        let change = [1, 2, 4].map(|d| {
            let all: Vec<f32> = (0..squares.len()).filter(|k| k % m + d < m).filter_map(|k| Some((squares[k]? - squares[k + d]?).abs())).collect();
            all.iter().sum::<f32>() / all.len() as f32
        });
        eprintln!("a step changes brightness by {inside:.2} within a biome and {across:.2} between two; 120, 240 and 480 km change it by {change:.1?}");
        assert!(across < 1.6 * inside, "biomes have borders: {across:.2} across them, {inside:.2} elsewhere");
        // Measured in NASA's Blue Marble for July.
        for (ours, real) in change.into_iter().zip([7.0, 10.4, 14.3]) {
            assert!((0.75..1.3).contains(&(ours / real)), "over one of the distances brightness changes by {ours:.1}, on the real Earth by {real}");
        }
    }

    /// Which squares of 0.6 degrees are land, one bit each, from the north and the date line on: the dark pixels of NASA's Blue Marble are water, and
    /// water of less than 17,000 km2 counts as land.
    const REAL_LAND: &[u8] = include_bytes!("real_land.bin");
    /// The real land in cells, without a climate, and the ordinary ground of a made-up planet.
    fn real_land(level: u32) -> crate::history::Frame {
        use crate::history::{Frame, F};
        let mut s = earth(level);
        let g = s.g.clone();
        for i in 0..g.n {
            let (p, (e, n)) = (g.pos[i], g.pos[i].east_north());
            // Half of the cell or more.
            let on = (0..61).filter(|&k| {
                let (r, t) = ((k as f32 / 61.0).sqrt() * 0.52 * g.dx / R_EARTH, k as f32 * 2.399_963);
                let (lat, lon) = (p + e * (r * t.cos()) + n * (r * t.sin())).norm().lat_lon();
                let (y, x) = ((((90.0 - lat) / 0.6) as usize).min(299), (((lon + 180.0) / 0.6) as usize).min(599));
                REAL_LAND[y * 75 + x / 8] >> (x % 8) & 1 == 1
            }).count();
            s.sea[i] = on < 31;
            s.z[i] = if s.sea[i] { -3.0 } else { 0.4 };
        }
        let mut f = Frame::of(&s);
        for (x, v) in [(F::Sed, 1.0), (F::Sand, 0.33), (F::Delta, 0.0), (F::Lake, 0.0), (F::Valley, 0.0), (F::Fjord, 0.0)] {
            f.f[x as usize].fill(v);
        }
        f.marks.fill(0);
        // Where ice sheets lay, and the troughs that they left.
        (0..g.n).for_each(|i| f.f[F::Glacial as usize][i] = if icy(g.pos[i]) { 1.5 } else { 0.0 });
        (0..g.n).for_each(|i| f.f[F::Dug as usize][i] = if icy(g.pos[i]) { 0.3 } else { 0.0 });
        f
    }
    /// Places that the last ice age covered with ice, and places that it did not.
    const LAST_ICE_AGE: [(&str, f32, f32, bool); 48] = [
        ("Quebec", 54.0, -70.0, true), ("Ontario", 50.0, -88.0, true), ("Winnipeg", 50.0, -97.0, true), ("Toronto", 44.0, -79.0, true), ("Chicago", 42.0, -88.0, true),
        ("Edmonton", 53.5, -113.5, true), ("British Columbia", 54.0, -125.0, true), ("Baffin", 68.0, -70.0, true), ("Halifax", 45.0, -64.0, true),
        ("Newfoundland", 48.5, -56.0, true), ("Keewatin", 63.0, -97.0, true), ("Bergen", 60.4, 7.0, true), ("Stockholm", 59.3, 17.0, true), ("Finland", 62.0, 26.0, true),
        ("Scotland", 57.0, -4.0, true), ("Ireland", 53.3, -7.0, true), ("Riga", 57.0, 25.0, true), ("Berlin", 53.0, 13.0, true), ("St Petersburg", 60.0, 32.0, true),
        ("Iceland", 65.0, -18.0, true), ("Greenland", 65.0, -50.0, true), ("Patagonia", -48.0, -73.0, true), ("Alaska's coast", 61.0, -145.0, true),
        ("Hudson Bay", 59.0, -85.0, true), ("Barents Sea", 74.0, 38.0, true),
        ("Moscow", 55.0, 40.0, false), ("Paris", 48.5, 2.5, false), ("Omsk", 55.0, 73.0, false), ("Yakutsk", 62.0, 130.0, false), ("Irkutsk", 52.0, 104.0, false),
        ("Fairbanks", 65.0, -148.0, false), ("Chersky", 68.0, 160.0, false), ("Verkhoyansk", 67.0, 133.0, false), ("Washington", 39.0, -77.0, false),
        ("St Louis", 38.6, -90.0, false), ("Denver", 40.0, -104.0, false), ("Beijing", 40.0, 116.0, false), ("Hokkaido", 43.0, 142.5, false), ("Tasmania", -42.0, 147.0, false),
        ("Buenos Aires", -35.0, -59.0, false), ("Hungary", 47.0, 19.0, false), ("Kiev", 50.5, 30.5, false), ("Tibet", 33.0, 90.0, false), ("Mongolia", 47.0, 105.0, false),
        ("Barrow", 70.0, -156.0, false), ("New Zealand's north", -38.0, 176.0, false), ("Putorana", 67.0, 100.0, false), ("Bering Strait", 65.0, -170.0, false),
    ];
    /// Shallow seas: south, north, west, east, depth in km (from memory).
    const SHALLOW: [(f32, f32, f32, f32, f32); 13] = [
        (51.0, 64.0, -95.0, -76.0, 0.10), (66.0, 81.0, 15.0, 60.0, 0.23), (66.0, 78.0, 60.0, 100.0, 0.11), (51.0, 61.0, -4.0, 9.0, 0.09), (53.0, 66.0, 14.0, 31.0, 0.055),
        (56.0, 72.0, -180.0, -155.0, 0.05), (62.0, 72.0, 160.0, 180.0, 0.05), (68.0, 77.0, 100.0, 180.0, 0.05), (66.0, 80.0, -125.0, -62.0, 0.25), (45.0, 51.0, -68.0, -52.0, 0.12),
        (50.0, 60.0, -10.0, -4.0, 0.12), (43.0, 46.0, -71.0, -60.0, 0.10), (52.0, 60.0, -60.0, -54.0, 0.2),
    ];
    /// Ice with the climate of today's Earth as it was measured, and with that made as much colder as an ice age. Ice once formed only where snow outlasts the summer on bare
    /// ground, so Canada and Scandinavia had none.
    #[test]
    fn todays_ice_lies_where_it_does_and_melts_when_it_should() {
        for level in [4, 5, 6] {
            let mut s = Sim::new(Params { level, seed: 1, t_start: 0.0, impact_flux: 0.0, known_impacts: false, ..Default::default() });
            let g = s.g.clone();
            let squares: Vec<(V3, &[u8])> = CLIMATES.chunks_exact(8).map(|r| (V3::from_lat_lon(88.5 - 3.0 * r[0] as f32, 3.0 * r[1] as f32 - 178.5), r)).collect();
            s.sea_level = 0.0;
            s.ice.fill(0.0);
            for x in &mut s.seasons {
                x.rain = vec![0.0; g.n];
            }
            // Summer comes when it does.
            s.air.cycle = s.cg.pos.iter().map(|p| [10.0 * p.y.signum(), 0.0]).collect();
            for i in 0..g.n {
                let (lat, lon) = g.pos[i].lat_lon();
                let (y, x) = ((((90.0 - lat) / 0.6) as usize).min(299), (((lon + 180.0) / 0.6) as usize).min(599));
                s.sea[i] = REAL_LAND[y * 75 + x / 8] >> (x % 8) & 1 == 0;
                s.z[i] = if !s.sea[i] { 0.3 } else { SHALLOW.iter().find(|b| lat > b.0 && lat < b.1 && lon > b.2 && lon < b.3).map_or(-3.7, |b| -b.4) };
                let r = squares.iter().max_by(|a, b| a.0.dot(g.pos[i]).total_cmp(&b.0.dot(g.pos[i]))).unwrap().1;
                let short = |k: usize| u16::from_le_bytes([r[k], r[k + 1]]) as f32 / 1000.0;
                s.temp[i] = r[2] as i8 as f32 / 2.0;
                s.swing[i] = r[3] as f32 / 5.0;
                // Rain falls at so many metres a year in the northern summer half and in the other.
                (s.seasons[0].rain[i], s.seasons[1].rain[i]) = (2.0 * short(4), 2.0 * short(6));
            }
            // The ice of today, grown from nothing: Greenland 1.7 and Antarctica 13.9 million km2, and some 0.7 in all other places together (from memory).
            s.precip = (0..g.n).map(|i| 0.5 * (s.seasons[0].rain[i] + s.seasons[1].rain[i])).collect();
            let today = s.ice_today(&s.precip);
            // Where the air takes most of what falls, ice can only have the rest. Rivers must never get less than no water, not even by a rounding error.
            let rest: Vec<f32> = s.precip.iter().map(|x| 0.3 * x).collect();
            let thirsty = s.ice_today(&rest);
            assert!((0..g.n).all(|i| s.precip[i] >= today.gain[i] && rest[i] >= thirsty.gain[i]) && thirsty.gained < 0.5 * today.gained, "ice takes more water than there is");
            let of = |on: &dyn Fn(f32, f32) -> bool| (0..g.n).filter(|&i| { let (lat, lon) = g.pos[i].lat_lon(); today.thick[i] > 0.0 && on(lat, lon) }).map(|i| g.area[i] / 1e6).sum::<f32>();
            let greenland = |lat: f32, lon: f32| lat > 58.0 && (-74.0..-10.0).contains(&lon);
            let (green, south, other) = (of(&greenland), of(&|lat, _| lat < -60.0), of(&|lat, lon| lat > -60.0 && !greenland(lat, lon)));
            eprintln!("cells of {:.0} km: today ice covers {green:.1} million km2 of Greenland, {south:.1} of Antarctica and {other:.1} of other land; {:.0} km3 a year form, {:.0} melt, {:.0} break off", g.dx, today.gained, today.melted, today.calved);
            assert!((1.2..2.9).contains(&green) && (12.5..15.0).contains(&south) && other < 1.2, "ice covers {green:.1} million km2 of Greenland, {south:.1} of Antarctica and {other:.1} of other land");
            // The temperatures measured there are those on top of the ice, so give it the height it has. Greenland's ice goes for good once the planet is 1.6 C warmer (0.8 to 3.2, Robinson et
            // al. 2012), and more than 70% of Antarctica's at 6 to 9 C (Garbe et al. 2020), which is more in the far south itself.
            let (cold, none) = (s.temp.clone(), s.ice.clone());
            s.ice = (0..g.n).map(|i| { let (lat, lon) = g.pos[i].lat_lon(); if greenland(lat, lon) || lat < -60.0 { today.thick[i] } else { 0.0 } }).collect();
            let left: Vec<[f32; 2]> = (0..13).map(|warmer| {
                s.temp = cold.iter().map(|t| t + warmer as f32).collect();
                let ice = s.ice_today(&s.precip);
                [58.0, -90.0].map(|low| (0..g.n).filter(|&i| ice.thick[i] > 0.0 && (low..low + 32.0).contains(&g.pos[i].lat_lon().0)).map(|i| g.area[i] / 1e6).sum())
            }).collect();
            (s.temp, s.ice) = (cold, none);
            let half = (0..13).find(|&k| left[k][0] < 0.5 * left[0][0]).unwrap_or(13);
            let gone = 1.0 - left[9][1] / left[0][1];
            eprintln!("cells of {:.0} km: {:.1} million km2 of ice last in the north, half of it until it is {half} C warmer, and {:.1} in the south, of which {:.0}% go at 9 C", g.dx, left[0][0], left[0][1], 100.0 * gone);
            // Greenland has 2.2 million km2 of land with 1.7 of ice, and a cell has all or nothing. With some of Baffin and Ellesmere that comes to 2.5 on cells of 240 km.
            assert!((0.9..2.7).contains(&left[0][0]) && (12.5..15.0).contains(&left[0][1]), "today's ice does not last: {left:.1?}");
            // Greenland is only a few cells wide on the coarsest grid, and all of its ice lies high.
            assert!((1..=if level == 4 { 9 } else { 5 }).contains(&half) && left[9][0] < 0.2, "Greenland's ice melts too early or too late: {left:.1?}");
            // That is too little. It was 40% while ice melted as if any day could be 5 C warmer or colder than usual, but then it melted too fast in Greenland, where stakes measure it. Ice shelves that melt from below
            // are not in here either, nor how much darker the planet is without the ice.
            assert!((0.02..0.7).contains(&gone), "Antarctica's ice melts too early or too late: {left:.1?}");
        }
    }
    /// Where ice sheets lay in the ice ages, roughly.
    fn icy(q: V3) -> bool {
        let (lat, lon) = q.lat_lon();
        lat > 43.0 && (-170.0..-50.0).contains(&lon) || lat > 52.0 && (-50.0..60.0).contains(&lon) || lat > 70.0 || lat < -42.0
    }
    /// Coasts between the cells are made up. They must be about as crinkly as real ones, and as different from each other, whatever the size of the cells.
    #[test]
    fn coasts_are_as_ragged_as_on_the_real_earth() {
        // Pixels of shore in squares of 500 km at random coasts, in the smoothest tenth, quarter, half and so on, and how many pieces of land there
        // are. Counted in NASA's Blue Marble with the rules of `coasts`: 197 squares that never lay under ice sheets and 52 that did.
        const REAL: [([f32; 5], f32); 2] = [([83.0, 102.0, 137.0, 212.0, 293.0], 6.8), ([115.0, 145.0, 210.0, 288.0, 367.0], 7.4)];
        for level in [5, 7] {
            let f = real_land(level);
            let all = crate::atlas::coasts(&f, 1);
            for (ice, (real, pieces)) in [false, true].into_iter().zip(REAL) {
                let on: Vec<_> = all.iter().filter(|x| icy(x.0) == ice).collect();
                let mut shore: Vec<f32> = on.iter().map(|x| x.1 as f32).collect();
                shore.sort_by(f32::total_cmp);
                let ours = [0.1, 0.25, 0.5, 0.75, 0.9].map(|s| shore[(shore.len() as f32 * s) as usize]);
                let land = on.iter().map(|x| x.2 as f32).sum::<f32>() / on.len() as f32;
                eprintln!("cells of {:.0} km, {} coasts, once under ice: {ice}. {ours:.0?} pixels of shore, really {real:.0?}; {land:.1} pieces of land, really {pieces}", f.grid.dx, on.len());
                assert!((ours[2] / real[2]).ln().abs() < 0.2, "half of the coasts are longer than {:.0} pixels, really {:.0}", ours[2], real[2]);
                for (a, b) in ours.into_iter().zip(real) {
                    assert!((a / b).ln().abs() < 0.32, "coasts are {ours:.0?} pixels long, really {real:.0?}");
                }
                assert!(land > 0.4 * pieces && land < 1.5 * pieces, "{land:.1} pieces of land lie in a square, really {pieces}");
            }
        }
    }

    /// The finer the ruler the longer the coast, and by as much as on the real Earth, whatever the size of the cells. Coasts that lay under ice grow by more.
    #[test]
    fn coasts_grow_with_finer_rulers_as_real_ones_do() {
        const RULERS: [f32; 4] = [60.0, 120.0, 240.0, 480.0];
        let real = |q: V3| {
            let (lat, lon) = q.lat_lon();
            let (y, x) = ((((90.0 - lat) / 0.6) as usize).min(299), (((lon + 180.0) / 0.6) as usize).min(599));
            REAL_LAND[y * 75 + x / 8] >> (x % 8) & 1 == 1
        };
        // Never and once under ice.
        let grown = |x: [Vec<f32>; 2]| x.map(|x| [0, 1, 2].map(|k| x[k] / x[3]));
        let truth = grown(crate::atlas::rulers(real, |q| icy(q) as usize, &RULERS));
        eprintln!("really {truth:.2?} times as long as with the widest ruler, never and once under ice");
        assert!((truth[0][0] - 1.42).abs() < 0.04 && (truth[1][0] - 1.75).abs() < 0.05, "the real coasts are measured wrongly: {truth:.2?}");
        for level in [5, 7] {
            let f = real_land(level);
            let clock = std::time::Instant::now();
            let ours = grown(crate::atlas::rulers(crate::atlas::drawn(&f, 1), |q| icy(q) as usize, &RULERS));
            eprintln!("{:.1} s", clock.elapsed().as_secs_f32());
            for ((ice, truth), ours) in [false, true].into_iter().zip(truth).zip(ours) {
                eprintln!("cells of {:.0} km, once under ice: {ice}: {ours:.2?}", f.grid.dx);
                for (a, b) in ours.into_iter().zip(truth) {
                    assert!((a / b).ln().abs() < 0.17, "once under ice: {ice}. With finer rulers coasts are {ours:.2?} times as long, really {truth:.2?}");
                }
            }
        }
    }

    /// Rivers swell and shrink with rain, snow and what the ground holds back.
    #[test]
    fn rivers_run_in_their_seasons() {
        // The land each river drains, roughly, as degrees of latitude and longitude. Then the share of its water that comes from April to September, and in the
        // wettest six months on end. From monthly means of gauges near the mouths, as French Wikipedia gives them from GRDC and others.
        const RIVERS: [(&str, [f32; 4], f32, f32); 46] = [
            ("Lena", [52.0, 72.0, 105.0, 130.0], 0.851, 0.913), ("Yenisei", [50.0, 70.0, 85.0, 105.0], 0.794, 0.830),
            ("Ob", [50.0, 67.0, 60.0, 85.0], 0.776, 0.821), ("Mackenzie", [54.0, 68.0, -135.0, -110.0], 0.742, 0.794),
            ("Yukon", [60.0, 67.0, -165.0, -135.0], 0.774, 0.848), ("Kolyma", [62.0, 69.0, 145.0, 162.0], 0.918, 0.957),
            ("Indigirka", [64.0, 71.0, 140.0, 148.0], 0.957, 0.987), ("Yana", [64.0, 71.0, 130.0, 140.0], 0.975, 0.994),
            ("Amur", [44.0, 55.0, 110.0, 140.0], 0.751, 0.863), ("Volga", [50.0, 61.0, 33.0, 58.0], 0.725, 0.725),
            ("Pechora", [62.0, 68.0, 52.0, 62.0], 0.830, 0.883), ("Northern Dvina", [59.0, 64.0, 40.0, 52.0], 0.782, 0.782),
            ("Don", [47.0, 53.0, 37.0, 44.0], 0.714, 0.774), ("Dnieper", [47.0, 55.0, 27.0, 36.0], 0.552, 0.653),
            ("Ural", [50.0, 54.0, 52.0, 60.0], 0.877, 0.877), ("Danube", [43.0, 49.0, 10.0, 28.0], 0.555, 0.598),
            ("Rhine", [47.0, 52.0, 6.0, 10.0], 0.469, 0.568), ("Loire", [45.0, 48.0, 0.0, 5.0], 0.320, 0.764),
            ("Ebro", [40.0, 43.0, -4.0, 1.0], 0.411, 0.672), ("Po", [44.0, 47.0, 7.0, 12.0], 0.491, 0.528),
            ("Ganges", [24.0, 31.0, 75.0, 88.0], 0.753, 0.896), ("Brahmaputra", [26.0, 31.0, 82.0, 97.0], 0.756, 0.835),
            ("Indus", [30.0, 36.0, 70.0, 80.0], 0.848, 0.860), ("Irrawaddy", [21.0, 28.0, 94.0, 98.0], 0.706, 0.812),
            ("Mekong", [15.0, 30.0, 98.0, 107.0], 0.685, 0.859), ("Yangtze", [26.0, 34.0, 92.0, 118.0], 0.677, 0.713),
            ("Xi Jiang", [22.0, 26.0, 103.0, 112.0], 0.792, 0.802), ("Godavari", [17.0, 21.0, 74.0, 82.0], 0.836, 0.966),
            ("Blue Nile", [9.0, 13.0, 35.0, 39.0], 0.747, 0.928), ("Senegal", [11.0, 16.0, -12.0, -7.0], 0.447, 0.941),
            ("Chari", [7.0, 12.0, 15.0, 22.0], 0.341, 0.872), ("Ubangi", [3.0, 8.0, 18.0, 27.0], 0.474, 0.799),
            ("Congo", [-12.0, 5.0, 14.0, 30.0], 0.440, 0.561), ("Orinoco", [3.0, 9.0, -72.0, -62.0], 0.657, 0.788),
            ("Magdalena", [2.0, 9.0, -77.0, -73.0], 0.495, 0.591), ("Amazon", [-14.0, 2.0, -76.0, -55.0], 0.599, 0.616),
            ("Tocantins", [-16.0, -5.0, -50.0, -46.0], 0.425, 0.813), ("Xingu", [-14.0, -4.0, -55.0, -51.0], 0.479, 0.858),
            ("Sao Francisco", [-20.0, -10.0, -46.0, -41.0], 0.384, 0.703), ("Parana", [-27.0, -16.0, -58.0, -45.0], 0.472, 0.577),
            ("Uruguay", [-31.0, -27.0, -57.0, -50.0], 0.557, 0.620), ("Mississippi", [31.0, 49.0, -110.0, -80.0], 0.515, 0.651),
            ("Ohio", [36.0, 41.0, -88.0, -78.0], 0.420, 0.749), ("Columbia", [43.0, 51.0, -122.0, -111.0], 0.680, 0.692),
            ("Fraser", [50.0, 54.0, -125.0, -118.0], 0.775, 0.785), ("Murray", [-37.0, -28.0, 142.0, 150.0], 0.443, 0.746),
        ];
        let s = settled(5).0;
        let (first, g) = (s.first_half(), s.g.clone());
        let (mut off, mut off_max, mut mean, mut n) = (0.0, 0.0, [0.0; 2], 0.0);
        for (name, [south, north, west, east], real, peak) in RIVERS {
            let (mut all, mut warm) = (0.0, 0.0);
            for i in (0..g.n).filter(|&i| !s.sea[i]) {
                let (lat, lon) = g.pos[i].lat_lon();
                if (south..north).contains(&lat) && (west..east).contains(&lon) {
                    let w = s.spare[i].max(0.0) * g.area[i];
                    (all, warm) = (all + w, warm + w * first[i]);
                }
            }
            assert!(all > 0.0, "{name} has no water");
            let ours = warm / all;
            eprintln!("{name:16} April to September {ours:.2}, really {real:.2}; wetter half {:.2}, really {peak:.2}", ours.max(1.0 - ours));
            off += (ours - real).powi(2);
            off_max += (ours.max(1.0 - ours) - peak).powi(2);
            mean[0] += ours.max(1.0 - ours);
            mean[1] += peak;
            n += 1.0;
        }
        let (off, off_max, mean) = ((off / n).sqrt(), (off_max / n).sqrt(), mean.map(|x| x / n));
        eprintln!("RMS error {off:.3} from April to September, {off_max:.3} in the wetter half; wetter half on average {:.3}, really {:.3}", mean[0], mean[1]);
        // The water of the largest rivers takes months to reach the sea, which is left out. So some real ones swell later and flow a little more evenly.
        assert!((mean[0] - mean[1]).abs() < 0.05, "rivers get {:.2} of their water in the wetter half of the year, really {:.2}", mean[0], mean[1]);
        assert!(off_max < 0.14, "the share of water in the wetter half of the year is off by {off_max:.3}");
    }

    /// The measured climate of all land, 1991-2020, in 2,509 squares of 3 degrees: row from the north, column from the date line, twice the yearly mean in C,
    /// five times how much the warmest month is warmer, and the rain of the summer and the winter half of the year in mm (April to September is summer in the
    /// north, as in the model; the six warmest months would split the rains of the Sahel, which come after the heat). Averaged from the data of
    /// Beck et al. 2023 (CC BY 4.0), doi:10.1038/s41597-023-02549-6.
    const CLIMATES: &[u8] = include_bytes!("real_climate.bin");
    /// Koeppen's zones as far as means, swings and half-years of rain can tell them apart: ice, tundra, desert, steppe, then tropical, mild and cold
    /// lands, each with dry winters, dry summers or neither.
    fn zone(temp: f32, swing: f32, warm: f32, cold: f32) -> usize {
        let (rain, share) = (warm + cold, warm / (warm + cold).max(1e-6));
        let need = 0.02 * temp + if share > 0.7 { 0.28 } else if share < 0.3 { 0.0 } else { 0.14 };
        let season = if share > 0.75 { 0 } else if share < 0.35 { 1 } else { 2 };
        match (temp + swing, temp - swing) {
            (w, _) if w < 0.0 => 0,
            (w, _) if w < 10.0 => 1,
            _ if rain < 0.5 * need => 2,
            _ if rain < need => 3,
            (_, c) if c > 18.0 => 4 + season,
            (_, c) if c > 0.0 => 7 + season,
            _ => 10 + season,
        }
    }
    /// The 41 places and the squares of rain say how far off the climate is. This says how much of the land has the climate it should have.
    #[test]
    fn most_land_has_about_its_real_climate() {
        const NAMES: [&str; 13] = ["ice", "tundra", "desert", "steppe", "tropical, dry winters", "tropical, dry summers", "tropical, wet", "mild, dry winters", "mild, dry summers", "mild, wet", "cold, dry winters", "cold, dry summers", "cold, wet"];
        // Kinds that differ only in their dry season.
        let kind = |z: usize| if z < 4 { z } else { 4 + (z - 4) / 3 };
        let (s, f) = settled(5);
        let mut table = [[0f32; 13]; 13];
        let mut off = [0f32; 5];
        // Share of the rain that falls in the warm half of the year: cold, mild and tropical land, each with its area, error and squared error.
        let mut timing = [[0f32; 3]; 3];
        // The warmest month on land north of 45 degrees without ice sheets: area, error and squared error.
        let mut summers = [0f32; 3];
        for r in CLIMATES.chunks_exact(8) {
            let (lat, lon) = (88.5 - 3.0 * r[0] as f32, 3.0 * r[1] as f32 - 178.5);
            let i = s.g.nearest(V3::from_lat_lon(lat, lon)) as usize;
            // The drawn coasts are rough.
            if s.sea[i] {
                continue;
            }
            let short = |k: usize| u16::from_le_bytes([r[k], r[k + 1]]) as f32 / 1000.0;
            let real = (r[2] as i8 as f32 / 2.0, r[3] as f32 / 5.0, short(4), short(6));
            let x = crate::biome::Site::of(&f, i);
            let ours = (x.temp, x.swing, x.rain * x.summer, x.rain * (1.0 - x.summer));
            let a = lat.to_radians().cos();
            table[zone(real.0, real.1, real.2, real.3)][zone(ours.0, ours.1, ours.2, ours.3)] += a;
            let wet = ((ours.2 + ours.3 + 0.05) / (real.2 + real.3 + 0.05)).ln();
            for (sum, v) in off.iter_mut().zip([a, a * (ours.0 - real.0), a * (ours.0 - real.0).powi(2), a * (ours.1 - real.1).powi(2), a * wet.powi(2)]) {
                *sum += v;
            }
            let hot = ours.0 + ours.1 - real.0 - real.1;
            if lat > 45.0 && real.0 + real.1 > 0.0 {
                summers.iter_mut().zip([a, a * hot, a * hot * hot]).for_each(|(sum, v)| *sum += v);
            }
            // Where hardly any rain falls its timing is chance.
            if real.2 + real.3 > 0.1 && ours.2 + ours.3 > 0.1 {
                let (late, t) = (x.summer - real.2 / (real.2 + real.3), &mut timing[(real.0 > 5.0) as usize + (real.0 > 18.0) as usize]);
                t.iter_mut().zip([a, a * late, a * late * late]).for_each(|(sum, v)| *sum += v);
            }
        }
        let all = off[0];
        let [_, bias, temp, swing, rain] = off.map(|x| x / all);
        let mut kinds = [[0f32; 7]; 7];
        for (r, row) in table.iter().enumerate() {
            row.iter().enumerate().for_each(|(o, x)| kinds[kind(r)][kind(o)] += x / all);
            let here: f32 = table.iter().map(|q| q[r]).sum();
            let real: f32 = row.iter().sum();
            let mut most: Vec<usize> = (0..13).filter(|&o| o != r && row[o] > 0.1 * real).collect();
            most.sort_by(|a, b| row[*b].total_cmp(&row[*a]));
            eprintln!("{:22} {:4.1}% of the land, here {:4.1}%; {:3.0}% of it right{}", NAMES[r], 100.0 * real / all, 100.0 * here / all, 100.0 * row[r] / real.max(1e-6),
                most.iter().map(|&o| format!(", {:.0}% {}", 100.0 * row[o] / real, NAMES[o])).collect::<String>());
        }
        let exact = (0..13).map(|k| table[k][k]).sum::<f32>() / all;
        let right: f32 = (0..7).map(|k| kinds[k][k]).sum();
        // What zones of the same sizes thrown down at random would get right (Cohen's kappa).
        let luck: f32 = (0..7).map(|k| kinds[k].iter().sum::<f32>() * kinds.iter().map(|q| q[k]).sum::<f32>()).sum();
        let kappa = (right - luck) / (1.0 - luck);
        eprintln!("{:.0}% of the land in the right one of 7 kinds (kappa {kappa:.2}), {:.0}% in the right one of 13 zones", 100.0 * right, 100.0 * exact);
        eprintln!("mean {bias:+.1} C, RMS error {:.1} C; swing {:.1} C; rain a factor of {:.2}", temp.sqrt(), swing.sqrt(), rain.sqrt().exp());
        for ([a, late, square], name) in timing.iter().zip(["cold", "mild", "warm"]) {
            eprintln!("rain that falls in the warm half of the year, {name} land: off by {:+.0}%, RMS error {:.0}%", 100.0 * late / a, 100.0 * (square / a).sqrt());
        }
        let [a, _, square] = [0, 1, 2].map(|k| timing.iter().map(|t| t[k]).sum::<f32>());
        let timing = (square / a).sqrt();
        eprintln!("rain that falls in the warm half of the year, all land: RMS error {:.0}%", 100.0 * timing);
        // Whether ice lasts hangs on the summer.
        let (cool, summer) = (summers[1] / summers[0], (summers[2] / summers[0]).sqrt());
        eprintln!("warmest month north of 45 degrees: off by {cool:+.1} C, RMS error {summer:.1} C");
        assert!(cool.abs() < 2.9 && summer < 4.9, "the warmest month north of 45 degrees is off by {cool:+.1} C, RMS error {summer:.1} C");
        // Where it stands now, with a little room.
        assert!(timing < 0.2, "the share of the rain that falls in the warm half of the year is {:.0}% off", 100.0 * timing);
        assert!(kappa > 0.48 && exact > 0.46, "{:.0}% of the land has the right climate, kappa {kappa:.2}", 100.0 * exact);
        assert!(temp.sqrt() < 5.8 && swing.sqrt() < 3.6 && rain.sqrt().exp() < 2.2, "off by {:.1} C, {:.1} C and a factor of {:.2}", temp.sqrt(), swing.sqrt(), rain.sqrt().exp());
    }
    /// The biomes of a map of the Earth, from its simulated climate and plants. The map is coarse and its climate is not exact, so most places
    /// need only fall in one of a few neighbouring kinds.
    #[test]
    fn earth_has_its_real_biomes() {
        use crate::biome::{Biome::*, Site};
        let (s, f) = settled(5);
        let places: [(&str, f32, f32, &[crate::biome::Biome]); 30] = [
            ("Amazon", -5.0, -62.0, &[Rainforest, MonsoonForest]), ("Congo", 0.0, 22.0, &[Rainforest, MonsoonForest]), ("Borneo", 1.0, 114.0, &[Rainforest]),
            ("Thailand", 16.0, 103.0, &[MonsoonForest, DryForest, Savanna]), ("Central India", 22.0, 79.0, &[MonsoonForest, DryForest, Savanna, ThornScrub]),
            ("Cerrado", -12.0, -48.0, &[Savanna, DryForest, MonsoonForest]), ("Angola", -11.0, 20.0, &[Savanna, DryForest, MonsoonForest]), ("Sahel", 13.0, 10.0, &[Savanna, TropicalGrass, ThornScrub]),
            ("Sahara", 23.0, 10.0, &[DuneSea, StonyDesert, RockyDesert]), ("Arabia", 22.0, 48.0, &[DuneSea, StonyDesert, RockyDesert]), ("Central Australia", -25.0, 130.0, &[DuneSea, StonyDesert, SemiDesert, ThornScrub]),
            ("Gobi", 43.0, 106.0, &[ColdDesert, ColdScrub, ColdSteppe, Steppe, DuneSea, Puna]), ("Tibet", 33.0, 88.0, &[AlpineMeadow, Puna, AlpineRock, PolarDesert, FrostBarrens]), ("Kazakhstan", 48.0, 67.0, &[Steppe, ColdSteppe, ColdScrub, ColdDesert, DuneSea]),
            ("Great Plains", 42.0, -100.0, &[Prairie, Steppe, ForestSteppe, DryPine, Mixed]), ("Tennessee", 36.0, -86.0, &[Broadleaf, Laurel]), ("Germany", 51.0, 11.0, &[Broadleaf, Mixed]), ("Belarus", 54.0, 28.0, &[Broadleaf, Mixed]),
            ("Quebec", 53.0, -72.0, &[DarkTaiga, Mixed, CoolRainforest]), ("Manitoba", 55.0, -97.0, &[DarkTaiga, LightTaiga, ForestTundra, Mixed]), ("Western Siberia", 61.0, 75.0, &[DarkTaiga, LightTaiga, Mixed]), ("Yakutia", 63.0, 125.0, &[LightTaiga, DarkTaiga, ForestTundra]),
            ("Taymyr", 73.0, 100.0, &[MossTundra, ShrubTundra, PolarDesert, FrostBarrens]), ("Nunavut", 67.0, -98.0, &[MossTundra, ShrubTundra, ForestTundra, PolarDesert]), ("Spain", 39.5, -4.0, &[WinterRainScrub, WinterRainWood, DryPine, Steppe, Laurel]),
            ("Greenland", 72.0, -40.0, &[IceSheet, Glacier]), ("Antarctica", -80.0, 60.0, &[IceSheet, Glacier]), ("Uruguay", -32.0, -56.0, &[Pampas, Laurel]), ("Pacific", 0.0, -150.0, &[WarmOcean]), ("Weddell Sea", -72.0, -40.0, &[SeaIce, PolarOcean]),
        ];
        let mut right = 0;
        for (name, lat, lon, real) in places {
            let i = s.g.nearest(V3::from_lat_lon(lat, lon)) as usize;
            let x = Site::of(&f, i);
            let ok = real.contains(&x.biome());
            right += ok as usize;
            eprintln!("{} {name:18} {:18} {:5.1} C +-{:4.1}, {:.2} m, {:.0}% in the warm half, forest {:.2}, green {:.2}", if ok { "  " } else { "NO" }, x.biome().info().name, x.temp, x.swing, x.rain, x.summer * 100.0, x.wood, x.veg);
        }
        for (b, share) in crate::biome::shares(&f) {
            eprintln!("{:5.1}% {}", share * 100.0, b.info().name);
        }
        // 19 when this was written. Most of the others get too much or too little rain, or are some degrees too cold.
        assert!(right >= 17, "only {right} of 30 places have their real biome");
    }

    /// The heat balance knows nothing of these places; only its few constants were fitted to them as a whole. All errors here are root mean
    /// squares, so that places far off count for more and errors either way do not cancel; plain means only guard against a drift of the whole. With
    /// temperature worked out by latitude alone, the errors were 5.3 C for the yearly mean and 4.8 C for the swing, and before the sea had currents
    /// 4.6 and 3.2 C.
    #[test]
    fn real_places_have_about_their_real_climates() {
        let s = settled(5).0;
        // Heat that all seas and the Atlantic carry north, PW, measured from ships as Trenberth & Caron (2001) collect it: Ganachaud & Wunsch
        // (2000), and for the Atlantic at 14.5 and 55 N Klein et al. (1995) and Bacon (1997). There the figure for all seas follows from the
        // balance of the air instead. Good to 0.3 PW at best, 0.6 at 19 S.
        let atlantic = |p: V3| (-98.0..20.0).contains(&p.x.atan2(p.z).to_degrees());
        let mut heat = 0.0;
        for (lat, all, west) in [(-30.0f32, -0.6, 0.35), (-19.0, -0.8, 0.8), (14.5, 1.8, 1.22), (24.0, 1.83, 1.3), (47.0, 0.6, 0.6), (55.0, 0.3, 0.28)] {
            let y = lat.to_radians().sin();
            let [a, b] = [s.air.sea.north(&s.cg, &s.air.mean, y, |_| true), s.air.sea.north(&s.cg, &s.air.mean, y, atlantic)];
            let sum = |v: [f32; 3]| v.iter().sum::<f32>();
            eprintln!("ocean heat at {lat:5.1}: {:5.2} PW ({all}), Atlantic {:5.2} ({west}) | gyres {:5.2} {:5.2}, skimmed {:5.2} {:5.2}, overturning {:5.2} {:5.2}", sum(a), sum(b), a[0], b[0], a[1], b[1], a[2], b[2]);
            heat += ((sum(a) - all).powi(2) + (sum(b) - west).powi(2)) / 12.0;
        }
        let heat = heat.sqrt();
        eprintln!("ocean heat: RMS error {heat:.2} PW");
        assert!(heat < 0.36, "the sea carries heat {heat} PW off what was measured");
        let area = |f: &dyn Fn(usize) -> bool, v: &dyn Fn(usize) -> f32| {
            let on = || (0..s.g.n).filter(|&i| f(i));
            on().map(|i| v(i) * s.g.area[i]).sum::<f32>() / on().map(|i| s.g.area[i]).sum::<f32>()
        };
        eprintln!("{:16} {:>13} {:>13} {:>13}", "", "mean C", "swing C", "rain m/yr");
        let mut sum = [0f32; 8];
        let mut swings = HashMap::new();
        for (name, lat, lon, high, mean, swing, rain) in PLACES {
            let i = s.g.nearest(V3::from_lat_lon(lat, lon)) as usize;
            // Compare at the real height, since cells average over hills.
            let t = s.temp[i] + 6.0 * ((s.z[i]).max(0.0) + 0.7 * if s.sea[i] { 0.0 } else { s.ice[i] } - high);
            eprintln!("{name:16} {mean:6.1} {t:6.1} {swing:6.1} {:6.1} {rain:6.2} {:6.2} {}", s.swing[i], s.precip[i], if s.sea[i] { "sea" } else { "" });
            let log = ((s.precip[i] + 0.05) / (rain + 0.05)).ln();
            for (a, x) in sum.iter_mut().zip([t - mean, (t - mean).powi(2), s.swing[i] - swing, (s.swing[i] - swing).powi(2), log, log * log, 1.0, (s.precip[i] - rain).powi(2)]) {
                *a += x / PLACES.len() as f32;
            }
            // The seasons of the ground, and those of the air above.
            let [now, late] = [0, 1].map(|k| crate::planet::shine::blended(&s.blend[i], |c| s.air.cycle[c][k]));
            swings.insert(name, (s.swing[i], now.hypot(late)));
        }
        let (mean, swing) = (sum[1].sqrt(), sum[3].sqrt());
        eprintln!("mean: off by {:+.1}, RMS error {mean:.1} C; swing: {:+.1}, {swing:.1} C; rain: x{:.2}, RMS factor {:.2}, {:.2} m a year", sum[0], sum[2], sum[4].exp(), sum[5].sqrt().exp(), sum[7].sqrt());
        let globe = s.clim.gmst + s.clim.local;
        eprintln!("planet {globe:.1} C, rain on land {:.2} (0.83), at sea {:.2} (1.05), land evaporates {:.2}", area(&|i| !s.sea[i], &|i| s.precip[i]), area(&|i| s.sea[i], &|i| s.precip[i]), area(&|i| !s.sea[i], &|i| s.evap[i]));
        let belts = BELTS.map(|_| 0.0f32);
        let belts: Vec<f32> = (0..belts.len()).map(|k| area(&|i| ((s.g.pos[i].y.asin().to_degrees() + 90.0) / 15.0) as usize == k, &|i| s.temp[i])).collect();
        eprintln!("by latitude: {}", belts.iter().map(|t| format!("{t:.0}")).collect::<Vec<_>>().join(" "));
        let belt = (belts.iter().zip(BELTS).map(|(a, b)| (a - b).powi(2)).sum::<f32>() / 12.0).sqrt();
        eprintln!("by latitude: RMS error {belt:.1} C");
        assert!(mean < 4.45 && sum[0].abs() < 1.5, "yearly means are {mean} C off (RMS)");
        assert!(swing < 3.0 && sum[2].abs() < 1.6, "swings are {swing} C off (RMS)");
        assert!(sum[5].sqrt().exp() < 2.1 && sum[7].sqrt() < 0.57 && (0.7..1.4).contains(&sum[4].exp()), "rain is off by a factor of {} or {} m a year (RMS), and x{} on the whole", sum[5].sqrt().exp(), sum[7].sqrt(), sum[4].exp());
        assert!(belt < 3.4 && (13.0..16.0).contains(&globe), "belts are {belt} C off (RMS), the planet has {globe} C");
        // Winds from the sea keep western coasts mild; eastern coasts get their winds from the land. The ground will not do here, as some of these cells are land and some sea.
        for (west, east) in [("London", "Goose Bay"), ("Seattle", "Halifax"), ("Lisbon", "Beijing"), ("Los Angeles", "Shanghai")] {
            eprintln!("seasons of the air: {west} {:.1}, {east} {:.1}", swings[west].1, swings[east].1);
            assert!(swings[west].1 < 0.8 * swings[east].1, "{west} {} {east} {}", swings[west].1, swings[east].1);
        }
        assert!(swings["Yakutsk"].0 > 20.0 && swings["Southern Ocean"].0 < 7.0 && swings["Singapore"].0 < 2.0);
    }

    /// Rain and snow over the whole Earth against what was measured. The limits are what the model manages, not what it should: they keep it
    /// from getting worse, so tighten them whenever it gets better. Errors are root mean squares. Those alone would reward rain that is the same everywhere,
    /// which once cost the planet its deserts without a test noticing. So the contrast between wet and dry places counts too, and whether the dry land is
    /// where it should be. With the real winds in place of its own the pattern at sea matched by 0.76, so what is left is mostly the winds: the
    /// model's seas lack the low cloud over cold water that keeps the eastern Pacific dry and sends its rain elsewhere.
    #[test]
    fn rain_falls_about_where_it_really_does() {
        // South, north, west, east.
        const REGIONS: [(&str, f32, f32, f32, f32); 10] = [
            ("Southeast USA", 25.0, 40.0, -95.0, -75.0), ("East China", 25.0, 35.0, 105.0, 120.0), ("Pampas", -35.0, -25.0, -65.0, -50.0), ("Amazon", -10.0, 5.0, -70.0, -50.0),
            ("Congo", -5.0, 5.0, 10.0, 30.0), ("Sahara", 15.0, 30.0, -10.0, 30.0), ("India", 10.0, 30.0, 75.0, 90.0), ("Europe", 45.0, 60.0, 0.0, 30.0),
            ("Siberia", 50.0, 70.0, 60.0, 130.0), ("Australia", -35.0, -15.0, 115.0, 150.0),
        ];
        let s = settled(5).0;
        // Area, area of land and rain in each square.
        let mut squares = vec![[0f32; 3]; 36 * 72];
        for i in 0..s.g.n {
            let p = s.g.pos[i];
            let (lat, lon) = (p.y.clamp(-1.0, 1.0).asin().to_degrees(), p.x.atan2(p.z).to_degrees());
            let at = ((90.0 - lat) / 5.0).min(35.0) as usize * 72 + ((lon + 180.0) / 5.0).min(71.0) as usize;
            let a = s.g.area[i];
            [a, if s.sea[i] { 0.0 } else { a }, a * s.precip[i]].iter().enumerate().for_each(|(k, x)| squares[at][k] += x);
        }
        // Latitude and longitude of the middle, area, whether most of it is land, rain here and in reality.
        let all: Vec<(f32, f32, f32, bool, f32, f32)> = squares
            .iter()
            .enumerate()
            .filter(|(_, q)| q[0] > 0.0)
            .map(|(k, q)| {
                let (lat, lon) = (87.5 - 5.0 * (k / 72) as f32, 5.0 * (k % 72) as f32 - 177.5);
                (lat, lon, q[0], q[1] > 0.5 * q[0], q[2] / q[0], real_rain(lat, lon))
            })
            .collect();
        for (name, south, north, west, east) in REGIONS {
            let sum = all.iter().filter(|q| q.3 && (south..north).contains(&q.0) && (west..east).contains(&q.1)).fold([0.0; 3], |a, q| [a[0] + q.2, a[1] + q.2 * q.4, a[2] + q.2 * q.5]);
            eprintln!("{name:16} {:5.2} m a year, really {:5.2}", sum[1] / sum[0], sum[2] / sum[0]);
        }
        // Mean here and in reality, typical factor between the two, and how well the patterns match (1 at best, 0 for no likeness).
        let score = |land: bool| {
            let on: Vec<_> = all.iter().filter(|q| q.3 == land).collect();
            let mean = |f: &dyn Fn(f32, f32) -> f32| on.iter().map(|q| q.2 * f(q.4, q.5)).sum::<f32>() / on.iter().map(|q| q.2).sum::<f32>();
            let (here, real) = (mean(&|a, _| a), mean(&|_, b| b));
            let factor = mean(&|a, b| ((a + 0.05) / (b + 0.05)).ln().powi(2)).sqrt().exp();
            let rms = mean(&|a, b| (a - b).powi(2)).sqrt();
            // Roots, so that a few very wet places do not decide it alone.
            let (a, b) = (mean(&|a, _| a.sqrt()), mean(&|_, b| b.sqrt()));
            let both = mean(&|x, y| (x.sqrt() - a) * (y.sqrt() - b));
            let match_ = both / (mean(&|x, _| (x.sqrt() - a).powi(2)) * mean(&|_, y| (y.sqrt() - b).powi(2))).sqrt();
            // How much rain varies over how much it really does, and Taylor's (2001) skill: 1 for the right pattern with the right contrast.
            let (va, vb) = (mean(&|x, _| (x - here).powi(2)), mean(&|_, y| (y - real).powi(2)));
            let (contrast, r) = ((va / vb).sqrt(), mean(&|x, y| (x - here) * (y - real)) / (va * vb).sqrt());
            let skill = 2.0 * (1.0 + r) / (contrast + 1.0 / contrast).powi(2);
            // Share of the driest quarter that really is among the driest quarter.
            let driest = |f: &dyn Fn(usize) -> f32| {
                let mut order: Vec<usize> = (0..on.len()).collect();
                order.sort_by(|&a, &b| f(a).total_cmp(&f(b)));
                let (mut sum, all) = (0.0, on.iter().map(|q| q.2).sum::<f32>());
                order.into_iter().take_while(|&i| { sum += on[i].2; sum <= 0.25 * all }).collect::<std::collections::HashSet<_>>()
            };
            let (dry, really) = (driest(&|i| on[i].4), driest(&|i| on[i].5));
            let found = dry.intersection(&really).map(|&i| on[i].2).sum::<f32>() / really.iter().map(|&i| on[i].2).sum::<f32>();
            let desert = mean(&|x, y| if y < 0.25 { x } else { 0.0 }) / mean(&|_, y| (y < 0.25) as u8 as f32);
            eprintln!("{}: {here:.2} m a year, really {real:.2}; RMS error {rms:.2} m or a factor of {factor:.2}, pattern matches by {match_:.3}", if land { "land" } else { "sea" });
            eprintln!("    contrast {contrast:.2}, skill {skill:.3}; {:.0}% of the driest quarter in the right place, {desert:.2} m where it is really under 0.25, {:.0}% under 0.25 m", 100.0 * found, 100.0 * mean(&|x, _| (x < 0.25) as u8 as f32));
            (here / real, factor, match_, rms, contrast, skill, found, desert, mean(&|x, _| (x < 0.25) as u8 as f32))
        };
        let (land, sea) = (score(true), score(false));
        assert!((0.85..1.15).contains(&land.0) && (0.85..1.15).contains(&sea.0), "land gets {} of its real rain, the sea {}", land.0, sea.0);
        // Rain that is the same everywhere has a small error, so this limit is wide and those on contrast and skill are close.
        assert!(land.3 < 0.61 && sea.3 < 0.63, "rain is {} m a year off on land and {} at sea (RMS)", land.3, sea.3);
        assert!(land.1 < 2.1 && sea.1 < 2.1, "rain is off by a factor of {} on land and {} at sea (RMS)", land.1, sea.1);
        assert!(land.2 > 0.65 && sea.2 > 0.44, "the pattern of rain matches by only {} on land and {} at sea", land.2, sea.2);
        assert!((0.75..1.25).contains(&land.4) && (0.6..1.25).contains(&sea.4), "wet and dry places differ {} times as much as they should on land, {} at sea", land.4, sea.4);
        assert!(land.5 > 0.82 && sea.5 > 0.59, "Taylor's skill is {} on land and {} at sea", land.5, sea.5);
        assert!(land.6 > 0.6 && land.7 < 0.32, "{} of the driest land is in the right place, and deserts get {} m a year", land.6, land.7);
        // Mixing that carried vapour from the wet tropics into every desert left only 6%, where 20% is right.
        assert!((0.13..0.27).contains(&land.8), "{} of the land gets less than 0.25 m a year", land.8);
    }

    /// Highlands of the north where ice ages began: south, north, west, east, mean height in km (rough, from memory). Ellesmere and Devon, Baffin, Labrador, the mountains of Norway, Iceland, Putorana, the
    /// Alaska and Brooks ranges, the Yukon, and Svalbard with Novaya Zemlya.
    const CRADLES: [(f32, f32, f32, f32, f32); 10] = [
        (75.0, 83.5, -95.0, -62.0, 0.7), (61.5, 74.0, -84.0, -61.0, 0.6), (51.0, 60.5, -73.0, -61.0, 0.55), (58.5, 69.5, 5.0, 18.0, 0.7), (63.0, 67.0, -25.0, -13.0, 0.5), (64.0, 72.0, 88.0, 110.0, 0.6),
        (60.0, 64.0, -154.0, -140.0, 1.0), (67.0, 69.5, -160.0, -142.0, 0.9), (60.0, 66.0, -141.0, -125.0, 1.1), (71.0, 81.0, 10.0, 65.0, 0.35),
    ];
    /// Weather stations of the far north: latitude, longitude, height in km, yearly mean and warmest month, C (normals of 1961-1990, from memory).
    const NORTH: [(&str, f32, f32, f32, f32, f32); 40] = [
        ("Summit", 72.6, -38.5, 3.2, -29.5, -12.0), ("NGRIP", 75.1, -42.3, 2.92, -31.5, -11.0), ("DYE-2", 66.5, -46.3, 2.17, -17.0, -3.0), ("S5", 67.1, -50.1, 0.49, -6.0, 4.0), ("S6", 67.1, -49.4, 1.02, -9.9, 1.0), ("S9", 67.05, -48.2, 1.52, -12.8, -1.0),
        ("Kangerlussuaq", 67.0, -50.7, 0.05, -5.7, 10.7), ("Narsarsuaq", 61.2, -45.4, 0.03, 0.9, 10.3), ("Tasiilaq", 65.6, -37.6, 0.05, -1.7, 6.4), ("Danmarkshavn", 76.8, -18.7, 0.01, -12.3, 3.7),
        ("Pituffik", 76.5, -68.7, 0.08, -11.5, 4.5), ("Clyde River", 70.5, -68.6, 0.03, -12.8, 4.4), ("Iqaluit", 63.7, -68.5, 0.03, -9.8, 7.7), ("Eureka", 80.0, -86.0, 0.01, -19.7, 5.7),
        ("Resolute", 74.7, -95.0, 0.07, -16.4, 4.3), ("Baker Lake", 64.3, -96.1, 0.02, -12.2, 11.4), ("Churchill", 58.7, -94.1, 0.03, -7.1, 11.8), ("Kuujjuaq", 58.1, -68.4, 0.04, -5.7, 11.4),
        ("Schefferville", 54.8, -66.8, 0.52, -5.3, 12.4), ("Goose Bay", 53.3, -60.4, 0.05, -0.5, 15.4), ("Yellowknife", 62.5, -114.4, 0.21, -5.2, 16.5), ("Inuvik", 68.3, -133.5, 0.07, -9.5, 13.8),
        ("Barrow", 71.3, -156.8, 0.01, -12.6, 4.0), ("Fairbanks", 64.8, -147.9, 0.13, -2.9, 16.9), ("Anchorage", 61.2, -150.0, 0.04, 2.1, 14.7), ("Nome", 64.5, -165.4, 0.01, -3.3, 10.6),
        ("Anadyr", 64.8, 177.6, 0.06, -7.7, 10.9), ("Verkhoyansk", 67.5, 133.4, 0.14, -15.2, 15.2), ("Yakutsk", 62.0, 129.7, 0.1, -10.3, 18.7), ("Norilsk", 69.3, 88.2, 0.06, -9.8, 13.7),
        ("Dikson", 73.5, 80.4, 0.04, -11.6, 4.6), ("Salekhard", 66.5, 66.7, 0.02, -6.4, 13.8), ("Murmansk", 69.0, 33.1, 0.05, 0.1, 12.6), ("Sodankyla", 67.4, 26.6, 0.18, -1.0, 14.1),
        ("Tromso", 69.7, 18.9, 0.1, 2.5, 11.8), ("Roros", 62.6, 11.4, 0.63, 0.3, 11.4), ("Reykjavik", 64.1, -21.9, 0.05, 4.3, 10.6), ("Longyearbyen", 78.2, 15.6, 0.03, -6.7, 5.9),
        ("Arkhangelsk", 64.5, 40.7, 0.01, 0.8, 15.6), ("Tiksi", 71.6, 128.9, 0.01, -13.5, 7.1),
    ];
    /// Ice sheets live or die by the summers of the far north.
    #[test]
    fn the_far_north_has_its_real_summers() {
        for level in [5, 6] {
            let mut s = real_outlines(level);
            settle(&mut s, 60);
            let g = s.g.clone();
            let mut miss = vec![];
            for (place, lat, lon, high, mean, july) in NORTH {
                let p = V3::from_lat_lon(lat, lon);
                let i = (0..g.n).filter(|&i| !s.sea[i]).max_by(|&a, &b| g.pos[a].dot(p).total_cmp(&g.pos[b].dot(p))).unwrap();
                let here = s.temp[i] + 6.0 * ((s.z[i] - s.sea_level).max(0.0) + 0.7 * s.ice[i] - high);
                let c = s.cg.nearest(p) as usize;
                eprintln!("NORTH {place:14} mean {here:+5.1}, really {mean:+5.1}; warmest month {:+5.1}, really {july:+5.1} ({:+.1}); snow on {:.2} of the light, {:.2} m fall; ice {}, ground {:.2} km, around {:.2}", here + s.swing[i], here + s.swing[i] - july,
                    s.air.snow[c], s.precip[i], s.ice[i] > 0.05, s.z[i] - s.sea_level, s.under(&s.shine())[c].high);
                miss.push([here - mean, here + s.swing[i] - july]);
            }
            for (k, what) in ["yearly means", "warmest months"].iter().enumerate() {
                let (sum, sq) = miss.iter().fold((0.0, 0.0), |(a, b), m| (a + m[k], b + m[k] * m[k]));
                let (off, rms) = (sum / miss.len() as f32, (sq / miss.len() as f32).sqrt());
                eprintln!("cells of {:.0} km: {what} of the far north miss by {rms:.1} C (RMS), {off:+.1} on average", g.dx);
                // The warmest months were 2.5 C too cold, 4.3 RMS, before the ground stored its heat by its parts and the year had a second wave.
                assert!(off.abs() < 1.5 && rms < 5.0, "{what} of the far north are {off} C too warm on average, {rms} RMS");
            }
        }
    }
    /// The map of the Earth with its real outlines instead of squares of five degrees, and with its shallow seas, before anything has settled.
    pub(in crate::planet) fn real_outlines(level: u32) -> Sim {
        let mut s = earth(level);
        for i in 0..s.g.n {
            let (lat, lon) = s.g.pos[i].lat_lon();
            let land = |lat: f32, lon: f32| {
                let (y, x) = ((((90.0 - lat) / 0.6) as usize).min(299), (((lon + 180.0) / 0.6) as usize).min(599));
                REAL_LAND[y * 75 + x / 8] >> (x % 8) & 1 == 1
            };
            let was = s.sea[i];
            s.sea[i] = !land(lat, lon);
            if s.sea[i] {
                // Beside the land lies a shelf. Without it the sea off Norway and Labrador was as deep as the ocean right up to the shore.
                let p = s.g.pos[i];
                let (east, north) = p.east_north();
                let shelf = (0..24).any(|k| {
                    let (sin, cos) = (k as f32 * std::f32::consts::TAU / 12.0).sin_cos();
                    let (lat, lon) = (p + (east * cos + north * sin) * (if k < 12 { 75.0 } else { 150.0 } / R_EARTH)).norm().lat_lon();
                    land(lat, lon)
                });
                // Around Antarctica ice has scoured the shelf far deeper than elsewhere (from memory).
                let deep = if !shelf { -3.7 } else if lat < -60.0 { -0.55 } else { -0.2 };
                (s.z[i], s.ice[i]) = (SHALLOW.iter().find(|b| lat > b.0 && lat < b.1 && lon > b.2 && lon < b.3).map_or(deep, |b| -b.4), 0.0);
            } else if was {
                (s.z[i], s.ice[i]) = (0.3, if lat < -63.0 { 2.3 } else { 0.0 });
            }
            if !s.sea[i] {
                s.z[i] = CRADLES.iter().filter(|h| (h.0..h.1).contains(&lat) && (h.2..h.3).contains(&lon)).map(|h| h.4).fold(s.z[i], f32::max);
            }
        }
        s
    }
    /// Mean over the places that count, by area.
    fn mean_of(g: &Grid, on: impl Fn(usize) -> bool, x: impl Fn(usize) -> f32) -> f32 {
        let (sum, all) = (0..g.n).filter(|&i| on(i)).fold((0f64, 0f64), |(s, a), i| (s + (x(i) * g.area[i]) as f64, a + g.area[i] as f64));
        (sum / all.max(1.0)) as f32
    }
    /// Sunlight that belts of the Earth send back to space, W/m^2, as satellites measured it (CERES EBAF 2.7, table 5 in Stephens et al. 2015): from south to north, limits in degrees.
    const SENT_BACK: [(&str, f32, f32, f32); 6] = [("60-90 S", -90.0, -60.0, 118.8), ("30-60 S", -60.0, -30.0, 104.1), ("tropics", -30.0, 30.0, 94.3), ("30-60 N", 30.0, 60.0, 103.8), ("60-90 N", 60.0, 90.0, 97.0), ("planet", -90.0, 90.0, 99.7)];
    /// The tropics once sent back 19 W/m^2 too much and the far south 8 too little, and the planet lost less heat than it does.
    #[test]
    fn belts_send_back_their_real_sunlight() {
        let mut s = real_outlines(4);
        settle(&mut s, 60);
        let (cg, air, under) = (s.cg.clone(), &s.air, s.under(&s.shine()));
        let sent: Vec<f32> = (0..cg.n).map(|i| {
            let (y, c, w) = (cg.pos[i].y, air.aloft(i), air.above(i));
            s.clim.orbit.mean(y) - climate::keeps(y, air.mean[i], [0, 1, 2, 3].map(|k| c[k] + w[k]), &under[i], &s.clim.orbit, 1.0, &mut None).all[0]
        }).collect();
        for (name, low, high, really) in SENT_BACK {
            let ours = mean_of(&cg, |i| (low..high).contains(&cg.pos[i].lat_lon().0), |i| sent[i]);
            eprintln!("{name}: {ours:.1} W/m2 sent back, really {really}");
            assert!((ours - really).abs() < if name == "planet" { 2.0 } else { 6.0 }, "{name} send back {ours} W/m2 of sunlight, really {really}");
        }
        // The sunlight that land alone and sea alone take in, with the air above them: 136 W/m^2 reach the ground and 75 stay in the air on land, 170 and 82 at sea (Wild et al. 2014, 2015).
        let takes = |on: f32| {
            let of = |i: usize| {
                let (y, c, w, u) = (cg.pos[i].y, air.aloft(i), air.above(i), under[i]);
                let u = heat::Under { land: on, glare: if on > 0.5 { u.glare / u.land.max(0.01) } else { 0.0 }, ..u };
                climate::keeps(y, air.mean[i], if on > 0.5 { [0, 1, 2, 3].map(|k| c[k] + w[k]) } else { c }, &u, &s.clim.orbit, s.clim.solar, &mut None).all[0]
            };
            let part = |i: usize| cg.area[i] * if on > 0.5 { under[i].land } else { 1.0 - under[i].land };
            (0..cg.n).map(|i| part(i) * of(i)).sum::<f32>() / (0..cg.n).map(part).sum::<f32>()
        };
        for (name, on, really, most) in [("land", 1.0, 211.0, 12.0), ("sea", 0.0, 252.0, 5.0)] {
            let ours = takes(on);
            eprintln!("{name} takes in {ours:.1} W/m2, really {really}");
            assert!((ours - really).abs() < most, "{name} takes in {ours} W/m2 of sunlight, really {really}");
        }
        eprintln!("{:.1} W/m2 kept, {:.1} radiated, really 240", s.clim.kept, s.clim.lost);
        assert!((s.clim.lost - 240.0).abs() < 2.5, "the planet radiates {} W/m2", s.clim.lost);
        // All that comes in goes out again. Whether ice takes up as much heat to melt as it gave off to freeze is too little to show here, see `heat::tests::an_ice_sheet_melts_only_its_own_snow`.
        assert!((s.clim.kept + s.clim.inner - s.clim.lost).abs() < 0.05, "{} and {} W/m2 come in and {} go out", s.clim.kept, s.clim.inner, s.clim.lost);
    }
    /// The seas beside them once took most of the warmth of summer from the ground of coastal lands, which had the seasons of islands.
    #[test]
    fn coasts_have_their_real_seasons() {
        let mut s = real_outlines(5);
        settle(&mut s, 60);
        let g = s.g.clone();
        let land: Vec<f32> = s.under(&s.shine()).iter().map(|u| u.land).collect();
        let squares: Vec<(V3, &[u8])> = CLIMATES.chunks_exact(8).map(|r| (V3::from_lat_lon(88.5 - 3.0 * r[0] as f32, 3.0 * r[1] as f32 - 178.5), r)).collect();
        let real: Vec<[f32; 2]> = g.pos.iter().map(|p| { let r = squares.iter().max_by(|a, b| a.0.dot(*p).total_cmp(&b.0.dot(*p))).unwrap().1; [r[2] as i8 as f32 / 2.0, r[3] as f32 / 5.0] }).collect();
        for (name, low, high, most) in [("coasts", 0.0, 0.8, 4.5), ("inland", 0.8, 1.1, 6.5)] {
            let on = |i: usize| !s.sea[i] && s.ice[i] < 0.05 && (30.0..75.0).contains(&g.pos[i].lat_lon().0) && (low..high).contains(&s.fine(&land, i));
            let off = |i: usize| [s.swing[i] - real[i][1], s.temp[i] + s.swing[i] - real[i][0] - real[i][1]];
            let [wide, warm] = [0, 1].map(|k| mean_of(&g, on, |i| off(i)[k]));
            let [wide_rms, warm_rms] = [0, 1].map(|k| mean_of(&g, on, |i| off(i)[k].powi(2)).sqrt());
            eprintln!("{name} at 30-75 N: from the year's mean to the warmest month {wide:+.1} C off on average, {wide_rms:.1} RMS; warmest month {warm:+.1}, {warm_rms:.1} RMS");
            assert!(wide.abs() < 2.0 && wide_rms < 5.0, "seasons of the {name} are {wide} C too wide on average, {wide_rms} RMS");
            assert!(warm.abs() < 2.5 && warm_rms < most, "summers of the {name} are {warm} C too warm on average, {warm_rms} RMS");
        }
    }
    /// What fewer greenhouse gases and the great sheets do to the climate, each alone and both together, as other models have tried.
    #[test]
    fn climate_answers_to_co2_and_ice_sheets() {
        let mut s = real_outlines(4);
        settle(&mut s, 60);
        let g = s.g.clone();
        let run = |ppm: f32, ice: bool| {
            let mut x = s.clone();
            for i in (0..g.n).filter(|_| ice) {
                if sheet_of_old(g.pos[i]) && (!x.sea[i] || x.z[i] > -0.4) {
                    (x.sea[i], x.z[i], x.ice[i]) = (false, x.z[i].max(0.0), 2.3);
                }
            }
            let here = x.ice.clone();
            for _ in 0..60 {
                (x.dt, x.clim.log_o2) = (1.0, 0.0);
                x.clim.hold(ppm);
                x.climate_step();
                (0..g.n).filter(|&i| !x.sea[i]).for_each(|i| x.ice[i] = here[i]);
                x.steps += 1;
            }
            let rain = |s: &Sim| mean_of(&g, |i| !s.sea[i] && here[i] < 0.05 && g.pos[i].lat_lon().0 > 50.0, |i| s.precip[i]);
            let open = |i: usize| s.sea[i] && g.pos[i].lat_lon().0.abs() < 60.0;
            eprintln!("{ppm} ppm, sheets {ice}: air at sea level {:+.2} C, ground and tops of ice {:+.2}, sea within 60 degrees {:+.2}", x.clim.gmst - s.clim.gmst,
                mean_of(&g, |_| true, |i| x.temp[i] - s.temp[i]), mean_of(&g, open, |i| x.temp[i] - s.temp[i]));
            for (name, lat, lon) in [("America's sheet", 50.0..75.0, -120.0..-65.0), ("Europe's sheet", 56.0..72.0, 5.0..45.0), ("West Siberia", 55.0..72.0, 60.0..95.0), ("East Siberia", 58.0..72.0, 100.0..170.0), ("Alaska", 60.0..70.0, -165.0..-142.0), ("Antarctica", -90.0..-75.0, -180.0..180.0), ("all", -90.0..90.0, -180.0..180.0)] {
                let on = |i: usize| { let (a, b) = g.pos[i].lat_lon(); (name == "all" || !s.sea[i]) && lat.contains(&a) && lon.contains(&b) };
                let (was, is, colder) = (mean_of(&g, on, |i| s.precip[i]), mean_of(&g, on, |i| x.precip[i]), mean_of(&g, on, |i| x.temp[i] - s.temp[i]));
                eprintln!("RAIN {ppm} {ice} {name:16} {was:.3} -> {is:.3} m, {colder:+5.1} C: {:+.1}% per C", 100.0 * (is / was).ln() / colder);
            }
            (x.clim.gmst + x.clim.local - s.clim.gmst - s.clim.local, rain(&x) / rain(&s) - 1.0)
        };
        let tries = [(560.0, false), (165.0, false), (280.0, true), (165.0, true)];
        let all: Vec<(f32, f32)> = std::thread::scope(|t| tries.map(|(ppm, ice)| { let run = &run; t.spawn(move || run(ppm, ice)) }).map(|t| t.join().unwrap()).to_vec());
        let [twice, gases, sheets, both] = [0, 1, 2, 3].map(|k| all[k].0);
        eprintln!("twice the CO2 {twice:+.1} C, the gases of an ice age {gases:+.1}, its sheets {sheets:+.1}, both {both:+.1}; rain on northern land {:+.0}%, {:+.0}%, {:+.0}%, {:+.0}%", 100.0 * all[0].1, 100.0 * all[1].1, 100.0 * all[2].1, 100.0 * all[3].1);
        // 2.6 to 3.9 C (Sherwood et al. 2020).
        assert!((2.4..3.9).contains(&twice), "twice the CO2 warms the planet by {twice} C");
        // -2.2, -3.2 and -5.3 C in one model (Zhu & Poulsen 2021), and -3.3 to -7.2 for all together in thirteen (Kageyama et al. 2021).
        assert!((-3.0..-1.6).contains(&gases) && (-4.0..-1.4).contains(&sheets) && (-7.2..-3.3).contains(&both), "ice-age gases change the warmth by {gases} C, sheets by {sheets} and both by {both}");
        // Air loses 6% of its vapour with every degree, and the planet as a whole 2 to 3% of its rain.
        assert!((-0.4..-0.15).contains(&all[3].1), "northern land gets {} more rain in an ice age", all[3].1);
    }
    /// Ice ages come and go with northern summers, so these must answer to the orbit as they do in the models of others: 127,000 years ago the summers of northern land were 3 to 5 C warmer than today (Otto-Bliesner
    /// et al. 2021), and 115,000 years ago, when the last ice age began, about 2 colder (Jochum et al. 2012 for the far north, and more in others). The year as a whole hardly changes.
    #[test]
    fn summers_answer_to_the_orbit() {
        let mut s = real_outlines(4);
        settle(&mut s, 60);
        let g = s.g.clone();
        let all = std::thread::scope(|t| [-127.0, -115.0].map(|ka| { let mut x = s.clone(); t.spawn(move || { x.clim.orbit = orbit::Orbit::at(ka); settle(&mut x, 40); x }) }).map(|t| t.join().unwrap()));
        for ((x, ka), least) in all.iter().zip([127, 115]).zip([2.5, 1.0]) {
            // June to August, two months around the peak of the year.
            let summer = |s: &Sim, i: usize| s.temp[i] + 0.9 * s.swing[i];
            let [far, mid] = [60.0..90.0, 40.0..60.0].map(|lat: std::ops::Range<f32>| mean_of(&g, |i| !s.sea[i] && lat.contains(&g.pos[i].lat_lon().0), |i| summer(x, i) - summer(&s, i)));
            let year = mean_of(&g, |_| true, |i| x.temp[i] - s.temp[i]);
            eprintln!("{ka},000 years ago: summers of land beyond 60 N {far:+.1} C, at 40-60 N {mid:+.1}, the planet {year:+.2} over the year");
            let sign = if ka == 127 { 1.0 } else { -1.0 };
            assert!([far, mid].iter().all(|x| (least..5.5).contains(&(sign * x))) && year.abs() < 0.5, "{ka},000 years ago summers were {far} and {mid} C warmer, and the planet {year}");
        }
    }
    /// Where the great sheets of the north lay, roughly.
    fn sheet_of_old(p: V3) -> bool {
        let (lat, lon) = p.lat_lon();
        lat > 43.0 && lat < 80.0 && (-128.0..-56.0).contains(&lon) || lat > 53.0 && lat < 80.0 && (-9.0..45.0).contains(&lon)
    }
    /// The last ice ages, walked through with the real orbit from the ice that lies there today. Only the CO2 of the average over many ice ages is given, some 230 ppm (from memory; ice cores have 174 to 299).
    ///
    /// Ice grows in the north, the sea falls, the air loses CO2, and none of it runs away. But no ice age ends, as each of them really did within some 12,000 years. The planet stays about as cold as the
    /// real one was on average, with too little ice in Europe and too much in Asia. So the limits are those of the average, and wide.
    #[test]
    fn ice_ages_come_with_the_orbit() {
        const USUAL: f32 = 230.0;
        let walk = |level: u32| {
            let mut s = real_outlines(level);
            settle(&mut s, 40);
            let (g, today) = (s.g.clone(), s.clone());
            (s.ages, s.clim.orbit) = Default::default();
            settle_with(&mut s, 1, USUAL);
            let mut said = String::new();
            // Warmth against today, CO2, height of the sea, ice on America, Europe, Asia, Greenland and the south, and what it wears off America.
            let mut look = |s: &Sim, at: f64| {
                let c = &s.ages;
                let on = |on: &dyn Fn(f32, f32) -> bool| (0..g.n).filter(|&i| { let (a, b) = g.pos[i].lat_lon(); c.ice[i] > 0.05 && on(a, b) }).map(|i| g.area[i] / 1e6).sum::<f32>();
                let greenland = |a: f32, b: f32| a > 58.0 && (-74.0..-10.0).contains(&b);
                let america = |a: f32, b: f32| a > 35.0 && (-170.0..-50.0).contains(&b) && !greenland(a, b);
                let under = |i: usize| { let (a, b) = g.pos[i].lat_lon(); america(a, b) && c.ice[i] > 0.05 && !s.sea[i] };
                // Of the area that ice covered at its greatest.
                let wear = 1e3 * (0..g.n).filter(|&i| under(i)).map(|i| c.sheets.grind(i, g.area[i], c.temp[i]) * g.area[i]).sum::<f32>() / 14e6;
                let x = [mean_of(&g, |_| true, |i| c.temp[i] - today.temp[i]), USUAL * c.gases().exp(), 1e3 * (c.sea_level - s.sea_level), on(&america), on(&|a, b| a > 40.0 && (-10.0..60.0).contains(&b)),
                    on(&|a, b| a > 40.0 && (b > 60.0 || b < -170.0)), on(&greenland), on(&|a, _| a < 0.0), wear];
                said += &format!("cells of {:.0} km, {at:4.0},000 years: {:+.1} C, {:.0} ppm of CO2, sea {:+.0} m; ice on {:.1} million km2 of America, {:.1} of Europe, {:.1} of Asia, {:.1} of Greenland, {:.1} in the south; wears America down by {:.0} m/Myr\n",
                    g.dx, x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7], x[8]);
                x
            };
            let mut all = vec![];
            for tick in -50..=0 {
                s.ages.clock = 5.0 * tick as f64;
                settle_with(&mut s, 1, USUAL);
                all.push(look(&s, 5.0 * tick as f64));
            }
            let settled = &all[20..];
            let mean: [f32; 9] = std::array::from_fn(|k| settled.iter().map(|x| x[k]).sum::<f32>() / settled.len() as f32);
            let old = s.ages.ice.clone();
            // Were the warm summers of 127,000 years ago to last, the ice would shrink. It wavers from step to step, so averages over 30,000 years are compared.
            let warm: Vec<_> = (1..=12).map(|k| { s.ages.clock = -127.0; settle_with(&mut s, 1, USUAL); look(&s, 5.0 * k as f64) }).collect();
            let [before, after] = [&all, &warm].map(|x| x[x.len() - 6..].iter().map(|x| x[3]).sum::<f32>() / 6.0);
            let there = |p: &(&str, f32, f32, bool)| old[g.nearest(V3::from_lat_lon(p.1, p.2)) as usize] > 0.05;
            let wrong: Vec<&str> = LAST_ICE_AGE.iter().filter(|p| !p.3 && there(p)).map(|p| p.0).collect();
            let right: Vec<&str> = LAST_ICE_AGE.iter().filter(|p| p.3 && there(p)).map(|p| p.0).collect();
            eprintln!("{said}cells of {:.0} km, mean of the last 150,000 years: {mean:.1?}\n  ice in {} of {} places that had it at its greatest: {}\n  and wrongly in {}", g.dx, right.len(), LAST_ICE_AGE.iter().filter(|p| p.3).count(), right.join(", "), wrong.join(", "));
            (g.dx, all[0], mean, [before, after], right.len(), wrong.len())
        };
        let all: Vec<_> = std::thread::scope(|t| [5, 6].map(|level| { let walk = &walk; t.spawn(move || walk(level)) }).map(|t| t.join().unwrap()).to_vec());
        // Really all of it went in less time. Here a quarter goes, less on small cells than on large ones.
        let [before, after] = [0, 1].map(|k| all.iter().map(|x| x.3[k]).sum::<f32>() / all.len() as f32);
        assert!(after < 0.85 * before, "60,000 years of warm summers hardly melt the ice of America: {before:.1} and then {after:.1} million km2 of it");
        for (dx, first, mean, _, right, wrong) in all {
            let [t, ppm, sea, america, europe, asia, _, _, wear] = mean;
            let says = format!("on cells of {dx:.0} km the ice ages have {mean:.1?} on average");
            assert!(first[3] < 3.0 && first[2] > -30.0, "on cells of {dx:.0} km they do not begin with today's ice: {first:.1?}");
            // At its coldest the planet was 3.3 to 7.2 C colder in thirteen models (Kageyama et al. 2021), with gases worth 165 ppm and the sea 120 to 134 m lower. On average it was about half of that.
            assert!((-5.0..-1.0).contains(&t) && (185.0..250.0).contains(&ppm) && (-180.0..-40.0).contains(&sea), "{says}");
            // 18.4 million km2 at its greatest (Dalton et al. 2020), and none in warm times.
            assert!((4.0..18.4).contains(&america) && europe < 6.0 && asia < 9.0, "{says}");
            // 27 to 46 m per million years.
            assert!((10.0..90.0).contains(&wear), "{says}");
            assert!(right >= 5 && wrong <= 8, "ice in {right} right places and {wrong} wrong ones on cells of {dx:.0} km");
        }
    }
    /// The Earth with its ice sheets free to grow and melt, under less CO2 and a dimmer Sun. A full climate model keeps today's Earth open at 94% of the light and freezes it over at 91% (Voigt & Marotzke 2010); this one does so
    /// at 94%. The ice ages had 180 ppm of CO2 and 25 million km^2 more ice than today. Rain that followed the cold too slowly once fed ice sheets as if it were still warm: they buried the north at 140 ppm, and the sea froze over
    /// at 97% of the light.
    #[test]
    fn the_earth_freezes_over_only_when_it_should() {
        let mut earth = earth(4);
        settle(&mut earth, 60);
        // CO2, ppm, share of today's light, and the most ice that may lie on land north of the equator, million km^2.
        let cases = [(280.0, 1.0, 8.0), (180.0, 1.0, 33.0), (280.0, 0.96, 200.0), (280.0, 0.91, 200.0)];
        let ends: Vec<[f32; 3]> = cases.par_iter().map(|&(ppm, sun, ..)| {
            let mut s = earth.clone();
            s.p.solar = sun;
            for _ in 0..120 {
                (s.dt, s.clim.log_o2) = (1.0, 0.0);
                s.clim.hold(ppm);
                let ice = s.ice.clone();
                s.climate_step();
                let new = s.ice_today(&s.spare);
                (0..s.g.n).filter(|&i| !s.sea[i]).for_each(|i| s.ice[i] = ice[i] + 0.3 * (new.thick[i] - ice[i]));
                s.steps += 1;
            }
            let on = |on: &dyn Fn(usize) -> bool| (0..s.g.n).filter(|&i| on(i)).map(|i| s.g.area[i] / 1e6).sum::<f32>();
            [s.clim.gmst, on(&|i| !s.sea[i] && s.ice[i] > 0.05 && s.g.pos[i].y > 0.0), on(&|i| s.sea[i] && s.temp[i] < -4.0) / on(&|i| s.sea[i])]
        }).collect();
        for ((ppm, sun, most), [warm, ice, frozen]) in cases.into_iter().zip(ends) {
            eprintln!("{ppm} ppm, {sun} of the light: {warm:.1} C, {ice:.1} million km^2 of ice on northern land, {frozen:.2} of the sea frozen");
            assert!(ice < most && (frozen > 0.95) == (sun < 0.94), "{ppm} ppm and {sun} of the light: {warm:.1} C, ice {ice:.1} million km^2, {frozen:.2} of the sea frozen");
        }
    }
}
