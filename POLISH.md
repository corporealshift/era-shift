# Polish list

Kyle (8 Dec 2026): "ways to just add polish to the game in general.
mostly around the looks, but also feel free to consider features or nice
to have or something too."

Ranked by how much it improves what he sees per hour of work. Already in
the game (so not on the list): lit windows and street-lamp pools at night,
chimney and works smoke, SSAO, fog, glow, seasons and snow, buildings
rising as they're built, procedural sound, per-lot colour and height
jitter.

## To do, best first

Reviewed afresh on 8 Dec 2026 after the first list was finished.

3. **Timeline extras.** Click a decade's picture to see that decade's
   headlines from the town log; maybe a real 3D thumbnail instead of the
   map.
## Done

- **Round road corners** (Kyle: "road corners would be awesome too";
  shots 201-202). A road tile turning a corner (two road neighbours at
  right angles, open on its outer sides) is drawn as a quarter circle of
  road about the inner corner, the sidewalk curving round its outside,
  open ground in the outer corner; dirt ruts and centre lines follow the
  curve. Inside corners where two sidewalks meet get a rounded kerb.
  Vehicles and walkers already turned on a curve of about the same
  radius. Not yet: bridges, decks, streetcar bends, verges (freeways).
  Also fixed the new riverbank walls' normals (they faced the land).
