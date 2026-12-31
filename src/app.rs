//! The window: globe or map in the middle, layers on the left, data on the right, time below.
use crate::{charts, files, pen, section};
use eframe::egui::*;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tectonic::atlas::{self, Atlas, Outline, Parts, Window};
use tectonic::biome::{self, Biome, Site};
use tectonic::history::*;
use tectonic::layers::*;
use tectonic::math::*;
use tectonic::params::Params;
use tectonic::planet::valleys::is_canyon;
use tectonic::planet::{crater_km, energy, finer, Event, EventKind};
use tectonic::history::Frame;
use tectonic::playback::Playback;
use tectonic::saved;
use tectonic::render::{self, Close, Overlays, Painter, Pictures, Projection, Scene, View};
use tectonic::symbols::{symbols, Symbol};
use tectonic::worker::*;

const RIDGE: Color32 = Color32::from_rgb(0xe2, 0x4d, 0x8b);
const TRENCH: Color32 = Color32::from_rgb(0x33, 0x8c, 0xed);
const COLLIDE: Color32 = Color32::from_rgb(0xd2, 0x8e, 0x05);
const FAULT: Color32 = Color32::from_rgb(0x9e, 0xa6, 0xb2);
const BACK: Color32 = Color32::from_rgb(0x0d, 0x11, 0x17);

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Inspect,
    Impact,
}
#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Charts,
    Place,
    Events,
    Planet,
}

/// The planet in detail at some moment, for the satellite view and the fantasy map.
struct Finished {
    of: Arc<Frame>,
    /// Pixels along the edge of a face of its pictures.
    size: usize,
    /// What has been worked out so far.
    parts: Parts,
    pictures: Arc<Pictures>,
    /// What the pen draws on the fantasy map, and where the land is.
    ink: Option<Arc<(Arc<Vec<Symbol>>, Outline)>>,
    atlas: Arc<Atlas>,
}
impl Finished {
    /// Work out `parts` of a moment, or add them to what there is of it. None if `go_on` says that they are no longer wanted.
    fn new(of: &Arc<Frame>, size: usize, parts: Parts, base: Option<&Finished>, seed: u64, go_on: impl Fn(f32) -> bool + Sync) -> Option<Finished> {
        let (atlas, pictures) = match base {
            Some(d) => (d.atlas.clone(), d.pictures.and(&d.atlas.more(of, seed, parts, go_on)?)),
            None => {
                let a = Atlas::unless(of, size, seed, parts, go_on)?;
                let pictures = Pictures::new(&a);
                (Arc::new(a), pictures)
            }
        };
        let ink = if parts.map { Some(Arc::new((Arc::new(symbols(of, &atlas, seed)), atlas.outline()))) } else { base.and_then(|d| d.ink.clone()) };
        Some(Finished { of: of.clone(), size, parts: base.map_or(parts, |d| d.parts.and(parts)), pictures: Arc::new(pictures), ink, atlas })
    }
}
/// Finer ground for the part in view, or its making.
struct Closer {
    /// The planet it belongs to.
    of: Arc<Atlas>,
    window: Window,
    /// Ground that a pixel covers, radians.
    pixel: f32,
    stop: Arc<AtomicBool>,
    out: Arc<Mutex<Option<Arc<Close>>>>,
    /// When it was first seen.
    since: Option<Instant>,
}
/// Its making, on a thread of its own.
struct Work {
    of: Arc<Frame>,
    size: usize,
    parts: Parts,
    /// Share done, in thousandths.
    done: Arc<AtomicU32>,
    /// It is no longer wanted.
    stop: Arc<AtomicBool>,
    /// The result, or nothing in it if the work was stopped.
    out: Arc<Mutex<Option<Option<Finished>>>>,
}

pub struct App {
    w: Worker,
    work: Option<Work>,
    /// The detailed planet of one moment: drawn quickly, and finely. The quick one stays, as another view is soon added to it.
    drawn: [Option<Arc<Finished>>; 2],
    /// The closer look on screen, and the next one while it is being made.
    close: Option<Closer>,
    closing: Option<Closer>,
    /// The last view, and since when it has not moved.
    held: (View, Instant),
    pen: pen::Pen,
    /// Biomes of the moment on screen and their shares, for the legend.
    biomes: Vec<(Biome, f32)>,
    /// Inputs in use, and the edited copy on the Planet tab.
    used: Params,
    edit: Params,
    time: Playback,
    /// Seconds that the replay is behind, because the detailed views take time to draw.
    owed: f32,
    /// The moment that time has reached, and since when it has been that one. The detailed views show it a little later.
    want: Option<Arc<Frame>>,
    since: Instant,
    /// The moment on screen.
    frame: Option<Arc<Frame>>,
    scene: Option<Arc<Scene>>,
    /// Which frame and layer `scene` was built from.
    shown: (usize, usize),
    /// The two archived frames around `t`, unpacked.
    near: Vec<Arc<Frame>>,
    painter: Painter,

    view: View,
    layer: usize,
    show: Overlays,
    arrows: bool,
    winds: bool,
    craters: bool,
    plumes: bool,
    tool: Tool,
    impactor: f32,
    pick: Option<V3>,
    section: bool,
    azimuth: f32,
    length: f32,
    tab: Tab,
    kinds: [bool; 8],
    /// The event whose aftermath is on show, and the strike whose event is still to come.
    story: Option<Event>,
    /// Where on the grid the event to be shown lies, until its moment is on screen.
    heading: Option<V3>,
    struck: Option<(f32, V3)>,
    clock: Instant,
    note: Option<(String, Instant)>,
    shot: Option<Shot>,
    saved: Arc<Mutex<Option<String>>>,
    /// Save the planet now and then while it is computed. Off unless asked for: planets on fine grids take gigabytes.
    auto: bool,
    /// Planets in files, and when that was last looked up.
    shelf: Vec<saved::Entry>,
    looked: Option<Instant>,
    /// The file that was clicked once although the planet on screen is not saved.
    sure: Option<std::path::PathBuf>,
}

/// Scripted run used for testing: `tectonic --shot out.png --to -2500 [--at -2600] [--level 5] [--coarse]
/// [--seed 1] [--layer Plates] [--proj globe|region|map|mollweide] [--lat 20] [--lon 40] [--zoom 1]
/// [--tab charts|place|events|planet] [--section] [--arrows] [--pick lat,lon] [--hit km] [--size 1500x920]
/// [--clouds 0.5] [--floor 0.5] [--open file.planet] [--autosave]`
/// Several pictures can be taken from one run by separating their settings with `--next`. Without `--shot` the window stays open, for use as usual.
#[derive(Clone)]
pub struct Shot {
    pub size: [f32; 2],
    params: Params,
    to: f32,
    jobs: Vec<Job>,
    wait: u32,
    k: usize,
    hit: f32,
    /// A planet from a file, instead of a new one.
    open: Option<std::path::PathBuf>,
    timing: (Option<Instant>, u32),
}
#[derive(Clone, Default)]
struct Job {
    path: String,
    set: Vec<(String, String)>,
}
impl Shot {
    /// It takes pictures and closes again, so it need not get in the way of whoever is at the computer.
    pub fn quiet(&self) -> bool {
        !self.jobs[0].path.is_empty()
    }
    pub fn from_args() -> Option<Shot> {
        let a: Vec<String> = std::env::args().skip(1).collect();
        if a.is_empty() {
            return None;
        }
        let mut s = Shot {
            size: [1500.0, 920.0], params: Params { level: 5, ..Default::default() }, to: 0.0, jobs: vec![Job::default()], wait: 0, k: 0, hit: 0.0, open: None,
            timing: (None, 0),
        };
        let mut i = 0;
        while i < a.len() {
            let key = a[i].trim_start_matches("--").to_string();
            let v = a.get(i + 1).filter(|v| !v.starts_with("--")).cloned();
            i += 1 + v.is_some() as usize;
            let v = v.unwrap_or_default();
            let j = s.jobs.last_mut().unwrap();
            match key.as_str() {
                "shot" => j.path = v,
                "next" => s.jobs.push(Job::default()),
                "to" => s.to = v.parse().unwrap_or(0.0),
                "level" => s.params.level = v.parse().unwrap_or(5),
                "seed" => s.params.seed = v.parse().unwrap_or(1),
                "coarse" => s.params.finish = false,
                "open" => s.open = Some(v.into()),
                "hit" => s.hit = v.parse().unwrap_or(0.0),
                "size" => {
                    if let Some((w, h)) = v.split_once('x') {
                        s.size = [w.parse().unwrap_or(1500.0), h.parse().unwrap_or(920.0)];
                    }
                }
                _ => j.set.push((key, v)),
            }
        }
        Some(s)
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, shot: Option<Shot>) -> App {
        let ctx = cc.egui_ctx.clone();
        ctx.set_theme(Theme::Dark);
        ctx.global_style_mut(|s| {
            let v = &mut s.visuals;
            v.panel_fill = Color32::from_rgb(0x15, 0x1a, 0x22);
            v.window_fill = v.panel_fill;
            v.extreme_bg_color = BACK;
            v.override_text_color = None;
            v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(0xc4, 0xca, 0xd2);
            v.widgets.inactive.fg_stroke.color = Color32::from_rgb(0xd0, 0xd5, 0xdc);
            v.selection.bg_fill = Color32::from_rgb(0x1f, 0x54, 0x92);
            s.spacing.item_spacing = vec2(8.0, 5.0);
            s.spacing.slider_width = 130.0;
        });
        if let Some(rs) = &cc.wgpu_render_state {
            render::init(rs);
        }
        let used = shot.as_ref().map_or(Params::default(), |s| s.params.clone());
        let until = shot.as_ref().map_or(0.0, |s| s.to);
        let w = Worker::new(used.clone(), until, move || ctx.request_repaint());
        if let Some(path) = shot.as_ref().and_then(|s| s.open.clone()) {
            w.send(Cmd::Run(false));
            w.send(Cmd::Open(path));
        }
        let (shot, open) = match shot { Some(s) if s.jobs[0].path.is_empty() => (None, s.jobs[0].set.clone()), s => (s, vec![]) };
        let mut app = App {
            w, work: None, drawn: [None, None], close: None, closing: None, held: (View { kind: Projection::Globe, lon: 0.0, lat: 0.0, zoom: 1.0 }, Instant::now()), owed: 0.0, want: None, since: Instant::now(), pen: Default::default(), biomes: vec![], edit: used.clone(), time: Playback::new(used.t_start, until), used,
            frame: None, scene: None, shown: (0, 0), near: vec![], painter: Painter::default(),
            view: View { kind: Projection::Globe, lon: 20.0, lat: 15.0, zoom: 1.0 },
            layer: 0,
            show: Overlays { boundaries: true, rivers: true, graticule: false, coast: true, detail: true, relief: 1.0, floor: 0.5, clouds: 1.0 },
            arrows: false, winds: false, craters: true, plumes: false, tool: Tool::Inspect, impactor: 12.0, pick: None, section: false, azimuth: 90.0, length: 12000.0,
            tab: Tab::Charts, kinds: [true; 8], story: None, heading: None, struck: None, clock: Instant::now(), note: None, shot, saved: Default::default(),
            auto: false, shelf: vec![], looked: None, sure: None,
        };
        app.set(&open);
        app
    }

