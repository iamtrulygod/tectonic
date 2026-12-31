//! Planet state and the time step that couples every process.
use crate::grid::*;
use crate::math::*;
use crate::params::*;
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

mod aftermath;
pub mod books;
mod carbon;
pub mod orbit;
mod climate;
mod coasts;
mod crust;
mod dig;
pub mod finer;
mod forces;
mod ice_ages;
mod impacts;
mod kinematics;
mod life;
mod mantle;
mod offshore;
mod reorg;
mod rivers;
mod shine;
mod surface;
mod glaciers;
mod heat;
mod currents;
mod hollows;
pub mod space;
mod tsunami;
pub mod valleys;
#[cfg(test)]
mod earth;
#[cfg(test)]
mod satellite;
mod sand;
mod sheets;
mod wetlands;
mod water;
mod waves;
mod winds;
#[cfg(test)]
mod tests;
use books::{Flow, ROCK};
pub use aftermath::Aftermath;
pub use books::{Books, RHO};
pub use climate::Climate;
pub use shine::cloud;
pub(crate) use currents::wells_up;
pub use water::storms;
pub use life::Cover;
pub use winds::{day_length, Belts};
pub use impacts::{crater_km, energy, impactor_km, Crater};
pub use mantle::{Mantle, Plume};
pub use valleys::Valley;

/// One vertical column of lithosphere. Lives on a plate's own raster and moves rigidly with it.
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct Col {
    /// Felsic (continental) crust, km.
    pub hc: f32,
    /// Mafic (oceanic / plateau / underplated) crust, km.
    pub ho: f32,
    /// Sediment, km.
    pub sed: f32,
    /// Thermal lithosphere thickness, km.
    pub lith: f32,
    /// Fraction of the lithosphere's thermal weight offset by melt depletion (cratonic roots).
    pub depl: f32,
    /// Time the seafloor formed, Myr.
    pub t_sea: f32,
    /// Mean time the felsic crust was extracted from the mantle, Myr.
    pub t_crust: f32,
    /// Last orogenic or magmatic reworking, Myr.
    pub t_therm: f32,
    /// Inherited weakness 0..1 (sutures, rifts, arcs).
    pub weak: f32,
    /// Length of slab hanging beneath this overriding margin, km.
    pub slab: f32,
    /// Recent volcanic output, km/Myr.
    pub volc: f32,
    /// Impact disturbance 0..1.
    pub imp: f32,
    /// Recent shortening / strain, arbitrary 0..1.
    pub strain: f32,
    /// How much lower a crater's floor lies than it would if it floated freely, km: the plate's strength holds it down.
    /// Negative under the rock heaped around it.
    pub dent: f32,
    /// What water lay here over the last ~8 Myr, for the map only: how much of that time the ground remembers, the
    /// parts of it under the sea and under a lake, and the lake's depth summed over the last, km.
    pub known: f32,
    pub under_sea: f32,
    pub under_lake: f32,
    pub lake_sum: f32,
    /// The main valley, see `valleys::Valley`.
    pub cut: f32,
    pub gape: f32,
    pub scour: f32,
    /// Share of the sediment that is sand.
    pub sand: f32,
    /// Displacement of the ground on the maps in the frame of its plate, km, see `coasts`.
    pub sway: V3,
}
crate::fields!(Col {
    hc, ho, sed, lith, depl, t_sea, t_crust, t_therm, weak, slab, volc, imp, strain, dent, known, under_sea, under_lake, lake_sum, cut, gape, scour,
    sand, sway,
});
const NF: usize = 25;
/// Sums over many cells are made in parallel in portions of this size, which are then added in order. Left to share the work as they like, the threads
/// add in another order each time, the last digit differs, and after some hundred million years so does the planet.
const PORTION: usize = 4096;
impl Col {
    #[inline(always)]
    pub fn arr(&self) -> &[f32; NF] {
        // Col is repr(C) with exactly NF f32 fields.
        unsafe { &*(self as *const Col as *const [f32; NF]) }
    }
    #[inline(always)]
    pub fn arr_mut(&mut self) -> &mut [f32; NF] {
        unsafe { &mut *(self as *mut Col as *mut [f32; NF]) }
    }
    #[inline(always)]
    pub fn cont(&self) -> bool {
        self.hc > CONT
    }
    /// Whether this is real sea floor, made at a ridge.
    pub fn sea_floor(&self) -> bool {
        self.hc < RIM
    }
    /// Whether the sea covered this ground for most of the last 8-15 Myr, and the depth of the lake that was often
    /// here, if any. A picture stands for 5-10 Myr, and water that comes and goes faster made lakes and islands blink.
    pub fn lasting_water(&self) -> Option<(bool, f32)> {
        (self.known > 0.0).then(|| {
            // Asking for a quarter of the time, not half, keeps the area of lakes on the map what it is on the planet.
            let lake = self.under_lake > 0.25 * self.known;
            (self.under_sea > 0.5 * self.known, if lake { self.lake_sum / self.under_lake } else { 0.0 })
        })
    }
    #[inline(always)]
    pub fn mix(cs: &[(&Col, f32)]) -> Col {
        let mut o = Col::default();
        let s: f32 = cs.iter().map(|c| c.1).sum();
        for (c, w) in cs {
            let w = w / s;
            for (a, b) in o.arr_mut().iter_mut().zip(c.arr()) {
                *a += b * w;
            }
        }
        // Columns bring sand in proportion to their sediment.
        if o.sed > 0.0 {
            o.sand = cs.iter().map(|(c, w)| w / s * c.sed * c.sand).sum::<f32>() / o.sed;
        }
        o
    }
}

