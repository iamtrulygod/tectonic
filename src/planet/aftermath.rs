//! What an impact does beyond its crater. Dust, soot and sulfur hide the Sun for years, the planet freezes and dries, forests
//! die and ferns hold their place for thousands of years, and gas from vaporised rock warms the air for longer.
//!
//! A time step lasts hundreds of thousands of years, so each of these enters it as its true average over the step, which is
//! mostly tiny. The short extremes are still worked out, year by year, because a cold planet may not come back from them
//! (Fu et al. 2024) and because they are what an impact is remembered for. Tsunamis are in `tsunami`.
use super::climate::Winter;
use super::impacts::{energy, impactor_km, Struck};
use super::*;

/// The strike that every scale here refers to: a crater like Chicxulub, km.
pub(super) const REF: f32 = 180.0;
/// How strongly the sky dims after it, as the logarithm of the light blocked, and how fast that falls out, years. Light stays
/// under 1% for 1.5-2 years and is back after 6-10 (Bardeen et al. 2017; Brugger et al. 2017; Senel et al. 2023).
const HAZE: f32 = 10.0;
const STAY: f32 = 2.1;
/// CO2 it drove off 3 km of limestone and salt, Gt (Artemieva & Morgan 2017).
const GAS: f32 = 425.0;
/// Forest that burned then, km^2: half of today's land (assumed).
const FUEL: f32 = 7.0e7;
/// Carbon in living forest, Gt/km^2: 100 t/ha.
const WOOD: f32 = 1e-5;
/// Time for forests to come back, Myr (e-folding). Ferns led for 1,000 to 30,000 years, and palm forests stood again within
/// 100,000 (Field et al. 2018; Lyson et al. 2019).
const REGROW: f32 = 0.03;
/// Share of an asteroid's energy that ends up as heat in the sea and air. A 440 km one then boils the ocean, as in Sleep
/// et al. (1989). From memory.
pub(super) const HEAT: f32 = 0.25;
const YEAR: f32 = 3.156e7;

/// The extremes after one impact.
#[derive(Clone, Debug, Default)]
pub struct Aftermath {
    /// Years with less than a tenth of normal light.
    pub dark: f32,
    /// Largest cooling of the planet, of its land and of its sea air, C, and years until it is within 1 C again.
    pub cooling: f32,
    pub land_cooling: f32,
    pub sea_cooling: f32,
    pub years: f32,
    /// Share of rain lost in the first year.
    pub drought: f32,
    /// Share of the forests killed, and what share of land they covered.
    pub killed: f32,
    pub forest: f32,
    /// CO2 from rock and from forests, Gt, and the warming it gives while it stays in the air, C.
    pub gas: f32,
    pub smoke: f32,
    pub warming: f32,
    /// Sea boiled off by the heat, m.
    pub steam: f32,
    /// The cold did not end: the planet froze over.
    pub froze: bool,
    pub tsunami: tsunami::Tsunami,
}

/// Share of the light blocked at first, on a logarithmic scale, and CO2 from rock, Gt. Studies blame dust, sulfur or soot; each
/// gets a third here. Dust grows with the energy `e`, gas with the area struck and the depth of limestone and salt in it (`sed`, km),
/// and soot with the forest there is to burn. Sulfur needs salt beds, which form only once there is oxygen.
fn sky(e: f32, sed: f32, wood: f32, log_o2: f32) -> (f32, f32) {
    let x = e / energy(REF);
    let gas = x.powf(2.0 / 3.0) * sed.min(impactor_km(REF) * x.cbrt()) / 3.0;
    let soot = x.min(1.0) * wood / FUEL;
    let dirt = (x + gas * smooth(-4.0, -2.0, log_o2) + soot) / 3.0;
    // Thick smoke clumps and falls faster: in Bardeen et al. 35,000 Tg of soot blocked the light hardly longer than 15,000.
    (HAZE * if dirt > 1.0 { dirt.powf(0.3) } else { dirt }, GAS * gas)
}
/// Years with less than a tenth of the light.
fn dark(haze: f32) -> f32 {
    STAY * (haze / 10f32.ln()).ln().max(0.0)
}
/// Trees live off their reserves for about a year without light (assumed).
fn starved(dark: f32) -> f32 {
    1.0 - (-dark).exp()
}

