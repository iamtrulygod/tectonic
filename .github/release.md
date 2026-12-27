A desktop simulation of a rocky planet from 4 billion years ago to today and beyond.

## What is new in 0.2

**Faster.** A whole planet takes about a quarter less time: 14 minutes instead of 19 at the default 120 km grid, on a four-core desktop from 2012.

**Climate**
- Deserts are back: on a map of today's Earth, 16% of the land is as dry as a desert instead of 6% (really 20%).
- Soil keeps the water of winter for summer, and rivers have wet and dry seasons like real ones.
- Cold water sinks in the oceans of both hemispheres, and polar ice no longer jumps.

**Plates and land**
- New trenches spread along quiet coasts, and the ground behind them is hot and thin and can tear off in strips. Sea floor is as old as on Earth, about 60 million years on average.
- Faults hold plates as real ones do, so plates move more like those of the last 200 million years.
- Shallow seas are as deep as their waves keep them.
- When the cells are halved for the last 100 million years, the sea no longer rises and low land hardly goes under any more.

**Satellite view**
- Ground colours are measured on NASA pictures and follow climate, rock and sand. Seas and lakes take their colour from their depth and what is in them.
- Clouds look like a real day of weather. Two sliders set how many there are and how much of the sea floor shows.

**Fantasy map**
- Mountains stand in ranges with hills at their feet. The tallest ones drawn are the highest, and mostly those with snow.
- Coasts on both maps are as ragged as real ones.

**Good to know**
- Planets saved with 0.1.0 still open and can be carried on.
- The same seed now grows a different planet than in 0.1.0.
- The program is now under the Apache License 2.0.

**Known flaws.** Planets differ a lot: on some, 10% of the continents lie under the sea, on others 40% (Earth: 30%). There are too many trenches, land is a little low, and India and warm eastern coasts are too dry.
[More on what does not match](https://github.com/iamtrulygod/tectonic/blob/master/docs/MODEL.md), and [the results of every version](https://github.com/iamtrulygod/tectonic/blob/master/docs/results.md).

## Download

| Your computer | File |
|---|---|
| Windows 10 or 11 | `tectonic-…-windows-x64.zip` |
| Mac, with Apple's processor or Intel's, macOS 11 or later | `tectonic-…-macos-universal.zip` |
| Linux on a PC, Ubuntu 22.04 or as new | `tectonic-…-linux-x64.tar.gz` |

Unpack the file and start `tectonic`. You need a graphics card that supports Vulkan, DirectX 12 or Metal.

**The first start brings a warning**, because the programs are not signed.
- **Windows:** click **More info**, then **Run anyway**.
- **Mac:** close the warning, then go to **System Settings > Privacy & Security** and click **Open Anyway**.

`headless` computes planets without a window, as the [README](https://github.com/iamtrulygod/tectonic#without-a-window) explains. The program is under the Apache License 2.0, see `LICENSE.txt`. `NOTICES.txt` has the licences of the libraries inside.
