# Porting gaps: the player's tank controls and aiming/gunnery UI

Read-only audit. JS reference: `prototypes/rustline-commander/` at commit `35266ce` (files `js/systems/tank.js`,
`js/systems/heavyweapons.js`, `js/hud.js`, `js/view.js`, `js/config.js`, `js/loadout.js`). Rust: `src/systems/gunnery.rs`,
`src/systems/tank.rs`, `src/systems/heavy.rs`, `src/systems/combat.rs`, `src/systems/mod.rs`,
`src/presentation/tank_view.rs`, `src/presentation/hud.rs`, `src/presentation/camera.rs`, `config/game.toml`.
Line numbers for JS are approximate where marked "~" (the JS files are long single-line functions).
Comments claiming "as in the JS" were not trusted; each behaviour was checked against the code path and its wiring.

Status: **missing** (no Rust code path or nothing drawn), **partial** (exists but reduced), **different** (behaves
or looks otherwise), **present**. Size: S = under a day, M = a few days, L = a week or more.

## Closure (2026-12-05)

Every row below was worked through on branch `claude/gap-carro-655a9f`. The sight is now drawn on the HUD as the JS's
convergence sight (iteration 181): `src/presentation/reticle.rs`; the old 3D gizmo ring and line are gone. Evidence:
`production/qa/evidence/carro-mirino-*.png` (`rustline --sight <folder>`), tests in `src/systems/gunnery.rs`,
`src/systems/armour.rs`, `src/systems/heavy.rs`, `src/systems/loadout.rs`, `src/presentation/reticle.rs`,
`src/presentation/camera.rs` and `tests/coax_auto.rs`.

