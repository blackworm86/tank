//! The Horde's commander, pure rules (design/percezione-informazione.md §8, step P10): the places marked on a stage,
//! the tasks it gives its bands, the deployment at the start, the six rules it applies at each thought to the reports
//! on its board, and the second line. No Bevy here: [`crate::systems::combat::Battle`] holds a [`Command`], hands the
//! orders on (radio, runner, voice) and turns each task into a band's post and waypoints; `src/horde/command.rs`
//! builds the places from the stage's map.

use bevy::math::Vec2;

use crate::systems::ai::{CommandCfg, Contact};

/// What a marked place is (§8.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlaceKind {
    /// The post of an ambush on a narrow: *Agguato*.
    Ambush,
    /// A narrow, a bridge or a ford: *Blocca*.
    Choke,
    /// A height: *Vedetta*.
    Rise,
    /// A camp: *Tieni*, the reserve.
    Camp,
    /// A checkpoint: *Blocca*.
    Checkpoint,
    /// A depot: *Proteggi*.
    Depot,
    /// A village or a block of houses: *Tieni*.
    Town,
    /// A dam: *Proteggi*.
    Dam,
}

/// A place marked on the stage (§8.2): what, where, the way it looks, how much it is worth (higher near the road from
/// the start to the exit).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// What it is.
    pub kind: PlaceKind,
    /// Where, metres.
    pub at: Vec2,
    /// The bearing it watches, radians (0 along +z).
    pub face: f32,
    /// Its worth, 0 to 1.
    pub value: f32,
}

/// A band's task (§8.3); the numbers are places, in [`Command::places`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Task {
    /// *Tieni*: hold the place.
    Hold(usize),
    /// *Agguato*: lie in wait at the place.
    Ambush(usize),
    /// *Vedetta*: watch from the height.
    Watch(usize),
    /// *Pattuglia*: walk from one place to another and back.
    Patrol(usize, usize),
    /// *Blocca*: bar the narrow.
    Block(usize),
    /// *Proteggi*: guard the place (the radio post, a depot, a dam).
    Guard(usize),
    /// *Riserva*: wait at the place for an order.
    Reserve(usize),
    /// *Rinforza*: go and help hold the place.
    Reinforce(usize),
    /// *Caccia*: go to the point a report gave.
    Hunt(Vec2),
    /// *Aggira*: go round the point on one side (+1 left of the way from the band engaged, -1 right).
    Flank(Vec2, f32),
    /// *Ripiega*: fall back to the place of the second line.
    FallBack(usize),
}

impl Task {
    /// Its name for the band's task line and the F3 panel.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Hold(_) => "tieni",
            Self::Ambush(_) => "agguato",
            Self::Watch(_) => "vedetta",
            Self::Patrol(..) => "pattuglia",
            Self::Block(_) => "blocca",
            Self::Guard(_) => "proteggi",
            Self::Reserve(_) => "riserva",
            Self::Reinforce(_) => "rinforza",
            Self::Hunt(_) => "caccia",
            Self::Flank(..) => "aggira",
            Self::FallBack(_) => "ripiega",
        }
    }

    /// What the order says, as a verb, for an intercepted message (§8.6, P11).
    pub fn verb(&self) -> &'static str {
        match self {
            Self::Hold(_) => "tenere la posizione",
            Self::Ambush(_) => "tendere un'imboscata",
            Self::Watch(_) => "vigilare",
            Self::Patrol(..) => "pattugliare",
            Self::Block(_) => "bloccare",
            Self::Guard(_) => "proteggere",
            Self::Reserve(_) => "restare in riserva",
            Self::Reinforce(_) => "rinforzare",
            Self::Hunt(_) => "dare la caccia",
            Self::Flank(..) => "aggirare",
            Self::FallBack(_) => "ripiegare",
        }
    }

    /// The place it is about, if any.
    pub fn place(&self) -> Option<usize> {
        match *self {
            Self::Hold(p) | Self::Ambush(p) | Self::Watch(p) | Self::Block(p) | Self::Guard(p) | Self::Reserve(p) | Self::Reinforce(p) | Self::FallBack(p) => Some(p),
            Self::Patrol(p, _) => Some(p),
            Self::Hunt(_) | Self::Flank(..) => None,
        }
    }

    /// Whether the band holds its place with it (a breach near it calls the reserve, rule 1).
    pub fn holds(&self) -> bool {
        matches!(self, Self::Hold(_) | Self::Ambush(_) | Self::Watch(_) | Self::Block(_) | Self::Guard(_))
    }
}