/// Changes computed on the world grid during a step, pulled back onto plate rasters at its end.
#[derive(Clone, Copy, Debug, Default)]
pub struct Delta {
    pub hc: f32,
    /// Part of `hc` that is juvenile (new from the mantle) rather than recycled crust.
    pub juv: f32,
    pub ho: f32,
    pub sed: f32,
    /// Sand settled beyond the local share of it, km, see `sand`.
    pub grit: f32,
    /// Log-reduction of lithosphere thickness.
    pub thin: f32,
    pub weak: f32,
    pub slab: f32,
    pub volc: f32,
    pub imp: f32,
    pub dent: f32,
    /// Changes of the main valley.
    pub cut: f32,
    pub gape: f32,
    pub scour: f32,
    /// Thermal reworking 0..1.
    pub therm: f32,
    pub strain: f32,
}
impl Delta {
    fn axpy(&mut self, o: &Delta, w: f32) {
        self.hc += o.hc * w;
        self.juv += o.juv * w;
        self.ho += o.ho * w;
        self.sed += o.sed * w;
        self.grit += o.grit * w;
        self.thin += o.thin * w;
        self.weak += o.weak * w;
        self.slab += o.slab * w;
        self.volc += o.volc * w;
        self.imp += o.imp * w;
        self.dent += o.dent * w;
        self.cut += o.cut * w;
        self.gape += o.gape * w;
        self.scour += o.scour * w;
        self.therm += o.therm * w;
        self.strain += o.strain * w;
    }
}

