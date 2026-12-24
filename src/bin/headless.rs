//! Runs the planet without a window, prints diagnostics and writes map PNGs.
//!   headless [--level 5] [--coarse] [--seed 1] [--from -4000] [--to 0] [--every 500] [--png dir] [--events] [--flicker] [--set name=value] [--save file.planet]
use tectonic::params::Params;
use tectonic::planet::*;
use tectonic::worker::{Cmd, Worker};

fn main() {
    let mut p = Params { level: 5, ..Default::default() };
    let (mut to, mut every, mut png, mut events, mut flicker, mut threads) = (0.0f64, 250.0f64, None, false, false, 0usize);
    let mut save = None;
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < a.len() {
        let v = a.get(i + 1).cloned().unwrap_or_default();
        match a[i].as_str() {
            "--level" => p.level = v.parse().unwrap(),
            "--seed" => p.seed = v.parse().unwrap(),
            "--from" => p.t_start = v.parse().unwrap(),
            "--to" => to = v.parse().unwrap(),
            "--every" => every = v.parse().unwrap(),
            "--threads" => threads = v.parse().unwrap(),
            "--png" => png = Some(v),
            "--save" => save = Some(v),
            // Without the finer finish.
            "--coarse" => {
                p.finish = false;
                i += 1;
                continue;
            }
            "--flicker" => {
                flicker = true;
                i += 1;
                continue;
            }
            "--events" => {
                events = true;
                i += 1;
                continue;
            }
            "--set" => {
                let (k, x) = v.split_once('=').expect("name=value");
                let x: f32 = x.parse().unwrap();
                match k {
                    "slab_pull" => p.slab_pull = x, "viscosity" => p.viscosity = x, "strength" => p.strength = x,
                    "erosion" => p.erosion = x, "impact_flux" => p.impact_flux = x, "plumes" => p.plumes = x,
                    "outgassing" => p.outgassing = x, "life" => p.life = x, "solar" => p.solar = x, "tp0" => p.tp0 = x,
                    "water0" => p.water0 = x, "crust0" => p.crust0 = x, "radiogenic" => p.radiogenic = x,
                    "dt_max" => p.dt_max = x,
                    _ => panic!("unknown parameter {k}"),
                }
            }
            o => panic!("unknown option {o}"),
        }
        i += 2;
    }
    if let Some(file) = save {
        return keep(p, to as f32, every as f32, file.into());
    }
    // Run inside the pool: calling into it from outside costs a thread wake-up per parallel loop.
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
    pool.install(|| run(p, to, every, png, events, flicker));
}

/// Compute a planet as the app does, with its whole history, and save it for the app to open. It tells how far it is every `every` million years
/// and at least twice a minute, and its last line says that it is done.
fn keep(p: Params, to: f32, every: f32, file: std::path::PathBuf) {
    let start = std::time::Instant::now();
    let from = p.t_start;
    let (mut next, mut told) = (from, start);
    let w = Worker::new(p, to, || ());
    w.send(Cmd::Run(true));
    let mut asked = false;
    loop {
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(w.alive(), "the simulation stopped");
        let mut sh = w.lock();
        if let Some(s) = sh.news.take() {
            let done = sh.safe.is_some();
            println!("{}: {s} ({:.0} s)", if done { "Done" } else { "Failed" }, start.elapsed().as_secs_f32());
            std::process::exit(!done as i32);
        }
        let Some(t) = sh.live.as_ref().map(|f| f.t) else { continue };
        drop(sh);
        w.request_frame();
        if !asked && (t >= next || told.elapsed().as_secs() >= 30) {
            println!("{t:6.0} Myr, {:.0}% of the history, after {:.0} s", 100.0 * (t - from) / (to - from), start.elapsed().as_secs_f32());
            (next, told) = (next.max(t + every), std::time::Instant::now());
        }
        if t >= to && !asked {
            asked = true;
            println!("The history is complete. Saving it");
            w.send(Cmd::Save(file.clone()));
        }
    }
}

