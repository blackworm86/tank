//! The Horde's perception (design/enemy-ai.md, step A1, §4-§5): the states of a band, what its men see and hear, the
//! contacts it knows and how sure it is of them, how long it remembers a foe it lost, how far it follows one. The
//! rules here are pure; `combat.rs` runs them for each band.
//!
//! - **Sight** (§4.2): `sight_m` whatever the rifle's range, each man in the cone of his band's state (design/
//!   percezione-informazione.md §2.1: [`Look`], [`fov`], [`gaze`]), anyone within `touch_m` all round.
//! - **The sighting counter** (design/percezione-informazione.md §3): what a man sees fills his band's counter on that
//!   foe at [`notice_rate`] (by distance, pace, cover, what the foe is, the band's alert, the storm), the band keeping
//!   its fastest eye; [`notice_step`] fills and empties it. At `notice_sus` the band is suspicious, at 100 it has seen.
//! - **Hearing**: the gun, the coax and a fast engine carry `hear_*_m`; what is heard is a point off by up to
//!   `hear_*_err_m` — a suspicion, never a contact.
//! - **Memory**: an engaged band that has seen no foe for `lose_s` searches the last point it knew for `search_s`,
//!   then the whole band goes back to its post. A suspicion with nothing more fades after `suspect_s`.
//! - **Leashes** (§4.4): one table, how far a band follows a foe from its post.

use bevy::math::Vec2;
use serde::Deserialize;

use super::infantry::Pace;

/// How far a band follows a foe from its post, metres, by post (`[ai.leash_m]`; design §4.2, one table).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LeashCfg {
    /// A camp's band.
    pub camp: f32,
    /// A fort's.
    pub fort: f32,
    /// An ambush's.
    pub ambush: f32,
    /// A patrol's, from its route.
    pub patrol: f32,
    /// A camp's or a patrol's band engaged with a foe follows it this many times farther (C3: the raiders push on
    /// past their anchor when they have a target).
    pub hunt_k: f32,
}

/// The Horde's perception, `[ai]` in config/game.toml (design/enemy-ai.md §4.2, §11).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AiCfg {
    /// How far a raider sees, metres, not cut by his weapon's range.
    pub sight_m: f32,
    /// The gun is heard this far, metres, at a point off by up to `hear_gun_err_m`.
    pub hear_gun_m: f32,
    /// See `hear_gun_m`.
    pub hear_gun_err_m: f32,
    /// The coax, likewise.
    pub hear_mg_m: f32,
    /// See `hear_mg_m`.
    pub hear_mg_err_m: f32,
    /// The engine of a tank driving faster than the infantry's pace, likewise.
    pub hear_engine_m: f32,
    /// See `hear_engine_m`.
    pub hear_engine_err_m: f32,
    /// The tank's dust on dry ground (design/deserto.md D3), likewise: farther than its engine.
    pub hear_dust_m: f32,
    /// See `hear_dust_m`.
    pub hear_dust_err_m: f32,
    /// An engaged band that has seen nobody for `lose_s` searches for `search_s`, then goes back.
    pub lose_s: f32,
    /// See `lose_s`.
    pub search_s: f32,
    /// An engaged band whose men have neither fired nor been fired on for this long searches too, as if it had lost
    /// its foe: two lines that see each other's heads over cover and cannot hit a body would stand there for ever
    /// (production/piano-ia-bilanciamento.md, «IA»: no band engaged and idle for more than 20 s).
    pub idle_s: f32,
    /// A suspicion with nothing more fades after this long.
    pub suspect_s: f32,
    /// How many men a suspicious band sends to look.
    pub scouts: usize,
    /// Two contacts closer than their errors plus this are one on the board, metres.
    pub board_merge_m: f32,
    /// A band of at least `core_min` men moves as two cores, a fire base and a manoeuvre (§5.2, A2); fewer, as one.
    pub core_min: usize,
    /// The spacing of a core's wedge, metres: each row `slot_m` behind the one before and `slot_m` wider each side.
    pub slot_m: f32,
    /// Raiders thinking in one step at most (§10, A7: the men in turn, 3-4 Hz); the others think a step later.
    pub thinks: usize,
    /// A core's head waits while one of his men is more than this behind his slot, metres: the band arrives together.
    pub compact_m: f32,
    /// After its leader dies a band holds where it is for `lead_wait_s[0]` seconds at quality 1 down to
    /// `lead_wait_s[1]` at quality 5, then another takes command (§5.2, as the JS).
    pub lead_wait_s: [f32; 2],
    /// The leashes.
    pub leash_m: LeashCfg,
    /// An ambush band not yet fighting holds its fire until a foe is this close, then all fire (js unitstep.js,
    /// iteration 151, `foe_ambush_kill`), metres.
    pub ambush_kill_m: f32,
    /// The suppression meter (A3, §7).
    pub sup: SupCfg,
    /// Morale, a man's and a band's (A3, §8).
    pub morale: MoraleCfg,
    /// The doctrine: fix, flank, finish; the rabble pins and charges (A4, §6).
    pub doctrine: DoctrineCfg,
    /// What is seen, heard, noticed and reported (design/percezione-informazione.md §2, §3, §6, §9; P0: read, not yet used).
    pub perception: PerceptionCfg,
    /// The Horde's commander (design/percezione-informazione.md §8, §9; P0: read, not yet used).
    pub command: CommandCfg,
}

