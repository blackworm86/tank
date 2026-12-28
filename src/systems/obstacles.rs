//! The map's obstacles drawn as models and destroyed whole (the director, 2026-12-04: voxels only for the ground, the
//! buildings and cover): car wrecks, Czech hedgehogs, hay bales, dumpsters, barrels, petrol pumps, lamps, signs and
//! wells. Their numbers are `obstacle.<id>` in data/base/obstacles.toml.
//!
//! - Each is an entity with a [`Hittable`] (its hit points and plates, the shared hit of P15 (b2)) and an [`Obstacle`]:
//!   its footprint, height, bearing and what it does.
//! - Standing, it rises over the soldiers' grid ([`NavGrid::stamp`](super::pathing::NavGrid::stamp)): its cells block
//!   a man's step and give the cover its `cover` says to one beside it. The stamp is put again when the grid reads its
//!   cells anew.
//! - One that `blocks` and is not crushed stops the player's tank as a wall would ([`Over`], the ground the hull
//!   rides on); one that `crush`es goes when the hull drives over it.
//! - It catches fire as the JS's cells do ([`obstacles_catch_fire`]): a fire lit beside one that burns (a car wreck by
//!   its tyres, hay, a wooden sign or well) catches it, and a patch burns at each of its sides; one standing burns
//!   down.
//! - Destroyed ([`Destroyed`], id from [`PROP_BASE`] up): its stamp is taken off, and it leaves what `dies` says: a
//!   burnt-out wreck (the model blackened and squat, drawn by the presentation), a scatter of debris, or nothing.

use bevy::prelude::*;

use super::{
    combat::Battle,
    debris::Debris,
    fire::Fires,
    fx::Fx,
    hittable::{Burst, Destroyed, HitSet, Hittable, HittablePlugin, Hulls, PROP_BASE},
    infantry::Infantry,
    pathing::NavStamp,
    tank::{Ground, Tank, TopKind, footprint},
};
use crate::{
    config::GameConfig,
    content::data::Content,
    world::{
        VoxelMap,
        fine::{FM_NAMES, FineIds, fm},
        plot::{Prop, PropKind},
    },
};

/// What a destroyed obstacle leaves (`dies`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dies {
    /// A burnt-out wreck where it stood.
    Wreck,
    /// A scatter of debris, and nothing standing.
    Debris,
    /// Nothing.
    Nothing,
}

/// One `obstacle.<id>` of the data.
#[derive(Clone, Debug, PartialEq)]
pub struct ObstacleDef {
    /// Hit points.
    pub hp: f32,
    /// Its plates, an `armour.<id>`.
    pub armour: String,
    /// The cover it gives a soldier beside it: 2 heavy, 1 light, 0 none.
    pub cover: u8,
    /// It stops a vehicle.
    pub blocks: bool,
    /// A vehicle driving over it destroys it.
    pub crush: bool,
    /// What it leaves.
    pub dies: Dies,
    /// The radius of the blast it bursts in when destroyed, metres (a fuel drum); 0 none.
    pub blast_m: f32,
    /// That blast's damage at its middle.
    pub blast_dmg: f32,
    /// The crater it digs in the ground, metres.
    pub crater_m: f32,
}

impl ObstacleDef {
    /// The entry `obstacle.<id>`; None when there is none or a field is missing.
    pub fn of(c: &Content, id: &str) -> Option<Self> {
        let e = c.entry("obstacle", id)?;
        let flag = |k: &str| e.fields.get(k).and_then(toml::Value::as_bool);
        let dies = match e.text("dies")? {
            "wreck" => Dies::Wreck,
            "debris" => Dies::Debris,
            _ => Dies::Nothing,
        };
        Some(Self {
            hp: e.num("hp")? as f32,
            armour: e.text("armour")?.to_owned(),
            cover: e.num("cover")? as u8,
            blocks: flag("blocks")?,
            crush: flag("crush")?,
            dies,
            blast_m: e.num("blast_m").unwrap_or(0.0) as f32,
            blast_dmg: e.num("blast_dmg").unwrap_or(0.0) as f32,
            crater_m: e.num("crater_m").unwrap_or(0.0) as f32,
        })
    }
}

