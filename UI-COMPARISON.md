# The two interfaces compared (milestone F, step 1)

Comparing the tile game's interface (master at 6981bbd, just before the
merge) with the free world's (master now): every panel, button, key,
readout, window, sound and message. Kyle, 9 Dec 2026: everything is to be
brought over as part of milestone F; where something doesn't fit the free
world, he decides.

## Status (9 Dec 2026)

Done, on master: 1 saves (1f0f06e), 2 undo (6e0d7ef), 3 icons and 4 the
demand meter (a3cb52b), 5 locked tools and 6 the cursor's preview
(ccafc71), 7 Widen (67d596c), 9 the top bar, 10 the Town box and the
tool-pick click of 11 (35b7778), 13 the controls sheet (6e0d7ef).
The building-finished chime of 11 (1972a58), and 12 shop-sign lettering
(7f7ec97) and walkers (a39eb02).
Kyle confirmed (9 Dec, "Yes to all four"): the county lane widens on
the town's land, Widen clears both sides, "Wanted:" sits in the demand
meter, and Y digs up sewers.
Kyle's answers to A to D (9 Dec, "Go with your picks"), done: A, Alt and
the old letter shows each overlay (O and Shift+O stay); B, every service
has its own key again (Z F C V N M G as the tile game, and new ones where
its letters are tools now: D depot, Q port, ' sewage works, / grain
elevator, S mall); C, no R: a service turns to face its road by itself;
D and 8, the College and the Port are back.

## Missing: to bring over

1. **Saves.** The tile game had:
   - five save slots and three rotating autosaves;
   - the Saves window (F9) with "Save here" and "Load" on each slot, and "Saves…" on the menu;
   - a confirm box before loading over a town in play or saving over a different town.

   The free world has one file. **Worse, the autosave writes to that same file:** start a new town and, five minutes later, the saved one is overwritten. F9 also loads over the town in play without asking. This should be fixed first.
2. **Undo.** Ctrl+Z and an Undo button took back the last build (for up to six months); the button's tooltip said what it would undo. The free world has none.
3. **Toolbar icons.** A drawn icon on each tool, recoloured with each era's skin. The free world's toolbar is text only. Every tile tool had one (27 in all), and most carry over. New icons are needed for the free world's own tools: country lane, avenue, boulevard, raised, pave and unzone.
4. **Demand meter.** Three bars (homes, shops, mills) above the zoning tools. The free world only has the "Wanted" arrows in the top bar.
5. **Locked tools.** Tools not yet available were greyed out, and hovering one said why and when it arrives. In the free world everything can be picked, and the refusal only comes on the click. Examples: avenues until 1900, boulevards until 1910, expressways until 1950, parking until the motor age, services by era.
6. **Building preview by the cursor.** While dragging, a box by the cursor gave:
   - the cost and the upkeep it adds a month;
   - the residents displaced and jobs destroyed;
   - notes such as land purchases left this era.

   The free world gives the length and cost only, in the side panel's Here box, which Tab hides. It gives no upkeep and no displacement.
7. **Widen.** A road could be upgraded in place. The free world refuses to build along an existing way, so upgrading means bulldozing and drawing again. That's a big gap for a game about retrofitting.
8. **College and Port.** Two tile services the free world doesn't have (the Port goes on a waterfront).
9. **Top bar items:**
   - the time of day;
   - the era's name;
   - food grown at home (when the farms matter);
   - "Motor age in N yrs" before 1915.
10. **Town box items:**
    - car owners;
    - freight by truck;
    - abandoned buildings;
    - what services cost a month;
    - peak population;
    - "Behind the times: N services, x% of streets, $ to bring up to date";
    - the tool in hand.

    The free sim already works these out; they just aren't shown.
11. **Sounds.** Picking a tool clicked. The building-finished chime is gone (already on F).
12. **Shop-sign lettering** and **walkers**: already on F.
13. **The controls sheet.** It doesn't mention:
    - turning the camera with , and .;
    - scrolling at the screen edge;
    - Tab for the side panel.

    It also says "drag" to build, but drawing is click, then click.

## Different: questions for Kyle

- **A. Overlay keys.** Each overlay had its own letter key (Q W E R T Y U I O P A S D). Now there's only O / Shift+O to step through them, plus the panel buttons, because those letters are tools now. Keep it that way, or give each overlay a key again (say Alt plus the old letter)?
- **B. Service keys.** Each service had its own key (Z police, X fire, C school, V college, M hospital, N park, G waterworks and so on). Now B steps through them. Bring back one key each? Z, C, V, M, N and G are free.
- **C. Turning buildings.** R turned a building that isn't square while placing it. In the free world a service turns to face its road by itself. Is that enough?
- **D. College and Port.** Bring both over as services, as they worked in the tile game?

## The same, or better: no work

- **Menu:** the main menu and pause menu, with sound and music settings (the Saves button is missing; see 1).
- **Help:** the tutorial and the controls sheet.
- **Top bar:** money, tax, jobs, jobless and vacancy, plus the commute and Wanted.
- **Side panel:** collapsible sections; Tab and H hide it.
- **Budget:** tax, the services' budget, and bonds.
- **Reports:** all five pages, with the same content.
- **Map:** the minimap (click and drag).
- **Eras:** the era cards and skins.
- **Events:** the offer dialog and toasts; money alarms and the fire bell pause the game.
- **Camera and time:** photos (F12), day and night; the camera (orbit, pan, zoom, edge scroll, , . to turn, Home); the speed buttons, which moved to the toolbar.

## Dropped on purpose

- **The demo town** (Kyle: the tutorial does its job).
- **The macroquad front end**, with its 2D tile view.
- **Developer galleries and tours.**
