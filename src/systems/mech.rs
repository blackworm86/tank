//! The Rats' mech (design/ratti-nuove-unita.md §1.1): two main weapons, one on each arm, both laid on the one point.
//! The left button fires the left arm's (the tank's own gun, [`Gun`] on the tank), the right button the right arm's
//! (a second gun of its own here, [`MechArms`]); with squads picked the right button stays the order (the orders are
//! given in the tactical pause, where neither arm fires). No coax, no troops. Each arm has its own reload, heat, rounds
//! and sight.
//!
//! The Jump Jets (`system.jump_jets`, the mech's own): a point within `range_m`, on free ground wide enough, never a
//! building; it crouches, flies over walls and buildings and lands; there it crushes the men, strikes the vehicles for
//! `damage` and takes `self_k` of it; back in `cooldown_s`. [`MechArms::jump_state`] tells the drawing where the jump
//! is (crouch, flight, landing, and how far into each).

use std::sync::Arc;

use bevy::prelude::*;

use super::{
    PlaySet, PlayerControls,
    active::Actives,
    armour::DType,
    combat::Battle,
    gunnery::{Gun, GunCfg, Sight, Tracer},
    hittable::{Burst, Hulls, OwnHit},
    hull::HullPick,
    infantry::Infantry,
    loadout::{self, Base, Catalog, Loadout},
    mission::{Mission, Outcome},
    obstacles::{Blockers, Over},
    tank::{DriveInput, Ground, Tank, TankCfg, TopKind, turn},
};
use crate::{config::GameConfig, content::data::Content, world::VoxelMap};

/// The Jump Jets' system id.
pub const JUMP_ID: &str = "jump_jets";

/// A hull with arms (`hull.<id>.arms`): its arms and its Jump Jets, from the data.
#[derive(Clone, Debug, PartialEq)]
pub struct MechRules {
    /// Whether it has a coax (the mech: no).
    pub coax: bool,
    /// Each arm's gun off the turret's line, metres.
    pub arm_x_m: f32,
    /// The Jump Jets: how far, metres; the damage a landing does to a vehicle; the share of it the mech takes.
    pub jump_range_m: f32,
    /// See `jump_range_m`.
    pub jump_damage: f32,
    /// See `jump_range_m`.
    pub jump_self_k: f32,
    /// The landing's penetration on a vehicle, mm.
    pub jump_pen_mm: f32,
    /// Seconds it crouches, flies and stays bent after landing.
    pub crouch_s: f32,
    /// See `crouch_s`.
    pub flight_s: f32,
    /// See `crouch_s`.
    pub land_s: f32,
    /// It rises at least this over the straight line, at most `apex_max_m`, metres, and clears what is under its path
    /// by `over_m`.
    pub apex_m: f32,
    /// See `apex_m`.
    pub apex_max_m: f32,
    /// See `apex_m`.
    pub over_m: f32,
    /// Free ground round the landing point, metres, and the most it may rise and fall there.
    pub clear_m: f32,
    /// See `clear_m`.
    pub step_m: f32,
    /// The men within `crush_m` of the landing take `crush_damage`; the vehicles whose side is within `hit_m` are
    /// struck.
    pub crush_m: f32,
    /// See `crush_m`.
    pub crush_damage: f32,
    /// See `crush_m`.
    pub hit_m: f32,
}

impl MechRules {
    /// Hull `hull`'s arms and Jump Jets; `None` for a hull without arms.
    pub fn from_content(c: &Content, hull: &str) -> Option<Self> {
        let h = c.entry("hull", hull)?;
        if h.fields.get("arms").and_then(|v| v.as_bool()) != Some(true) {
            return None;
        }
        let n = |f: &str, d: f32| h.num(f).map_or(d, |v| v as f32);
        let j = c.entry("system", JUMP_ID);
        let s = |f: &str, d: f32| j.and_then(|e| e.num(f)).map_or(d, |v| v as f32);
        Some(Self {
            coax: h.fields.get("coax").and_then(|v| v.as_bool()).unwrap_or(false),
            arm_x_m: n("arm_x_m", 2.3),
            jump_range_m: s("range_m", 50.0),
            jump_damage: s("damage", 300.0),
            jump_self_k: s("self_k", 0.5),
            jump_pen_mm: n("jump_pen_mm", 400.0),
            crouch_s: n("jump_crouch_s", 0.4).max(0.0),
            flight_s: n("jump_flight_s", 1.6).max(0.05),
            land_s: n("jump_land_s", 0.5).max(0.0),
            apex_m: n("jump_apex_m", 6.0),
            apex_max_m: n("jump_apex_max_m", 60.0),
            over_m: n("jump_over_m", 1.5),
            clear_m: n("jump_clear_m", 3.0),
            step_m: n("jump_step_m", 1.5),
            crush_m: n("jump_crush_m", 2.5),
            crush_damage: n("jump_crush_damage", 1000.0),
            hit_m: n("jump_hit_m", 2.5),
        })
    }
}

