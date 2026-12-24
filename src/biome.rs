//! Biomes: what kind of country a place is, worked out from its climate, its seasons, what grows there, and its ground and water.
//!
//! The same rules sort the cells of the simulation for the map layer and every pixel of the finished planet for the satellite view and the
//! fantasy map, so all three agree. Plants are never guessed from the climate: how much forest and green there is comes from the simulation, and
//! the rules only name it. The limits follow Koppen's climates (tropical: every month above 18 C; no trees: no month above 10 C) and
//! the ecoregions of Olson et al. (2001), as remembered, and were checked against real places in the tests.
use crate::history::{Frame, F};
use rayon::prelude::*;

pub struct Info {
    pub name: &'static str,
    pub group: &'static str,
    pub about: &'static str,
    /// On the map of biomes.
    pub color: [u8; 3],
    /// Its plants, or its water, from orbit in the growing season.
    pub canopy: [u8; 3],
    /// Watercolour on the fantasy map.
    pub wash: [u8; 3],
}
const fn rgb(x: u32) -> [u8; 3] {
    [(x >> 16) as u8, (x >> 8) as u8, x as u8]
}
macro_rules! biomes {
    ($($group:literal { $($id:ident $name:literal $color:literal $canopy:literal $wash:literal $about:literal)* })*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        #[repr(u8)]
        pub enum Biome { $($($id,)*)* }
        /// In the order of `Biome`.
        pub static BIOMES: &[Info] = &[$($(Info { name: $name, group: $group, about: $about, color: rgb($color), canopy: rgb($canopy), wash: rgb($wash) },)*)*];
        impl Biome {
            pub const ALL: &'static [Biome] = &[$($(Biome::$id,)*)*];
        }
    };
}
biomes! {
    "Forests" {
        Rainforest "Tropical rainforest" 0x0b5d2a 0x1d3f16 0x7fa35c "Hot and wet all year. The densest forest there is."
        MonsoonForest "Monsoon forest" 0x2f7d32 0x2f4a1c 0x93ae62 "Hot, with one very wet season and one dry one, when many trees drop their leaves."
        DryForest "Tropical dry forest" 0x7c9a3c 0x4b5628 0xb4b56c "Hot, with a long dry season that leaves the trees bare."
        CloudForest "Cloud forest" 0x1f7a68 0x264a26 0x84ad84 "Mountains near the equator, wrapped in cloud. Mosses and tree ferns."
        Laurel "Evergreen subtropical forest" 0x3f8f4f 0x2f4a22 0x92b26c "Mild winters and rain all year: laurels, evergreen oaks and tall ferns."
        WinterRainWood "Mediterranean woodland" 0x8f9f4a 0x56592f 0xb9b878 "Wet winters and dry summers: open woods of tough-leaved trees."
        CoolRainforest "Temperate rainforest" 0x14695c 0x22402a 0x7ba585 "Cool and wet, close to the sea. Giant conifers hung with moss."
        Broadleaf "Broadleaf forest" 0x5aa845 0x3e5626 0xa3bb68 "Warm summers and cold winters: oaks, beeches and maples that shed their leaves."
        Mixed "Mixed forest" 0x4d8f5a 0x34492a 0x95b074 "Where broadleaf trees and conifers meet."
        DryPine "Dry pine woodland" 0x7f8f55 0x4a5034 0xaeb181 "Too dry for closed forest: pines and junipers with grass between them."
        MountainForest "Mountain conifer forest" 0x2f6b57 0x2b4029 0x86a382 "Firs, spruces and pines on high slopes."
        DarkTaiga "Dark taiga" 0x245a5a 0x2a3b2a 0x7f9c86 "The northern forest of spruce and fir: long winters, short mild summers."
        LightTaiga "Larch taiga" 0x5b8580 0x434c36 0x9db098 "Far from the sea, where winters are too cold for any tree that keeps its needles."
        RiverForest "Riverside forest" 0x2f9f7a 0x34502a 0x8cb573 "A strip of trees along a river through dry country."
        SeedlessForest "Fern and conifer forest" 0x3c7f3a 0x2f4a26 0x8fae66 "A warm forest before there were flowers: tree ferns, cycads, ginkgos and conifers."
    }
    "Grass and scrub" {
        Savanna "Savanna" 0xc9b23f 0x7d7a3c 0xd6c274 "Hot, with a dry season: grass under scattered trees."
        TropicalGrass "Tropical grassland" 0xdcc65a 0x8d8547 0xe0cd80 "Hot and seasonally wet, but with hardly a tree."
        ThornScrub "Thorn scrub" 0xb58f3e 0x857a4c 0xd3b67a "Hot and dry: thorn trees, succulents and bare ground between them."
        WinterRainScrub "Mediterranean scrub" 0xa99b4e 0x6d6a42 0xc7bd84 "Dry summers and mild wet winters: low, leathery, scented bushes."
        Pampas "Subtropical grassland" 0xb9cf62 0x74803c 0xc9cf80 "Mild winters and rain in every season: tall green grass."
        Prairie "Tall-grass prairie" 0xa3c44e 0x757a40 0xc3c97c "Cold winters, and enough rain for grass as high as a horse."
        ForestSteppe "Forest steppe" 0x86ad58 0x5b683a 0xb0bd78 "Groves and meadows, between the forest and the steppe."
        Steppe "Steppe" 0xd0c878 0x8f8a5a 0xd8cf94 "Short grass as far as one can see, too dry for trees."
        ColdSteppe "Cold steppe" 0xb7bd92 0x83835f 0xc8c8a0 "Grass under a hard frost for most of the year."
        SemiDesert "Semi-desert" 0xcfa66a 0x92855c 0xdec394 "Scattered bushes and tufts on bare ground."
        ColdScrub "Sagebrush" 0xb0a27c 0x858062 0xcbbf9c "Dry, with cold winters: grey bushes and little else."
        Heath "Heath and moor" 0x8c7f9a 0x625c43 0xb8a994 "Cool, windy and wet, near the sea: heather, moss and peat."
        FernPrairie "Fern prairie" 0x94b86a 0x67783e 0xb9c67e "Open country before there was grass: ferns, horsetails and low bushes."
        FernSavanna "Fern savanna" 0xb4b355 0x747640 0xc9c078 "Scattered trees over ferns, before there was grass."
    }
    "Cold lands" {
        ForestTundra "Forest tundra" 0x7f9a8c 0x545a42 0xaab59a "The last stunted trees, scattered over moss and lichen."
        ShrubTundra "Shrub tundra" 0x9fa98c 0x6c6a4a 0xbdbf9e "Knee-high willow and birch over ground that never thaws deep down."
        MossTundra "Moss tundra" 0xb3b8a8 0x7a765a 0xc9c9b2 "Moss, lichen and sedge. The warmest month is only just above freezing."
        AlpineMeadow "Alpine meadow" 0x8fc79a 0x6b7a42 0xb5c890 "Above the last trees: short grass and flowers for a few weeks."
        Paramo "Paramo" 0x6fa58a 0x666c44 0xa9ba8c "Wet heights near the equator, with frost every night and spring every day."
        Puna "Highland steppe" 0xc2ad7f 0x8a8058 0xd2bf93 "High, dry and cold all year, in thin air."
        AlpineRock "Alpine rock" 0x8d8583 0x7c7668 0xb9a896 "Bare peaks and scree above the last plants."
        FrostBarrens "Frost barrens" 0xa8a49f 0x7f7a6c 0xc4bcae "Rubble split by frost, too cold for more than a few lichens."
        PolarDesert "Polar desert" 0xc9cdd2 0x8d8980 0xd6d2c6 "Too cold and too dry for plants or for ice."
    }
    "Wetlands" {
        Mangrove "Mangrove" 0x00796b 0x2b4426 0x7ba48a "Trees on stilts in the mud of a warm coast."
        PeatSwamp "Tropical swamp forest" 0x1b5e4a 0x213c1c 0x78a072 "A hot forest that stands in water. Its dead leaves turn to peat, and one day to coal."
        SwampForest "Swamp forest" 0x3b6e63 0x304428 0x86a57f "A temperate forest that stands in water for most of the year."
        FloodedGrass "Flooded grassland" 0x7fb48f 0x55683a 0xadc592 "A hot plain that a river or the rains flood every year."
        Marsh "Marsh" 0x6aa79f 0x55663c 0xa3bf9d "Reeds and open water."
        SaltMarsh "Salt marsh" 0x86b5a8 0x67704a 0xb0c4a6 "Low grass and mud on a cool coast, where the tide comes and goes."
        Bog "Bog" 0x6d7f77 0x554f38 0xa3aa92 "Cold, sour and wet: moss growing on its own peat."
    }
    "Deserts" {
        DuneSea "Dune sea" 0xf2cf7a 0xd6b071 0xf3dca4 "Sand in waves up to hundreds of metres high."
        StonyDesert "Stony desert" 0xdcae72 0xb08d64 0xe9cba0 "Gravel and clay from which the wind has taken the sand."
        RockyDesert "Rocky desert" 0xb9855a 0x97745a 0xd6b08c "Bare rock and steep dry valleys."
        FogDesert "Fog desert" 0xd8c3a5 0xa59880 0xe0cfb4 "Beside a cool sea. It hardly ever rains, but fog drifts in."
        ColdDesert "Cold desert" 0xc7b59a 0x9d8f78 0xd9c9ae "Dry, with bitter winters."
        SaltFlat "Salt flat" 0xf4efe2 0xd9d2c0 0xf2ead8 "The bottom of a basin without an outlet, where all water ends and dries."
        Scorched "Scorched land" 0xa03c28 0x7d5a46 0xcf9474 "Too hot for any plant."
    }
    "Before plants" {
        MossLand "Moss country" 0x86a05a 0x5f6a3a 0xb0b97e "The first plants, finger-high, wherever the ground stays wet."
        MicrobeCrust "Microbe crust" 0x7d6a55 0x6a5f4c 0xbfa988 "Wet ground under a dark skin of microbes. Nothing taller lives on land yet."
        BarePlain "Bare plain" 0xa89a86 0x857b6c 0xd0bda0 "Gravel and mud that no root holds. Rivers wander over it in a hundred channels."
        BareRock "Bare hills" 0x86776a 0x706a62 0xb9a690 "Wet, washed clean and lifeless."
    }
    "Fire and ice" {
        LavaField "Lava field" 0x4a2f33 0x393130 0x9a7f76 "Young lava. Little has had time to grow."
        ImpactScar "Impact scar" 0x7a3b52 0x4b4440 0xa58a82 "Shattered and melted by an asteroid."
        Glacier "Mountain glaciers" 0xbfe0ee 0xdfe8ee 0xe4eef2 "Ice between peaks, flowing down their valleys."
        IceSheet "Ice sheet" 0xeaf6fb 0xeef3f7 0xf0f5f6 "Ice that has buried the land."
    }
    "Seas and lakes" {
        Reef "Reef sea" 0x46d3d0 0x3a96a0 0x9fd0c4 "Warm, clear and shallow. Microbes built the first reefs, sponges and corals the later ones."
        WarmShelf "Warm shallow sea" 0x36a9c4 0x2f7f92 0x9cc5c2 "Sunlit sea floor and seagrass over drowned land."
        CoolShelf "Cool shallow sea" 0x3f86b0 0x26607a 0x98b8bc "Cool, stirred and rich. Kelp grows here since there is kelp."
        PolarShelf "Icy shallow sea" 0x7fa8c4 0x244f66 0x9db6bf "Near freezing, under ice for part of the year."
        MuddySea "River-mouth sea" 0x9a8f62 0x6f7258 0xb0b69c "Brown with the mud of a large river."
        WarmOcean "Tropical ocean" 0x1f5fa8 0x0b2f5c 0x94b9bd "Warm all year, and the source of most rain."
        GyreOcean "Blue desert" 0x1a3f8c 0x08234f 0x93b2ba "The middle of a warm gyre: the clearest and emptiest water there is."
        CoolOcean "Cool ocean" 0x2f5f86 0x0b2b4a 0x92adb4 "Stirred by storms and full of plankton."
        PolarOcean "Polar ocean" 0x4b6f86 0x10293f 0x97abb0 "Cold enough to sink."
        HotOcean "Hot ocean" 0x7a3f8f 0x1f3558 0xa0b0b4 "Too warm for most life that needs oxygen."
        SeaIce "Sea ice" 0xd6eaf4 0xe2eaf0 0xe6eeee "Frozen for most or all of the year."
        Lake "Lake" 0x5fb0e8 0x1c4156 0x9ec2c6 "Fresh water with a river running out of it."
        SaltLake "Salt lake" 0xa9d6cf 0x6f8f8a 0xb5cfc4 "No river leaves it, so salt stays behind."
        FrozenLake "Frozen lake" 0xb8d4e6 0xd8e2ea 0xdfe9ec "Under ice for most of the year."
    }
}
impl Biome {
    /// How much of the ground of a biome is grass, thick forest, sand and ice, for the textures of the fantasy map. The thicker the
    /// forest, the harder it is to cross, and the darker the map shows it.
    pub fn cover(self) -> [f32; 4] {
        use Biome::*;
        match self {
            Rainforest | PeatSwamp | CloudForest | CoolRainforest | Mangrove => [0.0, 1.0, 0.0, 0.0],
            MonsoonForest | SwampForest | DarkTaiga | SeedlessForest => [0.0, 0.8, 0.0, 0.0],
            DryForest | DryPine | WinterRainWood => [0.3, 0.3, 0.0, 0.0],
            ForestSteppe => [0.6, 0.3, 0.0, 0.0],
            b if b.info().group == "Forests" => [0.0, 0.6, 0.0, 0.0],
            TropicalGrass | Pampas | Prairie | Steppe | FernPrairie | AlpineMeadow | FloodedGrass => [1.0, 0.0, 0.0, 0.0],
            Savanna | FernSavanna | ColdSteppe | Puna | MossLand | Paramo => [0.8, 0.0, 0.0, 0.0],
            MossTundra | ShrubTundra | ForestTundra | Heath | SaltMarsh => [0.5, 0.0, 0.0, 0.0],
            DuneSea => [0.0, 0.0, 1.0, 0.0],
            StonyDesert | ColdDesert | FogDesert | RockyDesert => [0.0, 0.0, 0.6, 0.0],
            SemiDesert | ThornScrub | ColdScrub => [0.2, 0.0, 0.35, 0.0],
            IceSheet | Glacier => [0.0, 0.0, 0.0, 1.0],
            _ => [0.0; 4],
        }
    }
    pub fn info(self) -> &'static Info {
        &BIOMES[self as usize]
    }
    pub fn of(id: u8) -> Biome {
        Biome::ALL[(id as usize).min(Biome::ALL.len() - 1)]
    }
    pub fn water(self) -> bool {
        self as u8 >= Biome::Reef as u8
    }
}