    fn head(&self) -> f32 {
        self.w.lock().live.as_ref().map_or(self.used.t_start, |f| f.t)
    }

    /// Move time forward and fetch the matching frame.
    fn advance(&mut self, ctx: &Context) {
        let mut dt = self.clock.elapsed().as_secs_f32().min(0.2);
        self.clock = Instant::now();
        let detailed = LAYERS[self.layer].finished();
        if detailed {
            // Time waits for the picture of each moment. A slow one makes the replay slower, not jerkier.
            self.owed = (self.owed + dt).min(0.25);
            dt = if self.work.is_some() { 0.0 } else { std::mem::take(&mut self.owed) };
        }
        let (live, a, b) = {
            let sh = self.w.lock();
            let Some(live) = sh.live.clone() else { return };
            self.time.advance(dt, live.t);
            let k = sh.snaps.partition_point(|s| s.t <= self.time.t);
            (live, (k > 0).then(|| sh.snaps[k - 1].clone()), sh.snaps.get(k).cloned())
        };
        let t = self.time.t.min(live.t);
        let now = self.want.as_ref().map_or(f32::NAN, |f| f.t);
        if self.time.follow || t >= live.t {
            if !self.want.as_ref().is_some_and(|f| Arc::ptr_eq(f, &live)) {
                self.want = Some(live);
            }
            self.w.request_frame();
        } else if now != t {
            let grids = (a.as_ref().map(|s| s.grid.n), b.as_ref().map_or(live.grid.n, |s| s.grid.n));
            let mut get = |s: Arc<Snap>| match self.near.iter().find(|f| f.t == s.t && Arc::ptr_eq(&f.grid, &s.grid)) {
                Some(f) => f.clone(),
                None => {
                    let f = Arc::new(s.unpack());
                    self.near.push(f.clone());
                    if self.near.len() > 4 {
                        self.near.remove(0);
                    }
                    f
                }
            };
            let a = a.map(&mut get);
            let b = b.map(&mut get).unwrap_or(live);
            self.want = Some(match a {
                // The step that made the grid finer.
                Some(a) if grids.0 != Some(grids.1) => if t - a.t < b.t - t { a } else { b },
                Some(a) => Arc::new(Frame::between(&a, &b, t)),
                None => b,
            });
        }
        if self.want.as_ref().map_or(f32::NAN, |f| f.t) != now {
            self.since = Instant::now();
        }
        if let (Some(p), Some(f)) = (self.heading.take(), &self.want) {
            let q = f.shown(p);
            (self.view.lat, self.view.lon) = q.lat_lon();
            self.pick = Some(q);
        }
        self.detail(ctx);
        // All that is on screen shows one moment.
        self.frame = self.finished().map(|d| d.of.clone()).or(self.want.clone());
        if let Some(f) = &self.frame {
            let key = (Arc::as_ptr(f) as usize, self.layer);
            if self.shown != key || self.scene.is_none() {
                self.scene = Some(Arc::new(self.painter.scene(f, &LAYERS[self.layer])));
                if LAYERS[self.layer].kind == Kind::Biome {
                    self.biomes = biome::shares(f);
                }
                self.shown = key;
            }
        }
    }

