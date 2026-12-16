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
pulsing on the toolbar; it moves on by itself when a step is done, and can
be left at any time. Esc in play brings the menu back and pauses; any
command-line flag goes straight into a game.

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
`--weather clear|overcast|rain|storm|snow` (shots are fair without it),
`--gallery "Model;..."` with `--gallery-at x,z,step[,yaw[,per_row]]` (models
stood in rows, for looking at art) and `--gallery-lamps N` (their brake
lights and turn signals on). A town can be laid out and grown from the command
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

| Keys | |
|---|---|
| **1-6** | Ways: country lane, street, avenue (1900), boulevard (1910), expressway (1950), railway. Click to start, click to end; shift-click puts a bend in. **R** raises the way onto a deck. Ways cost by length, more over water and on decks, rising with the years. |
| **7 8 9 0** | Zone homes, shops, mills, farms: click a plot, drag to paint, shift-click a whole side of the street. **U** unzones. **P** makes a plot a parking lot (motor age). |
| **Z F C V N M D Q G ' / S** | The services, each on its own key: police, fire, school, college, park, hospital, railway depot, port, waterworks, sewage works, grain elevator, mall. **B** goes through them one after another. Click beside a road on the town's land. The same tool on one of its own kind brings it up to date. Police, fire, school, hospital, depot, waterworks and sewage works come in **three sizes**: press the key (or click the button) again for the next, which does the work of 4 small ones, then 12 (depots 5, then 20), at the same cost for each person served. Neighbours share the load. The **college** is endowed by a benefactor once the town keeps 500 people with crime under 6% for two years; it draws newcomers and lifts the streets within 7 units. The **port** goes on a street along the shore, its quays reaching back over the bank to the water: it's a way into town, and mills within 6 units ship by water (from the start, and holding up better than rail once trucks come). |
| **T Y L** | Streetcar track along a road (again: take it up), a sewer under a road (again: dig it up), a levee along a bank. |
| **W J K** | Widen a road where it stands (lane to street, street to avenue from 1900, avenue to boulevard from 1910: the new way's price less a quarter back for the old, and it clears what the wider bed runs over; the county lane too where the town owns the land, after which the town keeps it up), pave a street to the era's surface, buy land (a whole square next to the town's own). |
| **X** | Bulldoze (on the town's own land; the county keeps the way in and the railway). |
| **O** / **Shift+O** | Next / last overlay: access, condition, desirability, occupancy, traffic, crime, pollution, police, fire danger, schools, water, land value, wear, all services, fire cover, hospitals, parks, sewers, power, needs, tall buildings (how near to the height builders want the town's services let them go). **Alt** and a letter shows one (again: off): Q access, W condition, E desirability, R occupancy, T traffic, Y crime, U pollution, I police, O fire danger, P schools, A water, S land value, D wear. |
| **Space [ ]** | Pause, 1x (a month in 4.5 s), 3x. |
| **F6 F7 F3 F4 F10 F11** | Tax down and up, the services' budget down and up, sell and repay a bond. |
| **Enter / Backspace** | Accept or decline an offer. |
| **F1** | Reports: the report card, the budget by line, people, services, and the town decade by decade. |
| **F5 F9 F12** | Save, the Saves window, photo (to `~/Pictures/era-shift`). |
| **Ctrl+Z** | Undo the last build, up to twenty of them and up to six months back: its cost comes back, and what it cleared comes back as it was; the town's growth since is left alone. |
| **F8 / Shift+F8** | Sound, music. **Shift+K**: day and night, or always day. **Shift+W**: weather (rain, snow and grey skies), or always fair; kept between sessions. |
| **Mouse** | Right drag orbits, middle drag pans, wheel zooms; arrows pan, Home resets. **,** and **.** turn; the mouse at the window's edge scrolls. The minimap: click or drag to look there. **Tab** hides the side panel, **H** the whole HUD, **F2** shows the keys. |

## Land and money

The town starts owning the middle of the map and the square where the road
in ends. It builds, zones, clears and keeps up only on its own land, and
buys more a square (16 units across) at a time, next to what it owns: dearer
for each one bought and as the years go on, with a cap on how many each era
allows. Offers that bring a landmark (an asylum, a fairground, steel works,
a rail yard) put it on the town's own land; the state highway is the
exception, built by the state across the map.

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
  scene, camera, HUD, input and time; `free_ui.rs` the toolbar, top bar and
  saving; `menu.rs` the menu and controls sheet; `reports.rs` the reports
  window; `shots.rs` laying out towns from the command line; `sound.rs`,
  `music.rs`, `dsp.rs` the synthesised sound and music.
- `godot/`: the Godot project (`project.godot`, `main.tscn`, `.gdextension`).
- `DESIGN-free-world.md`, `DESIGN-free-roads.md`: the free world's design.
  `DESIGN_NOTES.md` and `GAP_AUDIT.md` are from the tile game.
