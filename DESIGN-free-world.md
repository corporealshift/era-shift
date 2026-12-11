# A free world: no tile grid (stage 3, restarted)

Kyle, 8 Dec 2026, on the first road-graph milestone: "I want it to just
scrap the tiled map completely and go for the full cities skylines
approach ... start again from a deeper layer so that it redoes the map.
THEN it can do the non square plots."

So this replaces the tile grid itself, not just how roads are drawn. Work
is on the branch `stage3-free-world`, cut fresh from master. The earlier
branch `stage3-road-graph` (curves drawn over tiles, polygon lots on tile
anchors) is kept on GitHub as a reference: its spline maths, junction
geometry and lot cutting carry over, but not its tile bridge.

## What the world is made of

Positions are continuous, in metres-like units (one old tile is 1 unit,
so a house is still about 1 x 1). Nothing in the game state is a tile.

1. **Terrain.** A height field: heights sampled every half unit and
   interpolated between, like Cities: Skylines' heightmap. This is
   ground data, not a gameplay grid: nothing is built "on a sample".
   Building flattens the ground under roads and lots (a pad, blended at
   its edges).
2. **Water.** A sea level, plus rivers and lakes as shapes: a river is a
   spline with a width that carves its bed into the terrain; a lake is a
   polygon. Floods spread over the height field from rivers.
3. **Networks.** Roads and railways are spline graphs: nodes, cubic
   segments, junctions with rounded kerbs, lanes and lane connections at
   each junction. A segment knows its height along its length, so
   bridges, embankments, viaducts and overpasses are where the height
   leaves the ground or crosses water or another network.
4. **Plots.** Straight-sided polygons of 3 to 6 sides cut along roads,
   each holding at least a one-unit-square building facing its road
   (after the world is in place, as Kyle asked).
5. **Buildings and services.** Each stands on a plot (homes, shops,
   mills) or on a footprint polygon of its own (services, stations,
   parks), turned to face its road.
6. **Fields.** Things that are naturally fields (land value, pollution,
   noise, crime, service coverage, flood depth) are stored as coarse
   sampled maps for speed, read at any point by interpolation. They are
   the game's measurements, not places to build.
7. **Spatial index.** A bucket grid over the map finds what is near a
   point (plots, segments, buildings) quickly. It's an index, not state.

## The sim on that world

- **Traffic:** shortest paths on the lane graph, travel time from segment
  length and speed, junction delay from the lane connections, congestion
  per segment.
- **Access and growth:** a plot is served by its road; demand, land value
  and density read the fields at the plot. Merging becomes joining
  neighbouring plots on one road.
- **Services:** coverage by travel time along roads from the building.
- **Water and sewers:** mains and sewers run along road segments.
- **Costs:** roads and rails by length (and by bridge or viaduct length),
  plots and buildings by area. Exact prices wait on Kyle's answer.
- **Land:** owned land as areas (see the questions below).
- **Everything era-based** (eras, events, offers, the timeline, reports,
  finance) carries over: it doesn't depend on tiles.

## Milestones

Each ends playable on the branch (from milestone C on), with shots and a
short report.

- **A. The ground.** Height field and water shapes, map generation
  (coast, river, lakes, hills, woods) rebuilt for them, terrain and water
  rendered from them, camera and picking at any point. New save format.
- **B. Roads and railways.** The spline graph on the new ground: drawing
  tools with snapping, junctions, lane connections, grades, bridges over
  water and over other lines, elevated roads, bulldozing, costs by
  length. Vehicles drive the lanes.
- **C. Plots and buildings.** Polygon plots along roads (3 to 6 sides),
  zoning, buildings placed and growing on plots, services on footprints.
  The town grows again.
- **D. The sim on the graph.** Commuting and traffic on lanes, demand,
  land value and density from fields, services by travel time, finance.
- **E. Everything else ported.** Water, sewers, floods and levees, fire
  and crime, farms, streetcars and depots, the railway and its stations,
  events and offers, overlays, the minimap, the timeline.
