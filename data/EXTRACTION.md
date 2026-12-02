# Estrazione dei dati dal JS (ADR-0002, D1)

Fotografia del prototipo JS al commit `d96207a`, presa dal gioco in esecuzione (`tools/balance/extract_from_js.js`,
che registra quali chiavi di `config.js` legge ogni valore) e convertita da `tools/balance/extract_from_js.py`.
Da qui in avanti la fonte è `data/`: il JS è congelato e non legge questi file.

## Cosa c'è

- `base/armour.toml`: 15 voci
- `base/factions.toml`: 16 voci
- `base/jobs.toml`: 9 voci
- `base/locale/it.toml`: 231 valori
- `base/pack.toml`: 8 valori
- `base/progression.toml`: 8 voci
- `base/rounds.toml`: 4 voci
- `base/rules/ai.toml`: 65 valori
- `base/rules/camera.toml`: 17 valori
- `base/rules/campaign.toml`: 34 valori
- `base/rules/core.toml`: 3 valori
- `base/rules/damage.toml`: 79 valori
- `base/rules/economy.toml`: 11 valori
- `base/rules/effects.toml`: 3 valori
- `base/rules/factions.toml`: 6 valori
- `base/rules/fire.toml`: 48 valori
- `base/rules/horde.toml`: 20 valori
- `base/rules/jobs.toml`: 82 valori
- `base/rules/progression.toml`: 17 valori
- `base/rules/sight.toml`: 11 valori
- `base/rules/soldiers.toml`: 27 valori
- `base/rules/squads.toml`: 20 valori
- `base/rules/tactics.toml`: 139 valori
- `base/rules/tank.toml`: 46 valori
- `base/rules/tank_weapons.toml`: 90 valori
- `base/rules/ui.toml`: 14 valori
- `base/rules/upgrades.toml`: 31 valori
- `base/rules/vehicles.toml`: 21 valori
- `base/rules/world.toml`: 194 valori
- `base/units.toml`: 32 voci
- `base/upgrades.toml`: 52 voci
- `base/weapons.toml`: 39 voci

Schema: 1063 campi in `data/schema/fields.toml`. Testi: 234 in `data/base/locale/it.toml`.

## Tutte le voci sono `status = "tested"`

