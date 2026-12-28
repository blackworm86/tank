//! The infantry (P4): a squad on foot, its orders (go, go to cover), its march on the height map.
//!
//! The rules are the JS's at commit 2d9cd4d (js/systems/squads.js, entities.js, unitstep.js; the values in
//! `[infantry]` and `[[role]]` of config/game.toml cite their config.js keys):
//!
//! - the squad starts `spawn_behind_m` behind the tank, each soldier on the first spot of a widening spiral that he can
//!   stand in at about the same height (`spotNear`, entities.js:123-132);
//! - "go to cover" (the order a quick right click gives) puts each soldier on a spot with cover round the click
//!   (`findCoverSpots`); the others, and every soldier of a plain "go", take the nearest free spot of a ring round it
//!   (`goTo` and `claimSpot`, squads.js:245-305);
//! - a soldier walks his path at his role's speed (slower in a ford), turns toward where he walks, finds a new path when
//!   he stops making headway, stops when he has hung about near the end, and keeps a little apart from the others
//!   (`moveAlong`, unitstep.js:362-387);
//! - at rest he crouches if the cell he stands in has cover.
//!
//! The rules run in the fixed step; the orders are given from the tactical pause too, when the fixed step is still.

use std::collections::VecDeque;

use bevy::prelude::*;
use serde::Deserialize;

use super::{
    formation::{Escort, FormationCfg},
    garrison::GarrisonCfg,
    orders::{Sector, Stop, Task},
    pathing::{NavGrid, PathCfg, TOP_GROUND},
    transport::RideCfg,
};
use crate::world::VoxelMap;

/// A soldier's role: his speed and his weapon (the weapon fires from P5), `[[role]]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RoleDef {
    /// Short id (`rifle`, `mg`, `scout`).
    pub id: String,
    /// The name the HUD shows.
    pub name: String,
    /// His speed as a share of `[infantry] speed`.
    pub speed_k: f32,
    /// Weapon range, metres; damage a hit; seconds between shots; base hit chance.
    pub range_m: f32,
    /// See `range_m`.
    pub damage: f32,
    /// See `range_m`.
    pub rate_s: f32,
    /// See `range_m`.
    pub acc: f32,
    /// Colour of his uniform on screen.
    pub color: u32,
    /// His weapon is no rifle or machine gun (a rocket, a mortar, a charge, a flamethrower, teeth): the Horde's trades
    /// fire it (`crate::horde::trades`), not the fight's rounds.
    #[serde(default)]
    pub special: bool,
    /// His trade moves him once his band fights (charge, close, perch, stay: `crate::horde::trades`), not its plan.
    #[serde(default)]
    pub own_moves: bool,
    /// A raider of this trade has this share of a rifleman's integrity (`unit.<id>.hp` over `unit.r_rifle.hp`); one of
    /// ours this share of a soldier's health, `[infantry] hp` (`unit.<id>.hp` over `unit.rifle.hp`: the powered armour's
    /// 150%, design/ratti-nuove-unita.md §2).
    #[serde(default = "one")]
    pub hp_k: f32,
    /// Which core of his band's plan his trade belongs to (design/enemy-ai.md §5.2-5.3, js bandai.js `bandBaseKind`,
    /// `bandManKind`): the fire base (a perch, a weapon lobbed from afar), the manoeuvre (a rocket, a charge, a beast, a
    /// flame), or either (a rifle, shared out by turns).
    #[serde(default)]
    pub core: Core,
    /// He scales natural rock faces up to `[pathing] climb_max_m` (the `climb` trait, js entities.js `climber`).
    #[serde(default)]
    pub climb: bool,
    /// A scoped weapon: closer than this, metres, his hit chance is × the distance over it (`weapon.<id>.near_m`);
    /// 0 none.
    #[serde(default)]
    pub near_m: f32,
    /// The armour his rounds go through, mm (`weapon.<id>.pen_mm`: the plasma's, the railgun's); 0 a rifle round's
    /// (`damage.pen_bullet`).
    #[serde(default)]
    pub pen_mm: f32,
    /// His round's calibre, mm (`weapon.<id>.calibre_mm`); 0 a rifle round's.
    #[serde(default)]
    pub cal_mm: f32,
    /// × his damage on a vehicle or a structure (`weapon.<id>.hull_k`).
    #[serde(default = "one")]
    pub hull_k: f32,
    /// A round of his on a wall or a building eats a ball this wide of it, metres (`weapon.<id>.blast_m` of a bullet
    /// weapon: the plasma's); 0 none.
    #[serde(default)]
    pub dig_m: f32,
    /// No cover stops his round (`weapon.<id>.cover_free`: the railgun's).
    #[serde(default)]
    pub cover_free: bool,
    /// The optical camouflage (`unit.<id>.cloak_seen_k`): the foe sees him only within this share of how far he
    /// sees, while he does not fire; 1 none.
    #[serde(default = "one")]
    pub cloak_k: f32,
    /// ... and as anyone for this long after he fires, seconds (`unit.<id>.cloak_shown_s`).
    #[serde(default)]
    pub cloak_s: f32,
    /// A super specialist's trades (`unit.<id>.joins`): he has their powers, each at its own level, and their eyes and
    /// ears (design/ratti-nuove-unita.md §2: the powered armour a rifleman and a machine gunner, the operative a scout
    /// and a sniper). See [`RoleDef::is`].
    #[serde(default)]
    pub joins: Vec<String>,
    /// The seats he takes on a vehicle and in the tank's bay (`unit.<id>.seats`, 1; the powered armour, 1.8 m wide, 2:
    /// design/ratti-nuove-unita.md §2).
    #[serde(default = "one_seat")]
    pub seats: u32,
    /// He goes only into a building whose both sides are this long, metres, and keeps to its ground floor; 0 any
    /// building, any floor (`unit.<id>.house_min_m`, the powered armour).
    #[serde(default)]
    pub house_min_m: f32,
    /// A cover hides him only if it rises this over his feet, metres; 0 the cover's own rule (`unit.<id>.cover_min_m`,
    /// the powered armour, 2.7 m tall).
    #[serde(default)]
    pub cover_min_m: f32,
}

/// A man's seats aboard: one.
fn one_seat() -> u32 {
    1
}

impl RoleDef {
    /// Whether he is a man of trade `base`: his own, or one he joins (a super specialist, `joins`).
    pub fn is(&self, base: &str) -> bool {
        self.id == base || self.joins.iter().any(|j| j == base)
    }

    /// Whether he is in his optical camouflage now: a role with one, `fired_ago` seconds since his last shot (none:
    /// he has not fired) past its `cloak_s` (design/ratti-nuove-unita.md §2).
    pub fn cloaked(&self, fired_ago: Option<f32>) -> bool {
        self.cloak_k < 1.0 && fired_ago.is_none_or(|s| s >= self.cloak_s)
    }
}

/// The core of a band's plan a trade belongs to ([`RoleDef::core`]).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Core {
    /// A rifle: half go to the fire base, half to the manoeuvre.
    #[default]
    Either,
    /// The machine gun's place: a sniper, a mortar.
    Base,
    /// A rocket, a flamethrower, a dog, a kamikaze.
    Manoeuvre,
}

fn one() -> f32 {
    1.0
}

/// The infantry's rules, `[infantry]` in config/game.toml.
fn one_f() -> f32 {
    1.0
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct InfantryCfg {
    /// The orders' table, config/orders.toml beside game.toml (read by [`crate::config::GameConfig::load`]; the
    /// shipped one when the values come from text alone).
    #[serde(skip)]
    pub orders: crate::systems::order_table::OrderTable,
    /// The roles of the squad the tank brings, by id.
    pub squad: Vec<String>,
    /// A soldier's integrity.
    pub hp: f32,
    /// How fast the dead go down with the ground under them (a crater dug under a body, a slab that gave way), m/s.
    pub corpse_fall_m_s: f32,
    /// A body lies where it fell this long, seconds; then it sinks [`Self::corpse_sink_m`] into the ground over
    /// [`Self::corpse_sink_s`] and is drawn no more (the director, 2026-12-20).
    pub corpse_stay_s: f32,
    /// See `corpse_stay_s`, seconds.
    pub corpse_sink_s: f32,
    /// See `corpse_stay_s`, metres.
    pub corpse_sink_m: f32,
    /// A man's body to what flies at him (production/piano-correzioni-collaudo.md B1): a capsule of this radius from
    /// his feet to this height, this share of it when he crouches, metres.
    pub body_r_m: f32,
    /// See `body_r_m`.
    pub body_h_m: f32,
    /// See `body_r_m`.
    pub crouch_k: f32,
    /// The men as they are drawn: what the player's cursor and the player's own rounds meet.
    #[serde(skip)]
    pub drawn: Drawn,
    /// Walking speed (m/s) and the share of it a soldier runs at.
    pub speed: f32,
    /// See `speed`.
    pub run_k: f32,
    /// The share of the walking speed a stealthy squad moves at (js `stealth_speed`).
    pub stealth_k: f32,
    /// The four paces' speed as shares of the run: run, walk, slow, crawl (design/percezione-informazione.md §4.1;
    /// P0: read, not yet used).
    pub pace_k: [f32; 4],
    /// A running man's aim on the move, × (js `run_acc`).
    pub run_acc: f32,
    /// Seconds a squad Prudente answers the fire after one of its men was hit (js `posture_memory`).
    pub posture_memory_s: f32,
    /// Falling back on the tank, the speed × (js `retreat_speed`).
    pub retreat_k: f32,
    /// A held sector: its width (degrees), the aim × of the men set in it, and how close a foe outside it is answered
    /// all the same (js `watch_arc`, `watch_acc`, `sector_close`).
    pub watch_arc_deg: f32,
    /// See `watch_arc_deg`.
    pub watch_acc: f32,
    /// See `watch_arc_deg`.
    pub sector_close_m: f32,
    /// An ambush: it opens fire when a foe is within this share of its reach; the raiders see it only this close; the
    /// aim × for `ambush_bonus_s` after it springs (js `ambush_trigger`, `ambush_reveal`, `ambush_bonus`, squads.js 4 s).
    pub ambush_trigger: f32,
    /// See `ambush_trigger`.
    pub ambush_reveal_m: f32,
    /// See `ambush_trigger`.
    pub ambush_bonus: f32,
    /// See `ambush_trigger`.
    pub ambush_bonus_s: f32,
    /// A squad's orders are looked after every this many seconds (js `sq.tick` 1.2).
    pub order_tick_s: f32,
    /// Attacking, a man fires from within this share of his reach, else he closes in, a new way every `repath_s`
    /// (js squads.js 0.9, 2.5 s); suppressing, one out of reach goes to this share of it (0.75).
    pub attack_reach_k: f32,
    /// See `attack_reach_k`.
    pub repath_s: f32,
    /// See `attack_reach_k`.
    pub suppress_stand_k: f32,
    /// An escort keeps this far behind whom it escorts (js escortUpkeep 5 m).
    pub escort_back_m: f32,
    /// Falling back: this far off the tank's hull on the side away from the foes within `retreat_foes_m` (js
    /// retreatSpot: rad + 4, 45 m).
    pub retreat_off_m: f32,
    /// See `retreat_off_m`.
    pub retreat_foes_m: f32,
    /// A squad on its own falls back on the tank by itself when no more than this share of it is left and hurt
    /// (js tactics.js squadSense, `ai_retreat_alive`) ...
    pub retreat_alive: f32,
    /// ... or when the raiders within 30 m (a vehicle three) are this many to each of its men (`ai_retreat_odds`).
    pub retreat_odds: f32,
    /// Speed share in a ford.
    pub ford_k: f32,
    /// S1 (design/montagna.md): uphill a man slows by `slope_k` for each unit of grade over `slope_free`, to no less
    /// than `slope_min_k` (0 for `slope_k`: no slowing; the 1 m step already stops him past 100 %).
    #[serde(default)]
    pub slope_free: f32,
    /// See `slope_free`.
    #[serde(default)]
    pub slope_k: f32,
    /// See `slope_free`.
    #[serde(default = "one_f")]
    pub slope_min_k: f32,
    /// design/deserto.md D1: on a dune's soft sand a man keeps this share of his pace.
    #[serde(default = "one_f")]
    pub sand_k: f32,
    /// Metres a second a climber goes up or down a rock face (js `climb_rate`, unitstep.js climbStep).
    pub climb_rate: f32,
    /// Where the squad starts: metres behind the tank; the spiral's first radius and its growth a soldier; the most
    /// the spot may differ in height from the point behind the tank.
    pub spawn_behind_m: f32,
    /// See `spawn_behind_m`.
    pub spawn_ring_m: f32,
    /// See `spawn_behind_m`.
    pub spawn_ring_step_m: f32,
    /// See `spawn_behind_m`.
    pub spawn_max_dh_m: f32,
    /// The last point of a path is reached within this; a middle point within a step of the soldier.
    pub arrive_m: f32,
    /// Turning rate, radians a second.
    pub turn_rate: f32,
    /// A soldier who has not got closer to where he walks for this long looks for a new path to his spot moved by up
    /// to `unstick_jitter_m`.
    pub unstick_s: f32,
    /// See `unstick_s`.
    pub unstick_jitter_m: f32,
    /// A step that gains less than this share of its length toward the next point counts as no headway (js moveAlong
    /// `stuckT`, 0.25); a good step takes twice its time off the count.
    pub headway_k: f32,
    /// A middle point of the path closer than this is passed by, walking on to the next (js moveAlong, 0.6 m: a
    /// corner others crowd).
    pub crowd_skip_m: f32,
    /// The climb rate's share while suppressed (js climbStep, 0.5).
    pub climb_sup_k: f32,
    /// Metres a second a man who is no climber goes up a face out of a hole with his hands ([`PathCfg::pit_max_cells`],
    /// the director 2026-12-23: «si arrampica più lento, con le mani»): slower than a climber's `climb_rate`.
    pub scramble_rate: f32,
    /// A man whose way fell short of his spot, standing at its end, searches for it again `stall_s` seconds after the
    /// ground changed ([`crate::systems::pathing::NavGrid::edits`]: a breach, a crater): a hole he is shut in, the
    /// search climbs him out of.
    pub stall_s: f32,
    /// A soldier within `near_end_m` of his last point for `near_end_s` stops there.
    pub near_end_m: f32,
    /// See `near_end_m`.
    pub near_end_s: f32,
    /// Soldiers closer than this push apart.
    pub separation_m: f32,
    /// A plain "go": the ring round the click, then the free spot search (rings of `claim_step_m` out to
    /// `claim_max_m`, at least `claim_gap_m` from another soldier's spot).
    pub ring_m: f32,
    /// See `ring_m`.
    pub claim_step_m: f32,
    /// See `ring_m`.
    pub claim_max_m: f32,
    /// See `ring_m`.
    pub claim_gap_m: f32,
    /// "Go to cover": cells round the click searched, and the least distance between two spots.
    pub cover_radius: i32,
    /// See `cover_radius`.
    pub cover_gap_m: f32,
    /// A squad answers the radio when one of its men is this close to the tank.
    pub radio_range_m: f32,
    /// The formations: the march as one body, Seguimi's posts (`[infantry.form]`, phase 6, slice 3).
    pub form: FormationCfg,
    /// The riders and the tank's bay (`[infantry.ride]`, phase 6, slice 4).
    pub ride: RideCfg,
    /// The buildings held and stormed (`[infantry.garrison]`, js/systems/garrison.js).
    pub garrison: GarrisonCfg,
}

/// What an order asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderKind {
    /// Go there.
    Move,
    /// Go there, each man to a spot with cover.
    Cover,
    /// Straight there firing, no cover sought (js `orderMove` how 'assault'; Aggressiva's order on the ground).
    Assault,
}

