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
    // Aim since the balance's step 3 (design/bilanciamento.md, 2026-12-17): our rifle 0.5 -> 0.53, the raider's 0.4 -> 0.36;
    // the raider's 0.37 since step 5.
    let roles: Vec<(&str, f32, f32, f32, f32, f32, u32)> = cfg
        .role
        .iter()
        .map(|r| (r.id.as_str(), r.speed_k, r.range_m, r.damage, r.rate_s, r.acc, r.color))
        .collect();
    let was = [
        ("rifle", 1.0, 22.0, 20.0, 1.2, 0.53, 0x5b6b3a),
        ("mg", 0.85, 25.0, 13.3, 0.16, 0.3, 0x4b5732),
        ("scout", 1.25, 20.9, 17.0, 1.2, 0.5, 0x6f7d4a),
        ("r_rifle", 0.92, 20.9, 20.0, 1.4, 0.37, 0x7a4a32),
    ];
    // the four the port played with first; the Horde's trades follow them (P15, crate::horde::trades), then our
    // soldiers' other jobs (js/systems/jobs.js) and the refugee we escort (unit.civ, js missions.js escort)
    // ... then the Horde's engineer (design/ia-generale.md §2.9), and last the Desert Rats' super specialists in our
    // squads (design/ratti-nuove-unita.md §2), so that no older role's number moves
    assert_eq!(roles.len(), was.len() + 18);
    assert_eq!(
        roles[was.len()..].iter().map(|r| r.0).collect::<Vec<_>>(),
        ["r_mg", "r_rpg", "r_bomber", "r_sniper", "r_mortar", "r_flame", "r_rabble", "dog", "recruit", "medic", "eng", "radio", "sniper", "at", "civ", "r_eng", "exo", "cloak"]
    );
    for (got, want) in roles.iter().zip(was) {
        assert_eq!((got.0, got.6), (want.0, want.6));
        for (a, b) in [(got.1, want.1), (got.2, want.2), (got.3, want.3), (got.4, want.4), (got.5, want.5)] {
            assert!((a - b).abs() < 1e-5, "{}: {a} vs {b}", got.0);
        }
    }
    let shells: Vec<(&str, &str, f32, f32, bool, f32, f32)> =
        cfg.shell.iter().map(|s| (s.short.as_str(), s.id.as_str(), s.fill, s.frag, s.pierce, s.rack_share, s.fire_k)).collect();
    assert_eq!(
        shells,
        // the four Colpi (design/carro.md decision 5) with their charges and fragments (production/piano-armi.md C2)
        [
            ("AP", "ap", 0.01, 0.0, true, 0.3, 0.0),
            ("HEAT", "heat", 0.04, 0.0, false, 0.3, 0.0),
            ("FRAG", "frag", 0.15, 1.0, false, 0.2, 0.0),
            ("INC", "inc", 0.05, 0.0, false, 0.2, 0.9)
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

/// The `[ai]` rules nothing reads yet, kept in data/ for the record: the switch of the band AI, and three of the
/// suppression meter's gains (a fire's, a blast's, the rank's) that the port never wired.
const UNUSED_AI_RULES: &[&str] = &["ai_band", "sup_fire", "sup_frag", "sup_rank_k"];

#[test]
fn every_ai_rule_in_the_data_is_linked_or_listed_as_unused() {
    use rustline::content::rules_map::{LINKS, Src};
    let (c, _) = load(&data_dir()).expect("data/ loads");
    let mut linked: Vec<String> = Vec::new();
    for (_, src) in LINKS {
        match src {
            Src::Rule(p) => linked.push((*p).to_owned()),
            Src::Rules(ps) => linked.extend(ps.iter().map(|p| (*p).to_owned())),
            Src::Entry(_) => {}
        }
    }
    // the hulls' turn rates are read by name (`hull_turn_<id>`, src/systems/transport.rs, src/horde)
    let read_by_name = |k: &str| k.starts_with("hull_turn_");
    let orphans: Vec<&String> = c.rules["ai"]
        .keys()
        .filter(|k| !linked.contains(&format!("ai.{k}")) && !UNUSED_AI_RULES.contains(&k.as_str()) && !read_by_name(k))
        .collect();
    assert!(orphans.is_empty(), "rules.ai keys that nothing links: {orphans:?}");
    for k in UNUSED_AI_RULES {
        assert!(c.rule("ai", k).is_some(), "{k} is listed as unused but is not in data/");
    }
}

#[test]
fn the_shipped_config_carries_the_perception_and_command_sections_of_the_design() {
    // Arrange: design/percezione-informazione.md §9, as the director approved it.
    let (text, c) = shipped();
    // Act
    let cfg = rustline::config::GameConfig::from_toml_str(&text, "game.toml", &c).expect("the config with data/");
    let (p, k) = (&cfg.ai.perception, &cfg.ai.command);
    // Assert
    assert_eq!([p.fov_march, p.fov_rest, p.fov_search, p.fov_fight, p.fov_retreat, p.fov_ambush], [120.0, 120.0, 180.0, 180.0, 120.0, 180.0]);
    assert_eq!((p.scan_rest_s, p.scan_search_s, p.scan_search_deg, p.touch_m), (20.0, 8.0, 60.0, 4.0));
    assert_eq!((p.hide_see_k, p.hide_see_scout_k, p.hide_still_s), (0.33, 0.66, 2.0));
    assert_eq!((p.hear_rifle_m, p.hear_rifle_err_m, p.hear_steps_err_m, p.hear_voice_m), (40.0, 8.0, 4.0, 25.0));
    assert_eq!(p.hear_steps_m, [25.0, 12.0, 6.0, 2.0]);
    assert_eq!((p.notice_base_s, p.notice_near_k, p.notice_min_rate, p.notice_decay, p.notice_hold_s), (6.0, 6.0, 2.0, 10.0, 1.0));
    assert_eq!((p.notice_sus, p.notice_sus_err_m, p.notice_storm_k), (35.0, 6.0, 0.5));
    assert_eq!(p.notice_pace_k, [2.0, 1.0, 0.5, 0.25]);
    assert_eq!(p.notice_still_k, [0.6, 0.6, 0.3, 0.12]);
    assert_eq!(p.notice_cover_k, [1.0, 0.7, 0.5, 0.3]);
    assert_eq!(p.notice_target_k, [1.0, 0.5, 0.25, 0.75, 3.0, 4.0]);
    assert_eq!(p.notice_alert_k, [1.0, 1.5, 2.0]);
    assert_eq!((p.report_s, p.report_err_m, p.report_keep_s, p.runner_err_m, p.runner_pin_s, p.order_s), (8.0, 10.0, 30.0, 15.0, 10.0, 3.0));
    assert_eq!((p.hit_err_m, p.sniper_dir_err_deg, p.sniper_quiet_m), (12.0, 20.0, 30.0));
    assert_eq!((p.sniper_sight_m, p.veh_sight_m, p.high_max_m), (55.0, 38.0, 12.0));
    assert_eq!(k.radio_share, [0.25, 0.40, 0.55, 0.70, 0.85]);
    assert_eq!(k.think_s, [10.0, 8.0, 6.0, 4.0, 3.0], "design/ia-generale.md 2.7");
    assert_eq!(k.orders, [1, 2, 3, 4, 5]);
    assert_eq!(k.reserve, [0.0, 0.15, 0.20, 0.25, 0.30]);
    assert_eq!(k.checkin_s, [0.0, 0.0, 60.0, 45.0, 30.0]);
    // the crisis at 40% of the men lost (design/ia-generale.md §2.2; it was 0.5)
    assert_eq!((k.fallback_loss, k.break_m, k.calm_s, k.flank_after_s), (0.4, 30.0, 60.0, 20.0));
    assert_eq!((k.intercept_m, k.intercept_scout_m, k.intercept_err_m, k.bearing_err_deg), (120.0, 60.0, 10.0, 15.0));
    assert_eq!(cfg.infantry.pace_k, [1.0, 0.6, 0.35, 0.2]);
    assert_eq!(cfg.ai_view.ghost_s, 30.0);
}
