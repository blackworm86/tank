//! The marked minefields of the stages (D5, design/deserto.md): the generator lays one before the oasis's camp, its
//! signs round it ([`crate::world::desert::MineField`]), its mines hidden in it. Our tank over any mine, or one of our
//! men over an anti-personnel one, sets it off: its crater, its blast on men and hulls, the radio. An engineer of ours
//! sees a mine `spot_m` near with a line to it (a red cross marks it on the ground); with no raider in sight of him, an
//! engineer standing idle walks to a seen mine `go_m` near and makes it safe in `clear_s`. The raiders know their own
//! field: they set nothing off.
//!
//! The campaign's mines on its sectors' roads are [`crate::campaign::intel`]'s; these are the stages' (`--moduli`).

use bevy::prelude::*;
use serde::Deserialize;

use super::{
    combat::{Battle, sees},
    debris::Debris,
    fx::Fx,
    gunnery,
    hittable::{Burst, Hulls},
    infantry::{Infantry, Side, ground_y},
    tank::Tank,
};
use crate::{
    config::GameConfig,
    world::{MapLand, VoxelMap},
};

/// `[minefield]` in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct MineCfg {
    /// A hull this near any mine sets it off, metres ...
    pub hull_trigger_m: f32,
    /// ... a man this near an anti-personnel mine, metres.
    pub man_trigger_m: f32,
    /// An anti-tank mine's harm, its blast's reach and its crater's radius, metres.
    pub at_dmg: f32,
    /// See `at_dmg`.
    pub at_r_m: f32,
    /// See `at_dmg`.
    pub at_crater_m: f32,
    /// An anti-personnel mine's harm, its blast's reach and its crater's radius, metres.
    pub ap_dmg: f32,
    /// See `ap_dmg`.
    pub ap_r_m: f32,
    /// See `ap_dmg`.
    pub ap_crater_m: f32,
    /// An engineer sees a mine this near, with a line to it, metres ...
    pub spot_m: f32,
    /// ... walks to a seen one this near when idle and no raider is in sight of him, metres ...
    pub go_m: f32,
    /// ... and makes it safe in this many seconds beside it.
    pub clear_s: f32,
    /// The tank going no faster than `tank_slow_m_s` sees the stirred earth of a mine this near, metres
    /// (design/ia-generale.md §2.9, step G2b).
    #[serde(default = "tank_spot_m")]
    pub tank_spot_m: f32,
    /// See `tank_spot_m`, metres a second.
    #[serde(default = "tank_slow_m_s")]
    pub tank_slow_m_s: f32,
}

/// `tank_spot_m` for a config written before it.
fn tank_spot_m() -> f32 {
    6.0
}

/// `tank_slow_m_s` for a config written before it.
fn tank_slow_m_s() -> f32 {
    1.5
}

/// One mine of the stage's minefields, as it stands in play.
#[derive(Clone, Debug, PartialEq)]
pub struct Mine {
    /// Where it lies, metres.
    pub at: Vec2,
    /// An anti-tank mine (only a hull sets it off), else an anti-personnel one.
    pub anti_tank: bool,
    /// Seen by an engineer and marked.
    pub seen: bool,
    /// Gone off or made safe.
    pub dead: bool,
    /// Laid by our mine layer (production/piano-armi.md F): the enemy sets it off, on foot or on wheels, never we;
    /// its harm and its penetration from below, mm.
    pub ours: bool,
    /// See `ours`.
    pub dmg: f32,
    /// See `ours`.
    pub pen: f32,
    clear_t: f32,
    go_t: f32,
}

impl Mine {
    /// A mine already seen and marked at `at`, for the staged scenes of the proof runs (src/presentation/vetrina.rs).
    pub fn seen_at(at: Vec2, anti_tank: bool) -> Self {
        Self { at, anti_tank, seen: true, dead: false, ours: false, dmg: 0.0, pen: 0.0, clear_t: 0.0, go_t: -9.0 }
    }

    /// An anti-tank mine an engineer of the Horde's has just laid at `at` (design/ia-generale.md §2.9, step G2b):
    /// not seen, set off by our hull only.
    pub fn laid(at: Vec2) -> Self {
        Self { at, anti_tank: true, seen: false, dead: false, ours: false, dmg: 0.0, pen: 0.0, clear_t: 0.0, go_t: -9.0 }
    }

    /// One of ours at `at`, laid by the mine layer: `dmg` harm, `pen` mm from below.
    pub fn ours(at: Vec2, dmg: f32, pen: f32) -> Self {
        Self { at, anti_tank: false, seen: true, dead: false, ours: true, dmg, pen, clear_t: 0.0, go_t: -9.0 }
    }
}

