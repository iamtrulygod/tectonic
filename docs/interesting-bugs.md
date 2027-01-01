# Interesting bugs

Bugs worth remembering, newest first: how each one showed itself, what was really wrong, and which test now guards against it.
Typos, compile errors and plain mistuning are left out. Tests live in `src/`, next to the code they check; run one with
`cargo test --release --lib -- <name>`.

## What keeps coming back

- **Something acts on last step's value, and nobody checks it again.** Lakes, strait mud, evaporation and wave shelter all ran away or leaked this way.
- **A rule per cell or per step** changes the physics when the grid or the step does. Write rules per km² and per Myr.
- **A formula used outside the range it was fitted to** turns round and pushes the wrong way (evaporation, heat loss, ground heat).
- **Whatever is not counted leaks.** Mass, water and now heat each have an account with a test, and each account found bugs nobody had seen.
- **The first explanation is often wrong.** Several bugs below had two plausible causes that were real but small. Measure before believing.
- **A right total can hide wrong places.** Rain on land averaged a perfect 0.8 m while mountains drowned and lowlands dried out. Check places too.
- **A test that has never failed proves nothing.** Put the bug back and see whether the test notices.
- **An average hides errors that cancel.** Judge by the root mean square, and keep the average only to notice a drift. The root mean square in turn rewards a bland answer, so check the contrast too.

## Ice

### Rain that lagged behind the cold
- **Seen:** a change that should only save time, one half of the year per step instead of both, made ice ages 7 °C cold instead of 3.
- **Cause:** colder air holds less vapour, and the model finds out how much by passing it from cell to cell. In the ice ages it got eight rounds for that each time, and needs some forty. So as long as the planet cooled, it snowed as if it were still warmer. That fed the ice, which cooled the planet further.
  Half as many rounds made the lag twice as long. But the version before had it too: on 120 km cells a third of America's ice was there only because of it.
- **Fix:** the vapour first shrinks by as much as the colder air holds less, and then gets its rounds. Sixteen now give what two hundred did.
- **Also found:** the heat balance of the ice ages guessed its vapour from how much colder they are. When a sun went out the average planet froze first, and by that guess the air held a million times too much. It now takes the vapour that is really there.
- **And again:** the cure went into the ice ages only. The average climate worked out its rain in the same way, eight rounds per step, and lagged as well. All tests passed. Then a planet at 15 °C with 1,500 ppm of CO₂ froze over within ten million years, because each cold step fed the next. On the map of the
  Earth 140 ppm were enough to bury the north. Both now share one function.
- **Test:** `rain_keeps_up_with_the_cold`, `the_earth_freezes_over_only_when_it_should`.
- **Lesson:** if a harmless change makes a large difference, the version before it may be wrong as well. And a bug found in one place should be looked for wherever the same thing is done.

### Ice that paid for the thirst of another continent
- **Seen:** a planet whose Sun goes out gave off 0.7% more heat than it had, some 80 steps after it had frozen. The first cure passed that test and all others of the climate. Then the replay test, which has a planet of its own, ran off to infinity.
- **Cause:** snow gives off heat as it freezes, and ice takes it up again as it melts. Only the rims of ice sheets were counted, so snow that froze there and never melted warmed a planet for nothing. The cure spread the heat of all rims over all ice. But a warm rim *could*
  melt far more than ever falls on it, and that wish was paid for by the ice of the whole planet: rims in one place heated the middle of Antarctica, whose own rims then melted more, and so on.
- **Fix:** a sheet melts only what fell on the same sheet, and takes up only the heat which that snow gave off.
- **Test:** `an_ice_sheet_melts_only_its_own_snow`, `a_planet_without_a_sun_stays_above_absolute_zero`, and the test of land and sea in sunlight, `belts_send_back_their_real_sunlight`, which now also asks that no more leaves the Earth than comes in.
- **Lesson:** what could happen and what does are two numbers. An account needs the second.

### The cap that ate the heat
- **Seen:** Greenland's ice lost hardly any water, and no ice age ever ended. (They still do not end, but that has [other reasons](ROADMAP.md#later-better-coastlines).)
- **Cause:** air above ice was held to +1 °C, because a melting surface stays at 0 °C. That is true, but it stays there *because* it draws heat out of warmer air, and that heat does the melting. With the cap the heat was simply gone.
- **Fix:** no cap over land, and the edge of the ice melts as the open land beside it is warm, as stakes in Greenland show.
- **Test:** `ice_melts_as_the_land_beside_it_is_warm`.

### The larger the cells, the larger the ice
- **Seen:** the same ice age covered twice as much on 480 km cells as on 120.
- **Cause:** a cell at the rim was treated as if ice ended on one side of it only, so a patch of one cell stood as high as the edge of a continent of ice. After that was mended it went the other way, a quarter too little on coarse cells: the warmth at the edge was taken from the middle of the next cell,
  which is far inland if cells are wide.
- **Fix:** ice thins out towards every side where it ends, and its edge lies halfway between two cells.
- **Test:** `ice_covers_as_much_on_cells_of_any_size`.

### CO₂ that only ever fell
- **Seen:** in warm spells between ice ages the air had 230 ppm of CO₂ and not 280, and no ice age ended. With a tenth more of the same effect the whole planet froze.
- **Cause:** two mistakes. Cold seas take up CO₂, and that was counted from a climate without the ice of the ice ages. Such a climate is always warmer, so the seas only took and never gave. And the whole real fall of CO₂ had been laid to the cold sea, which made one degree of cold bring just enough
  less CO₂ for another degree. Nothing held it.
- **Fix:** counted from the mean of the swings themselves, and only what cold water really takes up.
- **Test:** `ice_ages_come_with_the_orbit`.

### Half of the summer sun was missing
- **Seen:** by adding up the light of single days. An orbit with hot summers gives the far north more light at midsummer, and the model knew of only half of it.
- **Cause:** the year was a single wave. When the Earth is closest to the Sun in June, summer is not only higher but also sharper, and a plain wave has no way to show that.
- **Fix:** a second wave, twice a year.
- **Test:** `summers_answer_to_the_orbit`, `sunlight_through_the_year_adds_up`.

### Silt from every cold field
- **Seen:** no ice age could begin. Baffin Island, where the last one started, lost its snow each summer.
- **Cause:** silt that meltwater leaves darkens the ice beside it. It rose from all cold bare ground and not only from below ice, so 20 to 70 g fell on each m² of Baffin Island in a year, a thousand times what its ice holds.
- **Fix:** silt comes from meltwater, and stays near it.
- **Test:** `dust_settles_where_it_does`.

### The scatter of a whole year, used for summer
- **Seen:** snow lines 230 m too high on average and 400 m in the Arctic.
- **Cause:** days scatter around the mean, so some melt snow even where the mean is below freezing. The usual 5 °C of scatter are those of a whole year with its winter storms. In summer beside melting ice it is 2 to 3.5 °C.
- **Fix:** 2.75 °C.
- **Test:** `snow_lasts_above_its_real_heights`, at fifteen glaciers.

### A hair less than no water
- **Seen:** two of four planets crashed somewhere in their history, deep in the code for lakes. All 236 quick tests had passed.
- **Cause:** ice sheets may turn all the snow a place gets into ice. The amount went from metres to km³ and back, which rounds it, so now and then the ice took a ten-millionth more than there was. The river there got less than no water. A hollow with less than
  nothing coming in is never full, so it was treated as a lake that is still filling, though it had no ground to fill.
- **Why it hid:** the test for it allowed 0.4001 m of ice from 0.4 m of snow, to be kind to rounding errors. They were the bug.
- **Fix:** ice and rivers count the same water in the same unit, with no rounding between them.
- **Test:** `ice_gives_back_all_its_snow` and `ice_ages_come_with_the_orbit`, now without any room to spare. Whole histories found it, so they stay part of every larger change.

### Ice that never made up its mind
- **Seen:** by timing. Working out today's ice took a quarter more time per step, far too much for some hundred cells.
- **Cause:** ice behind the rim stands higher with the rim than without. So some rims melted back, were covered again by the ice behind, melted back again and so on. A limit of 60 rounds put an end to it, every single time.
- **Fix:** a rim that has gone once and come back stays. The ice is the same to within 1%, after 3 to 8 rounds.
- **Lesson:** a loop with a limit should tell when it runs into it.

## The finer finish

### The finer the cells, the smoother the coast
- **Seen:** by the user, on planets of 60 km cells finished on 30 km ones: long smooth shores, ribbons of constant width and square corners, "even less natural than the ones you normally do".
- **Cause:** a real coast bends at every scale. Plates carry their loads too evenly for narrow bends to form in the model, so the map draws them from noise. It drew bends of about one cell and less, on any grid.
  With cells half as wide the widest drawn bends were half as wide too, and nothing at all bent between them and the shapes of the plates.
- **Fix:** ground now lies a little off from where the grid has it, by the same bends from 600 km down on every grid. Each column keeps its displacement for good and carries it along with its plate, so coasts hold still in a replay.
- **Test:** `a_finer_grid_adds_narrow_bends_and_keeps_the_wide_ones`, `ground_keeps_its_place_when_plates_weld`

### Coasts with a kerb
- **Seen:** while looking for the cause of the above. Beside every trench ran a smooth, steep rim, and island arcs were ribbons of one width.
- **Cause:** magma came up thickest in the trench itself and thinned out from there, equally along its whole length. Real volcanoes stand some 170 km behind it, in groups.
- **Fix:** they do so here too. As much rock comes up as before.
- **Test:** `volcanoes_stand_behind_the_trench_in_groups`

### Three quarters of all rock vanished, and the books put it back
- **Seen:** by the first run of a new test. Halving the cells left 4.8 of 19.3 billion Gt of continental rock.
- **Cause:** the rock was weighed just after the new grid was in place. Old columns were counted with the areas of cells a quarter the size, and that sum became the goal.
- **Why it hid:** a second test ran the same planet on for 15 million years, compared six averages with an unrefined copy, and passed. The accounts that mend rounding errors had quietly doubled the rock twice in the next two steps.
- **Fix:** weigh first. The second test now also asks how much the books had to mend.
- **Test:** `a_finer_grid_keeps_the_planet`, `a_planet_lives_on_after_the_grid_is_halved`
- **Lesson:** whatever repairs small errors in silence will repair large ones in silence too.

## Heat

### The planet that froze to absolute zero in two steps
- **Seen:** while testing the new currents: one planet in four went from 23 °C to 1.5 million degrees and then to −272 °C, 226 million years before the present.
- **Cause:** the routine that solves for the flow of heat and water starts from the last answer and improves it round by round. Now and then the method breaks down and runs off to huge numbers, and what it had after 200 rounds
  was used, whatever it was. It had driven 158,000 million m³/s of water through an ocean, a thousand times all real currents together.
