//! What the campaign reads from `data/` (ADR-0002): its rules (`rules/campaign.toml`, `rules/economy.toml`,
//! `rules/factions.toml`), the lands (`lands.toml`), the missions (`missions.toml`), the factions (`factions.toml`) and
//! their names in the language.
//!
//! The campaign's code holds no number: a [`Catalog`] is built from the [`Content`] once and handed to every rule.

use std::collections::BTreeMap;

use crate::content::data::Content;

/// A geography and the ones it may pair with (`geo.<id>.pairs_only`; empty: any).
#[derive(Clone, Debug, PartialEq)]
pub struct Geo {
    /// Its id.
    pub id: String,
    /// The ids it pairs with as a second geography; empty: any.
    pub pairs_only: Vec<String>,
}

/// A mission's registry entry (js/campaign.js `MISSIONS`, filled by missions.js).
#[derive(Clone, Debug, PartialEq)]
pub struct MissionDef {
    /// Its id.
    pub id: String,
    /// Its chance in [`pick_mission`](super::region::pick_mission).
    pub w: f64,
    /// Before this column it is `instead`.
    pub min_col: u8,
    /// See `min_col`.
    pub instead: Option<String>,
    /// Picked when the chances run out.
    pub fallback: bool,
    /// Done from the start.
    pub starts_done: bool,
    /// Only the exit lets the tank leave.
    pub exit_only: bool,
}

/// Everything the campaign reads from `data/`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Catalog {
    /// The numbers, by `area.key` (`campaign.region_sectors`, `economy.start_scrap`, ...).
    pub rules: BTreeMap<String, f64>,
    /// The biomes, layouts, geographies and shapes, by id.
    pub biomes: Vec<String>,
    /// See `biomes`.
    pub layouts: Vec<String>,
    /// See `biomes`.
    pub geos: Vec<Geo>,
    /// See `biomes`.
    pub shapes: Vec<String>,
    /// The missions.
    pub missions: Vec<MissionDef>,
    /// The factions besides the Horde, in the JS's order (js/factions.js `FACTION_IDS`) when the data have them all.
    pub factions: Vec<String>,
    /// The texts of the language, by key.
    pub texts: BTreeMap<String, String>,
    /// Each faction's colour (`faction.<id>.colour`), by `faction.id`; its colour on the dark panels
    /// (`faction.<id>.ui_colour`) by `faction.id.ui`.
    pub colours: BTreeMap<String, String>,
    /// Each faction's enemies (`faction.<id>.foes`, design/fazioni.md 2.1): the rule of the third passes only between
    /// them.
    pub foes: BTreeMap<String, Vec<String>>,
    /// Each faction's armed men and its people who do not fight (`faction.<id>.militia`, `.civil`, design/fazioni.md
    /// 3), roles by id.
    pub militia: BTreeMap<String, (Vec<String>, Vec<String>)>,
    /// Each faction's men's clothes (`faction.<id>.wear`, design/fazioni.md 5): a model material's name to its colour.
    pub wear: BTreeMap<String, BTreeMap<String, u32>>,
    /// The factions with no zone that travel the roads (`faction.<id>.roams`, the army, design/fazioni.md 3.6) and the
    /// share of the sectors where one of their patrols is on the road (`.patrol_p`).
    pub rovers: BTreeMap<String, f64>,
    /// Each faction's reputation with the tank as a run starts (`faction.<id>.rep_start`, design/fazioni.md 8): only
    /// the ones not 0.
    pub rep_start: BTreeMap<String, i32>,
    /// A unit's cost in scrap (`unit.<id>.cost`).
    pub costs: BTreeMap<String, f64>,
    /// The units that are vehicles (`unit.<id>.vehicle`).
    pub vehicles: std::collections::BTreeSet<String>,
    /// The doctrines (`doctrine.<id>`: the qualities a faction fields and its shift on the roll), js/systems/doctrine.js.
    pub doctrines: BTreeMap<String, Doctrine>,
    /// The schede (`scheda.<id>`), in the JS's order ([`super::storylets::SCHEDA_ORDER`]), js/systems/storylets.js.
    pub schede: Vec<super::storylets::Scheda>,
    /// A main weapon's price (`weapon.<id>.cost`).
    pub weapon_costs: BTreeMap<String, f64>,
    /// The experience of each level (`rank.<n>.xp`, `rank_xp_<n>`).
    pub rank_xp: BTreeMap<u32, f64>,
    /// The trails over several sectors (`trail.<id>`), in the JS's order ([`super::trails::TRAIL_ORDER`]).
    pub trails: Vec<super::trails::TrailDef>,
    /// The Jobs' tree and levels (`job.<id>`, `rank.<n>`, `rules.progression`): the barracks offers a new Job between
    /// sectors as the field does.
    pub jobs: crate::systems::jobs::JobRules,
}

