//! The satellite view of the Earth against NASA's Blue Marble (Next Generation, July), place by place. None of these tests run by default: they take minutes, and are there
//! for the next round of work on the view. Run them all with
//!
//! `cargo test --release --lib satellite_ -- --ignored --nocapture --test-threads 1`
//!
//! Each prints a list of ours beside the real one and a score, and fails if the score is clearly worse than when it was last tuned. `tools/blue_marble.html`, opened in a browser, shows
//! the real places in the same order as `satellite_pictures` draws ours, and measures new ones the same way.
//! The quick checks run every time: `lakes_have_the_colours_of_real_ones`, `seas_are_green_where_the_real_ones_are`,
//! `ground_changes_colour_as_gradually_and_as_much_as_on_the_real_earth`, `coasts_are_as_ragged_as_on_the_real_earth`.
use super::earth::{real_rain, tests::settled};
use super::*;
use crate::atlas::{Atlas, Water, Window};
use crate::history::{Frame, F};

/// Mean colours of squares of 4 by 4 degrees around these places, without what is dark and blue: water.
const PLACES: [(&str, f32, f32, [f32; 3]); 68] = [
    ("Sahara, west", 23.0, -4.0, [186.0, 150.0, 112.0]), ("Sahara, middle", 25.0, 8.0, [168.0, 137.0, 101.0]), ("Sahara, east", 25.0, 28.0, [199.0, 166.0, 120.0]),
    ("Libyan sands", 28.0, 22.0, [199.0, 173.0, 134.0]), ("Arabia, empty quarter", 20.0, 51.0, [195.0, 163.0, 122.0]), ("Arabia, north", 28.0, 42.0, [184.0, 148.0, 108.0]),
    ("Iran, desert", 32.0, 57.0, [146.0, 125.0, 99.0]), ("Karakum", 40.0, 60.0, [156.0, 134.0, 96.0]), ("Taklamakan", 39.0, 83.0, [164.0, 148.0, 118.0]),
    ("Gobi", 43.0, 105.0, [142.0, 120.0, 88.0]), ("Thar", 27.0, 71.0, [156.0, 141.0, 109.0]), ("Namib and Kalahari", -24.0, 20.0, [150.0, 114.0, 77.0]),
    ("Australia, west", -24.0, 125.0, [117.0, 74.0, 45.0]), ("Australia, middle", -25.0, 134.0, [119.0, 75.0, 44.0]), ("Australia, Nullarbor", -29.0, 130.0, [109.0, 69.0, 42.0]),
    ("Atacama and Altiplano", -22.0, -67.0, [133.0, 108.0, 78.0]), ("Patagonia", -45.0, -69.0, [84.0, 71.0, 47.0]), ("Great Basin", 39.0, -116.0, [124.0, 108.0, 77.0]),
    ("Sonora", 30.0, -111.0, [100.0, 89.0, 59.0]), ("Texas, west", 32.0, -102.0, [110.0, 97.0, 63.0]), ("Sahel, west", 14.0, -3.0, [124.0, 111.0, 70.0]),
    ("Sahel, Chad", 13.0, 18.0, [122.0, 115.0, 75.0]), ("Sudan", 12.0, 28.0, [123.0, 108.0, 68.0]), ("Horn of Africa", 7.0, 45.0, [151.0, 106.0, 75.0]),
    ("East Africa", -3.0, 35.0, [104.0, 83.0, 55.0]), ("Angola", -12.0, 18.0, [66.0, 57.0, 36.0]), ("Zambia", -13.0, 28.0, [69.0, 58.0, 37.0]),
    ("South Africa", -29.0, 25.0, [113.0, 85.0, 55.0]), ("Congo, north", 2.0, 20.0, [30.0, 43.0, 15.0]), ("Congo, middle", -2.0, 23.0, [30.0, 42.0, 15.0]),
    ("Amazon, west", -5.0, -68.0, [24.0, 38.0, 12.0]), ("Amazon, middle", -4.0, -58.0, [27.0, 40.0, 13.0]), ("Amazon, south", -9.0, -55.0, [36.0, 48.0, 19.0]),
    ("Cerrado", -13.0, -47.0, [85.0, 70.0, 41.0]), ("Caatinga", -8.0, -40.0, [85.0, 69.0, 44.0]), ("Pampa", -35.0, -61.0, [70.0, 67.0, 35.0]),
    ("Paraguay", -22.0, -60.0, [58.0, 55.0, 30.0]), ("Venezuela", 8.0, -66.0, [44.0, 56.0, 20.0]), ("Borneo", 1.0, 114.0, [22.0, 34.0, 9.0]),
    ("India, middle", 21.0, 79.0, [69.0, 72.0, 36.0]), ("Burma", 21.0, 96.0, [58.0, 68.0, 31.0]), ("South China", 26.0, 112.0, [42.0, 56.0, 21.0]),
    ("North China", 36.0, 115.0, [53.0, 62.0, 28.0]), ("Manchuria", 46.0, 125.0, [66.0, 70.0, 37.0]), ("Mongolia, steppe", 47.0, 112.0, [107.0, 92.0, 62.0]),
    ("Kazakhstan", 49.0, 70.0, [99.0, 84.0, 55.0]), ("Ukraine", 49.0, 33.0, [52.0, 61.0, 26.0]), ("Germany and Poland", 52.0, 18.0, [54.0, 57.0, 27.0]),
    ("Spain", 40.0, -4.0, [113.0, 93.0, 58.0]), ("Finland", 63.0, 27.0, [22.0, 32.0, 10.0]), ("Urals", 60.0, 58.0, [26.0, 38.0, 13.0]),
    ("West Siberia", 61.0, 74.0, [32.0, 37.0, 13.0]), ("Middle Siberia", 63.0, 100.0, [37.0, 46.0, 16.0]), ("Yakutia", 63.0, 128.0, [38.0, 47.0, 19.0]),
    ("Taimyr", 72.0, 100.0, [55.0, 53.0, 24.0]), ("Chukotka", 67.0, 172.0, [59.0, 55.0, 30.0]), ("Alaska", 65.0, -153.0, [38.0, 43.0, 21.0]),
    ("Canada, Yukon", 62.0, -130.0, [64.0, 68.0, 50.0]), ("Canada, Manitoba", 55.0, -98.0, [25.0, 36.0, 13.0]), ("Canada, barrens", 65.0, -103.0, [79.0, 74.0, 57.0]),
    ("Quebec", 52.0, -72.0, [28.0, 35.0, 13.0]), ("Great Plains", 42.0, -100.0, [76.0, 74.0, 41.0]), ("Iowa", 42.0, -93.0, [41.0, 56.0, 19.0]),
    ("Appalachia", 37.0, -82.0, [34.0, 48.0, 16.0]), ("Georgia and Alabama", 33.0, -86.0, [37.0, 50.0, 18.0]), ("Tibet", 33.0, 87.0, [136.0, 117.0, 82.0]),
    ("Greenland", 73.0, -40.0, [252.0, 254.0, 253.0]), ("Antarctica", -78.0, 100.0, [239.0, 240.0, 242.0]),
];
/// By how much the brightness of two spots differs (root mean square) if they are 5, 10, 20, 40, 80 and 160 km apart, in squares of 5 km without water. 5.2 by 5.2
/// degrees around each place.
const APART: [usize; 6] = [5, 10, 20, 40, 80, 160];
const COUNTRY: [(&str, f32, f32, [f32; 6]); 16] = [
    ("sand", 28.0, 22.0, [4.4, 6.1, 7.7, 9.6, 12.0, 14.9]), ("sand", 20.0, 51.0, [2.0, 2.9, 3.9, 5.4, 7.2, 9.7]),
    ("sand", 23.0, -4.0, [2.7, 4.1, 5.7, 7.8, 10.9, 14.1]), ("sand", 40.0, 60.0, [7.9, 11.5, 15.5, 20.6, 23.2, 24.0]),
    ("rock", 32.0, 57.0, [7.5, 10.9, 14.2, 16.9, 18.6, 18.5]), ("rock", 39.0, -116.0, [15.2, 22.4, 27.7, 30.2, 32.7, 35.3]),
    ("rock", 25.0, 8.0, [8.0, 11.6, 15.2, 18.9, 23.4, 27.6]), ("rock", -22.0, -67.0, [12.7, 18.8, 24.6, 30.0, 36.5, 43.1]),
    ("steppe", 49.0, 70.0, [6.7, 8.9, 10.5, 11.9, 13.4, 15.2]), ("steppe", 47.0, 112.0, [5.5, 7.8, 10.2, 12.9, 17.1, 24.9]),
    ("steppe", 42.0, -100.0, [6.0, 7.8, 9.4, 10.9, 12.8, 14.8]), ("steppe", -29.0, 25.0, [5.6, 7.3, 8.8, 10.4, 12.3, 14.5]),
    ("forest", -2.0, 23.0, [3.7, 4.8, 5.7, 6.4, 7.2, 8.0]), ("forest", -4.0, -58.0, [3.6, 4.6, 5.4, 6.1, 6.7, 7.2]),
    ("forest", 60.0, 58.0, [5.2, 6.7, 7.5, 8.2, 8.5, 8.9]), ("forest", 52.0, -72.0, [5.6, 7.4, 8.8, 9.6, 10.0, 10.2]),
];

