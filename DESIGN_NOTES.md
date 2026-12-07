# Design notes and backlog

Ideas saved for later rounds. Items marked **(done)** are now in the game.

## Special events (offers you can accept or turn down) (done)

Offers appear when the town meets certain conditions, the way the college
endowment does. Each one is a gain now with a cost, often one that only shows
up in a later era. The player chooses whether to allow it.

- **Steel mill or big factory.** Lots of jobs and taxes, but heavy pollution
  and a fire risk that keeps growing.
- **Rail company's new line or yard.** Booms the area it reaches. Once cars
  arrive, it cuts the town in two: crossings delay traffic and the land beside
  it is blighted.
- **Streetcar company franchise.** Free transit now, but the company owns the
  routes. When cars come, it folds or sells out and the town is left with the
  track.
- **World's fair or exposition.** A burst of growth and fame, followed by a
  big cleanup bill and an empty fairground.
- **State asylum or prison.** Steady state jobs and money, but nearby land
  loses value.
- **Federal highway (later era).** Fast car access, but it bulldozes an old
  neighbourhood.

All six are in `crates/sim/src/events.rs`. Each comes once, pauses the game
with Accept / Decline, and lapses after six months. As built:

| Offer | When | Now | Later |
|---|---|---|---|
| Rail yard | 1890+, pop 400, a depot | 60 jobs; acts as a freight depot for mills within 6 | from 1915, -0.15 desirability within 2 |
| Streetcar franchise | 1890-1912, pop 500, under 12 tiles of track | ~40 tiles of track laid free along the busiest streets, no upkeep | company keeps fares; folds in 1916 and the town pays upkeep |
| Steel works | 1895+, pop 600, 120 mill jobs | 160 jobs, $0.30/worker a month | smoke within 7; raises ignition for neighbours |
| State asylum | 1895+, pop 700 | 50 jobs, $160 a month | -0.25 desirability within 4; sited far from the centre |
| World's fair | 1900-1913, pop 900 | 18 months: $450/mo, +120 housing demand, +0.12 desirability within 6 | $4,000 cleanup, derelict fairground blights within 3 until bulldozed |
| Federal highway | 1922+, car share 35% | a wide road across the whole map, paid by the state | every building in the row demolished, residents displaced |

## Other service ideas (not chosen yet)

- **(done)** Parks (N, $250): +desirability and a little less crime within 3.
- **(done)** Hospitals (M, 1900+, $2,200, $35/mo, 25 staff, ~1,500 residents
  each): contain epidemics. Typhoid, cholera and diphtheria (later influenza)
  start in crowded tenements, kill or drive out up to 30% of residents within
  3 tiles, and stigmatise the area for a year. Medicine improves in 1900 and
  1915.
- Not yet: water and sewer mains, a library or settlement house, traffic
  police and signals (1915+), garbage or street cleaning.

## Done in the polish round

- Fires burn the building itself over months, spread, are fought by crews,
  and leave scorched buildings or burned-out shells.
- Street surfaces by era: dirt and boardwalks, brick setts on main streets,
  macadam paving 1915-1922, asphalt on widened roads.
- Procedural sound (Godot build).
- Traffic queues; floating, hideable HUD panel.
- Ports need dockworkers; steamers call at staffed ports.
- Smoothed coastline; road bridges.
- Municipal running costs and a property tax lever (5-16%).
- The Depression (Oct 1929 to 1940) with a federal relief offer; the game
  runs to 1940.

## Done in the graphics pass

- Generated maps: coast, river, lakes, hills, forests; playability check.
- Eight building shape variants per type (four for mills and factories).
- Street furniture and country props; per-building colour jitter.
- Fire crews drive from the station and fight the fire on arrival.

## Done overnight (6–7 Dec 2026)

- Surface shader (`godot-ext/src/surface.gdshader`): every colour carries a
  material code in its alpha (`art::mesh::mat`), and the shader draws grass,
  dirt, sand, rock, setts, macadam, asphalt, paving, planks, brick, siding,
  stone, stucco, shingle, slate, tile, glass, metal, paint, concrete,
  ballast, tar roofs, foliage, bark and floodwater procedurally in world
  space. Smoke has its own soft shader.
- Vehicles rebuilt: four car bodies, stake trucks, horse-drawn wagons,
  clerestory streetcars, a 4-4-0 with tender, boxcars, hoppers and tank
  cars, motor pumpers and horse-drawn fire wagons.
- Detail: framed sash windows with sills, roof eaves, verges and ridge caps,
  survey stakes on zoned lots, pads under built lots.
- Elevation (earlier in the night): elevated roads, viaducts, overpasses and
  bridges in timber, iron or concrete by era.
- Floods and levees, view desirability, deck upkeep, ageing timber trestles
  (`crates/sim/src/floods.rs`).
- Seasons: snow and autumn colour, winter fire risk, `--month`.
- New gameplay video and screenshots 55–71.

## Where I stopped, and what's next

All work above is committed; tests pass (55 sim tests) and both front ends
build. Ideas in rough priority order:

1. Day and night: the 0.5 s-per-day clock is too fast for a light cycle,
   but a dusk pass (lit windows, street lamps, headlights) in the evening of
   each month could work. Windows already carry the GLASS code, so the
   shader can make them emissive.
2. Snow on the macroquad build (it has no shader; tint the terrain colours).
3. Water treatment and disease: a waterworks service, with typhoid near
   flooded or crowded wards. Pairs with floods.
4. Raising rail (viaducts for trains) and per-segment height control.
5. A third building style for 1940+ (see below).
6. The bridges showcase runs at a loss (it is a camera set, not a town);
   give it a budget that pays for its decks if it becomes a scenario.

## Still rough

- No third building style yet: the Depression is an economic era, not a new
  look. Next: streamline-moderne buildings and the post-war suburb (1945+).
- Motor-age buildings rarely reach level 3 in a shrinking town (they need
  full occupancy and the jobs aren't there).
- Renewal into the new style needs car-ready lots; the scripted retrofit
  rarely creates them, so rail-era buildings mostly decay in place.
- Sound is only in the Godot build.
- Elevated roads are straight drags with ramps at both ends; there is no
  per-segment height control yet. Rail can't be raised or cross water.
- The macroquad build draws hills and decks, but its mouse picking still
  hits the flat ground plane.
- Rivers on generated maps step diagonally (tile staircase), softened only
  by the corner smoothing. Rivers never cross the railway, and a lone hill
  tile next to new development becomes a one-tile ramp.
