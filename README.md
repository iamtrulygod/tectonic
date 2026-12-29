# Tectonic

A desktop simulation of a rocky planet from 4 billion years ago to today and beyond. Plates move under
their own weight, continents grow and collide, winds carry rain inland, rivers and glaciers wear down
mountains, life spreads onto land, and asteroids strike. Everything emerges from physics and Earth's starting conditions, so each run gives a
different Earth-like planet, not a replay of our map.

[What it must be: one set of rules for all times and places](docs/PRD.md)

[How the model works, its sources, and how close it gets to Earth](docs/MODEL.md)

[Interesting bugs: what went wrong, why, and which test guards against it](docs/interesting-bugs.md)

[Results: how each version did in the tests](docs/results.md)

[Roadmap: what may come next](docs/ROADMAP.md)

## Get it

Download it for Windows, Mac or Linux from the [releases](https://github.com/iamtrulygod/tectonic/releases), unpack it and start `tectonic`. You need a graphics card that supports Vulkan, DirectX 12 or Metal.
The programs are not signed, so the first start brings a warning. On Windows, click **More info**, then **Run anyway**. On a Mac, close the warning and click **Open Anyway** under **System Settings > Privacy & Security**.

## Build it

You need [Rust](https://rustup.rs). A program that you build yourself uses all that your processor can do, and may run a little faster than the download.

```
cargo run --release --bin tectonic
```

The first build takes a few minutes. After that, `target\release\tectonic.exe` starts directly. `--profile fast` in place of `--release` builds for
longer and gives a program that needs 7% less time, in `target\fast`. Downloads are built that way too. Either program can be given a planet and a view to start with:
`tectonic.exe --level 7 --seed 1 --layer "Satellite view"` grows one on 60 km cells (level 5 is 240 km, 6 is 120 km).

## Use it

The planet is computed from 4.0 Ga forward while you watch. The whole history takes about
14 minutes at the default 120 km grid, or 3 at 240 km, on a four-core desktop from 2012. You can look at any earlier
moment while the rest is still being computed. The last 100 million years run on cells half as wide, which takes about three of those 14 minutes. To
leave that out, clear **Finer finish** on the **Planet** tab. The size of the cells on screen stands beside the time.

| To do this | Do that |
|---|---|
| Turn and zoom | Drag, scroll. Double-click to centre a point |
| Move through time | Drag on the timeline, press space to play, or use the arrow keys (10 Myr) |
| Change what is shown | Pick one of the 42 layers on the left. The legend is at the lower right |
| See the planet in detail | Pick **Satellite view** or **Fantasy map**, first in the list, at any moment. While time passes they are drawn coarsely, and finely once it stands still. Zoom in on the satellite view and hold still for a moment, and it draws that part more finely. **Clouds**, below, sets how much of the sky they cover, down to none. **Sea floor** goes from a photograph, which never shows the floor of the deep sea, to a chart of its depth |
| See a place as it is | **Regional**, above the map, is flat but not stretched, even at the poles |
| See motion | Tick **Plate motion arrows** or **Prevailing winds** on the left |
| Read a point | Click it. The **Place** tab lists everything there and can cut a cross-section |
| See trends | **Charts** tab. Orange dots mark the real Earth today |
| Find events | **Events** tab, or hover the marks above the timeline. Click one to go there |
| Drop an asteroid | Choose **Drop asteroid**, set its width, click the planet. History is recomputed from that moment, then the **Events** tab tells what followed |
| Keep a planet | **Save planet** at the top of the **Planet** tab writes one file with its whole history. Click it in the list below to open it again, look at any moment and carry on |
| Change the planet | **Planet** tab: heat, water, slab pull, erosion, sunlight, life, impacts, seed, grid size, finer finish |

Changes to an ongoing process can apply to a whole new planet or only from the moment on screen onward.

Pictures and spreadsheets are saved in `Pictures\Tectonic` with the date and time in their names. Planets go to `Saved Games\Tectonic`; one on 240 km cells
with a finer finish takes 0.4 GB, and each halving of the cells about four times as much. They are only saved when you say so, unless you tick
**Save automatically while computing**. On one computer, the same seed and inputs always give the same planet, however many processor cores
compute it. On another computer it may turn out differently, because sines and powers can be rounded differently there. A saved planet is the same everywhere.

## Without a window

```
cargo run --release --bin headless -- --level 5 --seed 1 --every 250 --png out --events
```

prints a table of the planet's state and writes maps. `--set name=value` changes any input, for example
`--set erosion=2`. `--save planet.planet` keeps the planet in a file that the app opens too, and tells how far it is and when it is done. `python tools/calibrate.py` runs four seeds side by side and compares them with Earth.
`cargo run --release --example speed -- planet.planet 4 30` tells how long a step of a saved planet takes on 4 cores, and gives a fingerprint
of the planet after 30 steps, so that whoever makes the program faster can see whether it still makes the same planets.
`python tools/clips.py out/clips` records eight one-second clips spread over the history and measures how much
the map flickers in each.

## Code

| | |
|---|---|
| `src/planet/` | The physics, one file per process |
| `src/grid.rs`, `src/math.rs` | The spherical grid and vector maths |
| `src/worker.rs`, `src/history.rs` | Background computation, the archive, and rewinding |
| `src/store.rs`, `src/saved.rs`, `src/files.rs` | Planets in files, and where files go |
| `src/render.rs`, `src/layers.rs`, `src/sphere.wgsl`, `src/shader.wgsl` | Drawing the layers |
| `src/biome.rs` | The kinds of country |
| `src/atlas.rs`, `src/symbols.rs`, `src/pen.rs`, `src/views.wgsl` | The satellite view and the fantasy map |
| `src/app.rs`, `src/charts.rs`, `src/section.rs` | The window |

`cargo test --release` runs the tests of the model and the app. Add `-- --ignored` to run whole histories on
the 240 and 120 km grids, which takes much longer: 9 and 40 minutes on two cores.

GitHub builds and tests changes on Windows, macOS and Linux (`.github/workflows/build.yml`). To publish a version, set it in `Cargo.toml`, say what is new in `.github/release.md`, and push a tag with
its number, such as `v0.2.0`: once all tests pass, the files for all three appear among the releases.

## Licence

[Apache License 2.0](LICENSE). You may use, change and pass on the program and its code, also in products you sell, as long as you keep the licence and its notices with it.

The ground colours of the satellite view are measured on NASA's [Blue Marble: Next Generation](https://science.nasa.gov/earth/earth-observatory/blue-marble-next-generation/) (NASA Earth
Observatory). The climates that the simulation is tested against are averaged from [Beck et al. 2023](https://doi.org/10.1038/s41597-023-02549-6), "High-resolution (1 km) Köppen-Geiger maps for 1901–2099
based on constrained CMIP6 projections", under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