/// An order the presentation layer asks for: squad, kind, where (metres), and the threat's direction if known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrderRequest {
    /// Index of the squad.
    pub squad: usize,
    /// What.
    pub kind: OrderKind,
    /// Where, metres.
    pub at: Vec2,
}

/// The orders waiting to be applied (written by the presentation layer, applied by the systems layer, paused or not).
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct SquadOrders(pub Vec<OrderRequest>);

/// How a man fell, for what his death looks like (the director, 2026-12-20: «mancano animazioni di morte dovute a
/// esplosioni [...] o da schiacciamento»). The battle only says it; the presentation draws it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Fell {
    /// A bullet, a blade, a bite, a fall: the death clip.
    #[default]
    Shot,
    /// A blast: the share of his integrity the blow that killed him took (2: twice what he had), so the picture
    /// tells a body torn apart from one thrown down burnt.
    Blast(f32),
    /// Fire: a body burnt black.
    Burnt,
    /// Run over by a hull.
    Crushed,
}

/// One soldier.
#[derive(Clone, Debug, PartialEq)]
pub struct Soldier {
    /// Index of his role in `[[role]]`.
    pub role: usize,
    /// Where he stands (x, z metres), where he stood at the start of the last fixed step, and the height of his feet.
    pub pos: Vec2,
    /// See `pos`.
    pub prev: Vec2,
    /// See `pos`.
    pub y: f32,
    /// Seconds he has stood still, his place unchanged from one step to the next (a raider in a veil still for
    /// `hide_still_s` is hidden, design/percezione-informazione.md §2.3).
    pub still_s: f32,
    /// Heading, radians (0 looks toward +z, as the tank).
    pub heading: f32,
    /// Integrity left (0 is dead) and at the start.
    pub hp: f32,
    /// See `hp`.
    pub max_hp: f32,
    /// Seconds until his weapon fires again (P5).
    pub cool: f32,
    /// The points still to walk, the last his spot.
    pub path: VecDeque<Vec2>,
    /// The spot his order gave him.
    pub dest: Option<Vec2>,
    /// The cover where he stands (0 none, 1 light, 2 heavy) and whether he crouches.
    pub cover: u8,
    /// See `cover`.
    pub crouch: bool,
    stuck_s: f32,
    near_s: f32,
    /// Seconds he has stood at the end of a way that fell short since the ground changed, and the grid's edits at his
    /// last search ([`InfantryCfg::stall_s`]).
    short_s: f32,
    seen_edits: u32,
    repaths: u32,
    /// The goal his last search could not reach and the seconds before he searches for it again (`fail_wait_s`).
    no_way: Option<(Vec2, f32)>,
    /// How many path searches he has run.
    pub searches: u32,
    /// He waits where he is (a core's head waiting for his men to close up).
    pub hold: bool,
    /// His suppression meter, 0-100, and seconds since a round last added to it (design/enemy-ai.md §7).
    pub sup: f32,
    /// See `sup`.
    pub sup_quiet: f32,
    /// His morale and the most it comes back to (0 until the fight sets it), and seconds since his last loss.
    pub morale: f32,
    /// See `morale`.
    pub morale_max: f32,
    /// See `morale`.
    pub calm: f32,
    /// His morale at the end of the last nerves step: what he lost since, the medic's Sangue freddo gives part back.
    pub morale_was: f32,
    /// Seconds of the medic's Stimolanti left (no suppression meanwhile), and seconds before the medic can give them
    /// again (design/soldati.md §5).
    pub stims: f32,
    /// See `stims`.
    pub stims_cd: f32,
    /// The share of his speed he walks at (suppressed, pinned).
    pub pace: f32,
    /// Seconds since he was last given a spot.
    since_go: f32,
    /// The place his squad's last order gave him, while the march sends him to slots on the way (js `m.fDest`).
    pub fdest: Option<Vec2>,
    /// Sent back to his place in the tank's formation ("Seguimi", crate::systems::formation::set_follow) and not there
    /// yet: his own moves (cover, crawling when pinned, his trade's place, the medic's rounds) wait; he fires on the way.
    pub rejoin: bool,
    /// The share of his speed the formation sets: a leader holding back, a man hurrying to his post (js `formSpeedK`).
    pub march_k: f32,
    /// The factor the command vehicle's ability puts on his speed (the APC's Veicolo di Comando, near its hull;
    /// [`crate::systems::hull_ability`]).
    pub hull_k: f32,
    /// Where he is carried (phase 6, slice 4): on his feet, in the command tank's bay, on a transport's seat.
    pub aboard: Aboard,
    /// The transport he rides is under way: he aims worse (js unitstep.js:694, `rideOn.moving`).
    pub rolling: bool,
    /// Ours: his level and experience in his Job, and his trade's state ([`crate::systems::jobs`]).
    pub job: crate::systems::jobs::JobState,
    /// The building he holds, and his place in it (js `m.garrison`, `slotP`, `floorY`; [`super::garrison`]).
    pub held: Option<Held>,
    /// The building a raider makes for, and the fight second he set off (js `e.wantB`, `wantBT`).
    pub to_bld: Option<(usize, f32)>,
    /// His trade scales rock faces ([`RoleDef::climb`], set each step by [`Infantry::walk_all`]): his searches take the
    /// faces as ways.
    pub climber: bool,
    /// On a rock face: the corner at its top (or foot) he steps onto, and the height his feet make for (js `climbWp`,
    /// `climbH`); his `y` rises (or sinks) at `climb_rate` till there.
    pub climbing: Option<(Vec2, f32)>,
    /// Until when (fight seconds) a flashbang leaves him stunned: he does not fire (js `stunT`).
    pub stun_t: f32,
    /// An order of his own, given to him alone from his card (design/soldati.md §5, «Un uomo solo»): while he has one
    /// his squad's moves leave him be ([`crate::systems::orders::Solo`]); any order to the squad ends it.
    pub solo: Option<crate::systems::orders::Solo>,
    /// His aim (the director, 2026-12-19, «A»; [`Soldier::take_aim`]): the bearing his weapon points to (radians, as
    /// `heading`), how long it has been raised (s, up to `aim_raise_s`), and seconds since he last aimed.
    pub aim: f32,
    /// See `aim`.
    pub aim_up: f32,
    /// See `aim`.
    pub aim_idle: f32,
    /// Seconds since he fell, lying on the ground (0 while he lives): past [`InfantryCfg::corpse_stay_s`] his body
    /// sinks into the ground and goes (the director, 2026-12-20: «i cadaveri devono sparire dopo un po'»).
    pub dead_s: f32,
    /// How he fell: what his death looks like (the director, 2026-12-20).
    pub fell: Fell,
    /// He has surrendered with his band (design/ia-generale.md §2.5): he stands with his hands up, fires on nobody,
    /// and our men pick him as a target no more.
    pub yielded: bool,
    /// He came in with a wave of the Horde's clock (design/ia-generale.md §4.3): nothing is had from him, no scrap, no
    /// experience, no kill for a job. Set as he comes in and his for the stage.
    pub hunter: bool,
    /// His face's seed: his portrait on the cards (design/ritratti.md), fixed when he is made (his squad, place and
    /// role, or his name in the campaign) and moving with him from squad to squad.
    pub face: u64,
    /// His name, ours only (crate::systems::names, the expanded card); empty until he is named.
    pub name: String,
}

/// A man inside a building (js garrison.js): which, where he stands, and where he is walking to across the floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    /// The building's index in [`super::garrison::Buildings`].
    pub b: usize,
    /// His place's spot (x, z metres) and the height of the floor under it (metres).
    pub spot: Vec2,
    /// See `spot`.
    pub y: f32,
    /// A new place he walks to across the floor (js `slotGo`).
    pub go: Option<Vec2>,
}

/// Where a man is carried (phase 6, slice 4; js `m.inside`, `m.rideOn` at 35266ce).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Aboard {
    /// On his feet.
    #[default]
    Foot,
    /// In the command tank's troop bay: unseen, he neither fires nor is hit, and goes where the tank goes.
    Tank,
    /// On seat `seat` of the transport with id `veh`: seen in the open, he fires his own weapon from it and can be hit.
    Seat {
        /// The transport's id.
        veh: u32,
        /// The seat.
        seat: usize,
    },
}

impl Soldier {
    /// Whether he is alive.
    pub fn alive(&self) -> bool {
        self.hp > 0.0
    }

    /// Whether he is walking (a path still to walk).
    pub fn moving(&self) -> bool {
        !self.path.is_empty()
    }

