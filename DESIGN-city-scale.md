# From a town to a city (proposal, 14 Dec 2026)

Kyle, 14 Dec 2026: "I am concerned that the size of the map is too small.
I want this to be a *city* builder, not a small town builder. unlocking new
tiles of the map is a very small area of expansion too"; "I also think
there's no way to get to big buildings ... bigger plots for bigger roads
maybe?"; "if cities skylines can support huge cities we can too"; "you
should be able to, in theory, grow to a city of at least hundreds of
thousands if not millions"; "yeah, let's explore this premise".

On saves: "I'm comfortable making breaking changes here too. no need to
map to existing saves".

This is the proposal, with Kyle's answers to its questions folded in.
Nothing in it is built yet. Measurements are from master at 6a26753.

## Kyle's calls (14 Dec 2026)

His words, answering the five questions:

1. "1024- although I think this is weird. the initial square should be
   cities skylines sized, and the purchases should be too."
2. "real speeds, I think. comfortable with whatever works here"
3. "rectangles, same size as the initial square"
4. "auto by road choice. highways/freeways have no plots"
5. "it definitely needs to walk the line. a city that has all its
   services covered should grow but only kind of slowly, and a happier
   city (higher land value?) should grow even faster. it could be
   interesting to incorporate special buildings into growth rate too, to
   make them more relevant"

What they mean for the plan:

