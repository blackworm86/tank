//! The sandbox (`--sandbox`, or «Prova» on the title): the test map to try hulls, weapons, upgrades and soldiers on
//! (the director, 2026-12-10: "una modalità sandbox in cui testare scafi, armi, upgrade e soldati/formazioni con una
//! mappa di prova e nemici non reattivi").
//!
//! - The map is the game's own, made by the procedural generator from `[sandbox]` (its type, biome, size and seed: the
//!   same map every time unless `--seed` or the map's options say otherwise); the director, 2026-12-11: no GIS maps.
//! - A range of the enemies ahead of the tank's start, from 30 to 150 m down its road: raiders of every trade and the
//!   Horde's vehicles, held still (they neither think, drive nor fire) until F5 lets them act; they take hits and die
//!   as ever.
//! - The workshop free (`UiState::sandbox`), the Colpi never run out, the sector never ends.
//! - F5 enemies still / acting, F6 a new range, F7 the tank put back at its start whole, F8 the next hull (the tank
//!   put back with it), F9 the tank that cannot be hurt.
//! - F4 the squads' panel: a new squad by the tank, a man more or less, each man's trade changed with a click, a
//!   squad sent away, the formation.

use bevy::prelude::*;

use serde::Deserialize;

use super::{
    StartPos, TankPrev, start_pose,
    combat::Battle,
    gunnery::{Gun, Sight},
    hull::{HULL_IDS, HullPick},
    infantry::{Infantry, Side, Soldier},
    mission::{Mission, Outcome},
    tank::Tank,
    transport::Transports,
};
use crate::{
    config::GameConfig,
    content::{data::Content, shells::rack},
    horde::{Fleet, Spawn},
    presentation::{interface::UiState, tank_view::TankModel},
    world::{MapLand, VoxelMap},
};

/// The sandbox's map, `[sandbox]` in config/game.toml: a procedural map like the game's.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SandboxCfg {
    /// Its biome's id.
    pub biome: String,
    /// Its map type's id (data/base/lands.toml `[maptype.*]`): one with houses of every kind.
    pub map_type: String,
    /// Its side, metres.
    pub size_m: u32,
    /// Its seed (the same map every time; `--seed` picks another).
    pub seed: u64,
}

impl SandboxCfg {
    /// The map pick of the sandbox.
    pub fn pick(&self) -> crate::world::geography::MapPick {
        crate::world::geography::MapPick {
            biome: Some(self.biome.clone()),
            size_m: Some(self.size_m),
            kind: Some(self.map_type.clone()),
            ..Default::default()
        }
    }
}

/// The sandbox's state; present only in the sandbox.
#[derive(Resource, Clone, Debug)]
pub struct Sandbox {
    /// The enemies act (F5); still otherwise.
    pub active: bool,
    /// The tank cannot be hurt (F9).
    pub god: bool,
    /// The squads' panel is open (F4).
    pub panel: bool,
    /// The range is to be put down (at the start, and after F6).
    pub range: bool,
    /// The values file before any hull was applied: a hull is applied on a copy of it (F8).
    pub base: GameConfig,
    /// Steps left that keep the tank whole while a new hull's integrity comes in.
    refill: u32,
    /// The keys said on the radio.
    told: bool,
    /// The heading of the tank's start (down the map's main road), radians, once the range is put down.
    heading: Option<f32>,
}

impl Sandbox {
    /// A sandbox on the values file `base` (before `--hull` is applied), its enemies still.
    pub fn new(base: GameConfig) -> Self {
        Self { active: false, god: false, panel: true, range: true, base, refill: 0, told: false, heading: None }
    }
}

/// Run condition: the enemies act — always outside the sandbox, in it only after F5.
pub fn enemies_act(sb: Option<Res<Sandbox>>) -> bool {
    sb.is_none_or(|s| s.active)
}