/// Everything the rules look at.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub t: f32,
    /// Oxygen in the air, log10 of today's.
    pub o2: f32,
    pub sea: bool,
    /// Height above the sea and how much it varies nearby, km.
    pub high: f32,
    pub rough: f32,
    /// Yearly mean and how far the warmest month lies above it, C.
    pub temp: f32,
    pub swing: f32,
    /// m/yr, and the share of it that falls in the warmer half of the year.
    pub rain: f32,
    pub summer: f32,
    pub damp: f32,
    /// Shares of the ground.
    pub veg: f32,
    pub wood: f32,
    pub swamp: f32,
    pub delta: f32,
    pub banks: f32,
    /// km.
    pub ice: f32,
    pub lake: f32,
    pub sed: f32,
    pub sand: f32,
    /// Nothing flows out of here.
    pub shut: bool,
    /// The sea is close.
    pub coast: bool,
    pub volc: f32,
    pub hit: f32,
}

impl Site {
    /// A cell of the simulation.
    pub fn of(f: &Frame, i: usize) -> Site {
        let g = &f.grid;
        let get = |x: F| f.get(x, i);
        let near = || g.nb(i).iter().map(|&j| j as usize);
        Site {
            t: f.t, o2: f.o2, sea: !f.land(i), high: get(F::Z),
            rough: near().map(|j| (f.get(F::Z, j).max(0.0) - get(F::Z).max(0.0)).abs()).sum::<f32>() / g.nn[i] as f32 + 0.5 * get(F::Valley),
            temp: get(F::Temp), swing: get(F::Swing), rain: get(F::Precip), summer: get(F::Summer), damp: get(F::Damp), veg: get(F::Veg), wood: get(F::Wood),
            swamp: get(F::Swamp), delta: get(F::Delta), banks: get(F::Banks), ice: get(F::Ice), lake: get(F::Lake), sed: get(F::Sed), sand: get(F::Sand),
            shut: (f.marks[i] >> 4) > 5, coast: near().any(|j| !f.land(j)), volc: get(F::Volc), hit: get(F::Imp),
        }
    }
    pub fn biome(&self) -> Biome {
        use Biome::*;
        let (temp, warm, cold) = (self.temp, self.temp + self.swing, self.temp - self.swing);
        if self.sea {
            return self.water(warm, cold);
        }
        if self.ice > 0.05 {
            return if self.rough > 0.45 || self.ice < 0.4 && self.high > 0.8 { Glacier } else { IceSheet };
        }
        if self.lake > 0.004 {
            return if temp < -7.0 { FrozenLake } else if self.shut && self.rain < 0.7 { SaltLake } else { Lake };
        }
        if self.hit > 0.6 {
            return ImpactScar;
        }
        if self.volc > 5.0 && self.wood < 0.6 {
            return LavaField;
        }
        if warm > 52.0 && self.veg < 0.1 {
            return Scorched;
        }
        let deserted = self.veg < 0.12;
        let planted = self.t > -425.0 && self.o2 > -1.4;
        if !planted && !(deserted && (self.rain < 0.25 || warm < 2.0)) {
            // Rain falls, but there is nothing yet to make use of it.
            return if !deserted {
                MossLand
            } else if self.rough > 0.4 {
                BareRock
            } else if self.t > -2800.0 && self.rain > 0.4 && warm > 5.0 {
                MicrobeCrust
            } else {
                BarePlain
            };
        }
        if self.swamp.max(self.delta) > 0.3 && !deserted {
            let forest = self.wood > 0.35;
            return if self.coast && cold > 14.0 && self.wood > 0.15 {
                Mangrove
            } else if temp < 5.0 {
                Bog
            } else if forest {
                if cold > 15.0 { PeatSwamp } else { SwampForest }
            } else if cold > 13.0 {
                FloodedGrass
            } else if self.coast {
                SaltMarsh
            } else {
                Marsh
            };
        }
        if self.wood > 0.4 {
            return self.forest(cold);
        }
        // Short of the warmth that a tree needs.
        if warm < 9.5 {
            let mountain = self.high > 1.3;
            return if deserted {
                if mountain { AlpineRock } else if self.rain < 0.25 { PolarDesert } else { FrostBarrens }
            } else if mountain {
                if self.swing > 5.0 { AlpineMeadow } else if self.damp > 0.62 && self.rain > 0.5 { Paramo } else { Puna }
            } else if self.swing < 6.0 && temp > 4.0 {
                Heath
            } else if warm < 6.5 {
                MossTundra
            } else {
                ShrubTundra
            };
        }
        if deserted {
            return if self.shut && self.rough < 0.12 && self.rain < 0.3 {
                SaltFlat
            } else if self.coast && self.damp > 0.66 && self.rain < 0.25 && temp < 24.0 && temp > 8.0 {
                FogDesert
            } else if self.sand > 0.36 && self.sed > 0.1 && self.rough < 0.35 {
                DuneSea
            } else if temp < 9.0 {
                ColdDesert
            } else if self.rough > 0.4 || self.sed < 0.1 {
                RockyDesert
            } else {
                StonyDesert
            };
        }
        if self.wood > 0.1 && temp < 1.0 {
            return ForestTundra;
        }
        let dry_summers = self.summer < 0.36 && (10.0..21.0).contains(&temp) && self.rain < 1.1;
        if self.veg < 0.38 {
            return if temp < 9.0 { ColdScrub } else if dry_summers { WinterRainScrub } else if cold > 14.0 { ThornScrub } else { SemiDesert };
        }
        if dry_summers {
            return WinterRainScrub;
        }
        if self.high > 2.5 && temp < 11.0 {
            return Puna;
        }
        // Grass spread only some 20 million years ago.
        if self.t < -16.0 {
            return if self.wood > 0.12 && cold > 5.0 { FernSavanna } else { FernPrairie };
        }
        if cold > 13.0 {
            // The simulation counts closed forest only. Scattered trees need less rain than that.
            return if self.wood > 0.1 || self.rain > 0.7 { Savanna } else { TropicalGrass };
        }
        if self.swing < 7.5 && temp < 11.0 && self.rain > 0.7 {
            return Heath;
        }
        if temp > 13.5 {
            return if self.rain > 0.6 { Pampas } else { Steppe };
        }
        if self.wood > 0.2 {
            return ForestSteppe;
        }
        if temp < 0.5 { ColdSteppe } else if self.rain > 0.5 { Prairie } else { Steppe }
    }
    fn forest(&self, cold: f32) -> Biome {
        use Biome::*;
        let temp = self.temp;
        if self.banks > 0.25 && self.rain < 0.35 {
            return RiverForest;
        }
        if self.high > 0.9 && self.swing < 6.5 && (8.0..20.5).contains(&temp) && self.damp > 0.68 {
            return CloudForest;
        }
        // Flowering plants took over the warm forests around 100 million years ago.
        if self.t < -100.0 && temp > 12.0 {
            return SeedlessForest;
        }
        if cold > 15.5 {
            // Yearly rate of rain in the drier half of the year.
            let least = 2.0 * self.rain * self.summer.min(1.0 - self.summer);
            return if self.rain > 1.6 && least > 0.9 { Rainforest } else if self.rain > 1.1 { MonsoonForest } else { DryForest };
        }
        if self.rain > 1.4 && self.swing < 9.0 && (3.0..14.0).contains(&temp) {
            return CoolRainforest;
        }
        if temp > 3.0 && temp < 10.0 && self.high > 1.2 {
            return MountainForest;
        }
        if self.summer < 0.36 && temp > 10.0 && self.rain < 1.2 {
            return WinterRainWood;
        }
        if temp > 14.0 {
            return if self.rain > 0.75 { Laurel } else { DryPine };
        }
        if temp > 3.0 {
            return if self.rain < 0.45 { DryPine } else if temp > 7.5 { Broadleaf } else { Mixed };
        }
        if self.swing > 21.5 && temp < -4.0 {
            LightTaiga
        } else if self.high > 1.2 && self.swing < 14.0 {
            MountainForest
        } else {
            DarkTaiga
        }
    }
    fn water(&self, warm: f32, cold: f32) -> Biome {
        use Biome::*;
        let temp = self.temp;
        if temp < -7.0 || self.ice > 0.02 {
            return SeaIce;
        }
        if self.high > -0.2 {
            return if self.delta > 0.06 {
                MuddySea
            } else if self.high > -0.1 && cold > 17.5 && warm < 33.0 {
                Reef
            } else if temp < 4.0 {
                PolarShelf
            } else if temp < 17.0 {
                CoolShelf
            } else {
                WarmShelf
            };
        }
        if temp < 4.0 {
            PolarOcean
        } else if temp < 16.0 {
            CoolOcean
        } else if temp > 34.0 {
            HotOcean
        } else if temp > 25.5 || self.rain > 1.2 {
            WarmOcean
        } else {
            GyreOcean
        }
    }
}

