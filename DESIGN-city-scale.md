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

### 3. Plots, density by demand, and skyscrapers (step 4)

Kyle, 15 Dec 2026: "Gemini will handle the buildings." Step 4 is in two
parts, which can run side by side:

- **Part A (Claude): plot sizes by road, and density driven by demand.**
  What the sim builds where: each building's footprint, use, era and
  floors, and how full it is. Under way since 15 Dec 2026 (Kyle: "Start
  part A"); items marked **Done** below are in.
- **Part B (Gemini): building design and variety, with era
  skyscrapers.** What each building looks like, drawn to the footprint,
  era and floors that part A hands it.

Neither part has density zoning: size comes from the road, demand,
desirability and land value. A grid/block road tool and an area zoning
brush stay skipped for now.

#### Part A: plot sizes by road, and density by demand (Claude)

1. **Plots by road** (Kyle's call 4): streets 1 unit deep, avenues 2,
   boulevards 3; lanes as streets; expressways and raised roads none.
   Deep plots stays for streets. **Done** (15 Dec 2026). Fronts stay a
   unit wide on every road: wider lots come of merging (item 4), as
   developers assemble lots, and the road sets how wide a merge may go.
   A one-unit front also keeps today's one-plot models looking right
   until part B fits buildings to their footprints.
2. **Blocks filled:** plots run back until they meet the plots of the
   street behind, so the middle of a block isn't wasted. **Done** (15 Dec
   2026): where a road runs behind within 8 units (`FILL_GAP`, edge to
   edge), the two share the land between by their roads' depths (a
   boulevard's lots take three times a street's: up to 6 deep). A side's
   end plots stay at their road's depth, as corner plots, and a plot
   whose fill would reach water or a service's grounds keeps its road's
   depth. A service's site may now take a built plot's yard (not the
   ground its building stands on), cutting the plot back. Lots reaching
   through to the road behind come with back-to-back merging (item 4).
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

   **Done** (15 Dec 2026), with today's kinds of building:
   - `Game::wants` says what the town is short of (homes, shops, offices,
     each 0 to 2) and `Game::pressure` multiplies that by a plot's
     desirability and land value. Infill and merging run at half to three
     times their old pace by it, and strong demand on a desirable plot
     also lifts the kind of home chosen, in full from 2,500 people and
     hardly in a village (built dense from the start, test towns stood
     still for 35 years).
   - From 1970, with the town short of jobs, developers buy out thriving
     stores on dear land by transit for offices, two single stores side by
     side taken together. Half-empty stores sell without transit.
   - From 1970, an empty avenue or boulevard plot under high pressure
     builds a tower block or offices outright, with the empty plot beside
     it. Earlier mid-rises still go by land value, one plot at a time.
   - The weekly caps keep their old figures up to 2,500 people, then grow
     with the town and its unmet demand.

   Offices before 1970 come with item 5.
4. **Merging past two:** busy neighbours merge along a whole block face
   (4-8 plots) and back to back, up to a whole block, driven by demand,
   desirability and land value.

   **Done** (15 Dec 2026), in `crates/world/src/lots.rs`:
   - **The road sets how far a lot runs:** 2 plots across on a street or
     lane, 4 across and 2 deep on an avenue, 8 across and 3 deep on a
     boulevard (`Game::lot_limits`). At the greatest demand, with transit,
     a lot on an avenue or boulevard takes the plots backing onto it too,
     through to the next road.
   - **Demand, desirability and land value** (`Game::push_for`) set how
     much of that a builder may take.
   - **Up before out:** a builder takes the smallest lot that holds what
     the town wants there (`Game::develop`), no taller than it would fill.
     No one office building holds more than 15-30% of the town's offices,
     nor less than 10% (or 2,000 jobs, since step 5), so a bigger city puts
     up bigger ones; homes go up for at most half the people waiting.
   - **The best office site goes first** (since step 5): of the sites on
     offer each tick, builders take the one that holds most, not the
     first they come to (`Game::offices_week`).
   - **What gets them:** offices in place of shops; apartment houses and
     towers in place of lower homes on avenues and boulevards (their people
     move in); either on empty plots; and busy rail-era rows, tenements and
     shops merging along the block face.
   - **The ground covered** is `Building::wide` x `Building::deep`, which
     sets the era's top (`plots::top_floors`) and the room. A whole block
     goes above half a block's height only on an avenue or boulevard with
     transit.
   - **When a lot's building goes,** its land is laid out as plots again,
     zoned as it was (`Game::break_up`).
   - **Balance:** 24 paired plain test games match item 5's in size and
     failures. Of 48 eager ones 12 fail, against 10 under the rules before
     floors and 17 with floors alone.