1. **Map:** 512 units a side, about 8.2 km (67 km² — twice Cities:
   Skylines I's 33 km²). The starting square is 128 units, about 2 km:
   about a Cities: Skylines tile (1.92 km), and the size of today's whole
   map. 512 is four of them across, 16 in all (picked over 1024 for 4x
   less terrain/chunk memory, faster saves, and tighter city feel while
   still holding 300,000 to 1,000,000+ people; map size lives in the map,
   so larger sizes remain possible).
2. **Speeds:** real ones (see part 1).
3. **Land:** the town buys rectangles with the starting square's area
   (128 x 128 units, about 4.2 km²), not squares on a fixed grid: dragged
   out touching the town's land, sides no longer than 4 to 1, and a
   limit by era (see the details below).
4. **Plots, density & variety:** plot size follows the road type, with
   no setting on the tool; expressways and raised roads already have no
   plots (`Net::fronted`). Density follows **demand, desirability and
   land value** (not land value alone), with modular era skyscrapers on
   big footprints and **~5x today's building variety** via procedural
   seed-driven building generation baked directly into chunks (see part
   2 and part 3). Skip a grid/block road tool and area zoning brush for
   now.
5. **Growth:** the rate walks a line. Covering every service is what it
   takes to grow at all, and then only slowly. A happier city grows
   faster. Landmarks add to the growth rate itself, and export jobs
   across every era (including late-era offices, HQs, colleges and
   airports) power 100k–1M scale (see part 4).
6. **Saves:** no compatibility. New save version, old saves refused with
   a message; no conversions or `#[serde(default)]` shims for this work,
   and the existing conversions (monthly and weekly saves) are dropped
   with it.

## Where it stands

### The sim

The sim doesn't follow people one by one. Each building keeps a head
count (`occ`), and commuting moves counts from homes to workplaces. So
there is nothing to sample. The cost is in work that compares every home
with every workplace, and every plot with every road stretch or every
other plot.

Map 47, plain test player, 2019: 4,866 people, 779 plots, 269 road
stretches, 32 services. A tick (half a month) takes 33 ms:

| Step | ms | Why it grows |
|---|---|---|
| Budget | 7.8 | not traced; most of its lines should be cheap |
| Commute | 6.0 | each home runs its own road search, then checks every workplace with jobs open |
| Land value | 4.8 | each plot is compared with every other building |
| Service cover | 4.7 | |
| Plots to roads | 4.2 | every plot checks every road stretch, every tick |
| Desirability | 1.7 | |

Test towns (street grids filled with buildings, 1990):

| Built plots | People after settling | Tick |
|---|---|---|
| 225 | 1,500 | 7 ms |
| 589 | 3,900 | 18 ms |
| 1,617 | 8,000 | 88 ms |
| 3,055 | 15,000 | 245 ms |
| 4,548 | 22,000 | 461 ms |

The tick grows about as plots^1.6. In the biggest, land value (162 ms),
plots to roads (138 ms) and the budget (109 ms) lead, and the offers check
spent 3.7 s over five ticks. Only part of each grid's streets went down,
so commuting is understated there.

At a million people (say 40,000 homes, 12,000 workplaces, 50,000 road
stretches) today's rules mean 40,000 road searches and about 500 million
home-workplace checks a tick: minutes a tick. The tick also runs inside
the frame (`week_tick` from `_process`): at 3x speed one is due every
1.5 s, so a 0.5 s tick is a visible stall.

### The map

A unit is about 16 m (a car is 0.28 units long, a street with sidewalks 1
unit). The map is 128 units, about 2 km a side, 4.2 km². The town starts
with 2 x 2 parcels of 16 units (512 m a side, 0.26 km²) and buys 16-unit
parcels one at a time, 64 in all.

| | Start | Buildable | Each purchase |
|---|---|---|---|
| Era-shift today | 0.26 km² | 4.2 km² | 0.07 km² |
| Cities: Skylines | 3.7 km² (one 1.92 km tile) | 33 km² (9 tiles) | 3.7 km² |
| Cities: Skylines II | | about 159 km² (441 tiles) | about 0.4 km² |
| This plan | 4.2 km² (128 units) | 67 km² (512 units) | 4.2 km² |

At Chicago's density (about 4,700 people a km²) today's whole map holds
about 20,000 people; at San Francisco's (7,200) about 30,000; at
Manhattan's about 120,000. At Chicago to San Francisco densities 512
units holds 315,000 to 480,000 people, and up to 1,000,000+ with a dense
high-rise core.

Travel is slowed about 10x to fit a 2 km map: in game minutes a car does
about 3 km/h (`CAR_MIN` 0.3 a unit) and a walker 0.5 km/h (`WALK_MIN` 2),
so a 40-minute commute reaches 2 km by car and 320 m on foot.

Drawing: the ground is one mesh, the ways one mesh, and every frame every
building, tree, pole and car is rebuilt and sent to the GPU, one buffer
per model with one box round the whole map. Past the map's edge the land
is a flat apron 400 units wide. `SIZE` is used about 120 times and the
valley's place (`OX`, `OY`, `VW`, `VH`) about 90.

### Buildings

Plots are 1 unit (16 m) wide and 1 deep, or 2 on a road drawn with Deep
plots. The biggest building stands on two merged plots. Towers (about
160-340 people) and offices (120-190 jobs) come only from 1970, and only
on dear merged plots. A block wider than two plots' depth has an empty
middle.

### Growth

Why towns stop at 2,000-5,000:

- Newcomers come a few a step, plus a share of the town each year
  (`town_growth_rate`), and move only into empty homes.
- 6% of the jobless leave every half month, and people leave homes below
  0.3 desirability.
- Mills, which need freight, are the only jobs that draw people from
  outside. Shops serve the town. Offices come only on half-empty merged
  stores on dear land, two a tick at most.
- The map is full at 20,000-30,000.

From about 300 people in 1885 to a million by 2020 takes about 6% a year
on average. Chicago (1850-1900) and Los Angeles (1880-1930) grew faster
for decades.

Side finding: the yearly growth term in `arrivals` is divided by a fixed
24 for each call, not by the calls in a year. On the half-month clock it
brings 3x the era's yearly rate (1.5x on the monthly clock, 6.5x on the
weekly). Most of it shows up as housing demand. The new growth rule
(part 4) replaces it.

## The plan

### 1. The sim

Whatever the commute model:

- a plot finds its road once and keeps it;
- neighbour effects (land value, pollution, noise, crime, shop
  customers) become coarse maps of the town: each building adds to the
  map, each plot reads it;
