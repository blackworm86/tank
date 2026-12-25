//! The siege of a settlement played on its stage (design/ia-generale.md §3.1, step G6d; design/fazioni.md §4.2,
//! thread 4 of step F3). A siege still under way on the sector being played sends two bands of the Horde's and a
//! vehicle at the settlement `ops_siege_at_s` seconds into the fight, or as soon as the tank comes within
//! `ops_siege_near_m` of it: one band straight on, the other from the flank (`ops_siege_flank`), both from
//! `ops_siege_from_m` off, `ops_siege_men` men each and `ops_siege_men_col` more a column; the vehicle with the first.
//! The settlement's militia defends it.
//!
//! How it ends ([`judge`]): the militia down, the settlement is the Horde's at once ([`won`]); the attack broken
//! (`ops_siege_break` of its men down, or all its bands routed) or the settlement held `ops_siege_hold_s`, the siege is
//! over: broken with the tank there (it came within `ops_siege_near_m`), the faction's thanks
//! ([`hooks::siege_stopped`]); held by the militia alone, the siege stopped and the settlement quiet, no thanks. Left
//! before it ends, the siege goes on on the map. A settlement whose faction is hostile to the tank has its men on the
//! raiders' side, who do not fight the Horde: there the siege is not played on the stage, and the stage's mission done
//! stops it as before (`ops_stop_mission`).
//!
//! The rules are pure ([`judge`], [`close`], [`won`], [`force`]): tests/general_siege.rs.

use bevy::prelude::*;

use super::{
    CampaignRun, ScreenMode,
    catalog::Catalog,
    dice::Dice,
    encounters::Encounters,
    factobj::hooks,
    ops::{self, OpKind},
    region::Camp,
    sector::{SectorPlay, horde_band},
    territory::{place_name, set_settle},
};
use crate::{
    config::GameConfig,
    horde::{Fleet, Spawn, trades::squad_kinds},
    systems::{
        combat::Battle,
        infantry::{Infantry, Side},
        mission::{Mission, Outcome},
        tank::Tank,
    },
    world::VoxelMap,
};

/// The salt of the siege's dice on a sector's seed.
const SIEGE_ROLL: u32 = 0x5e1e_6e00;

/// How the siege ends on its stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The attack broken, or the settlement held, with the tank there: the faction's thanks.
    Broken,
    /// The settlement held by its militia alone: the siege stopped, no thanks.
    Held,
    /// The militia down: the settlement is the Horde's.
    Fallen,
}

/// The siege's end, `held_s` seconds after the attack began (`hold_s` to hold it): `lost`, the share of the attack's
/// men down (`break_k` breaks it); `routed`, all its bands routed; the militia standing or not; the tank come within
/// reach while it lasted or not. `None` while it goes on.
pub fn judge(lost: f32, break_k: f32, routed: bool, held_s: f32, hold_s: f32, militia_up: bool, came: bool) -> Option<End> {
    if !militia_up {
        return Some(End::Fallen);
    }
    (lost >= break_k || routed || held_s >= hold_s).then_some(if came { End::Broken } else { End::Held })
}

/// The siege on sector `n` won by the Horde on its stage: as at its end on the map ([`ops::advance`]), the pressure a
/// point up (to `ops_pressure_max`), the operation off the list and the settlement taken ([`hooks::siege_fallen`]).
/// Returns the faction that lost it, `None` with no siege there.
pub fn won(cat: &Catalog, c: &mut Camp, n: usize) -> Option<String> {
    if !c.ops.iter().any(|o| o.node == n && o.kind == OpKind::Siege) {
        return None;
    }
    let top = cat.r("campaign.ops_pressure_max").round().clamp(0.0, 255.0) as u8;
    c.pressure = c.pressure.saturating_add(1).min(top);
    c.ops.retain(|o| !(o.node == n && o.kind == OpKind::Siege));
    hooks::siege_fallen(cat, c, n)
}

/// The siege on sector `n` ended `end` on its stage, on the map: broken, [`hooks::siege_stopped`] (the radio's lines
/// of the standing in `lines`); held, [`ops::stop`] and the settlement quiet; fallen, [`won`]. Returns the faction,
/// `None` with no siege there.
pub fn close(cat: &Catalog, c: &mut Camp, n: usize, end: End, lines: &mut Vec<(String, String)>) -> Option<String> {
    match end {
        End::Broken => hooks::siege_stopped(cat, c, n, lines),
        End::Held => {
            ops::stop(c, n)?;
            let f = c.nodes.get(n)?.faction.clone()?;
            let why = format!("{} ha retto da solo all'assedio dell'Orda.", place_name(&c.nodes[n]));
            set_settle(c, n, "tranquillo", Some(why));
            c.nodes[n].crisis_t = 0;
            Some(f)
        }
        End::Fallen => won(cat, c, n),
    }
}

