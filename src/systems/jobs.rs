//! Our soldiers' Jobs and experience (js/systems/jobs.js, entities.js `giveXp`, iterations 62, 69, 147): everyone
//! starts a Recruit; a Recruit with enough XP picks one of four Jobs, a Job at `spec_level` picks its
//! specialisation; each new Job starts again from level 0. XP for a kill grows with the enemy's strength and shrinks
//! to nothing when the soldier is far above it; it also comes from hits, sightings, healing, repairs, sandbags, saves,
//! a sector left with the tank and a camp taken. The tree is `job.<id>` (data/base/jobs.toml), the thresholds
//! `rank.<n>.xp` (progression.toml), the rest `rules.progression` and `rules.jobs`.

use std::collections::BTreeMap;

use bevy::prelude::*;

use super::{
    PlaySet,
    combat::Battle,
    fog::{Eye, Fog},
    infantry::{Infantry, Side},
    loadout::Scrap,
    tank::Tank,
};
use crate::{config::GameConfig, content::data::Content};

/// A power of a Job, opened at a level of it (design/soldati.md §5; `power.<id>` in data/base/jobs.toml: its Job and
/// level). The code asks [`JobState::has`] where the power acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    /// Recruit, level 0: more experience (`progression.xp_recruit_k`).
    LearnFast,
    /// Rifleman: storming a building, a flashbang first, grenades.
    Storm,
    /// See `Storm`.
    Flash,
    /// See `Storm`.
    Grenades,
    /// Scout: the reconnaissance, the binoculars (his long sight), the thermal sight (hidden men seen farther).
    Recon,
    /// See `Recon`.
    Binoculars,
    /// See `Recon`.
    Thermal,
    /// Engineer: the satchel charge, the toolbox (repairs beside the vehicles), the shaped charges.
    Satchel,
    /// See `Satchel`.
    Toolbox,
    /// See `Satchel`.
    Shaped,
    /// Medic: healing, stimulants (the squad ignores suppression a while), cold blood (its morale back faster, lost
    /// slower).
    Heal,
    /// See `Heal`.
    Stims,
    /// See `Heal`.
    ColdBlood,
    /// Machine gunner: suppression, anti-infantry rounds.
    Suppress,
    /// See `Suppress`.
    AntiInf,
    /// Sniper: the anti-materiel shot, the .50 rounds.
    AntiMat,
    /// See `AntiMat`.
    Fifty,
    /// Anti-tank: the RPG, the mines.
    Rpg,
    /// See `Rpg`.
    Mines,
}

impl Power {
    /// Every power, in the order of their bits.
    pub const ALL: [Power; 19] = [
        Power::LearnFast,
        Power::Storm,
        Power::Flash,
        Power::Grenades,
        Power::Recon,
        Power::Binoculars,
        Power::Thermal,
        Power::Satchel,
        Power::Toolbox,
        Power::Shaped,
        Power::Heal,
        Power::Stims,
        Power::ColdBlood,
        Power::Suppress,
        Power::AntiInf,
        Power::AntiMat,
        Power::Fifty,
        Power::Rpg,
        Power::Mines,
    ];

    /// Its id in the data (`power.<id>`).
    pub fn id(self) -> &'static str {
        match self {
            Power::LearnFast => "learn_fast",
            Power::Storm => "storm",
            Power::Flash => "flash",
            Power::Grenades => "grenades",
            Power::Recon => "recon",
            Power::Binoculars => "binoculars",
            Power::Thermal => "thermal",
            Power::Satchel => "satchel",
            Power::Toolbox => "toolbox",
            Power::Shaped => "shaped",
            Power::Heal => "heal",
            Power::Stims => "stims",
            Power::ColdBlood => "cold_blood",
            Power::Suppress => "suppress",
            Power::AntiInf => "anti_inf",
            Power::AntiMat => "anti_mat",
            Power::Fifty => "fifty",
            Power::Rpg => "rpg",
            Power::Mines => "mines",
        }
    }

    /// The power of data id `id`.
    pub fn of_id(id: &str) -> Option<Power> {
        Power::ALL.into_iter().find(|p| p.id() == id)
    }

    /// Its bit in [`JobState::open`].
    pub fn bit(self) -> u32 {
        1 << Power::ALL.iter().position(|p| *p == self).unwrap_or(31)
    }
}

impl JobState {
    /// Whether he has power `p`: his Job's, opened at his level; every power until the levels are first read for him.
    pub fn has(&self, p: Power) -> bool {
        !self.gated || self.open & p.bit() != 0
    }

    /// Whether he surely has power `p`: his levels read and `p` open among them. A passive that acts on his squad asks
    /// this, so a soldier the Jobs never read (a raider) gives none.
    pub fn holds(&self, p: Power) -> bool {
        self.gated && self.open & p.bit() != 0
    }
}

/// A Job's power as the data give it (`power.<id>`): the Job, the level that opens it, the order of the menu it opens
/// (`order`, empty: none).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PowerDef {
    /// The Job (unit id).
    pub job: String,
    /// The level that opens it.
    pub level: u32,
    /// The order row (data/base/orders, `config/orders.toml` id) it opens, if any.
    pub order: String,
    /// Not in the game yet (`coming = true`): its card's button says so ([`PowerState::Coming`]).
    pub coming: bool,
}

/// What a power's button on a soldier's card shows ([`power_state`], the expanded card, design/soldati.md §5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PowerState {
    /// Pressed, he acts.
    Ready,
    /// Waiting: the seconds left of the whole wait (the medic's Stimolanti, the engineer's toolbox).
    Wait(f32, f32),
    /// Not open yet: the level of his Job that opens it.
    Locked(u32),
    /// He does not hear the radio (out of the tank's ring and a linked operator's).
    NoRadio,
    /// Nothing left of what it uses (the squad's flashbangs, its grenades).
    NoStock,
    /// Not in the game yet.
    Coming,
    /// Not a power of his Job.
    NotHis,
    /// He has fallen.
    Down,
    /// Aboard: in the tank's bay or on a transport's seat.
    Aboard,
}

/// The state of power `power` (its id, `power.<id>`) of our man `(s, j)` for his card's button (the expanded card,
/// design/soldati.md §5): not his Job's, not in the game yet, not open at his level; fallen; a power he presses (one with
/// an order of the menu that is not an equipment's row) aboard, or out of the radio (`heard`, the caller's
/// [`heard_at`]); without stock (`bl`, the squad's flashbangs and grenades, equipment that acts by itself); waiting
/// (the Stimolanti, the toolbox at fight second `now`); else ready.
#[allow(clippy::too_many_arguments)]
pub fn power_state(cfg: &GameConfig, jobs: &Jobs, inf: &Infantry, (s, j): (usize, usize), power: &str, heard: bool, now: f32, bl: Option<&super::garrison::Buildings>) -> PowerState {
    let Some(m) = inf.squads.get(s).and_then(|q| q.soldiers.get(j)) else { return PowerState::NotHis };
    let Some(def) = jobs.rules.powers.get(power).filter(|d| jobs.rules.is(kind_of(cfg, m.role), &d.job)) else { return PowerState::NotHis };
    let Some(p) = Power::of_id(power).filter(|_| !def.coming) else { return PowerState::Coming };
    if !m.job.has(p) {
        return PowerState::Locked(def.level);
    }
    if !m.alive() {
        return PowerState::Down;
    }
    let pressed = !def.order.is_empty() && !cfg.infantry.orders.row(&def.order).equip;
    if pressed && !m.afoot() {
        return PowerState::Aboard;
    }
    if pressed && !heard {
        return PowerState::NoRadio;
    }
    let gc = &cfg.infantry.garrison;
    let left = match p {
        Power::Flash => bl.map(|bl| super::garrison::flashes_left(bl, gc, s)),
        Power::Grenades => bl.map(|bl| super::garrison::nades_left(bl, gc, s)),
        _ => None,
    };
    if left == Some(0) {
        return PowerState::NoStock;
    }
    match p {
        Power::Stims if m.stims_cd > 0.0 => PowerState::Wait(m.stims_cd, cfg.ai.morale.stims_cd_s),
        Power::Toolbox if !m.job.toolbox_ready(now) => PowerState::Wait(m.job.tbox_t - now, jobs.trade.eng_tbox_cd),
        Power::AntiMat if now < m.job.amat_t => PowerState::Wait(m.job.amat_t - now, jobs.trade.amat_cd),
        Power::Mines if now < m.job.mines_t => PowerState::Wait(m.job.mines_t - now, jobs.trade.mines_cd),
        _ => PowerState::Ready,
    }
}

/// A number in [0, 1) drawn from `seed` (splitmix64): the same seed, the same number.
fn unit_draw(seed: u64) -> f32 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

/// The level names inside each Job (rank 0-3, js `JOB_LEVELS`).
pub const JOB_LEVELS: [&str; 4] = ["Base", "Esperto", "Veterano", "Élite"];

/// A soldier's own progress and his trade's state: level, experience, a medic's bag, the times his skills wait on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JobState {
    /// Level 0-3 in his Job.
    pub rank: u32,
    /// He chose to stay in his Job when a new one was offered (design/soldati.md §5, «può restare nel suo mestiere»):
    /// he rises in it and is offered nothing more.
    pub stay: bool,
    /// The powers his Job and level open ([`Power`] bits, [`JobRules::open_mask`]), set each fight step; until it is
    /// first set (`gated` false) every power is open, as it was before the levels gated them.
    pub open: u32,
    /// See `open`.
    pub gated: bool,
    /// Experience in his Job.
    pub xp: f32,
    /// A medic's healing left this sector (js `e.med`), `None` until he first uses it.
    pub med: Option<f32>,
    /// Times a medic saved him from dying this sector (at most 2).
    pub saved: u8,
    /// Fight seconds of his last sandbags, his last grenade, his last search for the wounded.
    pub build_t: f32,
    /// See `build_t`.
    pub nade_t: f32,
    /// See `build_t`.
    pub seek_t: f32,
    /// Fight seconds he last fired or was fired at (an engineer repairs only when calm).
    pub combat_t: f32,
    /// Hit points healed or repaired not yet shown as a floating "+N".
    pub acc: f32,
    /// His level's bonus over 1 (js `rankK`): on his speed, on his aim; and the share his time between shots is
    /// shorter (`1 - rank × rank_rate`). 0 for a raider.
    pub speed_b: f32,
    /// See `speed_b`.
    pub acc_b: f32,
    /// See `speed_b`.
    pub rate_b: f32,
    /// A machine gunner: dug in (his nest is up, js `e.nest`), and the fight seconds since he stood still.
    pub nest: bool,
    /// See `nest`.
    pub still_t: Option<f32>,
    /// An engineer's toolbox (design/soldati.md §5, his level 2): the hit points it repaired since it was last put in
    /// order, and the fight second it is ready again ([`JobState::toolbox_ready`], [`JobState::toolbox_used`]).
    pub tbox_hp: f32,
    /// See `tbox_hp`.
    pub tbox_t: f32,
    /// A sniper's anti-materiel shot (design/soldati.md §5, his level 1): the fight second his next one is ready.
    pub amat_t: f32,
    /// An anti-tank's Mine (his level 2): the fight second his next field is ready.
    pub mines_t: f32,
}

impl JobState {
    /// Whether his toolbox repairs at fight second `now`: not while it waits to be put in order.
    pub fn toolbox_ready(&self, now: f32) -> bool {
        now >= self.tbox_t
    }

    /// His toolbox repaired `hp` at fight second `now`: past `tr.eng_tbox_hp` since it was last in order it waits
    /// `tr.eng_tbox_cd` seconds. Whether it now waits.
    pub fn toolbox_used(&mut self, tr: &TradeRules, hp: f32, now: f32) -> bool {
        self.tbox_hp += hp;
        if tr.eng_tbox_hp <= 0.0 || self.tbox_hp < tr.eng_tbox_hp {
            return false;
        }
        (self.tbox_hp, self.tbox_t) = (0.0, now + tr.eng_tbox_cd);
        true
    }
}

/// The progression's and the trades' numbers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JobRules {
    /// What each Job can become and its stage (0 Recruit, 1 Job, 2 specialisation), by unit id.
    pub tree: BTreeMap<String, (u8, Vec<String>)>,
    /// A Job whose offer is partly drawn (the Recruit, design/soldati.md §5): the Jobs always offered (`job.<id>.keep`)
    /// and one more drawn with its odds (`draw`, `draw_odds`), by unit id.
    pub draws: BTreeMap<String, (Vec<String>, Vec<(String, f32)>)>,
    /// The Jobs' powers by id (`power.<id>`): Job, level, order.
    pub powers: BTreeMap<String, PowerDef>,
    /// A super specialist's trades, whose powers he has each at its own level (`unit.<id>.joins`, design/
    /// ratti-nuove-unita.md §2), by unit id. See [`JobRules::is`].
    pub joins: BTreeMap<String, Vec<String>>,
    /// XP for levels 1, 2, 3.
    pub rank_xp: [f32; 3],
    /// The Job level that opens its specialisation.
    pub spec_level: u32,
    /// `rules.progression`: xp per kill, per hit, the raider's health that is worth `xp_kill`, the falloff a level.
    pub xp_kill: f32,
    /// See `xp_kill`.
    pub xp_hit: f32,
    /// See `xp_kill`.
    pub xp_ref_hp: f32,
    /// See `xp_kill`.
    pub xp_falloff: f32,
    /// XP past the threshold carries into the new Job.
    pub xp_keep: bool,
    /// A Recruit's XP, times (his level-0 power, [`Power::LearnFast`]).
    pub xp_recruit_k: f32,
    /// XP for a sighting, a heal (a hp), a save, a repair (a hp), sandbags, a sector left, a camp taken.
    pub xp_spot: f32,
    /// See `xp_spot`.
    pub xp_heal: f32,
    /// See `xp_spot`.
    pub xp_save: f32,
    /// See `xp_spot`.
    pub xp_repair: f32,
    /// See `xp_spot`.
    pub xp_build: f32,
    /// See `xp_spot`.
    pub xp_sector: f32,
    /// See `xp_spot`.
    pub xp_camp: f32,
    /// Bonus a level: speed, aim, health, shorter time between shots (a Recruit's levels give none).
    pub rank_speed: f32,
    /// See `rank_speed`.
    pub rank_acc: f32,
    /// See `rank_speed`.
    pub rank_hp: f32,
    /// See `rank_speed`.
    pub rank_rate: f32,
}

fn num(c: &Content, area: &str, key: &str) -> f32 {
    c.rule(area, key).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).unwrap_or(0.0) as f32
}

/// The super specialists' trades in the data (`unit.<id>.joins`, design/ratti-nuove-unita.md §2), by unit id.
pub fn joins_of(c: &Content) -> BTreeMap<String, Vec<String>> {
    c.of_kind("unit")
        .filter_map(|(id, e)| {
            let j: Vec<String> = e.fields.get("joins").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|n| n.as_str().map(str::to_owned)).collect()).unwrap_or_default();
            (!j.is_empty()).then(|| (id.clone(), j))
        })
        .collect()
}

