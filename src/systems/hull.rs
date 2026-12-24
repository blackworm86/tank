//! The command vehicle's hulls (js/systems/vehicle.js @35266ce `HULLS`, `HULL_IDS`, `tankStats`): the APC, the light
//! tank and the battle tank, and the Rats' mech, hovertank and modular tank (design/ratti-nuove-unita.md §1), each with
//! its weapon, slots, armour, starting squad, model and fords.
//!
//! The values file's `[tank]`, `[gun]` and `[combat]` are the light hull with the 75 mm (the port's first tank). The
//! hull picked for the run rewrites the chassis the way `tankStats` builds it: the battle tank's `tank_*` numbers
//! (`rules/tank.toml`) times the hull's `hull_<id>_*` multipliers, less the factory 75 mm's weight times the hull's
//! `weight_k`; the loadout then swaps the 75 mm for the hull's own weapon as it swaps any weapon
//! ([`crate::systems::loadout::Loadout::stats`]). Its fords and whether it swims are its own (`hull.<id>`, the director,
//! 2026-12-05). The plates of `armour.<id>` are the hull's own (`combat.own_mm`): the Horde's rounds meet them by the
//! one simple model every vehicle takes ([`crate::systems::armour::pass_k`]).
//!
//! The unlocks between runs (js/loadout.js `ACHIEVEMENTS`, js/systems/vehicle.js `meta`) are [`Meta`], kept in
//! `saves/meta.toml`.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{config::GameConfig, content::data::Content};

/// The hulls in the title's order (`HULL_IDS`): the three of the JS, then the Rats' three (design/ratti-nuove-unita.md
/// §1).
pub const HULL_IDS: [&str; 6] = ["apc", "light", "mbt", "mech", "hovertank", "carro_modulare"];

/// The hull the values file's `[tank]` and `[gun]` describe, and its factory weapon.
pub const CONFIG_HULL: &str = "light";
/// See [`CONFIG_HULL`].
pub const CONFIG_WEAPON: &str = "c75";

/// The hull this run plays (the title's pick, or the save's).
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct HullPick(pub String);

impl Default for HullPick {
    fn default() -> Self {
        Self(CONFIG_HULL.to_string())
    }
}

/// A hull as the data give it (`hull.<id>`, `rules/tank.toml hull_<id>_*`, the locale).
#[derive(Clone, Debug, PartialEq)]
pub struct HullDef {
    /// Its id (`apc`).
    pub id: String,
    /// Its name, short name and description lines (the locale).
    pub name: String,
    /// See `name`.
    pub short: String,
    /// See `name`.
    pub desc: Vec<String>,
    /// The main weapon it starts with.
    pub weapon: String,
    /// The soldiers of its first squad (`kit`); empty: the run's usual squad.
    pub kit: Vec<String>,
    /// Its plates (`armour.<id>`).
    pub armour: String,
    /// Multipliers on the battle tank: integrity, speed, turn.
    pub k_hp: f32,
    /// See `k_hp`.
    pub k_speed: f32,
    /// See `k_hp`.
    pub k_turn: f32,
    /// How much a weapon's weight slows it.
    pub weight_k: f32,
    /// Fords: from `ford_depth_m` it slows to `ford_slow`; from `deep_water_m` it stops, or swims at `swim_slow`
    /// floating `swim_draft_m` deep.
    pub ford_depth_m: f32,
    /// See `ford_depth_m`.
    pub ford_slow: f32,
    /// See `ford_depth_m`.
    pub deep_water_m: f32,
    /// See `ford_depth_m`.
    pub swims: bool,
    /// See `ford_depth_m`.
    pub swim_slow: f32,
    /// See `ford_depth_m`.
    pub swim_draft_m: f32,
}

fn rule(c: &Content, key: &str) -> Option<f32> {
    c.rule("tank", key).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).map(|v| v as f32)
}

