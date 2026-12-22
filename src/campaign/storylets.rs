//! The schede (js/systems/storylets.js @35266ce, iteration 157): every encounter on the road and every settlement's
//! window is a scheda, data in `data/base/encounters.toml` (`[scheda.<id>]`). A scheda says where it appears, what it
//! needs, its choices, their outcomes (with chances) and their effects. The campaign's memory is [`Camp::q`], numbers
//! with a name ("qualita"), kept in the run's save.
//!
//! This module is the rules alone, on a [`Sv`] (what the schede read and change in a sector): the conditions
//! (`sCond`), the effects (`sEff`), the texts (`sFmt`, `sText`), the prices (`sCost`), the chances (`sPick`,
//! `sRisk`), the window (`schedaWindow`, `sAct`) and the picks (`settlementScheda`, `pickRoadScheda`). What only the
//! map can do (men joining, an attack, the barrier, a job) comes back as [`Order`]s for `encounters` to carry out.

use std::collections::{BTreeMap, BTreeSet};

use bevy::math::Vec2;
use serde::Deserialize;
use toml::Value;

use super::{
    catalog::Catalog,
    dice::Dice,
    factions::{add_rep, fprice, rep, rep_label},
    region::Camp,
    territory::{add_deed, add_str, clock_step, fac_of, place_name, set_settle, settle_state},
};

/// The schede in the order the JS registers them (the order the roadside pick walks them); others after.
pub const SCHEDA_ORDER: [&str; 24] = [
    "disertori",
    "cecchino",
    "affamati",
    "capovillaggio",
    "mercante",
    "contrabbando",
    "ferito",
    "deposito",
    "sopravvissuti",
    "segnale",
    "caccia",
    "ins_mercanti",
    "ins_coloni_derubato",
    "ins_coloni",
    "ins_disertori",
    "ins_culto",
    "ins_ratti",
    "ins_crisi",
    "profughi",
    "superstiti_rovine",
    "ins_mercanti_chiuso",
    "esercito_ricercato",
    "ins_occupato",
    "carovana_mercato",
];

/// A text with the conditions it needs (`testi`, `aggiunte`).
#[derive(Clone, Debug, PartialEq, Default, Deserialize)]
pub struct Variant {
    /// The conditions.
    #[serde(default)]
    pub se: Vec<Value>,
    /// The text.
    #[serde(default)]
    pub testo: String,
}

/// What an outcome does instead when its effect failed (`se_fallisce`).
#[derive(Clone, Debug, PartialEq, Default, Deserialize)]
pub struct Fail {
    /// The text.
    pub testo: String,
    /// The effects.
    #[serde(default)]
    pub effetti: Vec<Value>,
}

/// One outcome of a choice.
#[derive(Clone, Debug, PartialEq, Default, Deserialize)]
pub struct Esito {
    /// Conditions for it to be possible.
    #[serde(default)]
    pub se: Vec<Value>,
    /// Its chance (the first's is raised by the help).
    pub p: Option<f64>,
    /// The text.
    #[serde(default)]
    pub testo: String,
    /// The effects.
    #[serde(default)]
    pub effetti: Vec<Value>,
    /// See [`Fail`].
    pub se_fallisce: Option<Fail>,
}

/// Help with a choice's chance from whoever is with the tank (`aiuto`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Aiuto {
    /// The condition.
    pub se: Value,
    /// Added to the first outcome's chance.
    pub p: f64,
    /// Who helps, for the label.
    pub chi: String,
}

/// A choice of a scheda.
#[derive(Clone, Debug, PartialEq, Default, Deserialize)]
pub struct Scelta {
    /// The label.
    pub testo: String,
    /// The price: a number, `tune.<key>`, or `{ base | tune | arma, k, fazione }`.
    pub costo: Option<Value>,
    /// Conditions to make it (shown dimmed otherwise).
    #[serde(default)]
    pub richiede: Vec<Value>,
    /// Conditions to show it.
    #[serde(default)]
    pub mostra: Vec<Value>,
    /// Its effects, before the outcome.
    #[serde(default)]
    pub effetti: Vec<Value>,
    /// Its outcomes.
    #[serde(default)]
    pub esiti: Vec<Esito>,
    /// Its text when it has no outcomes.
    pub esito: Option<String>,
    /// It leaves.
    #[serde(default)]
    pub uscita: bool,
    /// No risk words on the label.
    #[serde(default)]
    pub nascondi_rischio: bool,
    /// Made once per "insediamento" or per "campagna", by `chiave`.
    pub ripeti: Option<String>,
    /// See `ripeti`.
    pub chiave: Option<String>,
    /// See [`Aiuto`].
    #[serde(default)]
    pub aiuto: Vec<Aiuto>,
}

/// A scheda (`registerScheda`).
#[derive(Clone, Debug, PartialEq, Default, Deserialize)]
pub struct Scheda {
    /// Its id.
    #[serde(skip)]
    pub id: String,
    /// "strada": met on the road.
    pub dove: Option<String>,
    /// A settlement's window: its faction, "*" any.
    pub insediamento: Option<String>,
    /// A road scheda's faction.
    pub fazione: Option<String>,
    /// Who stands there, and how many.
    pub figura: Option<String>,
    /// See `figura`.
    pub figure: Option<u32>,
    /// The title.
    pub titolo: Option<String>,
    /// The text, or `testi` when it changes with the state.
    pub testo: Option<String>,
    /// See `testo`.
    #[serde(default)]
    pub testi: Vec<Variant>,
    /// Texts added when they hold.
    #[serde(default)]
    pub aggiunte: Vec<Variant>,
    /// Conditions to be met.
    #[serde(default)]
    pub richiede: Vec<Value>,
    /// Met first when it holds.
    #[serde(default)]
    pub priorita: i32,
    /// The choices.
    #[serde(default)]
    pub scelte: Vec<Scelta>,
}

impl Scheda {
    /// The scheda of entry `id`'s fields.
    pub fn from_fields(id: &str, fields: &toml::Table) -> Result<Self, String> {
        let mut s: Scheda = Value::Table(fields.clone()).try_into().map_err(|e| format!("scheda {id}: {e}"))?;
        s.id = id.to_owned();
        Ok(s)
    }

    /// A road scheda.
    pub fn road(&self) -> bool {
        self.dove.as_deref() == Some("strada")
    }
}

/// People on the map to talk to (`state.npcs`): a road scheda's or a settlement's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Npc {
    /// Where they stand, metres.
    pub at: Vec2,
    /// A road scheda's id; `None` for a settlement (its scheda is picked each time).
    pub scheda: Option<String>,
    /// A settlement's faction.
    pub fac: Option<String>,
    /// A settlement.
    pub settle: bool,
    /// A shop on the road, open again while there is something left to do there (the Merchants' caravan standing).
    pub shop: bool,
    /// Talked to; seen; hostile (the window stays shut); nothing left to do there.
    pub done: bool,
    /// See `done`.
    pub seen: bool,
    /// See `done`.
    pub hostile: bool,
    /// See `done`.
    pub spent: bool,
    /// How close to talk, when not `npc_radius`.
    pub r: Option<f32>,
    /// Marks set here (`p['o_' + key]`).
    pub marks: BTreeSet<String>,
    /// A settlement's rolls, once (`vetOk`).
    pub rolls: BTreeMap<String, bool>,
    /// The settlement's state.
    pub stato: Option<String>,
    /// Who stands there, and how many.
    pub kind: String,
    /// See `kind`.
    pub n: u32,
}