- **Fix:** it keeps the best answer so far, starts afresh in another direction when it gets lost, and never hands back anything worse than what it was given. Over 19,900 solutions on four planets, five now miss their target, by a factor of two at most.
- **Test:** `the_solver_never_makes_things_worse`. Its first version passed with the bug put back, so systems were searched for on which the old way fails: 7 of 240.
- **Lesson:** double precision was expected to cure the misses, and did not. It turned out *faster*, though: in single precision some numbers shrank so far that the processor took several times as long over each.

### Every planet began as a snowball
- **Seen:** by chance, in the first lines of a history whose last 250 million years looked fine: −29 °C and 100% ice, for the first 400 million years.
- **Cause:** a planet started with 60,000 ppm of CO₂ whatever its age. Four billion years ago the Sun was 26% fainter, and by the model's own balance that takes some 500,000. It had always been close to freezing over; clouds that sent back 0.6% more sunlight tipped it.
- **Fix:** a planet starts with the CO₂ that makes up for its fainter Sun. Half or twice as much makes 0.5 °C of difference after 70 million years.
- **Test:** `young_planets_have_open_seas`
- **Lesson:** the tests looked at the end of each history and none at its beginning. One test had even come to rely on the cold start for its glaciers.

### Antarctica bathed in warm water
- **Seen:** the first overturning current made the Antarctic coast 10–20 °C too warm.
- **Cause:** warm water flowed straight to the pole across the Southern Ocean. A slope of the sea's surface can only push water towards a pole along a coast, and at those latitudes there is none.
- **Fix:** no overturning across latitudes where the sea goes all the way round.
- **Test:** `an_open_ring_of_sea_cuts_off_the_pole`

### A desert that heated itself
- **Seen:** the four-billion-year test failed on one bound of 33: some place had been 11.9 °C off its surroundings, where 9 is the limit. The climate had just become drier.
- **Cause:** dry ground is warmer because it spends no heat on evaporation. That saving was worked out from how much water air *this warm* could take up, so warmth raised the
  saving and the saving raised the warmth. A dry supercontinent on the equator reached 43 °C as a yearly mean and claimed 157 W/m² where the sun left 85.
- **Fix:** what wet land would have spent is now worked out at the temperature of the air, not at that of ground the drought has heated. It also cannot be more than the sun brings.
- **Tests:** `ground_warmed_by_drought_saves_no_more_heat_for_it`, `dry_ground_saves_no_more_heat_than_the_sun_brings`
- **Lesson:** the first fix was only the limit set by the sun. The long test then failed by 0.09 °C, and nudging its limit was tempting. Working out how warm dry ground could get at most
  gave 14 °C: the loop was still there. Without it the most is 7.6.

### The mantle was warmed by a core that never cooled
- **Seen:** nothing looked wrong. Someone asked where the heat goes.
- **Cause:** the core's heat came from a formula of time, so it came from nowhere. The heat that melt carried up left the mantle but never reached the surface: ~50 TW at 3.75 billion years ago, half of all heat loss. The core's own warmth was also counted as the mantle's.
- **Fix:** the core is a store of its own that cools as it gives heat. Start + radioactivity + impacts − loss is one account.
- **Test:** `inner_heat_is_what_it_was_plus_what_came_less_what_left`

### Evaporation took heat and rain never gave it back
- **Seen:** the same question.
- **Cause:** temperature was worked out by latitude, with local corrections on top. Drying ground warmed a place and evaporation cooled it, but the heat in the vapour was dropped, and a cold place did not cool its neighbours beyond a fixed distance.
- **Fix:** one balance for the whole map: each place's sunlight, heat to space, and trade with its neighbours through storms, winds and vapour. Against 41 real places the typical error of the summer–winter swing fell from 4.8 to 3.0 °C.
- **Tests:** `heat_that_leaves_one_place_arrives_in_another`, `a_settled_planet_gives_to_space_what_it_gets`, `rain_brings_the_heat_that_evaporation_took`, `real_places_have_about_their_real_climates`

### A planet without a sun was reported at 60 K when it should have been 48 K
- **Seen:** while testing the balance above: more heat left than came in, for good.
- **Cause:** two. The solver stops when each cell is nearly right, but a nearly frozen planet as a whole can then still be 15 K off. And the vapour in the air was drawn as a straight line in temperature, which goes below nothing after 100 °C of cooling and then carries heat backwards.
- **Fix:** the planet's mean closes its own account every round, and vapour follows its real curve.
- **Test:** `a_settled_planet_gives_to_space_what_it_gets`

### −106,000 °C
- **Seen:** one cell, in one of many test planets.
- **Cause:** the formula for heat that the ground radiates was made for today's climates. In hot, damp air it turns negative, so the ground heated itself. A new coast also kept the sea's evaporation for a step, and lakes could evaporate without limit (next entry); that cooled the cell far past absolute zero.
- **Fix:** ground always loses some heat; land evaporates no more than the air takes up. The first fix only capped the cooling and left the real cause, the lakes, in place until it crashed the program.
- **Tests:** `heat_leaves_the_ground_in_any_climate`, `land_never_evaporates_more_than_the_air_takes_up`

### Colder than absolute zero
- **Seen:** asked for: "temperature can only approach absolute zero, never go below it".
- **Cause:** heat loss was a straight line in temperature, which is good near 15 °C but still positive at 0 K.
- **Fix:** below about −30 °C it follows the fourth power of temperature. The limit now follows from the law instead of a clamp.
- **Tests:** `heat_loss_ends_at_absolute_zero`, `a_place_drained_of_heat_nears_absolute_zero_but_never_gets_there`, `a_planet_without_a_sun_stays_above_absolute_zero`

### Rocks too slow for the real Earth
- **Seen:** every planet ended with 400–760 ppm of CO₂, where it was 280 before industry.
- **Cause:** the speed of weathering had been set without checking it on the Earth. On a map of the real one, at 280 ppm, rocks and seafloor took up only 0.8 of what volcanoes give off. By this rule the Earth itself would hold about 480 ppm.
- **Test:** `earths_rocks_take_up_what_its_volcanoes_give_off`
- **Lesson:** seafloor that formed too fast was the first suspect, because it means more volcanoes. It was a real fault, but mending it left CO₂ where it was. Try a rule on the real Earth before looking for the fault in the model's planets.
- **Lesson:** the first repair overshot to 219 ppm. On the test map ground wore away by height alone. But rock weathers fastest where wear and water meet, and on real ground they do meet. A map that keeps them apart takes up a fifth too little.

## Water

### What suited warmth watered every desert
- **Seen:** real deserts got three times their rain, and only 6% of the land was as dry as 20% really is.
- **Cause:** the air was mixed a little everywhere, storms or not. For warmth that was right, since the overturning of the tropical air carries it outwards at height. But vapour hangs low, where that same overturning blows
  the other way. Two more errors hid behind it. Rain grew with the cube of the vapour, which rained out far too much in damp air. And storms felt the contrast of single coasts.
- **Fix:** only storms mix vapour, and they feel contrasts as wide as themselves. Rain follows the form used by a published model, fitted to measurements. All three were needed: with the first alone 11% of the land was dry, with all of them 14%, and the planet kept its warmth.
- **On the way:** vapour that is mixed less and storms that feel less also carry less heat to the poles. Ice spread and the planet cooled by 0.8 °C. `present_day_and_snowball_states` noticed, and the storms' reach was fitted again.
- **Test:** `rain_falls_about_where_it_really_does` now also checks how much land is dry; `dry_air_keeps_its_vapour_and_damp_air_does_not`, `storms_feel_only_wide_contrasts`
- **Lesson:** in dry land nearly all rain evaporates and falls again, so a small leak of vapour makes several times as much rain. Look at what comes in, not at how it falls.

### The same vapour travelled by two rules
- **Seen:** the timing of the change above. A step took 10% longer, and the solver for warmth needed 175 rounds a step instead of 73 and at times gave up.
- **Cause:** the water cycle takes vapour from the cell the wind comes from. The heat that this vapour holds was taken from both sides of an edge alike. That is only sound where mixing outweighs the wind over one cell.
  The even mixing had always seen to that. Without it, in the calm of the tropics, a damp place cooled its neighbours upwind.
- **Fix:** heat in vapour travels exactly as the vapour does. The solver needs 84 rounds, and deserts came out drier still: 16% of the land instead of 14%.
- **Test:** `vapour_brings_heat_only_from_upwind`
- **Lesson:** a term that was put in for one reason may hold up something else. Measure the time as well as the scores: a solver that suddenly works harder is telling you something.

### A copy of a formula with one power too many
- **Seen:** a script that fed our rain law with measured vapour said that the law was right for deserts and gave the Amazon 6.1 m a year. Both were wrong.
- **Cause:** the script had its own copy of the formula, and in it rain grew with the fourth power of the vapour instead of the third.
- **Fix:** the copy was fed with the model's own vapour and compared with the model's own rain, and then corrected. The law gave deserts twice their rain and the Amazon 5.1 m.
- **Lesson:** before a copy of a formula judges the original, it must reproduce it.

### The deserts went, and every test approved
- **Seen:** the results of two versions side by side: 24% of the land was dry before, 3% after, while every score of the rain had improved.
- **Cause:** the scores were the error and the likeness of the pattern. Where the model puts rain in some wrong places, the smallest error belongs to rain that varies *less* than it should, so each constant fitted to
  the error flattened the rain a little more. The law of how rain grows with humidity had been fitted place by place, where errors in the measured humidity also make a law too flat.
- **Fix:** the law is read off the average rain of places that are equally moist, and the tests also score contrast and whether the driest land is in the right place. That showed that the old deserts had not been
  right either: only 42% of the land they covered is really dry.
- **Test:** `rain_falls_about_where_it_really_does`

### The monsoon went out with the bath water
- **Seen:** the Sahel got its rain spread over both halves of the year, 1.06 and 0.36 m instead of 1.45 and 0.11.
- **Cause:** the fix for the westerlies below took away the rule that let the trades meet over heated land. That rule was wrong on every ocean, but it was also what made the monsoon.
- **Fix:** not a third rule, but one balance of pressure, friction and spin, driven by the temperature map. Monsoons follow from it, over warm land only, without a word about land.
- **Test:** `summer_monsoon_blows_onto_a_warm_continent`, `warm_equator_draws_wind_in_from_both_sides`

### A solver that stopped at half the answer
- **Seen:** the test against an exact solution: the wind was half as strong as it should be.
- **Cause:** the solver stops once no cell is out of balance by more than a set amount. A broad pattern of pressure can be far off while each cell is almost in balance with its neighbours. The first round of tuning ran on
  such half-solved winds and had to be done again.
- **Fix:** a hundred times finer limit, for one millisecond a step.
- **Test:** `balance_of_forces_matches_an_exact_solution`

### Rain that ran away onto a few spots
- **Seen:** when rain was made to draw in moist air, some places got ever more of it and everything around dried out.
- **Cause:** rain warms the air, which draws in wind, which brings more vapour and more rain, with nothing to stop it. In the real air the rising column also carries heat away again at height, and only what is left over drives the wind.
- **Fix:** that rule was dropped. Rain now follows from the winds and does not drive them.