5. **The sim decides the floors:** each building gets its floors from its
   footprint, era, demand, desirability and land value, up to the era's
   top in part B's table. Its room (homes or jobs) follows from its
   floors and floor area, so a building holds as many as it looks as if
   it holds. Part A adds `Building::floors` for part B to draw, and the
   kinds that come earlier than now, starting with downtown office
   buildings from 1890 (the early skyscrapers). Part A adds them to part
   B's tables as they land.

   **Done** (15 Dec 2026):
   - **Floors** (`Building::floors`) are decided once, as a building goes
     up (`Game::floors_for`), so it never changes height as land values
     move. With the usual call for room it gets its usual floors; from
     there demand x desirability x land value (`Game::pressure`) takes it
     up to its era's top for its ground (`plots::top_floors`, part B's
     table). Neighbours get different heights, and a village under 2,500
     people builds little above the usual.
   - **Room** is floors x plots across x people or jobs a floor
     (`BKind::per_floor`: 10 in a tenement, 9 in apartments and towers, 8
     in offices). Low buildings hold about what they did. A tower across
     two plots holds 162-270 in the seventies (160-256 before) and up to
     360 from 2000. Houses keep a household's room, by level.
   - **Levels** are upkeep now, not size. A low building gains a storey as
     it rises a level where its era takes one; a tower doesn't.
   - **Offices from 1890:** on transit, on dear land, in place of shops or
     outright on an avenue, 5-8 floors. Until 1970 they fill a share of the
     town (2% of its people in 1890, 5% in 1930, 10% by 1970:
     `OFFICE_SHARE`), so in 1890 it takes a town of about 3,000 to get its
     first; from 1970 they fill whatever jobs it lacks, as before. None is
     built unless the town would fill three quarters of it. Office jobs no
     longer count as shops, which had kept new shops from opening once
     offices went up.
   - **Merged homes before 1970** can be rebuilt as apartment houses of up
     to 12 floors, where that adds a fifth to their room or more.
   - Tops for half and whole blocks: see item 4.
   - **Balance:** 24 paired plain test games match the old rules in size and
     failures (2 each). Of 48 eager pairs, 17 failed against 10, mostly
     1931-47: not enough to rule out luck (p 0.14), and no difference in
     people, jobs or money beforehand. Watch it.
6. **What a big building needs:** road and transit capacity, parking from
   the motor age, water pressure, fire ladders. Each is an era refit, so
   tall buildings feed the era-against-budget tension.
   **Done** (`needs.rs`). Kyle, 16 Dec: "Limit only" (it stops builders
   going higher; what stands never suffers), met by "Refits plus garages".
   Up to 6 floors a building needs none of it. Past that a builder stops
   at the lowest of four limits (`Game::height_limits`):
   - **Water pressure:** the share of what the plot wants that the works
     supply, times how up to date their pumps are: an era behind serves
     half the height past 6 floors, two a fifth, three none
     (`BEHIND_HEIGHT`). The waterworks gain a fourth refit (1950, booster
     pumps and high-pressure mains: 12,000 people). Works side by side now
     share a downtown's load, the cleanest first; before, each was counted
     alone, and no number of them kept up with a dense core.
   - **Fire ladders:** the same shares, by the most up-to-date station
     that reaches the plot.
   - **Roads and lines:** what the roads, streetcar and bus lines and
     depots within 8 units can bring in, less those on them now
     (`Game::access_left`). A line has room for 6,000 people a week, a
     depot too; a boulevard carries 360 cars. Before 1915 only lines and
     depots count. Full lines turn no one away.
   - **Parking, from 1918:** garages (`Service::Garage`, 2 by 2, 400 cars,
     for tall buildings within 6 units) and lots (30 cars a plot). Floors
     past 6 bring cars by the era's car share, half as many with transit
     at the door. A garage does for about three 30-floor offices; full,
     its fees pay nine tenths of its upkeep.
   Towers and offices that went up under their usual height for want of
   any of it (`Building::held_low`) are rebuilt once they can be served;
   otherwise towers and offices are never replaced, and one missing garage
   would have kept a downtown low for good.
   **Balance:** 72 paired test games: the same ones fail as under item 4,
   and the towns come out the same size within the noise (plain ones
   117 people fewer in 1970, standard error 95; 44 fewer in 2010, 90).
   A plot's card says how high builders would go there, where they stop
   and what to do; the Tall buildings overlay shows it over the town, and
   January's news names the worst of it every other year.