/// A side job (`state.quests`, js/campaign.js and js/factions.js): destroy a camp, kill raiders, carry a crate to the
/// exit, defend the place from a raid.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Job {
    /// "camp", "kills", "deliver" or "defend".
    pub kind: String,
    /// The place to defend, or the camp's.
    pub site: Option<Vec2>,
    /// The camp (its name).
    pub camp: Option<String>,
    /// The raid's time (mission seconds).
    pub at: f32,
    /// Kills when taken, and how many.
    pub k0: u32,
    /// See `k0`.
    pub n: u32,
    /// The pay, and the volunteers who come with it.
    pub scrap: i64,
    /// See `scrap`.
    pub recruits: Vec<String>,
    /// The faction it is for.
    pub fac: Option<String>,
    /// Who gave it, and the job's line.
    pub giver: String,
    /// See `giver`.
    pub text: String,
    /// Done.
    pub done: bool,
    /// The raid's band, once it came.
    pub band: Option<usize>,
}

/// What a scheda asks of the map.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// Men join (`joinSquad`): kinds, the squad's name, how far from the tank, a squad of their own, their level, the
    /// squad promoted to.
    Join {
        /// See the variant.
        kinds: Vec<String>,
        /// See the variant.
        name: String,
        /// See the variant.
        d: f32,
        /// See the variant.
        own: bool,
        /// See the variant.
        rank: u32,
        /// See the variant.
        promote: u32,
    },
    /// A faction's armed men come (`factionAttack`), from where the people stand.
    Attack {
        /// The faction.
        fac: String,
        /// How many.
        men: i32,
        /// From where.
        at: Vec2,
    },
    /// Raiders near the tank (`ambush`).
    Ambush(usize),
    /// The deserters' barrier lifts (`liftBarrier`).
    Barrier,
    /// The map round the people is explored (`revealAround`).
    Reveal(f32, Vec2),
    /// The Horde's camps are known (`campsKnown`).
    CampsKnown,
    /// A flag of the sector (`state[k] = v`: the rats on the wrecks).
    Flag(String, bool),
    /// A faction's objective told of a choice made (design/fazioni.md §4.1, [`super::factobj::act_of`]).
    Objective(String),
    /// A side job.
    Job(Job),
    /// An advanced system given, a standard one raised a level, a weapon bought: to the loadout.
    System(String),
    /// See `System`.
    Module(String),
    /// See `System`.
    Weapon(String),
    /// Rounds of a kind added to the racks.
    Ammo(String, u32),
}

/// What the schede read and change in a sector (`state`): the campaign, the scrap, the tank, the racks, the loadout,
/// the men, the camps. The caller fills it from the map, then writes back what changed and carries out the orders.
pub struct Sv<'a> {
    /// The catalog.
    pub cat: &'a Catalog,
    /// The campaign.
    pub camp: &'a mut Camp,
    /// The sector.
    pub node: usize,
    /// Scrap.
    pub scrap: i64,
    /// The tank's integrity and its whole.
    pub hp: f64,
    /// See `hp`.
    pub max_hp: f64,
    /// The racks: each kind of round and how many, and the most they hold.
    pub ammo: Vec<(String, u32)>,
    /// See `ammo`.
    pub ammo_max: u32,
    /// The main weapons owned.
    pub weapons: Vec<String>,
    /// The advanced systems not owned yet: id, active, name; a slot is free.
    pub systems: Vec<(String, bool, String)>,
    /// See `systems`.
    pub slot_free: bool,
    /// The standard systems: id, level, name; the top level.
    pub std: Vec<(String, u32, String)>,
    /// See `std`.
    pub std_max: u32,
    /// Our men alive: kind, name.
    pub men: Vec<(String, String)>,
    /// The nearest camp not fallen: its name and centre.
    pub camp_near: Option<(String, Vec2)>,
    /// Raiders killed, mission seconds.
    pub kills: u32,
    /// See `kills`.
    pub t: f32,
    /// The dice.
    pub dice: Dice,
    /// What the map must do.
    pub out: Vec<Order>,
    /// The radio's lines: who, what.
    pub radio: Vec<(String, String)>,
}

/// The context a scheda is read in (`schedaCtx`): its faction, the price of the choice made, the values its effects
/// leave for the texts.
pub struct Ctx<'s> {
    /// The scheda.
    pub s: &'s Scheda,
    /// The faction: a settlement's, the people's, the scheda's.
    pub f: Option<String>,
    /// The price of the choice being made.
    pub costo: i64,
    /// `{colpi}`, `{sistema}`, `{modulo}`, `{campo}`, `fallito`.
    pub vars: BTreeMap<String, String>,
}

impl<'s> Ctx<'s> {
    /// The context of `s` met through `p` (`schedaCtx`): "*" is the settlement's own faction.
    pub fn new(s: &'s Scheda, p: &Npc) -> Self {
        let ins = s.insediamento.as_deref().filter(|i| *i != "*").map(str::to_owned);
        Self { s, f: ins.or_else(|| p.fac.clone()).or_else(|| s.fazione.clone()), costo: 0, vars: BTreeMap::new() }
    }
}

/// A rule by its bare key (`tune.<key>`), in whichever area of the catalog holds it.
pub fn tune(cat: &Catalog, key: &str) -> f64 {
    const AREAS: [&str; 10] = ["campaign", "factions", "economy", "upgrades", "progression", "horde", "jobs", "tactics", "campaign_screen", "world"];
    AREAS.iter().find_map(|a| cat.rules.get(&format!("{a}.{key}")).copied()).unwrap_or(0.0)
}

/// A number as the JS writes it: whole numbers without decimals.
pub fn js_num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 { format!("{}", v as i64) } else { format!("{v}") }
}

/// A value: a number, `tune.<key>`, or `costo` (`sVal`).
fn val(v: Option<&Value>, sv: &Sv, c: &Ctx) -> f64 {
    match v {
        Some(Value::Integer(i)) => *i as f64,
        Some(Value::Float(f)) => *f,
        Some(Value::String(s)) if s.starts_with("tune.") => tune(sv.cat, &s[5..]),
        Some(Value::String(s)) if s == "costo" => c.costo as f64,
        _ => 0.0,
    }
}

fn s_at(e: &[Value], i: usize) -> Option<&str> {
    e.get(i).and_then(Value::as_str)
}

