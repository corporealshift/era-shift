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

## Still rough

- Budget: taxes were cut 20%; the rail era is no longer a money pile, but a
  well-run town still banks $70k by 1930.
- Fires are frequent in a town with no fire stations (about 25 by 1928 in the
  demo); intended, but harsh.
- Ports work without dockworkers' housing nearby; port traffic is not
  simulated as ships.
- No bridges; coastline is straight.
- No sound yet.
- The timeline stops at 1930. Next era idea: the Depression (1930s), with the
  highway and suburbs as the next shift.
