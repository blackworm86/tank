//! The trails over several sectors (js/content/base/missions.js `CHAINS`, `seedChains`, `chainSetup`, `chainUpdate`,
//! `sideDone`, `chainLeave`, `chainHudLine` @35266ce). The trails are data (`[trail.<id>]` in
//! `data/base/missions.toml`).
//!
//! A new campaign starts two of them, in sectors of depth 1 and 2. Where a step waits, the sector shows it as a side
//! objective beside its mission:
//! - **find**: a spot to reach, guarded by a band;
//! - **scouts**: a band to wipe out;
//! - **camp**: one of the sector's camps to take or clear;
//! - **warlord**: the Butcher to kill.
//!
//! Done, the next step waits in the sectors ahead. Left undone, the step follows the tank into them. The last step
//! pays the trail's reward. The fuel to blow up (sabotage) waits for the depot to be ported: until then that step is
//! a spot to reach, as the JS does with a step it cannot set. The scouts' bikes and buggy are men on foot: the port
//! has no raider vehicles yet. The JS shuffles the trails with a random sort; the port shuffles them with the
//! campaign's dice.

use crate::horde::trades::{squad_kinds};
use bevy::prelude::*;
use serde::Deserialize;

use super::{
    CampaignRun, ScreenMode,
    catalog::Catalog,
    dice::Dice,
    doctrine::foe_quality,
    economy::Scrap,
    encounters::join,
    factions::add_rep,
    region::{Camp, ChainState},
    screen::{GOLD, hex},
    sector::{SectorPlay, along, horde_band, sector_tier},
    squads::SquadLink,
};
use crate::{
    config::GameConfig,
    systems::{
        combat::Battle,
        gunnery::Gun,
        infantry::{Infantry, ground_y},
        loadout::{Catalog as LCatalog, Loadout},
        mission::{Mission, Outcome},
        tank::Tank,
    },
    world::VoxelMap,
};

/// The trails in the JS's order.
pub const TRAIL_ORDER: [&str; 3] = ["colonnello", "mappa", "macellaio"];

/// A trail's step.
#[derive(Clone, Debug, PartialEq, Default, Deserialize)]
pub struct Step {
    /// find, scouts, camp, sabotage, warlord.
    pub kind: String,
    /// Its mark on the map.
    pub tag: String,
    /// What to do.
    pub text: String,
}

/// A trail (`CHAINS`).
#[derive(Clone, Debug, PartialEq, Default, Deserialize)]
pub struct TrailDef {
    /// Its id.
    #[serde(skip)]
    pub id: String,
    /// Its name.
    pub name: String,
    /// The steps.
    #[serde(default)]
    pub steps: Vec<Step>,
    /// colonel, depot, butcher.
    #[serde(default)]
    pub reward: String,
}

impl TrailDef {
    /// The trail of entry `id`'s fields.
    pub fn from_fields(id: &str, fields: &toml::Table) -> Result<Self, String> {
        let mut t: TrailDef = toml::Value::Table(fields.clone()).try_into().map_err(|e| format!("trail {id}: {e}"))?;
        t.id = id.to_owned();
        Ok(t)
    }
}

/// At a new campaign (`seedChains`): two trails start, one in a sector of depth 1 and one of depth 2.
pub fn seed_chains(cat: &Catalog, c: &mut Camp) {
    let mut ids: Vec<String> = cat.trails.iter().map(|t| t.id.clone()).collect();
    for i in (1..ids.len()).rev() {
        let j = c.dice.below(i + 1);
        ids.swap(i, j);
    }
    c.chains.clear();
    for (k, id) in ids.into_iter().take(2).enumerate() {
        c.chains.insert(id.clone(), ChainState { step: 0, done: false });
        let col = c.nodes_at_depth(1 + k as u8);
        let n = col[c.dice.below(col.len())];
        c.nodes[n].chain = Some((id, 0));
    }
}