- **Smooth river banks and shores** (Kyle: "smoothing on terrain edges,
  especially rivers"; shots 198-200). The shoreline is now the half-wet
  line of the water tiles blurred over 1.5 tiles, cut through open land
  and water tiles in 5x5 sub-cells, with a bank and surf along it.
  Straight banks stay on the tile edge; steps and corners round off.
  Built tiles pin the field to land, so roads, lots, quays, levees and
  bridges keep square edges. Replaces the 45-degree cuts and sand
  wedges. Drawing only.
- **Neon signs checked in a real game** (shots 195-197). They're rare
  (one in the 1938 town grown to 1947, one left in 2020), and the tubes
  glowed warm white at night because they used the street-lamp
  material. New NEON material glows in its own colour (six tube colours,
  each against its board), tubes on both faces; new BACKLIT material
  lights the 1970-99 pylon faces at night. Removed the drive-in model's
  own blank pylon board, which doubled up with the name sign.
- **Iron truss ends** (shots 193-194). Panels are full height wherever
  the deck stands high (over 0.24 above the ground); where it comes down
  the truss ends in an inclined end post onto the bottom chord, instead
  of shrinking to a wedge with loose diagonals.
- **Viaduct approach bend** (shots 191-192). The deck between a ramp
  tile and the next now climbs at one even grade over both, and the
  profile is a smooth curve through the tile edges, so it rounds over at
  the top and eases onto the road at its foot. Drawing only: deck
  heights in the sim are unchanged.
- **Upbeat music** (Kyle: "the music should be more upbeat. it's a
  bit...lacking"; samples 190 beside the old 171). Each era keeps its
  period but plays an upbeat version, with drums (all synthesized: kick,
  snare, brushes, hats, ride, claps, shaker, woodblock). Ragtime to 1914
  (stride piano, tune in octaves); swing 1915-44 (brass lead with a
  clarinet in thirds, walking bass, ride and brushes); rock and roll
  1945-69 (twangy guitar, boogie bass, backbeat); disco and synth-pop
  1970-99 (four on the floor, octave bass, square lead, arpeggio);
  house-flavoured pop from 2000 (claps, shaker, off-beat piano, pluck and
  bells). 116-156 bpm, was 66-104. Tunes are mostly steps and repeated
  notes, each answering phrase rising at its end; a drum fill into each
  eight bars; a cymbal on the last chord. Pieces about a minute, 10-25 s
  of quiet between (was 20-50). Eras matched in loudness. Synthesis is
  the limit on how good it can sound: the instruments are a few sine
  partials each, so it reads as a chiptune-ish band rather than a real
  one.
- **Horizon of a loaded town** (screenshot 189; a bug). The land and sea
  beyond the map were built for whatever valley was up when the game
  started (the menu's random one) and kept when a town was loaded, so a
  coastal town could show fields across its sea. They are now rebuilt
  with the ground.
- **Concrete on bridges, shorter cracks** (screenshots 187-188). Elevated
  roads, their barriers and piers, railway viaducts and approach walls
  now carry the concrete, stone or timber texture instead of flat colour.
  The asphalt cracks from the texture round ran in long wavy lines that
  read as scribbles; now short, faint and scattered.
- **People on foot** (Kyle: "the pedestrians and their animation could
  be improved"; clips and screenshots 183-186). New figures: a tapered
  body, shoulders, two-part arms with hands, two-part legs with shoes, a
  rounder head with hair (a bun before the 1920s, to the shoulders after),
  a dozen kinds of hat. Twenty looks, four an era, so clothes follow the
  years (some people a few years behind): frock coats and toppers,
  bonnets, bowlers and boaters; suits and fedoras, cloches, overalls;
  full skirts, T-shirts and jeans; flares, double denim, tracksuits;
  hoodies with backpacks, camel coats, runners. Four skin tones, five
  hair colours, heights varying a few per cent. Walk cycle of eight
  frames: the knee bends on the forward swing, the body dips with the
  stride, arms swing against the legs; runners lean and fly. The frame
  follows the distance walked, so feet no longer slide (before, two
  frames switched on time while the body moved five times further than
  the feet). Each walker has their own pace (0.8-1.2, runners twice
  that), and keeps to the middle of the pavement at their own distance
  from the kerb (they used to walk on the kerb's edge, and sank into the
  paving slightly). Costs about 5% in the selftest (136 to 129 fps):
  160 walker models instead of 16. Test aids: `--people` lines every
  look up; `--clip N` saves the last N frames before a shot (traffic keeps
  moving); `--on-walker` follows the nearest walker.
- **Completion chime** (listening sample 182). When a building near the
  middle of the view finishes going up, two small bells a fifth apart
  ring softly (a third as loud as the mallet). At most one a second and
  only when zoomed in closer than 30 tiles, so a busy town doesn't ring
  all the time.
- **Night far land** (screenshot 181). At night the land and sea the town
  doesn't own yet glowed beige. The dark veil that marks it is drawn
  unlit, and fog lightened it; it now dims with the daylight. Surf
  along the shore dims at night too, where it used to glow whenever
  windows were dark.
- **Better textures** (Kyle: "better textures maybe?"; screenshots
  177-180). All procedural in the surface shader, no image files. Ten
  buildings that were flat colour (fire station, hospital, asylum, depot,
  port warehouse, courtyard flats, estate houses, ruins, one more) now
  carry brick, stone or stucco. Brick: calmer per-brick tones, dark
  clinkers and pale bricks, mottled faces, lime mortar. Every masonry,
  stucco, siding and concrete wall weathers: rain streaks from ledges,
  uneven patches, a dirty band at the foot. Dirt roads: scattered small
  stones instead of pale blotches, damp hollows, a dry crown. Macadam:
  tar-mended patches, a few fine cracks. Asphalt: pale aggregate up
  close, sealed cracks, the odd square repair. Roofs and grass were
  already patterned and stay as they were.
- **Towers and offices take more lots** (Kyle: "taller buildings should
  also take up more squares. like the skyscraper looks weirdly skinny
  adjacent to a house"; screenshots 174-176). A tower or office now
  goes up only on a block of two by two lots or, where the town is zoned
  one lot deep (most towns), on two lots side by side on the same
  street, buying out what stood there (people it has room for move in,
  the rest go looking). Drawn across its whole footprint on one plaza,
  a little taller, with long models that have twice the window columns.
  Each holds what a one-lot tower did per lot (160 homes or 120 jobs a
  lot). Towers on one lot in older towns (Kyle's included) buy out a
  neighbour and spread when they can; ones with no room stay as they
  are. With nowhere to go, a tower becomes a garden-apartment court and
  an office a store. Balance (seed check, 2020): rail and early motor
  age identical; steward towns average 4,248 people against 4,339
  before, coasting towns 2,561 against 2,656, individual seeds moving
  either way. `examples/grow.rs` runs a save on for some months.
- **Slower months** (Kyle: "it switches months much too quickly ... about
  1/3 the pace"). 1x: a month every 4.5 s (was 1.5 s); 3x: every 1.5 s.
  Traffic, people and the day-night cycle run on real time, unchanged.
- **Sound and music** (Kyle: "the sounds are pretty mediocre, and could
  use some ambient music (that can be disabled)"; screenshot 172 and
  the five listening samples beside it on the page). All synthesized
  in the game, no samples. Music (`godot-ext/src/music.rs`): a piece of
  about 40 seconds composed as it plays, then 20-50 s of quiet, in the
  era's style: a parlour waltz to 1914, a swung dance-band tune 1915-44,
  a lounge piece with vibraphone 1945-69, synth pads and arpeggio
  1970-99, an airy pad with piano and bells from 2000. Sound: real
  birdsong (four kinds of song) by day, crickets on summer
  nights, none of either under snow; carriages trot past and cars
  pass and pan across (an engine note) instead of a steady hum; a klaxon before 1935; a town clock at 9, 12, 3 and 6;
  a woody click, mallet blows for building, falling rubble for
  bulldozing, a soft "no", coins, marimba and tubular bells; a reverb
  over it all. The menu has a switch and a volume slider for each,
  saved in ~/.config/era-shift/settings.txt; F8 sound, Shift+F8 music.
  Music is off in scripted screenshots. Costs under 4% of one core.
  Wind was tried and taken out again (Kyle: "the wind is bizarre. that
  should go"), and with it every steady bed of filtered noise (crowd
  murmur, traffic rumble, tyre and wheel hiss), which sounded like wind
  too: between sounds the town is now quiet.
- **Benches face the street** (Kyle: "close to buildings back to
  buildings"; screenshots 168-170). Street benches moved from the kerb
  to the back of the pavement and turned round, so they sit against the
  lot with their backs to it, looking out over the street. They were the
  only benches with a back; the park's benches are backless.
- **Signs end-on to the street** (Kyle: "shop signs should be
  perpendicular to the road, not parallel" and "the design can be
  improved on the earlier ones"; screenshots 162-167). Every style now
  stands end-on so passing traffic reads it, lettered on both faces.
  The rail-era boards and the 1915-44 enamel signs became blade signs
  on a bracket off the shopfront, set above the window where each
  model's front wall actually is. Rail era: wrought iron with scrolls, a
  ball finial, a gilt frame and crest. Enamel: a steel bracket with tie
  rods, a coloured stripe top and bottom, a gooseneck lamp. Early trades
  get an emblem: a barber's pole, and hung under the board a boot,
  mortar and pestle, pretzel, key, tankard, top hat or coffee cup.
  Neon poles, pylons and monuments stay free-standing, turned. Long
  names on small boards break onto two lines.
- **Smooth camera** (no shot: it's motion). Zoom, pan and turn ease to
  where the controls put them over about a tenth of a second (zoom in
  log space, so each wheel notch feels the same); the minimap and Home
  glide there. Tours, screenshots and the selftest snap.
- **Downpipes** (screenshots 152-153). One- and two-storey eaves get a
  downpipe at a corner, bent back to the wall and down to a shoe; two
  corners per house, none on dormers, sheds or tall buildings.
- **Surf along the shore** (screenshots 154-157). A foam band on every
  bank and beach, thick at the edge and breaking into flecks further out,
  washing in and out; pale even in a bank's shadow, gone under winter
  ice, not glowing at night.
- **Building-site dust** (screenshots 158-159). Dust rolls out round a
  building while it rises and thins away just after; not for what was
  already standing when a town loads. `--dust N` with `--shot` puts the
  building nearest the view up again N frames before the shot.
- **Town timeline** (screenshot 160). The sim keeps a map of the valley
  (one pixel a tile) as each decade begins, in the save; the reports
  (F1) have a Timeline tab with a card per decade (picture, year, era,
  people and the change) and one for now. Saves from before this start
  their timeline at the next decade. No change to play: the seed check
  is identical.
- **Shutters and trim** (screenshots 140-142): about half of houses have
  shutters (green, black, navy or oxblood, with a rail across); fascia
  paint varies by house (white, green, brown, black, cream).
- **Photo mode** (F12): hides the HUD for two frames, saves a PNG to
  ~/Pictures/era-shift named by the town's date (e.g. Jan-2020-....png),
  then shows "Photo saved" with the path. In the controls sheet.
- **Back yards** for post-war houses (screenshot 143): a swing set, a
  garden shed, or from the 1960s in better-off yards a pool with a
  lounger; skipped wherever the house or a tree already stands. (Older
  houses already had picket fences, gardens and washing lines.)
- **Shop names and signs** (Kyle's idea; screenshots 144-147). Each
  shop gets a trade and an invented name that fit its era
  (`crates/art/src/shops.rs`): grocers, saloons, milliners and barbers in
  the rail era; diners, five-and-dimes and radio shops 1915-44; drive-ins,
  appliance stores, lounges and bowling 1945-69; pizza, video rental,
  arcades 1970-99; coffee, sushi, gyms and taprooms from 2000. Chains
  (invented: Zippy Burger, Brightpath Drug, Bean Theory...) take a growing
  share in later eras. Signs by era: painted boards hung from a wooden
  post, enamel boards on iron posts, neon-edged boards on tall poles,
  backlit pylons, low monument signs. Names are lettered on both faces
  (Label3D) for the 120 faces nearest the camera when zoomed in; backlit
  letters light up at night. Visual only: the sim still has one kind of
  shop. Giving each trade its own demand would be a bigger change.
- **Bridges that meet the road** (Kyle; screenshots 148-151). The last
  deck tile before a road on the ground is now an approach: the deck climbs
  in a straight line from the road edge (it used to drop steeply in the
  tile's outer half and kink in the middle), stands on an embankment
  between retaining walls (stone, or concrete for concrete bridges)
  instead of piers, and its railings, truss or parapets taper down to
  nothing where it lands. Drawing only: the sim's deck heights are
  unchanged. Not done: a separate bridge road tool with its own pieces,
  as in other city builders.