/// The biomes of a moment and their shares of the planet's surface, the largest first within each group.
pub fn shares(f: &Frame) -> Vec<(Biome, f32)> {
    let mut sum = vec![0f32; BIOMES.len()];
    let ids: Vec<u8> = (0..f.grid.n).into_par_iter().map(|i| Site::of(f, i).biome() as u8).collect();
    ids.iter().zip(&f.grid.area).for_each(|(&b, a)| sum[b as usize] += a);
    let all: f32 = sum.iter().sum();
    let mut on: Vec<(Biome, f32)> = Biome::ALL.iter().map(|&b| (b, sum[b as usize] / all)).filter(|b| b.1 > 0.0).collect();
    let first = |b: Biome| BIOMES.iter().position(|x| x.group == b.info().group).unwrap();
    on.sort_by(|a, b| first(a.0).cmp(&first(b.0)).then(b.1.total_cmp(&a.1)));
    on
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn biomes_have_names_and_colours_of_their_own() {
        assert_eq!(Biome::ALL.len(), BIOMES.len());
        assert!((50..256).contains(&BIOMES.len()));
        assert!(Biome::ALL.iter().enumerate().all(|(k, &b)| b as usize == k && Biome::of(k as u8) == b));
        let set = |f: &dyn Fn(&Info) -> String| BIOMES.iter().map(f).collect::<HashSet<_>>().len();
        assert_eq!(set(&|b| b.name.into()), BIOMES.len());
        assert_eq!(set(&|b| format!("{:?}", b.color)), BIOMES.len());
        assert!(BIOMES.iter().all(|b| b.water_like() == Biome::ALL[BIOMES.iter().position(|x| x.name == b.name).unwrap()].water()));
    }
    impl Info {
        fn water_like(&self) -> bool {
            self.group == "Seas and lakes"
        }
    }

    /// Land today, away from water, ice and volcanoes.
    pub fn dry_land() -> Site {
        Site {
            t: 0.0, o2: 0.0, sea: false, high: 0.2, rough: 0.05, temp: 10.0, swing: 8.0, rain: 0.8, summer: 0.5, damp: 0.7, veg: 0.9, wood: 0.0, swamp: 0.0, delta: 0.0,
            banks: 0.0, ice: 0.0, lake: 0.0, sed: 1.0, sand: 0.3, shut: false, coast: false, volc: 0.0, hit: 0.0,
        }
    }

    /// Climates of real places (yearly mean and swing in C, rain in m, its share in the warm half-year, height in km, humidity; rounded, from
    /// memory) with the cover that grows there, and what each place is.
    #[test]
    fn real_places_have_their_real_biomes() {
        use Biome::*;
        #[rustfmt::skip]
        let places: [(&str, f32, f32, f32, f32, f32, f32, f32, f32, Biome); 43] = [
            // name, temp, swing, rain, summer, high, damp, wood, veg
            ("Manaus", 27.0, 1.0, 2.3, 0.45, 0.05, 0.83, 0.95, 1.0, Rainforest),
            ("Singapore", 27.5, 0.7, 2.4, 0.5, 0.01, 0.83, 0.95, 1.0, Rainforest),
            ("Mumbai", 27.0, 3.5, 2.2, 0.9, 0.01, 0.75, 0.6, 0.95, MonsoonForest),
            ("Gir, India", 26.5, 6.0, 0.9, 0.95, 0.3, 0.6, 0.45, 0.8, DryForest),
            ("Monteverde", 18.5, 1.2, 2.5, 0.6, 1.4, 0.88, 0.95, 1.0, CloudForest),
            ("Kagoshima", 18.6, 10.0, 2.3, 0.6, 0.0, 0.71, 0.9, 1.0, Laurel),
            ("Seville's hills", 16.5, 8.0, 0.7, 0.25, 0.4, 0.62, 0.45, 0.8, WinterRainWood),
            ("Bergen", 7.5, 6.7, 2.0, 0.45, 0.1, 0.78, 0.8, 1.0, CoolRainforest),
            ("Juneau", 5.0, 8.5, 1.6, 0.45, 0.1, 0.8, 0.9, 1.0, CoolRainforest),
            ("Berlin", 9.7, 10.0, 0.6, 0.55, 0.05, 0.75, 0.6, 0.95, Broadleaf),
            ("New York", 12.3, 11.5, 1.2, 0.5, 0.01, 0.65, 0.9, 1.0, Broadleaf),
            ("Moscow", 5.0, 13.5, 0.7, 0.6, 0.2, 0.77, 0.8, 1.0, Mixed),
            ("Flagstaff", 8.0, 10.5, 0.55, 0.5, 2.1, 0.5, 0.45, 0.8, MountainForest),
            ("Goose Bay", -1.5, 16.0, 0.95, 0.55, 0.05, 0.72, 0.85, 1.0, DarkTaiga),
            ("Arkhangelsk", 1.3, 14.5, 0.6, 0.6, 0.02, 0.8, 0.85, 1.0, DarkTaiga),
            ("Yakutsk", -8.8, 28.0, 0.24, 0.75, 0.1, 0.7, 0.45, 0.75, LightTaiga),
            ("Serengeti", 21.0, 2.0, 0.8, 0.6, 1.5, 0.62, 0.2, 0.85, Savanna),
            ("Llanos", 27.0, 1.5, 1.1, 0.85, 0.1, 0.72, 0.06, 0.85, Savanna),
            ("Serengeti's short grass", 21.0, 2.0, 0.5, 0.6, 1.6, 0.6, 0.02, 0.6, TropicalGrass),
            ("Niamey", 29.0, 4.0, 0.54, 0.95, 0.2, 0.45, 0.02, 0.3, ThornScrub),
            ("Los Angeles", 17.4, 6.0, 0.35, 0.1, 0.1, 0.65, 0.05, 0.45, WinterRainScrub),
            ("Perth's coast", 18.5, 6.0, 0.75, 0.2, 0.0, 0.6, 0.2, 0.7, WinterRainScrub),
            ("Buenos Aires", 18.0, 6.6, 1.1, 0.55, 0.01, 0.72, 0.1, 0.9, Pampas),
            ("Kansas", 13.0, 14.0, 0.85, 0.7, 0.4, 0.65, 0.1, 0.9, Prairie),
            ("Winnipeg", 3.0, 18.5, 0.52, 0.75, 0.24, 0.72, 0.15, 0.9, Prairie),
            ("Astana", 3.5, 17.5, 0.32, 0.6, 0.35, 0.67, 0.0, 0.6, Steppe),
            ("Denver", 10.0, 12.5, 0.38, 0.7, 1.6, 0.52, 0.0, 0.5, Steppe),
            ("Ulaanbaatar", -0.5, 20.0, 0.27, 0.9, 1.3, 0.6, 0.05, 0.5, ColdSteppe),
            ("Nevada", 9.5, 12.0, 0.2, 0.4, 1.4, 0.45, 0.0, 0.2, SemiDesert),
            ("Wyoming", 6.0, 13.0, 0.22, 0.6, 2.0, 0.55, 0.0, 0.25, ColdScrub),
            ("Shetland", 7.5, 4.5, 1.2, 0.4, 0.05, 0.85, 0.0, 0.9, Heath),
            ("Churchill", -6.5, 19.5, 0.43, 0.65, 0.01, 0.75, 0.2, 0.7, ForestTundra),
            ("Nome's hills", -3.0, 12.0, 0.42, 0.65, 0.1, 0.78, 0.0, 0.6, ShrubTundra),
            ("Utqiagvik", -11.0, 16.0, 0.13, 0.7, 0.0, 0.85, 0.0, 0.4, MossTundra),
            ("Arolla, 2600 m", -1.5, 8.5, 1.1, 0.5, 2.6, 0.7, 0.0, 0.5, AlpineMeadow),
            ("Quito, 4000 m", 6.0, 0.6, 1.1, 0.5, 4.0, 0.8, 0.1, 0.8, Paramo),
            ("La Paz, 4100 m", 7.0, 2.5, 0.5, 0.85, 4.1, 0.5, 0.0, 0.45, Puna),
            ("Devon Island", -16.0, 19.0, 0.1, 0.6, 0.2, 0.8, 0.0, 0.03, PolarDesert),
            ("Sahara, sand", 23.5, 8.5, 0.0, 0.5, 0.4, 0.3, 0.0, 0.0, DuneSea),
            ("Tibesti", 20.0, 8.5, 0.05, 0.7, 1.8, 0.3, 0.0, 0.01, RockyDesert),
            ("Walvis Bay", 17.0, 2.5, 0.02, 0.6, 0.0, 0.82, 0.0, 0.0, FogDesert),
            ("Gobi", 4.0, 19.0, 0.1, 0.85, 1.0, 0.45, 0.0, 0.05, ColdDesert),
            ("Flin Flon", 0.5, 18.0, 0.47, 0.65, 0.3, 0.7, 0.7, 0.95, DarkTaiga),
        ];
        let mut bad = vec![];
        for (name, temp, swing, rain, summer, high, damp, wood, veg, is) in places {
            let sandy = name.contains("sand");
            let s = Site {
                temp, swing, rain, summer, high, damp, wood, veg, sand: if sandy { 0.6 } else { 0.25 }, rough: if name == "Tibesti" { 0.7 } else { 0.05 },
                coast: name.contains("Bay"), ..dry_land()
            };
            if s.biome() != is {
                bad.push(format!("{name}: {:?}, really {is:?}", s.biome()));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// Water, ice, fire and the ages before plants.
    #[test]
    fn other_ground_is_told_apart() {
        use Biome::*;
        let land = dry_land();
        let sea = Site { sea: true, high: -4.0, veg: 0.0, temp: 27.0, swing: 1.0, ..land };
        let hot = Site { temp: 27.0, swing: 1.5, rain: 2.2, wood: 0.8, veg: 1.0, ..land };
        for (s, is) in [
            (sea, WarmOcean), (Site { temp: 22.0, rain: 0.4, ..sea }, GyreOcean), (Site { temp: 9.0, ..sea }, CoolOcean), (Site { temp: 1.0, ..sea }, PolarOcean), (Site { temp: -12.0, ..sea }, SeaIce),
            (Site { high: -0.05, ..sea }, Reef), (Site { high: -0.05, delta: 0.3, ..sea }, MuddySea), (Site { high: -0.05, temp: 10.0, ..sea }, CoolShelf),
            (Site { ice: 2.0, ..land }, IceSheet), (Site { ice: 0.2, high: 3.0, rough: 1.0, ..land }, Glacier), (Site { volc: 9.0, veg: 0.2, ..land }, LavaField),
            (Site { swamp: 0.6, ..hot }, PeatSwamp), (Site { swamp: 0.6, coast: true, ..hot }, Mangrove), (Site { swamp: 0.6, wood: 0.1, ..hot }, FloodedGrass),
            (Site { swamp: 0.6, temp: 1.0, ..land }, Bog), (Site { swamp: 0.6, ..land }, Marsh), (Site { swamp: 0.6, wood: 0.6, ..land }, SwampForest), (Site { delta: 0.6, coast: true, ..land }, SaltMarsh),
            (Site { lake: 0.05, ..land }, Lake), (Site { lake: 0.02, shut: true, rain: 0.3, ..land }, SaltLake), (Site { shut: true, rain: 0.1, veg: 0.0, temp: 20.0, ..land }, SaltFlat),
            (Site { t: -60.0, wood: 0.05, ..land }, FernPrairie), (Site { t: -250.0, wood: 0.8, temp: 20.0, ..land }, SeedlessForest),
            (Site { t: -440.0, veg: 0.4, ..land }, MossLand), (Site { t: -1500.0, o2: -3.0, veg: 0.0, ..land }, MicrobeCrust), (Site { t: -3500.0, o2: -6.0, veg: 0.0, ..land }, BarePlain),
            (Site { t: -3500.0, o2: -6.0, veg: 0.0, rough: 0.8, ..land }, BareRock), (Site { t: -1500.0, o2: -3.0, veg: 0.0, rain: 0.1, temp: 20.0, sand: 0.5, ..land }, DuneSea),
        ] {
            assert_eq!(s.biome(), is, "{s:?}");
        }
    }
}
