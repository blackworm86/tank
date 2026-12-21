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
    /// *Appoggia* (design/ia-generale.md §2.1): the mortar band fires on the point a report gave, from where it stands.
    Support(Vec2),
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
            Self::Support(_) => "appoggia",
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
            Self::Support(_) => "appoggiare con il mortaio",
        }
    }

    /// The place it is about, if any.
    pub fn place(&self) -> Option<usize> {
        match *self {
            Self::Hold(p) | Self::Ambush(p) | Self::Watch(p) | Self::Block(p) | Self::Guard(p) | Self::Reserve(p) | Self::Reinforce(p) | Self::FallBack(p) => Some(p),
            Self::Patrol(p, _) => Some(p),
            Self::Hunt(_) | Self::Flank(..) | Self::Support(_) => None,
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

/// What a band is wanted for when the general looks for one (design/ia-generale.md §2.1, «Chi riceve quale compito»).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Job {
    /// Hold, guard or reinforce a place.
    Hold,
    /// Lie in wait on the road.
    Ambush,
    /// Watch from a height.
    Watch,
    /// Walk a round.
    Patrol,
    /// Bar a narrow, cut the way.
    Block,
    /// Hunt the tank.
    HuntTank,
    /// Go with the tank's hunters and fix: a fire base, nobody else.
    Fix,
    /// Go and look at a report of our infantry, and fix what is there.
    Look,
    /// Go round a contact, assault.
    Flank,
    /// Support with the mortar.
    Support,
}

/// How well a band of `role` suits `job`: 0 the role preferred, higher the fallbacks in their order, `None` a band
/// never sent to it (§2.1: a pack never holds, a fire base never goes round, the mortar never closes in, nobody
/// hunts the tank without a weapon for it, `anti_tank`).
///
/// ```
/// use rustline::systems::command::{BandRole, Job, role_rank};
/// assert_eq!(role_rank(Job::HuntTank, BandRole::AntiTank, true), Some(0));
/// assert_eq!(role_rank(Job::HuntTank, BandRole::Rifles, false), None, "never a band without a weapon for the tank");
/// assert!(role_rank(Job::Hold, BandRole::FireBase, false) < role_rank(Job::Hold, BandRole::Rifles, false));
/// assert_eq!(role_rank(Job::Flank, BandRole::FireBase, false), None);
/// assert_eq!(role_rank(Job::Support, BandRole::Mortar, false), Some(0));
/// ```
pub fn role_rank(job: Job, role: BandRole, anti_tank: bool) -> Option<u8> {
    use BandRole as R;
    match job {
        Job::Hold => match role {
            R::FireBase => Some(0),
            R::Rifles | R::Marksmen | R::AntiTank | R::Assault => Some(1),
            R::Engineers => Some(2),
            R::Pack | R::Mortar => None,
        },
        Job::Ambush => match role {
            R::AntiTank => Some(0),
            R::FireBase => Some(1),
            R::Rifles | R::Marksmen | R::Assault => Some(2),
            R::Pack | R::Mortar | R::Engineers => None,
        },
        Job::Watch => match role {
            R::Marksmen => Some(0),
            R::Rifles => Some(1),
            R::FireBase | R::AntiTank => Some(2),
            R::Assault | R::Pack | R::Mortar | R::Engineers => None,
        },
        Job::Patrol => match role {
            R::Rifles | R::Pack => Some(0),
            R::Marksmen | R::FireBase | R::AntiTank | R::Assault => Some(1),
            R::Mortar | R::Engineers => None,
        },
        Job::Block => match role {
            R::Engineers => Some(0),
            R::AntiTank => Some(1),
            R::FireBase => Some(2),
            R::Rifles | R::Marksmen | R::Assault => Some(3),
            R::Pack | R::Mortar => None,
        },
        Job::HuntTank => match role {
            R::AntiTank => Some(0),
            R::Pack => Some(1),
            _ if anti_tank => Some(2),
            _ => None,
        },
        Job::Fix => (role == R::FireBase).then_some(0),
        Job::Look => match role {
            R::FireBase => Some(0),
            R::Marksmen => Some(1),
            R::Rifles => Some(2),
            R::Assault | R::Pack => Some(3),
            R::AntiTank | R::Mortar | R::Engineers => None,
        },
        Job::Flank => match role {
            R::Assault => Some(0),
            R::Pack => Some(1),
            R::Rifles => Some(2),
            _ => None,
        },
        Job::Support => (role == R::Mortar).then_some(0),
    }
}

/// The stage's alert (design/ia-generale.md §2.2): what the general allows itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Alert {
    /// No report: patrols, look-outs, ambushes; the reserves at their posts of rest.
    #[default]
    Quiet,
    /// A report: one group goes to look, the others hold.
    Alarm,
    /// A contact by a place held, or the tank reported: bands are committed, up to the cap.
    Battle,
    /// Past `fallback_loss` of its men lost, or its radio post threatened: the second line.
    Crisis,
}

impl Alert {
    /// Its name on the F3 panel and in the bench's tables.
    pub fn name(self) -> &'static str {
        match self {
            Self::Quiet => "quiete",
            Self::Alarm => "allarme",
            Self::Battle => "battaglia",
            Self::Crisis => "crisi",
        }
    }
}

/// The general's picture at a thought (§2.2, §2.3), read from its boards alone: how many of ours it knows of, the
/// alert, and the commitment's cap that follows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Picture {
    /// Our squads reported within `known_s`.
    pub squads: usize,
    /// The tank reported within `known_s`.
    pub tank: bool,
    /// Our men known: `squad_men` a squad, `tank_men` the tank.
    pub known_men: usize,
    /// The stage's alert.
    pub alert: Alert,
    /// The cap away from the Horde's objectives, raiders for each of our men known.
    pub cap: f32,
    /// That cap in raiders, for the men known.
    pub cap_men: usize,
}

/// The commitment's cap (§2.3): `commit_min`, more for the general's level past the first, for the Horde's pressure,
/// for a fight by an objective of the Horde and for each attack repulsed on this stage; never under `commit_min` nor
/// over `commit_top`.
pub fn commit_cap(cfg: &CommandCfg, level: u8, pressure: u8, defending: bool, repulsed: u32) -> f32 {
    let cap = cfg.commit_min
        + cfg.commit_level * f32::from(level.clamp(1, 5) - 1)
        + cfg.commit_press * f32::from(pressure)
        + if defending { cfg.commit_defend } else { 0.0 }
        + cfg.commit_repulse * repulsed as f32;
    cap.clamp(cfg.commit_min, cfg.commit_top.max(cfg.commit_min))
}

