# Porting gaps: map generation, cover, start and exit, run start

Audit of the Rust port (`src/`, `config/game.toml`, `data/base/rules/world.toml`) against the JS prototype frozen at
commit 35266ce (`prototypes/rustline-commander/`, read with `git show 35266ce:<path>`). Read-only: no code was run and
no map was generated, so the cover and prop counts below are from the source, not measured.

Legend: missing = no equivalent in Rust; partial = some of it; different = present with other rules or values;
present = same behaviour as far as read.

## Feature table

| Feature | JS source (35266ce) | Rust status | Rust location / notes | Size |
|---|---|---|---|---|
| Title screen with hull picker (APC, light, MBT; Enter starts the run) | js/hud.js:738 `drawTitle`, :1141 `drawHullPicker`, :775 start button; js/systems/run.js:9-10 `HULL_PICK` | missing | No title or menu state in Rust. `Screen` enum (src/presentation/interface.rs:29) covers only Play, Tank, Workshop, SectorMap. Campaign starts straight from the campaign map. | L |
| Hull definitions (apc, light, mbt: weapon, slots, radius, starting kit) | js/systems/vehicle.js:12-19 `HULLS`, `HULL_IDS` | partial | Only the light hull exists: config/game.toml:163-251 ("the light tank with the 75 mm gun"). No apc or mbt configs. | L |
| Hull unlocks by achievement, saved between runs | js/systems/vehicle.js:21-25 `loadMeta`; js/systems/loadout.js:318-321 (`sector4`, `techs`, `win`, `camps`) | missing | No achievement code in `src/` at all. | M |
| Starting hull carried in the run | js/systems/run.js:11-17 (`hull: HULL_PICK.id`, `weaponsOwned`) | different | src/campaign/mod.rs:307-308 hard-codes `hull: "apc"` while the tank is the light hull. | S |
| Start kit: the hull's own squad (APC: rifle, mg, scout) | js/systems/run.js:57 (`addSquad(HULLS[hull].kit)`); vehicle.js:15 | missing | campaign/mod.rs:601 mentions "APC's kit" in a comment only; no kit list in Rust config. | M |
| Tank placed at the map's start site, heading to the road | js/systems/run.js:11-34 (`s.start`, heading to `roadMain[6]`, speed 0) | different (root cause) | src/systems/mod.rs:179-190 `spawn_tank` calls `Tank::spawn(cfg.tank.spawn_at)`; config/game.toml:196 `spawn_at = [0.5, 0.5]` ("the test map's middle"). `sites.start` is never used for the tank. Minimap (src/presentation/minimap.rs:408) also reads `spawn_at`. | S |
| Start site on the canonical diagonal, 22 m in from the edge | js/world.js:163-197 `wgFrame`, :199 `wgSites` (`SC`, `EC`) | present | src/world/relief.rs:136-150 `Frame::new` (same offsets 22 and 27); src/world/sites.rs `place`. The map view draws the start marker here (src/presentation/map_view.rs:313), so the drawn start and the tank disagree. | - |
| Exit on the far diagonal site | js/world.js:211 (`EC`, kind `exit` or `fortress`) | different | src/systems/mission.rs:133-137 places the exit at config `mission.exit_at = [0.88, 0.88]` (config/game.toml:1145), not at the `EC` site. `sites::place` is called with `exit: false` (src/world/layout.rs:47), so the site is always a fortress. | S |
| Camps kept 50 m from the start and 30 m from the exit | js/world.js:243-245 (`campTry`) | partial | src/world/sites.rs `camp_try` uses the same 50 and 30 m, measured from the start site. Nothing keeps a camp away from where the tank actually spawns. | S |
| Camp 0 near the start, on the way through | js/world.js:232-236 (`first` camp at 54-62 m, angle pi/4 +- 0.45) | present (rule) / different (effect) | src/world/sites.rs `place`. Because the tank spawns at the middle, camp 0 lands roughly 12-20 m from the tank. | S |
| Campaign camps without sites: along the way from the tank | none in JS (camps only on sites) | different | src/campaign/sector.rs:~322-330 `along(t.pos, m.exit, k, +-22)`: camps 35-85 % of the way from the tank. | S |
| Campaign camp count (no cap) | js/world.js:247 `want = P.camps` (`S.camps` or camp_count 5) | different | src/campaign/sector.rs:~308 `spec.camps.min(4)`. | S |
| Outposts per map: 0, 1 or 2 from the sector | js/world.js:219 (`S.outposts`) | different | src/world/layout.rs:47 hard-codes `outposts: 2`. | S |
| Start outpost only on non-campaign maps ("the tank comes alone") | js/world.js:wgStructures (`if (!world.spec) buildOutpost(start, true)`) | different | src/world/layout.rs `plan` always calls `sites::build_all(&mut p, false)`, so the start outpost is built on campaign sectors too. | S |
| Outposts keep their roads open (nothing within 13 m of a road) | js/world.js wgStructures (second loop, clears voxels) | missing | Not found in src/world/sites.rs or src/world/layout.rs. | S |
| Outpost buildings (three ruined houses) | js/biomes.js:772 `buildOutpost`; js/world.js wgStructures | present | src/world/sites.rs `build_outpost` | - |
| Camp building (raider house in the ring) | js/biomes.js `buildCamp` | present | src/world/sites.rs `build_camp`; bunker in src/campaign/sector.rs:81-94 | - |
| Fortress or exit site | js/biomes.js:buildFortress; buildExit (below) | partial | src/world/sites.rs `build_fortress`. Exit is missing (next rows). | M |
| Exit ring and corner beacons | js/biomes.js:843 `buildExit` (dashed yellow ring 7.5-9 m, four corner posts) | missing | Only a gizmo pole at the exit (src/presentation/hud.rs:1097-1098). | S |
| Old raider wall across the main road, a rock beside it, first patrol past it | js/world.js:485-511 `wgFirstWall` | missing | No `firstWall` or equivalent in `src/world/`. | M |
| First patrol: 3 riflemen, 4 m waypoints, placed beyond the wall | js/world.js:508; js/systems/run.js:47-58 | different | src/systems/mission.rs:137-147: patrol halfway from the tank to the exit, 12 m circle (config/game.toml:1148-1152). | S |
| Roaming raider patrols (`patrol_count` 8, at least 50 m from start, tier by distance) | js/world.js:552-565 `wgPatrols`; run.js:50-57 | missing | `patrol_count = 8` exists in data/base/rules/world.toml:63 but is not read anywhere in `src/` (grep). | M |
| Ambush groups on chokepoint posts from sector 2 | js/systems/run.js:59-66 (`tac.ambush`, `ambush_groups`) | present (5 Dec) | src/world/tacmap.rs `AmbushPost`; src/campaign/sector.rs `place_ambushes`; the Horde's ambush in src/systems/combat.rs (see the closing section). | - |
| Deserters' checkpoint: sandbag walls both sides of the main road, striped barrier, bunker, toll sign | js/factions.js:141-158 `buildCheckpoint` | missing | encounters.rs:601 prints "il porting non ha ancora la sbarra sulla mappa". | M |
| Faction settlement on the map (market, hamlet, shrine, rats camp) | js/factions.js:132-190 `buildSettlement`, `ratsCamp`; world sites `settle` | missing | src/world/kit.rs:1469 has only shop signs; no settlement site. | L |
| Sandbagged raider windows | js/structs.js:1118 | present | src/world/house.rs:876 | - |
| Lone ruins (`ruin_count` 10) | js/world.js:961 `buildRuin`; biomes.js wgScatter | present | src/world/kit.rs:1119 `build_ruin`; src/world/layout.rs:72 | - |
| Rock outcrops (`rock_count` 12) | js/world.js:980 `rockOutcrop`; wgScatter | present | src/world/kit.rs:1160 `rock_outcrop`; kit.rs:1373 | - |
| Wrecks (9 per map, scrap pickups and loot) | js/world.js:541-544 (`sites.wrecks`); js/systems/run.js:60-61 | partial | Wrecks built: src/world/kit.rs:1378-1383. No pickup or loot list created from them. | S |
| Hedgehog clusters beside roads (`trap_clusters` 2) | js/biomes.js:351-366 `trapClusters` | present | src/world/kit.rs:1510 `trap_clusters` | - |
| Industrial zone (`industry_p` 0.6): hangar, containers, steel tower, walls, hedgehogs at gate | js/biomes.js:315 `industrialZone` | present | src/world/kit.rs:871-919 | - |
| Power line with pylons | js/biomes.js:330 `powerLine` | present | src/world/kit.rs:920 `power_line` | - |
| Layouts: open lands, farmland, villages, ruined city | js/content/base/lands.js:27-35; biomes.js:411-500 | present | src/world/kit.rs:953 `farmstead`, :983 `village`, :1045 `city_grid`, :1315 `build_layout` | - |
| Petrol station, dumpsters, street furniture | js/biomes.js:192 `petrolStation`; B7 | present | src/world/kit.rs:1390, :794, :818 | - |
| Trees and woods (`forest_amount` 0.45) | js/trees.js; world.js `plantTrees` | present | src/world/trees.rs; src/world/layout.rs:81 | - |
| Camp props: fire, barrels, crates, bikes, tyres | js/systems/camps.js; js/content/base/... `addProp('fire'|'barrel'|'crate'|'bike')` (js/factions.js:132-140; js/systems/run.js:40-47) | partial | `PropKind` (src/world/plot.rs:~260-272) has Barrel, Crate, Tyres, Pump, Lamp, Well, Sign, Wreck, Hedgehog, Hay, Dumpster. No Fire, Bike, Barrier, Beacon or Hook. | M |
| Map rules (cliffs, no pillars or arches, road ground) | js/world.js:1022 `applyMapRules` | present | src/content/rules_map.rs; src/world/relief.rs (not read line by line) | - |
| Site names ("Avamposto Base", "Campo A", "Uscita") | js/world.js:211-241 | missing | Sites carry no names. Campaign camp names are generated in sector.rs:~337. | S |