#[derive(Clone)]
pub struct Plate {
    pub id: u32,
    pub q: Quat,
    pub m: M3,
    /// Angular velocity, rad/Myr.
    pub w: [f64; 3],
    pub born: f32,
    /// Local cell -> slot in `cols`, or NONE.
    pub idx: Vec<u32>,
    pub loc: Vec<u32>,
    pub cols: Vec<Col>,
}
crate::fields!(Plate { id, q, m, w, born, loc, cols } leave { idx });
impl Default for Plate {
    fn default() -> Plate {
        Plate::new(0, 0, 0.0)
    }
}
impl Plate {
    fn new(id: u32, n: usize, t: f32) -> Plate {
        Plate { id, q: Quat::ID, m: M3::ID, w: [0.0; 3], born: t, idx: vec![NONE; n], loc: vec![], cols: vec![] }
    }
    #[inline]
    pub fn insert(&mut self, y: u32, c: Col) {
        let s = self.idx[y as usize];
        if s != NONE {
            self.cols[s as usize] = c;
        } else {
            self.idx[y as usize] = self.cols.len() as u32;
            self.cols.push(c);
            self.loc.push(y);
        }
    }
    pub fn remove(&mut self, y: u32) {
        let s = self.idx[y as usize];
        if s == NONE {
            return;
        }
        self.idx[y as usize] = NONE;
        self.cols.swap_remove(s as usize);
        self.loc.swap_remove(s as usize);
        if (s as usize) < self.loc.len() {
            self.idx[self.loc[s as usize] as usize] = s;
        }
    }
    #[inline(always)]
    pub fn get_mut(&mut self, y: u32) -> Option<&mut Col> {
        let s = self.idx[y as usize];
        (s != NONE).then(|| &mut self.cols[s as usize])
    }
    pub fn get(&self, y: u32) -> Option<&Col> {
        let s = self.idx[y as usize];
        if s == NONE {
            None
        } else {
            Some(&self.cols[s as usize])
        }
    }
    /// Surface velocity at a point, km/Myr (= mm/yr).
    #[inline]
    pub fn vel(&self, x: V3) -> V3 {
        v3(self.w[0] as f32, self.w[1] as f32, self.w[2] as f32).cross(x) * R_EARTH
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum EventKind {
    #[default]
    Impact,
    Lip,
    Rift,
    Subduction,
    Collision,
    Climate,
    Life,
    Supercontinent,
}
impl EventKind {
    pub const ALL: [EventKind; 8] = {
        use EventKind::*;
        [Impact, Lip, Rift, Subduction, Collision, Climate, Life, Supercontinent]
    };
}
/// Stored as its place in the list above.
impl crate::store::Store for EventKind {
    fn put<S>(v: &[S], f: impl Fn(&S) -> &Self + Copy, o: &mut Vec<u8>) {
        o.extend(v.iter().map(|s| *f(s) as u8));
    }
    fn fill<S>(v: &mut [S], f: impl Fn(&mut S) -> &mut Self + Copy, i: &mut crate::store::In) -> Option<()> {
        let mut own = vec![0u8; v.len()];
        crate::store::Store::fill(&mut own, |x| x, i)?;
        v.iter_mut().zip(own).try_for_each(|(s, k)| Some(*f(s) = *EventKind::ALL.get(k as usize)?))
    }
}
#[derive(Clone, Debug, Default)]
pub struct Event {
    pub t: f32,
    pub kind: EventKind,
    pub text: String,
    /// What followed, a line each. Only impacts have this.
    pub after: String,
    pub pos: Option<V3>,
}
crate::fields!(Event { t, kind, text, after, pos });

/// Global diagnostics, one record per step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stat {
    pub t: f32,
    pub tp: f32,
    pub q_total: f32,
    /// Radioactive heat of mantle and crust, and heat that the mantle gets from the core, TW.
    pub made: f32,
    pub q_core: f32,
    pub plates: f32,
    pub v_rms: f32,
    pub cont_area: f32,
    pub crust_vol: f32,
    pub land: f32,
    pub sea_level: f32,
    pub water: f32,
    /// Water gained from and lost to space since the start, % of today's ocean.
    pub from_space: f32,
    pub to_space: f32,
    pub temp: f32,
    pub co2: f32,
    pub o2: f32,
    /// Carbon from life in the rocks, million Gt (15 today), and how fast more is buried than comes back, Tmol/yr.
    pub fossil: f32,
    pub net_burial: f32,
    pub ice: f32,
    pub seafloor_age: f32,
    pub ridge_rate: f32,
    pub subduct_rate: f32,
    pub volcanism: f32,
    pub erosion: f32,
    pub supercont: f32,
    pub impact_energy: f32,
    pub land_elev: f32,
    pub ocean_depth: f32,
    /// Mean precipitation on land, m/yr.
    pub rain: f32,
    /// Share of land under forest, and under any plants.
    pub forest: f32,
    pub green: f32,
    /// Water reaching the sea, thousand km^3/yr.
    pub runoff: f32,
    /// Snow turned to glacier ice, and icebergs, thousand km^3/yr of water.
    pub ice_gain: f32,
    pub calved: f32,
    /// Sediment and dissolved rock reaching the sea, Gt/yr.
    pub sed_flux: f32,
    pub sol_flux: f32,
    /// Share of land whose rivers never reach the sea.
    pub inland: f32,
    /// Share of the continents under the sea. Land and continents alone cannot tell, since island arcs are land too.
    pub flooded: f32,
    /// Share of the continents under lakes.
    pub lakes: f32,
}
crate::fields!(Stat {
    t, tp, q_total, made, q_core, plates, v_rms, cont_area, crust_vol, land, sea_level, water, from_space, to_space, temp, co2, o2, fossil, net_burial,
    ice, seafloor_age, ridge_rate, subduct_rate, volcanism, erosion, supercont, impact_energy, land_elev, ocean_depth, rain, forest, green, runoff,
    ice_gain, calved, sed_flux, sol_flux, inland, flooded, lakes,
});

pub const B_NONE: u8 = 0;
pub const B_RIDGE: u8 = 1;
pub const B_TRENCH: u8 = 2;
pub const B_TRANSFORM: u8 = 3;
pub const B_COLLISION: u8 = 4;
/// Mantle water at the start, in present-day oceans.
const DEEP_WATER0: f64 = 0.9;
pub const NOPLATE: u16 = u16::MAX;

#[derive(Clone, Default)]
pub struct Season {
    air: water::Air,
    vapour: Vec<f32>,
    /// Warmth of the air when the vapour was last worked out, C.
    warm: Vec<f32>,
    rain: Vec<f32>,
    evap: Vec<f32>,
    /// What the air could take up, m/yr.
    need: Vec<f32>,
    /// Rain that land did not evaporate, m/yr. Nothing for cells that were sea at the time.
    spare: Vec<f32>,
    /// Humidity, 0..1.
    damp: Vec<f32>,
    /// Push of the wind on the sea on the coarse grid, N/m^2.
    push: Vec<V3>,
}
crate::fields!(Season { air, vapour, warm, rain, evap, need, spare, damp, push });

#[derive(Clone)]
pub struct Sim {
    pub g: Arc<Grid>,
    /// Coarse grid used by the mantle.
    pub cg: Arc<Grid>,
    /// Interpolation stencil from the coarse to the fine grid.
    pub(crate) c2f: Arc<Vec<([u32; 3], [f32; 3])>>,
    pub(crate) gather: Arc<shine::Gather>,
    /// The same for the climate, smooth enough that its slopes do not jump from one coarse triangle to the next.
    pub(crate) blend: Arc<Vec<Blend>>,
    pub(crate) ways: Arc<waves::Ways>,
    pub p: Params,
    pub t: f64,
    pub dt: f32,
    pub steps: u64,
    pub rng: Rng,
    pub plates: Vec<Plate>,
    next_id: u32,
    /// For a pair of plate ids (a < b): true when a overrides b.
    polarity: HashMap<(u32, u32), bool>,
    /// Dense copy of `polarity` by plate index: over[a * np + b].
    over: Vec<bool>,