/// The raiders a fight may hold (§2.3): `cap` for each of `known_men`, `commit_men_max` at the most.
pub fn commit_men(cfg: &CommandCfg, cap: f32, known_men: usize) -> usize {
    ((cap * known_men as f32).round() as usize).min(cfg.commit_men_max as usize)
}

/// The general's picture at fight time `t` (§2.2): the reports on its boards within `known_s`, each on the infantry's
/// board one of our squads, any on the hulls' board the tank; the alert; the cap. `men` is how many of its men live.
pub fn picture(cfg: &CommandCfg, cmd: &Command, board: &[Contact], hulls: &[Contact], men: usize, t: f32) -> Picture {
    let known = |c: &&Contact| t - c.t <= cfg.known_s;
    let squads = board.iter().filter(known).count();
    let tank = hulls.iter().any(|c| known(&c));
    let known_men = squads * cfg.squad_men as usize + if tank { cfg.tank_men as usize } else { 0 };
    let near = |p: usize, c: &Contact| cmd.places.get(p).is_some_and(|x| x.at.distance(c.at) <= cfg.break_m);
    let held = |c: &Contact| cmd.tasks.iter().flatten().filter(|t| t.holds()).filter_map(Task::place).any(|p| near(p, c));
    let lost = cmd.men0 > 0 && men as f32 <= cmd.men0 as f32 * (1.0 - cfg.fallback_loss);
    let radio = cmd.radio_post.is_some_and(|p| board.iter().chain(hulls).filter(known).any(|c| near(p, c)));
    let alert = if lost || radio {
        Alert::Crisis
    } else if tank || board.iter().filter(known).any(held) {
        Alert::Battle
    } else if squads > 0 {
        Alert::Alarm
    } else {
        Alert::Quiet
    };
    let cap = commit_cap(cfg, cmd.level, cmd.pressure, false, cmd.repulsed);
    Picture { squads, tank, known_men, alert, cap, cap_men: commit_men(cfg, cap, known_men) }
}

/// A group (§2.1): one to `group_max` bands the general sent to the same fight, under one name.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// Its name on the radio («Gruppo Corvo»).
    pub name: &'static str,
    /// The fight it was sent to, metres.
    pub at: Vec2,
    /// Its bands.
    pub bands: Vec<usize>,
    /// The men its bands had when they were sent: past `break_loss` of them lost, its attack is repulsed (§2.4).
    pub men0: usize,
    /// Its men alive at the general's last thought, and since when that number has not changed (fight seconds): a
    /// group that fixes for `stall_s` with nothing changed is stalled (§2.4).
    pub alive: usize,
    /// See `alive`.
    pub changed_t: f32,
}

/// The groups' names, in the order they are given and round again.
pub const GROUP_NAMES: [&str; 12] = ["Corvo", "Chiodo", "Lupo", "Ruggine", "Falce", "Cenere", "Iena", "Ferro", "Brace", "Sciacallo", "Tuono", "Catena"];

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
    /// The Horde's pressure, 0 to 5 (design/ia-generale.md §3.2): it raises the cap.
    pub pressure: u8,
    /// The attacks repulsed on this stage: each raises the cap (§2.3).
    pub repulsed: u32,
    /// The picture of its last thought (§2.2).
    pub picture: Picture,
    /// The groups it has sent out (§2.1), and how many it has named.
    pub groups: Vec<Group>,
    /// See `groups`.
    pub named: usize,
    /// The places that are structures no longer standing (a camp taken or destroyed), by place index (§4.1).
    pub down: Vec<bool>,
    /// The structures in our hands, taken whole (a depot, the radio post), by place index (§4.1, Q15).
    pub ours: Vec<bool>,
    /// The place of the Horde's base on this stage, when it has one (§4): its radio post and its reserve are there.
    pub fob: Option<usize>,
    /// The structures lost that the general has sent a counterattack for, by place index (§2.7, level 4): once each.
    pub answered: Vec<bool>,
    /// The fights it leaves alone after an attack repulsed there (§2.4): where, and until when (fight seconds).
    pub lulls: Vec<(Vec2, f32)>,
    /// Each band sent to a point, once it has arrived and stands unengaged: the point and since when (§2.4, the hunt
    /// without prey).
    pub arrived: Vec<Option<(Vec2, f32)>>,
    /// Each band sent to a fight: where it stood, unengaged, at the thought it was last seen to move `stuck_m`, and
    /// when (§2.4: a band sent that does not move is called back).
    pub stood: Vec<(Vec2, f32)>,
    /// The bands that at the last thought went back to their deployment's task on their own, their task done (§2.4):
    /// their leader knows it, no order has to reach them.
    pub own: Vec<usize>,
}

impl Command {
    /// The group band `b` is in, if the general sent it to a fight.
    pub fn group_of(&self, b: usize) -> Option<&Group> {
        self.groups.iter().find(|g| g.bands.contains(&b))
    }

    /// Band `b` leaves its group; a group left empty is gone.
    pub fn leave(&mut self, b: usize) {
        for g in &mut self.groups {
            g.bands.retain(|&x| x != b);
        }
        self.groups.retain(|g| !g.bands.is_empty());
    }

    /// The fights its groups are at (§2.7): where each group with a band alive and not falling back was sent.
    pub fn fights(&self, bands: &[BandView]) -> Vec<Vec2> {
        self.groups.iter().filter(|g| g.bands.iter().any(|&b| bands.get(b).is_some_and(|v| v.alive > 0 && !v.broken))).map(|g| g.at).collect()
    }

    /// Band `b` of `men` men is sent to the fight at `at`: it joins the group already sent there (within `fight_m`)
    /// that has room, else it is a group of its own under the next name.
    pub fn join(&mut self, cfg: &CommandCfg, b: usize, at: Vec2, men: usize) {
        self.leave(b);
        if let Some(g) = self.groups.iter_mut().find(|g| g.at.distance(at) <= cfg.fight_m && g.bands.len() < cfg.group_max as usize) {
            g.bands.push(b);
            g.men0 += men;
            g.alive += men;
        } else {
            self.groups.push(Group { name: GROUP_NAMES[self.named % GROUP_NAMES.len()], at, bands: vec![b], men0: men, alive: men, changed_t: f32::NEG_INFINITY });
            self.named += 1;
        }
    }

