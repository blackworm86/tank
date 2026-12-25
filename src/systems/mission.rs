//! The mission (P5, production/porting-plan.md): a raider patrol between the tank and the exit, the exit, victory and
//! defeat.
//!
//! The JS at commit 2d9cd4d (js/campaign.js, js/content/base/missions.js):
//!
//! - the exit is a site across the map from where the tank starts; within `exit_radius` (config.js, 10 m) the HUD says
//!   "USCITA" and Enter leaves the sector (campaign.js:298, 456);
//! - the command tank destroyed is the defeat ("Il carro comando è perso"); the squad wiped out is not;
//! - the end screen shows the numbers of the fight and starts again.
//!
//! The JS's sectors have many sites, groups and mission kinds; the vertical slice has one patrol of raiders on the way
//! to the exit, placed by `[mission]`.

use crate::horde::{
    bands::{form, role_of},
    trades::{assign, patrol_kinds, squad_kinds},
};
use bevy::prelude::*;
use serde::Deserialize;

use super::{
    combat::{Battle, CombatCfg, EnemyCfg},
    infantry::{Infantry, InfantryCfg, RoleDef, Side},
    pathing::{NavGrid, PathCfg},
};
use crate::world::VoxelMap;

/// The mission's values, `[mission]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MissionCfg {
    /// The exit, as a share of the map's side (x, z), moved to the nearest cell a man stands in within
    /// `search_cells`; the tank leaves within `exit_radius_m` of it.
    pub exit_at: [f32; 2],
    /// See `exit_at`.
    pub exit_radius_m: f32,
    /// See `exit_at`.
    pub search_cells: i32,
    /// The patrol's middle: this share of the way from the tank to the exit.
    pub patrol_along: f32,
    /// C-S4: at most this many bands lie in wait on the stage's ambush posts, each of these trades, of this quality.
    pub ambush_max: usize,
    /// See `ambush_max`.
    pub ambush_kinds: Vec<String>,
    /// See `ambush_max`.
    pub ambush_quality: u8,
    /// How many raiders it has, and its waypoints: `patrol_wps` of them on a circle of `patrol_r_m` round the middle.
    pub patrol_n: usize,
    /// See `patrol_n`.
    pub patrol_wps: usize,
    /// See `patrol_n`.
    pub patrol_r_m: f32,
    /// The patrol's quality, 1-5 (design/enemy-ai.md §5.2).
    pub patrol_quality: u8,
    /// The first patrol's round on a big map, where it stands beyond the old wall (js run.js: 4 m, the others 12).
    pub first_r_m: f32,
    /// The roaming patrols (js world.js `wgPatrols`): none nearer the start than `roam_clear_m`, a few men each
    /// (`roam_men` and up to `roam_men_more` more), their tier rising with the distance from the start.
    pub roam_clear_m: f32,
    /// See `roam_clear_m`.
    pub roam_men: usize,
    /// See `roam_clear_m`.
    pub roam_men_more: usize,
    /// More bands on the map (A2), each with its own round.
    #[serde(default)]
    pub band: Vec<BandCfg>,
}

/// Another band of the mission, `[[mission.band]]`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BandCfg {
    /// Its middle: this share of the way from the tank to the exit, then `side_m` to the right of that way.
    pub along: f32,
    /// See `along`.
    pub side_m: f32,
    /// How many men, and their quality (1-5).
    pub men: usize,
    /// See `men`.
    pub quality: u8,
}

/// How the mission stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Under way.
    Playing,
    /// The tank left by the exit.
    Won,
    /// The command tank is lost.
    Lost,
}

/// The mission: where the exit is, where the patrol started, how it stands.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Mission {
    /// The exit and the distance from it within which the tank may leave, metres.
    pub exit: Vec2,
    /// See `exit`.
    pub exit_r: f32,
    /// The patrol's middle, metres.
    pub patrol: Vec2,
    /// How it stands.
    pub outcome: Outcome,
    /// Game seconds it has been under way.
    pub t: f32,
    /// The roaming patrols' vehicles (js enemies.js `patrolKinds`: a bike gang, a scrap tank), for the Horde to set
    /// down (campaign/sector.rs `setup`; a map without the Horde has none of them).
    pub vehicles: Vec<PatrolVehicle>,
}

/// A roaming patrol's vehicle: its kind, where, its tier, its patrol's band (none: a gang on its own) and its round.
#[derive(Clone, Debug, PartialEq)]
pub struct PatrolVehicle {
    /// The kind (`bike`).
    pub kind: &'static str,
    /// Where, metres.
    pub at: Vec2,
    /// Its tier.
    pub tier: u8,
    /// Its band in the battle, with the patrol's men.
    pub band: Option<usize>,
    /// The patrol's round.
    pub wps: Vec<Vec2>,
}

