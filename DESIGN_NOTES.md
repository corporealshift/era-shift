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

## Done in the day-and-night and water round (7 Dec 2026)

- Day and night on a real-time clock (`art::daylight`, K toggles, `--hour`,
  `--night`): lit windows per pane (seed in UV.x from `to_array_mesh`),
  LAMP material, pools of lamplight from the 48 nearest lamps and
  headlamps (`light_pools`), glow.
- Water (`crates/sim/src/water.rs`): wells and hand pumps, waterworks in
  three generations (1885 reservoir, 1900 filters and tower, 1915
  treatment plant) with mains along the roads, reach, head and capacity;
  upgrades with G; waterborne share of epidemics; floods foul wells and
  open reservoirs; desirability, hydrants, Water overlay (A), `--water`.

## Done in the trees and farming round (7 Dec 2026)

- Broadleaf trees rebuilt: smooth-shaded lumps (`Mesh::lump`) on a trunk
  with fork limbs and twigs inside the crown; each tree has its own autumn
  colour; bare limbs in winter (LEAVES fragments discarded).
- Farming (`crates/sim/src/farms.rs`): Farm zone (F) and BKind::Farm; crops
  by tile (`crop_of`); hands per field fall 3/2/1 (1885/1900/1915) and
  released hands become housing demand; yields by soil (slope, height,
  river silt) and tech; food share and a desirability penalty that fades
  1900-1920; produce income in `budget`; floods ruin crops; farm shoppers
  boost stores. Farmland links through farmland up to three fields from a
  road. Art: farmsteads by era x 4 variants, corn plants, wheat shocks,
  cows, orchards, haystacks, fences, plough teams, tractors;
  CROP_GRAIN/CROP_ROW materials coloured by the `season` uniform. Wild
  flowers only bloom April-September.

## Done in the organic density round (7 Dec 2026)

- `crates/sim/src/density.rs`: per-lot `land_value` (depot, tram,
  shops, mills plus labour shortage, built-up neighbours, town size,
  housing pressure, desirability); `home_for` picks Cottage / Rowhouse /
  Tenement (Detached / Apartment in the motor age); `densify` replaces
  full, well-kept homes (age 36+ months) on rising land, at most 4 a
  month, while demand is unmet or vacancy is under 5%. New BKind::Cottage
  (cap 6, successor Detached). No density zoning, as Kyle asked.
- Balance: the demo town is about the same size as with the old
  dense-by-default rule but spread over about three times as many
  buildings; the passive full-game test town ends 1930 with $7.4k; the
  services report ends 1940 at +$11k.
- Possible follow-ups: a Land value overlay; lot merging (two cottages
  making way for one apartment block); suburbs at the end of tram lines
  (streetcar suburbs) as a distinct cottage variant.

## Done in the keeping-up round (7 Dec 2026)

Design goal (Kyle): "the main challenge of the game will be keeping up
with eras and maintaining the budget ... the two should be in tension."

- `crates/sim/src/modern.rs`: service technology (`Tile::tech`, which
  replaces `water_tech`, with a serde alias), `behind`, coverage by
  `BEHIND_EFF`, horses for unmotorised stations, `modernise_cost`
  (`Op::Modernise`, which replaces `UpgradeWater`), `TECH_UPKEEP`; road
  surfaces (`Tile::paved`, `Op::Pave`, `road_surface`), paving costs and
  upkeep, motor-age capacity, car cost and desirability by surface;
  `backwardness` and `BACKWARD_DESIR`; `modernise_bill`; January news.
- Report modes `modern` and `selective` (see README for the 5-seed
  results). Tuned so selective keeping-up plus retrofit is best but tight.
- Still loose: the rail era piles up about $40k by 1915 whatever you do;
  the tension there is mild (the 1900 refits are cheap). If that's wanted
  tighter: raise rail-era service costs or add wear (condition) to
  infrastructure that needs spending to hold.
- Front ends: macroquad shows none of this yet (no inspector text).

## Done in the playtest round (7 Dec 2026)

Kyle's playtest: he ran out of money ("I think I placed too much
farmland?"), the months went by too fast, taxes were the only lever and
pushed things around too quickly, and insolvency came with no warning.

Why a real player goes broke while the report's mayors end the rail era
rich (`examples/cashgap.rs`, demo town, old build):
- The demo town is laid out for free (`demo_town` sets $1e9, then resets
  to $21,000) and still loses about $300 a month for its first four years:
  the whole street grid, tram lines, depot and port cost upkeep from day
  one while taxpayers trickle in. Doing nothing, it bottoms out at $10.6k in
  1889. The scripted mayors spend nothing in that trough; their services
  and paving come later, out of the surplus.
- A player spends early, when they have the most cash and the most to do.
  The same eager spree as in `cashgap.rs` (more streets and homes, a tram
  line, paving, a waterworks, park and police, farms: $11.3k) went
  insolvent in Feb 1888 on the old build. That's three years, about 18
  seconds at the old 1x, with no warning before the game ended.
- Extra homes don't bring extra people. Growth is limited by arrivals, so
  120 more lots and their streets ($4.7k) left the town $16k poorer by
  1900 than doing nothing: the same taxpayers, more street to keep.
- Farmland was not the culprit. 300 tiles plus a lane paid for themselves
  by 1893 (farm hands pay business tax and cost no municipal upkeep).
- After 1890 a fixed town on a fixed footprint has nothing left to spend
  on, so the scripts pile up money.

