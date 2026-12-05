# Porting gaps: vehicles (raiders, our transports, the command tank)

Scope: read-only audit of the Rust port against the JS prototype frozen at 35266ce (`prototypes/rustline-commander/`). Static reading only, no run, no build. Status: `missing` / `degraded` / `different` / `present`. Size: S / M / L.

## Table

| Behaviour | JS source | Rust status | Evidence (Rust, values) | Likely player-visible effect | Size |
|---|---|---|---|---|---|
| Hull steers to farthest reachable path point (`veh_lookahead` 3.5) | js/systems/unitstep.js:252 `driveAlong`, :216 `vehLine` | present | src/horde/drive.rs:212 `drive_along`, :157 `line`; lookahead 3.5 (data/base/rules/vehicles.toml:12) | none expected | - |
| Whole-hull fit test (corners on ground, step <= tank_step_max+0.5) | unitstep.js:180 `vehCanGo`, :191 `vehFits` | degraded | drive.rs:119 `can_go`, :126 `fits`; step 1.5 (tank.toml:17). Walls judged only by ground step, not voxels | vehicles may clip into thin walls/buildings edges | M |
| Trees block a raider hull | unitstep.js:182 `treeBlocks` | missing | drive.rs:9-10 says trees "stop nothing" | raiders drive through trees | M |
| Voxel walls: "top - ground > 1 and not soft" blocks | unitstep.js:181-183 | different | Replaced by `obstacles::Over` blockers + step rule (drive.rs:9) | similar in practice; verify on built walls | S |
| Shallow water slows to 0.55 | unitstep.js:252 (`shallow`) | present | drive.rs:253-254 (`shallow` 0.6 threshold, x0.55) | none | - |
| Wedged: unwedge within veh_unwedge 1.5 m | unitstep.js:232 `vehUnwedge` | present | drive.rs:174 `unwedge`; tactics.toml:77 | none | - |
| Back out after jam, then new way; exact-time follow | unitstep.js:257-266 | present | drive.rs:220-237; `exact_t` set in mod.rs:840 | none | - |
| Slide along obstacle (5 bearings), then speed loss | unitstep.js:306-313 | present | drive.rs:315-327 | none | - |
| Pivot blocked by wall: creep, then back out and remember corner (`avoidPts`) | unitstep.js:272-283 | present | drive.rs:273-286; mod.rs:361-398 `send` uses `avoid` and `corner_r` 2 | none | - |
| Turn rate per hull (`hullTurnMove` boss 45; else max(60, hull_turn_enemy x1.4)) | unitstep.js:279; entities.js:86 `hullTurn` | present (values equal) | mod.rs:828: enemy vehicles 126 deg/s; boss 45 (units.toml:217). JS `hull_turn_<kind>` keys never match enemy kinds, so 126 is correct | none | - |
| Wheels turn only as they roll (`veh_wheel_turn` 0.35) | unitstep.js:263 | present | drive.rs:263 | none | - |
| Speed on turn (`cos(off)`), accel 4 m/s2 | unitstep.js:263-311 | present | drive.rs:272, :311; accel 4 (vehicles.toml:11) | none | - |
| Give way to moving lower-id hull; `veh_gap` 1.2 | unitstep.js:294-309 | present | drive.rs:290-310; gap 1.2 (vehicles.toml:8) | none | - |
| Convoy departure stagger (`veh_convoy_gap` 0.9 s, nearest first) | unitstep.js:259 (`departT`), issueOrder | missing | No reference to `veh_convoy_gap` anywhere in src/ (only data/base/rules/vehicles.toml:9) | vehicles sent together jam on the same gap, the iteration-144 bug returns | S |
| Reverse to face a far-behind order (`veh_reverse_d`) | unitstep.js:297-299 | present-equivalent | value 0 in JS and Rust (tactics.toml:76): never fires in either; no reverse code in drive.rs | none | S |
| Yield timeout `veh_yield_max` 5 s, stop if within 6 m | unitstep.js:340-346 | present | drive.rs:359-366 | none | - |
| No-headway unstick `unstick_time` 1.6 s, RepathNear jitter | unitstep.js:319-326 (`stuckT`) | present | drive.rs:367-374 (rule `soldiers.unstick_time` 1.6; mod.rs:334); jitter mod.rs:845 | none | - |
| Hull tilt from 4 corners | unitstep.js:122 `tiltVehicle` | present | drive.rs:385-397; l=1.05r, w=0.6r; eased 6/s | minor, check JS corner set | S |
| Vehicle height: drawn ground (`surfaceY`) | unitstep.js:~390 (updateUnits) | different | mod.rs:855 uses `ground_at().ground_m` (no smoothing), vy eased 12/s | bobbing or jaggy hulls on slopes | S |
| Hull turns toward a still target (`!moving && face==null` -> `hullTurn`) | unitstep.js:8-121 (updateUnits, target branch) | missing | fire.rs:283-286 turns only turret; mod.rs:851-854 turret only; no hull `turn_toward` on foe | enemy bikes/trucks stand sideways while firing | M |
| Turret rate per kind (bike 400, buggy 240, truck 160, tank 50, SPG 35) | unitstep.js:150 `turretRate`; enemies.js turret fields | present | units.toml:302,316,330,345,359 = turret_dps; fire.rs:285 | none | - |
| Turret return/scan when idle (`turret_return` 2, `turret_scan` 0.6) | unitstep.js:171 `watchYaw`, :117-119 | degraded | mod.rs:853 turret snaps to hull heading; no scan sweep, no `lastFoe` memory | idle turrets stare at the nose, not at the last foe | S |
| Fire gate: aligned within alignTol (0.2 rad default), cooldown rate +-15 % | unitstep.js:94-112 | present | fire.rs:286, :287-290 | none | - |
| Vehicles fire on the move | unitstep.js:105 (`e.veh` exempt from moving check) | present | fire.rs:186-300 has no moving gate | none | - |
| Cover/hit odds from moving target and vehicle | unitstep.js (hit odds) | present | fire.rs:308 `hit_chance(... v.d.moving, t_moving, cover, vehicle)` | none | - |
| Standoff: tank 26 m, approach to 0.85x; SPG 60 m, back off under 0.5x | content/base/enemies.js:28-29, :156-164 | present | mod.rs:677-692 | none | - |
| Hull-down seek at standoff/holding | hulldown.js:50 `seekHullDown` | present | mod.rs:561-584; hulldown.rs | none | - |
| Bike/buggy circle (`circle_radius`, 3 s, side by id) | tactics.js:274 `circleTarget`, enemies.js:25-26 | present | mod.rs:535-556 `circle` (same 3 s, 4 tries, 0.8 offset) | none | - |
| Truck drops men at `truck_unload` 26 m or half hp | enemies.js `carry`, unloadTruck | present | mod.rs:666-676; horde.toml:19 | none | - |
| Vehicle decision cadence (think 0.35-0.5 s) | unitstep.js:21 `e.think = 0.35 + rng*0.15` | present | mod.rs:638-642 (`think` 0.35 + 0.15 roll) | none | - |
| Vehicle sight: `ai_veh_sight` 38 m | config.js:865 | different | mod.rs:615 uses `cfg.ai.sight_m` (ai_sight 32, not the vehicle value); mod.rs:649 `sees` with that sight | enemy vehicles spot the tank later than JS | S |
| Engagement: keep 12 m to target, else approach to 12 m | enemies.js: leash/band (unitstep.js:537-548 `g.known`, bandLeash) | different | mod.rs:707-711 hardcodes `keep = 12.0`, `+4.0`, `d > 4.0`, `2.0 s` repath (not data-driven) | enemy vehicles charge closer than the band leash allows | M |
| Patrol with jitter (+-1.5 m, id-based) | unitstep.js:~493-496 | different | mod.rs:723-733 random +-3 m jitter with `rolls` | small | S |
| Dismount troops from a stopped truck | ride.js:35-51 `dismount`/`unloadVehicle` | present | src/horde/trades.rs `unload_trucks`, mod.rs:746 | none | - |
| Our transports: seats, board, dismount | ride.js:15-64 (`RIDE_SEATS`, `rideUpkeep`) | present | src/systems/transport.rs:1-21, :261-294 `free`, :392-410 dismount | none | - |
| Our transports: speed/hp | config.js:685-701 (jeep 10.5, htrack 8) | present | units.toml:144 (10.5), :156 (8) | none | - |
| Transport hull turn (`hull_turn_jeep` 130, htrack 80) | entities.js:86 (only for `hull_turn_<kind>` keys) | present (JS keys for ours unused in Rust too) | data/base/rules/ai.toml:81,84 unused by drive for ours | none | - |
| Command tank: max speed 8.75 (tank_speed 7 x1.3 - 0.35), march 3.8 | vehicle.js:32-76 `tankStats`, tank.js:70 | present | config/game.toml:166-167; tank.rs:270-272 (march unless `fast`) | none | - |
| Command tank: reverse 4.375, accel 6, turn 75 deg/s | vehicle.js:32-76; config.js:257-258 | present | config/game.toml:168-170; tank.rs:278, :283-284 | none | - |
| Command tank: reverse accel doubling on direction change | tank.js:72 (`acc x2`) | present | tank.rs:278 | none | - |
| Command tank: slide bearings, glance 70 deg/s, slide keep 0.92, blocked 0.6 | tank.js:99-112 | present | config/game.toml:176-181; tank.rs:305-332 | none | - |
| Command tank: wedge search (unstick 0.8 s, rings 0.4-3.0 m) | tank.js:113-122 | present | config/game.toml:186-188; tank.rs:335-351 | none | - |
| Command tank: other vehicles block the hull (`vehicleBlocked`) | tank.js:243-250, :92-100 | missing | tank.rs:12-13 defers "other vehicles" to P5; systems/mod.rs:356-365 passes only `obstacles::Over` | player tank drives through enemy/our hulls | M |
| Command tank: crushes soft props and infantry above crush_speed | tank.js:17-30 (`crushColumn`), unitstep.js:129 | present | horde/hit.rs:121-139; combat.rs:1782-1785 | none | - |
| Command tank: ford slow 0.6 and deep water | tank.js:72 (`shallow` 0.6) | different | tank.rs:266-269 threshold `ford_depth_m` 0.12 vs JS `shallow()` (to verify) | fords may slow differently | S |
| Command tank: turret 50 deg/s, aligned 2 deg | tank.js:121-128 (`S.turret`, `aligned_deg`) | present | tank.rs:381-396; config/game.toml:194-195 | none | - |
| Command tank: turret follows hull and tracks mouse | tank.js:117-120 | present | tank.rs:300 (`turret_yaw += ang_diff`); systems/mod.rs:366 | none | - |
| Tank pitch/roll and height | tank.js:95-101 | present | tank.rs:353-377; reach 3 m, sink 0.5, follow 10/8 | none | - |
| Frame rate: vehicles stepped in Update, dt clamped to 0.05 | unitstep.js updateUnits (per frame) | different | horde/mod.rs:809 `min(0.05)`; drive_all in Update (mod.rs:929); command tank in FixedUpdate (systems/mod.rs:139) | vehicles and tank run on different clocks; low fps slows raiders | M |
| Hardcoded tuning in drive loop (12 m, 4.0, 0.6, 1.6 m/s backing, 0.9 s) | JS uses tune.* for all | different | mod.rs:707-710; drive.rs:223 (`v = 1.6`), :277-278 (0.9 s back) | cannot tune, breaks the data-driven rule | S |