#### Part B: building design and variety, with era skyscrapers (Gemini)

1. **Modular era skyscrapers:** true-scale archetypes (podium, stepped
   shaft, crown or spire) fitted to the footprint, not one-plot boxes
   stretched. There is one for each era style, from the rail age on and
   not only from 1970 as now: 1895 Chicago steel frame in brick and
   terra cotta (style 0); 1928 Art Deco setbacks (style 1); the 1950s
   International slab and the 1960s glass box (styles 2 and 3); 1985
   Postmodern granite crown (style 4); 2005 on, tapered glass supertalls
   (style 5).
2. **5x building variety, seed-driven:**
   - Replace the small fixed variant tables (`BUILDING_VARIANTS = 8`,
     `LATER_VARIANTS = 6`, `WORKS_VARIANTS = 4`, `WIDE_VARIANTS = 4`)
     with **combinatorial parametric generation** keyed by each
     building's `(kind, style, footprint, floors, seed)`, with subtle
     per-building height and width variation, facade mirroring, and
     richer era brick, stone, siding, stucco and roof palettes.
   - Compose independent architectural axes per building class:
     **massing/footprint** (L-plan, T-plan, recessed court, bay-front,
     stepped setback) x **roof form** (gable, hip, mansard, gambrel,
     parapet, sawtooth, stepped crown) x **facade/fenestration**
     (arched, bay, ribbon, punched, curtain-wall) x **ground floor and
     trim** (porches, stoops, storefronts, awnings, balconies, cornices,
     rooftop water tanks and mechanical penthouses). The aim is 5x+ real
     silhouette and streetscape variety across homes, shops, mills,
     mid-rises and skyscrapers, without 5x duplicated model enums.
3. **Every building fitted to its footprint:** any front from 1 to about
   8 units and any depth from 1 to about 6, from one plot to a whole
   block, drawn to `Plot::foot` rather than as a fixed-size model at the
   plot's centre.
4. **Meshes made when first needed:** the engine still builds one
   `MultiMesh` for every model in `Model::all()` at startup (1,852 today:
   108 each of `Office`, `Tower` and `Townhouse`, 222 `Driven`). They are
   used only for buildings going up or burning. Combinatorial looks can't
   all be listed up front, so that pass needs to build a model's mesh
   the first time it's wanted. (Part 2 baked the settled buildings, but
   the MultiMeshes are still made for every model.) Then variety costs no
   startup time, as the baked squares already make it cost no draw
   calls.
5. **Far blocks that keep the silhouette:** a far building is one block
   at its model's widest walls. A setback tower needs one block for each
   stage, or it reads as a slab from across the city.

Part B can start now, on today's footprints (one plot, two merged, deep
plots) and kinds. `Building::floors` is in (part A, item 5):
draw that many. Bigger footprints are in too (item 4): up to 8 plots by
7, as `Plot::foot` gives them.

##### What part B builds against

**Footprints.** The world crate (`crates/world/src/plots.rs`):

- `Plot::foot` is the building's four corners: the two front corners on
  the road's edge first, then the two back corners (`foot[2]` behind
  `foot[1]`). `Plot::face` is the unit vector from the building toward
  the road, and `Plot::yaw()` turns a model's +Z front that way.
  `Plot::front` is the road edge, and `Plot::poly` the whole plot with
  its yard (convex, 3 to 6 sides). `Plot::corner` says which side a cross
  street runs along (0 none).