/// Where a jump is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JumpPhase {
    /// On its feet, no jump.
    #[default]
    Idle,
    /// Crouching to take off.
    Crouch,
    /// In the air.
    Flight,
    /// Landed, bent, getting up.
    Land,
}

/// What the drawing reads of a jump: its phase and how far into it (0-1), where it left and where it lands (x, z) and
/// their heights, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JumpState {
    /// See the type.
    pub phase: JumpPhase,
    /// See the type.
    pub frac: f32,
    /// See the type.
    pub from: Vec2,
    /// See the type.
    pub to: Vec2,
    /// See the type.
    pub y_from: f32,
    /// See the type.
    pub y_to: f32,
}

/// A jump: from a point to another over what stands between.
#[derive(Clone, Debug, PartialEq)]
pub struct Jump {
    /// Its phase, the seconds spent in it and their share of its length (0-1).
    pub phase: JumpPhase,
    /// See `phase`.
    pub t: f32,
    /// See `phase`.
    pub frac: f32,
    /// Where it leaves and lands (x, z) and their heights, metres.
    pub from: Vec2,
    /// See `from`.
    pub to: Vec2,
    /// See `from`.
    pub y_from: f32,
    /// See `from`.
    pub y_to: f32,
    /// How high its arc rises over the straight line at the middle, metres.
    pub lift: f32,
    /// Its heading, radians: it flies the way it faced.
    pub heading: f32,
    /// It has just touched down: the landing's blows are to be struck.
    pub touched: bool,
}

impl Jump {
    /// A jump from `from` (its hull at `y_from`) to `to` on `ground`, facing `heading`: its arc rises over the straight
    /// line enough to clear by `over_m` what stands under it, at least `apex_m`, at most `apex_max_m`.
    pub fn start(r: &MechRules, ground: &impl Ground, from: Vec2, y_from: f32, to: Vec2, heading: f32) -> Self {
        let y_to = ground.sample(to.x, to.y).map_or(y_from, |g| g.0);
        let steps = (from.distance(to) / 0.5).ceil().max(2.0) as usize;
        let mut lift = r.apex_m;
        for k in 1..steps {
            let u = k as f32 / steps as f32;
            if !(0.05..=0.95).contains(&u) {
                continue;
            }
            let p = from.lerp(to, u);
            if let Some(top) = ground.top(p.x, p.y) {
                let line = y_from + (y_to - y_from) * u;
                lift = lift.max((top + r.over_m - line) / (4.0 * u * (1.0 - u)));
            }
        }
        Self { phase: JumpPhase::Crouch, t: 0.0, frac: 0.0, from, to, y_from, y_to, lift: lift.min(r.apex_max_m), heading, touched: false }
    }

    /// The length of the phase it is in, seconds.
    fn dur(&self, r: &MechRules) -> f32 {
        match self.phase {
            JumpPhase::Crouch => r.crouch_s,
            JumpPhase::Flight => r.flight_s,
            JumpPhase::Land => r.land_s,
            JumpPhase::Idle => 0.0,
        }
    }

    /// One step of `dt` s: on to the next phase when this one is over (to `Idle` at the end); `touched` set as it
    /// lands.
    pub fn tick(&mut self, r: &MechRules, dt: f32) {
        if self.phase == JumpPhase::Idle {
            return;
        }
        self.t += dt;
        while self.phase != JumpPhase::Idle && self.t >= self.dur(r) {
            self.t -= self.dur(r);
            self.phase = match self.phase {
                JumpPhase::Crouch => JumpPhase::Flight,
                JumpPhase::Flight => {
                    self.touched = true;
                    JumpPhase::Land
                }
                _ => JumpPhase::Idle,
            };
        }
        let d = self.dur(r);
        if self.phase == JumpPhase::Idle {
            (self.t, self.frac) = (0.0, 0.0);
        } else {
            self.frac = if d <= 0.0 { 1.0 } else { (self.t / d).clamp(0.0, 1.0) };
        }
    }

