//! The Merchants' caravan on its stage (design/fazioni.md §6.1, step F4): their road-train, a tractor and its trailer,
//! drives the great road of the stage from the tank's end to the way out ([`way`]), and stops once, half way, to hold
//! its market: standing, its trailer opens as a shop and its window is theirs (`carovana_mercato`); the stop over, it
//! goes on and leaves the stage.
//!
//! The two are transports of the Merchants' ([`crate::systems::transport`], [`Transport::faction`]): they drive as
//! every hull does, the Horde fires at them, no one of ours picks or boards them. The trailer has no way of its own: it
//! is drawn by its bar along the tractor's track ([`tow`]), and the two have one life ([`share_life`]).
//!
//! Which stages have one ([`met`]): `caravan_p` of those on the great road, the Merchants alive and not hostile, with
//! no convoy of the Horde's on it.

use bevy::prelude::*;

pub mod escort;

use super::{
    CampaignRun, ScreenMode,
    catalog::Catalog,
    convoy,
    dice::Dice,
    encounters::{Encounters, Stance, civil_stance, stance},
    ops,
    region::Camp,
    sector::SectorPlay,
    storylets::Npc,
    territory::fac_alive,
};
use crate::{
    config::GameConfig,
    content::data::Content,
    horde::drive,
    presentation::{
        interface::SeenVehs,
        minimap::{MiniMark, MiniMarks},
    },
    systems::{
        combat::Battle,
        infantry::{Infantry, OrderKind, Side},
        mission::{Mission, Outcome},
        pathing::{NavGrid, TOP_HARD},
        tank::Tank,
        transport::{Transport, Transports, VehOrder},
    },
    world::{MapLand, VoxelMap},
};

/// Whose it is.
pub const MERCHANTS: &str = "mercanti";
/// The tractor and the trailer in the data (`unit.<id>`), and the trailer's look at the market (`[infantry.ride]
/// faction_model`).
pub const TRUCK: &str = "m_truck";
/// See [`TRUCK`].
pub const TRAILER: &str = "m_trailer";
/// See [`TRUCK`].
pub const SHOP: &str = "m_trailer_shop";
/// The window of its market (data/base/encounters.toml).
pub const WINDOW: &str = "carovana_mercato";

/// The models' measures (tools/asset-pipeline/modelli/mano_src/mercanti_autotreno.py), metres: the tractor's pin behind
/// its middle, the trailer's bar from its front axle to the pin, its front axle ahead of its middle and the rear one
/// behind.
pub const PIN_M: f32 = 3.52;
/// See [`PIN_M`].
pub const BAR_M: f32 = 1.7;
/// See [`PIN_M`].
pub const FRONT_M: f32 = 2.25;
/// See [`PIN_M`].
pub const REAR_M: f32 = 1.7;

/// The salt of the roll for a caravan on a stage ([`met`]).
const CARAVAN_ROLL: u32 = 0xca2a_7a90;

/// Where the caravan is in its trip.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase {
    /// By the road near the tank's start, about to leave.
    #[default]
    Waiting,
    /// On its way to the stop.
    Going,
    /// Standing, its market open until then (fight seconds).
    Market(f32),
    /// On its way out.
    Leaving,
    /// Off the stage.
    Gone,
    /// Destroyed.
    Lost,
}

/// The caravan of the stage being played.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Caravan {
    /// Its way ([`way`]), the point it goes to, the one it stops at.
    pub way: Vec<Vec2>,
    /// See `way`.
    pub i: usize,
    /// See `way`.
    pub stop: usize,
    /// Its trip.
    pub phase: Phase,
    /// The tractor's and the trailer's ids among the transports.
    pub truck: u32,
    /// See `truck`.
    pub trailer: u32,
    /// The trailer's axles on the ground, metres.
    pub front: Vec2,
    /// See `front`.
    pub rear: Vec2,
    /// When it last got to a point of its way, fight seconds.
    pub since: f32,
    /// The merchant's squad, while he is off it; when he was called back aboard, fight seconds.
    pub man: Option<usize>,
    /// See `man`.
    pub back_t: f32,
    /// Its market among the people to talk to.
    pub npc: Option<usize>,
    /// Whether the escort has been thought of, and the escort asked of the tank ([`escort`]).
    pub asked: bool,
    /// See `asked`.
    pub escort: Option<escort::Escort>,
}