Changes:
- Calendar: `World::step()` is the front end's unit (2 a second at 1x); a
  month is `STEPS_PER_MONTH` = 3 steps. Arrivals and `growth()` run every
  step; everything else stays monthly (`tick()` still means a whole month,
  so tests and reports keep their meaning). Towns reach their size in about
  a third of the calendar time, which shrinks the demo's early trough (the
  passive demo now bottoms at $17.4k).
- `finance.rs`: the `Ledger` by line; `trend`, `months_to_broke`;
  `Alarm` (Falling, InTheRed, Notice); 1%/month overdraft interest; a
  12-month creditors' notice below `INSOLVENT_AT`, game over only when it
  runs out (or at `RUIN_AT` = -$15k); bonds (`BOND_SIZE` $5k, 120
  months, rate by era, credit 30 months of income); service budgets
  (100/75/50%, scaling upkeep and staffing of the budgeted services);
  `tax_felt` follows the set rate at 15% of the gap a month.
- Farmland $1 a tile; `Plan::upkeep` and the tooltip show what a drag adds
  to the monthly upkeep.
- With these, the eager spree bottoms at $2.8k; spending all $16.5k dips
  to -$2.4k (warned in March 1885) and recovers on its own, and with bonds
  or cuts never goes below zero.

Still loose, for a later round:
- (Done, see "wear and taxes that bite".) Taxes were nearly free in a
  healthy town: whoever a high rate drove off was replaced.
- The rail era is richer than before (passive demo $85-99k by 1915, was
  $58-70k), since the town fills sooner. The service-building strategies
  are lower ($27-37k, was $37-48k) because they build more sooner. The
  "add wear to infrastructure" idea from the last round still stands.
- `demo_town` is still built for free. If players start there, a smaller
  starting grid (or charging it against a larger purse) would teach the
  upkeep lesson more gently.

## Done in the UI, land and eras round (7 Dec 2026)

Kyle's asks, relayed from his other session: the build preview clipped by
hills, a better tools UI with a picture per tool and a different colour
scheme that changes with each era, edge scrolling, a minimap, buying
adjoining land with rising prices and per-era caps, and the eras after
1940.

- Build preview drapes over the terrain (4x4 per tile, no depth test).
- Toolbar grouped Build / Zone / Services / Clear with drawn icons
  (`icons.rs`, 22 pictures tinted by the theme); collapsible, scrolling
  side panel; tooltips say why a locked tool is locked.
- Era themes (`UiPalette`): rail paper and brass with a serif, motor ivory
  and teal, postwar slate and orange, modern dark and blue; a title card
  and fade when an era begins.
- Edge scrolling (12 px, only with focus and after the mouse has moved);
  minimap (192 px, click or drag to move the camera).
- Land (`land.rs`): 16x16 parcels, the middle four owned at the start,
  $1,500 then x1.3 a parcel, caps 3 / 6 / 9 / none by era. The map is
  still 64x64: "no limit" means the whole valley. A bigger world means
  making W and H runtime values (about 290 uses) and retuning mapgen; it
  is the obvious next step if players run out of valley.
- Eras: postwar boom (1945) and modern city (1970), game to 1980. Two more
  service technology generations; economy 1.12 then 0.97; baby boom
  arrivals 1946-1965; car share to ~92%.

What the long report says (seed 1, `report 1 long prudent services
selective retrofit`): a careful but static town (it never zones new
land) holds about 1,300-1,500 people through the boom and goes insolvent
around 1971, with taxes at 16% and bonds piling up. Population, not
spending, is the problem: the boom's arrivals have nowhere to work. A
real player would annex and build. Worth playtesting before tuning:
- whether the late eras need growth hooks (suburban zoning, highway
  interchanges, shopping centres) so expanding pays;
- whether the rail and tram lines' $166 a month of upkeep with almost no
  fares should prompt the player, or fade on its own;
- no building style yet for 1945+ (still motor-age models).

## Done: wear and taxes that bite (7 Dec 2026)

Kyle's calls on the two open questions: "infra can wear out, and taxes
should drive people away + reduce growth rate".

- `wear.rs`: `Tile.wear` on streets and services. Life by surface (dirt
  120 months, setts 300, asphalt 360; services 360), up to 2x for traffic.
  Crews repair 1.25x the month's wear at full budget, scaled by the
  department budget (F3/F4 now cut repairs too); the cost is the ledger's
  Repairs line. Effects: road capacity -35%, car time +50%, frontage
  desirability -8%, service coverage -50% at full wear. Building, paving
  and modernising reset wear.
- Taxes: `tax_leave` (0.25%/month per felt point over 10%) in departures;
  `tax_draw` (5% per point, 0.5-1.25) on arrivals.
- A first pass charged by traffic up to 3x with dear asphalt repairs; it
  sank every motor-age strategy. Making dirt the short-lived surface puts
  the cost on the rail era, as intended, and gives paving a payoff.

5 seeds to 1941 after the change: passive demo $65-79k by 1915 (was
$85-99k), still collapses by population 1927-1934. Selective + retrofit
survives 1/5 without levers, 5/5 with the prudent mayor ($0.7-4.0k).
Modern + retrofit: 0/5, 1/5 with levers (a second ends $8.6k in debt).
Retrofit with 16% taxes: 0/5, by emigration.

## Done: eras to 2020, building styles, malls, schools (7 Dec 2026)

Kyle: "there's some fun to be done with later eras past 1980 too ... a
building aesthetic that we can use to shift from 40s and 50s to 60s and
70s, and again from 80s and 90s into the 2000s and 2010s. plus the move to
malls, then away from them. and maybe schools and other amenities change a
lot during those eras too".

