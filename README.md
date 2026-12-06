# Era Shift

A prototype city builder about retrofitting. You build a rail town in 1885.
In 1915 the motor age arrives, and nothing upgrades for free. Rail-era streets,
track and buildings stay as they are, and changing them costs money and
displaces the people who live there.

Native desktop game in Rust with [macroquad](https://macroquad.rs). Graphics are
placeholder colored tiles.

## Run

```sh
cargo run --release              # new game, 1885, empty valley
cargo run --release -- --demo    # start with a ready-made rail-era town
cargo test --release             # headless sim tests
cargo run --release --example report            # headless 1885-1930 run of the demo town
cargo run --release --example report retrofit   # same, with a scripted 1916 retrofit
```

The first build takes about a minute. Other flags: `--seed N`, plus
`--skip-to YEAR`, `--overlay Q..U` and `--shot out.png` (fast-forward,
take a screenshot and quit), which are mainly for testing.

## Controls

| Input | Action |
|---|---|
| Left drag | Use tool. Line tools draw an L; zoning, bulldoze and parking draw a rectangle. A tooltip shows cost and displacement first. |
| Right / middle drag, arrow keys | Pan |
| Mouse wheel | Zoom; **Home** resets the view |
| **1** Road, **2** Rail, **3** Depot, **4** Streetcar | Infrastructure (streetcar track goes on existing roads) |
| **5** Homes, **6** Industry, **7** Shops | Zone empty land |
| **8** Bulldoze | Demolishes the building but keeps the zoning. Use it again on the empty lot to clear the zoning. |
| **9** Widen road, **0** Parking lot, **-** Remove rail | Unlocked in 1915 |
| **Space** | Pause / play |
| **[** / **]** (or **Tab**) | 1x speed (2 months/s) / 3x speed (6 months/s) |
| **Q W E R** | Overlays for the four lot numbers: Access, Condition, Desirability, Occupancy |
| **T Y U** | Extra overlays: Traffic, Crime, Pollution |
| **Esc** | Cancel the current drag |
| **Enter** | Restart after a collapse |

Hover over any tile to see its numbers in the side panel.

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
- **Crime** comes only from vacancy, unemployment and neglect.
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

- `src/sim/mod.rs`: world, tools, monthly tick (no rendering, no macroquad)
- `src/sim/traffic.rs`: multimodal Dijkstra and the congestion curve
- `src/sim/tests.rs`: headless unit and scenario tests
- `src/main.rs`: macroquad front end
- `examples/report.rs`: headless balance report
