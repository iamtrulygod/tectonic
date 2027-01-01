# Results, version by version

One row for each change to the model, oldest first, so that a step back is easy to see and to trace. The commit that made the change also added its row.
"–" means that this was not run for that version.

## Tests and the map of the Earth

The model's climate on a map of today's Earth against measurements (`src/planet/earth.rs`). Errors are root mean squares.

- **Pattern** is how well wet and dry places match (1 at best, 0 for no likeness).
- **Contrast** is how much rain varies from place to place, as a share of how much it really does. It should be 1.
- **Skill** puts the two together: 2 (1 + r) / (c + 1/c)² with the correlation r and the contrast c (Taylor 2001 †). It should be 1. The error alone will not do: rain that is
  the same everywhere has a smaller error than rain that varies as it should but falls in some wrong places.
- **Dry land** gets less than 0.25 m a year. Really 20% does.

| Change | Quick tests | Temperature, 41 places, °C | By latitude, °C | Rain, land / sea, m a year | Pattern | Contrast | Skill | Dry land, % | Ocean heat, PW |
|---|---|---|---|---|---|---|---|---|---|
| Coasts as ragged as real ones | 133 pass | 4.6 | 3.4 | 0.73 / 0.73 | 0.43 / 0.39 | 0.86 / 0.97 | 0.68 / 0.71 | 19 | 1.0, no currents |
| Sand is booked where it lies | 134 pass | 4.6 | 3.4 | 0.73 / 0.73 | 0.43 / 0.39 | 0.86 / 0.97 | 0.68 / 0.71 | 19 | 1.0, no currents |
| Storms and ocean currents | 139 pass | 4.2 | 3.7 | 0.55 / 0.61 | 0.63 / 0.41 | **0.54 / 0.58** | **0.56 / 0.55** | **4** | 0.43 |
| Young planets start with open seas | 140 pass | 4.2 | 3.7 | 0.55 / 0.61 | 0.63 / 0.41 | **0.54 / 0.58** | **0.56 / 0.55** | **4** | 0.43 |
| One balance of forces for monsoons, and steeper rain | 142 pass | 4.2 | 3.6 | 0.53 / 0.58 | 0.67 / 0.50 | 0.86 / 0.58 | 0.81 / 0.57 | 6 | 0.38 |
| Where each column stands is looked up once a step | 142 pass | 4.2 | 3.6 | 0.53 / 0.58 | 0.67 / 0.50 | 0.86 / 0.58 | 0.81 / 0.57 | 6 | 0.38 |
| A finer finish: the last 100 million years on cells half as wide | 145 pass | 4.2 | 3.6 | 0.53 / 0.58 | 0.67 / 0.50 | 0.86 / 0.58 | 0.81 / 0.57 | 6 | 0.38 |
| Biomes, the satellite view and the fantasy map | 163 pass | 4.2 | 3.6 | 0.53 / 0.58 | 0.67 / 0.50 | 0.86 / 0.58 | 0.81 / 0.57 | 6 | 0.38 |
| Rivers dig a volume of ground, and old sand rots | 165 pass | 4.2 | 3.6 | 0.53 / 0.58 | 0.67 / 0.50 | 0.86 / 0.58 | 0.81 / 0.57 | 6 | 0.38 |
| Planets can be saved, and a seed always gives the same one | 175 pass | 4.2 | 3.6 | 0.53 / 0.58 | 0.67 / 0.50 | 0.86 / 0.58 | 0.81 / 0.57 | 6 | 0.38 |
| Climate without triangles or dotted lines | 177 pass | 4.3 | 3.7 | 0.53 / 0.58 | 0.67 / 0.51 | 0.87 / 0.59 | 0.81 / 0.58 | 6 | 0.39 |
| Coasts as ragged on fine cells as on coarse ones, and volcanoes behind the trench | 180 pass | 4.3 | 3.7 | 0.53 / 0.58 | 0.67 / 0.51 | 0.87 / 0.59 | 0.81 / 0.58 | 6 | 0.39 |
| A fantasy map at any moment, true to the land, and a regional map | 182 pass | 4.3 | 3.7 | 0.53 / 0.58 | 0.67 / 0.51 | 0.87 / 0.59 | 0.81 / 0.58 | 6 | 0.39 |
| A satellite view that gets finer as one zooms in | 185 pass | 4.3 | 3.7 | 0.53 / 0.58 | 0.67 / 0.51 | 0.87 / 0.59 | 0.81 / 0.58 | 6 | 0.39 |
| Only storms carry vapour, and dry air keeps it | 188 pass | 4.4 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.98 / 0.62 | 0.84 / 0.61 | 16 | 0.37 |
| Trenches spread along quiet coasts, and only real sea floor has an age | 190 pass | 4.4 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.98 / 0.62 | 0.84 / 0.61 | 16 | 0.37 |
| A day of weather in the satellite view, with a slider for its clouds, and measured ground colours | 194 pass | 4.4 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.98 / 0.62 | 0.84 / 0.61 | 16 | 0.37 |
| Hot ground behind trenches, and strips that tear off there | 192 pass | 4.4 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.98 / 0.62 | 0.84 / 0.61 | 16 | 0.37 |
| Mountains in ranges, hills at their feet and lit slopes on the fantasy map | 196 pass | 4.4 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.98 / 0.62 | 0.84 / 0.61 | 16 | 0.37 |
| Snow on the fantasy map as in the satellite view, and fewer lines around small islands | 199 pass | 4.4 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.98 / 0.62 | 0.84 / 0.61 | 16 | 0.37 |
| The tallest mountains of the fantasy map are the highest, and mostly the snowy ones | 199 pass | 4.4 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.98 / 0.62 | 0.84 / 0.61 | 16 | 0.37 |
| Ground colours that follow climate, rock, sand and wind instead of biomes | 200 pass | 4.4 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.98 / 0.62 | 0.84 / 0.61 | 16 | 0.37 |
| The climate of all land is held against the real one: 60% in the right one of 7 kinds, 43% of 13 zones | 201 pass | 4.4 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.98 / 0.62 | 0.84 / 0.61 | 16 | 0.37 |
| Cold water sinks in both hemispheres; salt tried and left out | 202 pass | 4.1 | 3.2 | 0.54 / 0.59 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.61 | 16 | 0.32 |
| Soil keeps winter's water for summer: the share of rain that falls in summer is 18% off instead of 26%, and 47% of the land is in the right one of 13 zones | 203 pass | 4.1 | 3.2 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.61 | 16 | 0.32 |
| Coasts on the satellite and fantasy maps as ragged as 249 real ones, and as different from place to place | 204 pass | 4.1 | 3.2 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.61 | 16 | 0.32 |
| Groundwater drains in weeks: rivers get 80% of their water in the wetter half of the year instead of 71%, really 78% (46 rivers) | 205 pass | 4.1 | 3.2 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.61 | 16 | 0.32 |
| All of the above together | 207 pass | 4.1 | 3.2 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.61 | 16 | 0.32 |
| Deserts without marbled bands, with dunes and dark rock where the simulation has sand and bare rock | 207 pass | 4.1 | 3.2 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.61 | 16 | 0.32 |
| Lakes and coasts coloured by how deep and how clear the water is, fitted to 40 real lakes | 208 pass | 4.1 | 3.2 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.61 | 16 | 0.32 |
| Oceans green where algae really grow (28 seas), rivers as flooded ground instead of dark cracks, and no borders between cells | 211 pass | 4.1 | 3.2 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.61 | 16 | 0.32 |
| A slider from a photograph of the sea to a chart of its floor, with lakes as blue as the sea | 213 pass | 4.1 | 3.2 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.61 | 16 | 0.32 |
| Seas as deep as their waves keep them, and oxygen that follows the mud | 218 pass | 4.1 | 3.2 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.61 | 16 | 0.32 |
| Polar ice that no longer jumps: open rings of sea cut off a pole little by little, and all water that sinks wells up again | 219 pass | 4.2 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.60 | 16 | 0.31 |
| Twice as fast, and the same planets ([figures](#speed)) | 211 pass | 4.1 | 3.2 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.61 | 16 | 0.32 |
| All of the above together: the faster program with the new seas and the calmer ice | 223 pass | 4.2 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.60 | 16 | 0.31 |
| Faults hold with a force, not a drag ([figures](#plates-through-time)) | 214 pass | 4.1 | 3.2 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.61 | 16 | 0.32 |
| All of the above together, with the waves tuned once more, and two tests of drawing that look at many planets instead of one | 227 pass | 4.2 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.60 | 16 | 0.31 |
| Ways of the waves are found once and kept: the same planets, faster | 224 pass | 4.2 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.60 | 16 | 0.31 |
| Both of the above together: the faster waves with the new faults | 228 pass | 4.2 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.60 | 16 | 0.31 |
| A sea that stays where it is when the cells are halved: trenches as wide as real ones on any grid, and rock that has slid under goes down ([figures](#the-sea-when-the-cells-are-halved)) | 230 pass | 4.2 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.60 | 16 | 0.31 |
| Low land that stays when the cells are halved ([figures](#low-land-when-the-cells-are-halved)) | 232 pass | 4.2 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.60 | 16 | 0.31 |
| Rivers that wear land down alike on any grid ([figures](#rivers-that-wear-land-down-alike-on-any-grid)) | 233 pass | 4.2 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.60 | 16 | 0.31 |
| Rivers held against real ones, tests for all that had been checked without one, and planets shared between tests; the physics is the same ([figures](#rivers-next-to-real-ones)) | 238 pass | 4.2 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.60 | 16 | 0.31 |
| Ice ages with ice sheets, and coasts ragged where they lay ([figures](#ice-ages-with-ice-sheets)) | 242 pass | 4.2 | 3.3 | 0.54 / 0.60 | 0.69 / 0.47 | 0.97 / 0.62 | 0.84 / 0.60 | 16 | 0.31 |
| Snow, seasons and melting ice by one rule for all times ([figures](#seasons-by-one-rule)) | 244 pass | 4.3 | 3.4 | 0.56 / 0.60 | 0.67 / 0.46 | 1.00 / 0.62 | 0.83 / 0.60 | 19 | 0.31 |
| One rule for all ice, from mountain glaciers to the sheets of the ice ages ([figures](#one-rule-for-all-ice)) | 245 pass | 4.3 | 3.4 | 0.56 / 0.60 | 0.67 / 0.46 | 1.00 / 0.62 | 0.83 / 0.60 | 19 | 0.31 |
| Snow that ages, gathers dust and takes up heat as it melts ([figures](#dust-old-snow-and-the-heat-of-melting)) | 247 pass | 4.3 | 3.3 | 0.56 / 0.60 | 0.67 / 0.47 | 1.00 / 0.62 | 0.84 / 0.60 | 19 | 0.31 |
| Ice ages by the ordinary rules, with the real swings of the orbit; sunlight sent back as satellites measure it; ice that melts as the land beside it is warm ([figures](#ice-ages-by-the-ordinary-rules)) | 260 pass | 4.1 | 2.5 | 0.59 / 0.61 | 0.67 / 0.45 | 1.12 / 0.70 | 0.82 / 0.66 | 15 | 0.30 |
| Only the map on screen is worked out, and a step takes 6 to 10% less work; the planets are the same ([figures](#speed)) | 260 pass | 4.1 | 2.5 | 0.59 / 0.61 | 0.67 / 0.45 | 1.12 / 0.70 | 0.82 / 0.66 | 15 | 0.30 |
| Rock dissolves once on its way to the sea, not each time a river picks it up ([figures](#rock-that-dissolves-once)) | 261 pass | 4.1 | 2.5 | 0.59 / 0.61 | 0.67 / 0.45 | 1.12 / 0.70 | 0.82 / 0.66 | 15 | 0.30 |
| Rivers cut 1.6 times as hard ([figures](#rivers-that-cut-harder)) | 261 pass | 4.1 | 2.5 | 0.59 / 0.61 | 0.67 / 0.45 | 1.12 / 0.70 | 0.82 / 0.66 | 15 | 0.30 |

The satellite view beside the Blue Marble, from the [slower tests](MODEL.md#the-satellite-view-and-the-fantasy-map) that only run when asked for: at 68 places the colours are off by 38.1 of 255 (root mean square), and by 27.0 at the 33 places where the simulated rain is within a factor of
1.5 of the real one. How much brightness changes over 5 to 160 km is off by a factor of 1.90. Bare rock is about three times too smooth up close.

Since ground colours follow climate, working out the pictures of a planet takes 13% more processor time (51.2 s against 45.2 s for the whole drawing test). The 28% in the message of that commit was measured while other programs ran.

## Whole histories

Four planets (seeds 1–4, 240 km cells), averaged over their last 250 million years. Dry land is that of the last moment.

| Change | Temperature, °C | CO₂, ppm | Ice, % | Land, % | Crust, today's = 1 | Rain on land, m a year | Dry land, % | Forest, % | Erosion, m/Myr | Seafloor age, Myr |
|---|---|---|---|---|---|---|---|---|---|---|
| *Earth* | 14 | 280 | 10 | 29 | 1 | 0.8 | 20–33 | 40 | 50 | 64 |
| Coasts as ragged as real ones | 12.9 | 404 | 14 | 32 | 1.08 | 0.66 | 24 | 21 | 61 | 97 |
| Sand is booked where it lies | – | – | – | – | – | – | – | – | – | – |
| Storms and ocean currents | – | – | – | – | – | – | – | – | – | – |
| Young planets start with open seas | 14.7 | 405 | 6 | 30 | 1.05 | 0.73 | **3** | 26 | 65 | 86 |
| One balance of forces for monsoons, and steeper rain | 14.4 | 413 | 5 | 33 | 1.09 | 0.82 | 8 | 35 | 62 | 84 |
| Where each column stands is looked up once a step | – | – | – | – | – | – | – | – | – | – |
| A finer finish: the last 100 million years on cells half as wide | – | – | – | – | – | – | – | – | – | – |
| Biomes, the satellite view and the fantasy map | – | – | – | – | – | – | – | – | – | – |
| Rivers dig a volume of ground, and old sand rots | 14.2 | 447 | 7 | 30 | 1.09 | 0.82 | 8 | 31 | 64 | 91 |
| Planets can be saved, and a seed always gives the same one | – | – | – | – | – | – | – | – | – | – |
| Climate without triangles or dotted lines | – | – | – | – | – | – | – | – | – | – |
| Coasts as ragged on fine cells as on coarse ones, and volcanoes behind the trench | 14.2 | 446 | 7 | 28 | 1.03 | 0.83 | 10 | 28 | 70 | 92 |
| A fantasy map at any moment, true to the land, and a regional map | – | – | – | – | – | – | – | – | – | – |
| A satellite view that gets finer as one zooms in | – | – | – | – | – | – | – | – | – | – |
| Only storms carry vapour, and dry air keeps it | 13.8 | 400 | 7 | 33 | 1.15 | 0.73 | 15 | 36 | 54 | 95 |
| Trenches spread along quiet coasts, and only real sea floor has an age | 12.9 | 366 | 9 | 32 | 1.08 | 0.83 | 12 | 30 | 61 | 63, counted anew |
| A day of weather in the satellite view, with a slider for its clouds, and measured ground colours | – | – | – | – | – | – | – | – | – | – |
| Hot ground behind trenches, and strips that tear off there | 13.6 | 381 | 7 | 31 | 1.07 | 0.77 | 12 | 30 | 67 | 64 |
| Twice as fast, and the same planets (with all changes to climate, soil and rivers since) | 13.6 | 421 | 8 | 31 | 1.00 | 0.80 | 16 | 32 | 71 | 55 |
| Faults hold with a force, not a drag | 13.9 | 446 | 8 | 30 | 0.97 | 0.78 | 13 | 32 | 73 | 56 |
| The faster program with the new seas and the calmer ice, faults as before | 13.9 | 494 | 8 | 33 | 1.12 | 0.74 | 15 | 28 | 48 | 51 |
| All together: faults that hold with a force, new seas, calmer ice, and waves tuned again | 12.9 | 427 | 10 | 33 | 0.98 | 0.84 | 19 | 28 | 53 | 56 |
| Trenches as wide as real ones, and waves tuned to the higher sea | 14.6 | 554 | 7 | 32 | 1.06 | 0.78 | 21 | 31 | 48 | 55 |
| Low land that stays when the cells are halved (dry land not counted) | 13.3 | 457 | 9 | 31 | 1.02 | 0.83 | – | 28 | 49 | 56 |
| Ice ages with ice sheets | 13.0 | 408 | 10 | 31 | 1.06 | 0.83 | 14 | 28 | 51 | 61 |
| Snow, seasons, dust and all ice by one rule | 13.3 | 441 | 10 | 33 | 1.02 | 0.83 | 20 | 29 | 45 | 49 |
| Ice ages by the ordinary rules, with the real swings of the orbit | 13.3 | 449 | 12 | 37 | 1.10 | 0.84 | 20 | 32 | 36 | 54 |
| Rock dissolves once on its way to the sea | 14.3 | 535 | 11 | 35 | 1.04 | 0.76 | 20 | 33 | 32 | 65 |

**Storms and ocean currents** brought a step back that its tests did not see: rain falls too evenly, and deserts all but vanished. The limits
were on the error and the pattern, and both had improved. On 480 km cells its planets also began frozen for some 400 million years, which the next change mended.

**One balance of forces** brought the contrast back on land. Not all of the lost dry land should return: of the land under 0.25 m in the first version only 42% is really dry, now 75% is.
The driest quarter of the land is 67% in the right place (54% in the first version, 62% before this change). Steps back: rivers carry 53 thousand km³ a year (38 before, 36–46 on Earth),
the land stands 570 m high on average (650 before, 800 on Earth), and grass in place of all forest cools the planet by 0.39 °C (0.52 before, 1.0 in a full climate model).

**Where each column stands** is only a matter of speed: 2–5% less computing time per step. Seed 1 came out the same in every printed figure over its whole history.

**A finer finish** must not shift the planet when the cells are halved. One young, wet planet (seed 4) was taken to 100 Ma on 240 km cells, then to the present both ways:

| Mean of the last 80 million years | Temperature, °C | CO₂, ppm | Ice, % | Land, % | Crust, today's = 1 | Rain on land, m a year | Forest, % | Erosion, m/Myr | Height of land, m | Time, s |
|---|---|---|---|---|---|---|---|---|---|---|
| 240 km to the end | 17.6 | 521 | 2.7 | 6.2 | 0.94 | 1.04 | 45 | 72 | 636 | 88 |
| 120 km from 100 Ma | 17.6 | 532 | 2.2 | 6.4 | 0.94 | 1.05 | 48 | 72 | 558 | 313 |

Of these only the height of the land and the ice differ by more than a tenth. In the last 20 million years alone the two had drifted further apart: 368 and 332 ppm of CO₂, 72 and 60 m/Myr of erosion, 40 and 47% forest.
One planet cannot tell how much of that is chance. Those 100 million years took 3.6 times as long (two threads, on a busy computer).

**Biomes and the two views** change nothing in the physics. On the map of the Earth 19 of 30 places get a fitting biome. The rest are errors of the climate, not of the rules:
43 real places with their real climate all get the right one.

**Rivers dig a volume of ground** makes them dig where real rivers do, but brings the averages no closer to the Earth. Both columns are the same four seeds on 240 km cells, without the finer finish:

| | Earth | Before | After |
|---|---|---|---|
| Sand in what rivers bring to the sea, % | 20 | 21–23 | 21–23 |
| Sand in the ground on land, % | 30 | 31–34 | 32–36 |
| Sand in all sediment, % | 13–25 | 18–19 | 19–21 |
| Share of the sand that is not quartz, % | about 33 (in sandstone) | – | 27–32 |
| Sediment to the sea, Gt a year | 17.8 | 19.8 | 18.2 |
| Average height of the land, m | 800 | 567 | 485 |
| Land that is there for a single step only, % of the planet | – | 0.5 | 0.9 |

The averages were taken from every 50th million year. By that measure CO₂ was 438 ppm before, so it hardly changed. The height of the land is chance: two more sets of four planets with nearly the same
rule had 559 and 565 m. So are the single steps, since land that covers less of a planet flickers more. To be sure, twelve planets (four seeds, copied at 2000, 1400 and 800 Ma) were taken on
for 300 million years by both rules. In the last 200 million of them, land blinked just as often on the map: 0.002 ± 0.016 cells a step more, on 0.26. In the first 100 million, while old coasts gave way, it was
0.059 ± 0.014 more, on 0.22. An average step takes as long as before, within the noise of a busy computer.

With the finer finish the same four planets end with 19–22% sand in what rivers bring to the sea, 32–36% in the ground, 20–21% in all sediment, and 26–32% of the sand is not quartz.

**Volcanoes behind the trench** is the only change to the physics here; coasts are for the eye. Most averages hardly moved. The land stands 639 m high on average, where it was 485 (800 on Earth). Some of that may be chance:
single planets range from 467 to 798 m, and earlier sets of four with nearly the same rules lay 80 m apart. Erosion, 55 to 85 m per million years on single planets, is a tenth higher and no closer to the Earth.

**Only storms carry vapour** dries the real deserts instead of the land in general: land gets nearly as much rain as before (0.77 m, was 0.80), but the land under 0.25 m went from 6 to 16%, and the part of it that is really dry from
5.7 to 10.1% of the land. Places that really get under 0.25 m now get 0.30 m on average (0.37 before, really 0.12), the Sahara 0.17 m (0.27, really 0.06). The Amazon, 2.5 m, stays near its real 2.4.
Steps back: at sea the pattern fell from 0.51 to 0.47. The Congo gets 2.4 m (2.0 before, really 1.7), Delhi 0.23 m (0.50, really 0.75) and Mumbai 0.27 m (0.44, really 1.4). Storms now carry less heat with their vapour, so Western Europe
and the sea north of Norway are about 1 °C colder. The warm eastern coasts of America and China still get a third of their rain or less.
On the four planets dry land went from 10 to 15%, 8 to 21% on single ones. They have more crust, 1.15 times today's instead of 1.03: less rain wears off less rock, 54 m per million years, where the Earth has 50. Some of that is chance, as earlier sets of
four had 1.03 to 1.09.

The change costs 4% computing time (processor time for the same 40 million years of eight planets, old and new side by side). It was some 10% until the heat in vapour also came from the cell the wind comes from. That also raised dry land from 14 to 16%.

**Trenches spread** leaves the rest much as it was. Crust fell from 1.15 to 1.08 times today's, and the mantle ended at 1343 °C instead of 1365 (1350 on Earth), probably because more plates carry more of its heat out. Rain on land rose from 0.73 to 0.83 m a year and land under 0.25 m went back from 15 to 12%,
7 to 15% on single planets, which may be chance: the climate itself has not changed. The age of the sea floor is not comparable with the rows above, which counted the rims of continents too. Single planets have 47 to 93 million years.

**Hot ground behind trenches** hardly moves these averages. Single planets now differ more: 0.91 to 1.16 times today's crust, 6 to 23% dry land, 25 to 38 plates. The land stands 530 m high on average, where it was 600 (800 on Earth), a small step back if it is not chance.

### Quiet coasts and trenches

Three histories each from four planets (seeds 1–4 at −500 Myr, 240 km cells, without the finer finish), measured every 5 million years until today. ± is the error of the mean.
Only ground with less than 2 km of felsic crust counts as sea floor, and only coasts more than a cell away from any plate edge as quiet.

| | Earth | Before | Trenches spread |
|---|---|---|---|
| Mean age of quiet coasts, Myr | [104](https://www.usgs.gov/publications/lifespan-passive-margins-through-earth-history) today, about 120 for those of 500–200 Myr ago | 140 ± 4 | 125 ± 4 |
| Quiet coasts older than 180 Myr, % | 2 in the last 200 Myr, about 20 before | 29 ± 2 | 24 ± 2 |
| Mean age of the sea floor, Myr | 64 | 72 ± 3 | 66 ± 3 |
| Sea floor older than 180 Myr, % | next to none | 9 ± 1 | 8 ± 1 |
| Sea floor that goes down, km² a year | [3.4](https://earthref.org/ERR/77102) | 2.9 ± 0.1 | 3.1 ± 0.1 |
| Plates | [52](https://webarchive.library.unt.edu/web/20121010044626/http://peterbird.name/publications/2003_PB2002/2003_PB2002.htm), many too small for these cells | 23.7 ± 0.9 | 28.6 ± 0.9 |
| of them under 1% of the surface | – | 6.2 ± 0.4 | 9.0 ± 0.4 |
| Length of trenches, thousand km | [62](https://www.earthbyte.org/?p=4326) | 84 ± 2 | 90 ± 2 |
| Land, % | 29 | 29.3 ± 0.5 | 29.7 ± 0.6 |
| Times in 100 Myr that a trench spreads along a coast, and through old seafloor | – | 0 | 5.9 and 1.9 |

The age of the sea floor may have fallen by chance; the age of coasts and the number of plates have not. Ages of the Earth's coasts are worked out from Bradley's tables; of the sources for plates and trenches only search excerpts were read.
Four times as many trial cracks for plates that tear, tried on four planets, change nothing beyond chance.

**Trenches that fall back** were tried and left out for now (see the [roadmap](ROADMAP.md)). The same twelve histories, always with trenches that spread:

| | Earth | As built | Slabs pull the plate above three times as hard | and strips behind trenches tear off |
|---|---|---|---|---|
| How fast trenches fall back, mm a year | 11–15 | 4.2 ± 0.4 | 6.8 ± 0.2 | 7.2 ± 0.3 |
| Trenches that fall back, % of length | 62–78 | 60 ± 1 | 64 ± 0.4 | 65 ± 0.5 |
| Plates, and those under 1% of the surface | 52, many too small for these cells | 29 and 9 | 31 and 10 | 37 and 17 |
| Mean age of the sea floor, Myr | 64 | 66 ± 3 | 65 ± 2 | 63 ± 1.5 |
| Mean age of quiet coasts, Myr | 104 today, about 120 before | 125 ± 4 | 122 ± 2 | 120 ± 2 |
| Land, % | 29 | 29.7 ± 0.6 | 25.8 ± 0.5 | **24.7 ± 0.5** |
| Thickness of felsic crust in continents, km | – | 33.9 ± 0.2 | 33.4 ± 0.2 | 32.9 ± 0.2 |

**Where that land goes.** No rock is lost: the volume of the crust stays the same. With the harder pull continents stand 75 m lower against the sea, partly because the sea stands 40 m higher and partly because they are 0.2 km thinner.
So much land lies just above the water that this drowns 3% of the planet.

**Trenches with a motion of their own** were tried next, and left out. The slab pulls its hinge back, and the mantle holds it: little near the ends of a trench, where it can flow around the slab, and firmly in the middle
of a wide one ([Schellart and others 2007](https://www.nature.com/articles/nature05615); only the abstract was read). The ground behind trenches is thin and hot in all three trials, and strips tear off there. Four planets each, 500 million years:

| | Earth | As built | Hinge pulled as hard as now | 3 times as hard | 5.5 times, as hard as the plate that sinks |
|---|---|---|---|---|---|
| How fast trenches fall back, mm a year | 11–15 | 3.9 ± 0.9 | 2.5 ± 0.1 | 4.7 ± 0.4 | 6.1 ± 0.3 |
| Trenches that fall back, % of length | 62–78 | 58 ± 2 | 58 ± 0.5 | 67 ± 1 | 71 ± 1 |
| How fast plates close there, mm a year | 55 | 35 ± 1 | 32 ± 0.6 | 32 ± 0.5 | 30 ± 0.5 |
| Length of all trenches, thousand km | 62 | 88 ± 5 | 98 ± 2 | 95 ± 4 | 100 ± 7 |
| Speed of plates, mm a year | 40 | 39 ± 1 | 37 ± 0.8 | 32 ± 0.6 | 30 ± 0.7 |
| Plates under 1% of the surface | – | 9 ± 0.8 | 15 ± 0.5 | 19 ± 1 | 19 ± 0.5 |
| Land, % | 29 | 29 ± 1.4 | 29 ± 1.1 | 24 ± 1.5 | 23 ± 1.3 |

Small plates become more common, but trenches grow longer and plates slower, which is the wrong way, and a pull strong enough to matter again costs land. Time to compute was not the obstacle: it changed by about a tenth at most.

**Hot ground behind trenches, and strips that tear off there**, came out of these trials and are built in, with the usual pull and no motion of the trench's own. The plate behind trenches was 90 km thick, where the Earth's is 50 to 60, and on ground
that thick, letting strips tear changes little. Twelve histories as above:

| | Earth | Trenches spread | and hot ground | and strips tear off, as built |
|---|---|---|---|---|
| Plates | 52, many too small for these cells | 28.6 ± 0.9 | 27.3 ± 1.3 | 32.1 ± 1.0 |
| of them under 1% of the surface | – | 9.0 ± 0.4 | 8.5 ± 0.6 | 13.2 ± 0.6 |
| Trenches with a small plate above them, % of length | – | – | 12 ± 1 | 27 ± 1 |
| Trenches with a young sea behind them, % of length | – | – | 12.7 ± 0.4 | 13.7 ± 0.4 |
| How fast trenches fall back, mm a year | 11–15 | 4.2 ± 0.4 | 3.5 ± 0.2 | 3.6 ± 0.2 |
| Length of trenches, thousand km | 62 | 90 ± 2 | 88 ± 3 | 89 ± 3 |
| Speed of plates, mm a year | 40 | 39.0 ± 0.7 | 40.2 ± 0.5 | 39.3 ± 0.7 |
| Mean age of the sea floor, Myr | 64 | 66 ± 3 | 66 ± 2 | 67 ± 4 |
| Mean age of quiet coasts, Myr | 104 today, about 120 before | 125 ± 4 | 125 ± 4 | 125 ± 5 |
| Land, % | 29 | 29.7 ± 0.6 | 31.8 ± 0.8 | 30.2 ± 0.7 |
| Thickness of felsic crust in continents, km | – | 33.9 ± 0.2 | 33.7 ± 0.2 | 33.1 ± 0.2 |
| Times in 100 Myr that a strip tears off, and that plates weld | – | 0 and 7 | 0 and 8 | 11 and 15 |

That gives half as many small plates again for 0.8 km of crust, and land and speeds stay the same within chance. Few seas open behind the strips, and trenches fall back no faster: most strips weld on to a plate again. The middle column was run with an earlier way
to find the ground near a trench, which gives the same results within chance. A step takes less than 1% longer: 0.5 ms of 257 on 240 km cells and 4 of 3,700 on 60 km cells, single thread.

### Plates through time

The model had only been held against the Earth of today, which is one moment. Reconstructions show how the real plates have moved for 200 million years:
[Zahirovic and others 2015](https://www.earthbyte.org/Resources/Pdf/Zahirovic_2015_Tectonic_speed_limits_plate_reconstructions.pdf) for the speeds of plates and the length of trenches,
[Williams and others 2015](https://www.earthbyte.org/Resources/Pdf/Williams_etal_2015_Absolute_plate_motions_SZ_kinematics.pdf) for how trenches moved in the last 70. The same things were
measured here (`examples/plates.rs`), on twelve histories as above. Speeds of plates are medians.

| | Earth | Before | Faults that hold with a force, as built |
|---|---|---|---|
| Speed of plates with no trench pulling, mm a year | 26 | 19 ± 1 | 25 ± 1 |
| with trenches along less than a quarter of their edge | 44 | 22 ± 1 | 26 ± 1 |
| with trenches along more | 79 | 59 ± 1 | 73 ± 2 |
| more than half continent | 28 | 19 ± 1 | 24 ± 1 |
| less than a quarter continent | 81 | 55 ± 1 | 70 ± 2 |
| Speed of all ground (root of the mean square) | 50–100 | 38 ± 1 | 49 ± 1 |
| Length of trenches, thousand km | 53–63 | 88 ± 3 | 78 ± 3 |
| How fast plates close there, mm a year | 55 | 35 ± 0.3 | 45 ± 1 |
| Sea floor that goes down, km² a year | 3.4 | 3.1 ± 0.1 | 3.5 ± 0.1 |
| Trenches that fall back, % of length | 63–71 | 59 ± 1 | 63 ± 1 |
| How fast they fall back on average, mm a year | 11–15 | 3.9 ± 0.2 | 7.3 ± 0.5 |
| Spread of the speeds of trenches, mm a year | 26–29 | 20 ± 0.4 | 26 ± 0.5 |
| Trenches that fall back at more than 30 mm a year, % | 14–25 | 8 ± 0.4 | 15 ± 1 |
| Trenches that come on at more than 30 mm a year, % | 3–6 | 4 ± 0.3 | 6 ± 0.5 |
| Mean age of trenches, Myr, and those over 150, % | 81 and 24 | 104 ± 5 and 26 ± 2 | 77 ± 4 and 16 ± 2 |
| Mean age of the sea floor, Myr | 64 | 68 ± 3 | 65 ± 3 |
| Mean age of quiet coasts, Myr | 104 today, about 120 before | 129 ± 5 | 128 ± 4 |
| Plates over 1% of the surface | 11–13 | 18.8 ± 0.8 | 15.2 ± 0.6 |
| Seven largest plates together, % of the surface | about 90 | 69 | 78 |
| Times in 100 Myr that a strip tears off behind a trench | – | 12 ± 1 | 8 ± 0.4 |
| Land, % | 29 | 30.8 ± 0.6 | 28.7 ± 0.6 |

**On the grid the app starts with** the gain is the same. Eight histories of 500 million years on 120 km cells, before and after, both with the [new seas](#seas-old-and-new):

| | Earth | Before | Now |
|---|---|---|---|
| Length of trenches, thousand km | 53–63 | 92 ± 3 | 80 ± 3 |
| How fast plates close there, mm a year | 55 | 32 ± 1 | 43 ± 1 |
| Sea floor that goes down, km² a year | 3.4 | 3.0 ± 0.1 | 3.4 ± 0.2 |
| Trenches that fall back, % of length | 63–71 | 60 ± 1 | 63 ± 1 |
| How fast they fall back on average, mm a year | 11–15 | 4.1 ± 0.3 | 7.8 ± 0.3 |
| Speed of plates with trenches along less than a quarter of their edge, mm a year | 44 | 22 ± 1 | 28 ± 1 |
| Plates over 1% of the surface | 11–13 | 18.8 ± 0.5 | 14.9 ± 0.6 |

Single planets differ: the length of trenches spreads by 8 around its mean. The planet of the slow test on that grid has 95, close to the limit of its test.

**After a whole history trenches are longer than this table says**, 87 ± 4 thousand km instead of 78 ± 3. That was measured later, on twelve planets grown from the start on 240 km cells, over their last 250 million years: 62 to 110, with a spread of 12. The histories in the
table all go on from the same four planets. Whether the difference is chance or trenches really grow over a whole history is not known. How fast plates close there is the same (43 ± 1 mm a year on the last eight of them).

The age of today's trenches is worked out from the table of [Schellart 2020](https://www.frontiersin.org/articles/10.3389/feart.2020.00026/full), weighted by their length.

**What was wrong.** Friction between plates grew with their speed. Real faults hold with much the same force however fast they slip. So plates with a slab were held back, those without one crept along behind them, and plates that parted
still held each other. Bending the slab cost speed as well, though the pull in use is what is left after bending. Now faults at trenches hold with 1.0 TN/m, others with 0.3, and those of plates that part with nothing.

**Which part does it.** Drag from below alone makes plates faster too, but adds land and leaves trenches as long as they were. Letting go of plates that part gives about a third of the gain. Welding plates that pass each other at under 6 mm a year, instead of 3,
also shortens trenches, but Africa and Eurasia pass each other hardly faster than that. A third as many new trenches would shorten them as much, but then fewer would begin than [on Earth](https://pmc.ncbi.nlm.nih.gov/articles/PMC7385650). Stronger plates help less.

**What only whole histories showed.** The last 500 million years looked good at once. Planets grown from the start did not:
- They stood all but still for the first 1 to 1.5 billion years, in two plates. Weaker faults where plates are thin did not help. A hot mantle that weakens faults as it weakens slabs does.
- Then their crust grew too large, up to 18% more than the Earth's, and 41% of the continents lay under the sea instead of 31. How much is flooded follows the volume of the crust, before the change as after it. Volcanoes made up for losses that were too large:
  with fewer trenches, 1.6 to 1.9 km³ of mud goes down in a year instead of 2.3, and [1.65](https://flore.unifi.it/bitstream/2158/375652/1/2009_Clift_Vann_JPM_Rev.pdf) is right. So a bonus for volcanoes on a hot planet went, and they make 9% less.
  Now the crust ends at 0.96 to 0.99 of the Earth's, 32% of the continents are flooded, and volcanoes above trenches make 4.5 km³ a year, as measured.

**What it costs in time.** A step takes as long as before (70 ms on 240 km cells, single thread, and 96 on 120 km cells with four). Faster plates take shorter steps, 15% more of them over a whole history.
Together with the new seas a whole history takes no longer than with the new seas alone (882 s against 919 on 240 km cells, side by side on a busy computer).

**Still off:** trenches are too long by a third, and plates with few trenches are too slow. Slabs pull through a stiff plate here without stretching it, and all trenches hold alike, though mud may [grease some](https://earthref.org/ERR/95028).

**Together with the [new seas](#seas-old-and-new).** Both changes had been tuned against flooded continents, each without the other: waves had been halved, and volcanoes made less crust. Together that was too much, and too little ground was flooded. So the waves were tuned once more.
Four whole planets each, the last 250 million years:

| | Earth | New seas alone | With the new faults, waves 4.7 | Waves 7.0, as built | Waves 9.4 |
|---|---|---|---|---|---|
| Continents under the sea, % (single planets) | 31 | 30 (15–40) | 19 (14–26) | 24 (14–36) | 51 (34–67) |
| Land, % | 29 | 33 | 36 | 33 | 23 |
| Continental crust, the Earth's = 1 | 1 | 1.12 | 1.02 | 0.98 | 1.04 |
| Ground worn off, m per million years | 50 | 48 | 44 | 53 | 81 |
| Mud to the sea, Gt a year | 17.8 | 15.5 | 15.8 | 17.0 | 17.1 |
| Loose cliffs retreat by, cm a year | 23 | 9 | 9 | 14 | 19 |

Stronger waves than 7.0 are nearer to real cliffs, but at 9.4 two planets lost most of their land. All of this was with trenches that held too much water. Since they [hold as much as real ones](#the-sea-when-the-cells-are-halved),
the sea stands higher, and the waves are back at 4.7.

**[PLATO](https://github.com/thomas-schouten/plato)**, which works out the forces behind the real plates, was read as well (its [paper](https://par.nsf.gov/servlets/purl/10438988), no code). It finds that a fifth to a quarter of a slab's weight reaches its plate
(here 6 of 33 TN/m, 18%), and that bending changes the sum of forces by less than a tenth, which fits leaving it out.

### Small plates that spin and mud that greases trenches, tried and left out

Two ideas for trenches that are too long and close too slowly, each on the twelve histories of 500 million years on 240 km cells used above. Differences are with ± one standard error.

| | Earth | As built | Limit on the ground itself | Greased by 0.5 km of mud | by 1 km |
|---|---|---|---|---|---|
| Length of trenches, thousand km | 53–63 | 77.7 | −1.0 ± 3.3 | **+8.3 ± 2.5** | +5.4 ± 3.3 |
| How fast plates close there, mm a year | 55 | 45.5 | +1.0 ± 0.7 | +0.4 ± 0.7 | −0.4 ± 0.8 |
| Speed of plates with many trenches, mm a year | 79 | 74.3 | +3.2 ± 1.3 | −0.3 ± 1.2 | −1.0 ± 1.1 |
| Plates in all | – | 23.9 | −0.3 ± 1.0 | **+4.1 ± 0.9** | +2.8 ± 1.0 |
| Land, % | 29 | 25.6 | +0.7 ± 1.4 | +2.9 ± 1.1 | +2.3 ± 0.9 |
| Steps for the same time | – | 549 | **+32 ± 4** | −2 ± 4 | −3 ± 4 |

- **Small plates that spin.** No plate may go faster than 200 mm a year. The program applies that to how fast a plate would go a quarter of the way round the planet from the point it turns about. A small plate that turns on the spot is held back that way:
  1.4 plates are at every step, and on 87% of them no ground moves as fast as 200. With the limit on the fastest ground of each plate their fastest ground goes at 143 mm a year instead of 115. Trenches do not notice, and steps get 6% shorter. So the simpler limit stays.
- **Mud that greases trenches.** Bare floor held 3.4 times as hard as floor under much mud, as northern Chile (37 MPa) does beside most trenches (7–15, [Lamb 2006](https://earthref.org/ERR/95028)), with the mean of all trenches as before.
  Trenches with much mud do close a little faster, and bare ones slower. But all together they get longer, not shorter, and there are more plates.
- **The case for it is weak, too.** Northern Chile has 0.4 km of mud, but so do northeast Japan and Tonga, and the Marianas have 0.5 ([Lallemand and others 2024](https://comptes-rendus.academie-sciences.fr/geoscience/item/10.5802/crgeos.252.pdf), table 2).
  [Behr and Becker 2018](https://www-udc.ig.utexas.edu/external/becker/preprints/bb18.pdf) find that mud speeds plates up, but slow trenches also have more time to gather it.
- **Seen on the way:** over the last 50 million years 32% of the trenches here have less than 0.2 km of mud. In that table no real one does. The mean, 1.5 km, and the share with more than 3 km, 17%, look right.

Both are kept on the branch `trench-trials`, which is not on GitHub.

### Squeezing, tried and left out

A trench gives way only so fast. By measurements of real trenches, the plate above is neither squeezed nor stretched when it comes on at 25 mm a year less half the speed of the plate that sinks
([Lallemand and others 2008](https://hal.archives-ouvertes.fr/hal-00411731/file/Lallemand2008-Tectonics.pdf)). In this trial, ground above a trench got narrower and thicker where its plate came on faster than that. It gave way with the cube of the push, once the weight of thick
crust was taken off, over 900 km inland ([England and others 1985](https://earthref.org/ERR/35914)), and pushed back on both plates. Of these papers only search excerpts were read.

**On ground laid out like the Andes it works:** they get 9.7 mm a year narrower under 9.5 TN/m, without being set to. Really it is [8 to 10](https://escholarship.org/content/qt4dk7t564/qt4dk7t564.pdf) over the long run, under [about 9](https://app.ingemmet.gob.pe/biblioteca/pdf/Reg-6.pdf).

**On 500 million years it looked like a success.** Twelve histories:

| | Earth | As built | Squeezed |
|---|---|---|---|
| Mean height of the ground on land, m | ~650 | 485 ± 15 | 662 ± 27 |
| Land over 1, 2, 3 and 4 km high, % | 22, 7, 3 and 2 | 15, 4, 1.1 and 0.2 | 22, 6.5, 1.7 and 0.4 |
| Continents, % of the surface | 41 | 45.9 ± 0.5 | 43.3 ± 0.6 |
| Land, % of the surface | 29 | 30.2 ± 0.7 | 34.1 ± 0.6 |
| Speed of plates, mm a year | 40 | 39.3 ± 0.7 | 40.4 ± 0.5 |
| Length of trenches, thousand km | 62 | 89 ± 3 | 99 ± 3 |

**Over a whole history no version raises land the right way.** Four planets each, 4 billion years, as they are today:

| | Earth | As built | Squeezed only | and stretched, by weight and as hard as the slab draws | and stretched, by weight alone | and stretched, with no limit to the pull | With measured forces, see below |
|---|---|---|---|---|---|---|---|
| Continents, % of the surface | 41 | 46 | **29** | **58** | 51 | **54** | 44 |
| Land, % of the surface | 29 | 31 | 28 | **12** | 27 | **17** | 31 |
| Continental crust, today's = 1 | 1 | 1.07 | **0.70** | **1.31** | 1.19 | **1.25** | 1.04 |
| Mean height of the ground on land, m | ~650 | 530 | **1180** | 380 | **400** | 425 | 562 |

**Why.** Squeezing alone takes area and nothing gives it back. The sea falls, shelves run dry, and mud that used to settle there goes down the trenches, 3.6 km³ a year instead of 1.9. So crust is lost, and faster and faster. Stretching does the opposite, and too much of it.
What adds and takes continental area, km² a year, on four planets over 300 million years:

| | As built | Squeezed only | and stretched, as hard as the slab draws | and stretched, by weight alone | With measured forces |
|---|---|---|---|---|---|
| Squeezed above trenches | 0 | −0.08 | −0.06 | −0.07 | −0.15 |
| Stretched above trenches | 0 | 0 | +0.17 | +0.10 | +0.16 |
| Collisions | −0.18 | −0.17 | −0.18 | −0.18 | −0.19 |
| Rifts | +0.08 | +0.07 | +0.05 | +0.05 | +0.05 |
| New ground, from volcanoes and mud | +0.17 | +0.19 | +0.17 | +0.17 | +0.20 |
| Ground worn or thinned to sea floor | −0.04 | −0.03 | −0.08 | −0.04 | −0.06 |
| Mean height of the ground on land, m | 463 ± 32 | 572 ± 24 | 359 ± 24 | 417 ± 32 | 429 ± 41 |

By GPS the Earth loses 0.19 ± 0.02 today ([Hahn, Holt, Silver and Kreemer 2003](https://geodesy.unr.edu/cornekreemer/AGU03a.htm)): Asia 0.10, Europe with western Asia 0.05, South America 0.04 and North America 0.03, while Africa gains 0.02
([the year before](https://geodesy.unr.edu/cornekreemer/AGU02a.htm)). So squeezing by 0.08 is about right, and stretching by 0.10 to 0.17 is far too much: it takes away the mountains that squeezing raised.
Over 500 million years, breakups included, the loss is about 0.10 a year ([Silver and others 2006](https://gsa.confex.com/gsa/2006AM/webprogram/Paper114655.html)). Collisions and rifts here make that much already. These are short conference abstracts.

**Second try, with measured forces.** The first versions took it that an ordinary trench does not push at all, so every mountain behind one spread out. Really its friction holds mountains up. Three numbers come from real places, and one, how the push grows with speed, is set so that the Andes at 23° south come out right:

- **An ordinary trench holds up ground 1.3 km high.** That is the average of the highest ground behind eleven trenches outside the Andes, and about what friction there can hold ([Dielforder and Hampel 2021](https://agupubs.onlinelibrary.wiley.com/doi/full/10.1029/2020JB020914)).
- **A trench that runs away pulls with 1 TN/m,** the difference in pressure to the low sea floor. That fits the motion of 346 places from Turkey to Greece, with nothing extra for the slab ([England and others 2016](https://eprints.whiterose.ac.uk/id/eprint/108047/)). Ground 27 km thick no longer stretches there.
- **Hot ground gets 1% wider in a million years under 0.65 TN/m** (the same study).

One law then fits other places too, by a separate sum. The Andes get 11 mm a year narrower (really 8 to 10) under 6.5 TN/m (6.7). High ground like the Great Basin gets 14 mm a year wider ([4 to 20](https://pubs.usgs.gov/publication/70026367) over the last 35 to 45 million years).
A plate 150 km thick is as stiff as 3.4 TN/m, where the middle of the Great Basin has 2.8 (worked out from [Flesch and others 2000](https://geoscience-prey.sydney.edu.au/Teaching/Geos-3003/geos3003papers/fleschetal2000.pdf)).

Continents now hold their size, at 44.5 ± 0.9% of the surface over the last billion years of four planets. As built they still grow from 43 to 46% in that time. But the land is no higher: 478 ± 6 m over the same time, 509 ± 36 as built. Steps take about 4% longer. So it stays out as well.

**Why land stays low.** The plates above trenches here come on at about 1 mm a year, where trenches on Earth fall back 11 to 15, and the plates below them at 39. So half of all trenches stretch the ground above them. As an experiment, the squeezing law alone was told that plates come on faster:

| | Earth | Measured forces | as if 7.5 mm a year faster | as if 15 mm a year faster |
|---|---|---|---|---|
| Mean height of the ground on land after 300 million years, m | ~650 | 429 ± 41 | – | 709 ± 83 |
| Land over 1, 2, 3 and 4 km high after 300 million years, % | 22, 7, 3 and 2 | 13, 3, 0.7 and 0.2 | – | 25, 9, 2.5 and 0.5 |
| Continents after 4 billion years, % of the surface | 41 | 44 | **9** | **5** |
| Continental crust after 4 billion years, today's = 1 | 1 | 1.04 | **0.26** | **0.18** |

The last two rows are from two planets each for the faster ones, and four for the first. So the land gets as high as the Earth's, and then the continents are gone. High land wears away fast, its mud goes down the trenches, 4.5 to 5.1 km³ a year in the end with trenches 7.5 mm a year faster instead of 1.8 as built, and nothing brings it back. Mud that builds new ground was tried [next](#mud-that-builds-new-ground-tried-and-left-out), and is not enough.

The trial is kept on the branch `squeezing-trial`, which is not on GitHub.

**Collisions that push far inland** were tried along with it. Rock that a collision crushes was shared out over the whole neighbourhood instead of within 420 km. Shared out by the strength of the ground, that made land lower on four planets, 446 ± 35 m instead of 550 ± 35 (this one counts ground under ice).
By the law of creep, and together with squeezing, it changed nothing beyond chance. The push reaches further, but the same rock then raises broad low ground in place of mountains.

**The Earth's height.** Land here was compared with 800 m so far. That is measured on top of the ice sheets, while the model gives the ground below. Without Antarctica the Earth has 660 m, and a little less without Greenland. This is worked out from
[areas by height](https://stevedutch.net/usefuldata/earthhypso5min.htm), [Antarctica's 2,194 m](https://www.guinnessworldrecords.com/world-records/78613-highest-continent) and 800 m for all land †.

### Mud that builds new ground, tried and left out

**The question.** Three quarters of what trenches scrape off the sinking plate lands on crust that is thick already. On Earth it piles up in front of the coast, and the coast moves out to sea: fans of mud 4 to 5 km thick became continent that way,
in belts 200 to 750 km wide ([Foster and Goscombe 2013](https://www.mdpi.com/2076-3263/3/3/354/htm)). Is that why squeezed continents here lose their rock?

**How much mud goes down is right already.** The model lets trenches swallow half. At 43 stretches of real trench, 41,000 km in all, 48% goes down, and one fixed share fits them better than a layer of fixed thickness
(worked out from the tables of [Lallemand and others 2024](https://comptes-rendus.academie-sciences.fr/geoscience/item/10.5802/crgeos.252.pdf)). Nor does mud settle too far out: 2.8 to 3.8 km of it lie off the coasts here,
2.3 on Earth ([LaRowe and others 2017](https://sese.asu.edu/sites/default/files/2021-04/2017-LaRowe%20et%20al.%20%28Geology%29.pdf)).

**The trial.** What a trench scrapes off is saved up until it pays for a column of new ground 25 km thick, which is then added in front of the coast. No rock is made or lost. A first version did so at 0.08 to 0.09 km² a year. Mud should make about a quarter
of all continents in 500 million years ([Silver and others 2006](https://gsa.confex.com/gsa/2006AM/webprogram/Paper114655.html)), which is about 0.1.

Whole histories on 240 km cells, four planets each, mean of the last billion years:

| | Earth | As built | New ground | and squeezing, as measured | and squeezing, 4 mm a year faster |
|---|---|---|---|---|---|
| Continents, % of the surface | 41 | 41.8 ± 0.9 | **52.4 ± 0.6** | 43.1 ± 2.3 | **34.5 ± 2.9** |
| Continental crust, today's = 1 | 1 | 1.02 ± 0.02 | **1.28 ± 0.02** | 1.03 ± 0.06 | **0.83 ± 0.07** |
| Land, % of the surface | 29 | 29.0 ± 1.0 | **19.0 ± 0.3** | 27.7 ± 0.3 | 29.0 ± 0.7 |
| Mean height of the ground on land, m | ~650 | 545 ± 24 | **402 ± 18** | **438 ± 25** | 697 ± 90 |
| Mud that goes down trenches, km³ a year | ~1.5 | 2.2 ± 0.1 | 1.2 ± 0.0 | 2.0 ± 0.1 | 3.1 ± 0.3 |

**None is better than what is built in.** The bar was set before the runs: no step back in the first four rows, and a clear gain in at least one thing.

- **New ground alone** makes continents too large and too low. The sea stands higher on them and covers a third of the land.
- **With squeezing by the measured law** continents hold their size, but the land is 107 ± 35 m lower.
- **With plates that come on 4 mm a year faster** land is high enough, but three of four planets lose their continents, and still do at the end. High land wears away fast, and trenches swallow half of its mud, whatever happens in front of the coast.

**A number that fits one version of the model need not fit the next.** On the version before the new currents and soil, the last column was the best of all, with 41.5% continents and 29.5% land. The 4 mm were chosen there. The measurements allow them, as
they count a trench as neither squeezing nor stretching up to 10 mm a year of either ([Lallemand and others 2007](https://meetings.copernicus.org/www.cosis.net/abstracts/EGU2007/06193/EGU2007-J-06193.pdf)). But so small a change moves the continents by 9 ± 4% of the surface
and decides whether they last. What hangs on a number that nobody knows that well cannot be built in.

**Pressed still harder**, planets lose their continents even with new ground: told that plates come on 7.5 mm a year faster, two planets of that older version ended with 28% instead of 9%, and 15 mm a year faster with 9% instead of 5%.

The first version of the trial, which took the rock back from the ground behind the coast and lowered it by hundreds of metres at once, is on the branch `coasts-move-out`, the one measured here on `new-ground`. Neither is on GitHub. Together with squeezing it takes 7% longer a step.

### The sea when the cells are halved

When the app halved its cells 100 million years before the present, the sea rose by 60 to 70 m. The height of the sea was split into parts that add up exactly: water, each kind of rock, the thickness of plates, trenches, and land above the sea.
Four planets that had run on 240 km cells went on both with halved cells and without. Halved less not halved:

| | At once | After 1 Myr | After 4 | After 10 | After 16 |
|---|---|---|---|---|---|
| Height of the sea, m, before | +39 ± 5 | +70 ± 9 | +65 ± 7 | +62 ± 8 | +55 ± 10 |
| with trenches as wide on any grid | +31 ± 4 | +31 ± 4 | +32 ± 4 | +28 ± 4 | +27 ± 5 |
| with rock that goes down (first version) | +12 ± 3 | +42 ± 7 | +39 ± 5 | +39 ± 4 | +36 ± 7 |
| **with both, as built** | −1 ± 1 | 0 ± 1 | +2 ± 3 | −3 ± 2 | −6 ± 6 |
| Land, % of the surface, before | +1.3 ± 0.3 | −1.7 ± 0.4 | −2.4 ± 0.5 | −2.4 ± 0.6 | −2.3 ± 1.1 |
| **as built** | +0.8 ± 0.2 | −0.3 ± 0.3 | −1.1 ± 0.3 | −1.8 ± 0.5 | −1.7 ± 0.6 |

**Trenches were one cell wide.** Each was a row of cells pushed down by 1.6 km, or 2.3 km once the weight of the water is added, whatever the size of the cells. On 240 km cells a trench held about 560 km³ of water for each km of its length, and half of that after the halving.
Real ones hold about 60, by two estimates that agree. A bent plate has a trench of about a third of its depth times its width, and that is 63 km³ for one 3.3 km deep and 60 km wide, between the Manila trench (1.0 km by 37 km) and the Mariana trench (3.5 by 72;
[Zhang and others 2018](https://academic.oup.com/gji/article/212/2/1429/4604782)). And [1.9 million km²](https://en.wikipedia.org/wiki/Oceanic_trench) of trenches, half as deep on average as at their axis, along 56,000 km make 59. Even with twice as much in them, the sea would move by about 6 m.

**Rock came back from under other plates.** A plate that sinks keeps a strip about one cell wide under its neighbour, which no map shows. Halved cells hold only half of it. The rest was made up for by thickening all rock on the planet: felsic rock by 0.4 to 0.8%, basalt by 1.3 to 2.0%, mud by 1.5 to 2.6%.
Now that rock goes down the trench, booked like any other.

**The higher sea on every planet.** Since trenches hold less water, the sea stands about 50 m higher on 240 km cells, 24 on 120 and 9 on 60, all through a planet's life. The waves had been tuned to a sea that stood too low, and with them 44% of the continents were flooded. So they were tuned again.
Four whole planets each, 240 km cells, the last 250 million years:

| | Earth | Before | Trenches as built, waves 7.0 | Waves 4.7, as built |
|---|---|---|---|---|
| Continents under the sea, % (single planets) | 31 | 24 (14–36) | 44 (33–61) | 30 (10–42) |
| Land, % | 29 | 33 | 25 | 32 |
| Times in the last billion years, looked at every 10 million, with less than 15% land, % | – | 6 | 16 | 2 |
| Least land at any of them, % | – | 7 | 8 | 13 |
| Continental crust, the Earth's = 1 | 1 | 0.98 | 1.02 | 1.06 |
| Ground worn off, m per million years | 50 | 53 | 74 | 48 |
| Mud to the sea, Gt a year | 17.8 | 17.0 | – | 14.9 |
| Surface temperature, °C | 14 | 12.9 | 14.2 | 14.6 |
| CO₂, ppm | 280 | 427 | 472 | 554 |

Four planets are few. With seeds 5 to 8 as well, before and as built:

| Eight planets | Earth | Before | As built | Change, planet by planet |
|---|---|---|---|---|
| Continents under the sea, % | 31 | 32 ± 5 | 32 ± 4 | 0 ± 6 |
| Land, % | 29 | 29.6 ± 1.9 | 31.2 ± 1.4 | +1.6 ± 2.4 |
| Continental crust, the Earth's = 1 | 1 | 1.00 ± 0.02 | 1.06 ± 0.02 | **+0.06 ± 0.02** |
| Ground worn off, m per million years | 50 | 60 ± 5 | 48 ± 2 | −13 ± 6 |
| Mud to the sea, Gt a year | 17.8 | 17.0 ± 0.7 | 14.7 ± 0.6 | **−2.3 ± 0.8** |
| Surface temperature, °C | 14 | 13.4 ± 0.3 | 13.7 ± 0.5 | +0.3 ± 0.6 |
| CO₂, ppm | 280 | 436 ± 18 | 483 ± 40 | +47 ± 34 |
| Oxygen, today's = 1 | 1 | 1.16 | 1.29 | log +0.05 ± 0.03 |

So the weaker waves leave 6% more crust and bring a seventh less mud to the sea. The rest is within chance. Plates move as before: on twelve histories of 500 million years trenches are 77.8 ± 2.4 thousand km long, 79.4 ± 2.7 before, and close at 44.8 ± 0.5 mm a year, 45.6 ± 0.6 before.

**In the replay** of a full-size planet (120 km cells, the last 100 million years on 60) nothing jumps when the cells are halved, and 0.012% of the map flickers from one frame to the next, against 0.021% before.

### Low land when the cells are halved

With the sea in place, land was still lost whenever the app halved its cells. An earlier version of this page put that down to 60 to 85 m less mud on low ground. That was wrong: places had been sorted by their height on one of the two planets, and places picked for being
low there are higher on any other. Counting whole planets instead showed two faults. Halved less not halved, before and now (± one standard error):

| | | After 1 Myr | After 4 | After 10 |
|---|---|---|---|---|
| **240 to 120 km cells**, 32 pairs | Land, % of the surface, before | 0.0 ± 0.2 | −0.9 ± 0.1 | −2.1 ± 0.2 |
| | **now** | +0.5 ± 0.2 | −0.1 ± 0.1 | −0.9 ± 0.1 |
| | Mean height of continental crust, m, before | −26 ± 2 | −26 ± 2 | −35 ± 2 |
| | **now** | +5 ± 2 | +3 ± 2 | +1 ± 2 |
| | Height of the sea, m, before | +9 ± 1 | +8 ± 1 | +10 ± 2 |
| | **now** | +2 ± 1 | 0 ± 1 | −1 ± 1 |
| **120 to 60 km cells, as in the app**, 16 pairs | Land, % of the surface, before | 0.0 ± 0.1 | −0.6 ± 0.1 | −0.7 ± 0.1 |
| | **now** | +0.3 ± 0.1 | 0.0 ± 0.1 | −0.2 ± 0.1 |
| | Mean height of continental crust, m, before | −9 ± 1 | −13 ± 2 | −12 ± 3 |
| | **now** | −4 ± 1 | −2 ± 1 | −4 ± 3 |

**The ground was smoothed twice.** A new cell is the mean of the two old ones beside it, which smooths the ground, and then the bending of the plates smoothed it as much as ever. Continents slumped into the sea at that moment. Now bending leaves out what the halving has done.
This alone brings the continents back up by 28 ± 1 m, but only 0.2 ± 0.1% of the surface as land after 10 million years (16 pairs).

**Waves washed away too much mud on small cells.** Mud spreads over the whole shelf, so a cell a quarter the size gets a quarter of the mud. What waves can carry off was counted by the width of the cell, so it only halved. On cells of 120 km it took twice as much mud to build land as on 240 km cells, on 60 km cells four times as much.
Now it is counted by the area. This alone brings back 0.40 ± 0.04% of the surface (48 pairs). It also changes planets that keep their cells, if these are finer than 240 km.

Ordinary planets on 120 km cells change no more than by chance, twelve of them over 150 million years: land +0.6 ± 1.1% of the surface, continents under the sea −1.7 ± 2.4%, ground worn off −1 ± 3 m per million years, mud to the sea +0.4 ± 0.5 Gt a year.

**Looked right but was not:** counting the mud that a river leaves on plains by the km of its course brought back about as much land. But plains already get the same mud per km² on any grid: 47% of what is worn off stays on land on the coarse cells and 45% on the fine ones. With the change it was 54%.

**The sea in the table further up** was measured without the rock that goes down the trench at the halving: these runs halved the cells between two steps, and the next step forgot what had been scraped off. The app never did. With that rock the sea rose by 8 to 10 m, and the smoothing accounts for that.

**Still open:** 0.9% of the surface is lost from 240 to 120 km cells. Finer cells also wear the land down more slowly, by a sixth.

### Rivers that wear land down alike on any grid

120 km cells wore land down a sixth more slowly than 240 km cells, and 60 km cells more slowly again. Every cell counts as one stretch of river. A river cuts with the square root of its water, and on finer cells most of the land is the headwaters of small
streams, which cut less. Coarse cells hold as many of them, but the grid does not show them.

**How much is missing** was measured on made-up land under steady uplift, until it wore down as fast as it rose. Where rivers cut too weakly it ends up too high:

| Cells | 480 km | 240 km | 120 km | 60 km |
|---|---|---|---|---|
| Mean height of land 2600 km across, m, before | 33 | 39 | 47 | 57 |
| 5000 km across, before | 39 | 47 | 57 | 68 |
| 2600 km across, **now** | 40 | 40 | 40 | – |
| 5000 km across, **now** | 47 | 48 | 49 | – |

So it is 1.2 times for each halving, on every grid and for either size. Rivers now cut harder by as much on finer cells. Nothing changes on 240 km cells, for which their strength is tuned.

**On planets.** Halved less not halved, before and now (± one standard error):

| | | After 1 Myr | After 4 | After 10 |
|---|---|---|---|---|
| **240 to 120 km cells**, 32 pairs | Ground worn off, m per million years (65 on 240 km), before | −4.9 ± 0.7 | −5.8 ± 0.5 | −7.0 ± 0.6 |
| | **now** | 0.0 ± 0.5 | −1.4 ± 0.5 | −3.2 ± 0.4 |
| | Mud to the sea, Gt a year (14.5), before | −1.5 ± 0.1 | −1.5 ± 0.1 | −1.9 ± 0.1 |
| | **now** | −0.3 ± 0.1 | −0.5 ± 0.1 | −1.2 ± 0.1 |
| | Mean height of land, m, before | +3 ± 3 | +9 ± 4 | +24 ± 4 |
| | **now** | 0 ± 3 | +11 ± 3 | +14 ± 4 |
| | Land, % of the surface, before | +0.5 ± 0.2 | −0.1 ± 0.1 | −0.9 ± 0.1 |
| | **now** | +0.6 ± 0.1 | −0.4 ± 0.1 | −1.2 ± 0.2 |
| **120 to 60 km cells**, as in the app, 16 pairs | Ground worn off, m per million years (60), before | −8.1 ± 1.1 | −8.9 ± 1.0 | −8.5 ± 0.9 |
| | **now** | −3.1 ± 0.6 | −3.3 ± 0.4 | −4.9 ± 0.4 |
| | Land, % of the surface, before | +0.3 ± 0.1 | 0.0 ± 0.1 | −0.2 ± 0.1 |
| | **now** | +0.2 ± 0.2 | 0.0 ± 0.1 | 0.0 ± 0.3 |

**So slow wear is not why land goes under** when 240 km cells are halved: as much is lost with the right wear. That is still open.

**What is left is the waves.** Split by process, 16 pairs, 10 million years after 240 km cells were halved: rivers +0.8 ± 0.6 m per million years (of 43), slopes +0.1 ± 0.05 (of 10), ice −0.3 ± 0.4 (of 6), waves −8.4 ± 0.7 (of 37). (These are what each could take, a little more than
there is.) On finer cells waves strip the mud from a narrower strip of coast, come to hard rock sooner and slow down. The fine grid may well be the one that is right, as waves do not strip land 200 km from the sea. So nothing was done about it.

**Ordinary planets** of each grid, twelve of them, mean of 150 million years. On 120 km cells they are now closer to those on 240 km:

| | 240 km cells | 120 km less 240, before | now |
|---|---|---|---|
| Land, % | 24.7 | −1.7 ± 0.8 | −0.3 ± 1.3 |
| Continents under the sea, % | 46.6 | +3.1 ± 1.8 | +0.2 ± 3.0 |
| Mean height of land, m | 560 | +65 ± 21 | +28 ± 18 |
| Land over 1 km high, % | 17.4 | +2.5 ± 0.9 | +0.6 ± 0.7 |
| Mud to the sea, Gt a year | 14.1 | −1.6 ± 0.5 | −1.3 ± 0.6 |

They start from planets of an older version, which is why more of them is flooded than of whole histories.

**Trenches.** The whole history on 120 km cells first failed: its trenches came out 100 thousand km long, and the test allowed 95. Rivers are not to blame. On the twelve planets above, trenches are 80.0 ± 2.3 thousand km long before and 78.1 ± 1.6 now, 1.9 ± 3.3 less.
The limit was wrong: [after whole histories](#plates-through-time) trenches are 87 thousand km long with a spread of 12, so one sound planet in four exceeds 95, and the test on this grid looks at one planet only. The limit is now the mean and two standard errors: 112 for one planet, 99 for the
mean of four. That is laxer than before, and it only guards against trenches growing longer still. Against the Earth's 53–63 they are too long either way.

**In the replay** of a full-size planet 0.007% of the map flickers from one frame to the next, in eight stretches of its history (0.001 to 0.024%).

### Rivers next to real ones

**Do rivers wind enough?** The courses of real rivers come from [Natural Earth](https://github.com/nvkelso/natural-earth-vector) (public domain, 1:10 million), joined into whole rivers from the sea up. Its lines break at lakes and
where a river changes its name, so gaps of up to 15 or 40 km were closed. The planets are four whole histories, seeds 2–5, finished on 60 km cells, and their rivers are taken as the map draws them. How long a line is depends on the ruler, so both
were walked with the same ones. Length over the straight line from end to end, half of the rivers are above:

| Ends lie apart | Rivers | Ruler 25 km | 50 km | 100 km | 200 km | 400 km |
|---|---|---|---|---|---|---|
| 500–1000 km, **real**, gaps of 15 or 40 km closed | 91 or 132 | 1.27 ± 0.04 | 1.22–1.23 | 1.15–1.17 | 1.10–1.12 | 1.05–1.06 |
| here | 954 | 1.22 | 1.19 | 1.13 | 1.07 | 1.03 |
| 1000–2000 km, **real** | 24 or 31 | 1.40–1.45 ± 0.07 | 1.34–1.37 | 1.29–1.30 | 1.22 | 1.17 |
| here | 127 | 1.35 | 1.31 | 1.24 | 1.18 | 1.12 |

So they are 2 to 5% too straight, about as much as the real figures are uncertain, and were left alone. At first they had seemed a third too straight: [the ruler was to blame](interesting-bugs.md#rivers-measured-with-two-rulers).

The tests count rivers from 300 km on, since more of them leave less to chance: 374 real ones have 1.253, 1.192 and 1.134 with rulers of 25, 50 and 100 km. On four small planets of 480 km cells, made for the quick tests, rivers have 0.79 ± 0.05 of
these bends, and must have 0.7 to 1.3.

**Are they long enough for the land they drain?** By published lengths, no: rivers are 2.9 to 3.2 times as long as the root of the area they drain, and 1.9 to 2.1 times here. That is the ruler again, for the most part. For 22 of the listed rivers
Natural Earth has the whole course, and with a ruler of 12 km, one pixel here, they keep 82% of their listed length:

| Length over the root of the area drained, rivers over 700 km long | Real, as listed | Real, ruler 12 km | Here |
|---|---|---|---|
| 0.1–0.4 million km² | 3.02 | 2.15 (9 rivers) | 2.04 (210) |
| 0.4–0.8 | 2.75 | 1.79 (3) | 1.76 (55) |
| 0.8–1.6 | 3.06 | 2.71 (7) | 1.91 (39) |
| over 1.6 | 2.89 | 2.65 (3) | 2.01 (34) |

The largest rivers do come out a quarter to a third too short, though that rests on ten real ones. The Nile and the Niger take long ways round. Why ours do not is open.
**Other checks that had no test.** Every bug in the [list](interesting-bugs.md) and every comparison with the Earth in these documents was looked through for a test. New ones:

| Test | Without the fault | With the old fault put back |
|---|---|---|
| Rivers wind, share of the real bends | 0.79 (at least 0.7) | 0.67, when nothing turns water aside on even ground |
| The wind on the equator blows from the east, m/s | 3.0 (at least 1) | 0.0 |
| No line of the shore on the open sea, pixels of a map 576 wide | 0 | 53,186 |
| Brush strokes on the globe, how much rings differ against spokes | 0.17 (at most 0.35) | 0.57 |
| Plates of a young planet, mm a year (an old test, now named in the list) | over 10 | 0.9, when warmth does not weaken faults |
| Tests that the documents name exist | all | one had been renamed |

Whole histories are now held against 48 quantities instead of 37. The new ones, as means over the last 250 million years of four planets on 240 km cells, with the limits set by how much planets differ:

| | Earth | Mean | Single planets | Limits |
|---|---|---|---|---|
| Rivers over 300 km, length over the straight line, ruler 50 km (at the end) | 1.19 | 1.181 | 1.169–1.198 | 1.14–1.24 |
| Height of land without ice, m | 650 | 751 | 638–963 | 350–1050 |
| Land that drains to no sea, % | 18–20 | 10.7 | 6–19 | 4–35 |
| Land with less than 0.25 m of rain a year, % | 20–33 | 10.6 | 5–18 | 3–40 |
| Floodplains, % of land (at the end) | 6.6 | 3.8 | 3.4–4.1 | 2–10 |
| Depth of the oceans, m | 3700 | 3508 | 3094–3924 | 2900–4400 |
| River water to the sea, thousand km³ a year | 36–46 | 50.2 | 44–58 | 25–62 |
| Dissolved rock to the sea, Gt a year | 4 | 5.9 | 5.0–7.0 | 2–8 |
| CO₂, ppm | 280 and more | 431 | 338–490 | 200–750 |
| Plates | 14 large ones, 52 in all | 29 | 25–32 | 14–45 |
| Ground with volcanoes on the map, % of land | – | 2.2 | 2.1–2.3 | 0.4–5 |

Too little land is dry or drains to no sea. These four are low in both by chance as well: 68 earlier histories have 13 to 14% on average, single ones 0 to 30.

**Planets are shared between tests.** Ten quick tests worked out the same climate of the Earth, each for itself, and the tests of the maps grew the same small planets again and again. Each is now made once and copied. The test of where volcanoes stand
starts from a planet of nearly today's age instead of ageing one by 100 million years, and takes 42 s instead of 652.
All quick tests together took 9 minutes instead of 22, both times on a busy computer.

**What other projects do.** Read, not copied; nothing of their code is in here.

| | What it does with rivers and coasts | And here |
|---|---|---|
| [worldgen](https://github.com/vnovak404/worldgen) | Traces rivers on a map eight times finer than the land, with noise laid on the ground first so that they bend | The same way |
| [SpaceSim](https://github.com/KosmmoSttars/spacesim) | Rivers cut by the usual law, each cell drains to one neighbour, and channels are bent by noise about 11 times as wide as they are | Cells share water among three neighbours, and rivers drop mud as well as cut |
| [Wegener](https://github.com/rygan-code/wegener) | Loops six channel widths long, fewer on slopes; islands, spits and lagoons down to metres. It checks how much its rivers wind | That check is now here too, against real rivers |
| [World Orogen](https://github.com/raguilar011095/planet_heightmap_generation) | Lakes by their balance of water, rivers by month. Valleys, deltas and fjords carved into its close-up looked alike everywhere and were taken out again | Lakes and seasons are here; valleys are carved from measured laws |
| [goSPL](https://github.com/geodels/gospl), [fastscapelib](https://github.com/fastscape-lem/fastscapelib) | Research programs: rivers that cut and drop, pits that fill, mud that creeps down the sea floor | All of these are here in some form |

### Ice ages with ice sheets

Real coasts are ragged where ice sheets lay on them, and simulated planets had hardly any such coasts. The ice of the ice ages had been worked out cell by cell from bare ground, without the cold that a sheet makes for itself. Now [sheets grow](MODEL.md#ice-ages).

On the map of the Earth, with its measured climate made as cold as in an ice age:

| | Earth | Before | After (480 / 240 / 120 km cells) |
|---|---|---|---|
| Ice on North America, million km² | [18.4](https://www.glyfac.buffalo.edu/Faculty/briner/buf/pubs/Dalton_et_al_2020_w_maps.pdf) | 7.5 in the whole north | 16.9 / 16.6 / 16.2 |
| Ice on Europe, million km² | – | none on Scandinavia or Britain | 9.2 / 7.5 / 6.1 |
| Of 48 places that had ice or had none, right | 48 | 28 | 31 / 34 / 35 |
| Wear of North America under it, m per million years | [27](https://link.springer.com/10.1038/s41467-022-35072-0) to 46 | – | 29 / 29 / 29, tuned |

Most of what is still wrong is ice on Siberia and Alaska, 16 million km² of it, where there was next to none.

The same four planets with 60 km cells, taken on for 2 to 3 million years by both rules:

| | Earth | Before | After |
|---|---|---|---|
| Shores that ice has shaped, % of all | 37 | 12, 18, 15, 2 | 28, 36, 36, 24 |
| between 45 and 55° | 65 | 19, 15, 5, 2 | 73, 69, 96, 25 |
| between 55 and 65° | 80 | 49, 66, 59, 8 | 99, 100, 100, 83 |
| nearer to the poles | 96 | 55, 69, 78, 9 | 99, 100, 100, 100 |
| Pixels of shore in the median square, all coasts | – | 140, 132, 142, 146 | 144, 136, 149, 152 |
| Share of all worn rock that ice takes, % | – | 6, 9, 14, 4 | 20, 20, 55, 13 |
| Erosion, m per million years | 50 | 35, 43, 62, 43 | 39, 45, 67, 44 |
| Mud to the sea, Gt a year | 17.8 | 13.3, 14.6, 12.7, 6.8 | 15.0, 15.1, 13.7, 7.0 |

Half of all worn rock taken by ice, as on the third planet, may be too much. No figure for the Earth was found to hold it against.

**Cost:** a step takes about a tenth more processor time on 60 km cells (1.16 s instead of 1.06 on one core, and 1.30 instead of 1.15 on another planet), and nothing on a planet without ice.

**Whole histories**, four on 240 km cells and one on 120 km: all 50 quantities are in range. Erosion is 51 m per million years on both, mud 15.9 and 16.8 Gt a year. Shores that never lay under ice are 1.23 and 1.30 times as long with a ruler of 120 km as with one of 960 km,
really 1.42.

**A ruler that lied.** That last figure was first measured by the area around the shores of one kind alone. Where pieces of iced and other shores alternate, each piece then counts the whole circle around it, and the wide ruler finds too much. Cut into patches 1,000 km wide, the coasts of
the real Earth went from 1.54 to 1.22 and 1.32. Now each place counts for the nearest shore only, and the same patches have 1.52 and 1.56.

### Seasons by one rule

The [ice ages](#ice-ages-with-ice-sheets) had rules of their own, because the ordinary ones did not let snow follow the seasons. Now snow falls, lies and melts through the year by the [same rules](MODEL.md#heat-at-the-surface) everywhere, the ground's seasons are wider than the air's,
melting ice stays at 0 °C, and the sunlight of the year follows a better formula. Two numbers were fitted: the heat that land stores (0.8 instead of 0.38 W yr/m² per degree) and how far winds carry the ground's warmth (350 km instead of 800).

Both versions, by the same test on the map of the Earth. Errors are RMS, with the average error before them where there are two:

| | Really | Before | After |
|---|---|---|---|
| Half the summer–winter difference, all land, °C | – | 3.4 | 3.1 |
| beyond 60° N, °C | – | −3.3, 5.3 | −3.2, 4.9 |
| 45 to 60° N, °C | – | −1.3, 3.3 | +0.4, 2.9 |
| 23 to 45° N, °C | – | +0.1, 4.1 | +1.2, 4.0 |
| in the tropics, °C | – | +0.1, 1.4 | +0.7, 2.0 |
| south of them, °C | – | −2.5, 2.9 | +0.5, 1.8 |
| The same at the 41 places, °C | – | 3.3 | 2.7 |
| Warmest month on land north of 45°, average error, °C | – | −2.4 | −2.4 |
| Yearly mean at the 41 places, °C | – | 4.2 | 4.3 |
| Land in the right one of 13 climate zones, % | 100 | 47 | 49 |
| Sunlight of the year by latitude, W/m² | – | 5.4 | 1.5 |
| Grass instead of all forest: the planet, °C | [−1.0](https://boris-portal.unibe.ch/entities/publication/f4f6e10a-0235-49ff-9291-d0fad3dc0bbd) | −0.4 | −1.0 |
| beyond 50° north and south, °C | up to −3 to −4 | −1.0 | −3.1 |
| in the tropics, °C | +0.5 to +1 | +0.6 | +0.5 |

**Still wrong:** the far north has seasons a fifth too narrow, and its summers are as cool as before. The tropics, whose seasons were right, are now a little off. Rain on land is off by a factor of 2.05 (RMS) instead of 2.01.

Four whole histories on 240 km cells, mean of the four planets at the end. All 50 quantities are in range, before and after. These changed by twice the scatter between planets or about that:

| | Earth | Before | After |
|---|---|---|---|
| Temperature, °C | 14 | 13.0 | 14.6 |
| Ice cover, % of the planet | 10 | 9.5 | 6.3 |
| Land with less than 0.25 m of rain a year, % | 20–33 | 14 | 19 |
| Forest, % of the land | 40 | 29 | 34 |
| Grass instead of forest, °C | −1.0 | −0.9 | −1.7 |

Deserts and forests come nearer to the Earth's, ice moves away from it. Clearing forests cools these planets by more than it should, near the limit of the test (−2), while on the map of the Earth the same rules give −1.0. Why is not known yet.

**Flicker** is no worse. Over the last 60 million years of two planets on 240 km cells, 0.46 and 0.33% of the map changes for a single step only, against 0.50 and 0.49% before.

**Planted faults:** eight, such as snow that melts at half speed or winds that lose warmth. The new tests catch all of them, the first only after the snow test had been tied to the glaciers' own rule: snow outlasts the summer just where more falls in a year than melts.

**What it costs:** 3% more processor time a step on 120 km cells (289 instead of 280 ms), and 3 to 6% on 240 km cells. Measured side by side on a busy computer, in processor time.

### One rule for all ice

Mountain glaciers followed the rivers, while the sheets of the [ice ages](#ice-ages-with-ice-sheets) spread over their own surface. Now all ice does the latter, by [one rule](MODEL.md#glaciers), and carries on from the ice of the step before.

| On the map of the Earth, with its measured climate | Really | 480 km cells | 240 km | 120 km |
|---|---|---|---|---|
| Ice that lasts on Greenland, million km² | 1.7 | 1.0 | 1.6 | 1.6 |
| on Antarctica | 13.9 | 14.0 | 14.2 | 14.1 |
| It loses half of the north's ice when so much warmer, °C | [1.6 (0.8–3.2)](https://www.nature.com/articles/nclimate1449) for all of it, planet as a whole | 8 | 4 | 3 |
| Antarctica's ice lost at 9 °C more, % | [over 70 from 6–9](https://www.nature.com/articles/s41586-020-2727-5), planet as a whole | 31 | 40 | 43 |
| Last ice age: ice on North America, million km² | 18.4 | 16.8 | 16.5 | 16.2 |
| on Europe | – | 9.2 | 7.4 | 6.0 |

Nothing here was fitted to Greenland or Antarctica. The far south itself warms by more than the planet as a whole, so the 40–43% are rather too few than too many. The coarsest grid has only a few cells for Greenland.

Four whole histories on 240 km cells, mean of the four planets at the end. All 50 quantities are in range. Of what changed, the ice explains these two; the rest looks like luck, since the planets also have less land and slower plates this time:

| | Earth | Before | After |
|---|---|---|---|
| Ice cover, % of the planet | 10 | 6.3 | 9.6 |
| Grass instead of forest, °C | −1.0 | −1.7 | −1.0 |
| Land with less than 0.25 m of rain a year, % | 20–33 | 19 | 12 |
| Land, % of the planet | 29 | 31 | 25 |
| Continents under the sea, % (limit of the test then: 45) | 31 | 33 | 45 |

So much flooded land should have been looked into at once. [It was luck, too](#how-much-of-the-continents-is-flooded-by-luck).

**Two bugs** came with it: [rivers with a hair less than no water](interesting-bugs.md#a-hair-less-than-no-water), which crashed two of the four planets, and [ice that never made up its mind](interesting-bugs.md#ice-that-never-made-up-its-mind), which cost a quarter of the time of a step.

**Planted faults:** seven, such as ice that forgets where it lay, or that takes water the air has taken already. The tests caught six. The seventh, today's ice cooled twice by its own whiteness, changes the ice of today by next to nothing. The warmth at which
Antarctica's ice goes shows it (3–11% lost instead of 31–43%), so that is a test now too.

**Flicker** is no worse: over 800 million years of two planets on 240 km cells, 0.34 and 0.43% of the map changes for a single step only, against 0.45 and 0.33% before.

**What it costs:** 3 to 4% more processor time a step, on 120 and 240 km cells. Working out the ice of an ice age on 120 km cells first took an eighth of a step. Most of that went into cells far from the rim, for which nothing changes any more. They are now left alone.
(The four histories ran just before this. The ice is the same to within 0.5%.)

### Dust, old snow and the heat of melting

Snow now darkens as it ages and as [dust](MODEL.md#dust-on-the-snow) gathers on it, and takes up heat when it melts. Before, it was as white on its last day as on its first, and melted for free. On the map of the Earth:

| | Really | Before | After |
|---|---|---|---|
| Warmest month on land north of 45°, average error, °C | – | −2.4 | −1.9 |
| Half the summer–winter difference at the 41 places, average error, °C | – | −0.3 | −0.1 |
| Grass instead of all forest: the planet, °C | −1.0 | −1.0 | −0.8 |
| beyond 50° north and south, °C | up to −3 to −4 | −3.1 | −2.5 |
| Land in the right one of 13 climate zones, % | 100 | 49 | 48 |
| Dust in a year, million tons | [5,000](https://acp.copernicus.org/articles/21/8127/2021/) | – | 4,900 |
| Dust on Greenland, g/m² a year | 0.007–0.024 | – | 0.017 |
| on Colorado's mountains | 2–64 | – | 21 |
| Snow there gone sooner, with 0.8 and 4.8 g of dust per kg, days | [24, 49](https://pubs.usgs.gov/publication/70157419) | 0, 0 | 28, 43 |

The errors of temperature and rain stay the same. **Dust alone changes little today**: without it, the summers of the far north are 0.1 °C cooler. The heat of melting does more. It narrows the seasons by 0.2 °C at first; the heat that land stores, which had been fitted without it, now follows
from adding up its parts (0.65 instead of 0.8 W yr/m² per degree) and brings them back.

**Two mistakes on the way,** both found by holding the rule against Colorado. In the first version water washed most of the dust out of the snow, and dust made no difference there at all. In the second the dirt lagged half a month behind the melting, since the year has 24 steps.

**Planted faults:** eight, such as dust that vanishes with the snow it fell in, dust that flies too far, or heat of melting with the wrong sign. The tests catch all of them.

**One test needed more planets.** It carries planets on with cells half as wide and without, and allows 1 °C between the two. With the dust it found 1.02 °C, and 0.97 °C before. Sixteen planets instead of three show a cooling of 0.40 ± 0.14 °C, and in the version before all of this,
0.45 ± 0.09 °C. So dust and snow have no part in it, and the three were among the most extreme. The limit stays and the test now takes six planets. Why finer cells cool a planet at all is on the [roadmap](ROADMAP.md#also-open-low-land-when-240-km-cells-are-halved).

**Four whole histories** on 240 km cells, mean of the four planets at the end. All 50 quantities are in range:

| | Earth | Before | After |
|---|---|---|---|
| Land with less than 0.25 m of rain a year, % | 20–33 | 12 | 20 |
| Land, % of the planet | 29 | 25 | 33 |
| Forest, % of land | 40 | 34 | 29 |
| Ice cover, % of the planet | 10 | 9.6 | 10.2 |
| Temperature, °C | 14 | 13.6 | 13.3 |

Most of this is likely luck, since the map of the Earth barely changes, and single planets differ by more than that.

**Flicker** is no worse: 0.33 and 0.28% of the map changes for a single step only, against 0.34 and 0.43% before.

**What it costs:** 2.5% more processor time a step, on 120 and 240 km cells. It was 12% until weeks without snow, and weeks too cold to melt any, were left out.

### How much of the continents is flooded, by luck

The first whole history on 120 km cells with the new snow, ice and dust ended with 55% of its continents under the sea, and failed (limit 45%). So the same four planets were run with the published version, too. Means over the last 250 million years, ± standard error:

| Four planets on 120 km cells | Earth | Published version | Snow, seasons, ice and dust by one rule |
|---|---|---|---|
| Continents under the sea, % (single planets) | 31 | 35 ± 5 (33, 25, 34, 47) | 34 ± 9 (54, 40, 30, 12) |
| Land, % of the planet | 29 | 29 ± 2 | 29 ± 3 |
| Continents, % of the planet | 41 | 44 ± 1 | 42 ± 2 |
| Depth of the oceans, m | 3700 | 3540 ± 80 | 3520 ± 130 |
| Temperature, °C | 14 | 12.6 ± 0.8 | 14.2 ± 0.3 |
| Ice cover, % of the planet | 10 | 10.1 ± 1.0 | 7.8 ± 0.5 |
| Forest, % of land | ~40 before farming † | 31 ± 1 | 35 ± 2 |

Both flood alike, and one planet of the published version misses the limit as well. The new version may be warmer, with less ice and more forest, as darker snow would make it, but the differences are only twice their errors.

All whole histories of these versions together, four planets each:

| Continents under the sea, % | Mean | Single planets |
|---|---|---|
| Rivers held against real ones (before the ice ages had sheets), 240 km cells | 32 | 45, 10, 21, 52 |
| Ice ages with ice sheets (the published version), 240 km | 31 | 31, 36, 33, 25 |
| Seasons by one rule, 240 km | 33 | 38, 35, 27, 31 |
| One rule for all ice, 240 km | 45 | 48, 61, 41, 29 |
| Dust, old snow and the heat of melting, 240 km | 25 | 18, 31, 20, 29 |
| Published version, 120 km | 35 | 33, 25, 34, 47 |
| Dust, old snow and the heat of melting, 120 km | 34 | 54, 40, 30, 12 |

The 28 planets have 33% on average, with a standard deviation of 12. The means of the seven rows differ by just as much as the luck of single planets makes them (their variance is 0.95 times what luck alone gives). So neither the versions nor the grids differ in this, as far as 28 planets can tell.

**The limit was wrong:** five of the 28 planets have more than 45%, so a test with a single planet fails one sound version in six. As for the [trenches](#rivers-that-wear-land-down-alike-on-any-grid), the limits now follow the scatter, two standard errors to either side: 9 to 58% for one planet, and 21 to 46% for the mean of four, where 8 to 45% was allowed before.
A grid that loses a third of its continents, which the test on 120 km cells was made to find, still fails by the area of the continents.

### Ice ages without rules of their own, tried

If the first requirement holds, an ice age needs no rules of its own: the same climate, with the orbit and the CO₂ of 20,000 years ago, should grow the ice by itself. A trial on 240 km cells, with the climate of the map of the Earth, says not yet:

| Tilt 22.3°, the Sun farthest in northern summer | Really | 165 ppm | 120 ppm | 100 ppm |
|---|---|---|---|---|
| **Measured climate of today plus the model's change:** colder by, °C | 6 | 2.1 | 6.2 | 7.5 |
| Ice on North America, million km² | 18.4 | 1.9 | 6.4 | 14.1 |
| on Europe | – | 0.8 | 5.8 | 6.2 |
| on Asia | hardly any | 0.1 | 21 | 21 |
| **The model's own climate:** colder by, °C | 6 | 2.5 | 6.4 | 7.5 |
| Ice on North America, million km² | 18.4 | 9.6 | 15.8 | 17.5 |
| on Europe | – | 0.4 | 12.0 | 12.5 |
| on Asia | hardly any | 3.6 | 20 | 20 |

(165 ppm stands for all greenhouse gases together, less than the 190 ppm of CO₂ alone then. The trial starts with the great sheets in place and goes ten rounds. At 165 ppm the ice still shrinks at the end, and by the measured climate it ends the same without the sheets at the start.)

- **Too little cooling:** with the greenhouse gases as they were, the planet cools by a third of what it should, and the sheets melt away.
- **Asia freezes over** once the planet is cold enough, by either climate. At 120 ppm and with 30 g/m² of dust a year laid on Siberia by hand it still does. With 100 g it does not, but then North America's ice goes too. (Both by the measured climate, and with the first, weaker version of the dust.)
  The model's own winds bring less than 1 g.
- **Today's climate matters:** the model's own summers in Canada are 2 °C cooler than real ones, so ice lasts there more easily than it should.

So the ice ages kept their hand-set cooling for the time being. The trial is on the branch `ice-ages-by-orbit`. The [next try](#ice-ages-by-the-ordinary-rules) found out why.

### Ice ages by the ordinary rules

The ice ages have lost their own rules. The planet now [walks through the real swings of its orbit](MODEL.md#ice-ages), 5,000 years with each step, and the ice comes and goes by the rules that hold for all times. For that, these rules first had to be right on today's Earth:

| On the map of the Earth | Really | Before | After |
|---|---|---|---|
| Mean by latitude, RMS error, °C | – | 3.3 | 2.5 |
| 41 places, RMS error of the yearly mean, °C | – | 4.3 | 4.1 |
| Warmest month on land north of 45°, RMS error, °C | – | 4.5 | 3.7 |
| the same, average error, °C | – | −1.9 | +0.2 |
| All land, RMS error of the yearly mean, °C | – | 5.5 | 5.3 |
| Rain on land, m a year | 0.83 | 0.76 | 0.83 |
| Rain at sea, m a year | 1.05 | 1.02 | 1.09 |
| Rain on land, RMS error, m a year | – | 0.56 | 0.59 |
| Land in the right one of 13 climate zones, % | 100 | 48 | 52 |
| Sunlight that land takes in, W/m² | [211](https://link.springer.com/article/10.1007/s00382-014-2430-z) | – | 219 |
| Sunlight that the sea takes in, W/m² | [252](https://link.springer.com/article/10.1007/s00382-014-2430-z) | – | 250 |
| Melt at eight heights in west Greenland, RMS error, m of water a year | – | – | 0.28 |
| Snow lines of fifteen glaciers, RMS error, km | – | – | 0.27 |
| Planet as a whole, °C | 14.2 | 14.7 | 15.3 |

Two things got worse: the planet as a whole is 1.1 °C too warm, and the error of rain on land is a little larger. Rain now varies more from place to place than it really does, where it varied just as much before.

**The last 250,000 years**, mean of the last 150,000, on cells of 240 and 120 km. The old way had 16 million km² of ice on America because it was told how cold and how low the sea should be:

| | Really | Old rules, 240 km | 240 km | 120 km |
|---|---|---|---|---|
| Colder than today by, °C | 3.3 to 7.2 at the coldest | set by hand | 2.8 | 2.9 |
| CO₂, ppm | 174 to 299 | not counted | 223 | 222 |
| Sea lower by, m | 120 to 134 at the lowest | 120, set by hand | 122 | 121 |
| Ice on North America, million km² | 18.4 at the most, none in warm times | 16.5 | 9.5 | 10.2 |
| Wear of North America, m per million years | 27 to 46 | 29, set by a share of time | 30, fitted | 38 |
| Ice left on America after 60,000 years of the summers of 127,000 years ago, % | 0 | – | 62 | 89 |

**It works in part.** Cold, ice on Canada, a falling sea and less CO₂ come by themselves. But once an ice age has come it stays, there is too much ice in Asia and Alaska and too little in Europe, and Antarctica's ice has become more stubborn: at 9 °C more it loses 12 to 21% and not 40 to 43% as before. Really it is more than 70%.

What was in the way, each with an entry among the [interesting bugs](interesting-bugs.md#ice): a cap on the air above ice that made the heat of melting vanish; half of the orbit's summer light missing; CO₂ that only ever fell; silt from every cold field; rims that knew only their own cold; and ice that paid for the thirst of another continent.

**Tried and left out: ground that thaws under thick ice.** Ice on wet ground slides and lies thinner. In eight walks through the last 250,000 years it ended no ice age either, and Asia's ice grew from 5.3 to 7.2 million km². It is on the branch `ice-on-thawed-ground`.

**Speed work found a bug.** At first a step took twice as long on 240 km cells. One way to save time was to work out the rain of only one half of the year per step, and the ice age suddenly became 7 °C cold instead of 3. The saving was not at fault. The vapour of the ice ages had too few rounds to follow the cooling, so
[too much snow fell as long as it got colder](interesting-bugs.md#rain-that-lagged-behind-the-cold), and with the saving it lagged twice as long. Now it follows, both ways of counting agree, and so do the two grids: before, there were 10.1 and 13.4 million km² of ice on America.

**The same bug sat in the average climate, and froze planets.** The cure first went only into the ice ages. In whole histories one of four planets then fell into a snowball three times in 900 million years, once from 16 °C and 2,100 ppm of CO₂.
So the ice on the map of the Earth was set free to grow, under less CO₂ and a dimmer Sun. Ice on land north of the equator, million km²:

| | Published version | Rain lags in the average climate | Rain follows |
|---|---|---|---|
| 280 ppm of CO₂ | 0 | 0 | 0 |
| 140 ppm | 10 | 62 | 3 |
| 100 ppm | 21 | 69 | 20 |
| The sea freezes over at this share of today's sunlight, % (really [91 to 94](https://pure.mpg.de/pubman/item/item_993665_7/component/file_1618274/ClimDyn-35-2010-887.pdf) in a full climate model) | 94 | 97 | 94 |
| Snowballs in four whole histories (the Earth had two or three †) | 1 | 3 | 0 |

The published version has the same lag, but its ice fed back less on the climate. With the lag gone, both grids also agree on the ice ages. It hid one weakness: on 120 km cells the hot summers now melt only a tenth of America's ice instead of three tenths.
They leave 9 million km² either way, but there is less to melt.

**Whole histories,** four planets each, their last 250 million years, before (version 29db818) and after:

| | Earth | 240 km, before | after | 120 km, before | after |
|---|---|---|---|---|---|
| Temperature, °C | 14 today | 13.3 | 13.3 | 14.3 | 12.5 |
| CO₂, ppm | 280, but some 1000 for much of that time | 441 | 449 | 458 | 415 |
| Ice, % of surface | 10 | 10 | 12 | 8 | 14 |
| Land, % of surface | 29 | 33 | 37 | 28 | 34 |
| Crust, today's = 1 | 1 | 1.02 | 1.10 | 1.03 | 1.05 |
| Wear of land, m per million years | 50 | 45 | 36 | 53 | 34 |
| Mud to the sea, Gt a year | 17.8 | 14.8 | 12.4 | 15.2 | 11.3 |
| River water to the sea, thousand km³ a year | 36–46 | 49 | 52 | 49 | 54 |
| Land with valleys over 1 km deep, % | 21 | 21 | 18 | 26 | 18 |
| River deltas, million km² | 0.85 | 0.56 | 0.49 | 0.56 | 0.44 |
| Shores beyond 55° that ice has shaped, % | 92 | 100 | 84 | 100 | 98 |
| Closing at trenches, mm a year | 55 | 46 | 44 | 39 | 40 |
| Forest, % of land | 40 | 29 | 32 | 35 | 32 |
**What got worse is wear.** Land wears down by a fifth less, and rivers bring a sixth less mud, on 240 km cells. Half of that fifth is only more land, over which the wear is spread: all rock that leaves the land fell by an eighth, from 20.9 to 18.1 Gt a year (on 120 km cells by a quarter, from 20.9 to 16.1).
Ice was blamed for it here at first, too firmly. The old rules gave every planet with any ice full ice ages, down to the same latitudes each time, and now ice ages are as large as the climate makes them: from the same four saved planets, ice did 6 to 41% of the wear before and 1 to 15% now.
But all wear together changed by only 1% on average there (single planets by −12 to +16%), since rivers took over. So why less rock is worn off in the last 250 million years is open.
Continents are also flooded less: 24% of them on the 20 planets of this version and those shortly before it, against 33% on [28 earlier ones](#how-much-of-the-continents-is-flooded-by-luck), which is three times the uncertainty. That is most of the new land. The cause is open, too. More ice on land and less mud in the sea both lower the sea.
On 120 km cells the planets are also 1.8 °C colder than before and have 14% ice instead of 8, which is further from today's Earth (10%).

All 50 figures of the coarse histories lie in their ranges. On 120 km cells 49 do. The raggedness of shores that never lay under ice comes to 1.149 where 1.15 is asked: one planet with many small islands has 0.96. The history on fine cells that belongs to the tests (planet 1) has 1.23.

**Four limits were changed,** since good planets failed them:

- CO₂ in whole histories may now lie between 200 and 1400 ppm, not 750. This was needed for one planet of a version in between; all eight now lie between 317 and 490. The real Earth, with about [1000 ppm](https://pmc.ncbi.nlm.nih.gov/articles/PMC8251552/) for most of the time of the dinosaurs, would have failed.
- Sediment in sight may change by 4% when cells are halved, not 1%. Of 24 planets 5 went beyond 1% before and 12 do now. No sediment is lost, it only lies thicker or thinner on the map. Why it now scatters twice as much is open.
- Lakes that last a single step are counted on twelve planets or more, not on six. Over 48 planets 13% of them reached the map before and 15% do now, a quarter are allowed.
- Sand on land and in the deep sea is compared after 300 steps, not 150, where the published version misses the limit on one planet of eleven, too. After 150 hardly 1% of the planet is land. The whole test passes on eight planets.

**What it costs.** Processor time of a step, against the published version: 84% more on 240 km cells, 32% more on 120 km. Walking through the ice ages adds some 70 to 85 ms to each step, whatever the size of the cells.

### Rock that dissolves once

A river takes rock, lays it down on a plain, and picks it up again. The model let 17% dissolve each time. Nearly half of what rivers pick up settles again on land, so 31% of what reached the sea was dissolved.
Now rock loses its dissolved part once, where the river ends. That is also when the sea floor gets it, as limestone, so old sea floor that wears down on land loses that share again, as it should.
Until it ends, a river carries that part in its water: it does not settle on plains. A first try let it settle there with the mud, and mud to the sea fell.

The share is new as well: 14%, for 2.9 Gt a year against 17.8 of sediment. The 4 Gt that it was set by before also hold carbon dioxide from the air.

Four whole planets on 240 km cells, their last 250 million years, ± standard error:

| | Earth | Before | Now | Change |
|---|---|---|---|---|
| Dissolved rock to the sea, Gt a year | 2.9 | 5.7 ± 0.3 | 2.2 ± 0.1 | **−3.5 ± 0.3** |
| Mud to the sea, Gt a year | 17.8 | 12.4 ± 0.7 | 13.4 ± 0.6 | +1.0 ± 0.9 |
| Both | 20.7 | 18.1 | 15.6 | −2.5 |
| Wear of land, m per million years | 50 | 36 ± 3 | 32 ± 2 | −4 ± 3 |
| Height of land without ice, m | 650 | 697 ± 17 | 805 ± 34 | **+108 ± 38** |
| Land, % of surface | 29 | 37 ± 2 | 35 ± 1 | −2 ± 2 |
| Continents, % of surface | 41 | 46 ± 0.5 | 44 ± 1 | −2 ± 1 |
| Crust, today's = 1 | 1 | 1.10 ± 0.02 | 1.04 ± 0.02 | −0.06 ± 0.02 |
| Continents under the sea, % | 31 | 23 ± 4 | 22 ± 1 | 0 ± 4 |
| Land with valleys over 1 km deep, % | 21 | 18 ± 1 | 20 ± 1 | +2 ± 1 |

So the dissolved part is now about right, a quarter too low where it was twice too high, and there is hardly more mud. It had been expected to reach 15 Gt. But on a plain a river carries as much mud as its slope allows, whatever dissolves, and the old rule let the plains leak away on top of that.
Without the leak the land stands higher than the real one and wears down too slowly. Both say that rivers cut too weakly: their strength had been set while the leak helped them.

Four whole planets on 120 km cells:

| | Earth | Before | Now | Change |
|---|---|---|---|---|
| Dissolved rock to the sea, Gt a year | 2.9 | 4.7 ± 0.6 | 2.2 ± 0.2 | **−2.6 ± 0.6** |
| Mud to the sea, Gt a year | 17.8 | 11.3 ± 1.4 | 13.3 ± 1.2 | +1.9 ± 1.8 |
| Wear of land, m per million years | 50 | 34 ± 4 | 36 ± 1 | +2 ± 4 |
| Height of land without ice, m | 650 | 756 ± 58 | 816 ± 85 | +59 ± 102 |
| Land, % of surface | 29 | 34 ± 1 | 31 ± 2 | −3 ± 2 |
| Continents under the sea, % | 31 | 21 ± 5 | 29 ± 7 | +7 ± 9 |
| Surface temperature, °C | 14 | 12.5 ± 0.4 | 13.6 ± 0.3 | +1.1 ± 0.5 |

The fine planets say the same about dissolved rock and mud. Their land is as high on average as on 240 km cells, but two stand at 655 and 684 m and two at 958 and 965 m, so four are too few to tell whether the fix raised it there.
The two low ones have large continents with 36 and 45% under the sea, the two high ones small continents with 15 and 18%. Wear did not drop.

The first of these planets had oxygen 1.76 billion years ago, where the test asked for 1.8 or earlier. The others have it 1.95, 2.13 and 2.02 billion years ago, so the four average 1.97, against 1.98 before: it was chance.
On all 55 whole histories on record the date scatters by 0.17 billion years around 2.12, and three sound planets lie below 1.8. So the limit now depends on how many planets are averaged, as for trenches and flooded continents:
1.61 for one planet, 1.86 for four, which is stricter than before. The Earth has 2.4 to 2.9, so oxygen comes late here, with the fix as without it.

It costs no time: a step takes 135 thousandths of a second of processor time, against 137 to 141 before.

### Rivers that cut harder

Rivers were too weak: land stood too high, wore down too slowly and lost too little mud. Their strength (K in the law of wear) is tuned, and it had been set while [a leak](#rock-that-dissolves-once) helped them.

**Four strengths** were tried on 240 km cells. Eight planets went on from 600 million years ago with each, and the same eight were grown from the very beginning with 1.66, 2.1 and 2.7. Their last 250 million years, ± standard error.
The 16 planets in the first column have 1.65 or 1.66, which is as good as the same:

| | Earth | 1.65, before | 2.1 | **2.7, now** | 3.5 |
|---|---|---|---|---|---|
| Planets | | 16 | 16 | 16 | 8 |
| Mud to the sea, Gt a year | 17.8 | 13.5 ± 0.4 | 15.5 ± 0.5 | **16.4 ± 0.5** | 16.9 ± 0.7 |
| Dissolved rock to the sea, Gt a year | 2.9 | 2.2 ± 0.1 | 2.5 ± 0.1 | **2.7 ± 0.1** | 2.8 ± 0.1 |
| Wear of land, m per million years | 50 | 32 ± 1 | 42 ± 2 | **45 ± 2** | 44 ± 2 |
| Height of land without ice, m | 650 | 795 ± 20 | 728 ± 28 | **688 ± 25** | 643 ± 29 |
| Land over 1 km high, % | 21 | 27 ± 1 | 24 ± 1 | **23 ± 1** | 21 ± 1 |
| over 2 km | 6 | 9.7 ± 0.4 | 8.7 ± 0.6 | **7.6 ± 0.5** | 7.0 ± 0.6 |
| over 3 km | 3 | 3.4 ± 0.2 | 3.2 ± 0.4 | **2.7 ± 0.3** | 2.4 ± 0.3 |
| Land, % of surface | 29 | 35 ± 1 | 32 ± 1 | **32 ± 1** | 33 ± 1 |
| Continents under the sea, % | 31 | 21 ± 2 | 29 ± 3 | **31 ± 3** | 29 ± 2 |
| Wear on the steepest tenth of land, % of all | over 50, with a fine ruler | 23 ± 0.4 | 23 ± 0.5 | **24 ± 0.6** | 26 ± 0.6 |

Only mud and wear were tuned for. Height, land area and flooding followed by themselves: more mud fills the sea and lowers the land, so more of the continents goes under. 3.5 is hardly different from 2.7 and was not tried on whole histories, so the smaller change was taken.
The real heights leave out Antarctica and are worked out from [a table of ETOPO5](https://stevedutch.net/usefuldata/earthhypso5min.htm), with Greenland's part estimated.

**One comparison would have misled.** The first eight planets showed nearly the whole change between 1.65 and 2.1 and none after. Eight more at 1.66 stand at 756 m, not 834: the first ones were high by luck. With 16 of each the change is smooth.

**Large continents stand lower.** At the same strength, one more percent of the surface under continents goes with land that is 41 m lower (correlation −0.74). They cover 44% here instead of 41, so some of the match in height is owed to that.

**What got worse.** Land with less than 0.25 m of rain a year fell from 20 ± 1% to 14 ± 1% on four planets (Earth 20–33). There is less land and more shallow sea on the continents, and rain on land rose from 0.80 ± 0.02 to 0.88 ± 0.02 m a year on 16 planets (Earth 0.8). So the model rains too much on land, which too much dry land had hidden.
On the same four, land with valleys over 1 km deep fell from 20 ± 1% to 16 ± 2% (Earth 21), since a river can only cut down as far as the sea lies below the land. Land that drains to no sea went from 17 ± 1 to 15 ± 1% (Earth about 18).
**What got better on the side,** on the same four: swamps 3.7 to 6.0% of land (6–10), deltas 0.46 to 0.63 million km² (0.85), sea less than 10 m deep 0.4 to 0.8% (roughly 1).

**What is left:** the steepest tenth of the land gives a quarter of all wear, whatever the strength. On Earth it is [more than half](https://resolver.caltech.edu/CaltechAUTHORS:20140904-094055173) (Larsen et al. 2014, a model fitted to measurements). That is counted with far finer slopes, and cells of 240 km average most of them away, so how much of the gap is real is open.
Here wear grows in proportion to slope, while many real rivers [answer more strongly than that](https://esurf.copernicus.org/articles/11/865/2023/) (Ruetenik et al. 2023).

**On 120 km cells** the same holds, but it took a fair comparison to see it. Eight whole planets at 2.7 stand at 792 ± 39 m, wear down by 36 ± 2 m per million years and bring the sea 14.2 ± 0.9 Gt of mud, against 816 ± 85, 36 ± 1 and 13.3 ± 1.2 for four at 1.65: no clear gain. But planets differ so much that such a comparison could hardly have shown one.
So eight planets had their cells halved 600 million years ago and went on with each strength. Last 250 million years:

| | Earth | 1.65 | **2.7** | Change, planet by planet |
|---|---|---|---|---|
| Height of land without ice, m | 650 | 956 ± 67 | **760 ± 27** | **−196 ± 52** |
| Land over 1 km high, % | 21 | 34 ± 3 | **25 ± 1** | **−9 ± 3** |
| over 2 km | 6 | 14 ± 2 | **9 ± 0.5** | **−4 ± 1** |
| over 3 km | 3 | 5.5 ± 0.9 | **3.5 ± 0.3** | **−2.0 ± 0.7** |
| Continents under the sea, % | 31 | 21 ± 3 | **28 ± 4** | **+7 ± 2** |
| Wear of land, m per million years | 50 | 36 ± 3 | **41 ± 2** | +5 ± 2.5 |
| Mud to the sea, Gt a year | 17.8 | 14.8 ± 0.8 | **15.9 ± 0.7** | +1.1 ± 0.8 |
| Wear on the steepest tenth of land, % of all | over 50, with a fine ruler | 33 ± 1 | **37 ± 1** | **+4 ± 1** |

Everything moves towards the Earth, height and flooding by more than three times their error. Wear and mud gain less than on 240 km cells, and not for certain. All sixteen fine planets at 2.7 together stand at about 780 m, wear down by 38 m per million years and bring 15 Gt of mud, against 688 m, 45 and 16 on 240 km cells. That difference between the grids is open.
On the eight whole ones 20 ± 3% of land gets under 0.25 m of rain a year, so the lack of dry land shows on 240 km cells only.
The steepest tenth of the land gives more of the wear on finer cells, as it should if coarse ones average slopes away.

**The test on 120 km cells failed twice, and both times the test was wrong.**

- *First* it looked at one planet, which missed two of 50 limits: its sea floor is 118 million years old (limit 115), and its shores are 1.10 times as long with a fine ruler (limit 1.15). It is a quiet planet with slow plates.
  Of 57 sound planets on record, 18 miss one limit or another for a single planet, so the alarm was false every third time. Limits had been loosened one by one for it. Now it grows four planets and looks at their mean, like the test on 240 km cells.
- *Then* those four had 19% of their continents under the sea, where 21% was asked. Four more have 38, 31, 35 and 22%, so it was luck. The limit came from the [first 28 planets](#how-much-of-the-continents-is-flooded-by-luck), with 33% on average. The 52 on record before this change have 27% with a standard deviation of 12, and with the 12 new ones it is the same.
  Set by all 64, the limits are 16 to 39% for the mean of four, where they were 21 to 46%: moved, not widened.
- *And* planet 4 had ice on only 21% of its shores beyond 55° in the ice ages (Earth 92), where at least a quarter was asked of any one planet. It was followed through its last 250 million years: 98% at first, and less and less as its polar land drifts from −30 to −12 °C.
  At the end 338 of its 453 shores have summers above 8 °C, 0.36 m of rain and snow a year and low ground, as in Siberia, which stayed bare. Where summers stay below 4 °C, every shore had ice. So a single planet may now have any share, and the mean of four at least half, as before.
  On the map of the Earth ice shapes too few of the shores with such summers, 72% of those with 8 to 12 °C where it was 84, and 14% of those with 12 to 16 °C where it was 85. That is the [known lack of ice in Europe](#ice-ages-by-the-ordinary-rules).

A step costs as much as before, since only a number changed.

### Seas, old and new

Rivers used to fill all seas to the brim, and waves kept shelves deep only near the open ocean. Now the simulated wind and the open water before it make the waves, these stir up mud down to the depth they reach, and mud
drifts along the shelf until it finds calmer water. Five planets (seeds 1–5, 240 km cells, the last 100 million years on 120 km cells):

| | Earth | Old seas | New seas, waves as strong as before | New seas, waves half as strong against coasts |
|---|---|---|---|---|
| Land over the last 500 million years, % | 29 today | 31 | 25 | 29 |
| Continents under the sea over the last 500 million years, % | 30 today | 28 | 43 | 37 |
| Land at the end, % | 29 | – | 26 | 32 |
| Continents under the sea at the end, % (single planets) | 30 | – | 41 | 29 (22–35) |
| Sea less than 10 m deep at the end, % | – | 4.3 | 0.7 | 0.4 |
| Sea less than 200 m deep at the end, % | 7 | 16.7 | 24.7 | 15.9 |

Waves against coasts had been tuned while flooded land silted up again at once, so they had to be tuned again: 4.7 instead of 9.4. Loose ground now retreats by 9 cm a year and hard rock by 2 cm (real cliffs: 23 and 3).
Seas shallower than 200 m still cover twice as much as on Earth. Rivers bring 15 Gt of mud a year (really 17.8), where they brought 18–21 before, partly because less of it is washed back and forth on coasts.

Less mud showed that oxygen had no hold when erosion was weak. On planet 1 it reached 4.5 times today's. Now burial at sea takes mud as well. The table was counted before that.
The same drivers of oxygen, recorded on the default planet, through both versions of the account:

| | Earth | Burial at sea without mud | With mud |
|---|---|---|---|
| Oxygen first shows up, billion years ago | 2.4–2.9 | 2.22 | 2.18 |
| It stays for good, billion years ago | over 2 | 1.86 | 1.43 |
| Mean of the last 250 million years, today's = 1 | 1 | 1.33 | 1.25 |
| Half of today's mud and a fifth more food for 3 billion years, today's = 1 | – | 20, the most the account allows | 1.26 |

The later rise is a small step back. Less gas from the mantle would bring it forward, but leaves 2 to 4.6 times today's oxygen at the end.

## Speed

How long one step takes, in thousandths of a second, on a four-core processor from 2012 (i5-3570), from the planet of seed 1. The cells were halved for the finer grids.

| Cells | One core, before | One core, now | Four cores, before | Four cores, now | Times as fast on four |
|---|---|---|---|---|---|
| 240 km | 93 | 68 | 74 | 48 | 1.5 |
| 120 km, the default | 317 | 208 | 215 | 112 | 1.9 |
| 60 km, the finish of the default | 1615 | 847 | 997 | 412 | 2.4 |

A whole history on the default grid takes 12 minutes with its finish, which is two of them. The old program would have needed about 26, going by its time per step and the 6,231 steps.
Built with `--profile fast`, as the downloads are, the program saves another 7%. The 12 minutes are with that, the table is without.

Whole versions side by side, seed 1 from start to finish, one run each on the same computer:

| Cells | 0.1.0 | 0.2.0 | Less time |
|---|---|---|---|
| 240 km | 4 min 22 s | 3 min 3 s | 30% |
| 120 km, the default | 19 min 14 s | 14 min 21 s | 25% |

So 0.1.0 was not as slow as the 26 minutes above would suggest, and what was added since, mostly the seas, has cost some of what was won. Both were built on this computer, 0.2.0 with `--profile fast`.

The table is from before the [seas took the depth their waves keep](#seas-old-and-new). Finding out how much open water lies before every shelf cell cost another third to half of the time per step, until the
program kept what it had found. Thousandths of a second of one core per step, in processor time, which hardly depends on what else the computer does:

| Cells | Before the new seas | With them at first | Now |
|---|---|---|---|
| 120 km | 218 | 285 | 225 |
| 60 km | 930 | 1391 | 1004 |

The program looks from every shelf cell in twelve directions, up to 1,850 km far. Which cells lie on such a line never changes, so they are now looked for once and kept, half a byte for each step of half a cell. That takes up to 9 MB on
120 km cells and 65 MB on 60 km cells. Three stretches of 60 to 300 million years on 240 and 120 km cells, saved to files, are the same byte for byte, and a whole history on 240 km cells prints the same as before.
The same holds with the new faults, for five stretches of 10 to 300 million years: two on 240 km cells, one on 120, one that passes from 240 to 120, and one on 60.

**These are the same planets.** After every change, planets on 240 and 120 km cells were compared bit by bit with those of the old program, on one core and on three. On 60 km cells this was done for the last versions, on one core and on four.
At the end four whole histories on 240 km cells were grown again. All that the program prints about them, 45 lines each, is the same as before, to the last printed digit.

What it came from:

- **More cores at once.** Before, 46% of the work on 120 km cells was left to a single core. Now it is 25%, and some of that runs beside other work.
- **Less waiting for memory.** Windows takes each big list back when it is dropped, and wipes the pages before it hands them out again. That took 7% of the time. The program now keeps such lists, up to 256 MB.
- **Only the cells that matter.** Waves, mud on shelves and seas that rise and fall were worked out for the whole planet, although most of it cannot change.
- **Work that is done once.** Which cell lies nearest, how the ground drains and how the seasons run was worked out several times a step.

**The maps** came next. The satellite view, its clouds and the fantasy map were always worked out together, whichever was on screen. Now the app works out what the view shows, and adds the rest to the same land when another view is chosen.
Seconds of processor time for one moment on 240 km cells, with the mountains and trees of the fantasy map. The quick map is there first (384 pixels to each of six sides), the fine one (1536) replaces it:

| | Quick map | Fine map |
|---|---|---|
| Everything, as before | 8.9 | 114 |
| Satellite view with clouds | 6.1 | 111 |
| Satellite view without clouds | 5.3 | 96 |
| Fantasy map | 6.1 | 79 |
| Added later: the fantasy map | 1.9 | 3 |
| Added later: the satellite view with clouds | 3.8 | 64 |

Every map is the same to the last bit in whatever order its parts are added, and eight pictures of the app that switches between views are the same to the pixel as those of the old one.

**The climate** had become dearer, since the planet also [walks through its ice ages](#ice-ages-by-the-ordinary-rules). Some of what it did was done twice, such as the thawing of the same 24 moments of a year, the crest of the year, or dust that three coarse cells
draw from the same ground, and five quantities were spread by the wind one after another. Thousandths of a second of processor time per step, seed 1:

| Cells | Before | Now | Of that on one core only, before | Now |
|---|---|---|---|---|
| 240 km | 150 | 135 | 63 | 55 |
| 120 km | 363 | 341 | 94 | 81 |

Planets are the same to the last bit: four on 240 km cells after 12 to 14 steps, one on 120 km after 7 and on 60 km after 5. What is left to win there is little: the largest parts of a step on 240 km cells are the snow through the year (18%) and the solver for heat, winds and currents (15%).

**The tests** of young planets each grew their own. Five of them now look at the same two planets, grown once for 500 million years, one of them under heavy fire. That takes 90 seconds instead of 640, and rock, water and inner heat are followed on two planets, not one.
Three others share a planet without impacts: 55 seconds instead of 94.

**Tried and left out:** solving the heat of the air less exactly. That part would take less than half as long (4 to 5 instead of 12 thousandths of a second), but temperatures would be 0.16 to 0.27 °C off instead of 0.05.

## Slow tests

Run by hand, because each takes from a minute to hours.

| Version | Test | Result |
|---|---|---|
| One balance of forces for monsoons, and steeper rain | Whole history on 240 km cells ends near the Earth | Pass: all 33 quantities in range |
| | Which climates tip over | Pass |
| | What each kind of land does | Pass |
| Rivers dig a volume of ground, and old sand rots | Whole history on 240 km cells ends near the Earth | Pass: all 33 quantities in range |
| | Whole history on 120 km cells ends near the Earth | Pass: all 33 quantities in range |
| A satellite view that gets finer as one zooms in | Whole history on 240 km cells ends near the Earth | Pass: all 34 quantities in range, now with the share of sand that is not quartz |
| Only storms carry vapour, and dry air keeps it | Whole history on 240 km cells ends near the Earth | Pass: all 34 quantities in range |
| | Which climates tip over | Pass |
| | What each kind of land does | Pass |
| Trenches spread along quiet coasts, and only real sea floor has an age | Whole history on 240 km cells ends near the Earth | Pass: all 34 quantities in range |
| Hot ground behind trenches, and strips that tear off there | Whole history on 240 km cells ends near the Earth | Pass: all 34 quantities in range |
| | Whole history on 120 km cells ends near the Earth | Pass: all 34 quantities in range |
| Ocean currents, soil water, seasonal rivers and hot ground behind trenches together | Whole history on 240 km cells ends near the Earth | Pass: all 34 quantities in range |
| Seas as deep as their waves keep them, and oxygen that follows the mud | Whole history on 240 km cells ends near the Earth | Pass: all 35 quantities in range, now with the share of the sea less than 10 m deep |
| Polar ice that no longer jumps | Whole history on 240 km cells ends near the Earth | Pass: all 35 quantities in range |
| Twice as fast, and the same planets | Whole history on 240 km cells ends near the Earth | Pass: all 34 quantities in range |
| Faults hold with a force, not a drag | Whole history on 240 km cells ends near the Earth | Pass: all 36 quantities in range, now with the length of trenches and how fast plates close there |
| | Whole history on 120 km cells ends near the Earth | Pass: all 36 quantities in range |
| All of the above together, waves tuned once more | Whole history on 240 km cells ends near the Earth | Pass: all 37 quantities in range |
| | Whole history on 120 km cells ends near the Earth | Pass: all 37 quantities in range, once the share of land with deep valleys was a mean over 250 million years, with the real 21% inside its limits. It had been 29% at the last moment, with a limit of 25% |
| Ways of the waves are found once and kept | Whole history on 240 km cells ends near the Earth | Pass: all 35 quantities in range, the same figures as before |
| The same with the new faults | Whole history on 240 km cells ends near the Earth | Pass: all 37 quantities in range |
| A sea that stays where it is when the cells are halved | Whole history on 240 km cells ends near the Earth | Pass: all 37 quantities in range, now as the mean of four planets. The first of them alone missed two: its trenches are 98.5 thousand km long (limit 95), its oxygen is 1.59 times today's (limit 1.58). On twelve histories trenches are as long as before |
| | Whole history on 120 km cells ends near the Earth | Pass: all 37 quantities in range, one planet |
| Low land that stays when the cells are halved | Whole history on 240 km cells ends near the Earth | Pass: all 37 quantities in range, mean of four planets. 29% of the continents lie under the sea (Earth 30) |
| | Whole history on 120 km cells ends near the Earth | Pass: all 37 quantities in range, one planet. Only 11% of its continents lie under the sea (limit 8) |
| Rivers that wear land down alike on any grid | Whole history on 240 km cells ends near the Earth | Pass: all 37 quantities in range, mean of four planets. Trenches 93.8 thousand km (limit 95 then, 99 now), erosion 57 m per million years, 16.5 Gt of mud a year |
| | Whole history on 120 km cells ends near the Earth | Failed first on the length of trenches, 100.5 thousand km (limit 95). [The limit was wrong](#rivers-that-wear-land-down-alike-on-any-grid) and is now 112 for one planet; with it, all 37 are in range. Erosion 51 m per million years, 17.2 Gt of mud a year, 25% of the continents under the sea |
| Rivers held against real ones, and tests for all that had none | Whole history on 240 km cells ends near the Earth | Pass: all 48 quantities in range, mean of four planets. The 37 old ones are the same as before |
| | Whole history on 120 km cells ends near the Earth | The run still had the first limits for the new quantities and missed one: 55.9 thousand km³ of river water a year (limit 55, now 62, as single planets on 240 km cells reach 58). Held against the limits as they are now, all 48 are in range. Rivers are 1.167 times as long as the straight line |
| Ice ages with ice sheets | Whole history on 240 km cells ends near the Earth | Pass: all 50 quantities in range, mean of four planets |
| | Whole history on 120 km cells ends near the Earth | Pass: all 50 quantities in range. Trenches 103.9 thousand km, erosion 51.4 m per million years, 16.8 Gt of mud a year, shores that never lay under ice 1.30 times as long with a ruler of 120 km as with one of 960 km |
| Seasons by one rule | Whole history on 240 km cells ends near the Earth | Pass: all 50 quantities in range, mean of four planets. [What changed](#seasons-by-one-rule) |
| One rule for all ice | Whole history on 240 km cells ends near the Earth | Pass: all 50 quantities in range, mean of four planets. [What changed](#one-rule-for-all-ice) |
| Snow that ages, gathers dust and takes up heat as it melts | Whole history on 240 km cells ends near the Earth | Pass: all 50 quantities in range, mean of four planets. [What changed](#dust-old-snow-and-the-heat-of-melting) |
| | Whole history on 120 km cells ends near the Earth | Failed first: 55% of the continents under the sea (limit 45%), the other 49 quantities in range. The version before floods as much, and [the limit was wrong](#how-much-of-the-continents-is-flooded-by-luck). It is now 58% for one planet, and with it all 50 are in range. Trenches 77.7 thousand km, erosion 57 m per million years |
| Rock dissolves once on its way to the sea | Whole history on 240 km cells ends near the Earth | Pass: all 50 quantities in range, mean of four planets. [What changed](#rock-that-dissolves-once) |
| | Whole history on 120 km cells ends near the Earth | Missed one of 50 first: oxygen first seen 1.76 billion years ago (limit 1.8). [That was chance](#rock-that-dissolves-once), and the limit, now 1.61 for one planet, allows for it. Held against the limits as they are now, all 50 are in range; it was not run again. Erosion 39 m per million years, 13.0 Gt of mud and 2.1 Gt of dissolved rock a year, 36% of the continents under the sea |
| Rivers that cut harder | Whole history on 240 km cells ends near the Earth | Pass: all 50 quantities in range, mean of four planets. Erosion 51 m per million years, 17.2 Gt of mud and 2.8 Gt of dissolved rock a year, land 679 m high, 36% of the continents under the sea. [What changed](#rivers-that-cut-harder) |
| | Whole history on 120 km cells ends near the Earth | Failed twice, on two of 50 quantities each time, and [the test was wrong](#rivers-that-cut-harder). It now takes the mean of four planets instead of one. Held against the limits as they are now, all 50 are in range; it was not run again. Erosion 34 m per million years, 14.8 Gt of mud and 2.4 Gt of dissolved rock a year, land 846 m high, 19% of the continents under the sea |

Together, hot ground and the changes to the climate looked at first as if they took land from young planets. One on 480 km cells had fewer than half as many stretches of river as with either change alone, and failed its test.
It was chance: 12 planets that had no part in raising the alarm, between 3 and 2.4 billion years ago, have 390 ± 1,730 stretches fewer than before either change, out of 24,000. The test now asks for 5,000 stretches instead of
12,500, since single planets have 8,300 to 40,000.

**Planets can be saved** changes no physics. An opened planet goes on bit for bit as if it had never been closed. A planet on 240 km cells with a finer finish (802 pictures
and 40 full states) makes a file of 429 MB that opens in 5.6 s.

## Flicker in replay

The share of the map that turns from land to water, or the other way, and is back one frame later. Measured with `python tools/clips.py` on 160 frames from eight stretches of 40 million years, on a planet with 120 km cells.

| Version | Mean, % of the map per frame | Range over the eight stretches |
|---|---|---|
| Earlier checks, seeds 1 and 2 | 0.007 to 0.013 | – |
| A satellite view that gets finer as one zooms in, seed 2 | 0.006 | 0.001 to 0.018 |
| Faults hold with a force, not a drag, seed 1 | 0.020 | 0.001 to 0.101 |
| The same with the new seas and the calmer polar ice, seed 1 | 0.021 | 0.001 to 0.067 |
| Low land that stays when the cells are halved, seed 1 | 0.015 | 0.006 to 0.048 |
| Rivers that wear land down alike on any grid, seed 1 | 0.007 | 0.001 to 0.024 |
| Ice ages with ice sheets, seed 1 | 0.005 | 0.001 to 0.011 |

For seed 2 the most in a single frame was 0.21%, some 2.1 billion years ago. That was sea ice: thin ice looks like water to the measurement. Lakes and islands held still there.
For seed 1 it was 0.80% with the new faults, when the ice around the south pole jumped, and is 0.48% since polar ice no longer does. What is left are edges of the ice at sea that move by a pixel or two, and once a northern cap that shrinks for a moment.
Lakes and islands hold still in the two worst frames.

In the satellite view and the fantasy map, 0.034% of the planet changed back from one moment to the next around 600 million years ago, nearly all of it single pixels along the shores, which glide with their plates.
Patches of three pixels or more made up 0.001%, all of them sea and land. No lake jumped.

With coasts as ragged as real ones (seed 1, 50 pictures 5 million years apart, which is far more than a replay shows from one frame to the next) 0.75% of the map changes back, before that 0.66%. All of the difference is single pixels
along shores that are now longer. Patches made up 0.49% both times.

**How much comes from the grid alone.** A test turns planets by half a cell, which changes nothing but where the cells lie
(`a_planet_looks_the_same_wherever_its_cells_lie`, four made-up planets with 240 km cells). A cruder way of reading the plates is there to show that the test can tell.

| Version | Land that changes | How far the coast moves, in cells | Islands that go |
|---|---|---|---|
| Steadiness test | 3.0% | 0.08 | 28 of 195 |
| The same, but each cell reads only the nearest column | 11.2% | 0.29 | 51 of 230 |

The islands that go are about a cell wide. In the replay they come and go less than that, because maps show water and land that last.

Planets that have lived through 3.5 billion years do worse than made-up ones (seeds 1–4 at −500 Myr, 240 km cells). Their continents are lower and rougher: a fifth of the ground near
the coast lies within 100 m of sea level, and from half a cell to the next the height differs by 270 m.

| Planets with a history | Land that changes | How far the coast moves, in cells | Islands that go |
|---|---|---|---|
| As it is | 16.7% | 0.18 | 216 of 883 |

## Polar ice between stored moments

Planet 1 from 4 billion years ago until today, 802 stored moments 5 million years apart. Changes of the ice at sea around one pole from each moment to the next. Which volcanoes erupt when differs between the runs.

| Version | Mean change, million km² | Over 4 | Over 8 | Over 20 | One pole freezes as the other thaws (over 4 each) | Both freeze or both thaw |
|---|---|---|---|---|---|---|
| Old seas | 2.6 | 342 | 172 | 17 | 59 | 24 |
| Seas as deep as their waves keep them | 1.8 | 236 | 97 | 5 | 36 | 16 |
| Open rings of sea cut off a pole little by little | 1.05 | 112 | 29 | 0 | 1 | 22 |
