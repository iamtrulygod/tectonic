# How the planet works

Tectonic starts from a young Earth at 4.0 Ga and steps forward about one million years at a time. It
is given Earth's inputs (heat, water, sunlight, impact rates, a few dated impacts) and nothing about
where continents should be. Every map it draws is an outcome, so it produces *an* Earth-like history,
not a reconstruction of ours.

Numbers marked **tuned** were adjusted so the finished planet resembles today's Earth. Sources marked
† were used from general knowledge of the literature and not re-read while building this.

## One step

| Order | Process | File |
|---|---|---|
| 1 | Balance the torques on every plate to get its motion | `forces.rs` |
| 2 | Move the plates; open ridges, consume seafloor, collide continents | `kinematics.rs` |
| 3 | Cool and stir the mantle; launch plumes | `mantle.rs` |
| 4 | Make and rework crust; float it; pour in the ocean | `crust.rs` |
| 5 | Sunlight on the ground; temperature; carbon, oxygen; winds; currents; water cycle; life | `shine.rs`, `heat.rs`, `currents.rs`, `climate.rs`, `carbon.rs`, `winds.rs`, `water.rs`, `life.rs` |
| 6 | Rivers, lakes, ice, sediment on land and at sea; valleys, deltas, swamps, sand | `hollows.rs`, `rivers.rs`, `sheets.rs`, `glaciers.rs`, `surface.rs`, `offshore.rs`, `valleys.rs`, `wetlands.rs`, `sand.rs`, `dig.rs` |
| 7 | Impacts and what follows them | `impacts.rs`, `aftermath.rs`, `tsunami.rs` |
| 8 | Every 5 Myr: rifting, new trenches, welding of stalled plates | `reorg.rs` |

**Time step.** At most 1 Myr, and less when plates are fast: nothing may cross more than 0.6 of a cell at once. A
full history takes about 4,000 steps with 240 km cells and more on finer grids. Rivers, ice sheets, winds and rain settle
far faster than that, so each step solves for their balanced state over an average year with two seasons.

## Grid and plates

The sphere is a subdivided icosahedron: 10,242, 40,962 or 163,842 cells, about 240, 120 or 60 km
apart. Each plate stores its own columns of crust on a private copy of that grid which only ever
rotates, so geology is not blurred by being re-interpolated every step. After each move the program
asks which plates lie over each point. None means a gap has opened, one is plate interior, and two or
more is convergence, where the denser side goes down.