/// The stage's caravan, once asked for.
#[derive(Resource, Clone, Debug, Default)]
pub struct Caravans {
    /// The stage has been asked whether it has one.
    pub asked: bool,
    /// The caravan.
    pub c: Option<Caravan>,
}

/// Whether the stage of sector `n` has a caravan, for the roll `roll` in [0, 1) of its seed (see the module).
pub fn met(cat: &Catalog, c: &Camp, n: usize, roll: f64) -> bool {
    let Some(x) = c.nodes.get(n) else { return false };
    x.road && !x.fin && fac_alive(c, MERCHANTS) && stance(cat, c, MERCHANTS) != Stance::Hostile && ops::convoy_here(c, n).is_none() && roll < cat.r("factions.caravan_p")
}

/// The caravan's way: the great road's points `road` toward the way out `exit`, a point every `step_m` metres at most
/// (the Horde's convoys come the other way, [`convoy::route`]).
pub fn way(road: &[Vec2], exit: Vec2, step_m: f32) -> Vec<Vec2> {
    let mut w = convoy::route(road, exit, step_m);
    w.reverse();
    w
}

/// How long `way` is, metres.
fn length(way: &[Vec2]) -> f32 {
    way.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// A place with room for the shop at `p`: dry level ground for `r` metres round it, no wall nor roof.
fn room(nav: &NavGrid, p: Vec2, r: f32) -> bool {
    let Some(c) = nav.cell_at(p) else { return false };
    let y = nav.top[nav.idx_of(c)];
    let n = r.ceil() as i32;
    (-n..=n).all(|dz| {
        (-n..=n).filter(|dx| ((dx * dx + dz * dz) as f32) <= r * r).all(|dx| {
            nav.cell_at(p + Vec2::new(dx as f32, dz as f32)).is_some_and(|c| {
                let i = nav.idx_of(c);
                nav.water[i] <= 0.0 && nav.made[i] != TOP_HARD && (nav.top[i] - y).abs() <= 0.5
            })
        })
    })
}

/// The point of `way` where the caravan stops: the nearest its middle with room for the shop (`r` metres round it),
/// between a quarter and three quarters of the way; its middle with none.
pub fn stop_at(nav: &NavGrid, way: &[Vec2], r: f32) -> usize {
    let whole = length(way);
    let mut run = 0.0;
    let mut at = Vec::with_capacity(way.len());
    for (i, p) in way.iter().enumerate() {
        run += if i > 0 { way[i - 1].distance(*p) } else { 0.0 };
        at.push(run / whole.max(1e-3));
    }
    let by_middle = |a: &usize, b: &usize| (at[*a] - 0.5).abs().total_cmp(&(at[*b] - 0.5).abs());
    let mid = |i: &usize| (0.25..=0.75).contains(&at[*i]);
    (0..way.len()).filter(mid).filter(|&i| room(nav, way[i], r)).min_by(by_middle).or((0..way.len()).min_by(by_middle)).unwrap_or(0)
}

/// Where the tractor's pin is, it standing at `pos` heading `heading`.
pub fn pin(pos: Vec2, heading: f32) -> Vec2 {
    pos - Vec2::new(heading.sin(), heading.cos()) * PIN_M
}

/// The trailer drawn a step along: the pin moved to `pin`, its front axle follows it at the bar's length and its rear
/// one follows the front, each along the line between them (a trailer cuts its corners, never slides sideways).
pub fn tow(pin: Vec2, front: Vec2, rear: Vec2) -> (Vec2, Vec2) {
    let back = |from: Vec2, to: Vec2| (to - from).normalize_or(Vec2::NEG_Y);
    let front = pin + back(pin, front) * BAR_M;
    let rear = front + back(front, rear) * (FRONT_M + REAR_M);
    (front, rear)
}

/// The trailer's middle and heading by its axles.
pub fn trailer_pose(front: Vec2, rear: Vec2) -> (Vec2, f32) {
    let d = (front - rear).normalize_or(Vec2::Y);
    (front - d * FRONT_M, d.x.atan2(d.y))
}

/// The trip's next phase from `p` at `now`: off at `start_s`; at the stop (`at_stop`) its market opens for `market_s`;
/// over, or `wary` (the Merchants hostile to us by now), it leaves; at the end of its way (`at_end`) it is gone.
/// Destroyed (`!alive`) it is lost, whatever it was doing.
#[allow(clippy::too_many_arguments)]
pub fn next(p: Phase, now: f32, start_s: f32, market_s: f32, at_stop: bool, at_end: bool, wary: bool, alive: bool) -> Phase {
    match p {
        Phase::Gone | Phase::Lost => p,
        _ if !alive => Phase::Lost,
        Phase::Waiting if now >= start_s => Phase::Going,
        Phase::Going if at_stop => {
            if wary {
                Phase::Leaving
            } else {
                Phase::Market(now + market_s)
            }
        }
        Phase::Market(until) if wary || now >= until => Phase::Leaving,
        Phase::Leaving if at_end => Phase::Gone,
        _ => p,
    }
}

/// A stage's rule of the Merchants'.
fn rule(cat: &Catalog, k: &str) -> f32 {
    cat.r(&format!("factions.{k}")) as f32
}

/// Once the stage stands: whether it has a caravan, and if so the road-train set down by the road near the tank's
/// start, clear of the tank and of our men, facing its way.
#[allow(clippy::too_many_arguments)]
pub fn setup(
    cfg: Res<GameConfig>,
    run: Res<CampaignRun>,
    play: Res<SectorPlay>,
    mut cs: ResMut<Caravans>,
    (content, map, land, mission): (Option<Res<Content>>, Option<Res<VoxelMap>>, Option<Res<MapLand>>, Option<Res<Mission>>),
    (inf, battle, tr): (Option<Res<Infantry>>, Option<ResMut<Battle>>, Option<ResMut<Transports>>),
    tanks: Query<&Tank>,
) {
    let (Some(content), Some(map), Some(land), Some(m)) = (content, map, land, mission) else { return };
    let (Some(inf), Some(mut b), Some(mut tr)) = (inf, battle, tr) else { return };
    let Ok(tank) = tanks.single() else { return };
    if cs.asked || !play.ready {
        return;
    }
    cs.asked = true;
    let cat = &run.cat;
    let node = run.save.node;
    let roll = Dice::new(run.save.sector_seed() as u32 ^ CARAVAN_ROLL).next();
    // (`RUSTLINE_AUTO_CARAVAN`: always, for the look at it)
    let roll = if std::env::var_os("RUSTLINE_AUTO_CARAVAN").is_some() { -1.0 } else { roll };
    if play.convoy.is_some() || !met(cat, run.camp(), node, roll) {
        return;
    }
    let road: Vec<Vec2> = land.roads.main.iter().map(|c| Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5)).collect();
    let way = way(&road, m.exit, rule(cat, "caravan_step_m").max(1.0));
    let men: Vec<Vec2> = inf.squads.iter().flat_map(|q| q.soldiers.iter()).filter(|x| x.alive()).map(|x| x.pos).collect();
    let Some(c) = set_down(&cfg, &content, &map, &inf.nav, &mut tr, way, tank.pos, &men, rule(cat, "caravan_room_m")) else {
        println!("rustline campagna: la carovana dei Mercanti non trova posto sulla strada");
        return;
    };
    println!("rustline campagna: una carovana dei Mercanti su questa tappa, da {:.0}, mercato a {:.0}, {:.0} m di strada", c.way[0], c.way[c.stop], length(&c.way));
    b.say(&cat.t(&format!("faction.{MERCHANTS}.short")), &format!("Carovana in partenza: fra {:.0} secondi andiamo verso l'uscita, a metà strada ci fermiamo a fare mercato.", rule(cat, "caravan_start_s")));
    cs.c = Some(c);
}