/// The cones, hearing, the sighting counter and the reports, `[ai.perception]` (design/percezione-informazione.md §9).
/// Lists run in the order the design's tables give: the four paces (run, walk, slow, crawl), the six targets (man,
/// scout, sniper still, sniper moving, vehicle, tank), the three alerts (calm, suspicious, engaged).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PerceptionCfg {
    /// The cone of a band marching, at rest, suspicious or searching, fighting, retreating, in ambush, degrees (§2.1).
    pub fov_march: f32,
    /// See `fov_march`.
    pub fov_rest: f32,
    /// See `fov_march`.
    pub fov_search: f32,
    /// See `fov_march`.
    pub fov_fight: f32,
    /// See `fov_march`.
    pub fov_retreat: f32,
    /// See `fov_march`.
    pub fov_ambush: f32,
    /// A band at rest turns its cone all round in this many seconds.
    pub scan_rest_s: f32,
    /// A searching band's head swings this many seconds ...
    pub scan_search_s: f32,
    /// ... by this many degrees each side.
    pub scan_search_deg: f32,
    /// Anyone this close is seen whatever the cone, metres.
    pub touch_m: f32,
    /// A raider still in a veil is seen only within this share of the range (soldier, tank, vehicle) ... (§2.3)
    pub hide_see_k: f32,
    /// ... and by a scout within this share.
    pub hide_see_scout_k: f32,
    /// A veil hides only from this many seconds of keeping still.
    pub hide_still_s: f32,
    /// One of our men is at rest when his squad has not fired nor been hit for this many seconds; else he fights (§2.1).
    pub fight_s: f32,
    /// A rifle shot is heard this far, at a point off by up to `hear_rifle_err_m`, metres (§2.4).
    pub hear_rifle_m: f32,
    /// See `hear_rifle_m`.
    pub hear_rifle_err_m: f32,
    /// A squad's steps are heard this far by pace, metres.
    pub hear_steps_m: [f32; 4],
    /// See `hear_steps_m`: the point is off by up to this.
    pub hear_steps_err_m: f32,
    /// A voice, metres.
    pub hear_voice_m: f32,
    /// The sighting counter (§3.2): seconds to fill at the base rate ...
    pub notice_base_s: f32,
    /// ... the rate rises this much (×) as the foe comes close ...
    pub notice_near_k: f32,
    /// ... never under this rate (per second) ...
    pub notice_min_rate: f32,
    /// ... emptying at this rate when unseen ...
    pub notice_decay: f32,
    /// ... after being held for this many seconds.
    pub notice_hold_s: f32,
    /// A man's look keeps filling the counter this many seconds after he last looked (§3.1: his next look is due
    /// within it).
    pub notice_fresh_s: f32,
    /// At this counter value the band is suspicious ...
    pub notice_sus: f32,
    /// ... at a point off by up to this, metres.
    pub notice_sus_err_m: f32,
    /// The counter's rate × by the foe's pace (run, walk, slow, crawl).
    pub notice_pace_k: [f32; 4],
    /// × by how still he is, by pace.
    pub notice_still_k: [f32; 4],
    /// × by his cover: open, light, heavy, inside a veil (the lowest counts).
    pub notice_cover_k: [f32; 4],
    /// × by what he is (man, scout, sniper still, sniper moving, vehicle, tank).
    pub notice_target_k: [f32; 6],
    /// × by the band's alert (calm, suspicious, engaged).
    pub notice_alert_k: [f32; 3],
    /// × in a sandstorm.
    pub notice_storm_k: f32,
    /// A report reaches the commander after this many seconds, off by up to `report_err_m` metres (§6).
    pub report_s: f32,
    /// See `report_s`.
    pub report_err_m: f32,
    /// A report on the board is good this long, seconds (the old `ai_report_s`).
    pub report_keep_s: f32,
    /// A road's end within this of the map's edge is where a wave of hunters comes in, metres (§6.3 F1).
    pub wave_edge_m: f32,
    /// A wave never comes in this close to our tank or one of our men, metres (production/piano-ia-bilanciamento.md,
    /// «IA»): another road end, else the edge point farthest from them.
    pub wave_clear_m: f32,
    /// A wave with no report walks up the road by points this far apart, metres (§6.3 F1).
    pub hunt_step_m: f32,
    /// A bomber homes on a hull he does not see only within his band's contact error plus this, metres (§6.3 F5).
    pub bomber_told_m: f32,
    /// A runner's report is off by up to this, metres ...
    pub runner_err_m: f32,
    /// ... and a runner stopped by fire waits this many seconds.
    pub runner_pin_s: f32,
    /// An order takes this many seconds to arrive.
    pub order_s: f32,
    /// A man hit by a foe nobody in the band sees: they guess where from by this much, metres (§6.3).
    pub hit_err_m: f32,
    /// A sniper's shot gives a direction off by up to this, degrees.
    pub sniper_dir_err_deg: f32,
    /// A sniper is quiet beyond this, metres: his shot shows him no farther (§5).
    pub sniper_quiet_m: f32,
    /// A band one of our scouts watches this many seconds without a break shows its card (§5, P8).
    pub scout_watch_s: f32,
    /// A raider sniper sees this far, metres (§2.2; was `ai_sniper_sight`).
    pub sniper_sight_m: f32,
    /// A raider vehicle's crew sees this far, metres.
    pub veh_sight_m: f32,
    /// At most this many metres more from above.
    pub high_max_m: f32,
}

