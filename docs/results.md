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

## Whole histories

Four planets (seeds 1–4, 240 km cells), averaged over their last 250 million years. Dry land is that of the last moment.

| Change | Temperature, °C | CO₂, ppm | Ice, % | Land, % | Crust, today's = 1 | Rain on land, m a year | Dry land, % | Forest, % | Erosion, m/Myr | Seafloor age, Myr |
|---|---|---|---|---|---|---|---|---|---|---|
| *Earth* | 14 | 280 | 10 | 29 | 1 | 0.8 | 20–33 | 40 | 50 | 64 |
| Coasts as ragged as real ones | 12.9 | 404 | 14 | 32 | 1.08 | 0.66 | 24 | 21 | 61 | 97 |
| Sand is booked where it lies | – | – | – | – | – | – | – | – | – | – |