/// The attack on a settlement of column `col`: men in each of its two bands (`ops_siege_men`, `ops_siege_men_col`
/// more a column, one at least), the Horde's tier there, and its vehicle's kind (a buggy, a scrap tank from tier 3).
pub fn force(cat: &Catalog, col: u8) -> (usize, u8, &'static str) {
    let men = (cat.r("campaign.ops_siege_men") + f64::from(col) * cat.r("campaign.ops_siege_men_col")).round().max(1.0) as usize;
    let tier = (1 + (col >> 1)).min(3);
    (men, tier, if tier >= 3 { "r_tank" } else { "buggy" })
}

/// A siege on the stage being played.
#[derive(Clone, Debug, Default)]
pub struct Siege {
    /// Played on the stage: a settlement there whose militia fights the Horde.
    pub played: bool,
    /// The settlement's faction.
    pub fac: String,
    /// The settlement, metres.
    pub at: Vec2,
    /// When the attack began (fight seconds), once it has.
    pub t0: Option<f32>,
    /// Its bands ([`Battle::bands`]).
    pub bands: Vec<usize>,
    /// Its men as it began.
    pub men0: usize,
    /// The tank, or one of our men, came within `ops_siege_near_m` while it lasted.
    pub came: bool,
    /// How it ended, once it has.
    pub end: Option<End>,
}