- Today a building's footprint is a 1-unit square (16 m) at the front of
  its plot. On a road drawn with Deep plots the plot is 2 deep, the
  building at the front and a yard behind; a roomy home builds half as
  deep again (`ROOMY_DEPTH` 1.5). Two plots merged are 2 x 1 along the
  street (`Building::wide` 2). On a bend the merged corners are a convex
  quad, a little off square.
- After part A: fronts of 1 to about 8 units, depths of 1 to about 6 (a
  whole Chicago block is about 6 x 12 units). `foot` stays a convex
  four-cornered shape with its front on the road.
- Taking width and depth in quarter units into the model key keeps
  meshes cacheable for the bake.

**Heights and density by era.** A building's era style is the decade it
went up in (`Building::style`, from `Game::style_now`): 0 before 1915, 1
to 1945, 2 to 1960, 3 to 1980, 4 to 2000, 5 after. What goes up in each
era today (`BKind`, with `era_rank` and room at level 1):

| Era style | Homes | Shops and offices | Works |
|---|---|---|---|
| 0, to 1915 | cottage 6, rowhouse 16, tenement 30 | shop 10; office from 1890 (merged plots), 80-128 | mill 40 |
| 1, to 1945 | detached 6, townhouses 21, apartment block 27 | store 16 | factory 50 |
| 2, to 1960 | garden apartments 42 | | |
| 3 on, from 1970 | apartment tower from 162 (merged plots) | office from 144 (merged plots) | |

Farms (8) stand in every era. `Building::floors` says how many floors to
draw, and room follows from them (part A, item 5). A house's size still
goes by its level (1 to 3).

The tallest each era builds, by footprint: starting values, which part A
tunes in balance. Part B should draw any floor count from 1 up to its
era's top.

| Era style | One plot | 2-3 plots | Half a block | Whole block |
|---|---|---|---|---|
| 0, to 1915 | 5 | 8 | 12 (from 1890) | 20 (from 1890) |
| 1, to 1945 | 5 | 12 | 30 | 60, with setbacks |
| 2, to 1960 | 4 | 12 | 25 | 40 |
| 3, to 1980 | 5 | 15 | 40 | 70 |
| 4, to 2000 | 5 | 15 | 40 | 70 |
| 5, from 2000 | 6 | 20 | 50 | 100 |

A whole block goes that high only on an avenue or boulevard with
transit. The models draw a floor 0.15 units high (2.4 m, a little squat
like the rest of the town), so 100 floors is 15 units. Towers and
offices are drawn with `Building::floors` (`Model::Skyscraper`); on two
plots that is three fifths of the table's figure with the usual call for
room, and up to all of it with a lot.

**How models get picked per plot.** In the art crate
(`crates/art/src/freetown.rs` and `models.rs`):

- `freetown::model(plot, year) -> Option<Model>` is the one place a
  plot's building becomes a model, with `homes_model` for looks by
  setting, corner and trade. It reads `Building`: `kind`, `style`,
  `level`, `wide`, `variant` (0-250 at random for shops and works,
  `home_variant` for homes), `setting` (waterside, hilltop, mill town),
  `roomy`, `suburb`, `loft`, `rooming`, `ruin`, `abandoned`; and
  `Plot::corner`.
- `Model` is a `Copy + Hash` enum with small integer fields.
  `Model::build()` makes its mesh with its front toward +Z, standing on
  the origin: a one-plot model within about ±0.5 in x and z, a merged
  one within ±1 in x. The one-plot models checked run 3,400 to 8,400
  vertices (a rowhouse; a cottage with its garden), and a merged tower
  26,000.
- The same `Model` key feeds: the bake (`settled_plot_instances`), the
  pass for buildings going up or burning (`dynamic_buildings`),
  `model_box` (where the abandoned marker floats), `add_ons` (porches
  and shopfronts when spruced up), `sign_at` (shop signs and emblems),
  `chimney_smoke`, `garage_drive` (`Model::Driven`, a home with its drive
  and garage) and the far blocks (`LodStyle`). A new generator has to
  serve all of them.