impl HullDef {
    /// Hull `id` from the data.
    pub fn from_content(c: &Content, id: &str) -> Result<Self, String> {
        let e = c.entry("hull", id).ok_or_else(|| format!("data/: manca hull.{id}"))?;
        let n = |f: &str, d: f32| e.num(f).map_or(d, |v| v as f32);
        // the battle tank is the 1.0 of everything (vehicle.js: `if (h !== 'mbt')`)
        let k = |what: &str| if id == "mbt" { 1.0 } else { rule(c, &format!("hull_{id}_{what}")).unwrap_or(1.0) };
        let text = |key: String| c.text(&key).unwrap_or(&key).to_string();
        let desc = text(format!("hull.{id}.desc"));
        let list = |f: &str| e.fields.get(f).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
        Ok(Self {
            id: id.to_string(),
            name: text(format!("hull.{id}.name")),
            short: text(format!("hull.{id}.short")),
            desc: split_desc(&desc),
            weapon: e.text("weapon").unwrap_or(CONFIG_WEAPON).to_string(),
            kit: list("kit"),
            armour: e.text("armour").unwrap_or(id).to_string(),
            k_hp: k("hp"),
            k_speed: k("speed"),
            k_turn: k("turn"),
            weight_k: n("weight_k", 1.0),
            ford_depth_m: n("ford_depth_m", 0.12),
            ford_slow: n("ford_slow", 0.6),
            deep_water_m: n("deep_water_m", 1.3),
            swims: e.fields.get("swims").and_then(|v| v.as_bool()).unwrap_or(false),
            swim_slow: n("swim_slow", 1.0),
            swim_draft_m: n("swim_draft_m", 0.0),
        })
    }

    /// Every hull, in the title's order.
    pub fn all(c: &Content) -> Vec<Self> {
        HULL_IDS.iter().filter_map(|id| Self::from_content(c, id).ok()).collect()
    }
}

