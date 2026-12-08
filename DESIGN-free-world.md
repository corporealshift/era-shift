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
- **F. Finish.** The demo town and tutorial rebuilt on the new world,
  walkers, undo, saves, performance, then balance.

Estimate: longer than stage 3's 2 to 4 months, since every system is
rewritten rather than bridged. Roughly 4 to 6 months of steady work.
The road-graph and lot code from the first branch shortens B and C.

## Kyle's calls, needed before C and D

1. **Zoning:** paint zones onto plots one by one, or zone a whole side of
   a street at once and let plots fill it (Cities: Skylines)?
2. **Road costs:** by length; should curves, bridges and viaducts cost
   more, and does anything change with the era?
3. **Eras and the budget:** should road types arrive with eras (dirt
   lanes and setts early, wide boulevards and expressways later), and
   should early roads be limited in curvature or width?
4. **Land:** the tile game buys land in square parcels. Keep buying land
   in big squares (like Cities: Skylines' map tiles), or something else?
5. **Scope:** port every system as it is (sewers, floods and levees,
   farms, merging), or simplify some on the way?