- Placement: at the plot's `centre`, turned by `Plot::yaw()`, at scale 1
  (a roomy home stretched to 1.5 deep). `stand()` seats it on sloping
  ground: its base height, and the stone skirt the shader draws below it
  through `Instance::ground`. Going up, it rises from nothing over
  `BUILD_SECONDS` (1.5 s) with dust. Abandoned, it sinks 8% and leans;
  burning, it's tinted.

**Drawing rules already in place.** Art `crates/art/src/chunks.rs`,
engine `godot-ext/src/chunks.rs`:

- Settled buildings, with their add-ons, parking lots and plot parks,
  are baked on worker threads into one mesh for each 12-unit square
  (`CHUNK_SIZE`; 24 until the drawing was made faster), all on the
  shared `surface.gdshader` material.
- **Full detail** for squares within 100 units of the camera itself
  (`FULL_AT`, the camera's height counted, with `LOD_SLACK` of 8 before
  dropping back): every building's whole `Model::build()` mesh, copied
  into the square's mesh (cached per model during a bake), with shadows.
- **Far blocks** beyond: one block for each building, worked out
  automatically from its model (the tight wall box, wall and roof
  colours, pitched or flat roof), 20-30 vertices, no shadows. New models
  get far blocks without extra work, as single blocks (part B item 5).
- Buildings going up or burning are drawn as instances, one `MultiMesh`
  per model, until they settle. Each then hands over to its square's
  next bake without a pop.
- A square rebakes only when its hash (`chunk_hashes`) changes. The hash
  covers each building's kind, level, wide, variant, style, roomy,
  abandoned, ruin, loft, rooming, suburb, setting, wear look, historic
  upkeep, garage and burn. Anything new that changes a look (floors,
  footprint, a new seed) must go into that hash, or the square won't
  redraw.
- Vertex conventions: the material code rides in the colour's alpha
  (`mesh::mat`; `GLASS` windows light at night; far walls never use
  `GLASS`, `LAMP`, `NEON` or `FLOOD`). Baked squares carry
  `uv = [seed, base_y]` and `uv2 = [wear look, flag]`. The shader does
  the wear looks (0 as built, 1 shabby, 2 run down, 3 boarded up, 4
  spruced up) and the hillside skirt, so a new model built from the
  shared materials gets them for free.
- Budget: Gemini's own measure (99373b8) was 46.65 M vertices (2.76 GB)
  for 18,661 buildings all in full detail. With full detail out to 100
  units (bbb4ed3), the 6,454-lot dense test city draws 31 of its 36
  squares in full, about 850 MB of building geometry. A building's
  full-detail vertices should stay about today's per unit of footprint,
  so a skyscraper on a whole block costs about what the houses it
  replaced did.

**Checking the look:** `--gallery "Model;Model" --gallery-at
x,z,step[,yaw[,per_row]]` stands models in rows for a shot (`--shot`,
`--view`, `--load`). The art crate's tests, `--free-selftest --seed 1`
(flaky on master too: compare before blaming a change) and Kyle's test
maps 1 and 47.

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

#### What stops a town today (measured 16 Dec 2026)

A staged city (2,700 plots, services all over, up to date and free),
played from 1885 to 2020 with one limit lifted at a time:

| Rules | People |
|---|---|
| Today's | 5,500 until 1945, 10,200 in 1955, 8,100 in 2019 |
| 8% a year more newcomers | no real change |
| Freight without limit | 14,700 in 1895, then no more until the 1990s |
| Newcomers and mills both at a yearly rate, freight without limit | 14,300 in 1895, 32,800 in 1955, then falling |

1. **Jobs and newcomers wait for each other.** Employers build only for
   people out of work, and newcomers come only for jobs already open.
2. **Freight.** Until trucks come, mills stand only within a depot's
   reach, and an 1885 depot carries a load of 120.
3. **Room and services.** The last run filled its zoned land by 1935;
   happiness fell from 0.8 to 0.3.

#### Kyle's calls for step 5 (16 Dec 2026)

1. **Size:** a plainly run town reaches about **50,000** by 2020 and a
   very well run one about **500,000** (3.9% and 5.6% a year from 300).