    /// Seconds he has walked since he was last given a spot.
    pub fn walked_s(&self) -> f32 {
        self.since_go
    }

    /// Whether he is alive and on his feet (not in the tank, not on a transport).
    pub fn afoot(&self) -> bool {
        self.alive() && self.aboard == Aboard::Foot
    }

    /// Whether he is alive in the command tank's bay.
    pub fn inside(&self) -> bool {
        self.alive() && self.aboard == Aboard::Tank
    }

    /// The transport he is alive on, by id.
    pub fn riding(&self) -> Option<u32> {
        match self.aboard {
            Aboard::Seat { veh, .. } if self.alive() => Some(veh),
            _ => None,
        }
    }

    /// Whether he is alive and out on the field, on his feet or on a transport (not in the tank's bay): he sees, fires
    /// and can be hit.
    pub fn on_field(&self) -> bool {
        self.alive() && self.aboard != Aboard::Tank
    }
}

/// Whose a squad is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The player's: the tank's squad.
    Player,
    /// The raiders (P5).
    Raider,
}

/// When a squad of ours opens fire (js squads.js `ROES`). An ordered target is always fired on (the attack order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Roe {
    /// At every foe in reach ("Fuoco libero").
    Free,
    /// Only within `posture_memory_s` of a hit taken ("Rispondi al fuoco").
    Return,
    /// Never on its own ("Fuoco trattenuto").
    Hold,
}

/// How a squad of ours moves (design/percezione-informazione.md §4.1): four paces in place of the old run or stealth.
/// The squad's own, kept until it is changed; a plain right click does not change it, the order menu does (**N**).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pace {
    /// "Corsa": the run (`run_k`), a worse aim on the move (`run_acc`), heard from afar.
    Run,
    /// "Passo": the normal pace.
    #[default]
    Walk,
    /// "Avanzata lenta": crouched, cover to cover.
    Slow,
    /// "Furtiva": crawling, almost unheard.
    Crawl,
}

impl Pace {
    /// The paces in the order N turns them.
    pub const ALL: [Pace; 4] = [Pace::Run, Pace::Walk, Pace::Slow, Pace::Crawl];

    /// Its place among [`Pace::ALL`]: the index into `pace_k` and the lists of `[ai.perception]`.
    pub fn index(self) -> usize {
        match self {
            Pace::Run => 0,
            Pace::Walk => 1,
            Pace::Slow => 2,
            Pace::Crawl => 3,
        }
    }

    /// The next pace, round again after the crawl.
    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    /// Its speed as a share of the run (`[infantry] pace_k`).
    pub fn share(self, cfg: &InfantryCfg) -> f32 {
        cfg.pace_k[self.index()]
    }

    /// The card's tag and its colour.
    pub fn tag(self) -> (&'static str, &'static str) {
        match self {
            Pace::Run => ("CORSA", "#ff8a6a"),
            Pace::Walk => ("PASSO", "#9fe3a0"),
            Pace::Slow => ("LENTA", "#9fd8ff"),
            Pace::Crawl => ("FURTIVA", "#7fa8d8"),
        }
    }

    /// Its name in the order menu's row.
    pub fn name(self) -> &'static str {
        match self {
            Pace::Run => "Corsa",
            Pace::Walk => "Passo",
            Pace::Slow => "Avanzata lenta",
            Pace::Crawl => "Furtiva",
        }
    }
}

/// A squad's fire rule (design/percezione-informazione.md §4.2; js squads.js `ROES`), apart from its [`Pace`]: X turns
/// it. There is no "Aggressiva": an order on the ground that is an assault is the order *Assalto*.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Posture {
    /// "Fuoco libero": at every foe in reach.
    #[default]
    Free,
    /// "Rispondi al fuoco": only within `posture_memory_s` of a hit taken.
    Return,
    /// "Non sparare": never on its own, only at a target it is ordered to attack.
    Hold,
}

impl Posture {
    /// The rules in the order X cycles them.
    pub const ALL: [Posture; 3] = [Posture::Free, Posture::Return, Posture::Hold];

    /// The next rule (js `nextOf(POSTURES, ...)`).
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&p| p == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    /// Its rules of engagement.
    pub fn roe(self) -> Roe {
        match self {
            Posture::Free => Roe::Free,
            Posture::Return => Roe::Return,
            Posture::Hold => Roe::Hold,
        }
    }

    /// Its name, the card's tag and the colour of both.
    pub fn names(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Posture::Free => ("Fuoco libero", "FUOCO LIBERO", "#9fe3a0"),
            Posture::Return => ("Rispondi al fuoco", "RISPONDE", "#9fd8ff"),
            Posture::Hold => ("Non sparare", "NON SPARA", "#b0a8a0"),
        }
    }
}

/// A squad and its last order.
#[derive(Clone, Debug, PartialEq)]
pub struct Squad {
    /// Whose it is.
    pub side: Side,
    /// Its men.
    pub soldiers: Vec<Soldier>,
    /// The last order and where.
    pub order: Option<(OrderKind, Vec2)>,
    /// Its name on the card and on the radio.
    pub name: String,
    /// Its fire rule (ours; the raiders' is never read).
    pub posture: Posture,
    /// Its pace (ours; the raiders have none: they march at the walk and run from cover to cover).
    pub pace: Pace,
    /// Picked by the player, with the others picked with Shift (js `sq.selected`); [`Infantry::selected`] is the
    /// first of them.
    pub picked: bool,
    /// What it is about beyond its last move (phase 6, slice 2: attack, suppress, fall back, escort, ambush).
    pub task: Task,
    /// The stops of its path still to go after the move under way (Shift).
    pub stops: VecDeque<Stop>,
    /// The sector it holds once there (an order with a dragged bearing).
    pub sector: Option<Sector>,
    /// The leg under way is walked without firing ("vai senza sparare").
    pub quiet_leg: bool,
    /// Seconds to its next upkeep.
    pub tick: f32,
    /// It follows the tank ("Seguimi", phase 6, slice 3), on a post of the tank's formation.
    pub follows: bool,
    /// The post it was given round the tank (dragged or ordered there), if any (js `sq.post`).
    pub post: Option<usize>,
    /// Its escort as last set (js `sq.esc`).
    pub esc: Option<Escort>,
    /// The leader's last steps on the march, newest last, for the men filing behind him.
    pub trail: VecDeque<Vec2>,
    /// Its own transport's id, a jeep or a half-track (phase 6, slice 4; transport.rs).
    pub transport: Option<u32>,
    /// A squad we escort, not ours to command (the refugees, js missions.js `escort` civs): no card, no number, no
    /// orders; the campaign moves it.
    pub ward: bool,
    /// It advances in bounds under fire ([`crate::systems::tactics`]): the bounds lead its men, not the march.
    pub bounding: bool,
    /// The player gave it its name (js `sq.named`): a regroup does not name it again.
    pub named: bool,
    /// Its number on the card, the badge, the minimap, the menu and the radio ([`Infantry::number`]): one of ours gets
    /// the lowest free one when it is made and keeps it; another squad wiped out or emptied does not change it. 0: none
    /// yet (or the raiders', a ward's).
    pub num: u32,
    /// Bumped by every order given to it ([`crate::systems::orders::clear`]): what remembers an order of the squad
    /// (the recon under way, the soldiers' sense) drops it when this moves on.
    pub orders_n: u32,
    /// The mark its order leaves on the ground while it lasts (design/orders.md section 1; the orders' table's
    /// `mark`), set by [`crate::systems::orders::give`] and wiped with the order.
    pub mark: Option<OrderMark>,
    /// What its men fire at by themselves under the order (a role's special, design/orders.md table 3): anyone,
    /// only who is in its sector, only vehicles. Wiped with the order.
    pub only: FireOnly,
    /// "Sopprimi settore" given to it inside a building: the arrow's tip its men suppress from the windows (as
    /// `Task::Area` does on foot) while it holds the building. Wiped with the order.
    pub area: Option<Vec2>,
    /// The local faction its men are of (design/fazioni.md 4.4, the third side), by id: drawn in its colours, never
    /// the Horde's. Friendly or neutral, it is a [`ward`](Self::ward) of the player's side (not ours to command);
    /// hostile, a band of the raiders' side. `None`: ours or the Horde's.
    pub faction: Option<String>,
    /// A local faction's men who stand as the player's friends (design/fazioni.md 3.1): their healer tends our men
    /// too; a neutral one tends only her own.
    pub ally: bool,
}

impl Squad {
    /// Whether its men are ours, so see for us and are always shown: not a local faction's, friendly or not
    /// (design/fazioni.md §4.4 rule 5: the fog holds for all, a faction is seen only when one of ours sees it).
    pub fn our_eyes(&self) -> bool {
        self.side == Side::Player && self.faction.is_none()
    }

    /// A squad of `side` with `soldiers`, no order, named "Squadra", posture Normale, not picked.
    pub fn new(side: Side, soldiers: Vec<Soldier>) -> Self {
        Self {
            side,
            soldiers,
            order: None,
            name: "Squadra".into(),
            posture: Posture::default(),
            pace: Pace::default(),
            picked: false,
            task: Task::Free,
            stops: VecDeque::new(),
            sector: None,
            quiet_leg: false,
            tick: 0.0,
            follows: false,
            post: None,
            esc: None,
            trail: VecDeque::new(),
            transport: None,
            ward: false,
            bounding: false,
            named: false,
            num: 0,
            orders_n: 0,
            mark: None,
            only: FireOnly::Any,
            area: None,
            faction: None,
            ally: false,
        }
    }
}

/// Each frame: a squad of ours made without a number (the campaign's, an encounter's, the freed prisoners) gets the
/// lowest free one ([`Infantry::number_squads`]); the infantry is touched only when one lacks it.
pub fn number_new_squads(inf: Option<ResMut<Infantry>>) {
    let Some(mut inf) = inf else { return };
    if inf.squads.iter().any(|q| q.side == Side::Player && !q.ward && q.num == 0) {
        inf.number_squads();
    }
}

/// A squad's name that only says it is a squad: "Squadra N", or "Squadra" alone (the campaign's mixed squad,
/// crate::campaign::barracks::squad_name); it follows the squad's number, so the cards show «Squadra 3», not
/// «Squadra» (the director's photo, 2026-12-22).
pub fn plain_name(name: &str) -> bool {
    name == "Squadra" || name.strip_prefix("Squadra ").is_some_and(|t| t.parse::<u32>().is_ok())
}

/// What a squad's men fire at by themselves under its order ([`Squad::only`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FireOnly {
    /// Anyone, as their posture says.
    #[default]
    Any,
    /// Only who is in the squad's sector, however close (the sniper's "Copri il settore").
    Sector,
    /// Only vehicles (the anti-tank's "Agguato ai mezzi").
    Vehicles,
}

/// Whom an order's arrow points at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MarkTo {
    /// A raider (squad, man).
    Foe((usize, usize)),
    /// A squad of ours.
    Squad(usize),
}

/// The mark an order leaves on the ground while it lasts (the orders' table's `mark`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OrderMark {
    /// Where they go, metres.
    Point(Vec2),
    /// From the squad to whom the order is about.
    Arrow(MarkTo),
    /// The fan they hold: its apex, bearing, width (radians) and depth (metres).
    Sector {
        /// The apex, where they go.
        at: Vec2,
        /// The bearing (0 along +z, as the dragged arrow).
        face: f32,
        /// The width, radians.
        arc: f32,
        /// The depth, metres.
        depth: f32,
    },
}

/// How fast a man's weapon turns to what he aims at, radians a second: half a turn in `aim_max_s`.
pub fn aim_rate(c: &crate::systems::combat::CombatCfg) -> f32 {
    std::f32::consts::PI / c.aim_max_s.max(1e-3)
}

/// The seconds a man takes to aim at a target `turn` radians off where his weapon points, it lowered (`aim_raise_s`
/// to raise it, at the same time as he turns): at most `aim_max_s`, half a turn.
pub fn aim_time(c: &crate::systems::combat::CombatCfg, turn: f32) -> f32 {
    ((turn.abs() - c.aim_ready_deg.to_radians()).max(0.0) / aim_rate(c)).max(c.aim_raise_s)
}