/// A trail step done (`sideDone`): the next waits in the sectors ahead of `n`, or the trail is finished. Returns the
/// radio's line, and the reward when it is finished.
pub fn step_done(cat: &Catalog, c: &mut Camp, n: usize, id: &str, step: u32) -> (String, Option<String>) {
    let Some(def) = cat.trails.iter().find(|t| t.id == id) else { return (String::new(), None) };
    let ch = c.chains.entry(id.to_owned()).or_insert(ChainState { step: 0, done: false });
    ch.step = step + 1;
    if (ch.step as usize) < def.steps.len() {
        let next = def.steps[ch.step as usize].text.to_lowercase();
        let s = ch.step;
        for a in c.ahead_of(n) {
            c.nodes[a].chain = Some((id.to_owned(), s));
        }
        return (format!("{}: fatto. La pista continua nel prossimo settore ({next}).", def.name), None);
    }
    ch.done = true;
    (String::new(), Some(def.reward.clone()))
}

/// Leaving with a step undone (`chainLeave`): the trail follows into the sectors ahead.
pub fn leave(c: &mut Camp, n: usize, id: &str, step: u32) {
    for a in c.ahead_of(n) {
        c.nodes[a].chain = Some((id.to_owned(), step));
    }
}

/// The step of the trail being played in this sector (`state.side`).
#[derive(Clone, Debug, Default)]
pub struct Side {
    /// The trail and the step.
    pub id: String,
    /// See `id`.
    pub step: u32,
    /// The kind, as played (sabotage is a spot to reach for now); its mark; what to do.
    pub kind: String,
    /// See `kind`.
    pub tag: String,
    /// See `kind`.
    pub text: String,
    /// Where it is, metres.
    pub target: Option<Vec2>,
    /// The band to wipe out (scouts), the camp to take, the warlord (his squad and index).
    pub band: Option<usize>,
    /// See `band`.
    pub camp: Option<usize>,
    /// See `band`: the warlord's name, which his vehicle carries.
    pub boss: Option<String>,
    /// Done.
    pub done: bool,
}

/// The trail in this sector.
#[derive(Resource, Default, Clone, Debug)]
pub struct SideTrail {
    /// Looked at.
    pub ready: bool,
    /// The step played here.
    pub side: Option<Side>,
    dice: Option<Dice>,
}

/// The map, the mission, the fight and the men, when the sector stands.
type MapParts<'w> = (Option<Res<'w, VoxelMap>>, Option<Res<'w, Mission>>, Option<ResMut<'w, Battle>>, Option<ResMut<'w, Infantry>>);