- Eras: Edge city (1985), Return to town (2000), game to 2020. Seven
  service generations (`TOP_TECH` 6); upkeep up to x2.2. Parks and colleges
  modernise from 1945 (`tech_floor`). Economy: long boom, 2008 crash, slow
  recovery. `prosperity()` lifts the tax base after 1945 (1.5 by 1970, 1.8
  by 2000): without it a town founded in 1945 couldn't pay its way at all.
- Styles: `Building.style` from `style_now()` (0 pre-war, 2-5 by decade);
  `Model::House/Block/Retail/Works(style, variant, level)` in models.rs.
  `restyle()` rebuilds tired buildings two styles behind from the 1960s.
- Malls: `malls.rs`. Pull curve 1956-2012, jobs and leases scale with it,
  main-street drain, dead-mall blight, redevelopment into `TownCentre`.
- Schools: buses widen catchment from tech 3; school weight +60% by 1985;
  `Model::SchoolGen` 1945 / 1970 / 1985+.
- UI: six palettes. Godot `--later` gallery, `--set-year` with `--month`,
  `--tour-speed`. Report: `late` (demo town founded 1945), `grow`, malls in
  the services mayor. `World.founded` delays the ghost-town check.

5 seeds to 1941: unchanged (the levers strategy survives 5/5, the rest
fail as before). Past 1941 the scripted mayors don't get far: from 1885
the careful mayor goes insolvent around 1944-1952 (it holds taxes at 16%,
which now costs people, and never cuts dead tram lines); the demo town
founded in 1945 lasts to 1966-2006 (3 of 5 past 1990) and none reach
2020. None of them builds a mall (they never have $9k spare) or grows (the
town always has vacancies). So the later eras are untested by a strategy
that plays them well; they need a playtest, and the scripted mayors would
need to remove tram lines, cut taxes back and expand to be a fair check.

Limits:
- A mall is one tile with a big model, not a real footprint.
- Only the motor-age kinds (house, flats, store, works) take decade
  looks; rail-era kinds built late keep their own. Services other than
  schools keep their old models.
- The 64x64 valley runs out of land to buy by about 1970.

## Done: multi-tile buildings (7 Dec 2026)

Kyle: "seems like we need to make it so there can be buildings that cover
multiple tiles next. many of the existing things should be multi tile too".

- `footprint.rs`: a building's anchor tile keeps its `Kind::Service`, staff
  and tech; the rest are `Kind::Annex(anchor)`; `Tile.foot` holds the built
  size (so it can be turned). `SKind::footprint()`: school, hospital,
  waterworks, port 2x1; college, asylum 2x2; rail yard 3x1; steel works,
  fairground, mall, town centre 3x2; police, fire, park 1x1.
- `service_site` (player: owned land) and `offer_fit` (landmarks: the
  company buys its land) try the turned way first, then shifts round the
  cursor, then the other way. Refusals: off the map, not owned, not clear,
  too steep, falls more than 1.2, no road (port: water, rail yard: rail).
- Frontage-wide: `around()` for connection, coverage (`response`), water
  mains; `frontage()` for access; commuters map an annex to its anchor.
  Bulldoze clears the footprint; widening skips services and annexes (it
  used to swallow a one-tile service, and cut big ones in half); orphaned
  annexes are cleared in `refresh_network`.
- Art: `scene::layout` puts the main model on the footprint's biggest square
  (scaled, 1.35x taller at 2x2), facing the side with most road, and
  `Model::Grounds` on the rest; ports and rail yards repeat their model
  along the frontage. One plinth under the whole footprint. Pads run
  seamlessly across it. Godot: footprint preview (red if refused), R to
  turn, the bulldozer highlights the whole building.

5 seeds to 1941 (old -> new): passive collapses on all 5 (unchanged); the
levers strategy (selective + retrofit + prudent) survives 5/5 (unchanged;
1940 money $1.2-4.9k vs $0.9-5.9k); selective + retrofit without levers 3/5
(was 1/5; not traced, likely the wider reach from a whole frontage); modern and
modern + prudent fail on all 5 (as before); retrofit + prudent collapses on
all 5 (unchanged). The first run lost the levers strategy two seeds: the
scripted mayor's 2x1 schools didn't fit at their fixed spots in a built-up
town, and widening cut the waterworks. It now looks up to 3 tiles round.

Left as one building per lot, on purpose for now:
- Homes, shops, mills and works grow lot by lot (the organic density
  work). Big zoned buildings (a mill or a big box covering 2-3 lots) would
  need lot assembly: a building buying out its neighbours as it levels up.
  That's the natural next step if Kyle wants mills and big boxes bigger.
- Depots (stations) are road-and-rail network nodes; a multi-tile station
  would need platforms in the rail network.

## Queue from Kyle (7 Dec 2026)

Kyle: "maybe some kind of reporting screens to see how the city is doing?
queue the other things too. all of those are good ideas". In order, with a
commit and report after each: 1) bigger map (done, below), 2) overlays for
land value, coverage and wear, 3) reporting screens, 4) sewers and river
water intakes, 5) streetcar suburbs then raised rail, 6) 1930s farm crisis
and grain elevators, 7) lot merging.

## Done: pedestrians (7 Dec 2026)

- The sim already had walking as a travel mode: the commute search walks
  at `WALK_MIN` 2 minutes a tile within `COMMUTE_BUDGET` 40 minutes, so
  without a streetcar or a car people can only take jobs within about 20
  tiles on foot (those beyond go unfilled, and their workers jobless).
  The walk share is in the reports. New: `Tile::walkers`, the people
  walking along each street a month (commutes on foot and walks to the
  streetcar), filled in by the same trace as `riders`.
