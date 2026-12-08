# Free-drawn roads: an assessment

Kyle asked (8 Dec 2026) about moving towards a free-building model like
Cities: Skylines: roads drawn as splines, with lots that attach along them,
instead of the tile grid. This note assesses the idea. Nothing in it is
built yet.

## Short answer

It's a rewrite of the world model, not a feature. The 128 x 128 tile grid is
what the simulation is: every system reads and writes tiles. But there's a
good staged path. The first stage gives most of the look (curved roads,
round corners, smooth banks) and keeps the sim. Each later stage stands on
its own and can be stopped at.

## What is grid-bound today

About 29,000 lines of Rust. The grid shows up as `tiles[...]` about 840
times: 734 in the sim, 84 in the art crate and 23 in the Godot layer.

**Simulation (`crates/sim`, about 12,000 lines; every system is on tiles)**

- **World:** a `Tile` holds one `Kind` (road, rail, lot, water, service,
  annex, ...) plus about 20 flags (deck, river, levee, sewer, flood, ...).
  Saves are that array as JSON.
- **Traffic:** shortest-time search over a road graph whose nodes are road
  tiles and whose links join neighbouring tiles. Link times come from tile
  steps.
- **Lots and growth:** a lot is a tile next to a road. Demand, land value,
  density, merging into two-lot towers, and footprints for services all
  count tiles.
- **Everything else:** floods, levees, water mains, sewers, pollution,
  crime, fire, service coverage and farms are flood-fills or distances over
  tile neighbours.
- **Tools:** road, rail, zoning, bulldozing and elevated roads are drags
  across tiles. Costs are charged per tile.
- **Tests:** 97 sim tests, nearly all of which build or check tile layouts.

**Renderer (`crates/art`, `godot-ext`)**

- **Terrain:** heights are sampled per tile corner. Water, banks, roads,
  pavements, bridges and viaducts are meshed tile by tile from neighbour
  patterns.
- **Buildings:** placed one per lot tile, turned to face a neighbouring
  road. Multi-lot buildings span tile rectangles.
- **Vehicles and walkers:** they follow tile centres and edges, turning at
  tile corners.
- **Mouse picking, overlays, the minimap and the timeline map:** all
  per-tile.

What isn't grid-bound: the 3D models (5,800 lines), the sound and music,
the era and timeline logic, finance, events, the UI shell and saves
plumbing. These carry over as they are.

## A staged path

### Stage 1: look curved and smooth, on the grid (about 1 to 2 weeks)

The sim stays exactly as it is, and the renderer stops showing the grid:

- **River banks and coasts:** shorelines become smoothed curves through the
  tile edges (marching squares plus smoothing) instead of stepped squares.
- **Road corners:** corners and bends become arcs. Diagonal runs of road
  (staircases of tiles) are drawn as straight diagonals. Junction kerbs are
  rounded.
- **Vehicles and walkers:** they follow the same curves.

This answers "smoothing on terrain edges, especially rivers" and "road
corners" directly. I've started on it (see POLISH.md).

Limits: roads still run along the grid underneath. A drawn curve is
approximated by a staircase of tiles, and lots stay square.

### Stage 2: spline road tool over the grid (about 2 to 4 weeks)

The player draws a road as a spline (click points, drag handles). The road
is stored as a curve, and the sim gets the tiles it passes through, so it
still sees a tile road network. Lots form on tiles beside the curve and
buildings turn to face the curve, not the grid.

- **Gives:** real curved and diagonal streets you draw yourself, and towns
  that look laid out by hand.
- **Costs:** a curve store in saves, a rasteriser from curves to tiles,
  the tool's UI (snapping, grades, cost preview), and junction meshing
  where curves cross.
- **Limits:** two curves less than a tile apart fight over the same tiles.
  Lots are still squares, just turned to face the road.

### Stage 3: a road graph and lots along it (about 2 to 4 months)

This is the Cities: Skylines model. Roads are a graph of nodes and curved
segments. Lots are generated in strips along each segment, cut back at
junctions. Buildings fill lot polygons. The tile grid stays only as a coarse
field for things that are naturally fields: land value, pollution, floods,
services, demand.

Everything in the sim that asks "the tile next to this road" has to be
rewritten:
- traffic on the graph;
- growth and density on lot polygons;
- merging;
- footprints;
- sewers and water along segments;
- tools;
- saves, plus a converter for old towns;
- most of the 97 tests.

In the renderer, roads are meshed from curves, buildings are placed on
polygons, and vehicles follow lanes.

## Risks

- **Balance:** the economy and growth were tuned against tile counts (lot
  capacity, costs per tile, walking minutes per tile). A graph model needs
  retuning, and what is fun today may shift.
- **Era identity:** the game's hook is a town changing over a century:
  rail-era grids, streetcar suburbs, freeway cutting through. Free roads
  fit that well, but the generated starting towns, the demo and the
  tutorial are written as tile layouts.
- **Old saves:** stages 1 and 2 keep them. Stage 3 needs a converter, or
  starts fresh.
- **Speed:** polygon lots and graph traffic cost more per month. The
  128 x 128 tile sim is cheap today.
- **Scope creep:** Cities: Skylines' road tool alone (snapping, grade
  limits, intersections and lane connections) is years of work by a team.
  A small, opinionated version is doable; parity isn't.

## Recommendation

Do stage 1 now: it's polish, it keeps the sim and saves, and it fixes what
looks most grid-like. Then try stage 2 as a branch, since it's where
drawing the town starts to feel free. Decide on stage 3 after playing
stage 2: if square lots facing curved roads feel fine, stage 3 may not be
worth its cost.