impl JobRules {
    /// Read from data/.
    pub fn from_content(c: &Content) -> Self {
        let mut tree = BTreeMap::new();
        let mut draws = BTreeMap::new();
        let words = |e: &crate::content::data::Entry, k: &str| -> Vec<String> { e.fields.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|n| n.as_str().map(str::to_owned)).collect()).unwrap_or_default() };
        for (id, e) in c.of_kind("job") {
            let unit = e.text("unit").unwrap_or(id).to_owned();
            let stage = e.num("stage").unwrap_or(0.0) as u8;
            let next = words(e, "next");
            let odds: Vec<f32> = e.fields.get("draw_odds").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|n| n.as_float().or_else(|| n.as_integer().map(|i| i as f64))).map(|f| f as f32).collect()).unwrap_or_default();
            let drawn: Vec<(String, f32)> = words(e, "draw").into_iter().zip(odds).collect();
            if !drawn.is_empty() {
                draws.insert(unit.clone(), (words(e, "keep"), drawn));
            }
            tree.insert(unit, (stage, next));
        }
        let powers = c
            .of_kind("power")
            .map(|(id, e)| (id.clone(), PowerDef { job: e.text("job").unwrap_or_default().to_owned(), level: e.num("level").unwrap_or(0.0).max(0.0) as u32, order: e.text("order").unwrap_or_default().to_owned(), coming: e.fields.get("coming").and_then(|v| v.as_bool()).unwrap_or(false) }))
            .collect();
        let joins = joins_of(c);
        let rank = |n: &str| c.entry("rank", n).and_then(|e| e.num("xp")).unwrap_or(0.0) as f32;
        let p = |k: &str| num(c, "progression", k);
        Self {
            tree,
            draws,
            powers,
            joins,
            rank_xp: [rank("1"), rank("2"), rank("3")],
            spec_level: p("spec_level").round().max(0.0) as u32,
            xp_kill: p("xp_kill"),
            xp_hit: p("xp_hit"),
            xp_ref_hp: p("xp_ref_hp"),
            xp_falloff: p("xp_falloff"),
            xp_keep: p("xp_keep") > 0.5,
            xp_recruit_k: p("xp_recruit_k").max(0.0),
            xp_spot: p("xp_spot"),
            xp_heal: p("xp_heal"),
            xp_save: p("xp_save"),
            xp_repair: p("xp_repair"),
            xp_build: p("xp_build"),
            xp_sector: p("xp_sector"),
            xp_camp: p("xp_camp"),
            rank_speed: p("rank_speed"),
            rank_acc: p("rank_acc"),
            rank_hp: p("rank_hp"),
            rank_rate: p("rank_rate"),
        }
    }

    /// A Job's stage, `None` for a kind outside the tree (a vehicle, a raider).
    pub fn stage(&self, kind: &str) -> Option<u8> {
        self.tree.get(kind).map(|t| t.0)
    }

    /// The Jobs a soldier of `kind` at `rank` may take now (`jobOptions`): a Recruit at level 1, a Job at
    /// `spec_level`; else none.
    pub fn options(&self, kind: &str, rank: u32) -> &[String] {
        match self.tree.get(kind) {
            Some((stage, next)) if !next.is_empty() && rank >= if *stage == 0 { 1 } else { self.spec_level } => next,
            _ => &[],
        }
    }

    /// The Jobs offered to this soldier now: [`JobRules::options`], none once he chose to stay in his own. A Recruit is
    /// offered the Jobs he always is (the rifleman) and one more drawn with its odds (the director, 2026-12-21: «fuciliere
    /// + uno a sorte», design/soldati.md §5); `seed` is the man's own (his face), so the draw stays the same for him.
    pub fn offer(&self, kind: &str, st: &JobState, seed: u64) -> Vec<String> {
        let all = if st.stay { &[][..] } else { self.options(kind, st.rank) };
        let Some((keep, drawn)) = self.draws.get(kind).filter(|_| !all.is_empty()) else { return all.to_vec() };
        let mut out: Vec<String> = keep.iter().filter(|k| all.contains(k)).cloned().collect();
        let pool: Vec<&(String, f32)> = drawn.iter().filter(|(k, w)| all.contains(k) && !out.contains(k) && *w > 0.0).collect();
        let total: f32 = pool.iter().map(|(_, w)| w).sum();
        let mut roll = unit_draw(seed) * total;
        if let Some((k, _)) = pool.iter().find(|(_, w)| {
            roll -= w;
            roll < 0.0
        }).or(pool.last())
        {
            out.push(k.clone());
        }
        out
    }

    /// Whether he may answer the offer by staying in his Job: a Job's man (not a Recruit, who always takes one), with a
    /// new Job offered.
    pub fn may_stay(&self, kind: &str, st: &JobState) -> bool {
        self.stage(kind).is_some_and(|s| s > 0) && !st.stay && !self.options(kind, st.rank).is_empty()
    }

    /// The powers a soldier of `kind` at `rank` has ([`Power`] bits): his Job's, each from its level on.
    pub fn open_mask(&self, kind: &str, rank: u32) -> u32 {
        self.powers.iter().filter(|(_, d)| self.is(kind, &d.job) && rank >= d.level).filter_map(|(id, _)| Power::of_id(id)).fold(0, |m, p| m | p.bit())
    }

    /// Whether a man of Job `kind` is one of Job `base`: his own, or a trade he joins (a super specialist, design/
    /// ratti-nuove-unita.md §2), so its powers are his, each at its own level.
    pub fn is(&self, kind: &str, base: &str) -> bool {
        kind == base || self.joins.get(kind).is_some_and(|j| j.iter().any(|b| b == base))
    }

    /// The power order `order` of the menu opens, with its Job and level, if the data give one.
    pub fn order_power(&self, order: &str) -> Option<&PowerDef> {
        self.powers.values().find(|d| !d.order.is_empty() && d.order == order)
    }

    /// A Job's man at level 0 is raised to level 1 (the director, 2026-12-21: «il livello 0 è solo della Recluta»), his
    /// experience to that level's threshold: true when he was.
    pub fn lift(&self, kind: &str, st: &mut JobState) -> bool {
        if st.rank > 0 || !self.stage(kind).is_some_and(|s| s > 0) {
            return false;
        }
        st.rank = 1;
        st.xp = st.xp.max(self.rank_xp[0]);
        true
    }

    /// He stays in his Job (the choice's «Resta» row): kept, with his level and experience, and offered nothing more.
    /// False when [`JobRules::may_stay`] says he may not.
    pub fn stay_in_job(&self, kind: &str, st: &mut JobState) -> bool {
        let ok = self.may_stay(kind, st);
        st.stay |= ok;
        ok
    }

    /// A soldier's place on the ladder 0-9 (`soldierLevel`): the stage times 3, then the level.
    pub fn soldier_level(&self, kind: &str, rank: u32) -> u32 {
        u32::from(self.stage(kind).unwrap_or(0)) * 3 + rank
    }

    /// An enemy's strength (`foePower`): the square root of its health (a vehicle's twice) over `xp_ref_hp`.
    pub fn foe_power(&self, max_hp: f32, vehicle: bool) -> f32 {
        (max_hp.max(1.0) * if vehicle { 2.0 } else { 1.0 } / self.xp_ref_hp.max(1.0)).sqrt().max(0.3)
    }

    /// The same on the soldiers' ladder, 0-9 (`foeLevel`).
    pub fn foe_level(&self, max_hp: f32, vehicle: bool) -> u32 {
        ((1.0 + self.foe_power(max_hp, vehicle)).log2() * 3.0).round().clamp(0.0, 9.0) as u32
    }

    /// How much of the XP a soldier gets from an enemy (`xpFactor`): all of it up to its level, `xp_falloff` less a
    /// level above.
    pub fn xp_factor(&self, kind: &str, rank: u32, foe_hp: f32, vehicle: bool) -> f32 {
        let above = self.soldier_level(kind, rank).saturating_sub(self.foe_level(foe_hp, vehicle));
        (1.0 - above as f32 * self.xp_falloff).max(0.0)
    }

    /// XP for killing an enemy (`killXp`).
    pub fn kill_xp(&self, kind: &str, rank: u32, foe_hp: f32, vehicle: bool) -> f32 {
        self.xp_kill * self.foe_power(foe_hp, vehicle) * self.xp_factor(kind, rank, foe_hp, vehicle)
    }

    /// `n` XP to a soldier of `kind` (`giveXp`), `xp_recruit_k` times as much to a Recruit (he learns fast): his level
    /// follows the thresholds (a Recruit stops at 1). The new level when he rose.
    pub fn give_xp(&self, kind: &str, st: &mut JobState, n: f32) -> Option<u32> {
        let k = if self.stage(kind) == Some(0) && st.has(Power::LearnFast) && self.xp_recruit_k > 0.0 { self.xp_recruit_k } else { 1.0 };
        st.xp += n * k;
        let top = if self.stage(kind) == Some(0) { 1 } else { 3 };
        let r = (1..=top).filter(|k| st.xp >= self.rank_xp[*k as usize - 1]).max().unwrap_or(0);
        (r > st.rank).then(|| {
            st.rank = r;
            r
        })
    }

    /// A level's bonus on a number (`rankK`): `1 + level × k`, none for a Recruit.
    pub fn rank_k(&self, kind: &str, rank: u32, k: f32) -> f32 {
        if self.stage(kind) == Some(0) { 1.0 } else { 1.0 + rank as f32 * k }
    }

    /// Soldier of `kind` takes Job `to` (`setJob`): level 1 of the new Job (the director, 2026-12-21: a Job's man is at
    /// level 1 at least), its threshold's XP and, with `xp_keep`, what he had past the threshold that opened the choice.
    /// False when `to` is not among what he is offered (`seed`, [`JobRules::offer`]).
    pub fn set_job(&self, kind: &mut String, st: &mut JobState, to: &str, seed: u64) -> bool {
        if !self.offer(kind, st, seed).iter().any(|o| o == to) {
            return false;
        }
        let gate = if self.stage(kind) == Some(0) { 1 } else { self.spec_level.max(1) };
        let keep = if self.xp_keep { (st.xp - self.rank_xp[(gate as usize - 1).min(2)]).max(0.0) } else { 0.0 };
        *kind = to.to_owned();
        st.rank = 0;
        st.xp = 0.0;
        st.stay = false;
        self.lift(kind, st);
        if keep > 0.0 {
            self.give_xp(kind, st, keep);
        }
        true
    }

    /// Where a soldier stands on his Job's levels (`xpProgress`): the share of the way to the next (0-1), whether a
    /// new Job waits for him, and the card's line ("Fuciliere Esperto · XP 22/40 → Veterano"); `name` his kind's name.
    pub fn progress(&self, kind: &str, name: &str, st: &JobState) -> Option<(f32, bool, String)> {
        let stage = self.stage(kind)?;
        let r = st.rank.min(3);
        let xp = st.xp.floor() as i64;
        let top = if stage == 0 { 1 } else { 3 };
        let ready = !st.stay && !self.options(kind, r).is_empty();
        let wait = if ready { if stage == 0 { " · pronto per un incarico" } else { " · può specializzarsi" } } else { "" };
        let head = format!("{name} {}", JOB_LEVELS[r as usize]);
        if r >= top {
            let max = if stage == 0 { "" } else { " · livello massimo" };
            return Some((1.0, ready, format!("{head} · XP {xp}{max}{wait}")));
        }
        let lo = if r > 0 { self.rank_xp[r as usize - 1] } else { 0.0 };
        let hi = self.rank_xp[r as usize];
        let f = ((st.xp - lo) / (hi - lo).max(1.0)).clamp(0.0, 1.0);
        Some((f, ready, format!("{head} · XP {xp}/{} → {}{wait}", hi as i64, JOB_LEVELS[r as usize + 1])))
    }
}

/// The trades' numbers (`rules.jobs`, `rules.soldiers`, `rules.sight`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TradeRules {
    /// A medic: hp a second he heals, how near, how far he walks to the wounded, his bag a sector.
    pub medic_heal: f32,
    /// See `medic_heal`.
    pub medic_radius: f32,
    /// See `medic_heal`.
    pub medic_seek: f32,
    /// See `medic_heal`.
    pub medic_power: f32,
    /// A medic's save from death: the chance, how near, what it costs his bag.
    pub medic_save: f32,
    /// See `medic_save`.
    pub medic_save_radius: f32,
    /// See `medic_save`.
    pub medic_save_cost: f32,
    /// An engineer: how near our vehicles he repairs, hp a second, seconds out of the fight first, scrap a hp.
    pub eng_radius: f32,
    /// See `eng_radius`.
    pub eng_repair: f32,
    /// See `eng_radius`.
    pub eng_calm: f32,
    /// See `eng_radius`.
    pub eng_scrap_hp: f32,
    /// His toolbox (design/soldati.md §5): the hit points it repairs before it waits `eng_tbox_cd` seconds to be put
    /// in order, and the tank's top speed for it to count as stopped, m/s (he repairs the tank only stopped).
    pub eng_tbox_hp: f32,
    /// See `eng_tbox_hp`.
    pub eng_tbox_cd: f32,
    /// See `eng_tbox_hp`.
    pub eng_still: f32,
    /// A radio operator's own ring, metres.
    pub radio_op_range: f32,
    /// How far a soldier, a scout and a sniper spot enemies, and the eye's height.
    pub sight: f32,
    /// See `sight`.
    pub scout_sight: f32,
    /// See `sight`.
    pub sniper_sight: f32,
    /// See `sight`.
    pub eye_h: f32,
    /// The fog of war is on (`sight.fog`): sightings count only with it.
    pub fog: bool,
    /// The most squads (`campaign.max_squads`, js `maxSquads`): a new sniper in a big squad leaves for one of his own
    /// only while there is room for it.
    pub max_squads: usize,
    /// The anti-tank man's rocket: its blast (`weapon.bazooka.blast_m`) and speed (the Horde's `rpg_speed`).
    pub at_blast: f32,
    /// See `at_blast`.
    pub at_speed: f32,
    /// Its shaped charge's penetration on a vehicle, mm (`weapon.bazooka.pen_mm`, else `damage.pen_heat`): a HEAT round.
    pub at_pen: f32,
    /// Seconds between two radio calls of a squad's rocket man with no clear shot (`tactics.rocket_block_say`).
    pub at_block_say: f32,
    /// A rocket goes only when its path is clear to within this of the target, metres (`rocket_clear_end`).
    pub at_clear_end: f32,
    /// An engineer: seconds between sandbag rows; his grenade's wait, reach, damage and blast.
    pub eng_build_time: f32,
    /// See `eng_build_time`.
    pub grenade_cd: f32,
    /// See `eng_build_time`.
    pub grenade_range: f32,
    /// See `eng_build_time`.
    pub grenade_damage: f32,
    /// See `eng_build_time`.
    pub grenade_blast: f32,
    /// A machine gunner's nest: seconds still first, the crescent's half-angle (degrees) and distance, his time
    /// between bursts in it.
    pub nest_time: f32,
    /// See `nest_time`.
    pub nest_arc: f32,
    /// See `nest_time`.
    pub nest_radius: f32,
    /// See `nest_time`.
    pub nest_rate: f32,
    /// An engineer in the squad: nest and sandbag time, x.
    pub eng_nest_k: f32,
    /// The sniper's anti-materiel shot (design/soldati.md §5, his level 1): a vehicle with no hull face over
    /// `amat_max_mm` is slowed to `amat_slow_k` of its speed for `amat_slow_s` seconds; his next shot `amat_cd` s on.
    pub amat_slow_k: f32,
    /// See `amat_slow_k`.
    pub amat_slow_s: f32,
    /// See `amat_slow_k`.
    pub amat_max_mm: f32,
    /// See `amat_slow_k`.
    pub amat_cd: f32,
    /// A .50 round on a tall cover chips it this high over the man's feet, metres (a low one at its top).
    pub fifty_chip_m: f32,
    /// The anti-tank's Mine (design/soldati.md §5, his level 2): `mines_n` mines round the point within `mines_r_m`,
    /// each `mines_dmg` harm and `mines_pen` mm from below (our mines: crate::systems::minefield, the enemy sets them
    /// off, on foot or on wheels); his next field `mines_cd` s on.
    pub mines_n: u32,
    /// See `mines_n`.
    pub mines_r_m: f32,
    /// See `mines_n`.
    pub mines_dmg: f32,
    /// See `mines_n`.
    pub mines_pen: f32,
    /// See `mines_n`.
    pub mines_cd: f32,
    /// The powers on the fight's fire ([`PowerFx`]).
    pub fx: PowerFx,
}

