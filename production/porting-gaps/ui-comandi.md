# Porting gaps: squad command interface and the tank's UI aids

Audit (read-only) of the player's command interface for squads and the tank's UI aids.
JS reference: `prototypes/rustline-commander/` at commit `35266ce`. Rust: `src/presentation/`, `src/systems/`.
Checked: each JS behaviour against the Rust code path, the system registration (`add_systems`) and the key binding
(`KeyCode::...`). Comments claiming "as in the JS" were not trusted on their own.

Status legend: **missing** (no Rust code path), **partial** (exists but reduced), **present-but-unwired**
(code exists, not registered or not reachable from input), **present**.
Size: S = under a day, M = a few days, L = a week or more.

## Table

| # | Feature | JS source (file:line) | Rust status | Rust location or notes | Size |
|---|---|---|---|---|---|
| 1 | Units behind hills, trees, walls drawn as see-through coloured silhouettes (green ours, red raiders) | js/view.js:867-881 `addXray` (twin mesh, `GreaterDepth`) | missing | No second depth-greater pass anywhere in `src/presentation`. `hide_unseen_raiders` (interface.rs:491) only hides unseen raiders, it draws nothing behind walls | M |
| 2 | Radio key F held while driving: time runs at `radio_slow` (0.4), orders by mouse, WASD still drives, turret holds | js/systems/play.js:19, 46-56 `radioUpkeep`; config.js:222-223; hud.js:396 | missing | Only Space (squad_view.rs:403-433) stops time, and it stops it completely (`Time<Virtual>::pause`). No KeyF binding, no slowed time. The port took a different design: a full stop, not a 40% slowdown | M |
| 3 | Order planning with V held: orders wait for the go, a V tap sends all waiting squads ("al mio via") | js/systems/play.js:61-64 `goKey`; squads.js:836-851 `releaseGo`, 886-893 (wait in `issueOrder`) | missing | No KeyV in presentation or systems (only a campaign-map key in campaign/recon.rs:95). No `goWait` state in `src/systems/orders.rs` | M |
| 4 | Planned (not yet sent) orders greyed: pointer, markers and the squad's sector line | js/hud.js:315, 711; js/systems/combat.js:257 | missing | Depends on row 3. Nothing to grey | S |
| 5 | Fire cones of the picked squad: one fan per man (where each man looks), cone of the sector, reach over the ground; ambush shows no cone | js/systems/sectors.js:236-253 `sectorEyes`, `drawSectors`; hud.js:314 (gated on command mode) | partial | squad_view.rs:803-815 draws one fan from the squad centre for `q.sector` only. No per-man eyes, no reach over the ground, no drawing for `Task::Ambush` (orders.rs:48, 178, 229) | S |
| 6 | Drag a squad card onto an escort post round the tank to set where the squad stands | js/systems/squads.js:1051-1055, 1063-1064 (`cardDrag`); formation.js:177-190 `escortPostAt`, `assignPost`; hud.js:715, 937-950 | missing | Posts are drawn (squad_view.rs:816-832) and assigned only by `formation::escort_assign` from the squad order. There is no manual assignment and no card drag (cards only take clicks, hud.rs:769-812) | M |
| 7 | Ghost men: a man-shaped ghost at each spot where each soldier will stand, for the move order being aimed | js/hud.js:922-925 `ghostMan`; 951-998 `drawOrderAids` (line 977); squads.js:197 `coverSpotsAt` | missing | Rust shows only a ring on the clicked point after the order (squad_view.rs:844) and a count of men "al coperto" in the squad line (squad_view.rs:920-938) | M |
| 8 | Cover map while giving a move order: coloured cover pips over the ground within `cover_show` m of the mouse | js/hud.js:805-818 `coverPip`, 819-849 `coverMapAt`, 837 `drawCoverMap`; config.js:536 `cover_show`; hud.js:972 | missing | No cover-of-point function in presentation. The cover score exists in the simulation (combat.rs cover factors) but is not shown | M |
| 9 | Cover shield over each man while orders are given (heavy, light, none) | js/hud.js:906-922 `drawCoverShields`, 849-862 `shieldIcon`; config `cover_shields` | missing | No shield drawing | S |
| 10 | Cover badge under the mouse: "Copertura pesante / leggera / Allo scoperto / Al riparo del mezzo" | js/hud.js drawOrderAids badge block (about lines 979-986) | missing | Nothing equivalent | S |
| 11 | Squad card order labels: Imboscata / Si apposta / In agguato / Agguato: fuoco! / Segue / Ripiega / Attacca / Soppressione / Ricognizione / Contatto / Scorta / Sorveglia / Assalto / Sulla jeep | js/hud.js:468 | partial | hud.rs:870-877 gives only Sale a bordo, Sale sul mezzo, Entra, Nell'edificio, Sul mezzo, Ferma, In marcia, In posizione. Ambush, attack, suppress, retreat, follow, recon and watch read as "In posizione" or "Ferma" | S |
| 12 | Radio ring of the tank in the world, plus each linked radio operator's ring | js/view.js:116, 1116-1141; js/hud.js:171-172 | partial | Only the minimap draws the ring (minimap.rs:271). No ring in the 3D view | S |
| 13 | Left-drag rectangle to select squads and men (dashed box) | js/systems/play.js:137-142; js/hud.js:710 | missing | Squads are picked by click on a man (squad_view.rs:591-600) or by 1-9. No box | S |
| 14 | Backspace: halt all selected or quick squads, drop queued waits | js/systems/play.js:96 `quickStop`; squads.js:834 | missing | No KeyCode::Backspace anywhere in presentation or systems | S |
| 15 | Alt+1-4: move the chosen soldiers into squad N (regroup) | js/systems/play.js:89; squads.js:938-951 `regroupTo`, 966 `moveUnits` | missing | No AltLeft/AltRight binding. The only transfer is the Job split (systems/solo.rs) | M |
| 16 | Drag a soldier onto another card, or onto an empty slot, to make or join a squad | js/systems/squads.js:1010-1030, 1063 `dragSoldier`; js/hud.js:416-487 | missing | Dragging of soldiers does not exist in Rust | M |
| 17 | Gunner arcs: reload bracket (left) and coaxial heat bracket (right) round the aim point | js/hud.js:529-557 `drawGunnerArcs`; called at 722; config `cursor_bracket_r`, `cursor_bracket_deg` | missing | tank_view.rs:289-330 `draw_sight` draws the line of fire and aim ellipse only | S |
| 18 | Convergence reticle (default `reticle_style` 1): centre clear, rings and crosses | js/hud.js:634-706 `drawReticle`; 716; config.js:400 | partial | draw_sight (tank_view.rs:289) draws a line and an ellipse. Same role, different drawing. Not checked pixel by pixel | M |
| 19 | Area suppression on a dragged sector: a steady stream on the sector arrow's tip, seen or not | js/systems/sectors.js:52-85 `orderSuppArea`, 66 `areaFireStep`, 61 `areaFiring` | missing | combat.rs has a `Target::Area` for shells and grenades, but no sector-area order exists in orders.rs | M |
| 20 | Figure size toggle on the minimap (figures grow with zoom) | js/hud.js:409-412; js/systems/squads.js:997 `cycleFigFar` | missing | None | S |
| 21 | Rename a squad by clicking its name on the card (text entry; keys go to the name) | js/systems/squads.js:1061; js/systems/play.js:68; js/hud.js:429 | missing | No rename state in presentation | S |
| 22 | Shift held: infantry walking pace (hold) | js/hud.js:513 ("Bloc Maiusc: passo fanteria / massima") | partial | CapsLock toggles the pace (tank_view.rs:124). A different binding, same effect on the pace | S |
| 23 | Squad sector cone and bearing drag with the right button, and the sector held after arrival | js/systems/sectors.js:31-38, 247-254; js/hud.js:314 | present | squad_view.rs:603-661 (right-drag arrow), 833-836 (arrow), 803-815 (cone). Partial detail covered in row 5 | - |
| 24 | Pause with WASD pan | js/systems/ordermenu.js:192 `panCamera`, 204 `setTacticalPause` | present | squad_view.rs:403-447 `toggle_pause`, `pause_pan` | - |
| 25 | Keys 1-9 pick squads (Shift adds, Alt regroups per row 15) | js/systems/play.js:88-90 | present | squad_view.rs:530-546 (Alt part missing, see row 15) | - |
| 26 | Backquote selects every squad | js/systems/play.js:90 | present | squad_view.rs:538 | - |
| 27 | Z: follow the tank; X: cycle posture; U: get out of the tank | js/systems/play.js:94-95; squads.js:825-866 | present | squad_view.rs:547-575 (`quick_squads`, Z, X, U) | - |
| 28 | Right-hold order menu on the tank and on the ground (numbered rows, Tab, Enter) | js/systems/ordermenu.js:11-66, 142-191; squads.js:868 | present | ordermenu.rs (the tank rows, `draw_order_menu`, Tab, Enter, Space); squad_view.rs:236-392 (ground rows) | - |
| 29 | Seguimi posts drawn round the tank in the pause | js/hud.js:930-950 `drawEscortPosts`; js/systems/formation.js:146-158 | present | squad_view.rs:816-832 (`draw_squad_gizmos`), formation.rs:249 `escort_point`, 405 `escort_upkeep` | - |
| 30 | Tank formation button on the cards (Col carro / Protezione) | js/systems/formation.js:56-57; js/hud.js:417-420 | present | hud.rs:783-790; formation.rs `TankFormation::cycle` (183) | - |
| 31 | Squad card: click to select, click the posture tag to cycle | js/systems/squads.js:1040-1060 | present | hud.rs:769-812, 881-886, 956; posture_tags at hud.rs:1265 | - |
| 32 | Men's health and morale bars, rank pips, gold job corner on icons | js/hud.js:440-457 | present | hud.rs:440-457 (rank pips), 851-853 (morale bar), 819 | - |
| 33 | Soldier's XP line under the mouse | js/systems/jobs.js:77-89 `drawXpTip` | present | hud.rs:766 | - |
| 34 | Job choice panel beside the card | js/systems/jobs.js:92-109 `drawJobPick`, `jobPickInput` | present | hud.rs:757, 889 (rows with what each Job does or why not) | - |
| 35 | Tab cycles the shell types | js/systems/tankscreen.js; loadout.js | present | tank_view.rs:127 | - |
| 36 | Camera: Q/E turn, wheel zoom | js/systems/play.js handleInput (KeyQ, KeyE, wheel) | present | camera.rs:256-261 | - |
| 37 | Shift-click marks heavy-weapon targets (right click clears) | js/hud.js:513 (help text: "Maiusc tenuto + click: segna bersagli") | present | heavy_view.rs:131-138 (shift marks, marks drawn at 154) | - |
| 38 | Radio log and floating texts | js/hud.js; js/systems/*.js `say`, `floatText` | present | interface.rs `RadioLog`, `Floats`; hud.rs `draw_cards_and_log` | - |
| 39 | F1 help panel, F2 development panel | js/systems/play.js:63, 73; hud.js:1094 | present | interface.rs:528 (F2), 542 (F1); hud.rs:1046 | - |
| 40 | Tank screen (K) with its detail panel | js/systems/tankscreen.js | present | tankscreen.rs | - |
| 41 | Squads hear only within radio reach; quick orders go to the heard squads | js/systems/squads.js:122; ordermenu.js; loadout.js:432-453 `relays` | present | squad_view.rs:137-147 `quick_squads`; jobs.rs `relays`, `heard_at` | - |
| 42 | Sector order menu for the ground under the mouse | js/systems/sectors.js:255-300 `sectorMenuFor` | present | squad_view.rs:236-258 `primary`, 339-392 `menu_rows` | - |
| 43 | Sight line of fire through the gunner's view | js/hud.js:634 (see row 18) | present | tank_view.rs:289 `draw_sight` (basic form; see row 18) | - |

Notes on the table:
- Row 23 is present; its detail is in row 5 (partial) and row 18 for the sight.
- Row 43 repeats the basic sight of row 18 as present, so it is not counted twice.

## Counts

Status over the 43 rows:

- missing: 17 (rows 1, 2, 3, 4, 6, 7, 8, 9, 10, 13, 14, 15, 16, 17, 19, 20, 21)
- partial: 5 (rows 5, 11, 12, 18, 22)
- present-but-unwired: 0
- present: 21 (rows 23-43)

No feature exists in a present-but-unwired state; the nearest case is the Task::Ambush state (orders.rs:48, 178), which is wired but not drawn (rows 5 and 11).

## The five most player-visible gaps

1. **Units behind walls are invisible** (row 1). The JS showed every unit through cover as a coloured silhouette; in Rust a man behind a building simply vanishes. This is on screen all the time.
2. **No preview when giving a move order** (rows 7-10). Ghost men, cover pips, cover shields and the cover badge are all missing. The player commits orders blind to where men will stand.
3. **No radio hold** (row 2). The core command loop of the JS (hold F, order at 40% time while the tank drives) does not exist. Rust only has a full stop on Space, which changes how the player plans fights.
4. **No order planning with V** (rows 3-4). Orders cannot be queued and released together, and planned orders are not greyed.
5. **Formation cannot be set by dragging cards to posts** (row 6). The posts show round the tank, but the player cannot place a squad on one.

## Method and limits

- JS files enumerated by grep and reading of `js/hud.js`, `js/systems/play.js`, `ordermenu.js`, `sectors.js`, `formation.js`, `squads.js`, `jobs.js`, `tankscreen.js`, `view.js`, `config.js` at `35266ce` (extracted to the scratchpad, not the repo).
- Rust checked by grep for key bindings (`KeyCode::`), the registration in `presentation/mod.rs` and `interface.rs`, and the drawing functions. Rendering quality was not inspected visually and no build was run.
- Row 18 and row 5 are judged by reading code, not by screenshots; the convergence reticle may differ more than the note says.
- No file other than this one was edited, nothing was built, nothing committed.