/// A doctrine (`DOCTRINE` in js/systems/doctrine.js): the qualities its groups take, `min`-`max`, and `k` added to
/// the roll.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Doctrine {
    /// See the type.
    pub min: u8,
    /// See the type.
    pub max: u8,
    /// See the type.
    pub k: i32,
}

/// The JS's order of the factions (js/factions.js): the region's panels list them so.
const FACTION_ORDER: [&str; 5] = ["mercanti", "coloni", "disertori", "culto", "ratti"];
/// The JS's registry order of the lands (js/content/base/lands.js @35266ce): the dice pick by index, so the same seed
/// rolls the same region as the prototype. Ids the JS lacks come after, alphabetically.
const BIOME_ORDER: [&str; 4] = ["desert", "forest", "ice", "ash"];
const LAYOUT_ORDER: [&str; 4] = ["wild", "rural", "villages", "city"];
const GEO_ORDER: [&str; 4] = ["ridges", "river", "plateau", "hills"];
const SHAPE_ORDER: [&str; 3] = ["open", "valley", "basin"];

/// `ids` in `order`, the unknown ones after.
fn js_order(mut ids: Vec<String>, order: &[&str]) -> Vec<String> {
    ids.sort_by_key(|f| order.iter().position(|o| o == f).unwrap_or(usize::MAX));
    ids
}