/// The road-train set down on `way`: at its first point with the ground for the tractor and, behind it, for the
/// trailer, ten metres clear of the tank and four of any man, within its first third. Its way starts there; its stop is
/// [`stop_at`]. `None` with no such place, or a road too short for a trip.
#[allow(clippy::too_many_arguments)]
pub fn set_down(cfg: &GameConfig, content: &Content, map: &VoxelMap, nav: &NavGrid, tr: &mut Transports, way: Vec<Vec2>, tank: Vec2, men: &[Vec2], room_m: f32) -> Option<Caravan> {
    tr.read(content, &cfg.infantry.ride);
    let r = tr.rules.clone()?;
    let kind = |tr: &Transports, id: &str| tr.defs.iter().position(|d| d.id == id);
    let (kt, kr) = (kind(tr, TRUCK)?, kind(tr, TRAILER)?);
    let (rt, rr) = (tr.defs[kt].rad, tr.defs[kr].rad);
    // every metre of its first third
    let third = length(&way) / 3.0;
    let mut run = 0.0;
    for k in 1..way.len() {
        let (a, b) = (way[k - 1], way[k]);
        let d = (b - a).normalize_or(Vec2::Y);
        let hd = d.x.atan2(d.y);
        let n = a.distance(b).floor() as i32;
        for j in 0..=n {
            if run + j as f32 > third {
                return None;
            }
            let p = a + d * j as f32;
            let front = pin(p, hd) - d * BAR_M;
            let rear = front - d * (FRONT_M + REAR_M);
            let (q, _) = trailer_pose(front, rear);
            let clear = |at: Vec2, rad: f32| at.distance(tank) > rad + 10.0 && men.iter().all(|m| m.distance(at) > rad + 4.0) && nav.cell_at(at).is_some_and(|c| nav.made[nav.idx_of(c)] != TOP_HARD);
            if !(drive::fits(map, &r, p, p, hd, rt) && drive::fits(map, &r, q, q, hd, rr) && clear(p, rt) && clear(q, rr)) {
                continue;
            }
            let mut left = vec![p];
            left.extend_from_slice(&way[k..]);
            let stop = stop_at(nav, &left, room_m);
            if left.len() < 3 || stop == 0 {
                return None;
            }
            let mut place = |k: usize, at: Vec2, by: Option<u32>| {
                let id = tr.place(k, usize::MAX, at, hd, map.ground_at(at.x, at.y).map_or(0.0, |g| g.ground_m));
                if let Some(t) = tr.list.iter_mut().find(|t| t.d.id == id) {
                    (t.faction, t.towed_by) = (Some(MERCHANTS.into()), by);
                }
                id
            };
            let truck = place(kt, p, None);
            let trailer = place(kr, q, Some(truck));
            return Some(Caravan { way: left, i: 1, stop, truck, trailer, front, rear, ..Default::default() });
        }
        run += a.distance(b);
    }
    None
}