This is the plates-on-a-sphere family of model used for procedural planets
([Cortial et al. 2019](https://diglib.eg.org/handle/10.1111/cgf13614); only the abstract was read)
but with motions solved from forces instead of prescribed. Full 3-D mantle convection models that
grow their own plates exist ([Coltice et al. 2019](https://pmc.ncbi.nlm.nih.gov/articles/PMC6821462))
and need a supercomputer; this is a much cheaper approximation.

### The finer finish

The last 100 million years shaped most of what one sees on a planet today: its youngest mountains, coasts, lakes and rivers. So for that
time the cells are halved, and so is the longest time step, to 0.5 Myr. A history on 120 km cells ends on 60 km cells. This is on unless the *Finer finish* box on the **Planet** tab is cleared
(`--coarse` in the programs without a window, and off in most tests).

Every cell of the coarse grid is also a cell of the finer one, and each new cell lies midway between two old ones. So all columns stay where they are, and those in between
are the mean of their two neighbours. At a plate's edge, where one neighbour is missing, the new column goes to the plate that the map shows there.
A plate that sinks keeps a strip about a cell wide under its neighbour before the trench swallows it. With narrower cells that strip is narrower, so what it can no longer hold, 1 to 2% of all rock, goes down at once,
as it does at any trench: mud is scraped off, and continents pile up. The edges in sight are drawn a little differently, so each kind of rock is multiplied by a factor within about 0.2% of 1 to keep its mass exactly.
The sea level is found again for the same water, and stays where it was ([figures](results.md#the-sea-when-the-cells-are-halved)). The mantle and the balance of heat stay on their 480 km grid.

The archive keeps the last moment on the old grid and the first on the new one. No picture blends the two.

### Coasts

Real coasts bend at every scale, down to a pebble, and a grid holds only bends wider than its cells. Narrower ones have to come from noise. In the model plates carry their loads too evenly for bends of a few cells
to form, so these come from noise too: each column of crust lies off from where the grid has it, as a rule by some 50 km each way (`src/planet/coasts.rs`). These bends are 600 km wide at most and four cells at least, and maps draw the narrower ones. So a coast
is as ragged on 240 km cells as on 30 km ones, only blurrier. The displacement belongs to the ground and travels with its plate. It is for the eye alone: maps, cross-sections and clicks use it, and nothing in the physics does.

The satellite view and the fantasy map add the bends within a cell (`crinkle` in `src/atlas.rs`). How ragged they are was measured in NASA's Blue Marble, in pixels of 7.5 km and squares of 500 km around random points on the coasts.
A straight coast fills 67 pixels:

| Pixels of shore in a square | Smoothest tenth | Quarter | Half | Three quarters | Most ragged tenth | Pieces of land |
|---|---|---|---|---|---|---|
| 197 real coasts that never lay under ice sheets | 83 | 102 | 137 | 212 | 293 | 6.8 |
| The real land in cells of 240 km, drawn by the model | 106 | 119 | 137 | 194 | 267 | 3.6 |
| The same in cells of 60 km | 109 | 123 | 148 | 214 | 275 | 3.4 |
| 52 real coasts that did | 115 | 145 | 210 | 288 | 367 | 7.4 |
| In cells of 240 km | 126 | 157 | 197 | 310 | 401 | 7.9 |
| In cells of 60 km | 125 | 149 | 213 | 285 | 407 | 6.8 |

- **Ice** made coasts half as long again. The simulation knows where: under the ice of today and of the [ice ages](#ice-ages). What it did to a coast fades within some two million years once it stays away (assumed).
- **Waves** smooth sand, but only where they come in from the open sea: 15 such coasts, from Senegal to Texas, have 92 pixels. Around seas that land closes in, real coasts are 1.4 times as long. Waves that come in at more than
  about 45° do the opposite and build [capes and spits](https://doi.org/10.1029/2005JF000422) (Ashton & Murray 2006). Those are too small for these maps.
- **Mountains** make no difference: real coasts below high land are no longer than others.
- **The rest** differs from one region to the next for no reason that the simulation knows, so noise 1,500 km wide decides.
- **Not reached:** coasts as smooth as the smoothest real ones, because the outline of the cells still shows a little, and half of the small islands.

A coast is also longer the finer the ruler. The area within so many km of a shore, over twice that, gives these lengths, as multiples of the length by a ruler of 960 km:

| Ruler, km | 120 | 240 | 480 |
|---|---|---|---|
| Real coasts that never lay under ice sheets | 1.42 | 1.36 | 1.20 |
| The real land in cells of 60 km, drawn by the model | 1.39 | 1.34 | 1.19 |
| The same in cells of 240 km | 1.26 | 1.24 | 1.16 |
| Two simulated planets, cells of 60 km | 1.25 and 1.30 | 1.23 and 1.27 | 1.14 and 1.17 |
| Four simulated planets, cells of 240 km | 1.21–1.34 | 1.18–1.27 | 1.10–1.15 |
| Real coasts that did | 1.75 | 1.52 | 1.25 |
| The real land in cells of 60 km | 1.65 | 1.49 | 1.25 |
| The same in cells of 240 km | 1.53 | 1.38 | 1.21 |

So the maps add nearly the right bends to a real coastline, but the coastlines that the simulation makes are a tenth too smooth between 100 and 500 km. Stronger noise does not mend that: half as much again changes
nothing, and three times as much makes the narrow bends too ragged.

## What moves the plates

Plates have no inertia, so the torques on each must cancel. All forces are linear in the unknown
rotation rates, giving one linear system for all plates together.

| Force | Size | Basis |
|---|---|---|
| Net slab pull | up to 6 TN/m, scaled by slab length and thickness | A slab weighs ~33 TN/m, but once it has bent and stirred the mantle the plate feels a net 4.1–6.1 ([van Hunen & Moyen 2012](https://www.eps.mcgill.ca/~courses/c350/ProbSets/vanHunen_2012_AnnRev.pdf), [Schellart 2004](https://www.eps.mcgill.ca/~courses/c350/ProbSets/Schellart_2004_GRL.pdf)) |
| Ridge push, plateau collapse | gradient of gravitational potential energy, ~2–3 TN/m at ridges | Schellart 2004 |
| Trench suction | 0.35 of slab pull, on the overriding plate. The fault at the trench takes about half of it back | **tuned** |
| Faults at trenches | 1.0 TN/m, however fast they slip | 7–15 MPa at most of eleven trenches ([Lamb 2006](https://earthref.org/ERR/95028); only an excerpt was read), on a contact some 100 km wide (**my assumption**) |
| Other faults | 0.3 TN/m, and none where plates part | Transform faults hold with under 10 MPa ([Hall and Gurnis](https://topex.ucsd.edu/pub/class/geodynamics/HW4_papers/D_hall_gurnis.pdf); only an excerpt was read), over some 30 km of depth (**my assumption**) |
| Drag from the asthenosphere | proportional to velocity relative to mantle flow, as for 5 × 10¹⁹ Pa s over 200 km; weaker when hot | **tuned** to how much sea floor sinks |
| Collision of continents | proportional to the speed at which they close | **tuned** |

Hot mantle weakens slabs. Pull fades as the mantle goes from 130 to 245 K hotter than today, because
break-off is common above ~150 K and subduction fails above 200–250 K (van Hunen & Moyen 2012). The same warmth weakens the faults as much (**my assumption**: it is
the same hot, wet rock). With faults as strong as today's, plates of a young planet lock into one or two and stand still for over a billion years.
So young plates run at 50 to 80 mm a year here. That is possible, but not known: rocks in Western Australia drifted by at least
[25 mm a year](https://par.nsf.gov/servlets/purl/10211928) before 3.2 billion years ago, and some models of such a hot planet stay
[under 20](https://pmc.ncbi.nlm.nih.gov/articles/PMC11296345) (of both only excerpts were read).

**Faults hold with a force, not with a drag.** Below 2 mm a year they give way in proportion to the push, so that plates pushed too weakly to slip come to a near standstill.
The forces that decide where a plate tears are the same that move it. How the plates compare with those of the last 200 million years: [results](results.md#plates-through-time).

**Break-up.** Trial cracks grow through weak ground: old sutures, rifts, plume scars, warm
lithosphere. The program adds up the forces on each half. If tension exceeds strength and the halves
would really separate, the plate splits.

**New subduction.** Old seafloor beside a continent or weak zone may founder. Beside a continent it seldom does: not one quiet coast
has turned into a trench of its own accord in the last 66 Myr
([Cloetingh and others 2021](https://doi.org/10.1029/2020GC009482); only an excerpt was read), so it should happen less than about 4.5
times in 100 Myr. In the open ocean the odds are ten times higher, as [more than a dozen trenches](https://pmc.ncbi.nlm.nih.gov/articles/PMC7385650)
began there or near older trenches in the last 100 Myr. Both are **tuned** and rise with the square of seafloor age. Twelve histories on 240 km cells had 2.6 of each in 100 Myr on average.
Trenches that start where two plates already meet are not counted.

**Trenches spread.** Where a trench is at work beside old seafloor, nothing has to begin: its slab already pulls. In a model of the Banda and Puysegur trenches
([Zhou and others 2020](https://doi.org/10.1126/sciadv.aaz1048)) it tears its way along a weak coast at about 17 cm a year, if the plate that sinks is old. So wherever a trench
with a slab over 200 km long touches seafloor that is ready to founder, a crack along that coast is tried every 5 Myr, with the same balance of forces as for any new trench. A plate can
only be cut in one go here, so the cut comes at such odds that it takes as long, on average, as the trench needs to run the whole way.

**Hot ground behind trenches.** Water from the slab softens the mantle there. It churns and wears the plate above down from below. On Earth it is 50 to 60 km thick over 250 to more than 900 km, against 150 to 300 km
under old cores of continents ([Currie and Hyndman 2006](https://sites.ualberta.ca/~ccurrie1/papers/CurrieHyndman_JGR_2006.pdf),
[Hyndman and others 2005](https://rock.geosociety.org/net/gsatoday/archive/15/2/pdf/i1052-5173-15-2-4.pdf)). So the continent behind a trench is worn down to 60 km here, over 700 km, except where an old core with a dry root holds.
That takes about 15 Myr (**a guess**). The ground there is higher and weaker for it, and cools and thickens again once the trench is gone.

**Seas behind trenches.** Every 5 Myr, at 8 places along the world's trenches, a strip about 300 km wide of the plate above is tried as a crack like any other. Where the ground is hot and weak, the pull of the slab
can tear it off. It becomes a small plate of its own, and a sea can open behind it, as behind Japan and the Marianas. Most strips soon weld on to a plate again, so there are more small plates but few more such seas ([figures](results.md#quiet-coasts-and-trenches)).

**Collision and welding.** Continental crust that slides under another plate lifts the ground above it as it goes,
as Indian crust does under southern Tibet
([Zhao, Nelson and others 1993](https://www.nature.com/articles/366557a0); only an excerpt was read). Plates that move against
each other at less than 3 mm a year are welded, all of them at once. Continents get no higher limit: Africa and Eurasia are two plates, and close at
only 5–10 mm a year (worked out from a [GPS study](https://faculty.kfupm.edu.sa/ES/oncel/McClouskyArabia2003.pdf) of their rotation). The smaller one is copied onto the grid of the larger. The two grids cut
its rim differently, and only the rim makes good the difference in rock. No whole continent rises at a weld.

## Interior

The inside keeps one account of heat: what it started with, plus radioactivity and impacts, minus what leaves through the surface.
A test adds it up. Over a history the total falls by about 3.0 × 10³⁰ J: 4.7 are made by radioactivity (uranium, thorium and potassium), 0.01 stay in
the rock after impacts, and 7.8 leave.

- **Heat leaves** through the sea floor as plates cool, through continents by conduction, and with melt while the mantle is hot. All of it
  reaches the surface. Checks: [47 ± 2 TW lost today](https://se.copernicus.org/articles/1/5/2010/) (Davies & Davies 2010) and ~1350 °C
  [at the top of the mantle today](https://ui.adsabs.harvard.edu/abs/2010E&PSL.292...79H) (Herzberg et al. 2010).
- **A plate that sinks** takes its cold down with it. That is not a second loss: the heat left through the sea floor while the plate cooled.
- **The core** is a store of its own. It warms the mantle from below, faster the more the two differ and the runnier the rock between them is, and
  cools as it does. It gives 7 to 8 TW today; [published estimates](https://en.wikipedia.org/wiki/Earth%27s_internal_heat_budget) run from 5 to 15. How
  strongly it is tied to the mantle, and how hot it started, are **tuned** within what is published.
- **The start** is a potential temperature of 1570 °C, inside the 150–250 K Archean excess of van Hunen & Moyen (2012).

Two layers of temperature anomaly ride on top of the mantle's mean. Slabs cool them; thick, slow plates insulate them;
buoyancy drives a flow that drags the plates and lifts or lowers the surface. Plumes rise from hot
lower mantle. A plume head can erupt a large igneous province, about one per 20–30 Myr
(Ernst & Buchan 2001; see also [this review of large igneous provinces](https://mantleplumes.awh.durham.ac.uk/WebDocuments/Bryan2010.pdf)),
and weakens and thins the plate above. A head of a million km³ removes 40% of the plate's thickness (assumed) over a few million
years, which lifts the region by up to a kilometre. At least 60 km of lithosphere was lost under Siberia
([Sobolev 2010](https://meetingorganizer.copernicus.org/EGU2010/EGU2010-5495-2.pdf), a conference abstract; only an excerpt was read), and plume theory expects a dome about 1 km high.
[He et al. 2003](https://mantleplumes.awh.durham.ac.uk/WebDocuments/He2003Emeishan.pdf) infer that much under Emeishan in China
within 3 million years; later work disputes it (excerpts read). So a region over a plume can rise fast here, and that is intended.

## Crust

Each column has felsic crust, basalt, sediment, lithosphere thickness, melt depletion, ages,
weakness and slab length.

- **Ocean crust** is ~7 km thick today and ~27 km in the hot early mantle (after McKenzie & Bickle 1988 †).
- **Losses** are subducted sediment, crust scraped off beneath arcs, dense roots that peel away, and crust that goes down where
  continents collide. [Clift et al. 2009](https://flore.unifi.it/bitstream/2158/375652/1/2009_Clift_Vann_JPM_Rev.pdf) give
  1.65, 1.3, 1.1 and 0.4 km³/yr.
- **Trenches swallow half of the mud** that reaches them and scrape the rest off onto the plate above. At 43 stretches of real trench, 41,000 km in all, 48% goes down (worked out from the tables of
  [Lallemand and others 2024](https://comptes-rendus.academie-sciences.fr/geoscience/item/10.5802/crgeos.252.pdf)). On Earth much of what is scraped off becomes new ground in front of the coast. Here it thickens the ground behind the trench:
  new ground was tried, and made planets [less like the Earth](results.md#mud-that-builds-new-ground-tried-and-left-out).
- **Arcs** make continental crust in proportion to seafloor consumed, about 1.1 km³ for each km² (**tuned**, so that the crust holds steady at the Earth's volume, as it has for long). That comes to 4.5 km³ a year, just what the losses
  above add up to without the part that dissolves. A hot mantle once got up to 40% more here, tuned to how fast the crust grew. Plates that run as fast as real ones need no such help.
  Volcanoes stand 166 ± 60 km behind the trench (Gill 1981 †), where the slab is about 100 km deep, in groups some hundred km long with quieter stretches between.
- **Thick early basalt** melts at its base to make the first felsic crust.
- **Hot crust flows.** Archean plateaus stay below ~2 km until the lithosphere stiffens
  ([Rey & Coltice 2008](https://www.earthbyte.org/Resources/Pdf/ReyColtice-Geology08.pdf)).
- **Elevation** comes from floating each column on the mantle, bending the plate under narrow loads,
  then adding mantle support and the weight of water. Sea level is whatever holds the ocean's volume.
  A plate is bent down where it sinks. A trench holds 60 km³ of water for each km of its length, as real ones do ([how that was found](results.md#the-sea-when-the-cells-are-halved)). Real trenches are narrower than a cell, so on 120 km cells that is
  a furrow about 0.5 km deep.
  Reading a moving plate between its cells blurs it a little; the bending step makes up the difference, so that
  hollows do not come and go as the plate slides over the grid.
  Halving the cells smooths the ground too, so afterwards bending leaves that much out ([why](results.md#low-land-when-the-cells-are-halved)).
  A load spreads over the same distance in km on any grid: a test gives 1.000 times as much on the 120 and 60 km grids as on the 240 km grid.

Checks: 60–80% of today's crust by 3 Ga
([Dhuime et al. 2018](https://pmc.ncbi.nlm.nih.gov/articles/PMC6189557/)); continents ~40% of the surface
since ~3 Ga ([Cawood & Hawkesworth 2018](https://research-repository.st-andrews.ac.uk/bitstream/10023/18867/1/Cawood_2018_GR_Continentalcrustal_AAM.pdf));
little dry land before 2.5 Ga ([Flament et al. 2008](https://ro.uow.edu.au/smhpapers/4538)).

## Air, ocean and life

- **Temperature** comes from one balance of heat over the whole map, described [below](#heat-at-the-surface).
- **Absolute zero** can be neared but not reached. Around today's temperatures the heat a planet radiates grows in a
  [straight line](https://ui.adsabs.harvard.edu/abs/2018PNAS..11510293K), because warmer air holds more water vapour (Koll & Cronin 2018), and
  that line would carry on below 0 K. So from about −41 °C down (sooner under a thick greenhouse) the model follows the fourth power of the
  temperature in kelvin, which leaves nothing to lose at 0 K. The two meet where height and slope agree. Every other way that ground loses heat
  fades at least as fast, cold winters included, and air stops cooling with height at three quarters of its warmth in kelvin, as it does 11 km up today (†).
  A test switches the Sun off: the planet cools to 41 K and levels off towards the 33 K that its own inner heat can keep up.
- **CO₂** balances volcanic outgassing (8 Tmol/yr today) against weathering on land and seafloor,
  in the form used by [Krissansen-Totton et al. 2018](https://faculty.washington.edu/dcatling/Krissansen-Totton2018_Early_Earth_C_Cycle.pdf).
  How fast rocks weather is set on a map of today's Earth, not on the model's own planets: at 280 ppm rocks and seafloor must take up what volcanoes
  give off, or CO₂ would not have held steady before industry. A test finds 1.00 of it.
  A planet starts with as much CO₂ as makes up for its fainter Sun, since rocks weather slowly in the cold (Walker, Hays & Kasting 1981 †): half an atmosphere
  4 billion years ago. That fits a young Earth with open seas, and twice or half as much makes no difference after 70 million years.
  CO₂ forcing follows Byrne & Goldblatt (2014 †). Biogenic methane warms the oxygen-free early Earth.
- **Oxygen and buried carbon** are one account (`carbon.rs`). Each mole of carbon that is buried before it rots leaves a mole of oxygen
  behind. Erosion brings old remains to light and burns them, and volcanic gases, which fade as the mantle cools, use up more. Flows of
  carbon follow [Daines, Mills & Lenton 2017](https://www.nature.com/articles/ncomms14379): 5 Tmol/yr buried today, half of it from land plants,
  and 3.75 burnt, in proportion to the square root of oxygen. Remains last where mud covers them: [nine tenths of all burial at sea](https://www.whoi.edu/cms/files/090312_lecture_11_Organic_C_preservation_DM_47944.pdf)
  is on deltas, shelves and the slopes below, as a coat on grains of mud, much the same on all of them where life is equally rich (Mayer 1994; Hedges & Keil 1995). So burial at sea goes with the
  food that rivers bring and with their mud. What is buried comes out of the CO₂. No level of oxygen is set. The share of gases
  that comes from the mantle (0.3 Tmol/yr today) is **tuned**, within their limits, so that oxygen takes hold about when it did.
  Fires keep oxygen from climbing much past today's: they [spread far more readily between 19 and 22%](https://gsa.confex.com/gsa/2011AM/webprogram/Paper194183.html)
  (Belcher et al. 2011) and leave less to bury. How much less is assumed.
- **Water in the mantle.** Slabs carry water down and ridges return it in proportion to what the mantle holds. The
  small net loss from the ocean is **tuned**.
- **Water from space.** Most of Earth's water arrived while it formed, before 4 Ga, so it is in the starting ocean.
  After that each asteroid adds water in proportion to its mass, [10% of it](https://arxiv.org/pdf/2106.03999), and dust adds a trace:
  [15,000 tonnes a year](https://www.livescience.com/space-dust-falls-to-earth.html) enter the air. Together they bring 0.2–1% of an ocean,
  more when a giant happens to strike. That paper finds ~0.2% typical and 4% possible.
- **Water lost to space.** Sunlight splits water high in the air and the hydrogen escapes, now
  [about 1 m of ocean per billion years](https://arxiv.org/html/2512.09844v1). It was faster before the air had oxygen.
  Published totals run from 0.13 to 2 oceans; the model loses 0.16–0.19.

### Heat at the surface

Every place keeps part of its sunlight, radiates to space, and trades heat with its neighbours (`heat.rs`). So the surface as a whole has
only the sunlight it keeps, what comes from inside, and what space gets. On a settled planet these agree to about 0.01 W/m² out of 228. The method is the
two-dimensional energy balance of North, Mengel & Short (1983 †), still [used for ice ages](https://gmd.copernicus.org/articles/14/2843/2021/)
(Ziegler & Rehfeld 2021), with more ways for heat to travel:

| Heat moves by | How |
|---|---|
| Storms | from warm places to cold neighbours, and most where the two lie close together, since storms feed on that contrast |
| Overturning of the tropical air | a little dry warmth spreads everywhere, storms or not. Vapour does not, since it hangs low and flows back with the trade winds |
| Ocean currents | see [below](#ocean-currents) |
| Prevailing winds | they sweep warm or cold air along, so west coasts beside a mild sea are mild and east coasts are not |
| Vapour | evaporation takes heat from one place, and rain gives it back wherever the vapour ends up. It travels as in the [water cycle](#winds-and-the-water-cycle): from the cell the wind comes from |

What one place loses its neighbour gains; a test finds less than a millionth of the heat that moves missing. The Sun is brighter with time (Gough 1981 †), and
ice sends light back, so the planet can fall into a snowball and get stuck there. Bare, dry ground is warmer than the air
above it and moist forest is not; that difference is added last.

The seasons are two waves around the mean of the year, one that comes once a year and one that comes twice. They come from the tilt of the axis and the path around the Sun (`src/planet/orbit.rs`). A step works out the average climate, with the average orbit: a tilt of 23.4° and a round path.
The [ice ages](#ice-ages) go through the swings of the orbit. The second wave is small, but without it an orbit with hot summers showed only half of what it does to them.
How much light each latitude gets over the year follows the first terms of an exact series for any tilt (Nadeau & McGehee 2017 †), and is right to within 1.5 W/m² (RMS). Air and clouds send more of it back near the poles, where it comes in low, by as much as in the climate library
[climlab](https://climlab.readthedocs.io/en/latest/api/climlab.surface.albedo.html). The height and delay of the waves follow from how
much heat the ground can store: little on land, much at sea, and little again once sea ice cuts the water off from the air. Six things shape it further, by the same rules everywhere:

- **Snow follows the seasons.** It falls in the cold months, lies until warmth has melted it, and as long as it lies the ground sends light back. The melting is that of the [glaciers](#glaciers). 3 cm of water as snow hide half of the ground, since grass and stones stick out
  of a thin cover (assumed). So snow in a dark winter costs little warmth, and snow in a bright spring much. Before, it was judged by the yearly mean alone, and the north lay as white at midsummer as at midwinter.
- **Old and dirty snow is darker.** Fresh snow sends back 82% of the light, and clean snow that has begun to melt 65%, since its grains grow (†). [Dust](#dust-on-the-snow) darkens it further. Darker snow takes in more sunlight, so it melts faster, by the same measure
  that makes bare ice (40%) melt faster than snow.
- **Melting snow takes up heat**, as much as it gave off when it froze: 334 kJ for every kg. In a climate like Quebec's that takes up to some 40 W/m² in spring, and warms autumn and winter a little.
- **The ground's seasons are wider than the air's.** Sunlight warms the ground first, so in summer it is warmer than the air above it and in winter colder, by as much as the [exchange of heat with the air](#what-life-does-to-temperature) allows, and less where water evaporates. Winds carry
  this warmth some 350 km, so coasts have milder seasons than places inland. The warmth of dry ground over the year goes the same way.
- **Melting ice takes its heat from the air.** What melts at the rim of an ice sheet fell on it as snow, so it takes up what that snow gave off as it froze, and no more. The account of each sheet adds up to nothing. Sea ice keeps the air above it near 0 °C in summer.
  Land ice does not: its surface stays at 0 °C just because it draws heat from warmer air, and that is what melts it.
- **Land stores** the heat of a column of air (0.32 W yr/m² per degree by the sea, less on high ground) with its vapour, of the 2.6 m of soil that a year's warmth reaches (0.13), and of the water that freezes there (0.08 where it does). So damp land by the equator stores much and the high ice of Antarctica little.
  Added up, these parts are too few. Real seasons want 1.7 times as much (**fitted**), and where the rest goes is not known.

### Dust on the snow

Winds raise dust from dry ground that no plants hold, and it settles some 600 km further on average. Which way the wind blows is left out. Two numbers are fitted: how much comes loose, so that the Earth's dust adds up to
[5,000 million tons a year](https://acp.copernicus.org/articles/21/8127/2021/), and how far it flies, so that Greenland gets 0.017 g/m² of it (its ice holds [0.007 to 0.024](https://nbi.ku.dk/english/theses/phd-theses/marius-folden-simonsen/Marius_F._Simonsen.pdf)).

- **It gathers on top.** Dust comes down with the snow, and stays at the surface when the snow around it melts. So 20 g spread through a metre of snow end up in its last few centimetres.
- **It darkens the snow**: with a kilogram per ton, fresh snow sends back 20% less light, and old snow only 38% of what falls on it. [Really](https://cp.copernicus.org/articles/14/697/2018/) it is 15 to 25% less, and under 40%.
- **Held against real snow:** high in the San Juan Mountains of Colorado, snow with 0.8 to 4.8 g of dust per kg at its surface was gone [24 to 49 days sooner](https://pubs.usgs.gov/publication/70157419) than clean snow would have been. Here it is 26 and 35 days. This was not fitted.
  By the model's own winds these mountains get 21 g/m² a year; [2 to 64](https://www.usgs.gov/publications/dust-deposited-snow-cover-san-juan-mountains-colorado-2011-2016-compositional) were found.

The dust carries no rock with it, see [what is left out](#sand).

These constants were **fitted** to today's Earth: mixing by storms, the depth of moving air, the stores of sea and land, how far winds carry the ground's warmth and how much of it there is, and how much light land, sea, ice and clouds send back in each belt. For that, a test builds a rough map of the
real continents and lets the model work out its climate. Temperatures of the real places come from [NASA POWER](https://power.larc.nasa.gov/) (2001–2025) and those by latitude
from the [NCEP/NCAR reanalysis](https://psl.noaa.gov/data/gridded/data.ncep.reanalysis.derived.html) (1991–2020). All errors are root mean squares (RMS), so that places far off count for more and
errors either way do not cancel. In a trial that made every other place 5 °C warmer and the rest 5 °C colder, the average error only went from 0.2 to 0.4 °C, while the RMS error rose from 4.2 to 6.4 °C and the test failed.

| RMS error | One temperature per latitude (against figures from memory) | Heat balance, no currents | With currents and storms | With snow and warm ground through the year | With snow that ages, gets dirty and melts for heat | With two waves a year, and light sent back as measured (now) |
|---|---|---|---|---|---|---|
| Yearly mean at 41 places | 5.3 °C | 4.6 °C | 4.1 °C | 4.3 °C | 4.3 °C | 4.1 °C |
| Half the summer–winter difference there | 4.8 °C | 3.2 °C | 3.3 °C | 2.7 °C | 2.7 °C | 2.8 °C |
| Mean by latitude | 8.3 °C | 3.4 °C | 3.2 °C | 3.4 °C | 3.3 °C | 2.5 °C |

Sunlight is held against satellites as well. The five belts send back 116, 102, 95, 102 and 99 W/m² from south to north, really 119, 104, 94, 104 and 97. Land takes in 219 W/m² (211) and the sea 250 (252).
Over all land the mean of the year is 1.0 °C too warm, with an RMS error of 5.3 °C. North of 45° the warmest month is right to within 3.7 °C (RMS), and 0.2 °C too warm on average.

The planet as a whole comes out at 15.3 °C (14.2 in the reanalysis). The gain from the currents is around the North Atlantic: Western Europe rose from 3.0 to 4.8 °C (really 9.3) and the sea north of Norway from
−15.7 to −6.7 (really 3.3). Since vapour is mixed by storms alone, less heat goes north with it, and both became about 1 °C colder again. Cold water that sinks in both hemispheres brought that degree back: London has 5.9 °C (really 10.4), Bergen 0.7 (7.4) and the North Atlantic 5.0 (8.1). Most of what is left by latitude is Antarctica, which is some 10 °C too warm. With storms of the same strength everywhere the yearly means would be 9.7 °C off.
Left out: the heat that tropical rain releases and high winds then carry off (it leaves about where it arrived).
Rivers report what their lakes evaporate one step late.

### Ocean currents

Three kinds of flow (`currents.rs`), all driven by winds and temperatures that the model already has:

- **Gyres.** Wind sets whole basins circling. The water returns along the western coast in a swift, narrow current, because the planet's spin is felt more towards the poles (Stommel 1948 †). In the model
  that current is 300 km wide, as narrow as its grid can show; real ones are about 100.
- **Skimming.** Wind drags the top of the sea along and the spin turns it aside (Ekman 1905 †). Trade winds so part the water along the equator, and cold water wells up there.
- **Overturning.** Water sinks where the seas of each hemisphere are coldest, warm water flows in to replace it, and it wells up again over all seas. The hemisphere with the colder sea sinks more, however wide that sea is. Where the sea goes all the way round the planet,
  hardly any gets across, since a slope of the sea's surface can push water towards a pole only along a coast. This is
  [what Drake Passage does](https://wind.mit.edu/~jscott/AMOC/toggweiler_samuels_95.pdf) for Antarctica (Toggweiler & Samuels 1995, known from excerpts).
  It is no matter of yes or no. For each degree of latitude the model looks how high the ground stands somewhere along it: land shuts the ring, a strait less than 1 km deep does so in part, and across an open ring only
  eddies carry water, some 300 km far. The wider the ring, the less gets past. Measurements across the current around Antarctica
  [find almost no heat in the steady flow](https://ueaeprints.uea.ac.uk/id/eprint/15916/1/DS_44.pdf), so eddies must carry most of what the sea there loses, about 0.3 PW, good to 0.15 (de Szoeke & Levine 1981, known from papers that cite it). In the model 0.14 PW get past 58° S.

No water crosses a coast, and what a current takes from one cell it brings to the next. Heat carried north, in PW, against measurements from ships
([Trenberth & Caron 2001](https://zenodo.org/records/1234671), who collect them; the figures for 19° S, 47° N and for all seas at 14.5 and 55° N were read off their graphs):

| | 30° S | 19° S | 14.5° N | 24° N | 47° N | 55° N |
|---|---|---|---|---|---|---|
| All seas, measured | −0.6 | −0.8 | 1.8 | 1.83 | 0.6 | 0.3 |
| All seas, model | −0.67 | −0.62 | 2.21 | 1.57 | 0.91 | 0.53 |
| Atlantic, measured | 0.35 | 0.8 | 1.22 | 1.3 | 0.6 | 0.28 |
| Atlantic, model | 0.23 | 0.25 | 0.95 | 0.82 | 0.47 | 0.31 |

The RMS error is 0.30 PW; without currents it would be 1.0. The Atlantic carries about two thirds of what it should, and the southern seas too little. The measurements themselves are good to 0.15–0.6. How deep gyres reach was **fitted** to this.
How much water overturns, 40 million m³/s, is about what is measured: some 18 sink in the North Atlantic and 20 around Antarctica (Lumpkin & Speer 2007, as [two](https://par.nsf.gov/servlets/purl/10523465)
[papers](https://floats.pmel.noaa.gov/sites/default/files/atoms/files/gcj_4e.pdf) that cite them have it). Before, the sinking water was shared out by the area of cold sea, so that 70% sank in the south, and the error was 0.37 PW.

**Tried and left out: salt.** It makes water sink too, and is the reason why the North Atlantic overturns and the North Pacific does not. A budget of salt on the map of the Earth (rain and rivers thin the sea, evaporation leaves salt behind,
currents and eddies carry it) sent 87–98% of the water down in the south and raised the error to 0.74–0.83 PW, with every one of 18 settings and also when each ocean got its real sum of fresh water. Around Antarctica the model's sea is not thinned enough by rain and ice,
and the Atlantic does not lose the vapour that it really sends over to the Pacific. There is little to gain, too: with the water sinking just where it really does, the error would still be 0.27 PW. So salt has to wait until the rain over the oceans is right.
Currents that circle a whole continent, as around Antarctica, are left out as well. They run along the parallels and carry hardly any heat across them.
To save time the equations are not solved exactly. In a whole history on 480 km cells and the first 1.2 billion years on 240 km cells, the gyres were off by 2–3% in a typical step and by 21% in the worst. No heat is lost by that.
The overturning is solved more closely. As loosely as the gyres it was off by only 1–2% in a typical cell, but always to the same side, so 9% of the water that sank never came up again. Now it is 0.7%, and the time that takes is too short to measure.

## Winds and the water cycle

**Circulation cells.** Each hemisphere has a Hadley, a Ferrel and a polar cell, which give trade winds,
westerlies and polar easterlies. Air rises where the trades meet and in the storm belts, and sinks over the
subtropics, which is where deserts form. Faster spin narrows the cells. In the theory of Held & Hou (1980), as
summarised by [Guendelman & Kaspi 2019](https://arxiv.org/pdf/1903.11656), width goes as 1/spin; simulations by
[Mitchell & Hill 2021](https://shill.ccny.cuny.edu/papers/mitchell-hill_omega-gov_jas-2021.pdf) (abstract only) find a weaker
dependence for parts of the circulation. The square root used here is a compromise. Warming widens them by about
[0.7% per degree](https://egusphere.copernicus.org/preprints/2026/egusphere-2026-7126/egusphere-2026-7126.pdf) (a preprint).
The day was [stuck near 19–19.5 hours](https://www.nature.com/articles/s41561-023-01202-6.pdf) from 2 to 1 Ga; before that
its length is extrapolated to 12.5 hours at 4 Ga (†).

**The grid of the air** has cells of 480 km, whatever the grid of the ground. Each cell of the ground takes a smooth mean of the twelve nearest around it.
Read off in straight lines between three of them, the winds had a kink at every edge of the coarse triangles, and the triangles showed in rain and plants.

**Seasons** are approximated, not simulated: a step covers up to a million years, so it works with
the two halves of an average year, a northern summer and a northern winter. The line where the trades meet
strays 6° into the summer half.

**Monsoons and all else that differs along a parallel** come from one balance of three forces, driven by the season's own temperature map: the pressure pushes, friction holds back and the
planet's spin turns the air aside. The pressure is low under warm air and high where air piles up
([Lindzen & Nigam 1987](https://cir.nii.ac.jp/crid/1361137044459572224), abstract only; the same equations as Gill 1980 †). Nothing in it knows of continents or monsoons. Summer winds onto warm land,
winter winds off it, and the air that streams into the Amazon and the Congo all follow, and near the equator, where the spin hardly turns the wind, it blows straight in. This replaced two separate rules, one for monsoons and
one that faded them out near the equator. A third remains in the belts: the trades are weaker at the equator itself, as measured. Without it the rain is just as good but the wind within 15° is 4.8 m/s off instead of 4.4. The balance's three constants stand for a layer 2.6 km deep, friction that would stop the air in 2.5 days and pressure that evens out at
40 m/s. They were chosen among physical values with the map of the Earth, but none of them matters much: half as much again or a third less of any changes the pattern of rain by 0.03 at most.
A test compares the wind with an exact solution, and another with what Gill found for warm ground on the equator.

**Vapour** evaporates from sea, soil, plants and lakes, travels with the winds and storms, and rains out more
readily the closer the air is to saturation. Cold and high air holds less, so mountains catch rain on
their windward side and leave a rain shadow behind them. Rain and evaporation balance exactly.
Vapour hangs low: it thins out with height over [about 2 km](https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.835-6-201712-S!!PDF-E.pdf),
and air tends to flow [around high mountains rather than over them](https://www.inscc.utah.edu/~u0028395/classes/CoolSeasonPrecip/lectures/OrographicPrecipitation.pdf).
So of the vapour on its way to higher ground, a share of e^(−climb/5 km) gets there and the rest stays below. The 5 km is **tuned**, and longer than 2 because
storms and slope winds lift some of the low air. On a rough map of today's Earth, nine highlands from Tibet to Antarctica then get their real rain within
a factor of 1.6 (RMS), where they were off by 2.5 before.

**Storms** feed on the contrast between warm and cold air. They grow faster the steeper it is (Eady 1949 †) and mix the air the more, so the storm belts lie where the model's own temperatures put them. A storm is
some 4,000 km from one low to the next, so it feels the contrast over about 1,000 km around, not that of a single coast. The same storms carry vapour and warmth, lift air along their fronts and stir up the sea.

**Only storms and winds move vapour.** The air was once mixed a little everywhere, storms or not. That suits warmth, because the overturning of the tropics carries it outwards at height. But the lower branch of that
overturning, which holds the vapour, blows the other way
([Siler, Roe & Armour 2018](https://earthweb.ess.washington.edu/roe/GerardWeb/Publications_files/SilerEtal_HydroCycle_JCIim18.pdf)), and in twelve months of measured winds and vapour storms can be seen to mix it but no even
mixing. The even mixing let vapour seep from the wet tropics into every desert. In dry land nearly all rain evaporates and falls again, so even a little inflow makes several times as much rain. A model that
computes the weather itself came to [the same diagnosis](https://github.com/Planet-Factory/claude/blob/main/NEXT_STEPS.md) for its own wet deserts.

**What makes it rain** was fitted to the real Earth: twelve months of measured vapour, winds and temperatures (NCEP/NCAR) against [measured rain](https://psl.noaa.gov/data/gridded/data.gpcp.html) (GPCP 2.3, 1991–2020).
Hardly any rain falls from air of less than some 35% humidity, since clouds do not form or their drops dry up on the way. Above that it grows in step with the humidity, and more falls where low winds run together, which forces
air to rise, and where storms are strong. The form is that of [GREB](https://gmd.copernicus.org/articles/12/425/2019/), a small climate model (Stassen, Dommenget & Loveday 2019); the four numbers were fitted here. Given the measured
vapour, warmth and winds of every place, this law gives land its rain with an RMS error of 0.35 m and a skill of 0.94. The model's earlier law, by which rain grew with the third power of the vapour, managed 1.03 m and 0.58: it gave
the Amazon 5.1 m, where 2.4 fall. The sea evaporates in proportion to wind, gusts and the
dryness of the air, which explains 0.65 of measured evaporation where the old rule explained 0.40.

| Against measured rain, in squares of 5° | Without storms and currents | With them, winds by separate rules | One balance of winds, vapour mixed everywhere | The same with the real winds | Now |
|---|---|---|---|---|---|
| Pattern on land / at sea (1 is perfect) | 0.43 / 0.39 | 0.63 / 0.41 | 0.67 / 0.50 | 0.58 / 0.78 | 0.69 / 0.47 |
| Contrast between wet and dry places (1) | 0.86 / 0.97 | 0.54 / 0.58 | 0.86 / 0.58 | 1.07 / 0.72 | 0.98 / 0.62 |
| Skill, which joins the two (1) | 0.68 / 0.71 | 0.56 / 0.55 | 0.81 / 0.57 | 0.77 / 0.80 | 0.84 / 0.61 |
| RMS error, m a year | 0.73 / 0.73 | 0.55 / 0.61 | 0.53 / 0.58 | 0.68 / 0.43 | 0.54 / 0.60 |
| Mean, m a year (measured 0.83 / 1.05) | 0.67 / 0.98 | 0.73 / 0.99 | 0.81 / 1.00 | 0.93 / 1.01 | 0.77 / 1.01 |
| Driest quarter of the land in the right place, % (chance 25) | 54 | 62 | 67 | 56 | 67 |
| Land that gets less than 0.25 m a year, % (20) | – | – | 6 | – | 16 |
| Where it is really under 0.25 m (0.12) | 0.42 | 0.44 | 0.37 | 0.56 | 0.30 |
| Where it is really over 1.5 m (1.99) | 1.01 | 1.11 | 1.47 | 1.58 | 1.58 |
| Amazon (2.38) | 0.81 | 1.52 | 2.30 | 2.30 | 2.50 |
| Congo (1.67) | 0.37 | 0.94 | 2.02 | 1.12 | 2.40 |
| Sahel, summer / winter half (1.45 / 0.11) | – | 1.06 / 0.36 | 1.35 / 0.22 | 2.33 / 2.02 | 1.38 / 0.10 |
| India (1.21) | 0.93 | 0.55 | 0.45 | 1.10 | 0.40 |
| Southeast USA (1.42) | 0.19 | 0.47 | 0.39 | 1.05 | 0.44 |
| East China (1.32) | 0.21 | 0.53 | 0.39 | 1.00 | 0.31 |
| Sahara (0.04) | 0.49 | 0.43 | 0.27 | 0.44 | 0.17 |

Skill is 2 (1 + r) / (c + 1/c)², with the correlation r and the contrast c (Taylor 2001 †). The error alone will not do: rain that is the same everywhere has a smaller error than rain
that varies as it should but falls in some wrong places. Tuning by the error alone had flattened the rain until deserts all but vanished. That is also why the error hardly changed in the last column while the rain got better.

The Amazon and the Sahel are now about right, and the Congo gets nearly half as much again as it should. India and the warm eastern coasts of China and America still get only a quarter to a third of their rain, and the north of India a little less than before. There the column with the real winds shows what is missing: the real
wind brings moist air round the great highs over the oceans, and the model has no such highs at that latitude. Tests hold these scores at their present level.

**The climate of all land** is held against Köppen's zones, in 2,509 squares of 3° with the measured climate of 1991–2020 ([Beck et al. 2023](https://doi.org/10.1038/s41597-023-02549-6)). 59% of the land falls into the right one of seven kinds
(ice, tundra, desert, steppe, tropical, mild, cold; Cohen's kappa 0.51, where 0 is luck and 1 is perfect), and 47% into the right one of thirteen, which also tell apart dry winters, dry summers and neither. Yearly means are 5.3 °C off and rain
by a factor of 2.1 (RMS). The share of a year's rain that falls in its warm half is 18% off. What was most wrong, and what became of it when [soil began to keep water](#winds-and-the-water-cycle) from one half of the year for the other:

| | Really | Each half evaporated a share of its own rain | Soil keeps water (now) |
|---|---|---|---|
| Rain in the warm half of the year, RMS error: cold / mild / warm land | | 31% / 29% / 18% | 18% / 20% / 17% |
| Land that is cold, with dry summers | 0.7% | 13.4% | 1.8% |
| Cold, with dry winters | 5.1% | 0.0% | 1.0% |
| Cold, neither | 21.1% | 13.3% | 23.3% |
| Tropical, with dry winters | 10.4% | 6.6% | 4.6% |
| Tundra | 4.0% | 8.6% | 8.7% |
| Desert | 17.4% | 11.6% | 12.6% |

Winters are still too wet, by 9% of the year's rain on cold land. In the savannas the dry season is now a little too weak to count as one, though the timing of their rain is no further off.

**Tried and left out:**

- *Standing highs and lows* driven by the heat that the air has to spare ([Neelin & Held 1987](https://collaborate.princeton.edu/en/publications/modeling-tropical-convergence-based-on-the-moist-static-energy-bu/)). At one to three times their strength they added 0.01 to
  the skill of the rain, and the winds got slightly worse (RMS error 4.21 instead of 4.18 m/s, where the real wind is 6.2).
- *Storms that stay shallow near the equator* (Held 1978 †). In the model every warm coast then stirred the tropics, and the pattern of rain on land fell from 0.67 to 0.61–0.64.
- *Storms that need less room*, 1,000 km instead of 2,000, while vapour was still mixed everywhere. That dried the subtropics, so that 10% of the land got under 0.25 m instead of 6% (really 20%), but temperatures by latitude were then 4.8 °C off instead of 3.6.
- *The Hadley cells as measured*, with a summer cell that crosses the equator. The belts' winds then came closer to the measured ones, but the real wind crosses the equator mostly over the Indian Ocean, and in the model it did so everywhere.
  That watered the Sahara (0.61 m instead of 0.27) and the pattern at sea fell from 0.51 to 0.42.
- *Vapour mixed by only half or two thirds of a storm's strength.* That gave 16–20% dry land, but the wet tropics got far too much and the skill on land fell from 0.82 to 0.78–0.81.
- *Air over land that warms and cools through the year as much as the ground* instead of 60% as much. The rain law fits the measurements better so, but in the model it changed the skill by less than 0.001: what reaches a desert decides its rain, not how fast it falls.
- *Mountains that block the low wind.* Air at 10 m/s climbs only about a kilometre, so real ranges do turn it aside. In the model this dried the Amazon from 1.46 to 0.96 m, because without the rest of the real wind around the Andes it only took moisture away.
  Tried again with the balance of winds above, in which air that piles up before a wall builds up pressure and turns aside. With walls through which nothing passes above 4.0, 2.6 or 1.5 km the skill of the rain on land fell from 0.84 to 0.82, 0.76 and 0.76, the
  Amazon from 2.45 to 1.76–2.11 m, and the likeness of the winds to the real ones from 0.38 to 0.31, 0.14 and 0.21.
- *Winds that rain draws in.* Rain warms the air, which rises and draws in more. Among the real winds this counts most by far: driven by measured rain alone, the balance of winds matches how they differ along a parallel by 0.69, against 0.29 with
  measured temperatures and 0.08 with mountains, which add only 0.01 to the other two. But it makes the most of the rain that is there. In the model the Congo, too wet already, went from 2.44 to 2.52–2.88 m and India, too dry, from 0.38 to 0.36–0.32 m
  at a quarter, half and all of the strength that fits the Earth. The skill of the rain fell from 0.84 to 0.81 and the likeness of the winds from 0.38 to 0.33. So the way to better winds is not one more push added to these, but an atmosphere that works out
  its winds and its rain together.
- *Low clouds over cold seas.* Without them the eastern Pacific stays too warm and wet. Even with the real heat balance of the seas, rain there got only a little better.

Over the poles and off ice sheets the outflowing surface wind is shallow, and air returns above it, so only 30% of
that wind counts when moving vapour (**tuned**); storms bring in the snow. Polar snowfall is tested against Earth's 10–30 cm a year (†).
Recycling matters: on Earth [40% of the rain on land](https://infoscience.epfl.ch/record/162492) evaporated from land.

**Land** evaporates a share of its rain that depends on warmth and on how much soil water plants can reach
([Zhang et al. 2001](https://agris.fao.org/search/en/records/65dfbc5463b8185d9cae5c27); the coefficients are from memory †).
Potential evaporation follows Turc (1954 †).

**Soil keeps water from one half of the year for the other.** What evaporates in a year is shared out between its halves by how much the air can take up in each, as far as the soil around the roots can hold it: 4 cm of water under bare ground,
some 20 under forest. So the snow and rain of a Siberian winter evaporate in summer and fall again as summer rain. Before, each half gave back a share of its own rain, and snow evaporated at 20 below zero. Where rain and warmth come in different
halves, as around the Mediterranean, the soil soon runs dry and most of the winter's rain runs off. Rivers follow what is left after evaporation, and no longer the rain itself.

## Glaciers

Part of the winter's precipitation falls as snow. Summer melts 3 mm of snow or 7 mm of ice for every day and degree above freezing. The [usual factors for Greenland](https://www.cambridge.org/core/product/8A65777BE85A0A463F19348A13E4C3CA/core-reader) are 3 and 8,
but with 7 the ice melts as [stakes in west Greenland](https://essd.copernicus.org/articles/4/31/2012/) say: at eight heights the model misses by 0.28 m of water a year (RMS). Around the mean of its season the weather scatters by 2.75 °C from day to day,
as it does [in summer near melting ice](https://www.cambridge.org/core/product/B043A6CE2D469695FB1795FA16998715/core-reader). The scatter of a whole year, 5 °C, was used before and put snow lines 230 m too high. Snow that survives turns to ice.
One rule (`src/planet/sheets.rs`) covers mountain glaciers, the ice sheets of today and those of the [ice ages](#ice-ages).

- **Ice starts** where snow outlasts the summer on bare ground. From then on its top stands high, and the air there is 6 °C colder for every km.
- **It spreads** over its own surface, not along valleys, from the middle to the rim. Where more ice arrives than melts at the rim, the next cell is covered, until none is left.
  Where less arrives the rim melts back. Past the coast the ice breaks off. Everything a glacier gains it loses again, and a test checks that.
- **Its edge melts as the open land beside it is warm.** The air over ice is held near freezing by the melting itself, so it says little about how much heat there is. The warmth of the land reaches some 300 km over the ice, less and less. The edge lies halfway between a cell with ice and one without.
- **It carries on** from the ice there was a step before. So a sheet lasts in a climate up to some 5 °C too warm for a new one to begin, and then goes at once.
- **Thickness** follows the profile of a plastic sheet, growing with the
  [square root of the distance from its edge](https://arxiv.org/pdf/2302.01458) (Nye 1951), and thinner on steep beds.
- **Water.** Ice can only take what the air has left of the rain and snow, and that does not run off where it falls. Meltwater feeds rivers and lakes at the ice margin.
  Ice sheets take water from the ocean, so sea level falls as they grow. Today about
  [4,200 km³ of fresh water a year](https://www.cambridge.org/core/product/CC389C664EDB1CFCCAE211F7E2835854/core-reader) leaves Greenland and Antarctica.
- **Air.** Ice is bright, high and cold. Little evaporates from it, the thin air above it holds little snow, and cold
  air drains off it on all sides. Sea ice cuts evaporation from the ocean by up to 90%.
- **Land.** Glaciers grind rock in proportion to how fast they slide, and carry the debris with them. The usual measure is 0.1 mm a year at 100 m a year (†). Here it is 0.65 times that, **fitted** so that the [ice ages](#ice-ages) wear down North America as fast as they really did. Rivers under ice stop cutting.

### Ice ages

An ice age has no rules of its own (`src/planet/ice_ages.rs`). It is the same planet under another orbit.

The tilt of the axis and the path around the Sun swing within 20,000 to 100,000 years, much faster than a step. So a step works out the average climate, and beside it the planet walks on through its swings, 5,000 years with each step. For that it swaps in the ice, sea, plants and warmth of the last such moment, and the same
functions work out heat, plants, dust and ice as for the average. Nothing in them knows of ice ages. A step sees only one moment, but ice changes slowly, and over the steps every moment has its turn.

- **The orbit** is the Earth's, from the largest terms of Berger's series (1978 †). Beyond some million years nobody can tell where in its swings it was, only how far they went. 127,000 years ago summers on northern land were 3.2 °C warmer beyond 60° N, and 115,000 years ago 2.2 °C colder. The planet as a whole hardly changes.
- **Ice takes its time.** It grows only as fast as snow falls, and the ground below sinks under its weight, with 4,000 years to give way.
- **The sea** falls by what lies on land as ice. The ice moves out onto the dry shelves.
- **Colder seas take up CO₂,** some of it, and give it back when it warms: [44 ppm at 2.5 °C](https://par.nsf.gov/servlets/purl/10099021) (Khatiwala et al. 2019). Methane and nitrous oxide fall too. The iron in dust, which fed plankton and took [another 26 ppm](https://par.nsf.gov/servlets/purl/10099021), is left out.
- **The rest is what always holds:** white ice cools the air, cold air brings less snow, a high sheet takes the snow from the land behind it, plants retreat, dust darkens the snow, and silt from meltwater does so at the rims of the ice.
- **It wears the land down** at all times, by the ice of that moment. North America loses 30 m per million years on 240 km cells and 38 on 120. Really it was about
  [27](https://link.springer.com/10.1038/s41467-022-35072-0) in its south, or at least [120 m in all](https://pubs.usgs.gov/publication/70013007), some 46 m per million years.

Until then the ice ages had rules of their own: so many degrees colder, the sea 120 m lower, the ice at its greatest for 30% of the time. They gave nicer sheets, because they were made to.

**Today's ice** on the map of the Earth, by the model's own climate, on cells of 240 and 120 km: 2.3 million km² on Greenland (really 1.7), 14.2 and 14.1 on Antarctica (13.9), and 0.5 and 0.2 elsewhere (some 0.7).

- **The north's ice** loses half its area where it is 3 °C warmer. Models of nothing but ice find that Greenland's goes for good once the planet is [1.6 °C warmer (0.8 to 3.2)](https://www.nature.com/articles/nclimate1449).
- **Antarctica's is far too stubborn.** It loses 12 to 21% at 9 °C more. Really [more than 70% of it](https://www.nature.com/articles/s41586-020-2727-5) goes once the planet is 6 to 9 °C warmer. Too much snow falls on its middle, 1.5 times the real amount.

**The last 250,000 years,** walked through from the ice of today. Mean of the last 150,000 years:

| | Really | 240 km cells | 120 km |
|---|---|---|---|
| Colder than today by, °C | [3.3 to 7.2](https://cp.copernicus.org/articles/17/1065/2021/) at the coldest, about half of it on average † | 2.8 | 2.9 |
| CO₂, ppm | 174 to 299, some 230 on average † | 223 | 222 |
| Sea lower by, m | 120 to 134 at the lowest | 122 | 121 |
| Ice on North America, million km² | [18.4](https://www.glyfac.buffalo.edu/Faculty/briner/buf/pubs/Dalton_et_al_2020_w_maps.pdf) at the most, none in warm times | 9.5 | 10.2 |
| on Europe | some 6 at the most † | 0.9 | 0.8 |
| on Asia | hardly any | 5.8 | 5.9 |

So cold times, falling seas and ice on Canada now come by themselves. What does not work yet:

- **No ice age ends.** Real ones were over within some 12,000 years. Here the ice swings by a few percent and stays. Even if the hot summers of 127,000 years ago lasted for 60,000 years, only a quarter of America's ice would go: 38% on 240 km cells and 11% on 120.
- **Too little ice in Europe, too much in Asia and Alaska.** Of 25 places that lay under ice at its greatest, 6 do on 240 km cells and 7 on 120. Five that stayed bare are covered, such as Fairbanks and Verkhoyansk.

**How cold is too cold?** On the map of the Earth, with ice free to grow, the planet stays open under 95% of today's sunlight and freezes over under 94%. In a full climate model it stays open at 94% and freezes at 91%
([Voigt & Marotzke 2010](https://pure.mpg.de/pubman/item/item_993665_7/component/file_1618274/ClimDyn-35-2010-887.pdf)). A test holds it to that.

## Life

The dates below are Earth's, from the fossil record. Where each group grows depends on this planet's climate and
rivers, and on oxygen, so a planet that never gains oxygen never gains forests.

**What growth follows:**

- **Rain against thirst.** What counts is not rain alone but rain over what the air could take from the leaves. Warmth raises
  that thirst, and so do **dry air and wind**, as in [Penman's formula](https://www.fao.org/4/X0490E/x0490e06.htm). In
  humid air at rest that part is small; in a dry, windy place it can double the thirst. Its usual share, 30%, is assumed.
  Prevailing winds matter a second time because they bring the rain and leave rain shadows.
- **Seasons.** Trees must live through the drier half of the growing season. Grass lives off the wetter half. Snow waters the
  ground when it melts.
- **Warmth.** Trees need [94 days above 0.9 °C with a mean of 6.4 °C](https://link.springer.com/doi/10.1007/s00035-014-0124-0) (Paulsen & Körner 2014),
  fitted to 376 tree lines around the world. Grasses and mosses manage with cooler summers.
- **Rivers** keep a floodplain moist, about 27 km wide along a river like the Nile and 150 km along one like the Amazon, and narrower
  in the mountains. Its width is **tuned** so that all plains together come near the [6.6% of land](https://essd.copernicus.org/articles/16/3873/2024/) that is floodplain on Earth.
  That makes the largest ones too wide, because they stand in for small streams the grid cannot show.
  Forest can follow a river through a desert. The plain is wet for half the year (assumed), and the water it uses leaves the river and returns to the air, so such rivers dwindle.

A test feeds the rules the climates of 17 real places, from Manaus to Vostok, and checks that rainforest, savanna, steppe, desert,
larch forest and tundra each grow where they do (climates rounded, †).

**What plants do to water.** Their roots reach soil water that bare ground would shed, and pass it to the air. On Earth
[about 57%](https://resources.environment.yale.edu/xlee-downloads/wei_grl_2017.pdf) (Wei et al. 2017) of the evaporation from land passes
through plants. In the model, cover sets how much soil water evaporation can reach, so forests make rain farther inland and
leave less for rivers. For growth, soil and deep roots are taken to carry two thirds of a tree's needs across a dry season (assumed).
On the four planets below, plants send 12–16 thousand km³ a year back to the air that would run off bare ground. Without them,
rivers would carry a quarter to two fifths more.
The water inside plants is counted, but it is tiny: [484 km³ above ground, replaced in about 8 days](https://www.conservationgateway.org/collections/freshwater/global-vegetation-water-storage-transit-time-hydrologic-cycle/)
(Felton et al. 2025; their press release says 786 km³). The soil around their roots holds far more, about 16,500 km³ (†), and more under forest than on bare ground.
Both amounts are taken from the ocean. Groundwater is not. The model's plants hold about 1.5 times Earth's 484 km³, because its
planets have more land and no farms.

**Check on the four planets.** Where it is warm, plants cover 1–3% of the ground if rain meets under a tenth of the thirst, 53–63% at
a fifth to two fifths, and 96% or more where rain exceeds thirst. Where water is no limit, cover grows from nothing where even the warmest
month stays below freezing to 96% or more where it passes 12 °C. In true deserts, cells with big rivers
have up to five times the cover of those without.

| From | What | Effect |
|---|---|---|
| 3.2 Ga | Microbial mats | Slightly firmer, faster-weathering ground |
| 1.0 Ga | [Fungi](https://phys.org/news/2019-05-im-evolutionary-biologisthere-ancient-fungal.pdf) and algae on land | Faster weathering |
| 659 Ma | [Algae in the sea](https://www.nature.com/articles/nature23457) | More buried carbon, more oxygen, more clouds |
| 470 Ma | Mosses, liverworts, lichens | [Weathering](https://pmc.ncbi.nlm.nih.gov/articles/PMC4941054) up; [mud starts to stay on land](https://www.repository.cam.ac.uk/handle/1810/275396) |
| 430 Ma | Plants with veins | More evaporation, firmer banks |
| 390 Ma | Forests | Deep roots: rock weathers 2–5 times faster than bare ground (Moulton & Berner 1998 †; [Ibarra et al. 2019](https://ajsonline.org/article/60920.pdf) model 2.4–2.8 times more dissolved rock in river water), [river banks hold](https://www.nature.com/articles/s41561-019-0491-7), rain is recycled inland |
| 200 Ma | [Shelled plankton](https://hal.archives-ouvertes.fr/hal-03538142) | Limestone settles in the deep sea, not only on shelves |
| 125 Ma | [Flowering plants](https://pmc.ncbi.nlm.nih.gov/articles/PMC3100944) | Forests pump more water into the air |
| 26 Ma | [Grasslands](https://pmc.ncbi.nlm.nih.gov/articles/PMC1189350) | Plants spread into dry country |

The direction of every effect is well supported. The strengths are **tuned** within published ranges, and how much
early crusts and fungi mattered is debated. Set *Life on land* to 0 to see the same planet without them. Not modelled: soil fertility, grazing, and how carbon dioxide
changes plants' need for water.

### What life does to temperature

| Path | Direction | How strong |
|---|---|---|
| Rock weathers faster under plants, which takes up CO₂ | cools | lasting; set by the carbon cycle |
| Carbon buried by plants and algae | cools | lasting; same CO₂ account |
| Oxygen ends the early methane greenhouse | cools | up to 11 W/m², while there is oxygen |
| Dark leaves, and trees that stand above the snow | warm | all paths but CO₂ together: grass instead of forest cools the planet by 1.7 °C |
| Evaporation from leaves, and air stirred by trees | cool the ground, not the planet | the heat comes out where the vapour rains |
| Clouds from evaporated water | cool a little | follow the humidity of the air |
| Clouds seeded by algae | cool | 1.7 W/m², about 0.8 °C, since 659 Ma |

- **All together.** Two of the four planets below were run again without life on land. Over the last 250 million years they were 6–7 °C warmer, at 21–22 °C, with 2,100–3,000 ppm of CO₂ instead of
  400–760 and a fifth to a half of today's oxygen. So plants cool the planet a great deal, mostly through CO₂ and the ice that the cold lets grow. By
  their darkness alone they would warm it.
- **Light.** Forest reflects 12% of sunlight, grass 17.5% and dry bare ground 35%
  ([Myhre et al. 2005](https://agupubs.onlinelibrary.wiley.com/doi/full/10.1029/2005GL024004), from MODIS). Snowy forest reflects about 25%
  (23–26% in a MODIS study known only from a search summary, †), open snow 70% (†). How much of that reaches space follows the one-layer sky of
  [Donohoe & Battisti 2011](https://atmos.uw.edu/~david/Donohoe_Battisti_Albedo.pdf). Moss, microbial crust and wet rock are assumed to be dark too.
- **Clouds** over land follow the humidity that the water cycle works out: 18% of the sky over the Sahara and 74% over the Amazon, as measured (NCEP/NCAR). They send sunlight back and keep about half as much heat in (†).
- **Ground.** Sunlight that evaporates water does not warm the ground. The amounts come from the water cycle, and the heat goes with the vapour, so nothing
  is counted twice. Dry ground is warmer by what it saves
  this way: the heat that usual land would spend on evaporation under the same air, and no more than the sun leaves it.
- **Check.** [Davin & de Noblet-Ducoudré 2010](https://boris-portal.unibe.ch/entities/publication/f4f6e10a-0235-49ff-9291-d0fad3dc0bbd) turned every forest into grass
  in a full climate model. Their planet cooled by 1.0 °C (reflection −1.36, evaporation +0.24, stirring +0.29), the tropics warmed by 0.5–1 °C and
  the far north cooled by up to 3–4. The same swap on the rough map of today's Earth cools the planet by 1.0 °C and what lies beyond 50° by 3.1, and warms the tropics by 0.5.
  Before snow followed the seasons, the planet cooled by only 0.4 °C and the far north by 1.0. The strength of the stirring is taken from them; the rest is not fitted.
- **Algae** give off a gas that seeds clouds, worth [1.7 W/m²](https://acp.copernicus.org/articles/18/10177/2018/) (Fiddes et al. 2018) to 2.
  [Goldblatt & Zahnle 2011](https://arxiv.org/pdf/1105.5425.pdf) put the most it could be at 7–22. Bacteria are taken to seed none, which is not certain.
- **Left out** as too small or too uncertain: particles given off by forests ([about 0.1 W/m²](https://pmc.ncbi.nlm.nih.gov/articles/PMC5764971)), and methane from swamps.

## What the seasons do to the ground

Each half of the average year has its own rain, temperature and evaporation. From these the model estimates what the
yearly cycle adds up to over a step:

- **Snow** falls in the cold half and waits. It runs off when the warm half comes, or turns to ice if summer cannot melt it.
- **Groundwater** feeds 49–77% of the flow of rivers, but it drains within weeks: 4–8% of what is stored each day in most climates, 27% in deserts
  ([Beck et al. 2013](https://openresearch-repository.anu.edu.au/items/251483f3-90da-4992-b766-321a460f5599), 3,394 rivers). Little is left for the other half of the year, so only 13% of a river's water comes evenly all year.
  Held against 46 real rivers from the Lena to the Murray, 80% of the water now comes in the wetter half of the year, really 78%. With the 40% that were assumed before it was 71%. Single rivers are off by 12 points,
  since the rain is not always right and the water of the largest rivers takes months to reach the sea, which is left out.
- **Floods.** Each river adds up how much of its water comes in each half-year, and lakes even that out. A river cuts only
  when it floods: in fast-cutting rivers [6–20% of the time](https://wpg.forestry.oregonstate.edu/sites/default/files/seminars/Lague_2005.pdf)
  (Lague et al. 2005). Here that takes twice the mean flow, with daily flows scattered exponentially around each
  season's mean. A river that gets 90% of its water in one half-year then cuts 2.2 times as fast as a steady one. In the Himalaya, too, the
  [length and strength of the monsoon](https://resolver.caltech.edu/CaltechAUTHORS:20170831-074652571) matter most (Scherler et al. 2017).
- **Frost** splits rock while the ground is [between −8 and −3 °C](https://esurf.copernicus.org/articles/3/447/2015/esurf-3-447-2015.pdf)
  and there is water to freeze. Slopes that spend three months a year there wear down twice as fast (assumed).
- **Dry seasons** keep forest out of places whose yearly rain would allow it, and leave them to grass, which holds the soil less.
  Meltwater does the opposite in cold countries.

Storms, single floods and spells of bad years are only present as averages.

## Rivers, lakes and sediment

**Runoff** is whatever rain the land does not evaporate.

**Drainage** follows the river beds from higher to lower ground. A cell shares its water among up to three lower neighbours in
proportion to slope⁴, so rivers gather in valleys and split on plains and deltas.

**Lakes** fill hollows, and hollows lie inside larger ones: two that share a rim are both part of the hollow around them. That
tree is built from the ground alone, as in the [depression hierarchy](https://esurf.copernicus.org/articles/8/431/2020/) of Barnes, Callaghan
& Wickert (2020). Water then runs from the divides down and only ever adds up, as in their
[Fill-Spill-Merge](https://esurf.copernicus.org/articles/9/105/2021/) (2021), but with evaporation in place of a lake's volume:

- A lake spreads to whatever ground is lowest next until the air takes up as much as flows in. Then nothing flows out, the balance that decides
  whether a basin stays closed in [Garcia-Castellanos 2006](https://repository.geologyscience.ru/bitstreams/84da8504-461d-4747-aeaa-a2bb2fc63429/download).
- If more comes in than the full lake evaporates, the rest spills over the lowest point of the rim and runs on, perhaps into the next hollow.
- When the lakes on all sides of a rim are full, they join into one.

No lake acts back on the rivers above it, so nothing has to be repeated until it settles. The one thing that ground cannot tell is how steep
the way down to a lake looks, because that depends on its level. The first pass takes every hollow for full; if some are not, a second
pass uses the levels it found.

Closed basins keep all their mud and salt, which level their lowest ground. A lake that overflows cuts a gorge up to 100 m deep
through its rim (assumed) and back into its own floor, so shallow hollows drain and become plains. So does a lake that rivers fill with
mud. New gorges need one more pass.

**Rivers only run downhill.** A river can end in a lake that never overflows, like the Volga in the Caspian. A full lake feeds one river
at its outlet, as Lake Victoria feeds the Nile. Where a river runs below the ground around it, the *Place* tab gives the depth and width of
its valley. Tests follow every river from cell to cell, at every step of a history and on 40 planets full of hollows, and check that
its water never rises. They also check that each lake is exactly as large as its water allows.

**Sea** is only water joined to the ocean. A hollow below sea level that the ocean cannot reach is land, with a lake
if enough rain falls. Straits are often narrower than a cell, so a low neck of land one cell wide does not cut a sea off.
The sea backs up into river valleys that lie below its level, but does not run through them into a basin behind.

**Erosion and deposition** happen together, after Davy & Lague (2009) as formulated by
[Yuan et al. 2019](https://ui.adsabs.harvard.edu/abs/2019JGRF..124.1346Y). A river cuts at K Q^½ S, the
[stream-power law](https://gospl.readthedocs.io/en/latest/tech_guide/ero.html), and drops its load at a rate set
by G times load over discharge. On a gentle slope a loaded river drops more than it cuts, and a plain
builds up until it is steep enough to carry the load across. [Guerit et al. 2019](https://hal-ifp.archives-ouvertes.fr/hal-02397925v1)
found G above 0.4 in two thirds of natural rivers; here it runs from 0.45 on bare ground to 0.9 under forest. The equations are solved implicitly
from river mouths upstream (Braun & Willett 2013 †), and a test checks that slopes reach the theoretical steady state.

K is **tuned** ([four strengths](results.md#rivers-that-cut-harder)) so rivers deliver about as much sediment as today, [17.8 Gt/yr](https://par.nsf.gov/biblio/10373247-spatial-trends-drivers-bedload-suspended-sediment-fluxes-global-rivers),
which is also close to the ~140 t/km²/yr of denudation measured by
[Wittmann et al. 2020](https://b2find.eudat.eu/dataset/5c04ac65-97e7-5408-a0c7-c5fcad0e8166).
Every cell counts as one stretch of river, but holds a web of small streams that no grid shows, and those cut less. So K grows by a factor of 1.2 each time cells are half as wide, which keeps the same land under the same uplift equally high
on cells of 480 to 60 km ([measured](results.md#rivers-that-wear-land-down-alike-on-any-grid)).
A seventh of what leaves the land does so in solution, and settles as shells. Real rivers carry 2.9 Gt of dissolved rock a year to the sea (Summerfield & Hulton 1994, in [Wilkinson & McElroy 2007](https://www.rpgroup.caltech.edu/aph150_human_impacts/assets/pdfs/Wilkinson_2007.pdf)).
The 4 Gt often given (†) also hold carbon dioxide from the air. The model counts it once, where a river ends, however often mud was laid down and picked up again on its way. Sea floor then holds the same share as limestone, so old sea floor that wears down on land rightly loses it again.

**Mud in the sea** (`offshore.rs`) settles over a travel distance. Most models of the sea floor use diffusion, with
[100 m²/yr](https://landlab.readthedocs.io/en/latest/generated/api/landlab.components.marine_sediment_transport.simple_submarine_diffuser.html)
in Landlab, for example. That moves mud about 10 km in a million years, far less than a cell. Diffusion also
fails for deep-sea deposits, because mud crosses steep slopes and runs far over gentle ones
([Shobe et al. 2021](https://csdms.colorado.edu/wiki/2021_CSDMS_meeting-066), a conference abstract). So here:

1. Waves and currents spread mud along the shelf, by 300 km (one standard deviation). Off the large rivers of Asia, 30–40% of the mud
   travels 600–1500 km along the coast, and little reaches the deep sea except where a canyon cuts the shelf
   ([Liu et al. 2009](https://www.sepm.org/files/74article.t2qdds9avgxxq3lc.pdf)).
2. It runs downhill to every lower neighbour. For every 240 km it travels, 30% settles on a shelf and 40% on deeper ground
   (both assumed).
3. A hollow fills first. Then mud spills over its lowest rim, also through straits narrower than a cell.

A test sends the same mud over the same margin on grids of 480, 240 and 120 km. A wide shelf keeps 66%, 66% and 68%.

**Waves keep the sea open** (`waves.rs`). Mud settles for good only below the depth that storms still stir. Off California it is stirred by water that moves at
[0.10–0.14 m/s](https://tos.org/oceanography/assets/docs/13-3_wiberg.pdf) at the floor (Wiberg 2000). Loose ground that lies higher, such as land that the sea has flooded, is stirred up as well and settles in deeper water. Hard rock
stays. So for each cell the model works out, one after the other:

- *The way that waves have come over open water,* looking 12 ways and taking the 6 longest. It counts at most 850 km, the size of a storm, and shelves take two thirds of it for every 500 km.
- *Their height and length* from that way and the simulated wind, by the [formulas engineers use for harbours](https://coastalengineeringmanual.tpub.com/Part-II-Chap2/Part-II-Chap20050.htm) (Coastal Engineering Manual, II-2-36 and 37).
- *How deep they stir,* from the theory of small waves. An ocean's storms of 15 m/s reach 110 m, those of a sea 500 km across about 50 m.

On the map of the Earth, with its simulated winds, nine shallow seas come out as deep as they are within a factor of 1.33, from the Baltic to the Java Sea. One number is fitted for that: storms blow 1.3 times as fast as the wind that
makes water evaporate. The Bohai is shallower than its waves would keep it, because the Yellow River fills it. That is in the model, too: where a river brings much more mud than the waves carry off, 50 Mt a year for every 50,000 km² of an ocean's shelf (assumed) and
less in a small sea, it builds land. Mud counts where it ends up after drifting along the shelf, not only at the river's mouth. Shells need as much water above them as mud does, so the model has no reefs that grow up to the surface. Left out, too: tides, and the falls of the sea in ice ages, when rivers cut into the dry shelf.

Waves also cut back coasts that rivers do not feed; their strength is **tuned** to the 31% of the Earth's continents that lie under the sea (33% on 28 planets, 10 to 61 on single ones). No grid shows all of the shore, because bays have bays of their own. A coast gets
longer by the power D − 1 of how much finer one looks, with D from 1.02 for South Africa to 1.25 for the west of Britain
([Mandelbrot 1967](https://gsp.humboldt.edu/olm_2021/Courses/GSP_510/Articles/Mandelbrot1967.pdf)). So every grid looks at the open sea from the same 240 km away, and the shore hidden below that is added
with D = 1.25, down to bends of 100 m (assumed: about the length of an ocean wave). That makes 7 km of real shore for every km found. If the rock face is 50 m high (assumed), loose ground
retreats by 9 cm a year and hard rock by 2. Real cliffs retreat by 23 and 3 ([medians of Prémaillon et al. 2018](https://esurf.copernicus.org/articles/6/651/2018/)). On a ragged coast
that is 1.4 and 1.9 times as long on the 120 and 60 km grids as on the 240 km grid, waves take 0.98 and 0.96 times as much. Waves lose two thirds of their force for every 500 km of
shelf they cross (**tuned** so that about as much of the continents lies under the sea as on Earth), so a coast behind a wide shelf stops retreating. For the same reason shelves get shallower
towards the coast. Eroded mountains rebound.

## Canyons, fjords, deltas and swamps

All of these are narrower than a cell, so each cell keeps a few numbers about them (`valleys.rs`, `wetlands.rs`). A cell's
height is the mean of its ground. Its **main valley** has a depth, a width, and a depth that ice has dug below the river, and
these numbers move with the plate. A valley adds no erosion of its own: it only says where in the cell rock was taken that the cell
has already lost, and it may never be larger than that. So mass stays balanced and nothing is counted twice.

**Canyons.** A river lowers its bed at 20 km/Myr × √(discharge in km³/yr) × slope. That was set from the Colorado, which falls
[1.5 m per km](https://www.npshistory.com/publications/geology/pp/669/secd4b.htm) in the Grand Canyon and cuts
[100–160 m per million years](https://rock.geosociety.org/net/gsatoday/archive/30/2/pdf/i1052-5173-30-2-8.pdf); it carried about 18 km³ of water a year (†).
A river never cuts below the slope it needs to move its mud (assumed). Each wall retreats 1.5 km/Myr in average rock; cliffs of the
Colorado Plateau retreat by [0.5–6.7](https://en.wikipedia.org/wiki/Scarp_retreat). Walls steeper than 35° slide until they no longer are: the slopes of real mountains seldom pass
[35–40° on average](https://www.public.asu.edu/~aheimsat/publications/DiBiase%20et%20al%20ESPL%2012.pdf), however fast rivers cut below them (DiBiase et al. 2012). A canyon therefore forms where land rises or a river
crosses dry high ground, widens, and disappears when the ground around it has worn down. In a test, a river like the Colorado
crosses a plateau 2.2 km high for 6 million years and must cut a canyon 0.9–2.1 km deep and 8–32 km wide. The Grand Canyon is 1.6 km deep and 16–29 km wide.

Where the land sinks, the drowned end of a valley silts up within about a million years (assumed).

Rivers follow the floors of their valleys, so they can **hold their course** through land that rises across them, as the Indus and the
Brahmaputra did. If it rises faster than they cut, it dams or turns them. Canyons have no floodplain; wide valleys do.

**Fjords.** Ice is steered into troughs and cuts in proportion to its flow, which is enough to make fjords about a kilometre deep
[in a million years](https://vivo.colorado.edu/display/pubid_10709) (Kessler, Anderson & Briner 2008). Troughs here are 5 km wide, 40 km apart, and take 70% of the ice's work
(all assumed). Ice digs below the level of any river, but no deeper than where it floats, and at most 1.6 km. Where the sea can reach the trough, it is a fjord;
elsewhere it holds a deep lake. Once the ice has gone for good, mud fills it. The water that fills either is taken from the ocean.

Ice ages come and go within a step, and the [ice of the ice ages](#ice-ages) grinds wherever it lies in its swings. So fjords also form where there is no ice now, as in Norway.

**Deltas.** Each river builds a half-disc on the sloping sea floor at its mouth during 7,000 years of still sea (†), the time since the last ice age ended. Its area
grows with (mud ÷ slope)^⅔, and waves carry part of the mud off in proportion to their power, two of the [controls found by Caldwell et al. 2019](https://esurf.copernicus.org/articles/7/773/2019/).
How much mud stays is **tuned** to the [0.85 million km²](https://www.nature.com/articles/s41467-020-18531-4) that all deltas cover today. Single deltas come out within a factor of four to seven.

**Swamps** form where flat ground gets more rain than it can drain, a one-cell version of TOPMODEL, which
[climate models use](https://www.jsg.utexas.edu/climate/files/SIMTOPR.pdf); half of each delta is swamp too (assumed). Swamps give water back to the air and to plants.
Peat turns to coal only where the ground sinks and [mud buries it](https://repository.si.edu/items/52e46b6c-12ec-44d5-8ce6-160781d13956). That carbon joins the carbon and oxygen budget.

## Sand

Sediment is worn rock of every grain size, but only sand behaves differently at the scale of a cell (`sand.rs`). Each cell keeps the share of its
sediment that is sand. The rest is mud: silt and clay travel and settle together.

- **Where it comes from.** Continental rock yields 25% sand where it is cold or dry and half of that where it is warm and wet, because feldspar rots to clay and only quartz stays.
  Both are **tuned** to the sand in real rivers, [3.7 of 18.5 Gt a year](https://par.nsf.gov/biblio/10373247-spatial-trends-drivers-bedload-suspended-sediment-fluxes-global-rivers). Basalt yields none.
- **What rots later.** The feldspar in old sediment turns to clay as well, whenever a warm and wet land wears it down again. On the plains of the
  [Orinoco](https://www.usgs.gov/publications/controls-composition-fluvial-sands-a-tropical-weathering-environment-sands-orinoco) this leaves pure quartz sand.
  One number for the whole planet (`soft_sand`) keeps account of how much can still rot: fresh rock adds to it, rot takes from it. In the end 27–32% of all sand is not quartz; in real sandstones
  [about a third](https://www.sfu.ca/earth-sciences/courses/ugrad/webpages/302OLD/TheoryLecture3-SstPetrology.pdf) is not. When old sand never rotted, rivers carried 26–28% sand and the ground held 40–44%.
- **Where it goes.** Rivers drop it twice as readily as mud and the sea three times (assumed), so it stays on land and shelves while mud goes on
  to the deep sea. Strikes and tsunamis carry it along with the mud they move. Tests check that none
  appears or goes missing on any of these ways.
- **What it does.** Sand holds about [half the water](https://ucanr.edu/site/center-landscape-urban-horticulture/soil-water-holding-characteristics) of loam or clay. Forests
  therefore need more rain in the dry season, less water evaporates, and swamps drain sooner.
- **What it does not do.** It leaves erosion alone, because a
  [global index of erodibility](https://data.mendeley.com/datasets/y8g64m2v52) gives rocks made of sand and of clay the same value, 1.5 times that of granite.

**Is it worth it?** It takes about 2% more computing time. One planet was run 12 steps on, once with its own sand and once with 30% everywhere.
The planet's temperature stayed the same and its forest grew by half a point. Single places changed more: forest by 1.6 points on
average, and by over 3.6 in one of ten. With 30.1% everywhere, places changed by only 0.02, so this is not chance.

**Left out**, because it changes little at this scale:

- *Limestone and salt.* Limestone wears down like granite in the same index. Impacts treat whatever sediment they hit as if it held as much of both as the ground at Chicxulub.
- *Dust* as rock on the move. Wind carries [about 1.1 Gt a year](https://tos.org/oceanography/assets/docs/27-1_duce.pdf) far, and 0.4–0.5 of it reaches the sea, a fortieth of what rivers bring. (With coarser grains that soon come down again it is 5 Gt, the figure used for [dust on snow](#dust-on-the-snow).)
- *Volcanic ash.* The Pacific gets [0.13–0.22 Gt a year](https://oceanrep.geomar.de/id/eprint/10133/1/2009GB003761.pdf). The lava itself is counted as crust, and rivers wear it down.
- *Cracking by heat and by salt crystals.* Cracking by frost is included. The others are part of the tuned wear of slopes.
- *Water in mud.* Fresh mud is more than half water, which is squeezed out as the pile grows. Densities are averages over a whole pile; deltas count their fresh mud as looser.

**Mud does not need life.** It is worn rock. Plants only change how much comes loose and where it stays. Only peat and coal need them.

## Conservation of mass

Every tonne of felsic crust, basalt and sediment is entered in a ledger (`books.rs`), and so is all
exchange with the mantle: melting, subduction and foundering roots. The ledger works in mass because
eroded rock swells by a quarter when it becomes sediment. Tests fail if a process that only moves rock
changes the total by more than rounding error. Water has a ledger too: ocean, ice, lakes, soil, plants and mantle, plus what came from
space and minus what left. Yearly rain equals yearly evaporation, and ice sheets give back all the snow they take.

Plates rotate over a fixed grid, so every step's changes must be handed from one grid to the other. That is done by
conservative remapping, as climate models do between their atmosphere and ocean grids: each cell's change is
divided by how often the rotated columns read it, so every tonne arrives exactly once. A column asked for more
rock than it holds borrows from its neighbours, and so does one that cannot hold what it is given. What remains is
rounding error, about one part in 100 million per step. It is measured and removed. Sand has its own account within the sediment. Ground that is given more
sand than it has room for passes it to its neighbours and gets mud for it.

**Wear is paid for by the columns themselves** (`dig.rs`). How much a cell loses to rivers, slopes, waves and ice is worked out on the map, but the ground
belongs to the columns, which never line up with the cells. So the cell asks for a volume, and all its columns on dry land are lowered by the same depth to
supply it. One that runs out of sediment lies bare and the others make up for it. If too little is left, rock goes instead. The river is told what mix of
sand and mud it got before it sets out. Nor does sediment cross the coast on its way back: what settles on land goes to columns on land, and what settles in the
sea goes to the sea floor. Without that, 1–2% of what settled on land ended up under the sea. The averages of whole planets do not notice.

Left out: each column's sediment is one well-mixed pile, while real rivers dig the youngest layer first.

## Impacts

Rates and sizes follow [Johnson et al. 2016](https://www.eaps.purdue.edu/minton/docs/Icarus%202016%20Johnson.pdf):
a flux 20–40 times today's at 3.2–3.5 Ga that decays towards the present, and their equation 4 for crater
size, which turns a 13 km asteroid into a ~160 km crater.

What a strike does to the crust follows [Collins, Melosh & Marcus 2005](https://articles.adsabs.harvard.edu/pdf/2005M%26PS...40..817C):

- **Digging.** A strike first opens a deep bowl, about 100 km wide for a crater of 180 km. It throws out rock to a tenth of the
  bowl's width deep. The walls then collapse, and the thickest ejecta slides back in. So a crater loses just the rock that lands
  beyond its rim, 23,000 km³ at this size. The model takes it from the inner half, where gravity shows the crust
  thinned [under the Moon's basins](https://pmc.ncbi.nlm.nih.gov/articles/PMC4646831), from the top down: sediment, felsic crust, then
  basalt. It lands beyond the rim, thinning as the cube of distance. Seafloor is dug the same way.
- **Depth.** The inner half of a 180 km crater thins by 3.6 km. Under the middle of the real
  [Chicxulub](https://eprints.soton.ac.uk/64285) the floor is ~1 km down and the base of the crust 1.5–2 km up, so about 3 km.
  The plate's strength holds small craters down, while wide ones float: rising mantle makes up for 40–50% of a 180 km hollow and nearly
  all of a 1000 km one. This support fades over 150 Myr, which is a guess.
- **Heat.** The shock melts a volume of rock in proportion to the energy (their equation 30). The plate loses as much of its cold
  thickness as melts, 1 km for a Chicxulub. Melt from below the crust leaves up to a quarter of its volume as basalt, as in
  [pyrolite](https://en.wikipedia.org/wiki/Pyrolite). A strike sets off no further eruptions:
  [Ivanov & Melosh 2003](https://repository.geologyscience.ru/handle/123456789/32300?show=full) find that even a 250–300 km crater
  releases too little pressure for that. For larger ones it is an open question.
- **Water.** Four km of sea takes nine tenths of the speed of a 1 km asteroid and a sixth of that of a 15 km one (their equation 65).

Tests strike one of two identical planets and compare them: craters of 180–1000 km must be hollows on land and seafloor. They were once
domes up to 3 km high, because a strike thinned the plate 6 to 20 times as much as it could melt.

On dry land a hollow soon silts up: a 910 km crater collected 1.7 km of mud in 14 Myr, about 1% of what its planet eroded.

Vredefort, Sudbury, Popigai, Chicxulub and other large dated craters strike at their real age and size
(table †), on land near their latitude, since the real site does not exist on this planet. They take the place of random
impacts of their size, whose rate already counts them. Craters ride
their plates and vanish by erosion, burial and subduction, which is why so few old ones survive.

### After the strike

A step lasts up to a million years, and most of what follows an impact is over long before that. The model works out those years
in detail (`aftermath.rs`), then passes each step their true average. What stays (gas, moved mud, a frozen planet) stays.

| Effect | Chicxulub-sized strike | How long | In a step's average |
|---|---|---|---|
| Darkness | under a tenth of the light for 1.6–2.5 years | [6–10 years](https://publications.pik-potsdam.de/pubman/item/item_21282_4/component/file_21283/7402oa.pdf) | 0.002 W/m² less sunlight |
| Cold | 15–19 °C cooler; land 27–30, sea 12–15 | 17–23 years | under 0.01 °C |
| Drought | up to three quarters less rain | 6–8 years | nothing you could see |
| Forests | 80–92% die, ferns take over | 30,000 years | 3–5% less forest for one step |
| CO₂ | 425 Gt from rock, more from dead forest | weathers away over ~240,000 years | a trace |
| Tsunami and slides | 16,000–270,000 km³ of mud sent to deep water, by how near the sea it strikes | for good | all of it |

- **Dust, soot and sulfur** darken the sky. Studies blame [dust](https://www.nature.com/articles/s41561-023-01290-4),
  [soot](https://pmc.ncbi.nlm.nih.gov/articles/PMC5594694) or [sulfur](https://ui.adsabs.harvard.edu/abs/2017GeoRL..44..419B/abstract),
  so each gets a third (†). Dust grows with the strike's energy, sulfur with the salt beds and limestone it hits, and soot with the forest there
  is to burn. Beyond a Chicxulub more dirt adds little: it clumps and falls faster, as 35,000 Tg of soot did against 15,000.
- **Cold.** A simpler balance, by latitude only, runs through those years in steps of three months. It starts from the climate of the moment and gives how much colder each latitude gets. The sea cools from the top and mixes ever
  deeper; once its surface is as cold as the deep, the whole ocean has to cool. Land has no such store and gets far colder.
  Published models find 15–27 °C of cooling. This one was set to land between them, by how deep the warm water reaches.
- **Snowballs.** A cold planet may not recover, because ice reflects the sunlight that should melt it.
  [Fu et al. 2024](https://openpolar.no/Record/craaas:10.1126%2Fsciadv.adk5489) find this for cold climates but not warm ones, and so does the
  model: with dust that takes twice as long to settle, a planet at 7 °C freezes and one at 15 °C does not.
- **Glaciers** barely notice the cold: little snow falls on a dark planet, and an ice sheet needs thousands of years to grow. They feel the CO₂ and any
  Snowball. Ice and lakes also slow an asteroid, as the sea does.
- **Forests** starve after about a year in the dark (†), and a metre of ejecta buries them. Ferns led for
  [a thousand](https://audubon.org/news/how-birds-survived-asteroid-impact-wiped-out-dinosaurs) to
  [30,000 years](https://www.nybg.org/science-project/surviving-a-mass-extinction-lessons-from-the-k-pg-fern-spike/), and palm forests stood again
  [100,000 years](https://portside.org/node/21315/printable/print) after. Meanwhile rivers cut the land faster and rock weathers more slowly.
- **CO₂** from vaporised limestone follows [Artemieva & Morgan 2017](https://spiral.imperial.ac.uk/entities/publication/a367d089-5cd1-42c6-915e-988051b56cad).
  It joins the carbon cycle and [weathers away](https://typeset.io/pdf/the-time-scale-of-the-silicate-weathering-negative-feedback-15estafdhw.pdf).
  Dead forests give off more, but take it back as they regrow, so only the peak warming counts it. That peak is 1–2 °C.
  [Fish bones from Tunisia](https://vivo.colorado.edu/display/pubid_238232) suggest 5 °C for 100,000 years, which no known source of CO₂ explains well.
- **Tsunamis** (`tsunami.rs`) start from the hole a strike opens in the water ([Wünnemann et al. 2010, in Rumpf et al.](https://arxiv.org/pdf/1702.05798))
  and run around the continents. Where the flow at the bottom passes 20 cm/s it lifts mud. A Chicxulub does that 12,000 km away, as in
  [Range et al. 2022](https://repository.library.noaa.gov/view/noaa/50553). Quakes also bring down the slopes: the thickness that slides was set
  so that a gulf like Mexico's gets [the 200,000 km³ found there](https://www-udc.ig.utexas.edu/geofluids/Theses/sanfordj_thesis_2015.pdf). The mud then settles by the same rules as
  river mud, and none is lost.
- **Giant strikes** also heat the planet. A quarter of the energy goes into sea and air (†): a 50 km asteroid boils off ~10 m of ocean, in line with
  [the tens of metres that rocks 3.3 billion years old record](https://www.ncbi.nlm.nih.gov/pmc/articles/PMC11536127/).

The Events tab tells what followed each logged strike. Left out: acid rain, ozone loss, extinctions of species, coasts drowned by the wave, and
the hole in an ice sheet, which closes within ~10,000 years.

## Biomes

Every place is sorted into one of some 70 kinds of country (`src/biome.rs`), from its yearly mean, its warmest and coldest month, rain and the season it falls in, humidity,
height, the plants that the simulation grows there, swamps, deltas, ice, lakes, sand and lava. The limits lean on Köppen's climates and the ecoregions of Olson et al. (2001), both from memory:
no trees where even the warmest month is below 9.5 °C, tropical forest where even the coldest is above 15.5 °C (Köppen has 18). How much forest and green there is comes from the simulation. The rules only give it a name, and nothing in the
physics depends on them. Past ages have biomes of their own: bare plains, microbe crust, moss country, and forests and prairies of ferns before there were flowers and grass.

Tests: 43 real places get their real biome when given their real climate and plants, so the names fit. On a map of the Earth with the simulated climate 21 of 30 places get a fitting one.
The others are mostly places where the climate is wrong: central India gets an eighth of its rain, Tennessee and Uruguay about a third, and Belarus is some 6 °C too cold (against figures from memory).

## The satellite view and the fantasy map

Both can show any moment, in pixels of some 8 km, or 34 km while time passes (`src/atlas.rs`). All that is made up travels with its plate, so nothing flickers in a replay. What the simulation knows stays as it is, and what lies between is made up to fit:

| From the simulation | Made up |
|---|---|
| Which cells are land, sea or lake, and how high | The exact line of each coast, [as ragged as real ones](#coasts) |
| Depth and width of the main valley or canyon of each cell | Its course, which follows the water running over the made-up hills. Rivers [wind about as much as real ones](results.md#rivers-next-to-real-ones) |
| How far ice has dug below the sea | Which streams' valleys became fjords: those that drain more than about 1,100 km², since the simulation has a trough every 40 km |
| The area of each river delta | Its outline and the river's branches |
| Shares of swamp, of ground moist from a river, of forest and of other plants | Where in the cell they lie. Swamps take the ground where most water gathers and least runs off, by the wetness index of Beven and Kirkby (1979) |
| Temperature, rain and seasons of each cell | Their change with height within the cell: 6 °C per km |
| Thickness of granite, basalt and sediment, the share of sand, the age of the crust, lava, oxygen | The shades these give: granite grey to pink, basalt black or weathered red, sand and mud in bands on steep walls, everything grey before there was oxygen |
| How cloudy a place is | The shapes of the clouds |

**Closer up**, the satellite view works out the part in view again, in pixels of down to 250 m. It starts from the picture of the whole planet, so land, water, heights and the water of each river
stay as they were. Shores are bent by up to a pixel of that picture, slopes get ridges and gullies as rough as the ground around them, and the water runs over them anew and wears them down, without changing the mean height.
All of it is made up. The simulation knows nothing smaller than a cell.

**The colours of the satellite view know no biomes.** They follow quantities that change gradually, each in its own way, so there are no borders:

- *Plants* hide a share 1 − exp(−m / 0.75) of the ground, where m is the rain next to what plants need where it is so warm (Köppen's border of the dry climates is at m = 0.5 to 1). This was fitted
  to 22,000 places on the real Earth: their climates (Beck et al. 2023) and their colours in NASA's Blue Marble. A smooth law like this foretells the colour of a place a little better (22, 18 and 16 levels of red, green and blue off)
  than the real mean colour of its Köppen zone does (24, 20 and 18). Cold thins the plants out, and trees are darker than grass.
- *Bare ground* in warm country runs through the five shades of the real hot deserts, from dark weathered rock to pale sand. The simulation's sand, sediment, slopes and lava decide where on that scale a place lies. Ground that has weathered for
  billions of years is red, as in Australia. In the cold, on steep slopes and before there was oxygen the shades of the rocks in the table show.
- *Soils* differ in how well they hold water, in patches of all sizes up to 700 km. That matters most where rain is neither short nor plenty, as on the real Earth, where colours change most in the steppes and least in the rainforest.
- *Patterns* each have a cause and fade in and out with it: dark massifs in deserts where rock lies bare, cut by pale valleys, streaks and dunes along the simulation's wind where some 100 m of sand lie near the surface, ponds on cold flat ground,
  scars of fires in forests with a dry season, floors of salt in basins without an outlet.

**Rivers** show from space by the ground they flood rather than by their water. Meadows and reeds there have nearly the same green in all climates, about 57/62/30 along the Nile, the Volga and the Mississippi. In a desert that is a dark ribbon and in a
dark forest a pale one. Rivers flood 5 km to either side where they carry 85 km³ a year (the Nile) and 30 km where they carry 6600 (the Amazon), less where the land rises, and nothing in gorges. Within each cell the ground is ranked from wet to dry by its slope and the share that rivers flood, and the ranks pass over gradually from cell to cell. The water itself is as wide as it really is, so it only shows from close by.

**Water** has the colour of its floor as far as light gets, and its own below that. Red light is lost within 3 m, blue within 5 and green within 9 in murky water, so shallow lakes are green and deep ones nearly black. In clear water
blue and green go some 10 m deep. This was fitted to 40 lakes in the Blue Marble at 500 m a pixel. It misses single lakes by 19 levels of 255, since they differ by their silt and algae, and groups of the same depth by up to 12. One colour for all would be 31 off.
Shelf seas 40 m deep look like the ocean, as they do there.

- *The open ocean* gets its colour from algae, which take away blue light and leave green. They need what deep water and land bring them. So the sea is greenest near land, where the simulated winds draw up deep water, as off
  Peru and along the equator, and where cold stirs it; the middle of warm oceans is nearly empty and violet-blue. The law has three terms, for warmth, rising water and distance from land. It was fitted to 36 days of 2005 seen by
  [MODIS](https://gibs.earthdata.nasa.gov/) over a map of the Earth with simulated winds and warmth. For 28 seas the likeness (correlation) is 0.88, and the typical error a factor of 1.7, while the seas differ by a factor of 40. The Mediterranean is emptier
  than the law says, and seas next to deserts are greener. The colours are those of clear days in July, less the haze and a third brighter. The Blue Marble does not help here: its deep ocean is a single colour, painted in.
- *The floor of the deep sea* is in no photograph, since light is lost long before it. Pictures of the Earth that show ridges and trenches have them painted in from measured depths. The slider **Sea floor** goes from the
  photograph (off) to such a chart (100%), in the colours of NASA's Blue Marble with the sea floor (measured in ten places), and stands halfway at first. Coasts keep their own colours in water of less than 10 m, and lose them by 90 m, until the last tenth of the way. Lakes turn blue in step, though no chart does that:
  beside a blue ocean, dark lakes look like holes.
- *Clear or murky:* shallow seas between lands are murky from rivers, waves and algae, as the northern Caspian is. Turquoise banks and coral need warm water beside the deep open ocean, as in the Bahamas.
- *Lakes* are as deep on average as in the simulation, and get deeper away from the shore within some 12 km (assumed). Their shores are as ragged as coasts. Lakes without an outlet get no pale rim: around 11 real ones, the ground by the water has the colour of the ground 50 km off.
- *The water's edge:* a pixel there shows some of both sides, as in a photograph.

**For another round of tuning** there are slower tests that do not run by default (`src/planet/satellite.rs`). They draw the Earth, set it beside NASA's Blue Marble and print a score each: the colours of 68 places, how much
brightness changes over 5 to 160 km in sand, rock, steppe and forest, a sheet with pictures of 16 places, and how much of a saved planet's sea is shallow or turquoise. They fail if the score is clearly worse than before.
[tools/blue_marble.html](../tools/blue_marble.html), opened in a browser, shows the same 16 places as they really are and measures any other in the same way.

```
cargo test --release --lib satellite_ -- --ignored --nocapture --test-threads 1
```

A quick test holds the result against the Blue Marble every time: over 120, 240 and 480 km the brightness of the ground changes by about as much as it does there, and no more across the borders of biomes than elsewhere.

The biome of each pixel is worked out with the same rules as on the map of biomes. It sets the watercolours of the fantasy map and what is drawn on it: jungle, broadleaf trees,
conifers, cypresses, acacias, cacti, shrubs, mangroves, reeds, dunes or table mountains. Grassland and ice are colour and texture only. What is hard to cross stands out: forest, jungle and mountains. Mountains stand where the ground is steep: where valleys are more than 0.75 km deep or a cell lies that much higher than the next.
Each mountain stands for the highest summit within 27 km. The highest are drawn largest, next to those around them, and snow covers as much of a drawing as it does of the ground within 35 km of its summit in the satellite view, so the tallest mountains of a range are mostly the snowy ones. The lines around a shore reach about as far out as its island is large on the paper. Symbols are equally large and equally close at every zoom and in every projection, and lines are equally wide. A kind is only drawn where it covers enough of the land, or a few trees along a river would turn a desert into a forest. A mountain or hill moves a little or shrinks until all of it stands on land, and is left out where there is no room.
The ships and sea serpents are not simulated.

## How close does it get?

Four planets (seeds 1–4, 240 km cells), averaged over their last 250 million years:

| | Earth | Model |
|---|---|---|
| Mantle temperature, °C | 1350 | 1332–1342 |
| Heat loss, TW | 46 | 42–46 |
| Plate speed, mm/yr | 40 today, 50–100 over 200 million years | 50–54 |
| Continents, % of surface | 41 | 41–47 |
| Continental crust volume | 1 | 1.00–1.10 |
| Land, % of surface | 29 | 23–33 |
| [Continent under the sea](https://zendy.io/title/10.1029/rg022i002p00101), % | 31 | 22–50 |
| Continent under lakes, % | ~2 † | 0.8–2.0 |
| Mean height of the ground on land, m | ~650 without the ice sheets | 590–870 |
| Mean ocean depth, m | 3700 | 3280–3730 |
| Surface temperature, °C | 14 | 12.5–14.8 |
| CO₂, ppm | 280 before people burnt coal, about 1000 for much of the last 250 million years | 380–490 |
| Oxygen, today's air = 1 | 1 | 1.1–1.3 |
| Ice, % of surface | 10 | 10–14 |
| Mean seafloor age, Myr | 64 | 42–66 |
| Rain on land, m/yr | 0.8 | 0.84–0.98 |
| River water to the sea, thousand km³/yr | 36–46 † | 42–55 |
| Sediment to the sea, Gt/yr | 17.8 | 15–19 |
| Dissolved rock to the sea, Gt/yr | 2.9 | 2.5–3.1 |
| Forest, % of land | ~40 before farming † | 32–41 |
| Land under 0.25 m of rain a year, % (today) | 20–33 † | 11–18 |
| Land draining to closed lakes, % | ~18 † | 13–16 |
| [Floodplains](https://essd.copernicus.org/articles/16/3873/2024/), % of land (today) | 6.6 | 3.4–3.8 |
| [Swamps](https://essd.copernicus.org/articles/11/189/2019/), % of land (today) | 6–10 | 4.4–7.0 |
| [River deltas](https://www.nature.com/articles/s41467-020-18531-4), million km² (today) | 0.85 | 0.6–0.7 |
| Sand in what rivers bring to the sea, % (today) | 20 | 17–20 |
| Sandstone in the ground, and in all sediment, % (today) | [30](https://thecanadianencyclopedia.ca/en/article/sedimentary-rock) and 13 (calculated, same source) to [25](https://ocw.mit.edu/courses/12-110-sedimentary-geology-spring-2007/6f0f15dd329fb557b8dcdc7f66299f5b_ch4.pdf) | 32–35 and 18–22 sand |
| Water in plants, km³ (today) | 484 above ground | 590–840 |
| Water in soil, thousand km³ (today) | 16.5 † | 12–17 |

Several constants were tuned with these seeds, so this shows that the pieces fit together, not that the
model predicts them. Events that nothing schedules are a better test. By 3 Ga, 70–82% of today's crust exists (published: 60–80%).
What follows was counted before trenches could spread along coasts. Supercontinents form five to eight times. The first whiffs of oxygen come 2.59–2.23 billion years ago and the first large rise 2.22–2.03,
but on all four planets volcanic gases use it up again at least once, on one of them as late as 1.46 billion years ago. On Earth it rose about
2.4 billion years ago and also came and went until about 2.2 (†), so the model is late.

Before the winds and currents were added, three planets (seeds 1–3) on the app's default 120 km grid averaged 1.00–1.03 of today's crust volume over the same time, continents on 39%
of the surface, land on 28–31%, erosion of 51–69 m per million years, 12.8–15.4 °C, forest on 27–32% of land and lakes on 0.6–0.7% of the continents.
Seeds 2 and 3 ended with 370 and 410 ppm of CO₂ and a mean land height of 610–670 m.

**What does not match:**

- **Trenches** are too long by a quarter to a third, and plates close there at 45 mm a year instead of 55. They retreat by 7 mm a year on average where 11–15 are measured
  (see [the plates of the last 200 million years](results.md#plates-through-time)).
- **Deserts** are too rare on 240 km cells: 14% of land gets under 0.25 m of rain a year (11 to 18 on single planets), against 20–33% (†) and 20% on 120 km cells. It was 20% on 240 km, too, before [rivers cut harder](results.md#rivers-that-cut-harder) and more of the continents went under the sea. On the map of the Earth it is 19% of the land instead of 20%, but the real deserts get 0.28 m where they get 0.12.
  Those far from the equator are off the most: Iran, Central Asia and the western USA get two to three times their rain, most of it in winter, when the model's storms reach them too easily.
- **Warm eastern coasts and India** are too dry, see [above](#winds-and-the-water-cycle).
- **Too much river water** on the map of the Earth, 50 thousand km³ a year: the wettest places get most of their real rain, and what falls there mostly runs off.
- **Antarctica** is about 10 °C too warm on the map of the Earth, and the sea north of Norway far too cold. [Salt was tried](#ocean-currents) and does not help. Ice sheets lack the thin layer of
  cold, heavy air that lies on them in winter, which may be part of it.
- **Wear is spread too evenly.** The steepest tenth of the land gives a quarter of it, a third or more on 120 km cells, and on Earth over half. Cells average steep slopes away, so [how much of that is real is open](results.md#rivers-that-cut-harder).
- **Land stands higher on finer cells.** On 240 km cells mud, wear and the height of land are within a tenth of the real ones. On 120 km cells land stands about 780 m high instead of 650 and wears down by 38 m per million years instead of 50. [Why is open](results.md#rivers-that-cut-harder).
- **Deep valleys** are a little too rare: 16% of land has one over 1 km deep, against 21%.
- **No snowball** came in these four histories, from four billion years ago until today. Earth had two or three (†).
- **Continents** are flooded about as much as on Earth on average, 33% on 28 planets against 31. The next 24 had only 23%, for [reasons that are open](results.md#ice-ages-by-the-ordinary-rules); with [stronger rivers](results.md#rivers-that-cut-harder) it is 31% on 16. Single planets range [from 10 to 61%](results.md#how-much-of-the-continents-is-flooded-by-luck).
- **CO₂** is higher than before people burnt coal, 480 ppm on average against 280, but lower than it was: about [1000 ppm](https://pmc.ncbi.nlm.nih.gov/articles/PMC8251552/) is a fair middle value for most of the time of the dinosaurs (Landwehrs et al. 2021).
- **Warm times are too rare.** The planets average 14 °C over their last 250 million years, close to today. The Earth averaged [24 ± 5 °C](https://par.nsf.gov/servlets/purl/10587582) over the last 485 million (Judd et al. 2024).
- **Low land goes under when 240 km cells are halved**, 1% of the planet's surface ([open](ROADMAP.md#also-open-low-land-when-240-km-cells-are-halved)). From 120 to 60 km, as in the app, none does. Waves take a quarter less rock on 120 km cells than on 240 km.
- **Deltas** are too small, 0.6 million km² against 0.85, and swamps just reach the lower end: 6% of land against 6–10.
- **Seafloor** is about the right age on average, 65 ± 3 million years over twelve histories against 64, but 8% of it is older than 180 million years, which on Earth is next to none.
- **Plates** number 19–30, about 26 on average. The [most detailed count](https://webarchive.library.unt.edu/web/20121010044626/http://peterbird.name/publications/2003_PB2002/2003_PB2002.htm) for the Earth has 52, of which 14 are large; only a search excerpt of it was read. About 15 plates cover more than 1% of the surface each, against 11–13 on Earth: the missing ones are small.

## Limits

- **The map is not Earth's.** Different seeds give different continents, and small changes alter
  everything later. Compare statistics, not coastlines.
- **Cells are 60–240 km wide.** Single volcanoes and ordinary mountains are below that. Canyons, fjords, deltas and swamps are kept as
  numbers for each cell: one main river valley, with no shape on the map. The *Fine
  texture* overlay is decoration. It roughens coastlines but never turns land into water, and it can be switched off.
- **The mantle is two layers, not a 3-D flow.** Slabs have a length but no shape at depth.
- **The map shows water that lasts.** The app stores a moment every 5 to 10 million years (40 at 60 km), and many lakes and islands
  live for less than one. The map draws the sea where it lay for most of the last 8 to 15 million years, and a lake where
  one stood for at least a quarter of that time. The physics uses the water of the moment. Between two stored
  moments the replay draws the rock that is in view at both, carried by its own plate. Rivers are drawn as they are and do jump.
- **Weather is averaged.** Seasons are approximated by two half-years with a mean wind for each. There are no single storms and no
  El Niño, and the climate that a step shows is that of an average orbit. The swings of the orbit and their ice are followed beside it, a moment of 5,000 years with each step.
- **Early Earth is uncertain.** When plate tectonics began, how fast continents grew and how hot the
  mantle was are all debated. This program takes one defensible path.
- **Chaotic after a change.** Adding an impact or changing an input alters the random events that follow, so
  differences between two histories are not all caused by that one change.