- **F. Finish.** First, a full comparison of the two UIs: the tile
  game's (last on master before the merge) against the free world's,
  every panel, button, key, readout, window, sound and message, listed
  with what the free world has, lacks or does differently, and every
  missing feature brought over (Kyle, 9 Dec 2026). The list goes to Kyle
  before the work starts; anything that no longer makes sense in the free
  world is put to him as a question rather than dropped. The comparison is
  in UI-COMPARISON.md (done 9 Dec 2026). Known before it: the
  tile game's toolbar icons (redrawn for the
  free world's tools, new ones for raised, levee, buy land, pave and
  parking) and its demand meters for homes, shops and mills (Kyle, 9 Dec
  2026). Then the tutorial rebuilt on the new world (done; no demo
  town: Kyle, 9 Dec 2026, "don't need that since there's a tutorial"),
  walkers, undo, saves, performance, then balance (a full run from 1885
  to 2020 that buys land as it grows, and fixes for what it shows), and
  the open bugs: the toolbar running off the screen at 1600 px wide, and
  sewers that can't be removed. Then what was lost in the port (Kyle,
  9 Dec 2026: "I want those to be done too"):
  - the chime when a building is finished;
  - lettering on shop signs;
  - cars giving way at junctions;
  - street wear shown on the streets themselves, not only on its overlay;
  - kerbs that end bluntly, finished properly.

## Kyle's calls (answered 8 Dec 2026)

His words: "1. both 2. your pick 3. sounds good 4. keep em 5. keep em
all. I think lot merging is still an important dynamic. most lots should
still be small (they should encompass roughly one small building like
tiles did in v1)".

1. **Zoning:** both. Paint single plots, or zone a whole side of a street
   at once.
2. **Road costs:** by length. Bridges and raised roads cost extra; curves
   don't. Prices change with the era.
3. **Era roads:** road types arrive with the eras (dirt lanes and setts
   early, boulevards and expressways later). Early roads have tighter
   limits on how sharply they may bend.
4. **Land:** keep buying land in big squares.
5. **Scope:** port every system, lot merging included. Plots start small,
   about one small building each, as a v1 tile was; merging neighbouring
   plots on one road makes bigger ones.

New design calls go back to Kyle as questions.

## Kyle's calls (answered 9 Dec 2026)

- **Road capacity in the motor age:** first "Leave it as is" while Kyle
  played the build; then, the same day, "fix traffic". At the old
  capacities every 1885–2020 balance run (seeds 1–4) went broke between
  1937 and 1942 because every road jammed. Town roads now carry three
  times as much (lane 45, street 75, avenue 210, boulevard 360 car trips
  a month; the expressway stays at 1200). Dirt and setts, wear and
  widening still change what a road carries, so paving and upkeep still
  pull on the budget. Runs: ×1.5 and ×2 still went broke on every seed
  (1943–2015); ×2.5 and ×3 carried three seeds of four to 2021, ×3 with
  bigger towns (1,800–4,300 people in 2019) and money as tight (lows of
  $5–$162). Seed 3 still goes broke in 2014, slowly, with short commutes:
  jobs drain away, about a fifth of residents stay jobless and a third of
  homes stand empty from the 1940s. That is the late-game economy, not
  the roads; asked Kyle.