2. **Money:** "let's not optimize for money based on the auto players.
   leave it as is until I play test". So no rising costs in this step
   yet, and the test players' cash is no reason to change prices.
3. **Big services:** new buildings, "three size tiers for each".
   Expanding in place and a subway are issues for later.

#### Order

1. The growth rule, with export jobs for each era. **Done** (16 Dec
   2026, `growth.rs`):
   - One yearly rate, worked out each week: services (+1.1% with every
     home covered, nothing at 60% covered, a loss below that), the
     residents' happiness (up to +0.9%), landmarks (0.105% each at full
     draw, 0.6% at most), colleges (0.15% each, two at most) and a working
     airport (0.19%), times the era's pace (1.6 in the postwar boom, 0.2
     in 1931). (The rates as tuned in 4 and again with the offices after
     it; they were first 3.1%, 2%, 0.15% and 0.8%, 0.2% and 0.3%.)
   - A hamlet of 300 gets by without services; they count in full from
     1,500 people.
   - Newcomers come at that rate, and so do employers: jobs in mills and
     offices that wait for a site (`Growth::waiting`), more of them
     offices as the years go by (5% in 1890, 85% from 2000). None come
     while over 12% of the town's size in jobs stands unfilled.
   - The mills bar counts the employers waiting, the shops bar no longer
     counts offices as shops, and the homes bar's tooltip shows the rate,
     its parts and the service that's shortest.
   - 48 paired test games: plain towns average 4,660 people in 2010
     (3,177 before), eager ones 3,402 (2,280 before); 9 of 48 go bust
     under each rule, mostly different games.
   - On paper, from 300 people in 1885, a plain town comes to about
     51,000 by 2020 and a great one to about 710,000: high for the great
     one, to be tuned with the city-building test player (4). In play,
     freight and service sizes still hold towns far below that (next).
2. Freight that scales with the city. **Done** with 3: a goods station
   does the work of 5 depots and a freight terminal of 20.
3. Three sizes of each service. **Done** (16 Dec 2026, `sizes.rs`,
   `models/bigserv.rs`):
   - Police, fire, school, hospital, waterworks, sewage works and depot
     come small, middle and large: 1, 4 and 12 times the room (depots 1,
     5 and 20) and 1, 1.4 and 2 times the reach. Cost, upkeep and staff
     go up with the room, so a person served costs the same.
   - **Neighbours share the load.** Each station, school and hospital
     used to count everyone in reach as its own, so a second one nearby
     did nothing (one, two or four police stations all gave 17% cover);
     now the people are split between those that reach them. Sewage works
     on one system share too.
   - New limits for a small one, staffed in full: a hospital 5,000
     people, a fire station 4,000. They had none that worked.
   - Each bigger size has three looks (before 1930, to 1970, after),
     which follow its refits.
   - 48 paired test games (the test player builds only small ones): 3 go
     bust, 9 before; where both games reach 2010, plain towns average
     7,871 people (4,649 before) and eager ones 9,597 (3,218 before).
   - The staged city in 1890: 12,100 people with small services, 17,900
     with middle ones and 28,400 with large ones, its mills' goods
     getting away at 98%. After that its zoned land is full.
   - **Seen on the way:** from 1915 to 1929 a mill shipped by the better
     of rail and road, never both, so every town's freight sank to about
     65% around 1925 (changed in 4).