Il JS non dice cosa è solo abbozzato. Il direttore segna `draft` le voci abbozzate (nell'editor: la colonna Stato).

## Chiavi di config.js passate in una voce (131)

Non stanno più nelle regole: il numero è nella voce.

| Chiave JS | Ora in |
|---|---|
| `ac25_move` | `weapon.ac25.move_k` |
| `ammo_ac` | `weapon.ac25.ammo` |
| `ammo_c105` | `weapon.c105.ammo` |
| `ammo_c75` | `weapon.c75.ammo` |
| `ammo_cost` | `round.he.cost` |
| `ammo_gl` | `weapon.gl.ammo` |
| `ammo_rl` | `weapon.rl.ammo` |
| `at_range` | `weapon.bazooka.range_m` |
| `at_rate` | `weapon.bazooka.interval_s` |
| `bike_hp` | `unit.bike.hp` |
| `bike_speed` | `unit.bike.speed_mps` |
| `bomb_damage` | `weapon.horde_bomb.damage` |
| `bomber_speed` | `unit.r_bomber.speed_mps` |
| `boss_hp` | `unit.boss.hp` |
| `boss_reload` | `weapon.horde_boss.interval_s` |
| `boss_turret_speed` | `unit.boss.turret_dps` |
| `buggy_hp` | `unit.buggy.hp` |
| `buggy_speed` | `unit.buggy.speed_mps` |
| `c105_blast_k` | `weapon.c105.blast_m` |
| `c105_move` | `weapon.c105.move_k` |
| `c105_weight` | `weapon.c105.weight_k` |
| `c75_move` | `weapon.c75.move_k` |
| `c75_reload` | `weapon.c75.reload_s` |
| `c75_weight` | `weapon.c75.weight_k` |
| `cost_at` | `unit.at.cost` |
| `cost_eng` | `unit.eng.cost` |
| `cost_htrack` | `unit.htrack.cost` |
| `cost_jeep` | `unit.jeep.cost` |
| `cost_ltank` | `unit.ltank.cost` |
| `cost_medic` | `unit.medic.cost` |
| `cost_mg` | `unit.mg.cost` |
| `cost_radio` | `unit.radio.cost` |
| `cost_rifle` | `unit.rifle.cost` |
| `cost_scout` | `unit.scout.cost` |
| `cost_sniper` | `unit.sniper.cost` |
| `cost_td` | `unit.td.cost` |
| `depot_hp` | `unit.depot.hp` |
| `dog_damage` | `weapon.horde_bite.damage` |
| `dog_speed` | `unit.dog.speed_mps` |
| `flame_damage` | `weapon.horde_flame.damage` |
| `flamer_dps` | `weapon.flamer.damage` |
| `flamer_move` | `weapon.flamer.move_k` |
| `flamer_weight` | `weapon.flamer.weight_k` |
| `gl_min` | `weapon.gl.min_range_m` |
| `gl_move` | `weapon.gl.move_k` |
| `gl_reload` | `weapon.gl.reload_s` |
| `gl_speed_k` | `weapon.gl.speed_k` |
| `gl_weight` | `weapon.gl.weight_k` |
| `how_blast` | `weapon.howitzer.blast_m` |
| `how_damage` | `weapon.howitzer.damage` |
| `how_min` | `weapon.howitzer.min_range_m` |
| `how_range` | `weapon.howitzer.range_m` |
| `how_reload` | `weapon.howitzer.reload_s` |
| `how_weight` | `weapon.howitzer.weight_k` |
| `htrack_hp` | `unit.htrack.hp` |
| `htrack_speed` | `unit.htrack.speed_mps` |
| `inf_hp` | `unit.recruit.hp` |
| `jeep_acc` | `weapon.hmg.accuracy` |
| `jeep_hp` | `unit.jeep.hp` |
| `jeep_speed` | `unit.jeep.speed_mps` |
| `laser_range` | `weapon.laser.range_m` |
| `laser_weight` | `weapon.laser.weight_k` |
| `ltank_hp` | `unit.ltank.hp` |
| `ltank_range` | `weapon.ltgun.range_m` |
| `ltank_reload` | `weapon.ltgun.interval_s` |
| `ltank_speed` | `unit.ltank.speed_mps` |
| `mg_acc` | `weapon.mg.accuracy` |
| `mg_arc` | `weapon.mg.arc_deg` |
| `mg_range` | `weapon.mg.range_m` |
| `mg_rate` | `weapon.mg.interval_s` |
| `mg_turn` | `weapon.mg.turn_dps` |
| `mortar_blast` | `weapon.horde_r_mortar.blast_m` |
| `mortar_damage` | `weapon.horde_r_mortar.damage` |
| `mortar_min` | `weapon.horde_r_mortar.min_range_m` |
| `mortar_range` | `weapon.horde_r_mortar.range_m` |
| `mortar_rate` | `weapon.horde_r_mortar.interval_s` |
| `pen_ac25` | `weapon.ac25.pen_mm` |
| `pen_c105` | `weapon.c105.pen_mm` |
| `pen_c75` | `weapon.c75.pen_mm` |
| `pen_gl` | `weapon.gl.pen_mm` |
| `pen_rl` | `weapon.rl.pen_mm` |
| `raider_hp` | `unit.r_rifle.hp` |
| `rail_range` | `weapon.railgun.range_m` |
| `rail_reload` | `weapon.railgun.reload_s` |
| `rail_weight` | `weapon.railgun.weight_k` |
| `range_ac25` | `weapon.ac25.range_m` |
| `range_c105` | `weapon.c105.range_m` |
| `range_c75` | `weapon.c75.range_m` |
| `range_gl` | `weapon.gl.range_m` |
| `range_rl` | `weapon.rl.range_m` |
| `rank_xp_1` | `rank.1.xp` |
| `rank_xp_2` | `rank.2.xp` |
| `rank_xp_3` | `rank.3.xp` |
| `recruit_k` | `weapon.recruit.range_m` |
| `rifle_acc` | `weapon.rifle.accuracy` |
| `rifle_range` | `weapon.rifle.range_m` |
| `rifle_rate` | `weapon.rifle.interval_s` |
| `rl_blast` | `weapon.rl.blast_m` |
| `rl_damage` | `weapon.rl.damage` |
| `rl_move` | `weapon.rl.move_k` |
| `rl_reload` | `weapon.rl.reload_s` |
| `rl_weight` | `weapon.rl.weight_k` |
| `rpg_rate` | `weapon.horde_rpg.interval_s` |
| `rtank_hp` | `unit.r_tank.hp` |
| `rtank_speed` | `unit.r_tank.speed_mps` |
| `salvo_blast` | `weapon.mlrs.blast_m` |
| `salvo_damage` | `weapon.mlrs.damage` |
| `salvo_min` | `weapon.mlrs.min_range_m` |
| `salvo_range` | `weapon.mlrs.range_m` |
| `salvo_speed` | `weapon.mlrs.speed_k` |
| `salvo_weight` | `weapon.mlrs.weight_k` |
| `scout_speed` | `unit.scout.speed_mps` |
| `sniper_acc` | `weapon.sniper.accuracy` |
| `sniper_rate` | `weapon.sniper.interval_s` |
| `spg_damage` | `weapon.horde_howitzer.damage` |
| `spg_hp` | `unit.r_spg.hp` |
| `spg_range` | `weapon.horde_howitzer.range_m` |
| `spg_reload` | `weapon.horde_howitzer.interval_s` |
| `tank_ac_blast` | `weapon.ac25.blast_m` |
| `tank_ac_damage` | `weapon.ac25.damage` |
| `tank_ac_reload` | `weapon.ac25.reload_s` |
| `tank_mg_range` | `weapon.ltcoax.range_m` |
| `tank_mg_rate` | `weapon.ltcoax.interval_s` |
| `td_hp` | `unit.td.hp` |
| `td_range` | `weapon.tdgun.range_m` |
| `td_reload` | `weapon.tdgun.interval_s` |
| `td_speed` | `unit.td.speed_mps` |
| `technical_hp` | `unit.technical.hp` |
| `technical_speed` | `unit.technical.speed_mps` |
| `truck_hp` | `unit.truck.hp` |
| `truck_speed` | `unit.truck.speed_mps` |

## Chiavi lette da una voce e anche da altro codice (25)

Restano regole (il loro numero serve anche altrove); la voce ha il suo numero esplicito. Nel porting: decidere se
l'altro codice deve leggere la voce.

| Chiave JS | Voce | Letta anche da |
|---|---|---|
| `at_damage` | `weapon.bazooka.damage` | js/content/base/gallery.js |
| `boss_damage` | `weapon.horde_boss.damage` | js/content/base/gallery.js |
| `cannon_blast` | `weapon.gl.blast_m` | js/systems/vehicle.js |
| `cannon_damage` | `weapon.gl.damage` | js/systems/vehicle.js |
| `cannon_reload` | `weapon.c105.reload_s` | js/systems/vehicle.js |
| `cost_recruit` | `unit.recruit.cost` | js/systems/barracks.js |
| `flamer_range` | `weapon.flamer.range_m` | js/systems/tank.js |
| `hmg_k` | `weapon.hmg.range_m` | js/content/base/gallery.js |
| `inf_speed` | `unit.recruit.speed_mps` | js/systems/garrison.js |
| `laser_dps` | `weapon.laser.damage` | js/systems/heavyweapons.js |
| `laser_pen` | `weapon.laser.pen_mm` | js/systems/heavyweapons.js |
| `ltank_damage` | `weapon.ltgun.damage` | js/content/base/gallery.js |
| `mg_damage` | `weapon.mg.damage` | js/content/base/gallery.js |
| `rail_damage` | `weapon.railgun.damage` | js/content/base/gallery.js |
| `rail_pen` | `weapon.railgun.pen_mm` | js/content/base/gallery.js |
| `rifle_damage` | `weapon.rifle.damage` | js/content/base/gallery.js |
| `rpg_damage` | `weapon.horde_rpg.damage` | js/content/base/gallery.js |
| `rpg_range` | `weapon.horde_rpg.range_m` | js/systems/unitstep.js |
| `salvo_ripple` | `weapon.mlrs.reload_s` | js/systems/heavyweapons.js |
| `shell_speed` | `weapon.mlrs.speed_k` | js/systems/tank.js, js/systems/vehicle.js |
| `sniper_damage` | `weapon.sniper.damage` | js/content/base/gallery.js |
| `sniper_range` | `weapon.sniper.range_m` | js/systems/squads.js |
| `sys_cost` | `system.cage.cost` | js/content/base/encounters.js |
| `tank_mg_damage` | `weapon.ltcoax.damage` | js/content/base/gallery.js |
| `td_damage` | `weapon.tdgun.damage` | js/content/base/gallery.js |

## Numeri calcolati nel codice JS (57)

Valori che il JS ricava da più chiavi o con moltiplicatori scritti nel codice (per esempio il fucile della recluta
= gittata del fucile × 0,9). Nella voce c'è il risultato, esplicito.

| Campo | Valore | Da |
|---|---|---|
| `unit.mg.speed_mps` | 3.57 | `inf_speed` |
| `unit.scout.speed_mps` | 5.25 | `inf_speed`, `scout_speed` |
| `unit.r_rifle.speed_mps` | 3.864 | `inf_speed` |
| `unit.r_mg.hp` | 32.5 | `raider_hp` |
| `unit.r_mg.speed_mps` | 3.57 | `inf_speed` |
| `unit.r_rpg.speed_mps` | 3.864 | `inf_speed` |
| `unit.r_bomber.hp` | 15.6 | `raider_hp` |
| `unit.r_bomber.speed_mps` | 6.3 | `inf_speed`, `bomber_speed` |
| `unit.r_sniper.hp` | 23.4 | `raider_hp` |
| `unit.r_sniper.speed_mps` | 3.57 | `inf_speed` |
| `unit.r_mortar.hp` | 23.4 | `raider_hp` |
| `unit.r_mortar.speed_mps` | 3.36 | `inf_speed` |
| `unit.r_flame.hp` | 36.4 | `raider_hp` |
| `unit.r_flame.speed_mps` | 3.99 | `inf_speed` |
| `unit.r_rabble.hp` | 14.3 | `raider_hp` |
| `unit.r_rabble.speed_mps` | 4.41 | `inf_speed` |
| `unit.dog.hp` | 13 | `raider_hp` |
| `unit.dog.speed_mps` | 8.4 | `inf_speed`, `dog_speed` |
| `unit.r_spg.speed_mps` | 3.2 | `rtank_speed` |
| `weapon.recruit.range_m` | 19.8 | `rifle_range`, `recruit_k` |
| `weapon.recruit.damage` | 4.5 | `rifle_damage`, `recruit_k` |
| `weapon.recruit.interval_s` | 1.32 | `rifle_rate`, `recruit_k` |
| `weapon.recruit.accuracy` | 0.375 | `rifle_acc`, `recruit_k` |
| `weapon.carbine.range_m` | 18.7 | `rifle_range` |
| `weapon.carbine.damage` | 4.8 | `rifle_damage` |
| `weapon.carbine.interval_s` | 1.08 | `rifle_rate` |
| `weapon.carbine.accuracy` | 0.475 | `rifle_acc` |
| `weapon.scout.range_m` | 20.9 | `rifle_range` |
| `weapon.scout.damage` | 5.1 | `rifle_damage` |
| `weapon.hmg.range_m` | 27.5 | `mg_range`, `hmg_k` |
| `weapon.hmg.damage` | 6.4 | `mg_damage`, `hmg_k` |
| `weapon.horde_r_rifle.range_m` | 20.9 | `rifle_range` |
| `weapon.horde_r_mg.interval_s` | 0.176 | `mg_rate` |
| `weapon.horde_r_mount.range_m` | 27 | `mg_range` |
| `weapon.horde_r_mount.interval_s` | 0.192 | `mg_rate` |
| `weapon.horde_r_sniper.range_m` | 72 | `sniper_range` |
| `weapon.horde_r_sniper.damage` | 22.4 | `sniper_damage` |
| `weapon.horde_r_sniper.interval_s` | 4.25 | `sniper_rate` |
| `weapon.horde_r_mortar.damage` | 36 | `mortar_damage` |
| `weapon.horde_r_mortar.interval_s` | 7.8 | `mortar_rate` |
| `weapon.horde_r_pistol.damage` | 3.6 | `rifle_damage` |
| `weapon.horde_r_gun.damage` | 51 | `ltank_damage` |
| `weapon.horde_r_gun.interval_s` | 5.2 | `ltank_reload` |
| `weapon.gl.damage` | 55 | `cannon_damage` |
| `weapon.gl.blast_m` | 2.205 | `cannon_blast` |
| `weapon.c105.damage` | 187 | `cannon_damage` |
| `weapon.c105.reload_s` | 3.6 | `cannon_reload` |
| `weapon.c105.blast_m` | 3.591 | `cannon_blast`, `c105_blast_k` |
| `weapon.mlrs.speed_k` | 0.685714 | `salvo_speed`, `shell_speed` |
| `round.ap.cost` | 7 | `ammo_cost` |
| `round.frag.cost` | 7 | `ammo_cost` |
| `round.inc.cost` | 7 | `ammo_cost` |
| `system.smoke.cost` | 230 | `sys_cost` |
| `system.turbo.cost` | 230 | `sys_cost` |
| `system.repair.cost` | 230 | `sys_cost` |
| `system.ping.cost` | 230 | `sys_cost` |
| `system.salvo.cost` | 230 | `sys_cost` |

## Numeri scritti nel codice JS, senza chiave

- `weapon.pistol`: tutti i numeri sono scritti nel codice JS
- `weapon.horde_molotov`: tutti i numeri sono scritti nel codice JS
- `weapon.horde_none`: tutti i numeri sono scritti nel codice JS
- `weapon.*`: `spread_k` e `barrel_m` delle armi del carro, `blast_m` di bazooka, ltgun e tdgun (loadout.js, units.js)
- `system.*.cost`: i sistemi attivi costano `sys_cost` × 1,35; `round.*.cost`: AP, schegge e incendiari `ammo_cost` × 1,4
- le formule (rango, livello, scala dei tier) restano regole: `rules/progression.toml` (`rank_*`), `rules/horde.toml` (`tier_scale`)
- `code_hooks` nelle unità dell'Orda: comportamenti scritti come funzioni JS (cani, kamikaze, mortai...). Nel Rust diventano
  codice legato a una capacità (`traits`), non al nome dell'unità (ADR-0002 §5).

## Confronto con il Rust (`config/game.toml`)

- `[[role]]` nel Rust: rifle, mg, scout, r_rifle. In `data/` l'arma è una voce a parte (`unit.<id>.weapon`).
- `[[shell]]` nel Rust: HE, AP, INC; in `data/`: `round.*` (he, ap, frag, inc).
- Dove i numeri del Rust e del JS non coincidono vince quello deciso nel porting: il caricatore (D3) li confronta e
  li elenca. Finché il Rust non legge `data/`, `config/game.toml` resta la fonte per i sistemi già portati.

## Porting D3: i valori del Rust (2026-12-02)

Il Rust legge `[combat]`, `[enemy]`, `[ai]`, `[[role]]` e `[[shell]]` da `data/` con i nomi del JS (scelta A del
direttore); `src/content/rules_map.rs` dice da quale chiave viene ogni valore.

- 64 valori coincidevano.
- 35 chiavi nuove, che il JS non ha:

  - `rules.combat.hit_near_k` ← `combat.near_k` = 1.25
  - `rules.combat.hit_range_k` ← `combat.range_k` = 0.6
  - `rules.combat.hit_min_k` ← `combat.min_k` = 0.35
  - `rules.combat.hit_shooter_moving_k` ← `combat.shooter_moving_k` = 0.5
  - `rules.combat.hit_target_moving_k` ← `combat.target_moving_k` = 0.8
  - `rules.combat.hit_vs_vehicle_k` ← `combat.vs_vehicle_k` = 1.7
  - `rules.combat.rate_jitter` ← `combat.rate_jitter` = 0.15
  - `rules.combat.eye_m` ← `combat.eye_m` = 1.5
  - `rules.combat.tank_mid_m` ← `combat.tank_mid_m` = 1.6
  - `rules.combat.crush_pad_m` ← `combat.crush_pad_m` = 0.35
  - `rules.combat.coax_pick_m` ← `combat.coax_pick_m` = 2.5
  - `rules.combat.blast_k` ← `combat.blast_k` = 1.8
  - `rules.combat.ap_blast_k` ← `combat.ap_blast_k` = 0.4
  - `rules.enemy.think_s` ← `enemy.think_s` = [0.35, 0.5]
  - `rules.enemy.band_k` ← `enemy.band_k` = 0.75
  - `rules.enemy.close_extra_m` ← `enemy.close_extra_m` = 3.0
  - `rules.enemy.back_k` ← `enemy.back_k` = 0.6
  - `rules.enemy.cover_cells` ← `enemy.cover_cells` = 9
  - `rules.enemy.cover_margin_m` ← `enemy.cover_margin_m` = 4.0
  - `rules.enemy.flee_v_k` ← `enemy.flee_v_k` = 1.2
  - `rules.enemy.flee_cos` ← `enemy.flee_cos` = 0.6
  - `rules.enemy.flee_side_m` ← `enemy.flee_side_m` = 7.0
  - `rules.enemy.retreat_m` ← `enemy.retreat_m` = 30.0
  - `rules.ai.ai_scouts` ← `ai.scouts` = 2
  - `rules.ai.ai_board_merge_m` ← `ai.board_merge_m` = 5.0
  - `rules.ai.ai_core_min` ← `ai.core_min` = 4
  - `rules.ai.ai_slot_m` ← `ai.slot_m` = 2.5
  - `rules.ai.ai_compact_m` ← `ai.compact_m` = 6.0
  - `rules.ai.ai_lead_wait_s` ← `ai.lead_wait_s` = [12.0, 3.0]
  - `rules.ai.sup_mg_roles` ← `ai.sup.mg_roles` = ["mg"]
  - `rules.ai.sup_cannon_r_k` ← `ai.sup.cannon_r_k` = 2.0
  - `rules.ai.sup_aim_k` ← `ai.sup.aim_k` = 0.6
  - `rules.ai.sup_pace_k` ← `ai.sup.pace_k` = 0.7
  - `rules.ai.sup_crawl_k` ← `ai.sup.crawl_k` = 0.3
  - `rules.ai.mor_lead_k` ← `ai.morale.lead_k` = [1.6, 1.0, 0.7, 0.4, 0.25]

- 1 valori diversi: vince quello del porting, scritto in `data/`:

  - `rules.ai.ai_sus_s` (`ai.suspect_s`): JS 10, Rust 12

- `unit.<id>.color` (rifle, mg, scout, r_rifle), `round.<id>.pierce` e `rack_share` (he, ap, inc): campi nuovi del porting.