impl TradeRules {
    /// Read from data/.
    pub fn from_content(c: &Content) -> Self {
        let j = |k: &str| num(c, "jobs", k);
        Self {
            medic_heal: j("medic_heal"),
            medic_radius: j("medic_radius"),
            medic_seek: j("medic_seek"),
            medic_power: j("medic_power"),
            medic_save: j("medic_save"),
            medic_save_radius: j("medic_save_radius"),
            medic_save_cost: j("medic_save_cost"),
            eng_radius: j("eng_radius"),
            eng_repair: j("eng_repair"),
            eng_calm: j("eng_calm"),
            eng_scrap_hp: j("eng_scrap_hp"),
            eng_tbox_hp: j("eng_tbox_hp"),
            eng_tbox_cd: j("eng_tbox_cd"),
            eng_still: j("eng_still"),
            radio_op_range: j("radio_op_range"),
            sight: num(c, "sight", "sight_range").max(num(c, "soldiers", "sight_range")),
            scout_sight: j("scout_sight"),
            sniper_sight: num(c, "soldiers", "sniper_sight"),
            eye_h: num(c, "tactics", "eye_h").max(0.5),
            fog: num(c, "sight", "fog") > 0.5,
            max_squads: num(c, "campaign", "max_squads").max(1.0) as usize,
            at_blast: c.entry("weapon", "bazooka").and_then(|e| e.num("blast_m")).unwrap_or(1.2) as f32,
            at_speed: num(c, "horde", "rpg_speed").max(5.0),
            at_pen: c.entry("weapon", "bazooka").and_then(|e| e.num("pen_mm")).map_or_else(|| num(c, "damage", "pen_heat"), |v| v as f32),
            at_block_say: num(c, "tactics", "rocket_block_say"),
            at_clear_end: num(c, "tactics", "rocket_clear_end"),
            eng_build_time: j("eng_build_time"),
            grenade_cd: j("grenade_cd"),
            grenade_range: j("grenade_range"),
            grenade_damage: j("grenade_damage"),
            grenade_blast: j("grenade_blast"),
            nest_time: j("nest_time"),
            nest_arc: j("nest_arc"),
            nest_radius: j("nest_radius"),
            nest_rate: j("nest_rate"),
            eng_nest_k: j("eng_nest_k"),
            amat_slow_k: j("amat_slow_k"),
            amat_slow_s: j("amat_slow_s"),
            amat_max_mm: j("amat_max_mm"),
            amat_cd: j("amat_cd"),
            fifty_chip_m: j("fifty_chip_m"),
            mines_n: j("mines_n").max(1.0) as u32,
            mines_r_m: j("mines_r_m"),
            mines_dmg: j("mines_dmg"),
            mines_pen: j("mines_pen"),
            mines_cd: j("mines_cd"),
            fx: PowerFx { supp_acc: j("supp_acc_k"), supp_morale: j("supp_morale_k"), anti_inf_morale: j("anti_inf_morale_k"), fifty_cover: j("fifty_cover").max(0.0) as u8, recon_seen: j("recon_seen_k") },
        }
    }

    /// How far a soldier of `kind` spots enemies (js `sightOf`).
    pub fn sight_of(&self, kind: &str) -> f32 {
        match kind {
            "sniper" => self.sniper_sight,
            "scout" => self.scout_sight,
            _ => self.sight,
        }
    }
}

/// A medic's save from death (`medicSave`): the medics' role, how near, the chance, what it costs his bag, his bag a
/// sector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MedicRule {
    /// The medic's role (index in `[[role]]`).
    pub role: usize,
    /// How near a medic must stand, metres.
    pub radius: f32,
    /// The chance he saves the man.
    pub chance: f32,
    /// What a save costs his bag, and the bag he starts a sector with.
    pub cost: f32,
    /// See `cost`.
    pub power: f32,
}

/// The trades' powers on our men's fire (design/soldati.md §5), for the fight ([`crate::systems::combat`] reads it from
/// `Battle::fx`): the machine gunner's suppression cone (his aim on a raider seen in it × `supp_acc`, the raiders in
/// it down to `supp_morale` of their morale, `anti_inf_morale` with his anti-infantry rounds), the sniper's .50
/// rounds (a cover up to `fifty_cover` as none); the scout's Ricognizione (the raiders notice a man on it at
/// `recon_seen` of their pace).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PowerFx {
    /// See [`PowerFx`].
    pub supp_acc: f32,
    /// See [`PowerFx`].
    pub supp_morale: f32,
    /// See [`PowerFx`].
    pub anti_inf_morale: f32,
    /// See [`PowerFx`]: 1 light, 2 heavy.
    pub fifty_cover: u8,
    /// See [`PowerFx`].
    pub recon_seen: f32,
}

/// Our man `(s, i)` would fall (`medicSave`): with a medic of ours near enough and with enough in his bag, and the
/// `roll` (0-1) under the chance, he gets up with 30% of his health; at most twice a sector each. The medic who saved
/// him.
pub fn medic_save(inf: &mut Infantry, (s, i): (usize, usize), r: &MedicRule, roll: f32) -> Option<(usize, usize)> {
    let m = inf.squads.get(s)?.soldiers.get(i)?;
    if m.job.saved >= 2 || roll >= r.chance {
        return None;
    }
    let at = m.pos;
    let by = inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Player).find_map(|(fs, q)| {
        q.soldiers
            .iter()
            .position(|o| o.alive() && !o.inside() && o.role == r.role && o.job.med.unwrap_or(r.power) >= r.cost && o.pos.distance(at) < r.radius)
            .map(|fi| (fs, fi))
    })?;
    if by == (s, i) {
        return None;
    }
    let med = &mut inf.squads[by.0].soldiers[by.1].job.med;
    *med = Some(med.unwrap_or(r.power) - r.cost);
    let m = &mut inf.squads[s].soldiers[i];
    m.hp = m.max_hp * 0.3;
    m.job.saved += 1;
    Some(by)
}

/// The radio operators linked to the tank (js `relays`): one whose ring touches the tank's, then one whose ring touches
/// a linked operator's. Their places, metres.
pub fn relays(ops: &[Vec2], tank: Vec2, radio: f32, op_range: f32) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = ops.iter().copied().filter(|o| o.distance(tank) <= radio + op_range).collect();
    let mut k = 0;
    while k < out.len() {
        let at = out[k];
        for o in ops {
            if !out.contains(o) && o.distance(at) <= 2.0 * op_range {
                out.push(*o);
            }
        }
        k += 1;
    }
    out
}

/// Whether a man at `pos` gets the tank's orders (js `heardAt`): one who hears it anywhere (`far`, [`hears_far`])
/// always; else inside the tank's ring or a linked operator's.
pub fn heard_at(far: bool, pos: Vec2, tank: Vec2, radio: f32, relays: &[Vec2], op_range: f32) -> bool {
    far || pos.distance(tank) <= radio || relays.iter().any(|r| r.distance(pos) <= op_range)
}

/// How far a man of `role` with his powers `job` sees: `sight`, a scout's `scout_sight` with his binoculars (his level
/// 2, design/soldati.md §5), a sniper's `sniper_sight`; the farther of what he is (the covert operative is both,
/// design/ratti-nuove-unita.md §2).
pub fn reach_of(role: &crate::systems::infantry::RoleDef, job: &JobState, sight: f32, scout_sight: f32, sniper_sight: f32) -> f32 {
    let mut r = sight;
    if role.is("scout") && job.has(Power::Binoculars) {
        r = r.max(scout_sight);
    }
    if role.is("sniper") {
        r = r.max(sniper_sight);
    }
    r
}

/// Whether a man of `role` hears the tank anywhere: the scouts and the snipers (js `heardAt`), and a super specialist
/// who joins either trade (the covert operative, design/ratti-nuove-unita.md §2).
pub fn hears_far(role: &crate::systems::infantry::RoleDef) -> bool {
    role.is("scout") || role.is("sniper")
}

/// The radio operators of ours on their feet, metres.
pub fn radio_ops(cfg: &GameConfig, inf: &Infantry) -> Vec<Vec2> {
    inf.squads
        .iter()
        .filter(|q| q.side == Side::Player)
        .flat_map(|q| q.soldiers.iter())
        .filter(|m| m.alive() && !m.inside() && cfg.role.get(m.role).is_some_and(|r| r.id == "radio"))
        .map(|m| m.pos)
        .collect()
}

/// The rules read, the fight clock, which raiders have been sighted (their XP given), the next look for sightings.
#[derive(Resource, Clone, Debug, Default)]
pub struct Jobs {
    /// The progression's rules.
    pub rules: JobRules,
    /// The trades' rules.
    pub trade: TradeRules,
    /// Read from data/.
    pub ready: bool,
    /// Fight seconds.
    pub t: f32,
    /// By squad and man: a raider already sighted.
    pub spotted: Vec<Vec<bool>>,
    /// Seconds to the next look for sightings.
    pub look_wait: f32,
    /// Scrap spent on repairs not yet taken (whole pieces are taken).
    pub scrap_acc: f32,
    /// By squad: when its rocket man last told the radio he has no clear shot.
    pub block_say: Vec<f32>,
}

/// The squad card's open choice of a new Job: the squad, the man, the icon's height on screen (js `state.jobPick`).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct JobPick(pub Option<(usize, usize, f32)>);

/// The floating texts the trades raise (where, what, colour 0xRRGGBB): the HUD shows them (js `floatText`).
#[derive(Resource, Clone, Debug, Default)]
pub struct JobFloats(pub Vec<(Vec3, String, u32)>);

/// A soldier's kind (his role's unit id).
fn kind_of(cfg: &GameConfig, role: usize) -> &str {
    cfg.role.get(role).map_or("", |r| r.id.as_str())
}

/// His kind's name (`UT[k].name`).
pub fn kind_name(cfg: &GameConfig, role: usize) -> &str {
    cfg.role.get(role).map_or("", |r| r.name.as_str())
}

/// A soldier of ours of `role` at level 0: `[infantry] hp` × his role's share (the powered armour's 150%, design/
/// ratti-nuove-unita.md §2; every other trade's 1). His level's health goes on it ([`JobRules::rank_k`]).
pub fn base_hp(cfg: &GameConfig, role: usize) -> f32 {
    cfg.infantry.hp * cfg.role.get(role).map_or(1.0, |r| r.hp_k)
}

/// Whether `kind` is a super specialist of the Desert Rats (design/ratti-nuove-unita.md §2): a Job of the data that no
/// Job leads to, past the first stage (the powered armour `exo`, the covert operative `cloak`).
pub fn super_specialist(rules: &JobRules, kind: &str) -> bool {
    rules.tree.get(kind).is_some_and(|(s, _)| *s > 1) && !rules.tree.values().any(|(_, next)| next.iter().any(|n| n == kind))
}

/// His Job at level 1 (design/ratti-nuove-unita.md §2, Proposta: «entra al livello 1, come chi prende un mestiere
/// nuovo»): that level, its experience, its powers read; his health that level's, keeping his share of it.
fn take_level_1(cfg: &GameConfig, rules: &JobRules, man: &mut crate::systems::infantry::Soldier, role: usize) {
    let kind = cfg.role[role].id.as_str();
    let share = (man.hp / man.max_hp.max(1.0)).clamp(0.0, 1.0);
    man.role = role;
    man.job = JobState { rank: 1, xp: rules.rank_xp[0], gated: true, open: rules.open_mask(kind, 1), ..Default::default() };
    (man.job.speed_b, man.job.acc_b, man.job.rate_b) = (rules.rank_k(kind, 1, rules.rank_speed) - 1.0, rules.rank_k(kind, 1, rules.rank_acc) - 1.0, rules.rank_k(kind, 1, rules.rank_rate) - 1.0);
    man.max_hp = base_hp(cfg, role) * rules.rank_k(kind, 1, rules.rank_hp);
    man.hp = (man.max_hp * share).max(1.0);
}

/// A soldier of the Desert Rats already formed, for our squads (design/ratti-nuove-unita.md §2: a Rats' mission gives
/// one): a super specialist `kind` standing at `pos`, `y` metres up, facing `heading`, at level 1 with his weapon and his
/// trait. `None` when `kind` is no super specialist.
pub fn formed(cfg: &GameConfig, rules: &JobRules, kind: &str, pos: Vec2, y: f32, heading: f32) -> Option<crate::systems::infantry::Soldier> {
    let role = cfg.role.iter().position(|r| r.id == kind).filter(|_| super_specialist(rules, kind))?;
    let mut man = crate::systems::infantry::Soldier::new(role, pos, y, heading, base_hp(cfg, role));
    take_level_1(cfg, rules, &mut man, role);
    Some(man)
}

/// The special training (design/ratti-nuove-unita.md §2: «un addestramento speciale per un nostro soldato»): our man
/// becomes the super specialist `to`, at level 1 of it with its weapon and trait at once, his share of health kept.
/// False, and he is left as he was, when `to` is no super specialist.
pub fn special_training(cfg: &GameConfig, rules: &JobRules, man: &mut crate::systems::infantry::Soldier, to: &str) -> bool {
    let Some(role) = cfg.role.iter().position(|r| r.id == to).filter(|_| super_specialist(rules, to)) else { return false };
    take_level_1(cfg, rules, man, role);
    true
}

/// A plasma bolt's harm to a wall or a building (design/ratti-nuove-unita.md §2, «danni ingenti a strutture»): the built
/// voxels within `r_m` metres of `at` gone (the ground, rock and trees stay). How many went; the caller commits.
pub fn eat_wall(map: &mut crate::world::VoxelMap, at: Vec3, r_m: f32) -> usize {
    let vm = map.voxel_m;
    let (c, r) = (at / vm, (r_m / vm).max(0.5));
    let (lo, hi) = ((c - Vec3::splat(r)).floor().as_ivec3(), (c + Vec3::splat(r)).floor().as_ivec3());
    let mut n = 0;
    for z in lo.z..=hi.z {
        for y in lo.y.max(0)..=hi.y {
            for x in lo.x..=hi.x {
                if (Vec3::new(x as f32, y as f32, z as f32) + Vec3::splat(0.5)).distance(c) > r {
                    continue;
                }
                let m = map.world.get(x, y, z).0;
                if m != 0 && map.world.is_built(m) && map.world.set(x, y, z, 0, 0).is_ok() {
                    n += 1;
                }
            }
        }
    }
    n
}

/// `n` XP to our man `(s, i)`: his level, his health (`rank_hp`), a floating text and a radio line when he rises.
pub fn give(jobs: &Jobs, cfg: &GameConfig, inf: &mut Infantry, b: Option<&mut Battle>, floats: &mut JobFloats, (s, i): (usize, usize), n: f32) {
    let Some(q) = inf.squads.get_mut(s) else { return };
    // a ward (the refugees, a settlement's militia: design/fazioni.md 4.4) is no man of ours: no level, no radio
    if q.side != Side::Player || q.ward || n <= 0.0 {
        return;
    }
    let squad = q.name.clone();
    let Some(m) = q.soldiers.get_mut(i).filter(|m| m.alive()) else { return };
    let kind = kind_of(cfg, m.role).to_owned();
    let r = &jobs.rules;
    let Some(rank) = r.give_xp(&kind, &mut m.job, n) else { return };
    let hp0 = m.max_hp;
    m.max_hp = base_hp(cfg, m.role) * r.rank_k(&kind, rank, r.rank_hp);
    m.hp += m.max_hp - hp0;
    let name = kind_name(cfg, m.role).to_owned();
    floats.0.push((Vec3::new(m.pos.x, m.y + 2.6, m.pos.y), format!("{name} {}", JOB_LEVELS[rank as usize]), 0xffd36a));
    if let Some(b) = b {
        let line = if r.offer(&kind, &m.job, m.face).is_empty() {
            format!("{name} ora {}.", JOB_LEVELS[rank as usize])
        } else {
            // his own name when he has one (crate::systems::names), and words that say no sex (the director, 2026-12-22)
            let who = if m.name.is_empty() { name.clone() } else { format!("{} ({})", m.name, name.to_lowercase()) };
            format!("{who}: nuovo incarico pronto, clic sulla sua scheda, con la freccia dorata.")
        };
        b.say(&squad, &line);
    }
}

/// What a step of the trades reads and changes.
type StepRes<'w> = (Option<ResMut<'w, Battle>>, Option<ResMut<'w, Infantry>>, Option<Res<'w, Fog>>, Option<ResMut<'w, Scrap>>);

/// What the Jobs touch beyond the men: the vehicles to aim at, the map to dig, our transports to repair, the sounds.
type JobsWorld<'w> = (
    Option<Res<'w, super::hittable::Hulls>>,
    Option<ResMut<'w, crate::world::VoxelMap>>,
    Option<ResMut<'w, super::transport::Transports>>,
    Option<ResMut<'w, Messages<crate::presentation::sound::Sfx>>>,
    Option<ResMut<'w, crate::horde::Fleet>>,
    Option<ResMut<'w, super::minefield::Mines>>,
);

