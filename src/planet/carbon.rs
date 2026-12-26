//! Oxygen, and the carbon that life buries.
//!
//! What grows takes carbon from the air and gives off oxygen; what rots takes it back. Only remains that are buried first leave their
//! oxygen behind, one mole for each mole of carbon. Later, erosion brings old remains back to the air, where they are slowly burnt, and
//! volcanoes give off gases that use oxygen up. So oxygen and buried carbon are one account. The flows follow Daines, Mills & Lenton
//! (2017); no level of oxygen is set by hand.

/// Oxygen in today's air and carbon from life in today's rocks, Tmol.
pub const AIR: f64 = 3.7e7;
pub const ROCK: f64 = 1.25e9;
/// Flows today, Tmol/yr: remains buried at sea and those washed off the land, and old remains burnt when they come to light.
const SEA: f64 = 2.5;
const LAND: f64 = 2.5;
const BURNT: f64 = 3.75;
/// Part of today's burial off the land that swamps do by turning peat into coal: what `wetlands` finds for the last 250 Myr. All known
/// coal, some 13,000 Gt of carbon (from memory), laid down over 350 Myr makes 0.003, before counting what has worn away since.
pub const COAL: f64 = 0.015;
/// Old remains baked in mountain roots, which come back as gases that burn in the air (part of the outgassing in climate.rs), and those
/// that sink into the mantle with old seafloor (about 0.8 in Plank & Manning 2019, from memory).
const BAKED: f64 = 0.5;
const SUNK: f64 = 0.5;
/// Gases of the mantle itself, which fade by e for each 100 C that it cools (Kasting 2013; Holland 2009). With Daines et al.'s 1.25 for all
/// gases this could be up to 0.75. At 0.3 oxygen shows up 2.2 billion years ago on the default planet and stays from 1.4 on; at 0.15 it stays from
/// 2.3 on, but then there is 4.6 times too much of it today.
const GASES: f64 = 0.3;
/// Share of today's burial at sea that bacteria manage alone. Daines et al. put it between half and all of today's.
const BACTERIA: f64 = 0.9;
/// Share of today's oxygen below which the gases find too little to react with.
const TRACE: f64 = 1e-5;