/// The values the mission's start reads.
#[derive(Clone, Copy, Debug)]
pub struct Setup<'a> {
    /// `[mission]`.
    pub mission: &'a MissionCfg,
    /// `[enemy]`.
    pub enemy: &'a EnemyCfg,
    /// `[combat]`.
    pub combat: &'a CombatCfg,
    /// `[infantry]`.
    pub inf: &'a InfantryCfg,
    /// `[[role]]`.
    pub roles: &'a [RoleDef],
    /// `[pathing]`.
    pub pc: &'a PathCfg,
    /// `[ai]`.
    pub ai: &'a crate::systems::ai::AiCfg,
}

/// The nearest dry cell a man stands in to `p` (metres), within `r` cells; its centre. Dry: no more water than a ford's
/// edge (`ford_m`), so the exit and the patrol are never in a river.
pub fn standable_near(nav: &NavGrid, pc: &PathCfg, p: Vec2, r: i32) -> Option<Vec2> {
    let c = nav.cell_at(p.clamp(Vec2::ZERO, Vec2::new(nav.n[0] as f32, nav.n[1] as f32) * nav.cell_m - 0.01))?;
    let dry = |q: IVec2| nav.standable(q, pc) && nav.water[q.x as usize + nav.n[0] * q.y as usize] <= pc.ford_m;
    let mut best: Option<(i32, IVec2)> = None;
    for dz in -r..=r {
        for dx in -r..=r {
            let q = c + IVec2::new(dx, dz);
            if q.x < 0 || q.y < 0 || q.x >= nav.n[0] as i32 || q.y >= nav.n[1] as i32 || !dry(q) {
                continue;
            }
            let d = dx * dx + dz * dz;
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, q));
            }
        }
    }
    best.map(|b| nav.centre(b.1))
}

/// Where a big map puts the mission (its sites, js world.js `sites`); all `None` on the test map, which takes
/// `[mission]`'s shares of its side.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places {
    /// The exit site's centre, metres.
    pub exit: Option<Vec2>,
    /// The first patrol's middle beyond the old wall, metres (js `wgFirstWall`).
    pub first: Option<Vec2>,
    /// The start site's centre and how many patrols roam the map (js `wgPatrols`: `patrol_count` times the sector's
    /// `patrolK`).
    pub roam: Option<(Vec2, u32)>,
    /// The stage's ambush posts (C-S4, [`crate::world::MapLand::ambushes`]): where (x, z) and the bearing to watch.
    pub ambush: Vec<[f32; 3]>,
}