/// Each fight step, after the fire: our men's hits and kills, the first sightings, the medics' healing and the
/// engineers' repairs, as XP (js combat.js, fog.js, loadout.js `roleSkill`).
#[allow(clippy::too_many_arguments)]
fn jobs_step(
    mut commands: Commands,
    (hulls, mut map, mut trs, mut sfx, mut fleet, mut mines): JobsWorld,
    time: Res<Time>,
    cfg: Res<GameConfig>,
    content: Option<Res<Content>>,
    mut jobs: ResMut<Jobs>,
    mut floats: ResMut<JobFloats>,
    (battle, inf, fog, scrap): StepRes,
    tank: Query<&Tank>,
) {
    if let Some(c) = content.as_deref()
        && (!jobs.ready || content.as_ref().is_some_and(|c| c.is_changed()))
    {
        jobs.rules = JobRules::from_content(c);
        jobs.trade = TradeRules::from_content(c);
        jobs.ready = true;
    }
    let (Some(mut b), Some(mut inf)) = (battle, inf) else { return };
    if !jobs.ready {
        b.xp.clear();
        return;
    }
    let dt = time.delta_secs();
    jobs.t += dt;
    let now = jobs.t;
    // the medics' save from death, for the fire's next step; the saves of this one (loadout.js `medicSave`)
    let tr = &jobs.trade;
    b.medic = cfg.role.iter().position(|r| r.id == "medic").map(|role| MedicRule { role, radius: tr.medic_save_radius, chance: tr.medic_save, cost: tr.medic_save_cost, power: tr.medic_power });
    b.fx = Some(tr.fx);
    for (by, man) in std::mem::take(&mut b.saves) {
        let squad = inf.squads.get(man.0).map(|q| q.name.clone()).unwrap_or_default();
        if let Some(m) = inf.squads.get(man.0).and_then(|q| q.soldiers.get(man.1)) {
            floats.0.push((Vec3::new(m.pos.x, m.y + 2.4, m.pos.y), "salvato dal medico".into(), 0x7fe07a));
        }
        if !inf.squads.get(man.0).is_some_and(|q| q.ward) {
            b.say(&squad, "Medico! ...È vivo, lo rimettiamo in piedi!");
        }
        let n = jobs.rules.xp_save;
        give(&jobs, &cfg, &mut inf, Some(&mut b), &mut floats, by, n);
    }
    // each of ours: his level's bonuses on speed, aim and rate (entities.js:69, unitstep.js:78, :701); a Job's man is
    // at level 1 at least, the health it gives with it
    let r = &jobs.rules;
    for q in inf.squads.iter_mut().filter(|q| q.side == Side::Player) {
        let ward = q.ward;
        for m in q.soldiers.iter_mut() {
            let kind = kind_of(&cfg, m.role);
            if !ward && m.alive() && r.lift(kind, &mut m.job) {
                let k = r.rank_k(kind, 1, r.rank_hp);
                (m.max_hp, m.hp) = (m.max_hp * k, m.hp * k);
            }
            // the powers his Job and level open (design/soldati.md §5)
            (m.job.open, m.job.gated) = (r.open_mask(kind, m.job.rank), true);
            let rank = m.job.rank;
            // in his nest a machine gunner fires faster (js unitstep.js:78, `nest_rate`)
            let nest = if m.job.nest { jobs.trade.nest_rate } else { 1.0 };
            (m.job.speed_b, m.job.acc_b, m.job.rate_b) = (r.rank_k(kind, rank, r.rank_speed) - 1.0, r.rank_k(kind, rank, r.rank_acc) - 1.0, (1.0 - (1.0 - (rank as f32 * r.rank_rate).min(0.9)) * nest).clamp(0.0, 0.95));
        }
    }
    // hits and kills (combat.js:53, :77)
    for h in std::mem::take(&mut b.xp) {
        let Some(m) = inf.squads.get_mut(h.by.0).and_then(|q| q.soldiers.get_mut(h.by.1)) else { continue };
        m.job.combat_t = now;
        let kind = kind_of(&cfg, m.role).to_owned();
        let r = &jobs.rules;
        let mut n = r.xp_hit * r.xp_factor(&kind, m.job.rank, h.foe_hp, false);
        if h.kill {
            n += r.kill_xp(&kind, m.job.rank, h.foe_hp, false);
        }
        give(&jobs, &cfg, &mut inf, Some(&mut b), &mut floats, h.by, n);
    }
    let tk = tank.single().ok().filter(|_| b.tank_hp > 0.0);
    let ops = radio_ops(&cfg, &inf);
    let links = tk.map(|t| relays(&ops, t.pos, cfg.infantry.radio_range_m, jobs.trade.radio_op_range)).unwrap_or_default();
    // the orders reach as the fog's eyes do: the linked operators' rings, the scouts and snipers anywhere
    let anywhere: Vec<usize> = cfg.role.iter().enumerate().filter(|(_, r)| hears_far(r)).map(|(i, _)| i).collect();
    let want = crate::systems::infantry::RadioLinks { relays: links.clone(), op_range: jobs.trade.radio_op_range, anywhere };
    if inf.links != want {
        inf.links = want;
    }
    // the first of our soldiers to sight a raider learns from it, a scout or a sniper twice (fog.js:21-28)
    jobs.look_wait -= dt;
    if jobs.look_wait <= 0.0
        && let (Some(fog), Some(t)) = (fog.as_deref(), tk)
        && jobs.trade.fog
    {
        jobs.look_wait = 0.2;
        let mut sp = std::mem::take(&mut jobs.spotted);
        sp.resize(inf.squads.len(), Vec::new());
        let mut give_to = Vec::new();
        for (si, q) in inf.squads.iter().enumerate() {
            sp[si].resize(q.soldiers.len(), false);
            if q.side != Side::Raider {
                continue;
            }
            for (mi, e) in q.soldiers.iter().enumerate() {
                if !e.alive() || sp[si][mi] {
                    continue;
                }
                let mut best: Option<((usize, usize), bool)> = None;
                for (fs, f) in inf.squads.iter().enumerate().filter(|(_, f)| f.side == Side::Player) {
                    for (fi, o) in f.soldiers.iter().enumerate().filter(|(_, o)| o.alive() && !o.inside()) {
                        let Some(d) = cfg.role.get(o.role) else { continue };
                        if !heard_at(hears_far(d), o.pos, t.pos, cfg.infantry.radio_range_m, &links, jobs.trade.radio_op_range) {
                            continue;
                        }
                        // a scout's long sight is his binoculars, from his level 2 (design/soldati.md §5)
                        let reach = reach_of(d, &o.job, jobs.trade.sight, jobs.trade.scout_sight, jobs.trade.sniper_sight);
                        let eye = Eye::all_round(o.pos, o.y + jobs.trade.eye_h, reach);
                        if fog.sees(&[eye], e.pos, e.y + 1.8, false) {
                            let sharp = hears_far(d);
                            if best.is_none_or(|(_, s)| sharp && !s) {
                                best = Some(((fs, fi), sharp));
                            }
                        }
                    }
                }
                // the tank's eyes earn nothing, but what it sees counts as sighted
                let tank_sees = fog.sees(&[Eye::all_round(t.pos, t.y + 2.7, jobs.trade.sight)], e.pos, e.y + 1.8, false);
                if best.is_some() || tank_sees {
                    sp[si][mi] = true;
                }
                if let Some((by, sharp)) = best {
                    give_to.push((by, jobs.rules.xp_spot * if sharp { 2.0 } else { 1.0 }));
                }
            }
        }
        jobs.spotted = sp;
        for (by, n) in give_to {
            give(&jobs, &cfg, &mut inf, Some(&mut b), &mut floats, by, n);
        }
    }
    // the anti-tank men: a rocket at the nearest raiders' vehicle in reach they see (js unitstep.js `fire`, the
    // bazooka; it flies as the heavy weapons' rounds do and bursts on the hull)
    if let Some(hl) = hulls.as_deref() {
        let mut said = std::mem::take(&mut jobs.block_say);
        let lines = at_fire(&mut commands, &cfg, &jobs.trade, &mut inf, hl, (map.as_deref(), now, &mut said, dt));
        jobs.block_say = said;
        for (who, line) in lines {
            b.say(&who, &line);
        }
        // the snipers sent at a vehicle: the anti-materiel shot, an unarmoured one slowed (design/soldati.md §5)
        let (lines, hits) = amat_fire(&cfg, &jobs.trade, &mut inf, hl, now, dt);
        for &id in &hits {
            if let Some(f) = fleet.as_deref_mut() {
                let t = f.now;
                if let Some(v) = f.vehs.iter_mut().find(|v| v.hit.id == id) {
                    v.hit.comps.slow(t, jobs.trade.amat_slow_k, jobs.trade.amat_slow_s);
                }
            }
            if let Some(k) = hl.marks.iter().find(|k| k.id == id) {
                floats.0.push((Vec3::new(k.pos.x, k.y + k.top + 1.0, k.pos.y), "rallentato".into(), 0xffd070));
            }
        }
        for (who, line) in lines {
            b.say(&who, &line);
        }
    }
    // the anti-tank men sent to mine a point: their hidden fields (design/soldati.md §5)
    if let Some(ms) = mines.as_deref_mut() {
        for (who, line) in lay_field(&cfg, &jobs.trade, &mut inf, ms, now) {
            b.say(&who, &line);
        }
    }
    // the covers our .50 rounds chipped (crate::systems::combat), off the map
    let chips = std::mem::take(&mut b.chips);
    if let Some(map) = map.as_deref_mut()
        && !chips.is_empty()
    {
        let n = chips.iter().filter(|&&(at, from)| chip_cover(map, &inf.nav, &cfg.pathing, at, from, jobs.trade.fifty_chip_m)).count();
        if n > 0 {
            map.world.commit(cfg.world.skip_boxes_per_commit);
        }
    }
    // the walls our plasma bolts struck (crate::systems::combat), a ball of each gone
    let digs = std::mem::take(&mut b.digs);
    if let Some(map) = map.as_deref_mut()
        && !digs.is_empty()
    {
        let n: usize = digs.iter().map(|&(at, r_m)| eat_wall(map, at, r_m)).sum();
        if n > 0 {
            map.world.commit(cfg.world.skip_boxes_per_commit);
        }
    }
    // the engineers' sandbags and grenades, the machine gunners' nests (loadout.js `engSkill`, `engGrenade`, `mgNest`)
    if let Some(mut map) = map {
        let built = dig_in(&mut commands, &cfg, &jobs.trade, &mut inf, &mut map, now);
        for (by, at, nest) in built {
            // js loadout.js:602, :661: `sfx('crunch')` where the bags go down
            if let Some(o) = sfx.as_deref_mut() {
                o.write(crate::presentation::sound::Sfx::at(crate::presentation::sound::SfxKind::Crunch, at.xz()));
            }
            floats.0.push((at, if nest { "nido di mitragliatrice".into() } else { "sacchi di sabbia".into() }, 0xe0c890));
            if !nest {
                let n = jobs.rules.xp_build;
                give(&jobs, &cfg, &mut inf, Some(&mut b), &mut floats, by, n);
            }
        }
    }
    // the medics: heal the hurt round them out of their bag, and learn by it (loadout.js `medicSkill`)
    let tr = jobs.trade.clone();
    let mut heals = Vec::new();
    for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Player) {
        for (i, m) in q.soldiers.iter().enumerate() {
            if m.alive() && !m.inside() && kind_of(&cfg, m.role) == "medic" && m.job.med.unwrap_or(tr.medic_power) > 0.0 {
                heals.push((s, i, m.pos));
            }
        }
    }
    for (s, i, at) in heals {
        let mut bag = inf.squads[s].soldiers[i].job.med.unwrap_or(tr.medic_power);
        let mut healed = 0.0;
        // a settlement's healer (a ward) tends her own people, and ours only when they stand as friends
        // (design/fazioni.md 3.1)
        let (ward, own, ally) = (inf.squads[s].ward, inf.squads[s].faction.clone(), inf.squads[s].ally);
        for q in inf.squads.iter_mut().filter(|q| q.side == Side::Player && (!ward || (own.is_some() && q.faction == own) || (ally && !q.ward))) {
            for o in q.soldiers.iter_mut().filter(|o| o.alive() && !o.inside() && o.hp < o.max_hp && o.pos.distance(at) <= tr.medic_radius) {
                let h = (o.max_hp - o.hp).min(tr.medic_heal * dt).min(bag);
                o.hp += h;
                bag -= h;
                healed += h;
                o.job.acc += h;
                if o.job.acc >= 5.0 {
                    floats.0.push((Vec3::new(o.pos.x, o.y + 2.2, o.pos.y), format!("+{}", o.job.acc.round() as i32), 0x7fe07a));
                    o.job.acc = 0.0;
                }
                if bag <= 0.0 {
                    break;
                }
            }
        }
        inf.squads[s].soldiers[i].job.med = Some(bag);
        let alone = matches!(inf.squads[s].soldiers[i].solo, Some(super::orders::Solo::Heal { .. }));
        if alone && bag <= 0.0 {
            super::orders::send_back(&mut inf, (s, i), false, &cfg.infantry, &cfg.pathing);
        }
        if healed > 0.0 {
            give(&jobs, &cfg, &mut inf, None, &mut floats, (s, i), healed * jobs.rules.xp_heal);
            // (a settlement's healer, a ward, is not on our radio: design/fazioni.md 4.4)
            if bag <= 0.0 && !inf.squads[s].ward {
                let name = inf.squads[s].name.clone();
                b.say(&name, "Il medico ha finito le bende.");
            }
        } else if bag > 0.0 {
            // nobody to tend here: to the worst hurt friend not too far, unless he walks or his squad marches
            let m = &inf.squads[s].soldiers[i];
            // not while he makes for his place in the formation ("Seguimi", formation.rs)
            if m.moving() || m.rejoin || now - m.job.seek_t < 1.5 {
                continue;
            }
            inf.squads[s].soldiers[i].job.seek_t = now;
            let mut best: Option<(Vec2, f32)> = None;
            for q in inf.squads.iter().filter(|q| q.side == Side::Player) {
                for o in q.soldiers.iter().filter(|o| o.alive() && !o.inside() && o.hp < o.max_hp * 0.85) {
                    let d = o.pos.distance(at);
                    let sc = (1.0 - o.hp / o.max_hp) * 20.0 - d;
                    if d > 0.1 && d <= tr.medic_seek && best.is_none_or(|(_, b)| sc > b) {
                        best = Some((o.pos, sc));
                    }
                }
            }
            if let Some((to, _)) = best.filter(|(to, _)| to.distance(at) > tr.medic_radius * 0.6) {
                let inf = &mut *inf;
                inf.squads[s].soldiers[i].go_to(&inf.nav, &cfg.pathing, to);
            }
            // sent alone to tend there (orders::Solo::Heal, from his card): nobody left to tend, back to his squad
            if alone && best.is_none() {
                super::orders::send_back(&mut inf, (s, i), false, &cfg.infantry, &cfg.pathing);
                let name = inf.squads[s].name.clone();
                b.say(&name, "Nessun altro da curare qui: rientro.");
            }
        }
    }
    // the engineers: out of the fight they repair our vehicles beside them, the command tank too, paid in scrap
    // (loadout.js `engSkill`: the first one in reach that needs it)
    if let Some(mut scrap) = scrap {
        let mut fix = Vec::new();
        for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Player) {
            for (i, m) in q.soldiers.iter().enumerate() {
                let calm = m.calm >= tr.eng_calm && now - m.job.combat_t > tr.eng_calm && m.sup <= 0.0;
                // the toolbox: an engineer's from his level 2, not while it waits to be put in order (design/soldati.md §5)
                if m.alive() && !m.inside() && calm && kind_of(&cfg, m.role) == "eng" && m.job.has(Power::Toolbox) && m.job.toolbox_ready(now) {
                    fix.push((s, i, m.pos));
                }
            }
        }
        for (s, i, at) in fix {
            if scrap.0 <= 0 {
                break;
            }
            // the tank (None) or a transport (its index): where, how far it reaches, its hit points and their top
            // the tank stopped (design/soldati.md §5: «accanto al carro fermo»)
            let tank_need = tk.filter(|t| b.tank_hp < b.tank_max && t.speed.abs() <= tr.eng_still && at.distance(t.pos) <= tr.eng_radius + TANK_REACH_M).map(|t| (None, Vec3::new(t.pos.x, t.y, t.pos.y)));
            let need = tank_need.or_else(|| {
                trs.as_deref().and_then(|l| {
                    l.list
                        .iter()
                        .enumerate()
                        .find(|(_, v)| v.hit.alive() && v.faction.is_none() && v.hit.hp < v.hit.max_hp && at.distance(v.d.pos) <= tr.eng_radius + v.hit.rad)
                        .map(|(k, v)| (Some(k), Vec3::new(v.d.pos.x, v.y, v.d.pos.y)))
                })
            });
            let Some((which, vat)) = need else { continue };
            let (hp, max) = match which {
                None => (b.tank_hp, b.tank_max),
                Some(k) => trs.as_deref().map_or((0.0, 0.0), |l| (l.list[k].hit.hp, l.list[k].hit.max_hp)),
            };
            let h = (max - hp).min(tr.eng_repair * dt).min(scrap.0 as f32 / tr.eng_scrap_hp.max(0.01));
            match which {
                None => b.tank_hp += h,
                Some(k) => {
                    if let Some(l) = trs.as_deref_mut() {
                        l.list[k].hit.hp += h;
                    }
                }
            }
            jobs.scrap_acc += h * tr.eng_scrap_hp;
            if jobs.scrap_acc >= 1.0 {
                let n = jobs.scrap_acc.floor();
                scrap.0 = (scrap.0 - n as i32).max(0);
                jobs.scrap_acc -= n;
            }
            let m = &mut inf.squads[s].soldiers[i];
            m.job.acc += h;
            let rest = m.job.toolbox_used(&tr, h, now);
            if m.job.acc >= 8.0 || (rest && m.job.acc >= 1.0) {
                floats.0.push((vat + Vec3::Y * 3.0, format!("+{} riparato", m.job.acc.round() as i32), 0x9fd8ff));
                m.job.acc = 0.0;
            }
            if rest {
                let name = inf.squads[s].name.clone();
                b.say(&name, &format!("Cassetta attrezzi da rimettere in ordine: {:.0} secondi.", tr.eng_tbox_cd));
            }
            give(&jobs, &cfg, &mut inf, None, &mut floats, (s, i), h * jobs.rules.xp_repair);
        }
    }
}