    /// Draw the moment on screen in detail if the layer chosen shows that: quickly while time passes, and finely once it stands still.
    fn detail(&mut self, ctx: &Context) {
        if let Some(w) = &self.work {
            if let Some(d) = w.out.lock().unwrap().take() {
                if let Some(d) = d.map(Arc::new) {
                    if self.drawn.iter().flatten().any(|old| old.of.t != d.of.t) {
                        self.drawn = [None, None];
                    }
                    let k = (d.size == atlas::SIZE) as usize;
                    self.drawn[k] = Some(d);
                }
            } else {
                // A fine picture takes long, too long to wait for if it is of another moment or of another view.
                let there = self.drawn[1].as_ref().filter(|d| d.of.t == w.of.t).map_or(w.parts, |d| w.parts.and(d.parts));
                if w.size == atlas::SIZE && (self.want.as_ref().is_none_or(|f| f.t != w.of.t) || !self.parts().without(there).none()) {
                    w.stop.store(true, Relaxed);
                }
                return;
            }
            self.work = None;
        }
        let Some(of) = self.want.clone() else { return };
        let now = |d: &Arc<Finished>| d.of.t == of.t;
        if !LAYERS[self.layer].finished() {
            // The view may come back to the same moment.
            if !self.drawn.iter().flatten().any(now) {
                self.drawn = [None, None];
            }
            return;
        }
        let still = !self.time.moving(self.head()) && self.since.elapsed().as_secs_f32() > 0.3;
        let all = self.parts();
        let [quick, fine] = self.drawn.clone().map(|d| d.filter(now));
        let (size, base) = match self.finished().filter(now) {
            None => (atlas::QUICK, quick),
            // Only its clouds are missing.
            Some(d) if !all.without(d.parts).none() => (d.size, Some(d)),
            Some(d) if d.size == atlas::SIZE => return,
            _ if still => (atlas::SIZE, fine),
            _ => return ctx.request_repaint_after_secs(0.1),
        };
        let parts = base.as_ref().map_or(all, |d| all.without(d.parts));
        let (done, stop, out) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(None)));
        self.work = Some(Work { of: of.clone(), size, parts, done: done.clone(), stop: stop.clone(), out: out.clone() });
        let (seed, ctx) = (self.used.seed, ctx.clone());
        std::thread::Builder::new().name("detailed planet".into()).spawn(move || {
            let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
            let pool = rayon::ThreadPoolBuilder::new().num_threads((cores - 1).max(1)).build().unwrap();
            let made = pool.install(|| Finished::new(&of, size, parts, base.as_deref(), seed, |x| {
                done.store((x * 900.0) as u32, Relaxed);
                ctx.request_repaint();
                !stop.load(Relaxed)
            }));
            *out.lock().unwrap() = Some(made);
            ctx.request_repaint();
        }).unwrap();
    }
    /// What the layer chosen shows of the detailed planet.
    fn parts(&self) -> Parts {
        match LAYERS[self.layer].kind {
            Kind::Satellite => Parts { orbit: true, clouds: self.show.clouds > 0.0, map: false },
            Kind::Fantasy => Parts { map: true, ..Default::default() },
            _ => Parts::default(),
        }
    }
    /// The detailed planet, if the layer chosen shows it. Its clouds may still be missing.
    fn finished(&self) -> Option<Arc<Finished>> {
        let parts = Parts { clouds: false, ..self.parts() };
        self.drawn.iter().rev().flatten().find(|d| !parts.none() && parts.without(d.parts).none()).cloned()
    }
    /// Once the satellite view stands still, work out finer ground for what is in view, if the picture of the whole planet is too coarse for that.
    /// Returns the finer ground there is and how far it has faded in.
    fn closer(&mut self, ctx: &Context, rect: Rect, area: Rect) -> Option<(Arc<Close>, f32)> {
        if self.held.0 != self.view {
            self.held = (self.view, Instant::now());
        }
        let d = self.finished().filter(|d| LAYERS[self.layer].kind == Kind::Satellite && d.size == atlas::SIZE);
        for c in [&mut self.close, &mut self.closing] {
            if c.as_ref().is_some_and(|c| d.as_ref().is_none_or(|d| !Arc::ptr_eq(&d.atlas, &c.of))) {
                c.take().unwrap().stop.store(true, Relaxed);
            }
        }
        let d = d?;
        if self.closing.as_ref().is_some_and(|c| c.out.lock().unwrap().is_some()) {
            self.close = self.closing.take();
        }
        // The least that a pixel may cover: 250 m. Below that there is nothing left to show.
        let thin = (1.0 / (self.view.scale(area) * ctx.pixels_per_point())).max(0.25 / 6371.0);
        let (c, r) = (rect.center(), rect.size() * 0.5);
        let rim: Option<Vec<V3>> = [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0)].iter().map(|&(x, y)| self.view.unproject(area, c + vec2(x * r.x, y * r.y))).collect();
        if let (Some(rim), Some(mid)) = (rim, self.view.unproject(area, c)) {
            let (east, north) = mid.east_north();
            let near = |q: &V3| q.dot(mid) > 0.3;
            let half = 1.35 * rim.iter().map(|q| (q.dot(east).abs().max(q.dot(north).abs())) / q.dot(mid).max(0.1)).fold(0.0, f32::max);
            let fits = |c: &Closer| c.pixel < 1.7 * thin && rim.iter().all(|&q| c.window.has(q, 0.08));
            if rim.iter().all(near) && half < 0.8 && thin < 0.6 * d.atlas.cube.pixel() && !self.close.as_ref().is_some_and(fits) && !self.closing.as_ref().is_some_and(fits) {
                if self.held.1.elapsed().as_secs_f32() < 0.3 {
                    ctx.request_repaint_after_secs(0.1);
                } else {
                    if let Some(c) = self.closing.take() {
                        c.stop.store(true, Relaxed);
                    }
                    let n = ((2.0 * half / thin) as usize).clamp(256, atlas::SIZE);
                    let window = Window { mid, east, north, half };
                    let (stop, out) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(None)));
                    self.closing = Some(Closer { of: d.atlas.clone(), window, pixel: 2.0 * half / n as f32, stop: stop.clone(), out: out.clone(), since: None });
                    let (seed, ctx) = (self.used.seed, ctx.clone());
                    std::thread::Builder::new().name("closer look".into()).spawn(move || {
                        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
                        rayon::ThreadPoolBuilder::new().num_threads((cores - 1).max(1)).build().unwrap().install(|| {
                            let a = Atlas::closer(&d.of, &d.atlas, window, n, seed, |_| !stop.load(Relaxed));
                            *out.lock().unwrap() = a.and_then(|a| Close::new(&a)).map(Arc::new);
                            ctx.request_repaint();
                        });
                    }).unwrap();
                }
            }
        }
        let c = self.close.as_mut()?;
        let shows = (c.since.get_or_insert_with(Instant::now).elapsed().as_secs_f32() / 0.4).min(1.0);
        if shows < 1.0 {
            ctx.request_repaint();
        }
        c.out.lock().unwrap().clone().map(|p| (p, shows))
    }
    /// Another history begins, so what is on screen no longer holds.
    fn clear(&mut self) {
        if let Some(w) = self.work.take() {
            w.stop.store(true, Relaxed);
        }
        self.near.clear();
        (self.frame, self.want, self.drawn) = (None, None, [None, None]);
    }

    fn go(&mut self, t: f32) {
        let head = self.head();
        self.time.go(t, head);
    }
    fn say(&mut self, s: impl Into<String>) {
        self.note = Some((s.into(), Instant::now()));
    }
    /// Recompute from the moment on screen with changed inputs or an extra impact.
    fn branch(&mut self, hit: Option<Hit>) {
        let mut hits = self.w.lock().hits.clone();
        let t = self.time.t;
        hits.extend(hit);
        self.clear();
        self.w.lock().live = None;
        self.w.send(Cmd::Branch { t, params: self.used.clone(), hits });
        self.w.send(Cmd::Run(true));
        self.time.rebuild();
        // Until history has been rebuilt to this moment, `advance` shows it catching up.
    }
    /// Ask for automatic saves of the planet in use, or for none.
    fn save_on_the_way(&mut self) {
        let file = self.auto.then(|| files::planet(&files::planets(), &self.used, None));
        self.w.send(Cmd::Auto(file));
    }
    /// Take over a planet that has just been read from a file.
    fn opened(&mut self) {
        let Some(i) = self.w.lock().opened.take() else { return };
        self.time = Playback { t: i.t, rate: self.time.rate, playing: false, running: false, ..Playback::new(i.p.t_start, i.until) };
        (self.edit, self.used) = (i.p.clone(), i.p);
        self.clear();
        (self.pick, self.sure) = (None, None);
        (self.story, self.struck) = (None, None);
        if self.auto {
            self.save_on_the_way();
        }
        if let Some(s) = &mut self.shot {
            (s.to, s.open) = (s.to.min(self.time.t), None);
        }
    }
    fn restart(&mut self) {
        self.used = self.edit.clone();
        self.time = Playback { rate: self.time.rate, ..Playback::new(self.used.t_start, self.time.until.min(0.0)) };
        *self.w.lock() = Shared::default();
        self.w.send(Cmd::Until(self.time.until));
        self.w.send(Cmd::Reset(self.used.clone()));
        if self.auto {
            self.save_on_the_way();
        }
        self.w.send(Cmd::Run(true));
        self.clear();
        self.pick = None;
        (self.story, self.struck) = (None, None);
        self.say("New planet started");
    }

    fn left(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let mut group = "";
            // The two views of the finished planet come first.
            let (last, rest): (Vec<_>, Vec<_>) = LAYERS.iter().enumerate().partition(|l| l.1.finished());
            for (k, l) in last.into_iter().chain(rest) {
                if l.group != group {
                    group = l.group;
                    ui.add_space(4.0);
                    ui.label(RichText::new(group).strong());
                }
                if ui.selectable_label(self.layer == k, l.name).on_hover_text(l.about).clicked() {
                    self.layer = k;
                }
            }
            ui.add_space(6.0);
            ui.separator();
            ui.label(RichText::new("Overlays").strong());
            ui.checkbox(&mut self.show.boundaries, "Plate boundaries");
            if self.show.boundaries {
                for (c, s) in [(RIDGE, "Ridge or rift"), (TRENCH, "Subduction zone"), (COLLIDE, "Continental collision"), (FAULT, "Transform fault")] {
                    ui.horizontal(|ui| {
                        ui.add_space(18.0);
                        let (r, _) = ui.allocate_exact_size(vec2(18.0, 10.0), Sense::hover());
                        ui.painter().hline(r.x_range(), r.center().y, Stroke::new(3.0, c));
                        ui.label(RichText::new(s).small());
                    });
                }
            }
            ui.checkbox(&mut self.arrows, "Plate motion arrows");
            ui.checkbox(&mut self.winds, "Prevailing winds");
            ui.checkbox(&mut self.show.rivers, "Rivers");
            ui.checkbox(&mut self.craters, "Impact craters");
            ui.checkbox(&mut self.plumes, "Mantle plumes");
            ui.checkbox(&mut self.show.coast, "Coastlines");
            ui.checkbox(&mut self.show.graticule, "Latitude and longitude");
            ui.checkbox(&mut self.show.detail, "Fine texture").on_hover_text(
                "Adds decorative relief smaller than one grid cell. It is not simulated and does not affect the planet.",
            );
            ui.add(Slider::new(&mut self.show.relief, 0.0..=3.0).text("Shading").show_value(false));
            let percent = |x: f64, _: std::ops::RangeInclusive<usize>| if x < 0.005 { "off".into() } else { format!("{:.0}%", x * 100.0) };
            let read = |s: &str| if s.trim() == "off" { Some(0.0) } else { s.trim().trim_end_matches('%').trim().parse::<f64>().ok().map(|x| x / 100.0) };
            ui.add(Slider::new(&mut self.show.floor, 0.0..=1.0).text("Sea floor").custom_formatter(percent).custom_parser(read)).on_hover_text(
                "In the satellite view. Light does not reach the floor of the deep sea, so a photograph never shows it: that is \"off\". At 100% the sea is a chart of its depth. In between, shallow coasts keep the colours of a photograph. Lakes turn blue along with the sea.",
            );
            ui.add(Slider::new(&mut self.show.clouds, 0.0..=1.0).text("Clouds").custom_formatter(percent).custom_parser(read)).on_hover_text(
                "In the satellite view. At 100% each place is as cloudy as the simulation says. Less means a clearer day: fewer clouds, but no thinner ones. Their shapes are made up.",
            );
        });
    }

    fn legend(&self, ui: &mut Ui) {
        let l = &LAYERS[self.layer];
        ui.horizontal(|ui| {
            ui.label(RichText::new(l.name).strong());
            if !l.unit.is_empty() {
                ui.label(RichText::new(l.unit).weak());
            }
        });
        if l.kind == Kind::Scalar {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().min(260.0), 24.0), Sense::hover());
            let bar = Rect::from_min_size(r.min, vec2(r.width(), 10.0));
            let n = 64;
            for k in 0..n {
                let c = l.color((k as f32 + 0.5) / n as f32).map(|c| (c * 255.0) as u8);
                let x = |k: usize| bar.left() + bar.width() * k as f32 / n as f32;
                ui.painter().rect_filled(Rect::from_min_max(pos2(x(k), bar.top()), pos2(x(k + 1) + 0.5, bar.bottom())), 0.0, Color32::from_rgb(c[0], c[1], c[2]));
            }
            for k in 0..=4 {
                let f = k as f32 / 4.0;
                let v = l.at(f);
                let s = if v == 0.0 { "0".into() } else if v.abs() >= 10.0 { format!("{v:.0}") } else if v.abs() >= 1.0 { format!("{v:.1}") } else { format!("{v:.2}") };
                let al = [Align2::LEFT_TOP, Align2::CENTER_TOP, Align2::CENTER_TOP, Align2::CENTER_TOP, Align2::RIGHT_TOP][k];
                ui.painter().text(pos2(bar.left() + bar.width() * f, bar.bottom() + 2.0), al, s.replace('-', "\u{2212}"), FontId::proportional(10.0), ui.visuals().text_color());
            }
        }
        ui.label(RichText::new(l.about).small().weak());
        if l.kind == Kind::Biome {
            // Only those on the planet now. A pause of the pointer tells more.
            ScrollArea::vertical().id_salt("biomes").max_height(330.0).show(ui, |ui| {
                let mut group = "";
                for (b, share) in &self.biomes {
                    let i = b.info();
                    if i.group != group {
                        group = i.group;
                        ui.add_space(2.0);
                        ui.label(RichText::new(group).small().strong());
                    }
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(14.0, 11.0), Sense::hover());
                        ui.painter().rect_filled(r, 2.0, Color32::from_rgb(i.color[0], i.color[1], i.color[2]));
                        ui.label(RichText::new(i.name).small()).on_hover_text(i.about);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(8.0);
                            let s = share * 100.0;
                            ui.label(RichText::new(if s < 0.1 { "<0.1%".into() } else { format!("{s:.1}%") }).small().weak());
                        });
                    });
                }
            });
        }
    }

    fn timeline(&mut self, ui: &mut Ui) {
        let head = self.head();
        ui.horizontal(|ui| {
            let moving = self.time.moving(head);
            let b = ui.add_sized([36.0, 26.0], Button::new("")).on_hover_text("Play or pause (space)");
            let (c, col) = (b.rect.center(), ui.visuals().strong_text_color());
            if moving {
                for x in [-3.5, 3.5] {
                    ui.painter().rect_filled(Rect::from_center_size(c + vec2(x, 0.0), vec2(3.5, 13.0)), 1.0, col);
                }
            } else {
                ui.painter().add(Shape::convex_polygon(vec![c + vec2(-4.5, -7.0), c + vec2(7.0, 0.0), c + vec2(-4.5, 7.0)], col, Stroke::NONE));
            }
            if b.clicked() {
                self.toggle(head);
            }
            let t = if self.time.moving(head) && self.finished().is_some() { self.frame.as_ref().map_or(self.time.t, |f| f.t) } else { self.time.t };
            ui.add_sized([96.0, 26.0], Label::new(RichText::new(when(t)).size(20.0).strong()));
            ui.add_sized([130.0, 26.0], Label::new(RichText::new(period(t)).size(14.0)));
            if let Some(f) = &self.frame {
                ui.label(RichText::new(format!("{} km cells", cell_km(f.grid.level))).small().weak())
                    .on_hover_text("Distance between the points at which the planet on screen is computed. Choose it for the next planet on the Planet tab.");
            }
            for (s, d, h) in [("\u{2212}100", -100.0, "Back 100 million years"), ("\u{2212}10", -10.0, "Back 10 million years (left arrow)"), ("+10", 10.0, "Forward 10 million years (right arrow)"), ("+100", 100.0, "Forward 100 million years")] {
                if ui.button(s).on_hover_text(h).clicked() {
                    self.time.playing = false;
                    self.go(self.time.t + d);
                }
            }
            if ui.selectable_label(self.time.follow, "Latest").on_hover_text("Follow the simulation as it is computed").clicked() {
                self.time.follow = true;
                self.time.playing = true;
            }
            // A small window has no room for its name.
            let name = if ui.available_width() > 720.0 { "Replay speed" } else { "" };
            ui.add(Slider::new(&mut self.time.rate, 2.0..=400.0).logarithmic(true).suffix(" Myr/s").text(name).max_decimals(0)).on_hover_text("Replay speed");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (rate, ms, busy) = {
                    let s = self.w.lock();
                    (s.myr_per_s, s.ms_per_step, s.busy)
                };
                if let Some((what, x)) = busy.filter(|_| self.w.alive()) {
                    ui.add(ProgressBar::new(x).desired_width(150.0).show_percentage());
                    ui.label(what);
                } else if !self.w.alive() {
                    ui.colored_label(Color32::from_rgb(0xeb, 0x62, 0x63), "The simulation stopped unexpectedly. Start a new planet to continue.");
                } else if head >= self.time.until {
                    if ui.button("Continue 250 Myr into the future").clicked() {
                        self.time.until = head.max(0.0) + 250.0;
                        self.w.send(Cmd::Until(self.time.until));
                        self.w.send(Cmd::Run(true));
                        (self.time.running, self.time.follow, self.time.playing) = (true, true, true);
                    }
                    ui.label("Simulation complete");
                } else {
                    if ui.button(if self.time.running { "Stop computing" } else { "Resume computing" }).clicked() {
                        self.time.running = !self.time.running;
                        self.w.send(Cmd::Run(self.time.running));
                    }
                    let left = if self.time.running && rate > 0.1 {
                        let s = finer::myr_of_work(&self.used, head, self.time.until) / rate;
                        if s > 90.0 { format!(", about {:.0} min left", s / 60.0) } else { format!(", about {s:.0} s left") }
                    } else {
                        String::new()
                    };
                    ui.label(format!("Computed to {}{left}", when(head))).on_hover_text(format!("{rate:.0} Myr/s, {ms:.0} ms per step"));
                }
            });
        });
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click_and_drag());
        let p = ui.painter_at(rect.expand(2.0));
        let (t0, t1) = (self.used.t_start, self.time.until.max(0.0));
        let x_of = |t: f32| rect.left() + (t - t0) / (t1 - t0) * rect.width();
        let band = Rect::from_min_max(rect.min + vec2(0.0, 16.0), rect.max - vec2(0.0, 12.0));
        p.rect_filled(band, 3.0, BACK);
        for (k, &(name, a, b)) in EONS.iter().chain([("Future", 0.0, t1)].iter()).enumerate() {
            let (a, b) = (a.max(t0), b.min(t1));
            if b <= a {
                continue;
            }
            let r = Rect::from_x_y_ranges(x_of(a)..=x_of(b), band.y_range());
            let done = Rect::from_x_y_ranges(x_of(a)..=x_of(b.min(head)).max(x_of(a)), band.y_range());
            p.rect_filled(done, 0.0, Color32::from_rgb(34, 48, 68).gamma_multiply(if k % 2 == 0 { 1.0 } else { 1.35 }));
            p.with_clip_rect(r).text(r.center(), Align2::CENTER_CENTER, name, FontId::proportional(11.0), ui.visuals().text_color());
        }
        let mut t = (t0 / 500.0).ceil() * 500.0;
        while t <= t1 {
            let al = if t >= t1 { Align2::RIGHT_BOTTOM } else if t <= t0 { Align2::LEFT_BOTTOM } else { Align2::CENTER_BOTTOM };
            p.vline(x_of(t), Rangef::new(band.bottom(), band.bottom() + 3.0), Stroke::new(1.0, ui.visuals().weak_text_color()));
            p.text(pos2(x_of(t), rect.bottom() + 2.0), al, when(t), FontId::proportional(9.5), ui.visuals().weak_text_color());
            t += 500.0;
        }
        // Landmark events above the band.
        let mouse = resp.hover_pos();
        let mut tip: Option<Event> = None;
        {
            let sh = self.w.lock();
            for e in sh.events.iter().filter(|e| landmark(e)) {
                let x = x_of(e.t);
                let q = pos2(x, rect.top() + 8.0);
                let on = mouse.is_some_and(|m| (m.x - x).abs() < 4.0 && m.y < band.top() + 2.0);
                glyph(&p, q, e.kind, if on { 5.5 } else { 4.0 }, if on { Color32::WHITE } else { ui.visuals().text_color() });
                if on {
                    tip = Some(e.clone());
                }
            }
            for h in &sh.hits {
                p.vline(x_of(h.t), band.y_range(), Stroke::new(1.5, COLLIDE));
            }
        }
        let x = x_of(self.time.t);
        p.vline(x, Rangef::new(band.top() - 3.0, band.bottom() + 3.0), Stroke::new(2.0, Color32::WHITE));
        p.circle_filled(pos2(x, band.top() - 3.0), 4.0, Color32::WHITE);
        if let Some(e) = tip {
            if resp.clicked() {
                self.visit(&e);
            }
            resp.on_hover_text_at_pointer(format!("{}  {}", when(e.t), e.text));
        } else {
            if resp.clicked() || resp.dragged() {
                if let Some(q) = resp.interact_pointer_pos() {
                    self.time.playing = false;
                    self.go(t0 + (q.x - rect.left()) / rect.width() * (t1 - t0));
                }
            }
            if let Some(m) = mouse {
                resp.on_hover_text_at_pointer(when(t0 + (m.x - rect.left()) / rect.width() * (t1 - t0)));
            }
        }
    }
    fn toggle(&mut self, head: f32) {
        self.time.toggle(head);
        self.w.send(Cmd::Run(self.time.running));
    }
    /// Once history has been rebuilt past an asteroid someone dropped, show what it did.
    fn tell(&mut self) {
        let Some((t, at)) = self.struck else { return };
        let found = self.w.lock().events.iter().rev().find(|e| e.kind == EventKind::Impact && e.t >= t && e.t < t + 5.0 && e.pos.is_some_and(|p| p.dot(at) > 0.99999)).cloned();
        if found.is_some() {
            (self.story, self.struck, self.tab) = (found, None, Tab::Events);
        }
    }
    fn visit(&mut self, e: &Event) {
        self.story = Some(e.clone());
        self.time.playing = false;
        self.go(e.t);
        self.heading = e.pos;
    }

    fn right(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for (t, s) in [(Tab::Charts, "Charts"), (Tab::Place, "Place"), (Tab::Events, "Events"), (Tab::Planet, "Planet")] {
                ui.selectable_value(&mut self.tab, t, RichText::new(s).size(14.0));
            }
        });
        ui.separator();
        match self.tab {
            Tab::Charts => {
                let mut save = false;
                ui.horizontal(|ui| save = ui.button("Save as spreadsheet (CSV)").clicked());
                let mut jump = None;
                let span = (self.used.t_start, self.time.until.max(0.0));
                let now = self.time.t;
                let sh = self.w.lock();
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| jump = charts::show(ui, &sh.stats, span, now));
                let text = save.then(|| charts::csv(&sh.stats));
                drop(sh);
                if let Some(t) = jump {
                    self.time.playing = false;
                    self.go(t);
                }
                if let Some(text) = text {
                    let path = files::picture(&format!("history-seed{}", self.used.seed), "csv");
                    let r = std::fs::write(&path, text);
                    self.say(match r {
                        Ok(_) => format!("Saved {}", path.display()),
                        Err(e) => format!("Could not save {}: {e}", path.display()),
                    });
                }
            }
            Tab::Place => self.place(ui),
            Tab::Events => self.events(ui),
            Tab::Planet => self.planet(ui),
        }
    }

    fn place(&mut self, ui: &mut Ui) {
        let Some(f) = self.frame.clone() else { return };
        let Some(q) = self.pick else {
            ui.label("Click the planet to read every quantity at that point.");
            return;
        };
        let i = f.grid.nearest(f.under(q)) as usize;
        let (la, lo) = q.lat_lon();
        let g = |x: F| f.get(x, i);
        ui.label(RichText::new(section::place(la, lo)).size(16.0).strong());
        let z = g(F::Z);
        let kind = match (f.cont(i), f.land(i)) {
            (true, true) => "Continent",
            (true, false) => "Submerged continent",
            (false, true) => "Volcanic island or plateau",
            _ if g(F::Ho) > 14.0 => "Oceanic plateau",
            _ => "Ocean floor",
        };
        ui.label(kind);
        ui.add_space(4.0);
        let v = f.vel(i);
        let (e, n) = f.grid.pos[i].east_north();
        let compass = point(v.dot(e), v.dot(n));
        let m = f.boundary(i);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            eframe::egui::Grid::new("place").num_columns(2).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
                let mut row = |a: &str, b: String| {
                    ui.label(a);
                    ui.label(RichText::new(b).strong());
                    ui.end_row();
                };
                row("Biome", Site::of(&f, i).biome().info().name.into());
                row(if f.land(i) { "Elevation" } else { "Water depth" }, format!("{:.0} m", if f.land(i) { z } else { -z } * 1000.0));
                row("Surface temperature", format!("{:.1} \u{b0}C", g(F::Temp)));
                row("Warmest and coldest month", format!("{:.0} and {:.0} \u{b0}C", g(F::Temp) + g(F::Swing), g(F::Temp) - g(F::Swing)));
                row("Precipitation", format!("{:.0} mm/yr", g(F::Precip) * 1000.0));
                row("In the warmer half-year", format!("{:.0}% of it", g(F::Summer) * 100.0));
                row("Snowfall", format!("{:.0} mm/yr", g(F::Snow) * 1000.0));
                row("Evaporation", format!("{:.0} mm/yr", g(F::Evap) * 1000.0));
                row("Humidity", format!("{:.0}%", g(F::Damp) * 100.0));
                let (we, wn) = (g(F::WindE), g(F::WindN));
                row("Prevailing wind", format!("{:.0} m/s from the {}", we.hypot(wn), point(-we, -wn)));
                if f.land(i) {
                    row("River discharge", format!("{:.0} km\u{b3}/yr", 10f32.powf(g(F::River)) - 1.0));
                    row("In the wetter half-year", format!("{:.0}% of the flow", g(F::Peak) * 100.0));
                    if g(F::Lake) > 1e-3 {
                        row("Lake depth", format!("{:.0} m", g(F::Lake) * 1000.0));
                    }
                    let (deep, wide) = (g(F::Valley), g(F::Wide));
                    if deep > 0.03 {
                        let name = if is_canyon(deep, wide) { "Canyon" } else { "River valley" };
                        // Valleys wider than this have met their neighbours, so ridges are all that is left between them.
                        let across = if wide > 100.0 { ", from the ridges".into() } else { format!(", {wide:.0} km wide") };
                        row(name, format!("{:.0} m deep{across}", deep * 1e3));
                    }
                    let under = if g(F::Ice) > 0.05 { ", under ice" } else { "" };
                    if g(F::Fjord) > 0.1 {
                        row("Fjord", format!("{:.0} m deep{under}", g(F::Fjord) * 1e3));
                    } else if g(F::Dug) > 0.1 {
                        row("Basin dug by ice", format!("{:.0} m deep{under}", g(F::Dug) * 1e3));
                    }
                    if g(F::Swamp) > 0.005 {
                        row("Swamp", format!("{:.0}% of the ground", g(F::Swamp) * 100.0));
                    }
                    row("Watered by river", format!("{:.0}% of the ground", g(F::Banks) * 100.0));
                    row("Plant cover", format!("{:.0}%", g(F::Veg) * 100.0));
                    row("Forest", format!("{:.0}%", g(F::Wood) * 100.0));
                }
                if g(F::Delta) > 0.005 {
                    row("River delta", format!("{:.0}% of this place", g(F::Delta) * 100.0));
                }
                row("Ice", format!("{:.0} m", g(F::Ice) * 1000.0));
                let e = g(F::Erosion);
                row(if e < 0.0 { "Deposition" } else { "Erosion" }, format!("{:.0} m/Myr", e.abs()));
                row("Felsic crust", format!("{:.1} km", g(F::Hc)));
                row("Basaltic crust", format!("{:.1} km", g(F::Ho)));
                row("Sediment", format!("{:.1} km, {:.0}% sand", g(F::Sed), g(F::Sand) * 100.0));
                row("Lithosphere", format!("{:.0} km", g(F::Lith)));
                if f.sea_floor(i) {
                    row("Seafloor age", format!("{:.0} Myr", f.t - g(F::TSea)));
                } else {
                    row("Crust formed", format!("{:.0} Myr earlier", f.t - g(F::TCrust)));
                    row("Last reworked", format!("{:.0} Myr earlier", f.t - g(F::TTherm)));
                }
                row("Heat flow", format!("{:.0} mW/m\u{b2}", g(F::Heat)));
                row("Volcanic growth", format!("{:.2} km/Myr", g(F::Volc)));
                row("Upper mantle", format!("{:+.0} K", g(F::Up)));
                row("Lower mantle", format!("{:+.0} K", g(F::Lo)));
                row("Plate motion", format!("{:.0} mm/yr {compass}", v.len()));
                row("Boundary", ["None", "Ridge or rift", "Subduction zone", "Transform fault", "Collision"][m.min(4) as usize].into());
            });
            ui.add_space(8.0);
            ui.checkbox(&mut self.section, "Show cross-section through here");
            ui.add_enabled(self.section, Slider::new(&mut self.azimuth, 0.0..=180.0).suffix("\u{b0}").text("Direction from north").max_decimals(0));
            ui.add_enabled(self.section, Slider::new(&mut self.length, 1000.0..=20000.0).suffix(" km").text("Length").max_decimals(0));
        });
    }

    fn events(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (k, s) in KINDS.iter().enumerate() {
                ui.checkbox(&mut self.kinds[k], *s);
            }
        });
        ui.separator();
        if let Some(e) = self.story.clone().filter(|e| !e.after.is_empty()) {
            let mut open = true;
            eframe::egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("What followed, {}", when(e.t))).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| open = !ui.small_button("Close").clicked());
                });
                ui.label(RichText::new(&e.text).small().weak());
                for line in e.after.lines() {
                    ui.add_space(3.0);
                    ui.label(line);
                }
                ui.add_space(3.0);
                ui.label(RichText::new("Most of this is over within one time step, up to a million years. The planet's history gets its average over that time, plus the mud and CO\u{2082}, which stay.").small().weak());
            });
            if !open {
                self.story = None;
            }
            ui.add_space(4.0);
        }
        let list: Vec<Event> = self.w.lock().events.iter().filter(|e| self.kinds[e.kind as usize]).cloned().collect();
        let here = list.partition_point(|e| e.t <= self.time.t);
        ui.label(RichText::new(format!("{} events. Click one to go there.", list.len())).weak().small());
        let mut go = None;
        ScrollArea::vertical().auto_shrink(false).stick_to_bottom(self.time.follow).show_rows(ui, 34.0, list.len(), |ui, r| {
            for k in r {
                let e = &list[k];
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                let p = ui.painter_at(rect);
                if k + 1 == here {
                    p.rect_filled(rect, 3.0, ui.visuals().selection.bg_fill.gamma_multiply(0.6));
                } else if resp.hovered() {
                    p.rect_filled(rect, 3.0, ui.visuals().widgets.hovered.bg_fill.gamma_multiply(0.5));
                }
                glyph(&p, rect.left_top() + vec2(10.0, 9.0), e.kind, 4.5, ui.visuals().text_color());
                p.text(rect.left_top() + vec2(22.0, 2.0), Align2::LEFT_TOP, when(e.t), FontId::proportional(11.0), ui.visuals().strong_text_color());
                let w = p.layout(e.text.clone(), FontId::proportional(11.5), ui.visuals().text_color(), 9999.0);
                p.galley(rect.left_top() + vec2(22.0, 16.0), w, ui.visuals().text_color());
                let tip = if e.after.is_empty() { e.text.clone() } else { format!("{}\n\n{}", e.text, e.after) };
                if resp.on_hover_text(tip).clicked() {
                    go = Some(e.clone());
                }
            }
        });
        if let Some(e) = go {
            self.visit(&e);
        }
    }

    /// Planets in files: this one, and those saved before.
    fn shelf(&mut self, ui: &mut Ui) {
        let (busy, safe, head) = {
            let sh = self.w.lock();
            (sh.busy.is_some(), sh.safe, sh.live.as_ref().map_or(self.used.t_start, |f| f.t))
        };
        if !busy && self.looked.is_none_or(|t| t.elapsed().as_secs() >= 3) {
            (self.shelf, self.looked) = (saved::list(&files::planets()), Some(Instant::now()));
        }
        ui.label(RichText::new("Saved planets").strong());
        ui.horizontal(|ui| {
            let b = ui.add_enabled(!busy && head > self.used.t_start, Button::new("Save planet")).on_hover_text("Its whole history goes into one file, so it can be replayed, changed and carried on later. Computing waits meanwhile.");
            if b.clicked() {
                self.w.send(Cmd::Save(files::planet(&files::planets(), &self.used, Some(head))));
                self.looked = None;
            }
            if ui.button("Show folder").clicked() {
                files::show(&files::planets());
            }
        });
        let tip = "Every ten minutes or more, and once at the end, to one file that is written anew each time. A planet on a fine grid can take several gigabytes.";
        if ui.checkbox(&mut self.auto, "Save automatically while computing").on_hover_text(tip).changed() {
            self.save_on_the_way();
        }
        let mut open = None;
        ScrollArea::vertical().id_salt("shelf").max_height(170.0).show(ui, |ui| {
            for e in &self.shelf {
                let name = e.path.file_stem().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                ui.horizontal(|ui| {
                    // A planet that took all night should not be lost to a slip of the mouse.
                    let lost = safe != Some(head) && head - self.used.t_start > 500.0;
                    let ask = self.sure.as_ref() == Some(&e.path);
                    let b = if ask { Button::new("Really?").fill(COLLIDE.gamma_multiply(0.5)) } else { Button::new("Open") };
                    let b = ui.add_enabled(!busy, b).on_hover_text(if ask { "The planet on screen is not saved and will be lost." } else { "It takes the place of the planet on screen." });
                    if b.clicked() {
                        if lost && !ask {
                            self.sure = Some(e.path.clone());
                        } else {
                            open = Some(e.path.clone());
                        }
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add(Label::new(RichText::new(name).small()).truncate());
                        ui.label(RichText::new(format!("up to {}, {}, {}", when(e.info.t), saved::size(e.size), files::ago(e.when))).small().weak());
                    });
                });
            }
            if self.shelf.is_empty() {
                ui.label(RichText::new("None yet.").small().weak());
            }
        });
        if let Some(path) = open {
            self.sure = None;
            self.w.send(Cmd::Open(path));
        }
        ui.separator();
    }

    fn planet(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            self.shelf(ui);
            let d = Params::default();
            let e = &mut self.edit;
            ui.label(RichText::new("Starting conditions").strong());
            ui.label(RichText::new("These need a new planet.").small().weak());
            ui.horizontal(|ui| {
                ui.add(DragValue::new(&mut e.seed).range(0..=999_999));
                ui.label("Random seed");
                if ui.button("Shuffle").clicked() {
                    e.seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |t| t.subsec_nanos() as u64 % 100_000);
                }
            });
            ComboBox::from_label("Grid").selected_text(grid_name(e.level)).show_ui(ui, |ui| {
                for level in 5..8 {
                    ui.selectable_value(&mut e.level, level, grid_name(level));
                }
            });
            let km = cell_km(e.level + 1);
            ui.checkbox(&mut e.finish, format!("Finer finish: {km} km cells for the last 100 Myr")).on_hover_text(
                "Halves the cells and the time step for the last 100 million years, so today's planet has four times the detail. This takes about as long again as the rest of the history.",
            );
            let sl = |ui: &mut Ui, v: &mut f32, d: f32, r: std::ops::RangeInclusive<f32>, unit: &str, name: &str, tip: &str| {
                ui.horizontal(|ui| {
                    ui.add(Slider::new(v, r).suffix(unit)).on_hover_text(tip);
                    ui.label(name).on_hover_text(tip);
                    if (*v - d).abs() > 1e-4 && ui.small_button("Reset").on_hover_text("Back to Earth's value").clicked() {
                        *v = d;
                    }
                });
            };
            sl(ui, &mut e.tp0, d.tp0, 1400.0..=1750.0, " \u{b0}C", "Mantle temperature", "Potential temperature at 4 Ga. Today's mantle is near 1350 \u{b0}C.");
            sl(ui, &mut e.water0, d.water0, 0.1..=2.5, "\u{d7}", "Water", "Surface water at 4 Ga, in present-day oceans.");
            sl(ui, &mut e.crust0, d.crust0, 0.0..=0.8, "\u{d7}", "Early continents", "Continental crust at 4 Ga, as a share of today's volume.");
            ui.add_space(6.0);
            ui.label(RichText::new("Ongoing processes").strong());
            ui.label(RichText::new("1\u{d7} is Earth. These can change partway through history.").small().weak());
            sl(ui, &mut e.radiogenic, d.radiogenic, 0.0..=3.0, "\u{d7}", "Radioactive heating", "Uranium, thorium and potassium in the mantle.");
            sl(ui, &mut e.slab_pull, d.slab_pull, 0.0..=2.0, "\u{d7}", "Slab pull", "Weight of sinking plates, the main force that drives motion.");
            sl(ui, &mut e.viscosity, d.viscosity, 0.2..=5.0, "\u{d7}", "Mantle drag", "Resistance of the asthenosphere under moving plates.");
            sl(ui, &mut e.strength, d.strength, 0.2..=4.0, "\u{d7}", "Plate strength", "Higher values make plates harder to break.");
            sl(ui, &mut e.plumes, d.plumes, 0.0..=3.0, "\u{d7}", "Plume volcanism", "Hotspots and flood basalts.");
            sl(ui, &mut e.erosion, d.erosion, 0.0..=5.0, "\u{d7}", "Erosion", "How easily rock wears away.");
            sl(ui, &mut e.outgassing, d.outgassing, 0.0..=4.0, "\u{d7}", "Volcanic CO\u{2082}", "Carbon dioxide released by ridges, arcs and plumes.");
            sl(ui, &mut e.solar, d.solar, 0.7..=1.3, "\u{d7}", "Sunlight", "The Sun still brightens by ~30% over 4.5 billion years.");
            sl(ui, &mut e.life, d.life, 0.0..=1.0, "\u{d7}", "Life on land", "Mats, fungi and plants bind soil, speed weathering and return rain to the air. 0 keeps the land bare.");
            sl(ui, &mut e.impact_flux, d.impact_flux, 0.0..=10.0, "\u{d7}", "Random impacts", "The rate already falls ~30-fold from the Archean to today.");
            ui.checkbox(&mut e.known_impacts, "Include Earth's dated large impacts").on_hover_text("Vredefort, Sudbury, Popigai, Chicxulub and others, at their real ages and sizes. They take the place of random impacts of the same size.");
            ui.add_space(8.0);
            let changed = self.edit != self.used;
            let start = |p: &Params| (p.seed, p.level, p.finish, p.tp0, p.water0, p.crust0);
            let only_ongoing = start(&self.edit) == start(&self.used);
            if ui.add_sized([260.0, 28.0], Button::new("Start a new planet")).clicked() {
                self.restart();
            }
            let b = ui.add_enabled(changed && only_ongoing, Button::new(format!("Change history from {} onward", when(self.time.t))).min_size(vec2(260.0, 28.0)));
            if b.on_disabled_hover_text(if changed { "Starting conditions changed, so this needs a new planet." } else { "Change an ongoing process first." }).clicked() {
                self.used = self.edit.clone();
                self.branch(None);
                self.say(format!("Recomputing from {}", when(self.time.t)));
            }
            if self.edit != (Params { seed: self.edit.seed, level: self.edit.level, finish: self.edit.finish, ..d.clone() }) && ui.button("Reset to Earth").clicked() {
                self.edit = Params { seed: self.edit.seed, level: self.edit.level, finish: self.edit.finish, ..d };
            }
        });
    }

    fn canvas(&mut self, ui: &mut Ui) {
        let rect = ui.available_rect_before_wrap();
        // A scripted window takes its pictures of what it was told to, wherever the mouse happens to be.
        let resp = ui.allocate_rect(rect, if self.shot.is_some() { Sense::empty() } else { Sense::click_and_drag() });
        ui.painter().rect_filled(rect, 0.0, BACK);
        let area = rect.shrink2(vec2(10.0, 44.0));
        if resp.dragged_by(PointerButton::Primary) || resp.dragged_by(PointerButton::Middle) {
            let k = self.view.scale(area);
            let d = resp.drag_delta();
            self.view.lon -= (d.x / k).to_degrees() / if matches!(self.view.kind, Projection::Globe | Projection::Region) { self.view.lat.to_radians().cos().max(0.3) } else { 1.0 };
            self.view.lon = (self.view.lon + 540.0).rem_euclid(360.0) - 180.0;
            self.view.lat = (self.view.lat + (d.y / k).to_degrees()).clamp(-89.0, 89.0);
        }
        if resp.hovered() && self.shot.is_none() {
            let (s, z) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            if s != 0.0 || z != 1.0 {
                self.view.zoom = (self.view.zoom * z * (s * 0.003).exp()).clamp(0.6, 24.0);
            }
        }
        if resp.double_clicked() {
            if let Some(q) = resp.interact_pointer_pos().and_then(|p| self.view.unproject(area, p)) {
                (self.view.lat, self.view.lon) = q.lat_lon();
            }
        } else if resp.clicked() {
            if let Some(q) = resp.interact_pointer_pos().and_then(|p| self.view.unproject(area, p)) {
                self.click(q);
            }
        }
        let (Some(f), Some(s)) = (self.frame.clone(), self.scene.clone()) else {
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Building the planet\u{2026}", FontId::proportional(18.0), ui.visuals().text_color());
            return;
        };
        let kind = LAYERS[self.layer].kind;
        let finished = self.finished();
        let close = self.closer(ui.ctx(), rect, area);
        // Until the clouds are there, it is a clear day.
        let missing = finished.as_ref().map(|d| self.parts().without(d.parts));
        let show = if missing.is_some_and(|m| m.clouds) { Overlays { clouds: 0.0, ..self.show } } else { self.show };
        render::paint(ui, rect, area, s, finished.as_ref().map(|f| (kind, f.pictures.clone())), close, self.view, show, self.pick);
        let p = ui.painter_at(rect);
        match &finished {
            Some(d) if kind == Kind::Fantasy => {
                let ink = d.ink.as_ref().expect("a map without ink");
                self.pen.draw(ui, rect, area, &self.view, &ink.0, &d.atlas.rivers, &ink.1);
            }
            Some(_) => self.line(&p, area),
            None => {
                self.line(&p, area);
                self.marks(&p, area, &f);
            }
        }
        if LAYERS[self.layer].finished() && missing.is_none_or(|m| !m.none()) {
            let s = if missing.is_some() { "Drawing the clouds".into() } else { format!("Drawing: {:.0}%", self.work.as_ref().map_or(0.0, |w| w.done.load(Relaxed) as f32 / 10.0)) };
            p.text(pos2(rect.center().x, rect.top() + 50.0), Align2::CENTER_TOP, s, FontId::proportional(14.0), ui.visuals().strong_text_color());
        }
        let mouse = resp.hover_pos().filter(|_| self.shot.is_none()).and_then(|p| self.view.unproject(area, p));

        // Readout under the pointer.
        if let Some(q) = mouse {
            let i = f.grid.nearest(f.under(q)) as usize;
            let (la, lo) = q.lat_lon();
            let l = &LAYERS[self.layer];
            let v = (l.get)(&f, i);
            let z = f.get(F::Z, i) * 1000.0;
            let mut s = format!("{}   {} {:.0} m", section::place(la, lo), if f.land(i) { "elevation" } else { "depth" }, if f.land(i) { z } else { -z });
            if l.kind == Kind::Biome || l.finished() {
                s += &format!("   {}", Site::of(&f, i).biome().info().name);
            }
            if l.kind == Kind::Scalar && l.name != "Elevation" {
                s += &if v.is_nan() { format!("   {}: not applicable here", l.name) } else { format!("   {}: {v:.*} {}", l.name, if v.abs() < 10.0 { 2 } else { 0 }, l.unit) };
            }
            if let Some(c) = f.craters.iter().filter(|c| self.craters && (f.shown(c.pos) - q).len() * 6371.0 < (c.d * 0.5).max(12.0 * 6371.0 / self.view.scale(area))).max_by(|a, b| a.d.total_cmp(&b.d)) {
                s += &format!("   {} crater, {:.0} km, {}", c.name.unwrap_or("Unnamed"), c.d, when(c.t));
            }
            let font = FontId::proportional(12.0);
            let g = p.layout_no_wrap(s, font, ui.visuals().strong_text_color());
            let at = pos2(rect.left() + 10.0, rect.bottom() - 24.0);
            p.rect_filled(Rect::from_min_size(at, g.size()).expand(4.0), 3.0, BACK.gamma_multiply(0.85));
            p.galley(at, g, Color32::WHITE);
            if self.tool == Tool::Impact {
                let d = crater_km(self.impactor);
                let r = (d * 0.5 / 6371.0 * self.view.scale(area)).max(5.0);
                let m = resp.hover_pos().unwrap();
                p.circle_stroke(m, r, Stroke::new(1.5, COLLIDE));
                p.line_segment([m - vec2(r + 6.0, 0.0), m - vec2(r, 0.0)], Stroke::new(1.5, COLLIDE));
                p.line_segment([m + vec2(r + 6.0, 0.0), m + vec2(r, 0.0)], Stroke::new(1.5, COLLIDE));
            }
        }
        if self.want.as_ref().is_some_and(|w| self.time.t > w.t + 0.5) {
            let s = format!("Rebuilding history: {} of {}", when(f.t), when(self.time.t));
            p.text(pos2(rect.center().x, rect.top() + 72.0), Align2::CENTER_TOP, s, FontId::proportional(15.0), COLLIDE);
        }
        if let Some((s, at)) = &self.note {
            if at.elapsed().as_secs_f32() < 6.0 {
                p.text(pos2(rect.center().x, rect.bottom() - 46.0), Align2::CENTER_BOTTOM, s, FontId::proportional(14.0), ui.visuals().strong_text_color());
                ui.ctx().request_repaint_after_secs(0.5);
            }
        }
        if self.tool == Tool::Impact {
            let bar = Rect::from_min_size(rect.min + vec2(10.0, 40.0), vec2(rect.width() - 20.0, 26.0));
            ui.scope_builder(UiBuilder::new().max_rect(bar).layout(Layout::left_to_right(Align::Center)), |ui| {
                ui.add(Slider::new(&mut self.impactor, 3.0..=500.0).logarithmic(true).suffix(" km wide").max_decimals(0));
                let d = crater_km(self.impactor);
                ui.label(format!("Digs a {d:.0} km crater on land, less in deep sea, and releases {:.0} million megatons. Click the planet to strike at {}.", energy(d) / 4.184e21, when(self.time.t)));
            });
        }
        // Tools float over the top edge.
        let bar = Rect::from_min_size(rect.min + vec2(10.0, 8.0), vec2(rect.width() - 20.0, 28.0));
        if finished.is_some() && kind == Kind::Fantasy {
            p.rect_filled(Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 36.0)), 0.0, BACK);
        }
        ui.scope_builder(UiBuilder::new().max_rect(bar).layout(Layout::left_to_right(Align::Center)), |ui| {
            for (k, s, tip) in [
                (Projection::Globe, "Globe", "The planet as a ball. Drag to turn it."),
                (Projection::Region, "Regional", "A flat map of the part you are looking at, with every shape as it is, at the poles too. Drag to move, double-click to centre."),
                (Projection::Mollweide, "Equal-area", "The whole planet, with every country in its true size but shapes squeezed towards the edges."),
                (Projection::Equirect, "Rectangular", "The whole planet, with latitude and longitude as straight lines. It stretches what lies near the poles."),
            ] {
                if ui.selectable_label(self.view.kind == k, s).on_hover_text(tip).clicked() && self.view.kind != k {
                    // The globe and the regional map show the same place, so that one can go from one to the other.
                    let near = |k: Projection| matches!(k, Projection::Globe | Projection::Region);
                    let lat = if !near(k) { 0.0 } else if near(self.view.kind) { self.view.lat } else { 15.0 };
                    self.view = View { kind: k, zoom: 1.0, lat, ..self.view };
                }
            }
            if ui.button("Fit").on_hover_text("Reset the zoom").clicked() {
                self.view.zoom = 1.0;
                if matches!(self.view.kind, Projection::Equirect | Projection::Mollweide) {
                    self.view.lat = 0.0;
                }
            }
            ui.separator();
            ui.selectable_value(&mut self.tool, Tool::Inspect, "Inspect").on_hover_text("Click the planet to read its properties");
            ui.selectable_value(&mut self.tool, Tool::Impact, "Drop asteroid").on_hover_text("Click the planet to strike it at the time shown");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Save picture").clicked() {
                    let path = files::picture(&format!("tectonic-{}", when(self.time.t).replace([' ', '.'], "-")), "png");
                    capture(ui.ctx(), path.display().to_string(), self.saved.clone());
                }
            });
        });
    }

    fn click(&mut self, q: V3) {
        if self.tool == Tool::Inspect {
            self.pick = Some(q);
            self.tab = Tab::Place;
            return;
        }
        // Where the grid has the ground that was clicked.
        let q = self.frame.as_ref().map_or(q, |f| f.under(q));
        let t = self.time.t;
        let d = crater_km(self.impactor);
        self.branch(Some(Hit { t, pos: q, km: self.impactor }));
        self.struck = Some((t, q));
        self.say(format!("A {:.0} km asteroid will strike at {} and leave a crater up to {d:.0} km wide", self.impactor, when(t)));
    }

    /// Where the cross-section runs.
    fn line(&self, p: &Painter2, area: Rect) {
        let v = &self.view;
        if self.section {
            if let Some(c) = self.pick {
                let pts: Vec<_> = (0..=96).map(|k| v.project(area, section::point(c, self.azimuth, (k as f32 / 96.0 - 0.5) * self.length))).collect();
                for w in pts.windows(2) {
                    if let [Some(a), Some(b)] = w {
                        if a.distance(*b) < area.width() * 0.3 {
                            p.line_segment([*a, *b], Stroke::new(1.5, Color32::WHITE));
                        }
                    }
                }
            }
        }
    }
    fn marks(&self, p: &Painter2, area: Rect, f: &Frame) {
        let v = &self.view;
        if self.winds {
            let n = if v.zoom > 2.0 { 2562 } else { 642 };
            let ink = Color32::from_rgb(150, 215, 255);
            for i in 0..n.min(f.grid.n) {
                let x = f.grid.pos[i];
                let (e, no) = x.east_north();
                let u = e * f.get(F::WindE, i) + no * f.get(F::WindN, i);
                let (Some(a), Some(b)) = (v.project(area, x), v.project(area, (x + u * 1e-3).norm())) else { continue };
                let d = b - a;
                if d.length() > 1e-4 && d.length() < 40.0 {
                    p.arrow(a, d.normalized() * (u.len() * 3.4).min(30.0), Stroke::new(1.2, ink.gamma_multiply(0.8)));
                }
            }
            let at = area.right_bottom() + vec2(-70.0, if self.arrows { -8.0 } else { 10.0 });
            p.arrow(at, vec2(17.0, 0.0), Stroke::new(1.2, ink));
            p.text(at + vec2(-6.0, 0.0), Align2::RIGHT_CENTER, "Wind 5 m/s", FontId::proportional(11.0), Color32::from_gray(210));
        }
        if self.arrows {
            // The first cells of a refined icosahedral grid are the evenly spaced coarse ones.
            let n = if v.zoom > 2.0 { 2562 } else { 642 };
            for i in 0..n.min(f.grid.n) {
                let (x, u) = (f.grid.pos[i], f.vel(i));
                let (Some(a), Some(b)) = (v.project(area, x), v.project(area, (x + u * 1e-4).norm())) else { continue };
                let d = b - a;
                if d.length() > 1e-4 && d.length() < 40.0 {
                    let len = (u.len() * 0.32).min(46.0);
                    p.arrow(a, d.normalized() * len, Stroke::new(1.3, Color32::from_white_alpha(210)));
                }
            }
            let at = area.right_bottom() + vec2(-70.0, 10.0);
            p.arrow(at, vec2(32.0, 0.0), Stroke::new(1.3, Color32::WHITE));
            p.text(at + vec2(-6.0, 0.0), Align2::RIGHT_CENTER, "100 mm/yr", FontId::proportional(11.0), Color32::from_gray(210));
        }
        if self.craters {
            let k = v.scale(area) / 6371.0;
            for (n, c) in f.craters.iter().take(140).enumerate() {
                let r = c.d * 0.5 * k;
                let since = f.t - c.t;
                if r < 4.0 && c.name.is_none() && since > 15.0 {
                    continue;
                }
                let mid = f.shown(c.pos);
                let Some(q) = v.project(area, mid) else { continue };
                let a = (0.35 + 0.65 * c.fresh.min(1.0)) * if since < 15.0 { 1.0 } else { 0.8 };
                let col = if since < 15.0 { Color32::from_rgb(255, 214, 130) } else { Color32::from_gray(225) };
                let st = Stroke::new(if since < 15.0 { 2.2 } else { 1.2 }, col.gamma_multiply(a));
                if r > 6.0 {
                    let pts: Vec<_> = (0..=32).map(|k| v.project(area, section::point(mid, k as f32 * 11.25, c.d * 0.5))).collect();
                    for w in pts.windows(2) {
                        if let [Some(a), Some(b)] = w {
                            if a.distance(*b) < r {
                                p.line_segment([*a, *b], st);
                            }
                        }
                    }
                } else {
                    p.circle_stroke(q, r.max(3.0), st);
                }
                if (c.name.is_some() || since < 15.0 && c.d > 150.0) && n < 24 {
                    let s = c.name.map_or(format!("{:.0} km", c.d), |n| n.to_string());
                    p.text(q + vec2(r.max(3.0) + 3.0, 0.0), Align2::LEFT_CENTER, s, FontId::proportional(11.0), Color32::from_gray(235));
                }
            }
        }
        if self.plumes {
            for &(x, erupting) in &f.plumes {
                let Some(q) = v.project(area, f.shown(x)) else { continue };
                let r = if erupting { 9.0 } else { 5.5 };
                let tri = vec![q + vec2(0.0, -r), q + vec2(r * 0.87, r * 0.5), q + vec2(-r * 0.87, r * 0.5)];
                p.add(Shape::convex_polygon(tri, if erupting { Color32::from_rgb(0xe7, 0x66, 0x24) } else { Color32::from_rgb(0x60, 0x2a, 0x10) }, Stroke::new(1.3, Color32::WHITE)));
            }
        }
    }

    /// Settings given on the command line.
    fn set(&mut self, set: &[(String, String)]) {
        let num = |v: &str| v.parse::<f32>().unwrap_or(0.0);
        for (k, v) in set {
            match k.as_str() {
                "at" => {
                    (self.time.t, self.time.follow, self.time.playing) = (num(v), false, false);
                }
                "layer" => self.layer = LAYERS.iter().position(|l| l.name.eq_ignore_ascii_case(v)).unwrap_or(0),
                "proj" => self.view.kind = match v.as_str() { "globe" => Projection::Globe, "map" => Projection::Equirect, "region" => Projection::Region, _ => Projection::Mollweide },
                "lat" => self.view.lat = num(v),
                "lon" => self.view.lon = num(v),
                "zoom" => self.view.zoom = num(v),
                "tab" => self.tab = match v.as_str() { "place" => Tab::Place, "events" => Tab::Events, "planet" => Tab::Planet, _ => Tab::Charts },
                "section" => self.section = v != "off",
                "arrows" => self.arrows = v != "off",
                "winds" => self.winds = v != "off",
                "plumes" => self.plumes = v != "off",
                "grid" => self.show.graticule = v != "off",
                "detail" => self.show.detail = v != "off",
                "floor" => self.show.floor = if v == "off" { 0.0 } else { v.parse::<f32>().map_or(0.5, |x| x.clamp(0.0, 1.0)) },
                "clouds" => self.show.clouds = if v == "off" { 0.0 } else { v.parse::<f32>().map_or(1.0, |x| x.clamp(0.0, 1.0)) },
                "lines" => self.show.boundaries = v != "off",
                "tool" => self.tool = if v == "impact" { Tool::Impact } else { Tool::Inspect },
                // Where the layer named before it is highest.
                "pick" if v == "most" => {
                    let Some(f) = &self.frame else { continue };
                    let l = &LAYERS[self.layer];
                    let at = |i: usize| Some((l.get)(f, i)).filter(|x| x.is_finite()).unwrap_or(f32::MIN);
                    self.pick = (0..f.grid.n).max_by(|&a, &b| at(a).total_cmp(&at(b))).map(|i| f.shown(f.grid.pos[i]));
                }
                "pick" => self.pick = v.split_once(',').map(|(a, b)| V3::from_lat_lon(num(a), num(b))),
                "play" => (self.time.playing, self.time.rate) = (true, num(v)),
                "autosave" => {
                    self.auto = v != "off";
                    self.save_on_the_way();
                }
                o => eprintln!("unknown option {o}"),
            }
        }
    }
    /// Apply scripted settings and take pictures.
    fn script(&mut self, ctx: &Context) {
        let head = self.head();
        let (all, drawn) = (self.parts(), self.finished());
        let Some(s) = &mut self.shot else { return };
        if head < s.to || s.open.is_some() || self.frame.is_none() {
            s.wait = 0;
            return;
        }
        // Wait for the detailed planet if the picture shows it.
        let fine = drawn.is_some_and(|d| self.want.as_ref().is_some_and(|w| w.t == d.of.t) && all.without(d.parts).none() && (d.size == atlas::SIZE || self.time.moving(head)));
        // And for the closer look, which starts a moment after the view has come to rest and then fades in.
        let near = LAYERS[self.layer].kind != Kind::Satellite
            || self.held.1.elapsed().as_secs_f32() > 0.5 && self.closing.is_none() && self.close.as_ref().is_none_or(|c| c.since.is_some_and(|t| t.elapsed().as_secs_f32() > 0.4));
        if s.wait > 1 && s.wait < 10 && LAYERS[self.layer].finished() && (!fine || s.wait > 3 && !near) {
            return ctx.request_repaint_after_secs(0.1);
        }
        if s.hit > 0.0 {
            let km = std::mem::take(&mut s.hit);
            // It strikes the middle of the first picture.
            for (k, v) in &s.jobs[0].set {
                match k.as_str() { "lat" => self.view.lat = v.parse().unwrap_or(0.0), "lon" => self.view.lon = v.parse().unwrap_or(0.0), _ => () }
            }
            let s_time = s.to - 150.0;
            self.time.t = s_time;
            let q = V3::from_lat_lon(self.view.lat, self.view.lon);
            self.branch(Some(Hit { t: self.time.t, pos: q, km }));
            self.struck = Some((s_time, q));
            return;
        }
        s.wait += 1;
        let job = s.jobs[s.k].clone();
        if s.wait == 1 {
            self.set(&job.set);
        }
        let Some(s) = &mut self.shot else { return };
        if s.wait == 10 {
            s.timing.0 = Some(Instant::now());
        }
        if s.wait == 40 {
            let ms = s.timing.0.unwrap().elapsed().as_secs_f32() * 1000.0 / 30.0;
            eprintln!("{}: {ms:.1} ms per frame, t = {:.1}", job.path, self.time.t);
            capture(ctx, job.path, self.saved.clone());
        }
        if s.wait > 40 && self.saved.lock().unwrap().is_some() {
            eprintln!("{}", self.saved.lock().unwrap().take().unwrap());
            s.wait = 0;
            s.k += 1;
            if s.k == s.jobs.len() {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                self.shot = None;
            }
        }
        ctx.request_repaint();
    }
}
type Painter2 = eframe::egui::Painter;

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.opened();
        self.advance(&ctx);
        self.tell();
        self.script(&ctx);
        if let Some(s) = self.saved.lock().unwrap().take_if(|_| self.shot.is_none()) {
            self.note = Some((s, Instant::now()));
        }
        let news = self.w.lock().news.take();
        if let Some(s) = news {
            eprintln!("{s}");
            (self.note, self.looked) = (Some((s, Instant::now())), None);
        }
        if !ctx.egui_wants_keyboard_input() && self.shot.is_none() {
            let (sp, l, r) = ctx.input(|i| (i.key_pressed(Key::Space), i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
            if sp {
                self.toggle(self.head());
            }
            if l || r {
                self.time.playing = false;
                self.go(self.time.t + if l { -10.0 } else { 10.0 });
            }
        }
        Panel::bottom("time").exact_size(92.0).show(ui, |ui| {
            ui.add_space(4.0);
            self.timeline(ui);
        });
        Panel::left("layers").default_size(200.0).size_range(170.0..=280.0).show(ui, |ui| self.left(ui));
        Panel::right("data").default_size(330.0).size_range(300.0..=560.0).show(ui, |ui| {
            Panel::bottom("legend").resizable(false).show(ui, |ui| {
                ui.add_space(4.0);
                self.legend(ui);
                ui.add_space(4.0);
            });
            ui.add_space(4.0);
            self.right(ui);
        });
        if self.section {
            if let (Some(f), Some(q)) = (self.frame.clone(), self.pick) {
                Panel::bottom("section").default_size(210.0).size_range(140.0..=420.0).resizable(true).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Cross-section").strong());
                        for (s, c) in section::LAYERS_SHOWN {
                            let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                            ui.painter().rect_filled(r, 2.0, c);
                            ui.label(RichText::new(s).small());
                        }
                        ui.label(RichText::new("Mantle below: blue cool, red hot. Relief is stretched.").small().weak());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Close").clicked() {
                                self.section = false;
                            }
                        });
                    });
                    section::show(ui, &f, q, self.azimuth, self.length);
                });
            }
        }
        CentralPanel::no_frame().show(ui, |ui| self.canvas(ui));
        if self.time.playing && !self.time.follow {
            ctx.request_repaint();
        }
    }
    fn persist_egui_memory(&self) -> bool {
        false
    }
}

