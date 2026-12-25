# Roadmap

What may come next, most useful first. Nothing here is built yet. † marks facts given from memory.

## Next: mud that builds new ground, then squeezed continents and faster trenches

Continents here are squeezed only where two of them collide, and the land is too low: 530 m on average over four whole histories, where the Earth has about 650 m without its ice sheets. Squeezing the plate above a trench was tried twice
and [left out for now](results.md#squeezing-tried-and-left-out). With forces measured in real places, continents keep their size over 4 billion years, but the land gets no higher, because trenches here are too slow. If the squeezing is told that they are as fast as the Earth's,
land gets high enough at first, and after 4 billion years only 5% of the surface is continent. Rock worn off high land goes down the trenches and never comes back. So, in this order:

1. **Mud that builds new ground.** Those who measured how fast continents shrink think that mud from worn mountains makes up for it: it settles on the sea floor off the coasts and becomes land again, about a quarter of all continental area in the last 500 million years
   ([Silver and others 2006](https://gsa.confex.com/gsa/2006AM/webprogram/Paper114655.html), a conference abstract). Here most mud that passes the shelf goes down the trenches. To look up first: how much really goes down, how much is scraped off, and how fast coasts build out.
2. **Then squeezing and faster trenches together** (next section), as each needs the other. The law of squeezing is ready on the branch `squeezing-trial`. Judge both by whole histories first: twice now, land was right after 300 to 500 million years and the continents were lost in the end.
3. **Perhaps later: slabs that slide along flat under a continent** and raise land far from the coast, as in the Rockies (†).

Collisions that push far inland, an idea from the notes of [World Orogen](https://github.com/raguilar011095/planet_heightmap_generation), were tried along with it: they make mountains lower, not higher.

## After that: shorter, faster trenches

Trenches now spread along quiet coasts. That brought the age of coasts and sea floor and the number of small plates closer to the Earth (measured in [results.md](results.md#quiet-coasts-and-trenches)).
Still off, on twelve histories of 500 million years with 240 km cells:

| | Earth | Model |
|---|---|---|
| Length of all trenches, thousand km | [62](https://www.earthbyte.org/?p=4326) | 89 |
| How fast plates close there on average, mm/yr | 55, worked out from [the area](https://earthref.org/ERR/77102) that goes down | 34 |
| How fast trenches retreat on average, mm/yr | 11–15, by several studies | 4 |
| Trenches that retreat towards the sea, % of length | [62–78](https://digitalcollections.anu.edu.au/items/f5d0d66f-9e7d-4e3b-b65f-01d99f5409be) | 59 |

About as much sea floor goes down as on Earth, but along more and slower trenches.

- **Trenches that fall back.** Here a trench is the rim of the upper plate and goes only where that plate goes. Three ways were tried, and none is built in
  ([figures](results.md#quiet-coasts-and-trenches)): slabs that pull three times as hard on the plate above, with and without strips that tear off, and trenches with a motion of their own, where the slab
  pulls its hinge back and the mantle holds it. Whatever made trenches fall back faster also cost land, 4 to 6% of the planet, and the last made trenches longer and plates slower.
  - **Why land is lost:** no rock goes missing. Continents are stretched a little thinner and the sea stands higher, and much land lies just above it.
  - **A harder pull has no backing** either. The plate above gets 15% of the slab's pull here. [Conrad and Lithgow-Bertelloni 2004](https://doi.org/10.1029/2004JB002991) (only the abstract was read) give
    30 to 40% of all force to the flow that sinking slabs stir up, but that flow draws both plates in alike, so 15 to 20% falls to the one above.
  - **What came of it:** the ground behind trenches is now thin and hot, and strips tear off there. That gives half as many small plates again and costs no land.
  - **So first** let mud build new ground (previous section). Then try this again together with squeezing: without it, faster trenches stretch continents thinner.

## Later: learn from other projects, field by field

Study each of these, compare it with what is done here, and write down what was learned, also where nothing was worth taking. Then try the best ideas on the same seeds and on
the map of the Earth, and keep only what helps. So far only descriptions and some of the code were read, and nothing was run. What each could improve is a guess until it is tested.

**First**, because they aim at faults that have been measured:

1. **Ocean currents: [cGENIE](https://github.com/derpycode/cgenie.muffin)** (MIT). Done, as far as it helps. A budget of salt made the heat that the seas carry clearly worse (see
   [MODEL.md](MODEL.md#ocean-currents)), since the rain over the oceans is not good enough for it. What came out of the comparison: each hemisphere sinks its own cold water, which brought
   Europe a degree closer to the truth.
2. **Climate: [CLIMBER-X](https://github.com/cxesmc/climber-x)** (GPL). Works out how mountains and warm or cold ground bend the winds into lasting highs and lows. Its idea was tried and does not
   help: mountains explain hardly any of how the real winds differ along a parallel, and walls of mountains made both winds and rain worse. The heat of rain explains most of it, but in this
   model it made wet places wetter and dry ones drier ([MODEL.md](MODEL.md#winds-and-the-water-cycle)). India and the warm eastern coasts stay too dry. What could still help is a coarse atmosphere that works out winds and rain together,
   run now and then for the continents of the moment. That is a large piece of work, and it is not known yet whether it would be fast enough.
3. **Coastlines: [CEM](https://github.com/csdms-contrib/cem)** (MIT). Done, as far as the size of the cells allows. CEM moves sand along the shore in cells of some 100 m and builds spits and capes, far below what a
   planet can hold. What it teaches for the maps: open sandy coasts are smooth. How ragged coasts are is now [measured on the real Earth](MODEL.md#coasts). Spits and lagoons could still be drawn when zoomed in.

**Then the rest:**

| Field | Project | Licence | What to look for |
|---|---|---|---|
| Water cycle | [WTM](https://github.com/KCallaghan/WTM) | GPL | Done, as far as it matters. Its question, how long groundwater holds water back, was answered with measurements: weeks, not half a year ([MODEL.md](MODEL.md#what-the-seasons-do-to-the-ground)). Water that flows underground from cell to cell is left out |
| Erosion | [Landlab](https://github.com/landlab/landlab) | MIT | Many small parts. Landslides were there already: walls steeper than 35° slide. More of them would lower the land, which is a quarter too low. Still to look at: tidal marshes |
| Ice | [Yelmo](https://github.com/palma-ice/yelmo) | GPL | How ice sheets flow |
| Impacts | [Cratermaker](https://github.com/MintonGroup/cratermaker) | GPL | The shapes of craters and how they wear down. Written in Rust |
| Plants | [BIOME4](https://github.com/jedokaplan/BIOME4) | GPL | Biomes worked out from the climate |
| Plants | [pyrealm](https://github.com/ImperialCollegeLondon/pyrealm) | MIT | How much plants grow |
| Air and carbon | [SCION](https://github.com/bjwmills/SCION) | none | A carbon cycle over geological time, to check the one here against |
| Fantasy map | [Nortantis](https://github.com/jeheydorn/nortantis) | AGPL | Done. The idea of mountains in ranges with hills at their feet came from it, no code |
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
  changes. That test is built here too. Coasts of made-up planets move by 0.08 cells, those of planets with a history by 0.18, and a quarter of their islands go
  ([results](results.md#flicker-in-replay)). Find out why their ground is so rough from cell to cell, and whether it should be.
- [SpaceSim](https://github.com/KosmmoSttars/spacesim) (MIT): rivers from orbit down to the ground.
- [Wegener](https://github.com/rygan-code/wegener) (MIT): winding rivers with islands and banks, and beaches and spits built by sand that waves carry
  along the shore.
- [worldgen](https://github.com/vnovak404/worldgen) (MIT): rivers traced on a map eight times finer than the land under them.
- [goSPL](https://github.com/geodels/gospl) and [fastscapelib](https://github.com/fastscape-lem/fastscapelib) (GPL): research programs for rivers,
  and in goSPL for mud and sand at sea.
- **Seas that rivers fill to the brim.** Of the simulated sea, 20% is shallower than 200 m, 5.6% shallower than 10 m, and most of that is filled right up to the surface (one planet, on 240 km cells). On Earth
  all shelves together are about 7% of the sea (†) and [60 m deep on average](https://education.nationalgeographic.org/resource/continental-shelf/). Far from the open ocean the model lets mud settle up to the
  surface, because no waves reach there (`free` in `surface.rs`). Real shelf seas have tides, and in each ice age the sea falls and rivers carry the mud across to the shelf's edge. To find out: which of these matters, and what it does to the area of land.

## Later: a better satellite view

**Clouds**: done, in `src/sky.rs`. A day of weather is made up to fit the climate. Storms stand where warmth changes fastest, whirls of all sizes lie between them, and the air above
each place is followed back for some days: where it has cooled, it is cloudy. Four kinds are drawn: fronts, towers, low sheets, and cells in cold air over warmer sea. Every region keeps
the share of cloud that its climate has. Learned from [World Orogen](https://github.com/raguilar011095/planet_heightmap_generation) (kinds of clouds) and Jan Wedekind's
[global cloud cover](https://www.wedesoft.de/software/2023/03/20/procedural-global-cloud-cover/) (whirls), and measured against a real
[map of clouds](https://clouds.duotronic.dev). Still missing:

1. **Hurricanes**, with an eye and bands of rain, over warm seas away from the equator.
2. **High veils**, thin and drawn out by the jet stream.
3. **Clouds close up.** From near the ground they are flat. [three-geospatial](https://github.com/takram-design-engineering/three-geospatial) (MIT) is the best looking, but by its own
   notes not made for views from space yet. [three-planet-clouds](https://github.com/rsteth/three-planet-clouds) (MIT) is small and new, and draws them around a whole planet.

**Ground, sea and air:**

1. **Measure the colours**: done, from NASA's [Blue Marble](https://science.nasa.gov/earth/earth-observatory/blue-marble-next-generation/). They follow rain, warmth, plants, rock, sand and wind,
   not biomes, and change as gradually as on the real Earth.
2. **Let the lie of the land show in its colour**, not only in its shading: darker and greener hollows, paler crests, snow that stays in gullies, and patchy borders between biomes
   in place of smooth blends. World Orogen has notes on all of these.
3. **A realistic atmosphere**: done, simply. Air scatters blue light most, hides the ground towards the rim, and glows beyond it. There is no red sunset at the edge of the night yet;
   [WebGPU sky](https://github.com/JolifantoBambla/webgpu-sky-atmosphere) (MIT) has one.
4. **Fine detail learned from the real Earth**: [Terrain Diffusion](https://github.com/xandergos/terrain-diffusion) (MIT), and [Neural Earth](https://github.com/dunkean/neural-earth)
   (no licence found), which puts it on planets from World Orogen. It is slow without a good graphics card, so at most an option.

To test: a picture of the whole planet and one from close by, each beside a real satellite picture at the same scale.

## Later: a more lifelike sea floor

For the look of the satellite view only, also from World Orogen. On Earth faults break the ridges into pieces that do not line up, and leave long scars that run across the ocean.
Neither is drawn here. The age of the floor and the way it spread are known, so the scars can be drawn from them.

## Later: an optimization pass

A whole history takes 10 to 15 minutes on the default 120 km grid, on a four-core desktop from 2012.

1. **Measure first.** Find out which parts take the time on each grid, and speed those up on the processor.
2. **Do not calculate what is not used.** The satellite view and the fantasy map are always worked out together, with clouds even if they are switched off. In a timelapse of the satellite view without clouds, the clouds and the paint of
   the fantasy map took a quarter to a half of the time for each picture (384 pixels to a side, `finish` in `atlas.rs`). Work them out when someone first looks at them. Then look for the same in the simulation: quantities that only
   a map or a chart shows need no value at every step, only when a moment is kept.
3. **Use the graphics card where there is a suitable one.** The program must still run on the processor alone. Work that does the same for every
   cell suits a graphics card best. Rivers, where each cell waits for the ones above it, suit it least.
4. **To settle before starting:** graphics cards round numbers differently, and small differences grow into another history. So the same seed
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
