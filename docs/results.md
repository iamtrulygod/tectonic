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

**Storms and ocean currents** brought a step back that its tests did not see: rain falls too evenly, and deserts all but vanished. The limits
were on the error and the pattern, and both had improved. On 480 km cells its planets also began frozen for some 400 million years, which the next change mended.

**One balance of forces** brought the contrast back on land. Not all of the lost dry land should return: of the land under 0.25 m in the first version only 42% is really dry, now 75% is.
The driest quarter of the land is 67% in the right place (54% in the first version, 62% before this change). Steps back: rivers carry 53 thousand km³ a year (38 before, 36–46 on Earth),
the land stands 570 m high on average (650 before, 800 on Earth), and grass in place of all forest cools the planet by 0.39 °C (0.52 before, 1.0 in a full climate model).

**Where each column stands** is only a matter of speed: 2–5% less computing time per step. Seed 1 came out the same in every printed figure over its whole history.