    // World-grid view, rebuilt every step.
    pub own: Vec<u16>,
    pub col: Vec<Col>,
    /// Solid surface elevation relative to the isostatic datum, km.
    pub z: Vec<f32>,
    pub btype: Vec<u8>,
    /// Convergence rate at plate boundaries, km/Myr (negative = spreading).
    pub conv: Vec<f32>,
    /// This boundary cell belongs to the overriding plate.
    pub overriding: Vec<bool>,
    pub vel: Vec<V3>,
    pub(crate) d: Vec<Delta>,
    fcell: Vec<V3>,
    drag: Vec<f32>,

    pub mantle: Mantle,
    pub clim: Climate,
    pub sea_level: f32,
    /// Surface water volume, km^3.
    pub water: f64,
    /// Water held in the mantle, km^3. Slabs and volcanoes trade it with the surface.
    pub deep_water: f64,
    /// Water gained from and lost to space since the start, km^3.
    pub from_space: f64,
    pub to_space: f64,
    pub temp: Vec<f32>,
    pub precip: Vec<f32>,
    /// Evaporation, m/yr.
    pub evap: Vec<f32>,
    /// Rain the land did not evaporate, lakes aside, m/yr.
    pub(crate) spare: Vec<f32>,
    /// Yearly mean humidity of the air, 0..1.
    pub damp: Vec<f32>,
    /// Share of each cell that rivers keep moist.
    pub banks: Vec<f32>,
    /// Share that is floodplain, moist or not.
    pub plain: Vec<f32>,
    /// Evaporation of the lakes as they are now, m/yr.
    pub(crate) lake_evap: Vec<f32>,
    /// Rain correction needed to close the water cycle; close to 1.
    pub(crate) rain_closure: f32,
    /// Northern summer and winter: winds, vapour above each cell (m), rain and evaporation (m/yr).
    seasons: [Season; 2],
    /// Summer's excess over the mean temperature, degC.
    pub swing: Vec<f32>,
    /// Temperature by the sea on the coarse grid, and how heat moves between its cells.
    air: heat::Warmth,
    edges: Arc<heat::Edges>,
    /// Pressure of each season on the coarse grid, see `winds::driven`.
    press: [Vec<f32>; 2],
    /// How much warmer dry ground and still air make the surface than the air above would, as a share of kelvin.
    pub warmth: Vec<f32>,
    /// Tests can plant the same cover on all open land.
    #[cfg(test)]
    pub(crate) planted: Option<Cover>,
    /// Snowfall, and meltwater from ice that flowed in, m/yr of water.
    pub snow: Vec<f32>,
    pub melt: Vec<f32>,
    /// Snow turned to ice, ice melted on land and ice lost to the sea, km^3/yr of water.
    pub ice_gain: f32,
    pub ice_melt: f32,
    pub calved: f32,
    /// Mean prevailing wind, m/s.
    pub wind: Vec<V3>,
    pub cover: Vec<Cover>,
    /// Share of each place's forest that impacts have killed and that is not back yet. Empty when there is none.
    pub(crate) felled: Vec<f32>,
    /// Milestones of life reached so far.
    life_stage: usize,
    pub ice: Vec<f32>,
    pub discharge: Vec<f32>,
    /// Lake depth, km.
    pub lake: Vec<f32>,
    /// How far rivers run below the mean height of the ground, km.
    pub gorge: Vec<f32>,
    /// The main valley of each cell, and the depth of the sea where it comes in, km.
    pub valley: Vec<Valley>,
    pub fjord: Vec<f32>,
    /// Shares of each cell that are swamp and river delta.
    pub swamp: Vec<f32>,
    pub delta: Vec<f32>,
    /// Carbon that swamps bury, Tmol/yr.
    pub coal: f64,
    /// Thickness of the ice at its greatest, now or in the last ice ages, km.
    pub ice_age: Vec<f32>,
    /// The planet in the swings of its orbit.
    pub ages: ice_ages::IceAges,
    /// Where the columns of each plate stand on the map.
    feet: Vec<Vec<dig::Foot>>,
    /// What this step's wear takes from each cell, and what each column owes for it: sediment, felsic crust and basalt, km.
    dug: Vec<dig::Dug>,
    toll: Vec<Vec<[f32; 3]>>,
    /// Share of all sand that is not quartz and can still rot to clay.
    pub soft_sand: f32,
    /// Share of sand in what rivers bring to the sea.
    pub sand_flux: f32,
    /// Share of all rock worn off that glaciers take.
    pub ice_wear: f32,
    /// How much reading the plates' columns between their cells has blurred the view, as the share of the
    /// neighbours' mean that would blur it equally: 0 where cells line up, 1/3 in the middle of three.
    pub(crate) blur: Vec<f32>,
    /// Water held in lakes, km^3.
    pub lake_water: f64,
    /// Water inside living plants and in the soil they root in, km^3.
    pub plant_water: f64,
    pub soil_water: f64,
    /// Whether the ocean covers each cell. Land can lie below sea level.
    pub sea: Vec<bool>,
    /// Share of land within ~1000 km: low on open coasts, high around inland seas.
    pub shelter: Vec<f32>,
    /// Share of each river's water that comes in the northern summer half of the year.
    pub summer_flow: Vec<f32>,
    pub(crate) runoff: f32,
    pub(crate) sed_flux: f32,
    pub(crate) sol_flux: f32,
    pub(crate) inland: f64,
    /// Which neighbour each land cell drains to (6 = none).
    pub flow: Vec<u8>,
    pub erosion: Vec<f32>,
    pub heat: Vec<f32>,
    pub veg: Vec<f32>,