- Art: `VKind::Walker(look)` in `anim.rs`. Walkers keep to a sidewalk
  (lane +-0.4) at 0.14 tiles a second, don't queue with vehicles, start
  and turn by `walkers` flow, and live 12-32 s. Their number is
  `flow / 40 + pop * (0.2 + walk share) / 60`, capped at 220, so the
  rail-era town is full of people on foot and the motor-age one thins
  out. `Model::Pedestrian(look * 2 + stride)`: rail-era coats and
  bowlers, long skirts and big hats, a workman, a girl; motor-age suits
  and fedoras, cloches, shirtsleeves, a boy. The motor-age look phases in
  from 1915 to 1925. Two stride frames, about four steps a tile.
- Not done: walking to shops and errands isn't in the sim (only
  commutes); the "errands" share of walkers is visual.

## Done: every property can expand; wealth and density (7 Dec 2026)

- `merge::mergeable` is now every kind but farms. Three paths in
  `ready_to_merge`:
  - Shops and works: land value 0.5+, 90% full.
  - Dense homes (rowhouse, tenement, apartment): land value 0.4+, 90%
    full, and the town short of homes (demand 10+ or vacancy under 3%).
    Rowhouses merge into a "tenement block" (mansion-block model).
  - Wealth (cottage, detached, suburb house): desirability 0.6+ and land
    value 0.45+, at least half full. The result is a villa (`Model::Wide`
    6, Queen Anne with a tower, carriage house and railings) or an estate
    house (7, colonial revival with a portico, wings and a garage).
    Capacity is 1.3x one house (`VILLA_CAP`), against 2.0x for the two
    houses, so the extra households go to `housing_demand`. Residents pay
    `WEALTH_TAX` 2.0x.
- `Building::crowding()`: tenement or apartment 1.0, rowhouse 0.4, x1.6
  when merged. `compute_land_value` takes 0.04 per unit within one lot
  (0.6 of that at two), up to 0.2. Commerce and industry are untouched.
- 5-seed check: selective + retrofit 4/5 (was 2/5); see the commit.
- `--skip-to` logs `[merged] <name> at x,y` (valley coordinates) for shots.

## Done: lot merging (7 Dec 2026)

- `merge.rs`: two side-by-side lots in one zone, both holding full,
  well-kept buildings of the same mergeable kind (shop, store, mill,
  factory, tenement, apartment) at least 4 years old on land worth 0.5+,
  both fronting the same street, are rebuilt as one building (4% a month,
  2 a month at most): an emporium, a department store, a mill complex, a
  factory works, a mansion block, an apartment court. Capacity is 2.5x
  the one-lot level (`MERGE_BONUS` 1.25 on the pair).
- Data: `Building::wide` (1 = also the lot east, 2 = south) on the anchor
  (west or north lot); `Tile::joined` on the far lot. `fix_joins` (after
  every apply and monthly) drops a link when either side changes, and the
  building shrinks back to one lot. `built(i)`, `lot_anchor(i)` and
  `building_at(i)` treat the far lot as built: growth skips it, tools treat
  it as "something in the way", and bulldozing either half takes the whole
  building down. Restyling and renewal keep the merge.
- Art: `Model::Wide(kind, variant, level)`, two tiles along X, centred
  between the lots, facing the shared street; one plinth on slopes. The
  mill and factory chimneys sit where `stack_top` expects them.

## Done: the farm crisis and grain elevators (7 Dec 2026)

- `farms::farm_price(year)`: 1.0, up to 1.25 in the Great War, 0.75
  after the 1920-21 slump, 0.4 by 1932, back to 0.75 by 1940 and 1.1 in
  the next war. It scales produce income, local and shipped.
- Foreclosures (`farm_crisis`, each March while the price is under 0.6):
  each farmstead is lost with a chance that rises as the price falls,
  higher on poor soil; its fields go with it. Half its people come to
  town (housing demand), half go west. `World::farms_foreclosed` counts
  them. Once the price is back above 0.85, families take up abandoned
  connected farms again.
- The AAA (1933-41): federal grants of $0.6 a month per working field.
  The Dust Bowl summers (1934, 1936): fields yield 40%, or 75% by the
  river.
- `SKind::GrainElevator` (`/`, 1x1, beside the railway, $1,100, 4 staff):
  farms within 14 tiles get a 1.35x price and a floor of 0.65 (they store
  the grain and sell later), which also keeps them above the foreclosure
  line. They ship through it even without a depot nearby.
- Art: `Model::GrainElevator(0)`, a red timber elevator with a cupola,
  driveway shed and spout; `(1)` concrete silos with a headhouse (tech 2).
- Balance: the 5-seed check is about unchanged (failure dates move a few
  months either way). Produce is a small share of town income.
- `--build N,x,y`: place tool N (toolbar order) at a valley tile, staffed,
  and look at it.

## Done: more detail in the buildings (8 Dec 2026)

Kyle: "more detail in the models", "mostly the buildings. vehicles and
people are fine". Detail added in the shared mesh helpers, so every era
picks it up:

- `windows`: a stone lintel over each window; a stone plinth round any
  windowed box standing on the ground.
- `door`: a painted frame, a fanlight, a step (kept on the lot) and a knob.
- `gable` and `hip`: a white fascia board and a grey gutter along each
  eave (gutters left off at the lot edge).
- `cuboid`: tar roofs, and plain grey flat roofs of standing buildings,
  get a coping, a hatch, and on bigger roofs two plant boxes and a vent.
- `--gallery` now shows July (or `--month M`).
- Selftest frame rate 140 -> 130 fps from the extra geometry.
- Screenshots 134-139.

## Done: more building variety (8 Dec 2026)

Kyle: "more graphics improvement. more building variety".