/// The faction a condition or effect names: "fazione" or nothing is the scheda's own, "orig" who held the sector
/// before (`sFac`).
fn s_fac(f: Option<&str>, sv: &Sv, c: &Ctx) -> String {
    match f {
        None | Some("fazione") => c.f.clone().unwrap_or_default(),
        Some("orig") => sv.camp.nodes[sv.node].orig.clone().unwrap_or_default(),
        Some(f) => f.to_owned(),
    }
}

/// The key of a once-per-campaign mark (`campKey`: once_coloni_medic).
fn camp_key(c: &Ctx, k: &str) -> String {
    format!("once_{}_{k}", c.f.clone().unwrap_or_else(|| c.s.id.clone()))
}

fn cmp(a: f64, op: &str, b: f64) -> bool {
    match op {
        ">=" => a >= b,
        "<=" => a <= b,
        ">" => a > b,
        "<" => a < b,
        "!=" => a != b,
        _ => a == b,
    }
}

/// A random advanced system not owned (`randomSystem`): the active ones first when asked.
fn random_system(sv: &mut Sv, active_first: bool) -> Option<String> {
    let act: Vec<&(String, bool, String)> = sv.systems.iter().filter(|s| s.1).collect();
    let from: Vec<String> = if active_first && !act.is_empty() { act.iter().map(|s| s.0.clone()).collect() } else { sv.systems.iter().map(|s| s.0.clone()).collect() };
    if from.is_empty() {
        return None;
    }
    let i = ((sv.dice.next() * from.len() as f64) as usize).min(from.len() - 1);
    Some(from[i].clone())
}

/// One condition (`sCond`): `["rottami", 30]`, `["amici"]`, `["rep", "culto", ">=", 0]`, `["non", [...]]`, ...
pub fn cond(c: &Value, sv: &mut Sv, ctx: &Ctx, p: &mut Npc) -> bool {
    let Some(e) = c.as_array() else { return false };
    let num = |i: usize| e.get(i).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|n| n as f64)));
    match s_at(e, 0).unwrap_or("") {
        "rottami" => sv.scrap as f64 >= val(e.get(1), sv, ctx),
        "scafo_danneggiato" => sv.hp < sv.max_hp,
        "munizioni_spazio" => sv.ammo.iter().map(|a| a.1).sum::<u32>() < sv.ammo_max,
        "amici" => rep_label(sv.cat, sv.camp, &s_fac(s_at(e, 1), sv, ctx)) == "amici",
        "ostili" => rep_label(sv.cat, sv.camp, &s_fac(s_at(e, 1), sv, ctx)) == "ostili",
        "rep" => cmp(f64::from(rep(sv.camp, &s_fac(s_at(e, 1), sv, ctx))), s_at(e, 2).unwrap_or("="), num(3).unwrap_or(0.0)),
        "qualita" => cmp(f64::from(sv.camp.q.get(s_at(e, 1).unwrap_or("")).copied().unwrap_or(0)), s_at(e, 2).unwrap_or("="), num(3).unwrap_or(0.0)),
        "settore" => {
            let s = f64::from(sv.camp.nodes[sv.node].col) + 1.0;
            s >= num(1).unwrap_or(1.0) && s <= num(2).unwrap_or(8.0)
        }
        "sistema_libero" => !sv.systems.is_empty(), // randomSystem falls back to any when no active one is left
        "campo_vicino" => sv.camp_near.is_some(),
        "arma_posseduta" => sv.weapons.iter().any(|w| Some(w.as_str()) == s_at(e, 1)),
        "gruppo" => sv.men.iter().filter(|m| Some(m.0.as_str()) == s_at(e, 1)).count() as f64 >= num(2).unwrap_or(1.0),
        "fatto" => {
            let k = s_at(e, 2).unwrap_or("");
            if s_at(e, 1) == Some("campagna") { sv.camp.q.get(&camp_key(ctx, k)).is_some_and(|v| *v != 0) } else { p.marks.contains(k) }
        }
        "tiro" => {
            let k = s_at(e, 1).unwrap_or("").to_owned();
            if let Some(r) = p.rolls.get(&k) {
                return *r;
            }
            let ok = sv.dice.next() < val(e.get(2), sv, ctx);
            p.rolls.insert(k, ok);
            ok
        }
        "stato_insediamento" => p.stato.as_deref() == s_at(e, 1),
        "gesta" => cmp(f64::from(sv.camp.deeds.get(s_at(e, 1).unwrap_or("")).copied().unwrap_or(0)), s_at(e, 2).unwrap_or(">="), num(3).unwrap_or(1.0)),
        "stato_settore" => sv.camp.nodes[sv.node].st.as_deref() == s_at(e, 1),
        // the Horde holds the sector's settlement (taken by a siege; a faction that took it from another is not the Horde)
        "orda_tiene" => super::ops::horde_holds(sv.camp, sv.node),
        "non" => e.get(1).is_some_and(|c| !cond(c, sv, ctx, p)),
        other => {
            eprintln!("rustline campagna: scheda {}: condizione sconosciuta {other}", ctx.s.id);
            false
        }
    }
}

/// Every condition of `list` holds (`sAll`).
pub fn all(list: &[Value], sv: &mut Sv, ctx: &Ctx, p: &mut Npc) -> bool {
    list.iter().all(|c| cond(c, sv, ctx, p))
}

/// A scheda changed the settlement's state (`settleFromScheda`): robbed is a crisis, and the faction is weaker.
pub fn settle_from_scheda(cat: &Catalog, camp: &mut Camp, n: usize, st: &str) {
    let Some(f) = camp.nodes[n].faction.clone() else { return };
    let short = cat.t(&format!("faction.{f}.short"));
    let place = place_name(&camp.nodes[n]);
    if st == "derubato" {
        add_deed(camp, "rapine", 1);
        set_settle(camp, n, "crisi", Some(format!("Hai razziato {place} {}: ora e' in crisi.", fac_of(cat, &f))));
        add_str(camp, cat, &f, -1, "razziati");
    } else if let Some((name, _, _)) = settle_state(st) {
        set_settle(camp, n, st, Some(format!("{short}: {place} ora e' {name}.")));
    }
}

