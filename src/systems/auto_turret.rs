//! The Rats' automatic turret for the tank (design/ratti-nuove-unita.md §3, «Torretta automatica»): armed with its key,
//! a click on free ground within `turret_reach_m` (30 m) of the tank sets it down there ([`free_spot`]: the nearest
//! free cell to the click within `turret_free_m`, never a roof, deep water, a building or an obstacle; none, and it is
//! refused without waiting); it stands `turret_s` (30 s) and fires on its own on the nearest raider or Horde vehicle it
//! sees within `turret_range_m`, its rounds landed with our men's ([`Battle::carried`], ours). The raiders see it: it
//! is one of the bodies they fire at ([`Battle::carriers`]), their rounds and the Horde's bursts hurt it, and at no hit
//! points left it is a wreck for `turret_wreck_s`. Its time over, it is gone. The model is
//! `assets/models/ratti_torretta.glb`, `ratti_torretta_distrutta.glb` once destroyed
//! (`crate::presentation::turret_view`).

use bevy::prelude::*;

use super::{
    PlaySet,
    combat::{Battle, CombatCfg, ForeignRound, HullMark, Target, hit_chance, sees},
    fx::Fx,
    hittable::{Burst, SmallHit},
    infantry::{Infantry, Side},
    pathing::{NavGrid, PathCfg, TOP_GROUND},
    tank::Tank,
    transport::TRANSPORT_BASE,
};
use crate::{config::GameConfig, content::data::Content};

/// The first id of a turret: in the transports' range, above any of theirs (they and the Horde's hulls take only the
/// hits on their own ids).
pub const TURRET_BASE: u32 = TRANSPORT_BASE + (1 << 18);

/// The turret's numbers (`rules.upgrades.turret_*`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TurretRules {
    /// Seconds it stands; how near the tank it is set down; how far from the click a free spot may be, metres.
    pub life_s: f32,
    /// See `life_s`.
    pub reach_m: f32,
    /// See `life_s`.
    pub free_m: f32,
    /// Its gun: reach, metres; damage a round; seconds between two; accuracy; suppression a round.
    pub range_m: f32,
    /// See `range_m`.
    pub damage: f32,
    /// See `range_m`.
    pub rate_s: f32,
    /// See `range_m`.
    pub acc: f32,
    /// See `range_m`.
    pub sup: f32,
    /// How fast it turns, radians a second; its muzzle over the ground, metres.
    pub turn: f32,
    /// See `turn`.
    pub muzzle_m: f32,
    /// Its hit points; the share of a rifle's round it takes; seconds its wreck stays.
    pub hp: f32,
    /// See `hp`.
    pub bullet_k: f32,
    /// See `hp`.
    pub wreck_s: f32,
}

impl TurretRules {
    /// Read from the data.
    pub fn from_content(c: &Content) -> Self {
        let n = |k: &str| c.rule("upgrades", k).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).unwrap_or(0.0) as f32;
        Self {
            life_s: n("turret_s"),
            reach_m: n("turret_reach_m"),
            free_m: n("turret_free_m"),
            range_m: n("turret_range_m"),
            damage: n("turret_damage"),
            rate_s: n("turret_rate_s"),
            acc: n("turret_acc"),
            sup: n("turret_sup"),
            turn: n("turret_turn_deg").to_radians(),
            muzzle_m: n("turret_muzzle_m"),
            hp: n("turret_hp"),
            bullet_k: n("turret_bullet_k"),
            wreck_s: n("turret_wreck_s"),
        }
    }
}

/// One turret on the field.
#[derive(Clone, Debug, PartialEq)]
pub struct Turret {
    /// Its id ([`TURRET_BASE`] up), where, its ground's height, its gun's bearing (radians, as the tank's).
    pub id: u32,
    /// See `id`.
    pub at: Vec2,
    /// See `id`.
    pub y: f32,
    /// See `id`.
    pub yaw: f32,
    /// Its hit points.
    pub hp: f32,
    /// Fight seconds it stands till.
    pub until: f32,
    /// Seconds till its gun is ready.
    pub cool: f32,
    /// Where its gun aims, while it has a foe.
    pub aim: Option<Vec3>,
    /// Fight seconds it was destroyed.
    pub dead: Option<f32>,
}

impl Turret {
    /// Whether it stands and fires.
    pub fn alive(&self) -> bool {
        self.dead.is_none() && self.hp > 0.0
    }
}

