//! Where each moved value of the game's config comes from in `data/` (ADR-0002 §5, D3).
//!
//! The rule sections the port already has (`[combat]`, `[enemy]`, `[ai]`) are read from `data/` with the names the
//! prototype gave them (the director's choice, 2026-12-02: "A: nomi del JS"), even when the prototype keeps them in
//! another area (`ai.morale.hit` ← `jobs.mor_hit`). A value only the port has took a name of the same style in
//! `data/`. [`fill`] puts them into the config's table before it is read, so the systems keep their typed sections;
//! a value set both in `config/game.toml` and here is an error: one number, one place.
//!
//! The soldiers' roles and the gun's rounds are entries: [`roles`] builds `[[role]]` from `unit.<id>` and the weapon it
//! names, [`shells`] builds `[[shell]]` from `round.<id>`; `config/game.toml` `[content]` says which entries the port
//! uses.

use toml::{Table, Value};

use super::data::Content;

/// Where a value comes from.
#[derive(Clone, Copy, Debug)]
pub enum Src {
    /// A rule, `area.key`.
    Rule(&'static str),
    /// An entry's field, `kind.id.field`.
    Entry(&'static str),
    /// Several rules, read into one list in this order.
    Rules(&'static [&'static str]),
}

use Src::{Entry, Rule, Rules};

/// Each moved value: its path in the config (`section.key`, `section.table.key`) and where it is in `data/`.
pub const LINKS: &[(&str, Src)] = &[
    // [combat]: hit chance, cover, the tank's hull and its coax, the shells' bursts (P5).
    ("combat.near_k", Rule("combat.hit_near_k")),
    ("combat.range_k", Rule("combat.hit_range_k")),
    ("combat.min_k", Rule("combat.hit_min_k")),
    ("combat.shooter_moving_k", Rule("combat.hit_shooter_moving_k")),
    ("combat.target_moving_k", Rule("combat.hit_target_moving_k")),
    ("combat.cover_heavy_k", Rule("soldiers.cover_factor")),
    ("combat.cover_light_k", Rule("soldiers.cover_light")),
    ("combat.vs_vehicle_k", Rule("combat.hit_vs_vehicle_k")),
    ("combat.rate_jitter", Rule("combat.rate_jitter")),
    ("combat.eye_m", Rule("combat.eye_m")),
    ("combat.aim_max_s", Rule("combat.aim_max_s")),
    ("combat.aim_raise_s", Rule("combat.aim_raise_s")),
    ("combat.aim_ready_deg", Rule("combat.aim_ready_deg")),
    ("combat.aim_hold_s", Rule("combat.aim_hold_s")),
    ("combat.tank_hp", Rule("tank.tank_hp")),
    ("combat.tank_mid_m", Rule("combat.tank_mid_m")),
    ("combat.pen_bullet", Rule("damage.pen_bullet")),
    ("combat.arm_graze", Rule("damage.arm_graze")),
    ("combat.man_shot_max_k", Rule("damage.man_shot_max_k")),
    ("combat.armor_front", Rule("damage.armor_front")),
    ("combat.armor_side", Rule("damage.armor_side")),
    ("combat.armor_rear", Rule("damage.armor_rear")),
    ("combat.armor_front_arc_deg", Rule("damage.armor_front_arc")),
    ("combat.armor_rear_arc_deg", Rule("damage.armor_rear_arc")),
    ("combat.crush_speed", Rule("tank.crush_speed")),
    ("combat.crush_pad_m", Rule("combat.crush_pad_m")),
    ("combat.coax_damage", Entry("weapon.ltcoax.damage")),
    ("combat.coax_rate_s", Entry("weapon.ltcoax.interval_s")),
    ("combat.coax_range_m", Entry("weapon.ltcoax.range_m")),
    ("combat.coax_acc", Entry("weapon.ltcoax.accuracy")),
    ("combat.coax_spread_mrad", Rule("combat.coax_spread_mrad")),
    ("combat.coax_move_k", Rule("combat.coax_move_k")),
    ("combat.coax_max_m", Rule("combat.coax_max_m")),
    ("combat.coax_hull_r_m", Rule("combat.coax_hull_r_m")),
    ("combat.bullet_past_m", Rule("combat.bullet_past_m")),
    ("combat.aim_body_k", Rule("combat.aim_body_k")),
    ("combat.cover_pass_m", Rule("combat.cover_pass_m")),
    ("combat.dmg_spread", Rule("combat.dmg_spread")),
    ("combat.tank_body_r_m", Rule("combat.tank_body_r_m")),
    // the director's trial, 2026-12-20: the tank's weapons without a round limit (0), or counted as before (1)
    ("gun.ammo_limited", Rule("tank_weapons.ammo_limited")),
    ("combat.mg_heat_time", Rule("tank_weapons.mg_heat_time")),
    ("combat.mg_cool", Rule("tank_weapons.mg_cool")),
    ("combat.mg_cool_wait", Rule("tank_weapons.mg_cool_wait")),
    ("combat.mg_unjam", Rule("tank_weapons.mg_unjam")),
    ("combat.mg_heat_spread", Rule("tank_weapons.mg_heat_spread")),
    ("combat.coax_auto_level", Rule("tank_weapons.coax_auto_level")),
    ("combat.coax_auto_deg", Rule("tank_weapons.coax_auto_deg")),
    ("combat.blast_k", Rule("combat.blast_k")),
    ("combat.he_inf_k", Rule("damage.dk_he_inf")),
    ("combat.ap_blast_k", Rule("combat.ap_blast_k")),
    // [enemy]: the raiders on foot (P5).
    ("enemy.hp", Entry("unit.r_rifle.hp")),
    ("enemy.think_s", Rule("enemy.think_s")),
    ("enemy.band_k", Rule("enemy.band_k")),
    ("enemy.close_extra_m", Rule("enemy.close_extra_m")),
    ("enemy.back_k", Rule("enemy.back_k")),
    ("enemy.cover_cells", Rule("enemy.cover_cells")),
    ("enemy.rethink_s", Rule("tactics.cover_rethink")),
    ("enemy.cover_margin_m", Rule("enemy.cover_margin_m")),
    ("enemy.cover_r_m", Rule("tactics.foe_cover_r")),
    ("enemy.high_k", Rule("tactics.foe_high_k")),
    ("enemy.spot_margin", Rule("tactics.cover_margin")),
    ("enemy.q5_band", Rule("tactics.q5_band")),
    ("enemy.guard_counter_m", Rule("tactics.guard_counter")),
    ("enemy.guard_r_m", Rule("tactics.guard_r")),
    ("enemy.flee_m", Rule("tank.raider_flee")),
    ("enemy.flee_v_k", Rule("enemy.flee_v_k")),
    ("enemy.flee_cos", Rule("enemy.flee_cos")),
    ("enemy.flee_side_m", Rule("enemy.flee_side_m")),
    ("enemy.retreat_losses", Rule("tactics.retreat_loss")),
    ("enemy.retreat_m", Rule("enemy.retreat_m")),
    // [ai]: what the Horde sees and hears, its bands (design/enemy-ai.md A1-A2).
    ("ai.sight_m", Rule("ai.ai_sight")),
    ("ai.hear_gun_m", Rule("ai.ai_hear_gun")),
    ("ai.hear_gun_err_m", Rule("ai.ai_hear_gun_err")),
    ("ai.hear_mg_m", Rule("ai.ai_hear_mg")),
    ("ai.hear_mg_err_m", Rule("ai.ai_hear_mg_err")),
    ("ai.hear_engine_m", Rule("ai.ai_hear_engine")),
    ("ai.hear_engine_err_m", Rule("ai.ai_hear_engine_err")),
    ("ai.hear_dust_m", Rule("ai.ai_hear_dust")),
    ("ai.hear_dust_err_m", Rule("ai.ai_hear_dust_err")),
    ("ai.lose_s", Rule("ai.ai_lose_s")),
    ("ai.search_s", Rule("ai.ai_search_s")),
    ("ai.idle_s", Rule("ai.ai_idle_s")),
    ("ai.suspect_s", Rule("ai.ai_sus_s")),
    ("ai.scouts", Rule("ai.ai_scouts")),
    ("ai.board_merge_m", Rule("ai.ai_board_merge_m")),
    ("ai.core_min", Rule("ai.ai_core_min")),
    ("ai.slot_m", Rule("ai.ai_slot_m")),
    ("ai.thinks", Rule("ai.ai_thinks")),
    ("ai.compact_m", Rule("ai.ai_compact_m")),
    ("ai.lead_wait_s", Rule("ai.ai_lead_wait_s")),
    ("ai.leash_m.camp", Rule("ai.ai_leash_camp")),
    ("ai.leash_m.fort", Rule("ai.ai_leash_fort")),
    ("ai.leash_m.ambush", Rule("ai.ai_leash_ambush")),
    ("ai.leash_m.patrol", Rule("ai.ai_leash_patrol")),
    ("ai.leash_m.hunt_k", Rule("ai.ai_leash_hunt_k")),
    ("ai.ambush_kill_m", Rule("tactics.foe_ambush_kill")),
    // [ai.sup]: suppression (A3).
    ("ai.sup.near_m", Rule("ai.sup_near")),
    ("ai.sup.rifle", Rule("ai.sup_rifle")),
    ("ai.sup.mg", Rule("ai.sup_mg")),
    ("ai.sup.mg_roles", Rule("ai.sup_mg_roles")),
    ("ai.sup.cannon", Rule("ai.sup_cannon")),
    ("ai.sup.cannon_r_k", Rule("ai.sup_cannon_r_k")),
    ("ai.sup.heavy_k", Rule("ai.sup_cover_heavy")),
    ("ai.sup.light_k", Rule("ai.sup_cover_light")),
    ("ai.sup.recover", Rule("ai.sup_recover")),
    ("ai.sup.recover_after_s", Rule("ai.sup_recover_after")),
    ("ai.sup.suppressed", Rule("ai.sup_soppresso")),
    ("ai.sup.pinned", Rule("ai.sup_inchiodato")),
    ("ai.sup.aim_k", Rule("ai.sup_aim_k")),
    ("ai.sup.pace_k", Rule("ai.sup_pace_k")),
    ("ai.sup.crawl_k", Rule("ai.sup_crawl_k")),
    ("ai.sup.pin_fire_m", Rule("ai.sup_pin_fire")),
    ("ai.sup.pin_morale", Rule("ai.sup_pin_mor")),
    // [ai.morale]: morale (A3).
    (
        "ai.morale.start",
        Rules(&["jobs.mor_train_rabble", "jobs.mor_train_raider", "jobs.mor_train_regular", "jobs.mor_train_elite", "jobs.mor_train_fanatic"]),
    ),
    ("ai.morale.ours", Rule("jobs.mor_train_regular")),
    ("ai.morale.hit", Rule("jobs.mor_hit")),
    ("ai.morale.death", Rule("jobs.mor_death")),
    ("ai.morale.kill", Rule("jobs.mor_kill")),
    ("ai.morale.near_r_m", Rule("jobs.mor_death_r")),
    ("ai.morale.lead", Rule("tactics.lead_mor")),
    ("ai.morale.lead_k", Rule("ai.mor_lead_k")),
    ("ai.morale.calm_s", Rule("jobs.mor_calm")),
    ("ai.morale.regen", Rule("jobs.mor_regen")),
    ("ai.morale.cover_k", Rule("jobs.mor_cover_k")),
    ("ai.morale.stims_s", Rule("jobs.mor_stims_s")),
    ("ai.morale.stims_after", Rule("jobs.mor_stims_after")),
    ("ai.morale.stims_cd_s", Rule("jobs.mor_stims_cd")),
    ("ai.morale.cold_regen_k", Rule("jobs.mor_cold_regen_k")),
    ("ai.morale.cold_loss_k", Rule("jobs.mor_cold_loss_k")),
    ("ai.morale.shaken", Rule("jobs.mor_shaken")),
    ("ai.morale.shaken_aim", Rule("jobs.mor_shaken_acc")),
    ("ai.morale.band_retreat", Rule("ai.ai_mor_retreat")),
    ("ai.morale.band_rout", Rule("ai.ai_mor_rout")),
    ("ai.morale.regroup_s", Rule("ai.ai_regroup_s")),
    ("ai.morale.chain_r_m", Rule("ai.ai_chain_r")),
    ("ai.morale.chain", Rule("ai.ai_chain_mor")),
    ("ai.morale.chain_cd_s", Rule("ai.ai_chain_cd")),
    // [ai.perception]: cones, hearing, the sighting counter, reports (design/percezione-informazione.md §9, P0).
    ("ai.perception.fov_march", Rule("ai.ai_fov_march")),
    ("ai.perception.fov_rest", Rule("ai.ai_fov_rest")),
    ("ai.perception.fov_search", Rule("ai.ai_fov_search")),
    ("ai.perception.fov_fight", Rule("ai.ai_fov_fight")),
    ("ai.perception.fov_retreat", Rule("ai.ai_fov_retreat")),
    ("ai.perception.fov_ambush", Rule("ai.ai_fov_ambush")),
    ("ai.perception.scan_rest_s", Rule("ai.ai_scan_rest_s")),
    ("ai.perception.scan_search_s", Rule("ai.ai_scan_search_s")),
    ("ai.perception.scan_search_deg", Rule("ai.ai_scan_search_deg")),
    ("ai.perception.touch_m", Rule("ai.ai_touch_m")),
    ("ai.perception.hide_see_k", Rule("ai.ai_hide_see_k")),
    ("ai.perception.hide_see_scout_k", Rule("ai.ai_hide_see_scout_k")),
    ("ai.perception.hide_still_s", Rule("ai.ai_hide_still_s")),
    ("ai.perception.fight_s", Rule("ai.ai_fight_s")),
    ("ai.perception.hear_rifle_m", Rule("ai.ai_hear_rifle")),
    ("ai.perception.hear_rifle_err_m", Rule("ai.ai_hear_rifle_err")),
    ("ai.perception.hear_steps_m", Rule("ai.ai_hear_steps")),
    ("ai.perception.hear_steps_err_m", Rule("ai.ai_hear_steps_err")),
    ("ai.perception.hear_voice_m", Rule("ai.ai_hear_voice")),
    ("ai.perception.notice_base_s", Rule("ai.ai_notice_base_s")),
    ("ai.perception.notice_near_k", Rule("ai.ai_notice_near_k")),
    ("ai.perception.notice_min_rate", Rule("ai.ai_notice_min_rate")),
    ("ai.perception.notice_decay", Rule("ai.ai_notice_decay")),
    ("ai.perception.notice_hold_s", Rule("ai.ai_notice_hold_s")),
    ("ai.perception.notice_fresh_s", Rule("ai.ai_notice_fresh_s")),
    ("ai.perception.notice_sus", Rule("ai.ai_notice_sus")),
    ("ai.perception.notice_sus_err_m", Rule("ai.ai_notice_sus_err")),
    ("ai.perception.notice_pace_k", Rule("ai.ai_notice_pace_k")),
    ("ai.perception.notice_still_k", Rule("ai.ai_notice_still_k")),
    ("ai.perception.notice_cover_k", Rule("ai.ai_notice_cover_k")),
    ("ai.perception.notice_target_k", Rule("ai.ai_notice_target_k")),
    ("ai.perception.notice_alert_k", Rule("ai.ai_notice_alert_k")),
    ("ai.perception.notice_storm_k", Rule("ai.ai_notice_storm_k")),
    ("ai.perception.report_s", Rule("ai.ai_report_s")),
    ("ai.perception.report_err_m", Rule("ai.ai_report_err")),
    ("ai.perception.report_keep_s", Rule("ai.ai_report_keep_s")),
    ("ai.perception.wave_edge_m", Rule("ai.ai_wave_edge")),
    ("ai.perception.wave_clear_m", Rule("ai.ai_wave_clear")),
    ("ai.perception.hunt_step_m", Rule("ai.ai_hunt_step")),
    ("ai.perception.bomber_told_m", Rule("ai.ai_bomber_told")),
    ("ai.perception.runner_err_m", Rule("ai.ai_runner_err")),
    ("ai.perception.runner_pin_s", Rule("ai.ai_runner_pin_s")),
    ("ai.perception.order_s", Rule("ai.ai_order_s")),
    ("ai.perception.hit_err_m", Rule("ai.ai_hit_err")),
    ("ai.perception.sniper_dir_err_deg", Rule("ai.ai_sniper_dir_err_deg")),
    ("ai.perception.sniper_quiet_m", Rule("ai.ai_sniper_quiet_m")),
    ("ai.perception.scout_watch_s", Rule("ai.ai_scout_watch_s")),
    ("ai.perception.sniper_sight_m", Rule("ai.ai_sniper_sight")),
    ("ai.perception.veh_sight_m", Rule("ai.ai_veh_sight")),
    ("ai.perception.high_max_m", Rule("ai.ai_high_max")),
    // [ai.command]: the Horde's commander (design/percezione-informazione.md §8, §9, P0).
    ("ai.command.radio_share", Rule("ai.cmd_radio_share")),
    ("ai.command.think_s", Rule("ai.cmd_think_s")),
    ("ai.command.orders", Rule("ai.cmd_orders")),
    ("ai.command.reserve", Rule("ai.cmd_reserve")),
    ("ai.command.checkin_s", Rule("ai.cmd_checkin_s")),
    ("ai.command.fallback_loss", Rule("ai.cmd_fallback_loss")),
    ("ai.command.break_m", Rule("ai.cmd_break_m")),
    ("ai.command.calm_s", Rule("ai.cmd_calm_s")),
    ("ai.command.flank_after_s", Rule("ai.cmd_flank_after_s")),
    ("ai.command.ambushes", Rule("ai.cmd_ambushes")),
    ("ai.command.road_worth", Rule("ai.cmd_road_worth")),
    ("ai.command.value_m", Rule("ai.cmd_value_m")),
    ("ai.command.trail_m", Rule("ai.cmd_trail_m")),
    ("ai.command.flank_m", Rule("ai.cmd_flank_m")),
    ("ai.command.second_line_share", Rule("ai.cmd_second_line_share")),
    ("ai.command.ford_m", Rule("ai.cmd_ford_m")),
    ("ai.command.town_r_m", Rule("ai.cmd_town_r_m")),
    ("ai.command.town_min", Rule("ai.cmd_town_min")),
    ("ai.command.rise_m", Rule("ai.cmd_rise_m")),
    ("ai.command.rise_ring_m", Rule("ai.cmd_rise_ring_m")),
    ("ai.command.rises_max", Rule("ai.cmd_rises_max")),
    // the general's bands (design/ia-generale.md §2.1, §6)
    ("ai.command.band_max", Rule("ai.gen_band_max")),
    ("ai.command.at_per_band", Rule("ai.gen_at_per_band")),
    ("ai.command.at_per_wave_band", Rule("ai.gen_at_per_wave_band")),
    ("ai.command.rest_gap_m", Rule("ai.gen_rest_gap_m")),
    ("ai.command.town_max", Rule("ai.gen_town_max")),
    ("ai.command.eng_bands", Rule("ai.eng_bands")),
    ("ai.command.eng_men", Rule("ai.eng_men")),
    ("ai.command.eng_mine_s", Rule("ai.eng_mine_s")),
    ("ai.command.eng_mines_carried", Rule("ai.eng_mines_carried")),
    ("ai.command.eng_mines_max", Rule("ai.eng_mines_max")),
    ("ai.command.eng_mine_clear_m", Rule("ai.eng_mine_clear_m")),
    ("ai.command.eng_barrier_s", Rule("ai.eng_barrier_s")),
    ("ai.command.eng_ahead_m", Rule("ai.eng_ahead_m")),
    ("ai.command.eng_work_m", Rule("ai.eng_work_m")),
    ("ai.command.eng_step_m", Rule("ai.eng_step_m")),
    ("ai.command.eng_gap_m", Rule("ai.eng_gap_m")),
    ("ai.command.eng_choke_m", Rule("ai.eng_choke_m")),
    ("ai.command.eng_choke_reach_m", Rule("ai.eng_choke_reach_m")),
    ("ai.command.eng_nest_s", Rule("ai.eng_nest_s")),
    ("ai.command.eng_breach_level", Rule("ai.eng_breach_level")),
    ("ai.command.eng_breach_s", Rule("ai.eng_breach_s")),
    ("ai.command.eng_breach_fuse_s", Rule("ai.eng_breach_fuse_s")),
    ("ai.command.eng_breach_near_m", Rule("ai.eng_breach_near_m")),
    ("ai.command.eng_breach_off_m", Rule("ai.eng_breach_off_m")),
    ("ai.command.eng_fuse_hear_m", Rule("ai.eng_fuse_hear_m")),
    ("ai.command.eng_flee_after_s", Rule("ai.eng_flee_after_s")),
    ("ai.command.eng_flee_margin_m", Rule("ai.eng_flee_margin_m")),
    ("ai.command.eng_flee_cover_m", Rule("ai.eng_flee_cover_m")),
    ("ai.command.eng_flee_foe_m", Rule("ai.eng_flee_foe_m")),
    ("ai.command.eng_barrier_margin_m", Rule("ai.eng_barrier_margin_m")),
    ("ai.command.eng_bridge_s", Rule("ai.eng_bridge_s")),
    ("ai.command.eng_bridge_blow_m", Rule("ai.eng_bridge_blow_m")),
    ("ai.command.eng_bridge_kg", Rule("ai.eng_bridge_kg")),
    ("ai.command.round_wait_s", Rule("ai.gen_round_wait_s")),
    // the general's picture, cap and tasks by role (design/ia-generale.md §2.1-2.3, §6)
    ("ai.command.known_s", Rule("ai.gen_known_s")),
    ("ai.command.squad_men", Rule("ai.gen_squad_men")),
    ("ai.command.tank_men", Rule("ai.gen_tank_men")),
    ("ai.command.commit_min", Rule("ai.gen_commit_min")),
    ("ai.command.commit_top", Rule("ai.gen_commit_top")),
    ("ai.command.commit_level", Rule("ai.gen_commit_level")),
    ("ai.command.commit_press", Rule("ai.gen_commit_press")),
    ("ai.command.commit_defend", Rule("ai.gen_commit_defend")),
    ("ai.command.commit_defend_m", Rule("ai.gen_commit_defend_m")),
    ("ai.command.commit_repulse", Rule("ai.gen_commit_repulse")),
    ("ai.command.commit_men_max", Rule("ai.gen_commit_men_max")),
    ("ai.command.fight_m", Rule("ai.gen_fight_m")),
    ("ai.command.group_max", Rule("ai.gen_group_max")),
    ("ai.command.flank_min", Rule("ai.gen_flank_min")),
    ("ai.command.role_walk_m", Rule("ai.gen_role_walk_m")),
    ("ai.command.reserve_from", Rule("ai.gen_reserve_from")),
    ("ai.command.support_min_m", Rule("ai.gen_support_min_m")),
    ("ai.command.support_max_m", Rule("ai.gen_support_max_m")),
    ("ai.command.support_s", Rule("ai.gen_support_s")),
    // how an attack ends (design/ia-generale.md §2.4)
    ("ai.command.break_loss", Rule("ai.gen_break_loss")),
    ("ai.command.lull_s", Rule("ai.gen_lull_s")),
    ("ai.command.rally_s", Rule("ai.gen_rally_s")),
    ("ai.command.rally_clear_m", Rule("ai.gen_rally_clear_m")),
    ("ai.command.search_s", Rule("ai.gen_search_s")),
    ("ai.command.arrive_m", Rule("ai.gen_arrive_m")),
    // the attack in parts (§2.4): who charges, from where the others fix, the stall
    ("ai.command.assault_s", Rule("ai.gen_assault_s")),
    ("ai.command.fix_range_k", Rule("ai.gen_fix_range_k")),
    ("ai.command.stall_s", Rule("ai.gen_stall_s")),
    // the surrender (§2.5)
    ("ai.command.surrender_near_m", Rule("ai.gen_surrender_near_m")),
    ("ai.command.surrender_near_s", Rule("ai.gen_surrender_near_s")),
    ("ai.command.surrender_take_m", Rule("ai.gen_surrender_take_m")),
    ("ai.command.surrender_take_s", Rule("ai.gen_surrender_take_s")),
    ("ai.command.surrender_wait_s", Rule("ai.gen_surrender_wait_s")),
    ("ai.command.surrender_watch_m", Rule("ai.gen_surrender_watch_m")),
    ("ai.command.surrender_q_max", Rule("ai.gen_surrender_q_max")),
    // the levels and the waves (§2.7, §2.5)
    ("ai.command.level_cols", Rule("ai.gen_level_cols")),
    ("ai.command.attacks", Rule("ai.gen_attacks")),
    ("ai.command.wave_exit_clear_m", Rule("ai.gen_wave_exit_clear_m")),
    ("ai.command.stuck_m", Rule("ai.gen_stuck_m")),
    // the structures (§4.1)
    ("ai.command.struct_take_m", Rule("ai.gen_struct_take_m")),
    ("ai.command.struct_guard_m", Rule("ai.gen_struct_guard_m")),
    ("ai.command.struct_take_s", Rule("ai.gen_struct_take_s")),
    ("ai.command.radio_cut_next_s", Rule("ai.gen_radio_cut_next_s")),
    ("ai.command.depot_wave_veh", Rule("ai.gen_depot_wave_veh")),
    // the base and the counterattack (§4, §2.7)
    ("ai.command.base_tier", Rule("ai.gen_base_tier")),
    ("ai.command.base_wave_delay_s", Rule("ai.gen_base_wave_delay_s")),
    ("ai.command.counter_bands", Rule("ai.gen_counter_bands")),
    ("ai.command.prison_move_s", Rule("ai.gen_prison_move_s")),
    ("ai.command.intercept_m", Rule("ai.cmd_intercept_m")),
    ("ai.command.intercept_scout_m", Rule("ai.cmd_intercept_scout_m")),
    ("ai.command.intercept_err_m", Rule("ai.cmd_intercept_err")),
    ("ai.command.bearing_err_deg", Rule("ai.cmd_bearing_err_deg")),
    ("ai.command.engage_k", Rule("ai.ai_engage_k")),
    ("ai.command.hunt_rumor_s", Rule("ai.ai_hunt_rumor_s")),
    ("ai.command.hunt_err_m", Rule("ai.ai_hunt_err")),
    ("ai.command.tgt_hull_k", Rule("ai.ai_tgt_hull_k")),
    ("ai.command.tgt_open_k", Rule("ai.ai_tgt_open_k")),
    ("ai.command.tgt_alone_k", Rule("ai.ai_tgt_alone_k")),
    ("ai.command.tgt_hull_roles", Rule("ai.ai_tgt_hull_roles")),
    // [infantry], [ai_view]: the four paces' speeds, how long a lost contact is drawn (P0).
    ("infantry.pace_k", Rule("ai.pace_k")),
    ("ai_view.ghost_s", Rule("ai.ghost_s")),
    ("ai_view.heard_s", Rule("ai.heard_s")),
    ("ai_view.notice_arc_deg", Rule("ai.notice_arc_deg")),
    ("ai_view.cone_full_k", Rule("ai.cone_full_k")),
    ("ai_view.cone_dim", Rule("ai.cone_dim")),
    // [map]: the geographies, the map shapes and the hollows (porting phase 9, src/world/geography.rs).
    ("map.wall_height_m", Rule("world.wall_height")),
    ("map.valley_width", Rule("world.valley_width")),
    ("map.basin_radius", Rule("world.basin_radius")),
    ("map.wall_warp_m", Rule("world.wall_warp")),
    ("map.wall_warp_scale_m", Rule("world.wall_warp_scale")),
    ("map.wall_radius_vary", Rule("world.wall_radius_vary")),
    ("map.wall_rim_min_m", Rule("world.wall_rim_min")),
    ("map.wall_rim_max_m", Rule("world.wall_rim_max")),
    ("map.wall_height_vary_m", Rule("world.wall_height_vary")),
    ("map.ridge_height_m", Rule("world.ridge_height")),
    ("map.ridge_flank_vary_m", Rule("world.ridge_flank_vary")),
    ("map.ridge_bend_m", Rule("world.ridge_bend")),
    ("map.plateau_height_m", Rule("world.plateau_height")),
    ("map.hills_k", Rule("world.hills_k")),
    ("map.pond_max", Rule("world.pond_max")),
    ("map.pond_max_cells", Rule("world.pond_max_cells")),
    ("map.pond_depth_m", Rule("world.pond_depth")),
    ("map.land_pond_depth_m", Rule("world.land_pond_depth")),
    ("map.drain_fill_max_m", Rule("world.drain_fill_max")),
    ("map.drain_breach_m", Rule("world.drain_breach")),
    ("map.place_cut_m", Rule("world.place_cut")),
    ("map.place_base_m", Rule("world.place_base")),
    ("map.place_end_r_m", Rule("world.place_end_r")),
    ("map.place_flat_k", Rule("world.place_flat_k")),
    ("map.city_flat_pad_m", Rule("world.city_flat_pad")),
    ("map.city_flat_wobble_m", Rule("world.city_flat_wobble")),
    ("map.city_flat_blend_m", Rule("world.city_flat_blend")),
    ("map.drain_notch_side", Rule("world.drain_notch_side")),
    ("map.drain_eps_m", Rule("world.drain_eps")),
    ("map.river_chance", Rule("world.river_chance")),
    // [map.hydro]: the streams (map redesign, phase 1, src/world/hydro.rs).
    ("map.hydro.stream_area_m2", Rule("world.stream_area")),
    ("map.hydro.streams_max", Rule("world.streams_max")),
    ("map.hydro.stream_min_m", Rule("world.stream_min")),
    ("map.hydro.stream_w_min_m", Rule("world.stream_w_min")),
    ("map.hydro.stream_w_max_m", Rule("world.stream_w_max")),
    ("map.hydro.stream_depth_min_m", Rule("world.stream_depth_min")),
    ("map.hydro.stream_depth_max_m", Rule("world.stream_depth_max")),
    ("map.hydro.stream_depth_vary", Rule("world.stream_depth_vary")),
    ("map.hydro.stream_bank_m", Rule("world.stream_bank")),
    ("map.hydro.stream_bank_slope", Rule("world.stream_bank_slope")),
    ("map.hydro.stream_site_clear_m", Rule("world.stream_site_clear")),
    ("map.hydro.stream_ford_len_m", Rule("world.stream_ford_len")),
    ("map.hydro.stream_ford_max_m", Rule("world.stream_ford_max")),
    ("map.hydro.stream_smooth", Rule("world.stream_smooth")),
    ("map.hydro.stream_meander_m", Rule("world.stream_meander")),
    ("map.hydro.stream_meander_len_m", Rule("world.stream_meander_len")),
    ("map.hydro.river_bend_m", Rule("world.river_bend")),
    ("map.hydro.river_bend_len_m", Rule("world.river_bend_len")),
    ("map.hydro.bank_run_m", Rule("world.bank_run")),
    ("map.hydro.bank_side", Rule("world.bank_side")),
    ("map.hydro.bank_side_vary", Rule("world.bank_side_vary")),
    ("map.hydro.river_half_m", Rule("world.river_half")),
    ("map.hydro.river_wide_m", Rule("world.river_wide")),
    ("map.hydro.river_depth_m", Rule("world.river_depth")),
    ("map.hydro.river_shore_m", Rule("world.river_shore")),
    ("map.hydro.river_floodplain_m", Rule("world.river_floodplain")),
    ("map.hydro.river_floodplain_h_m", Rule("world.river_floodplain_h")),
    ("map.hydro.river_freeboard_m", Rule("world.river_freeboard")),
    ("map.hydro.river_ford_depth_m", Rule("world.river_ford_depth")),
    ("map.hydro.canal_half_m", Rule("world.canal_half")),
    ("map.hydro.canal_depth_m", Rule("world.canal_depth")),
    ("map.hydro.canal_bank_h_m", Rule("world.canal_bank_h")),
    ("map.hydro.canal_wall_m", Rule("world.canal_wall")),
    ("map.hydro.canal_berm_m", Rule("world.canal_berm")),
    ("map.hydro.canal_branches", Rule("world.canal_branches")),
    ("map.hydro.canal_clear_m", Rule("world.canal_clear")),
    // [render]: the voxel faces' shading (visual parity V1, js/view.js buildChunkGeo).
    ("render.vox_jitter", Rule("camera.vox_jitter")),
    ("render.height_tint", Rule("camera.height_tint")),
    ("render.cliff_rim", Rule("camera.cliff_rim")),
    ("render.cliff_foot", Rule("camera.cliff_foot")),
    ("render.side_dark", Rule("camera.side_dark")),
    ("render.cliff_m", Rule("world.map_cliff")),
    // [ai.doctrine]: fix, flank, finish; the rabble pins and charges (A4).
    ("ai.doctrine.think_s", Rule("ai.ai_doctrine_s")),
    ("ai.doctrine.fix_wait_s", Rule("ai.ai_fix_wait_s")),
    ("ai.doctrine.charge_k", Rule("ai.ai_charge_k")),
    ("ai.doctrine.shaken", Rule("ai.ai_mor_shaken")),
    ("ai.doctrine.suppress_s", Rule("ai.ai_suppress_s")),
    ("ai.doctrine.area_r_m", Rule("tactics.supp_area_r")),
    ("ai.doctrine.blind_k", Rule("ai.ai_blind_k")),
    ("ai.doctrine.flank_tries", Rule("ai.ai_flank_tries")),
    ("ai.doctrine.flank_arc_deg", Rule("ai.ai_flank_arc")),
    ("ai.doctrine.flank_r_m", Rule("ai.ai_flank_r")),
    ("ai.doctrine.w_cov", Rule("ai.ai_flank_w_cov")),
    ("ai.doctrine.w_len", Rule("ai.ai_flank_w_len")),
    ("ai.doctrine.w_ang", Rule("ai.ai_flank_w_ang")),
    ("ai.doctrine.w_ally", Rule("ai.ai_flank_w_ally")),
    ("ai.doctrine.len_m", Rule("ai.ai_flank_len")),
    ("ai.doctrine.ally_m", Rule("ai.ai_flank_ally_r")),
    ("ai.doctrine.flank_min", Rule("ai.ai_flank_min")),
    ("ai.doctrine.flank_go_s", Rule("ai.ai_flank_go_s")),
    ("ai.doctrine.there_m", Rule("ai.ai_flank_there")),
    ("ai.doctrine.bound_m", Rule("ai.ai_bound")),
    ("ai.doctrine.wait_cells", Rule("ai.ai_wait_cells")),
    ("ai.doctrine.replan_m", Rule("ai.ai_replan_m")),
    ("ai.doctrine.replan_s", Rule("ai.ai_replan_s")),
    // [build]: the big maps' buildings, sites and scatter (porting phase 9c), with the JS's names.
    ("build.ruin_count", Rule("world.ruin_count")),
    ("build.rock_count", Rule("world.rock_count")),
    ("build.camp_count", Rule("world.camp_count")),
    ("build.patrol_count", Rule("world.patrol_count")),
    ("build.struct_ruin", Rule("world.struct_ruin")),
    ("build.lived_ruin", Rule("world.lived_ruin")),
    ("build.roof_holes", Rule("world.roof_holes")),
    ("build.win_frame", Rule("world.win_frame")),
    ("build.infill_loss", Rule("world.infill_loss")),
    ("build.rebar", Rule("world.rebar")),
    ("build.shell_bias", Rule("world.shell_bias")),
    ("build.shell_stray", Rule("world.shell_stray")),
    ("build.sag_chance", Rule("world.sag_chance")),
    ("build.struct_rubble", Rule("world.struct_rubble")),
    ("build.lived_board", Rule("world.lived_board")),
    ("build.core_floors", Rule("world.core_floors")),
    ("build.tower_max", Rule("world.tower_max")),
    ("build.city_tower", Rule("world.city_tower")),
    ("build.tower_floors_min", Rule("world.tower_floors_min")),
    ("build.tower_floors_max", Rule("world.tower_floors_max")),
    ("build.max_floors", Rule("world.max_floors")),
    ("build.cut_ruin", Rule("world.cut_ruin")),
    ("build.wtower_h", Rule("world.wtower_h")),
    ("build.pylon_h", Rule("world.pylon_h")),
    ("build.pylon_gap", Rule("world.pylon_gap")),
    ("build.industry_p", Rule("world.industry_p")),
    ("build.plot_margin", Rule("world.plot_margin")),
    ("build.village_lived", Rule("world.village_lived")),
    ("build.street_w", Rule("world.street_w")),
    ("build.asph_broken", Rule("world.asph_broken")),
    ("build.pave_broken", Rule("world.pave_broken")),
    ("build.city_rows", Rule("world.city_rows")),
    ("build.shop_share", Rule("world.shop_share")),
    ("build.dumpster_share", Rule("world.dumpster_share")),
    ("build.bell_h", Rule("world.bell_h")),
    ("build.map_cliff", Rule("world.map_cliff")),
    ("build.camp_high_k", Rule("world.camp_high_k")),
    // [tank_model]: the Blender model's scale (visual parity V3, js/assets.js makeAssetVehicle).
    ("tank_model.model_scale", Rule("world.model_veh_scale")),
    ("tank_model.turret_toss", Rule("world.veh_turret_toss")),
    // [soldier_model]: the soldiers' bodies by distance and their size (visual parity V3b, js/soldiers.js).
    ("soldier_model.lod1_m", Rule("world.soldier_lod1")),
    ("soldier_model.lod2_m", Rule("world.soldier_lod2")),
    ("soldier_model.man_scale", Rule("world.model_man_scale")),
    ("soldier_model.fig_scale", Rule("world.fig_scale")),
    ("soldier_model.twist_rate", Rule("world.soldier_twist_rate")),
    ("soldier_model.tilt_sign", Rule("world.soldier_tilt_sign")),
    ("soldier_model.tilt_lean", Rule("world.soldier_tilt_lean")),
    ("build.ramp_run", Rule("world.ramp_run")),
    ("build.ford_depth", Rule("world.ford_depth")),
    ("build.road_half_width", Rule("world.road_half_width")),
    ("build.road_w_main", Rule("world.road_w_main")),
    ("build.road_w_road", Rule("world.road_w_road")),
    ("build.road_w_track", Rule("world.road_w_track")),
    ("build.road_wear", Rule("world.road_wear")),
    ("build.road_turn_main", Rule("world.road_turn_main")),
    ("build.road_diag_main", Rule("world.road_diag_main")),
    ("build.road_slope_main_k", Rule("world.road_slope_main_k")),
    ("build.road_scarp", Rule("world.road_scarp")),
    ("build.road_wall_m", Rule("world.road_wall_m")),
    ("build.road_jog_m", Rule("world.road_jog_m")),
    ("build.road_arc_main", Rule("world.road_arc_main")),
    ("build.road_arc_road", Rule("world.road_arc_road")),
    ("build.road_arc_track", Rule("world.road_arc_track")),
    ("build.road_grade_main", Rule("world.road_grade_main")),
    ("build.road_grade_road", Rule("world.road_grade_road")),
    ("build.road_grade_track", Rule("world.road_grade_track")),
    ("build.road_grade_hard", Rule("world.road_grade_hard")),
    ("build.road_node", Rule("world.road_node")),
    ("build.road_turn_k", Rule("world.road_turn_k")),
    ("build.road_slope_k", Rule("world.road_slope_k")),
    ("build.road_earth_k", Rule("world.road_earth_k")),
    ("build.road_near", Rule("world.road_near")),
    ("build.road_near_k", Rule("world.road_near_k")),
    ("build.road_junction_water", Rule("world.road_junction_water")),
    ("build.road_pad_clear", Rule("world.road_pad_clear")),
    ("build.road_span_straight", Rule("world.road_span_straight")),
    ("build.road_span_bank", Rule("world.road_span_bank")),
    ("build.road_span_k", Rule("world.road_span_k")),
    ("build.road_ford_span_max", Rule("world.road_ford_span_max")),
    ("build.road_ford_wide", Rule("world.road_ford_wide")),
    ("build.road_double_gap", Rule("world.road_double_gap")),
    ("build.road_double_len", Rule("world.road_double_len")),
    ("build.road_double_k", Rule("world.road_double_k")),
    ("build.road_double_tries", Rule("world.road_double_tries")),
    ("build.road_feather_min", Rule("world.road_feather_min")),
    ("build.road_feather_max", Rule("world.road_feather_max")),
    ("build.bridges_max", Rule("world.bridges_max")),
    ("build.bridge_ford_min", Rule("world.bridge_ford_min")),
    ("build.bridge_ford_max", Rule("world.bridge_ford_max")),
    ("build.bridge_wood_len", Rule("world.bridge_wood_len")),
    ("build.bridge_steel_len", Rule("world.bridge_steel_len")),
    ("build.bridge_steel_max", Rule("world.bridge_steel_max")),
    ("build.bridge_mod_wood", Rule("world.bridge_mod_wood")),
    ("build.bridge_mod_conc", Rule("world.bridge_mod_conc")),
    ("build.bridge_mod_steel", Rule("world.bridge_mod_steel")),
    ("build.bridge_w_wood", Rule("world.bridge_w_wood")),
    ("build.bridge_w_conc", Rule("world.bridge_w_conc")),
    ("build.bridge_w_steel", Rule("world.bridge_w_steel")),
    ("build.bridge_edge", Rule("world.bridge_edge")),
    ("build.bridge_clear_wood", Rule("world.bridge_clear_wood")),
    ("build.bridge_clear_conc", Rule("world.bridge_clear_conc")),
    ("build.bridge_clear_steel", Rule("world.bridge_clear_steel")),
    ("build.bridge_truss_h", Rule("world.bridge_truss_h")),
    ("build.bridge_angle", Rule("world.bridge_angle")),
    ("build.bridge_high", Rule("world.bridge_high")),
    ("build.bridge_w_track_wood", Rule("world.bridge_w_track_wood")),
    ("build.bridge_w_main_conc", Rule("world.bridge_w_main_conc")),
    ("build.bridge_w_main_steel", Rule("world.bridge_w_main_steel")),
    ("build.bridge_tough_wood", Rule("world.bridge_tough_wood")),
    ("build.bridge_tough_conc", Rule("world.bridge_tough_conc")),
    ("build.bridge_tough_steel", Rule("world.bridge_tough_steel")),
    ("build.bridge_down", Rule("world.bridge_down")),
    ("build.bridge_mod_stone", Rule("world.bridge_mod_stone")),
    ("build.bridge_w_stone", Rule("world.bridge_w_stone")),
    ("build.bridge_clear_stone", Rule("world.bridge_clear_stone")),
    ("build.bridge_tough_stone", Rule("world.bridge_tough_stone")),
    ("build.bridge_w_foot", Rule("world.bridge_w_foot")),
    ("build.bridge_rubble", Rule("world.bridge_rubble")),
    ("build.lots_on", Rule("world.lots_on")),
    ("build.lot_m", Rule("world.lot_m")),
    ("build.lot_gap", Rule("world.lot_gap")),
    ("build.lot_zone_m", Rule("world.lot_zone_m")),
    ("build.lot_road_m", Rule("world.lot_road_m")),
    ("build.lot_bank_m", Rule("world.lot_bank_m")),
    ("build.lot_run_m", Rule("world.lot_run_m")),
    ("build.lot_cut_min_m", Rule("world.lot_cut_min_m")),
    ("build.found_cut_m", Rule("world.found_cut_m")),
    ("build.found_base_m", Rule("world.found_base_m")),
    ("build.forest_amount", Rule("world.forest_amount")),
    ("build.forest_density", Rule("world.forest_density")),
    ("build.tree_water_m", Rule("world.tree_water_m")),
    ("build.tree_water_k", Rule("world.tree_water_k")),
    ("build.tree_valley_m", Rule("world.tree_valley_m")),
    ("build.tree_valley_k", Rule("world.tree_valley_k")),
    ("build.tree_steep", Rule("world.tree_steep")),
    ("build.tree_wall_m", Rule("world.tree_wall_m")),
    ("build.tree_door_m", Rule("world.tree_door_m")),
    ("build.bush_ring", Rule("world.bush_ring")),
    ("build.bush_ring_m", Rule("world.bush_ring_m")),
    ("build.bush_patches", Rule("world.bush_patches")),
    ("build.bush_patch_density", Rule("world.bush_patch_density")),
    ("build.road_calm_m", Rule("world.road_calm_m")),
    ("build.ruin_fire_p", Rule("world.ruin_fire_p")),
    ("build.ruin_collapse_p", Rule("world.ruin_collapse_p")),
    ("build.ruin_neglect_p", Rule("world.ruin_neglect_p")),
    ("build.ruin_soot", Rule("world.ruin_soot")),
    ("build.road_calm_k", Rule("world.road_calm_k")),
    ("build.tree_scatter", Rule("world.tree_scatter")),
    ("build.trap_clusters", Rule("world.trap_clusters")),
    ("build.cover_clusters", Rule("world.cover_clusters")),
    ("build.pole_h", Rule("world.pole_h")),
    ("build.pole_gap", Rule("world.pole_gap")),
    // [fx]: the bloom, the tracers and the lights of blasts and fires (visual parity V4, js/post.js, js/view.js,
    // js/particles.js).
    ("fx.bloom", Rule("fire.fx_bloom")),
    ("fx.bloom_threshold", Rule("fire.fx_bloom_threshold")),
    ("fx.tracer_life", Rule("fire.fx_tracer_life")),
    ("fx.tracer_len", Rule("fire.fx_tracer_len")),
    ("fx.tracer_min_m", Rule("fire.fx_tracer_min_m")),
    ("fx.tracer_px", Rule("fire.fx_tracer_px")),
    ("fx.tracer_hdr", Rule("fire.fx_tracer_hdr")),
    ("fx.coax_speed", Rule("fire.fx_coax_speed")),
    ("fx.coax_fade_s", Rule("fire.fx_coax_fade_s")),
    ("fx.coax_len_m", Rule("fire.fx_coax_len_m")),
    ("fx.coax_px", Rule("fire.fx_coax_px")),
    ("fx.coax_ball", Rule("fire.fx_coax_ball")),
    ("fx.coax_spark_m", Rule("fire.fx_coax_spark_m")),
    ("fx.coax_spark_s", Rule("fire.fx_coax_spark_s")),
    ("fx.coax_bullets_s", Rule("fire.fx_coax_bullets_s")),
    ("fx.drop.after_s", Rule("effects.drop_after_s")),
    ("fx.drop.gravity_mps2", Rule("effects.drop_gravity_mps2")),
    ("fx.drop.hand_k", Rule("effects.drop_hand_k")),
    ("fx.drop.bounce_k", Rule("effects.drop_bounce_k")),
    ("fx.drop.bounce_max_m", Rule("effects.drop_bounce_max_m")),
    ("fx.drop.bounce_min_mps", Rule("effects.drop_bounce_min_mps")),
    ("fx.drop.slide_k", Rule("effects.drop_slide_k")),
    ("fx.drop.stop_mps2", Rule("effects.drop_stop_mps2")),
    ("fx.drop.turn_air", Rule("effects.drop_turn_air")),
    ("fx.drop.turn_ground", Rule("effects.drop_turn_ground")),
    ("fx.drop.settle_s", Rule("effects.drop_settle_s")),
    ("fx.drop.blast_mps", Rule("effects.drop_blast_mps")),
    ("fx.drop.blast_up_mps", Rule("effects.drop_blast_up_mps")),
    ("fx.drop.side_m", Rule("effects.drop_side_m")),
    ("fx.drop.side_max_mps", Rule("effects.drop_side_max_mps")),
    ("fx.drop.climb_m", Rule("effects.drop_climb_m")),
    ("fx.drop.yield_after_s", Rule("effects.drop_yield_after_s")),
    ("fx.drop.step_m", Rule("effects.drop_step_m")),
    ("fx.drop.sink_depth_m", Rule("effects.drop_sink_depth_m")),
    ("fx.drop.sink_s", Rule("effects.drop_sink_s")),
    ("fx.coax_jitter_m", Rule("fire.fx_coax_jitter_m")),
    ("fx.fire_light", Rule("fire.fire_light")),
    ("build.mud_patches", Rule("world.mud_patches")),
    ("build.grass_tufts", Rule("world.grass_tufts")),
    ("build.stone_density", Rule("world.stone_density")),
    ("build.lamp_share", Rule("world.lamp_share")),
    ("build.layout_ref_m", Rule("world.layout_ref_m")),
    ("build.building_tint", Rule("world.building_tint")),
    ("build.tint_plast", Rule("world.tint_plast")),
    ("build.tint_brick", Rule("world.tint_brick")),
    ("build.tint_conc", Rule("world.tint_conc")),
    ("build.tint_adobe", Rule("world.tint_adobe")),
    ("build.tint_bin", Rule("world.tint_bin")),
    // [fx]: how much an additive spark dims what is behind it.
    ("fx.fire_occlude", Rule("fire.fx_fire_occlude")),
    // [fx]: the bullets' puffs, the high explosive's dust ring, the rockets' trails (visual parity V4c, js/systems/combat.js).
    ("fx.bullet_puff", Rule("fire.fx_bullet_puff")),
    // [sound]: the master volume (js tune.volume).
    ("sound.volume", Rule("core.volume")),
    // [camera_shake]: the full shake (js tune.shake).
    ("camera_shake.shake_m", Rule("effects.shake")),
    ("fx.he_ring", Rule("fire.fx_he_ring")),
    ("fx.rocket_smoke", Rule("fire.fx_rocket_smoke")),
    ("fx.water", Rule("fire.fx_water")),
    // [render]: everything built is old, architecture rules A4/A7 (visual parity V5, js/structs.js structWeatherShader).
    ("render.struct_wear", Rule("world.struct_wear")),
    ("render.struct_rust", Rule("world.struct_rust")),
    ("render.struct_streak", Rule("world.struct_streak")),
    ("render.struct_grime", Rule("world.struct_grime")),
    ("render.struct_cellvar", Rule("world.struct_cellvar")),
    ("render.struct_peel", Rule("world.struct_peel")),
    ("render.struct_dull", Rule("world.struct_dull")),
    ("render.struct_soot", Rule("world.struct_soot")),
    // [water]: js/water.js, the shallow-water simulation (src/world/flood.rs).
    ("water.hz", Rule("world.water_hz")),
    ("water.damp", Rule("world.water_damp")),
    ("water.pin", Rule("world.water_pin")),
    // [combat]: our men weigh the raider a pinned squad called fire on nearer (js/systems/unitstep.js targetK).
    ("combat.callfire_k", Rule("tactics.callfire_k")),
    // [infantry]: a squad's gait and its rules of engagement (js/systems/squads.js POSTURES, entities.js:69).
    ("infantry.run_k", Rule("sight.run_speed")),
    ("infantry.stealth_k", Rule("sight.stealth_speed")),
    ("infantry.run_acc", Rule("sight.run_acc")),
    ("infantry.posture_memory_s", Rule("sight.posture_memory")),
    // [infantry]: the squads' orders (js/systems/squads.js orderRetreat, orderWatch, orderAmbush; sectors.js).
    ("infantry.retreat_k", Rule("tactics.retreat_speed")),
    ("infantry.watch_arc_deg", Rule("tactics.watch_arc")),
    ("infantry.watch_acc", Rule("tactics.watch_acc")),
    ("infantry.sector_close_m", Rule("tactics.sector_close")),
    ("infantry.ambush_trigger", Rule("soldiers.ambush_trigger")),
    // [pathing], [infantry]: a climber up a natural rock face (js world.js findPath `PF.climb`, unitstep.js climbStep).
    ("pathing.climb_max_m", Rule("soldiers.climb_max")),
    ("pathing.climb_cost", Rule("soldiers.climb_cost")),
    ("infantry.climb_rate", Rule("soldiers.climb_rate")),
    ("infantry.ambush_reveal_m", Rule("soldiers.ambush_reveal")),
    ("infantry.ambush_bonus", Rule("soldiers.ambush_bonus")),
    // [hud]: the minimap and the sector map on a big map (js/hud.js minimapImage, drawMinimap, drawSectorMap).
    ("hud.minimap_span_m", Rule("ui.minimap_span_m")),
    ("hud.minimap_rows", Rule("ui.minimap_rows")),
    ("hud.minimap_full_s", Rule("ui.minimap_full_s")),
    ("hud.sector_zoom_min_m", Rule("ui.sector_zoom_min_m")),
    ("hud.dead_card_s", Rule("ui.dead_card_s")),
    // [infantry.garrison]: buildings held and stormed (js/systems/garrison.js, squads.js, tactics.js).
    ("infantry.garrison.tick_s", Rule("squads.bld_tick")),
    ("infantry.garrison.look_m", Rule("squads.bld_look")),
    ("infantry.garrison.repos_s", Rule("squads.bld_repos")),
    ("infantry.garrison.leave", Rule("squads.bld_leave")),
    ("infantry.garrison.fire_leave", Rule("squads.bld_fire_leave")),
    ("infantry.garrison.fire_mor", Rule("squads.bld_fire_mor")),
    ("infantry.garrison.cqb_hit", Rule("squads.cqb_hit")),
    ("infantry.garrison.cqb_stun_k", Rule("squads.cqb_stun_k")),
    ("infantry.garrison.cqb_dmg", Rule("squads.cqb_dmg")),
    ("infantry.garrison.flashes", Rule("squads.squad_flashes")),
    ("infantry.garrison.flash_throw_m", Rule("squads.flash_throw")),
    ("infantry.garrison.flash_fuse_s", Rule("squads.flash_fuse")),
    ("infantry.garrison.flash_time_s", Rule("squads.flash_time")),
    ("infantry.garrison.flash_r_m", Rule("squads.flash_r")),
    ("infantry.garrison.flash_mor", Rule("squads.flash_mor")),
    ("infantry.garrison.nades", Rule("squads.squad_nades")),
    ("infantry.garrison.nade_dmg", Rule("squads.nade_dmg")),
    ("infantry.garrison.nade_blast_m", Rule("squads.nade_blast")),
    ("infantry.garrison.nade_bld", Rule("squads.nade_bld")),
    ("infantry.garrison.nade_wait_s", Rule("squads.nade_wait")),
    ("infantry.garrison.storm_s", Rule("squads.storm_time")),
    ("infantry.garrison.cap", Rule("squads.garrison_cap")),
    ("infantry.garrison.ruin", Rule("squads.garrison_ruin")),
    ("infantry.garrison.hurt", Rule("squads.garrison_hurt")),
    ("infantry.garrison.acc", Rule("jobs.bld_acc")),
    ("infantry.garrison.cover", Rule("jobs.bld_cover")),
    ("infantry.garrison.taken", Rule("jobs.bld_taken")),
    ("infantry.garrison.foe_give_s", Rule("jobs.foe_bld_give")),
    ("infantry.garrison.foe_range_m", Rule("tactics.foe_bld_range")),
    ("infantry.garrison.h_off", Rule("tactics.h_off")),
    ("infantry.garrison.h_steep", Rule("tactics.h_steep")),
    ("infantry.garrison.walk_max_s", Rule("tactics.order_walk_max")),
    ("infantry.garrison.rocket_clear_end", Rule("tactics.rocket_clear_end")),
    ("infantry.garrison.rocket_window", Rule("tactics.rocket_window")),
    ("infantry.garrison.facade_out_m", Rule("tactics.bld_facade_out")),
    ("infantry.garrison.ai_level", Rule("tactics.ai_bld_level")),
    ("infantry.garrison.ai_range_m", Rule("tactics.ai_bld_range")),
    ("infantry.garrison.ai_sense_s", Rule("tactics.ai_sense_cd")),
    // [infantry]: a squad that cannot hold falls back on the tank by itself (js tactics.js squadSense).
    ("infantry.retreat_alive", Rule("tactics.ai_retreat_alive")),
    ("infantry.retreat_odds", Rule("tactics.ai_retreat_odds")),
    ("infantry.garrison.hpref.sniper", Rule("tactics.hpref_sniper")),
    ("infantry.garrison.hpref.at", Rule("tactics.hpref_at")),
    ("infantry.garrison.hpref.mg", Rule("tactics.hpref_mg")),
    ("infantry.garrison.hpref.rifle", Rule("tactics.hpref_rifle")),
    ("infantry.garrison.hpref.medic", Rule("tactics.hpref_medic")),
    ("infantry.garrison.hpref.eng", Rule("tactics.hpref_eng")),
    // [infantry.form]: formations, the march as one body, Seguimi's posts (js/systems/formation.js).
    ("infantry.form.gap_m", Rule("tactics.form_gap")),
    ("infantry.form.sq_gap_m", Rule("tactics.form_sq_gap")),
    ("infantry.form.lead_m", Rule("tactics.form_lead")),
    ("infantry.form.radio_k", Rule("tactics.form_radio_k")),
    ("infantry.form.catch_m", Rule("tactics.form_catch_d")),
    ("infantry.form.catch_k", Rule("tactics.form_catch_speed")),
    ("infantry.form.join_m", Rule("tactics.form_join")),
    ("infantry.form.lead_k", Rule("tactics.form_lead_speed")),
    ("infantry.form.wait_lag_m", Rule("tactics.form_wait_lag")),
    ("infantry.form.wait_k", Rule("tactics.form_wait_speed")),
    ("infantry.form.body", Rule("tactics.squad_body")),
    ("infantry.form.file_gap_m", Rule("tactics.body_file_gap")),
    ("infantry.form.body_step_m", Rule("tactics.body_step_h")),
    ("infantry.form.posts", Rule("tactics.escort_posts")),
    ("infantry.form.escort_off_m", Rule("tactics.escort_off")),
    ("infantry.form.escort_gap_m", Rule("tactics.escort_gap")),
    ("infantry.form.escort_stack_m", Rule("tactics.escort_stack")),
    ("infantry.form.escort_cover_m", Rule("tactics.escort_cover_r")),
    ("infantry.form.escort_settle_s", Rule("tactics.escort_settle")),
];

/// The value a [`Src`] names, if `data/` has it.
pub fn resolve(c: &Content, src: Src) -> Option<Value> {
    let rule = |p: &str| p.split_once('.').and_then(|(area, key)| c.rule(area, key)).cloned();
    match src {
        Rule(p) => rule(p),
        Entry(p) => {
            let mut it = p.splitn(3, '.');
            let (kind, id, field) = (it.next()?, it.next()?, it.next()?);
            c.entry(kind, id)?.fields.get(field).cloned()
        }
        Rules(ps) => ps.iter().map(|p| rule(p)).collect::<Option<Vec<_>>>().map(Value::Array),
    }
}

/// Puts `v` at the dotted `path` of `t`, making the tables on the way; false when something is already there.
fn put(t: &mut Table, path: &str, v: Value) -> bool {
    let mut parts: Vec<&str> = path.split('.').collect();
    let last = parts.pop().unwrap_or_default();
    let mut at = t;
    for p in parts {
        let next = at.entry(p).or_insert_with(|| Value::Table(Table::new()));
        let Value::Table(n) = next else { return false };
        at = n;
    }
    if at.contains_key(last) {
        return false;
    }
    at.insert(last.to_owned(), v);
    true
}

/// The config's table with every moved value filled from `data/` ([`LINKS`]), and `[[role]]` and `[[shell]]` built
/// from the entries `[content]` names. An error for each value `data/` lacks and each value set in both places.
pub fn fill(cfg: &mut Table, c: &Content) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    for &(path, src) in LINKS {
        let what = match src {
            Rule(p) => format!("rules.{p}"),
            Entry(p) => p.to_owned(),
            Rules(ps) => ps.join(", "),
        };
        match resolve(c, src) {
            None => errors.push(format!("manca {what} in data/ (serve a {path})")),
            Some(v) => {
                if !put(cfg, path, v) {
                    errors.push(format!("{path} è sia in config/game.toml sia in data/ ({what}): tienilo in un posto solo"));
                }
            }
        }
    }
    let list = |cfg: &Table, key: &str| -> Vec<String> {
        cfg.get("content")
            .and_then(|t| t.get(key))
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default()
    };
    let speed = cfg.get("infantry").and_then(|t| t.get("speed")).and_then(num).unwrap_or(0.0);
    match roles(c, &list(cfg, "roles"), speed) {
        Ok(v) => {
            if !put(cfg, "role", Value::Array(v)) {
                errors.push("[[role]] è sia in config/game.toml sia in data/: tienilo in un posto solo".to_owned());
            }
        }
        Err(mut e) => errors.append(&mut e),
    }
    match shells(c, &list(cfg, "shells")) {
        Ok(v) => {
            if !put(cfg, "shell", Value::Array(v)) {
                errors.push("[[shell]] è sia in config/game.toml sia in data/: tienilo in un posto solo".to_owned());
            }
        }
        Err(mut e) => errors.append(&mut e),
    }
    for kind in ["biome", "layout", "maptype"] {
        if !put(cfg, &format!("map.{kind}"), Value::Array(entries(c, kind))) {
            errors.push(format!("[[map.{kind}]] è sia in config/game.toml sia in data/: tienilo in un posto solo"));
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

/// Every entry of `kind`, by id, as a table of its own fields and its `id` (the common fields left out): the
/// biomes and the zone layouts of `[map]` (porting phase 9).
pub fn entries(c: &Content, kind: &str) -> Vec<Value> {
    c.of_kind(kind)
        .map(|(id, e)| {
            let mut t: Table = e.fields.iter().filter(|(k, _)| !super::data::COMMON.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
            t.insert("id".into(), Value::String(id.clone()));
            Value::Table(t)
        })
        .collect()
}

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Float(f) => Some(*f),
        Value::Integer(i) => Some(*i as f64),
        _ => None,
    }
}

/// `[[role]]` from the units `ids`: the unit's name (locale `unit.<id>.name`), pace (`speed_mps` over the infantry's
/// `speed`) and colour, its weapon's range, damage, interval and accuracy.
pub fn roles(c: &Content, ids: &[String], infantry_speed: f64) -> Result<Vec<Value>, Vec<String>> {
    let mut out = Vec::new();
    let mut errors = Vec::new();
    for id in ids {
        let Some(u) = c.entry("unit", id) else {
            errors.push(format!("[content] roles: manca [unit.{id}] in data/"));
            continue;
        };
        let Some(w) = u.text("weapon").and_then(|w| c.entry("weapon", w)) else {
            errors.push(format!("{} [unit.{id}]: senza un'arma che esista", u.file));
            continue;
        };
        let mut need = |e: &super::data::Entry, kind: &str, field: &str| {
            e.num(field).unwrap_or_else(|| {
                errors.push(format!("{} [{kind}] {field}: manca, serve al ruolo {id}", e.file));
                0.0
            })
        };
        let speed_mps = need(u, &format!("unit.{id}"), "speed_mps");
        let color = need(u, &format!("unit.{id}"), "color");
        let wk = format!("weapon.{}", u.text("weapon").unwrap_or_default());
        // a weapon that is no rifle's or machine gun's has no accuracy: the Horde's trades fire it (crate::horde::trades)
        let special = w.text("kind").is_some_and(|k| k != "bullet");
        let (range_m, damage, rate_s) = (need(w, &wk, "range_m"), w.num("damage").unwrap_or(0.0), need(w, &wk, "interval_s"));
        let (damage, acc) = if special { (damage, w.num("accuracy").unwrap_or(0.0)) } else { (need(w, &wk, "damage"), need(w, &wk, "accuracy")) };
        let traits: Vec<&str> = u.fields.get("traits").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|t| t.as_str()).collect()).unwrap_or_default();
        let own_moves = u.num("close_m").is_some() || traits.iter().any(|t| crate::horde::trades::OWN_MOVES.contains(t));
        let name = c.text(&format!("unit.{id}.name")).unwrap_or(id).to_owned();
        let mut t = Table::new();
        t.insert("id".into(), Value::String(id.clone()));
        t.insert("name".into(), Value::String(name));
        t.insert("speed_k".into(), Value::Float(if infantry_speed > 0.0 { speed_mps / infantry_speed } else { 1.0 }));
        t.insert("range_m".into(), Value::Float(range_m));
        t.insert("damage".into(), Value::Float(damage));
        t.insert("rate_s".into(), Value::Float(rate_s));
        t.insert("acc".into(), Value::Float(acc));
        t.insert("near_m".into(), Value::Float(w.num("near_m").unwrap_or(0.0)));
        t.insert("color".into(), Value::Integer(color as i64));
        t.insert("special".into(), Value::Boolean(special));
        t.insert("own_moves".into(), Value::Boolean(own_moves));
        // a trade that scales natural rock faces (js entities.js `climber`: the raiders' sniper)
        t.insert("climb".into(), Value::Boolean(traits.contains(&"climb")));
        // a raider's integrity over the Horde's rifleman's; one of ours, his health over our rifleman's (the powered
        // armour's 150%, design/ratti-nuove-unita.md §2)
        let rifle_hp = |of: &str| c.entry("unit", of).and_then(|r| r.num("hp")).unwrap_or(0.0);
        let hp_k = match (u.text("team"), u.num("hp")) {
            (Some("horde"), Some(hp)) if rifle_hp("r_rifle") > 0.0 => hp / rifle_hp("r_rifle"),
            (Some("ours"), Some(hp)) if rifle_hp("rifle") > 0.0 => hp / rifle_hp("rifle"),
            _ => 1.0,
        };
        t.insert("hp_k".into(), Value::Float(hp_k));
        // a heavy small arm (design/ratti-nuove-unita.md §2): the armour its rounds go through, their calibre, their
        // harm on hulls, what they eat of a wall, no cover against them; the optical camouflage of whom carries none
        t.insert("pen_mm".into(), Value::Float(w.num("pen_mm").filter(|_| !special).unwrap_or(0.0)));
        t.insert("cal_mm".into(), Value::Float(w.num("calibre_mm").filter(|_| !special).unwrap_or(0.0)));
        t.insert("hull_k".into(), Value::Float(w.num("hull_k").unwrap_or(1.0)));
        t.insert("dig_m".into(), Value::Float(w.num("blast_m").filter(|_| !special).unwrap_or(0.0)));
        t.insert("cover_free".into(), Value::Boolean(w.fields.get("cover_free").and_then(Value::as_bool).unwrap_or(false)));
        t.insert("cloak_k".into(), Value::Float(u.num("cloak_seen_k").unwrap_or(1.0)));
        t.insert("cloak_s".into(), Value::Float(u.num("cloak_shown_s").unwrap_or(0.0)));
        // a super specialist's trades, whose powers he has (design/ratti-nuove-unita.md §2)
        if let Some(j) = u.fields.get("joins") {
            t.insert("joins".into(), j.clone());
        }
        // his size: seats aboard, the buildings he goes into, the cover that hides him (the powered armour)
        t.insert("seats".into(), Value::Integer(u.num("seats").unwrap_or(1.0).max(1.0) as i64));
        t.insert("house_min_m".into(), Value::Float(u.num("house_min_m").unwrap_or(0.0)));
        t.insert("cover_min_m".into(), Value::Float(u.num("cover_min_m").unwrap_or(0.0)));
        // the core of a band's plan (js bandai.js bandBaseKind: a sniper's perch, a weapon lobbed; bandManKind: a
        // rocket, a beast, a charge, a flame); the machine gun goes to the base by `ai.sup_mg_roles`
        let kind = w.text("kind").unwrap_or_default();
        let core = if traits.contains(&"perch") || kind == "mortar" {
            "base"
        } else if traits.iter().any(|t| ["rocket", "beast", "charge"].contains(t)) || kind == "flame" {
            "manoeuvre"
        } else {
            "either"
        };
        t.insert("core".into(), Value::String(core.into()));
        out.push(Value::Table(t));
    }
    if errors.is_empty() { Ok(out) } else { Err(errors) }
}