/// The Horde's commander, `[ai.command]` (design/percezione-informazione.md §8, §9). The five-value lists are by level.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CommandCfg {
    /// The share of bands with a radio (§8.5), by level 1 to 5.
    pub radio_share: [f32; 5],
    /// The commander thinks every this many seconds.
    pub think_s: [f32; 5],
    /// How many orders it gives together.
    pub orders: [u32; 5],
    /// The share kept in reserve.
    pub reserve: [f32; 5],
    /// A radio roll call every this many seconds; 0 for none.
    pub checkin_s: [f32; 5],
    /// A band falls back after losing this share (§8.4).
    pub fallback_loss: f32,
    /// A band breaks contact at this distance, metres.
    pub break_m: f32,
    /// A band is calm after this many seconds.
    pub calm_s: f32,
    /// The flank is tried after this many seconds.
    pub flank_after_s: f32,
    /// The ambushes laid at the deployment, by level (P10).
    pub ambushes: [u32; 5],
    /// A narrow or a checkpoint is barred at the deployment from this worth up (it lies on the road).
    pub road_worth: f32,
    /// A place's worth falls off this fast away from the road from the start to the exit, metres.
    pub value_m: f32,
    /// Two reports this far apart give the player's way (rule 3), metres.
    pub trail_m: f32,
    /// A flank goes this far to the side of the contact, metres.
    pub flank_m: f32,
    /// The share of the places nearest the exit that make the second line.
    pub second_line_share: f32,
    /// A cell of the main road under this much water or more is a ford, metres.
    pub ford_m: f32,
    /// Buildings this near one another make a village, metres, `town_min` of them.
    pub town_r_m: f32,
    /// See `town_r_m`.
    pub town_min: u32,
    /// A height stands `rise_m` over the ring `rise_ring_m` round it, metres; `rises_max` of them, the highest first.
    pub rise_m: f32,
    /// See `rise_m`.
    pub rise_ring_m: f32,
    /// See `rise_m`.
    pub rises_max: u32,
    /// The tank intercepts a radio message within this, metres, a scout's squad within `intercept_scout_m` (§8.6).
    pub intercept_m: f32,
    /// See `intercept_m`.
    pub intercept_scout_m: f32,
    /// An intercepted place is off by up to this, metres.
    pub intercept_err_m: f32,
    /// A bearing is off by up to this, degrees.
    pub bearing_err_deg: f32,
    /// A band opens fire within this share of its weapon's range (was `ai_engage_k`).
    pub engage_k: f32,
    /// A hunt with no report gets a rumour of the tank every this many seconds (was `ai_hunt_rumor_s`).
    pub hunt_rumor_s: f32,
    /// See `hunt_rumor_s`: off by up to this, metres.
    pub hunt_err_m: f32,
    /// A band's rifle picks a hull it cannot hurt this × later (was `ai_tgt_hull_k`).
    pub tgt_hull_k: f32,
    /// And a man moving in the open this × sooner.
    pub tgt_open_k: f32,
    /// And a squad out of the tank's radio range this × sooner (design/enemy-ai.md §4.3, the target alone; P9).
    pub tgt_alone_k: f32,
    /// The trades that can beat a hull: a band with none of them takes the tank `tgt_hull_k` later (P9).
    pub tgt_hull_roles: Vec<String>,
    /// The men of a band, at most (design/ia-generale.md §2.1: small bands, each with its specialist).
    pub band_max: u32,
    /// The rocket men of an anti-tank band, and of one in a wave of hunters.
    pub at_per_band: u32,
    /// See `at_per_band`.
    pub at_per_wave_band: u32,
    /// Two bands at rest stand this far apart or more, metres: never two on one spot.
    pub rest_gap_m: f32,
    /// The villages and blocks marked on a stage, those worth most first.
    pub town_max: u32,
    /// The bands of engineers on a stage, by the commander's level: the whole part, and one more with the rest as
    /// its chance.
    pub eng_bands: [f32; 5],
    /// The men of a band of engineers.
    pub eng_men: u32,
    /// An engineer lays a mine in this many seconds, kneeling by it (design/ia-generale.md §2.9).
    pub eng_mine_s: f32,
    /// The mines each engineer carries.
    pub eng_mines_carried: u32,
    /// The mines the engineers lay on a stage, at most.
    pub eng_mines_max: u32,
    /// A mine is never laid within this many metres of one of ours known.
    pub eng_mine_clear_m: f32,
    /// An engineer sets his barrier (two hedgehogs across the road) in this many seconds; one each.
    pub eng_barrier_s: f32,
    /// In alarm and battle the engineers' work goes this far up the main road from the player's latest report, toward the exit, metres.
    pub eng_ahead_m: f32,
    /// The engineer works this near his spot, metres.
    pub eng_work_m: f32,
    /// His band come, the engineer steps out of its line onto the spot from this near, metres.
    pub eng_step_m: f32,
    /// Two works of the engineers stand this far apart or more, metres.
    pub eng_gap_m: f32,
    /// A spot of the main road this near a narrow (a bridge, a ford) is on it, metres.
    pub eng_choke_m: f32,
    /// The engineers take a narrow for their work if it lies no more than this past their spot on the road, metres.
    pub eng_choke_reach_m: f32,
    /// Seconds for the engineers' nest of sandbags at their post.
    pub eng_nest_s: f32,
    /// From this level of the general the engineers set a charge on the cover where ours stand.
    pub eng_breach_level: u8,
    /// Seconds to set that charge, the engineer within `eng_work_m` of its spot.
    pub eng_breach_s: f32,
    /// Seconds from that charge set to its blast.
    pub eng_breach_fuse_s: f32,
    /// One of ours in cover this near a report of ours is where the charge goes, metres.
    pub eng_breach_near_m: f32,
    /// The charge goes this far short of that man, on the engineer's side, metres.
    pub eng_breach_off_m: f32,
    /// Ours within this of a charge set hear its fuse: the radio warns, metres.
    pub eng_fuse_hear_m: f32,
    /// «Scappano da soli» (design/ia-generale.md §2.9): this long after the charge on our cover is set, ours near it
    /// run from it, seconds.
    pub eng_flee_after_s: f32,
    /// ... to a spot this far past the reach of its blast on men, metres.
    pub eng_flee_margin_m: f32,
    /// ... a spot in cover up to this much farther is taken over one in the open before the enemy, metres.
    pub eng_flee_cover_m: f32,
    /// ... a spot in the open is before the enemy with one of theirs this near it, metres.
    pub eng_flee_foe_m: f32,
    /// A barrier goes only where the tank cannot pass beside its hedgehogs: no gap as wide as its hull and this, metres
    /// (§2.9, provisional).
    pub eng_barrier_margin_m: f32,
    /// Seconds to wire the bridge of the player's way, in a crisis.
    pub eng_bridge_s: f32,
    /// The wired bridge blows when ours are reported this near it (never with the tank on it), metres.
    pub eng_bridge_blow_m: f32,
    /// The bridge charge's explosive, kg: a crater as a shell's of this mass at its deck's middle.
    pub eng_bridge_kg: f32,
    /// A band at ease half of whose men have stood this long on a waypoint of its round walks on without the men who
    /// have not come, seconds.
    pub round_wait_s: f32,
    /// A report on the board counts in the general's picture for this long, seconds (design/ia-generale.md §2.2).
    pub known_s: f32,
    /// The men each of our squads reported counts for.
    pub squad_men: u32,
    /// The men the tank reported counts for (§2.3: against it the rockets count, not the number).
    pub tank_men: u32,
    /// The commitment's cap, raiders in a fight for each of our men known: its least and its most (§2.3).
    pub commit_min: f32,
    /// See `commit_min`.
    pub commit_top: f32,
    /// What the cap rises by for each level past the first.
    pub commit_level: f32,
    /// What the cap rises by for each point of the Horde's pressure (§3.2).
    pub commit_press: f32,
    /// What the cap rises by when the fight is within `commit_defend_m` metres of an objective of the Horde.
    pub commit_defend: f32,
    /// See `commit_defend`.
    pub commit_defend_m: f32,
    /// What the cap rises by for each attack repulsed on this stage.
    pub commit_repulse: f32,
    /// Never more raiders than this in one fight, whatever the cap.
    pub commit_men_max: u32,
    /// A band engaged within this of a contact, or sent to a point within it, is in that fight, metres.
    pub fight_m: f32,
    /// A band is sent round a contact only with this many men alive or more (§2.4).
    pub flank_min: u32,
    /// The bands of a group, at the most (§2.1).
    pub group_max: u32,
    /// At the deployment a band of a preferred role is taken for a place if it stands at most this much farther than another, for each step of preference, metres.
    pub role_walk_m: f32,
    /// With this many bands free at the deployment or more, one at least stays in reserve, from level 1 (§2.6).
    pub reserve_from: u32,
    /// A mortar band supports on a point a report gave between these distances from it, metres, for `support_s` seconds (the task *Appoggia*, §2.1).
    pub support_min_m: f32,
    /// See `support_min_m`.
    pub support_max_m: f32,
    /// See `support_min_m`.
    pub support_s: f32,
    /// An attack is repulsed when its group has lost this share of the men it was sent with (design/ia-generale.md §2.4).
    pub break_loss: f32,
    /// After an attack repulsed the general sends nobody to the same fight for this long, seconds: the player's breath.
    pub lull_s: f32,
    /// A band regrouped at a structure is not sent out again before this long, seconds.
    pub rally_s: f32,
    /// A band falls back first on a structure with none of ours known within this, metres.
    pub rally_clear_m: f32,
    /// A band sent to a point and arrived, finding nobody, looks about for this long, then goes back to its task, seconds (§2.4).
    pub search_s: f32,
    /// A band sent to a point has arrived within this of it, metres.
    pub arrive_m: f32,
    /// In a fight one band at a time charges, once the target is suppressed or this long after the fight began,
    /// seconds (§2.4).
    pub assault_s: f32,
    /// The bands of a fight that do not charge fix from this share of their weapon's range.
    pub fix_range_k: f32,
    /// A group that has fixed this long with nothing changed gets a new order, seconds.
    pub stall_s: f32,
    /// A routed band surrenders when one of ours stays within this of it, metres (2.5).
    pub surrender_near_m: f32,
    /// ... for this long, seconds.
    pub surrender_near_s: f32,
    /// A band that has surrendered is taken by one of our men or the tank within this of it, metres.
    pub surrender_take_m: f32,
    /// ... for this long, seconds.
    pub surrender_take_s: f32,
    /// Ignored for this long, a band that has surrendered runs off the map, seconds.
    pub surrender_wait_s: f32,
    /// ... unless one of ours is within this of it, metres.
    pub surrender_watch_m: f32,
    /// Bands of a quality above this never surrender.
    pub surrender_q_max: u8,
    /// The commander's level by the campaign's column, 0 to 7 (design/ia-generale.md §2.7).
    pub level_cols: [u8; 8],
    /// The fights the commander attacks at once, by level.
    pub attacks: [u32; 5],
    /// A wave that leaves the map avoids a way out with one of ours within this of it, metres (§2.5).
    pub wave_exit_clear_m: f32,
    /// A band sent to a fight that has not moved this far in `search_s`, unengaged, is called back, metres (§2.4).
    pub stuck_m: f32,
    /// A depot or the radio post is taken by one of our men afoot within this of it, metres (§4.1)...
    pub struct_take_m: f32,
    /// ... with no defender of it left within this, metres...
    pub struct_guard_m: f32,
    /// ... for this long, seconds.
    pub struct_take_s: f32,
    /// The radio post destroyed: the next stage's waves come this much later, seconds (Q6).
    pub radio_cut_next_s: f32,
    /// A depot blown up: every later wave of the stage has this many vehicles fewer (§4).
    pub depot_wave_veh: u32,
    /// The Horde's base is manned as a camp of this tier at least: three bands (§4).
    pub base_tier: u8,
    /// The base fallen: the stage's next wave comes this much later, seconds (§4).
    pub base_wave_delay_s: f32,
    /// From level 4, bands sent back for a structure taken or fallen, once a structure (§2.7).
    pub counter_bands: u32,
    /// The alarm on for this long with a defender by the cage: the prisoners are taken away, seconds (§4).
    pub prison_move_s: f32,
}