/// The data's id of a kind of prop that is an obstacle; None for the props that are only looks (crates, tyres).
pub fn kind_id(k: PropKind) -> Option<&'static str> {
    Some(match k {
        PropKind::Wreck => "wreck",
        PropKind::Hedgehog => "hedgehog",
        PropKind::Hay => "hay",
        PropKind::Dumpster => "dumpster",
        PropKind::Barrel => "barrel",
        PropKind::FuelDrum => "fuel_drum",
        PropKind::Pump => "pump",
        PropKind::Lamp => "lamp",
        PropKind::Sign => "sign",
        PropKind::Well => "well",
        PropKind::Flag => "flag",
        PropKind::Drape => "drape",
        PropKind::HordeMast => "horde_mast",
        PropKind::HordeRelay => "horde_relay",
        PropKind::HordeCage => "horde_cage",
        PropKind::HordeTent => "horde_tent",
        PropKind::HordeScaffold => "horde_scaffold",
        PropKind::Crate | PropKind::Tyres | PropKind::Fire | PropKind::Beacon | PropKind::Bike | PropKind::Barrier | PropKind::Paint => return None,
    })
}

/// A prop's body as its model is: its footprint along its own x and z, and its height, metres. The obstacles out of
/// the voxels carry theirs ([`Prop::size`]); the 9e props are measured off their models.
pub fn body(p: &Prop) -> (Vec2, f32) {
    if p.size[0] > 0.0 {
        return (Vec2::new(p.size[0] as f32, p.size[2] as f32), p.size[1] as f32);
    }
    match p.kind {
        PropKind::Barrel | PropKind::FuelDrum => (Vec2::splat(0.6), 0.9),
        PropKind::Pump => (Vec2::new(0.6, 0.45), 1.6),
        PropKind::Lamp => (Vec2::splat(0.25), 5.0),
        PropKind::Well => (Vec2::splat(1.6), 2.4),
        PropKind::Sign => p.sign.map_or((Vec2::new(1.0, 0.2), 1.0), |s| (Vec2::new(s.w as f32, 0.2), s.h as f32)),
        _ => (Vec2::splat(1.0), 1.0),
    }
}

/// One obstacle of the map.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct Obstacle {
    /// What it is.
    pub kind: PropKind,
    /// Its data.
    pub def: ObstacleDef,
    /// Its foot's middle, metres.
    pub at: Vec3,
    /// Its footprint along its own x and z, metres.
    pub size: Vec2,
    /// Its height, metres.
    pub height: f32,
    /// Its bearing, radians (as the model is turned).
    pub yaw: f32,
    /// The fine material it is made of (its debris' colour).
    pub fm: u8,
    /// What it raised on the soldiers' grid, while it stands.
    pub stamp: Option<NavStamp>,
}

impl Obstacle {
    /// Whether the point (x, z) lies in its footprint.
    pub fn covers(&self, p: Vec2) -> bool {
        let d = p - self.at.xz();
        let (ax, az) = (Vec2::new(self.yaw.cos(), -self.yaw.sin()), Vec2::new(self.yaw.sin(), self.yaw.cos()));
        d.dot(ax).abs() <= self.size.x * 0.5 && d.dot(az).abs() <= self.size.y * 0.5
    }
}

/// The obstacle of the `index`-th prop, drawn at bearing `yaw`: its [`Hittable`] (id `PROP_BASE + index`) and its
/// [`Obstacle`]. None for a prop that is no obstacle or has no `obstacle.<id>` in the data.
pub fn obstacle_for(c: &Content, p: &Prop, index: usize, yaw: f32) -> Option<(Hittable, Obstacle)> {
    let def = ObstacleDef::of(c, kind_id(p.kind)?)?;
    let (size, height) = body(p);
    let rad = size.length() * 0.5;
    let at = Vec3::new(p.at[0] as f32, p.at[1] as f32, p.at[2] as f32);
    let fm = match (p.fm, p.kind) {
        (0, PropKind::Sign | PropKind::Well) => fm::WOOD,
        (0, PropKind::Hay) => fm::HAY,
        (0, _) => fm::RUST,
        (m, _) => m,
    };
    let hit = Hittable::new(PROP_BASE + index as u32, &def.armour, false, def.hp, rad, height);
    Some((hit, Obstacle { kind: p.kind, def, at, size, height, yaw, fm, stamp: None }))
}