/// Once the camps stand: the step of a trail waiting in this sector, set on the map (`chainSetup`).
pub fn setup(cfg: Res<GameConfig>, run: Res<CampaignRun>, play: Res<SectorPlay>, mut st: ResMut<SideTrail>, (map, mission, battle, inf): MapParts, tanks: Query<&Tank>, mut fleet: ResMut<crate::horde::Fleet>) {
    let (Some(map), Some(m), Some(mut b), Some(mut inf)) = (map, mission, battle, inf) else { return };
    if st.ready || !play.ready {
        return;
    }
    let Ok(t) = tanks.single() else { return };
    st.ready = true;
    let cat = &run.cat;
    let node = &run.camp().nodes[run.save.node];
    let Some((id, step)) = node.chain.clone().filter(|_| !node.fin) else { return };
    let Some(def) = cat.trails.iter().find(|d| d.id == id) else { return };
    if run.camp().chains.get(&id).is_none_or(|c| c.done || c.step != step) {
        return;
    }
    let Some(s) = def.steps.get(step as usize) else { return };
    let mut d = Dice::new(run.save.sector_seed() as u32 ^ 0x7a11_5eed);
    let tier = sector_tier(node.col);
    let side_m = map.side_m();
    let far = |d: &mut Dice| {
        let k = 0.3 + 0.5 * d.next() as f32;
        let side = (15.0 + 20.0 * d.next() as f32) * if d.next() < 0.5 { 1.0 } else { -1.0 };
        along(t.pos, m.exit, k, side, side_m)
    };
    let mut side = Side { id: id.clone(), step, kind: s.kind.clone(), tag: s.tag.clone(), text: s.text.clone(), ..Side::default() };
    match s.kind.as_str() {
        "scouts" => {
            let p = far(&mut d);
            let q = foe_quality(cat, tier, &run.doc, node.col, d.next());
            let wps = vec![p, p + Vec2::new(12.0, 0.0), p + Vec2::new(0.0, 12.0)];
            let kinds = squad_kinds(q, &run.doc, 6, &mut || d.next() as f32);
            side.band = horde_band(&cfg, cat, &map, &mut inf, &mut b, p, &kinds, q, tier, wps, None).map(|x| x.0);
            side.target = Some(p);
        }
        "camp" if !play.camps.is_empty() => {
            let i = d.below(play.camps.len());
            side.camp = Some(i);
            side.target = Some(play.camps[i].at);
        }
        "sabotage" => {
            // the Butcher's fuel (`chainStep` sabotage): a depot by the first camp, in its band, else far off on its own
            let (p, band) = match play.camps.first() {
                Some(c) => (c.at + Vec2::new(-6.0, 6.0), Some(c.band)),
                None => (far(&mut d), None),
            };
            fleet.ask(crate::horde::Spawn { kind: "depot".into(), at: p, spread: 4.0, tier, band, wps: vec![p], alert: None, hp_k: 1.0, title: Some(super::sector::DEPOT.into()) });
            side.boss = Some(super::sector::DEPOT.into());
            side.target = Some(p);
        }
        "warlord" => {
            let p = far(&mut d);
            let tier = tier.max(2);
            let q = foe_quality(cat, tier + 1, &run.doc, node.col, d.next());
            let wps: Vec<Vec2> = (0..3).map(|k| p + Vec2::from_angle(k as f32 * 2.1) * 14.0).collect();
            if let Some((bi, _)) = horde_band(&cfg, cat, &map, &mut inf, &mut b, p, &super::sector::ESCORT, q, tier, wps.clone(), None) {
                super::sector::warlord(&mut fleet, cat, p, tier, bi, wps, "Il Macellaio");
                side.boss = Some("Il Macellaio".into());
            }
            side.target = Some(p);
        }
        _ => {
            // find (and what the port cannot set yet: a spot to reach), guarded
            side.kind = "find".into();
            let p = far(&mut d);
            let q = foe_quality(cat, tier, &run.doc, node.col, d.next());
            let wps = vec![p, p + Vec2::new(8.0, 0.0), p + Vec2::new(0.0, 8.0)];
            let kinds = squad_kinds(q, &run.doc, 2 + usize::from(tier), &mut || d.next() as f32);
            horde_band(&cfg, cat, &map, &mut inf, &mut b, p + Vec2::splat(5.0), &kinds, q, tier, wps, None);
            side.target = Some(p);
        }
    }
    b.say("Pista", &format!("{} ({}/{}): {}. E' segnato sulla mappa.", def.name, step + 1, def.steps.len(), side.text));
    println!("rustline campagna: pista {} passo {} ({})", def.name, step + 1, side.kind);
    st.side = Some(side);
    st.dice = Some(d);
}

/// What the trail's reward reaches.
#[derive(bevy::ecs::system::SystemParam)]
pub struct RewardCtx<'w, 's> {
    cfg: Res<'w, GameConfig>,
    scrap: ResMut<'w, Scrap>,
    link: ResMut<'w, SquadLink>,
    lo: Option<ResMut<'w, Loadout>>,
    lcat: Option<Res<'w, LCatalog>>,
    guns: Query<'w, 's, &'static mut Gun>,
}