/// A band's role (design/ia-generale.md §2.1): what its specialist makes it good for. With him fallen it is a band of
/// riflemen again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BandRole {
    /// *Fucilieri*: no specialist; they patrol, hold, make the number in an assault.
    #[default]
    Rifles,
    /// *Anticarro*: rocket men; they hunt the tank, lie in wait on the road, bar a narrow.
    AntiTank,
    /// *Base di fuoco*: a machine gunner; they fix, hold a place, cover a narrow.
    FireBase,
    /// *Tiratori*: a marksman; they watch from the heights and cover from afar.
    Marksmen,
    /// *Mortaio*: a mortar man; they support from behind a place held.
    Mortar,
    /// *Assalto*: a flamer; they clear houses and cover, and assault once a fire base has fixed.
    Assault,
    /// *Branco*: kamikazes or dogs with the rabble; they break a line and run at the tank.
    Pack,
    /// *Genieri*: an engineer; they mine and bar the road, blow a bridge, open our cover, build (§2.9).
    Engineers,
}

impl BandRole {
    /// Its name on the band's card and in an intercepted message.
    ///
    /// ```
    /// use rustline::systems::command::BandRole;
    /// assert_eq!((BandRole::FireBase.name(), BandRole::Rifles.name()), ("base di fuoco", "fucilieri"));
    /// ```
    pub fn name(self) -> &'static str {
        match self {
            Self::Rifles => "fucilieri",
            Self::AntiTank => "anticarro",
            Self::FireBase => "base di fuoco",
            Self::Marksmen => "tiratori",
            Self::Mortar => "mortaio",
            Self::Assault => "assalto",
            Self::Pack => "branco",
            Self::Engineers => "genieri",
        }
    }

    /// The trades that give it (`unit.<id>`): one of them alive keeps the band's role. None for the riflemen.
    ///
    /// ```
    /// use rustline::systems::command::BandRole;
    /// assert_eq!(BandRole::AntiTank.specialists(), ["r_rpg"]);
    /// assert!(BandRole::Rifles.specialists().is_empty());
    /// ```
    pub fn specialists(self) -> &'static [&'static str] {
        match self {
            Self::Rifles => &[],
            Self::AntiTank => &["r_rpg"],
            Self::FireBase => &["r_mg"],
            Self::Marksmen => &["r_sniper"],
            Self::Mortar => &["r_mortar"],
            Self::Assault => &["r_flame"],
            Self::Pack => &["r_bomber", "dog"],
            Self::Engineers => &["r_eng"],
        }
    }
}

/// What the commander knows of one of its bands when it thinks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BandView {
    /// Its middle, metres.
    pub at: Vec2,
    /// Men alive.
    pub alive: usize,
    /// Whether one of its men carries a weapon that beats a hull (`tgt_hull_roles`).
    pub anti_tank: bool,
    /// Since when it has been engaged, if it is.
    pub engaged: Option<f32>,
    /// Whether it falls back or is routed (not to be sent anywhere).
    pub broken: bool,
    /// Whether an order is on its way to it.
    pub waiting: bool,
    /// Its role, what is left of it (design/ia-generale.md §2.1).
    pub role: BandRole,
    /// Whether it belongs to a camp: it holds that camp and is not sent elsewhere while the camp stands.
    pub bound: bool,
}

/// An order on its way (§8.4): to which band, what, when it arrives (`f32::INFINITY` while a runner carries it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Order {
    /// The band.
    pub band: usize,
    /// The task it gives.
    pub task: Task,
    /// Fight seconds when it is through.
    pub due_t: f32,
    /// How it travels.
    pub via: OrderVia,
}

/// How an order reaches a band (§8.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderVia {
    /// By the band's own radio, `order_s`.
    Radio,
    /// Shouted by a band with a radio within `hear_voice_m`.
    Voice,
    /// A runner of the band with a radio nearest, who walks to it: (band, man).
    Runner(usize, usize),
}