## Root cause: the start among enemies

1. The tank is spawned at the map centre by `spawn_at = [0.5, 0.5]` (config/game.toml:196; src/systems/mod.rs:179-190),
   not at `sites.start`. The JS spawns it at `SC`, about 74 m from the centre along the diagonal (see `wgFrame`).
2. The JS keeps camp 0 at 54-62 m from `SC`, angled toward the centre. That was safe because the tank started at `SC`.
   With the spawn moved to the centre, camp 0 lands roughly 12-20 m from the tank.
3. The camp rules in `sites.rs` check distance from the site, not from the tank. The campaign fallback
   (`sector.rs` `along(t.pos, ...)`) puts camps on the tank's path to the exit.
4. The exit is a fixed fraction (`exit_at`), not the diagonal `EC` site, so start and exit do not form the JS pair.

Fix direction: spawn the tank at `sites.start` (and heading to the road); reserve a clear radius (JS has 50 m) around
the spawn in `camp_try` and the campaign fallback; take the exit from the site.

## Root cause: the empty maps

The generator counts match the JS (ruins 10, rocks 12, wrecks 9, hedgehogs 2, industry 0.6, forest 0.45). The
difference is in the steps the port never ported, which carry the intended cover and the sense of place:

- `wgFirstWall` (old raider wall and rock on the road) and `wgPatrols` (roaming patrols, `patrol_count` unused): missing.
- `buildCheckpoint` and `buildSettlement` (sandbag walls on the road, settlements): missing. These were the tactical
  cover patterns on roads and in open ground.