/// The doctrine, `[ai.doctrine]` (design/enemy-ai.md §6 and §7.2, A4; js/systems/bandai.js and js/tactics.js @d96207a).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DoctrineCfg {
    /// Seconds between two thoughts of an engaged band (its plan, its men's parts).
    pub think_s: f32,
    /// The manoeuvre leaves when the target is suppressed, or after this many seconds of fixing.
    pub fix_wait_s: f32,
    /// The rabble charges when the target is suppressed, or after `fix_wait_s` × this.
    pub charge_k: f32,
    /// A band whose morale is under this only pins: no flanking.
    pub shaken: f32,
    /// The fire base fires blind on the last known point at most this many seconds of a plan ...
    pub suppress_s: f32,
    /// ... its rounds scattered over a square this wide × 1.2, keeping down whoever is within it, metres.
    pub area_r_m: f32,
    /// A blind round every weapon's interval × this, from the first value to the second.
    pub blind_k: [f32; 2],
    /// Flank points tried each side ...
    pub flank_tries: u32,
    /// ... on this arc off the line from the target to the fire base, degrees ...
    pub flank_arc_deg: [f32; 2],
    /// ... at the manoeuvre's fighting distance (its weapon's range × `[enemy] band_k`) kept within these metres.
    pub flank_r_m: [f32; 2],
    /// A flank point's score: its cover (0-2, halved) × `w_cov`, less the walk (per `len_m` metres) × `w_len`, plus the
    /// angle off the target's front (per half turn) × `w_ang`, less `w_ally` if another band flanks within `ally_m`.
    pub w_cov: f32,
    /// See `w_cov`.
    pub w_len: f32,
    /// See `w_cov`.
    pub w_ang: f32,
    /// See `w_cov`.
    pub w_ally: f32,
    /// See `w_cov`.
    pub len_m: f32,
    /// See `w_cov`.
    pub ally_m: f32,
    /// No point scores this: no flanking, the band only pins.
    pub flank_min: f32,
    /// The manoeuvre walks at most this many seconds; then it fires from where it is.
    pub flank_go_s: f32,
    /// A man within this many metres of the flank point is there.
    pub there_m: f32,
    /// A man flanking or charging moves at most this far at a time, cover to cover, metres.
    pub bound_m: f32,
    /// A waiting man takes cover within this many cells of where he is.
    pub wait_cells: i32,
    /// The target moved this far from where the plan began, and the plan is this old: a new plan.
    pub replan_m: f32,
    /// See `replan_m`.
    pub replan_s: f32,
}

/// A man's part in his band's fight (§6.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// He holds at his band's distance and fires: the fire base, or anyone without a plan.
    Pin,
    /// The manoeuvre, waiting in cover while the fire base fixes.
    Wait,
    /// The manoeuvre on its way to the flank point, cover to cover.
    Flank,
    /// The rabble's charge on the last known point.
    Charge,
}

/// The phase of a trained band's plan (§6.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The fire base fixes; the manoeuvre waits.
    Fix,
    /// The manoeuvre walks to the flank point.
    Flank,
    /// The manoeuvre fires from the side; the fire base holds.
    Finish,
}

/// The leader's flank point (§6.3): where, its score, and whether it is on the target's left as the fire base sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlankPoint {
    /// Where, metres.
    pub at: Vec2,
    /// Its score.
    pub score: f32,
    /// On the left of the line from the fire base to the target.
    pub left: bool,
}

/// A flank point's score (§6.3; bandai.js bandFlankPoint): `cover` 0-2, `walk_m` from the manoeuvre, `off_front` the
/// angle off the target's front in radians, `ally` another band's flank point near it.
///
/// ```
/// # use rustline::{config::GameConfig, systems::ai::flank_score};
/// # let cfg = GameConfig::load(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml").as_path()).unwrap();
/// let d = &cfg.ai.doctrine;
/// assert!(flank_score(d, 2, 20.0, 1.6, false) > flank_score(d, 0, 20.0, 1.6, false), "cover counts");
/// assert!(flank_score(d, 2, 20.0, 1.6, true) < flank_score(d, 2, 20.0, 1.6, false), "another band's flank costs");
/// ```
pub fn flank_score(d: &DoctrineCfg, cover: u8, walk_m: f32, off_front: f32, ally: bool) -> f32 {
    d.w_cov * f32::from(cover) / 2.0 - d.w_len * walk_m / d.len_m.max(1e-3) + d.w_ang * off_front.abs() / std::f32::consts::PI
        - if ally { d.w_ally } else { 0.0 }
}

/// The bearings a leader tries for his flank point, radians off `front` (the bearing from the target to the fire
/// base): `flank_tries` a side, spread over `flank_arc_deg`, left side first; with whether each is on the left.
pub fn flank_bearings(d: &DoctrineCfg, front: f32) -> Vec<(f32, bool)> {
    let n = d.flank_tries.max(1);
    let mut out = Vec::new();
    for side in [1.0f32, -1.0] {
        for k in 0..n {
            let deg = d.flank_arc_deg[0] + (d.flank_arc_deg[1] - d.flank_arc_deg[0]) * k as f32 / (n - 1).max(1) as f32;
            out.push((front + side * deg.to_radians(), side > 0.0));
        }
    }
    out
}

/// The suppression meter, `[ai.sup]` (design/enemy-ai.md §7.1; config.js `sup_*`, the same for both sides, D4).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SupCfg {
    /// A round passing within this of a man, or hitting him, adds to his meter, metres.
    pub near_m: f32,
    /// What a rifle round adds, and a machine-gun round (the roles in `mg_roles`, and the coax).
    pub rifle: f32,
    /// See `rifle`.
    pub mg: f32,
    /// The roles whose rounds count as a machine gun's.
    pub mg_roles: Vec<String>,
    /// A shell adds this times how near (1 at its burst, 0 at `cannon_r_k` times its blast radius).
    pub cannon: f32,
    /// See `cannon`.
    pub cannon_r_k: f32,
    /// Heavy cover keeps this share of what a round adds, light cover this one.
    pub heavy_k: f32,
    /// See `heavy_k`.
    pub light_k: f32,
    /// The meter falls `recover` points a second once `recover_after_s` have passed without a round.
    pub recover: f32,
    /// See `recover`.
    pub recover_after_s: f32,
    /// At `suppressed` a man aims `aim_k` as well and walks `pace_k` as fast, and seeks cover; at `pinned` he is down,
    /// still (crawling at `crawl_k` if in the open), fires only within `pin_fire_m` and loses `pin_morale` a second.
    pub suppressed: f32,
    /// See `suppressed`.
    pub pinned: f32,
    /// See `suppressed`.
    pub aim_k: f32,
    /// See `suppressed`.
    pub pace_k: f32,
    /// See `suppressed`.
    pub crawl_k: f32,
    /// See `suppressed`.
    pub pin_fire_m: f32,
    /// See `suppressed`.
    pub pin_morale: f32,
}

/// Morale, `[ai.morale]` (design/enemy-ai.md §8; config.js `mor_*` and `ai_mor_*`).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MoraleCfg {
    /// A raider's morale by his band's quality, 1 to 5; the player's men's.
    pub start: [f32; 5],
    /// See `start`.
    pub ours: f32,
    /// Lost for a wound, times the share of health it took.
    pub hit: f32,
    /// Lost when a comrade falls within `near_r_m`; gained when a foe does.
    pub death: f32,
    /// See `death`.
    pub kill: f32,
    /// See `death`.
    pub near_r_m: f32,
    /// Lost by a band's men when its leader falls, times `lead_k` of its quality (1 to 5).
    pub lead: f32,
    /// See `lead`.
    pub lead_k: [f32; 5],
    /// After `calm_s` without a loss, regained `regen` a second (times `cover_k` in cover).
    pub calm_s: f32,
    /// See `calm_s`.
    pub regen: f32,
    /// See `calm_s`.
    pub cover_k: f32,
    /// The medic's Stimolanti (his level 2): for `stims_s` his squad's men have no suppression; then each loses
    /// `stims_after` morale; he gives them again after `stims_cd_s` (design/soldati.md §5).
    pub stims_s: f32,
    /// See `stims_s`.
    pub stims_after: f32,
    /// See `stims_s`.
    pub stims_cd_s: f32,
    /// The medic's Sangue freddo (his level 3): his squad regains morale `cold_regen_k` times as fast and loses only
    /// `cold_loss_k` of what it would.
    pub cold_regen_k: f32,
    /// See `cold_regen_k`.
    pub cold_loss_k: f32,
    /// Under `shaken` a man aims `shaken_aim` as well.
    pub shaken: f32,
    /// See `shaken`.
    pub shaken_aim: f32,
    /// A band's morale (its living men, the leader counting twice): under `band_retreat` it falls back to its rally
    /// point, under `band_rout` it runs and does not fire; it regroups there after `regroup_s` without a round.
    pub band_retreat: f32,
    /// See `band_retreat`.
    pub band_rout: f32,
    /// See `band_retreat`.
    pub regroup_s: f32,
    /// A band in rout within `chain_r_m` takes `chain` from a band near it, at most every `chain_cd_s` a band.
    pub chain_r_m: f32,
    /// See `chain_r_m`.
    pub chain: f32,
    /// See `chain_r_m`.
    pub chain_cd_s: f32,
}

