//! The enemy's quality and doctrine (js/systems/doctrine.js @35266ce) and the soldiers' morale cap
//! (js/systems/morale.js `trainOf`, `expOf`, `moraleCap`).
//!
//! Every raider group has a quality 1-5 (sbandati, predoni, milizia, veterani, élite) rolled from its tier and the
//! campaign's column, bent by the doctrine of the faction that holds the sector: the Iron Rats stay low, the deserters
//! high, the Cult fanatical. In the port the quality goes to the mission's bands before the sector starts
//! (`[mission] patrol_quality`, `[[mission.band]] quality`): A4 (src/systems/combat.rs) reads it and fights by it.
//! The squad's kinds (`squadKinds`: machine guns, rockets, flamers, dogs) wait for the raiders' roles to be ported.

use super::{catalog::Catalog, dice::Dice};

/// The doctrine of faction `f`'s own fighters (the merchants' and the settlers' are militia), or, with no `f`, of the
/// raiders in a sector held by `holder`: the Rats', the Cult's or the deserters', the Horde's under anyone else
/// (`sectorDoctrine`).
pub fn sector_doctrine(f: Option<&str>, holder: Option<&str>) -> &'static str {
    let own = |h: &str| match h {
        "ratti" => Some("ratti"),
        "culto" => Some("culto"),
        "disertori" => Some("disertori"),
        _ => None,
    };
    match f {
        Some(f) => own(f).unwrap_or(if f == "mercanti" || f == "coloni" { "milizia" } else { "orda" }),
        None => holder.and_then(own).unwrap_or("orda"),
    }
}

/// A group's quality for tier `t` (1-3) under doctrine `doc` in a sector of column `col` (`foeQuality`): the tier,
/// one more from column `foe_q_late_col` on (the JS: 6, the campaign's last two columns; 0, never: the Horde grows
/// by number, the director's D-2), one more with `foe_q_up`, one less with `foe_q_down`, the doctrine's shift, kept
/// within the doctrine's range. `r` is the roll, 0-1.
pub fn foe_quality(cat: &Catalog, t: u8, doc: &str, col: u8, r: f64) -> u8 {
    let d = cat.doctrines.get(doc).or_else(|| cat.doctrines.get("orda")).copied().unwrap_or_default();
    let roll = if r < cat.r("tactics.foe_q_up") {
        1
    } else if r > 1.0 - cat.r("tactics.foe_q_down") {
        -1
    } else {
        0
    };
    let late = cat.r("tactics.foe_q_late_col");
    let q = i32::from(t.max(1)) + i32::from(late > 0.0 && f64::from(col) >= late) + roll + d.k;
    q.clamp(i32::from(d.min.max(1)), i32::from(d.max.clamp(1, 5))) as u8
}

/// The radio's first word on a group (`groupSitrep`): who they are, the quality and the doctrine.
pub fn group_sitrep(cat: &Catalog, q: u8, doc: &str) -> String {
    let what = ["", "una banda senza ordine.", "predoni, il solito.", "si muovono a coppie, coprendosi.", "gente addestrata, attenti ai fianchi.", "truppe d'assalto, non si arrendono."];
    let q = q.clamp(1, 5);
    let who = if doc == "orda" { String::new() } else { format!(" ({})", cat.t(&format!("doctrine.{doc}.name"))) };
    format!("{}{who}: {}", cat.t(&format!("quality.{q}.name")), what[usize::from(q)])
}

/// The qualities of a sector's bands, rolled once for the sector: the patrol and each other band, from their tiers.
/// The dice are the sector's, so the same sector fields the same bands.
pub fn sector_qualities(cat: &Catalog, doc: &str, col: u8, tiers: &[u8], seed: u32) -> Vec<u8> {
    let mut d = Dice::new(seed ^ 0x0d0c_7121);
    tiers.iter().map(|&t| foe_quality(cat, t, doc, col, d.next())).collect()
}

/// A soldier's training class (`trainOf`): the faction's own when it sets one, his kind's, or his side's (ours are
/// regulars, the enemy raiders).
pub fn train_of<'a>(kind: &str, enemy: bool, own: Option<&'a str>) -> &'a str {
    if let Some(t) = own {
        return t;
    }
    match kind {
        "r_rabble" | "dog" => "rabble",
        "recruit" => "raider",
        "r_bomber" => "fanatic",
        _ if enemy => "raider",
        _ => "regular",
    }
}

