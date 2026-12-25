//! Map layers: what each shows, its scale, and its colours.
use crate::biome::{Biome, Site};
use crate::history::{Frame, F};

/// Colour stops from low to high, sRGB. Magnitudes use one hue rising in lightness; signed
/// quantities use blue and red around a neutral grey.
pub type Ramp = &'static [[u8; 3]];
const BLUE: Ramp = &[[18, 24, 38], [14, 61, 126], [35, 112, 205], [106, 171, 241], [214, 233, 253]];
const ORANGE: Ramp = &[[30, 20, 18], [110, 44, 14], [206, 86, 26], [244, 150, 92], [253, 226, 207]];
const AQUA: Ramp = &[[14, 28, 30], [4, 78, 70], [0, 140, 116], [70, 196, 170], [208, 244, 234]];
const GREEN: Ramp = &[[24, 26, 20], [14, 74, 24], [10, 134, 36], [96, 190, 100], [212, 242, 208]];
const VIOLET: Ramp = &[[26, 22, 40], [66, 46, 140], [106, 76, 226], [160, 142, 244], [226, 220, 252]];
const MAGENTA: Ramp = &[[34, 18, 28], [116, 26, 68], [206, 56, 120], [240, 134, 176], [252, 222, 234]];
const BLUE_RED: Ramp = &[[132, 185, 243], [35, 112, 205], [56, 56, 56], [212, 62, 62], [248, 170, 164]];
const TERRAIN: Ramp = &[
    [6, 14, 44], [12, 38, 92], [24, 74, 142], [58, 124, 184], [146, 200, 220],
    [76, 122, 74], [148, 158, 92], [176, 138, 88], [150, 112, 92], [244, 244, 246],
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Shaded in the renderer from several fields at once.
    Natural,
    Plates,
    Scalar,
    /// The two views of the finished planet, drawn from `atlas.rs`.
    Satellite,
    Fantasy,
    /// One colour for each kind of country.
    Biome,
}

pub struct Layer {
    pub name: &'static str,
    pub group: &'static str,
    pub unit: &'static str,
    pub about: &'static str,
    pub lo: f32,
    pub hi: f32,
    pub log: bool,
    pub ramp: Ramp,
    pub kind: Kind,
    /// NaN means "does not apply here" and is drawn as neutral grey.
    pub get: fn(&Frame, usize) -> f32,
}

macro_rules! layer {
    ($g:expr, $n:expr, $u:expr, $lo:expr, $hi:expr, $log:expr, $r:expr, $f:expr, $a:expr) => {
        Layer { name: $n, group: $g, unit: $u, about: $a, lo: $lo, hi: $hi, log: $log, ramp: $r, kind: Kind::Scalar, get: $f }
    };
}
const S: &str = "Surface";
const C: &str = "Crust";
const D: &str = "Interior";

/// Group of the views that are drawn in more detail than the simulation has.
pub const FINISHED: &str = "In detail";