/// `[[shell]]` from the rounds `ids`, in that order: the label and the name (locale `round.<id>.short`, `.name`), its charge
/// and fragments (`fill`, `frag`: what it digs and whom it reaches, production/piano-armi.md C2), whether it pierces, its share of the rack and, for one that
/// sets fires, how far its flames reach (`rules.fire.fire_<id>_r`).
pub fn shells(c: &Content, ids: &[String]) -> Result<Vec<Value>, Vec<String>> {
    let mut out = Vec::new();
    let mut errors = Vec::new();
    for id in ids {
        let Some(r) = c.entry("round", id) else {
            errors.push(format!("[content] shells: manca [round.{id}] in data/"));
            continue;
        };
        let pierce = r.fields.get("pierce").and_then(Value::as_bool);
        let share = r.num("rack_share");
        if pierce.is_none() || share.is_none() {
            errors.push(format!("{} [round.{id}]: servono pierce e rack_share", r.file));
            continue;
        }
        let mut t = Table::new();
        t.insert("id".into(), Value::String(id.clone()));
        t.insert("short".into(), Value::String(c.text(&format!("round.{id}.short")).map_or_else(|| id.to_uppercase(), str::to_owned)));
        t.insert("name".into(), Value::String(c.text(&format!("round.{id}.name")).unwrap_or(id).to_owned()));
        t.insert("pierce".into(), Value::Boolean(pierce.unwrap_or(false)));
        t.insert("rack_share".into(), Value::Float(share.unwrap_or(0.0)));
        if let Some(f) = c.rule("fire", &format!("fire_{id}_r")).and_then(num) {
            t.insert("fire_k".into(), Value::Float(f));
        }
        // the COLPI sheet's multipliers (production/piano-armi.md step C)
        if let Some(d) = r.text("damage_type") {
            t.insert("dtype".into(), Value::String(d.to_owned()));
        }
        if let Some(o) = r.fields.get("only").and_then(Value::as_bool) {
            t.insert("only".into(), Value::Boolean(o));
        }
        if let Some(f) = r.text("fuze") {
            t.insert("fuze".into(), Value::String(f.to_owned()));
        }
        for k in ["damage_k", "pen_k", "inf_k", "pen_drop_k", "fill", "frag"] {
            if let Some(v) = r.num(k) {
                t.insert(k.into(), Value::Float(v));
            }
        }
        out.push(Value::Table(t));
    }
    if errors.is_empty() { Ok(out) } else { Err(errors) }
}