/// The window around a place, `half` degrees to each side, `n` pixels wide.
fn look(f: &Frame, a: &Atlas, lat: f32, lon: f32, half: f32, n: usize) -> Atlas {
    let mid = V3::from_lat_lon(lat, lon);
    let (east, north) = mid.east_north();
    Atlas::closer(f, a, Window { mid, east, north, half: half.to_radians().tan() }, n, 1, |_| true).unwrap()
}
fn rms(x: impl Iterator<Item = f32>) -> f32 {
    let (s, n) = x.fold((0.0, 0.0), |s, x| (s.0 + x * x, s.1 + 1.0));
    (s / f32::max(n, 1.0)).sqrt()
}

/// Where the simulated climate is wrong, so are the colours, and no paint will help. So there are two scores: one for all places, and one for those that get
/// about as much rain as they really do. Tune by the second.
#[test]
#[ignore]
fn satellite_colours_of_real_places() {
    let (_, f) = settled(6);
    let a = Atlas::new(&f, 512, 1);
    let mut off: Vec<(f32, String)> = vec![];
    let (mut sum, mut all, mut fair) = ([0.0f32; 3], vec![], vec![]);
    for (name, lat, lon, real) in PLACES {
        let (mut s, mut n) = ([0.0f32; 3], 0.0);
        for i in 0..a.cube.len() {
            let (la, lo) = a.cube.dir(i).lat_lon();
            let east = (lo - lon + 540.0).rem_euclid(360.0) - 180.0;
            if (la - lat).abs() < 2.0 && (east * lat.to_radians().cos()).abs() < 2.0 && a.water[i] == Water::Land {
                (0..3).for_each(|k| s[k] += a.color[i][k] as f32);
                n += 1.0;
            }
        }
        let ours = s.map(|x| x / f32::max(n, 1.0));
        let d: [f32; 3] = std::array::from_fn(|k| ours[k] - real[k]);
        let i = f.grid.nearest(V3::from_lat_lon(lat, lon)) as usize;
        let (rain, is) = (f.get(F::Precip, i), real_rain(lat, lon));
        let miss = rms(d.into_iter());
        all.push(miss);
        let same = (2.0 / 3.0..1.5).contains(&((rain + 0.05) / (is + 0.05)));
        if same {
            fair.push(miss);
            (0..3).for_each(|k| sum[k] += d[k]);
        }
        off.push((miss, format!("{name:24} {:3.0} {:3.0} {:3.0}, really {:3.0} {:3.0} {:3.0}, off by {miss:4.1}   {:5.1} C, {rain:.2} m of rain, really {is:.2}{}", ours[0], ours[1], ours[2], real[0], real[1], real[2], f.get(F::Temp, i), if same { "" } else { " (wrong)" })));
    }
    off.sort_by(|a, b| b.0.total_cmp(&a.0));
    off.iter().for_each(|x| eprintln!("{}", x.1));
    let n = fair.len();
    let mean = sum.map(|s| s / n as f32);
    let score = [rms(all.into_iter()), rms(fair.into_iter())];
    eprintln!("SCORE colours: off by {:.1} of 255 (root mean square) at all {} places", score[0], PLACES.len());
    eprintln!("SCORE colours where the rain is right: off by {:.1} at {n} places, on average {:+.1} {:+.1} {:+.1}", score[1], mean[0], mean[1], mean[2]);
    (0..2).for_each(|k| assert!(score[k] < COLOURS[k] * 1.1, "off by {:.1}, last time by {}", score[k], COLOURS[k]));
}
/// The scores when the view was last tuned.
const COLOURS: [f32; 2] = [38.1, 27.0];