pub static LAYERS: &[Layer] = &[
    Layer { name: "Natural", group: S, unit: "", about: "Approximate true colour: ocean depth, bare rock, plants, ice and lava. Coasts and lakes are those that lasted over the last 8 to 15 million years.", lo: 0.0, hi: 1.0, log: false, ramp: BLUE, kind: Kind::Natural, get: |f, i| f.get(F::Z, i) },
    layer!(S, "Elevation", "km", -7.0, 7.0, false, TERRAIN, |f, i| f.get(F::Z, i), "Height above sea level, from the weight of the crust and lithosphere, mantle currents and erosion."),
    layer!(S, "Temperature", "\u{b0}C", -40.0, 40.0, false, BLUE_RED, |f, i| f.get(F::Temp, i), "Annual mean surface temperature from the energy-balance model."),
    layer!(S, "Warmer or colder than its latitude", "\u{b0}C", -12.0, 12.0, false, BLUE_RED, |f, i| f.get(F::Warmth, i), "Yearly mean at sea level, compared with the mean of the same latitude. Winds bring warmth from the sea and take cold off the ice; clouds, snow, forests and dry ground add their part."),
    layer!(S, "Precipitation", "m/yr", 0.0, 3.0, false, BLUE, |f, i| f.get(F::Precip, i), "Rain and snow. Winds carry vapour from sea and land until rising or cooling air drops it."),
    layer!(S, "Humidity", "%", 20.0, 100.0, false, BLUE, |f, i| f.get(F::Damp, i) * 100.0, "Vapour in the air as a share of what it could hold. Dry air and wind draw more water from plants."),
    layer!(S, "Cloud over land", "%", 0.0, 100.0, false, BLUE, |f, i| if f.land(i) { crate::planet::cloud(f.get(F::Damp, i)) * 100.0 } else { f32::NAN }, "From the humidity of the air, which plants raise by evaporating water. Clouds send sunlight back and, less strongly, keep heat in."),
    layer!(S, "Evaporation", "m/yr", 0.0, 2.0, false, AQUA, |f, i| f.get(F::Evap, i), "Water returned to the air by sea, soil, plants and lakes. It feeds the rain downwind."),
    layer!(S, "Snowfall", "m/yr", 0.0, 1.0, false, BLUE, |f, i| f.get(F::Snow, i), "Snow, as water. Where it outlasts the summer it turns to ice."),
    layer!(S, "Glacier melt", "m/yr", 0.0, 4.0, false, AQUA, |f, i| if f.land(i) { f.get(F::Melt, i) } else { f32::NAN }, "Meltwater from ice that flowed in from colder ground. It feeds rivers and lakes."),
    layer!(S, "Wind speed", "m/s", 0.0, 9.0, false, VIOLET, |f, i| f.get(F::WindE, i).hypot(f.get(F::WindN, i)), "Yearly mean of the prevailing wind: trade winds, westerlies, polar easterlies and monsoons."),
    layer!(S, "River discharge", "km\u{b3}/yr", 1.0, 5000.0, true, BLUE, |f, i| if f.land(i) { 10f32.powf(f.get(F::River, i)) - 1.0 } else { f32::NAN }, "Runoff gathered downstream through each river basin."),
    layer!(S, "River seasonality", "%", 50.0, 100.0, false, AQUA, |f, i| if f.land(i) { f.get(F::Peak, i) * 100.0 } else { f32::NAN }, "Share of the yearly flow that comes in the wetter half-year, from monsoon rain or melting snow. Rivers that flood cut faster than steady ones."),
    layer!(S, "Valleys and canyons", "m", 10.0, 5000.0, true, ORANGE, |f, i| if f.land(i) { f.get(F::Valley, i) * 1000.0 } else { f32::NAN }, "Depth of the main valley in each cell, from rim to river. Rivers cut down faster than the land around them wears away, most of all where it rises. Click a place for the width."),
    layer!(S, "Dug by ice", "m", 10.0, 2000.0, true, VIOLET, |f, i| if f.land(i) { f.get(F::Dug, i).max(f.get(F::Fjord, i)) * 1000.0 } else { f32::NAN }, "Troughs that glaciers have dug below the level of any river, now or in recent ice ages. The sea fills them as fjords, or fresh water as deep lakes, until mud does."),
    layer!(S, "River deltas", "%", 1.0, 100.0, true, AQUA, |f, i| if f.get(F::Delta, i) > 1e-3 { f.get(F::Delta, i) * 100.0 } else { f32::NAN }, "Share of each place under river deltas. Much mud and a flat, calm sea floor make large ones."),
    layer!(S, "Swamps", "%", 0.0, 50.0, false, GREEN, |f, i| if f.land(i) { f.get(F::Swamp, i) * 100.0 } else { f32::NAN }, "Share of the ground that stays wet: flat land with more rain than it can drain, and deltas. Where it sinks, buried peat turns to coal."),
    layer!(S, "Lake depth", "m", 1.0, 2000.0, true, BLUE, |f, i| if f.land(i) && f.get(F::Lake, i) > 1e-3 { f.get(F::Lake, i) * 1000.0 } else { f32::NAN }, "Hollows filled by rivers. In dry climates evaporation keeps a lake below its outlet, and salt and mud stay behind."),
    layer!(S, "Erosion and deposition", "m/Myr", -200.0, 200.0, false, BLUE_RED, |f, i| f.get(F::Erosion, i), "Red is being worn down, blue is receiving sediment."),
    layer!(S, "Ice thickness", "km", 0.0, 3.5, false, BLUE, |f, i| f.get(F::Ice, i), "Ice sheets and glaciers, which flow from where snow outlasts summer to where they melt or meet the sea, and thin sea ice."),
    layer!(S, "Vegetation", "cover", 0.0, 1.0, false, GREEN, |f, i| if f.land(i) { f.get(F::Veg, i) } else { f32::NAN }, "Mosses from ~470 Ma, then shallow-rooted plants, forests and grasses. They follow warmth, rain and its season, dry air and wind, and river water."),
    layer!(S, "Forest", "cover", 0.0, 1.0, false, GREEN, |f, i| if f.land(i) { f.get(F::Wood, i) } else { f32::NAN }, "Trees, from ~390 Ma. Deep roots hold soil, split rock and pump water back into the air."),
    Layer { name: "Biomes", group: S, unit: "", about: "What kind of country each place is: some 70 sorts, from rainforest to polar desert, told apart by warmth, seasons, rain, plants, ground and water. The satellite view and the fantasy map take their colours and trees from the same rules.", lo: 0.0, hi: 255.0, log: false, ramp: BLUE, kind: Kind::Biome, get: |f, i| Site::of(f, i).biome() as u8 as f32 },
    layer!(C, "Crustal thickness", "km", 0.0, 70.0, false, AQUA, |f, i| f.get(F::Hc, i) + f.get(F::Ho, i) + f.get(F::Sed, i), "Total thickness of felsic crust, basalt and sediment."),
    layer!(C, "Seafloor age", "Myr", 0.0, 200.0, false, BLUE, |f, i| if f.sea_floor(i) { f.t - f.get(F::TSea, i) } else { f32::NAN }, "Time since the ocean floor formed at a ridge. The stretched, drowned rims of continents are no ocean floor and stay blank."),
    layer!(C, "Continental crust age", "Myr", 0.0, 4000.0, false, VIOLET, |f, i| if f.cont(i) { f.t - f.get(F::TCrust, i) } else { f32::NAN }, "Mean time since the crust was extracted from the mantle."),
    layer!(C, "Time since last orogeny", "Myr", 0.0, 2000.0, false, VIOLET, |f, i| if f.cont(i) { f.t - f.get(F::TTherm, i) } else { f32::NAN }, "Time since mountain building, magmatism or impact last reheated the crust. Old areas are cratons."),
    layer!(C, "Sediment thickness", "km", 0.0, 8.0, false, ORANGE, |f, i| f.get(F::Sed, i), "Sediment on land and seafloor."),
    layer!(C, "Sand in the sediment", "%", 0.0, 60.0, false, ORANGE, |f, i| if f.get(F::Sed, i) > 0.05 { f.get(F::Sand, i) * 100.0 } else { f32::NAN }, "Sand settles first, so rivers leave it on land and near the coast while mud goes on to the deep sea. Sandy ground dries out sooner."),
    layer!(C, "Basaltic crust", "km", 0.0, 35.0, false, MAGENTA, |f, i| f.get(F::Ho, i), "Ocean crust, plateaus, flood basalts and underplated melt."),
    layer!(C, "Active deformation", "relative", 0.0, 1.0, false, ORANGE, |f, i| f.get(F::Strain, i), "Recent shortening, fading over ~25 Myr."),
    layer!(C, "Inherited weakness", "relative", 0.0, 1.0, false, MAGENTA, |f, i| f.get(F::Weak, i), "Old sutures, rifts and plume scars, where plates break first."),
    layer!(C, "Impact damage", "relative", 0.0, 1.0, false, MAGENTA, |f, i| f.get(F::Imp, i), "Crust disturbed by asteroid impacts."),
    Layer { name: "Plates", group: D, unit: "", about: "Rigid plates. Lighter areas carry continental crust. Colours only separate neighbours.", lo: 0.0, hi: 1.0, log: false, ramp: BLUE, kind: Kind::Plates, get: |f, i| f.plate[i] as f32 },
    layer!(D, "Plate speed", "mm/yr", 0.0, 120.0, false, AQUA, |f, i| f.vel(i).len(), "Speed relative to the deep mantle."),
    layer!(D, "Lithosphere thickness", "km", 0.0, 220.0, false, VIOLET, |f, i| f.get(F::Lith, i), "Rigid outer shell. Thick, buoyant roots mark cratons."),
    layer!(D, "Heat flow", "mW/m\u{b2}", 30.0, 400.0, true, ORANGE, |f, i| f.get(F::Heat, i), "Heat escaping through the surface."),
    layer!(D, "Volcanism", "km/Myr", 0.02, 10.0, true, ORANGE, |f, i| f.get(F::Volc, i), "Magma added by arcs, plumes, ridges and basin melting."),
    layer!(D, "Upper mantle temperature", "K", -250.0, 250.0, false, BLUE_RED, |f, i| f.get(F::Up, i), "Anomaly above 660 km: slabs are cold, insulated regions and plumes hot."),
    layer!(D, "Lower mantle temperature", "K", -250.0, 250.0, false, BLUE_RED, |f, i| f.get(F::Lo, i), "Anomaly below 660 km: old slabs and the hot piles that feed plumes."),
    Layer { name: "Satellite view", group: FINISHED, unit: "", about: "The planet as a camera in orbit would see it, in some 60 times the detail of the grid. Height, climate, plants and rivers come from the simulation. What lies between its cells is made up to fit: fractal coasts, and valleys dug by water that runs over the land.", lo: 0.0, hi: 1.0, log: false, ramp: BLUE, kind: Kind::Satellite, get: |f, i| f.get(F::Z, i) },
    Layer { name: "Fantasy map", group: FINISHED, unit: "", about: "The planet drawn in ink and watercolour on old paper. Mountains, forests, dunes, marshes and rivers stand where the simulation has them. Zoom in and more of them appear. The ships and sea serpents are made up.", lo: 0.0, hi: 1.0, log: false, ramp: BLUE, kind: Kind::Fantasy, get: |f, i| f.get(F::Z, i) },
];

