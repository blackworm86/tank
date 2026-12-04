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
    /// Each faction's colour (`faction.<id>.colour`), by `faction.id`.
    pub colours: BTreeMap<String, String>,
    /// A unit's cost in scrap (`unit.<id>.cost`).
    pub costs: BTreeMap<String, f64>,
    /// The units that are vehicles (`unit.<id>.vehicle`).
    pub vehicles: std::collections::BTreeSet<String>,
}

/// The JS's order of the factions (js/factions.js): the region's panels list them so.
const FACTION_ORDER: [&str; 5] = ["mercanti", "coloni", "disertori", "culto", "ratti"];

impl Catalog {
    /// The catalog of `c`. A rule area the campaign reads is taken whole.
    pub fn from_content(c: &Content) -> Self {
        let mut rules = BTreeMap::new();
        for area in ["campaign", "economy", "factions", "progression", "horde", "campaign_screen"] {
            for (k, v) in c.rules.get(area).into_iter().flatten() {
                let n = match v {
                    toml::Value::Float(f) => *f,
                    toml::Value::Integer(i) => *i as f64,
                    _ => continue,
                };
                rules.insert(format!("{area}.{k}"), n);
            }
        }
        let ids = |kind: &str| c.of_kind(kind).map(|(id, _)| id.clone()).collect::<Vec<_>>();
        let geos = c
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
        let mut factions = ids("faction");
        if FACTION_ORDER.iter().all(|f| factions.iter().any(|g| g == f)) {
            factions.sort_by_key(|f| FACTION_ORDER.iter().position(|o| o == f).unwrap_or(usize::MAX));
        }
        let mut colours = BTreeMap::new();
        for (id, e) in c.of_kind("faction") {
            if let Some(col) = e.text("colour") {
                colours.insert(format!("faction.{id}"), col.to_owned());
            }
        }
        let costs = c.of_kind("unit").filter_map(|(id, e)| e.num("cost").map(|v| (id.clone(), v))).collect();
        let mut texts = c.texts.clone();
        let (mut biomes, mut layouts, mut geos, mut shapes) = (ids("biome"), ids("layout"), geos, ids("shape"));
        if biomes.is_empty() {
            // The lands are the map session's entries (data/base/lands.toml, porting: mappe grandi). Until they reach
            // this branch the campaign rolls the JS's own registries (js/content/base/lands.js @35266ce).
            println!("rustline campagna: in data/ non ci sono ancora le terre (biome.*): uso quelle del JS");
            (biomes, layouts, geos, shapes) = land_fallback(&mut texts);
        }
        let vehicles = c.of_kind("unit").filter(|(_, e)| e.fields.get("vehicle").and_then(toml::Value::as_bool) == Some(true)).map(|(id, _)| id.clone()).collect();
        Self {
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
            costs,
        }
    }

    /// The rule `area.key`; a missing one reads 0 and is reported by [`Catalog::missing`].
    pub fn r(&self, key: &str) -> f64 {
        self.rules.get(key).copied().unwrap_or(0.0)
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

/// The JS's lands (js/content/base/lands.js @35266ce: ids, names, the hills' pairs), with their names put in `texts`:
/// the campaign's region until the map session's `lands.toml` is in `data/`.
#[allow(clippy::type_complexity)]
fn land_fallback(texts: &mut BTreeMap<String, String>) -> (Vec<String>, Vec<String>, Vec<Geo>, Vec<String>) {
    let mut name = |key: String, v: &str| {
        texts.entry(key).or_insert_with(|| v.to_owned());
    };
    let biomes = [("desert", "Deserto"), ("forest", "Foresta"), ("ice", "Ghiaccio"), ("ash", "Terre bruciate")];
    let layouts = [("wild", "lande aperte"), ("rural", "campagna"), ("villages", "villaggi"), ("city", "città distrutta")];
    let geos = [
        ("ridges", "creste e passi", "Creste di roccia tagliano il settore: si passa solo dai passi."),
        ("river", "fiume largo", "Un fiume largo e profondo: ponti e un guado, nient'altro."),
        ("plateau", "altipiani", "Altipiani a strapiombo: chi sta sopra vede e spara per primo."),
        ("hills", "colline", "Colline alte e valli strette."),
    ];
    let shapes = [("open", "aperta"), ("valley", "valle tra pareti di roccia"), ("basin", "conca tra le montagne")];
    for (id, n) in biomes {
        name(format!("biome.{id}.name"), n);
    }
    for (id, n) in layouts {
        name(format!("layout.{id}.name"), n);
    }
    for (id, n, b) in geos {
        name(format!("geo.{id}.name"), n);
        name(format!("geo.{id}.brief"), b);
    }
    for (id, n) in shapes {
        name(format!("shape.{id}.name"), n);
    }
    (
        biomes.map(|b| b.0.to_owned()).to_vec(),
        layouts.map(|b| b.0.to_owned()).to_vec(),
        geos.map(|g| Geo { id: g.0.to_owned(), pairs_only: if g.0 == "hills" { vec!["river".into()] } else { Vec::new() } }).to_vec(),
        shapes.map(|b| b.0.to_owned()).to_vec(),
    )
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
        c.factions = FACTION_ORDER.map(str::to_owned).to_vec();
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
        assert_eq!((c.biomes.len(), c.layouts.len(), c.geos.len(), c.shapes.len()), (4, 4, 4, 3));
        assert!(c.mission("exit").is_some_and(|m| m.fallback && m.starts_done));
        assert_eq!(c.t("biome.ice.name"), "Ghiaccio");
        assert_eq!(c.costs.get("recruit"), Some(&20.0));
    }
}