    /// Where it is now (x, z) and at what height, metres; `None` once over.
    pub fn pose(&self) -> Option<(Vec2, f32)> {
        match self.phase {
            JumpPhase::Idle => None,
            JumpPhase::Crouch => Some((self.from, self.y_from)),
            JumpPhase::Land => Some((self.to, self.y_to)),
            JumpPhase::Flight => {
                let p = self.flight_at(self.frac);
                Some((p.xz(), p.y))
            }
        }
    }

    /// Where it is at the share `u` (0-1) of its flight: the arc its preview draws too.
    pub fn flight_at(&self, u: f32) -> Vec3 {
        let line = self.y_from + (self.y_to - self.y_from) * u;
        let p = self.from.lerp(self.to, u);
        Vec3::new(p.x, line + 4.0 * u * (1.0 - u) * self.lift, p.y)
    }

    /// Its state for the drawing.
    pub fn state(&self) -> JumpState {
        JumpState { phase: self.phase, frac: self.frac, from: self.from, to: self.to, y_from: self.y_from, y_to: self.y_to }
    }
}

/// The point a jump at `to` lands on from `from`: `to`, brought within the Jump Jets' reach.
pub fn jump_target(r: &MechRules, from: Vec2, to: Vec2) -> Vec2 {
    from + (to - from).clamp_length_max(r.jump_range_m)
}

/// Whether the mech may land at `at`: the ground round it, `clear_m` across, on the map, not built (a roof, a slab,
/// rubble; a pavement is ground), not as deep in water as the hull's `deep_water_m`, and not rising and falling more than `step_m`.
pub fn landing_ok(cfg: &TankCfg, r: &MechRules, ground: &impl Ground, at: Vec2) -> bool {
    landing_fault(cfg, r, ground, at).is_none()
}

/// What refuses a landing where `kind` is: the word the preview and the crew say.
fn in_the_way(kind: TopKind) -> &'static str {
    match kind {
        // a pavement refuses only by the step beside it
        TopKind::Land | TopKind::Pavement => "terreno ripido",
        TopKind::Rock => "roccia",
        TopKind::Building => "edificio",
        TopKind::Rubble => "macerie",
        TopKind::Sandbags => "sacchi di sabbia",
        TopKind::Bridge => "ponte",
        TopKind::Work => "costruzione",
        TopKind::Tree => "albero",
        TopKind::Thing => "ostacolo",
    }
}

/// Why the mech may not land at `at` ([`landing_ok`]): what stands in the way, by its own name, deep water, a slope, the
/// map's edge; `None`: it may. The half of the ground nearest to the point answers first, and of several things there
/// the tallest, the one the player sees.
pub fn landing_fault(cfg: &TankCfg, r: &MechRules, ground: &impl Ground, at: Vec2) -> Option<&'static str> {
    let (mut lo, mut hi, mut high) = (f32::INFINITY, f32::NEG_INFINITY, at);
    let ring = |k: usize, n: usize, m: f32| at + Vec2::from_angle(k as f32 * std::f32::consts::TAU / n as f32) * m;
    let near: Vec<Vec2> = std::iter::once(at).chain((0..8).map(|k| ring(k, 8, r.clear_m * 0.5))).collect();
    let far: Vec<Vec2> = (0..16).map(|k| ring(k, 16, r.clear_m)).collect();
    for pts in [near, far] {
        let mut built = None;
        for p in pts {
            let Some((g, w)) = ground.sample(p.x, p.y) else { return Some("fuori mappa") };
            // a pavement is ground (the coordinator, 2026-12-28), as long as nothing stands on it
            let works = ground.built_top(p.x, p.y) && ground.top_kind(p.x, p.y) != TopKind::Pavement;
            if w >= cfg.deep_water_m && !works {
                return Some("acqua profonda");
            }
            let top = ground.top(p.x, p.y).unwrap_or(g);
            if works && built.is_none_or(|(h, _)| top > h) {
                built = Some((top, p));
            }
            lo = lo.min(top);
            if top > hi {
                (hi, high) = (top, p);
            }
        }
        if hi - lo > r.step_m {
            // the top read there is its neighbours' too: what stands beside the point counts as at it
            let by = [Vec2::ZERO, Vec2::new(0.3, 0.3), Vec2::new(-0.3, 0.3), Vec2::new(0.3, -0.3), Vec2::new(-0.3, -0.3)];
            let kind = by.iter().map(|d| ground.top_kind(high.x + d.x, high.y + d.y)).find(|k| !matches!(k, TopKind::Land | TopKind::Pavement));
            return Some(in_the_way(kind.unwrap_or(TopKind::Land)));
        }
        if let Some((_, p)) = built {
            return Some(in_the_way(ground.top_kind(p.x, p.y)));
        }
    }
    None
}