- **Parks** ("do we need parks? better parks?"; the scope's picks: "Go
  with its picks"):
  1. parks are drawn as their era has them: six looks (the town green,
     bandstand and promenade, playgrounds and ball fields, the municipal
     pool, courts and a jogging loop, the greenway's skate park and
     splash pad), three layouts each;
  2. the Park tool lays parks on plots: any empty plot, zoned or not;
     drag to paint, shift-click a whole side. Neighbouring park plots
     are one park, reaching 3 units plus its area (a plot about the old
     square's 4) up to 6. $250 a unit of area (price index), $4 a month
     a unit times the era's `TECH_UPKEEP`; always up to date, no staff,
     as strong as the services' budget. Park squares in old saves keep
     working and can still be brought up to date;
  3. a flood doesn't foul a park.
  With them: zoning a whole side leaves its parks and parking lots
  alone (one plot at a time turns them back); the bulldozer turns a park
  or lot back to an empty plot; the records map shows both. Balance,
  maps 1 to 12: parks on plots reach 2021 on 4, park squares on 6 (the
  rest go broke in the Depression after paying for the motor age's
  paving and refits); within the autoplayer's noise, where $10 on a
  park's price flips maps either way.
- **Power** (the scope's picks: "Go with its picks"):
  1. the town builds power plants (the Power tool, E; E again chooses
     another kind), 2 by 2 beside a road: coal from 1895 ($1,800,
     makes 1,500), hydro from 1910 on a street along a river ($3,000,
     2,500, no smoke), oil from 1950 ($3,500, 5,000), nuclear from 1970
     ($9,000, 15,000, $110 a month), gas from 1985 ($3,500, 5,000, a
     little smoke), wind and solar from 2000 ($4,000, 2,500, no fuel).
     Each needs staff; old and worn plants make less;
  2. a plant's lines reach along the roads (24 units in 1895, 60 by
     1945, twice that for hydro); plants whose lines meet are one grid.
     Buildings draw power (homes 1, shops 0.8, mills 1.5 a resident or
     job, times the era's use: a quarter in 1895, 2.5 by 2020); when a
     grid draws more than its plants make, every building on it browns
     out alike;
  3. the town sells power at 5¢ a unit (the ledger's "Power sales")
     and pays each plant's upkeep and fuel ("Power plants"): a
     well-loaded coal plant earns about $40 a month;
  4. from 1900 a building without power loses appeal, up to 0.35 for
     homes and shops by 1915 and 0.40 for mills (from 1905, fully by
     1920); before 1900 power is a bonus. A loaded save starts the clock
     in the year it's loaded. (Kyle, 10 Dec: "not providing power should
     drive cities to lose quickly. like 1920. not making it until 2000
     without power". It was up to a tenth over twenty years, and mills
     0.12 ten years later.) A town that never has power empties out;
  5. coal, oil and gas smoke counts in pollution within 5 units, as a
     mill's does;
  6. 1895–1915, once the town has 400 people and no plant, an electric
     company offers to build a coal plant at no cost, out of town. It
     keeps the rates (the town's own plants serve first), builds nothing
     more, can't be bulldozed; the Power tool on it buys it out for 60%
     of a new plant. It brings its own crew for the jobs no one in the
     town takes, so it always runs at full staff (Kyle, 10 Dec: "the
     company plant should bring its own staff if no locals take the
     jobs, or a warning should show to make it clear to the player why
     the power isn't working"). If the town buys it out, the crew stays
     on. A town plant below three quarters of its
     staff says so on its panel ("Short of staff ...: no one out of work
     lives within a commute of it") and in the news, once a year;
  7. wooden poles and wires along the streets that carry power, until
     the lines go underground in 1970; the Power overlay.
  Balance, maps 1 to 24, 1885–2020: 8 reach 2021, the mean year a run
  ends 1977. Without power on the same code: 10 reach 2021, mean 1984;
  reruns of that with tiny changes ($90 more reserve, an inert plant)
  give 9–11 and 1980–1984, so power is within the autoplayer's noise.
  Taking out the plant smoke, or the appeal loss, didn't lengthen the
  runs (means 1975 and 1974): also within the noise.
  With item 4 as it now stands: the autoplayer without power (no
  plants, the electric company turned away) collapses on every map,
  1914–1928, mean 1919 (on the old rule it lasted 1923–1996, mean 1944,
  none to 2021). With power, 7 reach 2021, mean 1971 (the same rule
  with a slightly different autoplayer gave 9 and 1974). The autoplayer
  now builds its own plant when the electric company's can't find hands
  (seed 19: the company's plant stood out of town with 0 of 18 staff;
  since then the company brings its own crew).
- **Airports** (the scope's picks: "Go with its picks"; Kyle: "have it
  make up imaginary airline companies for the planes too"):
  1. the Airport tool (A), from 1928: 8 by 2 beside a road, its field
     levelled to the street's height (refused where the site rises or
     falls more than 0.6), $5,000 (1885 dollars, by the price index;
     $7,580 in 1928), $50 a month (more as it's refitted, as other
     services), 30 staff.
     It's drawn as its technology has it: a grass field with a hangar
     and an office; paved runways, a brick terminal and a car park
     (1945); the jet runway, a glass terminal and the control tower
     (1970); the regional airport and its parking garage (1985). The
     tool again refits it, as other services;
  2. passengers: the town's residents and shop workers times the trips
     a person makes by air (0.005 a month in 1928, 0.02 in 1945, 0.05
     in 1960, 0.08 in 1980, 0.11 by 2020), times the economy, its
     staffing and how up to date it is. Each brings a tenth of a shop's
     worth of trade (visitors and business), and pays 25¢ in landing
     fees times the era's prosperity ("Landing fees" in the ledger);
     the airport's panel sets the fees against its upkeep;
  3. runway noise: homes beside the runway lose up to 0.12 appeal,
     shops half that, out to 1.5 units for the early planes, 2 from
     1945, 3.5 for the loud first jets (1970), 2.5 for later ones;
  4. the Airfield tool (I), from 1975: 4 by 1, $1,200, $6 a month, 3
     staff: light planes, fees on 0.006 trips a resident a month, and
     homes within 4 units gain up to 0.03 (the fly-in life);
  5. made-up airlines: twelve invented names, each with its own colours
     on the planes' tails and cheatlines, named for their era (Larkspur
     Air Lines or Aerial Transport before 1946, Airways or Skyways to
     1980, Air or Express after). One flies from the town, and another
     for each 150 passengers a month, up to four; the line-up changes
     about every fifteen years, with news when a new one starts. The
     planes go by era (a trimotor, a twin-prop airliner, a four-engine
     jet from 1970, a twin jet from 1985, light planes at the
     airfield): one waits on the apron for each airline, and
     they take off and land along the runway;
  6. 1946–1970, a town of 1,500 with no airport: Washington offers to
     pay half its first airport (accept or decline, as other offers).
  Balance, maps 1 to 24, the autoplayer building an airport once the
  town has 4,000 people and an airfield at 2,500, on the edge of its
  land: every map ends in the same year as without them (7 reach 2021,
  mean 1974). Of the four that built an airport, three were bigger in
  2015 (map 4, an airport in 1933: 5,216 people against 4,431; map 6,
  1933: 8,948 against 2,169; map 17, 1960 with the grant: 8,883 against
  7,925), and one that built it in 2009 a little smaller (4,389 against
  4,628); the three with only an airfield were 2–11% smaller. A first
  try, with the airport at $8,000 and the autoplayer building one at
  2,500 people as soon as it could, near the middle of town: the 1928
  airports (a loss each month, then the Depression) cost two maps their
  run to 2021 and left their towns half the size.
- **Refits** (Kyle, 10 Dec: "refits should be cheaper for everything.
  not the full price of building new"): bringing a service up to date
  costs a third of its build price for each era it catches up, and never
  more than two thirds, however far behind (it was the whole price for
  each era, as in the tile game). The waterworks' upgrades go by the same
  rule (they were $1,400 and $2,200, against $1,600 to build one).
  Balance, maps 1 to 24 (the autoplayer refits whatever it can afford
  each January): 7 reach 2021, as before, but not the same 7; the mean
  year a run ends 1979 against 1974. Eight maps last longer (three by
  40 years or more), six end sooner (map 6 in 1960, not 2021), ten end
  the same year: the autoplayer's usual scatter, a little to the good.
- **More kinds of homes and shops** (Kyle, 10 Dec: more variety in
  growable and special buildings, "send it all"). Part one, the buildings
  that grow, is looks only; the 24 balance maps run the same to the month
  (`looks.rs`; art in `models/homes.rs`):
  1. era styles by neighbourhood: some horse-age rowhouses are painted
     Victorian rows; most interwar houses are bungalows; some 1970s homes
     are garden apartments; some 2000s homes are townhomes. Houses on a
     street share two plans (`home_variant`), so a block reads as built
     together, and an old street keeps its look until a house is rebuilt;
  2. a shop or store on a corner before the motor age is a corner store
     with flats over it (`Plot::corner`, worked out from the roads, not
     saved);
  3. postwar stores whose sign says diner or drive-in look the part; the
     postwar trades gain a laundromat (barbers, hardware, video rental were
     already in);
  4. wear: the shader greys, streaks, flecks and boards up run-down and
     abandoned buildings, and freshens buildings on rich, full, well-kept
     streets, which also get porches (houses) and awnings (shops). The look
     rides in the instance's ground reach (`HUG + 10 * look`);
  5. the land: `Building::setting` (saved; old saves work it out on
     loading) puts cabins with boathouses by the water, mansions on high,
     dear ground (land value 0.65 and up) and mill housing within 3 units
     of a mill.
  Part two, landmarks the town builds (`civic.rs`; art in
  `models/civic.rs`), behind one Landmarks button in the Services group
  (Shift+B goes through them). Nothing changes unless one is built; none
  ever needs bringing up to date. Each has a draw by year (`civic::draw`)
  that scales what it takes and what it lifts, and upkeep that rises as
  the draw falls:
  1. grand station (3 by 2, on a street two units from the railway): a
     depot too, and newcomers by train; its draw falls with the car share
     and its upkeep climbs to more than double;
  2. courthouse (2 by 1, one to a town): land within six units worth up
     to 15% more; the county pays most of its keep;
  3. water tower (1 by 1, $300) with the town's made-up name
     (`civic::town_name`, from the seed): 3% more appeal;
  4. opera house (2 by 2): Kyle's "good always": slumps 1945-60 to under
     half, comes back 1975-95 to 135%;
  5. museum (2 by 1): the same arc a little later, to 150% by 2005 (and a
     glass wing);
  6. movie palace (1 by 2, from 1915): the busiest door until television,
     dark in the 1960s and 70s, a revival house from the late 1980s.
     Marquee and blade sign with a made-up name (`PALACES`).
  In its good years each pays its keep at the door and a little over; in
  a slump it costs the town. BALANCE_LANDMARKS=1 has the test player build
  one a year once the town reaches 2,500 people: it spends $15-18k on
  them before 1916, and 4 maps of 24 reach 2021 instead of 7 (mean end
  1968, against 1979). Asked Kyle whether they should be cheaper.
  Part three, five more landmarks, each of its years (art in
  `models/amenity.rs`; `Game::civic_month` closes and converts them):
  7. county fairground (3 by 2, until 1950): quiet but for August, when
     it takes $360 at the gate and the town is 10% more appealing; the
     state fair draws its crowds from 1940, and it closes in 1956 and
     frees its land;
  8. sanatorium (2 by 1, until 1945): care for the streets around it at
     60% of a hospital's, and patients' fees; from 1950 it is the town's
     hospital (`Site::sanatorium` keeps its look, with a cross and a wing);
  9. drive-in theater (3 by 2, 1948-80): fades from 1975 and closes in
     1988, freeing its lot; a picture on the screen and a neon name
     (`DRIVE_INS`) while it trades;
  10. stadium (3 by 2, from 1910, $9,000): its draw is the share of a
     game-day crowd (900 people times the car share) that the roads can
     bring: the room left on segments within 3 units, and 40 cars a
     parking lot within 4 (`Game::stadium_access`, kept in `Site::access`);
  11. lighthouse (1 by 1, $800, on a street backing on the sea or a
     lake, a quay behind it like a port's): 2% more appeal.
  With all eleven, BALANCE_LANDMARKS=1 builds about ten a map before
  1920: 2 maps of 24 reach 2021 (mean end 1964). The default runs are
  unchanged.
  Part four (`models/campus.rs`, `civic.rs`):
  - the college grows a building for each tech era (`Model::College`
    1-6): Old Main; gothic halls and a library (1915); dorms, "State
    College" (1945); a science tower, "State University" (1970); a
    computing centre (1985); an incubator and solar panels (2000). Its
    staff grows with it (`COLLEGE_STAFF`, 40 to 120), so it adds jobs as
    the century goes on; `cover` divides by `staff_needed`, not the
    kind's base staff;
  - 12. historic district (from the preservation law of 1966), painted
    over plots (`Plot::historic`; Kyle: "an area you paint"; it was a
    marker with a 5-unit reach at first, and old saves' markers become
    the plots within that reach on loading). $10 a plot (1885 money),
    free to take out; click, drag or shift-click a side, and a drag
    begun on a painted plot takes plots out. On a painted plot a
    building at least 50 years old is kept as built: it is not
    densified, restyled or merged, and wears half as fast; in fair
    repair it shows restored (wear look 4). Kept buildings' land is
    worth 0.05 more and costs $0.25 a month each in grants, and the
    town appeals up to 2% more, in full at 20 kept. The edge is a
    dashed plum line (`freetown::historic_edges`);
  - malls park true-size cars in their own lot (`GROUNDS_MALL_LOT`), and
    parked cars' glass no longer lights up at night.
  - a county fairground, a stadium and a drive-in are graded when built
    (`Game::lay_pad`; Kyle: "the fair grounds need to level the terrain
    when they get placed so that they make sense"). Each is level at its
    street's height at the middle of its front, flat 0.3 past its sides
    and back, with a bank no steeper than 0.3. Where the street climbs
    past, a stone retaining wall runs along the front (Kyle's pick over
    following the street's slope or refusing steep streets). The drawn
    ground steps under it (`Game::grade_look`): where the pad is lower,
    it is flat up to the street and the step drops away under the road;
    where it is higher, the ground is held at the street's height under a
    thick wall's grassed top. The models stand flat on the pad. The ways
    mesh's key takes in services, so building one redraws the ground at
    once.
  - moving vehicles (cars, trucks, wagons, streetcars, trains and their
    cars) pitch with the road: `Instance::pitch`, from the drawn height
    across a car's length (`freetraffic::HALF_CAR`). Roads are level
    across, so no roll; walkers stay upright (Kyle: "cars don't change
    based on the slope, so they look weird on a hill").
  - night lights (Kyle picked all three: lamps and headlamps light walls
    and cars, reach farther and aren't limited to the nearest 48;
    windows and shopfronts spill light onto the sidewalk; tail lights).
    `lamplight.rs`: street lamps by the curb on every street with a
    sidewalk on the town's land, `LAMP_GAP` apart (both sides on avenues
    and boulevards), gas until `ELECTRIC_LAMPS` (1905), then electric
    on arms. They and the windows' spill (out from a building's front
    wall; shopfronts brightest, dimmer without electric power) are
    splatted into one RG8 map over the valley (`glow`, `GLOW_STEP`
    0.125), redrawn when the lamps change and every six months. The
    surface shader reads it a little out along each surface's normal, so
    walls facing a lamp catch it, and fades it with height above the
    drawn ground, so it lights walls and cars but not roofs. Moving
    lights (headlamp pools ahead, red tail glows behind) are the 64
    nearest the camera, each with its own colour. Tail lamps are
    `mat::TAIL` (34), and cars', trucks' and fire engines' glass is
    `CAR_GLASS`, so it isn't lit at night like a window.
  - four quick fixes (Kyle: "Do all four"): window spill warmer
    (window tint squared) and stronger, homes give some when not full;
    the top bar breaks onto more lines between its figures in a narrow
    window (`fit_lines`), the side panel and toasts below it; the fire
    sound was already fixed (1e73a92); and `Net::merge_through` no
    longer joins the halves of a way left by a crossing taken up where
    they differ in tram track, sewer, paving or county, since one
    half's was lost or given to the other (Kyle: removing track lifted
    the streetcar line). Default balance identical 24/24.
  BALANCE_LANDMARKS=1: 2 maps of 24 build a district (1967), both do a
  little better; mean end 1965, 2 reach 2021. The default runs are
  unchanged.
- **The four rule changes flagged in milestone F:** "Yes to all four".
  They stay:
  1. the county lane can be widened where the town owns the land, and the
     town then pays its upkeep;
  2. Widen clears buildings on both sides of the road (the tile game
     cleared one side);
  3. "Wanted:" sits in the demand meter above the zoning tools;
  4. sewers are dug up with the Y tool.
- Questions A to D: "Go with your picks". Alt and a letter for each
  overlay; a key for every service; no R (services face their road by
  themselves); the College and the Port come back as the tile game had
  them. The port stands two deep from its street so its quays reach over
  the bank to the water: its street half must be dry and level, the
  water within a unit behind it.

## Milestone D: porting plan (8 Dec 2026, done)

Port the tile sim's core (crates/sim/src/lib.rs commute, lot_numbers,
migration, arrivals, growth, levels, aging; services.rs compute_services;
density.rs compute_land_value; merge.rs; finance.rs ledger) onto plots and
the way graph, replacing the stand-in `grow.rs`:

- `Seg.vol` (serde default; split copies it) for traffic volume.
- `route.rs`: graph over net nodes and road segments (not rail; no walking on
  expressways). Walk 2.0 min/unit, car 0.3 min/unit x way factor (lane 1.4,
  street 1, avenue 0.85, boulevard 0.75, expressway 0.35) x BPR congestion
  (caps: lane 15, street 25, avenue 70, boulevard 120, expressway 1200).
  Dijkstra over (node, walk|car); a plot or site reaches the net at a spot on
  its fronting segment (fraction along it).
- People: Building gets cap/occ/condition/streak/abandoned (tile capacities);
  plots get monthly state (employed, commute, access, desir, land value,
  pollution, coverage). Commute per home within 40 min, car share by year;
  car trips traced onto segment volumes. Migration, then three rounds of
  arrivals + growth a month, as the tile game. home_for by land value
  (cottage / rowhouse 0.35 / tenement 0.65; detached in the motor age).
- Services by response time (police 8, fire 6, school 10, hospital 12 min;
  horse 0.6 min/unit before 1915), capacity by load; parks by distance 3.
- Desirability and land value as the tile formulas, minus what comes in E
  (crime, water, sewers, floods, streetcars, malls, food).
- Levels by the tile requirements (streak 8/14 months); merging by the tile
  rules (kind kept, villas for cottages/detached, MERGE_P 0.04, 2 a month).
- Finance: the tile ledger (homes and business tax, wages, prosperity),
  street upkeep per unit by way, rail inside the valley, services; tax F6/F7.
- Calls to flag to Kyle: mills need the railway within 6 units until
  stations/depots exist (E); the valley rect stands in for owned land.
- Traffic drawing: spawn weighted by segment volume. HUD: population, jobs,
  unemployment, tax, demand meters; plot hover info with level blockers.

## Milestone E: porting plan (8 Dec 2026)

Kyle accepted D's stand-ins ("Yes to all, go on E"); E replaces each with
the real system. Port the rest of the tile game in steps, each committed
and playable, in this order:

1. **Crime and fires** (services.rs update_crime, ignition, fire_month,
   dispatch): crime as a stock per building, spreading between buildings
   within 2 units; fires start by the tile odds (winter worse), crews come
   from the nearest staffed fire station by road, fires spread to
   buildings within about 1.5 units (2 across a narrow street, never
   across wide roads or the railway), ruins stand two years. Fire stations
   unlock at 150 mill jobs or after a blaze. A town log for news.
2. **Stations, depots and freight** (rail_reach, freight): a depot is a
   service on the railway beside a road; mills need freight by depot (or
   lorries) instead of the 6-unit stand-in; passengers board at depots.
3. **Streetcars** (Streetcar tool, transit mode in routing): track laid
   along road segments from depots; a tram mode in the graph; homes on a
   line in the horse age get the tile bonus.
4. **Parking**: a plot use (zoning tool) that serves plots within the tile
   radius; replaces the stand-in so car-obsolete kinds get the full motor
   age penalty without it.
5. **Water and sewers, floods and levees** (water.rs, sewers.rs,
   floods.rs): mains and sewers along road segments from a waterworks or
   sewage works within reach; foul water and epidemics; the floodplain as
   ground below a height near the river; spring floods; levees as a way
   kind along the bank.
6. **Farms and food** (farms.rs): farm plots as fields with crops, the
   grain elevator, food share.
7. **Land** (land.rs): buy big squares as now in the tile game; upkeep and
   building only on owned land (replaces the valley stand-in).
8. **The later eras** (density.rs, merge.rs successors, modern.rs, wear.rs,
   malls.rs): apartments, townhouses, garden apartments, towers, offices,
   renewal and restyling; surfaces and paving, wear and repair, keeping up
   with the times; malls and town centres.
9. **Events, offers, finance and records** (events.rs, finance.rs bonds
   and insolvency, reports.rs, college, port): landmarks by offer, the era
   title cards, the timeline and reports.
10. **Overlays and the minimap** for the free world.