impl Catalog {
    /// The catalog of `c`. A rule area the campaign reads is taken whole.
    pub fn from_content(c: &Content) -> Self {
        let mut rules = BTreeMap::new();
        for area in ["campaign", "economy", "factions", "progression", "horde", "campaign_screen", "jobs", "tactics", "upgrades", "world"] {
            for (k, v) in c.rules.get(area).into_iter().flatten() {
                let n = match v {
                    toml::Value::Float(f) => *f,
                    toml::Value::Integer(i) => *i as f64,
                    _ => continue,
                };
                rules.insert(format!("{area}.{k}"), n);
            }
        }
        // the director's trial (2026-12-20): the round limit's switch, alone of its area (the campaign reads no other
        // `tank_weapons` rule: its `ammo_drop_*` are 0 here, as they were before the trial)
        if let Some(v) = c.rule("tank_weapons", "ammo_limited").and_then(|v| v.as_integer().map(|i| i as f64).or_else(|| v.as_float())) {
            rules.insert("tank_weapons.ammo_limited".into(), v);
        }
        let ids = |kind: &str| c.of_kind(kind).map(|(id, _)| id.clone()).collect::<Vec<_>>();
        let geos: Vec<Geo> = c
            .of_kind("geo")
            .map(|(id, e)| Geo {
                id: id.clone(),
                pairs_only: e
                    .fields
                    .get("pairs_only")
                    .and_then(toml::Value::as_array)
                    .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
                    .unwrap_or_default(),
            })
            .collect();
        let missions = c
            .of_kind("mission")
            .map(|(id, e)| MissionDef {
                id: id.clone(),
                w: e.num("w").unwrap_or(0.0),
                min_col: e.num("min_col").unwrap_or(0.0) as u8,
                instead: e.text("instead").map(str::to_owned),
                fallback: e.fields.get("fallback").and_then(toml::Value::as_bool).unwrap_or(false),
                starts_done: e.fields.get("starts_done").and_then(toml::Value::as_bool).unwrap_or(false),
                exit_only: e.fields.get("exit_only").and_then(toml::Value::as_bool).unwrap_or(false),
            })
            .collect();
        // a faction that roams has no zone on the region's map (design/fazioni.md 3.6): it is not one of the region's
        let roams = |e: &crate::content::data::Entry| e.fields.get("roams").and_then(toml::Value::as_bool) == Some(true);
        let mut factions: Vec<String> = c.of_kind("faction").filter(|(_, e)| !roams(e)).map(|(id, _)| id.clone()).collect();
        if FACTION_ORDER.iter().all(|f| factions.iter().any(|g| g == f)) {
            factions.sort_by_key(|f| FACTION_ORDER.iter().position(|o| o == f).unwrap_or(usize::MAX));
        }
        let mut colours = BTreeMap::new();
        let (mut foes, mut militia, mut wear, mut rovers, mut rep_start) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        let list = |e: &crate::content::data::Entry, k: &str| e.fields.get(k).and_then(toml::Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect::<Vec<_>>());
        for (id, e) in c.of_kind("faction") {
            if let Some(col) = e.text("colour") {
                colours.insert(format!("faction.{id}"), col.to_owned());
            }
            if let Some(col) = e.text("ui_colour") {
                colours.insert(format!("faction.{id}.ui"), col.to_owned());
            }
            foes.insert(id.clone(), list(e, "foes").unwrap_or_default());
            if let Some(men) = list(e, "militia") {
                militia.insert(id.clone(), (men, list(e, "civil").unwrap_or_default()));
            }
            if let Some(t) = e.fields.get("wear").and_then(toml::Value::as_table) {
                let hex = |v: &toml::Value| v.as_str().and_then(|s| u32::from_str_radix(s.trim_start_matches('#'), 16).ok());
                wear.insert(id.clone(), t.iter().filter_map(|(m, v)| Some((m.clone(), hex(v)?))).collect::<BTreeMap<_, _>>());
            }
            if roams(e) {
                rovers.insert(id.clone(), e.num("patrol_p").unwrap_or(0.0));
            }
            if let Some(r) = e.num("rep_start").filter(|r| *r != 0.0) {
                rep_start.insert(id.clone(), r.round().clamp(-100.0, 100.0) as i32);
            }
        }
        let costs = c.of_kind("unit").filter_map(|(id, e)| e.num("cost").map(|v| (id.clone(), v))).collect();
        let texts = c.texts.clone();
        // The lands are the map session's entries (data/base/lands.toml), rolled in the JS's registry order.
        let (biomes, layouts, mut geos, shapes) = (js_order(ids("biome"), &BIOME_ORDER), js_order(ids("layout"), &LAYOUT_ORDER), geos, js_order(ids("shape"), &SHAPE_ORDER));
        geos.sort_by_key(|g| GEO_ORDER.iter().position(|o| *o == g.id).unwrap_or(usize::MAX));
        let doctrines = c
            .of_kind("doctrine")
            .map(|(id, e)| {
                let n = |k: &str| e.num(k).unwrap_or(0.0);
                (id.clone(), Doctrine { min: n("quality_min") as u8, max: n("quality_max") as u8, k: n("k") as i32 })
            })
            .collect();
        let vehicles = c.of_kind("unit").filter(|(_, e)| e.fields.get("vehicle").and_then(toml::Value::as_bool) == Some(true)).map(|(id, _)| id.clone()).collect();
        let mut schede: Vec<super::storylets::Scheda> = c
            .of_kind("scheda")
            .filter_map(|(id, e)| super::storylets::Scheda::from_fields(id, &e.fields).map_err(|err| eprintln!("rustline campagna: {err}")).ok())
            .collect();
        schede.sort_by_key(|s| super::storylets::SCHEDA_ORDER.iter().position(|o| *o == s.id).unwrap_or(usize::MAX));
        let weapon_costs = c.of_kind("weapon").filter_map(|(id, e)| e.num("cost").map(|v| (id.clone(), v))).collect();
        let rank_xp = c.of_kind("rank").filter_map(|(id, e)| Some((id.parse().ok()?, e.num("xp")?))).collect();
        let mut trails: Vec<super::trails::TrailDef> = c
            .of_kind("trail")
            .filter_map(|(id, e)| super::trails::TrailDef::from_fields(id, &e.fields).map_err(|err| eprintln!("rustline campagna: {err}")).ok())
            .collect();
        trails.sort_by_key(|t| super::trails::TRAIL_ORDER.iter().position(|o| *o == t.id).unwrap_or(usize::MAX));
        Self {
            jobs: crate::systems::jobs::JobRules::from_content(c),
            trails,
            schede,
            weapon_costs,
            rank_xp,
            doctrines,
            vehicles,
            rules,
            biomes,
            layouts,
            geos,
            shapes,
            missions,
            factions,
            texts,
            colours,
            foes,
            militia,
            wear,
            rovers,
            rep_start,
            costs,
        }
    }

    /// The rule `area.key`; a missing one reads 0 and is reported by [`Catalog::missing`].
    pub fn r(&self, key: &str) -> f64 {
        self.rules.get(key).copied().unwrap_or(0.0)
    }