/// The footprints that stop a vehicle: the standing obstacles that block and are not crushed.
#[derive(Resource, Clone, Debug, Default)]
pub struct Blockers {
    /// Each one's footprint (an [`Obstacle`] without its stamp).
    pub list: Vec<Obstacle>,
    /// The least a blocking obstacle rises to a vehicle, metres: a metre over the step a hull climbs
    /// (`tank.step_max_m`, the Horde's too), so a low one (a 1.5 m wreck) is a wall and not a step.
    pub wall_m: f32,
    /// The standing trees' 1 m cells (crate::systems::trees): each a wall to a hull (js trees.js `treeBlocks`).
    pub trees: std::collections::HashSet<[i32; 2]>,
}

impl Blockers {
    /// How far the obstacles standing on (x, z) rise over the ground there, metres (0 off them): each its height,
    /// at least [`Self::wall_m`].
    pub fn rise(&self, x: f32, z: f32) -> f32 {
        let p = Vec2::new(x, z);
        let tree = if self.trees.contains(&[x.floor() as i32, z.floor() as i32]) { self.wall_m.max(super::trees::TRUNK_M) } else { 0.0 };
        self.list.iter().filter(|o| o.covers(p)).map(|o| o.height.max(self.wall_m)).fold(tree, f32::max)
    }
}

/// The ground under the obstacles: a vehicle meets a blocking one as it meets a wall.
pub struct Over<'a, G: Ground>(pub &'a G, pub Option<&'a Blockers>);

impl<G: Ground> Ground for Over<'_, G> {
    fn sample(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        let (h, w) = self.0.sample(x, z)?;
        Some((h + self.1.map_or(0.0, |b| b.rise(x, z)), w))
    }

    fn top(&self, x: f32, z: f32) -> Option<f32> {
        Some(self.0.top(x, z)? + self.1.map_or(0.0, |b| b.rise(x, z)))
    }

    fn built_top(&self, x: f32, z: f32) -> bool {
        self.0.built_top(x, z)
    }

    fn top_kind(&self, x: f32, z: f32) -> TopKind {
        let Some(b) = self.1 else { return self.0.top_kind(x, z) };
        let p = Vec2::new(x, z);
        if b.trees.contains(&[x.floor() as i32, z.floor() as i32]) {
            TopKind::Tree
        } else if b.list.iter().any(|o| o.covers(p)) {
            TopKind::Thing
        } else {
            self.0.top_kind(x, z)
        }
    }
}

/// Each frame: the standing obstacles that block are the [`Blockers`], a wall to a hull.
pub fn track_blockers(cfg: Res<GameConfig>, mut b: ResMut<Blockers>, q: Query<(&Hittable, &Obstacle)>) {
    b.wall_m = cfg.tank.step_max_m + 1.0;
    b.list.clear();
    b.list.extend(q.iter().filter(|(h, o)| h.alive() && o.def.blocks && !o.def.crush).map(|(_, o)| Obstacle { stamp: None, ..o.clone() }));
}

/// Each frame: every standing obstacle that covers or blocks is stamped on the soldiers' grid, again when the grid
/// read its cells anew.
pub fn stamp_obstacles(inf: Option<ResMut<Infantry>>, mut q: Query<(&Hittable, &mut Obstacle)>) {
    let Some(mut inf) = inf else { return };
    for (h, mut o) in &mut q {
        if !h.alive() || (o.def.cover == 0 && !o.def.blocks) {
            continue;
        }
        if let Some(s) = o.stamp.take() {
            if inf.nav.stamp_holds(&s) {
                o.stamp = Some(s);
                continue;
            }
            // read again in part: the cells still raised come down first
            inf.nav.unstamp(&s);
        }
        let (at, size, yaw, height, cover) = (o.at.xz(), o.size, o.yaw, o.height, o.def.cover);
        o.stamp = Some(inf.nav.stamp(at, size, yaw, height, cover));
    }
}

/// Destroys an obstacle at once, whatever its hit points (crushed, or the ground under it gone): settled at `now` and
/// its end sent, as [`props_take_hits`](super::hittable::props_take_hits) does for a hit.
pub fn end_now(h: &mut Hittable, at: Vec3, now: f32, dead: &mut MessageWriter<Destroyed>) {
    if h.alive() {
        h.hp = 0.0;
        if h.settle(now) {
            dead.write(Destroyed { id: h.id, at, kind: h.armour.clone() });
        }
    }
}

