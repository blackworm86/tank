//! The sandbox (`--sandbox`, or «Prova» on the title): the test map to try hulls, weapons, upgrades and soldiers on
//! (the director, 2026-12-10: "una modalità sandbox in cui testare scafi, armi, upgrade e soldati/formazioni con una
//! mappa di prova e nemici non reattivi").
//!
//! - A range of the enemies ahead of the tank's start, at 30, 60 and 120 m: raiders of every trade and the Horde's
//!   vehicles, held still (they neither think, drive nor fire) until F5 lets them act; they take hits and die as ever.
//! - The workshop free (`UiState::sandbox`), the Colpi never run out, the sector never ends.
//! - F5 enemies still / acting, F6 a new range, F7 the tank put back at its start whole, F8 the next hull (the tank
//!   put back with it), F9 the tank that cannot be hurt.

use bevy::prelude::*;

use super::{
    StartPos, TankPrev,
    combat::Battle,
    gunnery::{Gun, Sight},
    hull::{HULL_IDS, HullPick},
    infantry::{Infantry, Side},
    mission::{Mission, Outcome},
    tank::Tank,
};
use crate::{
    config::GameConfig,
    content::{data::Content, shells::rack},
    horde::{Fleet, Spawn},
    presentation::{interface::UiState, tank_view::TankModel},
    world::VoxelMap,
};

/// The sandbox's state; present only in the sandbox.
#[derive(Resource, Clone, Debug)]
pub struct Sandbox {
    /// The enemies act (F5); still otherwise.
    pub active: bool,
    /// The tank cannot be hurt (F9).
    pub god: bool,
    /// The range is to be put down (at the start, and after F6).
    pub range: bool,
    /// The values file before any hull was applied: a hull is applied on a copy of it (F8).
    pub base: GameConfig,
    /// Steps left that keep the tank whole while a new hull's integrity comes in.
    refill: u32,
    /// The keys said on the radio.
    told: bool,
}

impl Sandbox {
    /// A sandbox on the values file `base` (before `--hull` is applied), its enemies still.
    pub fn new(base: GameConfig) -> Self {
        Self { active: false, god: false, range: true, base, refill: 0, told: false }
    }
}

/// Run condition: the enemies act — always outside the sandbox, in it only after F5.
pub fn enemies_act(sb: Option<Res<Sandbox>>) -> bool {
    sb.is_none_or(|s| s.active)
}

/// The range: what stands where, as (metres ahead, metres to the right) of the tank's start. Raider bands by their
/// trades, the Horde's vehicles by kind.
pub const RANGE_BANDS: [(f32, f32, &[&str]); 2] =
    [(30.0, -12.0, &["r_rifle", "r_mg", "r_rpg", "r_sniper"]), (60.0, -14.0, &["r_rifle", "r_bomber", "r_flame", "r_mortar"])];
/// See [`RANGE_BANDS`].
pub const RANGE_HULLS: [(f32, f32, &str); 7] =
    [(30.0, 2.0, "bike"), (30.0, 10.0, "buggy"), (30.0, 18.0, "technical"), (60.0, 2.0, "truck"), (60.0, 14.0, "r_spg"), (120.0, -10.0, "r_tank"), (120.0, 10.0, "boss")];

/// A spot `ahead` metres along `heading` from `at` and `right` metres to its right, kept `margin` inside a map of
/// side `side`.
///
/// ```
/// use bevy::math::Vec2;
/// use rustline::systems::sandbox::spot;
/// assert!(spot(Vec2::new(50.0, 50.0), 0.0, 30.0, 0.0, 200.0, 10.0).distance(Vec2::new(50.0, 80.0)) < 1e-4);
/// assert!(spot(Vec2::new(50.0, 50.0), 0.0, 300.0, 0.0, 200.0, 10.0).y <= 190.0, "kept on the map");
/// ```
pub fn spot(at: Vec2, heading: f32, ahead: f32, right: f32, side: f32, margin: f32) -> Vec2 {
    let fwd = Vec2::new(heading.sin(), heading.cos());
    let rt = Vec2::new(fwd.y, -fwd.x);
    (at + fwd * ahead + rt * right).clamp(Vec2::splat(margin), Vec2::splat(side - margin))
}

