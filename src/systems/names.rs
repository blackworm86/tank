//! Our soldiers' names (the expanded card, design/interfaccia-v01.md): a first name by the sex of his portrait's head
//! and a surname, drawn from his portrait's seed out of `data/base/names.toml` (`[names.male]`, `[names.female]`,
//! `[names.surname]`). No first name and no surname is given twice among the names already taken while the lists
//! last; then only the whole name is kept apart. Only our men are named; a campaign keeps the name in its save
//! ([`crate::campaign::run::CarryMan::name`]), the same man the same name from sector to sector.

use std::collections::HashSet;

use bevy::prelude::*;

use super::infantry::{Infantry, Side};
use crate::content::data::Content;
use crate::presentation::portrait::{Kit, PortraitCfg, choose};

/// The lists the names are drawn from.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct NameLists {
    /// First names for a man.
    pub male: Vec<String>,
    /// First names for a woman.
    pub female: Vec<String>,
    /// Surnames.
    pub surname: Vec<String>,
}

impl NameLists {
    /// The lists of the game's data (`[names.<male|female|surname>] list`); empty where a list is missing.
    pub fn from_content(c: &Content) -> Self {
        let list = |id: &str| -> Vec<String> {
            c.entry("names", id)
                .and_then(|e| e.fields.get("list"))
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_owned)).collect())
                .unwrap_or_default()
        };
        Self { male: list("male"), female: list("female"), surname: list("surname") }
    }
}

/// The sex of the head the portrait of seed `face` is drawn with (design/ritratti.md §6): true for a woman.
pub fn female(face: u64) -> bool {
    let r = choose(face, Kit::builtin(), PortraitCfg::builtin());
    Kit::builtin().items[r.head].sex.as_deref() == Some("F")
}

/// The first name and the surname of a whole name ("Mira Okafor").
fn parts(name: &str) -> (&str, &str) {
    name.split_once(' ').unwrap_or((name, ""))
}

/// The next number of a seed's sequence (splitmix64): the same seed, the same names.
fn next(s: &mut u64) -> u64 {
    *s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *s;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The name of the man of portrait seed `face`, a woman's first name if `female`, none of `taken`'s first names and
/// surnames while the lists hold one; then a whole name not taken; then, the lists spent, his name with a number.
/// Empty lists give "Soldato".
///
/// ```
/// use rustline::systems::names::{NameLists, draw};
/// let l = NameLists { male: vec!["Ivo".into(), "Teo".into()], female: vec!["Mira".into()], surname: vec!["Novak".into(), "Sato".into()] };
/// let a = draw(7, false, &l, &[]);
/// let b = draw(9, false, &l, &[a.as_str()]);
/// assert_ne!(a.split(' ').next(), b.split(' ').next());
/// assert_eq!(draw(7, true, &l, &[]).split(' ').next(), Some("Mira"));
/// ```
pub fn draw(face: u64, female: bool, lists: &NameLists, taken: &[&str]) -> String {
    let firsts = if female { &lists.female } else { &lists.male };
    if firsts.is_empty() || lists.surname.is_empty() {
        return "Soldato".into();
    }
    let used_first: HashSet<&str> = taken.iter().map(|t| parts(t).0).collect();
    let used_last: HashSet<&str> = taken.iter().map(|t| parts(t).1).collect();
    let whole: HashSet<&str> = taken.iter().copied().collect();
    // the lists in the seed's order: the first fit is his
    let order = |n: usize, s: &mut u64| -> Vec<usize> {
        let mut v: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            v.swap(i, (next(s) % (i as u64 + 1)) as usize);
        }
        v
    };
    let mut s = face ^ 0x4E41_4D45;
    let (fo, lo) = (order(firsts.len(), &mut s), order(lists.surname.len(), &mut s));
    let first = fo.iter().map(|&i| firsts[i].as_str()).find(|f| !used_first.contains(f));
    let last = lo.iter().map(|&i| lists.surname[i].as_str()).find(|l| !used_last.contains(l));
    if let (Some(f), Some(l)) = (first, last) {
        return format!("{f} {l}");
    }
    for &i in &fo {
        for &j in &lo {
            let n = format!("{} {}", firsts[i], lists.surname[j]);
            if !whole.contains(n.as_str()) {
                return n;
            }
        }
    }
    let base = format!("{} {}", firsts[fo[0]], lists.surname[lo[0]]);
    (2..).map(|k| format!("{base} {k}")).find(|n| !whole.contains(n.as_str())).unwrap_or(base)
}

