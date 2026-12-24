# Era Shift

Screenshots, clips and sound samples, showing how the game has grown: <https://project.skwa.red/city-sim/>

A prototype city builder about retrofitting. You build a rail town in 1885.
In 1915 the motor age arrives, and nothing upgrades for free. Rail-era streets,
track and buildings stay as they are, and changing them costs money and
displaces the people who live there. The Depression follows in 1929, the
postwar boom in 1945, the modern city in 1970, the edge city of malls and
office parks in 1985 and the return to town in 2000.

This branch (`stage3-free-world`) is the free world: there is no tile grid.
The ground is a smooth height field with the sea, rivers and lakes carved
into it; roads and railways are curves you draw; along each side of every
street the land is cut into plots, and the town grows on them. The rules are
the tile game's, carried over (see the tile game's README on `master` for
their full detail; a tile there is about one map unit here). The tile game
itself, its saves and its macroquad front end are gone from this branch.

Rust, with a Godot 4 front end: a GDExtension (`godot-ext/`, via
[gdext](https://godot-rust.github.io)) owns the game and builds the scene,
camera, HUD and animation, with real lights, shadows, sky, SSAO and
animated water. It needs Godot 4.5 or newer.

## Run

```sh
sudo pacman -S godot           # Godot 4.7 on Arch; any 4.5+ works
./godot/build.sh               # builds the extension and copies it into godot/bin
godot --path godot             # play: opens on the main menu
godot --path godot -- --seed 7 # straight into valley 7
```

A plain start opens on the main menu over a fresh valley: Continue (the
saved town, if there is one), a new town (optionally a valley number: the
same number always gives the same valley), the tutorial, the controls
sheet, sound and music, and Quit. The tutorial is a guided first town in
ten steps (streets, a depot, homes, mills, shops, starting the clock, the
first families, an overlay, the reports, saving), each with its tool
pulsing on the dock; it moves on by itself when a step is done, and can
be left at any time. Esc steps back through panels and tools and, at the
last step, opens the menu, which pauses; any command-line flag goes
straight into a game.

Saves live in `~/.local/share/era-shift` (or `$XDG_DATA_HOME/era-shift`, or
`$ERA_SHIFT_SAVE_DIR`): five slots (`free-slot-N.sav`) and three autosaves
that take turns (`free-autosave-N.sav`, every five minutes of unpaused
play). F5 saves the town to its slot; F9 opens the Saves window, which lists
every save and loads any of them. Loading over an unsaved town, saving over
a different town, and starting afresh all ask first. Continue on the menu
loads the latest save. A save from before the slots (`free-world.sav`)
still lists and loads. Scripted runs (screenshots, the selftest) use a
temporary folder and never autosave; `-- --saves-run` checks all of the
above from a script (`--saves-shots DIR` for pictures).

`-- --free-selftest --seed 1` plays a few minutes of building purely
through injected key and mouse events (a street from the road's end, a bent
one over the railway, zoning a plot and a whole side, a police station
on its own key, bulldozing, undoing twice, an overlay by Alt and its
letter) and prints `ok` or `FAILED` for each. `-- --tutorial-run`
plays the tutorial through and checks each step comes up (with
`--tutorial-shots DIR`, a picture of each); `--tutorial` starts it, and
`--tutorial-step N` opens it at step N, for screenshots.

`-- --play-video` plays a game from scratch as a careful player would (the
menu, streets drawn one at a time, a depot, zoning by what the town wants,
services as it grows, a power plant and a park, thirty-five years at
speed) and quits; record it with
`godot --path godot --resolution 1280x768 --write-movie out.avi --fixed-fps 30 -- --play-video`
(at 960x576 its clicks miss the streets: scale the video down afterwards).

Flags for screenshots: `--seed N`, `--load FILE`, `--view yaw,pitch,dist,x,z`,
`--overlay N`, `--reports N`, `--hour H` or `--night`, `--month M`,
`--nohud`, `--nosigns`, `--shot FILE` (with `--shot-frames N`), `--speed N`
(start the clock), `--menu`, `--controls`, `--card`,
`--orbit x,z,dist`, `--follow-train` (the camera on the first train),
`--follow-ambulance`, `--view-at NAME` (over the first service of that name),
`--berths N` (the ports grown by so many berths and warehouses),
`--weather clear|overcast|rain|storm|snow` (shots are fair without it),
`--gallery "Model;..."` with `--gallery-at x,z,step[,yaw[,per_row]]` (models
stood in rows, for looking at art), `--gallery-lamps N` (their brake
lights and turn signals on) and `--gallery-roll` (their wheels turning),
`--raise SECONDS` (everything that far into being built). A town can be laid out and grown from the command
line: `--year Y`, `--ways`, `--zone`, `--zone-area`, `--services`,
`--trams`, `--parking`, `--lay-sewers`, `--lay-levees`, `--grow MONTHS`
(with `--keep-up Y`, `--later`, `--accept-offers`), `--river-flood`,
`--ignite`, `--burnout`, `--save-free FILE`; see `godot-ext/src/shots.rs`.
`--fps` prints the frame rate now and then, and the time of each redraw
of the ground and the ways.

A whole game by rule, 1885 to 2020, with no Godot:
`cargo test --release -p era-world --test balance -- --ignored --nocapture`
prints a yearly table (people, homes, jobs, money, demand, what was
built); `BALANCE_SEED`, `BALANCE_CSV`, `BALANCE_SAVE` and
`BALANCE_SAVE_AT=YEAR` pick the valley and keep the figures and the town.

## Controls

The same sheet is in the game on **F2**.

### Camera

| Keys | |
|---|---|
| **W A S D** / arrows | Pan (Shift: faster). **Q**/**E** or **,**/**.** turn the view. |
| **Mouse** | Right drag orbits, middle drag pans, wheel or **PgUp**/**PgDn** zooms; the mouse at the window's edge scrolls. |
| **Home** | Resets the camera. The minimap: click or drag to look there. |

### Tools — 1–7 open the dock categories

A category key opens its drawer and takes its last tool; pressed again it
cycles the unlocked tools inside it (Shift: backwards).

| Key | Category | Tools |
|---|---|---|
| **1** | Roads | country lane, street, avenue, boulevard, expressway; widen, pave, a county road in; kerb parking, parking lots, garages. |
| **2** | Zones | homes, shops, mills, farms, unzone (**U**): click a plot, drag to paint, shift-click a whole side of the street. |
| **3** | Transit | railway, run-round loop, engine shed, passenger and freight depots; streetcar track, bus lines; port, airfield, airport. |
| **4** | Utilities | power plant, waterworks, sewage works, sewer mains under roads, levees along banks. |
| **5** | Services | police, fire, school, college, hospital, park; grain elevator, mall. The same tool on one of its own kind brings it up to date; sized services come in small, medium and large (**R** cycles), and neighbours share the load. |
| **6** | Landmarks | the civic landmarks and historic districts. |
| **7** | Land | buy land (drag a rectangle out from the town's own), level ground. |

### Quick actions & tool options

| Keys | |
|---|---|
| **I** | Inspect — the default neutral cursor: click any building, service, plot or road. |
| **X** | Bulldoze (on the town's own land; the county keeps the way in and the railway). |
| **Right-click** | Tap to cancel or put the tool down. |
| **Esc** | Steps back: closes a panel, cancels the drag in hand, clears the inspect card, puts the tool down — and at the last step opens the menu, which pauses. |
| **Ctrl+Z** | Undo the last build, up to twenty of them and up to six months back: its cost comes back, and what it cleared comes back as it was; the town's growth since is left alone. |
| **R** | With the tool in hand: raised deck for ways; next size for a sized service; next power plant kind; next park kind; next kerb parking layout. |
| **V** / **T** | Bridge style (era-unlocked ones for the way in hand) / tunnel, with a way tool active. |
| **G** / **M** | Deep plots (deeper back yards on new lanes and streets) / parking meters (from 1935). |
| **Shift-click** | Puts a bend in a road, paints a whole street side, or parks both sides of it. |

### Time, money & overlays

| Keys | |
|---|---|
| **Space** | Pause and resume. **[** 1x (a month in 4.5 s), **]** 3x, **-** and **+** step between them. |
| **F6** / **F7** | Tax down and up. |
| **F3** / **F4** | The departments' budget down and up. |
| **F10** / **F11** | Issue and repay a bond. |
| **Enter** / **Backspace** / **G** | Accept or decline an offer, or view its site. |
| **O** / **Shift+O** | Next / last overlay: access, condition, desirability, occupancy, traffic, crime, pollution, police, fire danger, schools, water, land value, wear, all services, fire cover, hospitals, parks, sewers, power, needs, tall buildings. **Alt** and a letter shows one (again: off): Q access, W condition, E desirability, R occupancy, T traffic, Y crime, U pollution, I police, O fire danger, P schools, A water, S land value, D wear. |

### System & display

| Keys | |
|---|---|
| **F1** | Reports: the report card, the budget by line, people, services, and the town decade by decade. |
| **B** | The budget window. **Tab** shows or hides the alerts. **H** the whole HUD. |
| **F5** / **F9** | Save, the Saves window. |
| **F12** | Photo (to `~/Pictures/era-shift`). |
| **F2** | The controls sheet. |
| **F8** / **Shift+F8** | Sound, music. |
| **Shift+N** / **Shift+V** | Day and night, or always day; weather (rain, snow and grey skies), or always fair. Both kept between sessions. |

## Land and money

The town starts owning the middle of the map and the square where the road
in ends. It builds, zones, clears and keeps up only on its own land, and
buys more by dragging rectangles out from what it owns — each holding up
to a start square's area of new land, sides no longer than 4 to 1. The
first costs $20,000 (at 1885 prices) and each one after costs a quarter
more than the last; the county allows one purchase until 1915, three
until 1945, six until 1970, nine until 1985, twelve until 2000, and none
capped after that. Offers that bring a landmark (an asylum, a fairground,
steel works, a rail yard) put it on the town's own land; the state highway
is the exception, built by the state across the map.

Prices rise with the years (about 1.2% a year), and the town's income rises
with prosperity. Run short and the town is overdrawn (1% a month). Owe more
than $5,000 (at 1885 prices) and the creditors give a year's notice. If it
runs out, the town goes into receivership instead of ending: the services'
budget is held at half, the tax is raised to at least 12% and can't be cut,
and no bonds are sold until the town owes less than the notice line. Owing
past $15,000 (at 1885 prices) ends the town, as does losing most of its
people.

## Code layout

- `crates/world/`: the free world's game (no rendering). `ground.rs`,
  `water.rs` and `lib.rs` the land, sea, rivers and lakes; `net.rs` and
  `game.rs` the road and rail network and drawing it; `plots.rs` plots,
  zoning and buildings; `sim.rs` the monthly tick (people, jobs, commutes,
  growth, the budget); `route.rs` routing and congestion; `services.rs`,
  `sizes.rs`, `hazards.rs` services, crime and fire; `rail.rs` depots and freight;
  `utilities.rs` water, sewers, floods and levees; `farms.rs`; `land.rs`;
  `modern.rs` technology and paving; `wear.rs`; `malls.rs`; `finance.rs`
  bonds, credit and receivership; `events.rs` offers and landmarks;
  `records.rs` the books, records, report card and timeline; `saves.rs`.
- `crates/art/`: engine-agnostic 3D. `models.rs` the procedural low-poly
  buildings and vehicles; `freeworld.rs` the ground and trees; `ways.rs`
  roads and railways; `freetown.rs` plots, buildings and services;
  `freetraffic.rs` traffic; `freeoverlay.rs` the overlays.
- `godot-ext/src/`: the Godot front end (`EraCity` node). `lib.rs` the
  scene, camera, HUD, input and time; `free_ui.rs` the bottom dock, its
  category drawers and the top bar; `saves_ui.rs` the Saves window;
  `menu.rs` the menu and controls sheet; `reports.rs` the reports
  window; `shots.rs` laying out towns from the command line; `sound.rs`,
  `music.rs`, `dsp.rs` the synthesised sound and music.
- `godot/`: the Godot project (`project.godot`, `main.tscn`, `.gdextension`).
- `DESIGN-free-world.md`, `DESIGN-free-roads.md`: the free world's design.
  `DESIGN_NOTES.md` and `GAP_AUDIT.md` are from the tile game.