impl Sim {
    /// The years after a strike. Changes the climate and the forests for the steps that follow.
    pub(super) fn aftermath(&mut self, hit: &Struck) -> Aftermath {
        let g = self.g.clone();
        let sum = |f: &dyn Fn(usize) -> f32| (0..g.n).filter(|&i| !self.sea[i]).map(|i| f(i) * g.area[i]).sum::<f32>();
        let standing = |i: usize| self.cover[i].wood * (1.0 - self.felled.get(i).copied().unwrap_or(0.0));
        let (wood, land) = (sum(&standing), sum(&|_| 1.0));
        let (mut haze, gas) = sky(hit.e, hit.sed, wood, self.clim.log_o2);

        // Heat boils the sea from the top once it is hot, and the steam can shed only ~300 W/m^2 to space. Dust falls out meanwhile.
        let heat = HEAT * hit.force / (510.06e12 * YEAR);
        let steam = heat * YEAR / (0.71 * 2.6e9);
        let mut bands = self.bands(&self.shine());
        bands.ocean = (self.water / OCEAN_KM3) as f32;
        let boiling = (heat - 100.0 * climate::TOP).max(0.0) / 300.0;
        haze *= (-boiling / STAY).exp();
        let before = self.clim.band.clone();
        let Winter { mean, land: on_land, sea, years, missed, froze } = self.clim.winter(&bands, haze, STAY, heat);
        if froze {
            let colder: Vec<f32> = self.clim.band.iter().zip(&before).map(|(a, b)| a - b).collect();
            self.air.mean.iter_mut().zip(&self.cg.pos).for_each(|(t, p)| *t = (*t + climate::along(&colder, p.y)).max(1.0 - climate::KELVIN));
        }
        self.clim.missed += missed;

        let dark = dark(haze);
        let killed = starved(dark);
        if wood > 0.0 && killed > 0.0 {
            self.felled.resize(g.n, 0.0);
            self.felled.iter_mut().for_each(|f| *f = 1.0 - (1.0 - *f) * (1.0 - killed));
        }
        // Rock CO2 stays until weathering takes it up. Forests take theirs back as they regrow, so only the peak counts it.
        self.clim.add_co2(gas);
        let smoke = wood * killed * WOOD * 44.0 / 12.0;
        let warming = self.clim.warming(gas + smoke);
        // Rain falls by up to 3/4 when the Sun is gone (70-80% in Bardeen et al. 2017).
        let first = (0..12).map(|m| (-haze * (-(m as f32 + 0.5) / 12.0 / STAY).exp()).exp()).sum::<f32>() / 12.0;
        Aftermath {
            dark, cooling: mean, land_cooling: on_land, sea_cooling: sea, years, drought: 0.75 * (1.0 - first),
            killed, forest: wood / land.max(1.0), gas, smoke, warming, steam, froze, tsunami: Default::default(),
        }
    }

    /// The share of time in this step that each place spends without the forest it had, and the step's end state. The share is an
    /// average, so any length of step gives the same.
    pub(super) fn regrow(&mut self) -> Vec<f32> {
        let left = (-self.dt / REGROW).exp();
        let mean = REGROW / self.dt * (1.0 - left);
        let lost = self.felled.iter().map(|f| f * mean).collect();
        self.felled.iter_mut().for_each(|f| *f *= left);
        if self.felled.iter().all(|&f| f < 1e-4) {
            self.felled.clear();
        }
        lost
    }
}