/// The stage's mines in play, read from [`MapLand::minefields`] once the map is there.
#[derive(Resource, Clone, Debug, Default)]
pub struct Mines {
    /// The mines.
    pub mines: Vec<Mine>,
    /// The map they were read from (its seed and side): read again for another.
    from: Option<(u32, usize)>,
    tick: f32,
}

/// Whether a mine goes off: our hull this near any mine, or one of our men this near an anti-personnel one.
pub fn trips(cfg: &MineCfg, anti_tank: bool, hull: bool, d: f32) -> bool {
    if hull { d < cfg.hull_trigger_m } else { !anti_tank && d < cfg.man_trigger_m }
}

/// What sets off one of our mines at `at`: a Horde vehicle `hull_trigger_m` near (`Some(Some(id))`), else a raider
/// `man_trigger_m` near (`Some(None)`); our tank and our men never do.
pub fn foe_trip(cfg: &MineCfg, at: Vec2, raiders: &[Vec2], foes: &[(u32, Vec2)]) -> Option<Option<u32>> {
    if let Some(&(id, _)) = foes.iter().find(|(_, p)| p.distance(at) < cfg.hull_trigger_m) {
        return Some(Some(id));
    }
    raiders.iter().any(|p| p.distance(at) < cfg.man_trigger_m).then_some(None)
}

/// The mines read from the map's minefields.
pub fn from_land(land: &MapLand) -> Vec<Mine> {
    land.minefields.iter().flat_map(|f| f.mines.iter()).map(|m| Mine { at: m.at, anti_tank: m.anti_tank, seen: false, dead: false, ours: false, dmg: 0.0, pen: 0.0, clear_t: 0.0, go_t: -9.0 }).collect()
}