/// Each step: the player's hull destroys the obstacles it drives over that a vehicle crushes.
pub fn crush_obstacles(
    cfg: Res<GameConfig>,
    time: Res<Time>,
    battle: Option<Res<Battle>>,
    tanks: Query<&Tank>,
    mut dead: MessageWriter<Destroyed>,
    mut q: Query<(&mut Hittable, &Obstacle)>,
) {
    let Ok(t) = tanks.single() else { return };
    let now = battle.map_or(time.elapsed_secs(), |b| b.t);
    let reach = cfg.tank.half_length_m.hypot(cfg.tank.half_width_m);
    for (mut h, o) in &mut q {
        if h.alive() && o.def.crush && o.at.xz().distance(t.pos) < reach + o.size.length() * 0.5 && footprint(&cfg.tank, t.pos, t.heading, 4, 6).any(|f| o.covers(f.at)) {
            end_now(&mut h, o.at, now, &mut dead);
        }
    }
}

/// How readily an obstacle catches fire (js/fire.js FMFIRE): the `burn` of its fine material in the map's table; a car
/// wreck burns by its tyres (js/structs.js fineCar: its metal never burns, its tyres do).
pub fn readiness(o: &Obstacle, map: &VoxelMap) -> f32 {
    let m = if o.kind == PropKind::Wreck { fm::TYRE } else { o.fm };
    FM_NAMES.get(m as usize).and_then(|n| map.materials.id_of(n)).and_then(|id| map.materials.get(id)).map_or(0.0, |d| d.burn)
}

/// The obstacles catch fire (js/fire.js igniteArea): a fire lit since the last frame where something set it (an
/// incendiary, the flamer, the laser: a patch that did not creep there), within a ground patch of an obstacle that
/// burns (standing, or a burnt-out wreck), catches it. In the JS each of its burnable cells in reach catches with
/// `ignite` times how readily it burns, so one with a few dozen of them nearly always does. Caught, once, a patch of
/// ground burns at each of its four sides, and one standing burns (`burn_t`) for as long as a patch does, losing its
/// hit points as a hull does.
#[allow(clippy::too_many_arguments)]
pub fn obstacles_catch_fire(
    cfg: Res<GameConfig>,
    time: Res<Time>,
    battle: Option<Res<Battle>>,
    map: Option<Res<VoxelMap>>,
    fires: Option<ResMut<Fires>>,
    mut seen: Local<Option<f32>>,
    mut lit: Local<std::collections::HashSet<u32>>,
    mut q: Query<(&mut Hittable, &Obstacle)>,
) {
    let (Some(map), Some(mut fires)) = (map, fires) else { return };
    let since = seen.unwrap_or(f32::NEG_INFINITY);
    let new: Vec<Vec2> = fires.list.iter().filter(|f| f.t0 > since && f.hops == 0 && f.voxel.is_none()).map(|f| f.at.xz()).collect();
    *seen = Some(fires.list.iter().map(|f| f.t0).fold(since, f32::max));
    if new.is_empty() {
        return;
    }
    let fc = &cfg.fire;
    let now = battle.map_or(time.elapsed_secs(), |b| b.t);
    for (mut h, o) in &mut q {
        let remains = !h.alive() && o.def.dies == Dies::Wreck;
        if lit.contains(&h.id) || !(h.alive() || remains) {
            continue;
        }
        let reach = o.size.length() * 0.5 + fc.ground_patch_m;
        if readiness(o, &map) <= 0.0 || !new.iter().any(|p| p.distance(o.at.xz()) <= reach) {
            continue;
        }
        lit.insert(h.id);
        let (ax, az) = (Vec2::new(o.yaw.cos(), -o.yaw.sin()), Vec2::new(o.yaw.sin(), o.yaw.cos()));
        let (hx, hz) = (o.size.x * 0.5 + fc.ground_patch_m * 0.5, o.size.y * 0.5 + fc.ground_patch_m * 0.5);
        for side in [ax * hx, -ax * hx, az * hz, -az * hz] {
            let p = o.at.xz() + side;
            fires.ground(&map, fc, p.x, p.y, 0);
        }
        if h.alive() {
            h.comps.burn_t = h.comps.burn_t.max(now + fc.ground_s);
        }
    }
}