/// The men (their positions, x z) a landing at `at` crushes: those within `crush_m`; their indices.
pub fn crushed(r: &MechRules, at: Vec2, men: impl IntoIterator<Item = Vec2>) -> Vec<usize> {
    men.into_iter().enumerate().filter(|(_, p)| p.distance(at) <= r.crush_m).map(|(i, _)| i).collect()
}

/// The vehicles (id, position x z, radius) a landing at `at` strikes: those whose side is within `hit_m`; their ids.
pub fn struck(r: &MechRules, at: Vec2, vehicles: impl IntoIterator<Item = (u32, Vec2, f32)>) -> Vec<u32> {
    vehicles.into_iter().filter(|(_, p, rad)| p.distance(at) < rad + r.hit_m).map(|(id, _, _)| id).collect()
}

/// What the mech takes landing on `n` vehicles: `self_k` of the damage it does them.
pub fn self_damage(r: &MechRules, n: usize) -> f32 {
    n as f32 * r.jump_damage * r.jump_self_k
}

/// The tank as one arm sees it: its turret's ring moved `arm_x_m` across the turret's line, to the left (`side` -1:
/// +x facing +z) or to the right (`side` 1), the turret laid as it is. Its muzzle (`gunnery::muzzle`) is that arm's.
pub fn arm_tank(t: &Tank, r: &MechRules, side: f32) -> Tank {
    let mut a = t.clone();
    a.hulls.clear();
    a.turret_at += turn(Vec2::new(-side * r.arm_x_m, 0.0), t.turret_yaw - t.heading);
    a
}

/// The right button: on a hull with arms it is the right arm's trigger, never the coax (taken from `c`); on the others
/// it stays the coax. True when the right arm's trigger is pressed.
pub fn take_right(c: &mut PlayerControls, arms: bool) -> bool {
    if !arms {
        return false;
    }
    std::mem::take(&mut c.coax)
}

/// The game's numbers with `weapon` in place of the loadout's own: the loadout `lo` on the factory vehicle `base`
/// with that weapon, written over `cfg`.
pub fn arm_game(cfg: &GameConfig, base: &Base, cat: &Catalog, lo: &Loadout, weapon: &str) -> GameConfig {
    let mut g = cfg.clone();
    let mut l = lo.clone();
    l.weapon = weapon.to_string();
    l.stats(base, cat).live.write(&mut g);
    g
}

/// The gun's numbers of `weapon` on an arm: [`arm_game`]'s.
pub fn arm_cfg(cfg: &GameConfig, base: &Base, cat: &Catalog, lo: &Loadout, weapon: &str) -> GunCfg {
    arm_game(cfg, base, cat, lo, weapon).gun
}

/// Whether main weapon `weapon` works through the heavy weapons' own system (the railgun, the howitzer...), not the
/// gun: on the mech such a weapon goes on the left arm, the right arm takes the gun's weapons.
pub fn is_heavy(cat: &Catalog, weapon: &str) -> bool {
    cat.weapon(weapon).is_some_and(loadout::WeaponDef::heavy)
}

/// A round of the right arm: its flight and burst take the right arm's numbers ([`MechArms::cfg`]); a heavy one's
/// (heavy.rs `HeavyRound`) wire is the right arm's.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArmShell;

/// The mech in play: its rules, its right arm (its weapon, numbers, gun and sight) and its jump.
#[derive(Resource, Clone, Debug, Default)]
pub struct MechArms {
    /// The rules of the hull in play; `None`: it has no arms.
    pub rules: Option<MechRules>,
    /// The hull they are of.
    pub hull: String,
    /// The right arm's weapon, its numbers (the game's, with that weapon), its gun and its sight.
    pub weapon: Option<String>,
    /// See `weapon`.
    pub cfg: Option<Arc<GameConfig>>,
    /// See `weapon`.
    pub gun: Option<Gun>,
    /// See `weapon`.
    pub sight: Sight,
    /// The right button held, read before the fixed steps.
    pub right: bool,
    /// The landing point picked, waiting for the next step.
    pub want: Option<Vec3>,
    /// The jump under way.
    pub jump: Option<Jump>,
    /// What the right arm's numbers were made from: the vehicle's numbers and the loadout.
    key: Option<(Base, Loadout)>,
    // rats5: right heavy
    /// The right arm's weapon's heavy kind, when it is one of the heavy weapons (§1: «il mech ne deve montare due, anche
    /// diverse, una per braccio»): it fires through the heavy weapons' own step ([`super::arm_heavy`]).
    pub kind: Option<&'static str>,
    /// The right arm's heavy weapon's own state: its charge, heat, salvo's marks, missiles and points, apart from the
    /// left arm's ([`super::heavy::Heavy`]).
    pub heavy: super::heavy::Heavy,
    // rats5: right heavy end
}