/// One effect (`sEff`): `["rottami", 60]`, `["rep", "fazione", -45]`, `["arruola", ["medic"], "Medico dei pozzi", { d = 3 }]`, ...
pub fn eff(e: &Value, sv: &mut Sv, ctx: &mut Ctx, p: &mut Npc) {
    let Some(e) = e.as_array() else { return };
    let num = |i: usize| e.get(i).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|n| n as f64)));
    match s_at(e, 0).unwrap_or("") {
        "rottami" => sv.scrap += val(e.get(1), sv, ctx).round() as i64,
        "rep" => {
            let f = s_fac(s_at(e, 1), sv, ctx);
            if !f.is_empty() {
                add_rep(sv.cat, sv.camp, &f, num(2).unwrap_or(0.0) as i32, true, &mut sv.radio);
            }
        }
        "qualita" => {
            let k = s_at(e, 1).unwrap_or("").to_owned();
            let v = num(3).unwrap_or(0.0) as i32;
            let now = if s_at(e, 2) == Some("+") { sv.camp.q.get(&k).copied().unwrap_or(0) + v } else { v };
            sv.camp.q.insert(k, now);
        }
        "segna" => {
            let k = s_at(e, 2).unwrap_or("");
            if s_at(e, 1) == Some("campagna") {
                sv.camp.q.insert(camp_key(ctx, k), 1);
            } else {
                p.marks.insert(k.to_owned());
            }
        }
        "arruola" => {
            let kinds = e.get(1).and_then(Value::as_array).map(|a| a.iter().filter_map(|k| k.as_str().map(str::to_owned)).collect()).unwrap_or_default();
            let o = e.get(3).and_then(Value::as_table);
            let on = |k: &str| o.and_then(|o| o.get(k));
            let n = |k: &str| on(k).and_then(|v| v.as_integer().map(|i| i as f64).or_else(|| v.as_float()));
            sv.out.push(Order::Join {
                kinds,
                name: s_at(e, 2).unwrap_or("Volontari").to_owned(),
                d: n("d").unwrap_or(4.0) as f32,
                own: on("own").and_then(Value::as_bool).unwrap_or(false),
                rank: n("rank").unwrap_or(0.0) as u32,
                promote: n("promuovi").unwrap_or(0.0) as u32,
            });
        }
        "ripara" => sv.hp = sv.max_hp.min(sv.hp + sv.max_hp * num(1).unwrap_or(0.0)),
        "danno_carro" => sv.hp = 1f64.max(sv.hp - sv.max_hp * num(1).unwrap_or(0.0)),
        "colpi" => {
            let kind = s_at(e, 1).unwrap_or("");
            let mut n = num(2).unwrap_or(0.0) as u32;
            let mut k = 0;
            if let Some(i) = sv.ammo.iter().position(|a| a.0 == kind) {
                while n > 0 && sv.ammo.iter().map(|a| a.1).sum::<u32>() < sv.ammo_max {
                    sv.ammo[i].1 += 1;
                    k += 1;
                    n -= 1;
                }
            }
            let was: u32 = ctx.vars.get("colpi").and_then(|v| v.parse().ok()).unwrap_or(0);
            ctx.vars.insert("colpi".into(), (was + k).to_string());
            if k > 0 {
                sv.out.push(Order::Ammo(kind.to_owned(), k));
            }
        }
        "sistema" => {
            if let Some(id) = random_system(sv, e.get(1).and_then(Value::as_bool).unwrap_or(false)) {
                let i = sv.systems.iter().position(|s| s.0 == id).unwrap_or(0);
                let (_, _, name) = sv.systems.remove(i);
                let on = sv.slot_free;
                sv.slot_free = false;
                ctx.vars.insert("sistema".into(), format!("{name}{}", if on { " (montato)" } else { " (in magazzino: montalo all'officina, all'uscita)" }));
                sv.out.push(Order::System(id));
            }
        }
        "modulo_gratis" => {
            let ids: Vec<usize> = (0..sv.std.len()).filter(|&i| sv.std[i].1 < sv.std_max).collect();
            if ids.is_empty() {
                ctx.vars.insert("fallito".into(), "1".into());
            } else {
                let i = ids[((sv.dice.next() * ids.len() as f64) as usize).min(ids.len() - 1)];
                sv.std[i].1 += 1;
                ctx.vars.insert("modulo".into(), format!("{} livello {}", sv.std[i].2, sv.std[i].1));
                sv.out.push(Order::Module(sv.std[i].0.clone()));
            }
        }
        "arma" => {
            let w = s_at(e, 1).unwrap_or("").to_owned();
            sv.weapons.push(w.clone());
            sv.out.push(Order::Weapon(w));
        }
        "incarico" => {
            if let Some(t) = e.get(1).and_then(Value::as_table) {
                let j = s_quest(t, sv, ctx, p);
                sv.out.push(Order::Job(j));
            }
        }
        "attacco" => sv.out.push(Order::Attack { fac: s_fac(s_at(e, 1), sv, ctx), men: num(2).unwrap_or(4.0) as i32, at: p.at }),
        "imboscata" => sv.out.push(Order::Ambush(num(1).unwrap_or(4.0) as usize)),
        "sbarra" => sv.out.push(Order::Barrier),
        "rivela" => {
            let r = val(e.get(1), sv, ctx) as f32;
            sv.out.push(Order::Reveal(r, p.at));
        }
        "campi_noti" => sv.out.push(Order::CampsKnown),
        "obiettivo" => sv.out.push(Order::Objective(s_at(e, 1).unwrap_or("").to_owned())),
        "flag" => sv.out.push(Order::Flag(s_at(e, 1).unwrap_or("").to_owned(), e.get(2).and_then(Value::as_bool).unwrap_or(false))),
        "stato_insediamento" => {
            let st = s_at(e, 1).unwrap_or("").to_owned();
            p.stato = Some(st.clone());
            settle_from_scheda(sv.cat, sv.camp, sv.node, &st);
        }
        "gesta" => add_deed(sv.camp, s_at(e, 1).unwrap_or(""), num(2).unwrap_or(1.0) as u32),
        "orologio" => {
            let f = s_fac(s_at(e, 1), sv, ctx);
            let d = val(e.get(2), sv, ctx) as i32;
            clock_step(sv.camp, sv.cat, &f, d);
        }
        "forza" => {
            let f = s_fac(s_at(e, 1), sv, ctx);
            let d = val(e.get(2), sv, ctx) as i32;
            add_str(sv.camp, sv.cat, &f, d, "");
        }
        other => eprintln!("rustline campagna: scheda {}: effetto sconosciuto {other}", ctx.s.id),
    }
}

/// A side job from its template (`sQuest`): "qui" (the people's place), "campo_vicino", "+raid_delay", "uccisioni",
/// "fazione".
fn s_quest(t: &toml::Table, sv: &mut Sv, ctx: &mut Ctx, p: &Npc) -> Job {
    let s = |k: &str| t.get(k).and_then(Value::as_str).unwrap_or("");
    let mut j = Job { kind: s("kind").to_owned(), giver: s("giver").to_owned(), ..Job::default() };
    match s("site") {
        "qui" => j.site = Some(p.at),
        "campo_vicino" => {
            if let Some((name, at)) = sv.camp_near.clone() {
                ctx.vars.insert("campo".into(), name.clone());
                j.site = Some(at);
                j.camp = Some(name);
            }
        }
        _ => {}
    }
    if s("at") == "+raid_delay" {
        j.at = sv.t + tune(sv.cat, "raid_delay") as f32;
    }
    if s("k0") == "uccisioni" {
        j.k0 = sv.kills;
    }
    j.n = t.get("n").and_then(Value::as_integer).unwrap_or(0) as u32;
    if s("fac") == "fazione" {
        j.fac = ctx.f.clone();
    }
    if j.giver == "fazione" {
        j.giver = ctx.f.as_ref().map(|f| sv.cat.t(&format!("faction.{f}.short"))).unwrap_or_default();
    }
    j.scrap = val(t.get("scrap"), sv, ctx).round() as i64;
    j.recruits = t.get("recruits").and_then(Value::as_array).map(|a| a.iter().filter_map(|k| k.as_str().map(str::to_owned)).collect()).unwrap_or_default();
    j.text = fmt(s("text"), sv, ctx);
    j
}