/// Each fixed step, before the hulls drive: the tractor is sent to the next point of its way, the one after as it
/// nears it (`caravan_ahead_m`, so it never slows for a point), as far as its stop, or the end once it leaves. A point
/// it cannot reach in `caravan_skip_s` is passed over.
pub fn lead(run: Res<CampaignRun>, mut cs: ResMut<Caravans>, tr: Option<ResMut<Transports>>, battle: Option<Res<Battle>>) {
    let (Some(mut tr), Some(b)) = (tr, battle) else { return };
    let Some(c) = cs.c.as_mut() else { return };
    let (ahead, skip) = (rule(&run.cat, "caravan_ahead_m"), rule(&run.cat, "caravan_skip_s"));
    let Some(t) = tr.list.iter_mut().find(|t| t.d.id == c.truck && t.hit.alive()) else { return };
    let last = match c.phase {
        Phase::Going => c.stop,
        // (pinned by the ambush: it stands where it is)
        Phase::Leaving if c.escort.is_some_and(|e| e.halted) => {
            c.since = b.t;
            t.order = Some(VehOrder::Move { at: t.d.pos, sector: None });
            return;
        }
        Phase::Leaving if c.man.is_none() => c.way.len() - 1,
        _ => {
            c.since = b.t;
            return;
        }
    };
    if c.i < last && (t.d.pos.distance(c.way[c.i]) < ahead || b.t - c.since > skip) {
        c.i += 1;
        c.since = b.t;
    }
    c.i = c.i.min(last);
    t.order = Some(VehOrder::Move { at: c.way[c.i], sector: None });
}

