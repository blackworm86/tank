//! What crosses from one sector to the next (js/campaign.js `carryOut`, `restoreSquads`; js/systems/run.js `newRun`
//! with a carry) and the run's end (js/systems/economy.js `endRun`), @35266ce.
//!
//! The tank, its scrap and the soldiers in radio reach (or on board) come along; everyone else stays behind. The first
//! sector starts with the economy's `start_scrap`.

use serde::{Deserialize, Serialize};

use super::catalog::Catalog;
use crate::systems::loadout::Loadout;

/// A soldier carried over: his kind, level, experience, the share of health a vehicle had, his name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct CarryMan {
    /// His unit kind (`unit.<id>`).
    pub kind: String,
    /// His level 0-3 and experience.
    pub rank: u32,
    /// See `rank`.
    pub xp: f64,
    /// A vehicle's share of health (a soldier heals on the march: 1).
    pub hp: f64,
    /// His name.
    pub name: String,
    /// His portrait's seed ([`crate::systems::infantry::Soldier::face`]) as the field left it: the same man, the same
    /// face, sector after sector (design/ritratti.md). 0: none yet (a new man; he gets one when he comes down).
    #[serde(default, with = "seed_as_signed")]
    pub face: u64,
    /// He chose to stay in his Job when a new one was offered
    /// ([`crate::systems::jobs::JobState::stay`]): offered nothing more, sector after sector. Older saves: false.
    #[serde(default)]
    pub stay: bool,
}

/// A seed in the save as a signed integer, its bits as they are: TOML holds no integer past `i64::MAX`.
mod seed_as_signed {
    pub fn serialize<S: serde::Serializer>(v: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_i64(*v as i64)
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
        <i64 as serde::Deserialize>::deserialize(d).map(|v| v as u64)
    }
}

impl CarryMan {
    /// Soldier `x` as he leaves the field, of unit kind `kind`: his level, experience and face.
    ///
    /// ```
    /// use bevy::math::Vec2;
    /// use rustline::{campaign::run::CarryMan, systems::infantry::Soldier};
    /// let mut x = Soldier::new(0, Vec2::ZERO, 0.0, 0.0, 30.0);
    /// x.face = 7;
    /// assert_eq!(CarryMan::of_soldier("rifle".into(), &x).face, 7);
    /// ```
    pub fn of_soldier(kind: String, x: &crate::systems::infantry::Soldier) -> Self {
        Self { kind, rank: x.job.rank, xp: f64::from(x.job.xp), hp: 1.0, name: x.name.clone(), face: x.face, stay: x.job.stay }
    }
}

/// A squad carried over: its name (and whether the player named it), its slots and its men.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct CarrySquad {
    /// Its name.
    pub name: String,
    /// The player (or the story) named it: its name no longer follows its men.
    pub named: bool,
    /// Its slots, unit kinds.
    pub slots: Vec<String>,
    /// Its men.
    pub mem: Vec<CarryMan>,
    /// The kinds of its fallen (`sq.fallen`): the barracks replace them.
    #[serde(default)]
    pub fallen: Vec<String>,
    /// Its number on the field ([`crate::systems::infantry::Squad::num`]), kept from sector to sector; 0: one to give.
    #[serde(default)]
    pub num: u32,
}

/// What crosses into the next sector (`state.carry`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Carry {
    /// The tank's share of integrity.
    pub hp: f64,
    /// Scrap, raiders killed, camps taken.
    pub scrap: i64,
    /// See `scrap`.
    pub kills: u32,
    /// See `scrap`.
    pub camps: u32,
    /// The Horde's technicals destroyed in the run (the «Sfasciatecniche» achievement).
    #[serde(default)]
    pub techs: u32,
    /// The squads that came along.
    pub squads: Vec<CarrySquad>,
    /// Men left behind (out of radio reach).
    pub lost: u32,
    /// Game seconds of the run so far.
    pub time: f64,
    /// The tank's loadout (levels, weapons, systems) and the rounds in its racks (`state.carry`'s tank part): `None`
    /// for a run's first sector, the factory vehicle.
    #[serde(default)]
    pub loadout: Option<Loadout>,
    /// See `loadout`: each kind of round, in `[[shell]]` order.
    #[serde(default)]
    pub ammo: Vec<u32>,
}

