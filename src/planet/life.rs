//! Life on land and in the sea, and what it does to water, rock and air.
//!
//! When each group appears follows the fossil record of Earth; where it grows, and so how much it
//! matters, depends on this planet's rain, warmth and oxygen.
use super::*;

/// Milestones: start (Myr), whether it needs oxygen in the air, and the note for the timeline.
pub(super) const STAGES: [(f32, bool, &str); 9] = [
    (-3200.0, false, "Microbial mats spread over wet ground"),
    (-1000.0, true, "Fungi and algae join the mats on land and rock weathers faster"),
    (-659.0, true, "Algae flourish in the sea and oxygen climbs"),
    (-470.0, true, "Mosses and liverworts: first plants on land. Mud begins to stay there"),
    (-430.0, true, "Plants with veins and shallow roots"),
    (-390.0, true, "First forests. Deep roots hold river banks and split rock"),
    (-200.0, true, "Shelled plankton begin to carry limestone to the deep sea"),
    (-125.0, true, "Flowering plants pump more water into the air"),
    (-26.0, true, "Grasslands spread into dry country"),
];

/// How far each group has spread at a moment, 0..1.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Biota {
    mats: f32,
    moss: f32,
    veins: f32,
    forest: f32,
    flowers: f32,
    grass: f32,
    /// Share of dissolved rock that settles as shells on shelves rather than in the deep sea.
    pub shelf: f32,
}
impl Biota {
    /// `land` scales all life on land (an input), `log_o2` is relative to today.
    pub fn at(t: f32, log_o2: f32, land: f32) -> Biota {
        let air = smooth(-1.7, -1.0, log_o2) * land;
        Biota {
            mats: land * (0.35 * smooth(-3200.0, -2600.0, t) + 0.65 * smooth(-1000.0, -700.0, t) * smooth(-3.5, -2.5, log_o2)),
            moss: air * smooth(-470.0, -445.0, t),
            veins: air * smooth(-430.0, -395.0, t),
            forest: air * smooth(-390.0, -355.0, t),
            flowers: smooth(-125.0, -70.0, t),
            grass: smooth(-26.0, -6.0, t),
            shelf: 0.9 - 0.4 * smooth(-200.0, -90.0, t),
        }
    }
    /// What grows in a place.
    pub fn grow(&self, p: &Site) -> Cover {
        let season = p.growing();
        let wet = (p.rain[0] + p.rain[1]) / (p.thirst[0] + p.thirst[1]).max(0.02);
        // Winter's snow waters the ground when it melts.
        let snow = glaciers::snow_share(p.half(1)) * p.rain[1];
        let given = [p.rain[0] + snow, p.rain[1] - snow];
        // Trees have to live through the drier half of the year if it is warm enough to grow. Grass lives off
        // the wetter one and sleeps through the other.
        let growing = (0..2).filter(|&h| p.half(h) > 5.0).map(|h| given[h] / p.thirst[h].max(0.02));
        let (least, most) = growing.fold((wet, wet), |s, x| (s.0.min(x), s.1.max(x)));
        let away = self.cover(wet, least, most, season, p);
        if p.banks <= 0.0 {
            return away;
        }
        // Beside a river roots reach its water all year.
        away.mix(&self.cover(wet.max(1.3), least.max(1.1), most.max(1.3), season, p), p.banks)
    }
    /// `wet` is a year's rain over what the air could take up, `least` and `most` the same for the drier and wetter
    /// half of the growing season. Soil and deep roots carry about two thirds of a tree's needs across a
    /// dry season (assumed), less in sandy ground. The limits for `wet` are tuned to the climates of real places in the tests.
    fn cover(&self, wet: f32, least: f32, most: f32, (length, mean): (f32, f32), p: &Site) -> Cover {
        let summer = p.temp + p.swing;
        let warm = 1.0 - smooth(42.0, 55.0, summer);
        // Trees need 94 days above 0.9 C, and a mean of 6.4 C while they last (Paulsen & Korner 2014).
        let trees = smooth(0.2, 0.32, length) * smooth(5.0, 7.8, mean);
        // Seeds and better plumbing let trees leave the riverbanks; grasses then take the drylands.
        let dry = 0.35 - 0.2 * self.grass;
        let keeps = sand::keeps(p.sand);
        let kept = 0.65 * keeps;
        let wood = self.forest * smooth(0.55, 1.2, kept * wet + (1.0 - kept) * least) * trees * warm;
        let herb = (1.0 - wood) * self.veins * smooth(dry, dry + 0.35, 0.5 * (wet + most)) * smooth(2.0, 8.0, summer) * warm;
        let left = 1.0 - wood - herb;
        let moss = left * self.moss * smooth(0.2, 0.7, wet) * smooth(0.0, 7.0, summer) * warm;
        let mats = (left - moss) * self.mats * smooth(0.04, 0.35, wet) * smooth(-1.0, 4.0, summer) * warm;
        Cover { mats, moss, herb, wood, flowers: self.flowers, dries: 1.0 - keeps }
    }
}

