//! How long a step takes, and a fingerprint of the planet that comes out: whoever makes the program faster wants to know that it still makes the same planets.
//!   cargo run --release --example speed -- <file.planet> <threads> <steps> [fine | finest]
//! With `fine` the cells are first made half as wide, with `finest` a quarter. The first few steps are not timed.
use std::path::Path;
use tectonic::planet::{Sim, PROF};

/// Every bit of what the maps show counts, so one number that is off in the last digit gives another fingerprint.
fn print_of(s: &Sim) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    let mut add = |x: u32| h = (h ^ x as u64).wrapping_mul(0x100000001b3);
    for v in [&s.z, &s.temp, &s.precip, &s.ice, &s.discharge, &s.erosion, &s.veg, &s.lake] {
        v.iter().for_each(|x| add(x.to_bits()));
    }
    s.vel.iter().for_each(|v| [v.x, v.y, v.z].iter().for_each(|x| add(x.to_bits())));
    s.col.iter().for_each(|c| [c.hc, c.ho, c.sed, c.lith].iter().for_each(|x| add(x.to_bits())));
    add((s.t as f32).to_bits());
    h
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (threads, steps): (usize, usize) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let halve = match a.get(3).map(|x| x.as_str()) { Some("fine") => 1, Some("finest") => 2, _ => 0 };
    rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
        let mut s = tectonic::saved::read(Path::new(&a[0]), |_| ()).unwrap().now;
        for k in 0..halve {
            (0..2 * k).for_each(|_| s.step());
            s.refine();
        }
        (0..4).for_each(|_| s.step());
        s.prof = Default::default();
        let clock = std::time::Instant::now();
        (0..steps).for_each(|_| s.step());
        let ms = |s: f64| s * 1e3 / steps as f64;
        println!("{} cells, {threads} threads: {:.1} ms a step; fingerprint {:016x}", s.g.n, ms(clock.elapsed().as_secs_f64()), print_of(&s));
        println!("{}", PROF.iter().zip(&s.prof).map(|(n, x)| format!("{n} {:.1}", ms(*x))).collect::<Vec<_>>().join(", "));
    });
}