/// An angle into -π..π.
fn wrap(a: f32) -> f32 {
    crate::systems::tank::ang_diff(0.0, a)
}

/// A round one of our men fired (the anti-tank man's rocket, crate::systems::jobs): who (squad, man), what at, and
/// how it is drawn while it leaves his hands ([`crate::horde::fire::Show`]: held till his fire frame, then out of his
/// tube's muzzle, src/presentation/soldier_model.rs). Only the drawing: it flies as the rules say.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct FiredBy {
    /// Who fired it: (squad, man) in [`Infantry::squads`].
    pub by: (usize, usize),
    /// What he fired at.
    pub to: Vec3,
    /// See the type.
    pub show: crate::horde::fire::Show,
}

/// The infantry on the map: the squads, the grid they walk on, the squad the player has selected.
#[derive(Resource, Clone, Debug)]
pub struct Infantry {
    /// The squads.
    pub squads: Vec<Squad>,
    /// The walkable surface, read again where the world changes.
    pub nav: NavGrid,
    /// The squad the player commands, chosen in the tactical pause.
    pub selected: Option<usize>,
    /// The radio's reach past the tank's ring ([`crate::systems::jobs`] sets it each step).
    pub links: RadioLinks,
}

/// The radio's reach past the tank's ring (js loadout.js `heardAt`): the radio operators linked to the tank and their
/// own ring, and the roles heard anywhere (scouts and snipers).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RadioLinks {
    /// The linked operators, metres.
    pub relays: Vec<Vec2>,
    /// Each one's ring, metres.
    pub op_range: f32,
    /// Roles (indices in `[[role]]`) that get the orders out of any ring.
    pub anywhere: Vec<usize>,
}

impl Infantry {
    /// The tank's squad, `cfg.squad`, spawned behind a tank at `tank_pos` heading `heading`. Errors name a role that
    /// is not in `roles`.
    pub fn spawn(map: &VoxelMap, cfg: &InfantryCfg, roles: &[RoleDef], pc: &PathCfg, tank_pos: Vec2, heading: f32) -> Result<Self, String> {
        let nav = NavGrid::from_map(map, pc);
        let back = tank_pos - Vec2::new(heading.sin(), heading.cos()) * cfg.spawn_behind_m;
        let ref_y = ground_ref(&nav, pc, map, back);
        let mut soldiers: Vec<Soldier> = Vec::new();
        for (i, id) in cfg.squad.iter().enumerate() {
            let role = roles.iter().position(|r| &r.id == id).ok_or_else(|| format!("il ruolo {id} non c'è tra i [[role]]"))?;
            let pos = spot_near(&nav, pc, map, back, ref_y, i, cfg, &soldiers).unwrap_or_else(|| dry_near(&nav, pc, back).unwrap_or(back));
            // his health his role's share of a soldier's (the powered armour's 150%, design/ratti-nuove-unita.md §2)
            let mut man = Soldier::new(role, pos, ground_y(map, pos), heading, cfg.hp * roles[role].hp_k);
            // his face by his squad, place and role: the same every run (the campaign's men by their names instead)
            man.face = crate::presentation::portrait::face_seed(&[1, i as u64, role as u64]);
            soldiers.push(man);
        }
        let mut squad = Squad::new(Side::Player, soldiers);
        squad.name = "Squadra 1".into();
        squad.num = 1;
        Ok(Self { squads: vec![squad], nav, selected: None, links: RadioLinks::default() })
    }

    /// A band of `n` men of role `role` with `hp` each round `centre` (metres), on the side `side`, spread as the tank's
    /// squad is behind the tank; returns its index. Errors name a role that is not in `roles`.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_band(
        &mut self,
        map: &VoxelMap,
        cfg: &InfantryCfg,
        roles: &[RoleDef],
        pc: &PathCfg,
        centre: Vec2,
        role: &str,
        n: usize,
        hp: f32,
        side: Side,
    ) -> Result<usize, String> {
        let r = roles.iter().position(|d| d.id == role).ok_or_else(|| format!("il ruolo {role} non c'è tra i [[role]]"))?;
        let ref_y = ground_ref(&self.nav, pc, map, centre);
        let mut soldiers: Vec<Soldier> = Vec::new();
        for i in 0..n {
            let pos = spot_near(&self.nav, pc, map, centre, ref_y, i, cfg, &soldiers).unwrap_or_else(|| dry_near(&self.nav, pc, centre).unwrap_or(centre));
            let mut man = Soldier::new(r, pos, ground_y(map, pos), 0.0, hp);
            man.face = crate::presentation::portrait::face_seed(&[self.squads.len() as u64 + 1, i as u64, r as u64]);
            soldiers.push(man);
        }
        let mut squad = Squad::new(side, soldiers);
        squad.name = match side {
            Side::Player => {
                squad.num = self.free_number();
                format!("Squadra {}", squad.num)
            }
            Side::Raider => "Predoni".into(),
        };
        self.squads.push(squad);
        Ok(self.squads.len() - 1)
    }

    /// The lowest number no squad of ours holds (a squad of ours with a man alive, not a ward): the next squad made
    /// takes it.
    pub fn free_number(&self) -> u32 {
        let held: Vec<u32> = self.squads.iter().filter(|q| q.side == Side::Player && !q.ward && q.num > 0 && q.soldiers.iter().any(Soldier::alive)).map(|q| q.num).collect();
        (1..).find(|n| !held.contains(n)).unwrap_or(1)
    }

    /// Squad `s`'s number, the one every display shows (the card, the command mode's badge, the minimap, the order
    /// menu, the radio): the number it was given when made ([`Squad::num`]); one never numbered (a test's) counts
    /// among ours.
    pub fn number(&self, s: usize) -> usize {
        match self.squads.get(s) {
            Some(q) if q.num > 0 => q.num as usize,
            _ => self.ours().iter().position(|&o| o == s).map_or(s + 1, |k| k + 1),
        }
    }

    /// Our squads with no number yet get one, the lowest free, in their order; one whose name is the plain
    /// "Squadra N" takes its number's (a squad made outside [`Self::spawn_band`]: the campaign's, a regroup's).
    pub fn number_squads(&mut self) {
        for s in 0..self.squads.len() {
            let q = &self.squads[s];
            if q.side != Side::Player || q.ward || q.num > 0 {
                continue;
            }
            let n = self.free_number();
            let q = &mut self.squads[s];
            q.num = n;
            if !q.named && plain_name(&q.name) {
                q.name = format!("Squadra {n}");
            }
        }
    }

    /// Squad `s` takes number `n` (a squad carried into a new sector keeps its own, crate::campaign::squads); a plain
    /// "Squadra N" name follows it.
    pub fn set_number(&mut self, s: usize, n: u32) {
        let Some(q) = self.squads.get_mut(s).filter(|_| n > 0) else { return };
        q.num = n;
        if !q.named && plain_name(&q.name) {
            q.name = format!("Squadra {n}");
        }
    }

    /// Our squad numbered `n` (the number keys, Alt+N), if it has a man alive.
    pub fn by_number(&self, n: usize) -> Option<usize> {
        self.ours().into_iter().find(|&s| self.number(s) == n && self.squads[s].soldiers.iter().any(Soldier::alive))
    }

    /// The player's squads in the order of their cards and number keys.
    pub fn ours(&self) -> Vec<usize> {
        // a squad left with nobody by a regroup keeps its place, empty (presentation/cards.rs): it is no squad of ours
        (0..self.squads.len()).filter(|&s| self.squads[s].side == Side::Player && !self.squads[s].ward && !self.squads[s].soldiers.is_empty()).collect()
    }

    /// The squads picked, first [`selected`](Self::selected) (js `selectedSquads`: the living ones).
    pub fn picked(&self) -> Vec<usize> {
        let mut out: Vec<usize> = self.selected.into_iter().collect();
        out.extend((0..self.squads.len()).filter(|&s| self.squads[s].picked && Some(s) != self.selected));
        out.retain(|&s| self.squads[s].soldiers.iter().any(Soldier::alive));
        out
    }

    /// Picks squad `s`, alone or with `add` (Shift) beside those picked (js ordermenu.js `selectSquad`); `None` with no
    /// `add` drops every pick. The caller has checked the radio.
    pub fn pick(&mut self, s: Option<usize>, add: bool) {
        if !add {
            for q in &mut self.squads {
                q.picked = false;
            }
            self.selected = None;
        }
        let Some(s) = s.filter(|&s| s < self.squads.len() && !self.squads[s].ward) else { return };
        self.squads[s].picked = true;
        if self.selected.is_none_or(|f| !self.squads.get(f).is_some_and(|q| q.picked)) {
            self.selected = Some(s);
        }
    }

    /// Whether squad `s` hears the radio from the tank at `tank_pos`: a squad of the player with one of its living men
    /// within `radio_range_m`, or within a linked radio operator's ring, or a scout or a sniper (js `heardAt`).
    pub fn in_radio(&self, s: usize, tank_pos: Vec2, cfg: &InfantryCfg) -> bool {
        let l = &self.links;
        self.squads.get(s).is_some_and(|q| {
            q.side == Side::Player
                && q.soldiers.iter().any(|m| {
                    m.alive() && (m.pos.distance(tank_pos) <= cfg.radio_range_m || l.anywhere.contains(&m.role) || l.relays.iter().any(|r| r.distance(m.pos) <= l.op_range))
                })
        })
    }

    /// Gives squad `s` an order at `at` (metres): the spots, then each man's path. `threat` is the direction of the
    /// enemy to take cover from, when there is one (P5). Returns how many men got a spot with cover.
    #[allow(clippy::too_many_arguments)]
    pub fn order(&mut self, map: &VoxelMap, s: usize, kind: OrderKind, at: Vec2, threat: Option<Vec2>, cfg: &InfantryCfg, pc: &PathCfg) -> usize {
        self.nav.refresh(map, pc);
        // A plain order (the quick paths, "Seguimi") ends any other the squad had (orders.rs).
        if let Some(q) = self.squads.get_mut(s) {
            (q.task, q.sector, q.quiet_leg) = (Task::Free, None, false);
            q.stops.clear();
        }
        self.order_on_grid(s, kind, at, threat, cfg, pc)
    }

    /// [`order`](Self::order) on the grid as it is (the orders' upkeep, the tests).
    pub fn order_on_grid(&mut self, s: usize, kind: OrderKind, at: Vec2, threat: Option<Vec2>, cfg: &InfantryCfg, pc: &PathCfg) -> usize {
        let Some(squad) = self.squads.get_mut(s) else { return 0 };
        squad.order = Some((kind, at));
        squad.trail.clear();
        // Only the men on their feet: those aboard go where their vehicle goes (transport.rs); not one on an order of
        // his own (crate::systems::orders::Solo).
        let alive: Vec<usize> = (0..squad.soldiers.len()).filter(|&i| squad.soldiers[i].afoot() && squad.soldiers[i].solo.is_none()).collect();
        let picked = order_spots(&self.nav, kind, at, threat, alive.len(), cfg, pc);
        let covered = picked.iter().filter(|p| p.1 > 0).count();
        let spots: Vec<Vec2> = picked.into_iter().map(|p| p.0).collect();
        // Each spot to the man nearest it, nearest pairs first.
        let mut free: Vec<usize> = alive.clone();
        let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
        for (si, sp) in spots.iter().enumerate() {
            for &m in &alive {
                pairs.push((squad.soldiers[m].pos.distance(*sp), si, m));
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut taken = vec![false; spots.len()];
        let mut assigned: Vec<(usize, Vec2)> = Vec::new();
        for (_, si, m) in pairs {
            if taken[si] || !free.contains(&m) {
                continue;
            }
            taken[si] = true;
            free.retain(|&f| f != m);
            assigned.push((m, spots[si]));
        }
        // One search for the squad, as far as a player's order needs (`order_max_nodes`): its first man's; each man
        // near him walks that way to his own spot, one farther off searches his own.
        let far = PathCfg { max_nodes: pc.order_max_nodes.max(pc.max_nodes), ..pc.clone() };
        let mut lead: Option<(Vec2, VecDeque<Vec2>)> = None;
        for (m, spot) in assigned {
            let man = &mut squad.soldiers[m];
            match &lead {
                Some((lp, way)) if man.pos.distance(*lp) <= pc.share_m && way.len() > 1 => man.follow(way, spot),
                _ => {
                    man.no_way = None;
                    man.go_to(&self.nav, &far, spot);
                    if lead.is_none() && !man.path.is_empty() {
                        lead = Some((man.pos, man.path.clone()));
                    }
                }
            }
            (man.fdest, man.march_k) = (Some(spot), 1.0);
        }
        covered
    }

    /// One fixed step: the grid follows the world, every living man walks, the men keep apart, each one at rest takes
    /// the cover where he stands.
    pub fn step(&mut self, map: &VoxelMap, cfg: &InfantryCfg, roles: &[RoleDef], pc: &PathCfg, dt: f32) {
        self.nav.refresh(map, pc);
        self.walk_all(cfg, roles, pc, |p| ground_y(map, p), dt);
        self.lie_inside(map, cfg, dt);
    }

    /// The dead who fell inside a building (still marked with the place they held, which the building has let go:
    /// garrison.rs counts the living only): each lies on the floor under him ([`floor_under`]: a storey's slab or a
    /// roof, never the roof over him nor the ground under it), goes down when that slab gives way, and his time dead runs
    /// as anyone's, so his weapon leaves his hand and his body goes when the others' do. (The dead in the open are
    /// [`Self::walk_all`]'s, on the column's top.)
    fn lie_inside(&mut self, map: &VoxelMap, cfg: &InfantryCfg, dt: f32) {
        for man in self.squads.iter_mut().flat_map(|q| q.soldiers.iter_mut()) {
            if man.alive() || man.aboard != Aboard::Foot || man.held.is_none() {
                continue;
            }
            let g = floor_under(map, man.pos, man.y);
            man.y = if g < man.y { (man.y - cfg.corpse_fall_m_s * dt).max(g) } else { g };
            man.dead_s += dt;
        }
    }

    /// [`step`](Self::step) on the grid as it is, `ground` the height of the ground at a point: every living man walks,
    /// the men keep apart, each one at rest takes the cover where he stands.
    pub fn walk_all(&mut self, cfg: &InfantryCfg, roles: &[RoleDef], pc: &PathCfg, ground: impl Fn(Vec2) -> f32, dt: f32) {
        // how long each has stood still: his place against where he stood at the start of the last step
        for m in self.squads.iter_mut().flat_map(|q| q.soldiers.iter_mut()) {
            m.still_s = if m.pos.distance_squared(m.prev) > 1e-6 { 0.0 } else { m.still_s + dt };
        }
        let nav = &self.nav;
        for squad in &mut self.squads {
            let (side, pace, retreat, recon_all) = (squad.side, squad.pace, squad.task == Task::Retreat, matches!(squad.task, Task::Recon { .. }));
            // The men aboard are put where their vehicle is by transport.rs; a man in a building walks across its floor
            // to his place (js unitstep.js:34, `garrisonSlide`).
            for man in squad.soldiers.iter_mut().filter(|m| m.afoot()) {
                let Some(h) = man.held.as_mut() else { continue };
                man.prev = man.pos;
                man.path.clear();
                if let Some(g) = h.go {
                    let (d, st) = (g - man.pos, cfg.speed * 0.8 * dt);
                    if d.length() <= st {
                        (man.pos, h.go) = (g, None);
                    } else {
                        man.pos += d / d.length() * st;
                        man.heading = d.x.atan2(d.y);
                    }
                }
                man.y = h.y;
                (man.cover, man.crouch) = (2, false);
            }
            for man in squad.soldiers.iter_mut().filter(|m| m.afoot() && m.held.is_none()) {
                man.prev = man.pos;
                man.climber = roles.get(man.role).is_some_and(|r| r.climb);
                let speed = walk_speed(cfg, roles, side, pace, retreat, recon_all, man);
                man.walk(nav, pc, cfg, speed, dt);
            }
            // Keep apart: a pair too close each step half the overlap away, onto ground a step from where they stand.
            let n = squad.soldiers.len();
            for i in 0..n {
                for j in i + 1..n {
                    let (a, b) = (&squad.soldiers[i], &squad.soldiers[j]);
                    if !a.afoot() || !b.afoot() || a.held.is_some() || b.held.is_some() || a.climbing.is_some() || b.climbing.is_some() {
                        continue;
                    }
                    // a man on an order of his own walking by passes his mates standing: they are not shoved along his
                    // way (crate::systems::orders::Solo, design/soldati.md §5 «Un uomo solo»)
                    let by = |w: &Soldier, s: &Soldier| w.solo.is_some() && w.moving() && !s.moving();
                    if by(a, b) || by(b, a) {
                        continue;
                    }
                    let d = b.pos - a.pos;
                    let len = d.length();
                    if len >= cfg.separation_m {
                        continue;
                    }
                    let dir = if len > 1e-4 { d / len } else { Vec2::new((i as f32).cos(), (i as f32).sin()) };
                    let push = dir * (cfg.separation_m - len) * 0.5;
                    let (pa, pb) = (a.pos - push, b.pos + push);
                    if nav_ok(nav, pc, a.pos, pa) {
                        squad.soldiers[i].pos = pa;
                    }
                    if nav_ok(nav, pc, squad.soldiers[j].pos, pb) {
                        squad.soldiers[j].pos = pb;
                    }
                }
            }
            for man in squad.soldiers.iter_mut().filter(|m| m.afoot() && m.held.is_none()) {
                if man.climbing.is_some() {
                    (man.cover, man.crouch) = (0, false);
                    continue;
                }
                man.y = ground(man.pos);
                if man.path.is_empty() {
                    man.cover = nav.cell_at(man.pos).map_or(0, |c| nav.cover_at(c, None, pc));
                    man.crouch = man.cover > 0;
                } else {
                    man.crouch = false;
                }
            }
            // the dead lie where they fell and go down with the ground under them (the crater of the blast that
            // killed them, a slab that gave way); rubble poured over one leaves him on top of it
            for man in squad.soldiers.iter_mut() {
                if man.alive() {
                    man.dead_s = 0.0;
                } else if man.aboard == Aboard::Foot && man.held.is_none() {
                    let g = ground(man.pos);
                    man.y = if g < man.y { (man.y - cfg.corpse_fall_m_s * dt).max(g) } else { g };
                    man.dead_s += dt;
                }
            }
        }
    }
}

/// How large the men are drawn, against their bodies ([`InfantryCfg::body_r_m`]), set as the values are read
/// ([`crate::config::GameConfig`]) from `soldier_model.fig_scale` and `soldier_model.real_h_m`.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    /// Every figure this many times its metres.
    pub k: f32,
    /// By role (an index in `[[role]]`): how tall his model stands, metres, before `k`; a role past the end, or at 0,
    /// has an ordinary man's body.
    pub h_m: Vec<f32>,
}