/// The destroyed obstacles: the stamp off the grid, the debris thrown; a wreck stays for the presentation to burn,
/// the others go.
pub fn obstacles_destroyed(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    mut dead: MessageReader<Destroyed>,
    mut inf: Option<ResMut<Infantry>>,
    map: Option<Res<VoxelMap>>,
    mut debris: Option<ResMut<Debris>>,
    mut q: Query<(Entity, &Hittable, &mut Obstacle)>,
    mut drums: ResMut<DrumBlasts>,
) {
    let ids: Vec<u32> = dead.read().filter(|d| d.id >= PROP_BASE).map(|d| d.id).collect();
    if ids.is_empty() {
        return;
    }
    let fine = map.as_ref().and_then(|m| FineIds::resolve(&m.materials).ok());
    for (e, h, mut o) in &mut q {
        if !ids.contains(&h.id) {
            continue;
        }
        if let (Some(s), Some(inf)) = (o.stamp.take(), inf.as_mut()) {
            inf.nav.unstamp(&s);
        }
        if let (Some(d), Some(map), Some(f)) = (debris.as_mut(), map.as_ref(), fine.as_ref())
            && o.def.dies != Dies::Nothing
        {
            d.spawn(&cfg.debris, &chips(&o, map.voxel_m, f.0[o.fm as usize]), o.at + Vec3::Y * o.height * 0.5, map.voxel_m);
        }
        if o.def.blast_m > 0.0 {
            drums.0.push((o.at + Vec3::Y * o.height * 0.5, o.def.blast_m, o.def.blast_dmg, o.def.crater_m));
        }
        if o.def.dies != Dies::Wreck {
            commands.entity(e).despawn();
        }
    }
}

/// The fuel drums destroyed this frame, waiting to burst: where, their blast's radius and damage, their crater's
/// radius.
#[derive(Resource, Clone, Debug, Default)]
pub struct DrumBlasts(pub Vec<(Vec3, f32, f32, f32)>);

/// The fuel drums destroyed burst (M2 group 5): a crater in the voxels, the debris, a fireball, the blast on the men
/// and on the bodies round it (the other drums too, which may burst in turn), and the spilt fuel burning on the ground.
#[allow(clippy::too_many_arguments)]
pub fn blow_drums(
    cfg: Res<GameConfig>,
    mut drums: ResMut<DrumBlasts>,
    map: Option<ResMut<VoxelMap>>,
    mut parts: (Option<ResMut<Debris>>, Option<ResMut<Fx>>, Option<ResMut<Fires>>, MessageWriter<super::Blast>),
    mut foes: (Option<ResMut<Battle>>, Option<ResMut<Infantry>>, Option<ResMut<Hulls>>),
    tanks: Query<&Tank>,
    mut gone: Local<Vec<(IVec3, u8)>>,
) {
    if drums.0.is_empty() {
        return;
    }
    let Some(mut map) = map else {
        drums.0.clear();
        return;
    };
    let (debris, fx, fires, blasts) = &mut parts;
    let (battle, inf, hulls) = &mut foes;
    let tank = tanks.iter().next().map_or(Vec2::ZERO, |t| t.pos);
    for (at, r, dmg, crater) in std::mem::take(&mut drums.0) {
        gone.clear();
        let kg = crate::world::damage::kg_for_ground_r(&cfg.damage, crater);
        super::gunnery::blast_crater(&mut map, &cfg.damage, at, kg, &mut gone);
        if let Some(d) = debris.as_mut() {
            d.spawn(&cfg.debris, &gone, at, map.voxel_m);
        }
        if let Some(f) = fx.as_mut() {
            f.blast(&cfg.fx, at, r);
        }
        blasts.write(super::Blast { at, radius_m: r, pierce: false });
        if let Some(h) = hulls.as_mut() {
            h.bursts.push(Burst { at, on: None, vel: Vec3::ZERO, range: 0.0, pierce: false, dmg: Some(dmg), blast: Some(r), horde: false, shot: None, shock: None, own: None });
        }
        if let (Some(b), Some(i)) = (battle.as_mut(), inf.as_mut()) {
            b.blast(&cfg.ai, i, at, r, dmg, tank);
        }
        if let Some(f) = fires.as_mut() {
            for k in 0..3 {
                let a = k as f32 * 2.1;
                f.ground(&map, &cfg.fire, at.x + a.cos() * r * 0.3, at.z + a.sin() * r * 0.3, 0);
            }
        }
    }
    map.world.commit(cfg.world.skip_boxes_per_commit);
}

