//! The barracks and repairs (js/systems/barracks.js @35266ce): replacements, new squads of recruits, transports,
//! combat vehicles as squads of their own, the tank's repair. The JS opens them in the field workshop at a sector's
//! exit (js/campaign.js `leaveSector`); here they act on what the tank carries out of the sector (the [`Carry`]), on
//! the campaign screen, before the next road.
//!
//! Every new soldier is a Recruit (iteration 62); a vehicle comes back as itself. Prices: `unit.<id>.cost`; the
//! repair: `economy.repair_cost` scrap a point.

use super::{
    catalog::Catalog,
    run::{Carry, CarryMan, CarrySquad},
};

/// The transports a squad may be given (js/systems/ride.js `TRANSPORTS`): beside its soldiers, no slot.
pub const TRANSPORTS: [&str; 2] = ["jeep", "htrack"];

/// The most squads: `max_squads`, four more in the last stand, where the army joins (`maxSquads`).
pub fn max_squads(cat: &Catalog, last_stand: bool) -> usize {
    cat.r("campaign.max_squads").round() as usize + if last_stand { 4 } else { 0 }
}

/// Whether unit `k` is a vehicle.
pub fn is_vehicle(cat: &Catalog, k: &str) -> bool {
    cat.vehicles.contains(k)
}

/// A squad's name from its slots (js/systems/squads.js `squadName`): one kind names it, a mix is a "Squadra"; a squad
/// is named for its soldiers, not its transport.
pub fn squad_name(cat: &Catalog, slots: &[String]) -> String {
    let foot: Vec<&String> = if slots.iter().any(|k| !is_vehicle(cat, k)) { slots.iter().filter(|k| !TRANSPORTS.contains(&k.as_str())).collect() } else { slots.iter().collect() };
    let first = foot.first().map(|s| s.as_str()).unwrap_or("");
    if !foot.is_empty() && foot.iter().all(|k| k.as_str() == first) {
        let many = foot.len() > 1;
        let n = match first {
            "rifle" => if many { "Fucilieri" } else { "Fuciliere" },
            "sniper" => if many { "Team cecchini" } else { "Cecchino solitario" },
            "mg" => if many { "Mitraglieri" } else { "Mitragliere" },
            "medic" => if many { "Medici" } else { "Medico" },
            "recruit" => if many { "Reclute" } else { "Recluta" },
            "eng" => if many { "Genieri" } else { "Geniere" },
            "radio" => if many { "Operatori radio" } else { "Operatore radio" },
            "scout" => if many { "Esploratori" } else { "Esploratore" },
            "at" => if many { "Squadra anticarro" } else { "Anticarro" },
            "ltank" => if many { "Plotone carri" } else { "Carro leggero" },
            "td" => "Cacciacarri",
            "jeep" => "Jeep",
            "htrack" => "Half Track",
            _ => "Squadra",
        };
        return n.into();
    }
    "Squadra".into()
}

/// What squad `sq` lost (`missingIn`): the fallen, by kind.
pub fn missing_in(sq: &CarrySquad) -> Vec<String> {
    sq.fallen.clone()
}

/// The replacement for a fallen `k`: a Recruit, a vehicle as itself.
pub fn replacement(cat: &Catalog, k: &str) -> String {
    if is_vehicle(cat, k) { k.into() } else { "recruit".into() }
}

/// A unit's price in scrap.
pub fn cost(cat: &Catalog, k: &str) -> i64 {
    cat.costs.get(k).copied().unwrap_or(0.0).round() as i64
}

/// The price of squad `sq`'s replacements.
pub fn reinforce_cost(cat: &Catalog, sq: &CarrySquad) -> i64 {
    missing_in(sq).iter().map(|k| cost(cat, &replacement(cat, k))).sum()
}

fn new_man(k: &str) -> CarryMan {
    CarryMan { kind: k.into(), rank: 0, xp: 0.0, hp: 1.0, name: String::new(), face: 0, stay: false }
}

