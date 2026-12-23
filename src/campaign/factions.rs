//! The factions' standing with the tank and what it does (js/factions.js @35266ce: `rep`, `addRep`, `repLabel`,
//! `fprice`, `setupFactions`, `factionAttack`).
//!
//! A faction's standing runs -100..100 for the whole campaign; from `rep_friend` up they are friends, from minus it
//! enemies. A change passes a third of itself, reversed, to the faction's enemies (the rule of the third,
//! `faction.<id>.foes`, design/fazioni.md 2.1: only between enemies), and turning on friends is a deed ("tradimenti"). Prices bend with it. Entering a sector,
//! the SITREP names who holds it and how they stand; where they are hostile, their armed men come for the tank.

use super::{
    catalog::Catalog,
    region::{Camp, Node},
    territory::{add_deed, fac_str, foes_of, settle_state},
};

/// Faction `f`'s standing, -100..100.
pub fn rep(c: &Camp, f: &str) -> i32 {
    c.rep.get(f).copied().unwrap_or(0)
}

/// "amici", "ostili" or "neutrali" (`repLabel`).
pub fn rep_label(cat: &Catalog, c: &Camp, f: &str) -> &'static str {
    let r = f64::from(rep(c, f));
    let friend = cat.r("factions.rep_friend");
    if r >= friend {
        "amici"
    } else if r <= -friend {
        "ostili"
    } else {
        "neutrali"
    }
}

/// Changes `f`'s standing by `d` (`addRep`), within -100..100: the radio's lines (who, what) in `out`. With `spread`,
/// a third against it goes to its enemies (design/fazioni.md 2.1, D5: nothing to anyone else), and a blow of 20 or
/// more to friends is a betrayal.
pub fn add_rep(cat: &Catalog, c: &mut Camp, f: &str, d: i32, spread: bool, out: &mut Vec<(String, String)>) {
    let was = rep_label(cat, c, f);
    let v = (rep(c, f) + d).clamp(-100, 100);
    c.rep.insert(f.to_owned(), v);
    let now = rep_label(cat, c, f);
    let turn = if now == was { ".".to_owned() } else { format!(": ora siamo {now}.") };
    out.push((cat.t(&format!("faction.{f}.short")), format!("Reputazione {}{d} ({v}, {now}){turn}", if d > 0 { "+" } else { "" })));
    if !spread {
        return;
    }
    if was == "amici" && d <= -20 {
        add_deed(c, "tradimenti", 1);
    }
    for g in foes_of(cat, f).iter().filter(|g| cat.factions.contains(g)) {
        let share = -d / 3;
        if share != 0 {
            add_rep(cat, c, g, share, false, out);
        }
    }
}

/// A price of `base` scrap at faction `f`'s, in sector `n` (`fprice`): friends pay up to `rep_discount` less, enemies
/// as much more; a thriving settlement of theirs `thrive_discount` less; on the great road the merchants hold (`toll`),
/// `toll_k` more, or less for their friends; the merchants' own lower for a caravan of theirs seen through
/// ([`super::factobj::hooks::merchants_k`]).
pub fn fprice(cat: &Catalog, c: &Camp, n: &Node, f: &str, base: i64) -> i64 {
    let thrive = if n.faction.as_deref() == Some(f) && n.st.as_deref() == Some("fiorente") { 1.0 - cat.r("campaign.thrive_discount") } else { 1.0 };
    let toll = if c.toll && n.road {
        if rep_label(cat, c, "mercanti") == "amici" { 1.0 - cat.r("campaign.toll_k") } else { 1.0 + cat.r("campaign.toll_k") }
    } else {
        1.0
    };
    let k = (f64::from(rep(c, f)) / 100.0).clamp(-1.0, 1.0);
    (base as f64 * (1.0 - k * cat.r("factions.rep_discount")) * thrive * toll * super::factobj::hooks::merchants_k(cat, c, f)).round() as i64
}

/// The SITREP of the sector's holder, entering it (`setupFactions`): whose zone, how they stand, the settlement and
/// the faction's strength, what the place is; an occupied one says whose it was. `None` with no holder or in the
/// army's camp.
pub fn zone_sitrep(cat: &Catalog, c: &Camp, n: &Node) -> Option<Vec<String>> {
    let f = n.faction.as_deref()?;
    if n.fin {
        return None;
    }
    let st = n.st.as_deref().filter(|s| *s != "tranquillo").and_then(settle_state).map(|s| format!(", insediamento {}", s.0)).unwrap_or_default();
    let of = match f {
        "culto" => "del ",
        _ => "dei ",
    };
    let mut out = vec![format!(
        "Zona {of}{} ({}{st}, forza {}): {}.",
        cat.t(&format!("faction.{f}.name")),
        rep_label(cat, c, f),
        fac_str(c, f),
        cat.t(&format!("faction.{f}.place"))
    )];
    if n.st.as_deref() == Some("occupato")
        && let Some(o) = &n.orig
    {
        out.push(format!("Era dei {}: i {} l'hanno preso, i vecchi abitanti sono profughi.", cat.t(&format!("faction.{o}.short")), cat.t(&format!("faction.{f}.short"))));
    }
    Some(out)
}