/// How suppressed a man is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SupLevel {
    /// Under `suppressed`.
    Normal,
    /// From `suppressed`.
    Suppressed,
    /// From `pinned`.
    Pinned,
}

impl SupCfg {
    /// The level of a meter at `s`.
    pub fn level(&self, s: f32) -> SupLevel {
        if s >= self.pinned {
            SupLevel::Pinned
        } else if s >= self.suppressed {
            SupLevel::Suppressed
        } else {
            SupLevel::Normal
        }
    }

    /// What `base` adds to a man behind `cover` (0 none, 1 light, 2 heavy).
    pub fn gain(&self, base: f32, cover: u8) -> f32 {
        base * match cover {
            2 => self.heavy_k,
            1 => self.light_k,
            _ => 1.0,
        }
    }

    /// The meter after `dt` seconds, `quiet_s` of them since the last round.
    pub fn recover(&self, s: f32, quiet_s: f32, dt: f32) -> f32 {
        if quiet_s > self.recover_after_s { (s - self.recover * dt).max(0.0) } else { s }
    }
}

/// A band's morale: the mean of its living men's, the leader's counting twice (`None` when all are dead).
pub fn band_morale(men: impl Iterator<Item = (f32, bool)>) -> Option<f32> {
    let (sum, w) = men.fold((0.0, 0.0), |(s, w), (m, lead)| {
        let k = if lead { 2.0 } else { 1.0 };
        (s + m * k, w + k)
    });
    (w > 0.0).then(|| sum / w)
}

/// What a band is doing (§4.1). The symbol over its leader says which.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandState {
    /// At its post or on its round, looking at its sector. No symbol.
    Calm,
    /// It heard or glimpsed something: it stops, takes cover and sends `scouts` to look. A yellow `?`.
    Suspicious,
    /// It has a real contact and fights. A red `!`.
    Engaged,
    /// It lost the contact: it goes to the last point it knew, for `search_s`. A red `?`.
    Searching,
    /// It falls back. A white arrow.
    Retreating,
}

/// Where a band belongs, which sets its leash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Post {
    /// A camp.
    Camp,
    /// A fort.
    Fort,
    /// An ambush.
    Ambush,
    /// A patrol: its leash runs from its route.
    Patrol,
    /// A hunt or a reinforcement: no leash.
    Free,
}

impl Post {
    /// The leash in metres, `None` for none.
    pub fn leash(self, cfg: &AiCfg) -> Option<f32> {
        match self {
            Self::Camp => Some(cfg.leash_m.camp),
            Self::Fort => Some(cfg.leash_m.fort),
            Self::Ambush => Some(cfg.leash_m.ambush),
            Self::Patrol => Some(cfg.leash_m.patrol),
            Self::Free => None,
        }
    }
}

/// How a band came to know of a foe (design/percezione-informazione.md §6.3, P6): nothing a band knows comes from
/// nowhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// One of its men saw him: its counter reached 100 (or 35, a glimpse with its error).
    Seen,
    /// It heard him: a gun, a shot, an engine, steps, with the noise's error.
    Heard,
    /// One of its men was hit by a foe it never saw: the direction, give or take `hit_err_m`.
    Hit,
    /// A sniper's shot hit one of its men or was heard (§5, P8): only a direction, off by up to `sniper_dir_err_deg`,
    /// never where he is; the point is set `sniper_quiet_m` along it, its error as long.
    Bearing,
    /// Another of the Horde told it: a crew that saw him, a comrade's cry.
    Shout,
    /// It was sent there: the Horde's orders, a staged scene of a proof run.
    Order,
}

/// How a report reaches the Horde's board (design/percezione-informazione.md §6.2, P7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Via {
    /// The band's own radio man: `report_s` of speaking, off by `report_err_m`.
    Radio,
    /// A runner of a band without one, handed to a radio: `report_s` more, off by `runner_err_m`.
    Runner,
}

/// A report on its way to the board (§6.2): what it tells, which band's radio sends it, when it arrives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Report {
    /// The band whose radio man speaks it.
    pub band: usize,
    /// The band that saw or heard: itself, or the one whose runner brought it.
    pub from: usize,
    /// What it tells, as the band knew it.
    pub contact: Contact,
    /// Fight seconds when it is through; pushed on while the radio man cannot speak.
    pub due_t: f32,
    /// See [`Via`].
    pub via: Via,
    /// How far off it reaches the board, metres.
    pub err_m: f32,
    /// It is about the tank (the band's counter on the tank full where it saw it): the board's `hulls` get it too
    /// (P10, the commander's rule 2).
    pub hull: bool,
}

/// A runner's errand (§6.2): one man of a band without a radio, out of its doctrine till he hands his report to a
/// radio.
#[derive(Clone, Debug, PartialEq)]
pub struct Errand {
    /// The man, his index in his band's squad (its last, never its leader).
    pub man: usize,
    /// The band whose radio man he runs to.
    pub to: usize,
    /// What he tells, as his band knew it last.
    pub contact: Contact,
    /// How long he has been pinned on his way, seconds: past `runner_pin_s` the report is lost.
    pub pinned_s: f32,
    /// What he tells is about the tank (see [`Report::hull`]).
    pub hull: bool,
}

/// Something a band knows about a foe: where (give or take `err_m`), since when, whether it was seen, and how it came to
/// know.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    /// Where, metres.
    pub at: Vec2,
    /// How far off it may be, metres (0 for a foe seen).
    pub err_m: f32,
    /// Game seconds when it was last known.
    pub t: f32,
    /// Seen, not only heard or glimpsed.
    pub seen: bool,
    /// How the band came to know it.
    pub why: Why,
}

/// What made a noise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoiseKind {
    /// The tank's gun.
    Gun,
    /// The coax.
    Mg,
    /// The tank's engine, driving faster than the infantry's pace.
    Engine,
    /// The dust the tank throws up racing on dry ground (design/deserto.md D3): seen from afar, like a noise.
    Dust,
    /// A squad of ours on the move, by its pace (design/percezione-informazione.md §2.4, §4.1).
    Steps(Pace),
    /// A rifle shot of ours (§2.4).
    Rifle,
    /// A shot of our sniper (§5, P8): heard as a rifle, but only its direction.
    Sniper,
}

impl NoiseKind {
    /// Its place among the kinds a band tells apart: the five of the tank, the rifle, the four steps by pace.
    pub fn slot(self) -> usize {
        match self {
            NoiseKind::Gun => 0,
            NoiseKind::Mg => 1,
            NoiseKind::Engine => 2,
            NoiseKind::Dust => 3,
            NoiseKind::Rifle | NoiseKind::Sniper => 4,
            NoiseKind::Steps(p) => 5 + p.index(),
        }
    }