impl Aftermath {
    /// In words, a line for each thing worth telling.
    pub fn tell(&self) -> String {
        let mut s = vec![];
        let round = |x: f32| {
            let unit = 10f32.powf(x.max(1.0).log10().floor() - 1.0).max(1.0);
            let n = ((x / unit).round() * unit) as u64;
            if n < 10_000 { n.to_string() } else { format!("{},{:03}", n / 1000, n % 1000) }
        };
        if self.steam >= 1.0 {
            s.push(format!("Its heat boils off the top {} m of the sea.", round(self.steam)));
        }
        if self.dark >= 0.1 {
            s.push(format!("Dust, soot and sulfur leave less than a tenth of the sunlight for {:.1} years.", self.dark));
        }
        if self.froze {
            s.push("The cold does not end: ice reaches the equator and the planet stays frozen.".into());
        } else if self.cooling >= 0.5 {
            s.push(format!(
                "The planet cools by {:.0} \u{b0}C (land {:.0}, sea {:.0}) and takes {} years to warm up again. Rain drops by {:.0}% in the first year.",
                self.cooling.max(1.0), self.land_cooling, self.sea_cooling, round(self.years), self.drought * 100.0
            ));
        }
        if self.forest > 0.01 && self.killed >= 0.01 {
            s.push(format!("{:.0}% of the forests die. Ferns lead for thousands of years.", self.killed * 100.0));
        }
        if self.warming >= 0.1 {
            s.push(format!("{} billion tonnes of CO\u{2082} then warm it by up to {:.1} \u{b0}C.", round(self.gas + self.smoke), self.warming));
        }
        let w = &self.tsunami;
        if w.high >= 1.0 {
            s.push(format!("Its tsunami is {} m high in the open sea 1,000 km away and stirs the seafloor up to {} km away.", round(w.high), round(w.reach)));
        }
        if w.moved >= 100.0 {
            s.push(format!("Waves and quakes send {} km\u{b3} of mud down to deep water.", round(w.moved)));
        }
        s.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chicxulub_darkens_the_sky_as_long_as_studies_find() {
        let (haze, gas) = sky(energy(REF), 3.0, FUEL, 0.0);
        let light = |years: f32| (-haze * (-years / STAY).exp()).exp();
        assert!((haze - HAZE).abs() < 0.1 && (gas - GAS).abs() < 5.0, "{haze} {gas}");
        assert!(light(1.5) < 0.01 && light(2.5) > 0.01 && light(8.0) > 0.7, "{} {} {}", light(1.5), light(2.5), light(8.0));
        assert!(starved(dark(haze)) > 0.9, "forests collapsed worldwide");
        // Popigai left no trace among plants.
        let small = sky(energy(100.0), 1.0, FUEL, 0.0).0;
        assert!(starved(dark(small)) < 0.05, "a 100 km crater kills {}", starved(dark(small)));
        // Clumping: twice the dirt adds less than half a year.
        assert!(dark(sky(2.0 * energy(REF), 5.0, FUEL, 0.0).0) < dark(haze) + 0.5);
        // Without salt beds or forests only the dust is left.
        assert!(sky(energy(REF), 3.0, 0.0, -6.0).0 < 0.4 * haze);
    }

    /// What a step sees must not depend on how long the step is.
    #[test]
    fn forests_come_back_at_the_same_speed_in_any_step() {
        let away = |dt: f32, n: usize| {
            let mut s = Sim::new(Params { level: 4, ..Default::default() });
            s.felled = vec![0.8; s.g.n];
            s.dt = dt;
            (0..n).map(|_| s.regrow().first().copied().unwrap_or(0.0) * dt).sum::<f32>()
        };
        let (long, short) = (away(2.0, 1), away(0.01, 200));
        assert!((long / (0.8 * REGROW) - 1.0).abs() < 0.01 && (short / long - 1.0).abs() < 0.01, "{long} {short}");
    }

    /// Strike one of two identical forested planets. The steps that follow must get the average of the dark years, the dead forests and the
    /// new CO2, no more and no less, and forget them again.
    #[test]
    fn a_step_gets_the_average_of_what_a_strike_did() {
        let planet = |seed: u64| {
            let mut s = Sim::new(Params { level: 4, seed, impact_flux: 0.0, known_impacts: false, t_start: -160.0, crust0: 0.8, water0: 0.25, dt_max: 1.0, ..Default::default() });
            for _ in 0..25 {
                s.clim.log_o2 = 0.0;
                s.step();
            }
            s.clim.log_o2 = 0.0;
            s
        };
        let forest = |s: &Sim| (0..s.g.n).filter(|&i| !s.sea[i]).map(|i| s.cover[i].wood * s.g.area[i]).sum::<f32>();
        let mut calm = (1..=10).map(planet).find(|s| forest(s) > 5e6).expect("a planet with forest to lose");
        let mut hit = calm.clone();
        let land = (0..calm.g.n).filter(|&i| !calm.sea[i] && calm.col[i].cont()).max_by(|&a, &b| calm.z[a].total_cmp(&calm.z[b])).unwrap();
        hit.pending_impacts.push((calm.g.pos[land], REF));
        [&mut hit, &mut calm].into_iter().for_each(|s| s.step());
        let killed = hit.felled.iter().copied().fold(1.0, f32::min);
        assert!(killed > 0.4 && calm.felled.is_empty(), "{killed}");
        assert!(hit.events.last().unwrap().after.contains("forests die"), "{:?}", hit.events.last());
        let missed = hit.clim.missed;
        assert!(missed > 300.0 && hit.clim.pulse_co2 > calm.clim.pulse_co2);
        // The same planet, had its sky stayed clear. (The crater also turns some land to sea, which changes the clouds.)
        let mut clear = hit.clone();
        clear.clim.missed = 0.0;
        [&mut hit, &mut calm, &mut clear].into_iter().for_each(|s| s.step());
        // The strike did not change how plates move, so both steps are equally long.
        assert_eq!(hit.dt, calm.dt);
        // Near the crater the ground itself changed, so look farther off.
        let far = |s: &Sim| (0..s.g.n).filter(|&i| !hit.sea[i] && !calm.sea[i] && s.g.pos[i].dot(s.g.pos[land]) < 0.9).map(|i| s.cover[i].wood * s.g.area[i]).sum::<f32>();
        let lost = 1.0 - far(&hit) / far(&calm);
        let due = killed * REGROW / hit.dt * (1.0 - (-hit.dt / REGROW).exp());
        assert!((lost / due - 1.0).abs() < 0.35, "the step lost {:.1}% of its forest, not {:.1}%", lost * 100.0, due * 100.0);
        let dimmed = clear.clim.forcing - hit.clim.forcing;
        assert!((dimmed / (missed / (hit.dt * 1e6)) - 1.0).abs() < 0.1, "{dimmed:.5} W/m2 less, not {:.5}", missed / (hit.dt * 1e6));
        assert!((hit.clim.gmst - calm.clim.gmst).abs() < 0.1);
        (0..6).for_each(|_| hit.step());
        assert!(hit.felled.is_empty() && hit.clim.missed == 0.0, "the planet never forgot");
    }
}