impl Default for Drawn {
    fn default() -> Self {
        Self { k: 1.0, h_m: Vec::new() }
    }
}

impl InfantryCfg {
    /// How tall and how wide (half) man `m`'s figure is drawn, metres.
    ///
    /// ```
    /// use bevy::math::Vec2;
    /// # let cfg = rustline::config::GameConfig::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml").as_ref()).unwrap();
    /// use rustline::systems::infantry::Soldier;
    /// let man = Soldier::new(0, Vec2::ZERO, 0.0, 0.0, 100.0);
    /// let (h, r) = cfg.infantry.figure(&man);
    /// let k = cfg.soldier_model.fig_scale;
    /// assert_eq!((h, r), (cfg.infantry.body_h_m * k, cfg.infantry.body_r_m * k));
    /// ```
    pub fn figure(&self, m: &Soldier) -> (f32, f32) {
        let h = self.drawn.h_m.get(m.role).copied().filter(|h| *h > 0.0).unwrap_or(self.body_h_m);
        let k = self.drawn.k;
        (h * if m.crouch { self.crouch_k } else { 1.0 } * k, self.body_r_m * h / self.body_h_m.max(1e-3) * k)
    }
}

impl Infantry {
    /// [`Self::struck_at`] for the player's own rounds: a raider is met by his figure as drawn ([`InfantryCfg::figure`];
    /// the director, 2026-12-28: what is seen is what is hit), our men by their bodies.
    pub fn struck_by_ours(&self, p: Vec3, cfg: &InfantryCfg) -> Option<(usize, usize)> {
        let foes = self.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Raider).flat_map(|(s, q)| q.soldiers.iter().enumerate().map(move |(i, m)| (s, i, m)));
        for (s, i, m) in foes.filter(|(_, _, m)| m.afoot()) {
            let (h, r) = cfg.figure(m);
            if m.pos.distance_squared(p.xz()) <= r * r && p.y >= m.y - 0.05 && p.y <= m.y + h {
                return Some((s, i));
            }
        }
        self.struck_at_but(p, cfg, Some(Side::Raider))
    }

    /// The man on his feet whose body (a capsule, [`InfantryCfg::body_r_m`]) holds the point `p` (metres), of either
    /// side: squad and index. What flies through the field stops on him (production/piano-correzioni-collaudo.md B1).
    pub fn struck_at(&self, p: Vec3, cfg: &InfantryCfg) -> Option<(usize, usize)> {
        self.struck_at_but(p, cfg, None)
    }

    /// [`Self::struck_at`], the men of side `spare` left out (a squad's bullets pass its own men: B4).
    pub fn struck_at_but(&self, p: Vec3, cfg: &InfantryCfg, spare: Option<Side>) -> Option<(usize, usize)> {
        let r2 = cfg.body_r_m * cfg.body_r_m;
        for (s, q) in self.squads.iter().enumerate().filter(|(_, q)| Some(q.side) != spare) {
            for (i, m) in q.soldiers.iter().enumerate() {
                if !m.afoot() || m.pos.distance_squared(p.xz()) > r2 {
                    continue;
                }
                let h = cfg.body_h_m * if m.crouch { cfg.crouch_k } else { 1.0 };
                if p.y >= m.y - 0.05 && p.y <= m.y + h {
                    return Some((s, i));
                }
            }
        }
        None
    }
}

impl Soldier {
    /// A man of role `role` (an index in `[[role]]`) standing at `pos`, feet at `y`, facing `heading`, with `hp`.
    pub fn new(role: usize, pos: Vec2, y: f32, heading: f32, hp: f32) -> Self {
        Self {
            role,
            pos,
            prev: pos,
            y,
            still_s: 0.0,
            heading,
            hp,
            max_hp: hp,
            cool: 0.0,
            path: VecDeque::new(),
            dest: None,
            cover: 0,
            crouch: false,
            stuck_s: 0.0,
            short_s: 0.0,
            seen_edits: 0,
            near_s: 0.0,
            repaths: 0,
            no_way: None,
            rejoin: false,
            searches: 0,
            hold: false,
            sup: 0.0,
            sup_quiet: 0.0,
            morale: 0.0,
            morale_max: 0.0,
            calm: 0.0,
            morale_was: 0.0,
            stims: 0.0,
            stims_cd: 0.0,
            pace: 1.0,
            since_go: 0.0,
            fdest: None,
            march_k: 1.0,
            hull_k: 1.0,
            aboard: Aboard::Foot,
            rolling: false,
            job: Default::default(),
            held: None,
            to_bld: None,
            climber: false,
            climbing: None,
            stun_t: f32::NEG_INFINITY,
            solo: None,
            face: 0,
            name: String::new(),
            aim: heading,
            aim_up: 0.0,
            aim_idle: f32::INFINITY,
            dead_s: 0.0,
            fell: Fell::Shot,
            yielded: false,
            hunter: false,
        }
    }

    /// His aim at rest, each fixed step `dt` (the director, 2026-12-19, «A»): a weapon not aimed for `aim_hold_s` is
    /// lowered and comes back to where he faces, and a man on the move not aiming carries it where he goes.
    pub fn aim_rest(&mut self, c: &crate::systems::combat::CombatCfg, dt: f32) {
        self.aim_idle += dt;
        let lowered = self.aim_idle > c.aim_hold_s;
        if lowered {
            self.aim_up = 0.0;
        }
        if lowered || (self.aim_idle > dt * 1.5 && self.moving()) {
            self.aim += crate::systems::tank::ang_diff(self.aim, self.heading).clamp(-aim_rate(c) * dt, aim_rate(c) * dt);
        }
    }