/// The commander of a stage (§8): its level, its places, each band's task and the task the deployment gave it, the
/// radio post, the orders on their way and what it remembers between thoughts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Command {
    /// Its level, 1 to 5 (§8.5).
    pub level: u8,
    /// The places marked on the stage.
    pub places: Vec<Place>,
    /// Each band's task now, by band index.
    pub tasks: Vec<Option<Task>>,
    /// Each band's task at the deployment, what rule 6 sends it back to.
    pub base: Vec<Option<Task>>,
    /// The place of the radio post.
    pub radio_post: Option<usize>,
    /// The radio post destroyed: no order more (§8.4).
    pub cut: bool,
    /// Fight seconds to its next thought.
    pub think_t: f32,
    /// The orders on their way.
    pub orders: Vec<Order>,
    /// When the last report reached the board, and whether rule 6 has sent the bands back since.
    pub report_t: f32,
    /// See `report_t`.
    pub calm: bool,
    /// The time of the newest contact it has thought about.
    pub seen_t: f32,
    /// The two newest places a report put the player, older first (rule 3).
    pub trail: Vec<Vec2>,
    /// The men it had at the deployment, and whether the second line has been ordered (once a stage, rule 5).
    pub men0: usize,
    /// See `men0`.
    pub fell_back: bool,
    /// The player's way in and the exit.
    pub start: Vec2,
    /// See `start`.
    pub exit: Vec2,
}

/// The index of a level (1-5) in the five-value lists.
pub fn lv(level: u8) -> usize {
    level_index(level)
}

/// The eight winds, from +z (north) round by +x (east): the way `to` lies from `from`, in words (§8.6, P11).
///
/// ```
/// use bevy::math::Vec2;
/// use rustline::systems::command::wind;
/// assert_eq!(wind(Vec2::ZERO, Vec2::new(0.0, 50.0)), "nord");
/// assert_eq!(wind(Vec2::ZERO, Vec2::new(30.0, 30.0)), "nord-est");
/// assert_eq!(wind(Vec2::ZERO, Vec2::new(-50.0, 0.0)), "ovest");
/// ```
pub fn wind(from: Vec2, to: Vec2) -> &'static str {
    const NAMES: [&str; 8] = ["nord", "nord-est", "est", "sud-est", "sud", "sud-ovest", "ovest", "nord-ovest"];
    let d = to - from;
    let a = d.x.atan2(d.y).rem_euclid(std::f32::consts::TAU);
    NAMES[((a / std::f32::consts::FRAC_PI_4).round() as usize) % 8]
}

fn level_index(level: u8) -> usize {
    level.clamp(1, 5) as usize - 1
}

