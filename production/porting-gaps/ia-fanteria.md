# Porting gaps: infantry movement and AI (ours and raiders)

Scope: soldier movement, steering, pathing, formation, cover, posture, suppression, target selection, fire and manoeuvre, and raider band states. Vehicles are out of scope.

JS reference: `prototypes/rustline-commander/js/` at commit 35266ce (`unitstep.js`, `squads.js`, `tactics.js`, `bandai.js`, `morale.js`, `formation.js`, `entities.js`, `world.js`, `config.js`).
Rust: `src/systems/infantry.rs`, `combat.rs`, `orders.rs`, `formation.rs`, `pathing.rs`, `ai.rs`, `garrison.rs`, plus `config/game.toml` and `data/base/rules/*.toml`.

Method: static reading only. No build, no run, no playtest. Line numbers are approximate.

## Table

Status key: **present** (same logic and values), **different** (exists but changed), **degraded** (exists but simplified), **missing** (no Rust consumer).

| Behaviour | JS source | Rust status | Evidence (Rust) | Likely player-visible effect | Size |
|---|---|---|---|---|---|
| Walk a path, turn at 10 rad/s, arrive within 0.35 m | `unitstep.js` moveAlong (~l.364-390), `config.js` inf_speed 4.2 | present | `infantry.rs:867-950`; `game.toml:998-1009` (speed 4.2, turn_rate 10, arrive_m 0.35) | none | - |
| Separation 0.8 m push apart | `unitstep.js:89` | present | `infantry.rs:~740-770`; `game.toml:1010` | none | - |
| Skip a crowded waypoint (`d < 0.6` and not last, walk on) | `unitstep.js` moveAlong (`else if (e.pi < ... && d < 0.6) e.pi++`) | missing | `infantry.rs:910-920` advances only when `d <= v*dt` or on arrival | men stall or hitch at corners in a crowd | S |
| Stuck detection: progress must be 0.25 of a step per tick; unstick after 1.6 s, jitter 1.5 m | `unitstep.js:349`, `unitstep.js` stuckT logic | different | `infantry.rs:~925-935`: stuck counted when `d` does not improve by 0.05 m; jitter 0.75 m (`game.toml:1006-1007`) | repaths happen on a different trigger, so men re-plan more or less often than JS | S |
| Run gait (`run_speed` 1.25) only for our men; raiders have no gait factor | `entities.js:69` `unitSpeed`: `(!e.team && !e.veh ? gait : 1)` | different | `infantry.rs:714`: every non-stealth squad gets `cfg.run_k`, so raiders also get 1.25 | raiders move about 25% faster than in the JS (e.g. rifle raider ~4.5 m/s instead of ~3.6) | S |
| Stealth gait 0.7 for our stealthy squads | `entities.js:69`, `config.js:248` | present | `infantry.rs:714`; `game.toml` `stealth_k` via rules_map `sight.stealth_speed` | none | - |
| Pace reduced when suppressed (0.6), crawl when pinned in the open, stop when pinned in cover | `entities.js:69` (`suppress_speed`), `bandai.js` pinned | present | `combat.rs:709-716` sets `m.pace`; `infantry.rs:739` multiplies it | none | - |
| Climb rate halved while suppressed | `unitstep.js:358` `climbStep` | missing | `infantry.rs` `walk()` climb branch (~l.893-900) uses `cfg.climb_rate * dt` with no suppression term | climbing a face under fire is not slower, a minor difference | S |
| Ford / shallow water x0.55 | `unitstep.js` (`shallow(...) ? 0.55`) | different | `infantry.rs:~884-889` uses `water > pc.ford_m` (0.12 m); `game.toml:999` ford_k 0.55 | fords are slowed at the same speed, threshold may differ slightly | S |
| Formation march: lead waits when laggards are far, slots filed behind a leader | `formation.js` formMarch (l.83), `squads.js` (sq.tick min 0.1) | present | `formation.rs:333-396`; `march_tick_s`, `wait_k`, `lead_k` from `[infantry.form]` | none found by reading | - |
| Escort posts round the tank (Seguimi) | `formation.js` escortPoints/assignPost (l.146-190) | present | `formation.rs:249-269`; `orders.rs:186` Post | none found by reading | - |
| Path search: 1 m cells, max step 1, max drop 3, ford cost 1.5, jump cost 2, nodes 12000, goal search 4 | `world.js:1352` findPath, `squads.js:139` | present | `game.toml:960-1000`; `pathing.rs:355-470` | none found by reading | - |
| Cover spots at an order: radius 5 cells, 1.4 m gap, score = distance - quality x 0.8, facing the threat (dot > 0.3) | `world.js:1433-1466` findCoverSpots | present (with a difference below) | `pathing.rs:226-256` `cover_spots`; `infantry.rs:645-655` `order_on_grid`; `game.toml:1015-1016` | none | - |
| Cover height window 1-8 m applies to all cover cells | `world.js:1433` coverQuality (`nh < h+1 \|\| nh > h+8` returns 0) | different | `pathing.rs:192-224` `cover_at`: the 8 m upper limit applies only to ground (`made == TOP_GROUND`), so building walls are accepted at any height | cover spots next to tall buildings or roofs are picked where JS would reject them | S |
| Cover behind friendly vehicles and wrecks | `squads.js:197-240` coverSpotsAt (vehicle loop) | missing | `pathing.rs:226` only uses the voxel grid; no vehicle or wreck term in `infantry.rs:645` | fewer cover spots when the tank's vehicles or wrecks are the only cover; orders "al riparo" find less cover | M |
| A standing man's cover: 3 rays 1.1 m toward the threat, vehicle reach, garrison = heavy | `squads.js:172-186` coverFrom; `squads.js:188-192` coverAround; `unitstep.js:28` | degraded | `infantry.rs:~955-960` walk_all sets `man.cover = nav.cover_at(c, None, pc)`: best of 8 neighbours, no threat direction, no vehicle term | a man at rest reports and uses cover that does not face the enemy; suppression gain (`ai.rs:311`) is computed on the wrong cover | M |
| Soldiers' own sense in a fight: each kind looks for cover toward the threat (reach per kind, back per kind, 4 s throttle) | `squads.js:428-460` roleUpkeep, ROLE table `squads.js:422-425` | missing | no equivalent for our squads in `combat.rs`, `orders.rs` or `infantry.rs`; only `garrison.rs` `sense` (buildings) exists | men under fire on a hold or arrived order stay in the open instead of moving to nearby cover | L |
| Best spot by role against every threat (score, bestSpot, roleOpts, height, support men drop back) | `tactics.js:31-112` scoreSpot, bestSpot, roleOpts, soldierPosition; flag `smart_soldiers` (`config.js:652`) | missing | `smart_soldiers = 1` in `data/base/rules/squads.toml:8` has no reader in `src/` | positions by role are not chosen; sniper, MG and support men do not reposition | L |
| Bounding fire and movement: half the squad covers while the other half moves cover to cover | `tactics.js:113-142` boundStep; `config.js:979` bounding; `bound_time` 5 | missing | `bounding = 1` and `bound_time = 5` in `data/base/rules/tactics.toml:9,57`; no reader in `src/` (raiders' `bound_m` at `combat.rs:1169` is a different rule) | an ordered move under fire is a run in the open rather than a bounding advance | M |
| Post leash: a man sent to a post looks for cover only within 3 m of it | `tactics.js` (`m.leash`), `squads.js:445` | missing | `post_leash = 3` in `data/base/rules/jobs.toml:10`; no reader in `src/` | (moot until the soldier-position layer exists) | S |
| Anti-tank man works round the hull to its flank, 120 degrees off its front | `tactics.js:100-105` | missing | `at_flank_ang = 120` in `data/base/rules/tactics.toml:49`; no reader in `src/` | AT man does not flank a hull | S |
| Pinned man: stays down, crawls to cover within 4 s if in the open | `bandai.js:407-420` pinnedHold; `unitstep.js:33` | degraded | `combat.rs:714` (`crawl_k` when `cover == 0`) only sets pace; no crawl-to-cover move in `combat.rs` or `infantry.rs` | pinned men lie still in the open rather than crawling behind cover | M |
| Suppression gain halved by heavy cover (0.5) and light cover (0.75) | `bandai.js:369`, `config.js:911-912` | present | `ai.rs:311-318` `gain(base, cover)`; `combat.rs` suppression call | none | - |
| Suppression level thresholds and recovery | `morale.js`, `bandai.js` supStep | present | `ai.rs:295-323` `level`, `recover`; `combat.rs:679-700` `nerves` | none found by reading | - |
| Sniper post: high ground, clear line, standoff 24 m, moves when the squad moves on | `squads.js:488+` sniperUpkeep; `config.js:508` sniper_standoff | missing (partial) | `sniper_standoff = 24` in `data/base/rules/soldiers.toml:14`; no reader in `src/`; sniper role exists in `combat.rs`, `jobs.rs` | snipers do not seek a post; they stay where they were ordered | M |
| Band states: calm, suspicious, engaged, searching, retreating | `bandai.js:443` bandTick (`st`: calm, sus, eng, search, retreat, rally) | different | `ai.rs:336-347` `BandState` has Calm, Suspicious, Engaged, Searching, Retreating | none in the enum; the rally/defend regroup (`bandai.js` rally branch) has no Rust state | M |
| Band regroup: a routed band rallies, then defends its home spot | `bandai.js:443-478` (rally, `g.home`, `g.defend`) | missing | no `Rally` or `Defend` in `ai.rs:336`; `combat.rs:1302` doctrine has no regroup branch | a routed band does not regroup and defend; it goes calm | M |
| Band tick rate: each band every 30 steps (half a second), spread across steps | `bandai.js:443`, `bandai.js` playStep (`(i+n) % 30`) | different | `combat.rs:915` `think` runs every fixed step for all bands | raiders react faster than in the JS (not a degradation, but a change in pace) | S |
| Blind fire on the last known point by the fire base (area fire) | `bandai.js:337-365` bandAreaFire | present | `combat.rs:1404-1525` (`Target::Area`) | none found by reading | - |
| Flank points on the 70-130 degree arc, scored by cover, walk, height | `bandai.js:261-280`, `tactics.js` | present | `combat.rs:1259-1300` `flank_point`; `ai.rs:182-200` `flank_score` | none found by reading | - |
| Noticing: sight, quiet-foe notice share, suspicion | `bandai.js:29-75` (bandSees, bandSuspect) | present | `ai.rs:419-462` (`hearing`, `in_view`, `noticed`, `timed`); `combat.rs:600` `sense` | none found by reading | - |
| Hearing: gun 90 m, MG 55 m, engine 35 m with their error radii | `config.js:869-874` | present | `game.toml`/`rules` ai hear keys; `combat.rs` `hear` at l.588 | none found by reading | - |
| Our squad order upkeep every 1.2 s, repath every 2.5 s, attack reach 0.9, suppress stand 0.75 | `squads.js:576` (sq.tick = 1.2), `config.js` | present | `orders.rs:344-361` `upkeep`; `game.toml:1017-1023` | none found by reading | - |
| Posture stances: crouch while in cover, prone and crawl in the JS inflab | `unitstep.js` (`crouch`), `inflab.js:179` (prone, crawl) | degraded | `infantry.rs:~955-960` sets `crouch = cover > 0`; no prone stance in `infantry.rs` | visual only: men do not drop prone in the open when pinned | S |
| Aim while pinned (suppress_acc 0.5) and ambush bonus 1.6 for 4 s | `config.js:517`, `squads.js` aim | present | `combat.rs:1425-1615` `aim`; `game.toml:1018-1019` ambush_bonus_s 4.0 | none found by reading | - |
| Fixed-step simulation vs frame-rate dependence | JS: per-frame `playStep(dt)` with `max_steps_frame` | different | Rust uses `FixedUpdate` (`systems/mod.rs:131-143`) | none expected; not verified by run | S |

## Five most likely causes of the "strongly degraded" feeling

1. **Our squads have no in-fight positioning layer.** The JS `roleUpkeep`, `soldierPosition`/`bestSpot`, `bounding` and `post_leash` are all active in the JS (`smart_soldiers = 1`, `bounding = 1`). The data keys exist in `data/base/rules/squads.toml` and `tactics.toml`, but nothing in `src/` reads them. Men under fire stand where they were ordered, and moving squads do not bound. This is the most likely reason the squad looks dumb.
2. **Cover is found and scored less well.** The per-man cover test uses 8 neighbours with no threat direction (`pathing.rs:192`), and vehicle and wreck cover spots are missing (`squads.js:197-240`). The height window is not applied to walls (`pathing.rs:192-224`). Cover spots and suppression gain are therefore worse than in the JS.
3. **Pinned men do not crawl to cover.** `pinnedHold` (`bandai.js:407-420`) is missing, so pinned men lie still in the open. Pinned men are a large share of what the player sees under fire.
4. **Raider band states are simplified.** There is no rally/defend regroup (`bandai.js:443-478`) and no sniper post (`squads.js:488+`). Routed bands go calm, and snipers do not reposition. Raiders also run at the run gait (`infantry.rs:714`), so they arrive faster than in the JS. The mix of faster raiders and slower-reacting own squads can read as "the AI got worse".
5. **Path-following hitches at corners.** The JS node-skip (`d < 0.6`, `unitstep.js` moveAlong) and its stuck rule are not ported (`infantry.rs:910-935`). Men pause at waypoints in crowds and re-plan on a different trigger. This is a smaller effect than 1-4 but is visible in every move.

## Notes

- No file was edited except this report. No build, release build or commit was run.
- Values in `game.toml` match the JS `config.js` values I checked (speed 4.2, run 1.25, stealth 0.7, suppress speed 0.6, cover radius 5, cover gap 1.4, path nodes and costs, unstick 1.6). The gaps are in logic and in unread data keys, not in the numbers I checked.
- Raider unit speeds in `data/base/units.toml` match the JS `enemies.js` multipliers (0.85, 0.8, 0.95, 1.05 of inf_speed). The gap there is the extra run gait.
- Not verified: the JS `shallow()` threshold versus Rust `ford_m`, and the sniper JS code path (`squads.js:488+`) in full.


## Chiusura (5 dicembre 2026)

Le voci della tabella, una per una, dopo il lavoro sul ramo `claude/gap-ia-928e69`. Tutti i test passano
(`cargo test --profile fast --no-fail-fast`); le prove nuove sono in `tests/tactics.rs`.

| Voce | Esito | Dove |
|---|---|---|
| Salto del nodo affollato (`d < 0.6`) | fatto | `infantry.rs` `walk`, `crowd_skip_m` |
| Regola dello stallo (0,25 del passo, recupero doppio) | fatto, come il JS | `infantry.rs` `walk`, `headway_k` |
| Passo di corsa solo per i nostri | fatto: i predoni non corrono più del 25% | `infantry.rs` `walk_all` |
| Arrampicata dimezzata sotto fuoco | fatto | `infantry.rs` `walk`, `climb_sup_k` |
| Guado x0,55, soglia | verificato uguale: il JS `waterClasses` usa 0,12 m come `ford_m` | - |
| Coperture alte 1-8 m anche sui muri | lasciato com'è, di proposito: le case in mattoni del port superano gli 8 m (fase 6) | `pathing.rs` `cover_quality` |
| Coperture dietro i mezzi nostri fermi e i relitti | fatto: un ordine "al riparo" trova i posti dietro gli scafi | `pathing.rs` `NavGrid::hulls`, `cover_spots` |
| Copertura di un uomo fermo verso il nemico, scafi compresi | fatto (`coverFrom`: tre celle a 1,1 m, scafo in mezzo = pesante) | `pathing.rs` `cover_from`, `tactics.rs` |
| Il senso dei soldati in combattimento (`roleUpkeep`) | fatto | `tactics.rs` `soldier_sense` |
| Posto migliore per ruolo (`scoreSpot`, `bestSpot`, `roleOpts`) | fatto: mitragliatrice sul fianco, supporto indietro, livello | `tactics.rs` |
| Avanzata a sbalzi | fatto: metà avanza da copertura a copertura, metà copre | `tactics.rs`, `Squad::bounding` |
| Guinzaglio del posto (`post_leash`) | fatto | `tactics.rs` |
| Anticarro sul fianco dello scafo (`at_flank_ang`) | fatto | `tactics.rs` |
| L'inchiodato striscia al riparo entro 4 s | fatto, per le due parti | `tactics.rs` |
| Posto del cecchino (`sniperUpkeep`, `overwatchSpot`) | fatto anche fuori dal combattimento (seconda tornata): arrivato dove la squadra è stata mandata prende il suo posto in alto entro 10 m dal punto, su "Seguimi" entro 12 m dal punto 14 m dietro il carro; la scorta lo lascia stare come nel JS (`formation.js`), e la marcia, una volta arrivata, non lo rimanda al suo posto nel cuneo. In cammino marcia con la squadra | `tactics.rs`, `formation.rs` `escort_upkeep`; `tests/formation.rs`; `--ai`, `production/qa/evidence/gap-cecchino/` |
| Entrare nelle case col clic (segnalato dal direttore il 6 dicembre) | fatto: il puntatore si ferma sulla faccia del voxel che incontra, così un clic sul muro rivolto a +x o +z, o sulla gronda, cadeva appena fuori dall'impronta e diventava uno spostamento accanto alla casa (12-38% dei clic sulle case, secondo la vista). Ora la casa è presa entro 0,75 m dall'impronta (`PICK_PAD_M`). La logica dell'ingresso era già giusta: sulle mappe nuove del seme 1001 la squadra entra in 35 case su 36 e va ai piani alti | `garrison.rs` `Buildings::near`, `squad_view.rs` `on_building`; `tests/garrison.rs`; `--campaign` con `RUSTLINE_AUTO_GARRISON`, `production/qa/evidence/gap-presidio/` |
| Ordini robusti (segnalati dal direttore il 6 dicembre) | fatto: un solo `orders::clear` azzera compito, tappe, settore, ultimo ordine, sbalzi, percorsi e posti degli uomini a ogni ordine, a "Seguimi", all'ingresso in un edificio e alla ricognizione; la memoria della tattica e la ricognizione si azzerano col contatore `orders_n`; "Fermi qui" è uno solo; `Following` legge la squadra e non rimette più "Seguimi" sopra gli ordini del gioco. "Seguimi" vince sul combattimento, sul riparo, sullo strisciare, sul posto per ruolo e sul medico finché l'uomo non è al suo posto (`rejoin`). Percorsi: una ricerca per squadra con fino a 250000 celle (`order_max_nodes`), gli altri seguono la via del primo (`share_m`); un obiettivo in acqua profonda manda alla riva più vicina. Numeri: ogni squadra ha un numero stabile (`Squad::num`), letto da tutti i display tramite `Infantry::number`, portato nel carico tra un settore e l'altro | `orders.rs`, `formation.rs`, `tactics.rs`, `pathing.rs`, `infantry.rs`, `ordermenu.rs`, `hud.rs`, `minimap.rs`, `cards.rs`; `tests/order_robustness.rs`; `--campaign` con `RUSTLINE_AUTO_NUMBERS`, `production/qa/evidence/ordini-numeri.png` |
| Raggruppamento della banda in rotta | fatto: difende il punto con guinzaglio da fortino, lo dice alla radio, se ha visto il nemico da poco torna subito a combattere | `combat.rs` |
| Cadenza del pensiero delle bande | equivalente: la dottrina va ogni `doctrine.think_s`, ogni predone ogni 0,35-0,5 s | - |
| Prono e strisciare nel disegno | resta: è del disegno dei soldati, non dell'IA | - |
| Passo fisso | invariato | - |

Non portato: la regola vecchia per `smart_soldiers = 0` (la tabella `ROLE`), spenta nei dati.
Il run `--ai` passa di nuovo tutti gli stati (schermate in `production/qa/evidence/gap-ia/`), con due ritocchi al
copione. Con il nuovo senso dei soldati la nostra squadra apriva il fuoco per prima e metteva in rotta la banda prima della
ricerca (A1), e in A4 andava al riparo fuori dalla vista della banda: nel copione ora tiene il fuoco in A1 e resta
dov'è in A4 (`hold`). Quando il copione la sposta, dimentica ordine, sbalzi e ritirata (`stand_down`). L'ingaggio
arriva dopo 30 s circa invece di 10: i predoni camminano al passo del JS, senza la corsa.

Confronto visivo col JS sulla stessa scena: da fare.
