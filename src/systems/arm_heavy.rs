//! Two heavy weapons at once (design/ratti-nuove-unita.md §1: «il mech ne deve montare due, anche diverse, una per
//! braccio»; the coordinator, 2026-12-24: each with its own charge, heat, salvo, wire and points, the modular tank's
//! reserves too).
//!
//! The heavy weapons' step ([`heavy::fire_heavy`]) knows one weapon: the loadout's, with the [`Heavy`] state, the
//! game's numbers and the tank's gun and sight, fired from the tank's centre. On a hull with arms [`fire_arms`] runs it
//! once for each arm in one exclusive step, nothing else running between: the left arm's (the main weapon) with the
//! tank moved to that arm's pivot, then, when the right arm's weapon is a heavy one, with the right arm's own state,
//! numbers, name, gun and sight swapped in and back out ([`swap_right`]) and the tank at the right arm's pivot. The
//! step itself is unchanged: the hulls without arms run it as before. Each arm's shots leave its own drawn barrel: the
//! left arm's from the main weapon's effect points, the right arm's from the points its model names `.R`
//! (vehicle_model.rs mounts the right arm's weapon; `FX.muzzle.R`, `FX.launch.2.R` …), given to the step under their
//! plain names while it runs ([`right_points`]); a model with none leaves the pivot and the barrel's length, as before.
//! The left button is the left arm's trigger and
//! the right button the right's ([`arm_trigger`]; mech_view.rs gives the right arm's salvo Shift and the right
//! clicks), so the marks or the point laid with one never go to the other.
//!
//! The modular tank's reserves keep their heavy state as well: [`keep`] takes a weapon's own part of [`Heavy`] off as
//! the robot arm puts it in reserve, [`put_back`] gives it back when it comes into play again (arsenal.rs).

use std::sync::Arc;

use bevy::prelude::*;

use super::{
    PlayerControls, PlaySet,
    gunnery::{Gun, Sight},
    heavy::{self, FxPoints, Heavy, HeavyRound},
    loadout::Loadout,
    mech::{self, ArmShell, MechArms, MechRules},
    tank::Tank,
};
use crate::{config::GameConfig, world::VoxelMap};

/// The right arm's heavy trigger and the two arms' heavy weapons fired each from its own arm.
pub struct ArmHeavyPlugin;

impl Plugin for ArmHeavyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate, arm_trigger.after(heavy::take_trigger).before(PlaySet::Tank).run_if(crate::core::battle_runs)).add_systems(
            FixedUpdate,
            fire_arms.run_if(crate::core::battle_runs).run_if(resource_exists::<VoxelMap>).run_if(has_arms).after(PlaySet::Tank).after(mech::mech_step).before(PlaySet::Shells),
        );
    }
}

/// The hull in play has arms (the mech): its heavy weapons fire from them ([`fire_arms`]), not from the tank's centre.
pub fn has_arms(arms: Option<Res<MechArms>>) -> bool {
    arms.is_some_and(|a| a.rules.is_some())
}

/// Each fixed step, before the gun: the right arm's heavy weapon takes the right button held (not with Shift, its
/// salvo's marking), the mouse's point, and holds the hull still while its howitzer is in battery.
pub fn arm_trigger(keys: Option<Res<ButtonInput<KeyCode>>>, mut controls: ResMut<PlayerControls>, arms: Option<ResMut<MechArms>>) {
    let Some(mut arms) = arms else { return };
    if arms.kind.is_none() && arms.heavy.kind.is_none() && !arms.heavy.held {
        return;
    }
    let a = &mut *arms;
    a.heavy.kind = a.kind;
    if a.kind.is_none() {
        a.heavy.held = false;
        return;
    }
    if a.heavy.t < a.heavy.lock_t {
        controls.drive.fwd = 0.0;
        controls.drive.turn = 0.0;
    }
    let shift = keys.is_some_and(|k| k.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]));
    a.heavy.held = (a.right && !shift) || a.heavy.auto_hold;
    a.heavy.mouse = controls.mouse;
}