/// Starts the mission on `map` with the tank at `tank_pos`: the exit, the raider patrols added to `inf`, the fight with
/// its dice seeded by `seed`. Errors say what could not be placed.
pub fn start(map: &VoxelMap, inf: &mut Infantry, tank_pos: Vec2, s: &Setup, seed: u64, at: &Places) -> Result<(Mission, Battle), String> {
    let m = s.mission;
    let side = map.side_m();
    let exit = standable_near(&inf.nav, s.pc, at.exit.unwrap_or(Vec2::from(m.exit_at) * side), m.search_cells).ok_or("nessun posto per l'uscita")?;
    let patrol_want = at.first.unwrap_or(tank_pos.lerp(exit, m.patrol_along));
    let patrol = standable_near(&inf.nav, s.pc, patrol_want, m.search_cells).ok_or("nessun posto per la pattuglia")?;
    let round = |inf: &Infantry, at: Vec2, r: f32| -> Vec<Vec2> {
        (0..m.patrol_wps)
            .filter_map(|k| {
                let a = k as f32 / m.patrol_wps.max(1) as f32 * std::f32::consts::TAU;
                standable_near(&inf.nav, s.pc, at + Vec2::new(a.sin(), a.cos()) * r, m.search_cells)
            })
            .collect()
    };
    let wps = round(inf, patrol, if at.first.is_some() { m.first_r_m } else { m.patrol_r_m });
    let squad = inf.spawn_band(map, s.inf, s.roles, s.pc, patrol, &s.enemy.role, m.patrol_n, s.enemy.hp, Side::Raider)?;
    // their trades, as their quality makes them (js doctrine.js `squadKinds`, the Horde's doctrine)
    let mut dice = (seed as u32) | 1;
    let mut roll = move || {
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        (dice >> 8) as f32 / (1u32 << 24) as f32
    };
    let kinds = squad_kinds(m.patrol_quality, "orda", m.patrol_n, &mut roll);
    assign(s.roles, inf, squad, &kinds);
    let mut battle = Battle::new(s.combat, seed);
    battle.add_band(s.ai, squad, m.patrol_n, m.patrol_quality, wps);
    battle.bands[0].role = role_of(&kinds);
    // The other bands, each on its round beside the way to the exit.
    let way = (exit - tank_pos).normalize_or(Vec2::Y);
    for bc in &m.band {
        let want = tank_pos.lerp(exit, bc.along) + Vec2::new(-way.y, way.x) * bc.side_m;
        let Some(at) = standable_near(&inf.nav, s.pc, want, m.search_cells) else { continue };
        let wps = round(inf, at, m.patrol_r_m);
        let squad = inf.spawn_band(map, s.inf, s.roles, s.pc, at, &s.enemy.role, bc.men, s.enemy.hp, Side::Raider)?;
        let kinds = squad_kinds(bc.quality, "orda", bc.men, &mut roll);
        assign(s.roles, inf, squad, &kinds);
        battle.add_band(s.ai, squad, bc.men, bc.quality, wps);
        if let Some(b) = battle.bands.last_mut() {
            b.role = role_of(&kinds);
        }
    }
    // C-S4: a band lying in wait on each of the stage's ambush posts (an anti-tank team behind a hedgerow's bank by
    // its gate), facing what it watches
    let ambush_kinds: Vec<&str> = m.ambush_kinds.iter().map(String::as_str).collect();
    for a in at.ambush.iter().take(m.ambush_max) {
        let Some(p) = standable_near(&inf.nav, s.pc, Vec2::new(a[0], a[1]), m.search_cells) else { continue };
        let squad = inf.spawn_band(map, s.inf, s.roles, s.pc, p, &s.enemy.role, ambush_kinds.len(), s.enemy.hp, Side::Raider)?;
        assign(s.roles, inf, squad, &ambush_kinds);
        battle.add_band(s.ai, squad, ambush_kinds.len(), m.ambush_quality, vec![p]);
        if let Some(b) = battle.bands.last_mut() {
            b.post = super::ai::Post::Ambush;
            b.role = role_of(&ambush_kinds);
        }
        for man in &mut inf.squads[squad].soldiers {
            man.heading = a[2];
        }
    }
    let mut vehicles = Vec::new();
    // The roaming patrols, away from the start (js world.js `wgPatrols`): 40 tries each for dry ground a man stands
    // on, the tier by the distance from the start over 1.2 sides.
    if let Some((start_at, n)) = at.roam {
        let nav = &inf.nav;
        let dry = |p: Vec2| nav.cell_at(p).is_some_and(|q| nav.standable(q, s.pc) && nav.water[q.x as usize + nav.n[0] * q.y as usize] <= s.pc.ford_m);
        let mut spots = Vec::new();
        for _ in 0..n {
            for _ in 0..40 {
                let p = Vec2::new(10.0 + roll() * (side - 20.0), 10.0 + roll() * (side - 20.0));
                if p.distance(start_at) < m.roam_clear_m || !dry(p) {
                    continue;
                }
                let tier = 1 + ((p.distance(start_at) / (side * 1.2) * 3.0).floor() as u8).min(2);
                let men = m.roam_men + (roll() * (m.roam_men_more + 1) as f32).floor().min(m.roam_men_more as f32) as usize;
                spots.push((p, tier, men));
                break;
            }
        }
        // each rolls what it is (js enemies.js `patrolKinds`): riflemen, a bike gang, dogs, rabble, an assault
        // squad, a scrap tank
        for (p, tier, men) in spots {
            let wps = round(inf, p, m.patrol_r_m);
            let r = f64::from(roll());
            let (kinds, q) = patrol_kinds(tier, r, false, men, &mut roll);
            // a mob too large for one band is parted (design/ia-generale.md §2.1): each band on the same round, the
            // later ones half a turn along it; the patrol's vehicles go with the first
            let mut band = None;
            let k = &s.ai.command;
            for (j, f) in form(&kinds, &[], k.band_max as usize, k.at_per_band as usize).iter().enumerate() {
                let mut way = wps.clone();
                if j > 0 && !way.is_empty() {
                    let n = way.len();
                    way.rotate_left((j * n / 2).max(1) % n);
                }
                let from = if j == 0 { p } else { way.first().copied().unwrap_or(p) };
                let squad = inf.spawn_band(map, s.inf, s.roles, s.pc, from, &s.enemy.role, f.kinds.len(), s.enemy.hp, Side::Raider)?;
                assign(s.roles, inf, squad, &f.kinds);
                battle.add_band(s.ai, squad, f.kinds.len(), q, way);
                let bi = battle.bands.len() - 1;
                battle.bands[bi].role = f.role;
                band.get_or_insert(bi);
            }
            for kind in crate::horde::patrol_vehicles(tier, r, false).0 {
                vehicles.push(PatrolVehicle { kind, at: p, tier, band, wps: wps.clone() });
            }
        }
    }
    Ok((Mission { exit, exit_r: m.exit_radius_m, patrol, outcome: Outcome::Playing, t: 0.0, vehicles }, battle))
}