/// Puts the range down once the mission's battle is set (its `Battle` would replace bands added earlier).
#[allow(clippy::too_many_arguments)]
fn put_range(
    mut sb: ResMut<Sandbox>,
    cfg: Res<GameConfig>,
    map: Option<Res<VoxelMap>>,
    start: Option<Res<StartPos>>,
    mission: Option<Res<Mission>>,
    inf: Option<ResMut<Infantry>>,
    battle: Option<ResMut<Battle>>,
    fleet: Option<ResMut<Fleet>>,
) {
    if !sb.range || mission.is_none() {
        return;
    }
    let (Some(map), Some(start), Some(mut inf), Some(mut b), Some(mut fleet)) = (map, start, inf, battle, fleet) else { return };
    sb.range = false;
    let heading = cfg.tank.spawn_heading_deg.to_radians();
    let side = map.side_m();
    for (ahead, right, kinds) in RANGE_BANDS {
        let at = spot(start.0, heading, ahead, right, side, 10.0);
        let n = kinds.len();
        match inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, at, &cfg.enemy.role, n, cfg.enemy.hp, Side::Raider) {
            Ok(s) => {
                crate::horde::trades::assign(&cfg.role, &mut inf, s, kinds);
                b.add_band(&cfg.ai, s, n, 1, vec![at]);
            }
            Err(e) => eprintln!("rustline prova: la squadra a {ahead:.0} m non si piazza, {e}"),
        }
    }
    for (ahead, right, kind) in RANGE_HULLS {
        let at = spot(start.0, heading, ahead, right, side, 10.0);
        fleet.ask(Spawn { kind: kind.into(), at, spread: 0.0, tier: 1, band: None, wps: Vec::new(), alert: None, hp_k: 1.0, title: None });
    }
    b.raiders_still = !sb.active;
    if !sb.told {
        sb.told = true;
        b.say("Prova", "F5 nemici fermi/attivi · F6 nuovo poligono · F7 carro di nuovo · F8 scafo · F9 invulnerabile · K officina gratis");
    }
    println!("rustline prova: poligono a 30, 60 e 120 m ({} squadre, {} mezzi)", RANGE_BANDS.len(), RANGE_HULLS.len());
}

/// Each fixed step after the fight: the raiders held still or let act, the sector never ends, the Colpi never run
/// out, the tank whole when it cannot be hurt.
fn hold(mut sb: ResMut<Sandbox>, cfg: Res<GameConfig>, battle: Option<ResMut<Battle>>, inf: Option<ResMut<Infantry>>, mission: Option<ResMut<Mission>>, mut guns: Query<&mut Gun>) {
    if let Some(mut b) = battle {
        b.raiders_still = !sb.active;
        if sb.god || sb.refill > 0 {
            b.tank_hp = b.tank_max;
            sb.refill = sb.refill.saturating_sub(1);
        }
    }
    if !sb.active
        && let Some(mut inf) = inf
    {
        for q in inf.squads.iter_mut().filter(|q| q.side == Side::Raider) {
            for m in &mut q.soldiers {
                m.path.clear();
            }
        }
    }
    if let Some(mut m) = mission
        && m.outcome != Outcome::Playing
    {
        m.outcome = Outcome::Playing;
    }
    let full = rack(&cfg.shell, cfg.gun.ammo);
    for mut g in &mut guns {
        for (a, f) in g.ammo.iter_mut().zip(&full) {
            *a = (*a).max(*f);
        }
    }
}