/// The voxels a destroyed obstacle's debris is thrown from: its body filled every half metre, in its material.
pub fn chips(o: &Obstacle, voxel_m: f32, mat: u8) -> Vec<(IVec3, u8)> {
    let mut out = Vec::new();
    let (ax, az) = (Vec2::new(o.yaw.cos(), -o.yaw.sin()), Vec2::new(o.yaw.sin(), o.yaw.cos()));
    let n = |l: f32| (l / 0.5).ceil().max(1.0) as i32;
    let (nx, ny, nz) = (n(o.size.x), n(o.height), n(o.size.y));
    for j in 0..ny {
        for k in 0..nz {
            for i in 0..nx {
                let (u, w) = ((i as f32 + 0.5) / nx as f32 - 0.5, (k as f32 + 0.5) / nz as f32 - 0.5);
                let p = o.at.xz() + ax * u * o.size.x + az * w * o.size.y;
                let y = o.at.y + (j as f32 + 0.5) / ny as f32 * o.height;
                out.push(((Vec3::new(p.x, y, p.y) / voxel_m).floor().as_ivec3(), mat));
            }
        }
    }
    out
}

/// The obstacles' side: blocking, the grid's stamps, crushing, the destroyed ones. The presentation spawns them.
pub struct ObstaclesPlugin;

impl Plugin for ObstaclesPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<HittablePlugin>() {
            app.add_plugins(HittablePlugin);
        }
        app.init_resource::<Blockers>()
            .init_resource::<DrumBlasts>()
            .add_systems(
                Update,
                (crush_obstacles.in_set(HitSet::Take), obstacles_catch_fire.before(HitSet::Take), (obstacles_destroyed, blow_drums, stamp_obstacles, track_blockers).chain().after(HitSet::Take)),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wreck() -> Obstacle {
        let def = ObstacleDef { hp: 100.0, armour: "a".into(), cover: 2, blocks: true, crush: false, dies: Dies::Wreck, blast_m: 0.0, blast_dmg: 0.0, crater_m: 0.0 };
        Obstacle { kind: PropKind::Wreck, def, at: Vec3::new(10.0, 1.0, 10.0), size: Vec2::new(4.0, 2.0), height: 1.75, yaw: std::f32::consts::FRAC_PI_2, fm: 7, stamp: None }
    }

    #[test]
    fn a_turned_wreck_covers_its_length_across_z() {
        let o = wreck();
        assert!(o.covers(Vec2::new(10.0, 11.8)) && !o.covers(Vec2::new(11.8, 10.0)), "turned a quarter, its 4 m run along z");
    }

    #[test]
    fn a_blocking_wreck_rises_over_the_ground_and_nothing_beside_it() {
        struct Flat;
        impl Ground for Flat {
            fn sample(&self, _: f32, _: f32) -> Option<(f32, f32)> {
                Some((1.0, 0.0))
            }
        }
        let b = Blockers { list: vec![wreck()], wall_m: 2.5, trees: Default::default() };
        let g = Over(&Flat, Some(&b));
        assert_eq!(g.sample(10.0, 10.0), Some((3.5, 0.0)), "1.75 m tall, a 2.5 m wall to a hull");
        assert_eq!(g.sample(14.0, 10.0), Some((1.0, 0.0)));
    }

    #[test]
    fn its_debris_comes_from_inside_its_body() {
        let o = wreck();
        let c = chips(&o, 0.25, 9);
        assert_eq!(c.len(), 4 * 4 * 8);
        assert!(c.iter().all(|&(v, m)| {
            let p = (v.as_vec3() + 0.5) * 0.25;
            m == 9 && (p.x - 10.0).abs() <= 1.25 && (p.z - 10.0).abs() <= 2.25 && (1.0..=2.9).contains(&p.y)
        }));
    }
}