/// Each frame of a stage: a siege under way on its sector is set up once the stage's people are down ([`Siege`]);
/// then the attack goes in, and the siege is watched till it ends ([`judge`]), told on the radio and closed on the map
/// ([`close`]).
#[allow(clippy::too_many_arguments)]
pub fn step(
    cfg: Res<GameConfig>,
    mut run: ResMut<CampaignRun>,
    enc: Res<Encounters>,
    (map, mission, battle, inf, fleet): (Option<Res<VoxelMap>>, Option<Res<Mission>>, Option<ResMut<Battle>>, Option<ResMut<Infantry>>, Option<ResMut<Fleet>>),
    mut play: ResMut<SectorPlay>,
    tanks: Query<&Tank>,
) {
    let (Some(map), Some(m), Some(mut b), Some(mut inf), Some(mut fleet)) = (map, mission, battle, inf, fleet) else { return };
    if !play.ready || !enc.ready || run.screen != ScreenMode::Shut || m.outcome != Outcome::Playing {
        return;
    }
    let node = run.save.node;
    let cat = run.cat.clone();
    let r = |k: &str| cat.r(&format!("campaign.{k}")) as f32;
    if play.siege.is_none() {
        if ops::running_at(&run.save.camp, node) != Some(OpKind::Siege) {
            return;
        }
        let fac = run.save.camp.nodes[node].faction.clone().unwrap_or_default();
        let at = enc.npcs.iter().find(|p| p.settle && p.fac.as_deref() == Some(fac.as_str())).map(|p| p.at);
        // its militia on our side (friendly or neutral): the raiders' side, hostile, does not fight the Horde
        let ours = enc.militia.iter().filter(|(_, f)| f == &fac).filter_map(|(s, _)| inf.squads.get(*s)).any(|q| q.side == Side::Player);
        let played = at.is_some() && ours;
        play.siege = Some(Siege { played, fac: fac.clone(), at: at.unwrap_or_default(), ..Siege::default() });
        println!("rustline campagna: assedio dei {fac} sul settore {node}: {}", if played { "si gioca sulla tappa" } else { "non si gioca (nessun borgo con una milizia dalla nostra parte)" });
        return;
    }
    let Some(sg) = play.siege.clone().filter(|s| s.played && s.end.is_none()) else { return };
    let Ok(tank) = tanks.single().map(|t| t.pos) else { return };
    let near = r("ops_siege_near_m");
    let ours_near = tank.distance(sg.at) <= near || inf.squads.iter().filter(|q| q.side == Side::Player && !q.ward && q.faction.is_none()).flat_map(|q| q.soldiers.iter()).any(|x| x.alive() && x.on_field() && x.pos.distance(sg.at) <= near);
    let Some(t0) = sg.t0 else {
        if b.t < r("ops_siege_at_s") && !ours_near {
            return;
        }
        // the attack: two bands, one straight on and one from the flank, and a vehicle with the first
        let col = run.save.camp.nodes[node].col;
        let (men, tier, veh) = force(&cat, col);
        let mut dice = Dice::new(run.save.sector_seed() as u32 ^ SIEGE_ROLL);
        let a = dice.next() as f32 * std::f32::consts::TAU;
        let side_m = map.side_m();
        let q = super::doctrine::foe_quality(&cat, tier, &run.doc, col, dice.next());
        let mut bands = Vec::new();
        let mut men0 = 0;
        for da in [0.0, r("ops_siege_flank")] {
            let from = (sg.at + Vec2::from_angle(a + da) * r("ops_siege_from_m")).clamp(Vec2::splat(8.0), Vec2::splat(side_m - 8.0));
            let kinds = squad_kinds(q, &run.doc, men, &mut || dice.next() as f32);
            if let Some((bi, s)) = horde_band(&cfg, &cat, &map, &mut inf, &mut b, from, &kinds, q, tier, vec![from, sg.at]) {
                men0 += inf.squads[s].soldiers.len();
                bands.push(bi);
            }
        }
        if let Some(&bi) = bands.first() {
            let from = (sg.at + Vec2::from_angle(a) * r("ops_siege_from_m")).clamp(Vec2::splat(8.0), Vec2::splat(side_m - 8.0));
            fleet.ask(Spawn { kind: veh.into(), at: from, spread: 6.0, tier, band: Some(bi), wps: vec![from, sg.at], alert: None, hp_k: 1.0, title: None });
        }
        let short = cat.t(&format!("faction.{}.short", sg.fac));
        b.say(&short, "L'Orda attacca il borgo! Due bande e un mezzo: aiutateci a reggere!");
        println!("rustline campagna: assedio sulla tappa, due bande di {men} uomini e un mezzo ({veh}) contro il borgo a {:.0}", sg.at);
        if let Some(s) = play.siege.as_mut() {
            (s.t0, s.bands, s.men0, s.came) = (Some(b.t), bands, men0, ours_near);
        }
        return;
    };
    let came = sg.came || ours_near;
    let squads: Vec<usize> = sg.bands.iter().filter_map(|&bi| b.bands.get(bi)).map(|bd| bd.squad).collect();
    let alive = squads.iter().filter_map(|&s| inf.squads.get(s)).flat_map(|q| q.soldiers.iter()).filter(|x| x.alive()).count();
    let lost = if sg.men0 == 0 { 1.0 } else { 1.0 - alive as f32 / sg.men0 as f32 };
    let routed = sg.bands.iter().filter_map(|&bi| b.bands.get(bi)).all(|bd| bd.routed || inf.squads.get(bd.squad).is_none_or(|q| q.soldiers.iter().all(|x| !x.alive())));
    let militia_up = enc.militia.iter().filter(|(_, f)| f == &sg.fac).any(|(s, _)| inf.squads.get(*s).is_some_and(|q| q.soldiers.iter().any(|x| x.alive())));
    let end = judge(lost, r("ops_siege_break"), routed, b.t - t0, r("ops_siege_hold_s"), militia_up, came);
    if let Some(s) = play.siege.as_mut() {
        (s.came, s.end) = (came, end);
    }
    let Some(end) = end else { return };
    let mut lines = Vec::new();
    let c = &mut run.save.camp;
    let place = place_name(&c.nodes[node]);
    // the Rats' enclave saved, friends already: one of their men comes along (super::gifts)
    let man = end == End::Broken && super::gifts::siege_broken(&cat, c, node);
    let _ = close(&cat, c, node, end, &mut lines);
    let short = cat.t(&format!("faction.{}.short", sg.fac));
    match end {
        End::Broken => {
            b.say(&short, "L'assedio è rotto! Grazie a voi il borgo è salvo.");
            c.say_news(format!("Hai spezzato l'assedio dell'Orda a {place}."), "#9fe3a0");
        }
        End::Held => {
            b.say(&short, "Abbiamo retto da soli: l'Orda si ritira dal borgo.");
            c.say_news(format!("{place} ha retto da solo all'assedio dell'Orda."), "#9fe3a0");
        }
        End::Fallen => b.say("Radio", "Il borgo è caduto: ora è dell'Orda."),
    }
    for (who, what) in lines {
        b.say(&who, &what);
    }
    if man {
        b.say(&short, "Uno dei nostri viene con voi: passate dall'enclave.");
        println!("rustline campagna: i Ratti danno un loro specialista, {}", super::gifts::Gift::Man.kind(&run.save.camp));
    }
    let c = &run.save.camp;
    println!("rustline campagna: assedio sulla tappa finito, {end:?} (perdite dell'Orda {:.0}%, milizia in piedi {militia_up}, carro venuto {came}): pressione {}", lost * 100.0, c.pressure);
}