    pub craters: Vec<Crater>,
    pub(crate) known_done: usize,
    pub pending_impacts: Vec<(V3, f32)>,
    pub impacts_total: u64,
    pub events: Vec<Event>,
    pub stats: Vec<Stat>,

    /// Where all rock and sediment is.
    pub books: Books,
    area_new: f32,
    area_sub: f32,
    volc_total: f32,
    impact_energy: f32,
    super_state: bool,
    /// Largest-continent share smoothed over ~20 Myr, so brief contacts do not count.
    super_avg: f32,
    last_reorg: f64,
    /// Seconds spent in each phase, for profiling.
    pub prof: [f64; 10],
}
crate::fields!(Sim {
    p, t, dt, steps, rng, plates, next_id, polarity, over, own, col, z, btype, conv, overriding, vel, fcell, drag, mantle, clim, sea_level, water,
    deep_water, from_space, to_space, temp, precip, evap, spare, damp, banks, plain, lake_evap, rain_closure, seasons, swing, air, press, warmth, snow,
    melt, ice_gain, ice_melt, calved, wind, cover, felled, life_stage, ice, discharge, lake, gorge, valley, fjord, swamp, delta, coal, ice_age, ages,
    soft_sand, sand_flux, ice_wear, blur, lake_water, plant_water, soil_water, sea, shelter, summer_flow, runoff, sed_flux, sol_flux, inland, flow,
    erosion, heat, veg, craters, known_done, pending_impacts, impacts_total, events, stats, books, area_new, area_sub, volc_total, impact_energy,
    super_state, super_avg, last_reorg,
} leave { g, cg, c2f, gather, blend, ways, edges, d, feet, dug, toll, prof, #[cfg(test)] planted });

pub const PROF: [&str; 10] =
    ["forces", "remap", "boundary", "mantle", "magma", "isostasy", "climate", "surface", "apply", "reorg"];

impl Sim {
    pub fn new(p: Params) -> Sim {
        let g = Arc::new(Grid::new(p.level.clamp(4, 8)));
        Sim::with_grid(p, g)
    }
    pub fn with_grid(p: Params, g: Arc<Grid>) -> Sim {
        let cg = Arc::new(Grid::new(4));
        let c2f = Arc::new(g.pos.par_iter().map(|&x| cg.bary(x)).collect::<Vec<_>>());
        let blend = Arc::new(g.pos.par_iter().map(|&x| cg.blend(x)).collect::<Vec<_>>());
        let n = g.n;
        let mut rng = Rng::new(p.seed);
        let t = p.t_start;
        let mantle = Mantle::new(&cg, &p, &mut rng);
        let clim = Climate::new(t);
        let ways = Arc::new(waves::Ways::new(&g));
        let mut s = Sim {
            gather: Arc::new(shine::Gather::new(cg.n, &c2f)), c2f, blend, ways, t: t as f64, dt: 1.0, steps: 0,
            feet: vec![], dug: vec![], toll: vec![], soft_sand: 0.0, plates: vec![], next_id: 0, polarity: HashMap::new(), over: vec![],
            own: vec![0; n], col: vec![Col::default(); n], z: vec![0.0; n], btype: vec![0; n],
            conv: vec![0.0; n], overriding: vec![false; n], vel: vec![V3::ZERO; n],
            d: vec![Delta::default(); n], fcell: vec![V3::ZERO; n], drag: vec![0.0; n],
            mantle, clim, sea_level: 0.0, water: OCEAN_KM3 * p.water0 as f64, deep_water: OCEAN_KM3 * DEEP_WATER0, from_space: 0.0, to_space: 0.0,
            temp: vec![15.0; n], precip: vec![0.5; n], evap: vec![0.5; n], lake_evap: vec![0.0; n], spare: vec![0.0; n], damp: vec![0.7; n], banks: vec![0.0; n], plain: vec![0.0; n], rain_closure: 1.0,
            seasons: std::array::from_fn(|_| Season { vapour: vec![0.02; n], ..Default::default() }), swing: vec![0.0; n], air: heat::Warmth::new(&cg), edges: Arc::new(heat::Edges::new(&cg)), press: Default::default(), cg, warmth: vec![0.0; n], #[cfg(test)] planted: None, snow: vec![0.0; n], melt: vec![0.0; n], ice_gain: 0.0, ice_melt: 0.0, calved: 0.0, wind: vec![V3::ZERO; n], cover: vec![Cover::default(); n], felled: vec![],
            life_stage: life::STAGES.iter().filter(|s| s.0 < p.t_start).count(), ice: vec![0.0; n],
            discharge: vec![0.0; n], lake: vec![0.0; n], gorge: vec![0.0; n], valley: vec![Valley::default(); n], fjord: vec![0.0; n], swamp: vec![0.0; n], delta: vec![0.0; n], coal: 0.0, sand_flux: 0.0, ice_wear: 0.0, ice_age: vec![0.0; n], ages: Default::default(), blur: vec![0.0; n], lake_water: 0.0, plant_water: 0.0, soil_water: 0.0, sea: vec![true; n], shelter: vec![0.0; n], summer_flow: vec![0.5; n], runoff: 0.0, sed_flux: 0.0, sol_flux: 0.0, inland: 0.0, flow: vec![6; n], erosion: vec![0.0; n], heat: vec![0.0; n], veg: vec![0.0; n],
            craters: vec![], known_done: 0, pending_impacts: vec![], impacts_total: 0,
            events: vec![], stats: vec![], books: Books::default(),
            area_new: 0.0, area_sub: 0.0, volc_total: 0.0, impact_energy: 0.0, super_state: false, super_avg: 0.0,
            last_reorg: t as f64, prof: [0.0; 10], rng, p, g,
        };
        s.init_world();
        s
    }

    /// A planet read from a file, with what the file leaves out worked out anew. `None` if its parts do not fit together.
    pub(crate) fn restored(mut self) -> Option<Sim> {
        let n = self.g.n;
        for p in &mut self.plates {
            p.idx = vec![NONE; n];
            for (s, &l) in p.loc.iter().enumerate() {
                *p.idx.get_mut(l as usize)? = s as u32;
            }
        }
        let whole = self.plates.iter().all(|p| p.loc.len() == p.cols.len()) && self.own.iter().all(|&k| (k as usize) < self.plates.len());
        let sizes = [self.own.len(), self.col.len(), self.z.len(), self.temp.len(), self.sea.len(), self.flow.len()];
        if !whole || sizes.iter().any(|&l| l != n) {
            return None;
        }
        self.refresh_feet();
        Some(self)
    }

    /// Hadean starting point: a mostly mafic lid with scattered felsic nuclei, broken into plates.
    fn init_world(&mut self) {
        let g = self.g.clone();
        let t = self.t as f32;
        let ns = self.p.seed as u32 ^ 0x51ab;
        let mut noise: Vec<f32> = g.pos.par_iter().map(|&x| fbm(x * 2.6, ns, 5)).collect();
        let mut sorted = noise.clone();
        sorted.sort_by(f32::total_cmp);
        let h0 = 26.0f32;
        let frac = (self.p.crust0 as f64 * CRUST_KM3 / (510.0e6 * h0 as f64)) as f32;
        let thr = sorted[((1.0 - frac.clamp(0.0, 0.8)) * (g.n - 1) as f32) as usize];
        noise.iter_mut().for_each(|v| *v -= thr);
        let ho = crust::oceanic_thickness(self.mantle.tp);
        // Plate seeds: noisy Voronoi regions.
        let np = 14;
        let seeds: Vec<V3> = (0..np).map(|_| self.rng.dir()).collect();
        self.plates = (0..np).map(|_| self.new_plate()).collect();
        for i in 0..g.n {
            let x = g.pos[i];
            let q = (x + v3(fbm(x * 3.0, 11, 3), fbm(x * 3.0, 12, 3), fbm(x * 3.0, 13, 3)) * 0.35).norm();
            let k = (0..np).max_by(|&a, &b| seeds[a].dot(q).total_cmp(&seeds[b].dot(q))).unwrap();
            let felsic = noise[i] > 0.0;
            let age = 10.0 + 70.0 * sat(0.5 + fbm(x * 1.7, 77, 3));
            let c = Col {
                hc: if felsic { h0 + 6.0 * sat(noise[i] * 4.0) } else { 0.0 },
                ho: if felsic { 6.0 } else { ho },
                lith: if felsic { 110.0 } else { 10.0 * age.sqrt() },
                depl: if felsic { 0.5 } else { 0.0 },
                t_sea: t - age,
                t_crust: t - 100.0,
                t_therm: t - 50.0,
                ..Default::default()
            };
            self.plates[k].insert(i as u32, c);
            self.own[i] = k as u16;
            self.col[i] = c;
        }
        self.sway_all(f32::MAX);
        self.open_books();
        self.rebuild_polarity();
        self.refresh_feet();
        self.start_trenches();
        self.isostasy();
    }

    /// Plates with sea floor of all ages have been moving, so their trenches are at work: wherever the first push closes two plates,
    /// a slab of full length hangs. Without slabs hardly anything pulls, and faults that hold would lock all plates into one.
    fn start_trenches(&mut self) {
        let g = self.g.clone();
        let np = self.plates.len();
        self.forces();
        for i in 0..g.n {
            let sinks = g.nb(i).iter().zip(&g.dir[i]).any(|(&j, &d)| {
                let j = j as usize;
                let (a, b) = (self.own[i] as usize, self.own[j] as usize);
                a != b && !self.col[j].cont() && Sim::beats(&self.over, np, a, &self.col[i], b, &self.col[j]) && (self.vel[i] - self.vel[j]).dot(d) > 0.0
            });
            if sinks {
                self.col[i].slab = 660.0;
                let k = self.plates[self.own[i] as usize].idx[i] as usize;
                self.plates[self.own[i] as usize].cols[k].slab = 660.0;
            }
        }
    }
    fn new_plate(&mut self) -> Plate {
        self.next_id += 1;
        Plate::new(self.next_id, self.g.n, self.t as f32)
    }
    pub(crate) fn log(&mut self, kind: EventKind, text: String, pos: Option<V3>) {
        self.events.push(Event { t: self.t as f32, kind, text, after: String::new(), pos });
    }
    /// Total felsic crust, km^3.
    pub fn crust_volume(&self) -> f64 {
        let g = &*self.g;
        self.plates
            .par_iter()
            .map(|p| p.loc.iter().zip(&p.cols).map(|(&l, c)| (c.hc * g.area[l as usize]) as f64).sum::<f64>())
            .collect::<Vec<_>>()
            .iter()
            .sum()
    }

    /// Advance the planet by one adaptive step.
    pub fn step(&mut self) {
        let mut clock = std::time::Instant::now();
        let mut lap = |s: &mut Sim, k: usize| {
            s.prof[k] += clock.elapsed().as_secs_f64();
            clock = std::time::Instant::now();
        };
        if self.due_finer() {
            self.refine();
        }
        self.impact_energy = 0.0;
        self.forces();
        let vmax = self.vel.par_iter().map(|v| v.dot(*v)).reduce(|| 0.0, f32::max).sqrt();
        let most = self.p.dt_max * if self.finer() { 0.5 } else { 1.0 };
        self.dt = most.min(0.6 * self.g.dx / vmax.max(1.0)).max(0.02);
        self.t += self.dt as f64;
        lap(self, 0);
        self.remap();
        self.enter(None);
        lap(self, 1);
        self.boundaries();
        lap(self, 2);
        self.mantle_step();
        lap(self, 3);
        self.magmatism();
        self.hot_ground();
        self.enter(None);
        self.crust_flow();
        self.enter(None);
        lap(self, 4);
        self.isostasy();
        lap(self, 5);
        let lie = self.lie();
        let ((), ways) = rayon::join(|| self.climate_step(), || lie.ways());
        lap(self, 6);
        let moved = self.wear(&lie, ways);
        self.enter(Some(moved));
        lap(self, 7);
        self.impacts();
        self.enter(None);
        self.apply();
        lap(self, 8);
        if self.t - self.last_reorg >= reorg::REORG {
            self.last_reorg = self.t;
            self.reorganise();
        }
        lap(self, 9);
        // Only now, since halving the cells leaves rock for the next step to put back.
        self.d.par_iter_mut().for_each(|d| *d = Delta::default());
        self.steps += 1;
        self.record();
    }

    fn record(&mut self) {
        let g = &*self.g;
        #[derive(Default, Clone, Copy)]
        struct A {
            cont: f64, land: f64, ice: f64, v2: f64, floor: f64, age: f64, ero: f64, hl: f64, dep: f64, rain: f64, wood: f64, green: f64, wet: f64, lake: f64,
        }
        let (col, z, sl, t) = (&self.col, &self.z, self.sea_level, self.t as f32);
        let a = (0..g.n)
            .into_par_iter()
            .fold_chunks(PORTION, A::default, |mut a, i| {
                let w = g.area[i] as f64;
                if col[i].cont() {
                    a.cont += w;
                    a.wet += if self.sea[i] { w } else { 0.0 };
                    a.lake += if !self.sea[i] && self.lake[i] > 0.002 { w } else { 0.0 };
                } else if col[i].sea_floor() {
                    a.floor += w;
                    a.age += w * (t - col[i].t_sea) as f64;
                }
                if !self.sea[i] {
                    a.land += w;
                    a.hl += w * (z[i] - sl) as f64;
                    a.ero += w * self.erosion[i] as f64;
                    a.rain += w * self.precip[i] as f64;
                    a.wood += w * self.cover[i].wood as f64;
                    a.green += w * self.veg[i] as f64;
                } else {
                    a.dep += w * (sl - z[i]) as f64;
                }
                if self.ice[i] > 0.05 {
                    a.ice += w;
                }
                a.v2 += w * (self.vel[i].dot(self.vel[i]) as f64);
                a
            })
            .collect::<Vec<_>>()
            .into_iter()
            .fold(A::default(), |a, b| A {
                cont: a.cont + b.cont, land: a.land + b.land, ice: a.ice + b.ice, v2: a.v2 + b.v2,
                floor: a.floor + b.floor, age: a.age + b.age, ero: a.ero + b.ero, hl: a.hl + b.hl, dep: a.dep + b.dep, rain: a.rain + b.rain, wood: a.wood + b.wood, green: a.green + b.green, wet: a.wet + b.wet, lake: a.lake + b.lake,
            });
        let tot = 510.06e6f64;
        let hc: Vec<f32> = col.iter().map(|c| c.hc).collect();
        let sup = largest_continent(g, &hc);
        let st = Stat {
            t,
            tp: self.mantle.tp,
            q_total: self.mantle.q_total,
            made: 20.0 * mantle::radiogenic(t) * self.p.radiogenic,
            q_core: self.mantle.q_core,
            plates: self.plates.len() as f32,
            v_rms: (a.v2 / tot).sqrt() as f32,
            cont_area: (a.cont / tot) as f32,
            crust_vol: (self.books.due[books::FELSIC] / RHO[books::FELSIC] / CRUST_KM3) as f32,
            land: (a.land / tot) as f32,
            sea_level: sl,
            water: (self.water / OCEAN_KM3) as f32,
            from_space: (self.from_space / OCEAN_KM3 * 100.0) as f32,
            to_space: (self.to_space / OCEAN_KM3 * 100.0) as f32,
            temp: self.clim.gmst + self.clim.local,
            co2: self.clim.co2,
            o2: self.clim.log_o2,
            fossil: (self.clim.fossil * 12e-9) as f32,
            net_burial: self.clim.net_burial,
            ice: (a.ice / tot) as f32,
            seafloor_age: (a.age / a.floor.max(1.0)) as f32,
            ridge_rate: self.area_new / self.dt / 1e6,
            subduct_rate: self.area_sub / self.dt / 1e6,
            volcanism: self.volc_total / self.dt / 1e6,
            erosion: (a.ero / a.land.max(1.0)) as f32 * 1000.0,
            supercont: sup,
            impact_energy: self.impact_energy,
            land_elev: (a.hl / a.land.max(1.0)) as f32 * 1000.0,
            ocean_depth: (a.dep / (tot - a.land).max(1.0)) as f32 * 1000.0,
            rain: (a.rain / a.land.max(1.0)) as f32,
            forest: (a.wood / a.land.max(1.0)) as f32,
            green: (a.green / a.land.max(1.0)) as f32,
            runoff: self.runoff / 1000.0,
            ice_gain: self.ice_gain / 1000.0,
            calved: self.calved / 1000.0,
            sed_flux: self.sed_flux,
            sol_flux: self.sol_flux,
            inland: (self.inland / a.land.max(1.0)) as f32,
            flooded: (a.wet / a.cont.max(1.0)) as f32,
            lakes: (a.lake / a.cont.max(1.0)) as f32,
        };
        self.super_avg += (sup - self.super_avg) * (1.0 - (-self.dt / 20.0).exp());
        let sup = self.super_avg;
        let phan = a.cont / tot > 0.1;
        if phan && !self.super_state && sup > 0.75 {
            self.super_state = true;
            self.log(EventKind::Supercontinent, format!("Supercontinent assembled ({:.0}% of continental crust)", sup * 100.0), None);
        } else if self.super_state && sup < 0.5 {
            self.super_state = false;
            self.log(EventKind::Supercontinent, "Supercontinent broken apart".into(), None);
        }
        self.stats.push(st);
    }

}

/// A whole number that sorts as `x` does by `f32::total_cmp`.
#[inline(always)]
pub(crate) fn rising(x: f32) -> u32 {
    let b = x.to_bits() as i32;
    (b ^ (((b >> 31) as u32) >> 1) as i32) as u32 ^ 1 << 31
}

/// Cosines for the middles of N equal parts of the half-year from the warmest time to the coldest.
pub(crate) fn half_year<const N: usize>() -> [f32; N] {
    std::array::from_fn(|k| ((k as f32 + 0.5) * std::f32::consts::PI / N as f32).cos())
}

/// Share of continental crust in the largest landmass. Masses joined only by
/// necks narrower than ~500 km (like North America and Asia at the Bering shelf) count apart.
pub(crate) fn largest_continent(g: &Grid, hc: &[f32]) -> f32 {
    let mut core: Vec<bool> = hc.iter().map(|&h| h > 22.0).collect();
    for _ in 0..(250.0 / g.dx).round().max(1.0) as usize {
        core = (0..g.n).into_par_iter().map(|i| core[i] && g.nb(i).iter().all(|&j| core[j as usize])).collect();
    }
    let (mut best, mut all) = (0.0f32, 0.0f32);
    let mut stack = vec![];
    for s in 0..g.n {
        let mut a = 0.0;
        if std::mem::take(&mut core[s]) {
            stack.push(s);
        }
        while let Some(i) = stack.pop() {
            a += g.area[i];
            for &j in g.nb(i) {
                if std::mem::take(&mut core[j as usize]) {
                    stack.push(j as usize);
                }
            }
        }
        all += a;
        best = best.max(a);
    }
    best / all.max(1e6)
}