- the tick runs on its own thread, not in the frame, and the per-building
  steps across the CPU's cores.

Commuting and traffic, by districts: group plots into districts of a few
blocks. Each tick, search the roads once per district, giving travel
times between districts on foot, by streetcar or bus, and by car. Fill
jobs between districts by today's nearest-first rule and load the trips
onto the roads along those routes. Each building takes its district's
employment, commute and car share, adjusted for its own distance to the
district's street. The cost goes with districts and roads (hundreds to
about 2,000 districts), not people. Small towns get small districts, so
they behave as now. Cars on screen stay as they are, drawn from road
volumes.

(Considered and not picked: per-home commuting made faster, which tops
out at about 50,000-150,000 people; sampled commuters as Cities: Skylines
caps its cars, which adds an agent system whose noise changes with the
town's size.)

Checks: districts against today's per-home commute on maps 1 and 47 (same
towns, within the test player's noise), and a scale test with a target,
for instance 100,000 plots in under a second a tick.

Real speeds (Kyle's call 2): walking 5 km/h (about 0.19 minutes a unit),
streetcars about 15 km/h, cars about 30 km/h on a street (about 0.03) and
90 on an expressway, the 40-minute commute kept: a walk reaches about
3 km and a drive about 20 km. Service response times, reaches and the
horse-drawn speed are retuned to match. Early towns spread wider before
the car.

### 2. The map

- 512 units a side (~8.2 km, 67 km²), generated as a region: a big river
  with branches, coast, ridges, the main line across, county roads to
  towns off the map. The town starts in a 128-unit square (16 tiles of
  starting-square area in all).
- Land in rectangles: the player drags one touching the town's land;
  the new land in it is one starting square's area (about 4.2 km²) and
  its sides are no longer than 4 to 1. Each era allows a number of them,
  as today's caps do (how many is set by balance).
- The map's size becomes part of the map, so tests can run on small
  maps (and 512 keeps terrain height samples at 4x less than 1024).
- Ground heights at full detail where the town builds and coarser
  elsewhere.
- Drawing in chunks (say 64 units — 8x8 chunks across 512): ground in
  detail near the camera and coarser farther off; ways and **static
  buildings baked directly into one merged `ArrayMesh` per chunk**
  (built in parallel on worker threads only when a chunk changes, with a
  cheap extruded-block LOD mesh for far chunks).
- **Drop eager `Model::all()` MultiMeshes for static buildings:** today
  the engine builds ~1,500+ `MultiMeshInstance3D` nodes at startup (and
  doubles every home variant for `Model::Driven`) and scans all of them
  every frame. Multiplying building variants by 5x under that design
  would explode to ~7,500+ eager GPU meshes and scene-tree nodes. Baking
  static buildings straight into chunk meshes cuts `self.multis` down to
  only dynamic/repeated instances (vehicles, pedestrians, trees, props —
  ~250 models), gives **zero draw-call or startup penalty for 5x+
  building variety**, and eliminates the `Model::Driven` duplication
  (driveways and garages compose directly into the chunk mesh).
- Camera-local live traffic: `FreeTraffic` spawns and simulates its
  visible vehicles within an active radius around the camera (driven by
  the sim's road volumes in the nearby chunks), so 600 visible cars
  always look bustling wherever the player looks instead of spread thinly
  across 67 km².
- Past the edge, coarse terrain from the same generator out to the
  horizon: hills, the river going on, the sea.
- Saves in a binary format (gzipped JSON at 100,000 plots is slow). The
  old save conversions (`months_to_weeks`, `weeks_to_halves`) go with the
  old format.

### 3. Plots, density by demand, and skyscrapers

No density zoning: size comes from the road, demand, desirability and
land value.

1. **Plots by road** (Kyle's call 4): streets 1 unit deep, avenues 2,
   boulevards 3, with wider fronts on avenues and boulevards; lanes as
   streets; expressways and raised roads none. Deep plots stays for
   streets. (Grid/block road tool and area zoning brush are skipped for
   now.)
2. **Blocks filled:** plots run back until they meet the plots of the
   street behind, so the middle of a block isn't wasted, and lots on a
   boulevard can reach through.
3. **Density driven by demand, desirability & land value:**
   - Density pressure is a function of **`demand x desirability x land_value`**,
     not land value alone. Strong housing demand + high desirability
     pushes residential infill upward; strong commercial/office demand +
     transit + land value lets developers buy out **thriving** low-rise
     downtown shops and replace them with office towers (replacing the
     current rule that only converts half-empty stores after 1970).
   - Newly zoned high-demand blocks on avenues and boulevards can build
     mid- or high-rise directly rather than forcing every future tower
     lot to start as a cottage and wait through repeated merge and infill
     timers.
   - Per-tick construction, merge and infill caps scale **proportionally
     with city size and unmet demand** (removing small fixed limits like
     `OFFICE_INFILL_MAX = 2` and fixed `MERGE_MAX` / `INFILL_MAX`).
4. **Merging past two:** busy neighbours merge along a whole block face
   (4-8 plots) and back to back, up to a whole block, driven by demand,
   desirability and land value.
5. **Modular era skyscrapers & building ladder:**
   - Ladder by footprint, era, demand and land value: one plot as now;
     2-3 plots: blocks, department stores, mid-rise offices; half a
     block: towers of 20-40 floors (~1,000 people or 2,000-5,000 office
     jobs); a whole block on an avenue or boulevard with transit: true
     skyscrapers (40-60+ floors). Early skyscrapers can rise downtown in
     the rail age (steel frames and lifts came in the 1890s), not only
     from 1970.
   - True-scale **modular skyscraper archetypes** (podium + stepped shaft
     + crown/spire, fitted cleanly to arbitrary merged footprints without
     stretching existing 1x1 boxes): 1895 Chicago steel-frame brick and
     terra-cotta, 1928 Art Deco setbacks, 1960 International glass box,
     1985 Postmodern granite crown, and 2005+ tapered glass supertalls.
6. **5x building variety via seed-driven modular architecture:**
   - Replace the small fixed variant tables (`BUILDING_VARIANTS = 8`,
     `LATER_VARIANTS = 6`, `WORKS_VARIANTS = 4`, `WIDE_VARIANTS = 4`)
     with **combinatorial parametric generation** keyed by each plot's
     `(kind, era, style, footprint, seed)` (plus subtle per-building
     height/width variation, facade mirroring, and richer era brick,
     stone, siding, stucco and roof palettes).
   - Compose independent architectural axes per building class —
     **massing/footprint** (L-plan, T-plan, recessed court, bay-front,
     stepped setback) x **roof form** (gable, hip, mansard, gambrel,
     parapet, sawtooth, stepped crown) x **facade/fenestration**
     (arched, bay, ribbon, punched, curtain-wall) x **ground-floor &
     trim** (porches, stoops, storefronts, awnings, balconies, cornices,
     rooftop water tanks & mechanical penthouses) — delivering 5x+ real
     silhouette and streetscape diversity across homes, shops, mills,
     mid-rises and skyscrapers without maintaining 5x duplicated static
     model enums.
   - Because chunk baking compiles buildings straight into each chunk's
     `ArrayMesh` on worker threads, high variant counts cost **zero**
     extra draw calls and **zero** extra startup time; far chunks share
     a lightweight silhouette LOD pass.
7. **What a big building needs:** road and transit capacity, parking from
   the motor age, water pressure, fire ladders. Each is an era refit, so
   tall buildings feed the era-against-budget tension.

### 4. Growth and the economy

Kyle's call 5, as a rule: the yearly growth rate is

- **below zero to about zero** with services missing (the town stalls or
  shrinks where streets go uncovered);
- **slow** with every service covered: the era's base rate;
- **faster** the happier the town, up to a few times the base (reaching
  ~8-12%/yr in boom decades when happiness and landmarks are high, so a
  well-run city can compound from 300 in 1885 to 300k-1M by 2020 despite
  recessions and the Depression);
- **plus** each landmark's share (its draw by year, `civic::draw`), so the
  opera house, museum, stadium and the rest each lift growth, not only
  appeal.

"Happier" is the residents' average desirability (what `arrivals` calls
appeal), not land value, since land value is partly where a plot is
rather than how well it's served (Kyle's call on the details below).

Newcomers still need work and homes. Around that rule:

1. **Export jobs for each era (committed):** mills and heavy industry
   scaled by rail freight capacity (yards, stations, ports) early;
   factories by highway and truck access mid-century; then **downtown
   offices, corporate headquarters, colleges and the airport** acting as
   true export-job engines (removing the current 12% commercial cap),
   drawn by downtown land value, transit and city size so post-industrial
   cities keep growing and justify skyscraper CBDs.
2. **Costs & civic scale that grow with the city:** congestion that
   transit and expressways fix, more stations as capacity runs out,
   upkeep rising by era, refits across services, and larger regional /
   tier-2 civic services (regional water plants, hospitals, high-capacity
   transit) so managing a 500k city scales without clicking hundreds of
   tiny buildings. Kyle saw "infinite money" starting; at city scale it
   would run away without rising costs and refits. The flight to the
   suburbs in 1950-80 is an era tension big cities really had.
3. **A city-building test player** for balance: one that buys
   rectangles, lays grids and avenues, and runs transit.

## Order

1. **The sim at today's size, no gameplay change:** plots keep their
   road, neighbour maps, the tick on its own thread, then districts.
   Checked against today on maps 1 and 47.
2. **The map's size in the map, baked per-chunk meshes (dropping static
   building MultiMeshes) & camera-local traffic;** then the 512-unit
   region, its land past the edge, and land in rectangles.
3. **Real speeds,** retuning service reaches.
4. **Plots by road, filled blocks, demand-driven density/merges,
   5x seed-driven building variety, and modular era skyscrapers.**
5. **Growth and the economy:** the growth rule, committed export jobs,
   scaled costs & regional services, balanced at city size with the new
   test player.

Each step leaves the game playable. The last comes last because it can't
be balanced until the room and the buildings exist.

## Kyle's calls on the details (14 Dec 2026)

The four details the proposal left open, with his answers:

1. **Rectangles:** the player drags a rectangle touching the town's land;
   the new land in it is one starting square's area (about 4.2 km²) and
   its sides are no longer than 4 to 1. Kyle: "sure I like it. different
   than cities skylines, probably good".
2. **Happiness:** the residents' average desirability. Kyle: "yes that
   works".
3. **Land limits:** a limit on purchases by era as well as the price.
   Kyle: "limit per era too".
4. **Old save code:** the existing conversions go when the new save
   version comes in. Kyle: "drop existing conversions."
5. **Review refinements (14 Dec 2026):** switched the target map size to
   **512 units** (67 km², 16 tiles of 128), wired density explicitly to
   **demand, desirability and land value** (including thriving-shop
   office buyouts, direct high-demand building, proportional per-tick
   caps, and modular era skyscrapers), added **~5x building variety**
   via seed-driven combinatorial architecture baked directly into
   per-chunk `ArrayMesh`es on worker threads (eliminating eager static
   building MultiMeshes and `Model::Driven` duplication), committed
   **export jobs** across all eras plus larger regional services,
   specified **camera-local traffic**, and explicitly deferred any
   grid/block road tool or area zoning brush for now.

Sources for the Cities: Skylines figures:
[PC Gamer](https://pcgamer.com/cities-skylines-2-map-size),
[PCGamesN](https://www.pcgamesn.com/cities-skylines-2/tiles),
[VideoGamer](https://www.videogamer.com/guides/cities-skylines-2-map-size-buildable-area-tiles).