- Later decades (1945 on): `LATER_VARIANTS` 3 -> 6. Variants 3-5 of
  each decade's house are a second form (`later_house_alt`): minimal
  traditional with a breezeway garage; shed-roofed contemporary and an
  A-frame; brick neo-colonial and neo-Victorian with a turret; modern
  farmhouse and a stone-and-stucco big house. Blocks, shops and works
  pick up more colour combinations from the extra variants.
- Merged buildings: `WIDE_VARIANTS` 2 -> 4. Estate houses (merged
  detached lots, common in late towns) add Tudor revival and Spanish
  colonial revival.
- Townhouse terraces hold 2, 3 or 4 houses by variant. Towers add square
  point blocks, stone postmodern towers with other setbacks and caps,
  slim glass towers on a podium; offices add brutalist white bands and
  stepped green glass.
- Homes and shops vary +-6% in height lot to lot (on top of the existing
  brightness and warmth jitter).
- `--later` gallery has a back row of the new house forms; `--load FILE
  --month M` shows a loaded town in a given month (summer screenshots).
- Before/after: screenshots 130 and 131 (seed 4, July 2020).

## Done: expressways (8 Dec 2026)

Part 2 of "traffic + land caps". Volumes at 4,000-5,500 people reach
1,300 trips a month on the few roads across the railway, against 120 for
a wide road, so widening alone couldn't keep up.

- `Tool::Expressway` (key =, from 1956): an elevated-road drag whose
  tiles get `Tile::freeway` = 1 (limited access) or 2 (interchange: both
  ends, and where a wide road crosses). Capacity 1,200 (`CAP_FREEWAY`),
  free-flow time 0.35x a street's. Cost: the viaduct plus $250 a tile;
  upkeep $4 a tile a month (a wide road is $1.50).
- Routing: `traffic::freeway_ok` lets a car pass between an expressway
  tile and a street only at an interchange; nobody walks on one. So an
  expressway cuts the streets it crosses elsewhere, and (as a raised deck)
  nothing fronts it.
- Art: median barrier, lane dashes and a green gantry at interchanges on
  the existing viaduct; toolbar icon; 1956 news item; controls sheet.
- Scripted steward: from 1956, at most every two years, carries the
  worst-jammed straight road (8-21 tiles, congestion over 4x) on an
  expressway if it keeps $10,000 in hand. Its widening rule had the same
  offset bug as its zoning (`at` on raw indices), which made every
  widening one tile long; fixed, whole runs took the frontage of whole
  streets and population fell (seed 3: 4,038 to 2,934), so it now widens
  only the jammed tile on purpose.
- Results, steward to 2020: 3,868-4,639 people, all 5 seeds survive.
  Roads over 2x free-flow time: 17-37% (were 41-56% after the density
  change, about 35% at 2,600 people before it). Expressways themselves
  are almost never jammed (1 tile of 405). What jams now is local
  streets (about half of narrow streets, a quarter of wide roads); the
  answer there is widening whole streets, which the script avoids.
- No separate arterial class: wide roads (1915) play that part.

## Done: looser land caps (8 Dec 2026)

Kyle picked "traffic + land caps". Part 1: the county lets the town buy 4
parcels in the rail era, 10 by the end of the Depression, 18 by 1970, 28
by 1985 and 40 by 2000 (was 3/6/9/12/15), and still no cap in the last
era. Prices are gentler: +15% a purchase for the first dozen (was +30%),
then +3% (was +5%), so the 13th parcel costs about $8,000 (was $35,000)
and the 40th about $18,000. The scripted steward never ran short of land
(it buys only when it runs out of frontage), so its towns barely change;
this is for players growing past a few thousand.

## Done: denser later housing and offices (8 Dec 2026)

Part 2 of "arrivals + density". Four new building kinds:

| Kind | Holds | From | Where |
|---|---|---|---|
| Townhouse | 20 | motor age | land value >= 0.6; what rowhouses renew into (was detached houses) |
| Garden apartments | 44 | 1945 | land value >= 0.65, car-ready |
| Apartment tower | 160 | 1970 | land value >= 0.8, car-ready |
| Office building | 120 jobs | 1970 | commercial lots, land value >= 0.7, while the town is short of jobs |

- Offices' jobs don't depend on shoppers nearby (they serve the region),
  and they don't count as shop space in commercial demand. From 1970
  half-empty stores on dear land are rebuilt as offices (2 a month at
  most) while the town is short of jobs. `office_need()` feeds growth,
  that infill, and the Shops bar of the demand meter.
- Detached houses keep the cheaper land: a first try with townhouses from
  0.45 replaced 260 of 305 detached houses in seed 3, so the threshold
  went up to 0.6.
- Land value now keeps rising with town size past 2,500 people (+0.15 by
  12,500), so a growing town has more land dear enough for towers.
- Art: townhouses in five looks (motor age, then the 1940s-50s, 1960s-70s,
  1980s-90s and 2000s), towers and offices in three (1970s concrete or
  black glass, 1980s-90s brick or granite postmodern, 2000s glass), 10-19
  floors for towers. Garden apartments use the two garden-court designs
  the later blocks already had. `--dense` shows them all; `--load FILE`
  opens a save, and the report's `SAVE_TO=FILE` writes one.
- Towers and offices don't merge; garden apartments and townhouses do.
  Towers count 1.5 for crowding (lowering land value next door).
- Steward to 2020, 5 seeds: 3,788-5,483 people (was 2,485-2,937), all
  survive. Seed 3: 91 detached houses, 39 townhouses, 5 garden blocks,
  9 towers, 5 offices.
