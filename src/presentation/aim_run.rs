//! The proof of the aim (`RUSTLINE_MIRA=<folder>` with `--sandbox`, best with `RUSTLINE_FOG=0`; the director,
//! 2026-12-28: «il mirino ... si aggancia sempre ai piedi»): how far on the screen, in pixels, the middle of each ring
//! stands from the player's cross once the turret is laid, with the game's own cursor
//! ([`super::reticle::ScriptCursor`], read by the controls as the mouse).
//!
//! - **The gap** (`scarti.csv`): flat ground, a slope, a wall, a man standing and crouched (head, chest, legs, his
//!   side), a vehicle; 15, 40, 52 and 80 m off; the camera near and far, from four sides of the line of fire.
//! - **The drag** (`trascino.csv`): the cursor drawn slowly across a man and from his feet over his head, every frame:
//!   the gap, and how far the ring moved beyond the cross.
//! - **The shots** (`colpi.csv`): on a still man, the cursor on his chest and on his legs: the coax's rounds and the
//!   cannon's that strike his drawn figure.
//! - Photos of the coax held on a man and on the ground beside him. Then the game quits.

use std::{io::Write, path::PathBuf};

use bevy::{app::RunFixedMainLoopSystems, prelude::*};

use super::{
    camera::{RtsCamera, rig_transform},
    reticle::ScriptCursor,
};
use crate::{
    config::GameConfig,
    horde::{Fleet, Spawn},
    systems::{
        Blast, PlayerControls, StartPos, TankPrev,
        combat::{Battle, COAX_BY},
        gunnery::{DrawnMan, Gun, Sight},
        hittable::{Hulls, PROP_BASE},
        infantry::{Infantry, Side, ground_y},
        mech::MechArms,
        pathing::NavGrid,
        tank::Tank,
    },
    world::{VoxelMap, damage::ray_hit},
};

/// What the cursor is put on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum On {
    Flat,
    Slope,
    Wall,
    /// A man, crouched or not, at this share of his drawn figure's height and this far to the camera's right, metres.
    Man(bool, f32, f32),
    /// A vehicle, this share of its radius to the camera's right.
    Veh(f32),
}