/// The range: what stands where, as (metres ahead, metres to the right) of the tank's start, each side of the main
/// road. Every raider trade (units.toml r_*, the dog) in bands, every Horde vehicle ([`crate::horde::KINDS`]).
pub const RANGE_BANDS: [(f32, f32, &[&str]); 4] = [
    (30.0, -14.0, &["r_rifle", "r_mg", "r_rpg"]),
    (30.0, 14.0, &["r_bomber", "r_flame", "r_rabble"]),
    (60.0, -14.0, &["r_sniper", "r_mortar"]),
    (60.0, 14.0, &["dog", "dog"]),
];
/// See [`RANGE_BANDS`].
pub const RANGE_HULLS: [(f32, f32, &str); 8] = [
    (45.0, -6.0, "bike"),
    (45.0, 6.0, "buggy"),
    (75.0, -8.0, "technical"),
    (75.0, 8.0, "truck"),
    (105.0, -10.0, "r_spg"),
    (105.0, 10.0, "r_tank"),
    (150.0, 0.0, "boss"),
    (150.0, -25.0, "depot"),
];

/// The QA script «mezzi-nostri» (design/pipeline-modelli.md, the models' photos in the game): our combat vehicles set
/// down beside the road, `ahead` and `right` metres from the start, where the range has none of its own, by the
/// Horde's fleet (on its side: for the photos only, no sector fields them yet, campaign::field::VEHICLES_ON_SALE)...
pub const OUR_HULLS: [(f32, f32, &str); 2] = [(18.0, -7.0, "ltank"), (18.0, 7.0, "td")];
/// ... and our transports, one a squad, both to the one squad when the range has one.
pub const OUR_TRANSPORTS: [&str; 2] = ["jeep", "htrack"];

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
    land: Option<Res<MapLand>>,
    tr: Option<ResMut<Transports>>,
) {
    if !sb.range || mission.is_none() {
        return;
    }
    let (Some(map), Some(start), Some(mut inf), Some(mut b), Some(mut fleet)) = (map, start, inf, battle, fleet) else { return };
    sb.range = false;
    let side = map.side_m();
    // down the road the tank starts on, as the game's start faces
    let heading = *sb.heading.get_or_insert_with(|| start_pose(&cfg.tank, land.as_deref(), side).1);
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
        // a round of its own, a square of 24 m beside where it stands (C3: with the enemies active they patrol)
        let (f, r) = (Vec2::new(heading.sin(), heading.cos()), Vec2::new(heading.cos(), -heading.sin()));
        let lim = |p: Vec2| p.clamp(Vec2::splat(10.0), Vec2::splat(side - 10.0));
        let wps = vec![at, lim(at + r * 24.0), lim(at + r * 24.0 - f * 24.0), lim(at - f * 24.0)];
        fleet.ask(Spawn { kind: kind.into(), at, spread: 0.0, tier: 1, band: None, wps, alert: None, hp_k: 1.0, title: None });
    }
    if std::env::var("RUSTLINE_SANDBOX_QA_SCENARIO").is_ok_and(|v| v == "mezzi-nostri" || v == "fanteria-mezzi") {
        for (ahead, right, kind) in OUR_HULLS {
            let at = spot(start.0, heading, ahead, right, side, 10.0);
            fleet.ask(Spawn { kind: kind.into(), at, spread: 0.0, tier: 1, band: None, wps: vec![at], alert: None, hp_k: 1.0, title: None });
        }
        let ours: Vec<usize> = inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Player).map(|(i, _)| i).collect();
        if let Some(mut tr) = tr {
            for (i, kind) in OUR_TRANSPORTS.into_iter().enumerate().filter(|_| !ours.is_empty()) {
                tr.ask(ours[i % ours.len()], kind);
            }
        }
    }
    b.raiders_still = !sb.active;
    if !sb.told {
        sb.told = true;
        b.say("Prova", "F4 squadre · F5 nemici fermi/attivi · F6 nuovo poligono · F7 carro di nuovo · F8 scafo · F9 invulnerabile · K officina gratis");
    }
    println!("rustline prova: poligono da 30 a 150 m ({} squadre, {} mezzi)", RANGE_BANDS.len(), RANGE_HULLS.len());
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
    if keys.just_pressed(KeyCode::F4) {
        sb.panel = !sb.panel;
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
    let heading = sb.heading.unwrap_or_else(|| cfg.tank.spawn_heading_deg.to_radians());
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

/// The trades a man of ours can be given in the sandbox, in the order a click cycles them, with their names.
pub const TRADES: [(&str, &str); 10] = [
    ("rifle", "Fuciliere"),
    ("mg", "Mitragliere"),
    ("scout", "Esploratore"),
    ("sniper", "Cecchino"),
    ("medic", "Medico"),
    ("eng", "Geniere"),
    ("at", "Anticarro"),
    // the Desert Rats' super specialists (design/ratti-nuove-unita.md §2)
    ("exo", "Armatura"),
    ("cloak", "Mimetico"),
    ("recruit", "Recluta"),
];

/// The most squads of ours, and men a squad (design/soldati.md: up to 4 squads of 4).
pub const MAX_SQUADS: usize = 4;
/// See [`MAX_SQUADS`].
pub const MAX_MEN: usize = 4;

/// The trade after `id` in [`TRADES`] (the first after the last, or after one not in the list).
///
/// ```
/// use rustline::systems::sandbox::next_trade;
/// assert_eq!(next_trade("rifle"), "mg");
/// assert_eq!(next_trade("recruit"), "rifle");
/// assert_eq!(next_trade("r_rifle"), "rifle");
/// ```
pub fn next_trade(id: &str) -> &'static str {
    TRADES.iter().position(|(t, _)| *t == id).map_or(TRADES[0].0, |i| TRADES[(i + 1) % TRADES.len()].0)
}