/// Fills a text (`sFmt`): `{costo}`, `{orig}`, `{tune:key}`, `{nome:kind}` (a soldier of ours), and the values the
/// effects left (`{colpi}`, `{sistema}`, `{modulo}`, `{campo}`).
pub fn fmt(s: &str, sv: &Sv, ctx: &Ctx) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let Some(j) = after.find('}') else {
            out.push_str(&rest[i..]);
            return out;
        };
        let inner = &after[..j];
        let (k, a) = inner.split_once(':').unwrap_or((inner, ""));
        let ok = !k.is_empty() && k.chars().all(|c| c.is_alphanumeric() || c == '_') && a.chars().all(|c| c.is_alphanumeric() || c == '_');
        let rep = if !ok {
            None
        } else {
            match k {
                "costo" => Some(ctx.costo.to_string()),
                "orig" => Some(sv.camp.nodes[sv.node].orig.as_ref().map_or_else(|| "gente del posto".to_owned(), |o| sv.cat.t(&format!("faction.{o}.short")))),
                "tune" => Some(js_num(tune(sv.cat, a))),
                "nome" => Some(sv.men.iter().find(|m| m.0 == a).map(|m| if m.1.is_empty() { a.to_owned() } else { m.1.clone() }).unwrap_or_else(|| a.to_owned())),
                _ => ctx.vars.get(k).cloned(),
            }
        };
        match rep {
            Some(r) => out.push_str(&r),
            None => out.push_str(&rest[i..i + 2 + j]),
        }
        rest = &after[j + 1..];
    }
    out.push_str(rest);
    out
}

/// The price of a choice (`sCost`): a number, `tune.<key>`, or `{ base | tune | arma, k, fazione }` (fazione: the
/// faction's prices).
fn cost(c: Option<&Value>, sv: &Sv, ctx: &Ctx) -> i64 {
    let Some(c) = c else { return 0 };
    let Some(t) = c.as_table() else { return val(Some(c), sv, ctx).round() as i64 };
    let n = |v: &Value| v.as_float().or_else(|| v.as_integer().map(|i| i as f64));
    let mut v = if let Some(b) = t.get("base").and_then(n) {
        b
    } else if let Some(k) = t.get("tune").and_then(Value::as_str) {
        tune(sv.cat, k)
    } else if let Some(w) = t.get("arma").and_then(Value::as_str) {
        sv.cat.weapon_costs.get(w).copied().unwrap_or(0.0)
    } else {
        0.0
    };
    if let Some(k) = t.get("k").and_then(n) {
        v = (v * k).round();
    }
    if t.get("fazione").and_then(Value::as_bool) == Some(true) {
        fprice(sv.cat, sv.camp, &sv.camp.nodes[sv.node], ctx.f.as_deref().unwrap_or(""), v as i64)
    } else {
        v as i64
    }
}

/// The chance in a word (`chanceWord`).
pub fn chance_word(p: f64) -> &'static str {
    let p = (p * 100.0).round() / 100.0;
    for (t, w) in [(0.9, "sicuro"), (0.6, "probabile"), (0.35, "rischioso"), (0.0, "azzardo")] {
        if p >= t {
            return w;
        }
    }
    "azzardo"
}

/// The help a choice gets: the bonus and who, of the first help that holds (`sHelp`).
fn help(ch: &Scelta, sv: &mut Sv, ctx: &Ctx, p: &mut Npc) -> Option<(f64, String)> {
    ch.aiuto.iter().find(|a| cond(&a.se, sv, ctx, p)).map(|a| (a.p, a.chi.clone()))
}

/// One outcome (`sPick`): of those that hold, with chances a roll (the help raises the first), else the first.
fn pick(ch: &Scelta, sv: &mut Sv, ctx: &Ctx, p: &mut Npc) -> Option<usize> {
    let ok: Vec<usize> = (0..ch.esiti.len()).filter(|&i| all(&ch.esiti[i].se, sv, ctx, p)).collect();
    if ok.len() <= 1 || !ok.iter().any(|&i| ch.esiti[i].p.is_some()) {
        return ok.first().copied();
    }
    let h = help(ch, sv, ctx, p);
    let p0 = ch.esiti[ok[0]].p.unwrap_or(0.0);
    let q0 = h.map_or(p0, |h| (p0 + h.0).min(0.95));
    let rest = if p0 < 1.0 { (1.0 - q0) / (1.0 - p0) } else { 0.0 };
    let r = sv.dice.next();
    let mut acc = 0.0;
    for (k, &i) in ok.iter().enumerate() {
        acc += if k == 0 { q0 } else { ch.esiti[i].p.unwrap_or(0.0) * rest };
        if r < acc {
            return Some(i);
        }
    }
    ok.last().copied()
}

/// The label's risk words (`sRisk`): " - rischioso" or " - rischioso - con il geniere: probabile".
fn risk(ch: &Scelta, sv: &mut Sv, ctx: &Ctx, p: &mut Npc) -> String {
    if ch.nascondi_rischio || ch.esiti.iter().filter(|e| e.p.is_some()).count() < 2 {
        return String::new();
    }
    let p0 = ch.esiti[0].p.unwrap_or(0.0);
    let h = help(ch, sv, ctx, p);
    format!(" · {}{}", chance_word(p0), h.map(|(b, chi)| format!(" · con {chi}: {}", chance_word((p0 + b).min(0.95)))).unwrap_or_default())
}

/// Is a choice spent (`sSpent`): once per settlement, or per campaign, by its `chiave`.
fn spent(ch: &Scelta, sv: &Sv, ctx: &Ctx, p: &Npc) -> bool {
    let k = ch.chiave.as_deref().unwrap_or("");
    match ch.ripeti.as_deref() {
        Some("insediamento") => p.marks.contains(k),
        Some("campagna") => sv.camp.q.get(&camp_key(ctx, k)).is_some_and(|v| *v != 0),
        _ => false,
    }
}

/// A choice in the window.
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceView {
    /// Its index in the scheda's `scelte`.
    pub i: usize,
    /// The label, with the price and the risk.
    pub label: String,
    /// It leaves.
    pub leave: bool,
    /// It can be made (its needs and the price).
    pub can: bool,
}