fn run(p: Params, to: f64, every: f64, png: Option<String>, events: bool, flicker: bool) {
    let start = std::time::Instant::now();
    let seed = p.seed;
    let mut s = Sim::new(p);
    let at_first = s.mantle.stored();
    println!("{:>6} {:>5} {:>5} {:>3} {:>5} {:>5} {:>5} {:>5} {:>6} {:>5} {:>7} {:>5} {:>5} {:>4} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>6} {:>5} {:>5} {:>6} {:>5} {:>5}",
        "t", "Tp", "Q", "pl", "v", "cont%", "vol", "land%", "sea", "T", "co2", "lgO2", "ice%", "age", "ridge", "sub", "volc", "ero", "super", "elev", "depth", "rain", "wood", "green", "runoff", "sed", "sol", "inland", "flood", "lakes");
    let mut next = s.t + every;
    let mut told = (s.t, s.books.flows);
    let mut budget = vec![];
    // Every cell over the last 60 Myr, step by step: 0 land, 1 sea, 2 lake.
    let mut past: Vec<Vec<u8>> = vec![];
    while s.t < to {
        s.step();
        if flicker && s.t >= to - 60.0 {
            past.push((0..s.g.n).map(|i| if s.sea[i] { 1 } else if s.lake[i] > 0.004 { 2 } else { 0 }).collect());
        }
        if s.t - told.0 >= 500.0 || s.t >= to {
            let years = (s.t - told.0) * 1e6;
            let rate: Vec<f64> = (0..7).map(|k| (s.books.flows[k] - told.1[k]) / years).collect();
            budget.push(format!("budget {:6.0} {} net {:5.2}", s.t, rate.iter().map(|x| format!("{x:6.2}")).collect::<Vec<_>>().join(" "), rate.iter().sum::<f64>()));
            told = (s.t, s.books.flows);
        }
        if s.t >= next || s.t >= to {
            next += every;
            let k = mean(&s, every as f32);
            println!("{:6.0} {:5.0} {:5.1} {:3.0} {:5.1} {:5.1} {:5.2} {:5.1} {:6.2} {:5.1} {:7.0} {:5.1} {:5.1} {:4.0} {:5.2} {:5.2} {:5.2} {:5.0} {:5.2} {:5.0} {:5.0} {:5.2} {:5.0} {:5.0} {:6.1} {:5.1} {:5.1} {:6.0} {:5.0} {:5.1}",
                s.t, k.tp, k.q_total, k.plates, k.v_rms, k.cont_area * 100.0, k.crust_vol, k.land * 100.0, k.sea_level, k.temp, k.co2, k.o2,
                k.ice * 100.0, k.seafloor_age, k.ridge_rate, k.subduct_rate, k.volcanism, k.erosion, k.supercont, k.land_elev, k.ocean_depth, k.rain, k.forest * 100.0, k.green * 100.0, k.runoff, k.sed_flux, k.sol_flux, k.inland * 100.0, k.flooded * 100.0, k.lakes * 100.0);
            if let Some(dir) = &png {
                std::fs::create_dir_all(dir).unwrap();
                write_map(&s, &format!("{dir}/s{seed}_{:04.0}.png", s.t - s.p.t_start as f64));
            }
        }
    }
    if events {
        for e in &s.events {
            println!("{:7.1} {:?}: {}", e.t, e.kind, e.text);
            e.after.lines().for_each(|l| println!("          {l}"));
        }
    }
    if flicker {
        let total: f32 = s.g.area.iter().sum();
        let (mut all, mut back) = ([0f32; 3], [[0f32; 3]; 3]);
        for w in past.windows(3) {
            for i in 0..s.g.n {
                let (a, b, c) = (w[0][i] as usize, w[1][i] as usize, w[2][i] as usize);
                all[b] += s.g.area[i];
                if a == c && a != b {
                    back[a][b] += s.g.area[i];
                }
            }
        }
        let pct = |x: f32| x / total / past.len().saturating_sub(2).max(1) as f32 * 100.0;
        println!("flicker: land, sea and lakes cover {:.1}, {:.1} and {:.1}% of the planet; for a single step {:.3}% is land, {:.3}% sea and {:.3}% lake", pct(all[0]), pct(all[1]), pct(all[2]),
            pct(back[1][0] + back[2][0]), pct(back[0][1] + back[2][1]), pct(back[0][2] + back[1][2]));
    }
    let el = start.elapsed().as_secs_f64();
    println!("water {:.2} of today's ocean", s.water / tectonic::params::OCEAN_KM3);
    println!("seed {seed}: {} steps in {el:.1}s ({:.1} ms/step), craters {} of {}",
        s.steps, el * 1000.0 / s.steps as f64, s.craters.len(), s.impacts_total);
    let b = &s.books;
    let mean = |v: [f64; 3]| v.map(|x| format!("{:.4}%", x / s.steps as f64 * 100.0)).join(" ");
    println!("mass: worst process imbalance {:.1e}; rounding error removed per step (felsic, basalt, sediment): {} net, {} gross; mantle gained {:+.2e} Gt",
        b.worst, mean(b.fixed), mean(b.fixed_abs), b.mantle);
    let (m, c) = (&s.mantle, &s.clim);
    println!("heat inside, 1e30 J: {:.2} made by radioactivity, {:.3} left by impacts, {:.2} lost through the ground, so {:+.2} since the start (stored: {:+.2}); the core is at {:.0} C and gives {:.1} TW",
        m.heat.made * 3.156e-5, m.heat.hits * 3.156e-5, m.heat.lost * 3.156e-5, (m.heat.made + m.heat.hits - m.heat.lost) * 3.156e-5, (m.stored() - at_first) * 3.156e-5, m.core, m.q_core);
    println!("heat at the surface, W/m2: {:.2} of sunlight kept and {:.2} from inside, {:.2} radiated to space", c.kept, c.inner, c.lost);
    let share = |lo: f32, hi: f32| {
        let (mut a, mut z) = (0.0, 0.0);
        for i in (0..s.g.n).filter(|&i| s.col[i].hc >= lo && s.col[i].hc < hi) {
            a += s.g.area[i];
            z += s.g.area[i] * (s.z[i] - s.sea_level);
        }
        format!("{:.0}% at {:+.1} km", a / 5.1e6, z / a.max(1.0))
    };
    println!("felsic crust 0-15 km thick: {}; 15-25: {}; 25-35: {}; 35-45: {}; more: {}",
        share(0.0, 15.0), share(15.0, 25.0), share(25.0, 35.0), share(35.0, 45.0), share(45.0, 999.0));
    // Yearly water budget: depth over the whole planet and over land, and how land divides into climates.
    let over = |v: &dyn Fn(usize) -> f32, pick: &dyn Fn(usize) -> bool| {
        let (mut x, mut a) = (0.0, 0.0);
        (0..s.g.n).filter(|&i| pick(i)).for_each(|i| (x, a) = (x + v(i) * s.g.area[i], a + s.g.area[i]));
        x / a.max(1.0)
    };
    let land = |i: usize| !s.sea[i];
    println!("yearly water: rain {:.2} m everywhere, {:.2} m on land, of which {:.2} m evaporates; {:.0}% of land gets under 0.25 m, {:.0}% over 1.5 m; ice gains {:.1} thousand km3, {:.1} melts, {:.1} calves",
        over(&|i| s.precip[i], &|_| true), over(&|i| s.precip[i], &land), over(&|i| s.evap[i], &land),
        over(&|i| (s.precip[i] < 0.25) as u8 as f32 * 100.0, &land), over(&|i| (s.precip[i] > 1.5) as u8 as f32 * 100.0, &land),
        s.ice_gain / 1e3, s.ice_melt / 1e3, s.calved / 1e3);
    let cont = |i: usize| s.col[i].cont();
    let part = |f: &dyn Fn(usize) -> bool| over(&|i| f(i) as u8 as f32 * 100.0, &cont);
    let below = |i: usize| land(i) && s.z[i] < s.sea_level;
    println!("continents: {:.0}% under open sea, {:.1}% under inland sea, {:.1}% under lakes, {:.1}% dry below sea level",
        part(&|i| !land(i) && s.shelter[i] < 0.65), part(&|i| !land(i) && s.shelter[i] >= 0.65), part(&|i| land(i) && s.lake[i] > 0.002), part(&|i| below(i) && s.lake[i] <= 0.002));
    let mean = |f: &dyn Fn(usize) -> f32, on: &dyn Fn(usize) -> bool| {
        let (mut a, mut b) = (0.0, 0.0);
        for i in (0..s.g.n).filter(|&i| !s.sea[i] && s.ice[i] <= 0.05 && s.lake[i] <= 0.002 && on(i)) {
            a += f(i) * s.g.area[i];
            b += s.g.area[i];
        }
        a / b.max(1.0) * 100.0
    };
    let green = |i: usize| s.cover[i].green();
    let mild = |i: usize| s.temp[i] > 8.0;
    println!("plants: {:.0}% forest, {:.0}% grass and shrubs, {:.0}% moss on ice-free land; floodplains are {:.1}% of land and rivers keep {:.1}% moist",
        mean(&|i| s.cover[i].wood, &|_| true), mean(&|i| s.cover[i].herb, &|_| true), mean(&|i| s.cover[i].moss, &|_| true), mean(&|i| s.plain[i], &|_| true), mean(&|i| s.banks[i], &|_| true));
    println!("plants hold {:.0} km3 of water and the soil {:.1} thousand; plants send {:.1} thousand km3 a year back to the air that bare ground would shed, out of {:.1} evaporating from land",
        s.plant_water, s.soil_water * 1e-3, s.extra_evaporation() * 1e-3, (0..s.g.n).filter(|&i| !s.sea[i]).map(|i| (s.evap[i] * 1e-3 * s.g.area[i]) as f64).sum::<f64>() * 1e-3);
    let row = |on: &dyn Fn(usize, f32, f32) -> bool, cuts: &[f32]| cuts.windows(2).map(|c| format!("{:.0}", mean(&green, &|i| on(i, c[0], c[1])))).collect::<Vec<_>>().join(" ");
    let wet = |i: usize| s.wetness(i);
    let summer = |i: usize| s.temp[i] + s.swing[i];
    println!("green %: by rain over thirst (0, .1, .2, .4, .7, 1, 99; places over 8 C): {}; by warmest month (-60, 0, 4, 8, 12, 20, 60 C; rain over thirst): {}",
        row(&|i, a, b| mild(i) && wet(i) >= a && wet(i) < b, &[0.0, 0.1, 0.2, 0.4, 0.7, 1.0, 99.0]),
        row(&|i, a, b| wet(i) > 1.0 && summer(i) >= a && summer(i) < b, &[-60.0, 0.0, 4.0, 8.0, 12.0, 20.0, 60.0]));
    println!("green % of mild land with 0.25-0.6 m of rain: by humidity (0, .5, .6, .7, 1): {}; in deserts (rain under 0.15 of thirst) by share watered by rivers (0, .02, .06, 1): {}",
        row(&|i, a, b| mild(i) && (0.25..0.6).contains(&s.precip[i]) && s.damp[i] >= a && s.damp[i] < b, &[0.0, 0.5, 0.6, 0.7, 1.01]),
        row(&|i, a, b| mild(i) && wet(i) < 0.15 && s.banks[i] >= a && s.banks[i] < b, &[0.0, 0.02, 0.06, 1.0]));
    let water = |f: &dyn Fn(usize) -> f32| (0..s.g.n).filter(|&i| land(i)).map(|i| f(i) * s.discharge[i]).sum::<f32>() / (0..s.g.n).filter(|&i| land(i)).map(|i| s.discharge[i]).sum::<f32>();
    println!("seasons: the wetter half-year brings {:.0}% of river water; {:.0}% of land has rivers with over 80%",
        water(&|i| s.summer_flow[i].max(1.0 - s.summer_flow[i])) * 100.0, over(&|i| ((s.summer_flow[i] - 0.5).abs() > 0.3) as u8 as f32 * 100.0, &land));
    // Follow every sizeable river from cell to cell. Its water may not rise.
    let top = |i: usize| if s.sea[i] { s.sea_level } else { s.z[i] + s.lake[i] - s.gorge[i] };
    let (mut all, mut up, mut gorges, mut far) = (0, [0; 2], 0, 0f32);
    for i in (0..s.g.n).filter(|&i| land(i) && s.discharge[i] > 10.0 && s.flow[i] < 6) {
        let rise = (top(s.g.nb(i)[s.flow[i] as usize] as usize) - top(i)) * 1e3;
        all += 1;
        gorges += (s.gorge[i] > 0.01) as i32;
        [1.0, 20.0].iter().zip(&mut up).for_each(|(m, u)| *u += (rise > *m) as i32);
        far = far.max(rise);
    }
    println!("rivers: of {all} stretches {} climb by over 1 m, {} by over 20 m, the worst by {far:.1} m; {gorges} run in gorges", up[0], up[1]);
    // Landforms narrower than a cell.
    let total = |f: &dyn Fn(usize) -> f32| (0..s.g.n).map(|i| f(i) * s.g.area[i]).sum::<f32>();
    let (deep, wide) = (|i: usize| s.valley[i].depth(), |i: usize| s.valley[i].width(s.g.dx, s.ice_age[i]));
    let dry = |i: usize| land(i) && s.lake[i] <= 0.002;
    let mut top: Vec<usize> = (0..s.g.n).filter(|&i| dry(i) && s.discharge[i] > 5.0 && tectonic::planet::valleys::is_canyon(deep(i), wide(i))).collect();
    top.sort_by(|&a, &b| deep(b).total_cmp(&deep(a)));
    println!("canyons: {:.1}% of land has a valley over 0.3 km deep, {:.1}% over 1 km; {} canyons over 1 km deep; deepest: {}",
        over(&|i| (deep(i) > 0.3) as u8 as f32 * 100.0, &dry), over(&|i| (deep(i) > 1.0) as u8 as f32 * 100.0, &dry), top.iter().filter(|&&i| deep(i) > 1.0).count(),
        top.iter().take(6).map(|&i| format!("{:.0} m deep, {:.0} km wide, {:.0} km3/yr, ground at {:.1} km", deep(i) * 1e3, wide(i), s.discharge[i], s.z[i] - s.sea_level)).collect::<Vec<_>>().join("; "));
    let mut f: Vec<usize> = (0..s.g.n).filter(|&i| s.fjord[i] > 0.0).collect();
    f.sort_by(|&a, &b| s.fjord[b].total_cmp(&s.fjord[a]));
    println!("glaciers take {:.0}% of all worn rock; fjords: in {} cells, {} under ice; depth: {}; lakes dug by ice in {} more", s.ice_wear * 100.0, f.len(), f.iter().filter(|&&i| s.ice[i] > 0.05).count(),
        f.iter().step_by((f.len() / 6).max(1)).map(|&i| format!("{:.0} m", s.fjord[i] * 1e3)).collect::<Vec<_>>().join(", "), (0..s.g.n).filter(|&i| land(i) && s.valley[i].scour > 0.1 && s.fjord[i] == 0.0).count());
    let mut d: Vec<f32> = (0..s.g.n).map(|i| s.delta[i] * s.g.area[i] / 1e3).filter(|&d| d > 0.0).collect();
    d.sort_by(|a, b| b.total_cmp(a));
    println!("deltas: {:.2} million km2 in {} cells, largest shares {:.0?} thousand km2", total(&|i| s.delta[i]) / 1e6, d.len(), &d[..d.len().min(6)]);
    println!("swamps: {:.1}% of land; they bury {:.3} Tmol of carbon a year", over(&|i| s.swamp[i] * 100.0, &land), s.coal);
    let sandy = |on: &dyn Fn(usize) -> bool, w: &dyn Fn(usize) -> f32| {
        let on: Vec<usize> = (0..s.g.n).filter(|&i| s.col[i].sed > 0.05 && on(i)).collect();
        100.0 * on.iter().map(|&i| s.col[i].sand * w(i)).sum::<f32>() / on.iter().map(|&i| w(i)).sum::<f32>().max(1.0)
    };
    let (thick, below) = (|i: usize| s.col[i].sed * s.g.area[i], |i: usize| s.sea_level - s.z[i]);
    println!("sand: {:.0}% of what rivers bring to the sea, {:.0}% of the ground, {:.0}% of all sediment; {:.0}% on land, {:.0}% on shelves, {:.0}% below 3 km of water; {:.0}% of it is not quartz", s.sand_flux * 100.0,
        sandy(&land, &|i| s.g.area[i]), sandy(&|_| true, &thick), sandy(&land, &thick), sandy(&|i| s.sea[i] && below(i) < 0.4, &thick), sandy(&|i| s.sea[i] && below(i) > 3.0, &thick), s.soft_sand * 100.0);
    println!("crust budget, km3/yr: {}", books::FLOWS.join(", "));
    budget.iter().for_each(|b| println!("{b}"));
    let tot: f64 = s.prof.iter().sum();
    println!("space: brought {:.2}% of an ocean, took {:.1}%", s.from_space / 1.335e7, s.to_space / 1.335e7);
    println!("{}", PROF.iter().zip(&s.prof).map(|(n, v)| format!("{n} {:.0}%", v / tot * 100.0)).collect::<Vec<_>>().join("  "));
}