/// What a click on the squads' panel asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SquadEdit {
    /// A new squad of four riflemen by the tank.
    NewSquad,
    /// Squad `s` sent away (emptied: the other systems keep their indices into the squads).
    Remove(usize),
    /// A man more in squad `s`.
    AddMan(usize),
    /// The last man of squad `s` sent away.
    DropMan(usize),
    /// Man `m` of squad `s` to the next trade.
    Trade(usize, usize),
}

/// Does `e` to our squads (the sandbox's panel): `at` and `heading` are the tank's, for a new squad behind it.
pub fn edit_squads(inf: &mut Infantry, cfg: &GameConfig, map: &VoxelMap, e: SquadEdit, at: Vec2, heading: f32) -> Result<String, String> {
    let role_of = |id: &str| cfg.role.iter().position(|r| r.id == id).ok_or_else(|| format!("nessun ruolo {id}"));
    match e {
        SquadEdit::NewSquad => {
            if inf.ours().len() >= MAX_SQUADS {
                return Err(format!("Al massimo {MAX_SQUADS} squadre."));
            }
            let behind = at - Vec2::new(heading.sin(), heading.cos()) * 7.0;
            let s = inf.spawn_band(map, &cfg.infantry, &cfg.role, &cfg.pathing, behind, TRADES[0].0, MAX_MEN, cfg.infantry.hp, Side::Player)?;
            Ok(format!("Squadra {} pronta dietro al carro.", inf.squads[s].num))
        }
        SquadEdit::Remove(s) => {
            let q = inf.squads.get_mut(s).ok_or("nessuna squadra")?;
            q.soldiers.clear();
            (q.picked, q.follows) = (false, false);
            if inf.selected == Some(s) {
                inf.selected = None;
            }
            Ok("Squadra congedata.".into())
        }
        SquadEdit::AddMan(s) => {
            let q = inf.squads.get_mut(s).ok_or("nessuna squadra")?;
            if q.soldiers.len() >= MAX_MEN {
                return Err(format!("Al massimo {MAX_MEN} uomini per squadra."));
            }
            let lead = q.soldiers.first().ok_or("squadra vuota")?;
            let (pos, y, h) = (lead.pos + Vec2::new(1.2, -1.2) * q.soldiers.len() as f32, lead.y, lead.heading);
            let man = Soldier::new(role_of(TRADES[0].0)?, pos, y, h, cfg.infantry.hp);
            q.soldiers.push(man);
            Ok("Un uomo in più.".into())
        }
        SquadEdit::DropMan(s) => {
            let n = inf.squads.get(s).map_or(0, |q| q.soldiers.len());
            if n <= 1 {
                return edit_squads(inf, cfg, map, SquadEdit::Remove(s), at, heading);
            }
            inf.squads[s].soldiers.pop();
            Ok("Un uomo in meno.".into())
        }
        SquadEdit::Trade(s, m) => {
            let man = inf.squads.get_mut(s).and_then(|q| q.soldiers.get_mut(m)).ok_or("nessun uomo")?;
            let now = cfg.role.get(man.role).map_or("", |r| r.id.as_str());
            let to = next_trade(now);
            let share = (man.hp / man.max_hp.max(1.0)).clamp(0.0, 1.0);
            man.role = role_of(to)?;
            man.job = super::jobs::JobState::default();
            man.max_hp = super::jobs::base_hp(cfg, man.role);
            man.hp = (man.max_hp * share).max(1.0);
            Ok(format!("Ora è {}.", TRADES.iter().find(|(t, _)| *t == to).map_or(to, |t| t.1)))
        }
    }
}