/// The locale's one-line description cut into the card's lines (the JS's `desc` array): at each full stop.
fn split_desc(s: &str) -> Vec<String> {
    s.split_inclusive(". ").map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

/// The first number of plate `face` (`hull_front` ...) of `armour.<id>`, millimetres.
fn plate_mm(c: &Content, id: &str, face: &str) -> Option<f32> {
    let v = c.entry("armour", id)?.fields.get(face)?.as_array()?.first()?.clone();
    v.as_float().or_else(|| v.as_integer().map(|i| i as f64)).map(|v| v as f32)
}

/// Puts hull `id` on the tank: its chassis, its armour against the light hull's, its fords, its model and the drawn
/// weapon. The values file must still hold the light hull ([`CONFIG_HULL`]); applying the light hull changes only what
/// the values file left out (its integrity, its fords from the data).
pub fn apply(cfg: &mut GameConfig, c: &Content, id: &str) -> Result<HullDef, String> {
    let h = HullDef::from_content(c, id)?;
    let need = |k: &str| rule(c, k).ok_or_else(|| format!("data/: manca la regola tank.{k}"));
    let (speed, reverse, turn, hp) = (need("tank_speed")?, need("tank_reverse")?, need("tank_turn")?, need("tank_hp")?);
    // the factory 75 mm's weight: the loadout swaps it for the hull's weapon and its weight (Loadout::stats)
    let w75 = c.entry("weapon", CONFIG_WEAPON).and_then(|e| e.num("weight_k")).unwrap_or(0.0) as f32 * h.weight_k;
    let t = &mut cfg.tank;
    t.speed_m_s = (speed * h.k_speed - w75).max(2.0);
    t.reverse_m_s = (reverse * h.k_speed - w75 * 0.5).max(1.0);
    t.turn_deg_s = turn * h.k_turn;
    t.ford_depth_m = h.ford_depth_m;
    t.ford_slow = h.ford_slow;
    t.deep_water_m = h.deep_water_m;
    t.swims = h.swims;
    t.swim_slow = h.swim_slow;
    t.swim_draft_m = h.swim_draft_m;
    // a hull that hovers (the hovertank, design/ratti-nuove-unita.md §1.2) loses nothing on soft sand nor up a middling
    // slope; its cliffs and its steepest slopes stay the others' (`step_max_m`, `pitch_max`)
    if c.entry("hull", id).and_then(|e| e.fields.get("hover")).and_then(|v| v.as_bool()).unwrap_or(false) {
        t.slope_k = 0.0;
        t.sand_k = 1.0;
    }
    cfg.combat.tank_hp = hp * h.k_hp;
    // its own ability's lasting part: the light tank's Torretta Robotizzata aims faster and is spotted slower
    // (hull_ability.rs; the director, 2026-12-18)
    let ab = crate::systems::hull_ability::HullAbility::from_content(c, id);
    cfg.gun.aim_time_s *= ab.aim_k;
    if let Some(k) = cfg.ai.perception.notice_target_k.last_mut() {
        *k *= ab.spotted_k;
    }
    // the hull's own plates: our tank takes the one simple model on them (armour::pass_k, production/piano-armi.md B)
    for (k, face) in ["hull_front", "hull_side", "hull_rear"].into_iter().enumerate() {
        if let Some(mm) = plate_mm(c, &h.armour, face) {
            cfg.combat.own_mm[k] = mm;
        }
    }
    let m = &mut cfg.tank_model;
    if let Some(path) = m.models.get(id) {
        m.model = path.clone();
    }
    if let Some(tag) = m.weapon_tags.get(&h.weapon) {
        m.weapon_tag = tag.clone();
    }
    Ok(h)
}

/// An achievement (js/loadout.js `ACHIEVEMENTS`): id, name, what it asks, the hull it opens.
pub struct Achievement {
    /// Its id.
    pub id: &'static str,
    /// Its name.
    pub name: &'static str,
    /// What it asks.
    pub desc: &'static str,
    /// The hull it opens.
    pub unlock: &'static str,
}

/// The achievements, the only way to new hulls (js/loadout.js `ACHIEVEMENTS`).
pub const ACHIEVEMENTS: [Achievement; 4] = [
    Achievement { id: "sector4", name: "Oltre metà strada", desc: "Raggiungi il settore 4.", unlock: "light" },
    Achievement { id: "techs", name: "Sfasciatecniche", desc: "Distruggi 6 tecniche in un solo run.", unlock: "light" },
    Achievement { id: "win", name: "L'Orda respinta", desc: "Vinci l'ultima difesa.", unlock: "mbt" },
    Achievement { id: "camps", name: "Terra bruciata", desc: "Ripulisci 6 campi in un solo run.", unlock: "mbt" },
];

/// What lasts between runs (js/systems/vehicle.js `meta`): the achievements won and the hulls they opened.
#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    /// The achievements won, by id.
    #[serde(default)]
    pub ach: Vec<String>,
    /// The hulls open (the APC always).
    #[serde(default = "first_hulls")]
    pub unlocked: Vec<String>,
}

fn first_hulls() -> Vec<String> {
    vec!["apc".to_string()]
}

impl Default for Meta {
    fn default() -> Self {
        Self { ach: Vec::new(), unlocked: first_hulls() }
    }
}

impl Meta {
    /// The file in the game's folder `root` (`saves/meta.toml`, beside the run's save).
    pub fn path(root: &Path) -> PathBuf {
        root.join("saves").join("meta.toml")
    }

    /// The meta at `path` (`loadMeta`): none or a broken one is a fresh one.
    pub fn load(path: &Path) -> Self {
        let m: Self = std::fs::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        if m.unlocked.is_empty() { Self { unlocked: first_hulls(), ..m } } else { m }
    }

    /// Writes it (`saveMeta`); a failure is said, not fatal.
    pub fn save(&self, path: &Path) {
        let r = toml::to_string(self).map_err(|e| e.to_string()).and_then(|t| {
            if let Some(d) = path.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            std::fs::write(path, t).map_err(|e| e.to_string())
        });
        if let Err(e) = r {
            eprintln!("rustline: gli sblocchi non si scrivono in {}: {e}", path.display());
        }
    }