/// Each fixed step, after the hulls drove: the trailer drawn along behind the tractor ([`tow`]).
pub fn draw_trailer(time: Res<Time>, mut cs: ResMut<Caravans>, tr: Option<ResMut<Transports>>, map: Option<Res<VoxelMap>>) {
    let (Some(mut tr), Some(map), Some(c)) = (tr, map, cs.c.as_mut()) else { return };
    let Some(t) = tr.list.iter().find(|t| t.d.id == c.truck).map(|t| t.d.clone()) else { return };
    let pin = pin(t.pos, t.heading);
    (c.front, c.rear) = tow(pin, c.front, c.rear);
    let (at, hd) = trailer_pose(c.front, c.rear);
    if let Some(x) = tr.list.iter_mut().find(|x| x.d.id == c.trailer) {
        (x.d.pos, x.d.heading, x.d.vs, x.d.moving) = (at, hd, t.vs, t.moving);
        let bar = pin - c.front;
        x.tongue = crate::systems::tank::ang_diff(hd, bar.x.atan2(bar.y));
        x.turret_yaw = hd;
        // it rides the ground as the hulls that drive (transport.rs drive_step)
        let dt = time.delta_secs();
        x.y = drive::ride_height(&*map, at, hd, x.d.rad).unwrap_or(x.y);
        x.vy += (x.y - x.vy) * (dt * 12.0).min(1.0);
        drive::tilt(&*map, at, hd, x.d.rad, &mut x.pitch, &mut x.roll, dt);
    }
}

/// The two have one life: what the trailer took goes on the tractor, and the tractor destroyed takes the trailer.
pub fn share_life(truck: &mut Transport, trailer: &mut Transport) {
    if truck.hit.alive() {
        truck.hit.hp -= (trailer.hit.max_hp - trailer.hit.hp).max(0.0);
        trailer.hit.hp = trailer.hit.max_hp;
    }
    if !truck.hit.alive() {
        trailer.hit.hp = 0.0;
    }
}

