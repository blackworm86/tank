//! Our soldiers' Jobs and experience (js/systems/jobs.js, entities.js `giveXp`, iterations 62, 69, 147): everyone
//! starts a Recruit; a Recruit with enough XP picks one of four Jobs, a Job at `spec_level` picks its
//! specialisation; each new Job starts again from level 0. XP for a kill grows with the enemy's strength and shrinks
//! to nothing when the soldier is far above it; it also comes from hits, sightings, healing, repairs, sandbags, saves,
//! a sector left with the tank and a camp taken. The tree is `job.<id>` (data/base/jobs.toml), the thresholds
//! `rank.<n>.xp` (progression.toml), the rest `rules.progression` and `rules.jobs`.

use std::collections::BTreeMap;

use crate::content::data::Content;

/// The level names inside each Job (rank 0-3, js `JOB_LEVELS`).
pub const JOB_LEVELS: [&str; 4] = ["Base", "Esperto", "Veterano", "Élite"];

/// A soldier's own progress and his trade's state: level, experience, a medic's bag, the times his skills wait on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JobState {
    /// Level 0-3 in his Job.
    pub rank: u32,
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
}

/// The progression's and the trades' numbers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JobRules {
    /// What each Job can become and its stage (0 Recruit, 1 Job, 2 specialisation), by unit id.
    pub tree: BTreeMap<String, (u8, Vec<String>)>,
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

impl JobRules {
    /// Read from data/.
    pub fn from_content(c: &Content) -> Self {
        let mut tree = BTreeMap::new();
        for (id, e) in c.of_kind("job") {
            let unit = e.text("unit").unwrap_or(id).to_owned();
            let stage = e.num("stage").unwrap_or(0.0) as u8;
            let next = e.fields.get("next").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|n| n.as_str().map(str::to_owned)).collect()).unwrap_or_default();
            tree.insert(unit, (stage, next));
        }
        let rank = |n: &str| c.entry("rank", n).and_then(|e| e.num("xp")).unwrap_or(0.0) as f32;
        let p = |k: &str| num(c, "progression", k);
        Self {
            tree,
            rank_xp: [rank("1"), rank("2"), rank("3")],
            spec_level: p("spec_level").round().max(0.0) as u32,
            xp_kill: p("xp_kill"),
            xp_hit: p("xp_hit"),
            xp_ref_hp: p("xp_ref_hp"),
            xp_falloff: p("xp_falloff"),
            xp_keep: p("xp_keep") > 0.5,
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

    /// `n` XP to a soldier of `kind` (`giveXp`): his level follows the thresholds (a Recruit stops at 1). The new
    /// level when he rose.
    pub fn give_xp(&self, kind: &str, st: &mut JobState, n: f32) -> Option<u32> {
        st.xp += n;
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

    /// Soldier of `kind` takes Job `to` (`setJob`): level 0, XP from nothing or, with `xp_keep`, what he had past the
    /// threshold that opened the choice. False when `to` is not among his options.
    pub fn set_job(&self, kind: &mut String, st: &mut JobState, to: &str) -> bool {
        if !self.options(kind, st.rank).iter().any(|o| o == to) {
            return false;
        }
        let gate = if self.stage(kind) == Some(0) { 1 } else { self.spec_level.max(1) };
        let keep = if self.xp_keep { (st.xp - self.rank_xp[(gate as usize - 1).min(2)]).max(0.0) } else { 0.0 };
        *kind = to.to_owned();
        st.rank = 0;
        st.xp = 0.0;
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
        let ready = !self.options(kind, r).is_empty();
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers of data/base at the JS's commit, written out.
    fn rules() -> JobRules {
        let mut tree = BTreeMap::new();
        let mut j = |u: &str, s: u8, n: &[&str]| {
            tree.insert(u.to_owned(), (s, n.iter().map(|x| (*x).to_owned()).collect()));
        };
        j("recruit", 0, &["rifle", "scout", "medic", "eng"]);
        j("rifle", 1, &["mg"]);
        j("scout", 1, &["sniper"]);
        j("medic", 1, &["radio"]);
        j("eng", 1, &["at"]);
        for k in ["mg", "sniper", "radio", "at"] {
            j(k, 2, &[]);
        }
        JobRules { tree, rank_xp: [15.0, 40.0, 80.0], spec_level: 2, xp_kill: 10.0, xp_hit: 1.0, xp_ref_hp: 26.0, xp_falloff: 0.25, xp_keep: true, rank_hp: 0.1, ..Default::default() }
    }

    #[test]
    fn a_recruit_rises_once_then_picks_a_job_that_starts_again_from_level_0() {
        let r = rules();
        let (mut kind, mut st) = ("recruit".to_owned(), JobState::default());
        assert!(r.options(&kind, st.rank).is_empty());
        assert_eq!(r.give_xp(&kind, &mut st, 20.0), Some(1));
        assert_eq!(r.give_xp(&kind, &mut st, 100.0), None, "a Recruit stops at level 1");
        assert_eq!(r.options(&kind, st.rank).len(), 4);
        assert!(!r.set_job(&mut kind, &mut st, "mg"), "not on his tree");
        assert!(r.set_job(&mut kind, &mut st, "medic"));
        // 120 XP, 15 of them the threshold: 105 carried, past 80: Élite at once
        assert_eq!((kind.as_str(), st.rank), ("medic", 3));
        assert_eq!(r.options(&kind, st.rank), ["radio".to_owned()]);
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
    fn the_rules_read_from_data_match_the_js() {
        let (c, _) = crate::content::data::load(std::path::Path::new("data")).unwrap();
        let r = JobRules::from_content(&c);
        assert_eq!(r.rank_xp, [15.0, 40.0, 80.0]);
        assert_eq!(r.options("recruit", 1).len(), 4);
        assert_eq!(r.stage("at"), Some(2));
        assert!(r.xp_keep && r.spec_level == 2);
    }
}
