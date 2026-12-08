# Era Shift

Screenshots, clips and sound samples, showing how the game has grown: <https://project.skwa.red/city-sim/>

A prototype city builder about retrofitting. You build a rail town in 1885.
In 1915 the motor age arrives, and nothing upgrades for free. Rail-era streets,
track and buildings stay as they are, and changing them costs money and
displaces the people who live there. The Depression follows in 1929, the
postwar boom in 1945, the modern city in 1970, the edge city of malls and
office parks in 1985 and the return to town in 2000; the game runs to 2020.

Native desktop game in Rust. There are two front ends over the same simulation
and the same procedural low-poly models:

- **macroquad** (`cargo run`): runs today. 3D by default; **G** switches to
  the old 2D tile view. Lighting is baked into vertex colours.
- **Godot 4** (`godot/`): the real-engine build. A Rust GDExtension
  (`godot-ext/`, via [gdext](https://godot-rust.github.io)) owns the sim and
  builds the scene, camera, HUD and animation, with real lights, shadows,
  sky, SSAO and animated water. It needs Godot 4.5 or newer; see below.

## Run

```sh
cargo run --release              # new game, 1885, a freshly generated valley
cargo run --release -- --seed 7  # the same valley every time
cargo run --release -- --demo    # the classic map with a ready-made rail-era town
cargo run --release --example mapgen -- 1 2 3   # print generated maps as text
cargo test --release             # headless sim tests
cargo run --release --example report            # headless 1885-1930 run of the demo town
cargo run --release --example report retrofit   # same, with a scripted 1916 retrofit
cargo run --release --example report services   # same, building police/fire/school/college
cargo run --release --example report services retrofit
cargo run --release --example report 3 steward long  # seed 3, the careful mayor, to 2020
scripts/seed-check.sh            # every scripted mayor on 5 seeds, to 2020
```

### Godot build

```sh
sudo pacman -S godot           # Godot 4.7 on Arch; any 4.5+ works
./godot/build.sh               # builds the extension and copies it into godot/bin
godot --path godot             # play: opens on the main menu
godot --path godot -- --demo   # demo town
godot --path godot -- --demo --skip-to 1920 --shot /tmp/city.png   # screenshot and quit
```

A plain start opens on the main menu: Continue (the latest save), the
tutorial, a new town (optionally a valley number: the same number always
gives the same valley), the demo town, the Saves window, the controls sheet
and Quit. Esc in play brings the menu back (and pauses); any command-line
flag goes straight into a game. The tutorial is a guided first town in
eleven steps (a depot, streets, homes, mills, shops, starting the clock, the
first families, an overlay, the reports, saving), each with its tool lit up
on the toolbar; it moves on by itself when a step is done, and can be
skipped. `-- --tutorial-run` plays it through from a script and prints each
step; `--menu`, `--tutorial` and `--controls` show those screens (for
screenshots).

The Godot build has the same tools, keys and overlays as the macroquad build
(the menu, tutorial and Saves window are Godot only).
Tested with Godot 4.7.2 (Forward+, Vulkan). `-- --selftest` plays the start
of a new game purely through injected key and mouse events (depot, streets,
zoning, clicking the 3x button, toggling an overlay) and prints what the sim
did, which is a quick check that picking and the HUD still work.

Other flags after `--`: `--seed N`, `--skip-to YEAR` (with `--offers accept|decline|ask`), `--overlay N` (0-9),
`--view yaw,pitch,dist,x,z`, `--shot file.png`. `--dense` shows the townhouses, garden apartments, towers and offices; `--load file.sav` opens a save file (for example one written by `SAVE_TO=file.sav cargo run --release --example report 4 steward long`).

The first build takes about a minute. Other flags: `--seed N`, plus
`--skip-to YEAR`, `--overlay Q..U` and `--shot out.png` (fast-forward,
take a screenshot and quit), which are mainly for testing.

## Controls

| Input | Action |
|---|---|
| Left drag | Use tool. Line tools draw an L; zoning, bulldoze and parking draw a rectangle. A tooltip shows cost and displacement first. |
| Right drag | 3D: orbit (rotate and tilt). 2D: pan |
| Middle drag, arrow keys | Pan |
| **,** / **.** | Rotate the camera |
| Mouse wheel | Zoom; **Home** resets the view |
| **G** | Switch between the 3D and 2D views (macroquad build) |
| **1** Road, **2** Rail, **3** Depot, **4** Streetcar | Infrastructure (streetcar track goes on existing roads) |
| **5** Homes, **6** Industry, **7** Shops | Zone empty land |
| **8** Bulldoze | Demolishes the building but keeps the zoning. Use it again on the empty lot to clear the zoning. |
| **9** Widen road, **0** Parking lot, **-** Remove track | Unlocked in 1915. Remove track takes up railway, or, dragged along a street, its streetcar track ($10 a tile): the street stays and the line's upkeep ($1.50 a tile a month) stops. Once cars take the riders, a tram line can cost several times its fares. |
| (Road over a street) | Paves it: setts or macadam ($60 a tile) any time, asphalt ($90) from 1915. See Keeping up below. |
| (Road over water) | Builds a bridge: $350 a tile. Bulldozing a bridge leaves water. |
| **G** Waterworks | Pipes water along the streets ($1,600, 10 staff). What it can do depends on the year it's built or upgraded: see Water and disease below. Use G on an existing waterworks to upgrade it. |
| **F** Farmland | Zone farmland ($1 a tile) along a country road. Farm families settle it: a farmstead every few tiles, fields of wheat and corn, pasture and orchards. Fields work up to three deep from the road. See Farming below. |
| **=** Expressway | From 1956. Drag a straight line (4 tiles or more): a limited-access road on a concrete viaduct over streets, rail and water. It carries ten times a wide road at about three times the speed, but cars get on and off only at its two ends and where it crosses a wide road (an interchange, with a green sign); any other street it crosses is cut. Nothing can front it. Costs the elevated road plus $250 a tile, and $4 a tile a month to keep up. |
| **J** Buy land | Buy the adjoining 16x16 parcel under the cursor. A new valley starts with the middle four parcels; tools only work on land the town owns (unowned land is shaded, and dimmer on the minimap). The first parcel costs $1,500 and each of the next dozen costs 15% more (the 13th about $8,000); after that each costs 3% more than the last. The county allows 4 purchases in the rail era, 10 by the end of the motor age and Depression, 18 by 1970, 28 by 1985, 40 by 2000, then no limit but the price: the 128x128 map has 60 parcels to buy. The town pays upkeep on roads and rail only in its home valley and on land it has bought; the county keeps up the rest. |
| **K** Mall | A shopping mall ($6,000, from 1956). See Malls below. Use K on a dead mall to redevelop it into a town centre ($5,000). |
| **;** Sewer | Lays a sewer under the streets you drag along ($30 a tile, small upkeep). It works once it reaches water (an outfall) or a sewage works. See Sewers below. |
| **'** Sewage works | Treats the sewage of the sewers beside it (from 1915, $1,800, 8 staff; 2x1, on the water). |
| **/** Grain elevator | Stores and ships the farms' grain ($1,100, 4 staff; beside the railway and facing a road). Farms within 14 tiles get 35% more for their grain, and when prices crash the elevator holds the harvest until they recover, so those farms never sell below 65% of the normal price. A timber elevator at first, concrete silos in the motor age. |
| **L** Levee | An earthen bank on open land ($60 a tile, small upkeep). Spring floods can't pass a levee: build them along the river to keep low ground dry. |
| **Page Up** / **Page Down** | Road tool: elevated / ground level (Godot build). An elevated road is dragged from one end to the other. Its deck ramps up from both ends and holds its height across rivers, valleys and the railway. Cost depends on height. Bridges are timber trestles before 1900, iron trusses until the motor age, then concrete. Lots don't front a raised road. An overpass has no level-crossing delay. With the **Rail** tool in hand, Page Up raises the railway instead: drag along the line (or across roads, a valley or water) and the track climbs gently onto a viaduct, brick and stone before the motor age and concrete after. Roads pass beneath with no level crossing, and the line can bridge a river. It costs $90 a tile plus $400 per unit of height, and the viaduct needs upkeep. The depot stays at street level. |
| **Z** Police, **X** Fire station, **C** School, **V** College, **B** Port | Services (must face a road; the big ones take several tiles: see Big buildings below). Police and Port are available from 1885. Fire stations unlock when the mills employ 150 people (or after a big fire). Schools unlock in 1900. A college has to be earned (see below). |
| **N** Park, **M** Hospital | Park ($250): nicer, safer streets nearby. Hospital (1900+, $2,200): contains epidemics in crowded districts. |
| **Tab** / **H** | Hide the side panel / the whole HUD (Godot build). |
| Mouse at the window edge | Scrolls the map (Godot build). |
| Minimap | Bottom left (Godot build): the whole valley with the view outlined. Click or drag on it to move the camera. |
| **F6** / **F7** | Lower / raise the property tax (5-16%, normally 10%). The revenue changes at once; residents feel the change over about a year. Each point above 10% makes the town less desirable; each point below makes it more so. |
| **F10** / **F11** | Sell $5,000 of municipal bonds / pay off the largest bond early. See Money below. |
| **F3** / **F4** | Cut / restore the budgets of the police, fire, schools, hospital, college and parks (100%, 75%, 50%). |
| **F1** | Town reports (Godot build; also a button in the side panel). Overview: a report card of what's going well and what needs seeing to, with charts of people, money, trouble and wear. Budget: income and spending each month, the money in hand and bonds owed, and last year's books against this year's so far. People: homes and jobs, how people get to work, commute time, jobless, vacancy and crime. Services: the share of residents each service reaches and how strong the cover is there, every public building with its technology, wear and staff, and the repairs and modernising waiting. Charts show the last ten years or everything since 1885; Esc closes. |
| **F8** | Sound on/off. All sound is synthesised: wind and birds, horses on the setts, train whistles, the town's bustle, motor hum and horns, fire roar and bell, and effects for building, bulldozing, offers and the new era. |
| **F5** | Save. The town goes to its own slot: the one it was last saved to or loaded from, else the first empty one of the five. When every slot holds another town, the Saves window opens to pick one. |
| **F9** | The Saves window (Godot build): five slots and three autosaves, each with its date, people, money and how long ago it was saved. Save into any slot (saving over a different town asks first) or load one; loading always asks first and says how many months of this town would be lost. The game autosaves every five minutes of unpaused play, taking turns over the three autosaves. Saves are gzipped (about 160 KB for a big town, from 11 MB) and carry a format version; a save from before slots shows as "Older save" and still loads. They live in `~/.local/share/era-shift` (or `$XDG_DATA_HOME/era-shift`, or `$ERA_SHIFT_SAVE_DIR`); scripted runs (`--selftest`, `--shot`, galleries, `--tour`, `--orbit`) use a temporary folder instead. In the macroquad build F5 saves to slot 1 and F9 loads the latest save after a second press. |
| **Enter** / **Backspace** | Accept / decline a special offer (the game pauses when one arrives). |
| **Space** | Pause / play |
| **[** / **]** (or **Tab**) | 1x speed (a month every 4.5 s, a year in 54 s) / 3x speed (a month every 1.5 s) |
| **Q W E R** | Overlays for the four lot numbers: Access, Condition, Desirability, Occupancy. While placing a building that isn't square, **R** turns it instead. |
| **T Y U** | Extra overlays: Traffic, Crime, Pollution |
| **I O P** | Police coverage, Fire danger, School coverage |
| **A S D** | Water, Land value (what lots are worth to build on), Wear (roads and public buildings waiting for repairs) |
| Side panel only | All services (average cover from the services the town can build now), Fire cover, Hospitals, Parks (Godot build) |
| **Ctrl+Z** | Undo the last build (also a button in the side panel, Godot build): the tiles go back as they were, people moved out of demolished homes move back, and the cost is refunded, land purchases included. The last 20 builds can be undone, each for six months after it was made. |
| Demand meter | Over the Zone tools (Godot build): Homes, Shops, Mills, each a bar from the middle. Green: the town wants more of that zoned; red: enough empty lots are already waiting. It reads the same numbers growth uses: families waiting for homes against empty lots and flats, shop places against people, and people out of work against open jobs. |
| **F2** | The controls sheet (Godot build). |
| **Esc** | Cancel the current drag; with nothing to cancel, the main menu (Godot build) |
| **Enter** | Restart after a collapse |

Hover over any tile to see its numbers in the side panel.

## Maps

The map is 128x128 tiles. A town starts in the 64x64 valley in the middle
(the demo town owns all of it, a new game the middle quarter) and can buy
its way out into the country round it, 16x16 parcels at a time. Saves from
the old 64x64 map load with their valley in the middle; the sea, rivers, the
railway and roads that ran off the old edge carry on to the new one.

Every new game generates a new valley from its seed (`crates/sim/src/mapgen.rs`):
the railway crosses at a random row with a road in from the west edge, the
sea lies along the north or south edge behind a ragged shore, most maps have
a meandering river, some have lakes, and noise lays out hills and forests.
Hills only rise on open land. Building clears the trees, but the hills stay:
streets and rails follow the ground, buildings stand on level pads with stone
foundations downhill, and ground that is too steep can't be zoned. Hills slow
traffic, horses most of all. `--bridges` builds a showcase of raised roads on
a generated map. A map is rerolled unless there is plenty of flat, dry land
near the road. The demo (`--demo`) keeps the original hand-made map, which
its scripted town and the balance reports are built for.

## Buildings and detail

Each residential and commercial type has eight shape variants and mills and
factories four, chosen per lot, so a street rarely repeats. Run the Godot
build with `--variants 1` (or 2, 3) to see every variant at a level. Streets
get gas lamps (electric after 1915), hydrants and benches, the railway gets
telegraph poles, and the countryside gets bushes, flowers and rocks.

**Big buildings.** Public buildings and landmarks take the room they need:

| Size | Buildings |
|---|---|
| 1 tile | police station, fire station, park |
| 2x1 | school (with its playing field), hospital (lawn, or a car park from 1945), waterworks (with its reservoir), sewage works, port (a quay along the water) |
| 2x2 | college, state asylum |
| 3x1 | rail yard (sidings along the line) |
| 3x2 | steel works (with its ore yard), fairground, mall (with its car park), town centre (with its square) |

The cursor shows the whole footprint before you build, red where it won't
fit; **R** turns a building that isn't square. If it doesn't fit with the
cursor at its corner, it shifts or turns to fit round the cursor. All of it
must be on the town's land, clear of buildings and roads, not too steep, and
no more than a gentle fall across (it stands level on one foundation). It
must face a road from any side (a port the water, a rail yard the railway).
Coverage, staff and water mains reach it from its whole frontage, so a big
building has a little more reach. Bulldozing any tile of it takes the whole
building; widening a road goes round it. Homes, shops and works stay one
building to a lot. Godot shots: `--footprints` puts every big building up
near the middle of town, and `--preview x,z,x,z --tool N` (with `--turn`)
shows a placement.

## Day and night

A day passes in about four minutes of play, independent of the calendar.
At dusk the gas lamps (electric street lights later) come on and throw pools
of light on the street, and windows light up room by room through the
evening; after midnight most go dark again. Gas light is warm and orange,
electric light whiter. Motor cars, streetcars and locomotives light the road
ahead. **K** switches between day and night and always day. The clock shows
in the top bar. For screenshots: `--hour 21.5` or `--night` (22:00); other
shots stay at midday.

## Water and disease

Until the town builds a waterworks, every home draws from a yard well with a
hand pump (you'll see the pumps by the walk). Typhoid and cholera come from
the wells. They are worse where mills foul the ground water and much worse
after a flood, when floodwater gets into the wells for six months.

A **waterworks** (G) pipes water along the streets: the mains run under the
roads, so a lot is served if it fronts a street within reach of the works
and isn't higher than the works can push water. Build it on high ground to
serve the hillsides. Each works supplies a limited number of people, and
each generation does more:

| From | Works | Water | Reach (road tiles) | Head | Supplies |
|---|---|---|---|---|---|
| 1885 | Steam pumping station and open reservoir | unfiltered: removes half the risk | 10 | 0.7 | 2,000 |
| 1900 | Slow sand filters and an iron water tower | filtered: 80% | 14 | 1.3 | 3,500 |
| 1915 | Filtration and chlorination plant with a concrete standpipe | treated: 95% | 18 | 1.7 | 6,000 |

An old works keeps its technology until you upgrade it (G on the works:
$1,400 to filters, $2,200 to treatment; upkeep rises a little). A flood over
an open reservoir fouls the town's water; filters cope better, and
chlorination nearly always does. Clean water can't stop diphtheria or
influenza: about a third of the epidemic risk is left for hospitals.

Piped water also makes homes more desirable, and by the motor age people
expect it. Hydrants on streets with mains help the fire brigade. The **A**
overlay shows who drinks what. `--water` (screenshots) builds and upgrades a
waterworks as the town grows.

**Where the water comes from.** A waterworks beside a river or lake draws
from it (its intake). One with no fresh water beside it sinks deep wells:
it supplies only 65% as many people, but nothing the town pours into the
river reaches it. The sea is no use for drinking.

### Sewers

Sewers (;) run under the streets. A network starts working once it reaches
water, where a sewered street meets the river, a lake or the sea (its
outfall), or once it passes a sewage works. Lots along a working sewer lose
their privies: their wells carry about half the risk, and crowding breeds
less disease.

The sewage has to go somewhere. Into the sea it goes away. Into a river it
fouls the water downstream (rivers flow east), thinning over a couple of
dozen tiles. Into a lake it fouls the lake. A waterworks drinking from
fouled water pipes it into every home on its mains: an 1885 reservoir
passes it all on, sand filters (1900) take out half, and chlorine (1915)
nearly all. So run outfalls below the intake, or from 1915 build a sewage
works on the water (') to treat what drains through it (it leaves 12%,
for up to 5,000 people). The Sewers overlay (side panel) shows sewered lots,
the sewers and the sewage in the water; a waterworks' tile info says
whether its intake is clean. `--sewers` (screenshots) lays out a sewered
street draining into the river above a waterworks, on a map with a river.

## Keeping up with the times

The main challenge is keeping the town current without going broke. The
two pull against each other.

**Services** (police, fire, school, hospital, port, waterworks) are built to
the technology of their day and fall behind as the years pass:

| From | Fire | Police | School |
|---|---|---|---|
| 1885 | horse-drawn steam pumper | foot patrols | one-room schoolhouse |
| 1900 | fire alarm telegraph, ladder wagon | telephone call boxes | graded school |
| 1915 | motor fire engines | motor patrol cars | high school with laboratories |
| 1945 | radio-dispatched engines and ladder trucks | two-way radio cars | consolidated school with buses |
| 1970 | computer dispatch and paramedics | computer dispatch and 911 | open-plan school with a gym and library |
| 1985 | hazmat units and thermal cameras | community policing, in-car computers | magnet school with computer labs |
| 2000 | GPS dispatch, community paramedics | body cameras, data-led patrols | STEM academy, a laptop for every pupil |

Hospitals go from infirmary to telehealth, ports from timber wharf to
automated container terminal. Parks (pool, sports complex, greenway and
skate park) and colleges (state college to tech incubator) modernise too,
from 1945. A modernised school from 1945 on runs buses (its catchment grows
by half), and families weigh schools 60% more by 1985.

An outdated service covers less: 60% of its coverage one generation
behind, 30% two behind, 20% three and 15% four. A fire or police station
that hasn't been motorised still turns out with horses in the motor age.
Use the service's tool on it to modernise: its build cost for each
generation it catches up. Modern equipment also costs more to run (10% more
at the 1900 standard, 25% at 1915, 45% at 1945, 70% at 1970, 95% at 1985,
120% at 2000). The waterworks
tops out at the 1915 treatment plant.

**After the Depression.** The postwar boom (1945) lifts the economy above
its 1920s level and a baby boom brings families until the mid-1960s; car
ownership climbs past 90%. The modern city (1970) cools the economy again
and puts every service built before it a generation behind. The long boom of
the 1980s and 1990s ends in the 2008 crash and a slow recovery. Incomes and
property values rise after the war (1.5x by 1970, 1.8x by 2000), so the
tax base keeps pace with dearer services. The UI takes on each era's look:
paper and brass, motor-age ivory and teal, postwar slate and orange, 1970s
brown and harvest gold, 1980s grey, teal and hot pink, then dark and blue
from 2000, with a title card as each era begins.

**Buildings by decade.** Houses, flats, shops and works keep the look of
the years they were built in: 1940s-50s Cape Cods, ranches, red-brick
garden flats, drive-ins and sawtooth plants; 1960s-70s split-levels,
concrete slab towers, strip malls and metal sheds; 1980s-90s vinyl houses
with front garages, stucco garden apartments, big boxes and mirrored
office parks; 2000s-10s flat-roofed boxes and townhouses, five-over-ones on
shopfronts, glass storefronts and distribution sheds. From the 1960s,
tired buildings two decade-styles behind are rebuilt in the current look.

**Malls.** A mall's pull rises from 1956 to 1975, holds to 1995, then
fades as shopping moves online. While it trades it employs up to 80, pays
the town leases and draws trade from main-street shops within 8 tiles (up
to 15% desirability); homes nearby like it. By about 2005 it's dead: it
sheds jobs and rent and blights lots within 4 tiles. Redevelop it (K
again) into a town centre: flats over shops round a square, 40 jobs and
10% more desirability for homes and shops within 5 tiles.

**Streets** start as dirt. Drag the Road tool over a street to pave it:
setts or macadam ($60 a tile) any time, asphalt ($90) from 1915. Widening a
road surfaces it with asphalt. Paved streets cost more to keep ($0.40,
$0.70 and $0.80 a tile a month). In the horse age setts are a small plus
for the lots along them. In the motor age dirt streets cut capacity by 30%,
slow cars by 40% and cost the lots along them up to 10% desirability;
setts are a smaller drag.

**Reputation.** A town that has fallen behind loses up to 10% desirability
for every home and shop, by how far its services lag (and, in the motor
age, how much of it is unpaved). In January of 1900, 1915 and every third
year the log lists what's out of date and what bringing the town up to
date would cost; the side panel shows the bill all the time.

**Wear.** Streets and public buildings wear out. A dirt street ruts in
about ten years, setts and asphalt last 25-30 (busy streets wear up to
twice as fast), a station or school in 30. Repair crews put it right each
month and their bill is the Repairs line of the budget. They follow the
department budgets (F3/F4): cut them and the wear builds up. A worn
street carries a third less traffic, slows cars and costs the lots along
it up to 8% desirability; a worn station or school covers up to half
less. Repaving a street or modernising a service makes it new again.

You can't afford everything. In the headless report across seeds 1-5 to
1940:
- doing nothing empties the town in all 5 (by 1927-1934);
- keeping everything current goes insolvent in all 5, and in 3 of 5 even
  with taxes, cuts and bonds;
- modernising the services, paving only the tram lines and busy streets
  and retrofitting for the motor age survives all 5 *if* the mayor also
  uses the levers (`prudent`: taxes, cuts and bonds when the outlook
  turns), with 1,180-1,550 people and $700-4,000 in the black. Without
  the levers it survives 1 in 5;
- the retrofit alone, with taxes pushed to 16% to pay for it, empties the
  town in all 5: high taxes drive people off.

## Money

The top bar shows the money, its trend (the average change over the last
six months) and where it's heading: "broke in 14 mo" when the trend will
empty the treasury within five years. The side panel's budget block lists
last month's income and spending by line (home and business taxes,
produce, fares; streets, railway, tramways, services, the town hall, bond
payments, overdraft interest), so you can see what is costing you. The
tooltip on a drag shows what it will add to the monthly upkeep. Streets
are the usual culprit: zoning more homes than people are arriving to fill
spreads the same taxpayers along more streets that all need keeping.

Warnings get louder as things get worse, each said once in the log and as
a message:
1. **The treasurer warns** when the trend will run the money out within
   two years. The money turns amber.
2. **Overdrawn**: below $0 the bank charges 1% a month on what's owed. The
   game pauses and the money turns red.
3. **Creditors' notice**: below -$5,000 the creditors give the town twelve
   months to get back above -$5,000. The game pauses and the top bar
   counts the months down. If time runs out, they take over. Owing $15,000
   or more ends the game at once.

Ways back:
- **Taxes** (F6/F7): revenue moves at once, but residents feel a new rate
  gradually, over about a year, so a short rise does less harm than a long
  one.
- **Taxes cost people.** Each point of felt tax above 10% sends 0.25% of
  residents away each month and cuts newcomers by 5%; each point below
  draws 5% more (up to 25%).
- **Bonds** (F10): $5,000 now, repaid monthly over ten years at the going
  rate (5% before 1910, 4.5% to 1929, 6.5% in the Depression). The town
  can owe up to 30 months of its income ($10,000 at least). F11 pays off
  the largest bond early if you have the cash.
- **Service cuts** (F3/F4): run the police, fire brigade, schools,
  hospital, college and parks on 75% or 50% of their budget. You save that
  share of their upkeep, but coverage weakens (to about 82% and 62%), and
  with it safety, fire protection and the desirability they bring.
- **Bulldozing** what costs more than it brings in: an empty street
  ($0.40-0.80 a month a tile), a tram line nobody rides ($1.50).

## Time

A step of play passes every half second at 1x (three a second at 3x). A
calendar month is three steps, so a year takes 18 seconds at 1x and the
seasons turn slowly. Settlers arrive and builders work every step, so the
town grows at the pace of play. The books, wear, fires, floods, harvests
and the calendar's events come once a month.

## How towns grow denser

There's no density zoning: you zone homes, and what gets built there
follows the land's value (shown in the tile inspector). A young town is
cottages on big lots strung along the roads, each with a fence, a kitchen
garden and a privy out back. Land gains value near a working depot (more
the closer), along streetcar lines, near shops and mills, among built-up
neighbours, as the town grows, and when people are looking for homes the
town doesn't have. When mill jobs go begging, builders put up workers'
housing by the mills.

| Land value | Rail era | Motor age |
|---|---|---|
| under 35% | cottage (6) | detached house |
| 35-65% | rowhouses (16) | detached house |
| 60%+ (car-ready lot) | | apartment block |
| 65%+ | tenement (32) | |

Nobody builds denser where desirability is under 35%. Full, well-kept
homes that have stood at least three years, on land now worth denser
building, are replaced a few at a time while people need homes (unmet
demand, or under 5% vacancy). The residents stay. So density spreads
out from the depot, the main street and the tram lines, and the edges stay
loose for a long time.

**Streetcar suburbs.** From 1888 (the electric streetcar), homes zoned on or
beside a streetcar line at least ten tiles from any depot, and away from
the mills, are built as suburban houses whatever the land is worth: two-
storey foursquares and bungalows with deep porches, set back behind a lawn
and a hedge. They hold 8 people instead of a cottage's 6, pay 35% more in
tax (clerks and their families), and are never replaced by rowhouses (deed
restrictions). Running a line out into open country and zoning along it
grows a suburb; in the motor age the detached house takes over.

**On foot.** Until the streetcar and the car, people walk: a job more
than about 20 tiles (40 minutes) from home on foot can't be taken without
a streetcar line or, later, a car, and the town's walkers fill the
sidewalks in numbers that follow how many walk to work along each street.

**Lot merging.** Every kind of building can grow onto the lot next door
(the two must stand side by side on the same street, both full and well
kept):

- *Shops and works* on dear land become an emporium or department store, a
  mill complex or factory works, holding a quarter more than the two did.
- *Homes grow by density*: where people are short of homes and land is
  worth something, two rowhouses, tenements or apartment buildings become
  one block (tenement block, mansion block, apartment court).
- *Homes grow by wealth*: on the town's most desirable streets two
  cottages, suburb houses or detached houses become a villa (an estate
  house in the motor age). It is a bigger house for fewer people, and its
  residents pay twice the usual tax. The households it displaces go
  looking for homes elsewhere.

Dense housing (rowhouses a little, tenements and apartments a lot) lowers
the land value of lots near it; shops and works don't. The rich keep their
distance, so villas and tenement blocks end up in different parts of
town. Bulldozing either half of a merged building takes it all down.

## Farming

The early town lives on the farms around it. Zone farmland (F) along a
country road and farm families settle it: a farmhouse and barn every few
tiles, the rest wheat, corn, pasture or orchard (chosen by the tile). Each
field feeds about 9 people, more on flat river silt and less on hills, and
needs hands:

| From | Hands a field needs | Yield | Farmstead |
|---|---|---|---|
| 1885 | 3 (horse teams, harvest gangs) | x1.0 | gable barn, windmill |
| 1900 | 2 (steel ploughs, reapers) | x1.3 | gambrel barn, wooden silo |
| 1915 | 1 (tractors) | x1.7 | concrete silo, tractor shed |
| 1925 | 1 (fertiliser, combines) | x2.1 | |

When machines replace hands they move to town and look for homes and work.
While the town can't feed itself, food comes in dear by rail and homes are
less desirable (up to 12% at 0% home-grown). This matters fully before 1900
and fades to a quarter by 1920, once refrigerated railcars and trucks bring
cheap food. The HUD shows "Food N% home-grown" while it matters. The town
earns on produce sold locally, plus a smaller price on surplus shipped from
a depot within 10 tiles (or by truck in the motor age). Farm families shop
in town, which helps stores within 12 tiles. An April flood ruins that
year's crop on the land it covers. September brings the harvest report.

Fields follow the year: winter stubble, ploughed in April, shoots in rows,
green, gold wheat cut and stood in shocks in July and August, corn standing
until October, ploughed again in November. Cows graze from April to
October, and haystacks stand through the winter. Plough teams, and later
tractors, work the fields in spring and at harvest.

## Seasons

The year turns: snow settles on roofs, fields and trees from December to
March (streets are cleared to slush), and the broadleaf trees colour in
October. Fires are about half again as likely in midwinter, when every
stove is lit, and less likely in summer. Floods come in April. `--month M`
with `--skip-to` starts in that month (screenshots).

## Rivers, floods and views

Generated maps with a river flood in some springs (April, about one year in
three). The water spreads from the river over low ground (below 0.35 above
the river, three tiles out, five in a great flood) until high ground or a
levee stops it. It lies for two months, damages the buildings it reaches and
floods some residents out. Once the town has seen a flood, homes on the
floodplain are less desirable. Homes up the hillside or by the water get a
desirability bonus for the view.

Raised decks cost upkeep each month: timber $2 a tile, iron $1.20, concrete
$0.80. Timber trestles wear out after about thirty years. You get a warning
first, then spans start to give way. A flood can carry off an old timber span
over the river. Rebuild by dragging the elevated road over it again; in a
later era that gets you iron or concrete. Hover a tile to see a bridge's age
or whether it is on the floodplain. `--flood` forces a great flood at start,
for screenshots.

## How it works

- **Growth.** Zoned lots grow buildings when a connected road reaches them and
  there is demand. Roads count as connected if they reach the map edge or a
  depot on the railway. Homes are built when people arrive and can't find a
  place to live. Mills are built when the town needs jobs, and they need a
  depot within 6 tiles. Shops are built when there are enough residents nearby.
  Each lot gets the building type of its era: rowhouses, tenements, mills and
  shops before 1915; detached houses, factories and stores after.
- **Commutes (aggregate traffic).** Each month every home sends its residents
  to the nearest open jobs over the road graph, within a 40-minute budget. They
  can walk, take a streetcar (5-minute wait, then fast), or drive once they own
  a car. Trips load the road tiles they use, and each tile's travel time follows
  a BPR curve against its capacity (narrow 25, wide 120). Streetcars run in the
  same lane as cars, so they get stuck in the same jams. After 1915, trucks
  carry a growing share of freight by road to the map edge.
- **Lot numbers.**
  - *Access*: how close jobs (or workers) are, mixed with the home's actual
    employment rate.
  - *Condition*: age wears it down, rent pays for upkeep, and empty buildings
    rot until they are abandoned.
  - *Desirability*: access + condition − pollution − congestion − nearby crime,
    plus a streetcar bonus. After 1915, rowhouses, tenements and shops without
    parking (a lot within 3 tiles, or a wide road out front) lose desirability.
  - *Occupancy*: the share of a building's capacity that is filled.
- **Services.** Each service costs money to build, has monthly upkeep and
  employs staff, who commute like anyone else. A service works only in
  proportion to the staff who can reach it. Coverage is a response time over
  roads: horse-drawn (0.6 min per tile) before 1915, motorised after. Motorised
  is faster in free flow but slows down in jams.
  - *Police* (8 min): deters crime. One station can look after about 1,000
    people; past that its effect is spread thinner.
  - *Fire* (6 min): puts out fires and stops them spreading.
  - *School* (10 min, about 300 pupils): matters more and more from 1900 to
    1915. It lifts desirability for homes and keeps youths out of trouble.
    After 1915, detached houses without a school nearby lose appeal.
  - *College*: earned, not bought. A benefactor endows one once the town keeps
    500+ residents with resident crime under 6% for 24 consecutive months; a
    bad month resets the count. The tooltip shows your progress. In practice
    that means police coverage, jobs for everyone and no derelict blocks. Once
    built, it raises desirability within 7 tiles, and each staffed college
    draws 3 extra settlers a month.
  - *Port* ($1,500, $15/mo, 20 dockworkers): from 1885, on the waterfront of
    the south coast or the harbour inlet. It connects its streets to the
    outside world (as a depot does) and gives mills within 6 tiles freight
    access. Shipping freight declines only slightly once trucks arrive, much
    less than rail. Shops within 8 tiles get extra customers.
- **Crime** is a level that builds up and fades in each building (it moves
  12% of the way toward its target each month). The target rises with
  unemployed residents, vacancy, neglect, goods to steal (shops, mills),
  crowded tenements and crime nearby (it spreads). It falls with occupied
  buildings watching the street and with school coverage. Police coverage
  scales the target down, by up to 60%. Crime lowers desirability, vandalises
  buildings (faster decay) and adds arson risk. Abandoned buildings become
  crime magnets.
- **Fire.** Every building has a monthly chance of catching fire. The chance
  is highest for mills and factories, then tenements, and lowest for detached
  houses. It rises with neglect, nearby industry and crime. Volunteers put out
  25% of fires; fire coverage raises that to 95%. A fire that isn't put out
  destroys the building and can spread to neighbours, especially in dense
  rows. It can jump a narrow street but never a wide road or rail. Residents
  who are burned out move to vacancies or leave town. Burned lots stay charred
  for 18 months before anything regrows.
- **Vacancy spiral.** Unemployed people and people in undesirable homes leave.
  Others move to better vacancies. Empty buildings decay, which raises crime and
  lowers the desirability of everything around them.
- **Era shift.** The game warns you from 1911. In 1915 car ownership starts
  ramping to 70% by 1930 and truck freight to 85% by 1929, and the game pauses
  so you can react. Level crossings slow cars down.
- **Retrofitting costs.**
  - *Widen road*: $150 per tile. It also takes the frontage on whichever side
    of the street is cheaper for the whole drag; those lots become verge.
  - *Demolition*: residents get $25 each in compensation, and they move into
    vacancies elsewhere in town or leave.
- **Budget.** Taxes come from residents (scaled by desirability) and filled
  jobs, plus streetcar fares. Every piece of infrastructure has monthly upkeep.
- **Collapse.** The town collapses if it owes more than $5,000, if population
  falls below 30% of its peak (once the peak has passed 400), or if fewer than
  50 people live there after 1895.

## Code layout

- `crates/sim/`: the simulation (no rendering). `lib.rs` has the world, tools
  and monthly tick; `traffic.rs` has the multimodal Dijkstra and congestion
  curve; `services.rs` has services, ports, crime and fire; `water.rs`
  waterworks and wells; `farms.rs` farmland and food; `floods.rs` spring
  floods and levees; `wear.rs` wear and repairs; `finance.rs` the
  ledger, bonds, service budgets,
  warnings and the creditors' notice; `land.rs` parcels and annexation;
  `modern.rs` technology generations and paving; `malls.rs` malls and
  town centres; `wear.rs` wear and repairs; `tests.rs` has the
  headless tests.
- `crates/art/`: engine-agnostic 3D. `models.rs` holds the procedural
  low-poly buildings and vehicles; `terrain.rs` the ground, coast, roads and
  rails; `scene.rs` places buildings (they rise when built, weather with
  condition, smoke and burn); `anim.rs` animates traffic from sim volumes.
- `src/main.rs`, `src/view3d.rs`: macroquad front end
- `godot-ext/src/lib.rs`: Godot front end (`EraCity` node): HUD, era
  themes, minimap, edge scrolling; `icons.rs` draws the tool icons
- `godot/`: Godot project (`project.godot`, `main.tscn`, `.gdextension`)
- `DESIGN_NOTES.md`: backlog of ideas for later rounds
- `examples/report.rs`: headless balance report
- `examples/cashgap.rs`: how early spending plays out in the demo town,
  with and without the recovery levers