/// Replaces squad `i`'s fallen (`reinforce`); the line for the shop.
pub fn reinforce(cat: &Catalog, c: &mut Carry, i: usize) -> String {
    let Some(sq) = c.squads.get(i) else { return String::new() };
    let miss = missing_in(sq);
    if miss.is_empty() {
        return "Squadra al completo.".into();
    }
    let price = reinforce_cost(cat, sq);
    if c.scrap < price {
        return format!("Servono {price} rottami.");
    }
    c.scrap -= price;
    let sq = &mut c.squads[i];
    for k0 in std::mem::take(&mut sq.fallen) {
        let k = replacement(cat, &k0);
        sq.slots.push(k.clone());
        sq.mem.push(new_man(&k));
    }
    if !sq.named {
        sq.name = squad_name(cat, &sq.slots);
    }
    format!("{}: rimpiazzi arruolati ({}).", sq.name, miss.len())
}

/// A new squad of `n` Recruits (`recruitRoster`, n within `squad_max_size`); the line for the shop.
pub fn recruit(cat: &Catalog, c: &mut Carry, n: usize, last_stand: bool) -> String {
    let n = n.clamp(1, cat.r("economy.squad_max_size").round().max(1.0) as usize);
    let roster = vec!["recruit".to_owned(); n];
    if c.squads.len() >= max_squads(cat, last_stand) {
        return format!("Massimo {} squadre.", max_squads(cat, last_stand));
    }
    let price: i64 = roster.iter().map(|k| cost(cat, k)).sum();
    if c.scrap < price {
        return format!("Servono {price} rottami.");
    }
    c.scrap -= price;
    let name = squad_name(cat, &roster);
    c.squads.push(CarrySquad { name: name.clone(), named: false, mem: roster.iter().map(|k| new_man(k)).collect(), slots: roster, fallen: Vec::new(), num: 0 });
    format!("{name} arruolata.")
}

/// The squad's transport, if it has one (`transportOf`).
pub fn transport_of(sq: &CarrySquad) -> Option<&CarryMan> {
    sq.mem.iter().find(|m| TRANSPORTS.contains(&m.kind.as_str()))
}

/// Gives squad `i` a transport `k` (jeep or half-track), beside its soldiers, no slot taken (`buyTransport`).
pub fn buy_transport(cat: &Catalog, c: &mut Carry, i: usize, k: &str) -> String {
    let Some(sq) = c.squads.get(i) else { return String::new() };
    if transport_of(sq).is_some() {
        return String::new();
    }
    let price = cost(cat, k);
    if c.scrap < price {
        return format!("Servono {price} rottami.");
    }
    c.scrap -= price;
    let sq = &mut c.squads[i];
    sq.slots.push(k.into());
    sq.mem.push(new_man(k));
    format!("{}: {} assegnato.", sq.name, squad_name(cat, &[k.to_owned()]))
}

/// A combat vehicle (light tank or tank destroyer) as a squad of its own (`buyVehicle`).
pub fn buy_vehicle(cat: &Catalog, c: &mut Carry, k: &str, last_stand: bool) -> String {
    let price = cost(cat, k);
    if c.squads.len() >= max_squads(cat, last_stand) {
        return format!("Massimo {} squadre.", max_squads(cat, last_stand));
    }
    if c.scrap < price {
        return format!("Servono {price} rottami.");
    }
    c.scrap -= price;
    let name = squad_name(cat, &[k.to_owned()]);
    c.squads.push(CarrySquad { name: name.clone(), named: false, slots: vec![k.into()], mem: vec![new_man(k)], fallen: Vec::new(), num: 0 });
    format!("{name} pronto.")
}

/// The price of `n` integrity points (`repairCost`).
pub fn repair_cost(cat: &Catalog, n: f64) -> i64 {
    (n * cat.r("economy.repair_cost")).ceil() as i64
}

/// The tank's missing integrity points, of `max_hp` in all.
pub fn missing_hp(c: &Carry, max_hp: f64) -> f64 {
    (max_hp - c.hp * max_hp).ceil().max(0.0)
}