/// A soldier's level of experience, 0-3; a recruit counts as 0 (`expOf`).
pub fn exp_of(kind: &str, rank: u32) -> u32 {
    if kind == "recruit" { 0 } else { rank.min(3) }
}

/// The morale a soldier starts with and climbs back to (`moraleCap`): his training's, and `mor_rank_up` a level.
pub fn morale_cap(cat: &Catalog, train: &str, exp: u32) -> f32 {
    let base = cat.rules.get(&format!("jobs.mor_train_{train}")).copied().unwrap_or_else(|| cat.r("jobs.mor_train_regular"));
    (base + f64::from(exp) * cat.r("jobs.mor_rank_up")).min(100.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::catalog::tests::base;

    #[test]
    fn the_holder_sets_the_raiders_doctrine_and_its_own_fighters() {
        assert_eq!(sector_doctrine(None, Some("ratti")), "ratti");
        assert_eq!(sector_doctrine(None, Some("mercanti")), "orda", "the Horde's raiders under the merchants");
        assert_eq!(sector_doctrine(None, None), "orda");
        assert_eq!(sector_doctrine(Some("coloni"), None), "milizia", "the settlers' own fighters");
        assert_eq!(sector_doctrine(Some("culto"), Some("coloni")), "culto");
    }

    #[test]
    fn a_groups_quality_is_its_tier_bent_by_the_doctrine_and_kept_in_its_range() {
        let mut c = base();
        assert_eq!(foe_quality(&c, 1, "orda", 0, 0.5), 1);
        assert_eq!(foe_quality(&c, 1, "orda", 0, 0.1), 2, "foe_q_up");
        assert_eq!(foe_quality(&c, 2, "orda", 0, 0.9), 1, "foe_q_down");
        assert_eq!(foe_quality(&c, 2, "orda", 6, 0.5), 2, "no better in the last columns unless the data say so");
        c.rules.insert("tactics.foe_q_late_col".into(), 6.0);
        assert_eq!(foe_quality(&c, 2, "orda", 5, 0.5), 2);
        assert_eq!(foe_quality(&c, 2, "orda", 6, 0.5), 3, "the last columns: one more");
        assert_eq!(foe_quality(&c, 1, "disertori", 0, 0.5), 3, "the deserters never under 3");
        assert_eq!(foe_quality(&c, 3, "ratti", 7, 0.1), 3, "the rats never over 3");
        assert_eq!(foe_quality(&c, 3, "nessuna", 7, 0.1), 5, "an unknown doctrine is the Horde's");
        let q = sector_qualities(&c, "orda", 3, &[1, 3], 42);
        assert_eq!(q, sector_qualities(&c, "orda", 3, &[1, 3], 42), "the sector's dice");
        assert_eq!(q.len(), 2);
    }

    #[test]
    fn the_radio_names_the_quality_and_a_factions_doctrine() {
        let mut c = base();
        c.texts.insert("quality.4.name".into(), "Veterani".into());
        c.texts.insert("doctrine.disertori.name".into(), "i Disertori".into());
        assert_eq!(group_sitrep(&c, 4, "disertori"), "Veterani (i Disertori): gente addestrata, attenti ai fianchi.");
        c.texts.insert("quality.1.name".into(), "Sbandati".into());
        assert_eq!(group_sitrep(&c, 1, "orda"), "Sbandati: una banda senza ordine.");
    }

    #[test]
    fn morale_is_the_training_and_the_experience() {
        let c = base();
        assert_eq!(train_of("rifle", false, None), "regular");
        assert_eq!(train_of("recruit", false, None), "raider");
        assert_eq!(train_of("r_rifle", true, None), "raider");
        assert_eq!(train_of("r_rifle", true, Some("fanatic")), "fanatic");
        assert_eq!(exp_of("recruit", 3), 0);
        assert_eq!(morale_cap(&c, "regular", 2), 81.0);
        assert_eq!(morale_cap(&c, "raider", 0), 55.0);
        assert_eq!(morale_cap(&c, "fanatic", 3), 100.0, "never over 100");
        assert_eq!(morale_cap(&c, "ignota", 0), 65.0, "an unknown training is a regular's");
    }
}