    /// He aims at `to` for one fixed step `dt` (the director, 2026-12-19, «A»: «prima il soldato si gira verso il
    /// bersaglio e va in posa di mira, poi spara»; design/regolamento.md): his weapon turns toward it, half a turn in
    /// `aim_max_s`, and rises, in `aim_raise_s`, both at once. Whether it is on it, within `aim_ready_deg`, and raised:
    /// only then does he fire. Held on the same target he stays on it, and his rate is his weapon's.
    pub fn take_aim(&mut self, to: Vec2, c: &crate::systems::combat::CombatCfg, dt: f32) -> bool {
        let d = to - self.pos;
        let want = if d.length_squared() < 1e-6 { self.aim } else { d.x.atan2(d.y) };
        let k = aim_rate(c) * dt;
        self.aim = wrap(self.aim + crate::systems::tank::ang_diff(self.aim, want).clamp(-k, k));
        self.aim_up = (self.aim_up + dt).min(c.aim_raise_s);
        self.aim_idle = 0.0;
        crate::systems::tank::ang_diff(self.aim, want).abs() <= c.aim_ready_deg.to_radians() && self.aim_up >= c.aim_raise_s - 1e-4
    }

    /// A new spot reached along `path`, another man's way (his core's head's), with no search of his own: the way's
    /// corners, then his spot instead of its end (design/enemy-ai.md §5.2, one path per core).
    pub fn follow(&mut self, path: &VecDeque<Vec2>, spot: Vec2) {
        self.dest = Some(spot);
        self.since_go = 0.0;
        self.path = path.iter().take(path.len().saturating_sub(1)).copied().collect();
        self.path.push_back(spot);
        (self.stuck_s, self.near_s) = (0.0, 0.0);
    }

    /// A new spot: the path to it.
    pub fn go_to(&mut self, nav: &NavGrid, pc: &PathCfg, spot: Vec2) {
        self.dest = Some(spot);
        self.since_go = 0.0;
        // A goal he could not reach a moment ago (or one a little from it) is not searched for again: the way he got
        // ends at the cell nearest it, and walking it or standing at its end a new search would find the same.
        if let Some((goal, left)) = self.no_way
            && left > 0.0
            && spot.distance(goal) < pc.fail_r_m.max(0.3 * self.pos.distance(spot))
        {
            return;
        }
        self.searches += 1;
        (self.seen_edits, self.short_s) = (nav.edits, 0.0);
        let found = nav.search_climbing(self.pos, spot, pc, self.climber);
        self.no_way = match &found {
            Some((_, false)) => Some((spot, pc.fail_wait_s)),
            _ => None,
        };
        self.path = found.map(|(p, _)| VecDeque::from(p)).unwrap_or_default();
        (self.stuck_s, self.near_s) = (0.0, 0.0);
    }

    /// Everything he was making for dropped (a new order, crate::systems::orders::clear): his way, his spot, his slot
    /// on the march, a goal he could not reach a moment ago; he stands where he is.
    pub fn drop_way(&mut self) {
        self.path.clear();
        (self.dest, self.fdest, self.no_way, self.march_k, self.rejoin) = (None, None, None, 1.0, false);
        (self.stuck_s, self.near_s) = (0.0, 0.0);
    }

    /// A new spot chosen afresh (his own place at the end of a march, his cover at a post): the path to it, searched
    /// even if a goal near it was out of reach a moment ago (a march slot against a wall must not keep him from his
    /// cover).
    pub fn go_to_anew(&mut self, nav: &NavGrid, pc: &PathCfg, spot: Vec2) {
        self.no_way = None;
        self.go_to(nav, pc, spot);
    }