impl On {
    fn name(self) -> String {
        match self {
            On::Flat => "terreno piano".into(),
            On::Slope => "pendio".into(),
            On::Wall => "muro".into(),
            On::Man(c, k, side) => format!(
                "uomo {}, {}",
                if c { "accucciato" } else { "in piedi" },
                match () {
                    () if side != 0.0 => "fianco",
                    () if k > 0.8 => "testa",
                    () if k > 0.4 => "petto",
                    () => "gambe",
                }
            ),
            On::Veh(s) => if s == 0.0 { "mezzo, centro".into() } else { "mezzo, lato".into() },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Gap,
    Drag { up: bool, k: f32 },
    Shots { cannon: bool },
    Photo(&'static str),
}

#[derive(Clone, Copy, Debug)]
struct Case {
    on: On,
    d: f32,
    /// The camera's distance and its bearing off the line of fire, degrees.
    cam: f32,
    off: f32,
    what: What,
}

/// Where the run is.
#[derive(Resource, Default)]
pub struct AimRun {
    dir: PathBuf,
    cases: Vec<Case>,
    i: usize,
    t: f32,
    wait: f32,
    /// The tank's spot, the line's bearing, the target's spot, and the point of a wall.
    at: Option<(Vec2, f32, Vec2, Vec3)>,
    squad: Option<usize>,
    veh: Option<u32>,
    trigger: bool,
    coax: bool,
    // the case's measures
    shots: u32,
    hits: u32,
    seen: Vec<(Vec3, Vec3)>,
    /// Where the shots that missed ended, metres past the man along the line (short of him below 0).
    miss: Vec<f32>,
    last: Option<(Vec2, Vec2)>,
    gaps: Vec<f32>,
    steps: Vec<f32>,
    fired: u32,
    next: f32,
    photo: bool,
    done: bool,
}

/// The proof's systems, only when it is asked for.
pub struct AimRunPlugin;

impl Plugin for AimRunPlugin {
    fn build(&self, app: &mut App) {
        let Some(dir) = std::env::var_os("RUSTLINE_MIRA").map(PathBuf::from) else { return };
        let _ = std::fs::create_dir_all(&dir);
        app.insert_resource(AimRun { dir, cases: cases(), ..default() })
            .add_systems(
                RunFixedMainLoop,
                (pose.before(super::tank_view::read_controls), hold_buttons.after(super::tank_view::read_controls))
                    .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
                    .run_if(resource_exists::<VoxelMap>),
            )
            .add_systems(Update, hold_camera.after(super::camera::follow_tank).before(super::camera::rts_apply))
            .add_systems(Last, measure);
    }
}

fn cases() -> Vec<Case> {
    let mut out = Vec::new();
    let ons = [
        On::Flat,
        On::Slope,
        On::Wall,
        On::Man(false, 0.9, 0.0),
        On::Man(false, 0.6, 0.0),
        On::Man(false, 0.2, 0.0),
        On::Man(false, 0.6, 0.35),
        On::Man(true, 0.9, 0.0),
        On::Man(true, 0.6, 0.0),
        On::Man(true, 0.2, 0.0),
        On::Veh(0.0),
        On::Veh(0.6),
    ];
    for on in ons {
        for d in [15.0, 40.0, 52.0, 80.0] {
            for cam in [35.0, 160.0] {
                for off in if on == On::Wall { [-50.0, -20.0, 25.0, 55.0] } else { [25.0, 115.0, 205.0, 295.0] } {
                    out.push(Case { on, d, cam, off, what: What::Gap });
                }
            }
        }
    }
    let man = |k| On::Man(false, k, 0.0);
    for (up, k) in [(false, 0.2), (false, 0.6), (false, 0.9), (true, 0.0)] {
        for d in [15.0, 40.0] {
            out.push(Case { on: man(k), d, cam: 45.0, off: 70.0, what: What::Drag { up, k } });
        }
    }
    for cannon in [false, true] {
        for d in [15.0, 40.0, 52.0, 80.0] {
            for k in [0.6, 0.2] {
                out.push(Case { on: man(k), d, cam: 60.0, off: 70.0, what: What::Shots { cannon } });
            }
        }
    }
    out.push(Case { on: man(0.6), d: 22.0, cam: 38.0, off: 60.0, what: What::Photo("coassiale-su-uomo") });
    out.push(Case { on: man(0.2), d: 22.0, cam: 38.0, off: 60.0, what: What::Photo("coassiale-sulle-gambe") });
    out.push(Case { on: On::Flat, d: 22.0, cam: 38.0, off: 60.0, what: What::Photo("coassiale-a-terra") });
    out.push(Case { on: On::Veh(0.0), d: 25.0, cam: 38.0, off: 60.0, what: What::Photo("coassiale-su-mezzo") });
    let keep = std::env::var("RUSTLINE_MIRA_FILTRO").unwrap_or_default();
    out.into_iter().filter(|c| format!("{:?} {}", c.what, c.on.name()).contains(&keep)).collect()
}

/// The camera's unit right on the ground for a bearing `yaw` of the rig.
fn right_of(yaw: f32) -> Vec3 {
    Vec3::new(yaw.cos(), 0.0, -yaw.sin())
}

fn eye(cfg: &GameConfig, focus: Vec3, yaw: f32, dist: f32) -> Vec3 {
    rig_transform(&cfg.camera, &RtsCamera { focus: focus.xz(), focus_y: focus.y, yaw, yaw_target: yaw, dist }).translation
}

/// The spot for a case: the tank's, the line's bearing, the target's spot and, on a wall, the point of its face. The
/// line is clear: no `others` (men, vehicles, obstacles) within 4 m of it, no ground or wall in the coax's way,
/// nor, for the shots, a tree or a wall's cell of the men's grid, which stops the rounds too.
fn find(cfg: &GameConfig, map: &VoxelMap, nav: &NavGrid, others: &[Vec2], from: Vec2, c: &Case) -> Option<(Vec2, f32, Vec2, Vec3)> {
    let h = |p: Vec2| map.height_at(p.x, p.y);
    let side = map.side_m();
    let inside = |p: Vec2| p.min_element() > 10.0 && p.max_element() < side - 10.0;
    let dry = |p: Vec2| {
        let (g, top) = map.column((p.x / map.voxel_m) as usize, (p.y / map.voxel_m) as usize);
        g == top
    };
    let n = 26;
    let mut spots: Vec<Vec2> = (-n..=n).flat_map(|i| (-n..=n).map(move |j| from + Vec2::new(i as f32, j as f32) * 6.0)).collect();
    spots.sort_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
    let vm = map.voxel_m;
    let sees = |a: Vec3, b: Vec3| ray_hit(&map.world, a / vm, (b - a).normalize_or_zero(), (a.distance(b) - 0.5).max(0.0) / vm, |_| true).is_none();
    for p0 in spots {
        if !inside(p0) || !dry(p0) || [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y].iter().any(|o| (h(p0 + *o * 2.5) - h(p0)).abs() > 0.5) {
            continue;
        }
        for b in 0..12 {
            let a = (b as f32 * 30.0 + 7.0).to_radians();
            let f = Vec2::new(a.sin(), a.cos());
            let t = p0 + f * c.d;
            if !inside(t) || others.iter().any(|o| (*o - p0 - f * (*o - p0).dot(f).clamp(0.0, c.d + 4.0)).length() < 4.0) {
                continue;
            }
            let gun = Vec3::new(p0.x, h(p0) + 2.0, p0.y);
            let yaw = a + std::f32::consts::PI + c.off.to_radians();
            if c.on == On::Wall {
                let to = Vec3::new(t.x, h(p0) + 1.6, t.y);
                let Some((_, q)) = ray_hit(&map.world, gun / vm, (to - gun).normalize(), c.d * 1.15 / vm, |_| true) else { continue };
                let q = q * vm;
                let dd = (q.xz() - p0).length();
                let past = q.xz() + f * 0.4;
                if dd < c.d * 0.8 || h(past) < q.y + 1.5 || h(q.xz() - f * 1.0) > q.y - 0.8 || !sees(eye(cfg, q, yaw, c.cam), q) {
                    continue;
                }
                return Some((p0, a, q.xz(), q));
            }
            if !dry(t) {
                continue;
            }
            let round = |r: f32, m: f32| [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y].iter().all(|o| (h(t + *o * r) - h(t)).abs() < m);
            // even ground where the target stands; a slope: real sloping ground, a metre or more in the last ten and
            // no step over a voxel's in it, not a wall's top
            let ok = if c.on == On::Slope {
                let last: Vec<f32> = (0..=12).map(|k| h(t + f * (2.0 - k as f32))).collect();
                (last[2] - last[12]).abs() >= 1.0 && (last[0] - last[4]).abs() + (last[2] - last[7]).abs() >= 0.4 && last.windows(2).all(|w| (w[0] - w[1]).abs() <= vm + 0.05) && round(2.0, 1.1)
            } else {
                (h(t) - h(p0)).abs() < 0.5 && round(2.0, 0.3)
            };
            let g = Vec3::new(t.x, h(t), t.y);
            let coax = Vec3::new(p0.x, h(p0) + 1.7, p0.y) + Vec3::new(f.x, 0.0, f.y) * 2.2;
            // ... and no wall's corner beside it, within the rounds' scatter
            let aside = Vec3::new(f.y, 0.0, -f.x) * 1.2;
            if !ok || !sees(gun, g + Vec3::Y * 0.3) || [-1.0, 0.0, 1.0].iter().any(|k| !sees(coax, g + aside * *k + Vec3::Y * 0.1)) || !sees(eye(cfg, g, yaw, c.cam), g + Vec3::Y * 0.1) {
                continue;
            }
            if matches!(c.what, What::Shots { .. })
                && let Some((q, k)) = [-1.0, 0.0, 1.0].iter().find_map(|k| {
                    let to = g + aside * *k + Vec3::Y * 0.1;
                    (4..(c.d * 2.0) as i32 - 2).map(|s| coax.lerp(to, s as f32 / (c.d * 2.0))).find_map(|q| nav.cell_at(q.xz()).filter(|k| nav.top_at(*k) > q.y).map(|k| (q, k)))
                })
            {
                println!("rustline mira: {} m, linea chiusa a {q:?}: albero o ostacolo {}, suolo {:.1}, griglia {:.1}", c.d, nav.props.contains_key(&(k.x as usize + nav.n[0] * k.y as usize)), h(q.xz()), nav.top_at(k));
                continue;
            }
            return Some((p0, a, t, g));
        }
    }
    None
}

/// Before the controls: the case's field held as it wants it, and the cursor on its point.
fn pose(world: &mut World) {
    world.resource_scope(|w, mut run: Mut<AimRun>| {
        if run.done || run.i >= run.cases.len() {
            return;
        }
        let dt = w.resource::<Time<Real>>().delta_secs();
        run.wait += dt;
        if run.wait < 8.0 || !w.contains_resource::<Infantry>() || !w.contains_resource::<Battle>() || !w.contains_resource::<StartPos>() {
            return;
        }
        let from = w.resource::<StartPos>().0;
        let cfg = w.resource::<GameConfig>().clone();
        if run.squad.is_none() {
            let s = w.resource_scope(|w, mut inf: Mut<Infantry>| inf.spawn_band(w.resource::<VoxelMap>(), &cfg.infantry, &cfg.role, &cfg.pathing, from + Vec2::splat(12.0), &cfg.enemy.role, 1, 1.0e6, Side::Raider).ok());
            run.squad = s;
            w.resource_mut::<Fleet>().ask(Spawn { kind: "buggy".into(), at: from + Vec2::new(-14.0, 14.0), spread: 4.0, tier: 1, band: None, wps: Vec::new(), alert: None, hp_k: 1.0, title: None });
            run.wait = 6.0;
            println!("rustline mira: {} casi", run.cases.len());
            return;
        }
        if run.veh.is_none() {
            run.veh = w.resource::<Fleet>().vehs.iter().filter(|v| v.hit.alive()).min_by(|a, b| a.d.pos.distance(from).total_cmp(&b.d.pos.distance(from))).map(|v| v.d.id);
        }
        w.resource_mut::<Battle>().raiders_still = true;
        let case = run.cases[run.i];
        if run.at.is_none() {
            let mut others: Vec<Vec2> = w.resource::<Fleet>().vehs.iter().filter(|v| Some(v.d.id) != run.veh).map(|v| v.d.pos).collect();
            others.extend(w.resource::<Infantry>().squads.iter().enumerate().filter(|(s, _)| Some(*s) != run.squad).flat_map(|(_, q)| q.soldiers.iter()).filter(|m| m.alive()).map(|m| m.pos));
            others.extend(w.get_resource::<Hulls>().into_iter().flat_map(|h| h.marks.iter()).filter(|m| m.id >= PROP_BASE).map(|m| m.pos));
            run.at = find(&cfg, w.resource::<VoxelMap>(), &w.resource::<Infantry>().nav, &others, from, &case);
            (run.t, run.shots, run.hits, run.fired, run.next, run.photo) = (0.0, 0, 0, 0, 0.0, false);
            (run.last, run.trigger, run.coax) = (None, false, false);
            run.gaps.clear();
            run.steps.clear();
            run.seen.clear();
            run.miss.clear();
            let Some((p0, a, ..)) = run.at else {
                println!("rustline mira: nessun posto per {:?}", case);
                run.i += 1;
                return;
            };
            let mut q = w.query::<(&mut Tank, &mut TankPrev)>();
            w.resource_scope(|w, map: Mut<VoxelMap>| {
                if let Ok((mut t, mut prev)) = q.single_mut(w) {
                    let coax_at = t.coax_at;
                    let turret_at = t.turret_at;
                    if let Some(mut n) = Tank::spawn_near(&cfg.tank, &*map, p0, a) {
                        (n.coax_at, n.turret_at, n.turret_yaw) = (coax_at, turret_at, a);
                        prev.0 = n.clone();
                        *t = n;
                    }
                }
            });
        }
        run.t += dt;
        let Some((_, a, spot, face)) = run.at else { return };
        let yaw = a + std::f32::consts::PI + case.off.to_radians();
        let far = Vec2::new(6.0, 6.0);
        // the man and the vehicle: on the target's spot, or well out of the way
        let man_on = matches!(case.on, On::Man(..)) || case.what == What::Photo("coassiale-a-terra");
        let man_at = if case.what == What::Photo("coassiale-a-terra") { spot + Vec2::new(a.cos(), -a.sin()) * 1.6 } else { spot };
        let (gy, fy) = {
            let map = w.resource::<VoxelMap>();
            // the ground the case began with: the cannon digs under him
            (if man_on && case.what == (What::Shots { cannon: true }) { face.y } else { ground_y(map, man_at) }, ground_y(map, far))
        };
        let mut feet = None;
        let mut inf = w.resource_mut::<Infantry>();
        if let Some(m) = run.squad.and_then(|s| inf.squads.get_mut(s)).and_then(|q| q.soldiers.first_mut()) {
            let (p, y) = if man_on { (man_at, gy) } else { (far, fy) };
            (m.pos, m.prev, m.y, m.dest) = (p, p, y, None);
            m.path.clear();
            m.crouch = matches!(case.on, On::Man(true, ..));
            m.hp = m.max_hp;
            m.heading = a + std::f32::consts::PI;
            feet = Some(DrawnMan::of(&cfg.infantry, m));
        }
        let veh_on = matches!(case.on, On::Veh(_));
        let mut veh = None;
        if let Some(v) = run.veh.and_then(|id| w.resource_mut::<Fleet>().into_inner().vehs.iter_mut().find(|v| v.d.id == id)) {
            let (p, y) = if veh_on { (spot, face.y) } else { (far + Vec2::X * 5.0, fy) };
            (v.d.pos, v.y, v.vy, v.pitch, v.roll) = (p, y, y, 0.0, 0.0);
            v.d.heading = a + 0.8;
            v.hit.hp = v.hit.max_hp;
            veh = Some((Vec3::new(p.x, y, p.y), v.d.rad, v.hit.top));
        }
        let r = right_of(yaw);
        let on = match (case.on, case.what) {
            (On::Man(_, _, _), What::Drag { up, k }) => {
                let Some(m) = feet else { return };
                // 1.2 m/s across the man, or up over him
                let s = (run.t - 1.0).max(0.0) * 0.9 - 1.8;
                if up { m.feet + Vec3::Y * (s + 1.0) } else { m.feet + Vec3::Y * m.h * k + r * s }
            }
            (On::Man(_, k, side), _) => {
                let Some(m) = feet else { return };
                m.feet + Vec3::Y * m.h * k + r * side
            }
            (On::Veh(s), _) => {
                let Some((p, rad, top)) = veh else { return };
                p + Vec3::Y * top * 0.5 + r * rad * s
            }
            _ => face,
        };
        w.resource_mut::<ScriptCursor>().0 = Some(on);
        // the gun laid at once, cold and shut
        let mut q = w.query::<(&mut Tank, &mut Gun)>();
        if let Ok((mut t, mut g)) = q.single_mut(w) {
            if !matches!(case.what, What::Drag { .. })
                && let Some(want) = t.aim_want
            {
                t.turret_yaw = want;
            }
            if case.what == (What::Shots { cannon: true }) {
                g.spread = g.spread.min(cfg.gun.spread_min * cfg.gun.spread_k);
                run.trigger = run.t > 1.0 && run.t >= run.next && run.fired < 12;
                if run.trigger {
                    g.reload = 0.0;
                    run.next = run.t + 0.5;
                    run.fired += 1;
                }
            }
        }
        run.coax = !matches!(case.what, What::Shots { cannon: true }) && run.t > 0.15 && w.get_resource::<MechArms>().is_none_or(|m| m.rules.is_none());
        let mut b = w.resource_mut::<Battle>();
        (b.coax_heat, b.coax_jam) = (0.0, false);
        b.tank_hp = b.tank_hp.max(200.0);
    });
}

/// After the controls: the case's buttons.
fn hold_buttons(run: Res<AimRun>, mut c: ResMut<PlayerControls>) {
    if !run.done && run.at.is_some() {
        (c.trigger, c.coax) = (run.trigger, run.coax);
        c.drive = default();
    }
}

/// The case's view.
fn hold_camera(run: Res<AimRun>, mut q: Query<&mut RtsCamera>) {
    let (Some((_, a, _, face)), Some(c), false) = (run.at, run.cases.get(run.i), run.done) else { return };
    for mut rig in &mut q {
        rig.focus = face.xz();
        rig.focus_y = face.y;
        rig.yaw = a + std::f32::consts::PI + c.off.to_radians();
        rig.yaw_target = rig.yaw;
        rig.dist = c.cam;
    }
}

/// At the frame's end: what the screen shows, and the case's line when it is over.
#[allow(clippy::too_many_arguments)]
fn measure(
    mut run: ResMut<AimRun>,
    cfg: Res<GameConfig>,
    script: Option<Res<ScriptCursor>>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    tanks: Query<(&Tank, &Sight)>,
    arms: Option<Res<MechArms>>,
    (inf, battle, mut blasts): (Option<Res<Infantry>>, Option<Res<Battle>>, MessageReader<Blast>),
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let bursts: Vec<Vec3> = blasts.read().map(|b| b.at).collect();
    if run.done || run.wait < 6.0 {
        return;
    }
    let Some(case) = run.cases.get(run.i).copied() else {
        run.done = true;
        println!("rustline mira: finito");
        exit.write(AppExit::Success);
        return;
    };
    let (Some(on), Some((cam, gt)), Ok((tank, sight))) = (script.and_then(|s| s.0), cams.iter().next(), tanks.single()) else { return };
    if run.at.is_none() {
        return;
    }
    let px = |p: Vec3| cam.world_to_viewport(gt, p).ok();
    let Some(cross) = px(on) else { return };
    let gap = |p: Option<Vec3>| p.and_then(px).map(|q| q.distance(cross));
    let gun = sight.surface.as_ref().map(|s| s.c);
    let coax = sight.coax.as_ref().map(|s| s.surface.c);
    let right = arms.as_deref().filter(|a| a.rules.is_some()).and_then(|a| a.sight.surface.as_ref().map(|s| s.c));
    let dir = run.dir.clone();
    let write = |file: &str, line: String| {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(file)) {
            let _ = writeln!(f, "{line}");
        }
    };
    let n = |g: Option<f32>| g.map_or("-".to_string(), |v| format!("{v:.1}"));
    let mut over = false;
    match case.what {
        What::Gap => {
            if run.t > 0.55 {
                let ob = sight.line.obstructed().is_some();
                let cb = sight.coax.as_ref().is_some_and(|c| c.blocked);
                write("scarti.csv", format!("{};{};{};{};{};{};{};{ob};{cb};{};{}", case.on.name(), case.d, case.cam, case.off, n(gap(gun)), n(gap(coax)), n(gap(right)), tank.aligned, sight.aim.is_some_and(|a| a.out_of_range)));
                over = true;
            }
        }
        What::Drag { up, k } => {
            if run.t > 1.0
                && let Some(g) = gun.and_then(px)
            {
                if let Some((g0, c0)) = run.last {
                    let step = (g.distance(g0) - cross.distance(c0)).max(0.0);
                    run.steps.push(step);
                    run.gaps.push(g.distance(cross));
                    write("trascino-fotogrammi.csv", format!("{};{:.3};{:.0};{:.0};{:.1};{};{:.1};{};{}", run.i, run.t, cross.x, cross.y, g.distance(cross), n(gap(coax)), step, tank.aligned, sight.line.obstructed().is_some()));
                }
                run.last = Some((g, cross));
            }
            if run.t > 5.0 {
                let max = |v: &[f32]| v.iter().copied().fold(0.0, f32::max);
                let over2 = run.gaps.iter().filter(|g| **g > 2.0).count();
                write("trascino.csv", format!("{};{};{};{};{:.1};{:.1};{over2}", if up { "dai piedi oltre la testa".to_string() } else { format!("di lato, {k} della figura") }, case.d, case.cam, run.gaps.len(), max(&run.gaps), max(&run.steps)));
                over = true;
            }
        }
        What::Shots { cannon } => {
            let man = run.squad.and_then(|s| inf.as_ref()?.squads.get(s)?.soldiers.first()).map(|m| DrawnMan::of(&cfg.infantry, m));
            if let (Some(m), Some(b)) = (man, battle.as_deref()) {
                let inside = |p: Vec3, r: f32| p.xz().distance(m.feet.xz()) <= m.r + r && p.y >= m.feet.y - 0.1 && p.y <= m.feet.y + m.h + 0.1;
                if cannon {
                    let hits = bursts.iter().filter(|p| inside(**p, 0.5)).count() as u32;
                    let far = |p: &Vec3| (p.xz() - tank.pos).length() - (m.feet.xz() - tank.pos).length();
                    run.miss.extend(bursts.iter().filter(|p| !inside(**p, 0.5)).map(far));
                    run.hits += hits;
                    run.shots += bursts.len() as u32;
                } else {
                    let fresh: Vec<(Vec3, Vec3)> = b.tracers.iter().filter(|t| t.side == Side::Player && t.by == COAX_BY).map(|t| (t.from, t.to)).collect();
                    let new: Vec<Vec3> = fresh.iter().filter(|t| !run.seen.contains(t)).map(|t| t.1).collect();
                    run.shots += new.len() as u32;
                    let far = |p: &Vec3| (p.xz() - tank.pos).length() - (m.feet.xz() - tank.pos).length();
                    run.miss.extend(new.iter().filter(|p| !inside(**p, 0.05)).map(far));
                    run.hits += new.iter().filter(|p| inside(**p, 0.05)).count() as u32;
                    run.seen = fresh;
                }
            }
            if run.t > if cannon { 9.0 } else { 6.0 } {
                write("colpi.csv", format!("{};{};{};{};{};{:?}", if cannon { "cannone" } else { "coassiale" }, case.on.name(), case.d, run.shots, run.hits, run.miss.iter().map(|m| m.round() as i32).collect::<Vec<_>>()));
                over = true;
            }
        }
        What::Photo(name) => {
            if run.t > 1.6 && !run.photo {
                use bevy::render::view::screenshot::{Screenshot, save_to_disk};
                run.photo = true;
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(run.dir.join(format!("{name}.png"))));
            }
            over = run.t > 2.6;
        }
    }
    if over {
        run.i += 1;
        run.at = None;
    }
}