Side by side with the JS on the same kind of scene (the README's closing rule): `carro-mirino-confronto-brandeggio.png`
(i181: cross, tether, traverse arc, ring with its reload arc), `-muro.png` (i141: the ring on the wall that stops the
round), `-coassiale.png` (i181: the coax's dashed ring and heat), `-corazza.png` (i193: the faces, the plate and the
odds). The scenes are not the same map: the JS shots are the prototype's own evidence at 35266ce.

| # | Outcome |
|---|---|
| 1 | Done: the cream cross at the mouse (`reticle.rs` `cross`), the system pointer hidden on the field |
| 2 | Done: screen-space ring with dark halo, `ring_w_px`, glow when ready, swell `snap` on coming on line, dashed when out of range |
| 3 | Done: `gunnery::surface_hit` (js `surfaceHit`); the ring lies on the wall, roof or slope the round meets (`Sight::surface`) |
| 4 | Done: reload arc round the ring, clockwise from its top (`ret_from`) |
| 5 | Done: tether from the cross to the ring while the turret turns (`Tank::aim_want`) |
| 6 | Done: traverse arc round the turret past `traverse_deg` |
| 7, 8, 9, 11, 13, 15, 20, 27, 29, 30, 34, 35, 36, 39, 43, 44 | Present before; unchanged (13: now drawn on the HUD, red X at the surface) |
| 10 | No change needed: in the JS `rr = sqrt(rng()) <= 1`, so `rr < 1.2` always holds; the Rust rule is the same |
| 12 | Done: `LineOfFire::curved`, `gunnery::Path` (howitzer and salvo lob, beams straight); the arc dashed amber, red past the block, its top dotted. The grenade launcher now lobs as in the JS (`speed_k`, `g_k` applied by the loadout) |
| 14 | Done: a straight round shows only the dashed red stretch past the block |
| 16 | Done: the least range arc as the mouse nears it (lobbed rounds, the weapon's `min_range_m`); the loadout also applies each weapon's least range to the aim |
| 17, 18, 19 | Done: coax held, its dashed ring on what it would hit (`Sight::coax`), the gun's ring dimmed, its heat arc, "INCEPPATA" and "MG fuori portata" |
| 21 | Done: COAX_LOOK per level of the Coassiale (tracer every n, colour, flash) and reddening with heat. Not ported: the tracers' droop (`g`) and the spent cases, cosmetic |
| 22 | Done: the gunner fires the coax alone at a man near the gun line from level 2 (`Battle::coax_target`, `coax_auto_level`, `coax_auto_deg` from data/), chevron over him. Command-mode auto fire does not apply: the Rust pause stops time |
| 23 | Done: Shift held blocks the cannon and the coax (`read_controls`) |
| 24 | Present: Shift marks exist for the salvo and the active systems (`active.rs`) |
| 25 | Done: the sight hidden in the pause and with the order menu open; the cyan command arrow drawn instead. The "PIANIFICA · V" label waits for the V planning (ui-comandi row on V) |
| 26 | Left to the commands stream: radio hold F is ui-comandi.md row 2 (the turret hold belongs to it) |
| 28 | Done: heavy aim radius (`heavy_radius`: laser, howitzer, salvo, rail) and grey ring for the howitzer's "why" and the laser's lock |
| 31 | Done: the flamethrower is a heavy kind (`heavy.rs` H5): reach to the first solid, cone, fuel and its HUD bar, burns men of both sides and suppresses them, fire on vehicles' plates, lights fires where it ends. Its look is simpler than js `napalmEmit` (flame puffs along the stream, no drops nor pools) |
| 32 | Done for the gun's rounds: a Horde vehicle under the ring (or across a flat round's line) shows its four faces, the lit one, plate, effective mm and the odds (`armour::odds`, js `armourOdds`). A heavy weapon shows none yet |
| 33 | Done: the ring's swell; the sounds were there |
| 37 | Done: the F1 line "Maiusc tenuto + click: segna bersagli (destro toglie)" |
| 38 | Done: the two radio tips (first move, first shot), `systems::Tutorial` |
| 40, 41 | Kept by decision: the scaled speeds and the camera pitches are documented choices (config/game.toml, spike.toml); for the playtest |
| 42 | Done: the camera looks `ahead_m` (4 m) ahead close in, none zoomed out |
| 45 | Not a JS feature |

## Table

| # | Feature | JS source (file:function, line) | Rust status | Rust evidence | Player-visible effect | Size |
|---|---|---|---|---|---|---|
| 1 | Gun cross at the mouse (4 arms, clear centre, cream) | js/hud.js `retCross` l.580; `drawCursor` l.707; config `ret_cross_gap` 3, `ret_cross_len` 6 | missing | No cursor or cross drawn anywhere in `src/presentation` (only picking, `tank_view.rs:144-146`) | No visible aim point at the mouse; the player aims at a ring on the ground | S |
| 2 | Convergence ring at the impact point, sized by spread, colour by state (grey reloading/out, red blocked, white on target, amber turning) | js/hud.js `drawReticle` l.634-705; js/view.js ~l.1138-1160; config `ret_ring_w` 2 | partial | `tank_view.rs:289-330` (`draw_sight`), 3D gizmo ellipse with the right axes (`gunnery.rs` `spread`, `tank_view.rs:318-323`); colours present, no screen-space width, no dark halo, no snap/swell (`ret_snap`), no glow when ready | Ring is thin and flat on the ground; reads poorly at the game camera | M |
| 3 | Impact point moves to the surface the round meets (wall, roof, slope) and the ring lies on it | js/view.js ~l.1138-1141 `surfaceHit` (iteration 141) | different | Ring drawn at `aim.p` on the ground (`gunnery.rs:276-292`, `tank_view.rs:318-319`); the shell still strikes the wall (`gunnery.rs:351-374`) | The ring shows a point beyond the wall while the round hits the wall: predicted impact is wrong | M |
| 4 | Reload arc filling round the ring, clockwise from the top | js/hud.js `drawReticle` ~l.690 (`retFrom`, `ret_reload_pad`) and `drawGunnerArcs` l.529-555 (left bracket) | missing on the sight | Reload is only a HUD bar (`hud.rs` `draw_panels`, reload bar at 24,58) and the ring turns grey | Reload progress is not read at the cross | S |
| 5 | Turret lag: tether line cross to ring while turret turns, fading as they meet | js/hud.js `drawReticle` ~l.705 (`ret_tether`) | missing | Turret lag itself exists (`tank.rs:381-396`, 50 deg/s, `aligned` 2 deg) but nothing draws it | Cannot see where the gun points against the mouse | S |
| 6 | Traverse arc round the turret past `ret_traverse_deg` 30 (dashed line from gun bearing to mouse) | js/hud.js `drawReticle` ~l.698-703; `drawGunnerArcs` l.541-544 (dashed line to `state.aimP`) | missing | No equivalent; `tank.aim_want` not used in presentation | The swing of the turret is not shown | M |
| 7 | Gun's elevation and "aligned" colour | js/systems/tank.js `gunElev` (tank.js ~l.178-182); config `gun_elev_speed` 30, `gun_elev_max` 35 | present | `gunnery.rs:289-290`; `tank_view.rs:279` (elev clamp to 35 deg, depress 8) | Barrel rises to the shot angle as in JS | - |
| 8 | Dispersion cone: grows with moving and turning, closes when still, grows with turret traverse | js/systems/tank.js `updateTank` dispersion block (~l.152-160); config `spread_min/move/turn` l.279-281, `spread_turn*0.6` for turret, `aim_time` l.284 | present | `gunnery.rs:256-272` (`Gun::tick`), same terms: `move_k` 0.85, `spread_turret_k` 0.6, `spread_grow` 6, `aim_time_s` 1.1 | Circle grows and closes as in JS; the drawn size follows it (`tank_view.rs:318`) | - |
| 9 | Scatter ellipse on each shot (`spread_long` 1.6, same area) and shot spread from firing | js/systems/tank.js `fireCannon` (~l.237-258) and `spread_fire` | present | `gunnery.rs:319-334` (`try_fire`); `spread_long` 1.6 `config/game.toml` [gun] | Same shot scatter | - |
| 10 | Aligned check for landing height: aim height used only when on target and within 1.2 of the ring | js/systems/tank.js `fireCannon` l.~241 (`tk.aligned && rr < 1.2`) | different | `gunnery.rs:328` uses `tank.aligned` only | Minor: a shot on target lands at aim height more often than in JS | S |
| 11 | Ballistic arc, 33 points from muzzle to the aim point, flight time | js/systems/tank.js `lineOfFire` (~l.210-228) | present | `gunnery.rs:182-239` (`launch_velocity`, `line_of_fire_into`), 32 steps (`line_points` 32), same arc as the shell (`Shell::fly`) | Predicted path matches the shell | - |
| 12 | Lobbed arc drawn differently: dashed amber to the block, red after it, apex dot; flag `curved` for howitzer/salvo/high arc | js/hud.js `drawReticle` l.~614-629 (`fl.curved`, apex `retDot`) | missing | `LineOfFire` has no `curved` flag or apex (`gunnery.rs:100-106`); arc drawn as one plain gizmo strip (`tank_view.rs:298-304`) | Arc reads as a plain line; no apex marker | S |
| 13 | Line-of-fire check: line red from the first solid point, red X at it | js/systems/tank.js `lineOfFire` (`block`); js/view.js `R3.hitX` ~l.1146 | present | `gunnery.rs:224-238` (`block`, clearance `line_clear_m` 3), `tank_view.rs:300-312` (red strip and X, 0.6 m half size) | Blocked lines turn red as in JS | - |
| 14 | Straight-round (bullet/flame) block: only the stretch past the block drawn red, dashed | js/hud.js `drawReticle` ~l.630-633 | partial | Whole arc drawn in the clear colour, red only from block (`tank_view.rs:300-305`) | Minor | S |
| 15 | Range: "FUORI GITTATA" in the HUD and grey ring when past range | js/hud.js `drawHUD` tank panel (~l.350-355), `drawReticle` (`a.out` grey) | present | `hud.rs` `draw_panels` (out-of-range text), `tank_view.rs:318-320` (grey) | Same | - |
| 16 | Least range (min range ring that shows only as the mouse nears it, red inside) | js/hud.js `drawReticle` ~l.614-625 (`S.minRange` ring, `near`) | missing | `min_range_m` 5 exists in `gunnery.rs:282` clamp only; no ring | Player does not see the 5 m floor | S |
| 17 | Coax out of range text "MG fuori portata" and its own circle | js/hud.js `drawReticle` coax block (~l.695-700); `drawGunnerArcs` l.552 | missing | No text; coax range clamp in `combat.rs:1660` only | Coax range limit not shown | S |
| 18 | Coax ring: dashed circle on what the coax would hit, dims the gun ring while coax held (`ret_coax_dim` 0.3) | js/hud.js `drawReticle` coax block (~l.690-706); js/view.js ~l.1160 (`R3.aimS`) | missing | `tank_view.rs` draws only the gun ring; `read_controls` sets `c.coax` (`tank_view.rs:117`) and the coax fires at the mouse (`combat.rs:1636-1660`) | Right button fires the coax with no ring telling where | M |
| 19 | Coax heat: outer bracket on the reticle (right side) and "COASS. CALDA" on jam | js/hud.js `drawGunnerArcs` right bracket l.537-541; `drawReticle` heat arc | partial | Heat bar and jam text in the HUD only (`hud.rs` `draw_panels`, coax heat, lines ~696-700); `combat.rs:1617-1632` heat and jam logic present | Heat readable only in the HUD corner | S |
| 20 | Coax heat math (locks when full, cools, unjams at `mg_unjam`) | js/systems/tank.js `coaxFx`/`fireTankMG` and js/config.js `mg_heat_time` 3.2, `mg_heat_spread` 0.7 | present | `combat.rs:1615-1632`, `combat.rs:1652` (`mg_heat_spread`), `config/game.toml` rules `tank_weapons.mg_heat_time` | Same lock and scatter from heat | - |
| 21 | Coax tracers every n-th round, colour by level, heated colour, spent cases (COAX_LOOK, 4 levels) | js/systems/tank.js `COAX_LOOK`, `coaxFx` (~l.300-325) | missing or unverified | No per-level look found in `tracer_view.rs`; coax tracer appearance not traced | Coax stream looks the same at every level | M |
| 22 | Coax auto-fire at men near the gun line (gunner on his own, `coax_auto_deg` 15, levels 2+) | js/systems/tank.js `tankSystems` coax auto; js/config.js `coax_auto_cmd`, `coax_auto_level`, `coax_auto_deg` l.321-325; js/hud.js `drawReticle` marker (chevron) | missing | No `coax_auto` in `src/` (grep) | Gunner does not fire the coax alone | M |
| 23 | Shift held: cannon and coax do not fire (Shift is the multi-target aim) | js/systems/tank.js l.16 `shiftHeld`; `updateTank` main-gun and MG branches use `!shiftHeld()` | different | `drive_tank` fires on `controls.trigger` with no Shift check (`systems/mod.rs` ~l.373-380); `read_controls` sets `c.coax` with no Shift check (`tank_view.rs:117`); only salvo input clears them (`heavy_view.rs:123-150`) | Holding Shift while shooting still fires the cannon | S |
| 24 | Shift marking for multi-target (non-salvo) weapons | js/systems/tank.js `shiftHeld` comment; js/hud.js help line "Maiusc tenuto + click: segna bersagli" | partial | Only the rocket salvo marks (`heavy_view.rs:123-150`, `heavy.rs` marks) | Other weapons cannot take Shift marks | - |
| 25 | Sight hidden in command mode and tactical pause; command arrow cursor instead | js/hud.js `drawReticle` only if not `cmd`; `drawCursor` l.707-728 (command arrow, "PIANIFICA · V") | different | `draw_sight` runs in `Update` unconditionally (`presentation/mod.rs:113`); no command cursor in Rust | Gun ring stays on screen during the pause and no pointer is drawn | S |
| 26 | Radio hold F: turret holds its bearing while the mouse gives orders; time slowed (`radio_slow` 0.4) | js/systems/tank.js `updateTank` (`state.radio` branch, l.~133); js/config.js `radio_hold`, `radio_slow` l.222-223 | missing | No KeyF binding in `src/`; turret always follows the mouse (`tank.rs:381-396`) | Turret swings while the player gives orders by radio | M |
| 27 | Turret traverse toward the mouse, 50 deg/s, drive of the turret by the hull | js/systems/tank.js `updateTank` (turret block), js/config.js `turret_speed` 50, `aligned_deg` 2 | present | `tank.rs:381-396` (`aim_turret`), `tank.rs:300` (carried by hull) | Same speed and tolerance | - |
| 28 | Heavy weapon aim ring radius (`heavyAimR`: laser 0.35, howitzer scatter, salvo scatter, rail by spread); grey for howitzer "why" and laser lock | js/systems/heavyweapons.js `heavyAimR` l.276-282; js/view.js ~l.1149-1158 | partial | Same generic gun ring for all kinds (`tank_view.rs:318-323`); no heavy radius, no grey for howitzer/laser; HUD lines do exist (`heavy.rs:801-830`) | Howitzer and laser show a ring that does not match their rules | M |
| 29 | Heavy weapon HUD line: rail charge bar, laser heat/lock, howitzer battery and why, salvo pod reload | js/systems/heavyweapons.js `heavyHudLine` l.284-296 | present | `heavy.rs:801-830` (`hud_line`), shown in `hud.rs` `draw_panels` | Same texts and bars | - |
| 30 | Heavy weapons fire: rail charge, laser beam, howitzer shell with fog check, rocket salvo marks | js/systems/heavyweapons.js `updateHeavy`, `fireRail`, `fireLaser`, `fireHowitzer`, `fireSalvoRocket` | present | `heavy.rs` (`fire_heavy` ~l.887, `fly_heavy` ~l.1226), `heavy_view.rs:draw_marks`, `draw_landings`, `draw_beams` | Heavy aiming modes work; visuals as beams and landing rings | - |
| 31 | Flamethrower as main weapon (cone, fuel, burning ground) | js/systems/tank.js `fireFlame` (~l.370-384); js/loadout.js l.28 (`flamer`) | missing | `heavy.rs:64` PORTED = rail, laser, howitzer, salvo; `loadout.rs:67` says the flamer waits; `weapon.flamer` in `data/base/weapons.toml:398` | The flamer can be bought in JS and cannot be mounted in Rust | L |
| 32 | Hover over a vehicle: its four faces round the ring, the face the shot meets lit, plate thickness and odds ("perfora 80%", "non perfora, graffia") | js/hud.js `retFaces` l.602-632, `retRoundOn` l.591-601; js/systems/armour.js `armourOdds` (via js/view.js) ; config `ret_faces` | missing | Armour geometry exists (`systems/armour.rs:123-175`, `box_ray`, `geom`) and resolves hits, but nothing reads it for the sight | Player cannot judge a shot against a tank before firing | L |
| 33 | Lock click when the gun comes on line; chime when the round is loaded | js/hud.js `drawReticle` l.641-643 (`sfx('lock')`, `sfx('ready')`); ring swell `ret_snap` | present (sound) / missing (visual) | Sounds: `presentation/sound.rs:530-545` (Lock, Ready on edges); no ring swell | Hear the click, no visual pop | S |
| 34 | Tank panel: HP bar, reload bar, weapon state text (RICARICA / ALLINEA / IN LINEA / FUORI GITTATA), rounds by kind with the loaded one lit, Tab hint, coax heat, system keys with recharge | js/hud.js `drawHUD` tank panel (~l.343-385) | present | `hud.rs` `draw_panels` (pace row, HP, reload, state text, rounds, coax, systems) | Same panel content | - |
| 35 | Pace row "Andatura": FANTERIA / MASSIMA, Caps Lock toggles | js/hud.js `drawHUD` (~l.348-353); js/systems/tank.js `toggleTankPace` | present | `hud.rs:643-649`; `tank_view.rs:121-124` (CapsLock toggles `drive.fast`) | Same | - |
| 36 | Armour status panel "STATO CARRO" | js/hud.js `drawArmor` l.1027-1080 | present | `hud.rs:523-600` (`draw_armor`) | Same content, not compared pixel by pixel | - |
| 37 | Key help line for driving (WASD, Bloc Maiusc, Mouse, Click, Destro, Tab, Spazio, Q/E, Rotella) | js/hud.js help lines (~l.288-292) | partial | F1 list `hud.rs:1034-1041`; the "segna bersagli" (Shift marks) line is missing | Shift marking not explained to the player | S |
| 38 | First-move and first-shot radio tips (tutorial, tut 0-2) | js/systems/tank.js `updateTank` tutorial block and `fireCannon`/`fireTankMG` (`say('Radio', ...)`) | missing | No tutorial text found in `src/` for these lines | New player is not told that the turret lags or what Space does | S |
| 39 | Driving feel: WASD, reverse steering inversion, accel 6, brake x2, slide, glance, unstick | js/systems/tank.js `updateTank`, `tankFits`; js/config.js l.254-266 | present | `tank.rs:265-351` (`drive`, `advance`, `unstick`), `config/game.toml` [tank] | Same rules, values below | - |
| 40 | Driving speeds: forward 7, reverse 3.5, turn 60 deg/s (JS config) | js/config.js `tank_speed` l.254 (7), `tank_reverse` l.256 (3.5), `tank_turn` l.258 (60) | different (scaled) | `config/game.toml` [tank]: `speed_m_s` 8.75 ("(7 x 1.3) - 0.35"), `reverse_m_s` 4.375, `turn_deg_s` 75 ("60 x 1.25") | Tank is about 25 percent faster and turns faster than in JS; the scale is documented, check it in the playtest | S |
| 41 | Camera pitch: 20 deg close, 52 deg far, eased | js/config.js `cam_pitch_near` 20 (l.225), `cam_pitch` 52 (l.224); js/view.js `camPitch` (eased, `t*(2-t)`) | different | `config/game.toml` [camera] `pitch_near_deg` 33, `pitch_far_deg` 56; linear `camera.rs:237-240` | Camera is flatter when close and looks less steep far out; a deliberate choice per the spike.toml comment | S |
| 42 | Camera looks ahead of the tank when zoomed in (`cam_ahead` 4 m) | js/config.js `cam_ahead` l.226; js/view.js ~l.779-797 | missing | `camera.rs:270-294` follows the tank and mouse look only (`look_k` 0.22, `look_max_m` 12) | Less forward view when driving close in | S |
| 43 | Camera follow (4/s), mouse look, zoom 35-160 m, start 84 m, FOV 32, Q/E quarter turn | js/config.js `cam_dist*`, `cam_fov` l.234-237; js/systems/play.js | present | `config/game.toml` [camera]; `camera.rs:252-294` | Same values | - |
| 44 | Camera shake on shots and blasts | js/view.js (`cam.shake`), js/systems/tank.js `fireCannon` | present | `camera.rs:14-119` (`ShakePlugin`, `blast_shake`) | Same | - |
| 45 | Lead indicator for moving targets; numeric range readout | none in JS (`leaderMark` in js/hud.js is the squad leader) | N/A | - | Not a JS feature; do not port | - |

## The 5 most player-visible gaps

1. **No gun cross at the mouse (row 1), and the impact ring is thin and flat (row 2).** The player aims at a
   ring on the ground with no marker under the cursor. JS draws a cream cross at the mouse and a ring whose
   width, halo and snap make it readable. Fix: draw a screen-space cross and a ring stroke with halo.
   Size S for the cross, M for the ring.
2. **The predicted impact is wrong behind cover (row 3).** The ring stays on the ground at the aim distance even when
   a wall or roof stops the line; the shell then hits the wall. JS moves the impact to the surface the round meets.
   Size M. This is the most serious gap for gameplay.
3. **Turret lag and reload are not drawn on the sight (rows 4, 5, 6, 18).** No reload arc on the ring, no tether
   to the mouse while the turret turns, no traverse arc, no coax ring or coax heat bracket. The JS sight answers
   "where is the gun, where am I aiming, when can I fire, what will the coax hit" in one place. Size M.
4. **Shift and the sight are wrong in modes (rows 23, 25).** Holding Shift still fires the cannon and the coax
   (JS blocks both, because Shift is the multi-target aim). The gun ring stays on screen in the tactical pause
   where JS shows the command arrow. Size S.
5. **No hover armour readout over vehicles (row 32), and the flamer cannot be mounted (row 31).** Before a shot the
   JS shows the faces and the odds ("perfora 80%"); Rust resolves the same armour only after the hit. The
   flamer is a shop weapon in JS and is refused in Rust (`heavy.rs:64`). Size L each.

Not checked in depth: exact colours and widths of the HUD panel (only the content was compared), tracer look per
coax level beyond row 21, and the JS `ordermenu` interaction, which belongs to the squad-orders audit.