/// Names taken outside the field (a campaign's roster), kept apart from those the field gives.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct TakenNames(pub Vec<String>);

/// Names each man of ours on the field who has none yet (a new man, a man of an old save), by his portrait, apart
/// from the names of the field and of [`TakenNames`].
pub fn name_our_men(content: Option<Res<Content>>, mut lists: Local<Option<NameLists>>, taken: Option<Res<TakenNames>>, inf: Option<ResMut<Infantry>>) {
    let Some(mut inf) = inf else { return };
    let ours = |q: &super::infantry::Squad| q.side == Side::Player && !q.ward;
    if !inf.squads.iter().filter(|q| ours(q)).flat_map(|q| &q.soldiers).any(|m| m.name.is_empty()) {
        return;
    }
    let Some(c) = content else { return };
    let lists = lists.get_or_insert_with(|| NameLists::from_content(&c));
    let mut names: Vec<String> = taken.map(|t| t.0.clone()).unwrap_or_default();
    names.extend(inf.squads.iter().filter(|q| ours(q)).flat_map(|q| &q.soldiers).filter(|m| !m.name.is_empty()).map(|m| m.name.clone()));
    for q in inf.squads.iter_mut().filter(|q| q.side == Side::Player && !q.ward) {
        for m in q.soldiers.iter_mut().filter(|m| m.name.is_empty()) {
            let refs: Vec<&str> = names.iter().map(String::as_str).collect();
            m.name = draw(m.face, female(m.face), lists, &refs);
            names.push(m.name.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lists() -> NameLists {
        let t = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/data/base/names.toml")).unwrap();
        let v: toml::Table = toml::from_str(&t).unwrap();
        let l = |id: &str| v["names"][id]["list"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_owned()).collect();
        NameLists { male: l("male"), female: l("female"), surname: l("surname") }
    }

    #[test]
    fn a_campaigns_forty_men_share_no_first_name_and_no_surname() {
        let l = lists();
        let mut taken: Vec<String> = Vec::new();
        for k in 0..40u64 {
            let face = crate::presentation::portrait::face_seed(&[0xFACE, 1, k / 4, k % 4]);
            let refs: Vec<&str> = taken.iter().map(String::as_str).collect();
            let n = draw(face, female(face), &l, &refs);
            let (f, s) = parts(&n);
            assert!(taken.iter().all(|t| parts(t).0 != f && parts(t).1 != s), "{n} ripete un nome o un cognome di {taken:?}");
            taken.push(n);
        }
    }

    #[test]
    fn the_first_name_follows_the_sex_of_the_portraits_head() {
        let l = lists();
        let (mut men, mut women) = (0, 0);
        for k in 0..200u64 {
            let face = crate::presentation::portrait::face_seed(&[0xFACE, 3, k]);
            let n = draw(face, female(face), &l, &[]);
            let first = parts(&n).0.to_owned();
            if female(face) {
                women += 1;
                assert!(l.female.contains(&first), "{n}: il ritratto è di donna");
            } else {
                men += 1;
                assert!(l.male.contains(&first), "{n}: il ritratto è di uomo");
            }
        }
        assert!(men > 0 && women > 0, "{men} uomini, {women} donne");
    }

    #[test]
    fn the_same_seed_gives_the_same_name_and_the_lists_spent_still_give_one_apart() {
        let l = NameLists { male: vec!["Ivo".into()], female: vec!["Mira".into()], surname: vec!["Novak".into()] };
        assert_eq!(draw(5, false, &l, &[]), draw(5, false, &l, &[]));
        let a = draw(5, false, &l, &[]);
        let b = draw(6, false, &l, &[a.as_str()]);
        assert_ne!(a, b);
        assert_ne!(draw(7, false, &l, &[a.as_str(), b.as_str()]), b);
    }

    #[test]
    fn the_lists_share_no_name_between_first_names_and_surnames() {
        let l = lists();
        for s in &l.surname {
            assert!(!l.male.contains(s) && !l.female.contains(s), "{s} è nome e cognome");
        }
        assert!(l.male.len() >= 40 && l.female.len() >= 40 && l.surname.len() >= 80);
    }
}