/// Each of our anti-tank men ready to fire, standing: a rocket at the nearest raiders' vehicle within his weapon's
/// reach that he sees (the bazooka: `range_m`, `damage`, `interval_s` of his role, `blast_m`), launched from over his
/// cover only when its path is clear of walls (js unitstep.js `blastClear`); else he holds it and, once every
/// `at_block_say` s a squad, tells the radio why. `(map, now, said)`: the map (none: no check), the fight clock, by
/// squad the last such call. The radio's lines, (who, what).
fn at_fire(commands: &mut Commands, cfg: &GameConfig, tr: &TradeRules, inf: &mut Infantry, hl: &super::hittable::Hulls, (map, now, said, dt): (Option<&crate::world::VoxelMap>, f32, &mut Vec<f32>, f32)) -> Vec<(String, String)> {
    let mut lines = Vec::new();
    let Some((role, w)) = cfg.role.iter().enumerate().find(|(_, r)| r.id == "at") else { return lines };
    let mut back = Vec::new();
    let Infantry { squads, nav, .. } = &mut *inf;
    for (s, q) in squads.iter_mut().enumerate().filter(|(_, q)| q.side == Side::Player) {
        // lying in wait for vehicles (the anti-tank's special, design/orders.md table 3): only at one in its sector
        let sector = q.sector.filter(|_| q.only == super::infantry::FireOnly::Vehicles && q.stops.is_empty());
        for (mi, m) in q.soldiers.iter_mut().enumerate().filter(|(_, m)| m.role == role && m.alive() && m.on_field() && m.cool <= 0.0 && !m.moving()) {
            let eye = Vec3::new(m.pos.x, m.y + 1.5, m.pos.y);
            // sent alone at one vehicle (orders::Solo::Rpg, from his card): at that one only, whatever his squad holds
            let told = match m.solo {
                Some(super::orders::Solo::Rpg { veh }) => Some(veh),
                _ => None,
            };
            let sector = sector.filter(|_| m.solo.is_none());
            let Some(t) = hl
                .marks
                .iter()
                .filter(|k| k.id < super::hittable::PROP_BASE && told.is_none_or(|v| k.id == v) && k.pos.distance(m.pos) <= w.range_m && sector.is_none_or(|sec| sec.holds(k.pos)))
                .map(|k| Vec3::new(k.pos.x, k.y + k.aim, k.pos.y))
                .filter(|&at| super::combat::sees(nav, eye, at))
                .min_by(|a, b| a.distance_squared(eye).total_cmp(&b.distance_squared(eye)))
            else {
                continue;
            };
            // his tube turned on it and raised first (Soldier::take_aim)
            if !m.take_aim(t.xz(), &cfg.combat, dt) {
                continue;
            }
            let from = super::garrison::rocket_muzzle(m.pos, m.y, 1.5, t.xz());
            if let Some(map) = map
                && !super::garrison::rocket_clear(map, from, t, tr.at_clear_end)
            {
                if said.len() <= s {
                    said.resize(s + 1, f32::NEG_INFINITY);
                }
                if now - said[s] > tr.at_block_say {
                    said[s] = now;
                    let why = if m.held.is_some() { ": da qui il razzo prende il muro, non tiro. Spostateci." } else { ": niente tiro, c'è un ostacolo davanti." };
                    lines.push((q.name.clone(), format!("{}{why}", w.name)));
                }
                continue;
            }
            let flight = (t.distance(from) / tr.at_speed).max(0.1);
            // held in his hands till the drawing lets it out of his tube at his fire frame (FiredBy)
            let by = super::infantry::FiredBy { by: (s, mi), to: t, show: crate::horde::fire::Show { held: true, off: Vec3::ZERO } };
            commands.spawn((by, super::heavy::HeavyRound {
                cloud: None,
                wire: false,
                lay: None,
                pos: from,
                vel: super::heavy::lob(from, t, flight, 3.0),
                g: 3.0,
                dmg: w.damage,
                blast: tr.at_blast,
                bld_k: 1.0,
                from,
                to: t,
                life: flight + 2.0,
                ground_k: 1.0,
                column: false,
                home: None,
                turn: 0.0,
                shot: Some((super::armour::DType::Heat, tr.at_pen)),
            }));
            m.cool = w.rate_s * (1.0 - m.job.rate_b);
            if told.is_some() {
                back.push((s, mi));
            }
        }
    }
    // his rocket on the vehicle he was sent at gone: back to his squad
    for (s, mi) in back {
        super::orders::send_back(inf, (s, mi), false, &cfg.infantry, &cfg.pathing);
        lines.push((inf.squads[s].name.clone(), "Razzo partito: rientro.".into()));
    }
    lines
}

/// Each of our snipers sent at a raiders' vehicle (orders::Solo::AntiMat, design/soldati.md §5, his level 1), standing,
/// ready and his shot's wait over: once he sees it within his weapon's reach and his weapon is on it, the
/// anti-materiel shot. A vehicle with no hull face over `amat_max_mm` is slowed (its id returned, for the fleet); an
/// armoured one is not, and he says so. Either way he walks back to his squad. The radio's lines, the vehicles slowed.
fn amat_fire(cfg: &GameConfig, tr: &TradeRules, inf: &mut Infantry, hl: &super::hittable::Hulls, now: f32, dt: f32) -> (Vec<(String, String)>, Vec<u32>) {
    let (mut lines, mut hits, mut back) = (Vec::new(), Vec::new(), Vec::new());
    let Infantry { squads, nav, .. } = &mut *inf;
    for (s, q) in squads.iter_mut().enumerate().filter(|(_, q)| q.side == Side::Player) {
        for (mi, m) in q.soldiers.iter_mut().enumerate() {
            let Some(super::orders::Solo::AntiMat { veh }) = m.solo else { continue };
            if !m.alive() || !m.on_field() || m.cool > 0.0 || m.moving() || now < m.job.amat_t {
                continue;
            }
            let Some(w) = cfg.role.get(m.role) else { continue };
            let eye = Vec3::new(m.pos.x, m.y + cfg.combat.eye_m, m.pos.y);
            let Some(k) = hl.marks.iter().find(|k| k.id == veh && k.pos.distance(m.pos) <= w.range_m) else { continue };
            let at = Vec3::new(k.pos.x, k.y + k.aim, k.pos.y);
            if !super::combat::sees(nav, eye, at) || !m.take_aim(at.xz(), &cfg.combat, dt) {
                continue;
            }
            m.cool = w.rate_s * (1.0 - m.job.rate_b);
            m.job.amat_t = now + tr.amat_cd;
            let light = k.mm.iter().all(|&mm| mm <= tr.amat_max_mm);
            if light {
                hits.push(veh);
            }
            let line = if light { "Colpo antimateriale a segno: il mezzo rallenta. Rientro." } else { "Mezzo corazzato: il colpo non lo ferma. Rientro." };
            lines.push((q.name.clone(), line.to_string()));
            back.push((s, mi));
        }
    }
    for (s, mi) in back {
        super::orders::send_back(inf, (s, mi), false, &cfg.infantry, &cfg.pathing);
    }
    (lines, hits)
}

/// Each of our anti-tank men sent to mine a point (orders::Solo::Mines, design/soldati.md §5, his level 2), there and
/// standing, his field's wait over: `mines_n` of our mines round where he stands within `mines_r_m` (hidden from the
/// raiders, marked for us), then back to his squad. The radio's lines.
pub fn lay_field(cfg: &GameConfig, tr: &TradeRules, inf: &mut Infantry, ms: &mut super::minefield::Mines, now: f32) -> Vec<(String, String)> {
    let (mut lines, mut back) = (Vec::new(), Vec::new());
    for (s, q) in inf.squads.iter_mut().enumerate().filter(|(_, q)| q.side == Side::Player) {
        for (j, m) in q.soldiers.iter_mut().enumerate() {
            if !matches!(m.solo, Some(super::orders::Solo::Mines { .. })) || !m.afoot() || m.moving() || now < m.job.mines_t {
                continue;
            }
            let turn = (m.pos.x * 12.9898 + m.pos.y * 78.233).sin() * std::f32::consts::PI;
            // lay_mines keeps its ring at 0.67 of the radius it is given: the field's edge at mines_r_m
            for p in super::heavy::lay_mines(m.pos, tr.mines_n, tr.mines_r_m / 0.67, turn) {
                ms.mines.push(super::minefield::Mine::ours(p, tr.mines_dmg, tr.mines_pen));
            }
            m.job.mines_t = now + tr.mines_cd;
            lines.push((q.name.clone(), format!("Campo minato pronto: {} mine nel raggio di {:.0} m. Rientro.", tr.mines_n, tr.mines_r_m)));
            back.push((s, j));
        }
    }
    for (s, j) in back {
        super::orders::send_back(inf, (s, j), false, &cfg.infantry, &cfg.pathing);
    }
    lines
}

/// A .50 round struck the cover of a man at `at`, fired from `from` (design/soldati.md §5, the sniper's level 2): the
/// cell beside him that covers him on that side loses a layer of its built voxels, a voxel high, at its top or, on a
/// tall cover, `chip_m` over his feet; natural ground stays. Whether a voxel went; the caller commits the map.
pub fn chip_cover(map: &mut crate::world::VoxelMap, nav: &super::pathing::NavGrid, pc: &super::pathing::PathCfg, at: Vec2, from: Vec2, chip_m: f32) -> bool {
    let Some(c) = nav.cell_at(at) else { return false };
    let Some(q) = nav.cover_cell(c, Some(from - at), pc) else { return false };
    let vm = map.voxel_m;
    let feet = nav.top[nav.idx_of(c)];
    let y = (nav.top[nav.idx_of(q)].min(feet + chip_m) / vm).round() as i32 - 1;
    let (lo, hi) = ((nav.centre(q) - Vec2::splat(nav.cell_m * 0.5)) / vm, (nav.centre(q) + Vec2::splat(nav.cell_m * 0.5)) / vm);
    let mut n = 0;
    for z in lo.y.round() as i32..hi.y.round() as i32 {
        for x in lo.x.round() as i32..hi.x.round() as i32 {
            let m = map.world.get(x, y, z).0;
            if m != 0 && map.world.is_built(m) && map.world.set(x, y, z, 0, 0).is_ok() {
                n += 1;
            }
        }
    }
    n > 0
}

/// Sandbags in front of a man at `at` toward bearing `a` (`placeBags`): a row of three 1 m cells 1.4 m ahead (an
/// engineer's), or a crescent of five on ±`arc` degrees `r` ahead (a machine gunner's nest), committed with `skip`
/// boxes. A cell off the map, on
/// his own feet, more than 1 m off his ground, already bagged or with a man on it is left. How many went down.
#[allow(clippy::too_many_arguments)]
pub fn place_bags(map: &mut crate::world::VoxelMap, bag: u8, at: Vec2, a: f32, crescent: Option<(f32, f32)>, men: &[Vec2], skip: usize) -> usize {
    let g0 = map.height_at(at.x, at.y);
    let mut cells: Vec<IVec2> = Vec::new();
    if let Some((arc, r)) = crescent {
        let arc = arc.to_radians();
        for k in -2..=2 {
            let b = a + arc * k as f32 / 2.0;
            cells.push(IVec2::new((at.x + b.sin() * r).floor() as i32, (at.y + b.cos() * r).floor() as i32));
        }
    } else {
        let (fx, fz) = (a.sin(), a.cos());
        for s in [-1.0f32, 0.0, 1.0] {
            cells.push(IVec2::new((at.x + fx * 1.4 + fz * s).floor() as i32, (at.y + fz * 1.4 - fx * s).floor() as i32));
        }
    }
    let vm = map.voxel_m;
    let k = (1.0 / vm).round().max(1.0) as i32;
    let side = map.side_m();
    let own = IVec2::new(at.x.floor() as i32, at.y.floor() as i32);
    let mut done: Vec<IVec2> = Vec::new();
    let mut n = 0;
    for c in cells {
        if done.contains(&c) || c == own || c.x < 0 || c.y < 0 || c.x as f32 >= side || c.y as f32 >= side {
            continue;
        }
        done.push(c);
        let g = map.height_at(c.x as f32 + 0.5, c.y as f32 + 0.5);
        let gy = (g / vm).round() as i32;
        let under = map.world.get(c.x * k + k / 2, gy - 1, c.y * k + k / 2).0;
        if (g - g0).abs() > 1.0 || under == bag || men.iter().any(|p| p.floor().as_ivec2() == c) {
            continue;
        }
        for y in gy..gy + k {
            for z in c.y * k..(c.y + 1) * k {
                for x in c.x * k..(c.x + 1) * k {
                    let _ = map.world.set(x, y, z, bag, 0);
                }
            }
        }
        n += 1;
    }
    if n > 0 {
        map.world.commit(skip);
    }
    n
}