    /// Whether place `p` is a structure of the Horde still standing (design/ia-generale.md §4.1): a camp or a depot
    /// not taken nor destroyed, the radio post while it speaks.
    pub fn standing(&self, p: usize) -> bool {
        let Some(place) = self.places.get(p) else { return false };
        (matches!(place.kind, PlaceKind::Camp | PlaceKind::Depot) || Some(p) == self.radio_post) && !self.lost(p)
    }

    /// Whether place `p` is a structure lost: a camp or a depot taken or destroyed ([`Command::structure_down`]), the
    /// radio post once it is cut.
    pub fn lost(&self, p: usize) -> bool {
        self.down.get(p).copied().unwrap_or(false) || self.taken(p) || (Some(p) == self.radio_post && self.cut)
    }

    /// Whether the structure at place `p` is in our hands, taken whole ([`Command::take`]).
    pub fn taken(&self, p: usize) -> bool {
        self.ours.get(p).copied().unwrap_or(false)
    }

    /// Whether we hold the radio post, taken whole (Q15): the general goes on talking over another set, and the one
    /// we hold blown up afterwards changes nothing.
    pub fn radio_taken(&self) -> bool {
        self.radio_post.is_some_and(|p| self.taken(p))
    }

    /// The structure at place `p` is ours, taken whole: nobody falls back on it any more (§4.1).
    pub fn take(&mut self, p: usize) {
        if self.ours.len() < self.places.len() {
            self.ours.resize(self.places.len(), false);
        }
        if let Some(o) = self.ours.get_mut(p) {
            *o = true;
        }
    }

    /// The structure at place `p` is destroyed: nobody falls back on it any more (§4.1).
    pub fn fall(&mut self, p: usize) {
        if self.down.len() < self.places.len() {
            self.down.resize(self.places.len(), false);
        }
        if let Some(d) = self.down.get_mut(p) {
            *d = true;
        }
    }

    /// The structures a band at `from` may fall back on (§2.4), the best first: those standing with none of `threats`
    /// (our men it knows of) within `rally_clear_m`, the nearest first; then those with a threat by them, the nearest
    /// first. Never one within `rally_clear_m` of `fleeing`, the foe the band breaks contact with: that is no refuge.
    pub fn rally_places(&self, cfg: &CommandCfg, from: Vec2, threats: &[Vec2], fleeing: Option<Vec2>) -> Vec<usize> {
        let clear = |p: usize| threats.iter().all(|t| t.distance(self.places[p].at) > cfg.rally_clear_m);
        let mut out: Vec<usize> = (0..self.places.len()).filter(|&p| self.standing(p) && fleeing.is_none_or(|f| f.distance(self.places[p].at) > cfg.rally_clear_m)).collect();
        out.sort_by(|&a, &b| clear(b).cmp(&clear(a)).then(self.places[a].at.distance(from).total_cmp(&self.places[b].at.distance(from))));
        out
    }

    /// The structure a band at `from` falls back on: the first of [`Command::rally_places`]. `None`: none left for it.
    pub fn rally_place(&self, cfg: &CommandCfg, from: Vec2, threats: &[Vec2], fleeing: Option<Vec2>) -> Option<usize> {
        self.rally_places(cfg, from, threats, fleeing).first().copied()
    }

    /// The structure at `at` (a camp's centre) is taken or destroyed: nobody falls back on it any more (§4.1).
    pub fn structure_down(&mut self, at: Vec2, within_m: f32) {
        if self.down.len() < self.places.len() {
            self.down.resize(self.places.len(), false);
        }
        for p in 0..self.places.len() {
            if matches!(self.places[p].kind, PlaceKind::Camp | PlaceKind::Depot) && self.places[p].at.distance(at) <= within_m {
                self.down[p] = true;
            }
        }
    }
}

/// The seconds a structure has been in the taking (design/ia-generale.md §4.1), a step of `dt` on from `held_s`: it
/// runs while `ours` of our men stand inside it and none of its `guards` is left by it; else it starts again. At `struct_take_s` the structure is ours.
pub fn take_step(_cfg: &CommandCfg, held_s: f32, ours: usize, guards: usize, dt: f32) -> f32 {
    if ours > 0 && guards == 0 { held_s + dt } else { 0.0 }
}

/// The seconds the alarm has been on for the Horde's prisoners (design/ia-generale.md §4, step G5d), a step of `dt`
/// on from `alarm_s`: back to zero with the stage quiet; it runs while the general `talks` (its radio post not cut)
/// and a defender stands by the cage (`guards`), else it waits where it is. At `prison_move_s` they are taken away.
pub fn prison_clock(_cfg: &CommandCfg, alarm_s: f32, alert: Alert, talks: bool, guards: usize, dt: f32) -> f32 {
    if alert == Alert::Quiet {
        0.0
    } else if talks && guards > 0 {
        alarm_s + dt
    } else {
        alarm_s
    }
}