/// A place's worth from its distance to the road from `start` to `exit`: 1 on it, falling off over `value_m`.
pub fn worth(at: Vec2, start: Vec2, exit: Vec2, value_m: f32) -> f32 {
    let d = exit - start;
    let k = if d.length_squared() > 0.0 { ((at - start).dot(d) / d.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    let off = at.distance(start + d * k);
    (-off / value_m.max(1.0)).exp()
}

/// The places of the second line (§8.4 rule 5): the share `share` of them nearest the exit, at least one.
pub fn second_line(places: &[Place], exit: Vec2, share: f32) -> Vec<usize> {
    let mut by: Vec<usize> = (0..places.len()).collect();
    by.sort_by(|&a, &b| places[a].at.distance(exit).total_cmp(&places[b].at.distance(exit)));
    let n = ((places.len() as f32 * share).ceil() as usize).max(1).min(places.len());
    by.truncate(n);
    by
}

/// The place for the radio post (§8.2): the camp farthest from the start; with none, the place worth most for how
/// near the exit it is.
pub fn radio_place(places: &[Place], start: Vec2, exit: Vec2) -> Option<usize> {
    let camp = (0..places.len()).filter(|&i| places[i].kind == PlaceKind::Camp).max_by(|&a, &b| places[a].at.distance(start).total_cmp(&places[b].at.distance(start)));
    camp.or_else(|| {
        let span = start.distance(exit).max(1.0);
        let s = |i: usize| places[i].value - places[i].at.distance(exit) / span;
        (0..places.len()).max_by(|&a, &b| s(a).total_cmp(&s(b)))
    })
}

/// The deployment at the start (§8.4), in this order while there are bands: the radio post, the camps, the ambushes
/// (as many as the level gives), the heights, the narrows on the road, the depots, dams and villages, then patrols
/// between the places worth most; a share (`reserve` of the level) stays in reserve at the camp. Each place goes to
/// the nearest band still free; the places of a kind by worth, highest first.
pub fn deploy(cfg: &CommandCfg, level: u8, places: &[Place], radio_post: Option<usize>, bands: &[BandView]) -> Vec<Option<Task>> {
    let l = lv(level);
    let mut tasks: Vec<Option<Task>> = vec![None; bands.len()];
    // a camp's bands hold their camp (design/ia-generale.md §2.1): the camp nearest each; the rest are dealt out
    let camps: Vec<usize> = (0..places.len()).filter(|&i| places[i].kind == PlaceKind::Camp).collect();
    let mut held = vec![false; places.len()];
    for b in (0..bands.len()).filter(|&b| bands[b].alive > 0 && bands[b].bound) {
        if let Some(&p) = camps.iter().min_by(|&&x, &&y| places[x].at.distance(bands[b].at).total_cmp(&places[y].at.distance(bands[b].at))) {
            tasks[b] = Some(Task::Hold(p));
            held[p] = true;
        }
    }
    let alive: Vec<usize> = (0..bands.len()).filter(|&b| bands[b].alive > 0 && tasks[b].is_none()).collect();
    let reserve_n = (alive.len() as f32 * cfg.reserve[l]).round() as usize;
    let mut free = alive.len().saturating_sub(reserve_n);
    let take = |tasks: &[Option<Task>], at: Vec2, free: &mut usize| -> Option<usize> {
        if *free == 0 {
            return None;
        }
        let b = alive.iter().copied().filter(|&b| tasks[b].is_none()).min_by(|&a, &b| bands[a].at.distance(at).total_cmp(&bands[b].at.distance(at)))?;
        *free -= 1;
        Some(b)
    };
    let by_value = |mut v: Vec<usize>| {
        v.sort_by(|&a, &b| places[b].value.total_cmp(&places[a].value));
        v
    };
    let of = |k: PlaceKind| by_value((0..places.len()).filter(|&i| places[i].kind == k && Some(i) != radio_post).collect());
    if let Some(p) = radio_post
        && !held[p]
        && let Some(b) = take(&tasks, places[p].at, &mut free)
    {
        tasks[b] = Some(Task::Guard(p));
    }
    let mut ambush = of(PlaceKind::Ambush);
    ambush.truncate(cfg.ambushes[l] as usize);
    let road = by_value(of(PlaceKind::Choke).into_iter().chain(of(PlaceKind::Checkpoint)).filter(|&i| places[i].value >= cfg.road_worth).collect());
    let guard = by_value(of(PlaceKind::Depot).into_iter().chain(of(PlaceKind::Dam)).chain(of(PlaceKind::Town)).collect());
    let steps: [(Vec<usize>, fn(usize) -> Task); 5] = [(of(PlaceKind::Camp), Task::Hold), (ambush, Task::Ambush), (of(PlaceKind::Rise), Task::Watch), (road, Task::Block), (guard, Task::Guard)];
    for (list, task) in steps {
        for p in list {
            if held[p] {
                continue;
            }
            let Some(b) = take(&tasks, places[p].at, &mut free) else { break };
            tasks[b] = Some(task(p));
        }
    }
    // patrols between the places worth most, two by two along the list and round again; a round's other end is the
    // next place a round's length away (`rest_gap_m`): two places a few metres apart are one spot, not a round
    let all = by_value((0..places.len()).collect());
    let mut k = 0;
    while all.len() >= 2 {
        let a = all[k % all.len()];
        let c = (1..all.len()).map(|j| all[(k + j) % all.len()]).find(|&c| places[c].at.distance(places[a].at) >= cfg.rest_gap_m).unwrap_or(all[(k + 1) % all.len()]);
        let Some(b) = take(&tasks, places[a].at, &mut free) else { break };
        tasks[b] = Some(Task::Patrol(a, c));
        k += 1;
    }
    // the reserve at the camp worth most, or the radio post, or the place worth most
    let home = by_value((0..places.len()).filter(|&i| places[i].kind == PlaceKind::Camp).collect()).first().copied().or(radio_post).or(all.first().copied());
    for b in alive {
        if tasks[b].is_none() {
            tasks[b] = home.map(Task::Reserve);
        }
    }
    tasks
}

/// Whether a band may be sent somewhere: alive, not engaged, not broken, no order on its way to it, and on a task
/// that waits (a reserve, a patrol, none).
pub fn free(view: &BandView, task: Option<Task>) -> bool {
    view.alive > 0 && view.engaged.is_none() && !view.broken && !view.waiting && matches!(task, None | Some(Task::Reserve(_)) | Some(Task::Patrol(..)))
}

/// One thought of the commander at fight time `t` (§8.4): the board's contacts newer than its last thought (`hulls`
/// are its reports on the tank), and the first rule that holds, for at most the level's `orders` orders. `men` is how
/// many of its men are alive. With its radio post gone: nothing.
pub fn decide(cfg: &CommandCfg, cmd: &mut Command, board: &[Contact], hulls: &[Contact], bands: &[BandView], men: usize, t: f32) -> Vec<(usize, Task)> {
    if cmd.cut {
        return Vec::new();
    }
    let max = cfg.orders[lv(cmd.level)] as usize;
    let fresh: Vec<Contact> = board.iter().chain(hulls).copied().filter(|c| c.t > cmd.seen_t).collect();
    let fresh_hull: Vec<Contact> = hulls.iter().copied().filter(|c| c.t > cmd.seen_t).collect();
    if let Some(newest) = board.iter().chain(hulls).map(|c| c.t).reduce(f32::max) {
        cmd.seen_t = cmd.seen_t.max(newest);
    }
    if !fresh.is_empty() {
        cmd.report_t = t;
        cmd.calm = false;
        let mut by_t = fresh.clone();
        by_t.sort_by(|a, b| a.t.total_cmp(&b.t));
        for c in by_t {
            if cmd.trail.last().is_none_or(|p| p.distance(c.at) >= cfg.trail_m) {
                cmd.trail.push(c.at);
            }
        }
        let old = cmd.trail.len().saturating_sub(2);
        cmd.trail.drain(..old);
    }
    let task = |b: usize| cmd.tasks.get(b).copied().flatten();
    let mut out: Vec<(usize, Task)> = Vec::new();
    // the band nearest `at` that is free, not yet sent this thought, and that `ok` takes
    let nearest = |out: &[(usize, Task)], at: Vec2, ok: &dyn Fn(usize) -> bool| {
        (0..bands.len())
            .filter(|&b| !out.iter().any(|o| o.0 == b) && free(&bands[b], task(b)) && ok(b))
            .min_by(|&a, &b| bands[a].at.distance(at).total_cmp(&bands[b].at.distance(at)))
    };
    // 1. A breach: a contact within `break_m` of a place held; the nearest reserve goes to help hold it.
    for c in &fresh {
        let held = (0..bands.len())
            .filter_map(|b| task(b).filter(Task::holds).and_then(|t| t.place()))
            .filter(|&p| cmd.places[p].at.distance(c.at) <= cfg.break_m)
            .min_by(|&a, &b| cmd.places[a].at.distance(c.at).total_cmp(&cmd.places[b].at.distance(c.at)));
        let Some(p) = held else { continue };
        if out.iter().any(|o| o.1 == Task::Reinforce(p)) {
            continue;
        }
        if let Some(b) = nearest(&out, cmd.places[p].at, &|b| matches!(task(b), Some(Task::Reserve(_)))) {
            out.push((b, Task::Reinforce(p)));
        }
    }
    if out.is_empty() {
        // 2. The tank seen: the nearest free band with a weapon for it hunts it.
        for c in &fresh_hull {
            if let Some(b) = nearest(&out, c.at, &|b| bands[b].anti_tank) {
                out.push((b, Task::Hunt(c.at)));
            }
        }
    }
    if out.is_empty()
        && !fresh.is_empty()
        && let [a, b] = cmd.trail[..]
    {
        // 3. A barrage: two contacts in turn give the player's way; a free band bars the next narrow ahead of him
        //    toward the exit.
        let way = (b - a).normalize_or_zero();
        let to_exit = (cmd.exit - b).normalize_or_zero();
        let ahead = |p: Vec2| (p - b).dot(way) > 0.0 && (p - b).dot(to_exit) > 0.0;
        let barred = |p: usize| (0..bands.len()).any(|k| task(k) == Some(Task::Block(p)));
        let next = (0..cmd.places.len())
            .filter(|&p| matches!(cmd.places[p].kind, PlaceKind::Choke | PlaceKind::Checkpoint) && ahead(cmd.places[p].at) && !barred(p))
            .min_by(|&x, &y| cmd.places[x].at.distance(b).total_cmp(&cmd.places[y].at.distance(b)));
        if let Some(p) = next
            && let Some(k) = nearest(&out, cmd.places[p].at, &|_| true)
        {
            out.push((k, Task::Block(p)));
        }
    }
    if out.is_empty() && cmd.level >= 3 {
        // 4. A flank: a band engaged for more than `flank_after_s`; a free band goes round the contact on the side with
        //    more places (more cover).
        for (e, v) in bands.iter().enumerate() {
            if v.alive == 0 || v.engaged.is_none_or(|s| t - s <= cfg.flank_after_s) {
                continue;
            }
            let Some(c) = board.iter().chain(hulls).min_by(|x, y| x.at.distance(v.at).total_cmp(&y.at.distance(v.at))) else { continue };
            let flanked = |p: Vec2| p.distance(c.at) < cfg.break_m;
            if out.iter().any(|o| matches!(o.1, Task::Flank(p, _) if flanked(p))) || (0..bands.len()).any(|k| matches!(task(k), Some(Task::Flank(p, _)) if flanked(p))) {
                continue;
            }
            let way = (c.at - v.at).normalize_or_zero();
            let left = Vec2::new(-way.y, way.x);
            let near = |s: f32| cmd.places.iter().filter(|p| p.at.distance(c.at) < cfg.flank_m * 2.0 && (p.at - c.at).dot(left) * s > 0.0).count();
            let side = if near(1.0) >= near(-1.0) { 1.0 } else { -1.0 };
            if let Some(b) = nearest(&out, c.at, &|b| b != e) {
                out.push((b, Task::Flank(c.at, side)));
            }
        }
        // 5. The second line: past `fallback_loss` of its men lost, once a stage, every band before it falls back to
        //    its nearest place (one order to all, not capped).
        if out.is_empty() && !cmd.fell_back && cmd.men0 > 0 && men as f32 <= cmd.men0 as f32 * (1.0 - cfg.fallback_loss) {
            cmd.fell_back = true;
            let line = second_line(&cmd.places, cmd.exit, cfg.second_line_share);
            let far = line.iter().map(|&p| cmd.places[p].at.distance(cmd.exit)).fold(0.0, f32::max);
            for (b, v) in bands.iter().enumerate().filter(|(_, v)| v.alive > 0 && v.at.distance(cmd.exit) > far) {
                if let Some(&p) = line.iter().min_by(|&&x, &&y| cmd.places[x].at.distance(v.at).total_cmp(&cmd.places[y].at.distance(v.at))) {
                    out.push((b, Task::FallBack(p)));
                }
            }
            return out;
        }
    }
    // 6. Calm: no report for `calm_s`; the bands at ease go back to their deployment.
    if out.is_empty() && !cmd.calm && cmd.report_t > 0.0 && t - cmd.report_t >= cfg.calm_s {
        cmd.calm = true;
        for (b, v) in bands.iter().enumerate() {
            if let Some(base) = cmd.base.get(b).copied().flatten()
                && v.alive > 0
                && v.engaged.is_none()
                && !v.broken
                && task(b) != Some(base)
            {
                out.push((b, base));
            }
        }
        return out;
    }
    out.truncate(max);
    out
}