    /// How many kinds a band tells apart ([`NoiseKind::slot`]).
    pub const SLOTS: usize = 9;
}

/// The point a man at `from` guesses for a shot he only has the direction of (a sniper's, design/percezione-
/// informazione.md §5, P8): the way to `to` turned by `turn` radians, `guess_m` along it.
///
/// ```
/// use bevy::math::Vec2;
/// use rustline::systems::ai::bearing_point;
/// let p = bearing_point(Vec2::ZERO, Vec2::new(0.0, 50.0), 0.0, 30.0);
/// assert!((p - Vec2::new(0.0, 30.0)).length() < 1e-4, "straight along it, 30 m");
/// let q = bearing_point(Vec2::ZERO, Vec2::new(0.0, 50.0), 20f32.to_radians(), 30.0);
/// assert!((Vec2::Y.angle_to(q).abs().to_degrees() - 20.0).abs() < 1e-3, "turned by 20 degrees");
/// ```
pub fn bearing_point(from: Vec2, to: Vec2, turn: f32, guess_m: f32) -> Vec2 {
    let d = (to - from).normalize_or(Vec2::Y);
    from + Vec2::from_angle(turn).rotate(d) * guess_m
}

/// A noise, where it was made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise {
    /// Where, metres.
    pub at: Vec2,
    /// What.
    pub kind: NoiseKind,
}

impl AiCfg {
    /// How far a noise carries and how far off its point is heard, metres.
    pub fn hearing(&self, kind: NoiseKind) -> (f32, f32) {
        match kind {
            NoiseKind::Gun => (self.hear_gun_m, self.hear_gun_err_m),
            NoiseKind::Mg => (self.hear_mg_m, self.hear_mg_err_m),
            NoiseKind::Engine => (self.hear_engine_m, self.hear_engine_err_m),
            NoiseKind::Dust => (self.hear_dust_m, self.hear_dust_err_m),
            NoiseKind::Rifle => (self.perception.hear_rifle_m, self.perception.hear_rifle_err_m),
            NoiseKind::Sniper => (self.perception.hear_rifle_m, self.perception.sniper_quiet_m),
            NoiseKind::Steps(p) => (self.perception.hear_steps_m[p.index()], self.perception.hear_steps_err_m),
        }
    }
}

/// How a man looks about (design/percezione-informazione.md §2.1): the state of his band, or of himself for our men,
/// sets the width of his cone and where it points ([`fov`], [`gaze`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// On the move with no contact: 120 degrees along his way.
    March,
    /// Still, at rest or at his post, no contact: 120 degrees that turn all round in `scan_rest_s`.
    Rest,
    /// Suspicious or searching: 180 degrees, the head swinging ±`scan_search_deg` toward the point suspected.
    Search,
    /// Fighting: 180 degrees toward the band's contact, or his target.
    Fight,
    /// Falling back: 120 degrees along his way.
    Retreat,
    /// Waiting in ambush: 180 degrees toward the chokepoint it watches (his heading, set to `AmbushPost::face`).
    Ambush,
}

/// The look of a raider of a band in `state` at `post`, `moving` or not (§2.1).
///
/// ```
/// use rustline::systems::ai::{BandState, Look, Post, look_of};
/// assert_eq!(look_of(BandState::Calm, Post::Patrol, true), Look::March);
/// assert_eq!(look_of(BandState::Calm, Post::Camp, false), Look::Rest);
/// assert_eq!(look_of(BandState::Calm, Post::Ambush, false), Look::Ambush);
/// assert_eq!(look_of(BandState::Engaged, Post::Ambush, false), Look::Fight);
/// ```
pub fn look_of(state: BandState, post: Post, moving: bool) -> Look {
    match state {
        BandState::Calm if post == Post::Ambush => Look::Ambush,
        BandState::Calm if moving => Look::March,
        BandState::Calm => Look::Rest,
        BandState::Suspicious | BandState::Searching => Look::Search,
        BandState::Engaged => Look::Fight,
        BandState::Retreating => Look::Retreat,
    }
}

/// The width of a man's cone for `look`, radians (`[ai.perception] fov_*`).
pub fn fov(cfg: &AiCfg, look: Look) -> f32 {
    let p = &cfg.perception;
    match look {
        Look::March => p.fov_march,
        Look::Rest => p.fov_rest,
        Look::Search => p.fov_search,
        Look::Fight => p.fov_fight,
        Look::Retreat => p.fov_retreat,
        Look::Ambush => p.fov_ambush,
    }
    .to_radians()
}

/// Where a man's cone points, radians (0 is +z, as `Soldier::heading`): along `heading` marching, falling back and in
/// ambush; toward `toward` (an offset from him) fighting, or `heading` with nothing to look at; searching, swinging
/// ±`scan_search_deg` about `toward` every `scan_search_s`; at rest a full turn every `scan_rest_s`. `t` is the
/// fight's clock and `phase` the man's share of a turn (his index over his squad's men), so two men at rest never look
/// the same way.
pub fn gaze(cfg: &AiCfg, look: Look, heading: f32, toward: Option<Vec2>, t: f32, phase: f32) -> f32 {
    let p = &cfg.perception;
    let at = toward.filter(|v| v.length_squared() > 1e-6).map_or(heading, |v| v.x.atan2(v.y));
    let tau = std::f32::consts::TAU;
    match look {
        Look::March | Look::Retreat | Look::Ambush => heading,
        Look::Fight => at,
        Look::Search => at + p.scan_search_deg.to_radians() * (tau * (t / p.scan_search_s.max(1e-3) + phase)).sin(),
        Look::Rest => heading + tau * (t / p.scan_rest_s.max(1e-3) + phase).fract(),
    }
}

/// Whether a man whose cone is `look`'s and points at `gaze` (radians, 0 is +z) has a foe `off` metres away within his
/// sight: within `sight_m`, and inside his cone or within `touch_m` (§2.1). The line of sight is the caller's.
///
/// ```
/// use bevy::math::Vec2;
/// use rustline::systems::ai::{Look, in_view};
/// let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
/// let cfg = rustline::config::GameConfig::load(&path).unwrap().ai; // sight 32 m, touch 4 m
/// assert!(in_view(&cfg, Look::March, 0.0, Vec2::new(0.0, 32.0)));
/// assert!(!in_view(&cfg, Look::March, 0.0, Vec2::new(0.0, 33.0)), "beyond the sight");
/// assert!(!in_view(&cfg, Look::March, 0.0, Vec2::new(0.0, -10.0)), "behind him");
/// assert!(in_view(&cfg, Look::March, 0.0, Vec2::new(0.0, -3.0)), "within touch");
/// assert!(in_view(&cfg, Look::Fight, std::f32::consts::PI, Vec2::new(0.0, -10.0)), "fighting toward his back");
/// ```
pub fn in_view(cfg: &AiCfg, look: Look, gaze: f32, off: Vec2) -> bool {
    let d = off.length();
    if d > cfg.sight_m {
        return false;
    }
    if d <= cfg.perception.touch_m || d < 1e-3 {
        return true;
    }
    let ahead = Vec2::new(gaze.sin(), gaze.cos());
    off.dot(ahead) / d >= (fov(cfg, look) * 0.5).cos() - 1e-6
}

/// What a foe is, to the eye that notices him (design/percezione-informazione.md §3.2, `k_bersaglio`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetKind {
    /// A man of ours.
    Man,
    /// A scout.
    Scout,
    /// A sniper: a quarter of a man still, three quarters on the move.
    Sniper,
    /// A vehicle of ours.
    Vehicle,
    /// The tank.
    Tank,
}

