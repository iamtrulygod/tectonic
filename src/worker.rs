//! Runs the planet on its own thread and shares what the interface needs.
use crate::history::*;
use crate::math::V3;
use crate::params::Params;
use crate::planet::*;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::*;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

/// An asteroid placed by the user.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub t: f32,
    pub pos: V3,
    /// Impactor diameter, km.
    pub km: f32,
}

pub enum Cmd {
    /// Start a new planet.
    Reset(Params),
    /// Rewind to the last checkpoint at or before `t` and continue with these inputs.
    Branch { t: f32, params: Params, hits: Vec<Hit> },
    Run(bool),
    Until(f32),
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
                let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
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

fn run(p: Params, mut until: f32, rx: Receiver<Cmd>, shared: Arc<Mutex<Shared>>, want: Arc<AtomicBool>, notify: impl Fn()) {
    let lock = || shared.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = Sim::new(p);
    let mut saves: Vec<Sim> = vec![s.clone()];
    let mut hits: Vec<Hit> = vec![];
    let mut running = true;
    let mut last = s.t as f32;
    let (mut next_snap, mut next_save) = (last, last + checkpoint_interval(s.p.level));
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
                Ok(Cmd::Reset(p)) => {
                    // The grid it began with: by now it may be on a finer one.
                    s = if p.level == s.p.level { Sim::with_grid(p, saves[0].g.clone()) } else { Sim::new(p) };
                    saves = vec![s.clone()];
                    hits.clear();
                    let mut sh = lock();
                    *sh = Shared::default();
                    drop(sh);
                    fresh = true;
                }
                Ok(Cmd::Branch { t, params, hits: h }) => {
                    let keep = saves.iter().rposition(|c| c.t as f32 <= t).unwrap_or(0);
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
                    sh.live = None;
                    drop(sh);
                    fresh = true;
                }
            }
            if fresh {
                last = s.t as f32;
                events_sent = s.events.len();
                next_snap = if s.steps == 0 { last } else { next_multiple(last, s.snap_every()) };
                next_save = last + checkpoint_interval(s.p.level);
                clock = (Instant::now(), s.t, s.steps);
                break;
            }
        }
        let stop = s.t as f32 >= until || !running;
        let mut changed = false;
        if !stop {
            let now = s.t as f32;
            s.pending_impacts.extend(hits.iter().filter(|h| h.t > last && h.t <= now).map(|h| (h.pos, crater_km(h.km))));
            last = now;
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