impl Default for Carry {
    fn default() -> Self {
        Self { hp: 1.0, scrap: 0, kills: 0, camps: 0, techs: 0, squads: Vec::new(), lost: 0, time: 0.0, loadout: None, ammo: Vec::new() }
    }
}

impl Carry {
    /// A new run's carry: a whole tank and the economy's `start_scrap` (`newRun` with no carry).
    pub fn fresh(cat: &Catalog) -> Self {
        Self { scrap: cat.r("economy.start_scrap").round() as i64, ..Self::default() }
    }

    /// Men in the squads.
    pub fn men(&self) -> u32 {
        self.squads.iter().map(|q| q.mem.len() as u32).sum()
    }
}

/// The sector as it was played, for [`carry_out`]: the tank's integrity, the scrap, the kills, the squads.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SectorResult {
    /// The tank's integrity now and at most.
    pub tank_hp: f64,
    /// See `tank_hp`.
    pub tank_max: f64,
    /// Scrap now.
    pub scrap: i64,
    /// Raiders killed in this sector.
    pub kills: u32,
    /// Camps taken in this sector.
    pub camps: u32,
    /// The Horde's technicals destroyed in this sector.
    pub techs: u32,
    /// Game seconds in this sector.
    pub t: f64,
    /// Each squad: its name, whether it was named, and each man: alive, within radio reach (or on board), and what he
    /// carries.
    pub squads: Vec<SquadOut>,
    /// The tank's loadout and racks as it leaves (`None`: as it came in).
    pub loadout: Option<Loadout>,
    /// See `loadout`.
    pub ammo: Vec<u32>,
}

/// A squad leaving a sector: its name, whether it was named, each man (alive, within radio reach or on board, and what
/// he carries), and its number on the field.
pub type SquadOut = (String, bool, Vec<(bool, bool, CarryMan)>, u32);

/// Leaving a sector (`carryOut`): the tank, the scrap and the soldiers in radio reach (or on board); the fallen are
/// gone, those out of reach stay behind (`lost`). `xp_sector` experience goes to every man on foot who comes along.
pub fn carry_out(cat: &Catalog, before: &Carry, r: &SectorResult) -> Carry {
    let mut lost = 0;
    let mut squads = Vec::new();
    for (name, named, men, num) in &r.squads {
        let mut slots = Vec::new();
        let mut mem = Vec::new();
        let mut fallen = Vec::new();
        for (alive, heard, m) in men {
            if !alive {
                fallen.push(m.kind.clone()); // the fallen are gone; the barracks replace them
                continue;
            }
            if !heard {
                lost += 1;
                continue;
            }
            let mut m = m.clone();
            if m.hp >= 1.0 {
                m.xp += cat.r("progression.xp_sector"); // iteration 147: alive at the end of the map, and along with the tank
            }
            // his level follows his experience (`giveXp`: a Recruit stops at 1; a vehicle has none)
            if m.hp >= 1.0 {
                let top = if m.kind == "recruit" { 1 } else { 3 };
                let r = (1..=top).filter(|k| cat.rank_xp.get(k).is_some_and(|x| m.xp >= *x)).max().unwrap_or(0);
                m.rank = m.rank.max(r);
            }
            slots.push(m.kind.clone());
            mem.push(m);
        }
        if !mem.is_empty() {
            squads.push(CarrySquad { name: name.clone(), named: *named, slots, mem, fallen, num: *num });
        }
    }
    Carry {
        hp: if r.tank_max > 0.0 { (r.tank_hp / r.tank_max).clamp(0.0, 1.0) } else { 1.0 },
        scrap: r.scrap,
        kills: before.kills + r.kills,
        camps: before.camps + r.camps,
        techs: before.techs + r.techs,
        squads,
        lost,
        time: before.time + r.t,
        loadout: r.loadout.clone().or_else(|| before.loadout.clone()),
        ammo: if r.loadout.is_some() { r.ammo.clone() } else { before.ammo.clone() },
    }
}

/// The tank's integrity entering a sector with `carry` (`tk.hp = max(1, round(maxhp * carry.hp))`).
pub fn tank_hp_in(carry: &Carry, max_hp: f64) -> f64 {
    (max_hp * carry.hp).round().max(1.0)
}