/// How fast a raider's look fills his band's counter on a foe in view, points a second (design/percezione-
/// informazione.md §3.2): `d` metres off within his sight `reach`; the foe's `pace` (a vehicle's: the run beyond the
/// infantry's pace, the walk up to it), `moving` or still; his `cover` (0 open, 1 light, 2 heavy, as
/// [`crate::systems::pathing::NavGrid::cover_at`]) or `veiled` inside a bush, the lower counting; what he is; the
/// band's `alert` (a retreating band as a suspicious one); a sandstorm. Under `notice_min_rate`, 0: too little to make
/// him out. Beyond `reach`, 0.
///
/// ```
/// use rustline::systems::{ai::{BandState, TargetKind, notice_rate}, infantry::Pace};
/// let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
/// let p = rustline::config::GameConfig::load(&path).unwrap().ai.perception;
/// // a man walking in the open at the edge of a 32 m sight fills it in notice_base_s (6 s)
/// let r = notice_rate(&p, 32.0, 32.0, Pace::Walk, true, 0, false, TargetKind::Man, BandState::Calm, false);
/// assert!((100.0 / r - p.notice_base_s).abs() < 1e-3);
/// // crawling in a hedge there, never
/// assert_eq!(notice_rate(&p, 32.0, 32.0, Pace::Crawl, true, 0, true, TargetKind::Man, BandState::Calm, false), 0.0);
/// ```
#[allow(clippy::too_many_arguments)]
pub fn notice_rate(p: &PerceptionCfg, d: f32, reach: f32, pace: Pace, moving: bool, cover: u8, veiled: bool, target: TargetKind, alert: BandState, storm: bool) -> f32 {
    if d > reach || reach <= 0.0 {
        return 0.0;
    }
    let k_dist = 1.0 + (p.notice_near_k - 1.0) * (1.0 - d / reach).clamp(0.0, 1.0);
    let k_pace = if moving { p.notice_pace_k[pace.index()] } else { p.notice_still_k[pace.index()] };
    let k_cover = p.notice_cover_k[usize::from(cover.min(2))].min(if veiled { p.notice_cover_k[3] } else { 1.0 });
    let k_target = p.notice_target_k[match target {
        TargetKind::Man => 0,
        TargetKind::Scout => 1,
        TargetKind::Sniper if !moving => 2,
        TargetKind::Sniper => 3,
        TargetKind::Vehicle => 4,
        TargetKind::Tank => 5,
    }];
    let k_alert = p.notice_alert_k[match alert {
        BandState::Calm => 0,
        BandState::Suspicious | BandState::Searching | BandState::Retreating => 1,
        BandState::Engaged => 2,
    }];
    let k_light = if storm { p.notice_storm_k } else { 1.0 };
    let r = 100.0 / p.notice_base_s.max(1e-3) * k_dist * k_pace * k_cover * k_target * k_alert * k_light;
    if r < p.notice_min_rate { 0.0 } else { r }
}

/// The counter `m` after `dt` seconds (design/percezione-informazione.md §3.1): filled at `rate` while someone looks
/// (a fresh rate), held for `notice_hold_s` after the last look (`unseen_s` ago), then emptied at `notice_decay`;
/// within 0 and 100.
pub fn notice_step(p: &PerceptionCfg, m: f32, rate: Option<f32>, unseen_s: f32, dt: f32) -> f32 {
    match rate {
        Some(r) => (m + r * dt).min(100.0),
        None if unseen_s >= p.notice_hold_s => (m - p.notice_decay * dt).max(0.0),
        None => m,
    }
}

/// Whether a raider is hidden to our eyes (design/percezione-informazione.md §2.3, decision P10): inside a veil
/// (`veiled`), still for `hide_still_s` at least and silent for `fired_seen_s` (his last round `fired_ago` seconds
/// ago). Hidden, an eye sees him only within its `hide_k` of its reach ([`crate::systems::fog::Eye::reaches`]).
pub fn hidden(p: &PerceptionCfg, veiled: bool, still_s: f32, fired_ago: f32, fired_seen_s: f32) -> bool {
    veiled && still_s >= p.hide_still_s && fired_ago >= fired_seen_s
}

/// The state the clock moves a band to, if any: `since` when it entered its state, `seen_t` when it last saw a foe,
/// `t` now. Engaged with nobody seen for `lose_s` searches; searching for `search_s` goes back; a suspicion fades
/// after `suspect_s`.
pub fn timed(cfg: &AiCfg, state: BandState, since: f32, seen_t: f32, t: f32) -> Option<BandState> {
    match state {
        BandState::Engaged if t - seen_t > cfg.lose_s => Some(BandState::Searching),
        BandState::Searching if t - since > cfg.search_s => Some(BandState::Calm),
        BandState::Suspicious if t - since > cfg.suspect_s => Some(BandState::Calm),
        _ => None,
    }
}