    /// One step along the path at `speed` m/s.
    fn walk(&mut self, nav: &NavGrid, pc: &PathCfg, cfg: &InfantryCfg, speed: f32, dt: f32) {
        self.since_go += dt;
        if let Some((_, left)) = &mut self.no_way {
            *left -= dt;
        }
        // On a face he finishes the climb he started, even when his way changed meanwhile (js climbStep); one who is no
        // climber, out of a hole, slower, with his hands.
        if let Some((to, y1)) = self.climbing {
            let rate = if self.climber { cfg.climb_rate } else { cfg.scramble_rate };
            let st = rate * dt * if self.pace < 1.0 { cfg.climb_sup_k } else { 1.0 };
            if (y1 - self.y).abs() > st {
                self.y += (y1 - self.y).signum() * st;
                self.stuck_s = 0.0;
                return;
            }
            (self.pos, self.y, self.climbing) = (to, y1, None);
            if self.path.front().is_some_and(|p| p.distance(to) < 0.75) {
                self.path.pop_front();
            }
            return;
        }
        if self.hold || self.pace <= 0.0 {
            return;
        }
        let Some(&next) = self.path.front() else {
            // His way fell short of his spot and the ground has changed since he searched (a breach, a crater, the
            // director 2026-12-23): `stall_s` after, he searches again, shut in a hole or not.
            match self.no_way {
                Some((goal, _)) if nav.edits != self.seen_edits && self.pos.distance(goal) > cfg.near_end_m => {
                    self.short_s += dt;
                    if self.short_s > cfg.stall_s {
                        let dest = self.dest;
                        self.go_to_anew(nav, pc, goal);
                        self.dest = dest;
                    }
                }
                _ => self.short_s = 0.0,
            }
            return;
        };
        // At the foot (or the lip) of a face taller than a step: he starts the climb (js moveAlong, iteration 56); one
        // who is no climber only up a face out of a hole his way climbs ([`NavGrid::scramble_face`]).
        if let (Some(a), Some(b)) = (nav.cell_at(self.pos), nav.cell_at(next))
            && (self.climber || nav.scramble_face(a, b, pc))
            && (b - a).abs().element_sum() == 1
            && nav.is_climb(a, b, pc)
            && self.pos.distance(next) < nav.cell_m * 0.5 + 0.2
        {
            // against the face, a hand's breadth inside his own cell (whose columns are all under him: a cell's
            // top is its highest column), facing it (js: 0.6 m short of the next corner on its 1 m cells)
            let dir = (b - a).as_vec2();
            self.pos = nav.centre(b) - dir * (nav.cell_m * 0.5 + 0.1);
            self.heading = dir.x.atan2(dir.y);
            self.climbing = Some((nav.centre(b), nav.top_at(b)));
            return;
        }
        let ford = nav.cell_at(self.pos).is_some_and(|c| nav.water[c.x as usize + nav.n[0] * c.y as usize] > pc.ford_m);
        let to = next - self.pos;
        let d = to.length();
        // S1: uphill he slows (the rise to his next point over its distance)
        let grade = nav.cell_at(next).map_or(0.0, |c| (nav.top_at(c) - self.y) / d.max(0.5));
        let up = (1.0 - cfg.slope_k * (grade - cfg.slope_free).max(0.0)).max(cfg.slope_min_k);
        // D1: a dune's soft sand
        let sand = nav.cell_at(self.pos).is_some_and(|c| nav.dune.get(c.x as usize + nav.n[0] * c.y as usize).copied().unwrap_or(false));
        let v = if ford { speed * cfg.ford_k } else { speed } * up * if sand { cfg.sand_k } else { 1.0 };
        let last = self.path.len() == 1;
        if (last && d < cfg.arrive_m) || (!last && d <= v * dt) {
            if !last {
                self.pos = next;
            }
            self.path.pop_front();
            return;
        }
        // A corner others crowd is close enough: he walks on to the next (js moveAlong, `d < 0.6`).
        if !last && d < cfg.crowd_skip_m {
            self.path.pop_front();
            return;
        }
        // Turn toward it, and walk.
        let want = to.x.atan2(to.y);
        let mut dh = (want - self.heading + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        dh = dh.clamp(-cfg.turn_rate * dt, cfg.turn_rate * dt);
        self.heading += dh;
        self.pos += to / d * (v * dt).min(d);
        // Headway, and the end that will not come.
        let end = *self.path.back().unwrap_or(&next);
        if self.pos.distance(end) < cfg.near_end_m {
            self.near_s += dt;
            if self.near_s > cfg.near_end_s {
                self.path.clear();
                return;
            }
        }
        // No headway (pushed, blocked): a step that gains less than `headway_k` of its length counts toward a new way,
        // a good one counts twice as fast back (js moveAlong, `stuckT`).
        let now = self.pos.distance(next);
        if d - now < v * dt * cfg.headway_k {
            self.stuck_s += dt;
        } else {
            self.stuck_s = (self.stuck_s - 2.0 * dt).max(0.0);
        }
        if self.stuck_s > cfg.unstick_s {
            self.stuck_s = 0.0;
            self.repaths += 1;
            let a = self.repaths as f32 * 2.4;
            let spot = self.dest.unwrap_or(end) + Vec2::new(a.cos(), a.sin()) * cfg.unstick_jitter_m;
            let dest = self.dest;
            self.go_to(nav, pc, spot);
            self.dest = dest;
        }
    }
}

/// Metres a second man `man` of a squad of `side` at `pace` walks, the squad falling back on the tank when `retreat`
/// and on its Ricognizione when `recon`: what [`Infantry::walk_all`] walks him at.
pub fn walk_speed(cfg: &InfantryCfg, roles: &[RoleDef], side: Side, pace: Pace, retreat: bool, recon: bool, man: &Soldier) -> f32 {
    // The pace (design/percezione-informazione.md §4.1): the run's speed (`run_k`) × the pace's share, for a squad of
    // ours; the raiders have none. Falling back on the tank they run faster still (js `retreat_speed`).
    let gait_k = match side {
        Side::Player => cfg.run_k * pace.share(cfg),
        _ => 1.0,
    } * if retreat { cfg.retreat_k } else { 1.0 };
    // the scout's Ricognizione at a run, whatever the squad's pace (design/soldati.md §5)
    let recon = side == Side::Player && (recon || matches!(man.solo, Some(super::orders::Solo::Recon { .. })));
    let gait_k = if recon { cfg.run_k * Pace::Run.share(cfg) } else { gait_k };
    // a level's quicker step (js entities.js:69, `rankK(e, 'rank_speed')`; crate::systems::jobs)
    cfg.speed * gait_k * roles.get(man.role).map_or(1.0, |r| r.speed_k) * man.pace * man.march_k * man.hull_k * (1.0 + man.job.speed_b)
}

/// The height of the ground (under any water) at (x, z) metres: the top of the voxel column there.
pub fn ground_y(map: &VoxelMap, p: Vec2) -> f32 {
    let [nx, _, nz] = map.world.dims();
    let ix = ((p.x / map.voxel_m) as isize).clamp(0, nx as isize - 1) as usize;
    let iz = ((p.y / map.voxel_m) as isize).clamp(0, nz as isize - 1) as usize;
    f32::from(map.column(ix, iz).0) * map.voxel_m
}

/// The floor a body lies on at `p` (metres) with its feet at height `y` (metres): where what is under or round its feet
/// is solid (a storey's slab, a roof, the ground, rubble over it), `y` itself, whatever stands over it; where the slab
/// under it went, the first solid below. Water is no floor: the bed under it is. Unlike [`ground_y`] (the column's top)
/// it never lifts a man inside a building onto its roof.
pub fn floor_under(map: &VoxelMap, p: Vec2, y: f32) -> f32 {
    let [nx, ny, nz] = map.world.dims();
    let ix = ((p.x / map.voxel_m) as i32).clamp(0, nx as i32 - 1);
    let iz = ((p.y / map.voxel_m) as i32).clamp(0, nz as i32 - 1);
    let solid = |k: i32| {
        let m = map.world.get(ix, k, iz).0;
        m != 0 && m != map.ids.water
    };
    let mut k = ((y / map.voxel_m).round() as i32).clamp(0, ny as i32);
    if k == 0 || solid(k - 1) || solid(k) {
        return y;
    }
    while k > 0 && !solid(k - 1) {
        k -= 1;
    }
    k as f32 * map.voxel_m
}

/// Whether a soldier at `a` may stand at `b` (a push apart must not take him into a wall or deep water).
fn nav_ok(nav: &NavGrid, pc: &PathCfg, a: Vec2, b: Vec2) -> bool {
    match (nav.cell_at(a), nav.cell_at(b)) {
        (Some(ca), Some(cb)) => ca == cb || nav.line_ok(ca, cb, pc),
        _ => false,
    }
}

/// The spawn spot of soldier `i` round `at`: the first point of the spiral that he can stand in, a step from `at` and
/// at most `spawn_max_dh_m` from its height, not on another soldier.
#[allow(clippy::too_many_arguments)]
fn spot_near(nav: &NavGrid, pc: &PathCfg, map: &VoxelMap, at: Vec2, ref_y: f32, i: usize, cfg: &InfantryCfg, others: &[Soldier]) -> Option<Vec2> {
    let r = cfg.spawn_ring_m + i as f32 * cfg.spawn_ring_step_m;
    // Four rings, then four more for a centre on a building, whose ground lies past its walls (js spotNear: 8 rings).
    for k in 0..96 {
        let a = i as f32 * 2.4 + k as f32 * 0.52;
        let rr = r + (k / 12) as f32 * cfg.spawn_ring_m;
        let p = at + Vec2::new(a.cos(), a.sin()) * rr;
        let Some(c) = nav.cell_at(p) else { continue };
        if !nav.standable(c, pc) || nav.water[c.x as usize + nav.n[0] * c.y as usize] > pc.ford_m {
            continue;
        }
        if (ground_y(map, p) - ref_y).abs() > cfg.spawn_max_dh_m || others.iter().any(|o| o.pos.distance(p) < cfg.separation_m) {
            continue;
        }
        return Some(p);
    }
    None
}

/// The height men called up round `at` stand at (js spotNear): the ground there, or for a centre on something built
/// (a roof, a wall's top) or in water deeper than a ford (a river's bed) the top of the nearest dry bare ground within
/// 12 cells, so that no man is put on the roof, and the men are sought on the bank, not on the bed.
fn ground_ref(nav: &NavGrid, pc: &PathCfg, map: &VoxelMap, at: Vec2) -> f32 {
    let here = ground_y(map, at);
    let Some(c) = nav.cell_at(at) else { return here };
    let i = nav.idx_of(c);
    if nav.made[i] == TOP_GROUND && nav.water[i] <= pc.ford_m {
        return here;
    }
    dry_cell(nav, pc, c).map_or(here, |q| nav.top_at(q))
}

/// The nearest cell to `c` within 12 cells a man stands in dry, on bare ground (not built, no water past a ford).
fn dry_cell(nav: &NavGrid, pc: &PathCfg, c: IVec2) -> Option<IVec2> {
    let mut best: Option<(i32, IVec2)> = None;
    for dz in -12..=12 {
        for dx in -12..=12 {
            let q = c + IVec2::new(dx, dz);
            let d = dx * dx + dz * dz;
            if best.is_some_and(|(bd, _)| d >= bd) || !nav.standable(q, pc) {
                continue;
            }
            let i = nav.idx_of(q);
            if nav.made[i] == TOP_GROUND && nav.water[i] <= pc.ford_m {
                best = Some((d, q));
            }
        }
    }
    best.map(|(_, q)| q)
}

/// Where a man called up round `at` stands when no ring round it has room ([`spot_near`]): the middle of the nearest
/// dry bare cell, never the bed of the river `at` may lie in.
fn dry_near(nav: &NavGrid, pc: &PathCfg, at: Vec2) -> Option<Vec2> {
    dry_cell(nav, pc, nav.cell_at(at)?).map(|q| nav.centre(q))
}

/// Where `n` men given an order of `kind` at `at` will stand, and each spot's cover (0 for a spot without): on a cover
/// order the covered spots first (`threat` the direction to take cover from), the rest on a ring round the point, each
/// moved to the nearest free spot. The order itself ([`Infantry::order_on_grid`]) and its preview (the ghost men,
/// presentation/aids.rs) both read it.
pub fn order_spots(nav: &NavGrid, kind: OrderKind, at: Vec2, threat: Option<Vec2>, n: usize, cfg: &InfantryCfg, pc: &PathCfg) -> Vec<(Vec2, u8)> {
    let mut spots: Vec<(Vec2, u8)> = Vec::new();
    if kind == OrderKind::Cover {
        spots.extend(nav.cover_spots(at, threat, cfg.cover_radius, cfg.cover_gap_m, n, pc));
    }
    for k in spots.len()..n {
        let a = k as f32 / n.max(1) as f32 * std::f32::consts::TAU;
        let want = if n == 1 { at } else { at + Vec2::new(a.sin(), a.cos()) * cfg.ring_m };
        let taken: Vec<Vec2> = spots.iter().map(|p| p.0).collect();
        let p = claim_spot(nav, pc, want, &taken, cfg).unwrap_or(want);
        spots.push((p, 0));
    }
    spots
}

/// The nearest free spot to `want`: rings of `claim_step_m` out to `claim_max_m`, a cell a soldier stands in, at least
/// `claim_gap_m` from the spots already taken (`claimSpot`, squads.js:245-274).
pub fn claim_spot(nav: &NavGrid, pc: &PathCfg, want: Vec2, taken: &[Vec2], cfg: &InfantryCfg) -> Option<Vec2> {
    let free = |p: Vec2| nav.cell_at(p).is_some_and(|c| nav.standable(c, pc)) && taken.iter().all(|t| t.distance(p) >= cfg.claim_gap_m);
    if free(want) {
        return Some(want);
    }
    let rings = (cfg.claim_max_m / cfg.claim_step_m).ceil() as i32;
    for ring in 1..=rings {
        let r = ring as f32 * cfg.claim_step_m;
        let steps = ((std::f32::consts::TAU * r) / cfg.claim_step_m).ceil().max(6.0) as i32;
        for s in 0..steps {
            let a = s as f32 / steps as f32 * std::f32::consts::TAU;
            let p = want + Vec2::new(a.cos(), a.sin()) * r;
            if free(p) {
                return Some(p);
            }
        }
    }
    None
}

#[cfg(test)]
/// The shipped `[infantry]` values, for the unit tests.
pub(crate) fn tests_cfg() -> InfantryCfg {
    tests::shipped_cfg()
}

#[cfg(test)]
/// A path config for the unit tests.
pub(crate) fn tests_pc() -> PathCfg {
    tests::pc()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(super) fn pc() -> PathCfg {
        PathCfg {
            cell_m: 1.0,
            max_step_m: 1.0,
            max_drop_m: 3.0,
            ford_m: 0.12,
            deep_water_m: 1.3,
            ford_cost: 1.5,
            jump_cost: 2.0,
            max_nodes: 12_000,
            order_max_nodes: 250_000,
            share_m: 8.0,
            goal_search: 4,
            cover_min_m: 1.0,
            cover_max_m: 8.0,
            cliff_m: 3.0,
            soft_min: 0.5,
            cover_face: 0.3,
            cover_score_k: 0.8,
            fail_wait_s: 4.0,
            fail_r_m: 8.0,
            climb_max_m: 12.0,
            climb_cost: 1.2,
            pit_max_cells: 600,
            scramble_max_m: 8.0,
            scramble_cost: 3.0,
            pit_grow: 2,
        }
    }

    fn cfg() -> InfantryCfg {
        tests_cfg()
    }

    pub(crate) fn shipped_cfg() -> InfantryCfg {
        InfantryCfg {
            orders: crate::systems::order_table::OrderTable::builtin(),
            squad: vec!["rifle".into()],
            hp: 30.0,
            corpse_fall_m_s: 9.0,
            corpse_stay_s: 90.0,
            corpse_sink_s: 6.0,
            corpse_sink_m: 0.6,
            body_r_m: 0.4,
            body_h_m: 1.8,
            crouch_k: 0.65,
            drawn: Drawn::default(),
            speed: 4.2,
            run_k: 1.25,
            stealth_k: 0.7,
            pace_k: [1.0, 0.6, 0.35, 0.2],
            run_acc: 0.7,
            posture_memory_s: 8.0,
            retreat_k: 1.25,
            watch_arc_deg: 90.0,
            watch_acc: 1.15,
            sector_close_m: 10.0,
            ambush_trigger: 0.6,
            ambush_reveal_m: 8.0,
            ambush_bonus: 1.6,
            ambush_bonus_s: 4.0,
            order_tick_s: 1.2,
            attack_reach_k: 0.9,
            repath_s: 2.5,
            suppress_stand_k: 0.75,
            escort_back_m: 5.0,
            retreat_off_m: 4.0,
            retreat_foes_m: 45.0,
            retreat_alive: 0.5,
            retreat_odds: 2.5,
            ford_k: 0.55,
            slope_free: 0.0,
            slope_k: 0.0,
            slope_min_k: 1.0,
            sand_k: 1.0,
            climb_rate: 1.1,
            spawn_behind_m: 6.0,
            spawn_ring_m: 1.5,
            spawn_ring_step_m: 0.3,
            spawn_max_dh_m: 1.0,
            arrive_m: 0.35,
            turn_rate: 10.0,
            unstick_s: 1.6,
            unstick_jitter_m: 0.75,
            headway_k: 0.25,
            crowd_skip_m: 0.6,
            climb_sup_k: 0.5,
            scramble_rate: 0.5,
            stall_s: 3.0,
            near_end_m: 2.5,
            near_end_s: 1.2,
            separation_m: 0.8,
            ring_m: 1.6,
            claim_step_m: 0.7,
            claim_max_m: 14.0,
            claim_gap_m: 0.65,
            cover_radius: 5,
            cover_gap_m: 1.4,
            radio_range_m: 28.0,
            form: FormationCfg {
                gap_m: 1.8,
                sq_gap_m: 9.0,
                lead_m: 1.8,
                radio_k: 0.55,
                catch_m: 8.0,
                catch_k: 1.3,
                join_m: 7.0,
                lead_k: 0.85,
                wait_lag_m: 3.0,
                wait_k: 0.4,
                body: 1,
                file_gap_m: 1.4,
                body_step_m: 1.1,
                posts: 1,
                escort_off_m: 2.4,
                escort_gap_m: 1.5,
                escort_stack_m: 3.4,
                escort_cover_m: 6.0,
                escort_settle_s: 1.2,
                march_tick_s: 0.5,
                escort_tick_s: 0.4,
                slot_m: 0.8,
                trail_step_m: 0.5,
                busy_s: 6.0,
                foe_m: 60.0,
                moved_m: 0.6,
                turned_rad: 0.12,
                redest_m: 1.1,
                redest_s: 1.0,
                dest_off_m: 1.5,
                line_back_m: 3.0,
            },
            ride: RideCfg {
                faction_kinds: Vec::new(),
                faction_model: Default::default(),
                kinds: vec!["jeep".into(), "htrack".into()],
                seats_at: [
                    ("jeep".to_string(), vec![[0.32, 0.02], [-0.4, -1.15], [0.4, -1.15], [-0.32, 0.02]]),
                    ("htrack".to_string(), vec![[-0.62, -0.4], [0.62, -0.4], [-0.62, -1.1], [0.62, -1.1], [-0.62, -1.8], [0.62, -1.8]]),
                ]
                .into_iter()
                .collect(),
                floor_m: [("jeep".to_string(), 0.53), ("htrack".to_string(), 0.78)].into_iter().collect(),
                model: [("jeep".to_string(), "models/unit_jeep.glb".to_string()), ("htrack".to_string(), "models/unit_htrack.glb".to_string())].into_iter().collect(),
                unload_off_m: 1.6,
                board_back_m: 1.2,
                dismount_off_m: 1.1,
                pick_m: 1.5,
                board_repath_s: 2.0,
                ride_repath_s: 1.5,
                low_k: 0.72,
                park_m: 3.0,
                goal_move_m: 3.0,
                place_m: 5.0,
                aim_tol_deg: 10.0,
                thrown_hurt: 0.0,
                attack_close: 0.8,
                follow_back_m: 6.0,
                follow_side_m: 6.0,
            },
            garrison: GarrisonCfg::js(),
        }
    }

    #[test]
    fn a_soldier_walks_his_path_turns_toward_it_and_stops_at_its_end() {
        let nav = NavGrid::flat(30, 1.0);
        let mut s = Soldier::new(0, Vec2::new(2.5, 2.5), 1.0, 0.0, 30.0);
        s.go_to(&nav, &pc(), Vec2::new(20.5, 2.5));
        let mut t = 0.0;
        while !s.path.is_empty() && t < 10.0 {
            s.walk(&nav, &pc(), &cfg(), 5.25, 1.0 / 60.0);
            t += 1.0 / 60.0;
        }
        assert!(s.path.is_empty(), "arrived");
        assert!(s.pos.distance(Vec2::new(20.5, 2.5)) < 2.5, "at his spot: {}", s.pos);
        assert!(t < 18.0 / 5.25 + 0.2, "at run speed: {t} s");
        assert!((s.heading - std::f32::consts::FRAC_PI_2).abs() < 0.05, "facing +x: {}", s.heading);
    }

    #[test]
    fn a_climber_scales_a_rock_face_at_climb_rate_a_wall_or_a_taller_face_stops_him() {
        // Arrange: a natural face 7 m tall at x = 10 (the raiders' sniper, js iteration 56).
        let mut nav = NavGrid::flat(20, 1.0);
        for z in 0..20 {
            for x in 10..20 {
                nav.top[x + 20 * z] = 8.0;
            }
        }
        let (pc, cfg) = (pc(), cfg());
        let goal = Vec2::new(15.5, 5.5);
        let mut other = Soldier::new(0, Vec2::new(5.5, 5.5), 1.0, 0.0, 30.0);
        other.go_to(&nav, &pc, goal);
        let mut s = Soldier::new(0, Vec2::new(5.5, 5.5), 1.0, 0.0, 30.0);
        s.climber = true;
        s.go_to(&nav, &pc, goal);
        // Act: he walks to the foot and up.
        let (mut t, mut on_face) = (0.0, 0.0);
        while !s.path.is_empty() && t < 30.0 {
            s.walk(&nav, &pc, &cfg, 4.2, 0.1);
            if s.climbing.is_some() {
                on_face += 0.1;
            } else {
                s.y = nav.top_at(nav.cell_at(s.pos).unwrap());
            }
            t += 0.1;
        }
        // Assert: the face is his way, climbed at climb_rate; the others' way stops at its foot.
        assert!(other.path.back().is_some_and(|p| p.x < 10.0), "no climber: {:?}", other.path);
        assert!(s.pos.distance(goal) < 1.0 && (s.y - 8.0).abs() < 1e-3, "on top: {} at {}", s.pos, s.y);
        assert!((on_face - 7.0 / cfg.climb_rate).abs() < 0.3, "7 m at {} m/s: {on_face} s", cfg.climb_rate);
        // A built wall is no rock face, and a face over climb_max_m is too tall.
        nav.made.iter_mut().for_each(|m| *m = crate::systems::pathing::TOP_HARD);
        let (p, _) = nav.search_climbing(Vec2::new(5.5, 5.5), goal, &pc, true).unwrap();
        assert!(p.last().unwrap().x < 10.0, "a wall: {p:?}");
        nav.made.iter_mut().for_each(|m| *m = crate::systems::pathing::TOP_GROUND);
        nav.top.iter_mut().filter(|h| **h > 1.0).for_each(|h| *h = 1.0 + pc.climb_max_m + 1.0);
        let (p, _) = nav.search_climbing(Vec2::new(5.5, 5.5), goal, &pc, true).unwrap();
        assert!(p.last().unwrap().x < 10.0, "too tall: {p:?}");
        // Nor is an obstacle stamped on the ground (a row of trees, cover 0) a face.
        nav.top.iter_mut().for_each(|h| *h = 1.0);
        nav.stamp(Vec2::new(10.5, 10.0), Vec2::new(1.0, 20.0), 0.0, 6.0, 0);
        let (p, _) = nav.search_climbing(Vec2::new(5.5, 5.5), goal, &pc, true).unwrap();
        assert!(p.last().unwrap().x < 10.0, "a row of trees: {p:?}");
    }

    #[test]
    fn a_goal_he_could_not_reach_is_not_searched_for_again_for_a_while() {
        // Iteration 191: a closed wall at x = 10; the goal beyond it is out of reach.
        let mut nav = NavGrid::flat(20, 1.0);
        for z in 0..20 {
            nav.top[10 + 20 * z] = 4.0;
        }
        let (pc, cfg) = (pc(), cfg());
        let mut s = Soldier::new(0, Vec2::new(5.5, 5.5), 1.0, 0.0, 30.0);
        s.go_to(&nav, &pc, Vec2::new(15.5, 5.5));
        assert_eq!(s.searches, 1);
        assert!(s.path.back().is_some_and(|p| p.x < 10.0), "his way ends on this side of the wall: {:?}", s.path);
        // Asked again at every think, for the same goal or one moved a little: no search, the new spot kept.
        for k in 0..30 {
            s.walk(&nav, &pc, &cfg, 5.25, 0.1);
            s.go_to(&nav, &pc, Vec2::new(15.5, 5.5 + (k % 3) as f32));
        }
        assert_eq!(s.searches, 1, "3 s of thinks, no search again");
        assert_eq!(s.dest, Some(Vec2::new(15.5, 7.5)));
        // A goal far from it is searched for at once.
        s.go_to(&nav, &pc, Vec2::new(2.5, 15.5));
        assert_eq!(s.searches, 2, "another goal");
        // That one is reached: the next ask searches again, and so does the first goal once the wait is over.
        s.go_to(&nav, &pc, Vec2::new(15.5, 5.5));
        assert_eq!(s.searches, 3);
        s.go_to(&nav, &pc, Vec2::new(15.5, 5.5));
        assert_eq!(s.searches, 3, "out of reach again: waits");
        for _ in 0..41 {
            s.walk(&nav, &pc, &cfg, 5.25, 0.1);
        }
        s.go_to(&nav, &pc, Vec2::new(15.5, 5.5));
        assert_eq!(s.searches, 4, "after fail_wait_s it tries again");
    }

    #[test]
    fn a_plain_go_rings_the_click_and_spots_are_apart() {
        let nav = NavGrid::flat(30, 1.0);
        let mut spots = Vec::new();
        for _ in 0..4 {
            let p = claim_spot(&nav, &pc(), Vec2::new(15.0, 15.0), &spots, &cfg()).unwrap();
            spots.push(p);
        }
        for (i, a) in spots.iter().enumerate() {
            for b in &spots[i + 1..] {
                assert!(a.distance(*b) >= 0.65, "{a} {b}");
            }
            assert!(a.distance(Vec2::new(15.0, 15.0)) < 2.0, "near the click: {a}");
        }
    }

    #[test]
    fn a_free_spot_avoids_deep_water() {
        let mut nav = NavGrid::flat(30, 1.0);
        for z in 0..30 {
            for x in 10..20 {
                nav.water[x + 30 * z] = 2.0;
            }
        }
        let p = claim_spot(&nav, &pc(), Vec2::new(15.0, 15.0), &[], &cfg()).unwrap();
        assert!(p.x < 10.0 || p.x >= 20.0, "on a bank: {p}");
    }

    #[test]
    fn x_cycles_the_three_fire_rules_and_n_the_four_paces_apart() {
        // Arrange, act: from Fuoco libero round the three (js squads.js POSTURES, nextOf), and from the run round the four.
        let mut p = Posture::Free;
        let mut seen = Vec::new();
        for _ in 0..3 {
            seen.push((p, p.roe()));
            p = p.next();
        }
        let mut q = Pace::Run;
        let mut paces = Vec::new();
        for _ in 0..4 {
            paces.push(q);
            q = q.next();
        }
        // Assert
        assert_eq!(p, Posture::Free, "round again");
        assert_eq!(seen, vec![(Posture::Free, Roe::Free), (Posture::Return, Roe::Return), (Posture::Hold, Roe::Hold)]);
        assert_eq!((q, paces), (Pace::Run, vec![Pace::Run, Pace::Walk, Pace::Slow, Pace::Crawl]), "round again");
        assert_eq!((Posture::default(), Pace::default()), (Posture::Free, Pace::Walk), "a new squad walks and fires freely");
    }

    #[test]
    fn a_key_picks_one_squad_and_shift_adds_the_others() {
        // Arrange: three squads of ours, a raider band between them.
        let man = |x: f32| Soldier::new(0, Vec2::new(x, 2.5), 1.0, 0.0, 30.0);
        let mut inf = Infantry {
            squads: vec![
                Squad::new(Side::Player, vec![man(1.5)]),
                Squad::new(Side::Raider, vec![man(9.5)]),
                Squad::new(Side::Player, vec![man(3.5)]),
                Squad::new(Side::Player, vec![man(5.5)]),
            ],
            nav: NavGrid::flat(12, 1.0),
            selected: None,
            links: Default::default(),
        };
        assert_eq!(inf.ours(), vec![0, 2, 3], "the cards' order");
        // Act, assert: one, then two more with Shift, then one alone again.
        inf.pick(Some(2), false);
        assert_eq!((inf.selected, inf.picked()), (Some(2), vec![2]));
        inf.pick(Some(0), true);
        inf.pick(Some(3), true);
        assert_eq!((inf.selected, inf.picked()), (Some(2), vec![2, 0, 3]), "the first stays first");
        inf.pick(Some(3), false);
        assert_eq!((inf.selected, inf.picked()), (Some(3), vec![3]));
        // A fallen squad is not among the picked; nothing picked drops them all.
        inf.squads[3].soldiers[0].hp = 0.0;
        assert!(inf.picked().is_empty(), "nobody answers");
        inf.pick(None, false);
        assert_eq!(inf.selected, None);
        assert!(inf.squads.iter().all(|q| !q.picked));
    }

    #[test]
    fn a_slow_squad_walks_at_its_pace_k_of_the_run_where_a_running_one_walks_at_the_run() {
        // Arrange: two men side by side, each in his own squad, sent 20 m along x.
        let (pc, cfg) = (pc(), cfg());
        let roles = [RoleDef { id: "rifle".into(), name: "Fuciliere".into(), speed_k: 1.0, range_m: 22.0, damage: 10.0, rate_s: 1.0, acc: 0.5, color: 0, special: false, own_moves: false, hp_k: 1.0, core: Core::Either, climb: false, near_m: 0.0, pen_mm: 0.0, cal_mm: 0.0, hull_k: 1.0, dig_m: 0.0, cover_free: false, cloak_k: 1.0, cloak_s: 0.0, joins: Vec::new(), seats: 1, house_min_m: 0.0, cover_min_m: 0.0 }];
        let mut inf = Infantry {
            squads: vec![
                Squad::new(Side::Player, vec![Soldier::new(0, Vec2::new(2.5, 2.5), 1.0, 0.0, 30.0)]),
                Squad::new(Side::Player, vec![Soldier::new(0, Vec2::new(2.5, 12.5), 1.0, 0.0, 30.0)]),
            ],
            nav: NavGrid::flat(30, 1.0),
            selected: None,
            links: Default::default(),
        };
        inf.squads[0].pace = Pace::Run;
        inf.squads[1].pace = Pace::Slow;
        for (s, z) in [(0, 2.5), (1, 12.5)] {
            let Infantry { squads, nav, .. } = &mut inf;
            squads[s].soldiers[0].go_to(nav, &pc, Vec2::new(25.5, z));
        }
        // Act: one second.
        for _ in 0..60 {
            inf.walk_all(&cfg, &roles, &pc, |_| 1.0, 1.0 / 60.0);
        }
        // Assert: each went his pace's share of the run (design/percezione-informazione.md §4.1).
        let went = |s: usize| inf.squads[s].soldiers[0].pos.x - 2.5;
        assert!((went(0) - cfg.speed * cfg.run_k).abs() < 0.2, "running: {} m", went(0));
        assert!((went(1) - cfg.speed * cfg.run_k * cfg.pace_k[2]).abs() < 0.2, "slow: {} m", went(1));
    }
}
