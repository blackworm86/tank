//! The game's data as shipped (ADR-0002): every pack of `data/` loads and passes the schema, with no warning, and the
//! entries the port uses are there.

use std::path::PathBuf;

use rustline::content::data::load;

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")
}

#[test]
fn the_whole_base_loads_and_passes_the_schema_without_warnings() {
    let (c, r) = load(&data_dir()).unwrap_or_else(|r| panic!("data/ refused:\n{r}"));
    assert!(r.warnings.is_empty(), "{:#?}", r.warnings);
    assert_eq!(c.packs.first().map(|p| p.id.as_str()), Some("base"));
    // What tools/balance/validate.py counts on the same files.
    for (kind, at_least) in [("unit", 30), ("weapon", 35), ("armour", 10), ("round", 4), ("job", 5), ("system", 20)] {
        let n = c.of_kind(kind).count();
        assert!(n >= at_least, "{kind}: {n} entries");
    }
    assert!(c.rules.len() >= 20, "{} rule areas", c.rules.len());
    assert!(c.texts.len() >= 200, "{} texts", c.texts.len());
}

#[test]
fn the_entries_name_each_other_and_the_raiders_rifle_is_one() {
    let (c, _) = load(&data_dir()).expect("data/ loads");
    let r = c.entry("unit", "r_rifle").expect("[unit.r_rifle]");
    let w = r.text("weapon").expect("its weapon");
    let weapon = c.entry("weapon", w).expect("the weapon it names");
    assert!(weapon.num("range_m").is_some_and(|m| m > 0.0), "a range");
    assert!(c.text("unit.rifle.name").is_some(), "names in the locale");
}

/// The shipped config/game.toml, read with data/.
fn shipped() -> (String, rustline::content::data::Content) {
    // Line ends as git on Windows writes them (CRLF) or not: the tests below edit the text by its lines.
    let text = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).unwrap().replace("\r\n", "\n");
    (text, load(&data_dir()).expect("data/ loads").0)
}

#[test]
fn the_roles_and_rounds_built_from_data_are_the_ones_the_port_played_with() {
    let (text, c) = shipped();
    let cfg = rustline::config::GameConfig::from_toml_str(&text, "game.toml", &c).expect("the config with data/");
    // The [[role]] and [[shell]] config/game.toml held until D3 (2026-12-02); damage x10/3 since production/piano-armi.md step A.
    let roles: Vec<(&str, f32, f32, f32, f32, f32, u32)> = cfg
        .role
        .iter()
        .map(|r| (r.id.as_str(), r.speed_k, r.range_m, r.damage, r.rate_s, r.acc, r.color))
        .collect();
    let was = [
        ("rifle", 1.0, 22.0, 20.0, 1.2, 0.5, 0x5b6b3a),
        ("mg", 0.85, 25.0, 13.3, 0.16, 0.3, 0x4b5732),
        ("scout", 1.25, 20.9, 17.0, 1.2, 0.5, 0x6f7d4a),
        ("r_rifle", 0.92, 20.9, 20.0, 1.4, 0.4, 0x7a4a32),
    ];
    // the four the port played with first; the Horde's trades follow them (P15, crate::horde::trades), then our
    // soldiers' other jobs (js/systems/jobs.js) and the refugee we escort (unit.civ, js missions.js escort)
    assert_eq!(roles.len(), was.len() + 15);
    assert_eq!(
        roles[was.len()..].iter().map(|r| r.0).collect::<Vec<_>>(),
        ["r_mg", "r_rpg", "r_bomber", "r_sniper", "r_mortar", "r_flame", "r_rabble", "dog", "recruit", "medic", "eng", "radio", "sniper", "at", "civ"]
    );
    for (got, want) in roles.iter().zip(was) {
        assert_eq!((got.0, got.6), (want.0, want.6));
        for (a, b) in [(got.1, want.1), (got.2, want.2), (got.3, want.3), (got.4, want.4), (got.5, want.5)] {
            assert!((a - b).abs() < 1e-5, "{}: {a} vs {b}", got.0);
        }
    }
    let shells: Vec<(&str, &str, f32, f32, bool, f32, f32)> =
        cfg.shell.iter().map(|s| (s.short.as_str(), s.id.as_str(), s.ground_k, s.bld_k, s.pierce, s.rack_share, s.fire_k)).collect();
    assert_eq!(
        shells,
        // the four Colpi (design/carro.md decision 5) with the COLPI sheet's walls (production/piano-armi.md step C)
        [
            ("AP", "ap", 0.35, 0.7, true, 0.3, 0.0),
            ("HEAT", "heat", 0.5, 0.8, false, 0.3, 0.0),
            ("FRAG", "frag", 0.3, 1.5, false, 0.2, 0.0),
            ("INC", "inc", 0.25, 0.5, false, 0.2, 0.9)
        ]
    );
    assert_eq!(cfg.ai.suspect_s, 12.0, "the port's value, written in data/ over the JS's 10");
}

#[test]
fn a_rule_in_both_places_or_missing_from_data_is_an_error_that_names_it() {
    let (text, mut c) = shipped();
    let both = text.replace("[combat]\n", "[combat]\nnear_k = 1.0\n");
    let e = rustline::config::GameConfig::from_toml_str(&both, "game.toml", &c).unwrap_err().to_string();
    assert!(e.contains("combat.near_k è sia in config/game.toml sia in data/ (rules.combat.hit_near_k)"), "{e}");
    c.rules.get_mut("ai").unwrap().remove("sup_near");
    let e = rustline::config::GameConfig::from_toml_str(&text, "game.toml", &c).unwrap_err().to_string();
    assert!(e.contains("manca rules.ai.sup_near in data/ (serve a ai.sup.near_m)"), "{e}");
}
