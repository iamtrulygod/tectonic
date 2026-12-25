# Roadmap

What may come next, most useful first. Nothing here is built yet. † marks facts given from memory.

## Next: younger sea floor, livelier trenches

Four planets (seeds 1–4, 240 km cells, without the finer finish) were measured every 10 million years over their last 500 million:

| | Earth | Model |
|---|---|---|
| Mean age of the sea floor, Myr | 64 | 93–103 |
| Sea floor older than 180 Myr, % | [next to none](https://www-udc.ig.utexas.edu/external/becker/preprints/bcbm08.pdf) | 13–16 |
| Trenches that retreat towards the sea, % of length | [62–78](https://digitalcollections.anu.edu.au/items/f5d0d66f-9e7d-4e3b-b65f-01d99f5409be) | 58–65 |
| How fast trenches retreat on average, mm/yr | 11–15, by several studies | 3.5–5.7 |
| Plates that cover more than 2% of the surface | 11 † | 11–13 |

Without the floor older than 180 million years the mean would be about 60, so that old floor is the whole fault. More than half of the floor older than 140
million years lies within 1000 km of a continent on its own plate. The large plates are right in number; those that are missing are small.

1. **Trenches that spread along quiet coasts.** Here a trench can only lengthen along an edge between two plates. On Earth it may also tear its way
   into the neighbouring quiet coast, if that is weak and the slab beside it pulls hard
   ([Zhou and others 2020](https://doi.org/10.1126/sciadv.aaz1048); only an excerpt was read). To test: is the old floor gone, and do quiet coasts still last as long as they should?
2. **Trenches that fall back, and seas that open behind them**, as behind Japan and the Marianas. Here a trench is the rim of the upper plate and goes only where
   that plate goes. This would also give more small plates.

## Later: mountains far behind a collision

Best done straight after the trenches, since both change the shape of continents. The idea is from [World Orogen](https://github.com/raguilar011095/planet_heightmap_generation).

- **The push goes far inland.** Here the crust that a collision squeezes up lands within 420 km of the contact. India's push also raised the Tian Shan, 1500 to
  2500 km away by World Orogen's notes: stiff old blocks pass the push on, and the weak ground behind them crumples. The strength of each place and its old
  weak lines are known here already. The rock that rises there has to come from somewhere, so the crust must still add up.
- **Slabs that slide along flat under a continent** and raise land far from the coast, as in the Rockies (†).
- To test: do continents get ranges inland, and does the mean height of the land, now about a quarter too low, come closer to the Earth's 800 m?

## Later: a climate score for the whole Earth

The climate is compared with the Earth at 41 places and by latitude. A score for all land would find faults that fall between those places: name the climate of
every cell on the map of the Earth after Köppen, and count on how much of the land it is the real one. World Orogen does this, and gets 47 to 50% right by its own
report. The real map has to be downloaded for the test, and its terms looked at first.

## Later: learn from other projects, field by field

Study each of these, compare it with what is done here, and write down what was learned, also where nothing was worth taking. Then try the best ideas on the same seeds and on
the map of the Earth, and keep only what helps. So far only descriptions and some of the code were read, and nothing was run. What each could improve is a guess until it is tested.

**First**, because they aim at faults that have been measured:

1. **Ocean currents: [cGENIE](https://github.com/derpycode/cgenie.muffin)** (MIT). A simple and fast ocean with salt, and with currents that can run all the way around a
   continent. Both are missing here, which may be part of why Antarctica is 10 °C too warm and the sea north of Norway 11 °C too cold on the map of the Earth.
2. **Climate: [CLIMBER-X](https://github.com/cxesmc/climber-x)** (GPL). Works out how mountains and warm or cold ground bend the winds into lasting highs and lows, and runs
   [about 10,000 years a day](https://gmd.copernicus.org/articles/15/5905/2022/). An attempt at the highs and lows of the tropics did not help here. To test: do India and the
   warm eastern coasts, now too dry, get more rain?
3. **Coastlines: [CEM](https://github.com/csdms-contrib/cem)** (MIT). Waves carry sand along the shore and build spits and capes. Here the finer bends of a coast are noise.

**Then the rest:**

| Field | Project | Licence | What to look for |
|---|---|---|---|
| Water cycle | [WTM](https://github.com/KCallaghan/WTM) | GPL | Groundwater that moves. Here it is a fixed 40% of the runoff |
| Erosion | [Landlab](https://github.com/landlab/landlab) | MIT | Many small parts, among them landslides, rock types and tidal marshes |
| Ice | [Yelmo](https://github.com/palma-ice/yelmo) | GPL | How ice sheets flow |
| Impacts | [Cratermaker](https://github.com/MintonGroup/cratermaker) | GPL | The shapes of craters and how they wear down. Written in Rust |
| Plants | [BIOME4](https://github.com/jedokaplan/BIOME4) | GPL | Biomes worked out from the climate |
| Plants | [pyrealm](https://github.com/ImperialCollegeLondon/pyrealm) | MIT | How much plants grow |
| Air and carbon | [SCION](https://github.com/bjwmills/SCION) | none | A carbon cycle over geological time, to check the one here against |
| Fantasy map | [Nortantis](https://github.com/jeheydorn/nortantis) | AGPL | How to draw mountains, rivers and coasts |
| Fantasy map | [Azgaar's generator](https://github.com/Azgaar/Fantasy-Map-Generator) | MIT | The same |
| Fantasy map | [mapgen4](https://github.com/redblobgames/mapgen4) | Apache | The same |

- **Licences.** Code under the MIT and Apache licences can be used here if its notice comes with it. From the others, and from SCION, which has no licence, take ideas only.
- **Clean up afterwards.** Copies downloaded for study go into a temporary folder, never into this repository. Delete each one when its lessons are written down, to free up the
  space. This holds for the projects in every other section as well, and for the copies of plate simulators that were downloaded earlier.

## Later: learn from GPlates and PLATO

Both are research programs about the plates of the real Earth, under the GPL: their ideas and numbers may be used here, but not their code.

- [GPlates](https://github.com/GPlates/gplates) replays how the plates have moved, as worked out from evidence such as the magnetic stripes of the sea floor.
  Its reconstructions could show how long trenches and quiet coasts last, how fast trenches move and how many plates there were at other times. The model is
  compared with the present Earth so far, which is only one moment and may be an unusual one.
- [PLATO](https://github.com/thomas-schouten/plato) works out the forces behind those movements. Its slabs pull more or less hard depending on how much mud
  goes down with them, which this model leaves out. How much mud goes down is known here, so it can be tried out. How much it
  matters is uncertain. Its forces can also be set beside the ones here, plate by plate.

## Later: better rivers and coastlines, learned from others

Other open-source projects have worked on the same problem. Read how they do it, try the best ideas on one of our planets, and compare the maps
side by side. Code under the MIT licence can be used here if its notice comes with it. From projects under the GPL take ideas only, because
their terms do not fit the Apache licence of this one.

- [World Orogen](https://github.com/raguilar011095/planet_heightmap_generation) (GPL): rivers that last through the history and cut gorges as the
  land rises, and coasts that keep their shape while a continent drifts. It turns a planet by half a cell and counts how much of the coast
  changes, which would make a good test here too.
- [SpaceSim](https://github.com/KosmmoSttars/spacesim) (MIT): rivers from orbit down to the ground.
- [Wegener](https://github.com/rygan-code/wegener) (MIT): winding rivers with islands and banks, and beaches and spits built by sand that waves carry
  along the shore.
- [worldgen](https://github.com/vnovak404/worldgen) (MIT): rivers traced on a map eight times finer than the land under them.
- [goSPL](https://github.com/geodels/gospl) and [fastscapelib](https://github.com/fastscape-lem/fastscapelib) (GPL): research programs for rivers,
  and in goSPL for mud and sand at sea.

## Later: a better satellite view, clouds first

**Clouds** are the weakest part. They are one kind of cloud, made of noise that is drawn out along the parallels and is thicker where the climate is cloudier. Nothing turns into
a storm, and no front follows the wind.

1. **Let the climate say which clouds lie where.** [World Orogen](https://github.com/raguilar011095/planet_heightmap_generation) (GPL) went through the same trouble and ended with
   four kinds: low sheets over cold seas, towers where it is warm and wet, fronts along the storm belts, and high veils. Each is drawn out along the wind, and spiral storms sit where
   the pressure is low.
2. **Let moving air wind them up.** [Gaseous Giganticus](https://github.com/smcameron/gaseous-giganticus) (GPL) carries colours along a swirling flow around a globe, for planets like
   Jupiter. [ShallowWaters.jl](https://github.com/milankl/ShallowWaters.jl) (MIT) works out a thin layer of turning fluid. Driven by the winds here, such a layer might make storms and
   fronts by itself instead of having them painted on.
3. **Light and shadow in the clouds.** [three-geospatial](https://github.com/takram-design-engineering/three-geospatial) (MIT) is the best looking, but by its own notes not made for
   views from space yet. [three-planet-clouds](https://github.com/rsteth/three-planet-clouds) (MIT) is small and new, and draws them around a whole planet.

**Ground, sea and air:**

1. **Measure the colours.** They were chosen by eye. Draw the map of the Earth as the satellite view would, set it beside NASA's
   [Blue Marble](https://science.nasa.gov/earth/earth-observatory/blue-marble-next-generation/), a cloudless picture of the whole Earth for each month, and take the colour of each
   biome from there. It is free of charge, and NASA asks to be credited. Look at the exact terms first.
2. **Let the lie of the land show in its colour**, not only in its shading: darker and greener hollows, paler crests, snow that stays in gullies, and patchy borders between biomes
   in place of smooth blends. World Orogen has notes on all of these.
3. **A realistic atmosphere** in place of the simple blue rim: [WebGPU sky](https://github.com/JolifantoBambla/webgpu-sky-atmosphere) (MIT).
4. **Fine detail learned from the real Earth**: [Terrain Diffusion](https://github.com/xandergos/terrain-diffusion) (MIT), and [Neural Earth](https://github.com/dunkean/neural-earth)
   (no licence found), which puts it on planets from World Orogen. It is slow without a good graphics card, so at most an option.

To test: a picture of the whole planet and one from close by, each beside a real satellite picture at the same scale.

## Later: a more lifelike sea floor

For the look of the satellite view only, also from World Orogen. On Earth faults break the ridges into pieces that do not line up, and leave long scars that run across the ocean.
Neither is drawn here. The age of the floor and the way it spread are known, so the scars can be drawn from them.

## Later: an optimization pass

A whole history takes 10 to 15 minutes on the default 120 km grid, on a four-core desktop from 2012.

1. **Measure first.** Find out which parts take the time on each grid, and speed those up on the processor.
2. **Use the graphics card where there is a suitable one.** The program must still run on the processor alone. Work that does the same for every
   cell suits a graphics card best. Rivers, where each cell waits for the ones above it, suit it least.
3. **To settle before starting:** graphics cards round numbers differently, and small differences grow into another history. So the same seed
   could give another planet on another computer. The tests against the Earth have to pass both ways.

## Later: the Moon

One effect of the Moon is in the model already: its tides slow the spin, from a day of 12.5 hours at the start to 24 today. The rest is missing.

1. **Tides on coasts.** They make mudflats, salt marshes and mangroves, and help to shape river deltas, which know only mud and waves here.
   How high the tide runs depends on the shape of each sea, so it has to be worked out for the continents of the moment. Mostly of use for the maps.
2. **A tilt that changes, and a planet without a moon.** The Moon keeps the Earth's tilt between about 22 and 24.5° (†). The model never changes the
   tilt, so in effect it assumes a moon. An option to leave the Moon out would let the seasons swing, and would let the day stay short.
3. **Tides that stir the deep sea.** They supply about half of the energy that mixes the deep ocean (†), which helps to carry heat towards the
   poles. The model's ocean is too simple to use this yet.

Left out on purpose:

- **Tidal heat inside the planet.** It is tiny today next to the 46 TW that the Earth loses (†).
- **The birth of the Moon.** It came about 4.5 billion years ago (†), and the history here starts 4 billion years ago.

## Far off: editing a planet by hand

An asteroid can be dropped on any place already, and the **Planet** tab changes heat, water, slab pull, erosion, sunlight, life and more, for a whole new planet or from the moment on
screen onward. This would build on both.

- **Shape a place.** Raise or lower land with a brush, or make a region warmer, colder, wetter or drier, and watch the history go on from there.
- **More values to tweak**, among them some that are fixed in the code today. Each needs limits within which the model still works.
- **Honest books.** Rock, water and heat that a hand adds or takes away come from nowhere. They have to be counted as such, so that the checks on mass and heat still hold for
  all the rest.
- **To settle:** whether land that was raised stays up. Without thicker crust below it, it would sink back, so a brush should add crust and not only height. In the same way a warmer
  region needs a cause that lasts, or its warmth is gone within one step.

## Last: a map of rocks and ores

A new map for people who build worlds, also from World Orogen. It keeps a record of what happened to each piece of crust, and works out from that which rock lies at the
surface and where copper, iron, coal and salt would be found. Much of what it needs is here already: the age of the crust, when mountains were last built, volcanoes,
and sand. Coal is worked out for each place too, but only the sum for the planet is kept. Missing are a record of where it was laid down, of old shallow and salty seas,
and of how deep the rock at the surface once lay. The physics would stay as it is.

- **It can be switched off.** With the ores off, nothing about them is recorded, worked out or saved, so a history costs no more than it does today. To test: the same
  seed gives exactly the same planet with them on and off.
- **In two parts.** Rock types, coal and salt come first. Copper, iron, tin and the rest follow only if that map proves worth having, since most of the work is in checking
  that each is about as common as on Earth.
- **What it costs**, estimated and not measured: a history a few percent slower at most, and saved planets about 15% larger.