/// Average of the statistics over the last `span` Myr.
fn mean(s: &Sim, span: f32) -> Stat {
    let t1 = s.t as f32;
    let v: Vec<&Stat> = s.stats.iter().rev().take_while(|k| k.t > t1 - span).collect();
    let n = v.len().max(1) as f32;
    let mut o = Stat::default();
    macro_rules! avg { ($($f:ident),*) => { $( o.$f = v.iter().map(|k| k.$f).sum::<f32>() / n; )* } }
    avg!(tp, q_total, plates, v_rms, cont_area, crust_vol, land, sea_level, water, temp, co2, o2, ice, seafloor_age, ridge_rate, subduct_rate, volcanism, erosion, supercont, land_elev, ocean_depth, rain, forest, green, ice_gain, calved, runoff, sed_flux, sol_flux, inland, flooded, lakes);
    o
}

/// Two stacked equirectangular maps: relief and plates.
fn write_map(s: &Sim, path: &str) {
    use tectonic::math::V3;
    let (w, h) = (720usize, 360usize);
    let mut buf = vec![0u8; w * h * 2 * 3];
    for y in 0..h {
        for x in 0..w {
            let p = V3::from_lat_lon(90.0 - (y as f32 + 0.5) * 0.5, (x as f32 + 0.5) * 0.5 - 180.0);
            let i = s.g.nearest(p) as usize;
            let z = s.z[i] - s.sea_level;
            let c = if s.ice[i] > 0.05 { [235.0, 242.0, 250.0] } else if !s.sea[i] && s.lake[i] > 0.002 { [120.0, 200.0, 235.0] } else if s.sea[i] {
                let f = (-z / 6.0).min(1.0);
                [90.0 * (1.0 - f) + 5.0, 170.0 * (1.0 - f) + 15.0, 215.0 * (1.0 - f) + 50.0]
            } else {
                let f = (z / 4.0).clamp(0.0, 1.0);
                [80.0 + 130.0 * f, 140.0 + 10.0 * f, 70.0 + 80.0 * f]
            };
            let edge = matches!(s.btype[i], B_TRENCH | B_COLLISION);
            for k in 0..3 {
                buf[(y * w + x) * 3 + k] = c[k] as u8;
                let id = s.plates[s.own[i] as usize].id.wrapping_mul(2654435761);
                let mut v = 60 + ((id >> (8 * k + 4)) & 127) as u8;
                if s.col[i].cont() { v = v.saturating_add(60); }
                if s.btype[i] == B_RIDGE { v = if k == 0 { 255 } else { 60 }; }
                if edge { v = if k == 2 { 255 } else { 20 }; }
                buf[((y + h) * w + x) * 3 + k] = v;
            }
        }
    }
    let f = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let mut e = png::Encoder::new(f, w as u32, h as u32 * 2);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&buf).unwrap();
}