/// The engineers and machine gunners dig in, the engineers throw their grenades: (who, where, a nest) for each work
/// put up.
fn dig_in(commands: &mut Commands, cfg: &GameConfig, tr: &TradeRules, inf: &mut Infantry, map: &mut crate::world::VoxelMap, now: f32) -> Vec<((usize, usize), Vec3, bool)> {
    let Some(bag) = map.materials.id_of("BAG") else { return Vec::new() };
    let men: Vec<Vec2> = inf.squads.iter().flat_map(|q| q.soldiers.iter()).filter(|m| m.alive()).map(|m| m.pos).collect();
    let raiders: Vec<(Vec2, Vec3, bool)> = inf
        .squads
        .iter()
        .filter(|q| q.side == Side::Raider)
        .flat_map(|q| q.soldiers.iter())
        .filter(|m| m.alive() && m.on_field())
        .map(|m| (m.pos, Vec3::new(m.pos.x, m.y + 1.2, m.pos.y), m.held.is_some()))
        .collect();
    let mut out = Vec::new();
    let Infantry { squads, nav, .. } = inf;
    for (s, q) in squads.iter_mut().enumerate().filter(|(_, q)| q.side == Side::Player) {
        let holding = !q.soldiers.iter().any(|o| o.alive() && o.moving());
        let eng_in = q.soldiers.iter().any(|o| o.alive() && cfg.role.get(o.role).is_some_and(|r| r.id == "eng"));
        let build_k = if eng_in { tr.eng_nest_k.max(0.1) } else { 1.0 };
        for (i, m) in q.soldiers.iter_mut().enumerate() {
            let kind = cfg.role.get(m.role).map_or("", |r| r.id.as_str());
            if !m.alive() || !m.on_field() || m.held.is_some() || !(kind == "eng" || kind == "mg") {
                continue;
            }
            let eye = Vec3::new(m.pos.x, m.y + 1.5, m.pos.y);
            let reach = cfg.role.get(m.role).map_or(25.0, |r| r.range_m) + 6.0;
            // the threat he faces: the nearest raider in reach he sees
            let threat = raiders
                .iter()
                .filter(|(p, ..)| p.distance(m.pos) <= reach)
                .filter(|(_, at, _)| super::combat::sees(nav, eye, *at))
                .min_by(|a, b| a.0.distance_squared(m.pos).total_cmp(&b.0.distance_squared(m.pos)))
                .map(|r| r.0);
            if kind == "eng" {
                // a grenade at the nearest raider within its reach he sees or who holds a building (`engGrenade`)
                if now - m.job.nade_t >= tr.grenade_cd
                    && let Some((p, at, _)) = raiders
                        .iter()
                        .filter(|(p, ..)| (9.0..tr.grenade_range * tr.grenade_range).contains(&p.distance_squared(m.pos)))
                        .filter(|(_, at, held)| *held || super::combat::sees(nav, eye, *at))
                        .min_by(|a, b| a.0.distance_squared(m.pos).total_cmp(&b.0.distance_squared(m.pos)))
                {
                    m.job.nade_t = now;
                    let d = p.distance(m.pos);
                    let from = Vec3::new(m.pos.x, m.y + 1.7, m.pos.y);
                    let to = Vec3::new(p.x, at.y - 0.6, p.y);
                    let flight = 0.6 + d / 16.0;
                    commands.spawn(super::heavy::HeavyRound {
                        cloud: None,
                        wire: false,
                        lay: None,
                        pos: from,
                        vel: super::heavy::lob(from, to, flight, 14.0),
                        g: 14.0,
                        dmg: tr.grenade_damage,
                        blast: tr.grenade_blast,
                        bld_k: 0.3,
                        from,
                        to,
                        life: flight + 2.0,
                        ground_k: 0.5,
                        column: false,
                        home: None,
                        turn: 0.0,
                        shot: None,
                    });
                }
                // standing, without solid cover, a threat in front and the squad holding: a row of sandbags
                if !m.moving() && m.cover < 2 && holding && now - m.job.build_t >= tr.eng_build_time * build_k
                    && let Some(t) = threat
                {
                    m.job.build_t = now;
                    let a = (t.x - m.pos.x).atan2(t.y - m.pos.y);
                    if place_bags(map, bag, m.pos, a, None, &men, cfg.world.skip_boxes_per_commit) > 0 {
                        out.push(((s, i), Vec3::new(m.pos.x, m.y + 2.2, m.pos.y), false));
                    }
                }
            } else {
                // the machine gunner's nest: still for nest_time, facing a threat (`mgNest`)
                if m.moving() {
                    (m.job.nest, m.job.still_t) = (false, Some(now));
                    continue;
                }
                if m.job.nest {
                    continue;
                }
                let still = *m.job.still_t.get_or_insert(now);
                if let Some(t) = threat.filter(|_| now - still >= tr.nest_time * build_k) {
                    m.job.nest = true;
                    let a = (t.x - m.pos.x).atan2(t.y - m.pos.y);
                    place_bags(map, bag, m.pos, a, Some((tr.nest_arc, tr.nest_radius)), &men, cfg.world.skip_boxes_per_commit);
                    out.push(((s, i), Vec3::new(m.pos.x, m.y + 2.2, m.pos.y), true));
                }
            }
        }
    }
    out
}

/// How far past the engineer's reach the command tank's hull stands from its middle, metres (js `v.rad`).
const TANK_REACH_M: f32 = 3.0;

/// Our soldiers' Jobs and experience in the field.
pub struct JobsPlugin;