/// Each frame of a stage with a caravan: its one life, its trip ([`next`]), the merchant off it and its window open
/// while it stands, the radio's lines.
#[allow(clippy::too_many_arguments)]
pub fn step(
    cfg: Res<GameConfig>,
    run: Res<CampaignRun>,
    mut cs: ResMut<Caravans>,
    mut enc: ResMut<Encounters>,
    (map, mission, battle, inf, tr): (Option<Res<VoxelMap>>, Option<Res<Mission>>, Option<ResMut<Battle>>, Option<ResMut<Infantry>>, Option<ResMut<Transports>>),
    tanks: Query<&Tank>,
    time: Res<Time>,
) {
    let (Some(map), Some(m), Some(mut b), Some(mut inf), Some(mut tr)) = (map, mission, battle, inf, tr) else { return };
    if run.screen != ScreenMode::Shut || m.outcome != Outcome::Playing {
        return;
    }
    let Some(c) = cs.c.as_mut() else { return };
    let at = |tr: &Transports, id: u32| tr.list.iter().position(|t| t.d.id == id);
    let (Some(it), Some(ir)) = (at(&tr, c.truck), at(&tr, c.trailer)) else { return };
    if let Ok([t, r]) = tr.list.get_disjoint_mut([it, ir]) {
        share_life(t, r);
    }
    let cat = &run.cat;
    let t = &tr.list[it];
    let near = |p: Vec2, d: f32| t.d.pos.distance(p) <= d;
    let stuck = c.i == c.stop && b.t - c.since > rule(cat, "caravan_skip_s");
    let at_stop = c.i == c.stop && ((near(c.way[c.stop], 4.0) && t.d.vs.abs() < 0.3) || stuck);
    let at_end = near(c.way[c.way.len() - 1], rule(cat, "caravan_gone_m"));
    let wary = stance(cat, run.camp(), MERCHANTS) == Stance::Hostile;
    let was = c.phase;
    c.phase = next(was, b.t, rule(cat, "caravan_start_s"), rule(cat, "caravan_market_s"), at_stop, at_end, wary, t.hit.alive());
    // the merchant back at the tractor climbs aboard
    if let Some(s) = c.man.filter(|_| !matches!(c.phase, Phase::Market(_)))
        && let Some(q) = inf.squads.get_mut(s)
        && (b.t - c.back_t > rule(cat, "caravan_board_s") || q.soldiers.iter().all(|x| !x.alive() || x.pos.distance(t.d.pos) < t.d.rad + 2.0))
    {
        q.soldiers.retain(|x| !x.alive());
        c.man = None;
    }
    // the escort (the ambush's men still in the fight: living, not given up, the road-train in their sight)
    if let Some(e) = c.escort {
        let mut foes: Vec<Vec2> = inf.squads.get(e.squad).map_or(Vec::new(), |q| q.soldiers.iter().filter(|x| x.alive() && !x.yielded).map(|x| x.pos).collect());
        let standing = !foes.is_empty();
        foes.retain(|p| escort::in_sight(&inf.nav, *p, t.d.pos, cfg.combat.eye_m));
        let tank = tanks.single().map_or(Vec2::INFINITY, |t| t.pos);
        let end = escort::step(c, t.d.pos, tank, &foes, standing, wary, time.delta_secs(), &escort::Limits::read(cat));
        if c.escort.is_some_and(|x| x.halted) && !e.halted && e.halted_s <= 0.0 {
            b.say(&cat.t(&format!("faction.{MERCHANTS}.short")), "Imboscata! Siamo fermi sotto il fuoco, aiutateci!");
            println!("rustline campagna: scorta, la carovana è bloccata a {:.0} ({:.0} s, {:.0} pv)", t.d.pos, b.t, t.hit.hp);
        }
        if let Some(end) = end {
            enc.acts.push(end.act().into());
            println!("rustline campagna: scorta, {end:?} ({:.0} s fermi)", e.halted_s);
        }
    }
    if c.phase == was {
        return;
    }
    let who = cat.t(&format!("faction.{MERCHANTS}.short"));
    println!("rustline campagna: carovana dei Mercanti, {was:?} -> {:?} a {:.0} ({:.0} s, {:.0} pv)", c.phase, t.d.pos, b.t, t.hit.hp.max(0.0));
    c.since = b.t;
    let (truck_at, trailer_at, hd) = (t.d.pos, tr.list[ir].d.pos, tr.list[ir].d.heading);
    match c.phase {
        Phase::Going => b.say(&who, "La carovana parte. Chi vuole comprare ci trova a metà strada."),
        Phase::Market(_) => {
            tr.list[ir].look = Some(SHOP);
            // the merchant behind his counter, on the side the tank is
            let side = Vec2::new(hd.cos(), -hd.sin());
            let tank = tanks.single().map_or(trailer_at, |t| t.pos);
            let side = if (tank - trailer_at).dot(side) < 0.0 { -side } else { side };
            let spot = trailer_at + side * 4.3;
            if let Some(role) = cat.militia.get(MERCHANTS).and_then(|(_, civil)| civil.first()) {
                match inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, spot, role, 1, cfg.infantry.hp, Side::Player) {
                    Ok(s) => {
                        let q = &mut inf.squads[s];
                        (q.name, q.named, q.faction) = (cat.t(&format!("faction.{MERCHANTS}.civil")), true, Some(MERCHANTS.into()));
                        civil_stance(&mut inf, s, stance(cat, run.camp(), MERCHANTS));
                        enc.people.push((s, MERCHANTS.into()));
                        c.man = Some(s);
                    }
                    Err(e) => eprintln!("rustline campagna: il mercante non scende, {e}"),
                }
            }
            c.npc = Some(enc.npcs.len());
            enc.npcs.push(Npc { at: spot, scheda: Some(WINDOW.into()), fac: Some(MERCHANTS.into()), shop: true, r: Some(rule(cat, "caravan_talk_m")), kind: "recruit".into(), n: 1, ..Npc::default() });
            b.say(&who, &format!("Si apre il banco! Restiamo {:.0} secondi, poi si riparte.", rule(cat, "caravan_market_s")));
        }
        Phase::Leaving => {
            tr.list[ir].look = None;
            shut(&mut enc, c.npc.take());
            c.back_t = b.t;
            if let Some(s) = c.man {
                inf.order(&map, s, OrderKind::Move, truck_at, None, &cfg.infantry, &cfg.pathing);
            }
            b.say(&who, if wary { "Via, via! Con chi ci spara addosso non si fanno affari." } else { "Si chiude il banco. Buona strada, comandante." });
        }
        Phase::Gone => {
            tr.list.retain(|x| x.d.id != c.truck && x.d.id != c.trailer);
            b.say(&who, "Siamo all'uscita. Alla prossima, comandante.");
        }
        Phase::Lost => {
            tr.list[ir].look = None;
            shut(&mut enc, c.npc.take());
            b.say("Radio", "L'autotreno dei Mercanti è distrutto.");
        }
        Phase::Waiting => {}
    }
}