/// A scheda's window (`schedaWindow`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Window {
    /// The scheda.
    pub id: String,
    /// The title.
    pub title: String,
    /// The text.
    pub text: String,
    /// The choices shown.
    pub choices: Vec<ChoiceView>,
}

/// The window of scheda `s` met through `p` (`schedaWindow`): the text that holds, what is added, the choices shown
/// and not spent (no jobs for a traitor), each with its price and risk.
pub fn window(s: &Scheda, sv: &mut Sv, p: &mut Npc) -> Window {
    let ctx = Ctx::new(s, p);
    let mut text = match &s.testo {
        Some(t) => t.clone(),
        None => s.testi.iter().find(|v| all(&v.se, sv, &ctx, p)).map(|v| v.testo.clone()).unwrap_or_default(),
    };
    for a in &s.aggiunte {
        if all(&a.se, sv, &ctx, p) {
            text.push_str(&a.testo);
        }
    }
    let text = fmt(&text, sv, &ctx);
    let traitor = sv.camp.deeds.get("tradimenti").copied().unwrap_or(0) >= 2;
    let mut choices = Vec::new();
    for (i, ch) in s.scelte.iter().enumerate() {
        if !all(&ch.mostra, sv, &ctx, p) || spent(ch, sv, &ctx, p) {
            continue;
        }
        if traitor && ch.effetti.iter().any(|e| e.as_array().and_then(|a| a.first()).and_then(Value::as_str) == Some("incarico")) {
            continue;
        }
        // the director's trial (no round limit): rounds to buy or take have no use, the choice is not offered
        if !sv.cat.counted() && ch.effetti.iter().any(|e| e.as_array().and_then(|a| a.first()).and_then(Value::as_str) == Some("colpi")) {
            continue;
        }
        let c = Ctx { s, f: ctx.f.clone(), costo: cost(ch.costo.as_ref(), sv, &ctx), vars: BTreeMap::new() };
        let label = format!("{}{}", fmt(&ch.testo, sv, &c), risk(ch, sv, &c, p));
        let can = all(&ch.richiede, sv, &c, p) && sv.scrap >= c.costo;
        choices.push(ChoiceView { i, label, leave: ch.uscita, can });
    }
    let title = match (&s.insediamento, &ctx.f) {
        // a settlement's window with a title of its own: no faction to speak for it
        (Some(_), Some(f)) if s.titolo.is_none() => format!("{} · {} ({})", sv.cat.t(&format!("faction.{f}.name")), rep_label(sv.cat, sv.camp, f), rep(sv.camp, f)),
        _ => s.titolo.clone().unwrap_or_default(),
    };
    Window { id: s.id.clone(), title, text, choices }
}

/// Can choice `i` of scheda `s` be paid for now: its price against the scrap held at this moment, not when the
/// window opened (the scrap may have gone down meanwhile, a buy at the barracks with the window open).
pub fn affordable(s: &Scheda, i: usize, sv: &Sv, p: &Npc) -> bool {
    // a free choice stays free, even with the scrap already under zero (an older save)
    s.scelte.get(i).is_some_and(|ch| {
        let c = cost(ch.costo.as_ref(), sv, &Ctx::new(s, p));
        c <= 0 || sv.scrap >= c
    })
}

/// Choice `i` of scheda `s` made (`sAct`): the price paid, the mark set, its effects, one outcome and its effects.
/// Returns the outcome's text. A choice the scrap no longer pays for is not made: nothing changes, an empty text.
pub fn act(s: &Scheda, i: usize, sv: &mut Sv, p: &mut Npc) -> String {
    let Some(ch) = s.scelte.get(i) else { return String::new() };
    if !affordable(s, i, sv, p) {
        return String::new();
    }
    let base = Ctx::new(s, p);
    let costo = cost(ch.costo.as_ref(), sv, &base);
    let mut ctx = Ctx { costo, ..base };
    sv.scrap -= costo;
    let k = ch.chiave.clone().unwrap_or_default();
    match ch.ripeti.as_deref() {
        Some("insediamento") => {
            p.marks.insert(k);
        }
        Some("campagna") => {
            sv.camp.q.insert(camp_key(&ctx, &k), 1);
        }
        _ => {}
    }
    for e in &ch.effetti {
        eff(e, sv, &mut ctx, p);
    }
    let Some(o) = pick(ch, sv, &ctx, p) else { return fmt(ch.esito.as_deref().unwrap_or(""), sv, &ctx) };
    let o = &ch.esiti[o];
    for e in &o.effetti {
        eff(e, sv, &mut ctx, p);
    }
    if ctx.vars.contains_key("fallito")
        && let Some(f) = &o.se_fallisce
    {
        for e in &f.effetti {
            eff(e, sv, &mut ctx, p);
        }
        return fmt(&f.testo, sv, &ctx);
    }
    fmt(&o.testo, sv, &ctx)
}

/// The settlement's window: the scheda of its faction (or of any, "*") that holds, the highest `priorita` first
/// (`settlementScheda`).
pub fn settlement_scheda<'c>(cat: &'c Catalog, sv: &mut Sv, p: &mut Npc) -> Option<&'c Scheda> {
    let mut best: Option<&Scheda> = None;
    for s in &cat.schede {
        let Some(ins) = s.insediamento.as_deref() else { continue };
        if Some(ins) != p.fac.as_deref() && ins != "*" {
            continue;
        }
        let ctx = Ctx::new(s, p);
        if !all(&s.richiede, sv, &ctx, p) {
            continue;
        }
        if best.is_none_or(|b| s.priorita > b.priorita) {
            best = Some(s);
        }
    }
    best
}