impl MechArms {
    /// The jump's state for the drawing; `None` with no jump.
    pub fn jump_state(&self) -> Option<JumpState> {
        self.jump.as_ref().map(Jump::state)
    }

    /// The right arm's reload, 0 (ready) to 1 (just fired); `None` with no right arm.
    pub fn right_reload(&self) -> Option<f32> {
        let (g, c) = (self.gun.as_ref()?, self.cfg.as_ref()?);
        Some((g.reload / c.gun.reload_s.max(0.01)).clamp(0.0, 1.0))
    }

    /// The right arm's round chosen (systems/mod.rs `choose_round`): `cycles` presses of Shift+Tab, each the next kind
    /// it has left (with the gas cannon, gas and smoke switched too), then `pick`, the kind of the box clicked. The left
    /// arm's gun is not touched.
    pub fn choose(&mut self, cycles: u32, pick: Option<usize>) {
        let (Some(g), Some(c)) = (self.gun.as_mut(), self.cfg.as_ref()) else { return };
        for _ in 0..cycles {
            g.cycle(&c.gun);
        }
        if self.kind == Some("gas") && cycles % 2 == 1 {
            self.heavy.gas_on = !self.heavy.gas_on;
        }
        if let Some(i) = pick {
            g.pick(&c.gun, i);
        }
    }
}

/// The mech's arms and Jump Jets in play.
pub struct MechPlugin;

impl Plugin for MechPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MechArms>()
            .add_systems(
                RunFixedMainLoop,
                (mech_demo, mech_input)
                    .chain()
                    .after(crate::presentation::tank_view::read_controls)
                    .after(crate::presentation::tank_view::script_controls)
                    .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
            )
            .add_systems(FixedUpdate, mech_step.after(PlaySet::Tank).before(PlaySet::Shells).run_if(resource_exists::<VoxelMap>).run_if(crate::core::battle_runs));
    }
}

/// The mech's film (`RUSTLINE_MECH_DEMO=1`, with `--shot` on the mech): the right button held from the second second
/// as the scripted left one, and once, at `RUSTLINE_MECH_DEMO_JUMP_S` (2.5 s) or at frame `RUSTLINE_MECH_DEMO_JUMP_F`
/// (to catch it in the air in the screenshot), a jump to the point `RUSTLINE_MECH_DEMO_JUMP_M` metres (25) ahead of the
/// hull.
#[allow(clippy::too_many_arguments)]
fn mech_demo(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    map: Option<Res<VoxelMap>>,
    blockers: Option<Res<Blockers>>,
    tanks: Query<&Tank>,
    mut c: ResMut<PlayerControls>,
    mut arms: ResMut<MechArms>,
    mut done: Local<(bool, u32)>,
    lo: Option<ResMut<Loadout>>,
) {
    if arms.rules.is_none() || std::env::var_os("RUSTLINE_MECH_DEMO").is_none() {
        return;
    }
    // rats5: demo weapons
    // `RUSTLINE_MECH_DEMO_ARMI=<left>,<right>`: those two weapons on the arms, the left button held 2 s in every 2.5
    if let Ok(v) = std::env::var("RUSTLINE_MECH_DEMO_ARMI")
        && let Some((l, r)) = v.split_once(',')
    {
        if let Some(mut lo) = lo
            && (lo.weapon != l || lo.extra.first().map(String::as_str) != Some(r))
        {
            lo.weapon = l.to_string();
            lo.extra = vec![r.to_string()];
            println!("rustline braccia: {l} a sinistra, {r} a destra");
        }
        let t = time.elapsed_secs();
        c.trigger = t > 1.0 && t % 2.5 < 2.0;
    }
    // rats5: demo weapons end
    let env = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(d);
    let t = time.elapsed_secs();
    done.1 += 1;
    c.coax = t > 1.0;
    let due = match std::env::var("RUSTLINE_MECH_DEMO_JUMP_F").ok().and_then(|v| v.parse::<u32>().ok()) {
        Some(f) => done.1 >= f,
        None => t > env("RUSTLINE_MECH_DEMO_JUMP_S", 2.5),
    };
    if !done.0
        && due
        && let Ok(tk) = tanks.single()
    {
        done.0 = true;
        println!("rustline salto chiesto al fotogramma {} ({t:.2} s)", done.1);
        // from the bearing asked, round by 30° to the first point it may land on (the map is new at each run)
        let Some(r) = arms.rules.clone() else { return };
        let m = env("RUSTLINE_MECH_DEMO_JUMP_M", 25.0);
        let at = |k: i32| {
            let a = tk.heading + (env("RUSTLINE_MECH_DEMO_JUMP_DEG", 0.0) + 30.0 * k as f32).to_radians();
            tk.pos + Vec2::new(a.sin(), a.cos()) * m
        };
        let free = |p: Vec2| map.as_deref().is_some_and(|mp| landing_ok(&cfg.tank, &r, &Over(mp, blockers.as_deref()), p));
        let p = (0..12).map(at).find(|&p| free(p)).unwrap_or_else(|| at(0));
        arms.want = Some(Vec3::new(p.x, 0.0, p.y));
    }
}