/// A random advanced system not owned (`randomSystem`, the active ones first when asked), given (`giveSystem`): its
/// name and where it went.
fn give_system(r: &mut RewardCtx, active_first: bool, dice: &mut Dice) -> Option<String> {
    let (lo, lc) = (r.lo.as_deref_mut()?, r.lcat.as_deref()?);
    let pool: Vec<&crate::systems::loadout::SystemDef> = lc.systems.iter().filter(|s| !lo.owned.contains(&s.id)).collect();
    let act: Vec<&crate::systems::loadout::SystemDef> = pool.iter().copied().filter(|s| s.active).collect();
    let from = if active_first && !act.is_empty() { act } else { pool };
    if from.is_empty() {
        return None;
    }
    let s = from[dice.below(from.len())].clone();
    lo.owned.push(s.id.clone());
    let on = (lo.systems.len() as u32) < lc.slots && lo.mount(lc, &s.id).is_ok();
    Some(format!("{}{}", s.name, if on { " (montato)" } else { " (in magazzino: montalo all'officina, all'uscita)" }))
}

/// Each frame: the step done (`chainUpdate`), then the next step ahead or the reward (`sideDone`).
pub fn step(mut run: ResMut<CampaignRun>, play: Res<SectorPlay>, mut st: ResMut<SideTrail>, (map, mission, battle, inf): MapParts, (tanks, fleet, mut sfx): (Query<&Tank>, Res<crate::horde::Fleet>, ResMut<super::CampaignSfx>), mut r: RewardCtx) {
    let (Some(map), Some(m), Some(mut b), Some(mut inf)) = (map, mission, battle, inf) else { return };
    if m.outcome != Outcome::Playing || run.screen != ScreenMode::Shut {
        return;
    }
    let Some(side) = st.side.clone().filter(|s| !s.done) else { return };
    let Ok(t) = tanks.single() else { return };
    let wiped = |bi: usize| b.bands.get(bi).and_then(|band| inf.squads.get(band.squad)).is_some_and(|q| q.soldiers.iter().all(|x| !x.alive()));
    let done = match side.kind.as_str() {
        "find" => side.target.is_some_and(|p| p.distance(t.pos) < 5.0),
        "scouts" => side.band.is_none_or(wiped),
        "camp" => side.camp.and_then(|i| play.camps.get(i)).is_some_and(|c| c.how.is_some()),
        "warlord" | "sabotage" => side.boss.as_deref().is_none_or(|n| fleet.fallen(n)),
        _ => false,
    };
    if !done {
        return;
    }
    if let Some(s) = st.side.as_mut() {
        s.done = true;
    }
    // a trail's step done: the coin (js missions.js:218)
    sfx.0.push(crate::presentation::sound::SfxKind::Coin);
    let cat = run.cat.clone();
    let n = run.save.node;
    let (line, reward) = step_done(&cat, &mut run.save.camp, n, &side.id, side.step);
    if !line.is_empty() {
        b.say("Pista", &line);
    }
    let Some(reward) = reward else { return };
    let mut dice = st.dice.unwrap_or_else(|| Dice::new(13));
    match reward.as_str() {
        "colonel" => {
            let kinds: Vec<String> = ["radio", "mg", "rifle", "rifle"].iter().map(|k| (*k).to_owned()).collect();
            let at = t.pos - Vec2::splat(4.0);
            let left = join(&r.cfg, &run, &mut inf, &map, &mut r.link, &mut b, &kinds, "Scorta del colonnello", at, 0, 2);
            r.scrap.0 += 60 + left as i32;
            b.say("Colonnello Brandi", "Vi devo la vita. La mia scorta e' vostra, e conosco questi posti. (+60 rottami)");
        }
        "depot" => {
            b.tank_hp = b.tank_max;
            let max = r.cfg.gun.ammo;
            if let Some(mut g) = r.guns.iter_mut().next() {
                for k in 0..g.ammo.len() {
                    let room = max.saturating_sub(g.ammo.iter().sum());
                    g.ammo[k] += room.min(99);
                }
            }
            let sys = give_system(&mut r, false, &mut dice);
            r.scrap.0 += 80;
            b.say("Pista", &format!("La mappa porta a un deposito dell'esercito: riparazioni, rastrelliere piene, 80 rottami{}.", sys.map(|s| format!(" e {s}")).unwrap_or_default()));
        }
        "butcher" => {
            r.scrap.0 += 140;
            let mut lines = Vec::new();
            for f in cat.factions.clone() {
                add_rep(&cat, &mut run.save.camp, &f, 10, true, &mut lines);
            }
            for (w, l) in lines {
                b.say(&w, &l);
            }
            let sys = give_system(&mut r, true, &mut dice);
            b.say("Pista", &format!("Il Macellaio e' morto: tutte le fazioni ne parlano. +140 rottami{}.", sys.map(|s| format!(", {s}")).unwrap_or_default()));
        }
        _ => {}
    }
    println!("rustline campagna: pista finita, ricompensa {reward}");
    st.dice = Some(dice);
}