### Westerlies on the equator
- **Seen:** comparing the model's winds with measured ones: at the equator it blew from the west.
- **Cause:** trades that cross the equator into the summer half were turned all the way round. That makes the monsoon of the Indian Ocean, but the rule did it on every ocean, where the real wind keeps blowing from the east.
- **Fix:** trades keep at least half of their easterly slant. The Congo and the Amazon gained the most rain from it. India lost some: its monsoon was right for a wrong reason.
- **Test:** `winds_blow_the_right_way`

### Blocking the Andes dried the Amazon
- **Seen:** real mountains turn low winds aside, so a rule for that should have helped. Rain in the Amazon fell from 1.46 to 0.96 m a year.
- **Cause:** the rule stopped the wind at the mountains, but nothing sent it round them, so it took moisture away and gave none back.
- **Fix:** left out. A true cause, added alone, can make a model worse.
- **Test:** `real_places_have_about_their_real_climates`, `rain_falls_about_where_it_really_does`

### Better humidity, wrong clouds
- **Seen:** new rain rules brought the air's humidity close to measurements, and the tropics became 5 °C too hot.
- **Cause:** the rule for clouds had been fitted to the old, too humid air. Drier air meant clear skies.
- **Fix:** clouds were fitted to measured humidity and measured cloud. Two errors had hidden each other.
- **Test:** `real_places_have_about_their_real_climates`

### Lakes that stood above the water beside them
- **Seen:** at the end of finished histories, one to three rivers still climbed 12–15 m. Checking every step instead of the last showed climbs in 5–9% of all steps.
- **Cause:** which way water runs and how high lakes stand were worked out in turns until nothing changed. That often never happened. A growing lake left out the small lakes on its own floor and rose instead, up to 1.7 km above water right beside it. Two lakes could take turns: one overflowed into the other, which overflowed back. And a higher lake turns rivers away, gets less water, sinks, and draws them back, so one swung between 301 and 629 km³ a year. When the rounds ran out, whatever stood there was used.
- **Fix:** no turns at all. The ground alone decides which way water runs. Hollows nest in larger hollows, and water runs from the divides down, fills them, spills and joins them, and is never taken back. The 120 km grid also became 3 to 6 times faster at this.
- **Tests:** `no_lake_stands_above_what_lies_beside_it`, `rivers_do_not_climb_into_lakes_that_have_grown`, `every_lake_is_as_large_as_its_water_allows`, `rivers_never_climb` (now at every step)
- **Lesson:** three repairs of the repeated rounds each removed one way to fail and left another. Someone asked whether the steps were in the ideal order and suggested going from the highest lake to the lowest. A second opinion that started from what the result must satisfy, not from the code, came to the same answer.

### A repair that made rivers climb 1.3 km, and a test that approved
- **Seen:** the first fix for the entry above passed its new test, and the climbs in a real history got worse.
- **Cause:** it lifted closed lakes in canyons to the height of the ground around the canyon. The test compared the heights the code worked with, not those the map shows.
- **Fix:** the test now measures the water's surface as the map draws it.
- **Test:** `rivers_do_not_climb_into_lakes_that_have_grown`

### A mountain that drank the lowlands dry
- **Seen:** in a picture taken to show off a new layer: a peak at −21 °C with 13 m of snow a year. All tests passed, and water balanced to the last drop.
- **Cause:** storms mix the air of neighbouring cells, and the model mixed whole columns. A mountain was handed the vapour above the lowland beside it, even what hung kilometres
  below its top. Its cold air could hold none of it, so all of it fell. Rain grew with height, up to 10 m a year at 2–3 km on one planet.
- **Fix:** the higher the step, the less vapour gets up it, and both cells agree on how much passes. On a map of today's Earth, Tibet went from 1.96 to 0.41 m a year (really 0.4), the
  Andes from 3.0 to 1.1 (1.1), and Delhi at their foot from 4.0 to 0.6 (0.8).
- **Test:** `highlands_do_not_drain_the_air_of_the_lowlands`
- **Lesson:** a balanced budget says nothing about whether things end up in the right place. Rain on land as a whole was a perfect 0.8 m, because mountains that were too wet hid
  lowlands that were too dry.

### A dry basin that filled with sea every other step
- **Seen:** right after lakes were rebuilt, all tests passed, but on one planet of six a quarter of all lake area lasted a single step.
- **Cause:** a wide basin with its floor up to 900 m below the sea, and a river valley through its rim. When the valley's floor lay just below sea level, the new code let the sea run through and fill the basin. The flooded valley silted up, the basin was dry again, and the river cut the valley anew.
- **Fix:** the sea backs up into valleys but does not run through them into basins. Whether ground below sea level is sea is decided in one place only.
- **Test:** `a_valley_does_not_let_the_sea_into_a_dry_basin`
- **Lesson:** the first suspicion was the number of passes, which changed from step to step. Running the old code and four variants on the very same terrain ruled that out in minutes.

### A gorge that never reached the lake
- **Seen:** right after lakes were rebuilt, a hollow 60 m deep did not drain through a 100 m gorge.
- **Cause:** the gorge cut only the rim. The lake's floor just behind it became the next rim. The old repeated rounds had hidden this by cutting one cell further each time.
- **Fix:** the gorge cuts back through the lake's floor as the lake falls.
- **Test:** `overflowing_lakes_cut_a_way_out`

### A lake that evaporated 750 trillion metres a year
- **Seen:** the program crashed at −1011 Myr, on the 120 km grid only, with one planet only.
- **Cause:** a lake without an outlet was sized for the water that reached it when it was found. Closing one lake can send more water to the next, which was not looked at again and evaporated whatever arrived, however small it was. The vapour fell as rain on the same land, came back as a larger river, and so on to infinity.
- **Fix:** first, every closed lake was compared again with the water that arrives. The old rule evaporated up to 48 times what the air takes up. Since lakes fill and spill in one pass (see above), it cannot happen at all.
- **Test:** `lakes_never_evaporate_more_than_the_air_takes_up`
- **Lesson:** suspicion fell first on the sand, the air and the grid's twelve pentagons. Copying the planet from just before the crash and printing every step found it.

### Rivers ran uphill
- **Seen:** one stretch in twenty climbed, some by over a kilometre.
- **Cause:** rivers in closed basins ran on across the lake to a rim its water never reached.
- **Tests:** `rivers_never_climb`, `rivers_run_downhill_and_may_start_and_end_in_lakes`

### A fifth of the water on continents stood in pockets no ocean could reach
- **Cause:** everything below sea level counted as sea, like Death Valley.
- **Test:** `hollows_the_ocean_cannot_reach_are_land`

### Every dent in a plain was a lake for good
- **Cause:** overflowing lakes never cut an outlet. A tenth of all continents lay under them.
- **Test:** `overflowing_lakes_cut_a_way_out`

### Polar continents without ice
- **Cause:** the cold wind off the poles carried away all the vapour that storms had brought, leaving 2 cm of snow a year. In reality that wind is shallow and other air returns above it. Suspicion fell first on the rain formula.
- **Test:** `storms_bring_snow_to_the_poles`

### The monsoon blew twice
- **Cause:** hot land both shifted the wind belts and pulled air by itself. These are two descriptions of one wind.
- **Test:** `summer_monsoon_blows_onto_a_warm_continent`

### Westerlies over the Sahara
- **Cause:** the wind belts sat 15 degrees off.
- **Test:** `winds_blow_the_right_way`

### Ice on anything below −4 °C
- **Seen:** ice sheets locked away a tenth of the ocean.
- **Cause:** ice followed the yearly mean. Siberia is colder than that and has no ice sheet, because its summers melt the snow. Snow on ice also ran straight to the sea as if it were rain.
- **Tests:** `ice_needs_cold_summers_and_snow`, `glaciers_give_back_their_snow`

### Triangles in the vegetation
- **Seen:** by the user, on the vegetation map of a planet with 30 km cells.
- **Cause:** winds are worked out on 480 km cells and were read off in straight lines between three of them. Rain follows how fast winds run together, and that is the slope of the winds: the same all over a
  triangle, with a jump at each edge. The finer the cells, the sharper the triangles came out.
- **Fix:** each fine cell takes a smooth mean of the twelve coarse cells around it. Jumps between neighbours are less than half as large.
- **Test:** `the_triangles_of_the_coarse_grid_do_not_show`

### Two dotted lines along the equator
- **Seen:** on the same map, a row of dots 6 degrees north of the equator and another 6 degrees south.
- **Cause:** the wind towards the equator halved from one side of that latitude to the other, where a line meant to weaken it smoothly had its limits in the wrong place. Rain fell where the air piled up.
- **Fix:** it now weakens evenly from 5 degrees to nothing at the equator. The seasons, which changed sign at the equator in one step, now fade through it as the simulated yearly cycle does.
- **Test:** `winds_do_not_jump_from_one_latitude_to_the_next`

## Rock and mud

### The sliver that had to pay for a rift
- **Seen:** the test that no rock is made or lost failed after a change that only concerned ice. One planet in twelve lost a hundred thousand times its usual rounding error, all in a single step.
- **Cause:** where a continent tears, the gap is floored with crust from the cells around it, and each gave the same thickness. One of them was a scrap of plate, five cells of sea floor with hardly any continental crust. It was asked for a kilometre, no cell of its plate could help out, and the books spread the debt over all continents.
  The ice had nothing to do with it. It only changed the planet's course, so that such a scrap lay beside a rift.
- **Fix:** each side gives in proportion to the crust it has.
- **Test:** `rifting_neither_makes_nor_loses_crust` now has a side with 50 m of crust. By the old rule it is asked for 1.1 km.
- **Lesson:** a failure after a change need not come from it. Asking who could not pay found the place at once.

### Mountains that got sharper on finer grids
- **Seen:** on the 120 km grid, valleys more than a kilometre deep covered 29% of the land, against 20–24% on the 240 km grid.
- **Cause:** a stiff plate spreads the weight of a mountain over its surroundings. The rule did that between neighbouring cells, once per step, and its limit was set per cell. With cells half as wide, less than half of the spreading was left.
- **Fix:** the same spreading in km² on every grid, in as many rounds as that takes.
- **Test:** `plates_bend_over_the_same_distance_on_any_grid`

### Waves that counted every bay
- **Seen:** the 120 km grid wore its land down at 94 m per million years, the 240 km grid at 60–65. Earth does about 50.
- **Cause:** waves got their full force on every km of shore that the grid shows, and finer grids show more. A coast is a fractal: with cells half as wide the same planet had 1.5 times as much shore and lost 1.7 times as much to waves.
- **Fix:** no grid is right, since real shores have bends down to a few metres. Every grid now looks at the open sea from the same 240 km away, and the shore hidden below that follows Mandelbrot's law with the raggedness of Britain's west coast.
- **Test:** `waves_take_as_much_from_a_ragged_coast_on_any_grid`. Its first version used a coast so smooth that the old rule would have passed too.
- **Lesson:** the coarse grid had been taken for the truth because the constants were tuned on it. And planets started late to save time had only 2% land, so the first measurements were of islands.