/// Before the fixed steps: the right button is the right arm's; a landing point picked for the Jump Jets is taken
/// from the systems' queue; in the air the mech is not driven.
pub(crate) fn mech_input(mut c: ResMut<PlayerControls>, mut arms: ResMut<MechArms>, actives: Option<ResMut<Actives>>) {
    let has = arms.rules.is_some();
    if !has {
        return;
    }
    let right = take_right(&mut c, has);
    if arms.right != right {
        arms.right = right;
    }
    if let Some(mut a) = actives
        && a.fire.iter().any(|(id, pts)| id == JUMP_ID && !pts.is_empty())
    {
        let mut keep = Vec::new();
        for (id, pts) in std::mem::take(&mut a.fire) {
            match pts.first() {
                Some(p) if id == JUMP_ID => arms.want = Some(*p),
                _ => keep.push((id, pts)),
            }
        }
        a.fire = keep;
    }
    if arms.jump.is_some() {
        c.drive = DriveInput::default();
    }
}

/// Each fixed step after the tank's: the rules of the hull picked, the right arm's numbers when the loadout changed,
/// the jump asked for, the jump under way and its landing, the right arm's fire.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn mech_step(
    mut commands: Commands,
    time: Res<Time>,
    cfg: Res<GameConfig>,
    map: Res<VoxelMap>,
    (blockers, content, pick, mission, trees): (Option<Res<Blockers>>, Option<Res<Content>>, Option<Res<HullPick>>, Option<Res<Mission>>, Option<Res<super::trees::Trees>>),
    (cat, lo, link, hcfg): (Option<Res<Catalog>>, Option<Res<Loadout>>, Option<Res<crate::presentation::interface::LoadoutLink>>, Option<Res<super::heavy::HeavyCfg>>),
    mut arms: ResMut<MechArms>,
    (mut battle, mut inf, mut hulls, mut actives): (Option<ResMut<Battle>>, Option<ResMut<Infantry>>, Option<ResMut<Hulls>>, Option<ResMut<Actives>>),
    controls: Res<PlayerControls>,
    mut tanks: Query<&mut Tank>,
) {
    let hull = pick.as_deref().map_or(super::hull::CONFIG_HULL, |p| p.0.as_str());
    if arms.hull != hull {
        let rules = content.as_deref().and_then(|c| MechRules::from_content(c, hull));
        *arms = MechArms { rules, hull: hull.to_string(), ..default() };
    }
    let Some(r) = arms.rules.clone() else { return };
    let (Some(cat), Some(lo), Ok(mut tank)) = (cat, lo, tanks.single_mut()) else { return };
    if tank.is_added() {
        // a new sector: on its feet, the right arm's racks full
        arms.jump = None;
        arms.want = None;
        arms.gun = None;
        // rats5: right heavy sector
        arms.heavy.missile_racks.clear();
        // rats5: right heavy sector end
    }
    // the right arm's weapon and its numbers, made again when the loadout or the vehicle's numbers change
    let key = (Base::from_config(&cfg), lo.clone());
    // the kind loaded, kept by the arm's next weapon if it loads it, as the left arm's (interface.rs `apply_loadout`)
    let mut loaded = 0;
    if arms.key.as_ref() != Some(&key) {
        let base = link.as_deref().map_or_else(|| Base::from_config(&cfg), |l| l.base);
        // rats5: right heavy weapon
        // any of the weapons, a heavy one too: it fires through the heavy weapons' step (arm_heavy.rs)
        let w = lo.extra.first().filter(|w| cat.weapon(w).is_some()).cloned();
        if arms.weapon != w {
            loaded = arms.gun.take().map_or(0, |g| g.loaded);
            arms.kind = w.as_deref().and_then(|w| super::heavy::kind_of(&cat, w));
            let racks = std::mem::take(&mut arms.heavy.missile_racks);
            arms.heavy = super::heavy::Heavy::default();
            arms.heavy.missile_racks = racks;
        }
        // rats5: right heavy weapon end
        arms.cfg = w.as_deref().map(|w| Arc::new(arm_game(&cfg, &base, &cat, &lo, w)));
        arms.weapon = w;
        arms.key = Some(key);
    }
    if arms.gun.is_none()
        && let Some(g) = arms.cfg.clone()
    {
        let mut gun = Gun::new(&g.gun, &g.shell, 7);
        gun.loaded = loaded;
        let ids: Vec<&str> = g.shell.iter().map(|d| d.id.as_str()).collect();
        let only: Vec<&str> = g.shell.iter().filter(|d| d.only).map(|d| d.id.as_str()).collect();
        let allowed = arms.weapon.as_deref().and_then(|w| cat.weapon(w)).map(|w| w.rounds.clone()).unwrap_or_default();
        loadout::fit_rounds(&mut gun.ammo, &mut gun.loaded, &ids, &only, &allowed);
        arms.gun = Some(gun);
    }
    let dt = time.delta_secs();
    let playing = mission.as_deref().is_none_or(|m| m.outcome == Outcome::Playing) && battle.as_deref().is_none_or(|b| b.tank_hp > 0.0);
    let ground = Over(&*map, blockers.as_deref());
    // the jump asked for: a landing point within reach, free and wide, never a building
    if let Some(want) = arms.want.take()
        && playing
        && arms.jump.is_none()
    {
        let to = jump_target(&r, tank.pos, want.xz());
        let name = cat.system(JUMP_ID).map_or_else(|| "Jump Jets".to_string(), |s| s.name.clone());
        let fault = landing_fault(&cfg.tank, &r, &ground, to);
        if fault.is_none() {
            arms.jump = Some(Jump::start(&r, &ground, tank.pos, tank.y, to, tank.heading));
            let cd = cat.system(JUMP_ID).map_or(60.0, |s| s.cd);
            if let Some(a) = actives.as_deref_mut() {
                a.used(JUMP_ID, cd);
            }
            if let Some(b) = battle.as_deref_mut() {
                b.say("Equipaggio", &format!("{name}!"));
            }
            println!("rustline salto: da ({:.1}, {:.1}) a ({:.1}, {:.1})", tank.pos.x, tank.pos.y, to.x, to.y);
        } else {
            println!("rustline salto rifiutato: ({:.1}, {:.1}), {}", to.x, to.y, fault.unwrap_or(""));
            if let Some(b) = battle.as_deref_mut() {
                b.say("Equipaggio", &format!("{name}: lì non si atterra ({}).", fault.unwrap_or("")));
            }
        }
    }
    // the jump under way: the mech rides its arc over whatever stands under it
    if let Some(mut j) = arms.jump.take() {
        let was = j.phase;
        j.tick(&r, dt);
        if j.phase != was {
            let (p, y) = j.pose().unwrap_or((j.to, j.y_to));
            println!("rustline salto: {:?} a ({:.1}, {:.1}), quota {y:.1} m, arco {:.1} m sopra la linea", j.phase, p.x, p.y, j.lift);
        }
        if let Some((p, y)) = j.pose() {
            tank.pos = p;
            tank.y = y;
            tank.vy = y;
            tank.speed = 0.0;
        }
        if std::mem::take(&mut j.touched) {
            land(&cfg, &r, j.to, &tank, battle.as_deref_mut(), inf.as_deref_mut(), hulls.as_deref_mut());
        }
        if j.phase != JumpPhase::Idle {
            arms.jump = Some(j);
        }
    }
    // the right arm: its own gun, laid on the one point from its own side
    let (Some(g), Some(mut gun)) = (arms.cfg.clone(), arms.gun.take()) else { return };
    let from = arm_tank(&tank, &r, 1.0);
    gun.tick(&g.gun, &g.tank, &tank, dt);
    let dist = controls.mouse.map_or(0.0, |m| (m.xz() - tank.pivot()).length().clamp(g.gun.min_range_m, g.gun.range_m));
    let mut sight = std::mem::take(&mut arms.sight);
    // its own weapon's way of flying: a howitzer lobs from this arm as from the left one
    let path = super::weapon_path(Some(&arms.heavy).filter(|_| arms.kind.is_some()), hcfg.as_deref(), dist);
    let trunks = trees.as_deref().map(|trees| super::gunnery::Trunks { trees, shell: arms.kind.is_none() });
    gun.sight_from(&g.gun, &map, &tank, &from, controls.mouse, dt, path, None, trunks, &mut sight);
    // rats5: right heavy aim
    // a heavy weapon: laid as the gun is, fired by the heavy weapons' step from this arm (arm_heavy.rs fire_arms)
    if arms.kind.is_some() {
        arms.sight = sight;
        arms.gun = Some(gun);
        return;
    }
    // rats5: right heavy aim end
    let pull = arms.right && playing;
    if gun.hold(&g.gun, pull, dt)
        && let Some(b) = battle.as_deref_mut()
    {
        b.say("Equipaggio", "Braccio destro: canne surriscaldate, ferma per qualche secondo!");
    }
    if (pull || gun.burst_left > 0)
        && playing
        && let Some(aim) = sight.aim
        && let Some(shell) = gun.try_fire(&g.gun, &map, &from, &aim)
    {
        let o = &g.gun.own;
        let (pr, pl) = (from.pivot(), arm_tank(&tank, &r, -1.0).pivot());
        println!("rustline braccio destro: {} dal perno ({:.1}, {:.1}), perno sinistro ({:.1}, {:.1}), {:.1} m fra i bracci", arms.weapon.as_deref().unwrap_or("?"), pr.x, pr.y, pl.x, pl.y, pr.distance(pl));
        commands.spawn((shell, Tracer { col: o.tracer, r_k: if o.tracer_r_k > 0.0 { o.tracer_r_k } else { 1.0 } }, ArmShell));
    }
    arms.sight = sight;
    arms.gun = Some(gun);
}

