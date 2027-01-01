# Roadmap

What may come next, most useful first. Nothing here is built yet. † marks facts given from memory.

## Set aside: higher land

**No longer needed:** land now stands [about 690 m high on 240 km cells and 780 on 120 km](results.md#rivers-that-cut-harder), where the Earth has about 650 m without its ice sheets.

The land was too low when this was tried: 545 m on average over the last billion years of four planets. Three remedies were tried one by one and together, each over whole histories, and none is better than what is built in:

- **[Squeezing the ground above trenches](results.md#squeezing-tried-and-left-out)** by a measured law leaves land as low as it was.
- **[Mud that builds new ground](results.md#mud-that-builds-new-ground-tried-and-left-out)** in front of coasts makes continents too large and too low. With squeezing they keep their size, but the land is still lower than now.
- **Squeezing as if plates came on faster** raises the land, and then the continents wear away and are lost, with new ground as without.

Which of these comes out hangs on 4 mm a year in the speed of plates, less than is known from measurements. So this waits for a new idea or a better number. The trials are kept on the branches `squeezing-trial`, `coasts-move-out` and `new-ground`, which are not on GitHub.
Collisions that push far inland, from the notes of [World Orogen](https://github.com/raguilar011095/planet_heightmap_generation), make mountains lower, not higher. Not tried yet: slabs that slide along flat under a continent and raise land far from the coast, as in the Rockies (†).

## Also open: shorter, faster trenches

Trenches now spread along quiet coasts. That brought the age of coasts and sea floor and the number of small plates closer to the Earth (measured in [results.md](results.md#quiet-coasts-and-trenches)).
Then the plates were held against those of the last 200 million years ([results](results.md#plates-through-time)). Faults now hold with a force instead of a drag, and that brought trenches a third of the way to their real length and half of the way to the speed at which plates really close there.
Still off, on twelve histories of 500 million years with 240 km cells:

| | Earth | Model |
|---|---|---|
| Length of all trenches, thousand km | [53–63](https://www.earthbyte.org/Resources/Pdf/Zahirovic_2015_Tectonic_speed_limits_plate_reconstructions.pdf) | 78, and [87 after whole histories](results.md#plates-through-time) |
| How fast plates close there on average, mm/yr | 55, worked out from [the area](https://earthref.org/ERR/77102) that goes down | 45 |
| Trenches that retreat towards the sea, % of length | [63–71](https://www.earthbyte.org/Resources/Pdf/Williams_etal_2015_Absolute_plate_motions_SZ_kinematics.pdf) | 63 |
| How fast trenches retreat on average, mm/yr | 11–15, by several studies | 7 |
| Speed of plates with few trenches, mm/yr | 44 | 26 |

- **[Small plates that spin and mud that greases trenches](results.md#small-plates-that-spin-and-mud-that-greases-trenches-tried-and-left-out)** were tried. The first changes nothing that can be measured, the second makes trenches longer.
- **Trenches that fall back.** Here a trench is the rim of the upper plate and goes only where that plate goes. Three ways were tried, and none is built in
  ([figures](results.md#quiet-coasts-and-trenches)): slabs that pull three times as hard on the plate above, with and without strips that tear off, and trenches with a motion of their own, where the slab
  pulls its hinge back and the mantle holds it. Whatever made trenches fall back faster also cost land, 4 to 6% of the planet, and the last made trenches longer and plates slower.
  - **Why land is lost:** no rock goes missing. Continents are stretched a little thinner and the sea stands higher, and much land lies just above it.
  - **A harder pull has no backing** either. The plate above gets 18% of the slab's pull here once friction is taken off. [Conrad and Lithgow-Bertelloni 2004](https://doi.org/10.1029/2004JB002991) (only the abstract was read) give
    30 to 40% of all force to the flow that sinking slabs stir up, but that flow draws both plates in alike, so 15 to 20% falls to the one above.
  - **What came of it:** the ground behind trenches is now thin and hot, and strips tear off there. That gives half as many small plates again and costs no land.
  - **Mud that builds new ground does not make up for it**, nor does squeezing, see the previous section.
  - The trials are kept on the branch `trenches-that-fall-back`, which is not on GitHub.

## Also open: how land wears down

[Rivers now cut harder](results.md#rivers-that-cut-harder), and mud, wear, height and flooding came close to the Earth's. What is left:

- **Too little dry land on 240 km cells.** 14% of land gets under 0.25 m of rain a year, against 20–33% on Earth and 20% on 120 km cells. With more shallow sea on the continents, more rain falls inland. So rain on land is what to look at, not the rivers.
- **Steep land should wear faster.** The steepest tenth gives 24% of all wear on 240 km cells and 37% on 120 km, against over half on Earth. Here wear grows in proportion to slope, and many real rivers answer more strongly.
  First to find out: what share the real Earth would give if its heights were averaged over cells as wide. That needs a small file of real heights.
- **Land on finer cells stands higher,** by about 90 m on 120 km than on 240 km, and wears down by a seventh more slowly. Stronger rivers changed its wear little, which is a first hint.

## Also open: low land when 240 km cells are halved

When the app halves its cells from 120 to 60 km, no land goes under ([what it was](results.md#low-land-when-the-cells-are-halved)). From 240 to 120 km, 1% of the planet's surface still does within 10 million years.

- **What is known:** the lost ground is low, less than 300 m above the sea, while high ground gains. It is not for lack of wear: [rivers now wear land down alike on any grid](results.md#rivers-that-wear-land-down-alike-on-any-grid), and as much land is lost.
- **The planet cools a little**, by 0.4 °C (sixteen planets with little land, from 480 to 240 km cells). Smaller cells have steeper slopes. So land wears down 45% faster after the halving, and takes up more CO₂. Not measured from 120 to 60 km.
- **Waves take less on finer cells**, by a quarter, because they come to hard rock sooner. Which grid is right is not known. On a real coast, how much of what waves take is loose, and how far inland does it come from?

Trenches are also drawn as shallow furrows now, a cell wide, since they hold only as much water as real ones. The pictures could give them their true narrow, deep axis.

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
| Erosion | [Landlab](https://github.com/landlab/landlab) | MIT | Many small parts. Landslides were there already: walls steeper than 35° slide. More of them are not needed for its height, which is about right. Still to look at: tidal marshes |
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

## Later: better coastlines

Six other projects were read for ideas about rivers and coasts, and our rivers held against real ones: [what came of it](results.md#rivers-next-to-real-ones).
They wind about as much as real ones. Still open:

- **Long ways round.** The ten largest real rivers that could be measured are a third longer for the land they drain than ours. Smaller ones match.
- **Rough ground.** [World Orogen](https://github.com/raguilar011095/planet_heightmap_generation) (GPL, so ideas only) turns a planet by half a cell and counts how much of the coast
  changes. That test is built here too. Coasts of made-up planets move by 0.08 cells, those of planets with a history by 0.18, and a quarter of their islands go
  ([results](results.md#flicker-in-replay)). Find out why their ground is so rough from cell to cell, and whether it should be.
- **Outlines that are a little too smooth.** Measured with a ruler of 120 km, simulated coasts are [a tenth shorter than real ones](MODEL.md#coasts). The maps draw a real coastline rightly, so it is the simulated land itself that lacks bays and
  headlands 100 to 500 km wide.
- **Ice ages that end.** They now [come by the ordinary rules](MODEL.md#ice-ages), with the real swings of the orbit. But none of them ends, Europe gets too little ice, and Asia and Alaska get ice where there was hardly any. What was [found on the way](results.md#ice-ages-by-the-ordinary-rules) points to three gaps:
  - **Rain in the far north and south.** Eastern Siberia gets 1.3 times and northern Canada 1.4 times the real amount, Antarctica 1.5 times, Greenland two thirds. This also makes Antarctica's ice too stubborn.
  - **How sheets collapse.** Real ones ended within 12,000 years. Ice that slid on soft mud, ran out in streams and broke off into lakes and sea had much to do with it. Here ice only melts at its rims.
  - **Iron in dust,** which fed plankton in the sea and took up another part of the CO₂.
- **Warm times.** Over their last 250 million years the planets average 13 °C with some 450 ppm of CO₂. The Earth had about [1000 ppm](https://pmc.ncbi.nlm.nih.gov/articles/PMC8251552/) for much of that time, and averaged [24 ± 5 °C](https://par.nsf.gov/servlets/purl/10587582) over the last 485 million. To find out: whether volcanoes give off too
  little CO₂, or rocks take up too much of it.
- **Seas and ice ages.** In each ice age the sea falls by some 120 m, and rivers carry their mud across the dry shelf to its edge. The model lets the sea fall for the ice alone, while waves and rivers only know its average stand (`waves.rs`), and there are no tides. To find out: how much deeper shelves would be, and what it does to the area of land.
- **Sand along the shore.** [Wegener](https://github.com/rygan-code/wegener) (MIT) builds beaches, spits, lagoons and islands of sand along the coast. They are a few km wide at most, so they would only show in the satellite view up close.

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

## Later: still faster

The program was measured and sped up on the processor: a step takes about half as long on the default grid, and [the planets are the same](results.md#speed) to the last bit.
Then the maps: the app only works out the one on screen. Four things are left.

1. **The graphics card: not worth it for now.** A quarter of the work in a step on 120 km cells has to be done in order: water comes down from the divides before the river
   below can be reckoned, hollows fill from the lowest up, and the global winds, currents and temperatures live on only 2,562 cells. A graphics card is slow at all of these. On one core they
   take 53 of the 112 thousandths of a second of a step. So even a card that did everything else in no time would make a step about twice as fast at best, and on 60 km cells it is the same.
   The price is high: all physics would exist twice, once for the processor and once for the card, and the card's language has no double precision, which the books of rock and water need.
   Cards also round differently, so the same seed would give another planet on another computer.
2. **Climate and ground side by side.** Rivers wait for the rain of the same step. If each took what the other gave one step earlier, they could run at the same time.
   An estimated quarter of the time would go. It gives other planets, so it needs the whole set of checks against the Earth.
3. **Do not calculate what is not used.** The maps [no longer do](results.md#speed). Look for the same in the simulation: quantities that only a map or a chart shows need no value at every step, only when a moment is kept.
4. **Faster tests.** Those of young planets now share two. Most other quick tests still make a planet of their own. Many must, since they change it by hand, but the longest are worth a look: those of landforms and coasts on the maps, and of rivers in a steady state.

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