/// How many of a wave's `n` vehicles come with `fuel_lost` depots of the Horde blown up on the stage (§4): each costs
/// every later wave `depot_wave_veh` of them.
pub fn wave_vehicles_kept(cfg: &CommandCfg, n: usize, fuel_lost: u32) -> usize {
    n.saturating_sub((fuel_lost * cfg.depot_wave_veh) as usize)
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

/// The rings of posts of rest round a place (`rest_gap_m` apart): a band that reinforces a place has arrived once it
/// stands within them.
pub const REST_RINGS: f32 = 3.0;

/// The commander's level in column `col` of the campaign (design/ia-generale.md §2.7): `level_cols`, and 5 for the
/// last battle.
pub fn level_for(cfg: &CommandCfg, col: u8, fin: bool) -> u8 {
    if fin { 5 } else { cfg.level_cols[(col as usize).min(cfg.level_cols.len() - 1)].clamp(1, 5) }
}

/// The task the commander gives band `b` of a wave as it comes in (design/ia-generale.md §2.6), `hunt` being where
/// its hunt would take it (the freshest report, or up the road):
///
/// 1. a structure of the Horde standing with a report within `break_m` of it, while the fight there has room under
///    the cap of the moment: the wave reinforces it;
/// 2. else the hunt, while that fight has room under the cap of the moment, is one of the `attacks` the level allows
///    at once, and is not in the pause after an attack repulsed;
/// 3. else, from level 3, it bars the narrow nearest the exit nobody bars yet; else it waits in reserve at the
///    structure standing nearest where it came in and out of that fight (behind us, who go toward the exit: the
///    waves push that way); with nothing to wait at, it hunts.
pub fn wave_task(cfg: &CommandCfg, cmd: &Command, board: &[Contact], hulls: &[Contact], bands: &[BandView], b: usize, hunt: Vec2, t: f32) -> Task {
    let Some(me) = bands.get(b) else { return Task::Hunt(hunt) };
    let live: Vec<Vec2> = board.iter().chain(hulls).filter(|c| t - c.t <= cfg.known_s).map(|c| c.at).collect();
    let sent = |k: usize| cmd.orders.iter().find(|o| o.band == k).map(|o| o.task).or_else(|| cmd.tasks.get(k).copied().flatten());
    let aim = |tk: Option<Task>| match tk {
        Some(Task::Hunt(p) | Task::Flank(p, _)) => Some(p),
        Some(Task::Reinforce(p)) => cmd.places.get(p).map(|x| x.at),
        _ => None,
    };
    // whether the fight at `at` has room for this band under the cap of the moment; one band always goes
    let room = |at: Vec2| {
        let committed: usize = (0..bands.len())
            .filter(|&k| k != b && bands[k].alive > 0 && !bands[k].broken)
            .filter(|&k| bands[k].engaged.is_some() && bands[k].at.distance(at) <= cfg.fight_m || aim(sent(k)).is_some_and(|p| p.distance(at) <= cfg.fight_m))
            .map(|k| bands[k].alive)
            .sum();
        let defending = cmd.places.iter().enumerate().any(|(i, p)| (matches!(p.kind, PlaceKind::Camp | PlaceKind::Depot) || Some(i) == cmd.radio_post) && p.at.distance(at) <= cfg.commit_defend_m);
        let cap = commit_men(cfg, commit_cap(cfg, cmd.level, cmd.pressure, defending, cmd.repulsed), cmd.picture.known_men.max(cfg.squad_men as usize));
        committed == 0 || committed + me.alive <= cap
    };
    let attacked = (0..cmd.places.len())
        .filter(|&p| cmd.standing(p) && live.iter().any(|c| c.distance(cmd.places[p].at) <= cfg.break_m) && room(cmd.places[p].at))
        .min_by(|&x, &y| cmd.places[x].at.distance(me.at).total_cmp(&cmd.places[y].at.distance(me.at)));
    if let Some(p) = attacked {
        return Task::Reinforce(p);
    }
    let fights = cmd.fights(bands);
    let one_more = fights.iter().any(|q| q.distance(hunt) <= cfg.fight_m) || fights.len() < cfg.attacks[lv(cmd.level)] as usize;
    let lulled = cmd.lulls.iter().any(|l| l.0.distance(hunt) <= cfg.fight_m);
    if room(hunt) && one_more && !lulled {
        return Task::Hunt(hunt);
    }
    if cmd.level >= 3 {
        let barred = |p: usize| (0..bands.len()).any(|k| sent(k) == Some(Task::Block(p)));
        let narrow = (0..cmd.places.len())
            .filter(|&p| matches!(cmd.places[p].kind, PlaceKind::Choke | PlaceKind::Checkpoint) && !barred(p))
            .min_by(|&x, &y| cmd.places[x].at.distance(cmd.exit).total_cmp(&cmd.places[y].at.distance(cmd.exit)));
        if let Some(p) = narrow {
            return Task::Block(p);
        }
    }
    (0..cmd.places.len())
        .filter(|&p| cmd.standing(p) && cmd.places[p].at.distance(hunt) > cfg.fight_m)
        .min_by(|&x, &y| cmd.places[x].at.distance(me.at).total_cmp(&cmd.places[y].at.distance(me.at)))
        .map_or(Task::Hunt(hunt), Task::Reserve)
}

/// Where the calm brings back a wave's band that came in at `from` (§2.6): in reserve at the structure of the Horde
/// standing nearest that point, behind us who go toward the exit; with none standing, the exit itself.
pub fn wave_base(cmd: &Command, from: Vec2) -> Task {
    (0..cmd.places.len())
        .filter(|&p| cmd.standing(p))
        .min_by(|&x, &y| cmd.places[x].at.distance(from).total_cmp(&cmd.places[y].at.distance(from)))
        .map_or(Task::Hunt(cmd.exit), Task::Reserve)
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
/// between the places worth most; a share (`reserve` of the level) stays in reserve at the camp, one band at least
/// from level 1 once `reserve_from` bands are free (design/ia-generale.md §2.6). Each place goes to the band still
/// free that suits it best ([`role_rank`]): the nearest, a band of a preferred role counting `role_walk_m` nearer for
/// each step of preference, never a band of a role not sent to it. The places of a kind by worth, highest first.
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
    // the reserve is counted on the bands that fight in line: the mortar and the engineers wait at the camp anyway
    let line = alive.iter().filter(|&&b| !matches!(bands[b].role, BandRole::Mortar | BandRole::Engineers)).count();
    let reserve_n = ((line as f32 * cfg.reserve[l]).round() as usize).max(usize::from(line >= cfg.reserve_from as usize));
    let mut free = line.saturating_sub(reserve_n);
    let take = |tasks: &[Option<Task>], job: Job, at: Vec2, free: &mut usize| -> Option<usize> {
        if *free == 0 {
            return None;
        }
        let score = |b: usize| role_rank(job, bands[b].role, bands[b].anti_tank).map(|r| bands[b].at.distance(at) + f32::from(r) * cfg.role_walk_m);
        let b = alive.iter().copied().filter(|&b| tasks[b].is_none()).filter_map(|b| Some((b, score(b)?))).min_by(|x, y| x.1.total_cmp(&y.1))?.0;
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
        && let Some(b) = take(&tasks, Job::Hold, places[p].at, &mut free)
    {
        tasks[b] = Some(Task::Guard(p));
    }
    let mut ambush = of(PlaceKind::Ambush);
    ambush.truncate(cfg.ambushes[l] as usize);
    let road = by_value(of(PlaceKind::Choke).into_iter().chain(of(PlaceKind::Checkpoint)).filter(|&i| places[i].value >= cfg.road_worth).collect());
    let guard = by_value(of(PlaceKind::Depot).into_iter().chain(of(PlaceKind::Dam)).chain(of(PlaceKind::Town)).collect());
    let steps: [(Vec<usize>, fn(usize) -> Task, Job); 5] =
        [(of(PlaceKind::Camp), Task::Hold, Job::Hold), (ambush, Task::Ambush, Job::Ambush), (of(PlaceKind::Rise), Task::Watch, Job::Watch), (road, Task::Block, Job::Block), (guard, Task::Guard, Job::Hold)];
    for (list, task, job) in steps {
        for p in list {
            if held[p] {
                continue;
            }
            let Some(b) = take(&tasks, job, places[p].at, &mut free) else { break };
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
        let Some(b) = take(&tasks, Job::Patrol, places[a].at, &mut free) else { break };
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

/// One thought of the commander at fight time `t` (§8.4; design/ia-generale.md §2.1-2.3): it reads its picture
/// ([`picture`], kept in [`Command::picture`]) and gives at most the level's `orders` orders, in this order:
///
/// 0. the crisis: past `fallback_loss` of its men lost, once a stage, every band before the second line falls back to
///    it (one order to all, not capped; from level 2); and an attack repulsed (§2.4): a group that has lost
///    `break_loss` of the men it was sent with breaks contact and falls back on the nearest structure standing
///    ([`Command::rally_place`]), the general leaves that fight alone for `lull_s`, and its cap rises (not capped);
/// 1. a breach: a contact within `break_m` of a place held, a band goes to help hold it;
/// 2. the tank reported: a band with a weapon for it hunts it, and a fire base goes with the hunters to fix;
/// 3. a report of our infantry nobody is on: one band goes to look (the alarm);
/// 4. a mortar band within its reach of a contact seen supports on it, from where it stands;
/// 5. two reports in turn give the player's way: a band bars the next narrow ahead of him;
/// 6. a band engaged for `flank_after_s`: a band of `flank_min` men or more goes round the contact (from level 2);
/// 6b. a stall (§2.4): a group with a band that has fought for `stall_s` and whose men have not changed for as long
///    gets a new order at any level: a band of `flank_min` or more goes round the foe, a fresh one if one suits and
///    fits the cap, else the group's own largest;
/// 7. calm: no report for `calm_s`, the bands at ease go back to their deployment;
/// 8. a task done (§2.4, the hunt without prey): a band sent to a point, arrived within `arrive_m` of it and
///    unengaged for `search_s`, goes back to its deployment's task (not capped; a band the deployment gave no task,
///    a wave's, keeps its hunt).
///
/// **Who goes** ([`role_rank`]): the band of the role the job prefers, a band free (in reserve, on patrol, or sent
/// to a fight that is over) before one that holds a place, the nearest among equals; a band that holds is taken only
/// for a breach, the tank or a barrage. A camp's band, the radio post's guard, a band engaged, broken or waiting for an
/// order are never taken. The general can change every other task.
///
/// **How many** (§2.3): a band is sent to a fight only while the raiders in it (the bands engaged within `fight_m`
/// of the contact and those sent there) stay within the cap for our men known, whole bands counted; one always goes.
/// `hulls` are its reports on the tank; `men` is how many of its men are alive. With its radio post gone: nothing.
pub fn decide(cfg: &CommandCfg, cmd: &mut Command, board: &[Contact], hulls: &[Contact], bands: &[BandView], men: usize, t: f32) -> Vec<(usize, Task)> {
    if cmd.cut {
        return Vec::new();
    }
    let max = cfg.orders[lv(cmd.level)] as usize;
    let fresh: Vec<Contact> = board.iter().copied().filter(|c| c.t > cmd.seen_t).collect();
    let fresh_hull: Vec<Contact> = hulls.iter().copied().filter(|c| c.t > cmd.seen_t).collect();
    let any_fresh = !fresh.is_empty() || !fresh_hull.is_empty();
    if let Some(newest) = board.iter().chain(hulls).map(|c| c.t).reduce(f32::max) {
        cmd.seen_t = cmd.seen_t.max(newest);
    }
    if any_fresh {
        cmd.report_t = t;
        cmd.calm = false;
        let mut by_t: Vec<Contact> = fresh.iter().chain(&fresh_hull).copied().collect();
        by_t.sort_by(|a, b| a.t.total_cmp(&b.t));
        for c in by_t {
            if cmd.trail.last().is_none_or(|p| p.distance(c.at) >= cfg.trail_m) {
                cmd.trail.push(c.at);
            }
        }
        let old = cmd.trail.len().saturating_sub(2);
        cmd.trail.drain(..old);
    }
    let pic = picture(cfg, cmd, board, hulls, men, t);
    cmd.picture = pic;
    // 0. The crisis: the second line, once a stage.
    if cmd.level >= 2 && !cmd.fell_back && cmd.men0 > 0 && men as f32 <= cmd.men0 as f32 * (1.0 - cfg.fallback_loss) {
        cmd.fell_back = true;
        let line = second_line(&cmd.places, cmd.exit, cfg.second_line_share);
        let far = line.iter().map(|&p| cmd.places[p].at.distance(cmd.exit)).fold(0.0, f32::max);
        let mut out = Vec::new();
        for (b, v) in bands.iter().enumerate().filter(|(_, v)| v.alive > 0 && v.at.distance(cmd.exit) > far) {
            if let Some(&p) = line.iter().min_by(|&&x, &&y| cmd.places[x].at.distance(v.at).total_cmp(&cmd.places[y].at.distance(v.at))) {
                out.push((b, Task::FallBack(p)));
            }
        }
        return out;
    }
    // An attack repulsed: the group breaks contact and falls back on a structure; a lull on that fight; the cap rises.
    cmd.lulls.retain(|l| t < l.1);
    let mut broke: Vec<(usize, Task)> = Vec::new();
    let mut k = 0;
    while k < cmd.groups.len() {
        let g = &cmd.groups[k];
        let left: usize = g.bands.iter().filter_map(|&b| bands.get(b)).filter(|v| !v.broken).map(|v| v.alive).sum();
        if g.men0 > 0 && left as f32 <= g.men0 as f32 * (1.0 - cfg.break_loss) {
            let threats: Vec<Vec2> = board.iter().chain(hulls).filter(|c| t - c.t <= cfg.known_s).map(|c| c.at).collect();
            for &b in &g.bands {
                if let Some(v) = bands.get(b).filter(|v| v.alive > 0 && !v.broken)
                    && let Some(p) = cmd.rally_place(cfg, v.at, &threats, Some(g.at))
                {
                    broke.push((b, Task::FallBack(p)));
                }
            }
            cmd.lulls.push((g.at, t + cfg.lull_s));
            cmd.repulsed += 1;
            cmd.groups.remove(k);
        } else {
            k += 1;
        }
    }
    // a group whose men are the same and that has fought for `stall_s`: stalled
    let mut stalled: Vec<(Vec2, Vec<usize>)> = Vec::new();
    for g in &mut cmd.groups {
        let now: usize = g.bands.iter().filter_map(|&b| bands.get(b)).map(|v| v.alive).sum();
        if now != g.alive {
            (g.alive, g.changed_t) = (now, t);
        }
        let fixing = g.bands.iter().filter_map(|&b| bands.get(b)).any(|v| v.alive > 0 && v.engaged.is_some_and(|s| t - s >= cfg.stall_s));
        if fixing && t - g.changed_t >= cfg.stall_s {
            stalled.push((g.at, g.bands.clone()));
            g.changed_t = t;
        }
    }
    // the bands that arrived where they were sent and stand unengaged: since when
    if cmd.arrived.len() < bands.len() {
        cmd.arrived.resize(bands.len(), None);
    }
    for (b, v) in bands.iter().enumerate() {
        let aim = match cmd.tasks.get(b).copied().flatten() {
            Some(Task::Hunt(p) | Task::Flank(p, _)) => Some(p),
            Some(Task::Reinforce(p)) => cmd.places.get(p).map(|x| x.at),
            _ => None,
        };
        // who reinforces a place stands at his post of rest by it, up to `REST_RINGS` rings of `rest_gap_m` out
        let reach = if matches!(cmd.tasks.get(b).copied().flatten(), Some(Task::Reinforce(_))) { cfg.arrive_m.max(REST_RINGS * cfg.rest_gap_m + cfg.rest_gap_m) } else { cfg.arrive_m };
        let there = aim.filter(|p| v.alive > 0 && v.engaged.is_none() && !v.broken && v.at.distance(*p) <= reach);
        cmd.arrived[b] = there.map(|p| (p, cmd.arrived[b].filter(|a| a.0 == p).map_or(t, |a| a.1)));
        // sent, unengaged and not there yet: since when it has not moved
        if cmd.stood.len() <= b {
            cmd.stood.resize(b + 1, (v.at, t));
        }
        if aim.is_none() || there.is_some() || v.alive == 0 || v.engaged.is_some() || v.broken || v.waiting || v.at.distance(cmd.stood[b].0) > cfg.stuck_m {
            cmd.stood[b] = (v.at, t);
        }
    }
    // a task done: arrived and nobody there for `search_s`, or sent and not moved for as long (no way there)
    let done: Vec<usize> = (0..bands.len())
        .filter(|&b| (cmd.arrived[b].is_some_and(|a| t - a.1 >= cfg.search_s) || t - cmd.stood[b].1 >= cfg.search_s) && !bands[b].waiting && cmd.base.get(b).copied().flatten().is_some())
        .collect();
    let lulls = cmd.lulls.clone();
    let lulled = |p: Vec2| lulls.iter().any(|l| l.0.distance(p) <= cfg.fight_m);
    // §2.7: the fights it attacks at once are `attacks` of its level; a band more for a fight it is at already always
    let fights0 = cmd.fights(bands);
    let attacks = cfg.attacks[lv(cmd.level)] as usize;
    let may_attack = |out: &[(usize, Task)], at: Vec2| {
        let mut f = fights0.clone();
        for o in out {
            if let Task::Hunt(p) | Task::Flank(p, _) = o.1
                && !f.iter().any(|q| q.distance(p) <= cfg.fight_m)
            {
                f.push(p);
            }
        }
        f.iter().any(|q| q.distance(at) <= cfg.fight_m) || f.len() < attacks
    };
    // the structures lost so far (a camp, a depot, the radio post: taken, fallen or cut), and those answered already
    let lost_now: Vec<bool> = (0..cmd.places.len()).map(|p| (matches!(cmd.places[p].kind, PlaceKind::Camp | PlaceKind::Depot) || Some(p) == cmd.radio_post) && cmd.lost(p)).collect();
    let answered = cmd.answered.clone();
    let (places, tasks, orders, radio_post) = (&cmd.places, &cmd.tasks, &cmd.orders, cmd.radio_post);
    let (level, pressure, repulsed, exit, trail) = (cmd.level, cmd.pressure, cmd.repulsed, cmd.exit, cmd.trail.clone());
    let task = |b: usize| tasks.get(b).copied().flatten();
    // the fights that go on: the reports within `known_s`
    let live: Vec<Vec2> = board.iter().chain(hulls).filter(|c| t - c.t <= cfg.known_s).map(|c| c.at).collect();
    let in_fight = |p: Vec2| live.iter().any(|c| c.distance(p) <= cfg.fight_m);
    // the point a task sends its band to fight at
    let aim = |tk: Option<Task>| match tk {
        Some(Task::Hunt(p) | Task::Flank(p, _)) => Some(p),
        Some(Task::Reinforce(p)) => places.get(p).map(|x| x.at),
        _ => None,
    };
    // how freely a band may be given another task: 0 in reserve, 1 on patrol or sent to a fight that is over, 2 holding
    // a place; `None` never
    let tier = |b: usize| -> Option<u8> {
        let v = &bands[b];
        if v.alive == 0 || v.engaged.is_some() || v.broken || v.waiting || v.bound {
            return None;
        }
        match task(b) {
            None | Some(Task::Reserve(_)) => Some(0),
            Some(Task::Patrol(..)) => Some(1),
            tk @ Some(Task::Hunt(_) | Task::Flank(..) | Task::Reinforce(_)) => aim(tk).is_none_or(|p| !in_fight(p)).then_some(1),
            Some(Task::Guard(p)) if Some(p) == radio_post => None,
            Some(Task::Hold(_) | Task::Guard(_) | Task::Watch(_) | Task::Block(_) | Task::Ambush(_)) => Some(2),
            Some(Task::Support(_) | Task::FallBack(_)) => None,
        }
    };
    // the band for `job` at `at` that `ok` takes: the role preferred, the freer, the nearer; one that holds a place only
    // when `deep`
    let pick = |out: &[(usize, Task)], job: Job, at: Vec2, deep: bool, ok: &dyn Fn(usize) -> bool| -> Option<usize> {
        let best = |lo: u8, hi: u8| {
            (0..bands.len())
                .filter(|&b| !out.iter().any(|o| o.0 == b) && ok(b))
                .filter_map(|b| Some((b, tier(b).filter(|x| (lo..=hi).contains(x))?, role_rank(job, bands[b].role, bands[b].anti_tank)?)))
                .min_by(|x, y| x.2.cmp(&y.2).then(x.1.cmp(&y.1)).then(bands[x.0].at.distance(at).total_cmp(&bands[y.0].at.distance(at))))
                .map(|x| x.0)
        };
        best(0, 1).or_else(|| if deep { best(2, 2) } else { None })
    };
    // the task band `b` is on or about to be on
    let sent = |out: &[(usize, Task)], b: usize| out.iter().find(|o| o.0 == b).map(|o| o.1).or_else(|| orders.iter().find(|o| o.band == b).map(|o| o.task)).or_else(|| task(b));
    // the raiders in the fight at `at`: the bands engaged within `fight_m` of it and those sent there
    let committed = |out: &[(usize, Task)], at: Vec2| -> usize {
        (0..bands.len())
            .filter(|&b| bands[b].alive > 0 && !bands[b].broken)
            .filter(|&b| bands[b].engaged.is_some() && bands[b].at.distance(at) <= cfg.fight_m || aim(sent(out, b)).is_some_and(|p| p.distance(at) <= cfg.fight_m))
            .map(|b| bands[b].alive)
            .sum()
    };
    // the cap in raiders for the fight at `at`: higher by an objective of the Horde (a camp, a depot, the radio post)
    let cap_men = |at: Vec2| {
        let defending = places.iter().enumerate().any(|(i, p)| (matches!(p.kind, PlaceKind::Camp | PlaceKind::Depot) || Some(i) == radio_post) && p.at.distance(at) <= cfg.commit_defend_m);
        commit_men(cfg, commit_cap(cfg, level, pressure, defending, repulsed), pic.known_men.max(cfg.squad_men as usize))
    };
    // the side a band goes round the foe at `c` from `from`: the one with more places (more cover)
    let flank_side = |from: Vec2, c: Vec2| {
        let way = (c - from).normalize_or_zero();
        let left = Vec2::new(-way.y, way.x);
        let near = |s: f32| places.iter().filter(|p| p.at.distance(c) < cfg.flank_m * 2.0 && (p.at - c).dot(left) * s > 0.0).count();
        if near(1.0) >= near(-1.0) { 1.0 } else { -1.0 }
    };
    // whole bands while they stay within the cap; one always goes
    let fits = |out: &[(usize, Task)], at: Vec2, b: usize| {
        let c = committed(out, at);
        c == 0 || c + bands[b].alive <= cap_men(at)
    };
    let mut out: Vec<(usize, Task)> = broke.clone();
    // 1. A breach: a contact within `break_m` of a place held; a band goes to help hold it.
    for c in &fresh {
        let held = (0..bands.len())
            .filter_map(|b| task(b).filter(Task::holds).and_then(|t| t.place()))
            .filter(|&p| places[p].at.distance(c.at) <= cfg.break_m)
            .min_by(|&a, &b| places[a].at.distance(c.at).total_cmp(&places[b].at.distance(c.at)));
        let Some(p) = held else { continue };
        if out.iter().any(|o| o.1 == Task::Reinforce(p)) {
            continue;
        }
        if let Some(b) = pick(&out, Job::Hold, places[p].at, true, &|b| task(b).and_then(|t| t.place()) != Some(p) && fits(&out, c.at, b)) {
            out.push((b, Task::Reinforce(p)));
        }
    }
    // 2. The tank reported: a band with a weapon for it hunts it, and a fire base goes with it.
    for c in fresh_hull.iter().filter(|c| !lulled(c.at)) {
        if !may_attack(&out, c.at) {
            continue;
        }
        if let Some(b) = pick(&out, Job::HuntTank, c.at, true, &|b| fits(&out, c.at, b)) {
            out.push((b, Task::Hunt(c.at)));
        }
        // with hunters on it and no fire base yet: one goes to fix (never a fire base alone against the tank)
        let on_it = |out: &[(usize, Task)], is: &dyn Fn(&BandView) -> bool| {
            (0..bands.len()).any(|b| bands[b].alive > 0 && is(&bands[b]) && (bands[b].engaged.is_some() && bands[b].at.distance(c.at) <= cfg.fight_m || aim(sent(out, b)).is_some_and(|p| p.distance(c.at) <= cfg.fight_m)))
        };
        if on_it(&out, &|v| v.anti_tank || v.role == BandRole::Pack)
            && !on_it(&out, &|v| v.role == BandRole::FireBase)
            && let Some(b) = pick(&out, Job::Fix, c.at, false, &|b| fits(&out, c.at, b))
        {
            out.push((b, Task::Hunt(c.at)));
        }
    }
    // 3. The alarm: a report of our infantry nobody is on; one band goes to look. Not in a crisis.
    if pic.alert != Alert::Crisis {
        for c in fresh.iter().filter(|c| !lulled(c.at)) {
            if committed(&out, c.at) == 0
                && may_attack(&out, c.at)
                && let Some(b) = pick(&out, Job::Look, c.at, false, &|_| true)
            {
                out.push((b, Task::Hunt(c.at)));
            }
        }
    }
    // 3b. The counterattack, from level 4 (§2.7): a structure of the Horde's taken or fallen that it has not answered
    //     yet; `counter_bands` bands go back for it, the freest and nearest, while they fit under the cap and it is
    //     one of the fights the level allows. Once a structure; not in a crisis, nor into a fight it leaves alone.
    let mut answers: Vec<usize> = Vec::new();
    if level >= 4 && pic.alert != Alert::Crisis {
        for p in (0..places.len()).filter(|&p| lost_now[p] && !answered.get(p).copied().unwrap_or(false)) {
            let at = places[p].at;
            if lulled(at) || !may_attack(&out, at) {
                continue;
            }
            for _ in 0..cfg.counter_bands {
                let Some(b) = pick(&out, Job::Look, at, false, &|b| fits(&out, at, b)) else { break };
                out.push((b, Task::Hunt(at)));
                if !answers.contains(&p) {
                    answers.push(p);
                }
            }
        }
    }
    // 4. Support: a mortar band within its reach of a contact seen fires on it from where it stands (a camp's too).
    for c in fresh.iter().filter(|c| c.seen) {
        let mortar = (0..bands.len())
            .filter(|&b| {
                let v = &bands[b];
                v.alive > 0 && v.role == BandRole::Mortar && v.engaged.is_none() && !v.broken && !v.waiting && !out.iter().any(|o| o.0 == b) && (cfg.support_min_m..=cfg.support_max_m).contains(&v.at.distance(c.at))
            })
            .min_by(|&a, &b| bands[a].at.distance(c.at).total_cmp(&bands[b].at.distance(c.at)));
        if let Some(b) = mortar {
            out.push((b, Task::Support(c.at)));
        }
    }
    if level >= 3 && any_fresh && let [a, b] = trail[..] {
        // 5. A barrage, from level 3 (§2.7): two contacts in turn give the player's way; a band bars the next narrow
        //    ahead of him toward the exit.
        let way = (b - a).normalize_or_zero();
        let to_exit = (exit - b).normalize_or_zero();
        let ahead = |p: Vec2| (p - b).dot(way) > 0.0 && (p - b).dot(to_exit) > 0.0;
        let barred = |p: usize| (0..bands.len()).any(|k| sent(&out, k) == Some(Task::Block(p)));
        let next = (0..places.len())
            .filter(|&p| matches!(places[p].kind, PlaceKind::Choke | PlaceKind::Checkpoint) && ahead(places[p].at) && !barred(p))
            .min_by(|&x, &y| places[x].at.distance(b).total_cmp(&places[y].at.distance(b)));
        if let Some(p) = next
            && let Some(k) = pick(&out, Job::Block, places[p].at, true, &|_| true)
        {
            out.push((k, Task::Block(p)));
        }
    }
    if level >= 2 && pic.alert != Alert::Crisis {
        // 6. A flank: a band engaged for more than `flank_after_s`; a band of `flank_min` men or more goes round the
        //    contact on the side with more places (more cover).
        for (e, v) in bands.iter().enumerate() {
            if v.alive == 0 || v.engaged.is_none_or(|s| t - s <= cfg.flank_after_s) {
                continue;
            }
            let Some(c) = board.iter().chain(hulls).min_by(|x, y| x.at.distance(v.at).total_cmp(&y.at.distance(v.at))) else { continue };
            if lulled(c.at) {
                continue;
            }
            let flanked = |p: Vec2| p.distance(c.at) < cfg.break_m;
            if (0..bands.len()).any(|k| matches!(sent(&out, k), Some(Task::Flank(p, _)) if flanked(p))) {
                continue;
            }
            let side = flank_side(v.at, c.at);
            if let Some(b) = pick(&out, Job::Flank, c.at, false, &|b| b != e && bands[b].alive >= cfg.flank_min as usize && fits(&out, c.at, b)) {
                out.push((b, Task::Flank(c.at, side)));
            }
        }
    }
    if pic.alert != Alert::Crisis {
        // 6b. A stall: the group has fixed for `stall_s` and nothing has changed; a band goes round the foe.
        for (at, group) in &stalled {
            let Some(c) = board.iter().chain(hulls).filter(|c| c.at.distance(*at) <= cfg.fight_m).min_by(|x, y| x.at.distance(*at).total_cmp(&y.at.distance(*at))) else { continue };
            if lulled(c.at) || (0..bands.len()).any(|k| matches!(sent(&out, k), Some(Task::Flank(p, _)) if p.distance(c.at) < cfg.break_m)) {
                continue;
            }
            let Some(from) = group.iter().filter_map(|&b| bands.get(b)).find(|v| v.alive > 0).map(|v| v.at) else { continue };
            let side = flank_side(from, c.at);
            let suits = |b: usize| bands[b].alive >= cfg.flank_min as usize && role_rank(Job::Flank, bands[b].role, bands[b].anti_tank).is_some();
            let fresh_one = pick(&out, Job::Flank, c.at, false, &|b| !group.contains(&b) && suits(b) && fits(&out, c.at, b));
            let own = || group.iter().copied().filter(|&b| suits(b) && !bands[b].broken && !bands[b].waiting && !out.iter().any(|o| o.0 == b)).max_by_key(|&b| bands[b].alive);
            if let Some(b) = fresh_one.or_else(own) {
                out.push((b, Task::Flank(c.at, side)));
            }
        }
    }
    // 7. Calm: no report for `calm_s`; the bands at ease go back to their deployment.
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
        for b in out.iter().map(|o| o.0).collect::<Vec<_>>() {
            cmd.leave(b);
        }
        return out;
    }
    // the bands repulsed are told whatever the level's orders; the rest within them
    out.truncate(broke.len() + max);
    // 8. A task done: arrived where it was sent and nobody there for `search_s`, though the report is not old yet, or
    //    sent and not moved for as long; back to its deployment's task, on its own (`own`).
    let mut own = Vec::new();
    for b in done {
        if !out.iter().any(|o| o.0 == b)
            && let Some(base) = cmd.base.get(b).copied().flatten()
            && task(b) != Some(base)
        {
            own.push(b);
            out.push((b, base));
        }
    }
    // the bands sent to a fight make its group, the others leave theirs
    let moves: Vec<(usize, Option<Vec2>, usize)> = out.iter().map(|&(b, tk)| (b, aim(Some(tk)), bands[b].alive)).collect();
    // the structures a counterattack has left for (its order within the level's orders)
    let answers: Vec<usize> = answers.into_iter().filter(|&p| out.iter().any(|o| o.1 == Task::Hunt(places[p].at))).collect();
    if cmd.answered.len() < cmd.places.len() {
        cmd.answered.resize(cmd.places.len(), false);
    }
    for p in answers {
        cmd.answered[p] = true;
    }
    for (b, at, men) in moves {
        match at {
            Some(at) => cmd.join(cfg, b, at, men),
            None => cmd.leave(b),
        }
    }
    cmd.own = own;
    out
}