impl Plugin for JobsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Jobs>().init_resource::<JobFloats>().init_resource::<JobPick>().add_systems(FixedUpdate, jobs_step.after(PlaySet::Combat).before(PlaySet::Shells).run_if(crate::core::battle_runs));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A step long enough for the anti-tank man to turn his tube on any target and raise it (`aim_max_s`): these tests
    /// are about where the rocket goes, not about the aim.
    const AIMED_S: f32 = 1.0;

    /// The numbers of data/base at the JS's commit, written out.
    fn rules() -> JobRules {
        let mut tree = BTreeMap::new();
        let mut j = |u: &str, s: u8, n: &[&str]| {
            tree.insert(u.to_owned(), (s, n.iter().map(|x| (*x).to_owned()).collect()));
        };
        j("recruit", 0, &["rifle", "scout", "medic", "eng"]);
        j("rifle", 1, &["mg"]);
        j("scout", 1, &["sniper"]);
        j("medic", 1, &[]);
        j("eng", 1, &["at"]);
        for k in ["mg", "sniper", "at"] {
            j(k, 2, &[]);
        }
        JobRules { tree, rank_xp: [15.0, 40.0, 80.0], spec_level: 2, xp_kill: 10.0, xp_hit: 1.0, xp_ref_hp: 26.0, xp_falloff: 0.25, xp_keep: true, rank_hp: 0.1, ..Default::default() }
    }

    /// [`rules`] with the rifleman's powers: the storm at level 1, the flashbang at 2.
    fn rules_with_powers() -> JobRules {
        let mut r = rules();
        for (id, lvl) in [("storm", 1), ("flash", 2)] {
            r.powers.insert(id.into(), PowerDef { job: "rifle".into(), level: lvl, order: String::new(), coming: false });
        }
        r
    }

    /// P3 (design/soldati.md §5): a Recruit's level-0 power is to learn fast, `xp_recruit_k` times the XP; a Job's man,
    /// or a Recruit whose levels shut it, learns at the plain pace.
    #[test]
    fn a_recruit_learns_half_again_as_fast_and_a_jobs_man_at_the_plain_pace() {
        // Arrange
        let mut r = rules();
        r.xp_recruit_k = 1.5;
        r.powers.insert("learn_fast".into(), PowerDef { job: "recruit".into(), level: 0, order: String::new(), coming: false });
        let open = |kind: &str, rank: u32| JobState { rank, open: r.open_mask(kind, rank), gated: true, ..Default::default() };
        let (mut recruit, mut rifle, mut shut) = (open("recruit", 0), open("rifle", 1), JobState { gated: true, ..Default::default() });
        // Act
        let rose = r.give_xp("recruit", &mut recruit, 10.0);
        r.give_xp("rifle", &mut rifle, 10.0);
        r.give_xp("recruit", &mut shut, 10.0);
        // Assert: 10 XP are 15 to the Recruit, his level 1 at once
        assert_eq!((recruit.xp, rose), (15.0, Some(1)));
        assert_eq!(rifle.xp, 10.0);
        assert_eq!(shut.xp, 10.0, "with the power shut he learns at the plain pace");
    }

    /// P4 (design/soldati.md §5): the engineer's toolbox repairs `eng_tbox_hp`, then waits `eng_tbox_cd` seconds to be
    /// put in order; a rule of 0 hp never makes it wait.
    #[test]
    fn an_engineers_toolbox_repairs_its_share_then_waits_to_be_put_in_order() {
        // Arrange: the shipped numbers
        let (content, _) = crate::content::data::load(std::path::Path::new("data")).expect("the base data load");
        let tr = TradeRules::from_content(&content);
        assert!(tr.eng_tbox_hp > 0.0 && tr.eng_tbox_cd > 0.0 && tr.eng_still > 0.0, "{tr:?}");
        let mut st = JobState::default();
        // Act: he repairs a share short of the toolbox's, then the rest of it at fight second 100
        let early = st.toolbox_used(&tr, tr.eng_tbox_hp - 1.0, 90.0);
        let ready_before = st.toolbox_ready(100.0);
        let full = st.toolbox_used(&tr, 1.0, 100.0);
        // Assert: ready until its share is done; then it waits its seconds, and starts again from nothing
        assert!(!early && ready_before && full);
        assert!(!st.toolbox_ready(100.0 + tr.eng_tbox_cd - 0.1));
        assert!(st.toolbox_ready(100.0 + tr.eng_tbox_cd));
        assert_eq!(st.tbox_hp, 0.0);
        let free = TradeRules { eng_tbox_hp: 0.0, ..tr.clone() };
        let mut st2 = JobState::default();
        assert!(!st2.toolbox_used(&free, 1000.0, 5.0) && st2.toolbox_ready(5.0), "no share: it never waits");
    }

    #[test]
    fn a_recruit_rises_once_then_picks_a_job_that_starts_at_its_level_1() {
        let r = rules();
        let (mut kind, mut st) = ("recruit".to_owned(), JobState::default());
        assert!(r.options(&kind, st.rank).is_empty());
        assert_eq!(r.give_xp(&kind, &mut st, 20.0), Some(1));
        assert_eq!(r.give_xp(&kind, &mut st, 100.0), None, "a Recruit stops at level 1");
        assert_eq!(r.options(&kind, st.rank).len(), 4);
        assert!(!r.set_job(&mut kind, &mut st, "mg", 0), "not on his tree");
        assert!(r.set_job(&mut kind, &mut st, "medic", 0));
        // 120 XP, 15 of them the threshold: 105 carried over level 1's 15, past 80: Élite at once
        assert_eq!((kind.as_str(), st.rank), ("medic", 3));
        assert!(r.options(&kind, st.rank).is_empty(), "the medic has no further Job (the radio operator is gone)");
    }

    #[test]
    fn the_powers_open_at_their_jobs_levels_as_the_director_set_them() {
        // Arrange: the shipped data (design/soldati.md §5, the director 2026-12-21)
        let (content, _) = crate::content::data::load(std::path::Path::new("data")).expect("the base data load");
        let r = JobRules::from_content(&content);
        let open = |kind: &str, rank: u32| Power::ALL.into_iter().filter(|p| r.open_mask(kind, rank) & p.bit() != 0).collect::<Vec<_>>();
        // Act / Assert: every power of the code has its Job and level in the data
        assert!(Power::ALL.iter().all(|p| r.powers.contains_key(p.id())), "a power without data");
        // level 1, from the start: the first power of each Job, the advanced ones' too
        assert_eq!(open("rifle", 1), [Power::Storm]);
        assert_eq!(open("scout", 1), [Power::Recon]);
        assert_eq!(open("eng", 1), [Power::Satchel]);
        assert_eq!(open("medic", 1), [Power::Heal]);
        assert_eq!(open("mg", 1), [Power::Suppress]);
        assert_eq!(open("sniper", 1), [Power::AntiMat]);
        assert_eq!(open("at", 1), [Power::Rpg]);
        // level 2 and 3
        assert_eq!(open("rifle", 2), [Power::Storm, Power::Flash]);
        assert_eq!(open("scout", 2), [Power::Recon, Power::Binoculars]);
        assert_eq!(open("scout", 3), [Power::Recon, Power::Binoculars, Power::Thermal]);
        assert_eq!(open("eng", 2), [Power::Satchel, Power::Toolbox]);
        assert_eq!(open("mg", 2), [Power::Suppress, Power::AntiInf]);
        assert_eq!(open("sniper", 2), [Power::AntiMat, Power::Fifty]);
        assert_eq!(open("at", 2), [Power::Rpg, Power::Mines]);
        assert_eq!(open("mg", 3), open("mg", 2), "level 3 of the advanced Jobs gives numbers only");
        assert_eq!(open("recruit", 0), [Power::LearnFast]);
        // the menu's flashbang storm is the rifleman's level 2
        assert_eq!(r.order_power("storm_flash").map(|d| (d.job.as_str(), d.level)), Some(("rifle", 2)));
    }

    #[test]
    fn a_soldier_has_only_his_open_powers_once_they_are_set_and_every_one_before() {
        let r = rules_with_powers();
        let mut st = JobState { rank: 1, ..Default::default() };
        assert!(st.has(Power::Flash), "before the first fight step: as before the levels");
        (st.open, st.gated) = (r.open_mask("rifle", st.rank), true);
        assert!(st.has(Power::Storm) && !st.has(Power::Flash));
        st.rank = 2;
        (st.open, st.gated) = (r.open_mask("rifle", st.rank), true);
        assert!(st.has(Power::Flash));
    }

    #[test]
    fn a_new_job_starts_at_level_1_and_a_jobs_man_at_level_0_is_raised_to_it() {
        // Arrange: the director, 2026-12-21: «il livello 0 è solo della Recluta»
        let r = rules();
        let (mut kind, mut st) = ("rifle".to_owned(), JobState { rank: 2, xp: 40.0, ..Default::default() });
        // Act: a rifleman exactly at the threshold that opened the choice takes the machine gun
        assert!(r.set_job(&mut kind, &mut st, "mg", 0));
        // Assert: level 1 of the new Job, its threshold's XP
        assert_eq!((kind.as_str(), st.rank, st.xp), ("mg", 1, 15.0));
        // a Recruit stays at 0; a rifleman put on the field at 0 is raised once
        let mut rec = JobState::default();
        assert!(!r.lift("recruit", &mut rec) && rec.rank == 0);
        let mut rif = JobState { xp: 3.0, ..Default::default() };
        assert!(r.lift("rifle", &mut rif));
        assert_eq!((rif.rank, rif.xp), (1, 15.0));
        assert!(!r.lift("rifle", &mut rif), "once");
    }

    #[test]
    fn a_recruit_is_offered_the_rifleman_and_one_job_drawn_half_scout_a_quarter_engineer_a_quarter_medic() {
        // Arrange: the director, 2026-12-21, design/soldati.md §5
        let mut r = rules();
        r.draws.insert("recruit".into(), (vec!["rifle".into()], vec![("scout".into(), 0.5), ("eng".into(), 0.25), ("medic".into(), 0.25)]));
        let st = JobState { rank: 1, xp: 20.0, ..Default::default() };
        // Act: four thousand recruits, each with his own seed
        let offers: Vec<Vec<String>> = (0..4000u64).map(|s| r.offer("recruit", &st, s.wrapping_mul(0x2545_F491_4F6C_DD1D))).collect();
        // Assert: always the rifleman and one more; the odds as asked; the same seed, the same offer
        assert!(offers.iter().all(|o| o.len() == 2 && o[0] == "rifle" && o[1] != "rifle"));
        let share = |k: &str| offers.iter().filter(|o| o[1] == k).count() as f32 / offers.len() as f32;
        assert!((share("scout") - 0.5).abs() < 0.04 && (share("eng") - 0.25).abs() < 0.04 && (share("medic") - 0.25).abs() < 0.04, "{} {} {}", share("scout"), share("eng"), share("medic"));
        assert_eq!(r.offer("recruit", &st, 77), r.offer("recruit", &st, 77));
        let mut kind = "recruit".to_owned();
        let drawn = r.offer("recruit", &st, 77)[1].clone();
        let other = ["scout", "eng", "medic"].into_iter().find(|k| *k != drawn).unwrap();
        assert!(!r.set_job(&mut kind.clone(), &mut st.clone(), other, 77), "a Job not drawn for him is not his to take");
        assert!(r.set_job(&mut kind, &mut st.clone(), &drawn, 77));
        // not yet at level 1: nothing
        assert!(r.offer("recruit", &JobState::default(), 77).is_empty());
    }

    #[test]
    fn a_soldier_offered_a_new_job_may_stay_in_his_own_and_is_offered_nothing_more() {
        let r = rules();
        let mut st = JobState { rank: r.spec_level, xp: r.rank_xp[1] + 1.0, ..Default::default() };
        assert!(r.progress("rifle", "Fuciliere", &st).unwrap().1, "a rifleman at the level is offered a new Job");
        assert!(r.may_stay("rifle", &st));
        assert!(r.stay_in_job("rifle", &mut st));
        assert!(st.stay && st.rank == r.spec_level, "he keeps his Job and his level");
        assert!(r.offer("rifle", &st, 0).is_empty() && !r.progress("rifle", "Fuciliere", &st).unwrap().1, "the offer is gone");
        // he still rises in his own Job
        assert_eq!(r.give_xp("rifle", &mut st, r.rank_xp[2]), Some(3));
        // a Recruit always takes a Job, a medic is offered none
        let rec = JobState { rank: 1, xp: 30.0, ..Default::default() };
        assert!(!r.may_stay("recruit", &rec));
        let mut med = JobState { rank: 3, ..Default::default() };
        assert!(!r.stay_in_job("medic", &mut med) && !med.stay);
    }

    #[test]
    fn a_kill_is_worth_the_enemys_strength_and_less_to_a_soldier_far_above_it() {
        let r = rules();
        // a raider (26 hp) to a recruit: all of it
        assert!((r.kill_xp("recruit", 0, 26.0, false) - 10.0).abs() < 1e-4);
        // a vehicle of 400 hp: about 5.5 times as much
        assert!(r.kill_xp("rifle", 0, 400.0, true) > 50.0);
        // an elite sniper (ladder 9) over a raider (ladder 3): nothing
        assert_eq!(r.foe_level(26.0, false), 3);
        assert_eq!(r.kill_xp("sniper", 3, 26.0, false), 0.0);
        assert!((r.xp_factor("rifle", 2, 26.0, false) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn the_cards_line_says_where_he_stands() {
        let r = rules();
        let st = JobState { rank: 1, xp: 22.0, ..Default::default() };
        let (f, ready, line) = r.progress("rifle", "Fuciliere", &st).unwrap();
        assert_eq!(line, "Fuciliere Esperto · XP 22/40 → Veterano");
        assert!(!ready && (f - 0.28).abs() < 1e-4);
        let st = JobState { rank: 1, xp: 30.0, ..Default::default() };
        assert!(r.progress("recruit", "Recluta", &st).unwrap().2.ends_with("pronto per un incarico"));
        assert!(r.progress("tank", "Carro", &st).is_none());
        assert!((r.rank_k("rifle", 2, r.rank_hp) - 1.2).abs() < 1e-6 && r.rank_k("recruit", 1, r.rank_hp) == 1.0);
    }

    #[test]
    fn a_radio_operator_touching_the_tanks_ring_links_the_next_one() {
        let ops = [Vec2::new(40.0, 0.0), Vec2::new(70.0, 0.0), Vec2::new(200.0, 0.0)];
        let l = relays(&ops, Vec2::ZERO, 28.0, 18.0);
        assert_eq!(l, vec![Vec2::new(40.0, 0.0), Vec2::new(70.0, 0.0)]);
        assert!(heard_at(false, Vec2::new(85.0, 0.0), Vec2::ZERO, 28.0, &l, 18.0));
        assert!(!heard_at(false, Vec2::new(150.0, 0.0), Vec2::ZERO, 28.0, &l, 18.0));
        assert!(heard_at(true, Vec2::new(150.0, 0.0), Vec2::ZERO, 28.0, &l, 18.0));
    }

    #[test]
    fn a_medic_near_saves_a_falling_man_twice_at_most_and_pays_from_his_bag() {
        use crate::systems::infantry::{Soldier, Squad};
        let man = |role: usize, x: f32| Soldier::new(role, Vec2::new(x, 0.0), 0.0, 0.0, 30.0);
        let mut inf = Infantry { squads: Vec::new(), nav: crate::systems::pathing::NavGrid::flat(8, 1.0), selected: None, links: Default::default() };
        inf.squads.push(Squad::new(Side::Player, vec![man(0, 0.0), man(1, 4.0), man(0, 40.0)]));
        let r = MedicRule { role: 1, radius: 10.0, chance: 0.5, cost: 25.0, power: 100.0 };
        inf.squads[0].soldiers[0].hp = -3.0;
        assert_eq!(medic_save(&mut inf, (0, 0), &r, 0.7), None, "the dice said no");
        assert_eq!(medic_save(&mut inf, (0, 0), &r, 0.2), Some((0, 1)));
        assert!((inf.squads[0].soldiers[0].hp - 9.0).abs() < 1e-4);
        assert_eq!(inf.squads[0].soldiers[1].job.med, Some(75.0));
        assert_eq!(medic_save(&mut inf, (0, 2), &r, 0.1), None, "too far from the medic");
        inf.squads[0].soldiers[0].job.saved = 2;
        assert_eq!(medic_save(&mut inf, (0, 0), &r, 0.1), None, "twice a sector");
    }

    #[test]
    fn a_squad_out_of_the_tanks_ring_hears_through_a_linked_radio_operator() {
        use crate::systems::infantry::{InfantryCfg, Soldier, Squad};
        let cfg: InfantryCfg = crate::config::GameConfig::load(std::path::Path::new("config/game.toml")).unwrap().infantry;
        let far = Vec2::new(cfg.radio_range_m + 30.0, 0.0);
        let mut inf = Infantry { squads: vec![Squad::new(Side::Player, vec![Soldier::new(0, far, 0.0, 0.0, 30.0)])], nav: crate::systems::pathing::NavGrid::flat(8, 1.0), selected: None, links: Default::default() };
        assert!(!inf.in_radio(0, Vec2::ZERO, &cfg));
        inf.links.relays = vec![far - Vec2::X * 10.0];
        inf.links.op_range = 18.0;
        assert!(inf.in_radio(0, Vec2::ZERO, &cfg));
        inf.links.relays.clear();
        inf.links.anywhere = vec![0];
        assert!(inf.in_radio(0, Vec2::ZERO, &cfg), "a scout hears anywhere");
    }

    #[test]
    fn an_anti_tank_man_fires_a_rocket_at_a_raiders_vehicle_in_reach_and_waits() {
        use crate::systems::{
            heavy::HeavyRound,
            hittable::{Hulls, Mark},
            infantry::{Soldier, Squad},
        };
        use bevy::ecs::system::RunSystemOnce;
        let cfg = crate::config::GameConfig::load(std::path::Path::new("config/game.toml")).unwrap();
        let at = cfg.role.iter().position(|r| r.id == "at").unwrap();
        let tr = TradeRules { at_blast: 1.2, at_speed: 26.0, at_pen: 160.0, ..Default::default() };
        let inf = Infantry { squads: vec![Squad::new(Side::Player, vec![Soldier::new(at, Vec2::new(10.0, 10.0), 0.0, 0.0, 30.0)])], nav: crate::systems::pathing::NavGrid::flat(80, 1.0), selected: None, links: Default::default() };
        let mark = |id: u32, x: f32| Mark { id, pos: Vec2::new(x, 10.0), y: 0.0, rad: 1.5, top: 2.0, aim: 1.0, moving: false, mm: [0.0; 3], yaw: 0.0 };
        let mut hl = Hulls::default();
        hl.marks = vec![mark(super::super::hittable::PROP_BASE + 1, 15.0), mark(3, 30.0), mark(4, 70.0)];
        let mut w = World::new();
        w.insert_resource(inf);
        w.insert_resource(hl);
        let f = move |mut c: Commands, mut inf: ResMut<Infantry>, hl: Res<Hulls>| {
            at_fire(&mut c, &cfg, &tr, &mut inf, &hl, (None, 0.0, &mut Vec::new(), AIMED_S));
        };
        w.run_system_once(f.clone()).unwrap();
        let rounds: Vec<HeavyRound> = w.query::<&HeavyRound>().iter(&w).cloned().collect();
        assert_eq!(rounds.len(), 1, "one rocket, at the vehicle within reach, not the barrel");
        assert!((rounds[0].to.x - 30.0).abs() < 1e-3);
        // a shaped charge: HEAT at its penetration, not a burst the plates shrug off (design/bilanciamento.md, step 4)
        assert_eq!(rounds[0].shot, Some((crate::systems::armour::DType::Heat, 160.0)), "a HEAT rocket");
        assert!(w.resource::<Infantry>().squads[0].soldiers[0].cool > 5.0, "then he reloads");
        w.run_system_once(f).unwrap();
        assert_eq!(w.query::<&HeavyRound>().iter(&w).count(), 1, "not again while he reloads");
    }

    #[test]
    fn an_anti_tank_ambush_fires_only_at_a_vehicle_in_its_sector() {
        use crate::systems::{
            heavy::HeavyRound,
            hittable::{Hulls, Mark},
            infantry::{FireOnly, Soldier, Squad},
            orders::Sector,
        };
        use bevy::ecs::system::RunSystemOnce;
        // Arrange: lying in wait for vehicles, his sector 60 degrees toward +z; a vehicle behind him, nearer
        let cfg = crate::config::GameConfig::load(std::path::Path::new("config/game.toml")).unwrap();
        let at = cfg.role.iter().position(|r| r.id == "at").unwrap();
        let tr = TradeRules { at_blast: 1.2, at_speed: 26.0, ..Default::default() };
        let mut q = Squad::new(Side::Player, vec![Soldier::new(at, Vec2::new(40.0, 40.0), 0.0, 0.0, 30.0)]);
        q.only = FireOnly::Vehicles;
        q.sector = Some(Sector { at: Vec2::new(40.0, 40.0), face: 0.0, arc: 60f32.to_radians(), depth: 60.0 });
        let inf = Infantry { squads: vec![q], nav: crate::systems::pathing::NavGrid::flat(80, 1.0), selected: None, links: Default::default() };
        let mark = |id: u32, z: f32| Mark { id, pos: Vec2::new(40.0, z), y: 0.0, rad: 1.5, top: 2.0, aim: 1.0, moving: false, mm: [0.0; 3], yaw: 0.0 };
        let mut hl = Hulls::default();
        hl.marks = vec![mark(3, 25.0)];
        let mut w = World::new();
        w.insert_resource(inf);
        w.insert_resource(hl);
        let f = move |mut c: Commands, mut inf: ResMut<Infantry>, hl: Res<Hulls>| {
            at_fire(&mut c, &cfg, &tr, &mut inf, &hl, (None, 0.0, &mut Vec::new(), AIMED_S));
        };
        // Act / Assert: behind him, he lets it go
        w.run_system_once(f.clone()).unwrap();
        assert_eq!(w.query::<&HeavyRound>().iter(&w).count(), 0, "a rocket at a vehicle out of the sector");
        // a second one comes into the sector
        w.resource_mut::<Hulls>().marks.push(mark(4, 65.0));
        w.run_system_once(f).unwrap();
        let rounds: Vec<HeavyRound> = w.query::<&HeavyRound>().iter(&w).cloned().collect();
        assert_eq!(rounds.len(), 1);
        assert!((rounds[0].to.z - 65.0).abs() < 1e-3, "at the one in the sector");
    }

    #[test]
    fn a_wall_in_the_rockets_way_holds_it_and_the_squad_says_so_once_in_a_while() {
        use super::super::hittable::{Hulls, Mark};
        use crate::systems::{
            heavy::HeavyRound,
            infantry::{Soldier, Squad},
        };
        use bevy::ecs::system::RunSystemOnce;
        let cfg = crate::config::GameConfig::load(std::path::Path::new("config/game.toml")).unwrap();
        let mut map = crate::world::generate_map(&cfg, 1955).unwrap();
        let bag = map.materials.id_of("BAG").unwrap();
        let side = map.side_m();
        let flat = |map: &crate::world::VoxelMap, p: Vec2| {
            let g = map.height_at(p.x, p.y);
            (-2..=14).all(|dx| (-2..=2).all(|dz| (map.height_at(p.x + dx as f32, p.y + dz as f32) - g).abs() < 0.5))
        };
        let at = (8..side as i32 - 20)
            .flat_map(|z| (8..side as i32 - 20).map(move |x| Vec2::new(x as f32 + 0.5, z as f32 + 0.5)))
            .find(|&p| flat(&map, p))
            .expect("a flat strip");
        let g = map.height_at(at.x, at.y);
        let ai = cfg.role.iter().position(|r| r.id == "at").unwrap();
        let tr = TradeRules { at_blast: 1.2, at_speed: 26.0, at_block_say: 15.0, at_clear_end: 2.0, ..Default::default() };
        let mut hl = Hulls::default();
        hl.marks = vec![Mark { id: 3, pos: at + Vec2::new(12.0, 0.0), y: g, rad: 1.5, top: 2.0, aim: 1.0, moving: false, mm: [0.0; 3], yaw: 0.0 }];
        // a wall 3 m high across the line, 5 m ahead
        let vm = map.voxel_m;
        let (x0, gy) = (((at.x + 5.0) / vm) as i32, (g / vm).round() as i32);
        for z in ((at.y - 3.0) / vm) as i32..((at.y + 3.0) / vm) as i32 {
            for y in gy..gy + (3.0 / vm) as i32 {
                for x in x0..x0 + 2 {
                    let _ = map.world.set(x, y, z, bag, 0);
                }
            }
        }
        map.world.commit(1);
        let inf = Infantry { squads: vec![Squad::new(Side::Player, vec![Soldier::new(ai, at, g, 0.0, 30.0)])], nav: crate::systems::pathing::NavGrid::flat(400, 1.0), selected: None, links: Default::default() };
        let mut w = World::new();
        w.insert_resource(inf);
        w.insert_resource(hl);
        w.insert_resource(map);
        let shoot = move |now: f32, said: Vec<f32>| {
            let (cfg, tr) = (cfg.clone(), tr.clone());
            move |mut c: Commands, mut inf: ResMut<Infantry>, hl: Res<Hulls>, map: Res<crate::world::VoxelMap>| {
                let mut said = said.clone();
                (at_fire(&mut c, &cfg, &tr, &mut inf, &hl, (Some(&map), now, &mut said, AIMED_S)), said)
            }
        };
        let (lines, said) = w.run_system_once(shoot(1.0, Vec::new())).unwrap();
        assert_eq!(w.query::<&HeavyRound>().iter(&w).count(), 0, "no rocket into the wall");
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].1.contains("ostacolo"), "{lines:?}");
        let (again, _) = w.run_system_once(shoot(5.0, said)).unwrap();
        assert!(again.is_empty(), "not again before rocket_block_say");
    }

    #[test]
    fn the_rules_read_from_data_match_the_js() {
        let (c, _) = crate::content::data::load(std::path::Path::new("data")).unwrap();
        let r = JobRules::from_content(&c);
        // the JS had 15 / 40 / 80; the bench's run moved them so Elite comes at mid-run (D-5, design/bilanciamento.md)
        assert_eq!(r.rank_xp, [25.0, 55.0, 110.0]);
        assert_eq!(r.options("recruit", 1).len(), 4);
        assert_eq!(r.stage("at"), Some(2));
        assert!(r.xp_keep && r.spec_level == 2);
    }

    #[test]
    fn an_engineer_lays_a_row_of_sandbags_ahead_once_and_never_on_his_own_feet() {
        let cfg = crate::config::GameConfig::load(std::path::Path::new("config/game.toml")).unwrap();
        let mut map = crate::world::generate_map(&cfg, 1955).unwrap();
        let bag = map.materials.id_of("BAG").expect("sandbags are a material");
        // a flat spot: where the ground 3 m around lies within 0.5 m
        let side = map.side_m();
        let at = (8..side as i32 - 8)
            .flat_map(|z| (8..side as i32 - 8).map(move |x| Vec2::new(x as f32 + 0.5, z as f32 + 0.5)))
            .find(|p| {
                let g = map.height_at(p.x, p.y);
                (-3..=3).all(|dz| (-3..=3).all(|dx| (map.height_at(p.x + dx as f32, p.y + dz as f32) - g).abs() < 0.5))
            })
            .expect("a flat spot");
        let g0 = map.height_at(at.x + 0.0, at.y + 1.4);
        assert_eq!(place_bags(&mut map, bag, at, 0.0, None, &[at], 1), 3);
        assert!(map.height_at(at.x, at.y + 1.4) >= g0 + 0.9, "a metre of bags stands ahead");
        assert!((map.height_at(at.x, at.y) - map.height_at(at.x - 3.0, at.y)).abs() < 0.5, "his own cell is left");
        assert_eq!(place_bags(&mut map, bag, at, 0.0, None, &[at], 1), 0, "a row already there is not doubled");
        // a nest: five on the crescent, a man standing on one of its cells keeps it free
        let at2 = at + Vec2::new(0.0, -4.0);
        let man = at2 + Vec2::new(0.0, -2.0);
        assert_eq!(place_bags(&mut map, bag, at2, std::f32::consts::PI, Some((75.0, 2.0)), &[man], 1), 4);
    }

    /// «Un uomo solo» (design/soldati.md §5): the anti-tank sent from his card at one vehicle fires at that one, not
    /// the nearer, then walks back to his squad; his mate fires no rocket.
    #[test]
    fn an_anti_tank_sent_at_a_vehicle_fires_at_that_one_not_the_nearest_then_goes_back() {
        use crate::systems::{
            heavy::HeavyRound,
            hittable::{Hulls, Mark},
            infantry::{Soldier, Squad},
            orders::Solo,
        };
        use bevy::ecs::system::RunSystemOnce;
        // Arrange: two vehicles in his reach, the one he was sent at the farther
        let cfg = crate::config::GameConfig::load(std::path::Path::new("config/game.toml")).unwrap();
        let (at, rifle) = (cfg.role.iter().position(|r| r.id == "at").unwrap(), cfg.role.iter().position(|r| r.id == "rifle").unwrap());
        let tr = TradeRules { at_blast: 1.2, at_speed: 26.0, at_pen: 160.0, ..Default::default() };
        let mut man = Soldier::new(at, Vec2::new(10.0, 10.0), 0.0, 0.0, 30.0);
        man.solo = Some(Solo::Rpg { veh: 4 });
        let inf = Infantry { squads: vec![Squad::new(Side::Player, vec![man, Soldier::new(rifle, Vec2::new(10.0, 4.0), 0.0, 0.0, 30.0)])], nav: crate::systems::pathing::NavGrid::flat(80, 1.0), selected: None, links: Default::default() };
        let mark = |id: u32, x: f32| Mark { id, pos: Vec2::new(x, 10.0), y: 0.0, rad: 1.5, top: 2.0, aim: 1.0, moving: false, mm: [0.0; 3], yaw: 0.0 };
        let mut hl = Hulls::default();
        hl.marks = vec![mark(3, 22.0), mark(4, 38.0)];
        let mut w = World::new();
        w.insert_resource(inf);
        w.insert_resource(hl);
        // Act
        let lines = w
            .run_system_once(move |mut c: Commands, mut inf: ResMut<Infantry>, hl: Res<Hulls>| at_fire(&mut c, &cfg, &tr, &mut inf, &hl, (None, 0.0, &mut Vec::new(), AIMED_S)))
            .unwrap();
        // Assert
        let rounds: Vec<HeavyRound> = w.query::<&HeavyRound>().iter(&w).cloned().collect();
        assert_eq!(rounds.len(), 1, "one rocket");
        assert!((rounds[0].to.x - 38.0).abs() < 1e-3, "at the vehicle he was sent at: {:?}", rounds[0].to);
        let m = &w.resource::<Infantry>().squads[0].soldiers[0];
        assert!(matches!(m.solo, Some(Solo::Rejoin { .. })) && m.moving(), "back to his squad: {:?}", m.solo);
        assert_eq!(lines.iter().map(|l| l.1.as_str()).collect::<Vec<_>>(), ["Razzo partito: rientro."]);
    }

    /// The sniper's anti-materiel shot (design/soldati.md §5, P5): sent at an unarmoured vehicle he slows it, at an
    /// armoured one he says the shot does not stop it; both walk back to their squad, their next shot waiting.
    #[test]
    fn a_sniper_sent_at_an_unarmoured_vehicle_slows_it_at_an_armoured_one_says_so_and_both_go_back() {
        use crate::systems::{
            hittable::{Hulls, Mark},
            infantry::{Soldier, Squad},
            orders::Solo,
        };
        use bevy::ecs::system::RunSystemOnce;
        // Arrange: a sniper at each vehicle, both 50 m off, in his reach; the one at the limit counts as unarmoured
        let cfg = crate::config::GameConfig::load(std::path::Path::new("config/game.toml")).unwrap();
        let (content, _) = crate::content::data::load(std::path::Path::new("data")).expect("the base data load");
        let tr = TradeRules::from_content(&content);
        let (sniper, rifle) = (cfg.role.iter().position(|r| r.id == "sniper").unwrap(), cfg.role.iter().position(|r| r.id == "rifle").unwrap());
        let man = |x: f32, veh: u32| {
            let mut m = Soldier::new(sniper, Vec2::new(x, 10.0), 0.0, 0.0, 30.0);
            m.solo = Some(Solo::AntiMat { veh });
            m
        };
        let squad = Squad::new(Side::Player, vec![man(10.0, 4), man(14.0, 5), Soldier::new(rifle, Vec2::new(12.0, 4.0), 0.0, 0.0, 30.0)]);
        let inf = Infantry { squads: vec![squad], nav: crate::systems::pathing::NavGrid::flat(120, 1.0), selected: None, links: Default::default() };
        let mark = |id: u32, x: f32, mm: f32| Mark { id, pos: Vec2::new(x, 60.0), y: 0.0, rad: 1.5, top: 2.0, aim: 1.0, moving: false, mm: [mm; 3], yaw: 0.0 };
        let mut hl = Hulls::default();
        hl.marks = vec![mark(4, 10.0, tr.amat_max_mm), mark(5, 14.0, tr.amat_max_mm + 1.0)];
        let mut w = World::new();
        w.insert_resource(inf);
        w.insert_resource(hl);
        let (cfg2, tr2) = (cfg.clone(), tr.clone());
        // Act
        let (lines, hits) = w.run_system_once(move |mut inf: ResMut<Infantry>, hl: Res<Hulls>| amat_fire(&cfg2, &tr2, &mut inf, &hl, 5.0, AIMED_S)).unwrap();
        // Assert
        assert_eq!(hits, [4], "only the unarmoured one is slowed");
        assert_eq!(lines.iter().map(|l| l.1.as_str()).collect::<Vec<_>>(), ["Colpo antimateriale a segno: il mezzo rallenta. Rientro.", "Mezzo corazzato: il colpo non lo ferma. Rientro."]);
        let men = &w.resource::<Infantry>().squads[0].soldiers;
        for m in &men[..2] {
            assert!(matches!(m.solo, Some(Solo::Rejoin { .. })) && m.moving(), "back to his squad: {:?}", m.solo);
            assert_eq!(m.job.amat_t, 5.0 + tr.amat_cd, "his next shot waits");
        }
        // a vehicle beyond his weapon's reach: no shot (he closes in: crate::systems::orders `solo_upkeep`)
        let far = Infantry { squads: vec![Squad::new(Side::Player, vec![man(10.0, 4)])], nav: crate::systems::pathing::NavGrid::flat(200, 1.0), selected: None, links: Default::default() };
        let mut hl = Hulls::default();
        hl.marks = vec![Mark { pos: Vec2::new(10.0, 10.0 + cfg.role[sniper].range_m + 5.0), ..mark(4, 10.0, 0.0) }];
        let mut w = World::new();
        w.insert_resource(far);
        w.insert_resource(hl);
        let (lines, hits) = w.run_system_once(move |mut inf: ResMut<Infantry>, hl: Res<Hulls>| amat_fire(&cfg, &tr, &mut inf, &hl, 5.0, AIMED_S)).unwrap();
        assert!(lines.is_empty() && hits.is_empty(), "out of his reach he does not fire");
    }

    /// The .50 rounds (design/soldati.md §5, P5): a round on a man behind a row of sandbags takes a voxel's layer off
    /// their top; a man with no cover on that side leaves the map as it is.
    #[test]
    fn a_fifty_round_on_a_man_behind_sandbags_takes_a_layer_off_their_top() {
        // Arrange: a row of sandbags 1.4 m ahead of him (+z), the shooter farther on
        let cfg = crate::config::GameConfig::load(std::path::Path::new("config/game.toml")).unwrap();
        let (content, _) = crate::content::data::load(std::path::Path::new("data")).expect("the base data load");
        let tr = TradeRules::from_content(&content);
        let mut map = crate::world::generate_map(&cfg, 1955).unwrap();
        let bag = map.materials.id_of("BAG").expect("sandbags are a material");
        let side = map.side_m();
        let at = (8..side as i32 - 8)
            .flat_map(|z| (8..side as i32 - 8).map(move |x| Vec2::new(x as f32 + 0.5, z as f32 + 0.5)))
            .find(|p| {
                let g = map.height_at(p.x, p.y);
                (-3..=3).all(|dz| (-3..=3).all(|dx| (map.height_at(p.x + dx as f32, p.y + dz as f32) - g).abs() < 0.05))
            })
            .expect("a flat spot");
        assert_eq!(place_bags(&mut map, bag, at, 0.0, None, &[at], 1), 3);
        let nav = crate::systems::pathing::NavGrid::from_map(&map, &cfg.pathing);
        let row = |nav: &crate::systems::pathing::NavGrid| (-1..=1).map(|dx| nav.top_at(nav.cell_at(at + Vec2::new(dx as f32, 1.0)).unwrap())).sum::<f32>();
        let before = row(&nav);
        // Act
        let open = chip_cover(&mut map, &nav, &cfg.pathing, at, at + Vec2::new(0.0, -30.0), tr.fifty_chip_m);
        let chipped = chip_cover(&mut map, &nav, &cfg.pathing, at, at + Vec2::new(0.0, 30.0), tr.fifty_chip_m);
        map.world.commit(1);
        // Assert
        assert!(chipped, "the round struck the bags");
        assert!(!open, "from behind him the bags do not cover him: nothing to chip");
        let after = row(&crate::systems::pathing::NavGrid::from_map(&map, &cfg.pathing));
        assert!((before - after - map.voxel_m).abs() < 1e-3, "one bag a voxel lower: {before} -> {after}");
    }

    /// «Un uomo solo» (design/soldati.md §5): the medic sent from his card tends whoever is there; nobody left to tend,
    /// he walks back to his squad.
    #[test]
    fn a_medic_sent_alone_tends_whoever_is_there_then_goes_back_to_his_squad() {
        use crate::systems::{
            infantry::{Soldier, Squad},
            orders::Solo,
        };
        use bevy::ecs::system::RunSystemOnce;
        // Arrange: the medic at the point, a hurt mate beside him; his squad's other man 20 m off
        let cfg = crate::config::GameConfig::load(std::path::Path::new("config/game.toml")).unwrap();
        let (content, _) = crate::content::data::load(std::path::Path::new("data")).expect("the base data load");
        let (medic, rifle) = (cfg.role.iter().position(|r| r.id == "medic").unwrap(), cfg.role.iter().position(|r| r.id == "rifle").unwrap());
        let at = Vec2::new(30.0, 30.0);
        let mut doc = Soldier::new(medic, at, 0.0, 0.0, 100.0);
        doc.solo = Some(Solo::Heal { at });
        let mut hurt = Soldier::new(rifle, at + Vec2::X, 0.0, 0.0, 100.0);
        hurt.hp = 60.0;
        let inf = Infantry { squads: vec![Squad::new(Side::Player, vec![doc, hurt, Soldier::new(rifle, Vec2::new(30.0, 50.0), 0.0, 0.0, 100.0)])], nav: crate::systems::pathing::NavGrid::flat(80, 1.0), selected: None, links: Default::default() };
        let mut w = World::new();
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_millis(500));
        w.insert_resource(time);
        w.insert_resource(cfg.clone());
        w.insert_resource(Jobs { rules: JobRules::from_content(&content), trade: TradeRules::from_content(&content), ready: true, ..Default::default() });
        w.insert_resource(JobFloats::default());
        w.insert_resource(Battle::new(&cfg.combat, 7));
        w.insert_resource(inf);
        // Act: half-second steps till he is done
        let mut steps = 0;
        let mut tending = true;
        while steps < 100 {
            w.run_system_once(jobs_step).unwrap();
            steps += 1;
            let q = &w.resource::<Infantry>().squads[0];
            tending &= q.soldiers[1].hp >= q.soldiers[1].max_hp || q.soldiers[0].solo == Some(Solo::Heal { at });
            if !matches!(q.soldiers[0].solo, Some(Solo::Heal { .. })) {
                break;
            }
        }
        // Assert: the hurt man whole before the medic left, then back toward his squad
        let q = &w.resource::<Infantry>().squads[0];
        assert!(tending, "he left before the hurt man was whole");
        assert!(q.soldiers[1].hp >= q.soldiers[1].max_hp - 1e-3, "{}", q.soldiers[1].hp);
        assert!(matches!(q.soldiers[0].solo, Some(Solo::Rejoin { .. })) && q.soldiers[0].moving(), "{:?} after {steps} steps", q.soldiers[0].solo);
    }

    /// The card's button reads its power (design/soldati.md §5): ready, waiting with its seconds, locked with its level,
    /// out of the radio, gone (the flashbangs), not in the game yet, not his Job's, fallen, aboard.
    #[test]
    fn a_powers_button_reads_ready_waiting_locked_out_of_radio_finished_coming_not_his_fallen_aboard() {
        use crate::systems::{
            garrison::Buildings,
            infantry::{Aboard, Soldier, Squad},
        };
        // Arrange: the shipped data
        let cfg = crate::config::GameConfig::load(std::path::Path::new("config/game.toml")).unwrap();
        let (content, _) = crate::content::data::load(std::path::Path::new("data")).expect("the base data load");
        let jobs = Jobs { rules: JobRules::from_content(&content), trade: TradeRules::from_content(&content), ready: true, ..Default::default() };
        let role = |id: &str| cfg.role.iter().position(|r| r.id == id).unwrap();
        let man = |id: &str, rank: u32| {
            let mut m = Soldier::new(role(id), Vec2::ZERO, 0.0, 0.0, 100.0);
            (m.job.gated, m.job.rank, m.job.open) = (true, rank, jobs.rules.open_mask(id, rank));
            m
        };
        let inf = Infantry {
            squads: vec![Squad::new(Side::Player, vec![man("medic", 1), man("medic", 2), man("eng", 2), man("at", 1), man("sniper", 1), man("rifle", 2), man("mg", 2), man("sniper", 2), man("at", 2)])],
            nav: crate::systems::pathing::NavGrid::flat(8, 1.0),
            selected: None,
            links: Default::default(),
        };
        let read = |inf: &Infantry, j: usize, p: &str, heard: bool, bl: Option<&Buildings>| power_state(&cfg, &jobs, inf, (0, j), p, heard, 100.0, bl);
        // Act / Assert
        assert_eq!(read(&inf, 0, "heal", true, None), PowerState::Ready);
        assert_eq!(read(&inf, 0, "heal", false, None), PowerState::NoRadio, "pressed out of the radio");
        assert_eq!(read(&inf, 0, "stims", true, None), PowerState::Locked(2));
        assert_eq!(read(&inf, 0, "recon", true, None), PowerState::NotHis);
        assert_eq!(read(&inf, 4, "anti_mat", true, None), PowerState::Ready, "P5: the anti-materiel shot is pressed on a vehicle");
        assert_eq!(read(&inf, 3, "rpg", true, None), PowerState::Ready, "the RPG is pressed on a vehicle");
        assert_eq!(read(&inf, 3, "mines", true, None), PowerState::Locked(2), "P6: the mines from his level 2");
        let mut inf = inf;
        inf.squads[0].soldiers[1].stims_cd = 10.0;
        assert_eq!(read(&inf, 1, "stims", true, None), PowerState::Wait(10.0, cfg.ai.morale.stims_cd_s));
        inf.squads[0].soldiers[4].job.amat_t = 110.0;
        assert_eq!(read(&inf, 4, "anti_mat", true, None), PowerState::Wait(10.0, jobs.trade.amat_cd), "his next shot waits");
        inf.squads[0].soldiers[2].job.tbox_t = 120.0;
        assert_eq!(read(&inf, 2, "toolbox", false, None), PowerState::Wait(20.0, jobs.trade.eng_tbox_cd), "the toolbox acts by itself: no radio asked");
        let mut bl = Buildings::default();
        bl.thrown.insert(0, cfg.infantry.garrison.flashes);
        assert_eq!(read(&inf, 5, "flash", true, Some(&bl)), PowerState::NoStock);
        assert_eq!(read(&inf, 5, "flash", true, Some(&Buildings::default())), PowerState::Ready);
        inf.squads[0].soldiers[3].aboard = Aboard::Tank;
        assert_eq!(read(&inf, 3, "rpg", true, None), PowerState::Aboard);
        inf.squads[0].soldiers[0].hp = 0.0;
        assert_eq!(read(&inf, 0, "heal", true, None), PowerState::Down);
        // P5-P6: the powers once «coming» are on at their level (the card shows «Auto» for those that work by
        // themselves, src/presentation/expanded_card.rs from_power)
        assert_eq!(read(&inf, 6, "anti_inf", true, None), PowerState::Ready, "the anti-infantry rounds");
        assert_eq!(read(&inf, 7, "fifty", true, None), PowerState::Ready, "the .50 rounds");
        assert_eq!(read(&inf, 8, "mines", true, None), PowerState::Ready, "the mines");
    }
}