/// Five times a second: the mines seen, walked to, made safe or set off.
#[allow(clippy::too_many_arguments)]
pub fn mines_step(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    land: Option<Res<MapLand>>,
    mut state: ResMut<Mines>,
    map: Option<ResMut<VoxelMap>>,
    (battle, inf, mut hulls): (Option<ResMut<Battle>>, Option<ResMut<Infantry>>, Option<ResMut<Hulls>>),
    (mut fx, mut debris): (Option<ResMut<Fx>>, Option<ResMut<Debris>>),
    tanks: Query<&Tank>,
) {
    let (Some(mut map), Some(mut b), Some(mut inf)) = (map, battle, inf) else { return };
    // a new map's fields (the mines we laid on the last one go with it)
    if let Some(land) = land.as_deref() {
        let key = (map.seed, land.land.n);
        if state.from != Some(key) {
            state.mines = from_land(land);
            state.from = Some(key);
        }
    }
    if state.mines.iter().all(|m| m.dead) {
        return;
    }
    state.tick -= time.delta_secs();
    if state.tick > 0.0 {
        return;
    }
    let dt = 0.2;
    state.tick = dt;
    let mc = &cfg.minefield;
    let tank = tanks.iter().next().map(|t| t.pos);
    // the tank at a walk sees the stirred earth of a mine close ahead (step G2b)
    let slow = tanks.iter().next().is_some_and(|t| t.speed.abs() <= mc.tank_slow_m_s);
    let eye = cfg.combat.eye_m;
    let sight = cfg.ai.sight_m;
    let raiders: Vec<Vec2> = inf.squads.iter().filter(|q| q.side == Side::Raider).flat_map(|q| q.soldiers.iter().filter(|x| x.alive()).map(|x| x.pos)).collect();
    // ours: (position, eye height, squad and man, an engineer, idle)
    let mut ours: Vec<(Vec2, f32, (usize, usize), bool, bool)> = Vec::new();
    for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Player) {
        for (i, x) in q.soldiers.iter().enumerate().filter(|(_, x)| x.alive()) {
            let eng = cfg.role.get(x.role).is_some_and(|r| r.id == "eng");
            ours.push((x.pos, x.y, (s, i), eng, x.dest.is_none() && x.path.is_empty()));
        }
    }
    let now = b.t;
    let mut walks: Vec<((usize, usize), Vec2)> = Vec::new();
    let mut blows: Vec<(usize, bool)> = Vec::new();
    let mut ours_blow: Vec<(usize, Option<u32>)> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    let foes: Vec<(u32, Vec2)> = hulls.as_deref().map(|h| h.marks.iter().filter(|m| m.id < super::hittable::PROP_BASE).map(|m| (m.id, m.pos)).collect()).unwrap_or_default();
    for (mi, mn) in state.mines.iter_mut().enumerate() {
        if mn.dead {
            continue;
        }
        if mn.ours {
            if let Some(on) = foe_trip(mc, mn.at, &raiders, &foes) {
                mn.dead = true;
                ours_blow.push((mi, on));
            }
            continue;
        }
        if let Some(tp) = tank
            && trips(mc, mn.anti_tank, true, tp.distance(mn.at))
        {
            mn.dead = true;
            blows.push((mi, true));
            continue;
        }
        if let Some(tp) = tank
            && slow
            && !mn.seen
            && tp.distance(mn.at) < mc.tank_spot_m
        {
            mn.seen = true;
            lines.push("Terra smossa davanti al carro: una mina, segnata.".to_owned());
        }
        let g = ground_y(&map, mn.at);
        for &(pos, y, man, eng, idle) in &ours {
            let d = pos.distance(mn.at);
            if trips(mc, mn.anti_tank, false, d) {
                mn.dead = true;
                blows.push((mi, false));
                break;
            }
            if !eng {
                continue;
            }
            if !mn.seen && d < mc.spot_m && sees(&inf.nav, Vec3::new(pos.x, y + eye, pos.y), Vec3::new(mn.at.x, g + 0.3, mn.at.y)) {
                mn.seen = true;
                lines.push(format!("{} nel campo minato: segnata.", if mn.anti_tank { "Mina anticarro" } else { "Mina antiuomo" }));
            }
            let calm = !raiders.iter().any(|r| r.distance(pos) < sight);
            if mn.seen && calm {
                if d < 1.6 {
                    mn.clear_t += dt;
                    if mn.clear_t >= mc.clear_s {
                        mn.dead = true;
                        lines.push("Genio: mina disinnescata.".into());
                        break;
                    }
                } else if d < mc.go_m && idle && now - mn.go_t > 3.0 {
                    mn.go_t = now;
                    walks.push((man, mn.at + Vec2::new(0.8, 0.0)));
                }
            }
        }
    }
    {
        let pc = &cfg.pathing;
        let Infantry { squads, nav, .. } = &mut *inf;
        for ((s, i), at) in walks {
            if let Some(x) = squads.get_mut(s).and_then(|q| q.soldiers.get_mut(i)) {
                x.go_to(nav, pc, at);
            }
        }
    }
    for (mi, by_tank) in blows {
        let mn = &state.mines[mi];
        let at = Vec3::new(mn.at.x, ground_y(&map, mn.at) + 0.3, mn.at.y);
        let (r, dmg, crater) = if mn.anti_tank { (mc.at_r_m, mc.at_dmg, mc.at_crater_m) } else { (mc.ap_r_m, mc.ap_dmg, mc.ap_crater_m) };
        let mut gone = Vec::new();
        gunnery::blast_crater(&mut map, &cfg.damage, at, crate::world::damage::kg_for_ground_r(&cfg.damage, crater), &mut gone);
        if let Some(d) = debris.as_deref_mut() {
            d.spawn(&cfg.debris, &gone, at, map.voxel_m);
        }
        if let Some(h) = hulls.as_deref_mut() {
            h.bursts.push(Burst { at, on: None, vel: Vec3::ZERO, range: 0.0, pierce: false, dmg: Some(dmg), blast: Some(r / cfg.combat.blast_k.max(0.1)), horde: false, shot: None, shock: None, own: None });
        }
        map.world.commit(cfg.world.skip_boxes_per_commit);
        if let Some(f) = fx.as_deref_mut() {
            f.blast(&cfg.fx, at, r);
        }
        b.blast(&cfg.ai, &mut inf, at, r, dmg, tank.unwrap_or(mn.at));
        if by_tank {
            b.hurt_tank(dmg);
        }
        lines.push(if by_tank { "Mina! Il carro è saltato su una mina!".into() } else { "Mina antiuomo! Uomo a terra!".into() });
    }
    // ours: from below on the vehicle over it (its belly), and the blast on the men round it
    for (mi, on) in ours_blow {
        let mn = &state.mines[mi];
        let at = Vec3::new(mn.at.x, ground_y(&map, mn.at) + 0.3, mn.at.y);
        let mut gone = Vec::new();
        gunnery::blast_crater(&mut map, &cfg.damage, at, crate::world::damage::kg_for_ground_r(&cfg.damage, mc.ap_crater_m), &mut gone);
        if let Some(d) = debris.as_deref_mut() {
            d.spawn(&cfg.debris, &gone, at, map.voxel_m);
        }
        if let (Some(h), Some(id)) = (hulls.as_deref_mut(), on) {
            let own = super::hittable::OwnHit { damage: mn.dmg, pen: mn.pen, dtype: super::armour::DType::He, stun_s: 0.0 };
            h.bursts.push(Burst { at, on: Some(id), vel: Vec3::Y * 40.0, range: 0.0, pierce: false, dmg: None, blast: None, horde: false, shot: None, shock: None, own: Some(own) });
        }
        map.world.commit(cfg.world.skip_boxes_per_commit);
        if let Some(f) = fx.as_deref_mut() {
            f.blast(&cfg.fx, at, mc.ap_r_m);
        }
        b.blast(&cfg.ai, &mut inf, at, mc.ap_r_m, mn.dmg, tank.unwrap_or(mn.at));
        lines.push(if on.is_some() { "Una nostra mina: mezzo nemico colpito da sotto!".into() } else { "Una nostra mina è saltata sotto il nemico.".into() });
    }
    for l in lines {
        println!("rustline mine: {l}");
        b.say("Radio", &l);
    }
}