/// The squads' panel (F4), on the right under the minimap: a row a squad, a button a man (a click: his next trade), a man more or less,
/// the squad sent away; a new squad; the formation.
#[allow(clippy::too_many_arguments)]
fn draw_squad_panel(
    mut paint: ResMut<crate::presentation::paint::Paint>,
    sb: Res<Sandbox>,
    screen: Res<crate::presentation::interface::Screen>,
    cfg: Res<GameConfig>,
    map: Option<Res<VoxelMap>>,
    inf: Option<ResMut<Infantry>>,
    tanks: Query<&Tank>,
    form: Option<ResMut<super::formation::TankFormation>>,
    mut battle: Option<ResMut<Battle>>,
) {
    use crate::presentation::paint::{Align, ButtonOpts, hc};
    if !sb.panel || *screen != crate::presentation::interface::Screen::Play {
        return;
    }
    let (Some(map), Some(mut inf), Ok(t)) = (map, inf, tanks.single()) else { return };
    let p = &mut *paint;
    let ours = inf.ours();
    let (x, y, w) = (750.0, 262.0, 520.0);
    let h = 76.0 + ours.len() as f32 * 34.0 + 40.0;
    p.panel(x, y, w, h);
    p.solid(x, y, w, h);
    p.text("Squadre di prova  (F4 chiude)", x + 12.0, y + 18.0, 15.0, hc::GOLD, Align::Left);
    let mut edit = None;
    if let Some(mut f) = form {
        let label = format!("Formazione: {}", f.form.names().0);
        if p.button(x + w - 200.0, y + 6.0, 190.0, 26.0, &label, ButtonOpts::size(13.0)) {
            f.cycle();
            f.changed = true;
        }
    }
    p.text("Un clic su un uomo: il mestiere dopo.", x + 12.0, y + 46.0, 12.0, hc::DIM, Align::Left);
    for (row, &s) in ours.iter().enumerate() {
        let ry = y + 64.0 + row as f32 * 34.0;
        let q = &inf.squads[s];
        p.text(format!("Squadra {}", q.num), x + 12.0, ry + 14.0, 13.0, hc::TEXT, Align::Left);
        for (m, man) in q.soldiers.iter().enumerate() {
            let id = cfg.role.get(man.role).map_or("", |r| r.id.as_str());
            let name = TRADES.iter().find(|(t, _)| *t == id).map_or(id, |t| t.1);
            if p.button(x + 96.0 + m as f32 * 88.0, ry, 84.0, 28.0, name, ButtonOpts::size(11.0).off(!man.alive())) {
                edit = Some(SquadEdit::Trade(s, m));
            }
        }
        let bx = x + 96.0 + MAX_MEN as f32 * 88.0;
        if p.button(bx, ry, 22.0, 28.0, "+", ButtonOpts::size(14.0).off(q.soldiers.len() >= MAX_MEN)) {
            edit = Some(SquadEdit::AddMan(s));
        }
        if p.button(bx + 24.0, ry, 22.0, 28.0, "-", ButtonOpts::size(14.0)) {
            edit = Some(SquadEdit::DropMan(s));
        }
    }
    let by = y + h - 36.0;
    if p.button(x + 12.0, by, 200.0, 28.0, "+ Nuova squadra", ButtonOpts::size(13.0).off(ours.len() >= MAX_SQUADS)) {
        edit = Some(SquadEdit::NewSquad);
    }
    if let Some(&last) = ours.last()
        && p.button(x + 220.0, by, 200.0, 28.0, "Congeda l'ultima", ButtonOpts::size(13.0))
    {
        edit = Some(SquadEdit::Remove(last));
    }
    if let Some(e) = edit {
        let said = edit_squads(&mut inf, &cfg, &map, e, t.pos, t.heading).unwrap_or_else(|e| e);
        tell(&mut battle, &said);
    }
}