/// Distance between cells.
fn cell_km(level: u32) -> u32 {
    7680 >> level
}
fn grid_name(level: u32) -> String {
    // The menu offers 5 to 7. Scripted runs may use others.
    let speed = match level { 5 => " (fastest)", 7 => " (slow)", _ => "" };
    format!("{} km cells{speed}", cell_km(level))
}
const KINDS: [&str; 8] = ["Impacts", "Flood basalts", "Rifts", "New subduction", "Collisions", "Climate", "Life", "Supercontinents"];

/// Compass point a vector points to.
fn point(east: f32, north: f32) -> &'static str {
    let az = east.atan2(north).to_degrees().rem_euclid(360.0);
    ["north", "northeast", "east", "southeast", "south", "southwest", "west", "northwest"][((az + 22.5) / 45.0) as usize % 8]
}

/// Events worth a mark on the timeline.
fn landmark(e: &Event) -> bool {
    match e.kind {
        EventKind::Climate | EventKind::Life | EventKind::Supercontinent => true,
        EventKind::Impact => !e.text.starts_with(|c: char| c.is_ascii_digit()) || e.t > -2400.0 && e.text.contains("continent"),
        _ => false,
    }
}
fn glyph(p: &Painter2, c: Pos2, k: EventKind, r: f32, col: Color32) {
    let poly = |v: &[(f32, f32)]| {
        p.add(Shape::convex_polygon(v.iter().map(|q| c + vec2(q.0, q.1) * r).collect(), col, Stroke::NONE));
    };
    let st = Stroke::new(1.4, col);
    match k {
        EventKind::Impact => {
            p.circle_stroke(c, r * 0.9, st);
            p.circle_filled(c, r * 0.3, col);
        }
        EventKind::Lip => poly(&[(0.0, -1.0), (0.9, 0.7), (-0.9, 0.7)]),
        EventKind::Rift => {
            p.line_segment([c + vec2(-r * 0.4, -r), c + vec2(-r * 0.4, r)], st);
            p.line_segment([c + vec2(r * 0.4, -r), c + vec2(r * 0.4, r)], st);
        }
        EventKind::Subduction => {
            p.line_segment([c + vec2(-r, -r * 0.5), c + vec2(0.0, -r * 0.5)], st);
            p.line_segment([c + vec2(0.0, -r * 0.5), c + vec2(r, r * 0.8)], st);
        }
        EventKind::Collision => {
            p.line_segment([c + vec2(-r, r * 0.7), c + vec2(0.0, -r * 0.8)], st);
            p.line_segment([c + vec2(0.0, -r * 0.8), c + vec2(r, r * 0.7)], st);
        }
        EventKind::Climate => poly(&[(0.0, -1.1), (0.9, 0.0), (0.0, 1.1), (-0.9, 0.0)]),
        // A leaf.
        EventKind::Life => poly(&[(-0.9, 0.9), (-0.8, -0.2), (0.0, -0.9), (0.9, -0.9), (0.9, 0.0), (0.2, 0.8)]),
        EventKind::Supercontinent => {
            p.circle_filled(c, r, col);
        }
    }
}