/// Repairs the tank (`repair`): 50 points, or all with `all`, as many as the scrap pays for.
pub fn repair(cat: &Catalog, c: &mut Carry, max_hp: f64, all: bool) -> String {
    let miss = missing_hp(c, max_hp);
    if miss <= 0.0 {
        return "Il carro è integro.".into();
    }
    let mut n = if all { miss } else { miss.min(50.0) };
    if c.scrap < repair_cost(cat, n) {
        n = (c.scrap as f64 / cat.r("economy.repair_cost").max(0.01)).floor();
    }
    if n <= 0.0 {
        return "Non bastano i rottami.".into();
    }
    c.scrap -= repair_cost(cat, n);
    c.hp = ((c.hp * max_hp + n) / max_hp).min(1.0);
    format!("Riparati {n} punti.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::catalog::tests::base;

    fn cat() -> Catalog {
        let mut c = base();
        for (k, v) in [("recruit", 20.0), ("rifle", 30.0), ("mg", 55.0), ("jeep", 70.0), ("htrack", 120.0), ("ltank", 340.0), ("td", 300.0)] {
            c.costs.insert(k.into(), v);
        }
        for v in ["jeep", "htrack", "ltank", "td", "tank"] {
            c.vehicles.insert(v.into());
        }
        c.rules.insert("campaign.max_squads".into(), 4.0);
        c.rules.insert("economy.squad_max_size".into(), 4.0);
        c.rules.insert("economy.repair_cost".into(), 0.5);
        c
    }

    fn squad(slots: &[&str], fallen: &[&str]) -> CarrySquad {
        CarrySquad {
            name: "Squadra".into(),
            named: false,
            slots: slots.iter().map(|s| (*s).to_owned()).collect(),
            mem: slots.iter().map(|s| new_man(s)).collect(),
            fallen: fallen.iter().map(|s| (*s).to_owned()).collect(),
            num: 0,
        }
    }

    #[test]
    fn the_fallen_come_back_as_recruits_and_a_vehicle_as_itself() {
        let cat = cat();
        let mut c = Carry { scrap: 200, squads: vec![squad(&["rifle"], &["mg", "ltank"])], ..Carry::default() };
        assert_eq!(reinforce_cost(&cat, &c.squads[0]), 20 + 340);
        assert_eq!(reinforce(&cat, &mut c, 0), "Servono 360 rottami.");
        c.scrap = 400;
        assert!(reinforce(&cat, &mut c, 0).contains("rimpiazzi arruolati (2)"));
        assert_eq!(c.scrap, 40);
        assert_eq!(c.squads[0].slots, ["rifle", "recruit", "ltank"]);
        assert!(c.squads[0].fallen.is_empty());
        assert_eq!(reinforce(&cat, &mut c, 0), "Squadra al completo.");
    }

    #[test]
    fn a_new_squad_of_recruits_within_the_limits() {
        let cat = cat();
        let mut c = Carry { scrap: 1000, ..Carry::default() };
        assert_eq!(recruit(&cat, &mut c, 9, false), "Reclute arruolata.");
        assert_eq!(c.squads[0].mem.len(), 4, "at most squad_max_size");
        assert_eq!(c.scrap, 1000 - 4 * 20);
        for _ in 0..3 {
            recruit(&cat, &mut c, 2, false);
        }
        assert_eq!(recruit(&cat, &mut c, 2, false), "Massimo 4 squadre.");
        assert!(recruit(&cat, &mut c, 2, true).contains("arruolata"), "four more in the last stand");
    }

    #[test]
    fn one_transport_a_squad_and_vehicles_as_squads() {
        let cat = cat();
        let mut c = Carry { scrap: 1000, squads: vec![squad(&["rifle", "rifle"], &[])], ..Carry::default() };
        assert!(buy_transport(&cat, &mut c, 0, "jeep").contains("Jeep assegnato"));
        assert_eq!(buy_transport(&cat, &mut c, 0, "htrack"), "", "one transport a squad");
        assert_eq!(squad_name(&cat, &c.squads[0].slots), "Fucilieri", "named for its soldiers");
        assert_eq!(buy_vehicle(&cat, &mut c, "td", false), "Cacciacarri pronto.");
        assert_eq!(c.scrap, 1000 - 70 - 300);
    }

    #[test]
    fn repairs_cost_repair_cost_a_point_and_stop_at_the_scrap() {
        let cat = cat();
        let mut c = Carry { hp: 0.5, scrap: 1000, ..Carry::default() };
        assert_eq!(repair(&cat, &mut c, 300.0, false), "Riparati 50 punti.");
        assert_eq!(c.scrap, 975);
        assert!((c.hp - 200.0 / 300.0).abs() < 1e-9);
        c.scrap = 10;
        assert_eq!(repair(&cat, &mut c, 300.0, true), "Riparati 20 punti.", "what 10 scrap pay for");
        assert_eq!(c.scrap, 0);
        assert_eq!(repair(&cat, &mut c, 300.0, true), "Non bastano i rottami.");
        c.hp = 1.0;
        assert_eq!(repair(&cat, &mut c, 300.0, true), "Il carro è integro.");
    }
}