    /// True when the tank's weapons count their rounds (`tank_weapons.ammo_limited` 1, as before the director's trial
    /// of 2026-12-20); a catalogue without the rule (a test's) counts them, as before.
    pub fn counted(&self) -> bool {
        self.rules.get("tank_weapons.ammo_limited").is_none_or(|v| *v > 0.0)
    }

    /// The text `key`, or the key itself when the language has none.
    pub fn t(&self, key: &str) -> String {
        self.texts.get(key).cloned().unwrap_or_else(|| key.to_owned())
    }

    /// The rules among `keys` that `data/` does not set: a campaign started without them would play wrong.
    pub fn missing(&self, keys: &[&str]) -> Vec<String> {
        keys.iter().filter(|k| !self.rules.contains_key(**k)).map(|k| (*k).to_owned()).collect()
    }

    /// The mission `id`, if registered.
    pub fn mission(&self, id: &str) -> Option<&MissionDef> {
        self.missions.iter().find(|m| m.id == id)
    }

    /// Whether geographies `a` and `b` may be one sector's pair (js/biomes.js `geoPairs`).
    pub fn geo_pairs(&self, a: &str, b: &str) -> bool {
        let find = |id: &str| self.geos.iter().find(|g| g.id == id);
        let (Some(ga), Some(gb)) = (find(a), find(b)) else { return false };
        (ga.pairs_only.is_empty() || ga.pairs_only.iter().any(|x| x == b)) && (gb.pairs_only.is_empty() || gb.pairs_only.iter().any(|x| x == a))
    }
}