/// The turrets on the field, and the fight's clock at the last step.
#[derive(Resource, Clone, Debug, Default)]
pub struct Turrets {
    /// See the type.
    pub list: Vec<Turret>,
    /// See the type.
    pub t: f32,
    /// The rules, read when the data are.
    pub rules: Option<TurretRules>,
    next: u32,
    /// Rounds fired by every turret, all told.
    pub fired: u32,
    /// Rounds and bursts that reached a turret, all told.
    pub took: u32,
    /// What happened since the last look: (id, destroyed) for each turret destroyed or gone, for the radio.
    pub said: Vec<(u32, bool)>,
    /// The raiders no eye of ours sees in their camouflage ([`super::combat::Battle::veiled`]): not fired at.
    pub veiled: std::collections::HashSet<(usize, usize)>,
}

impl Turrets {
    /// A turret set down at `at` (its ground `y`) at fight second `now`: its id.
    pub fn deploy(&mut self, at: Vec2, y: f32, now: f32, r: &TurretRules) -> u32 {
        self.next += 1;
        let id = TURRET_BASE + self.next;
        self.list.push(Turret { id, at, y, yaw: 0.0, hp: r.hp, until: now + r.life_s, cool: 0.0, aim: None, dead: None });
        id
    }

    /// The bodies the raiders may fire at: the turrets standing.
    pub fn marks(&self, r: &TurretRules) -> Vec<HullMark> {
        self.list.iter().filter(|t| t.alive()).map(|t| HullMark { id: t.id, at: Vec3::new(t.at.x, t.y + r.muzzle_m * 0.8, t.at.y), moving: false }).collect()
    }

    /// `damage` on turret `id`; at no hit points left it is a wreck.
    pub fn hit(&mut self, id: u32, damage: f32) {
        let now = self.t;
        if let Some(t) = self.list.iter_mut().find(|t| t.id == id && t.alive()) {
            t.hp -= damage;
            if t.hp <= 0.0 {
                t.dead = Some(now);
                self.said.push((id, true));
            }
        }
    }

    /// A step of `dt` at fight second `now`: the turrets past their time go, the wrecks past `wreck_s`; each standing
    /// one turns to the nearest raider on the field or Horde vehicle (`hulls`) it sees within its reach and fires when
    /// it is on him. Its rounds, ours.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, r: &TurretRules, c: &CombatCfg, inf: &Infantry, hulls: &[HullMark], now: f32, dt: f32, dice: &mut u32) -> Vec<ForeignRound> {
        self.t = now;
        let said = &mut self.said;
        self.list.retain(|t| match t.dead {
            Some(d) => now - d < r.wreck_s,
            None if now >= t.until => {
                said.push((t.id, false));
                false
            }
            None => true,
        });
        let mut out = Vec::new();
        for t in self.list.iter_mut().filter(|t| t.alive()) {
            t.cool -= dt;
            let from = Vec3::new(t.at.x, t.y + r.muzzle_m, t.at.y);
            // the nearest foe in reach and in sight: a raider on the field, then a Horde vehicle nearer still
            let mut best: Option<(f32, Target, Vec3, bool, bool)> = None;
            for (fs, fq) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Raider) {
                for (fi, f) in fq.soldiers.iter().enumerate().filter(|&(fi, f)| f.on_field() && !self.veiled.contains(&(fs, fi))) {
                    let d = f.pos.distance(t.at);
                    let at = Vec3::new(f.pos.x, f.y + c.eye_m, f.pos.y);
                    if d <= r.range_m && best.is_none_or(|b| d < b.0) && sees(&inf.nav, from, at) {
                        best = Some((d, Target::Man(fs, fi), at, f.moving(), false));
                    }
                }
            }
            for h in hulls {
                let d = h.at.xz().distance(t.at);
                if d <= r.range_m && best.is_none_or(|b| d < b.0) && sees(&inf.nav, from, h.at) {
                    best = Some((d, Target::Hull(h.id), h.at, h.moving, true));
                }
            }
            let Some((d, target, at, moving, vehicle)) = best else {
                t.aim = None;
                continue;
            };
            t.aim = Some(at);
            let want = (at.x - t.at.x).atan2(at.z - t.at.y);
            t.yaw = super::tank::turn_toward(t.yaw, want, r.turn * dt);
            if t.cool > 0.0 || super::tank::ang_diff(t.yaw, want).abs() > 0.15 {
                continue;
            }
            let p = hit_chance(c, r.acc, d, r.range_m, false, moving, 0, vehicle).min(1.0);
            let k = super::hittable::next(dice);
            t.cool = r.rate_s;
            out.push(ForeignRound { from, to: at, target, hit: k < p, damage: r.damage, sup: r.sup, faction: false });
        }
        self.fired += out.len() as u32;
        out
    }
}