### Canyon floors a kilometre below the sea
- **Seen:** a list of the deepest canyons in a finished history. One river ran 0.95 km below the sea it flowed into.
- **Cause:** when a high plateau sinks, its canyon keeps its depth. Rivers can lower their beds but only mud raises them, and little arrived. Only valleys wholly under the sea silted up.
- **Fix:** the part of a valley that lies below the river's mouth is drowned, and silts up like any other drowned valley.
- **Test:** `canyons_in_sinking_land_do_not_stay_below_the_sea` (1.4 km below the sea with the old rule)

### Mud was teleported to the deep sea, and continents shrank
- **Seen:** planets on the fine grid lost a quarter to a third of their continents.
- **Cause:** mud that met a full hollow on a shelf was spread over the deep sea instead of spilling over the rim, and from there it sinks into trenches. Fine grids have more hollows.
- **Fix:** mud is routed from basin to basin, through straits, to the edge of the shelf.
- **Tests:** `mud_settles_in_the_same_places_on_any_grid`, `mud_leaves_a_full_basin_through_its_strait`, `full_history_on_the_fine_grid_ends_near_earth`
- **Lesson:** only the coarse grid had been checked, while the app starts with the fine one. Pictures labelled "120 km" were really 240 km as well: a script read its options in the wrong order and ignored them.

### Mud vanished where two seas touch
- **Cause:** where straits of two separate seas touched, mud crossed into a cell that had already been dealt with. The first suspect was the depth of the strait.
- **Test:** `no_mud_is_lost_among_islands_and_straits`

### Rock from nowhere, rock to nowhere
- **Seen:** thin crust stood 0.3 km above the sea, buried in mud without end.
- **Cause:** seven leaks at once. Buried sediment vanished, rifts got crust and sediment from nothing, holes between plates were patched with a copy of the crust next to them, trench mud was counted twice, continents hidden under others were lost when plates merged, rivers carried rock nobody had eroded, and plankton rained out of nothing.
- **Fix:** one ledger for rock, which every process must balance to about one part in 100 million per step.
- **Tests:** `no_rock_is_made_or_lost`, `rifting_neither_makes_nor_loses_crust`, `patches_and_plate_edges_conserve_rock`, `neighbours_settle_what_a_column_cannot`

### Erosion that fed itself
- **Seen:** rivers delivered 70 times what the land's uplift supplied.
- **Cause:** laying mud down raised the river bed three times as much as taking the same mass had lowered it.
- **Test:** `slopes_reach_the_theoretical_steady_state`, against a published solution.

### Deep-sea mud in dry hollows
- **Cause:** any place a kilometre below sea level got deep-sea mud, even on dry land. The rock ledger caught it.
- **Test:** `deep_sea_mud_stays_in_the_sea`

### A dry canyon filled itself
- **Cause:** a canyon whose river dried up closed at once, with mud that did not exist.
- **Test:** `a_dry_canyon_fills_only_with_the_mud_there_is`

### Coasts that flipped between two worlds
- **Seen:** the drowned share of the continents jumped between 5% and 40% for a tiny change in wave strength.
- **Cause:** a coast without a shelf felt every wave and wore away, which left it still more open; one with a shelf felt none.
- **Test:** `wide_shelves_shelter_the_coast`

## Plates and impacts

### Whole continents jumped up 800 m
- **Seen:** in the replay, a plate would rise all at once and then erode.
- **Cause:** three. Moving a plate onto another's grid lost rock at its rim, and the whole plate was scaled up by some 15% to make up for it. A continent hidden under another weighed nothing until the two merged, and then lifted the ground by up to 4 km. A plume thinned a plate by a fixed amount per step.
- **Tests:** `welding_does_not_lift_a_whole_continent`, `hidden_continents_lift_the_ground_before_they_are_welded`, `a_plume_thins_the_plate_as_much_whatever_the_step`
- **Lesson:** the first two explanations (less water on top, buried crust) were each true and together too small.

### Craters that were mountains
- **Seen:** strikes left domes up to 3 km high.
- **Cause:** a strike thinned the plate far more than it could melt, and thin plates float higher. On the sea floor no hole was dug at all. Holes near the size of a cell lost up to half their volume.
- **Tests:** `craters_are_hollows_on_land_and_seafloor`, `every_grid_digs_the_same_hole_and_loses_no_rock`

### The planet that stopped
- **Seen:** plates froze into a single motionless lid in every run.
- **Cause:** a plate could only break if the push on it was stronger than any push the model allowed.
- **Test:** `young_planet_keeps_its_plates_moving`

### Coasts that sank on their own
- **Seen:** seafloor formed 40% faster than on Earth, though plates moved at the right speed. There were twice as many plates as there should be for their size, and each had its own ridges.
- **Cause:** quiet coasts turned into trenches 18 times in 100 million years, and each new trench cut a plate in two. The rule was tuned so that a coast lasts 180 million years, as they do on Earth. But on Earth nearly all of them end by drifting into a trench that is already there. None has sunk of its own accord in the last 66 million years.
- **Tests:** `quiet_coasts_seldom_sink_unless_a_trench_runs_on_along_them`, `continents_that_still_collide_slowly_stay_two_plates`, `all_plates_that_have_stopped_weld_at_once`
- **Lesson:** two limits hid the cause. Only one pair of plates could weld every 5 million years, and there could be no more than 40 plates. A number that sits just under a limit in the program is set by the limit.
- **Lesson:** the first fix made the right numbers for the wrong reason. Welding every stalled pair at once brought seafloor and plate sizes close to Earth's, but a second rule welded continents that were still closing at up to 9 mm a year. That is as fast as Africa and Eurasia. Collisions ended early, continents stayed thin, and up to 63% of them flooded. Only full histories showed it.

### A supercontinent that lasted 2.2 billion years
- **Cause:** thin land bridges joined scattered continents into "one".
- **Test:** `narrow_necks_do_not_join_continents`

### Island arcs hid drowned continents
- **Cause:** the drowned share was worked out as continent minus land, so every volcanic island cancelled some drowned continent.
- **Test:** `island_arcs_do_not_hide_flooded_continents`

## Sand

### Sand that was cut off, and mud everywhere that paid for it
- **Seen:** a test for lost sand failed by 1.75% on one planet, 1,000 km³ in one step, after changes that had nothing to do with sand.
- **Cause:** three faults in a row. Ground gave up sand with the share it has on the map but booked it with its own share. Ground that was given more sand than it has room for lost the rest. And to make the total right again, all sand on the planet was
  scaled up by a little, which ground that was all sand already could not take, so that part was lost for good.
- **Fix:** each column books exactly the sand it was given, and passes what does not fit to its neighbours. The correction over the whole planet fell from 8,000–22,000 km³ a step to nothing.
- **Tests:** `sand_is_only_moved_and_the_deep_sea_gets_little` (now five times stricter), `sand_that_does_not_fit_stays_nearby`
- **Lesson:** the first repair spread the correction over all muddy ground, which conserved every tonne and passed the test. Someone asked whether that was the best fix. It was not: sand from one coast would have turned up on the other side of the planet.
  A right total can hide wrong places here too.

### Rivers that dug up the sea floor
- **Seen:** nobody saw it. Someone asked why a river takes sand and mud by the map's label when the ground it digs in has another mix, and then whether a
  repair that balanced the books was also realistic.
- **Cause:** the map splits what a cell loses among the columns around it by how near they are. Near a coast some of them are under the sea, and some have no sediment. So 1–3% of
  what rivers dug up came from the sea floor, and ground without sediment lost rock instead, another 2–3%, for mud that a river had taken.
- **Wrong turn 1:** taking the same percentage of each column's sediment made every sum come out right and passed every test of sand and rock. But the thickest sediment lies under
  the sea, so 7–10% then came from there.
- **Wrong turn 2:** the right rule went in together with two others: sand that rots, and sediment that stays on its side of the coast. Planets came out as before, so those two
  were taken out again as useless. The planets then had a quarter more sand. The rot had been making up for it.
- **Wrong turn 3:** land also seemed to come and go more often within a single step, 0.8% of the planet instead of 0.5% on four planets each. But that number follows how much land a
  planet has (correlation −0.8 over 28 planets), and four planets differ by chance. Twelve planets, each copied and
  taken on for 300 million years under both rules, showed no difference on the map once the coasts had settled.
- **Fix:** the river asks for a volume, and all dry ground in the cell is lowered by the same depth to supply it. Both other rules are back.
- **Tests:** `rivers_dig_dry_ground_and_only_what_is_there`, `whoever_runs_out_leaves_the_rest_to_the_others`, `sand_is_only_moved_and_the_deep_sea_gets_little`
- **Lesson:** a rule can conserve everything and still describe a world that does not exist. And "no difference" for three changes together does not mean that each makes none:
  they can cancel. Switch them on and off one at a time, on copies of the same planet where that is possible. The quick tests saw none of this.

### A target that nobody had measured
- **Seen:** planets seemed to hold half as much sand again as the Earth: 19–20% of all sediment instead of 13%.
- **Cause:** the page that the notes gave as their source has no such number. An encyclopedia has it, as the result of a calculation. Geologists put sandstone at about 25%.
- **Fix:** the notes give both figures and where they come from.
- **Lesson:** open the source before mending the model.

## Pictures and replay

### Lakes pulsed four times a second
- **Cause:** between two stored moments every neighbour of a lake held a little of its water, so lakes swelled to 2.4 times their size and shrank again.
- **Tests:** `lakes_keep_their_size_between_stored_moments`, `the_map_shows_water_that_lasts`

### Island arcs that came and went
- **Cause:** the front of a plate riding over another was cut off until halfway to the next stored moment.
- **Test:** `an_arc_stays_whole_as_it_rides_over_the_ocean_floor`

### Ponds and islands that only existed in the picture
- **Cause:** decorative relief of 150 m on plains lower than that, and steep slopes drawn on past the next cell.
- **Tests:** `decoration_does_not_turn_land_into_water`, `slopes_do_not_turn_land_into_water`

### Maps mirrored against clicks
- **Cause:** the shader and the click handler disagreed on where longitude starts.
- **Test:** `shader_draws_each_place_where_clicks_land`

### An asteroid that was forgotten
- **Seen:** while writing the files for saved planets. An asteroid dropped just before a full state was kept never struck once history was taken up again from there.
- **Cause:** what falls in one step strikes in the next, and the state was copied in between without what was on its way.
- **Test:** `going_back_keeps_earlier_asteroids`

### The play button was an empty box
- **Cause:** the font has no such symbol. The test existed and failed, but only the library's tests were being run.
- **Test:** `every_symbol_in_the_interface_has_a_glyph`

## The planet in detail