/// The point nearest `p` on a route (a closed loop of points; one point is a post).
pub fn nearest_on_route(route: &[Vec2], p: Vec2) -> Option<Vec2> {
    let n = route.len();
    if n < 2 {
        return route.first().copied();
    }
    (0..n)
        .map(|i| {
            let (a, b) = (route[i], route[(i + 1) % n]);
            let ab = b - a;
            let k = if ab.length_squared() > 1e-6 { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
            a + ab * k
        })
        .min_by(|x, y| x.distance_squared(p).total_cmp(&y.distance_squared(p)))
}

/// `want` held on the leash: no farther than `leash` from the route (unchanged with no leash or no route).
///
/// ```
/// use bevy::math::Vec2;
/// use rustline::systems::ai::leashed;
/// let route = [Vec2::new(0.0, 0.0), Vec2::new(10.0, 0.0)];
/// assert_eq!(leashed(&route, Some(40.0), Vec2::new(5.0, 30.0)), Vec2::new(5.0, 30.0));
/// assert_eq!(leashed(&route, Some(40.0), Vec2::new(5.0, 70.0)), Vec2::new(5.0, 40.0), "held at the leash's end");
/// ```
pub fn leashed(route: &[Vec2], leash: Option<f32>, want: Vec2) -> Vec2 {
    match (leash, nearest_on_route(route, want)) {
        (Some(l), Some(near)) => near + (want - near).clamp_length_max(l),
        _ => want,
    }
}

/// A band of `n` men in its cores, as man indices: at least `core_min` men make a fire base (the first half, rounded
/// up) and a manoeuvre (the rest); fewer, one core of all. (Every raider is a rifleman for now; A6 sorts the machine
/// gun into the base and the rocket into the manoeuvre.)
///
/// ```
/// use rustline::systems::ai::cores;
/// assert_eq!(cores(3, 4), vec![vec![0, 1, 2]]);
/// assert_eq!(cores(5, 4), vec![vec![0, 1, 2], vec![3, 4]]);
/// ```
pub fn cores(n: usize, core_min: usize) -> Vec<Vec<usize>> {
    if n < core_min {
        return vec![(0..n).collect()];
    }
    let base = n.div_ceil(2);
    vec![(0..base).collect(), (base..n).collect()]
}

/// Slot `k` of a wedge in the core head's frame (x to his right, y ahead), metres: the head at 0, then the men in rows
/// behind him, one each side, `slot_m` apart.
pub fn wedge_slot(k: usize, slot_m: f32) -> Vec2 {
    if k == 0 {
        return Vec2::ZERO;
    }
    let row = k.div_ceil(2) as f32;
    let side = if k % 2 == 1 { -1.0 } else { 1.0 };
    Vec2::new(side * row * slot_m, -row * slot_m)
}

/// A point of a head's frame (x right, y ahead) in the world, the head going `dir` (a unit vector).
pub fn to_world(local: Vec2, dir: Vec2) -> Vec2 {
    Vec2::new(dir.y, -dir.x) * local.x + dir * local.y
}

/// How long a band of `quality` (1-5) holds after its leader dies.
pub fn lead_wait(cfg: &AiCfg, quality: u8) -> f32 {
    let k = (f32::from(quality.clamp(1, 5)) - 1.0) / 4.0;
    cfg.lead_wait_s[0] + (cfg.lead_wait_s[1] - cfg.lead_wait_s[0]) * k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavy_cover_halves_what_a_round_adds_and_the_meter_recovers_after_a_pause() {
        let c = cfg().sup;
        assert_eq!(c.gain(10.0, 2), 5.0, "heavy cover halves (§7.1)");
        assert_eq!(c.gain(10.0, 1), 7.5);
        assert_eq!(c.gain(10.0, 0), 10.0);
        assert_eq!(c.recover(50.0, c.recover_after_s - 0.1, 1.0), 50.0, "no recovery under fire");
        assert_eq!(c.recover(50.0, c.recover_after_s + 0.1, 1.0), 50.0 - c.recover);
        assert_eq!(c.level(c.suppressed - 0.1), SupLevel::Normal);
        assert_eq!(c.level(c.suppressed), SupLevel::Suppressed);
        assert_eq!(c.level(c.pinned), SupLevel::Pinned);
    }

    #[test]
    fn the_leader_counts_twice_in_a_bands_morale() {
        assert_eq!(band_morale([(60.0, true), (30.0, false)].into_iter()), Some(50.0));
        assert_eq!(band_morale(std::iter::empty()), None);
    }

    #[test]
    fn a_band_of_four_or_more_splits_into_a_fire_base_and_a_manoeuvre() {
        let c = cfg();
        assert_eq!(cores(c.core_min - 1, c.core_min).len(), 1);
        let two = cores(6, c.core_min);
        assert_eq!(two, vec![vec![0, 1, 2], vec![3, 4, 5]]);
    }

    #[test]
    fn the_wedge_opens_behind_the_head_one_man_each_side_a_row() {
        assert_eq!(wedge_slot(0, 2.5), Vec2::ZERO);
        assert_eq!(wedge_slot(1, 2.5), Vec2::new(-2.5, -2.5));
        assert_eq!(wedge_slot(2, 2.5), Vec2::new(2.5, -2.5));
        assert_eq!(wedge_slot(3, 2.5), Vec2::new(-5.0, -5.0));
        // Going +x, "behind" is -x.
        let w = to_world(wedge_slot(1, 2.5), Vec2::X);
        assert!(w.x < 0.0, "{w}");
    }

    #[test]
    fn the_flank_bearings_span_the_arc_on_both_sides() {
        let d = cfg().doctrine;
        let b = flank_bearings(&d, 0.0);
        assert_eq!(b.len() as u32, d.flank_tries * 2);
        for (a, left) in b {
            let deg = a.to_degrees().abs();
            assert!(deg >= d.flank_arc_deg[0] - 1e-3 && deg <= d.flank_arc_deg[1] + 1e-3, "{deg}");
            assert_eq!(left, a > 0.0);
        }
    }

    #[test]
    fn a_better_band_finds_a_new_leader_sooner() {
        let c = cfg();
        assert_eq!(lead_wait(&c, 1), c.lead_wait_s[0]);
        assert_eq!(lead_wait(&c, 5), c.lead_wait_s[1]);
        assert!(lead_wait(&c, 3) < lead_wait(&c, 2));
    }

    /// The shipped `[ai]`: config/game.toml with the rules of data/ filled in (D3).
    fn cfg() -> AiCfg {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
        crate::config::GameConfig::load(&path).expect("the shipped config").ai
    }

    #[test]
    fn a_band_notices_at_its_sight_and_not_a_metre_beyond_whatever_its_rifles_reach() {
        let c = cfg();
        assert_eq!(c.sight_m, 32.0, "design §4.2");
        for look in [Look::March, Look::Rest, Look::Fight] {
            let r = notice_rate(&c.perception, 32.0, c.sight_m, Pace::Walk, true, 0, false, TargetKind::Man, BandState::Calm, false);
            assert!(in_view(&c, look, 0.0, Vec2::new(0.0, 32.0)) && r > 0.0);
            assert!(!in_view(&c, look, 0.0, Vec2::new(0.0, 33.0)));
        }
    }

    #[test]
    fn the_counter_fills_while_looked_at_holds_then_empties() {
        let p = cfg().perception;
        assert_eq!(notice_step(&p, 90.0, Some(50.0), 0.0, 0.5), 100.0, "never over 100");
        assert_eq!(notice_step(&p, 40.0, Some(10.0), 0.0, 0.5), 45.0);
        assert_eq!(notice_step(&p, 40.0, None, p.notice_hold_s * 0.5, 0.5), 40.0, "held a while");
        assert_eq!(notice_step(&p, 40.0, None, p.notice_hold_s, 0.5), 40.0 - p.notice_decay * 0.5);
        assert_eq!(notice_step(&p, 1.0, None, p.notice_hold_s, 0.5), 0.0, "never under 0");
    }

    #[test]
    fn the_lowest_of_cover_and_veil_counts_and_beyond_the_sight_nothing() {
        let p = cfg().perception;
        let r = |cover: u8, veiled: bool| notice_rate(&p, 10.0, 32.0, Pace::Walk, true, cover, veiled, TargetKind::Man, BandState::Calm, false);
        assert!((r(2, false) / r(0, false) - p.notice_cover_k[2]).abs() < 1e-4);
        assert!((r(1, true) / r(0, false) - p.notice_cover_k[3]).abs() < 1e-4, "inside a veil it is the veil's");
        assert_eq!(notice_rate(&p, 33.0, 32.0, Pace::Run, true, 0, false, TargetKind::Tank, BandState::Engaged, false), 0.0);
    }

    #[test]
    fn each_cone_is_its_fov_wide() {
        let c = cfg();
        let at = |a: f32| Vec2::new(a.sin(), a.cos()) * 10.0;
        for look in [Look::March, Look::Rest, Look::Search, Look::Fight, Look::Retreat, Look::Ambush] {
            let half = fov(&c, look) * 0.5;
            assert!(in_view(&c, look, 0.0, at(half - 0.02)), "{look:?}");
            assert!(!in_view(&c, look, 0.0, at(half + 0.02)), "{look:?}");
        }
    }

    #[test]
    fn the_clock_moves_a_band_from_engaged_to_search_to_calm() {
        let c = cfg();
        assert_eq!(timed(&c, BandState::Engaged, 0.0, 0.0, c.lose_s - 0.1), None);
        assert_eq!(timed(&c, BandState::Engaged, 0.0, 0.0, c.lose_s + 0.1), Some(BandState::Searching));
        let s = c.lose_s + 0.1;
        assert_eq!(timed(&c, BandState::Searching, s, 0.0, s + c.search_s - 0.1), None);
        assert_eq!(timed(&c, BandState::Searching, s, 0.0, s + c.search_s + 0.1), Some(BandState::Calm));
        assert_eq!(timed(&c, BandState::Suspicious, 0.0, 0.0, c.suspect_s + 0.1), Some(BandState::Calm));
        assert_eq!(timed(&c, BandState::Retreating, 0.0, 0.0, 1e6), None, "A3 ends the retreat");
    }

    #[test]
    fn the_leash_holds_a_patrol_within_its_length_of_its_route() {
        let c = cfg();
        let route = [Vec2::new(0.0, 0.0), Vec2::new(20.0, 0.0), Vec2::new(20.0, 20.0), Vec2::new(0.0, 20.0)];
        let l = Post::Patrol.leash(&c);
        let p = leashed(&route, l, Vec2::new(10.0, -100.0));
        assert!((p - Vec2::new(10.0, -c.leash_m.patrol)).length() < 1e-4, "{p}");
        assert_eq!(leashed(&route, l, Vec2::new(10.0, 10.0)), Vec2::new(10.0, 10.0), "inside its round");
        assert_eq!(leashed(&route, Post::Free.leash(&c), Vec2::new(10.0, -100.0)), Vec2::new(10.0, -100.0));
    }
}