/// The landing at `at`: the men under it crushed, the vehicles there struck for the Jump Jets' damage, the mech
/// taking its share of it.
fn land(cfg: &GameConfig, r: &MechRules, at: Vec2, tank: &Tank, battle: Option<&mut Battle>, inf: Option<&mut Infantry>, hulls: Option<&mut Hulls>) {
    let Some(b) = battle else { return };
    let mut men = 0;
    if let Some(i) = inf {
        let all: Vec<(usize, usize, Vec2)> =
            i.squads.iter().enumerate().flat_map(|(s, q)| q.soldiers.iter().enumerate().filter(|(_, m)| m.afoot()).map(move |(k, m)| (s, k, m.pos))).collect();
        let under = crushed(r, at, all.iter().map(|m| m.2));
        men = under.len();
        for k in under {
            let (s, m, _) = all[k];
            b.strike_man(&cfg.ai, i, s, m, r.crush_damage, tank.pos);
        }
    }
    let mut hit = Vec::new();
    if let Some(h) = hulls {
        // the enemy's vehicles (the Horde's ids, under our transports'), not ours nor the obstacles (§1.1: «ai veicoli
        // nemici»)
        hit = struck(r, at, h.marks.iter().filter(|m| m.id < super::transport::TRANSPORT_BASE).map(|m| (m.id, m.pos, m.rad)));
        for &id in &hit {
            let own = OwnHit { damage: r.jump_damage, pen: r.jump_pen_mm, dtype: DType::He, stun_s: 0.0 };
            h.bursts.push(Burst {
                at: Vec3::new(at.x, tank.y + 1.0, at.y),
                on: Some(id),
                vel: Vec3::NEG_Y * 10.0,
                range: 0.0,
                pierce: false,
                dmg: None,
                blast: Some(0.0),
                horde: false,
                shot: None,
                shock: None,
                own: Some(own),
            });
        }
    }
    let lost = b.hurt_tank(self_damage(r, hit.len()));
    println!("rustline atterraggio: ({:.1}, {:.1}), {men} soldati schiacciati, {} veicoli colpiti, il mech perde {lost:.0}", at.x, at.y, hit.len());
    if men > 0 || !hit.is_empty() {
        b.say("Equipaggio", &format!("Atterraggio: {men} soldati schiacciati, {} veicoli colpiti.", hit.len()));
    }
}