/// The climate of a place. Pairs hold the warm and the cold half of the year.
#[derive(Clone, Copy, Debug)]
pub(super) struct Site {
    /// Yearly mean, C, and how far the warmest month lies above it.
    pub temp: f32,
    pub swing: f32,
    /// m/yr.
    pub rain: [f32; 2],
    /// What air as warm, dry and windy as this takes from well-watered plants, m/yr.
    pub thirst: [f32; 2],
    /// Share of the ground that a river keeps moist.
    pub banks: f32,
    /// Share of sand in the ground.
    pub sand: f32,
}
impl Site {
    fn half(&self, h: usize) -> f32 {
        self.temp + [1.0, -1.0][h] * winds::HALF_YEAR * self.swing
    }
    /// Share of the year above 0.9 C and the mean temperature of that time.
    fn growing(&self) -> (f32, f32) {
        const N: usize = 24;
        static SUN: LazyLock<[f32; N]> = LazyLock::new(half_year);
        let days = SUN.iter().map(|c| self.temp + self.swing * c);
        let (n, sum) = days.filter(|&t| t > 0.9).fold((0.0, 0.0), |s, t| (s.0 + 1.0, s.1 + t));
        (n / N as f32, sum / f32::max(n, 1.0))
    }
}

/// Shares of ground under each kind of cover.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cover {
    pub mats: f32,
    pub moss: f32,
    pub herb: f32,
    pub wood: f32,
    pub(super) flowers: f32,
    /// Share of its water that the ground lacks because it is sandy; negative for clay.
    pub(super) dries: f32,
}
crate::fields!(Cover { mats, moss, herb, wood, flowers, dries });
impl Cover {
    /// This cover with a share `t` of the ground under `o` instead.
    fn mix(&self, o: &Cover, t: f32) -> Cover {
        let m = |a: f32, b: f32| lerp(a, b, t);
        Cover { mats: m(self.mats, o.mats), moss: m(self.moss, o.moss), herb: m(self.herb, o.herb), wood: m(self.wood, o.wood), flowers: self.flowers, dries: self.dries }
    }
    /// Ferns and other small plants stand where a share `x` of the forest has died.
    pub(super) fn fell(&mut self, x: f32) {
        let lost = self.wood * x;
        self.wood -= lost;
        self.herb += lost;
    }
    /// Visible green, 0..1.
    pub fn green(&self) -> f32 {
        self.wood + 0.85 * self.herb + 0.5 * self.moss
    }
    /// Soil water within reach of evaporation (`w` of Zhang et al. 2001). Flowering trees have four
    /// times the leaf veins of older ones and transpire more (Boyce & Lee 2010).
    pub fn reach(&self) -> f32 {
        (0.1 + 0.1 * self.mats + 0.2 * self.moss + 0.4 * self.herb + self.wood * (1.1 + 0.8 * self.flowers)) * (1.0 - self.dries)
    }
    /// Water inside the plants, m. Aboveground plants hold ~484 km^3 today, about half of it in forests, and
    /// replace it in about eight days (Felton et al. 2025).
    pub fn sap(&self) -> f32 {
        0.009 * self.wood + 0.004 * self.herb + 0.002 * self.moss
    }
    /// Water in the soil around the roots, m, where rain is `wet` times what the air could take up. Deep roots
    /// and humus let forest soil hold several times as much as bare ground (amounts assumed).
    pub fn soil(&self, wet: f32) -> f32 {
        (0.04 + 0.08 * self.reach()) * sat(wet)
    }
    /// How easily rivers and rain cut the ground, 1 for today's average land. Unvegetated river
    /// banks give way about ten times faster (Ielpi & Lapotre 2020); valley floors much less so.
    pub fn erodible(&self) -> f32 {
        1.9 * (-(0.12 * self.mats + 0.35 * self.moss + 0.65 * self.herb + 0.9 * self.wood)).exp()
    }
    /// How well plains hold sediment. Mud in river deposits rises ~25-fold with the first plants
    /// (McMahon & Davies 2018).
    pub fn holds(&self) -> f32 {
        0.45 + 0.05 * self.mats + 0.3 * self.moss + 0.45 * self.herb + 0.45 * self.wood
    }
    /// Chemical weathering relative to forest. Trees speed it 2-5 times over bare rock (Moulton &
    /// Berner 1998), lichens and mosses less (Porada et al. 2016).
    pub fn weathers(&self) -> f32 {
        0.22 + 0.08 * self.mats + 0.33 * self.moss + 0.5 * self.herb + 0.78 * self.wood
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A place 24 C in its warmest month, with rain `wet` and, in its drier half, `least` times what air takes up.
    fn place(wet: f32, least: f32) -> Site {
        Site { temp: 20.0, swing: 4.0, rain: [2.0 * wet - least, least], thirst: [1.0; 2], banks: 0.0, sand: sand::USUAL }
    }

    #[test]
    fn life_spreads_in_the_order_of_the_fossil_record() {
        const WET: f32 = 1.6; // rain over what the air could take up, as in Borneo or Ireland
        // A warm wet place and a dry one through time, with modern oxygen since 600 Ma.
        let at = |t: f32, wet: f32| Biota::at(t, if t > -600.0 { 0.0 } else if t > -2400.0 { -1.8 } else { -6.0 }, 1.0).grow(&place(wet, wet));
        assert!(at(-3500.0, WET).mats == 0.0 && at(-2500.0, WET).mats > 0.2);
        assert!(at(-500.0, WET).green() == 0.0 && at(-500.0, WET).mats > 0.9);
        assert!(at(-440.0, WET).moss > 0.6 && at(-440.0, WET).wood == 0.0);
        assert!(at(-300.0, WET).wood > 0.9);
        assert!(at(-50.0, 0.3).herb < 0.1 && at(0.0, 0.3).herb > 0.3, "only grasses fill dry country");
        for (a, b) in [(-3500.0, -2500.0), (-2500.0, -500.0), (-500.0, -440.0), (-440.0, -300.0)] {
            let (a, b) = (at(a, WET), at(b, WET));
            assert!(b.weathers() > a.weathers() && b.reach() > a.reach() && b.holds() >= a.holds() && b.erodible() < a.erodible());
        }
        assert!(at(0.0, WET).reach() > at(-200.0, WET).reach(), "flowering forests transpire more");
        assert!(at(0.0, 0.7).wood < 0.15 && at(0.0, 0.7).herb > 0.6, "savanna, not forest, where rain falls short");
        let shares = at(0.0, 0.8);
        assert!(shares.mats + shares.moss + shares.herb + shares.wood <= 1.0001);
    }

    #[test]
    fn a_long_dry_season_keeps_forest_out() {
        let now = |wet: f32, least: f32| Biota::at(0.0, 0.0, 1.0).grow(&place(wet, least)).wood;
        assert!(now(1.1, 0.1) < 0.4 * now(1.1, 1.1), "savanna {} and forest {}", now(1.1, 0.1), now(1.1, 1.1));
    }

    #[test]
    fn plants_need_oxygen_and_can_be_switched_off() {
        assert_eq!(Biota::at(0.0, -6.0, 1.0).grow(&place(1.6, 1.6)).green(), 0.0);
        assert_eq!(Biota::at(0.0, 0.0, 0.0).grow(&place(1.6, 1.6)).weathers(), Cover::default().weathers());
    }

    /// Plants once knew only the year's rain and warmth. Give the rules the climates of real places
    /// (rounded, from memory) and see whether what grows there is what grows there.
    #[test]
    fn real_climates_grow_their_real_plants() {
        // Yearly mean and swing in C, rain in the warm and cold half (mm in that half), humidity, wind in m/s, share
        // of ground beside a river; then the range of forest and of all green expected.
        type Range = (f32, f32);
        let places: [(&str, f32, f32, f32, f32, f32, f32, f32, Range, Range); 17] = [
            ("Manaus, rainforest", 27.0, 1.0, 1000.0, 1300.0, 0.83, 1.5, 0.0, (0.8, 1.0), (0.9, 1.0)),
            ("Atlanta, broadleaf forest", 17.0, 10.0, 630.0, 630.0, 0.70, 3.5, 0.0, (0.5, 1.0), (0.8, 1.0)),
            ("London, broadleaf forest", 11.0, 6.5, 300.0, 330.0, 0.80, 4.0, 0.0, (0.4, 1.0), (0.8, 1.0)),
            ("Moscow, mixed forest", 5.5, 13.0, 430.0, 280.0, 0.77, 2.5, 0.0, (0.5, 1.0), (0.8, 1.0)),
            ("Yakutsk, larch forest", -9.0, 28.0, 180.0, 60.0, 0.70, 2.0, 0.0, (0.25, 1.0), (0.5, 1.0)),
            ("Serengeti, savanna", 21.0, 2.0, 500.0, 300.0, 0.62, 3.0, 0.0, (0.0, 0.3), (0.5, 1.0)),
            ("Niamey, Sahel", 29.0, 4.0, 520.0, 20.0, 0.45, 3.0, 0.0, (0.0, 0.1), (0.1, 0.7)),
            ("Seville, dry scrub", 19.0, 9.0, 90.0, 450.0, 0.60, 3.0, 0.0, (0.0, 0.25), (0.3, 0.9)),
            ("Astana, steppe", 3.5, 17.0, 190.0, 130.0, 0.67, 4.0, 0.0, (0.0, 0.3), (0.4, 1.0)),
            ("Denver, short grass", 10.0, 12.5, 270.0, 110.0, 0.52, 4.0, 0.0, (0.0, 0.15), (0.3, 0.9)),
            ("Rio Gallegos, windy steppe", 8.0, 6.0, 120.0, 130.0, 0.62, 8.0, 0.0, (0.0, 0.1), (0.1, 0.8)),
            ("Gobi, desert", 5.0, 18.0, 110.0, 15.0, 0.45, 4.0, 0.0, (0.0, 0.05), (0.0, 0.5)),
            ("Kufra, Sahara", 23.5, 8.5, 1.0, 1.0, 0.30, 4.0, 0.0, (0.0, 0.0), (0.0, 0.02)),
            ("Luxor, Nile floodplain", 25.0, 8.0, 0.0, 1.0, 0.40, 3.0, 1.0, (0.3, 1.0), (0.8, 1.0)),
            ("Utqiagvik, tundra", -11.0, 16.0, 90.0, 40.0, 0.85, 5.0, 0.0, (0.0, 0.02), (0.05, 0.7)),
            ("Quito's high forest line, 3900 m", 6.5, 0.5, 600.0, 600.0, 0.80, 3.0, 0.0, (0.2, 0.8), (0.5, 1.0)),
            ("Vostok, ice desert", -55.0, 18.0, 5.0, 15.0, 0.70, 5.0, 0.0, (0.0, 0.0), (0.0, 0.0)),
        ];
        let mut bad = vec![];
        for (name, temp, swing, warm, cold, damp, wind, banks, wood, green) in places {
            let need = |sign: f32| water::demand(temp + sign * winds::HALF_YEAR * swing, 14.0) * water::drying(damp, wind);
            // Half a year's rain, as a yearly rate.
            let site = Site { temp, swing, rain: [warm * 2e-3, cold * 2e-3], thirst: [need(1.0), need(-1.0)], banks, sand: sand::USUAL };
            let c = Biota::at(0.0, 0.0, 1.0).grow(&site);
            let wet = (site.rain[0] + site.rain[1]) / (site.thirst[0] + site.thirst[1]);
            eprintln!("{name:34} wet {wet:5.2} forest {:.2} green {:.2}", c.wood, c.green());
            if !(wood.0..=wood.1).contains(&c.wood) || !(green.0..=green.1).contains(&c.green()) {
                bad.push(format!("{name}: rain/thirst {wet:.2}, forest {:.2} (expected {wood:?}), green {:.2} (expected {green:?})", c.wood, c.green()));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// Humidity, wind and rivers each have to matter by themselves.
    #[test]
    fn dry_wind_and_rivers_change_what_grows() {
        let now = Biota::at(0.0, 0.0, 1.0);
        let grow = |damp: f32, wind: f32, banks: f32| {
            let thirst = water::demand(20.0, 14.0) * water::drying(damp, wind);
            now.grow(&Site { temp: 20.0, swing: 4.0, rain: [1.0; 2], thirst: [thirst; 2], banks, sand: sand::USUAL })
        };
        assert!((water::drying(0.7, 2.236) - 1.0).abs() < 0.01);
        assert!(grow(0.8, 2.0, 0.0).wood > 1.3 * grow(0.5, 2.0, 0.0).wood, "damp air should favour forest");
        assert!(grow(0.6, 1.0, 0.0).wood > 1.1 * grow(0.6, 8.0, 0.0).wood, "wind should thin the forest");
        assert!(grow(0.5, 2.0, 0.5).wood > grow(0.5, 2.0, 0.0).wood + 0.2, "rivers should carry forest");
    }
}