impl Mission {
    /// Whether the tank at `tank_pos` is at the exit.
    pub fn at_exit(&self, tank_pos: Vec2) -> bool {
        tank_pos.distance(self.exit) < self.exit_r
    }

    /// One fixed step: the tank destroyed loses the mission; the player asking to leave (`leave`) at the exit wins it.
    pub fn update(&mut self, battle: &Battle, tank_pos: Vec2, leave: bool, dt: f32) {
        if self.outcome != Outcome::Playing {
            return;
        }
        self.t += dt;
        if battle.tank_hp <= 0.0 {
            self.outcome = Outcome::Lost;
        } else if leave && self.at_exit(tank_pos) {
            self.outcome = Outcome::Won;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mission() -> Mission {
        Mission { exit: Vec2::new(100.0, 100.0), exit_r: 10.0, patrol: Vec2::ZERO, outcome: Outcome::Playing, t: 0.0, vehicles: Vec::new() }
    }

    fn battle(hp: f32) -> Battle {
        let mut b = Battle::new(
            &CombatCfg {
                near_k: 1.25,
                range_k: 0.6,
                min_k: 0.35,
                shooter_moving_k: 0.5,
                target_moving_k: 0.8,
                cover_heavy_k: 0.35,
                cover_light_k: 0.65,
                high_aim_per_m: 0.0,
                high_aim_max: 0.0,
                plunge_m: 0.0,
                high_sight_per_m: 0.0,
                high_sight_max: 0.0,
                vs_vehicle_k: 1.7,
                rate_jitter: 0.15,
                callfire_k: 0.4,
                fired_seen_s: 3.0,
                eye_m: 1.5,
                aim_max_s: 0.4,
                aim_raise_s: 0.2,
                aim_ready_deg: 6.0,
                aim_hold_s: 1.5,
                tank_hp: 300.0,
                tank_mid_m: 1.6,
                own_mm: [60.0, 30.0, 20.0],
                pen_bullet: 4.0,
                arm_graze: 0.05,
                man_shot_max_k: 0.25,
                armor_front: 1.0,
                armor_side: 1.0,
                armor_rear: 1.0,
                armor_front_arc_deg: 45.0,
                armor_rear_arc_deg: 45.0,
                crush_speed: 2.0,
                crush_pad_m: 0.35,
                coax_damage: 5.0,
                coax_rate_s: 0.09,
                coax_range_m: 46.0,
                coax_acc: 0.3,
                coax_spread_mrad: 15.0,
                coax_move_k: 2.0,
                coax_max_m: 150.0,
                coax_hull_r_m: 1.6,
                bullet_past_m: 30.0,
                aim_body_k: 0.75,
                cover_pass_m: 1.5,
                dmg_spread: 0.0,
                tank_body_r_m: 2.2,
                mg_heat_time: 3.2,
                mg_cool: 0.28,
                mg_cool_wait: 0.35,
                mg_unjam: 0.3,
                mg_heat_spread: 0.7,
                coax_auto_level: 2,
                coax_auto_deg: 15.0,
                blast_k: 1.8,
                he_inf_k: 1.1,
                ap_blast_k: 0.4,
                tracer_s: 0.12,
            },
            1,
        );
        b.tank_hp = hp;
        b
    }

    #[test]
    fn enter_at_the_exit_wins_and_elsewhere_does_nothing() {
        let mut m = mission();
        m.update(&battle(300.0), Vec2::new(70.0, 70.0), true, 0.1);
        assert_eq!(m.outcome, Outcome::Playing, "Enter far from the exit");
        m.update(&battle(300.0), Vec2::new(95.0, 103.0), false, 0.1);
        assert_eq!(m.outcome, Outcome::Playing, "at the exit without Enter");
        m.update(&battle(300.0), Vec2::new(95.0, 103.0), true, 0.1);
        assert_eq!(m.outcome, Outcome::Won);
    }

    #[test]
    fn the_tank_destroyed_loses_and_the_end_stays() {
        let mut m = mission();
        m.update(&battle(0.0), Vec2::new(95.0, 103.0), true, 0.1);
        assert_eq!(m.outcome, Outcome::Lost, "lost even at the exit");
        m.update(&battle(300.0), Vec2::new(95.0, 103.0), true, 0.1);
        assert_eq!(m.outcome, Outcome::Lost, "the end does not change");
    }
}
