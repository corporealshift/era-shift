# Era Shift gap audit (7 Dec 2026)

Kyle asked for a gap audit once the queue was in. This is a list, highest
priority first, with nothing built yet. Each item says what's missing,
why it matters and roughly what fixing it would take. "Confirmed" means
I checked it in the code or by running the game; the rest are judgments.

## 1. Breaks things or loses work

1. **Done (8 Dec).** Scripted runs (`--selftest`, `--shot`, galleries,
   `--orbit`, `--tour`) now send every save to a throwaway folder in the
   system temp directory (`World::redirect_saves`); `ERA_SHIFT_SAVE_DIR`
   also overrides the folder. Was: **The selftest overwrites the player's save (confirmed).** `--selftest`
   presses F5, which writes the one save file,
   `~/.local/share/era-shift/town.json`. I ran the selftest after every
   item today (and in earlier sessions), so any town saved there has been
   replaced by the selftest's two-month-old town. Fix: point the selftest
   (and screenshot runs) at a temporary save path. Small. Until then I run
   it with `XDG_DATA_HOME` set to a scratch folder.
2. **Done (8 Dec).** Five slots, three rotating autosaves (every five
   minutes of play, written on a worker thread), a Saves window on F9,
   confirms before loading or saving over another town, gzipped saves
   (11 MB to about 160 KB) with a header line holding a format version and
   what the list shows. Was: **One save slot, no autosave, and loading doesn't ask (confirmed).**
   F9 throws away the current town without a prompt, and a crash or a
   collapse loses everything since the last F5. The save is 11 MB of JSON
   for a 128x128 map, and saves carry no version number (old saves load
   only because new fields default). Fix: named slots or a few rotating
   autosaves, a confirm on load, a compact format (bincode plus zstd
   would be well under 1 MB) and a version field. Medium.
3. **Done (8 Dec).** A new scripted mayor (`steward`) survives to 2020 on
   all five seeds and grows to 2,650-2,900; without keeping up it goes
   insolvent by 1957 and stopping in 1960 costs a third of the town. Remove
   track now lifts tram lines. See DESIGN_NOTES "the later eras get
   played" and `scripts/seed-check.sh`. Was: **Nobody has shown the game can be won.** In the 5-seed check every
   scripted strategy collapses or goes insolvent by 1941 at the latest
   (the best now survives to 1941 in 4 of 5 seeds), and DESIGN_NOTES says
   the postwar-to-2000s eras have never been played well. The later
   half of the game is effectively untested, and may be too punishing
   or broken. Fix: a human playtest through 1950 and beyond, and/or a
   smarter scripted mayor (cuts dead tram lines, lowers taxes, expands)
   so the seed check covers the later eras. This matters more than any
   new feature.

## 2. A new player can't learn it

4. **Done (8 Dec).** Main menu (also on Esc), an eleven-step tutorial
   with the tool lit on the toolbar, and a controls sheet on F2. See
   DESIGN_NOTES. Was: **No onboarding (confirmed).** There's no tutorial, no first-run hints
   and no main menu: seed, demo town and start year are command-line
   flags. The 25-plus tools sit on keys such as `; ' /` and Page Up, and
   the controls are documented only in the README. Fix: a short guided
   first decade (lay a depot, streets, zone homes, a mill; each step
   explained with a toast and a highlight), a main menu with new game,
   load and options, and a key-help overlay. Medium to large; the
   biggest return for a new player.
5. **Done (8 Dec).** A homes/shops/mills demand meter over the Zone
   tools. Was: **No demand indicator (confirmed for Godot).** The sim tracks housing
   demand, jobs and shop demand, but the HUD doesn't show what the town
   wants next, so players zone blind. Fix: a small residential,
   commercial and industrial demand meter by the zone tools. Small.
6. **Done (8 Dec).** Ctrl+Z undoes the last 20 builds (for six months
   each), people and money included. Was: **No undo and no bulldoze confirmation (confirmed).** One misdrag with
   the bulldozer can wipe out a street of homes and their people. Fix:
   undo of the last plan (the sim already applies `Plan` ops, so
   snapshot-and-restore is simple), or a confirm when a demolition
   displaces more than a few people. Small to medium.
7. **No goals beyond survival.** Collapse is the only end state; there
   are no milestones, scenarios or score. Fix: era milestones (a
   population or a service level by a year), and optional scenarios
   (the 1913 flood, the 1930s farm town). Medium.

## 3. Thin spots in the simulation

8. **Only commutes are simulated trips.** Shopping, school, errands and
   most freight aren't routed: shops count nearby farm families,
   services use coverage radii, and trucks are a share of road volume.
   Pedestrians for errands are visual only. Traffic therefore
   understates shopping streets and the 1950s retail drive. Fix: a
   second, lighter trip pass (home to shops) using the same search.
   Medium; it adds sim cost.
9. **No buses (confirmed), and transit has no stops or lines.**
   Streetcars run on any tracked street with a flat wait; in the motor
   age the streetcar just fades and nothing replaces it. Historically
   buses took over the lines (1920s-50s). Fix: a bus line tool (motor
   age) using the RIDE mode on ordinary roads, plus stops that set the
   walk-to-transit leg. Medium.
10. **Neighbourhoods only ever go up.** Villas never decline into rooming
    houses, merged blocks never split, and abandoned districts don't turn
    over to new uses. The filtering of old housing down to poorer
    tenants is missing. Fix: desirability-driven downgrade paths
    (villa to rooming house, a tenement block to a slum with crime and
    fire risk) and redevelopment of long-abandoned blocks. Medium.
11. **Walking distance limits jobs but not much else.** People can't
    take jobs more than about 20 tiles away on foot, but long commutes
    don't make homes less desirable, and services don't care how far a
    walk is. Fix: fold the average commute into desirability, and the
    walk to school into school coverage. Small.

## 4. Looks and polish

12. **Old models in later eras.** Rail-era kinds built late keep their
    own look, and services other than schools keep their 19th-century
    models into the 2000s (DESIGN_NOTES "Limits").
13. **No settings (confirmed).** There are no options for volume,
    fullscreen or resolution, key rebinding or graphics quality.
14. **Mill smoke on merged mills** comes from the one-lot chimney
    position. It lines up with the new model's stack, but merged works
    could use two stacks.

## 5. Engineering

15. **Two front ends.** The macroquad build and the Godot build both get
    every tool. Keeping macroquad costs time on each feature, and some
    features (Page Up rail, the reports window) are Godot-only. Decide
    whether to retire it.
16. **Tests stop at the sim.** The Godot UI is covered only by the
    selftest's scripted clicks, and there's no test that an old save
    still loads. Fix: keep a few saved towns from earlier versions in
    the repo and load them in a test.
17. **Stale notes.** DESIGN_NOTES still says malls are one tile (they're
    3x2 now) and that the 64x64 valley runs out of land by 1970 (the map
    is 128x128 now). They need a tidy-up so they don't mislead.

## Suggested order

Item 1 first (it's small and it's my own testing doing the damage), then
2, 3 and 4. Items 5, 6 and 11 are small wins that could ride along with
any of those.