/// Each fixed step, after the gun, on a hull with arms: the heavy weapons' step for the main weapon from the left arm,
/// then for the right arm's heavy weapon, if it has one, from the right arm with its own state.
pub fn fire_arms(world: &mut World, mut lit: Local<[bool; 2]>) {
    let Some(r) = world.get_resource::<MechArms>().and_then(|a| a.rules.clone()) else { return };
    at_arm(world, &r, -1.0, run);
    say_shot(world, &r, -1.0, &mut lit[0]);
    if right_ready(world) {
        let pts = right_points(&world.resource::<Heavy>().fx_points, &world.resource::<MechArms>().weapon.clone().unwrap_or_default());
        swap_right(world);
        world.resource_mut::<Heavy>().bypass_change_detection().fx_points = pts;
        let before = heavy_rounds(world);
        at_arm(world, &r, 1.0, run);
        // the rounds it has just fired are the right arm's: a wire-guided missile is tied to its own arm (heavy.rs
        // `fly_heavy`), the same weapon on the other one too
        for e in heavy_rounds(world).into_iter().filter(|e| !before.contains(e)) {
            world.entity_mut(e).insert(ArmShell);
        }
        say_shot(world, &r, 1.0, &mut lit[1]);
        swap_right(world);
    }
}

/// The heavy rounds in the air.
fn heavy_rounds(world: &mut World) -> Vec<Entity> {
    world.query_filtered::<Entity, With<HeavyRound>>().iter(world).collect()
}

/// The right arm's `weapon`'s effect points among the drawn ones (`main`, the presentation's, written each frame): those
/// named `.R`, under their plain names, so the heavy step finds `FX.muzzle`, `FX.launch.2` … of that weapon; none when
/// its model has none (the step then keeps its fixed points).
pub fn right_points(main: &FxPoints, weapon: &str) -> FxPoints {
    FxPoints {
        weapon: weapon.to_string(),
        at: main.at.iter().filter_map(|(n, p, d)| n.strip_suffix(".R").map(|b| (b.to_string(), *p, *d))).collect(),
    }
}

/// The run's line when arm `side`'s heavy weapon (the state swapped in) starts a beam: where it starts and that arm's
/// pivot, the evidence that each shot leaves its own arm; `lit` holds while its beams last.
fn say_shot(world: &mut World, r: &MechRules, side: f32, lit: &mut bool) {
    let h = world.resource::<Heavy>();
    // the shot's own beam: the longest born this step (not a railgun's sparks as it charges, nor the arcs along its line)
    let shot = h.beams.iter().filter(|b| b.t == 0.0 && b.a.distance(b.b) > 4.0).max_by(|x, y| x.a.distance(x.b).total_cmp(&y.a.distance(y.b)));
    let (Some(kind), Some(a)) = (h.kind, shot.map(|b| b.a)) else {
        *lit = false;
        return;
    };
    if std::mem::replace(lit, true) {
        return;
    }
    // the nearest drawn barrel of that arm's weapon (its plain-named points: the right arm's are swapped in so)
    let barrel = h.fx_points.at.iter().filter(|q| !q.0.ends_with(".R")).map(|q| q.1.distance(a)).reduce(f32::min);
    let barrel = barrel.map_or_else(|| "nessun punto FX del modello".to_string(), |d| format!("{d:.2} m dal punto FX più vicino del modello"));
    let mut q = world.query::<&Tank>();
    let Ok(t) = q.single(world) else { return };
    let p = mech::arm_tank(t, r, side).pivot();
    println!("rustline braccio {} pesante: {kind} da ({:.1}, {:.1}), perno ({:.1}, {:.1}), {:.1} m dal perno, {barrel}", if side < 0.0 { "sinistro" } else { "destro" }, a.x, a.z, p.x, p.y, a.xz().distance(p));
}

/// The heavy weapons' step, once.
fn run(world: &mut World) {
    if let Err(e) = world.run_system_cached(heavy::fire_heavy) {
        warn!("the heavy weapons' step on an arm did not run: {e}");
    }
}

/// The tank at arm `side`'s pivot (-1 the left, 1 the right, mech.rs `arm_tank`), its ring at its centre, while `f`
/// runs; where it was after.
fn at_arm(world: &mut World, r: &MechRules, side: f32, f: fn(&mut World)) {
    let mut q = world.query::<&mut Tank>();
    let Ok(mut t) = q.single_mut(world) else {
        f(world);
        return;
    };
    let t = t.bypass_change_detection();
    let was = (t.pos, t.turret_at);
    t.pos = mech::arm_tank(t, r, side).pivot();
    t.turret_at = Vec2::ZERO;
    f(world);
    if let Ok(mut t) = q.single_mut(world) {
        let t = t.bypass_change_detection();
        (t.pos, t.turret_at) = was;
    }
}