## The 5 most likely causes of the degraded feeling

1. **Enemy vehicles do not turn their hulls toward a standing target** (fire.rs:283-286, mod.rs:851-854). In JS a still hull swings its front to the foe at `hullTurn`; in Rust only the turret moves. Bikes, trucks and tanks look like they sit crooked and fire from sideways, which reads as "AI moves badly".
2. **Convoy stagger is gone** (`veh_convoy_gap` has no reader in src/). Vehicles sent together contest the same gap, and the yield/back-off logic (drive.rs:290-375) then produces the jams and spins the iteration-144 fix was meant to stop.
3. **Vehicles do not see or block like JS.** Enemy vehicle sight uses ai_sight 32 instead of ai_veh_sight 38 (mod.rs:615), trees stop nothing (drive.rs:9-10), and the voxel wall test is replaced by a step test (drive.rs:8-9). Hulls drive through trees and spot late.
4. **Our tank does not yield to vehicles** (tank.rs:12-13, systems/mod.rs:356-365). The JS `vehicleBlocked` test is absent, so the command tank and enemy hulls overlap and push instead of stopping, and the player feels the tank as loose.
5. **Clocks and hardcoded constants.** Vehicles run in Update (mod.rs:929) while the tank runs in FixedUpdate (systems/mod.rs:139); the enemy approach distance 12 m, repath 2 s and back-up speed 1.6 m/s are literals (mod.rs:707-710, drive.rs:223). Frame-rate changes alter enemy pacing, and tuning in config does not reach them.