/// What drives the account over a step; 1 stands for today.
#[derive(Clone, Copy, Debug)]
pub struct Drive {
    /// Life in the sea, 0..1, how much of it is algae, and the food that rivers bring.
    pub life: f32,
    pub algae: f32,
    pub food: f32,
    /// Ground under plants, and what erosion moves.
    pub green: f32,
    pub erosion: f32,
    /// Peat that swamps bury, Tmol/yr.
    pub coal: f64,
    pub outgas: f32,
    pub subducts: f32,
    /// Mantle temperature, C.
    pub mantle: f32,
}
/// Flows of one step, Tmol/yr.
#[derive(Clone, Copy, Debug, Default)]
pub struct Flows {
    pub buried: f64,
    pub burnt: f64,
    pub spent: f64,
    pub baked: f64,
    pub sunk: f64,
}
/// Oxygen in the air and carbon from life in rock, Tmol.
#[derive(Clone, Copy, Debug)]
pub struct Store {
    pub air: f64,
    pub rock: f64,
}
impl Store {
    fn flows(&self, d: &Drive, air: f64) -> Flows {
        let x = air / AIR;
        // Remains last as a coat on grains of mud, much the same on all of them where life is equally rich (Mayer 1994); nine tenths of all
        // burial at sea is on deltas, shelves and the slopes below (Hedges & Keil 1995). So it takes mud as well as food.
        let sea = SEA * d.life as f64 * d.food as f64 * d.erosion as f64 * (BACTERIA + (1.0 - BACTERIA) * d.algae as f64);
        // Fires spread far more readily from 19% oxygen up, today's air having 21% (Belcher et al. 2011), and thin the plants out.
        let spared = |x: f64| 1.0 - 0.8 * crate::math::smooth(0.9, 1.4, x as f32) as f64;
        // Erosion washes remains to sea and buries them (Galy et al. 2015). It also brings old ones to light, which burn with the square
        // root of oxygen until nearly all of it does; what does not burn is buried again as it was.
        let land = ((LAND - COAL) * d.green as f64 * (d.erosion as f64).sqrt() + d.coal) * spared(x) / spared(1.0);
        let rock = self.rock / ROCK;
        let baked = BAKED * d.outgas as f64 * rock;
        let gases = GASES * d.outgas as f64 * ((d.mantle as f64 - 1350.0) / 100.0).exp();
        Flows {
            buried: sea + land,
            burnt: BURNT * d.erosion as f64 * rock * x.sqrt().min(1.2),
            spent: (baked + gases) * x / (x + TRACE),
            baked,
            sunk: SUNK * d.subducts as f64 * rock,
        }
    }
    /// Go forward by `years`. In thin air the oxygen turns over many times in a step, so the end of the step has to balance.
    pub fn step(&mut self, d: &Drive, years: f64) -> Flows {
        let left = |air: f64| {
            let f = self.flows(d, air);
            self.air + years * (f.buried - f.burnt - f.spent) - air
        };
        let (mut lo, mut hi) = ((AIR * 1e-9).ln(), (AIR * 20.0).ln());
        for _ in 0..60 {
            let m = 0.5 * (lo + hi);
            if left(m.exp()) > 0.0 { lo = m } else { hi = m }
        }
        let air = (0.5 * (lo + hi)).exp();
        let mut f = self.flows(d, air);
        // What the search left over is a rounding error of the gases.
        f.spent = f.buried - f.burnt - (air - self.air) / years;
        self.air = air;
        self.rock += years * (f.buried - f.burnt - f.baked - f.sunk);
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: Drive = Drive { life: 1.0, algae: 1.0, food: 1.0, green: 1.0, erosion: 1.0, coal: COAL, outgas: 1.0, subducts: 1.0, mantle: 1350.0 };
    fn run(s: &mut Store, d: Drive, myr: usize) -> Flows {
        (0..myr).fold(Flows::default(), |_, _| s.step(&d, 1e6))
    }

    #[test]
    fn buried_carbon_pays_for_every_mole_of_oxygen() {
        let mut s = Store { air: AIR * 1e-6, rock: 0.0 };
        let (mut net, mut gases, mut gone) = (0.0, 0.0, 0.0);
        let start = s;
        for k in 0..3000 {
            let d = Drive { algae: (k > 1500) as u8 as f32, green: (k > 2000) as u8 as f32, mantle: 1600.0 - 0.08 * k as f32, erosion: 0.5 + (k % 7) as f32 * 0.2, ..NOW };
            let f = s.step(&d, 0.7e6);
            assert!(f.spent > -1e-3 && s.air > 0.0 && s.rock >= 0.0, "{f:?}");
            net += 0.7e6 * (f.buried - f.burnt);
            gases += 0.7e6 * f.spent;
            gone += 0.7e6 * (f.baked + f.sunk);
        }
        assert!((s.air - start.air - (net - gases)).abs() < 1e-6 * net, "oxygen {} from {}", s.air, net - gases);
        assert!((s.rock - start.rock - (net - gone)).abs() < 1e-6 * net, "carbon {} from {}", s.rock, net - gone);
    }

    /// Burial at sea once went on as before when rivers brought half the mud, while only half the old remains came to light to burn.
    /// Oxygen then rose without end.
    #[test]
    fn less_mud_does_not_let_oxygen_run_away() {
        for (erosion, food) in [(0.35, 1.0), (0.5, 1.0), (0.5, 1.2), (0.75, 1.2), (1.5, 1.0), (2.5, 1.0)] {
            let mut s = Store { air: AIR, rock: ROCK };
            run(&mut s, Drive { erosion, food, ..NOW }, 2500);
            let half = s.air / AIR;
            run(&mut s, Drive { erosion, food, ..NOW }, 500);
            let air = s.air / AIR;
            assert!((0.7..1.6).contains(&air) && (air / half - 1.0).abs() < 0.05, "with {erosion} times the mud and {food} times the food, oxygen is {air:.2} times today's, {half:.2} half a billion years before");
        }
    }

    /// Swamps that turn to coal bury carbon and leave its oxygen in the air.
    #[test]
    fn coal_raises_oxygen() {
        let mut s = Store { air: AIR, rock: ROCK };
        let after = |s: &Store, coal: f64| {
            let mut s = *s;
            let f = run(&mut s, Drive { coal, ..NOW }, 60);
            (s.air / AIR, f.buried)
        };
        run(&mut s, NOW, 100);
        let ((none, _), (some, buried), (much, more)) = (after(&s, 0.0), after(&s, COAL), after(&s, 40.0 * COAL));
        assert!(none < some && much > some + 0.02, "oxygen {none}, {some}, {much} without coal, with today's and with 40 times as much");
        assert!(more > buried, "coal should add to the carbon buried");
    }

    /// Each step of life leaves more oxygen, and today's flows keep today's air.
    #[test]
    fn oxygen_rises_with_a_cooling_mantle_then_algae_then_plants() {
        let bare = Drive { algae: 0.0, green: 0.0, coal: 0.0, ..NOW };
        let mut s = Store { air: AIR * 1e-6, rock: 0.0 };
        let log = |s: &Store| (s.air / AIR).log10();
        run(&mut s, Drive { outgas: 1.6, mantle: 1560.0, food: 0.8, ..bare }, 900);
        assert!(log(&s) < -4.5, "a hot mantle should keep oxygen away: {}", log(&s));
        run(&mut s, Drive { mantle: 1440.0, food: 0.8, ..bare }, 1200);
        let old = log(&s);
        assert!((-2.5..-0.6).contains(&old), "bacteria alone: {old}");
        run(&mut s, Drive { green: 0.0, coal: 0.0, ..NOW }, 200);
        let algae = log(&s);
        run(&mut s, NOW, 400);
        let plants = log(&s);
        assert!(algae > old + 0.03 && plants > algae + 0.2 && (-0.25..0.25).contains(&plants), "{old} {algae} {plants}");
        // Without life it is used up again.
        run(&mut s, Drive { life: 0.0, ..bare }, 100);
        assert!(log(&s) < -4.0, "{}", log(&s));
    }

    #[test]
    fn long_steps_end_where_short_ones_do() {
        let start = Store { air: 0.02 * AIR, rock: 0.8 * ROCK };
        let (mut a, mut b) = (start, start);
        (0..40).for_each(|_| { a.step(&NOW, 1e6); });
        (0..400).for_each(|_| { b.step(&NOW, 1e5); });
        assert!((a.air / b.air - 1.0).abs() < 0.05 && (a.rock / b.rock - 1.0).abs() < 0.01, "{a:?} {b:?}");
    }
}