/// The rules a new campaign needs (checked when a run starts).
pub const REGION_RULES: [&str; 6] =
    ["campaign.region_sectors", "campaign.front_spare", "campaign.geo_combo", "campaign.zone_min", "campaign.horde_time", "economy.start_scrap"];

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A catalog like the base game's, built by hand so the rules' tests need no files.
    pub fn base() -> Catalog {
        let mut c = Catalog::default();
        for (k, v) in [
            ("campaign.region_sectors", 22.0),
            ("campaign.front_spare", 3.0),
            ("campaign.geo_combo", 0.4),
            ("campaign.zone_min", 3.0),
            ("campaign.horde_time", 420.0),
            ("campaign.front_caught_k", 0.5),
            ("campaign.crisis_turns", 2.0),
            ("campaign.expand_chance", 0.35),
            ("campaign.retreat_chance", 0.3),
            ("campaign.front_loss_str", 2.0),
            ("campaign.clock_base", 0.25),
            ("campaign.clock_per_str", 0.08),
            ("economy.start_scrap", 40.0),
        ] {
            c.rules.insert(k.to_owned(), v);
        }
        c.biomes = ["ash", "desert", "forest", "ice"].map(str::to_owned).to_vec();
        c.layouts = ["city", "rural", "villages", "wild"].map(str::to_owned).to_vec();
        c.geos = vec![
            Geo { id: "hills".into(), pairs_only: vec!["river".into()] },
            Geo { id: "plateau".into(), pairs_only: vec![] },
            Geo { id: "ridges".into(), pairs_only: vec![] },
            Geo { id: "river".into(), pairs_only: vec![] },
        ];
        c.shapes = ["basin", "open", "valley"].map(str::to_owned).to_vec();
        let m = |id: &str, w: f64| MissionDef { id: id.into(), w, min_col: 0, instead: None, fallback: false, starts_done: false, exit_only: false };
        c.missions = vec![
            m("camp", 0.17),
            m("rescue", 0.13),
            m("cache", 0.12),
            MissionDef { fallback: true, starts_done: true, exit_only: true, ..m("exit", 0.12) },
            MissionDef { min_col: 2, instead: Some("cache".into()), ..m("hunt", 0.10) },
            m("defend", 0.0),
        ];
        for (id, min, max, k) in [("orda", 1, 5, 0), ("ratti", 1, 3, -1), ("culto", 2, 5, 0), ("disertori", 3, 5, 1), ("milizia", 2, 3, 0)] {
            c.doctrines.insert(id.into(), Doctrine { min, max, k });
        }
        for (k, v) in [
            ("factions.rep_friend", 30.0),
            ("factions.rep_discount", 0.35),
            ("campaign.thrive_discount", 0.15),
            ("campaign.toll_k", 0.15),
            ("tactics.foe_q_up", 0.25),
            ("tactics.foe_q_down", 0.25),
            ("jobs.mor_train_rabble", 40.0),
            ("jobs.mor_train_raider", 55.0),
            ("jobs.mor_train_regular", 65.0),
            ("jobs.mor_train_elite", 75.0),
            ("jobs.mor_train_fanatic", 90.0),
            ("jobs.mor_rank_up", 8.0),
            ("jobs.foe_rank_up", 0.25),
            ("jobs.foe_rank_down", 0.25),
        ] {
            c.rules.insert(k.to_owned(), v);
        }
        c.factions = FACTION_ORDER.map(str::to_owned).to_vec();
        // the enemies of data/base/factions.toml (design/fazioni.md 2.1, D5)
        for (f, e) in [("mercanti", "coloni"), ("coloni", "mercanti"), ("disertori", "esercito"), ("culto", "ratti"), ("ratti", "culto")] {
            c.foes.insert(f.into(), vec![e.into()]);
        }
        for (f, n) in [("mercanti", "Mercanti"), ("coloni", "Coloni"), ("disertori", "Disertori"), ("culto", "Culto"), ("ratti", "Ratti")] {
            c.texts.insert(format!("faction.{f}.short"), n.into());
        }
        c
    }

    #[test]
    fn hills_pair_only_with_the_river() {
        let c = base();
        assert!(c.geo_pairs("hills", "river"));
        assert!(!c.geo_pairs("hills", "plateau"));
        assert!(c.geo_pairs("ridges", "plateau"));
    }

    #[test]
    fn the_base_data_give_a_whole_catalog() {
        let (content, _) = crate::content::data::load(std::path::Path::new("data")).expect("the base data load");
        let c = Catalog::from_content(&content);
        assert!(c.missing(&REGION_RULES).is_empty(), "{:?}", c.missing(&REGION_RULES));
        assert_eq!(c.factions, FACTION_ORDER.map(str::to_owned).to_vec());
        // the doctrines come from data/base/factions.toml
        assert_eq!(c.doctrines["disertori"], Doctrine { min: 3, max: 5, k: 1 });
        assert_eq!(c.doctrines.len(), 5);
        // the enemies and the Free Peoples' militia too (design/fazioni.md 2.1, 3.1)
        assert_eq!(c.foes["coloni"], vec!["mercanti".to_owned()]);
        assert_eq!(c.foes["disertori"], vec!["esercito".to_owned()]);
        assert_eq!(c.militia["coloni"].1, vec!["medic".to_owned()]);
        // the army roams (3.6): not one of the region's, but its patrol, colours and enemies are there
        assert!(!c.factions.iter().any(|f| f == "esercito") && c.rovers.contains_key("esercito"));
        // the run's first reputations (design/fazioni.md 8): the cult hostile to the tank, the army warm, the others 0
        assert_eq!(c.rep_start, BTreeMap::from([("culto".to_owned(), -20), ("esercito".to_owned(), 10)]));
        assert_eq!(c.foes["esercito"], vec!["disertori".to_owned()]);
        assert_eq!(c.wear["coloni"]["VC.uniform"], 0x2E63B8);
        assert_eq!(c.colours["faction.coloni"], "#2E63B8");
        assert!(c.missing(&["jobs.mor_train_regular", "jobs.mor_rank_up", "tactics.foe_q_up", "factions.rep_friend"]).is_empty());
        // the lands come from data/base/lands.toml in the JS's order, with their names and the hills' pair
        assert_eq!(c.biomes, BIOME_ORDER.map(str::to_owned).to_vec());
        assert_eq!(c.layouts, LAYOUT_ORDER.map(str::to_owned).to_vec());
        assert_eq!(c.geos.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(), GEO_ORDER.to_vec());
        assert_eq!(c.shapes, SHAPE_ORDER.map(str::to_owned).to_vec());
        assert!(c.geo_pairs("hills", "river") && !c.geo_pairs("hills", "ridges"));
        assert_eq!(c.t("biome.ash.name"), "Terre bruciate");
        assert_eq!((c.biomes.len(), c.layouts.len(), c.geos.len(), c.shapes.len()), (4, 4, 4, 3));
        assert!(c.mission("exit").is_some_and(|m| m.fallback && m.starts_done));
        assert_eq!(c.t("biome.ice.name"), "Ghiaccio");
        assert_eq!(c.costs.get("recruit"), Some(&20.0));
    }
}