/// The trail's line for the sector (`chainHudLine`): "Pista 1/3: ... - 120 m".
pub fn trail_line(st: &SideTrail, cat: &Catalog, tank: Vec2) -> Option<String> {
    let s = st.side.as_ref().filter(|s| !s.done)?;
    let n = cat.trails.iter().find(|t| t.id == s.id).map_or(0, |t| t.steps.len());
    let d = s.target.map(|p| format!(" - {} m", p.distance(tank).round())).unwrap_or_default();
    Some(format!("Pista {}/{n}: {}{d}", s.step + 1, s.text))
}

/// The trail's mark on the ground: a gold ring and a post on its spot.
pub fn draw(st: Res<SideTrail>, map: Option<Res<VoxelMap>>, mut gizmos: Gizmos) {
    let (Some(map), Some(s)) = (map, st.side.as_ref()) else { return };
    let Some(p) = s.target.filter(|_| !s.done) else { return };
    let g = ground_y(&map, p);
    gizmos.circle(Isometry3d::new(Vec3::new(p.x, g + 0.3, p.y), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)), 8.0, hex(GOLD, 1.0));
    gizmos.line(Vec3::new(p.x, g, p.y), Vec3::new(p.x, g + 6.0, p.y), hex(GOLD, 1.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cat() -> Catalog {
        let (content, _) = crate::content::data::load(std::path::Path::new("data")).unwrap();
        Catalog::from_content(&content)
    }

    #[test]
    fn a_new_campaign_starts_two_trails_in_its_early_sectors() {
        let c = cat();
        assert_eq!(c.trails.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), TRAIL_ORDER.to_vec());
        assert_eq!(c.trails[2].steps[2].kind, "warlord");
        let mut camp = Camp::new(&c, 11);
        seed_chains(&c, &mut camp);
        assert_eq!(camp.chains.len(), 2);
        let marked: Vec<&crate::campaign::region::Node> = camp.nodes.iter().filter(|n| n.chain.is_some()).collect();
        assert_eq!(marked.len(), 2);
        assert!(marked.iter().all(|n| !n.fin && n.chain.as_ref().unwrap().1 == 0));
        let mut again = Camp::new(&c, 11);
        seed_chains(&c, &mut again);
        assert_eq!(again.chains, camp.chains, "the campaign's dice");
    }

    #[test]
    fn a_step_done_waits_ahead_and_the_last_pays_the_reward() {
        let c = cat();
        let mut camp = Camp::new(&c, 11);
        let n = camp.cur;
        camp.chains.insert("mappa".into(), ChainState { step: 0, done: false });
        let (line, reward) = step_done(&c, &mut camp, n, "mappa", 0);
        assert!(line.starts_with("La mappa del deposito: fatto. La pista continua nel prossimo settore (recupera il secondo"), "{line}");
        assert_eq!(reward, None);
        let ahead = camp.ahead_of(n);
        assert!(!ahead.is_empty());
        assert!(ahead.iter().all(|&a| camp.nodes[a].chain == Some(("mappa".into(), 1))));
        step_done(&c, &mut camp, n, "mappa", 1);
        let (_, reward) = step_done(&c, &mut camp, n, "mappa", 2);
        assert_eq!(reward.as_deref(), Some("depot"));
        assert!(camp.chains["mappa"].done);
        // left undone, the step follows the tank
        let mut camp = Camp::new(&c, 11);
        leave(&mut camp, n, "colonnello", 1);
        assert!(camp.ahead_of(n).iter().all(|&a| camp.nodes[a].chain == Some(("colonnello".into(), 1))));
    }
}