    /// Whether hull `id` is open.
    pub fn open(&self, id: &str) -> bool {
        self.unlocked.iter().any(|u| u == id)
    }

    /// Opens every hull of `ids` not open yet (the director, 2026-12-18 and 2026-12-23: every hull to choose while the
    /// models are tried, `campaign.all_hulls_open`). The meta on disk is not written: the achievements still open them for good.
    pub fn open_all(&mut self, ids: &[&str]) {
        for id in ids {
            if !self.open(id) {
                self.unlocked.push((*id).to_string());
            }
        }
    }

    /// Gives achievement `id` (once ever) and the hull it opens (`grantAch`): the line to say, `None` when it was had.
    pub fn grant(&mut self, id: &str) -> Option<String> {
        let a = ACHIEVEMENTS.iter().find(|a| a.id == id)?;
        if self.ach.iter().any(|x| x == id) {
            return None;
        }
        self.ach.push(id.to_string());
        let mut line = format!("Achievement: {}!", a.name);
        if !self.open(a.unlock) {
            self.unlocked.push(a.unlock.to_string());
            line += &format!(" Sbloccato: {}!", hull_name(a.unlock));
        }
        Some(line)
    }

    /// The development reset (the title's RESET dati): no achievements, the APC alone.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// A hull's name without the data (for the achievements' lines).
pub fn hull_name(id: &str) -> &'static str {
    match id {
        "apc" => "APC modulare",
        "light" => "Carro leggero",
        "mbt" => "Carro da battaglia",
        "mech" => "Mech bipede",
        "hovertank" => "Hovertank d'assalto",
        "carro_modulare" => "Carro modulare",
        _ => "?",
    }
}

/// The achievements a run's state has earned (`checkAch`): the stage reached, the technicals destroyed and the camps
/// cleared in the run, whether it won.
pub fn earned(sector: u32, techs: u32, camps: u32, won: bool) -> Vec<&'static str> {
    let mut v = Vec::new();
    if sector >= 4 {
        v.push("sector4");
    }
    if techs >= 6 {
        v.push("techs");
    }
    if won {
        v.push("win");
    }
    if camps >= 6 {
        v.push("camps");
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_apc_is_open_at_first_and_an_achievement_opens_its_hull_once() {
        let mut m = Meta::default();
        assert!(m.open("apc") && !m.open("light") && !m.open("mbt"));
        assert_eq!(m.grant("sector4").as_deref(), Some("Achievement: Oltre metà strada! Sbloccato: Carro leggero!"));
        assert!(m.open("light"));
        assert_eq!(m.grant("sector4"), None, "once ever");
        assert_eq!(m.grant("techs").as_deref(), Some("Achievement: Sfasciatecniche!"), "the light hull was open already");
        m.reset();
        assert_eq!(m, Meta::default());
    }

    #[test]
    fn open_all_opens_every_hull_once() {
        let mut m = Meta::default();
        m.open_all(&HULL_IDS);
        m.open_all(&HULL_IDS);
        assert!(HULL_IDS.iter().all(|h| m.open(h)));
        assert_eq!(m.unlocked.len(), HULL_IDS.len(), "no hull twice");
    }

    #[test]
    fn a_run_earns_by_its_stage_kills_camps_and_end() {
        assert!(earned(3, 5, 5, false).is_empty());
        assert_eq!(earned(4, 6, 6, true), vec!["sector4", "techs", "win", "camps"]);
    }

    #[test]
    fn the_description_is_cut_at_each_full_stop() {
        assert_eq!(split_desc("Veloce, corazza leggera. Cannoncino 25mm + coass. 4 sistemi avanzati."), ["Veloce, corazza leggera.", "Cannoncino 25mm + coass.", "4 sistemi avanzati."]);
    }
}