/// The right arm has a heavy weapon with its numbers and gun, and the tank its gun and sight: [`swap_right`] swaps
/// all of them or none.
fn right_ready(world: &mut World) -> bool {
    let arms_ok = world.get_resource::<MechArms>().is_some_and(|a| a.kind.is_some() && a.weapon.is_some() && a.cfg.is_some() && a.gun.is_some());
    arms_ok
        && world.contains_resource::<Heavy>()
        && world.contains_resource::<GameConfig>()
        && world.contains_resource::<Loadout>()
        && world.query_filtered::<(&Gun, &Sight), With<Tank>>().single(world).is_ok()
}

/// The right arm's heavy weapon in place of the main one: its state, its numbers, its name in the loadout, its gun and
/// its sight swapped with the tank's, change detection untouched (nothing else runs before they are swapped back); a
/// second call swaps them back.
fn swap_right(world: &mut World) {
    world.resource_scope(|world, mut arms: Mut<MechArms>| {
        let a = arms.bypass_change_detection();
        let (Some(w), Some(cfg), Some(gun)) = (a.weapon.as_mut(), a.cfg.as_mut(), a.gun.as_mut()) else { return };
        std::mem::swap(world.resource_mut::<Heavy>().bypass_change_detection(), &mut a.heavy);
        std::mem::swap(world.resource_mut::<GameConfig>().bypass_change_detection(), Arc::make_mut(cfg));
        std::mem::swap(&mut world.resource_mut::<Loadout>().bypass_change_detection().weapon, w);
        if let Ok((mut g, mut s)) = world.query_filtered::<(&mut Gun, &mut Sight), With<Tank>>().single_mut(world) {
            std::mem::swap(g.bypass_change_detection(), gun);
            std::mem::swap(s.bypass_change_detection(), &mut a.sight);
        }
    });
}

/// A weapon's own part of the heavy state, taken off `h` as it goes into reserve (`h` left as for a weapon never
/// used): the rail gun's charge, the laser's heat, the howitzer's battery, the salvo's pod, marks and queue, the
/// flamethrower's fuel, the seeker's lock, gas or smoke. The missiles are kept by weapon already (`missile_racks`);
/// the beams, clouds, wire and clock are the tank's.
pub fn keep(h: &mut Heavy) -> Heavy {
    let mut k = Heavy::default();
    std::mem::swap(&mut k.charge, &mut h.charge);
    std::mem::swap(&mut k.hold_t, &mut h.hold_t);
    std::mem::swap(&mut k.heat, &mut h.heat);
    std::mem::swap(&mut k.lock, &mut h.lock);
    std::mem::swap(&mut k.lock_t, &mut h.lock_t);
    std::mem::swap(&mut k.why, &mut h.why);
    std::mem::swap(&mut k.why_t, &mut h.why_t);
    std::mem::swap(&mut k.clicks, &mut h.clicks);
    std::mem::swap(&mut k.unclicks, &mut h.unclicks);
    std::mem::swap(&mut k.pod, &mut h.pod);
    std::mem::swap(&mut k.marks, &mut h.marks);
    std::mem::swap(&mut k.queue, &mut h.queue);
    std::mem::swap(&mut k.q_t, &mut h.q_t);
    std::mem::swap(&mut k.pod_t, &mut h.pod_t);
    std::mem::swap(&mut k.fuel, &mut h.fuel);
    std::mem::swap(&mut k.flame_t, &mut h.flame_t);
    std::mem::swap(&mut k.flame_dry, &mut h.flame_dry);
    std::mem::swap(&mut k.seek, &mut h.seek);
    std::mem::swap(&mut k.seek_t, &mut h.seek_t);
    std::mem::swap(&mut k.gas_on, &mut h.gas_on);
    k
}

/// A weapon's own part of the heavy state, as [`keep`] took it off, back on `h` as it comes into play again.
pub fn put_back(h: &mut Heavy, k: Heavy) {
    h.charge = k.charge;
    h.hold_t = k.hold_t;
    h.heat = k.heat;
    h.lock = k.lock;
    h.lock_t = k.lock_t;
    h.why = k.why;
    h.why_t = k.why_t;
    h.clicks = k.clicks;
    h.unclicks = k.unclicks;
    h.pod = k.pod;
    h.marks = k.marks;
    h.queue = k.queue;
    h.q_t = k.q_t;
    h.pod_t = k.pod_t;
    h.fuel = k.fuel;
    h.flame_t = k.flame_t;
    h.flame_dry = k.flame_dry;
    h.seek = k.seek;
    h.seek_t = k.seek_t;
    h.gas_on = k.gas_on;
}