/// How the run ended (`endRun`): the line of the end screen.
pub fn end_line(win: bool, sector: u32) -> String {
    if win { "L'Orda è respinta!".into() } else { format!("Il carro comando è perso · tappa {sector}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::catalog::tests::base;

    fn man(kind: &str) -> CarryMan {
        CarryMan { kind: kind.into(), rank: 1, xp: 10.0, hp: 1.0, name: "Rossi".into(), face: 0, stay: false }
    }

    #[test]
    fn a_man_who_stayed_in_his_job_is_still_staying_next_sector_and_an_older_save_reads_as_not() {
        let mut x = crate::systems::infantry::Soldier::new(0, bevy::math::Vec2::ZERO, 0.0, 0.0, 30.0);
        (x.job.rank, x.job.stay) = (2, true);
        let m = CarryMan::of_soldier("rifle".into(), &x);
        assert!(m.stay);
        let back: CarryMan = toml::from_str(&toml::to_string(&m).unwrap()).unwrap();
        assert!(back.stay, "the save keeps it");
        let old: CarryMan = toml::from_str("kind = \"rifle\"\nrank = 2\nxp = 60.0\nhp = 1.0\nname = \"\"\n").unwrap();
        assert!(!old.stay);
    }

    #[test]
    fn the_tanks_loadout_and_racks_go_along_and_stay_when_nothing_is_said() {
        let cat = base();
        let mut lo = Loadout::new("c75");
        lo.systems.push("smoke".into());
        let before = Carry { loadout: Some(Loadout::new("c50")), ammo: vec![9], ..Carry::fresh(&cat) };
        let r = SectorResult { tank_max: 300.0, tank_hp: 300.0, loadout: Some(lo.clone()), ammo: vec![3, 2], ..SectorResult::default() };
        let c = carry_out(&cat, &before, &r);
        assert_eq!((c.loadout, c.ammo), (Some(lo), vec![3, 2]));
        let c = carry_out(&cat, &before, &SectorResult { tank_max: 300.0, ..SectorResult::default() });
        assert_eq!((c.loadout, c.ammo), (Some(Loadout::new("c50")), vec![9]), "no loadout read: as it came in");
        // an older save has neither: the factory vehicle
        let old: Carry = toml::from_str("hp = 1.0
scrap = 5
kills = 0
camps = 0
squads = []
lost = 0
time = 0.0
").unwrap();
        assert_eq!((old.loadout, old.ammo.len()), (None, 0));
    }

    #[test]
    fn the_fallen_are_gone_and_those_out_of_reach_stay_behind() {
        let mut cat = base();
        cat.rules.insert("progression.xp_sector".into(), 5.0);
        let before = Carry { kills: 4, camps: 1, time: 100.0, ..Carry::fresh(&cat) };
        let r = SectorResult {
            tank_hp: 150.0,
            tank_max: 300.0,
            scrap: 70,
            kills: 6,
            camps: 1,
            t: 200.0,
            squads: vec![
                ("Alfa".into(), false, vec![(true, true, man("rifle")), (false, true, man("mg")), (true, false, man("medic"))], 3),
                ("Bravo".into(), true, vec![(true, false, man("rifle"))], 1),
            ],
            ..SectorResult::default()
        };
        let c = carry_out(&cat, &before, &r);
        assert_eq!(c.hp, 0.5);
        assert_eq!((c.scrap, c.kills, c.camps, c.time), (70, 10, 2, 300.0));
        assert_eq!(c.squads.len(), 1, "a squad with no one along stays behind whole");
        assert_eq!(c.squads[0].slots, vec!["rifle".to_owned()]);
        assert_eq!(c.squads[0].fallen, vec!["mg".to_owned()], "the barracks replace the fallen");
        assert_eq!(c.squads[0].num, 3, "its number goes with it into the next sector");
        assert_eq!(c.squads[0].mem[0].xp, 15.0, "xp_sector to those who came along");
        assert_eq!(c.lost, 2);
    }

    #[test]
    fn a_new_run_starts_with_start_scrap_and_a_whole_tank() {
        let c = Carry::fresh(&base());
        assert_eq!((c.scrap, c.hp), (40, 1.0));
        assert_eq!(tank_hp_in(&Carry { hp: 0.001, ..c.clone() }, 300.0), 1.0, "never under 1");
        assert_eq!(tank_hp_in(&Carry { hp: 0.5, ..c }, 300.0), 150.0);
    }
}
