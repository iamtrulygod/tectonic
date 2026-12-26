//! Holds the plates of a planet against reconstructions of the real ones: plates <file.planet> <end, Myr> <threads> [luck]
//! Every 5 Myr it takes the measures of Zahirovic and others 2015 (speeds by share of continent and of edge that sinks) and of Williams and others 2015
//! (how trenches move). Lines that start with = hold name and value, for averaging over runs.
use std::path::Path;
use tectonic::math::V3;
use tectonic::saved;

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    if v.is_empty() { f64::NAN } else { v[v.len() / 2] }
}
struct Plate {
    /// Share of the planet, of continent on it, and of its edge that sinks under another.
    size: f64,
    cont: f64,
    sinks: f64,
    speed: f64,
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (end, threads): (f64, usize) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let luck = a.get(3).map_or(0, |x| x.parse().unwrap());
    rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| go(&a[0], end, luck));
}
fn go(file: &str, end: f64, luck: usize) {
    let mut s = saved::read(Path::new(file), |_| ()).unwrap().now;
    // Another run of chance gives another history from the same start.
    for _ in 0..luck {
        s.rng.below(10);
    }
    let g = s.g.clone();
    let old = s.events.len();
    let from = s.t;
    let all: f64 = g.area.iter().map(|&a| a as f64).sum();
    let mut plates: Vec<Plate> = vec![];
    // Seaward speed of each piece of trench, how fast plates close there, and its length; how much of the closing the plate that sinks does.
    let mut trench: Vec<(f64, f64, f64)> = vec![];
    let (mut sunk, mut n, mut counts, mut ranks) = (0f64, 0f64, [0f64; 2], [0f64; 10]);
    let (mut v_all, mut v_cont, mut a_cont, mut turn, mut land, mut ridge, mut other) = (0f64, 0f64, 0f64, 0f64, 0f64, 0f64, 0f64);
    // Pieces of trench with the time since which there has been one there, carried along by the plate above; ages and lengths since 250 Myr after the start.
    let (mut rims, mut ages): (Vec<(usize, f64, V3)>, Vec<(f64, f64)>) = (vec![], vec![]);
    let (mut floor_age, mut floor) = (0f64, 0f64);
    let start = s.t;
    let mut next = s.t;
    // Felsic crust made above trenches and sea floor that sank, for the whole planet and every step.
    let (mut arcs, mut gone) = (0f64, 0f64);
    while s.t < end - 0.01 {
        let had = s.books.flows[0];
        s.step();
        arcs += s.books.flows[0] - had;
        gone += s.stats.last().map_or(0.0, |k| k.subduct_rate as f64 * 1e6 * s.dt as f64);
        if s.t < next {
            continue;
        }
        next += 5.0;
        n += 1.0;
        // Speeds are told in the frame in which the plates as a whole do not turn.
        let nr = (0..g.n).fold(V3::ZERO, |m, i| m + g.pos[i].cross(s.vel[i]) * (g.area[i] * 1.5 / all as f32));
        turn += nr.len() as f64;
        let vel: Vec<V3> = (0..g.n).map(|i| s.vel[i] - nr.cross(g.pos[i])).collect();
        let np = s.plates.len();
        let (mut size, mut cont, mut v2, mut rim, mut down) = (vec![0f64; np], vec![0f64; np], vec![0f64; np], vec![0f64; np], vec![0f64; np]);
        for i in 0..g.n {
            let (p, w, v) = (s.own[i] as usize, g.area[i] as f64, vel[i].dot(vel[i]) as f64);
            size[p] += w;
            v2[p] += w * v;
            v_all += w * v;
            if s.col[i].cont() {
                cont[p] += w;
                a_cont += w;
                v_cont += w * v;
                land += if s.sea[i] { 0.0 } else { w };
            }
            for (k, &j) in g.nb(i).iter().enumerate() {
                let j = j as usize;
                if s.own[j] == s.own[i] {
                    continue;
                }
                // Edges run in zigzags between the cells, 1.27 times as long as they are.
                let (l, d) = (g.elen[i][k] as f64 / 1.272, g.dir[i][k]);
                let conv = (vel[i] - vel[j]).dot(d) as f64;
                rim[p] += l;
                if conv > 0.0 && s.overriding[j] && !s.overriding[i] && s.col[j].slab > 1.0 && !s.col[i].cont() {
                    down[p] += l;
                    trench.push((-vel[j].dot(d) as f64, conv, l));
                    sunk += conv * l;
                } else if conv < -5.0 {
                    ridge += 0.5 * l;
                } else {
                    other += 0.5 * l;
                }
            }
        }
        // A trench goes on where the nearest one 5 Myr ago lay within 300 km, moved with the plate that is above it now, and sank the same way.
        let mut now: Vec<(usize, f64, V3)> = vec![];
        for i in (0..g.n).filter(|&i| s.overriding[i] && s.col[i].slab > 1.0) {
            let (mut l, mut way) = (0f64, V3::ZERO);
            for (k, &j) in g.nb(i).iter().enumerate() {
                let j = j as usize;
                if s.own[j] != s.own[i] && !s.overriding[j] && !s.col[j].cont() && (vel[i] - vel[j]).dot(g.dir[i][k]) > 0.0 {
                    l += g.elen[i][k] as f64 / 1.272;
                    way += g.dir[i][k] * g.elen[i][k];
                }
            }
            if l == 0.0 {
                continue;
            }
            let back = (g.pos[i] - s.vel[i] * (5.0 / 6371.0)).norm();
            let last = rims.iter().filter(|r| r.2.dot(way) > 0.0).map(|r| (g.pos[r.0].dot(back), r.1)).max_by(|a, b| a.0.total_cmp(&b.0));
            let since = last.filter(|x| x.0 > (300f32 / 6371.0).cos()).map_or(s.t, |x| x.1);
            now.push((i, since, way));
            if s.t > start + 250.0 {
                ages.push((s.t - since, l));
            }
        }
        (0..g.n).filter(|&i| !s.col[i].cont() && s.col[i].hc < 2.0).for_each(|i| {
            floor_age += (g.area[i] * (s.t as f32 - s.col[i].t_sea)) as f64;
            floor += g.area[i] as f64;
        });
        rims = now;
        let mut by_size = size.clone();
        by_size.sort_by(|a, b| b.total_cmp(a));
        (0..10.min(np)).for_each(|k| ranks[k] += by_size[k] / all);
        counts[0] += np as f64;
        counts[1] += size.iter().filter(|&&a| a > 0.01 * all).count() as f64;
        plates.extend((0..np).filter(|&p| size[p] > 0.0).map(|p| Plate { size: size[p] / all, cont: cont[p] / size[p], sinks: down[p] / rim[p].max(1.0), speed: (v2[p] / size[p]).sqrt() }));
    }
    let put = |name: &str, x: f64| println!("= {name} = {x:.3}");
    // The reconstructions know 10 to 31 plates at a time, so the smallest are left out. Median speed, and how many plates there are of each kind.
    for (name, which) in [
        ("any", (|_| true) as fn(&Plate) -> bool),
        ("no edge sinks", |p| p.sinks == 0.0),
        ("under 25% of the edge sinks", |p| p.sinks > 0.0 && p.sinks < 0.25),
        ("over 25% of the edge sinks", |p| p.sinks >= 0.25),
        ("over 50% continent", |p| p.cont > 0.5),
        ("25-50% continent", |p| p.cont > 0.25 && p.cont <= 0.5),
        ("under 25% continent", |p| p.cont <= 0.25),
        ("over 25% continent and under 20% sinks", |p| p.cont > 0.25 && p.sinks < 0.2),
        ("under 25% continent and over 20% sinks", |p| p.cont <= 0.25 && p.sinks > 0.2),
    ] {
        let mut v: Vec<f64> = plates.iter().filter(|p| p.size > 0.002 && which(p)).map(|p| p.speed).collect();
        put(&format!("speed, {name}"), median(&mut v));
        put(&format!("plates, {name}"), v.len() as f64 / n);
        put(&format!("area, {name}, %"), 100.0 * plates.iter().filter(|p| which(p)).map(|p| p.size).sum::<f64>() / n);
    }
    put("speed of all ground, rms", (v_all / (n * all)).sqrt());
    put("speed of continents, rms", (v_cont / a_cont).sqrt());
    put("turning of all plates together", turn / n * (2f64 / 3.0).sqrt());
    let long: f64 = trench.iter().map(|t| t.2).sum();
    let mean = |f: &dyn Fn(&(f64, f64, f64)) -> f64| trench.iter().map(|t| f(t) * t.2).sum::<f64>() / long;
    let back = mean(&|t| t.0);
    put("trench, 1000 km", long / n / 1e3);
    put("ridge, 1000 km", ridge / n / 1e3);
    put("other edges, 1000 km", other / n / 1e3);
    ages.sort_by(|a, b| a.0.total_cmp(&b.0));
    let long_all: f64 = ages.iter().map(|a| a.1).sum();
    put("age of trenches, mean", ages.iter().map(|a| a.0 * a.1).sum::<f64>() / long_all);
    let mut sum = 0.0;
    put("age of trenches, median", ages.iter().find(|a| { sum += a.1; sum > 0.5 * long_all }).map_or(0.0, |a| a.0));
    for v in [20.0, 60.0, 150.0] {
        put(&format!("trenches over {v} Myr old, %"), 100.0 * ages.iter().filter(|a| a.0 > v).map(|a| a.1).sum::<f64>() / long_all);
    }
    put("closing at trenches", mean(&|t| t.1));
    put("closing at trenches, median", median(&mut trench.iter().map(|t| t.1).collect::<Vec<_>>()));
    put("floor that sinks, km2 a year", sunk / n * 1e-6);
    put("trench falls back, mean", back);
    put("trench falls back, spread", mean(&|t| (t.0 - back).powi(2)).sqrt());
    put("trench moves, mean size", mean(&|t| t.0.abs()));
    put("trench falls back, %", 100.0 * mean(&|t| (t.0 > 0.0) as u8 as f64));
    put("trench falls back over 30, %", 100.0 * mean(&|t| (t.0 > 30.0) as u8 as f64));
    put("trench comes on over 30, %", 100.0 * mean(&|t| (t.0 < -30.0) as u8 as f64));
    for v in [5.0, 10.0, 20.0] {
        put(&format!("trench closes under {v}, %"), 100.0 * mean(&|t| (t.1 < v) as u8 as f64));
    }
    put("age of sea floor", floor_age / floor);
    put("mantle at the end, C", s.mantle.tp as f64);
    put("heat lost at the end, TW", s.mantle.q_total as f64);
    for k in ["spreads along a coast", "spreads through", "along a quiet coast", "in the open ocean", "strip of plate", "rift opens", "welded"] {
        put(&format!("in 100 Myr: {k}"), s.events[old..].iter().filter(|e| e.text.contains(k)).count() as f64 / (s.t - from) * 100.0);
    }
    put("plates in all", counts[0] / n);
    put("plates over 1%", counts[1] / n);
    (0..10).for_each(|k| put(&format!("size of plate {}, %", k + 1), 100.0 * ranks[k] / n));
    put("crust that arcs make, km3 for each km2 that sinks", arcs / gone);
    put("land, %", 100.0 * land / (n * all));
    put("continents, %", 100.0 * a_cont / (n * all));
    put("felsic crust, today's = 1", s.crust_volume() as f64 / 7.2e9);
}