### One tree stood for a desert
- **Seen:** by the user: "we don't seem to generate as many deserts as actual earth", on fantasy maps full of forest. The planet itself had them: on 12% of its land hardly anything grew, about [as much as on Earth](https://mdpi.com/2072-4292/16/17/3317).
- **Cause:** symbols keep a fixed distance from others of their kind, so that they never crowd each other. A few trees along the rivers of a desert had no other trees near, so they were spaced over all of it.
  Single peaks filled continents with mountains the same way.
- **Fix:** at each scale a symbol only stands where its kind covers enough of the land around it. Mountains now stand where the ground really is steep: 17% of the land on the planet measured, against 12 to 22% on Earth
  depending on [the definition](https://www.gmba.unibe.ch/services/tools/mountain_definition).
- **Test:** `rare_things_do_not_stand_for_the_land_around_them`
- **Lesson:** when a picture looks wrong, first ask whether it shows what the model has.

### Bays that shrank to dots up close
- **Seen:** zoomed in, a bay or island one pixel wide in the picture of the whole planet became a small round dot.
- **Cause:** the closer look read the distance to the shore between pixels. That distance is close to zero in anything one pixel wide, on both sides, so its bays all but vanished.
- **Fix:** which side of the shore a place is on comes from land and water themselves, smoothed. The distance only says how far.
- **Test:** `a_closer_look_adds_detail_to_the_same_land`

### Straight parallel rivers on a plain
- **Seen:** patches of rivers all running straight and side by side, like ruled lines.
- **Cause:** on an even slope or a flat plain every way down is as good as the next, and ties always went to the same neighbour.
- **Fix:** each step costs the water some metres more or less, at random, which breaks the ties. Heights stay as they were. The first try only helped on slopes: across flat ground the search counts steps, so those had to differ too.
- **Test:** `rivers_wind_and_join_on_even_slopes`: 0.98 of an even slope drained the same way, now 0.48, and 0.30 of a flat plain.

### Test pictures that followed the mouse
- **Seen:** a series of test pictures zoomed in on the wrong place.
- **Cause:** the test window opened under the user's mouse and listened to it.
- **Fix:** windows that follow a script ignore the mouse and the keyboard, and open without coming to the front.

### Volcanoes that never showed
- **Seen:** by the user, who asked for volcanoes to have a symbol of their own. They had one.
- **Cause:** it needed more lava than nearly any cell ever has.
- **Test:** `full_history_ends_near_earth`, by the share of land where the maps show volcanoes

### A mountain and a volcano that took turns
- **Seen:** two runs of the same program over the same planet gave the same mountains, trees and ships, but not in the same order. Between 2 and 110 of them had changed places.
- **Cause:** a volcano and a summit can stand on the same spot, and then neither comes before the other. What broke the tie was the order of a hash map, which Rust shuffles anew each time a program starts. So now the volcano was drawn in front, now the mountain.
- **Fix:** the kinds of symbols are kept in a sorted map.
- **Test:** none of its own, since on the small planets of the tests no two stand on one spot. It showed when a faster way to find room for symbols was compared with the old one on a whole planet.
- **Lesson:** the old way did not even agree with itself. Before blaming the new program for a difference, run the old one twice.

### An ocean in camouflage
- **Seen:** the open sea of the fantasy map was covered in patches of brown.
- **Cause:** thin lines follow the shore, one of them at a certain distance. Distances were only worked out up to 700 km, so all water farther out was "at" 700 km, and where the map was small enough the fourth line fell on it.
- **Fix:** the lines fade out before the distance ends.
- **Test:** `no_shore_line_lies_on_the_open_sea`

### Orange strips along a green coast
- **Seen:** strips of bare orange desert along a forested coast.
- **Cause:** land right at sea level is flooded in some steps and dry in others. The map shows whichever lasts, so it showed land. But it took the plants from the last step alone, when the sea stood there and nothing grew. The layer *Vegetation* had the same bare spots.
- **First guess, wrong:** deltas, which are new land where the coarse map has sea. That was mended too, and the strips stayed. Asking what lay under each orange pixel took five minutes and gave the answer.
- **Fix:** land flooded in the last step only is shown with the plants of the land around it.
- **Test:** `a_flood_of_one_step_leaves_no_bare_ground_on_the_map`

### Coasts scribbled over shallow seas
- **Seen:** ragged white patches on shallow seas in every layer but *Natural*.
- **Cause:** the coastline was drawn wherever the height, decoration included, came close to zero. In a sea a few metres deep it does so everywhere.
- **Fix:** a coastline runs only where land and sea cells meet.
- **Test:** `shallow_seas_have_no_coastlines_of_their_own`

### Fjords that swallowed the coast
- **Seen:** a test in which fjords took 80% of the coast.
- **Cause:** a stream's valley became a fjord if it drained more than 1,100 km², but in a small picture each single pixel drains more than that. The app's own pictures are finer and hid it.
- **Fix:** the stream must also drain at least nine pixels.
- **Test:** `narrow_landforms_come_out_as_large_as_simulated`

### Savannas without a tree
- **Seen:** on a map of the Earth, the savannas of Brazil and Angola were called treeless grassland.
- **Cause:** the simulation counts closed forest only, and the rule took that for all trees.
- **Fix:** grassland with more than 0.7 m of rain a year counts as savanna.
- **Test:** `real_places_have_their_real_biomes`, `earth_has_its_real_biomes`

### Mountains that stood in the sea
- **Seen:** on the fantasy map, mountains stuck out over the coasts of small islands.
- **Cause:** only the foot of a mountain was placed on land. The drawing is much wider and taller than that point.
- **Fix:** a mountain moves or shrinks until its whole outline is on land. On narrow islands it gives up width before height.
- **Test:** `mountains_keep_to_their_islands`

### Rings around the globe
- **Seen:** the sea of the fantasy globe was painted in rings around its middle.
- **Cause:** the size of the brush strokes followed how much ground one pixel covers. On a globe that grows towards the rim, so the pattern was squeezed anew at every distance.
- **Fix:** strokes take their size from the scale of the map, which is the same all over the sheet.
- **Test:** `brush_strokes_do_not_follow_the_rim_of_the_globe`

### Rivers drawn with a ruler
- **Seen:** on flat land, rivers ran dead straight for hundreds of kilometres.
- **Cause:** water goes from pixel to pixel by the steepest way down. On an even slope that is always the same direction.
- **Fix:** the drawn line is bent a little. How far depends on the place alone, so rivers still meet at their forks. Which way the water goes is unchanged.
- **Test:** `rivers_wind_and_join_on_even_slopes`, `rivers_wind_about_as_much_as_real_ones`

### Coasts that grew thicker towards the poles
- **Seen:** on the rectangular and the equal-area map, shores and other lines were thick near the poles, and the ring around a chosen place was a wide ellipse.
- **Cause:** widths were measured over the ground. These maps stretch the ground, and more in one direction than in the other. Only the globe had a correction, a rough one.
- **Fix:** every line divides its distance by how fast that distance changes from pixel to pixel. Mountains and trees now also have one size and one spacing all over the sheet.
- **Test:** `lines_are_as_wide_in_every_projection`, `symbols_are_as_large_and_as_close_all_over_the_sheet`

### 60 km cells with a finer finish of 240
- **Seen:** the *Planet* tab offered to finish a planet of 60 km cells on 240 km ones.
- **Cause:** the planet had 480 km cells, a size only tests use. The menu knows three names and showed the last of them for any size it did not know.
- **Fix:** the name is worked out from the grid. The size of the cells on screen now also stands beside the time.
- **Test:** `the_grid_menu_tells_the_true_size`

## Tools and tests

### Rivers measured with two rulers
- **Seen:** rivers here seemed far too straight: 1.3 times the straight line from end to end, where 26 famous ones have 2.1.
- **Cause:** published lengths count every bend down to a few hundred metres, and the map here has pixels of 10 km. The famous rivers were also the longest, held against all of ours.
- **Fix:** none to the rivers. Walked with the same ruler, whole real rivers have 1.22 to 1.37 where ours have 1.19 to 1.31.
- **Lesson:** the length of a line that bends at every scale, a coast or a river, means nothing without the ruler.
- **Test:** `a_shorter_ruler_finds_more_bends`, `rivers_wind_about_as_much_as_real_ones`

### The same seed gave another planet
- **Seen:** a planet was to be told from its saved copy bit by bit. Two runs with the same seed already differed, a little at first and in all their continents after some hundred million years.
- **Cause:** sums over all cells were shared among threads, which add in another order each time. The last digit differs, and plates that weld or split at a limit make it a different history.
- **Fix:** sums are made in portions of a fixed size and those added in order. One thread and five now give the same planet to the last bit.
- **Test:** `the_number_of_threads_changes_nothing`

### The test run that never ended
- **Seen:** once, the whole quick suite stood still for ten minutes, using no processor time.
- **Cause:** likely but not proven. The four tests that draw on the graphics card each opened its driver, all at the same moment, and all four were waiting inside it. Twelve more tries did not repeat it.
- **Fix:** the tests share one connection to the card.

### Half a script ran as commands
- **Seen:** the build failed over a missing module just after all tests had passed.
- **Cause:** a script written inside another script ended early at an inner end mark. The rest ran as shell commands in the project's own folder, and one of them deleted a line of source.
- **Fix:** scripts that change code are written to a file and work on a copy. Git showed what had been touched.

### A copy with a bug in it was tested in place of the real code
- **Cause:** a copy used for putting bugs back shared the project's build folder, so each tested the other's program.
- **Fix:** every copy gets its own build folder.

### Twelve cells with a 14% error
- **Seen:** slopes at the grid's twelve pentagons were wrong.
- **Cause:** cell corners were the middles of the triangles rather than the points equally far from all three centres.
- **Test:** `lookup_and_geometry`

### A number in a comment that nobody had measured
- **Seen:** while rereading. A test's comment said that the old climate was 4.8 °C off by latitude. The old program's own output gives 8.3.
- **Lesson:** a comment with a number in it needs a source as much as the code does.

### Tests that could not fail
- The first test for sand moved by strikes struck ground without any mud, so it passed with the bug put back. The first grid test was too short to notice the rule it was written for. Both noticed once changed.

### Drowned continents counted as old sea floor
- **Seen:** the sea floor was 93–103 million years old on average, against 64 on Earth, and an eighth of it was older than 180. The first measurement of quiet coasts seemed to
  fit: they looked three times as old as real ones.
- **Cause:** the yardstick. Everything too thin for a continent was taken for sea floor, and so were the stretched, drowned rims of continents. They were
  14% of it, and on average over 200 million years old. Without them the floor was 73 million years old and quiet coasts 141, well within what
  [Bradley (2008)](https://www.usgs.gov/publications/lifespan-passive-margins-through-earth-history) lists for the Earth.
- **Fix:** only ground with less than 2 km of felsic crust counts as sea floor, in the mean, on the map and where one clicks.
- **Test:** `rims_of_continents_are_no_sea_floor`
- **Lesson:** before mending what a number shows, look at what goes into it.

### A test whose planets stood still
- **Seen:** the test that counts new trenches also began to print the age of the sea floor. It was 300 million years.
- **Cause:** to save time the test starts its planets 700 million years ago, but it gave them the mantle of a newborn planet, 1570 °C. Slabs are too weak to pull in so
  hot a mantle, and the plates of one planet moved by less than 1 mm a year. Few trenches begin where nothing moves, so the test passed.
- **Fix:** they start with the mantle of their time, 1400 °C, and get 300 million years to come alive before anything is counted. Now plates move at 26–35 mm a year.
- **Test:** `quiet_coasts_seldom_sink_unless_a_trench_runs_on_along_them`

### A trench test on planets without trenches
- **Seen:** the new test for strips that tear off found 51 places to try on one planet, and none at all on the other three.
- **Cause:** such made-up planets start with 14 plates and no slabs. Nothing pulls the plates yet, so they weld: within 20 million years one planet had 2 left and the other three had 1. The test had waited 80 million years to be sure that trenches were there.
- **Why it was noticed:** the test counts its places and asks for at least 200. Without that, one lucky planet would have passed it for all four. Planets in the app start four billion years ago and are not affected.
- **Fix:** it takes six planets after ten steps, while they still have all their plates and 492 places to try.
- **Test:** `strips_tear_off_behind_trenches_where_the_ground_is_hot`

### A limit that chance alone could break
- **Seen:** a test of how often quiet coasts sink failed after a change to the winds: 4.7 times in 100 Myr, where 4.5 was allowed.
- **Cause:** none in the model. Single planets have between 2.4 and 5.8, so even the mean of four is only good to 0.5. Twelve other planets gave 3.6 with the change and 4.3 without it.
- **Fix:** the test works out its own error and fails only when the mean is too high by more than twice that.

### A test that only passed at home
- **Seen:** a test of rivers that use up all the mud passed on the computer it was written on, on Linux and on a Mac, and failed on GitHub's Windows.
- **Cause:** none in the model. Another computer rounds differently and so grows another planet from the same seed. The test needed six columns laid bare and hoped that the planet
  had them. There it had five. It had failed for want of such columns before, and thinning the mud had only made that rarer: eight planets had between 7 and 97.
- **Fix:** the test asks the rivers what they would take, leaves half of those columns a tenth of it, and counts who runs short: 108 to 360 on the same eight planets.
- **Test:** `rivers_dig_dry_ground_and_only_what_is_there`. It still fails when columns may pay more than they have.
- **Lesson:** a test should set up the case it is about, not wait for a planet to have it. And one seed is one planet only on one computer.

### An old build in place of a new one
- **Seen:** after five repairs, the new pictures were the same as the old ones down to the last byte.
- **Cause:** two copies of the project shared one build folder. Each took the other's library for its own, so the build failed and the old program ran again.
- **Lesson:** a script that builds and then runs must stop when the build fails. Two copies need two build folders.

### Clouds with teeth
- **Seen:** fronts in the satellite view had evenly spaced notches along their edges, like a saw.
- **Not the cause:** steps in time that were too long, the outline of the grid's cells, or jumps in the wind between them. Each was as wide as a tooth, each was repaired, and the teeth
  stayed.
- **Cause:** the small whirls in the wind came from noise on a square lattice, so along a front they stood in line. An older picture without whirls had no teeth.
- **Fix:** each layer of whirls lies on two lattices, turned at random.
- **Lesson:** a fitting size is not proof. Look for the last version without the fault first, then ask what has changed since.

### A correction that overcorrected
- **Seen:** one belt of the planet had clouds over 46% of its sky, where its climate has 51%. More rounds of the step that corrects this made it worse: another belt got 74% for 66%.
- **Cause:** the step took it that the share of sky under clouds always answers a nudge equally strongly. Once small shapes were part of the picture, clouds had sharper edges, and some
  regions answered up to five times as strongly. Each nudge went too far, and the next one too far back.
- **Fix:** the answer is measured, and the nudge is as large as that asks for. The worst of 48 belts is now off by 0.9% of the sky, after four rounds as well as after 24.
- **Test:** `every_region_is_as_cloudy_as_its_climate`, over four days of weather

### Mountains that ate the continents
- **Seen:** plates that squeeze the ground above trenches gave twelve planets land of just the right height after 500 million years, and all 200 tests passed. After 4 billion years the same rule left continents on 29% of the planet instead of 46%,
  with a third of the crust gone and the land 1,180 m high.
- **Cause:** squeezing takes area, and nothing gave it back. Smaller continents make room for the sea, so it falls. Then shelves run dry, mud no longer settles there and goes down the trenches, and the continents shrink faster still.
- **Not a fix:** stretching as the counterpart, in three forms. Continents grew to more than half of the planet, and the mountains sank again. With forces measured in real places continents hold their size, but the land is as low as before. The rule is left out until what gives area back on Earth is in the model.
- **Seen again:** told that trenches are as fast as the Earth's, the measured law gave land 709 m high after 300 million years. After 4 billion years continents covered 5% of the planet.
- **Lesson:** a loss of half a percent in 100 million years looks like chance on a short run and decides the outcome of a long one. Where a change moves something that adds up over time, run whole histories first.
- **Test:** `full_history_ends_near_earth`

### Land compared with ice
- **Seen:** land here seemed a third too low, 530 m on average where the Earth has 800.
- **Cause:** those 800 m are measured on top of the ice sheets, two kilometres thick in Antarctica. The model gives the ground below. Without the ice sheets the Earth has about 650 m.
- **Lesson:** before closing a gap to the Earth, check that both numbers measure the same thing.
- **Test:** `full_history_ends_near_earth`, by the height of land without ice

### Two rules for the same snow
- **Seen:** by the user, who asked whether the snow on a mountain of the fantasy map is as much as it really has. It was not. Whole ranges were white that are bare from orbit.
- **Cause:** the satellite view went by the mean of the year and the fantasy map by the warmest month. And the map knew only three drawings: bare, a cap of random size, and nearly all white.
- **Fix:** the satellite view keeps how much of each pixel is white, and the map reads it from there. A mountain has thirteen drawings of the same shape, with ever more snow.
- **Test:** `a_mountain_wears_as_much_snow_as_it_has` counts white pixels. It failed three times: rock shone through the snow at the foot, then ink was counted as ground that snow could cover, then shaded
  slopes counted for more than sunny ones. Now all shares are within 2 points.
- **Lesson:** what two pictures share should be worked out once. And measure the picture itself, not what the code meant to draw.

### A map of zones, seen from orbit
- **Seen:** by the user. Deserts in the satellite view looked cut out with scissors, their insides were even, and shallow seas changed from turquoise to blue along a straight line.
- **Cause:** every pixel was first given a biome and then that biome's colour. So each threshold of the climate became a border. What variety there was had waves as long as a cell, 60 km, where the real
  ground varies most over hundreds.
- **Found by:** measuring the Blue Marble. Green turns to desert over 240 to 850 km there; here it took 90. Over 120, 240 and 480 km the brightness of the real ground changes by 7.0, 10.4 and 14.3 levels; here by 3.7, 6.0 and 9.8.
- **Fix:** the picture asks for no biome. Colours follow rain, warmth, plants, rock, sand, slope and wind, which all change gradually.
- **Test:** `ground_changes_colour_as_gradually_and_as_much_as_on_the_real_earth`
- **Lesson:** names are for people. Work with the quantities behind them, and name things last.

### Foothills taller than the summits
- **Seen:** by the user, on the fantasy map: a third of the tallest mountains of a range had snow, where it looked as if three quarters should.
- **Cause:** a mountain was drawn large when many others stood around it, whether it was high or not. And its snow was measured at its foot, which could lie in a valley next to the white crest.
- **Fix:** each drawing stands for the highest summit near it, for its size and its snow.
- **Test:** `the_highest_mountains_are_the_largest`. It failed at first: summits farther off than a fixed limit did not count at all, so the foothills just beyond it rose again.

### The rains of the Sahel, cut in half
- **Seen:** the first score of all climates said that 5% of the Earth's land is tropical with dry summers. There is next to none.
- **Cause:** the fault was in the measurements, not in the model. They counted the six warmest months as summer. In the Sahel it is hottest in spring, just before the rains, so half of the rainy season landed in "winter":
  48% of the rain in summer instead of 93%.
- **Fix:** April to September is summer in the north, October to March in the south, as in the model and in Köppen's own rule.
- **Lesson:** when a model and the data disagree, check that both mean the same thing.

### Snow that evaporated at 20 below zero
- **Seen:** the first score of all climates said that 14% of the Earth's land is cold with dry summers. Under 1% is. Siberia had its rain in winter.
- **Cause:** each half of the year evaporated a share of its own rain. So winter snow went straight back into the frozen air and fell again as more winter snow, and nothing was left for the summer.
- **Fix:** the soil keeps water for the half of the year in which the air can take it up.
- **Test:** `soil_keeps_the_water_of_winter_for_summer`, and the climate of all land is now also scored by when its rain falls.

### Evaporating less than nothing
- **Seen:** `a_planet_without_a_sun_stays_above_absolute_zero` failed after the fix above.
- **Cause:** the soil saved as much of the wet season's water as in the season before. As the planet froze, its rain faded so fast that this was more than fell, and evaporation came out below zero.
- **Fix:** it saves a share of what would evaporate now, which can never be more than there is.
- **Test:** `a_planet_without_a_sun_stays_above_absolute_zero`

### All coasts alike
- **Seen:** by counting pixels of shore in 249 squares on the real Earth and 1,021 on a planet of ours. Half of the real coasts had 153 pixels or more, ours 102. The most ragged tenth of the real ones had 321, ours 135.
- **Cause:** how ragged a coast is had been guessed. Ice and mountains made it more so, by too little, and nothing else did anything. Real mountain coasts are no more ragged than others.
- **Fix:** the numbers were fitted to the real land, given in cells.
- **Two wrong turns:** the first fit was made on a planet of ours, whose own faults it would have hidden. The second used the test map of the Earth, which consists of rectangles 500 km wide.
- **Test:** `coasts_are_as_ragged_as_on_the_real_earth`, on cells of 240 and of 60 km.

### Rivers that never ran dry
- **Seen:** while replacing a number "from memory". 40% of the water reached the rivers evenly all year, so no river could get more than 80% of it in one half of the year. 22 of 46 real rivers do, and the Yana in Siberia gets 99%.
- **Cause:** about half of all river water does come out of the ground, as remembered. But the ground gives it back within weeks, not over the year.
- **Fix:** 13%, from how fast 3,394 real rivers drain their ground. Rivers in monsoon and snow country now cut up to 39% faster, so the speed of all rivers was lowered by a seventh to bring as much mud to the sea as before.
- **Test:** `rivers_run_in_their_seasons`, which fails with the old number.

### Marbled deserts
- **Seen:** by the user. Bands of dark rock swirled through a desert "like someone used the warp tool".
- **Cause:** that is what it was. The bands were the contour lines of smooth noise, in a place that other noise had bent, which is the recipe for marble.
- **Fix:** no bands and no bending. NASA's picture of the Sahara has compact dark massifs with frayed edges, soft patches of sand and straight streaks, and hardly a curl.
- **Lesson:** noise bent by noise looks like liquid. It made the clouds look wrong, too.

### A clay flat drawn as black rock
- **Seen:** by the user, who asked about a dark patch with a sharp, lobed rim in the same desert.
- **Cause:** the cells there have 14% sand in 0.6 km of mud, those beside them 96% sand in no mud at all. The picture went by the share. So it drew dunes where nothing lay, a sharp rim where the share jumped, and on the clay the dark rock deep below.
- **Fix:** what counts is how thick the sand is, and dark rock shows only where it is steep or bare.
- **Test:** `rock_sand_and_mud_have_their_own_colours`
- **Lesson:** a share says nothing without the whole.

### Rivers like cracks in dry mud
- **Seen:** while comparing with the Blue Marble at 500 m a pixel: a net of thin dark lines over all green country.
- **Cause, first guess:** rivers were painted as dark water about ten times as wide as they are. From space one hardly sees the water. One sees the flooded ground beside it, which is paler than a forest and greener than a desert. So flooded ground got one green in all
  climates, as wide as measured along the Nile, Volga, Mississippi and Amazon. That was right, but the lines stayed.
- **Cause, found:** every brook made its whole pixel, 12 km wide, the wettest ground around, and wet ground is greener. Now it counts for the share of the pixel that it floods.
- **Found beside it:** pale curls like worms along steep slopes, for the same reason, and patches with straight, sharp borders. Wetness was ranked within each cell of the grid, so the ranks jumped where one cell met the next. Now they pass over gradually.
- **Also:** a dashed pink line beside a river's mouth, on the line between two cells at sea. The only land cell around had a share of exactly 0 there, and the mean over nothing was given as 0: no rain, no warmth, no plants. That mean is now an `Option`, so nobody can forget the case again.
- **Test:** `borders_of_cells_do_not_show`, `a_cell_without_a_share_has_no_say`
- **Measured wrong on the way:** the ground seemed half as varied as the real one over 5 km. But the picture that was measured had pixels 12 km wide, and three of the real places had a piece of sea in them. Measured alike, the ground was at most a quarter too even.

### Seas like swimming pools
- **Seen:** by the user: lakes looked flat, and the coast as if cut out with scissors. Lakes had one blue from shore to shore, and shelf seas were turquoise, often brighter than the land beside them.
- **Cause:** the colours of the sea came from a version of NASA's picture into which the depth of the sea floor is painted. In the one without it, seas 40 m deep are as dark as the ocean.
- **Fix:** a law for how deep light gets, fitted to real lakes of known depth. Turquoise only over warm shallows beside the deep ocean.
- **Second look:** the user asked whether that was the sharpest copy of NASA's picture. It was not: 7 km a pixel, and the original has 500 m. The small one had blurred olive, blue and milky lakes into the same dull green, so the law was fitted again, to 40 lakes instead of 5.
- **Not done:** white rims around salt lakes. They catch the eye around the Aral Sea, but measured around whole lakes there are none.
- **Found on the way:** 5.6% of the simulated sea is less than 10 m deep, most of it filled to the brim by rivers. That is far too much, see the next entry.
- **Caught before it was drawn:** a rule that coral grows where the water is shallow and deep. Both were asked of the same spot, so there would have been no coral at all.
- **Third look:** the open ocean had the same blue nearly everywhere and ended in a straight dark green line where the shelf began. The Blue Marble could not show that: its deep ocean is painted in one flat colour. Daily pictures and maps of algae could.
- **Test:** `lakes_have_the_colours_of_real_ones`, `seas_are_green_where_the_real_ones_are`

### Bays as large as continents, and green all over
- **Seen:** by the user: pale green shallows look right in a bay, but here they filled seas between two continents.
- **First explanation, wrong:** rivers fill the seas to the brim. A rule did say that waves keep shelves 180 m deep near the open ocean and not at all far from it. So waves were worked out from the simulated wind and the open water it crosses, and
  from them how deep they stir up mud. It was the better rule, and changed nothing: on two planets, over 500 Myr, 1.4 and 1.9% of the sea was less than 10 m deep, before it 1.3 and 1.8%.
- **What gave it away:** by the new rule no mud settles in less than 40 m of water, away from large rivers. Yet 8 to 10% of the sea was shallower than 50 m. That ground had not settled there. It was land that the sea had flooded.
- **Cause:** storms kept new mud from settling on such ground, but left the ground itself alone. So it stayed a few metres deep for good.
- **Fix:** storms also stir up loose ground that lies too shallow for them. It joins the mud of the rivers and settles where the water is deeper.
- **The fix drowned a planet:** two planets came out well, and the third lost its land: 65% of its continents were flooded, 23% before. Three things were wrong. Waves only met the mud at the mouths of rivers, though it drifts along the shelf. A slip
  in the formula let a river build land only once it brought eleven times as much mud as the waves carry off. And the strength of waves against coasts had been tuned while flooded land silted up again at once.
- **Now:** on five planets 29% of the continents are flooded at the end (Earth: 30%), and 0.4% of the sea is less than 10 m deep, before that 4%.
- **Test:** `storms_deepen_land_that_the_sea_has_flooded`, `real_seas_are_as_deep_as_their_storms_stir`, `enclosed_seas_stay_open_except_where_much_mud_comes`
- **Lesson:** compare whole histories, and several of them, before writing down a cause or a success. The first explanation was plausible, its tests all passed, and two planets out of three agreed with the first fix. A number that was tuned
  has to be tuned again when the rule beside it changes.

### Oxygen without end
- **Seen:** by the test that compares a whole history with the Earth, after seas had stopped silting up: 3.5 times today's oxygen. The 32 other quantities were fine.
- **Cause:** older than the new seas, which only uncovered it. Oxygen is used up when erosion brings old remains of life to light and they burn, and it is left over when new remains are buried. Rivers now
  brought half the mud, so half as much burnt. But burial at sea did not ask for mud at all and went on as before. Fires on land hold oxygen back only up to a point.
- **Fix:** remains last at sea as a coat on grains of mud, so half the mud buries half as much.
- **First fix, too weak:** burial went with the square root of the mud, as measured in rivers. Over 1.5 billion years all looked well. Over 3 billion, oxygen still ran away when life in the sea was a little richer.
- **Test:** `less_mud_does_not_let_oxygen_run_away`
- **Lesson:** when two flows balance, whatever drives one has to drive the other, unless there is a reason why not. And wait until a balance has settled before calling it stable.

### Ice that jumped from pole to pole
- **Seen:** in a timelapse. Ice caps of 20 to 50 million km² came and went within 5 million years, while the planet's warmth and CO₂ hardly changed. Often one pole froze as the other thawed.
- **Cause:** the rule that warm water does not cross a sea that is open all the way round the planet (see "Antarctica bathed in warm water"). It was a matter of yes or no for each strip of 2 degrees. When a cape drifted into the last open strip,
  the warmth of a whole ocean reached the pole in one step.
- **Fix:** for each degree of latitude, how high the ground stands there says how much water gets past, and eddies carry a little across open rings. In the two stretches of history looked at, one ice cap changed by up to 39 million km² in a step before, and by up to 6 now.
  Over the whole history of planet 1 an ice cap changed by more than 20 million km² between stored moments 5 times before and never now, and one pole froze as the other thawed 36 times before and once now.
- **Two wrong guesses first:** missing seasons (a simple planet's ice grew and shrank smoothly without them), and the sinking water that overshoots from pole to pole (on a planet that did not change, the ice stood still). Both sounded right. A replay of two real jumps, step by step with
  everything written down, showed the cause at once.
- **A dip that was real:** one last dip remained in some replays. In that step a flood of lava had brought 300 ppm of CO₂.
- **Test:** `an_open_ring_of_sea_cuts_off_the_pole`, `walls_stand_where_the_sea_is_shallow`
- **Lesson:** look at the thing itself before testing ideas about it. And a rule that says yes or no about a whole latitude lets a single cell move an ocean.

### Water that sank and never came up
- **Seen:** by chance, when the numbers of the ice above were written down: 38.5 million m³/s sank and 34.9 came up.
- **Cause:** the equations of the overturning were solved until each cell was nearly right. But all cells were off to the same side, and thousands of small errors made 9%.
- **Fix:** solve them 40 times more closely. That takes 40 to 50 rounds instead of 8, too little time to measure.
- **Test:** `no_water_crosses_a_coast_or_gets_lost` now adds up all the water.
- **Lesson:** the error of a typical cell had been measured, and was called small. A budget has to be added up as a whole.

### Faults that held back what they should let go
- **Seen:** when the plates were measured as geologists measure the real ones of the last 200 million years. Trenches were too long, and plates closed there at 35 mm a year instead of 55.
- **Cause:** friction grew with speed. Real faults hold with about the same force however fast they slip. So fast plates were held back, plates without a slab crept along all the same, and even plates that move apart held on to each other.
  Bending the slab was charged as well, although the pull that was used is what is left after bending.
- **Fix:** faults hold with a measured force, nothing holds plates that part, and bending is paid once.
- **Test:** `faults_hold_as_hard_at_any_speed_and_not_where_plates_part`
- **Lesson:** a model that matches one moment can still get there in the wrong way. Its history shows it.

### Two sets of forces for one plate
- **Seen:** while mending the friction. The test for where a plate tears had a copy of the forces of its own, and the copy had no friction.
- **Cause:** 12 to 59% of the force on a plate was missing there. The pull on the plate above a trench had been set by looking at where plates tear, so it hid the gap: with friction in both places, not one strip in 864 tore off.
- **Fix:** both ask the same function. The pull on the plate above is now given before friction, not after.
- **Test:** `the_forces_that_tear_a_plate_are_those_that_move_it`. Its first version failed too, by 3%: either side of an edge measures it a little differently, so both now take the mean.

### A young planet locked into two plates
- **Seen:** in whole histories with the new friction. For the first 1 to 1.5 billion years two plates lay all but still, on sea floor up to 1.2 billion years old.
- **Cause:** a hot mantle weakens slabs to a tenth here, but it left faults as strong as today. Nothing could pull plates past each other any more, and plates that stand still are welded.
- **First guess, wrong:** faults that are weaker where the plate is thin. Planets froze just the same.
- **Fix:** the warmth that weakens slabs weakens faults as much. New planets also start with their trenches at work, since their sea floor already has all ages.
- **Lesson:** averages over the last 500 million years had all improved. Only a planet grown from the start showed the fault.
- **Test:** `young_planet_keeps_its_plates_moving`

### Two cures for one flood
- **Seen:** when two changes met, each of which had passed all its tests alone. Together, too little of the continents was under the sea: 19% instead of 31.
- **Cause:** both had been tuned against flooded continents, each without the other. In one, waves against coasts had been halved. In the other, volcanoes made 9% less crust.
- **Fix:** measure the two together on four whole planets, and tune the waves once more. They are now half as strong again as after the halving.
- **Lesson:** changes made side by side need a test side by side, even when their code does not touch.
- **Test:** `full_history_ends_near_earth`

### A sea that rose when the cells were halved
- **Seen:** 100 million years before the present, when the app halves its cells, the sea rose by 60 to 70 m and 3% of the planet flooded.
- **Search:** the height of the sea was split into parts that add up exactly: water, each kind of rock, the thickness of plates, trenches, land above the water. Two of them jumped.
- **First cause:** every trench was one cell wide and equally deep. On 240 km cells trenches held nine times as much water as real ones, and half as much of that after the halving. That was 26 m.
- **Second cause:** a plate that sinks keeps a strip one cell wide under its neighbour, which no map shows. Halved cells hold half of it, and the other half was "put back" by thickening all rock on the planet by 1 to 2%. The comment there called it a trifle. That was 39 m.
- **Fix:** a trench holds 60 km³ of water for each km of its length on any grid, as real ones do. What the strip can no longer hold goes down the trench.
- **First try, wrong:** too much went down on young planets, because columns at the edge of plates that only touch read as covered. Now each plate loses exactly the ground it really lost.
- **Test:** `trenches_hold_as_much_water_on_any_grid`, `a_finer_grid_keeps_the_planet`, `halving_the_cells_does_not_lift_the_sea`
- **Lesson:** a factor that repairs a sum should be looked at. If it is 2% off 1, it hides something.

### Land that sank because it was smoothed twice
- **Seen:** whenever the cells were halved, 2% of the planet went under within 10 million years, though the sea stood still.
- **First explanation, wrong:** "60 to 85 m less mud on low ground". Places had been sorted by their height on one planet and then looked up on the other. Places picked for being low are higher elsewhere, whatever happens.
- **First cause:** each new cell is the mean of two old ones, which smooths the ground. The bending of the plates then smoothed it as much as ever. Continents slumped by 29 m.
- **Second cause:** mud spreads over the shelf by area, but what waves can carry off was counted by the width of a cell. On cells half as wide it took twice as much mud to build land.
- **On the way, a fault in the measuring:** cells were halved between two steps, and the next step began by forgetting all changes, among them the rock just scraped off a sinking plate. The app halves within a step and never lost any. Now a step forgets at its end, so it cannot happen.
- **First fix, wrong:** plates bent less on every fine grid. An older test said no: they should bend over the same distance on any grid. Only halved planets needed anything.
- **Test:** `halving_the_cells_leaves_continents_as_high`, `a_river_silts_up_as_much_sea_on_any_grid`
- **Lesson:** on four planets the first fix seemed to bring back half the land, on sixteen it was a tenth. When planets differ this much, count how many it takes before believing any of it.

### Mud that dissolved again and again
- **Seen:** 31% of the rock that rivers brought to the sea came dissolved, though the program takes only 17% of it. It looked as if rivers brought too little mud.
- **Cause:** the 17% were taken whenever a river dug something up. Nearly half of that settles again on plains farther down, and paid once more each time that it was moved.
- **Fix:** rock pays once, where the river ends. The sea floor gets both parts, so it holds as much limestone as the land has lost, and that dissolves when the sea floor is worn down as land.
- **Test:** `rock_dissolves_once_on_its_way_to_the_sea`
- **Lesson:** the real figure was wrong as well. Of the 4 Gt that rivers carry in solution, some 1.1 are carbon dioxide from the air and salt from the sea. And a rate that holds for a whole journey must not be charged at every stop.

### Streams that no grid shows
- **Seen:** the finer the cells, the more slowly land wore down, by a sixth for cells half as wide.
- **Cause:** every cell counts as one stretch of river. On finer cells most of them are the headwaters of small streams, which cut less. Coarse cells hold as many small streams, out of sight. It is the coastline again, whose length depends on the ruler.
- **Found by** letting the same land rise steadily on four grids until it wore down as fast. It ended up 1.2 times as high at each halving, without any of the chance that hides so much on whole planets.
- **Fix:** rivers cut 1.2 times harder at each halving. Wear just after the halving is then the same to within 1%.
- **Test:** `rivers_wear_land_down_alike_on_any_grid`
- **Not the cause of what it was found for:** as much low land goes under as before. An earlier trial with rivers half as strong again had said so, but on too few planets to believe it.

### Test planets as hot as the young Earth
- **Seen:** the sea looked put right on planets with a whole history, but on quickly made test planets it fell by 20 to 45 m when the cells were halved. A test of blinking coasts failed as well.
- **Cause:** these planets started 500 million years ago, but with the mantle of 4 billion years ago, because that is the default. Their sea floor was more than twice as thick as today's, and the sea covered 99% of them. Nothing that the app grows looks like that.
- **Fix:** they start with a mantle of 1350 °C. The sea then stays within 4 m on each of four planets, and misses by about 20 m with either old fault.
- **The blinking coasts** were chance: 0.0021 ± 0.0005 of the land blinks on 40 planets, and 0.0017 ± 0.0004 did before. The old limit of 0.0015 had been met by eight lucky planets. With a cooler mantle the same test tells a planted fault from none by a factor of four.
- **Lesson:** a test planet should resemble what the test is about. If it does not, the test can fail for no reason, and miss what it was made to find.

### Ice ages without ice sheets
- **Seen:** real coasts beyond 45° are ragged because ice sheets lay on them, but on simulated planets ice had shaped hardly any of them: 2–18% of all shores, really 37%.
- **Cause:** ice was worked out as rivers are, cell by cell from today's ground. With the measured climate of the Earth and an ice age's cold, that covers 7.5 million km² of the north, and none of Canada or Scandinavia. A real sheet makes its own cold: it is 3 km high and white,
  so once begun it grows over ground where no snow would last.
- **Fix:** sheets that grow from where they begin, over their own surface, with the cold of their height and whiteness. Canada and Scandinavia are covered, and 24–36% of shores are shaped by ice.
- **Also:** the first version seemed to make a step a third slower. Most of that was the switch with which the test could turn the new cold off: it asked the operating system for its setting at every sum, which took ten times as long as the sum.
- **Lessons:** hold each part against the Earth by itself, with the Earth's own numbers going in. And a measuring aid belongs outside the innermost loop.

### Snow at midsummer
- **Seen:** with nothing but the orbit and the CO₂ of an ice age, no ice grew on Canada. The ice ages had needed numbers of their own.
- **Cause:** snow was judged by the yearly mean, so land was as white at midsummer as at midwinter, and neither the orbit nor the warmth of a summer could change that. Clearing all forests also cooled the planet by less than half of what full climate models find, since forests matter most
  where snow lies in bright light.
- **Fix:** snow falls, lies and melts through the year. Clearing the forests now does what it does in those models.
- **Lesson:** if a special time needs numbers of its own, look for a fault in the ordinary rules.

### One effect, carried by the wind only half of the time
- **Seen:** once the ground could be warmer than the air in summer and colder in winter, seasons were right deep inland, but 1 to 3 °C too wide on coasts, and too wide in the subtropics.
- **Cause:** the warmth of dry ground over the year was already carried to its neighbours by the wind. The new warmth of a season was not. The same thing had two rules.
- **Fix:** both go through the same sum. The reach of the winds, once an estimate for a steady wind, turned out too long for both.
- **Lesson:** before adding an effect, look whether a part of it is already there.

### A gain that was not there
- **Seen:** the new seasons seemed to raise the share of land in the right climate zone from 43 to 47%, and to mend northern summers that had been 5 °C too cool.
- **Cause:** the figures for "before" came from an older version and from a trial that was set up differently. The version that was really being replaced had 47%, and summers 2.4 °C too cool. By the same test the first new version was no better, only wrong elsewhere.
- **Fix:** both versions were built again with the same test in them. That showed what was still wrong, and led to the entry above.
- **Lesson:** "before" has to be measured again, by the same test, in the same hour as "after".

### Too much sunlight at the poles
- **Seen:** a new test added up the light of the year moment by moment and compared it with the short formula that the program had used from its first day. At the poles they differed by 10 W/m².
- **Cause:** the formula was cut off after its first term. It gave the poles 6 W/m² too much today, and up to 9 when the axis stands straighter, so the tilt that paces the ice ages mattered a third too little there. Another number, for how much light the air sends back near the poles, had
  been set too low, which hid it at the equator.
- **Fix:** one more term. The other number then turned out best at the value that others use.
- **Lesson:** two ways to work out the same thing make a good test, even for a formula out of a textbook.

### Tests that failed by chance
- **Seen:** three tests failed after the plates moved differently: the darkest rock under mud, the borders of cells, and how much land has a deep valley.
- **Cause:** each looked at one planet, or at one moment. Seven other planets showed that the first had failed on six of them all along, before any change. For the third, 10 to 29% of land had a deep valley from one planet to the next, and the limit was 25%,
  which is about what the Earth has (21%). So a planet just like the Earth could fail.
- **Fix:** the first two look at 8 and 18 planets at once, the third at 250 million years. A fault put in on purpose shows that the test of the borders still notices one.
- **Again:** the test of a whole history failed on one planet whose trenches were longer than in any of twelve other histories. It now takes the mean of four planets, by the same limits.
- **Yet again:** on finer cells that test has time for one planet only, but kept the limits of four. One sound planet in four fails it. The limit had also been set from shorter histories, whose trenches are a tenth shorter. It now follows the spread between twelve whole histories,
  and is wider for one planet than for four.
- **Once more:** the same test, the same single planet, and another limit that was too narrow for one: 55% of its continents lay under the sea, where 45% was allowed. It had just been through three changes to snow and ice, so a fault seemed likely. The same four planets
  with the version before those changes were flooded as much, and one of them would have failed, too. Of 28 planets five did. That limit, too, follows the spread now.
- **And again:** a planet whose Sun goes out had to be colder at every reading. On one computer of three it warmed by 0.01 °C between two, because such a planet lives on the heat from its inside, and that heat now and then rises a little. Two of 24 planets did the same here.
  The test now follows the heat instead: what is inside, less what radioactivity makes and impacts bring, may only fall, and by exactly as much as goes into space. No chance can upset an account. It notices a planted fault at the first step instead of after 250.
- **The cause behind them:** with stronger rivers the same test on finer cells failed for the fifth time, on yet another pair of figures. So all planets on record were held against the limits for one: 18 of 57 sound ones miss some. Fifty figures at once, each with a small chance to fail, make a false alarm every third time.
  Loosening the limit that had just failed never touched that. The test now grows four planets.
- **Lessons:** an account that has to balance makes a better test than a reading that should go down. And the real value belongs in the middle of the limits of a test, not at their edge.