- Camp props (fire, barrels, crates, bikes), barriers and exit beacons: missing from `PropKind`.
- Campaign camps capped at 4 and outposts fixed at 2, so sector variety is lower.
- The campaign start outpost is built where the JS skips it, which adds cover at the start.

Not measured: no map was generated and no count was taken. A `cargo test --profile fast` run filtered to the world
tests could confirm counts per map.

## Five most player-visible gaps

1. The tank starts at the map centre, next to camp 0 (root cause above). Size S.
2. No title screen and no hull choice: the game opens straight into the campaign with a fixed light hull. Size L.
3. No old raider wall, no first patrol near the start, no roaming patrols: the early map has no cover or threat on the
   way out. Size M.
4. No deserters' checkpoint and no faction settlements: no sandbag walls on the road and no settled ground. Size M to L.
5. No camp props (fire, barrels, crates, bikes) and no exit ring or beacons: camps and the exit do not read on the
   map. Size M for props, S for the exit ring.

## Stato dopo il lavoro del 2026-12-05 (sessione "gap mappe")

Fatto, con test in `tests/map_layout.rs`:

- **Partenza**: il carro parte dal sito di partenza, rivolto lungo la strada principale (`systems::start_pose`, come
  run.js `atan2(rm[6] - rm[0])`); `spawn_at` resta solo per la mappa di prova. La minimappa mette la bandierina di
  partenza dove il carro è partito. I campi restano a 50 m o più, come nel JS.