/// The caravan on the minimap, in the Merchants' colour `col`: a dot for each of the two while one of ours sees it, and
/// while the market is open, or the ambush pins it, its place, told on the radio, seen or not (from afar, an arrow on
/// the rim toward it).
pub fn marks(c: &Caravan, tr: &Transports, seen: Option<&SeenVehs>, col: Color) -> Vec<MiniMark> {
    if matches!(c.phase, Phase::Gone | Phase::Lost) {
        return Vec::new();
    }
    let two = [c.truck, c.trailer].into_iter().filter_map(|id| tr.by_id(id)).filter(|t| seen.is_none_or(|s| s.shows_transport(t)));
    let mut v: Vec<MiniMark> = two.map(|t| MiniMark::Dot { at: t.d.pos, r: 3.0, col }).collect();
    if matches!(c.phase, Phase::Market(_)) {
        v.extend(c.way.get(c.stop).map(|&at| MiniMark::Far { at, r: 9.0, col }));
    }
    // pinned by the ambush, it calls where it is
    if c.escort.is_some_and(|e| e.halted) {
        v.extend(tr.by_id(c.truck).map(|t| MiniMark::Far { at: t.d.pos, r: 9.0, col }));
    }
    v
}

/// The stage's caravan on the minimap ([`marks`]).
pub fn draw(run: Res<CampaignRun>, cs: Res<Caravans>, tr: Option<Res<Transports>>, seen: Option<Res<SeenVehs>>, out: Option<ResMut<MiniMarks>>) {
    let (Some(c), Some(tr), Some(mut out)) = (cs.c.as_ref(), tr, out) else { return };
    let col = u32::from_str_radix(super::territory::fac_col(&run.cat, MERCHANTS).trim_start_matches('#'), 16).unwrap_or(0xffffff);
    out.next.extend(marks(c, &tr, seen.as_deref(), crate::presentation::tank_view::rgb(col)));
}

/// The market's window shut for good.
fn shut(enc: &mut Encounters, npc: Option<usize>) {
    if let Some(p) = npc.and_then(|i| enc.npcs.get_mut(i)) {
        (p.done, p.spent, p.shop) = (true, true, false);
    }
}
