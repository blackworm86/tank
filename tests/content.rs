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