/// The armed welcome of a hostile holder (`factionAttack` from `setupFactions`): how many men (`men` and the
/// faction's strength) and their tier (the column, the deserters one higher, a strong faction one higher).
pub fn attack_size(c: &Camp, n: &Node, f: &str, men: i32) -> (usize, u8) {
    let s5 = fac_str(c, f);
    let men = (men + s5 - 3).max(2) as usize;
    let tier = (1 + i32::from(n.col >> 1) + i32::from(f == "disertori") + i32::from(s5 >= 4)).min(3) as u8;
    (men, tier)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::{catalog::tests::base, region::Camp};

    fn camp() -> Camp {
        Camp::new(&base(), 11)
    }

    #[test]
    fn standing_changes_pass_a_third_on_and_turn_friends_into_foes() {
        let cat = base();
        let mut c = camp();
        c.rep.clear();
        let mut out = Vec::new();
        add_rep(&cat, &mut c, "mercanti", 30, true, &mut out);
        assert_eq!(rep_label(&cat, &c, "mercanti"), "amici");
        assert_eq!(rep(&c, "coloni"), -10, "their enemies a third against (design/fazioni.md 2.1, D5)");
        assert_eq!(rep(&c, "disertori"), 0, "the others nothing: the deserters are scorned, not enemies");
        assert_eq!(out.len(), 2);
        assert!(out[0].1.ends_with("ora siamo amici."), "{}", out[0].1);
        add_rep(&cat, &mut c, "mercanti", -200, true, &mut out);
        assert_eq!(rep(&c, "mercanti"), -100, "never under -100");
        assert_eq!(c.deeds.get("tradimenti"), Some(&1), "turning on friends");
        let before = rep(&c, "coloni");
        add_rep(&cat, &mut c, "coloni", 9, false, &mut out);
        assert_eq!(rep(&c, "mercanti"), -100, "a share passed on does not pass on again");
        assert_eq!(rep(&c, "coloni"), before + 9);
        add_rep(&cat, &mut c, "disertori", 30, true, &mut out);
        assert_eq!(rep(&c, "disertori"), 30, "the deserters' enemy is the army, no faction of the map: nothing passes");
    }

    #[test]
    fn prices_bend_with_standing_a_thriving_settlement_and_the_toll() {
        let cat = base();
        let mut c = camp();
        c.rep.clear();
        c.toll = false;
        let mut n = c.nodes[1].clone();
        n.faction = Some("coloni".into());
        n.road = false;
        n.st = None;
        assert_eq!(fprice(&cat, &c, &n, "coloni", 100), 100);
        c.rep.insert("coloni".into(), 100);
        assert_eq!(fprice(&cat, &c, &n, "coloni", 100), 65, "friends at full: rep_discount less");
        c.rep.insert("coloni".into(), -100);
        assert_eq!(fprice(&cat, &c, &n, "coloni", 100), 135);
        c.rep.insert("coloni".into(), 0);
        n.st = Some("fiorente".into());
        assert_eq!(fprice(&cat, &c, &n, "coloni", 100), 85, "a thriving settlement");
        n.st = None;
        n.road = true;
        c.toll = true;
        assert_eq!(fprice(&cat, &c, &n, "coloni", 100), 115, "the merchants' toll on the great road");
        c.rep.insert("mercanti".into(), 50);
        assert_eq!(fprice(&cat, &c, &n, "coloni", 100), 85, "less for the merchants' friends");
    }

    #[test]
    fn entering_a_zone_names_its_holder_and_a_hostile_one_sends_its_men() {
        let mut cat = base();
        cat.texts.insert("faction.disertori.name".into(), "Disertori della 4a Divisione".into());
        cat.texts.insert("faction.disertori.place".into(), "un posto di blocco sulla strada".into());
        let mut c = camp();
        let mut n = c.nodes[1].clone();
        n.faction = Some("disertori".into());
        n.fin = false;
        n.st = Some("crisi".into());
        n.col = 2;
        c.rep.insert("disertori".into(), -40);
        let s = zone_sitrep(&cat, &c, &n).unwrap();
        assert!(s[0].starts_with("Zona dei Disertori della 4a Divisione (ostili, insediamento in crisi, forza "), "{}", s[0]);
        n.faction = None;
        assert!(zone_sitrep(&cat, &c, &n).is_none());
        let (men, tier) = attack_size(&c, &n, "disertori", 5);
        assert!(men >= 2);
        assert!((2..=3).contains(&tier), "the deserters one higher: {tier}");
    }
}