fn capture(ctx: &Context, path: String, saved: Arc<Mutex<Option<String>>>) {
    let c = ctx.clone();
    ctx.request_screenshot(move |img| {
        let write = || -> Result<(), Box<dyn std::error::Error>> {
            let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&path)?), img.width() as u32, img.height() as u32);
            e.set_color(png::ColorType::Rgb);
            e.set_depth(png::BitDepth::Eight);
            let px: Vec<u8> = img.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
            e.write_header()?.write_image_data(&px)?;
            Ok(())
        };
        *saved.lock().unwrap() = Some(match write() {
            Ok(()) => format!("Saved {path}"),
            Err(e) => format!("Could not save {path}: {e}"),
        });
        c.request_repaint();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A planet on 480 km cells once called itself "60 km cells", finished on 240.
    #[test]
    fn the_grid_menu_tells_the_true_size() {
        for level in 3..9 {
            let g = tectonic::grid::Grid::new(level.min(6));
            let real = g.area.iter().sum::<f32>() / g.n as f32;
            // Six-sided cells whose middles lie d apart cover 0.866 d^2.
            let km = (real / 0.866).sqrt() / 2f32.powi(level as i32 - g.level as i32);
            assert!((cell_km(level) as f32 / km - 1.0).abs() < 0.12, "level {level} is {km:.0} km, not {}", cell_km(level));
            assert!(grid_name(level).starts_with(&format!("{} km", cell_km(level))));
        }
    }
    /// The play and reset buttons once showed an empty box because the font lacks those symbols.
    #[test]
    fn every_symbol_in_the_interface_has_a_glyph() {
        let mut text = String::new();
        for src in [
            include_str!("app.rs"), include_str!("charts.rs"), include_str!("section.rs"), include_str!("layers.rs"), include_str!("biome.rs"),
            include_str!("history.rs"), include_str!("planet/climate.rs"), include_str!("planet/impacts.rs"), include_str!("planet/aftermath.rs"),
            include_str!("planet/mantle.rs"), include_str!("planet/reorg.rs"),
        ] {
            text.extend(src.split("\\u{").skip(1).filter_map(|s| char::from_u32(u32::from_str_radix(s.split('}').next()?, 16).ok()?)));
            text.extend(src.chars().filter(|c| !c.is_ascii()));
        }
        assert!(text.contains('\u{b0}') && text.contains('\u{d7}'));
        let ctx = Context::default();
        let mut missing = vec![];
        let _ = ctx.run_ui(RawInput::default(), |ui| {
            ui.ctx().fonts_mut(|f| missing.extend(text.chars().filter(|&c| !f.has_glyph(&FontId::proportional(12.0), c))));
        });
        assert!(missing.is_empty(), "no glyph for {missing:?}");
    }

    #[test]
    fn layer_scales_invert_and_stay_in_range() {
        for l in LAYERS {
            for x in [0.0, 0.25, 0.5, 1.0] {
                assert!((l.norm(l.at(x)) - x).abs() < 1e-4, "{}", l.name);
            }
            assert!(l.norm(f32::MAX) == 1.0 && l.norm(-1e30) == 0.0, "{}", l.name);
        }
    }
}