- **Uscita**: sul suo sito (il sito `Exit` per un settore della campagna, la fortezza sull'ultimo e fuori campagna), con
  l'anello giallo tratteggiato a 7,5-9 m e i quattro pali a strisce con la luce verde (nessuno sulla strada).
- **Conteggi del settore** (`MapPick.sector`): avamposti 0-2 del settore, relitti del settore, nessun avamposto alla
  partenza in campagna ("il carro arriva da solo"), nessun limite di 4 campi.
- **Gli avamposti tengono libera la strada**: nulla dei loro edifici sulla strada o accanto entro 13 m; le case solo
  negli angoli che la strada non attraversa; barili e casse nel cortile.
- **Il vecchio muro dei predoni** di traverso sulla strada principale, la roccia accanto e la **prima pattuglia** oltre
  il muro (3 fucilieri, giro di 4 m); niente muro sull'ultimo settore né su strade corte.
- **Le pattuglie vaganti**: `patrol_count` (8) per la quota del settore (`patrolK`), a 50 m o più dalla partenza,
  2-4 uomini, livello per distanza (world.js `wgPatrols`).
- **Oggetti dei campi**: i due fuochi di ogni campo; nuovi tipi Fire, Beacon, Bike, Barrier, Paint (fuochi e luci
  disegnati senza ombreggiatura, come `propGlow`).
- **Insediamenti delle fazioni** (`src/world/settlements.rs`): mercato, borgo, santuario, campo dei Ratti, le rovine di
  un insediamento distrutto, e il **posto di blocco dei Disertori** di traverso sulla strada (sacchi, bunker, cartello
  del pedaggio, sbarra che si alza quando il pedaggio è pagato). La gente dell'insediamento sta sul suo posto.
- **Relitti da spogliare**: il carro vicino a un relitto (3,6 m) prende `scrap_wreck` rottami, "Relitto smontato";
  un relitto su `loot_wreck` nasconde un sistema avanzato che il carro non ha (montato se c'è uno slot libero), uno su
  `ammo_drop_wreck` quattro colpi (presi se le rastrelliere hanno posto, altrimenti restano lì).
- **La vedetta dei campi**: nel JS la torretta non viene costruita, è il posto della vedetta (3,5 m a est e 6,5 m a
  nord del centro); lì ora sta un predone fermo al suo posto, mitragliere dal livello 2, fuciliere sotto.
- **Prove a vista** (nebbia spenta solo per lo scatto): `production/qa/evidence/mappe-avvio-fuochi-campo.png`,
  `mappe-avvio-anello-uscita.png`, `mappe-avvio-insediamento-ratti.png`. Il giro della mappa le rifà con
  `RUSTLINE_SECTOR=ratti RUSTLINE_CLOSEUPS="campo dei predoni,sito:uscita,sito:insediamento"`.

Restano fuori, e perché:

- ~~Schermata iniziale e scelta dello scafo, sblocchi, la squadra dello scafo~~: fatte il 5 dicembre (sezione "Scafi e
  schermata iniziale" sotto).
- **Gruppi d'imboscata sulle strettoie dal settore 2**: girati alla sessione dell'IA, ora fatti (vedi sotto).
- **Nomi dei siti e cartelli fluttuanti** ("CAMPO PREDONI", "USCITA"): girati alla sessione dei comandi.
- La vedetta è una banda a sé, così il campo conta come ripulito anche con la vedetta ancora viva (nel JS fa parte
  del gruppo del campo).

## Imboscate sulle strettoie (5 dicembre 2026, sessione dell'IA)

Fatte come nel JS (iteration 151, la postura approvata "imboscata": un gruppo nascosto su una strettoia che apre il fuoco
tutto insieme):

- **I posti**: la mappa tattica cerca per ogni strettoia un posto 9-15 m fuori strada, in alto almeno quanto la strada,
  con riparo e una linea libera fino a lei; prima il riparo, poi l'altezza e il bosco (js tacmap.js, passo 5).
  `src/world/tacmap.rs` `AmbushPost`, `TacMap::ambush`.
- **I gruppi**: dal settore 2, uno, e due dal tier 3 (al massimo `ambush_groups`), sui posti migliori. Ogni gruppo ha
  due fucili e una mitragliatrice, un razzo dal tier 2 e un terzo fucile dal tier 3, gli uomini rivolti alla strada.
  Ogni gruppo è una banda con il posto `Ambush` e il suo guinzaglio di 18 m. `src/campaign/sector.rs`
  `place_ambushes`, `ambush_kinds`, `ambush_count`.
- **La tattica** (`src/systems/combat.rs`):
  - guarda in ogni direzione e nota anche chi si muove piano;
  - finché non combatte non spara oltre `foe_ambush_kill` (26 m), poi sparano tutti fin dove arrivano;
  - finché non combatte, nella nebbia si vede solo entro `foe_ambush_seen` (14 m, 1,6 volte tanto per un esploratore;
    `Squad::lurk_m`, `presentation/interface.rs` `seen_men`);
  - la sente solo un esploratore, a 0,45 di `intel_hear` ("qualcuno appostato, in silenzio"), e un'altura la mostra solo
    a un esploratore (`src/campaign/intel.rs`).
- **Un difetto trovato strada facendo**: il budget di pensieri dei predoni per passo (`ai_thinks`, 3) andava sempre alle
  prime bande. Su una mappa affollata (tier 3, 60-80 predoni) le ultime bande aggiunte non pensavano mai: imboscate,
  ondate, bande degli incontri. Ora va ai predoni in ritardo da più tempo, di qualunque banda.

Prove:
- `tests/ai.rs` `an_ambush_watches_every_way_holds_its_fire_till_a_foe_is_close_and_shows_only_close`;
- i test di `tacmap.rs`, `sector.rs` e `intel.rs`;
- in gioco: `--campaign` lanciato due volte con `RUSTLINE_AUTO_COL=6 RUSTLINE_AUTO_AMBUSH=1`. Il carro si ferma a 40 m
  dal primo posto, e l'imboscata resta nascosta e calma (`porting-imboscata-attesa.png`). Poi va a 18 m, e l'imboscata
  scatta dopo 0,5 s e spara tutta insieme (`porting-imboscata-scatta.png`). Prova ripetuta su tre mappe, in
  `production/qa/evidence/gap-imboscate/`.

## Scafi e schermata iniziale (5 dicembre 2026, sessione "scafi")

- **Modelli** portati da `prototypes/rustline-commander/assets/models` @35266ce: `apc_cmd`, `mbt_cmd`, i moduli
  `mod_glacis_plates@{apc,light,mbt}_cmd`, i mezzi dell'Orda `raider_*`, `unit_td`, `unit_ltank` e i soldati che
  mancavano (tutti i ruoli di `SOLDIER_ROLE`). Ogni scafo si monta come `light_cmd` (`src/presentation/vehicle_model.rs`).
- **Livelli e armi sul modello** (js/modules.js dressTank): tutte le parti `UPG.*` sono montate e accese dal loadout
  (`upg_shown`, `dress_tank`): l'arma principale comprata compare subito al posto della canna, i livelli dei nove
  sistemi standard si vedono in gioco, i cingoli cambiano pattini e ruote. **Socket**: letti dai modelli
  (`SOCK.<tipo>.<n>`, la misura negli extras), i moduli vanno sul primo socket libero che li prende (assetMount,
  `[tank_model] looks`; vuoto in partita come nel JS, dove la corazza mostra i suoi livelli Blender).
- **Mezzi dell'Orda** dai modelli Blender (`src/horde/view.rs`, `spawn_unit`); scatole solo se un modello manca.
- **Scafi** (`src/systems/hull.rs`): l'APC (cannoncino 25 mm, 4 sistemi, 4 posti, squadra fuciliere-mitragliere-
  esploratore), il leggero (75 mm) e l'MBT (105 mm); telaio come `tankStats` (velocità, svolta, integrità per i
  moltiplicatori `hull_<id>_*`), corazza per le piastre di `armour.<id>` rispetto a quelle del leggero, modello e arma
  dello scafo. `--hull <id>` fuori dalla campagna.
- **Schermata iniziale** (`src/campaign/title.rs`, js/hud.js drawTitle): `--run` si apre sul titolo, scelta dello scafo
  (frecce o click) fra quelli sbloccati, achievement, "Continua la run (C)", Invio per una nuova run (salvata con lo
  scafo, il gioco riparte sul primo settore). **Sblocchi** come nel JS: all'inizio solo l'APC; settore 4 o 6 tecniche
  aprono il leggero, l'ultima difesa vinta o 6 campi l'MBT (`saves/meta.toml`). Nella build di sviluppo "Sblocca mezzi"
  e "RESET dati".
- **Guadi per scafo** (decisione del direttore): `hull.<id>` `ford_depth_m`, `ford_slow`, `deep_water_m`, `swims`,
  `swim_slow`, `swim_draft_m`. L'APC è anfibio (nuota al 35 % oltre 1,3 m, a galla), il leggero come prima (1,3 m),
  l'MBT si ferma a 0,8 m. Valori dell'APC e dell'MBT: proposte.
- Prove: `production/qa/evidence/scafi-in-gioco-{apc,light,mbt}.png`, `scafi-schermata-iniziale.png`,
  `scafi-schermata-iniziale-mbt.png`, `scafi-orda-modelli.png`.

Restano fuori: l'achievement "Sfasciatecniche" (il port non conta le tecniche distrutte); la squadra iniziale del
leggero e dell'MBT (nel JS "da decidere": resta quella di sempre); il percorso degli ordini del carro
(`pathing.deep_water_m`) non conosce ancora il nuoto dell'APC (è della sessione delle mappe).