Not a cause: the command tank's speed, reverse, turn, accel and turret values match JS after the light-hull multipliers (config/game.toml:166-181, 194; vehicle.js:32-76). Enemy hull turn (126 deg/s) and the boss's 45 match JS (unitstep.js:279; entities.js:86).

Unverified: `ford_depth_m` (0.12) against JS `shallow()` in water.js, and the JS corner set used by `tiltVehicle`.


## Chiusura (5 dicembre 2026)

Le voci della tabella, una per una, dopo il lavoro sul ramo `claude/gap-ia-928e69`. Tutti i test passano; le prove
nuove sono in `tests/tactics.rs` e `tests/horde_brain.rs`.

| Voce | Esito | Dove |
|---|---|---|
| Lo scafo fermo si gira verso il bersaglio (`hullTurn`) | fatto, a `hull_turn_enemy` | `horde/fire.rs` |
| Torretta senza bersaglio: guarda l'ultimo nemico per 12 s, poi spazza (`watchYaw`) | fatto | `horde/mod.rs` `watch_yaw` |
| Vista dei mezzi 38 m (`ai_veh_sight`) | fatto; l'equipaggio di un mezzo di banda avvisa anche la sua banda (`bandLook`) | `horde/mod.rs` `crews_report` |
| Distacco del convoglio (`veh_convoy_gap`) | fatto per i nostri trasporti mandati insieme, prima la strada più corta | `transport.rs` `depart_t` |
| Ingaggio: 12 m fissi | sostituito dal JS: il punto noto della banda tenuto al suo guinzaglio, un posto per id, di nuovo ogni `veh_retarget_s` (3 s, nei dati) | `horde/mod.rs`, `data/base/rules/vehicles.toml` |
| Pattuglia, scarto ±1,5 m per id | fatto | `horde/mod.rs` |
| Altezza dei mezzi (`surfaceY`) | fatto: media di cinque punti sotto lo scafo | `horde/drive.rs` `ride_height` |
| Il carro del giocatore si ferma contro gli altri scafi | fatto; indietreggiare resta libero | `tank.rs` `Tank::hulls`, `fits` |
| Guado del carro, soglia | verificato uguale (0,12 m) | - |
| Costanti nel ciclo di guida (1,6 m/s, 0,9 s) | uguali al JS, che le scrive anche lui nel codice | `horde/drive.rs` |
| Gli alberi fermano lo scafo dei predoni | fatto (seconda tornata): ogni albero della mappa è un tronco di 2 m sulla sua cella. In piedi ferma ogni mezzo (il nostro carro, gli scafi dell'Orda, i trasporti), ferma il passo dei soldati e fa da riparo pesante, e un proiettile che lo incontra scoppia lì. Uno scoppio HE lo abbatte subito, un colpo AP dopo `tree_hits` colpi; abbattuto, il disegno lo corica. Mancano ancora: gli scafi pesanti che spingono giù gli alberi sottili, il riparo leggero del tronco a terra, le chiome che nascondono un uomo ai mezzi, gli alberi che bruciano | `systems/trees.rs`, `obstacles.rs` `Blockers::trees`, `trees_view.rs` `lay_felled`; `tests/trees.rs`; `--fx`, `production/qa/evidence/gap-alberi/` |
| Muri di voxel e prova dello scafo intero | provato e corretto (seconda tornata). La prova ha trovato un buco: il port legge il terreno interpolando le colonne da 0,25 m, quindi un muro spesso uno o due voxel diventava una rampa che lo scafo saliva un passo alla volta. Il nostro carro passava un muro di 2 m, e lo scafo dell'Orda anche un muro di sbieco, scivolando tra gli angoli dei voxel. Ora il gradino si misura anche sulla colonna più alta attorno a ogni punto, senza interpolazione (`Ground::top`), come il JS che legge colonne intere da 1 m. Prove: muri di 1 e 2 voxel, alti 2 e 3 m, dritti e a 30°, contro il carro e due scafi dell'Orda, più quattro muri costruiti in una mappa vera; la prova `--fx` costruisce un muro di sbieco davanti al carro, che ci va contro a tutta velocità e si ferma | `tank.rs` `Ground::top`, `fits`; `horde/drive.rs` `can_go`; `obstacles.rs` `Over`; `tests/thin_walls.rs`; `production/qa/evidence/gap-muri/` |
| Mezzi in `Update` e carro in `FixedUpdate` | fatto (028800c): i mezzi dell'Orda pensano, guidano e sparano nel passo fisso; il disegno li interpola tra gli ultimi due passi | `horde/mod.rs`, `horde/view.rs` |

Confronto visivo col JS (seconda tornata):

- **Sulla stessa scena: non ancora.** Il JS si apre solo da un server locale (gli script relativi non si caricano da
  `file://`). L'anteprima del browser integrato chiede un'approvazione sul computer del direttore, e da remoto non è
  arrivata. Con l'approvazione basta `.claude/launch.json` `js-prototype` (un `python -m http.server` sul prototipo,
  fuori dai commit). Le scene si preparano dalla console con le funzioni globali del JS: `newGroup('ambush', ...)` e
  `addRaider` per l'imboscata, `treeBlast` su un albero vicino al carro, `orderFollow` con un cecchino.
- **Con gli screenshot del JS che ci sono già**, scene simili ma non uguali:
  - `evidence/i151-imboscata.jpg` contro `gap-imboscate/porting-imboscata-scatta.png`: stessa lettura, i predoni
    appostati che sparano al carro con i traccianti rossi;
  - `evidence/i183_scorta_sosta.jpg` contro `gap-cecchino/porting-cecchino-seguimi.png`: nel JS la scorta resta
    in cerchio sui posti attorno al carro, e il cecchino non è su un posto suo. Nel port il cecchino se ne va per conto
    suo dietro un riparo.

  Per gli alberi abbattuti e i muri sottili il JS non ha screenshot.