#[test]
#[ignore]
fn satellite_detail_of_real_places() {
    let (_, f) = settled(6);
    let a = Atlas::new(&f, 1024, 1);
    const N: usize = 384;
    let mut off = vec![];
    for kind in ["sand", "rock", "steppe", "forest"] {
        let (mut ours, mut real) = ([0.0f32; 6], [0.0f32; 6]);
        for (_, lat, lon, is) in COUNTRY.iter().filter(|c| c.0 == kind) {
            let w = look(&f, &a, *lat, *lon, 2.6, N);
            // Squares of 5 km.
            let m = (w.cube.pixel() * R_EARTH * N as f32 / 5.0) as usize;
            let mut v = vec![(0.0f32, 0.0f32); m * m];
            for i in (0..N * N).filter(|&i| w.water[i] == Water::Land) {
                let s = &mut v[(i / N * m / N) * m + i % N * m / N];
                (s.0, s.1) = (s.0 + w.color[i][..3].iter().map(|&x| x as f32).sum::<f32>() / 3.0, s.1 + 1.0);
            }
            let at = |x: usize, y: usize| Some(v[y * m + x]).filter(|s| s.1 > 0.0).map(|s| s.0 / s.1);
            for (k, d) in APART.iter().map(|d| d / 5).enumerate() {
                let pairs = (0..m * m).flat_map(|i| [(i % m + d, i / m), (i % m, i / m + d)].map(|j| (i, j))).filter(|(_, j)| j.0 < m && j.1 < m);
                let step = rms(pairs.filter_map(|(i, j)| Some(at(i % m, i / m)? - at(j.0, j.1)?)));
                (ours[k], real[k]) = (ours[k] + step / 4.0, real[k] + is[k] / 4.0);
            }
        }
        eprintln!("{kind:7} {ours:5.1?}, really {real:5.1?}");
        off.extend((0..6).map(|k| (ours[k] / real[k]).ln()));
    }
    let score = rms(off.into_iter()).exp();
    eprintln!("SCORE detail: brightness changes {score:.2} times too much or too little over {APART:?} km");
    assert!(score < 1.0 + (DETAIL - 1.0) * 1.15, "off by a factor of {score:.2}, last time {DETAIL}");
}
/// Bare rock is the worst, some three times too smooth.
const DETAIL: f32 = 1.90;