impl Layer {
    /// One of the two views in more detail than the simulation has.
    pub fn finished(&self) -> bool {
        matches!(self.kind, Kind::Satellite | Kind::Fantasy)
    }
    /// Position of a value on the colour scale, 0..1.
    pub fn norm(&self, v: f32) -> f32 {
        let x = if self.log { (v.max(self.lo) / self.lo).ln() / (self.hi / self.lo).ln() } else { (v - self.lo) / (self.hi - self.lo) };
        x.clamp(0.0, 1.0)
    }
    /// Inverse of `norm`.
    pub fn at(&self, x: f32) -> f32 {
        if self.log { self.lo * (self.hi / self.lo).powf(x) } else { self.lo + (self.hi - self.lo) * x }
    }
    pub fn color(&self, x: f32) -> [f32; 3] {
        if self.kind == Kind::Biome {
            return Biome::of((x * 255.0).round() as u8).info().color.map(|c| c as f32 / 255.0);
        }
        let n = self.ramp.len() - 1;
        let p = x.clamp(0.0, 1.0) * n as f32;
        let k = (p as usize).min(n - 1);
        let f = p - k as f32;
        // Keep the coast crisp on the terrain scale.
        let f = if self.ramp.len() == 10 && k == 4 { f.round() } else { f };
        std::array::from_fn(|c| {
            let (a, b) = (self.ramp[k][c] as f32, self.ramp[k + 1][c] as f32);
            (a + (b - a) * f) / 255.0
        })
    }
}
pub const PLATE_COLORS: usize = 16;
/// Muted fills that keep neighbouring plates apart.
pub fn plate_color(slot: usize) -> [f32; 3] {
    const P: [[u8; 3]; PLATE_COLORS] = [
        [64, 92, 138], [138, 92, 62], [58, 122, 112], [134, 114, 58], [128, 72, 100], [70, 116, 74],
        [104, 92, 154], [142, 82, 80], [72, 112, 144], [112, 120, 70], [118, 80, 130], [90, 104, 116],
        [44, 98, 98], [150, 108, 86], [86, 80, 116], [104, 104, 92],
    ];
    P[slot % PLATE_COLORS].map(|c| c as f32 / 255.0)
}
