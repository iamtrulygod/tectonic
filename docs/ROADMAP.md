# Roadmap

What may come next, most useful first. Nothing here is built yet. † marks facts given from memory.

## Next: more plates, younger sea floor

The model has 20–27 plates where the most detailed count for the Earth has 52, and its sea floor is 82–106 million years old on
average instead of 64 (see [what does not match](MODEL.md#how-close-does-it-get)). The two may have one cause, which is being measured.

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