- What caps it now is mainly land use by the scripted mayor: about 530
  lots on 2,300 owned tiles, one parcel bought. Making the script zone
  homes on demand spread land value thin (fewer towers) and was dropped.
- Traffic: roads over twice their free travel time went from 35% (old
  game, 2,600 people) to 41% (seed 3, 3,900) and 56% (seed 4, 5,500).
  Traffic was left for later.

## Done: arrivals that scale with the town (8 Dec 2026)

Kyle picked "arrivals + density" from the population findings (towns
topped out near 3,000 by 2020). Part 1, arrivals:

- Newcomers each growth step now include `pop * town_growth_rate() *
  appeal * economy / 24`: natural increase and the people a growing town
  draws. The yearly rate by era: 2% to 1915, 1.8% to 1929, 0.6% through
  the Depression and the war, 3.5% in the postwar boom to 1965, 1.8% to
  1985, 2.2% to 2008, 1.4% after. `appeal` is the residents' average
  desirability over 0.55 (0.3-1.5). The old fixed base (3 a step, 8
  before 1895), the baby boom, colleges and the job pull stay.
- The demand meter now counts only empty flats newcomers would take (the
  same 0.3 desirability floor arrivals use), so empty homes on streets
  nobody wants no longer turn Homes red.
- On its own this barely moves 2020 population (steward 2,485-2,937; was
  2,650-2,900): the towns are housing-bound, not arrival-bound. Seed 3
  ends with 172 families waiting and 10% of homes empty on undesirable
  streets. Density (part 2) is what turns arrivals into people.
- A first try at letting the steward zone by the meter (up to 30 lots at
  once) bankrupted all five towns around 1948: it overbuilt through the
  Depression. Reverted; it zones as before.
- The Depression test now keeps the ghost-town rule out of it (the town
  peaks higher, so its relative-collapse rule fired before 1933).
- 5 seeds to 2020: steward 5/5, coast 5/5, lazy 0/5; prudent + grow 1/5
  (was 2/5); passive and selective unchanged.

## Done: demand meter and undo (8 Dec 2026)

Gap audit items 5 and 6.

