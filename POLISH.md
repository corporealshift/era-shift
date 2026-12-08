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

1. **Smooth camera.** Zoom, pan and rotate ease to their targets instead
   of jumping.
2. **Downspouts** at the eave corners of one- and two-storey houses.
3. **Water edge.** Foam or a lighter band where water meets the shore.
4. **Build feedback.** A small dust puff when a building finishes
   rising, and a soft placement sound.
5. **Timeline.** A year-by-year strip in the reports screen with a
   thumbnail of the town each decade (from autosaves' snapshots).

## Done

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