/// The same 16 places as in tools/blue_marble.html, on one sheet: out/satellite/ours.png. `PICTURES` names another folder.
#[test]
#[ignore]
fn satellite_pictures() {
    let (_, f) = settled(6);
    let a = Atlas::new(&f, 1024, 1);
    const N: usize = 384;
    let mut px = vec![255u8; (4 * N) * (4 * N) * 3];
    for (k, (_, lat, lon, _)) in COUNTRY.iter().enumerate() {
        let w = look(&f, &a, *lat, *lon, 2.6, N);
        for i in 0..N * N {
            let to = ((k / 4 * N + i / N) * 4 * N + k % 4 * N + i % N) * 3;
            px[to..to + 3].copy_from_slice(&w.color[i][..3]);
        }
    }
    let dir = std::env::var("PICTURES").unwrap_or("out/satellite".into());
    std::fs::create_dir_all(&dir).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(format!("{dir}/ours.png")).unwrap()), 4 * N as u32, 4 * N as u32);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&px).unwrap();
}

/// How much of a planet's sea is shallow, and how much of it turquoise. `PLANET` names a saved one.
#[test]
#[ignore]
fn satellite_shallows_of_a_saved_planet() {
    let Ok(file) = std::env::var("PLANET") else { return eprintln!("skipped: PLANET names no file") };
    let planet = crate::saved::read(file.as_ref(), |_| ()).unwrap();
    let a = Atlas::new(&Frame::of(&planet.now), 1024, planet.info.p.seed);
    let sea: Vec<usize> = (0..a.cube.len()).filter(|&i| a.water[i] == Water::Sea).collect();
    let part = |of: &[usize], f: &dyn Fn(usize) -> bool| 100.0 * of.iter().filter(|&&i| f(i)).count() as f32 / of.len() as f32;
    let deep = [0.01, 0.05, 0.2].map(|d| part(&sea, &|i| -a.height[i] < d));
    let near: Vec<usize> = sea.iter().copied().filter(|&i| a.coast[i] > -300.0).collect();
    let blue = part(&near, &|i| { let [r, g, b, _] = a.color[i]; g > 90 && b > 90 && g as f32 > 1.3 * r as f32 });
    eprintln!("{:.1}% of the sea is less than 10 m deep, {:.1}% less than 50 m, {:.1}% less than 200 m (really 7%)", deep[0], deep[1], deep[2]);
    eprintln!("SCORE turquoise: {blue:.2}% of the sea within 300 km of land (really 0.1 to 0.2%)");
}