/// The sandbox's proof (`RUSTLINE_SANDBOX_SHOT=<folder>`, the evidence of production/qa/evidence): the range still
/// with the squads' panel open and a second squad added (`panel.png`); then F5, the enemies acting for 4 s
/// (`attivi.png`); then F8, the next hull put back at the start (`scafo.png`); then K, the free workshop
/// (`officina.png`); then the game shuts.
#[allow(clippy::too_many_arguments)]
fn sandbox_shot(
    mut commands: Commands,
    real: Res<Time<Real>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    cfg: Res<GameConfig>,
    mut map: Option<ResMut<VoxelMap>>,
    inf: Option<ResMut<Infantry>>,
    tanks: Query<&Tank>,
    cams: Query<&GlobalTransform, With<crate::presentation::camera::RtsCamera>>,
    mut st: Local<(u8, f32)>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = std::env::var_os("RUSTLINE_SANDBOX_SHOT").map(std::path::PathBuf::from) else { return };
    let now = real.elapsed_secs();
    let mut shot = |name: &str| {
        let _ = std::fs::create_dir_all(&dir);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
        println!("rustline prova: {}", dir.join(name).display());
    };
    match st.0 {
        0 if now > 8.0 => {
            if let (Some(map), Some(mut inf), Ok(t)) = (map.as_deref(), inf, tanks.single()) {
                let _ = edit_squads(&mut inf, &cfg, &map, SquadEdit::NewSquad, t.pos, t.heading);
                let s = inf.ours().last().copied().unwrap_or(0);
                let _ = edit_squads(&mut inf, &cfg, &map, SquadEdit::Trade(s, 1), t.pos, t.heading);
            }
            *st = (1, now);
        }
        1 if now - st.1 > 2.0 => {
            shot("panel.png");
            keys.press(KeyCode::F5);
            *st = (2, now);
        }
        2 => {
            keys.release(KeyCode::F5);
            if now - st.1 > 4.0 {
                shot("attivi.png");
                keys.press(KeyCode::F8);
                *st = (3, now);
            }
        }
        3 => {
            keys.release(KeyCode::F8);
            if now - st.1 > 4.0 {
                shot("scafo.png");
                keys.press(KeyCode::KeyK);
                *st = (4, now);
            }
        }
        4 => {
            keys.release(KeyCode::KeyK);
            if now - st.1 > 2.0 {
                shot("officina.png");
                keys.press(KeyCode::KeyK);
                *st = (5, now);
            }
        }
        // The charge model (production/piano-armi.md C2): a brick wall 12 m before the tank, and the gun's AP, HEAT
        // and FRAG bursting on its face, left to right.
        5 => {
            keys.release(KeyCode::KeyK);
            if now - st.1 > 1.0
                && let (Some(map), Ok(t), Some(cam)) = (map.as_deref_mut(), tanks.single(), cams.iter().next())
            {
                let f = cam.forward().as_vec3();
                colpi_wall(map, &cfg, t.pos, Vec2::new(f.x, f.z).normalize_or(Vec2::Y));
                *st = (6, now);
            }
        }
        6 if now - st.1 > 2.0 => {
            shot("colpi.png");
            *st = (7, now);
        }
        7 if now - st.1 > 2.0 => {
            exit.write(AppExit::Success);
            *st = (8, now);
        }
        _ => {}
    }
}