/// The nearest free cell to `want` within `r` metres, its middle: dry, natural ground, no building nor obstacle on it,
/// and no roof (no more than 2.5 m over the lowest ground within 3 m); `None` when there is none.
pub fn free_spot(nav: &NavGrid, pc: &PathCfg, want: Vec2, r: f32) -> Option<Vec2> {
    let c = nav.cell_at(want)?;
    let k = (r / nav.cell_m).ceil() as i32;
    let near = (3.0 / nav.cell_m).ceil() as i32;
    let mut best: Option<(f32, Vec2)> = None;
    for dz in -k..=k {
        for dx in -k..=k {
            let q = c + IVec2::new(dx, dz);
            if !nav.standable(q, pc) {
                continue;
            }
            let p = nav.centre(q);
            let d = p.distance(want);
            if d > r || best.is_some_and(|b| d >= b.0) {
                continue;
            }
            let i = nav.idx_of(q);
            if nav.made[i] != TOP_GROUND || nav.bld_at(q) != 0 || nav.props.contains_key(&i) {
                continue;
            }
            let low = (-near..=near)
                .flat_map(|z| (-near..=near).map(move |x| q + IVec2::new(x, z)))
                .filter(|o| nav.standable(*o, pc))
                .map(|o| nav.top_at(o))
                .fold(f32::MAX, f32::min);
            if nav.top_at(q) - low > 2.5 {
                continue;
            }
            best = Some((d, p));
        }
    }
    best.map(|b| b.1)
}

/// Each fixed step, after our transports marked themselves for the raiders: the turrets' time, their fire, their
/// marks among the raiders' targets, the hits on them; the radio when one is destroyed or its time is over.
#[allow(clippy::too_many_arguments)]
fn turret_step(
    time: Res<Time>,
    cfg: Res<GameConfig>,
    content: Option<Res<Content>>,
    mut tr: ResMut<Turrets>,
    (inf, battle, mut fx): (Option<Res<Infantry>>, Option<ResMut<Battle>>, Option<ResMut<Fx>>),
    fresh: Query<(), Added<Tank>>,
    (mut bursts, mut smalls): (MessageReader<Burst>, MessageReader<SmallHit>),
    mut dice: Local<u32>,
) {
    let bs: Vec<Burst> = bursts.read().copied().filter(|b| b.horde).collect();
    let ss: Vec<SmallHit> = smalls.read().copied().filter(|s| s.id >= TURRET_BASE && s.id < super::hittable::PROP_BASE).collect();
    if tr.rules.is_none()
        && let Some(c) = content.as_deref()
    {
        tr.rules = Some(TurretRules::from_content(c));
    }
    if !fresh.is_empty() {
        // a new sector: none on the field
        (tr.list, tr.said) = (Vec::new(), Vec::new());
    }
    let (Some(r), Some(inf), Some(mut b)) = (tr.rules.clone(), inf, battle) else { return };
    if tr.list.is_empty() && tr.said.is_empty() {
        return;
    }
    *dice = (*dice).max(0x7a11);
    for s in &ss {
        tr.hit(s.id, s.damage * r.bullet_k);
        tr.took += 1;
    }
    for burst in &bs {
        let (Some(dmg), blast) = (burst.dmg, burst.blast.unwrap_or(0.0)) else { continue };
        let hits: Vec<(u32, f32)> = tr
            .list
            .iter()
            .filter(|t| t.alive())
            .filter_map(|t| {
                let d = Vec3::new(t.at.x, t.y + 0.8, t.at.y).distance(burst.at);
                if burst.on == Some(t.id) {
                    Some((t.id, dmg))
                } else {
                    (blast > 0.0 && d < blast).then(|| (t.id, dmg * (1.0 - d / blast)))
                }
            })
            .collect();
        for (id, d) in hits {
            tr.hit(id, d);
            tr.took += 1;
        }
    }
    let dt = time.delta_secs();
    tr.veiled.clone_from(&b.veiled);
    let rounds = tr.step(&r, &cfg.combat, &inf, &b.hulls, b.t, dt, &mut dice);
    b.carried.extend(rounds);
    let marks = tr.marks(&r);
    b.carriers.extend(marks);
    for (id, destroyed) in std::mem::take(&mut tr.said) {
        if destroyed {
            b.say("Equipaggio", "Torretta distrutta!");
            if let (Some(f), Some(t)) = (fx.as_deref_mut(), tr.list.iter().find(|t| t.id == id)) {
                f.blast(&cfg.fx, Vec3::new(t.at.x, t.y + 0.8, t.at.y), 1.4);
            }
        } else {
            b.say("Equipaggio", "Torretta: tempo scaduto, si spegne.");
        }
    }
}

/// The turrets: their step after our transports' fire, before the rounds fly.
pub struct TurretPlugin;

impl Plugin for TurretPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Turrets>().add_systems(FixedUpdate, turret_step.after(super::transport::fire_all).after(PlaySet::Combat).before(PlaySet::Shells).run_if(crate::core::battle_runs));
    }
}