/// The keys (F5-F9) and the workshop free.
#[allow(clippy::too_many_arguments)]
fn keys(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut sb: ResMut<Sandbox>,
    mut ui: ResMut<UiState>,
    mut cfg: ResMut<GameConfig>,
    content: Option<Res<Content>>,
    pick: Option<Res<HullPick>>,
    map: Option<Res<VoxelMap>>,
    start: Option<Res<StartPos>>,
    tanks: Query<Entity, With<Tank>>,
    models: Query<Entity, With<TankModel>>,
    mut battle: Option<ResMut<Battle>>,
    mut vt: ResMut<Time<Virtual>>,
) {
    if !ui.sandbox {
        ui.sandbox = true;
    }
    if keys.just_pressed(KeyCode::F5) {
        sb.active = !sb.active;
        tell(&mut battle, if sb.active { "Nemici attivi: pensano, si muovono, sparano." } else { "Nemici fermi: non reagiscono, ma prendono colpi." });
    }
    if keys.just_pressed(KeyCode::F6) {
        sb.range = true;
        tell(&mut battle, "Un nuovo poligono davanti alla partenza.");
    }
    if keys.just_pressed(KeyCode::F9) {
        sb.god = !sb.god;
        tell(&mut battle, if sb.god { "Carro invulnerabile." } else { "Il carro prende di nuovo danno." });
    }
    let next_hull = keys.just_pressed(KeyCode::F8);
    if !(keys.just_pressed(KeyCode::F7) || next_hull) {
        return;
    }
    let (Some(map), Some(start)) = (map, start) else { return };
    if next_hull && let Some(c) = content.as_deref() {
        let now = pick.as_deref().map_or(super::hull::CONFIG_HULL, |p| p.0.as_str());
        let i = HULL_IDS.iter().position(|h| *h == now).map_or(0, |i| (i + 1) % HULL_IDS.len());
        let mut fresh = sb.base.clone();
        match super::hull::apply(&mut fresh, c, HULL_IDS[i]) {
            Ok(h) => {
                *cfg = fresh;
                commands.insert_resource(HullPick(HULL_IDS[i].to_string()));
                // the catalogue, loadout and link are built again for the new hull (interface::setup_loadout)
                commands.remove_resource::<super::loadout::Catalog>();
                tell(&mut battle, &format!("Scafo: {}.", h.name));
            }
            Err(e) => tell(&mut battle, &format!("Scafo non cambiato: {e}")),
        }
    }
    // the tank put back at its start, whole: a new tank entity (its model, parts and crew are reset on `Added<Tank>`)
    let heading = cfg.tank.spawn_heading_deg.to_radians();
    let Some(tank) = Tank::spawn_near(&cfg.tank, &*map, start.0, heading) else {
        tell(&mut battle, "Nessun punto libero per rimettere il carro.");
        return;
    };
    for e in tanks.iter().chain(models.iter()) {
        commands.entity(e).despawn();
    }
    let gun = Gun::new(&cfg.gun, &cfg.shell, 0x5eed);
    commands.spawn((TankPrev(tank.clone()), tank, gun, Sight::default()));
    sb.refill = 30;
    if let Some(b) = battle.as_deref_mut() {
        b.tank_hp = b.tank_max;
    }
    vt.unpause();
    tell(&mut battle, "Carro di nuovo alla partenza, integro.");
}

/// A line of the sandbox on the radio, and on the console.
fn tell(battle: &mut Option<ResMut<Battle>>, text: &str) {
    if let Some(b) = battle.as_deref_mut() {
        b.say("Prova", text);
    }
    println!("rustline prova: {text}");
}

/// The sandbox's systems; they run only when [`Sandbox`] is present.
pub struct SandboxPlugin;

impl Plugin for SandboxPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (keys, put_range).chain().run_if(resource_exists::<Sandbox>))
            .add_systems(FixedUpdate, hold.after(super::PlaySet::Combat).run_if(resource_exists::<Sandbox>));
    }
}