4. The city-building test player, and tuning to the two sizes above.
   **Done** (16 Dec 2026, `tests/city.rs`, `city_1885_to_2020`):
   - It lays out a grid, zones what the demand bars ask for, adds
     services, bridges, main streets, transit, depots and industrial
     estates as it grows, and buys land. It has money without limit. The
     plain one builds no landmarks, colleges or airport; the great one
     builds all it finds room for, and runs transit on every main street.
   - **Sizes in 2020** (maps 1 and 47): plain 56,992 and 57,705, great
     440,897 and 515,280.
   - **The yearly rate now holds past 1,500 people.** Open jobs used to
     pull people in on their own, whatever the rate said, so it hardly
     counted. Now they do that only for a hamlet.
   - **The rates** moved from what every town has (services, happiness)
     to what sets a great one apart (landmarks, colleges, the airport);
     the figures are under 1.
   - **Mills ship by rail and lorry together** (Kyle's call): lorries take
     what a depot or port leaves, up to all of it. A mill with only one
     of them still ends at 58% by rail or 85% by lorry, and its card says
     what would take the rest.
   - **Roads carry eight times as much** (`route::capacity`: a street 600
     car trips a week, an avenue 1,680): they were set for towns of a few
     thousand, and every street of a city stood jammed. The stadium's
     crowd and its parking went up eight times with them.
   - **Offices are what a plain city lacks after 1970:** most new
     employers want them by then, and they go up only on shop plots along
     an avenue, by transit, where land is dear. The mills bar's tooltip
     says so while office employers wait.
   - Laying or widening a street in a city of 92,000 takes about 0.1 to
     0.15 s, a third of what it did.
   - **Seen then:** the great cities were broad, not tall: of some 20,000
     homes, shops and offices, about 100 had 13 floors or more, and about
     15% of their people were out of work from 1970 on. (Fixed after the
     tick and drawing work: below.)
   - **The tick at the full size** (done after step 5, every result the
     same as before: four saved cities and twelve whole games):

     | People | Before | Now |
     |---|---|---|
     | 57,000 | 0.23 s | 0.08 s |
     | 309,000 | 1.9 s | 0.34 s |
     | 441,000 | 5.5 s | 0.8 s |
     | 516,000 | 6.8 s | 0.9 s |

     A tick has 4.5 s at 1x and 1.5 s at 3x, and the player's next change
     waits for a tick under way. Most of it went on looking through the
     whole city for what was next door: the nearest road, the lot
     alongside, the buildings around. Now the road network keeps an index
     until its shape changes (`Net::index`), and lots and buildings are
     found by where they lie (`lots::Joins`, `hazards::Near`). The steps
     that work out something for each building or service on its own share
     the cores (`par::map`), in an order that gives the same answer on any
     machine. Services look for staff among their nearest homes first. And
     when a lot goes empty, only the stretches of road that tried lots on
     that land are laid out again (about 35 of 8,400, where it was
     hundreds), those clear of each other at once (`plots::Laid::tried`).
     The first layout after loading still goes over them all (1.6 s).
   - Building a road at 516,000 takes 0.14 s (0.7 s before), and the lots
     shown while drawing one 0.11 s (0.69 s).
   - **Offices fill, and downtowns go up** (17 Dec 2026, after the tick):
     - **Why people were out of work:** each office took on staff as a
       shop does, by the shoppers living within 8 units, so a tower of
       3,900 desks among a few hundred homes took on about 100. A 2020
       city of 515,000 had room for 203,000 in offices and 29,000 at work
       in them, with 77,000 people out of work. Now an office takes on as
       many as its address draws (`Game::offer`: 40% of its room plus its
       desirability, times the times), and no longer counts against the
       shops beside it. Its card says when a poor street leaves floors
       empty.
     - **Big cities stopped building offices:** a new one had to hold a
       tenth of those standing, 20,000 jobs in a city of 200,000 office
       jobs, more than any one building holds. Now a tenth or 2,000 jobs,
       whichever is less (`OFFICE_PROJECT_MOST`).
     - **The best site goes first:** builders took the first store for
       sale they came to, and 574 of 731 offices stood at 6 floors, held
       down for want of parking. Now they look over all the sites on offer
       each tick, empty avenue plots on transit too, and build the one
       that holds most first (`Game::offices_week`).
     - **Sizes** (the landmarks, colleges and airport add less: above):

       | 2020 | Before | Now |
       |---|---|---|
       | Plain, maps 1 and 47 | 56,992 and 57,705 | 63,889 and 56,816 |
       | Great, maps 1 and 47 | 440,897 and 515,280 | 477,042 and 462,902 |
       | Out of work in the great ones, 1970-2020 | 12-15% | 0-8% (0% in 2020) |

     - **Height** (great city, map 47, 2020): office buildings of 10
       floors or more 135 → 220, of 20 or more 72 → 107, of 40 or more
       34 → 53; 280 office buildings hold 232,000 jobs (731 held 203,000).
     - **48 paired test games:** no more go bust (1 of 48 each way). In
       2010 plain towns are as big as before (6,977 against 7,013), eager
       ones 12% smaller (24,863 against 28,222), as their landmarks add
       less.
     - **Seen, not changed:** towers of homes are still few (40 to 67 in a
       great city), as homes go up fast enough by spreading out. In a
       plain city office employers still wait, as its main streets have
       no transit.
   - **Drawing at the full size** (done after the tick; the same picture as
     before but for what moves). Frames a second at 1600 x 960 from the
     usual height (60 units) on the laptop, and the longest wait between
     two frames at 3x:

     | City | Paused | At 3x | Longest wait at 3x |
     |---|---|---|---|
     | 516,000 (2020) | 3 → 41 | 1-3 → 29 | 3.2 s → 0.2 s |
     | 57,000 (2020) | 26 → 42 | 20 → 40 | 0.49 s → 0.07 s |
     | 1920 town | 33 → 41 | 25 → 37 | 0.29 s → 0.06 s |

     Every frame went over the whole city for its services, warning icons
     and sounds, and drew every street tree, lamp, hydrant and wisp of
     smoke in it; the roads were one mesh of 8 million triangles; and each
     tick made the lots, street furniture and night light again from
     nothing. Now:
     - What drawing and the panels ask of the whole town is worked out once
       for as long as it stays as it is (`EraCity::town_ver`,
       `godot-ext/src/fresh.rs`): a tick's on the tick's own thread, before
       it lands. Anything new that goes over every plot or service belongs
       there, not in the frame.
     - Lots and roads are drawn in 24-unit blocks (`LAND_SIZE`), each with
       a key of all it shows, and only those whose key changed are made
       again. Anything new drawn on a lot or a road must go into that key.
     - Things that stand still (services, shop signs, street furniture) are
       kept by block too (`lots::Layer`), and only those on screen and at
       least 2.5 pixels across are drawn. Far off, street trees are the
       woods' far-off ones.
     - Meshes are put together as Godot takes them off the main thread
       (`ReadyMesh`), and it takes in a few milliseconds' worth a frame.
     - The tick and the bakers share half the cores (`par::quietly`), so
       drawing has the rest.

     What's left of the waits at 516,000 is the few frames after a tick
     lands, as changed blocks go to the graphics card.
   - 48 paired test games of the ordinary player: 1 goes bust (3 before).
     Where both games reach 2010, plain towns average 7,459 people (7,871
     before) and eager ones 27,898 (10,348 before). Eager towns start
     slower: 1,704 people in 1900, 2,223 before.

## Order

1. **The sim at today's size, no gameplay change:** plots keep their
   road, neighbour maps, the tick on its own thread, then districts.
   Checked against today on maps 1 and 47.
2. **The map's size in the map, baked per-chunk meshes (dropping static
   building MultiMeshes) & camera-local traffic;** then the 512-unit
   region, its land past the edge, and land in rectangles.
3. **Real speeds,** retuning service reaches.
4. **Plots and buildings,** in two parts that can run side by side:
   - **A (Claude): plots by road, filled blocks, demand-driven
     density, merges and floors.** Under way.
   - **B (Gemini): 5x seed-driven building variety, buildings fitted to
     their footprints, and modular era skyscrapers.** Can start on
     today's footprints.
5. **Growth and the economy:** the growth rule, committed export jobs,
   scaled costs & regional services, balanced at city size with the new
   test player. **Done** but for rising costs, which wait for Kyle's
   play test.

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
6. **Who builds step 4 (15 Dec 2026):** Kyle: "Gemini will handle the
   buildings." Step 4 splits in two. Part A, plot sizes by road and
   density driven by demand, is Claude's, and waits for Kyle's go. Part
   B, building design and variety with era skyscrapers, is Gemini's.
   Part B's section lists what it builds against.

Sources for the Cities: Skylines figures:
[PC Gamer](https://pcgamer.com/cities-skylines-2-map-size),
[PCGamesN](https://www.pcgamesn.com/cities-skylines-2/tiles),
[VideoGamer](https://www.videogamer.com/guides/cities-skylines-2-map-size-buildable-area-tiles).