/// The evidence of the charge model: beside the tank (across the camera's look `fwd` on the ground), a slab of brick
/// 9 m by 3 m and 1 m thick on the ground and, nearer the camera, bare ground; the gun's AP, HEAT and FRAG burst on
/// each from above, left to right, 3 m apart.
fn colpi_wall(map: &mut VoxelMap, cfg: &GameConfig, pos: Vec2, fwd: Vec2) {
    let Some(brick) = map.materials.id_of("BRICK") else { return };
    let vm = map.voxel_m;
    let side = Vec2::new(fwd.y, -fwd.x);
    let mid = pos + side * 9.0;
    let y0 = map.height_at(mid.x, mid.y);
    let n = |m: f32| (m / vm).round() as i32;
    for a in -n(4.5)..n(4.5) {
        for d in -n(1.5)..n(1.5) {
            let p = mid + side * (a as f32 * vm) + fwd * (d as f32 * vm);
            for y in n(y0 - 1.0)..n(y0 + 1.0) {
                let _ = map.world.set((p.x / vm) as i32, y, (p.y / vm) as i32, brick, 0);
            }
        }
    }
    let mut gone = Vec::new();
    for (row, top) in [(0.0, y0 + 1.0), (-5.0, -1.0)] {
        for (i, id) in ["ap", "heat", "frag"].iter().enumerate() {
            let Some(def) = cfg.shell.iter().find(|s| s.id == *id) else { continue };
            let at = mid + side * ((i as f32 - 1.0) * 3.0) + fwd * row;
            let y = if top < 0.0 { map.height_at(at.x, at.y) } else { top };
            super::gunnery::explode(map, &cfg.damage, &cfg.gun, def, Vec3::new(at.x, y, at.y), Vec3::NEG_Y, 12.0, &mut gone);
            println!("rustline prova: {} del {} mm, carica {:.2} kg", def.short, cfg.gun.calibre_mm, def.kg(cfg.gun.calibre_mm, cfg.damage.charge_shell_k));
        }
    }
    map.world.commit(0);
}

/// The sandbox's systems; they run only when [`Sandbox`] is present.
pub struct SandboxPlugin;

impl Plugin for SandboxPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            draw_squad_panel
                .run_if(resource_exists::<Sandbox>)
                .run_if(resource_exists::<crate::presentation::paint::Paint>)
                .after(crate::presentation::interface::draw_pause)
                .before(crate::presentation::paint::flush_paint),
        )
        .add_systems(Update, (sandbox_shot, keys, put_range).chain().run_if(resource_exists::<Sandbox>))
            .add_systems(FixedUpdate, hold.after(super::PlaySet::Combat).run_if(resource_exists::<Sandbox>))
            // the automatic player's camera on a man (its `Spot` step), after the camera followed the tank
            .init_resource::<super::sandbox_qa::QaSpot>()
            .add_systems(Update, (super::sandbox_qa::spot_camera, super::sandbox_qa::spot_vehicle).chain().after(crate::presentation::camera::follow_tank).before(crate::presentation::camera::rts_apply).run_if(resource_exists::<Sandbox>))
            // the automatic player (RUSTLINE_SANDBOX_QA), after the window's reading of the controls
            .add_systems(
                RunFixedMainLoop,
                super::sandbox_qa::run
                    .after(crate::presentation::tank_view::read_controls)
                    .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
                    .run_if(resource_exists::<Sandbox>)
                    .run_if(|| std::env::var_os("RUSTLINE_SANDBOX_QA").is_some()),
            );
    }
}
