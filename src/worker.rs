//! Runs the planet on its own thread and shares what the interface needs.
use crate::history::*;
use crate::math::V3;
use crate::params::Params;
use crate::planet::*;
use crate::saved::{self, Info};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::*;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Time between automatic saves. Large planets take longer to save and are saved less often, so that it never takes more than a thirtieth of the time.
const EVERY: Duration = Duration::from_secs(600);

/// An asteroid placed by the user.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hit {
    pub t: f32,
    pub pos: V3,
    /// Impactor diameter, km.
    pub km: f32,
}
crate::fields!(Hit { t, pos, km });

pub enum Cmd {
    /// Start a new planet.
    Reset(Params),
    /// Rewind to the last checkpoint at or before `t` and continue with these inputs.
    Branch { t: f32, params: Params, hits: Vec<Hit> },
    Run(bool),
    Until(f32),
    /// Write the planet to a file.
    Save(PathBuf),
    /// Take a planet from a file instead of this one.
    Open(PathBuf),
    /// Keep writing the planet to this file while computing, or stop doing so.
    Auto(Option<PathBuf>),
    Quit,
}

#[derive(Default)]
pub struct Shared {
    pub snaps: Vec<Arc<Snap>>,
    pub stats: Vec<Stat>,
    pub events: Vec<Event>,
    pub live: Option<Arc<Frame>>,
    pub hits: Vec<Hit>,
    pub ms_per_step: f32,
    pub myr_per_s: f32,
    /// What is being done to a file, and the share done.
    pub busy: Option<(&'static str, f32)>,
    /// How the last save or opening went.
    pub news: Option<String>,
    /// What the planet that was just opened was made with.
    pub opened: Option<Info>,
    /// The last moment of the planet that is safe in a file.
    pub safe: Option<f32>,
}

pub struct Worker {
    tx: Sender<Cmd>,
    shared: Arc<Mutex<Shared>>,
    /// Set when the interface has taken the last live frame and can use another.
    want: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Worker {
    pub fn new(p: Params, until: f32, notify: impl Fn() + Send + 'static) -> Worker {
        let (tx, rx) = channel();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let want = Arc::new(AtomicBool::new(true));
        let (s, w) = (shared.clone(), want.clone());
        let thread = std::thread::Builder::new()
            .name("planet".into())
            .spawn(move || {
                // Leave one core for drawing.
                let cores = rayon::current_num_threads();
                let pool = rayon::ThreadPoolBuilder::new().num_threads((cores - 1).max(1)).build().unwrap();
                pool.install(|| run(p, until, rx, s, w, notify));
            })
            .unwrap();
        Worker { tx, shared, want, thread: Some(thread) }
    }
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
    pub fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn request_frame(&self) {
        self.want.store(true, Relaxed);
    }
    pub fn alive(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.send(Cmd::Quit);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The next archive time. Fixed multiples, so rewinding repeats the same schedule.
fn next_multiple(t: f32, every: f32) -> f32 {
    ((t / every).floor() + 1.0) * every
}

/// Automatic saves: the file, when the next is due, and the moment of the last.
struct Auto {
    path: PathBuf,
    due: Instant,
    t: f64,
}

fn run(p: Params, mut until: f32, rx: Receiver<Cmd>, shared: Arc<Mutex<Shared>>, want: Arc<AtomicBool>, notify: impl Fn()) {
    let lock = || shared.lock().unwrap_or_else(|e| e.into_inner());
    let tell = |what: &'static str, x: f32| {
        lock().busy = Some((what, x));
        notify();
    };
    let name = |p: &Path| p.file_stem().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let save = |path: &Path, s: &Sim, saves: &[Sim], hits: &[Hit], until: f32| {
        let snaps = lock().snaps.clone();
        let info = Info::new(s.p.clone(), s.t as f32, until, hits.to_vec());
        let r = saved::write(path, &info, &snaps, saves, s, |x| tell("Saving the planet", x));
        let mut sh = lock();
        sh.busy = None;
        if r.is_ok() {
            sh.safe = Some(info.t);
        }
        sh.news = Some(match r {
            Ok(size) => format!("Saved \u{201c}{}\u{201d}, {}", name(path), saved::size(size)),
            Err(e) => format!("Could not save the planet: {e}"),
        });
        drop(sh);
        notify();
    };
    let mut auto: Option<Auto> = None;
    let mut s = Sim::new(p);
    let mut saves: Vec<Sim> = vec![s.clone()];
    let mut hits: Vec<Hit> = vec![];
    let mut running = true;
    let (mut next_snap, mut next_save) = (s.t as f32, s.t as f32 + checkpoint_interval(s.p.level));
    let mut events_sent = 0;
    let mut clock = (Instant::now(), s.t, s.steps);
    let mut fresh = true;
    loop {
        // Commands: wait for one when there is nothing to compute.
        loop {
            let idle = !running || s.t as f32 >= until;
            let c = if idle && !fresh { rx.recv().map_err(|_| TryRecvError::Disconnected) } else { rx.try_recv() };
            match c {
                Ok(Cmd::Quit) | Err(TryRecvError::Disconnected) => return,
                Err(TryRecvError::Empty) => break,
                Ok(Cmd::Run(r)) => running = r,
                Ok(Cmd::Until(t)) => until = t,
                Ok(Cmd::Save(path)) => save(&path, &s, &saves, &hits, until),
                Ok(Cmd::Auto(path)) => {
                    auto = path.map(|path| Auto { path, due: Instant::now() + EVERY, t: f64::NAN });
                    if let Some(a) = auto.as_mut().filter(|_| s.t as f32 >= until) {
                        save(&a.path, &s, &saves, &hits, until);
                        a.t = s.t;
                    }
                }
                Ok(Cmd::Open(path)) => match saved::read(&path, |x| tell("Opening the planet", x)) {
                    Ok(p) => {
                        (s, saves, hits, until) = (p.now, p.saves, p.info.hits.clone(), p.info.until);
                        // It waits for the play button, so that nothing changes unasked.
                        (running, auto) = (false, None);
                        let what = format!("Opened \u{201c}{}\u{201d}", name(&path));
                        *lock() = Shared {
                            snaps: p.snaps, stats: s.stats.clone(), events: s.events.clone(), hits: hits.clone(), live: Some(Arc::new(Frame::of(&s))), safe: Some(p.info.t), opened: Some(p.info),
                            news: Some(if p.older { what + ". Another version of Tectonic made it, so its future may differ a little" } else { what }), ..Default::default()
                        };
                        fresh = true;
                    }
                    Err(e) => {
                        let mut sh = lock();
                        (sh.busy, sh.news) = (None, Some(format!("Could not open \u{201c}{}\u{201d}: {e}", name(&path))));
                        drop(sh);
                        notify();
                    }
                },
                Ok(Cmd::Reset(p)) => {
                    // The grid it began with: by now it may be on a finer one.
                    s = if p.level == s.p.level { Sim::with_grid(p, saves[0].g.clone()) } else { Sim::new(p) };
                    saves = vec![s.clone()];
                    (hits, auto) = (vec![], None);
                    let mut sh = lock();
                    *sh = Shared::default();
                    drop(sh);
                    fresh = true;
                }
                Ok(Cmd::Branch { t, params, hits: h }) => {
                    let keep = saves.iter().rposition(|c| (c.t as f32) < t).unwrap_or(0);
                    saves.truncate(keep + 1);
                    s = saves[keep].clone();
                    s.p = Params { seed: s.p.seed, level: s.p.level, t_start: s.p.t_start, ..params };
                    hits = h;
                    let now = s.t as f32;
                    let mut sh = lock();
                    sh.snaps.retain(|x| x.t <= now);
                    sh.stats.truncate(s.stats.len());
                    sh.events.truncate(s.events.len());
                    sh.hits = hits.clone();
                    (sh.live, sh.safe) = (None, None);
                    drop(sh);
                    fresh = true;
                }
            }
            if fresh {
                let last = s.t as f32;
                events_sent = s.events.len();
                next_snap = if s.steps == 0 { last } else { next_multiple(last, s.snap_every()) };
                next_save = saves.last().map_or(last, |c| c.t as f32) + checkpoint_interval(s.p.level);
                clock = (Instant::now(), s.t, s.steps);
                break;
            }
        }
        let stop = s.t as f32 >= until || !running;
        let mut changed = false;
        if !stop {
            let now = s.t as f32;
            // Keep the last moment on the old grid, and the first on the finer one, so that no picture has to blend the two.
            changed = s.due_finer();
            if changed {
                let f = Frame::of(&s);
                let mut sh = lock();
                if sh.snaps.last().is_none_or(|l| l.t < f.t) {
                    sh.snaps.push(Arc::new(Snap::pack(&f)));
                }
                drop(sh);
                saves.push(s.clone());
                next_save = now + checkpoint_interval(s.p.level);
            }
            s.step();
            // Asteroids that fall in this step strike in the next. They belong to the state, so that a planet taken up again from here knows them.
            s.pending_impacts.extend(hits.iter().filter(|h| h.t > now && h.t <= s.t as f32).map(|h| (h.pos, crater_km(h.km))));
        }
        let t = s.t as f32;
        let done = t >= until;
        let snap = t >= next_snap || changed || (done && !stop);
        if snap || fresh || want.swap(false, Relaxed) || done {
            let f = Arc::new(Frame::of(&s));
            let packed = snap.then(|| Arc::new(Snap::pack(&f)));
            let mut sh = lock();
            sh.live = Some(f);
            if let Some(p) = packed {
                if sh.snaps.last().is_none_or(|l| l.t < p.t) {
                    sh.snaps.push(p);
                }
                next_snap = next_multiple(t, s.snap_every());
            }
        }
        fresh = false;
        if t >= next_save {
            saves.push(s.clone());
            next_save = t + checkpoint_interval(s.p.level);
        }
        let mut sh = lock();
        let n = sh.stats.len();
        sh.stats.extend_from_slice(&s.stats[n.min(s.stats.len())..]);
        if s.events.len() > events_sent || sh.events.len() < events_sent {
            let n = sh.events.len();
            sh.events.extend_from_slice(&s.events[n..]);
            events_sent = s.events.len();
        }
        let el = clock.0.elapsed().as_secs_f64();
        if el > 1.0 {
            sh.ms_per_step = (el * 1000.0 / (s.steps - clock.2).max(1) as f64) as f32;
            sh.myr_per_s = ((s.t - clock.1) / el) as f32;
            clock = (Instant::now(), s.t, s.steps);
        }
        drop(sh);
        notify();
        if let Some(a) = auto.as_mut().filter(|a| s.t != a.t && (done || Instant::now() >= a.due)) {
            let start = Instant::now();
            save(&a.path, &s, &saves, &hits, until);
            (a.t, a.due) = (s.t, Instant::now() + EVERY.max(start.elapsed() * 30));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn wait(w: &Worker, until: f32) -> Arc<Frame> {
        for _ in 0..3000 {
            if let Some(f) = w.lock().live.clone().filter(|f| f.t >= until) {
                return f;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("simulation did not reach {until}");
    }

    #[test]
    fn rewinding_adds_an_impact_and_keeps_the_past() {
        let p = Params { level: 4, impact_flux: 0.0, ..Default::default() };
        let end = p.t_start + 130.0;
        let at = p.t_start + 110.0;
        let w = Worker::new(p.clone(), end, || {});
        let first = wait(&w, end);
        assert!(first.craters.is_empty());
        let (past, n) = {
            let s = w.lock();
            (s.snaps.iter().filter(|s| s.t < at).map(|s| s.unpack().f[0].clone()).collect::<Vec<_>>(), s.stats.len())
        };
        assert!(past.len() > 15 && n > 100);
        let pos = V3::from_lat_lon(15.0, 20.0);
        w.lock().live = None;
        w.send(Cmd::Branch { t: at, params: p, hits: vec![Hit { t: at, pos, km: 200.0 }] });
        let f = wait(&w, end);
        assert_eq!(f.craters.len(), 1, "one crater");
        let c = &f.craters[0];
        assert!((c.t - at).abs() < 2.5, "struck at {} not {at}", c.t);
        assert!(c.d > 1000.0);
        let s = w.lock();
        let first_with = s.snaps.iter().map(|s| s.unpack()).find(|f| !f.craters.is_empty()).unwrap();
        assert!((first_with.craters[0].pos - pos).len() < 0.12, "crater drifted to {:?}", first_with.craters[0].pos.lat_lon());
        for (a, b) in past.iter().zip(&s.snaps) {
            assert!(a == &b.unpack().f[0], "history before the impact changed");
        }
    }

    /// Wait until something about the shared state is true.
    fn await_that(w: &Worker, what: &str, ok: impl Fn(&Shared) -> bool) {
        for _ in 0..6000 {
            if ok(&w.lock()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("{what} never came: {:?}", w.lock().news);
    }
    fn file(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("tectonic-{}-{name}.{}", std::process::id(), saved::ENDING))
    }

    /// One planet runs through. A copy is saved on the way, opened by another worker and finished there. Their files must be the same to the
    /// last bit: every picture, every state to go back to, every asteroid.
    #[test]
    fn a_planet_saved_on_the_way_ends_the_same() {
        let p = Params { level: 4, finish: true, t_start: -215.0, crust0: 0.8, ..Default::default() };
        let files = ["way", "end", "end2", "auto"].map(file);
        let end = -90.0;
        let w = Worker::new(p.clone(), end, || {});
        w.send(Cmd::Branch { t: -214.0, params: p, hits: vec![Hit { t: -105.0, pos: V3::from_lat_lon(15.0, 20.0), km: 60.0 }] });
        await_that(&w, "a third of the way", |s| s.live.as_ref().is_some_and(|f| f.t > -170.0));
        w.send(Cmd::Save(files[0].clone()));
        await_that(&w, "the save", |s| s.safe.is_some());
        let last = wait(&w, end);
        w.send(Cmd::Save(files[1].clone()));
        await_that(&w, "the last save", |s| s.safe == Some(last.t));
        let when = saved::peek(&files[0]).unwrap().t;
        assert!(when > -171.0 && when < -91.0, "saved at {when}, which is not on the way");

        let v = Worker::new(Params { level: 4, seed: 9, ..Default::default() }, 0.0, || {});
        v.send(Cmd::Open(files[0].clone()));
        await_that(&v, "the opened planet", |s| s.opened.is_some());
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(v.lock().live.as_ref().unwrap().t, when, "it went on without being asked");
        v.send(Cmd::Auto(Some(files[3].clone())));
        v.send(Cmd::Run(true));
        await_that(&v, "the automatic save at the end", |s| s.safe == Some(last.t));
        v.send(Cmd::Save(files[2].clone()));
        drop(v);
        let [a, b, auto] = [1, 2, 3].map(|k| std::fs::read(&files[k]).unwrap());
        assert!(a == b && b == auto, "the two planets differ");
        let s = w.lock();
        assert!(s.snaps.iter().any(|s| s.grid.level == 5) && s.events.iter().any(|e| e.kind == EventKind::Impact && (e.t + 105.0).abs() < 3.0));
        drop(s);

        // A file that cannot be opened leaves the planet as it is.
        std::fs::write(&files[0], &a[..a.len() / 2]).unwrap();
        let n = w.lock().snaps.len();
        w.lock().news = None;
        w.send(Cmd::Open(files[0].clone()));
        await_that(&w, "a complaint", |s| s.news.as_ref().is_some_and(|n| n.starts_with("Could not open")));
        assert!(w.lock().snaps.len() == n && w.lock().opened.is_none());
        files.iter().for_each(|f| std::fs::remove_file(f).unwrap());
    }

    /// An asteroid that fell in the last step before a stored state was forgotten when history was changed after that.
    #[test]
    fn going_back_keeps_earlier_asteroids() {
        let p = Params { level: 4, impact_flux: 0.0, known_impacts: false, ..Default::default() };
        let w = Worker::new(p.clone(), p.t_start + 125.0, || {});
        wait(&w, p.t_start + 125.0);
        // The first state stored on the way is the first at least 100 Myr after the start.
        let at = w.lock().stats.iter().map(|s| s.t).find(|&t| t >= p.t_start + 100.0).unwrap();
        for back in [0.0, 0.01, 0.5] {
            let hit = Hit { t: at - back, pos: V3::from_lat_lon(15.0, 20.0), km: 200.0 };
            for then in [hit.t, at + 10.0] {
                w.lock().live = None;
                w.send(Cmd::Branch { t: then, params: p.clone(), hits: vec![hit] });
                assert_eq!(wait(&w, p.t_start + 125.0).craters.len(), 1, "struck {back} Myr before the state at {at}, changed again at {then}");
            }
        }
    }

    /// The archive holds both grids, side by side at the moment of the change, and a new planet starts on the coarse one again.
    #[test]
    fn the_grid_becomes_finer_at_the_end() {
        let p = Params { level: 4, finish: true, t_start: -125.0, crust0: 0.8, impact_flux: 0.0, known_impacts: false, ..Default::default() };
        let w = Worker::new(p.clone(), -94.0, || {});
        let last = wait(&w, -94.0);
        assert_eq!(last.grid.level, 5);
        let times = |w: &Worker| w.lock().snaps.iter().map(|s| (s.t, s.grid.level)).collect::<Vec<_>>();
        let first = times(&w);
        let k = first.iter().position(|s| s.1 == 5).unwrap();
        assert!(first[..k].iter().all(|s| s.1 == 4) && first[k..].iter().all(|s| s.1 == 5), "{first:?}");
        assert!(first[k - 1].0 >= finer::FINISH && first[k].0 - first[k - 1].0 <= 0.5, "the change is not archived: {first:?}");
        // Back to before the change, and through it again.
        w.lock().live = None;
        w.send(Cmd::Branch { t: -110.0, params: p.clone(), hits: vec![] });
        let again = wait(&w, -94.0);
        assert_eq!((again.grid.level, times(&w)), (5, first));
        assert!(again.f[0] == last.f[0], "history came out differently");
        *w.lock() = Shared::default();
        w.send(Cmd::Until(-120.0));
        w.send(Cmd::Reset(p));
        assert_eq!(wait(&w, -120.0).grid.level, 4);
    }
}