- `World::demand()` (crates/sim/src/undo.rs): homes, shops and mills,
  each -1..1, from the same numbers `growth` uses, less the empty
  connected lots of that kind already waiting. Homes: families waiting
  (`housing_demand`) against empty lots (a cottage's worth each) and half
  the empty flats. Shops: shop places against 12% of the people. Mills:
  the jobless and a margin against open jobs (and negative when industry
  already has 130% of the people in jobs). The Godot toolbar shows it over
  the Zone tools as three centred bars, green for wanted, red for enough.
- Undo: `apply_undoable` clones the tiles before a build (they hold no
  heap data, so it's a copy of 16k tiles), applies it, and keeps only the
  tiles that changed (with `Tile: PartialEq`), the cost and any land
  bought. `undo` restores them, refunds the cost and re-runs
  `fix_joins`, `refresh_network` and `build_net`. People a demolition
  moved into other homes are in the changed tiles, so they move back.
  Only the front ends use it (the scripted mayors call `apply`, which
  costs nothing extra). Up to 20 builds, each for six months: after that a
  restore would wipe out what grew on the tiles since.
- Ctrl+Z in both front ends (the macroquad tool keys now ignore Ctrl, so
  Ctrl+Z doesn't also pick the police tool) and an Undo button in the
  Godot side panel, greyed when there's nothing to undo, with the build
  in its tooltip. The selftest zones, presses Ctrl+Z (36 lots to 24) and
  zones again.

## Done: main menu, tutorial and controls sheet (8 Dec 2026)

Gap audit item 4 (Godot build). `godot-ext/src/menu.rs`.

- A plain start opens on a main menu over a fresh valley: Continue (the
  newest save, by its header), Tutorial, New town (with an optional valley
  number), Demo town, Saves, Controls, Quit. Esc in play opens it as a
  pause menu with Resume. Starting a game over a town in play goes through
  the save confirm box ("never saved and will be lost"). Any command-line
  flag skips the menu, so the dev and screenshot flows are unchanged.
- The tutorial: eleven steps, each a short card (top left) with what to do
  and why, and its tool pulsing orange on the toolbar. A step finishes on
  the world's state, not on a click (a depot or port exists; ten more
  connected streets; ten home lots; four mill lots; two shop lots; time
  running; 40 people; an overlay on; the reports open; a save), so it
  can't get stuck on how the player did it. It plays seed 1885, a valley
  with a railway through flat land.
- F2: the controls sheet, every key on one page.
- `--tutorial-run` plays the tutorial through with direct tool calls and
  prints each step (all eleven advance; 42 people by March 1885). The
  selftest now also checks Esc opens the menu, F2 the sheet, and Esc
  closes and resumes.
- Found on the way: the depot goes on clear land beside the railway, not
  on the track (the tutorial text first said otherwise).

## Done: the later eras get played (8 Dec 2026)

Gap audit item 3. No scripted mayor had got past the 1940s, so 1945-2020
had never been played well. Most of the reason was the mayors, not the
game, and the rest showed up once one played properly:

- The old 5-seed check stopped at 1941 (`report` without `long`), and
  every scripted mayor stopped building after laying out the demo town, so
  every run peaked around 1910 and only ever shrank.
- `grow_town` laid its streets at the wrong place (it added the demo-town
  offset to raw tile indices), so it never extended the town; and any mayor
  that zones every frontage tile caps each street with a house, leaving
  nowhere to extend it.
- The prudent mayor borrowed whenever money ran low, so a structural
  deficit turned into a debt spiral ($568 a month in bond payments).
- Tram lines cost $82 a month against about $25 in fares once cars came,
  and the game had no way to take tram track up short of bulldozing the
  street.

Changes:
- **Remove track** (`-`, from 1915) now also lifts streetcar track off a
  street ($10 a tile); the street stays and its tram upkeep stops.
- A new scripted mayor, `steward` (examples/report.rs): sets taxes from
  the outlook, trims services and borrows only while repayments stay under
  8% of income, takes up tram track that hasn't paid for a year, keeps a
  few connected lots of each kind zoned (homes when vacancy is under 8%,
  mills when people want work), leaves the tile past each street's end
  clear and carries streets on into empty land, buys the nearest parcel
  once every five years when the land runs out, widens the worst jams
  (where few families would be displaced) in the motor age, and from 1950
  hands surplus money back as lower taxes. Variants: `steward lazy` never
  modernises or paves; `steward coast` stops keeping up in 1960.
- `scripts/seed-check.sh`: every strategy on seeds 1-5, to 2020, in
  parallel.
- Fixed: the monthly departures stat carried the previous month's count
  forward, so it only ever grew.

5 seeds to 2020 (scripts/seed-check.sh):
- steward: 5/5 survive, 2,650-2,900 people in 2020 (peaks 1993-2020),
  taxes 6-7%, $9-20k in hand.
- steward coast: 5/5 survive but end with 1,300-2,100 people, and no more
  money than the steward: neglect after 1960 costs growth, not solvency.
- steward lazy: 5/5 insolvent, 1944-1957.
- The older strategies are unchanged: passive collapses 1929-34,
  selective + retrofit goes insolvent 1938-47, prudent + grow survives in 2
  of 5.
- Cutting taxes while rich in the rail era (tried first) bankrupted 3 of 5
  steward towns in the 1940s: the cushion goes just before the motor age
  and the Depression, and taxes come back up too slowly.

So the tension holds into the later eras: keeping up still decides
whether the town lives through the 1940s, and after that it decides how
far it grows. It is softer after 1960 than before: neglect shrinks the
town but doesn't break it, and a careful town runs a surplus it gives back
in taxes. A human playtest of 1950-2020 would tell whether that's the
right feel or whether the late eras want a cost of their own (aging
infrastructure, mandates, falling federal aid).

## Done: raised rail (7 Dec 2026)

- `Tile::rail_deck: Option<f32>`: the track's height on a viaduct, separate
  from a road's `deck`, so a Crossing can have the road at grade and the
  railway above (no level-crossing delay; `build_net` checks both). Over
  water a viaduct tile is `Kind::Rail` with `bridge`.
- `Tool::ElevatedRail` (not in `Tool::ALL`: Page Up with the Rail tool in
  Godot), planned like the elevated road with gentler ramps (`RAIL_RAMP`
  0.2 a tile) up to `DECK_CLEARANCE`; refused through buildings, services,
  depots and road decks. `Op::RailDeck`; viaduct upkeep on the rail line
  (`DECK_UPKEEP` by style). Setting a tile to anything not rail clears it;
  floods that wash out a timber span clear it too.
- Art: `terrain::rail_y` / `rail_surface_y` (as `deck_y`); the track
  vertices on a viaduct tile are lifted onto it; `rail_viaduct` draws a
  parapeted deck and a pier per tile. Trains (locomotive and cars) now use
  `rail_surface_y`, which also stops them riding up onto road overpasses
  that cross the line, which they did before.
- Limits: the depot stays at street level beside a raised line; no
  elevated stations. `--raise-rail x0,x1` raises the demo's main line.

## Done: streetcar suburbs (7 Dec 2026)

- `Building::suburb`. `density::suburb_site(i)`: rail era from 1888, a
  streetcar on the lot's tile or one beside it, every depot at least 10 tiles
  away, no workplace within 4. `home_for` then gives a cottage whatever the
  land value, and growth marks it a suburb house with capacity 8 (levels
  scale from that via `Building::level_cap`). They pay `SUBURB_TAX` 1.35 on
  home tax and are skipped by infill. One-time message on the first.
- Art: `Model::Suburban(v, l)`: foursquare or (every third) bungalow,
  hipped roof, dormer, deep porch on stone piers, lawn, hedge, a shade
  tree; a sleeping porch at level 3. Tile info names it. `--look-suburb`
  aims the camera at the thickest cluster.
- Balance (5 seeds to 1941): the levers strategy still 5/5; selective +
  retrofit without levers 3/5 (was 2/5); the failing strategies fail a little
  later (modern: 1932-33 -> 1933-35). Two tests picked the first valid site
  in index order (the town's far corner) and relied on jobless workers
  reaching it; they now pick a site by the most jobless home.
- Also: services with no response reach (sewage works, malls) skip the
  coverage-by-response step explicitly.

## Done: sewers and river water intakes (7 Dec 2026)

- `sewers.rs`. `Tile::sewer` (streets) and `Tile::sewered` (lots), the
  Sewer tool (`;`, a line tool like levees, $30/tile, 0.15/mo) and
  `SKind::SewageWorks` (`'`, 1915, 2x1 on the water). Monthly
  `compute_sewers` (before `compute_water`) finds each network; it drains to
  a staffed sewage works beside it, or else to its lowest outfall (a sewered
  street beside water); a network with neither does nothing. Each records a
  `Discharge` (people's worth of sewage, treated or not).
- Bodies of water (`water_bodies`, flood-filled monthly with bridges counted
  as water): the sea is a body that reaches the map edge and isn't a river.
  `sewage_at(tile)`: river tiles get what is upstream (lower x), halving
  every 24 tiles; lakes spread it by distance; the sea, nothing.
- Intakes: a waterworks next to river or lake water draws from it, and its
  quality drops by 0.9 x fouling x what its technology passes (1, 0.5,
  0.12). Otherwise deep wells: 65% capacity, no sewage.
- Health: sewered lots keep 55% of the well risk and 40% of the crowding
  term in `epidemic_risk`. The waterborne outbreak hint names sewage in the
  intake; a one-time warning when sewage first reaches an intake.
- Art: manhole covers on sewered streets, a murky scum on fouled water,
  a sewage works model (pump house, two settling tanks, aeration channel),
  a Sewers overlay, tile info for intakes, outfalls and sewered lots,
  `--sewers` showcase. Reports: a Sewers row in Residents served (a
  warning on the card, never red).
- Balance: the 5-seed report runs are identical (the report mayor builds no
  sewers, and the demo map has no river, so its waterworks keeps its wells'
  full capacity well inside its load). Deep wells' 65% only bites a works
  serving more than 1,300 people in 1885. Untuned: whether players will bother
  with sewers before a waterworks; they pay off mainly in tenement districts.

## Done: reporting screens (7 Dec 2026)

- Sim (`reports.rs`): `World::records` gets a `Record` every month
  (people, homes, jobs, money, income, spending, jobless, vacancy, crime,
  commute and its modes, worn streets, repair backlog, modernising bill,
  bonds owed); `World::books` sums each year's ledger. Both are saved (about
  170 bytes a month). A record older than the last one (a loaded or rewound
  game) starts them afresh. `report_card()` grades money, population trend,
  jobs, vacancy, crime, commute, service reach, wear, modernising and staff.
  `coverage_shares()` gives reach (cover > 0.02) and strength where reached:
  a 0.5 cut-off said 0% police for the demo town, whose one station is
  overloaded to 25% strength but reaches 74% of residents.
- Godot (`godot-ext/src/reports.rs`): F1 window with Overview, Budget,
  People and Services tabs, rebuilt once a month while open. Charts are
  drawn into image textures (decade lines, a zero line when money goes
  negative); jobless, commute and travel modes are six-month averages
  because they swing month to month. `--reports N` opens page N.
- Cost: a headless run takes 3.0 s (was 2.6 s), for the monthly wear and
  modernising tallies. The macroquad build has no reports screen.

## Done: overlays for land value, coverage and wear (7 Dec 2026)

`era_art::overlay`: Land value (S), Wear (D, roads and public buildings,
annexes read their anchor), and button-only All services (police plus the
fire, school and hospital cover the town can have by now), Fire cover,
Hospitals, Parks. The macroquad build keeps its own shorter list.

## Done: bigger map (7 Dec 2026)

- `W`, `H` 128 (`N` 16384). The old 64x64 map is the valley in the middle:
  `VW`, `VH`, `OX`, `OY`, and `at(x, y)` for valley coordinates. The demo
  town, `World::new`, mapgen (noise sampled in valley coordinates, so a seed's
  valley looks as before), the tests and the report mayors are laid out in
  valley coordinates; the railway, the country road (in from the map edge),
  the coast and rivers run on to the new edges. Godot's `--view`,
  `--preview`, `--fire`, `--station`, the tours and the selftest take valley
  coordinates; the galleries stay where they were.
- Land: 64 parcels (60 to buy). Price 30% up for the first 12 purchases as
  before, then 5% each. `World::new` owns the valley (was everything).
  `town_pays(i)` = in the valley or owned: the county keeps up roads and rail
  beyond, so the longer country road and railway cost the town nothing.
- Old saves: `widen_old_map` drops a 4096-tile save into the middle, remaps
  fire-crew stations, annexes and the offer site, moves parcel ownership, and
  carries water, rail and road straight on past the old edge.
- Speed: a headless 1885-1930 run takes 2.6 s (was 1.4 s; worst tick 8 ms).
  The Godot selftest runs at 142 fps as before. Tests take 20 s (was 2.5 s:
  fixtures that build hundreds of worlds).

5 seeds to 1941 (before -> after): passive collapses on all 5 (1927-34 ->
1928-34); the levers strategy survives 5/5 (unchanged); selective + retrofit
without levers 2/5 (was 3/5); modern and modern + prudent fail on all 5 (a
little later than before); retrofit + prudent collapses on all 5. The first
run was worse: the report mayor sited its waterworks "near the middle" by
absolute coordinates, which put it in the valley's corner.

The offered steel works can land either side of town (an exact tie in
distance); on the east side it can sit just past the commute limit for the
jobless, so in 3 of 8 seeds it has no staff in 1912 (1 of 8 before). The
test now checks it took on staff at some point.

## Where I stopped, and what's next

All of the above is committed; 59 sim tests pass, both front ends build,
selftest runs at 124 fps. Ideas in rough priority order:

0. Farming follow-ups: farmland in generated maps' starting scenarios (the
   demo town has it); the Depression's farm crisis (prices fall, farms
   abandoned in the 1930s); a grain elevator by the depot; a Farm overlay
   (soil and output).

1. Sewers: the other half of sanitation. Sewage into the river poisons the
   intakes of towns (and waterworks) downstream; treatment works from the
   1920s. Pairs with the waterworks' intake, which today ignores where it
   draws from.
2. A second waterworks site rule: intakes by a river or lake (today any
   clear land works).
3. Snow and night in the macroquad build (it has no shader; tint the
   vertex colours).
4. Raising rail (viaducts for trains) and per-segment height control.
5. A third building style for 1945+ (see below), and late-era growth
   hooks (see the UI, land and eras round).
6. The bridges showcase runs at a loss (it is a camera set, not a town).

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