/// The mines an engineer has seen, a red cross in a ring on the ground.
pub fn draw_mines(state: Res<Mines>, map: Option<Res<VoxelMap>>, mut gizmos: Gizmos) {
    let Some(map) = map else { return };
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let red = Color::srgb(1.0, 0.35, 0.25);
    // ours amber, a dot in a ring (production/piano-armi.md F: «visibile su mappa»)
    let amber = Color::srgb(1.0, 0.78, 0.2);
    for mn in state.mines.iter().filter(|m| m.seen && !m.dead) {
        let g = Vec3::new(mn.at.x, ground_y(&map, mn.at) + 0.3, mn.at.y);
        if mn.ours {
            gizmos.circle(Isometry3d::new(g, flat), 1.0, amber);
            gizmos.circle(Isometry3d::new(g, flat), 0.3, amber);
            continue;
        }
        gizmos.line(g + Vec3::new(-0.8, 0.0, -0.8), g + Vec3::new(0.8, 0.0, 0.8), red);
        gizmos.line(g + Vec3::new(-0.8, 0.0, 0.8), g + Vec3::new(0.8, 0.0, -0.8), red);
        gizmos.circle(Isometry3d::new(g, flat), 1.4, red);
    }
}

/// The stages' minefields: stepped in `Update` while a battle runs, drawn where there are gizmos.
pub struct MinefieldPlugin;

impl Plugin for MinefieldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Mines>()
            .add_systems(Update, mines_step.run_if(crate::core::battle_runs))
            .add_systems(Update, draw_mines.run_if(resource_exists::<bevy::gizmos::config::GizmoConfigStore>));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_of_our_mines_goes_off_under_the_enemy_and_never_under_us() {
        // Arrange: the triggers of a hull and of a man
        let c = MineCfg { hull_trigger_m: 2.0, man_trigger_m: 0.8, at_dmg: 0.0, at_r_m: 0.0, at_crater_m: 0.0, ap_dmg: 0.0, ap_r_m: 0.0, ap_crater_m: 0.0, spot_m: 0.0, go_m: 0.0, clear_s: 0.0, tank_spot_m: 0.0, tank_slow_m_s: 0.0 };
        let at = Vec2::new(10.0, 10.0);
        // Act / Assert: a raider vehicle 1.5 m off sets it off on itself; a raider 0.5 m off on foot; nothing farther
        assert_eq!(foe_trip(&c, at, &[], &[(7, Vec2::new(11.5, 10.0))]), Some(Some(7)));
        assert_eq!(foe_trip(&c, at, &[Vec2::new(10.5, 10.0)], &[]), Some(None));
        assert_eq!(foe_trip(&c, at, &[Vec2::new(12.0, 10.0)], &[(7, Vec2::new(14.0, 10.0))]), None);
        let m = Mine::ours(at, 300.0, 80.0);
        assert!(m.ours && m.seen && !m.anti_tank && m.dmg == 300.0 && m.pen == 80.0);
    }

    fn cfg() -> MineCfg {
        MineCfg { hull_trigger_m: 2.35, man_trigger_m: 0.9, at_dmg: 467.0, at_r_m: 2.4, at_crater_m: 1.8, ap_dmg: 140.0, ap_r_m: 1.6, ap_crater_m: 1.0, spot_m: 10.0, go_m: 25.0, clear_s: 3.0, tank_spot_m: 6.0, tank_slow_m_s: 1.5 }
    }

    /// Our hull over any mine sets it off; a man sets off only an anti-personnel one, and only right over it.
    #[test]
    fn a_hull_sets_off_any_mine_and_a_man_only_an_anti_personnel_one() {
        // Arrange
        let c = cfg();
        // Act / Assert
        assert!(trips(&c, true, true, 2.0), "il carro sopra una mina anticarro");
        assert!(trips(&c, false, true, 2.0), "il carro sopra una mina antiuomo");
        assert!(!trips(&c, true, true, 3.0), "il carro a 3 m");
        assert!(!trips(&c, true, false, 0.2), "un uomo sopra una mina anticarro");
        assert!(trips(&c, false, false, 0.5), "un uomo sopra una mina antiuomo");
        assert!(!trips(&c, false, false, 1.2), "un uomo a 1,2 m da una mina antiuomo");
    }
}