/// A roadside scheda for a sector (`pickRoadScheda`): one not used yet here, the sector's fate first (`priorita`),
/// else of the sector's faction or (70%) a neutral one; the first sector's first is the deserters.
pub fn pick_road<'c>(cat: &'c Catalog, sv: &mut Sv, fac: Option<&str>, used: &BTreeSet<String>, first_recruit: bool) -> Option<&'c Scheda> {
    let road: Vec<&Scheda> = cat.schede.iter().filter(|s| s.road()).collect();
    if first_recruit && let Some(s) = road.iter().find(|s| s.id == "disertori") {
        return Some(s);
    }
    let mut none = Npc::default();
    let mut ok = |s: &Scheda, sv: &mut Sv| {
        let ctx = Ctx::new(s, &none);
        all(&s.richiede, sv, &ctx, &mut none)
    };
    let mut firsts: Vec<&Scheda> = Vec::new();
    for s in &road {
        if s.priorita > 0 && !used.contains(&s.id) && ok(s, sv) {
            firsts.push(s);
        }
    }
    firsts.sort_by_key(|s| -s.priorita);
    if let Some(s) = firsts.first() {
        return Some(s);
    }
    let mut pool = Vec::new();
    for s in &road {
        if used.contains(&s.id) {
            continue;
        }
        let mine = s.fazione.is_some() && s.fazione.as_deref() == fac;
        if (mine || (s.fazione.is_none() && sv.dice.next() < 0.7)) && ok(s, sv) {
            pool.push(*s);
        }
    }
    if pool.is_empty() {
        for s in &road {
            if !used.contains(&s.id) && ok(s, sv) {
                pool.push(*s);
            }
        }
    }
    if pool.is_empty() {
        return road.first().copied();
    }
    let i = ((sv.dice.next() * pool.len() as f64) as usize).min(pool.len() - 1);
    Some(pool[i])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::catalog::tests::base;

    fn cat() -> Catalog {
        let (content, _) = crate::content::data::load(std::path::Path::new("data")).unwrap();
        Catalog::from_content(&content)
    }

    fn sv<'a>(cat: &'a Catalog, camp: &'a mut Camp) -> Sv<'a> {
        Sv {
            cat,
            camp,
            node: 1,
            scrap: 100,
            hp: 200.0,
            max_hp: 300.0,
            ammo: vec![("he".into(), 10), ("ap".into(), 10)],
            ammo_max: 30,
            weapons: vec!["c50".into()],
            systems: vec![("smoke".into(), true, "Fumogeni".into())],
            slot_free: true,
            std: vec![("armor".into(), 0, "Corazza".into())],
            std_max: 3,
            men: vec![("eng".into(), "Bruno".into()), ("rifle".into(), String::new())],
            camp_near: Some(("il campo del Ponte".into(), Vec2::new(40.0, 50.0))),
            kills: 3,
            t: 10.0,
            dice: Dice::new(5),
            out: Vec::new(),
            radio: Vec::new(),
        }
    }

    fn scheda(cat: &Catalog, id: &str) -> Scheda {
        cat.schede.iter().find(|s| s.id == id).cloned().unwrap_or_else(|| panic!("{id}"))
    }

    #[test]
    fn with_no_round_limit_a_settlement_offers_no_rounds_to_buy() {
        // Arrange: the data as shipped (the director's trial, tank_weapons.ammo_limited 0), the merchants' stalls
        let c = cat();
        assert!(!c.counted());
        let mut camp = Camp::new(&c, 11);
        camp.nodes[1].faction = Some("mercanti".into());
        (camp.nodes[1].road, camp.nodes[1].st) = (false, None);
        camp.rep.insert("mercanti".into(), 0);
        let mut s = sv(&c, &mut camp);
        let mut p = Npc { fac: Some("mercanti".into()), settle: true, ..Npc::default() };
        let sch = settlement_scheda(&c, &mut s, &mut p).unwrap().clone();
        // Act
        let w = window(&sch, &mut s, &mut p);
        // Assert: the other choices stay, none of rounds
        assert!(!w.choices.is_empty());
        assert!(w.choices.iter().all(|ch| !ch.label.contains("colpi")), "{:?}", w.choices.iter().map(|c| &c.label).collect::<Vec<_>>());
    }

    #[test]
    fn the_schede_are_read_from_data_in_the_js_order() {
        let c = cat();
        assert_eq!(c.schede.len(), 24, "the JS's 23 and the Merchants' travelling market");
        assert_eq!(c.schede.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), SCHEDA_ORDER.to_vec());
        assert!(c.schede[0].road());
        assert_eq!(scheda(&c, "ins_crisi").insediamento.as_deref(), Some("*"));
        assert_eq!(tune(&c, "sys_cost"), 170.0);
        assert_eq!(tune(&c, "vet_squad_chance"), 0.3);
    }

    #[test]
    fn a_settlement_window_shows_its_choices_with_the_factions_prices() {
        let mut c = cat();
        c.rules.insert("tank_weapons.ammo_limited".into(), 1.0); // the racks counted, as before the director's trial
        let mut camp = Camp::new(&c, 11);
        camp.nodes[1].faction = Some("mercanti".into());
        camp.nodes[1].road = false;
        camp.nodes[1].st = None;
        camp.rep.insert("mercanti".into(), 0);
        let mut s = sv(&c, &mut camp);
        let mut p = Npc { fac: Some("mercanti".into()), settle: true, ..Npc::default() };
        let sch = settlement_scheda(&c, &mut s, &mut p).unwrap().clone();
        assert_eq!(sch.id, "ins_mercanti");
        let w = window(&sch, &mut s, &mut p);
        assert!(w.title.contains("neutrali (0)"), "{}", w.title);
        assert!(w.text.starts_with("Bancarelle"), "{}", w.text);
        assert!(w.choices[0].label.contains("(45 rottami)"), "{}", w.choices[0].label);
        assert!(w.choices[0].can, "room in the racks and the scrap");
        assert!(w.choices[3].label.contains("+45 rottami"), "{{tune:job_scrap}}: {}", w.choices[3].label);
        // buying the rounds: the racks, the faction's thanks
        let line = act(&sch, w.choices[0].i, &mut s, &mut p);
        assert_eq!(line, "10 colpi caricati nelle rastrelliere.");
        assert_eq!(s.scrap, 55);
        assert_eq!(s.ammo[0].1 + s.ammo[1].1, 30);
        assert_eq!(rep(s.camp, "mercanti"), 3);
        // the robbery: the merchants hostile, their men come
        let rob = w.choices.iter().find(|c| c.label.starts_with("Rapina")).unwrap().i;
        act(&sch, rob, &mut s, &mut p);
        assert_eq!(s.camp.q.get("mercanti_rob"), Some(&1));
        assert_eq!(s.camp.deeds.get("rapine"), Some(&1));
        assert!(s.out.iter().any(|o| matches!(o, Order::Attack { fac, men: 4, .. } if fac == "mercanti")));
        let w = window(&sch, &mut s, &mut p);
        assert!(w.text.contains("carovana rapinata"), "{}", w.text);
    }

    #[test]
    fn a_paid_choice_is_priced_again_when_taken_not_when_the_window_opened() {
        let mut c = cat();
        c.rules.insert("tank_weapons.ammo_limited".into(), 1.0);
        let mut camp = Camp::new(&c, 11);
        camp.nodes[1].faction = Some("mercanti".into());
        camp.nodes[1].road = false;
        camp.nodes[1].st = None;
        camp.rep.insert("mercanti".into(), 0);
        let mut s = sv(&c, &mut camp);
        let mut p = Npc { fac: Some("mercanti".into()), settle: true, ..Npc::default() };
        let sch = settlement_scheda(&c, &mut s, &mut p).unwrap().clone();
        let w = window(&sch, &mut s, &mut p);
        assert!(w.choices[0].label.contains("(45 rottami)") && w.choices[0].can, "{:?}", w.choices[0]);
        // the window open, the scrap spent elsewhere (a buy at the barracks): 30 left, the rounds cost 45
        s.scrap = 30;
        let (ammo, marks) = (s.ammo.clone(), p.marks.clone());
        assert!(!affordable(&sch, w.choices[0].i, &s, &p));
        let line = act(&sch, w.choices[0].i, &mut s, &mut p);
        assert_eq!(s.scrap, 30, "the price not paid, never below zero");
        assert_eq!(line, "");
        assert_eq!(s.ammo, ammo, "no rounds loaded");
        assert_eq!(p.marks, marks);
        assert_eq!(rep(s.camp, "mercanti"), 0, "no thanks for a buy not made");
        // the scrap back up to the price: the choice is taken
        s.scrap = 45;
        assert_eq!(act(&sch, w.choices[0].i, &mut s, &mut p), "10 colpi caricati nelle rastrelliere.");
        assert_eq!(s.scrap, 0);
    }

    #[test]
    fn once_per_settlement_and_per_campaign_and_the_settlements_state() {
        let c = cat();
        let mut camp = Camp::new(&c, 11);
        camp.nodes[1].faction = Some("coloni".into());
        camp.nodes[1].st = None;
        camp.rep.insert("coloni".into(), 0);
        let mut s = sv(&c, &mut camp);
        let mut p = Npc { fac: Some("coloni".into()), settle: true, ..Npc::default() };
        let sch = scheda(&c, "ins_coloni");
        let w = window(&sch, &mut s, &mut p);
        assert!(!w.choices.iter().any(|c| c.label.starts_with("Chiedi")), "volunteers only for friends");
        let line = act(&sch, 0, &mut s, &mut p);
        assert!(line.contains("medico"), "{line}");
        assert!(s.out.iter().any(|o| matches!(o, Order::Join { kinds, .. } if kinds == &vec!["medic".to_owned()])));
        assert_eq!(s.camp.q.get("once_coloni_medic"), Some(&1));
        assert!(!window(&sch, &mut s, &mut p).choices.iter().any(|c| c.i == 0), "the gift once per settlement");
        let mut p2 = Npc { fac: Some("coloni".into()), settle: true, ..Npc::default() };
        let line = act(&sch, 0, &mut s, &mut p2);
        assert!(!line.contains("medico"), "the medic once per campaign: {line}");
        // the provisions taken: robbed, a crisis, the window shut
        let take = sch.scelte.iter().position(|c| c.testo.starts_with("Requisisci")).unwrap();
        act(&sch, take, &mut s, &mut p);
        assert_eq!(p.stato.as_deref(), Some("derubato"));
        assert_eq!(s.camp.nodes[1].st.as_deref(), Some("crisi"));
        assert_eq!(settlement_scheda(&c, &mut s, &mut p).unwrap().id, "ins_coloni_derubato");
    }

    #[test]
    fn chances_take_a_word_and_the_help_of_whoever_is_with_the_tank() {
        let c = cat();
        let mut camp = Camp::new(&c, 11);
        let mut s = sv(&c, &mut camp);
        let mut p = Npc::default();
        let sch = scheda(&c, "deposito");
        let w = window(&sch, &mut s, &mut p);
        assert_eq!(w.choices[0].label, "Apri la botola · probabile · con il geniere: sicuro");
        assert_eq!(chance_word(0.6 + 0.3), "sicuro", "rounded");
        assert_eq!(chance_word(0.34), "azzardo");
        let mut scrap = 0;
        let mut hurt = 0;
        for k in 0..40 {
            s.dice = Dice::new(k);
            let (s0, h0) = (s.scrap, s.hp);
            act(&sch, 0, &mut s, &mut p);
            scrap += i32::from(s.scrap > s0);
            hurt += i32::from(s.hp < h0);
            s.hp = 200.0;
        }
        assert_eq!(scrap + hurt, 40);
        assert!(scrap > hurt * 3, "with the engineer 0.9: {scrap} against {hurt}");
    }

    #[test]
    fn texts_fill_their_values_and_the_road_pick_follows_the_sectors_fate() {
        let c = cat();
        let mut camp = Camp::new(&c, 11);
        camp.nodes[1].orig = Some("coloni".into());
        camp.nodes[1].st = Some("occupato".into());
        let mut s = sv(&c, &mut camp);
        let sch = scheda(&c, "capovillaggio");
        let ctx = Ctx::new(&sch, &Npc::default());
        assert_eq!(fmt("{nome:eng} e {nome:mg} {tune:toll} {x} {", &s, &ctx), "Bruno e mg 40 {x} {");
        let used = BTreeSet::new();
        assert_eq!(pick_road(&c, &mut s, None, &used, true).unwrap().id, "disertori", "the run's first men");
        assert_eq!(pick_road(&c, &mut s, None, &used, false).unwrap().id, "profughi", "an occupied sector's refugees");
        let w = window(&scheda(&c, "profughi"), &mut s, &mut Npc::default());
        assert!(w.text.contains("Eravamo dei "), "{}", w.text);
        // a job: the nearest camp named
        let mut p = Npc { at: Vec2::new(5.0, 6.0), ..Npc::default() };
        let line = act(&sch, 0, &mut s, &mut p);
        assert_eq!(line, "Incarico: distruggi il campo del Ponte. Ricompensa: 45 rottami e due volontari.");
        let Some(Order::Job(j)) = s.out.last() else { panic!() };
        assert_eq!((j.kind.as_str(), j.scrap, j.recruits.len()), ("camp", 45, 2));
    }

    #[test]
    fn conditions_read_the_campaign() {
        let c = base();
        let mut camp = Camp::new(&c, 11);
        camp.deeds.insert("rapine".into(), 2);
        let mut s = sv(&c, &mut camp);
        let sch = Scheda::default();
        let ctx = Ctx::new(&sch, &Npc::default());
        let mut p = Npc::default();
        let v = |t: &str| -> Value { toml::from_str::<toml::Table>(&format!("c = {t}")).unwrap()["c"].clone() };
        assert!(cond(&v(r#"["gesta", "rapine", ">=", 2]"#), &mut s, &ctx, &mut p));
        assert!(!cond(&v(r#"["non", ["gesta", "rapine"]]"#), &mut s, &ctx, &mut p));
        assert!(cond(&v(r#"["rottami", 100]"#), &mut s, &ctx, &mut p));
        assert!(cond(&v(r#"["scafo_danneggiato"]"#), &mut s, &ctx, &mut p));
        assert!(cond(&v(r#"["gruppo", "eng"]"#), &mut s, &ctx, &mut p));
        assert!(!cond(&v(r#"["gruppo", "rifle", 2]"#), &mut s, &ctx, &mut p));
        assert!(cond(&v(r#"["settore", 1, 3]"#), &mut s, &ctx, &mut p) == (s.camp.nodes[1].col < 3));
        let r = cond(&v(r#"["tiro", "vet", 0.5]"#), &mut s, &ctx, &mut p);
        for _ in 0..5 {
            assert_eq!(cond(&v(r#"["tiro", "vet", 0.5]"#), &mut s, &ctx, &mut p), r, "rolled once");
        }
        assert!(!cond(&v(r#"["boh"]"#), &mut s, &ctx, &mut p), "an unknown condition does not hold");
    }
}
