//! The people met in a sector and the side jobs (js/campaign.js `setupSector`'s npcs, the event window `drawEvent`,
//! `joinSquad`, `ambush`, the side jobs in `campaignUpdate`; js/factions.js `setupFactions`, `factionUpdate`,
//! `factionAttack`, `raidOn` @35266ce). The rules of what they say and do are the schede ([`super::storylets`]).
//!
//! - **On the road**: one or two people by the way to the exit, each a road scheda (`pickRoadScheda`), away from the
//!   start, the camps and each other. Seen from 46 m, the radio says so; driving within `npc_radius`, the tank stops
//!   and their window opens, the game paused.
//! - **The settlement**: in a faction's zone, its people on the settlement the map built for it (by the road when
//!   there is none); the deserters stop the tank at their checkpoint. A hostile faction's window stays shut. Driving off and back opens it again while something is left to
//!   do there. A thriving one sends two volunteers.
//! - **The window**: the scheda's text and choices (1-9 or a click); the outcome, then Enter or a click goes on.
//! - **Side jobs**: destroy a camp, kill raiders, carry a crate to the exit, defend the place from a raid
//!   (`raid_delay` seconds on). Done, they pay; a defence also repairs, sends men, and the place thrives.
//!
//! What the port has no world for yet is said on the console: the rats' scouts
//! (the fog of the minimap is the interface's), the rats on the wrecks (no wrecks to strip). The people stand as a
//! marker on the ground: the port has no neutral figures yet. Men who join make a squad of their own (the JS first
//! fills a squad with room).

use crate::horde::trades::{squad_kinds};
use bevy::{prelude::*, window::PrimaryWindow};

use super::{
    CampaignRun,
    barracks::max_squads,
    dice::Dice,
    doctrine::{exp_of, foe_quality, morale_cap, sector_doctrine, train_of},
    economy::Scrap,
    factions::{add_rep, attack_size, rep_label},
    gifts::{self, Gift, Spot},
    screen::{DIM, GOLD, HEAD, TEXT, hex, plain},
    sector::{SectorPlay, along, horde_band},
    squads::{SquadLink, role_for},
    storylets::{self, Job, Npc, Order, Sv, Window},
    territory::{add_deed, add_str, fac_of, place_name, set_settle},
};
use crate::{
    config::GameConfig,
    systems::{
        combat::Battle,
        gunnery::Gun,
        infantry::{Infantry, Posture, Side},
        loadout::{Catalog as LCatalog, Loadout, STD_IDS},
        mission::{Mission, Outcome},
        tank::Tank,
    },
    world::VoxelMap,
};

type Win = bevy::window::Window;

/// The map, the mission, the fight and the men, when the sector stands.
type MapParts<'w> = (Option<Res<'w, VoxelMap>>, Option<Res<'w, Mission>>, Option<ResMut<'w, Battle>>, Option<ResMut<'w, Infantry>>);

/// An open window: whose, the window, the outcome once a choice is made.
#[derive(Clone, Debug, Default)]
pub struct Open {
    /// The people's index in [`Encounters::npcs`].
    pub npc: usize,
    /// The window.
    pub win: Window,
    /// The outcome's text.
    pub res: Option<String>,
    /// The window asks who a super specialist of the Rats' goes to: which, and what each choice stands for
    /// ([`super::gifts`]).
    pub gift: Option<(Gift, Vec<Spot>)>,
}

/// The people of the sector, the side jobs, the window.
#[derive(Resource, Default, Clone, Debug)]
pub struct Encounters {
    /// The people are placed.
    pub ready: bool,
    /// See the type.
    pub npcs: Vec<Npc>,
    /// See the type.
    pub jobs: Vec<Job>,
    /// See [`Open`].
    pub open: Option<Open>,
    /// A faction's armed men on the map: their band, the faction, their fall counted.
    pub groups: Vec<(usize, String, bool)>,
    /// The Horde's camps are known (`campsKnown`).
    pub camps_known: bool,
    /// Where a settlement's scouts were hired since the unlockable objectives last looked (the «rivela» effect):
    /// each finds one of them ([`super::hidden`], design/ia-generale.md §4.2).
    pub reveals: Vec<Vec2>,
    /// The window must be drawn again; its buttons (a choice's place in the window, `usize::MAX` to go on).
    pub dirty: bool,
    /// See `dirty`.
    pub hits: Vec<(Rect, usize)>,
    /// The deserters' barrier pole is up: the toll is paid (js `sbarra`).
    pub barrier_up: bool,
    /// A faction's armed men on the field (design/fazioni.md 4.4, steps F0-F1): their squad, their faction. They turn
    /// on the tank when its standing with them falls to hostile ([`take_stance`]).
    pub militia: Vec<(usize, String)>,
    /// A faction's people who do not fight (F1: the healer, the merchant, the reader): their squad, their faction
    /// ([`civil_stance`]).
    pub people: Vec<(usize, String)>,
    /// The automatic look at a settlement (`RUSTLINE_AUTO_FAC`): the Horde's band sent at it, if any, the militia's
    /// shots counted, the next report's time.
    pub probe: Option<(Option<usize>, u32, f32)>,
    /// What the schede's choices told the factions' objectives since they last looked (the «obiettivo» effect,
    /// [`super::factobj`], design/fazioni.md §4.1).
    pub acts: Vec<String>,
    /// Where the leader of the hunt the deserters told of would come in, metres, till he does ([`super::factobj`],
    /// design/fazioni.md §4.2).
    pub leader_at: Option<Vec2>,
    /// A super specialist of the Rats' to ask about, as soon as no window is open ([`super::gifts::ask_window`]).
    pub ask: Option<Gift>,
    /// Whose cloth flies over the settlement ([`super::banners`]), once its flag is up.
    pub flown: Option<String>,
    dice: Option<Dice>,
}

/// The window on screen.
#[derive(Component)]
pub struct EventScreen;

/// A faction's armed men sent at the tank from `from` (`factionAttack`): `men` and the faction's strength, its tier,
/// its doctrine's quality, its own training. Returns the band, its quality and doctrine.
#[allow(clippy::too_many_arguments)]
pub fn faction_attack(cfg: &GameConfig, run: &CampaignRun, inf: &mut Infantry, map: &VoxelMap, b: &mut Battle, f: &str, from: Vec2, men: i32, tank: Vec2, dice: &mut Dice) -> Option<(usize, u8, &'static str)> {
    let cat = &run.cat;
    let node = &run.save.camp.nodes[run.save.node];
    let (men, tier) = attack_size(run.camp(), node, f, men);
    let fdoc = sector_doctrine(Some(f), None);
    let q = foe_quality(cat, tier, fdoc, node.col, dice.next());
    let s = match inf.spawn_band(map, &cfg.infantry, &cfg.role, &cfg.pathing, from, &cfg.enemy.role, men, cfg.enemy.hp, Side::Raider) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("rustline campagna: gli uomini dei {f} non scendono, {e}");
            return None;
        }
    };
    // its men of its doctrine's trades (`squadKinds`: the Rats' rabble and dogs, the Cult's kamikazes and flamers)
    let kinds = squad_kinds(q, fdoc, men, &mut || dice.next() as f32);
    crate::horde::trades::assign(&cfg.role, inf, s, &kinds);
    // F1 (design/fazioni.md 3): a faction with men of its own sends them, in its clothes (the cult keeps its
    // doctrine's zealots, kamikazes and flamers, the Horde's own trades)
    if let Some((own, _)) = cat.militia.get(f).filter(|(m, _)| !m.is_empty() && f != "culto") {
        for (k, x) in inf.squads[s].soldiers.iter_mut().enumerate() {
            if let Some(r) = cfg.role.iter().position(|d| d.id == own[k % own.len()]) {
                x.role = r;
            }
        }
    }
    inf.squads[s].faction = Some(f.to_owned());
    // a faction's own training (`FACTION_TRAIN`): the deserters were soldiers, the cult are zealots
    let own = match f {
        "disertori" => Some("regular"),
        "culto" => Some("fanatic"),
        _ => None,
    };
    if let Some(tr) = own {
        let cap = morale_cap(cat, tr, u32::from(tier.saturating_sub(1)));
        for x in &mut inf.squads[s].soldiers {
            (x.morale, x.morale_max) = (cap, cap);
        }
    }
    // F1 (design/percezione-informazione.md §6.3): calm, sent to where the meeting was; it fights once it sees
    b.add_band(&cfg.ai, s, men, q, vec![from, tank]);
    let bi = b.bands.len() - 1;
    b.say(&cat.t(&format!("faction.{f}.short")), "Aprite il fuoco!");
    println!("rustline campagna: {} all'attacco, {men} uomini, qualita' {q} ({fdoc})", cat.t(&format!("faction.{f}.short")));
    Some((bi, q, fdoc))
}

/// How a local faction's men stand toward the tank (design/fazioni.md 4.4, the third side), by its standing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    /// From `rep_friend` up: they fire at the Horde, never at us.
    Friend,
    /// Between: they fire only back at who fired at them.
    Neutral,
    /// From minus `rep_friend` down: they fire at us on sight.
    Hostile,
}

/// Faction `f`'s stance by its standing in `c`.
pub fn stance(cat: &super::catalog::Catalog, c: &super::region::Camp, f: &str) -> Stance {
    match rep_label(cat, c, f) {
        "amici" => Stance::Friend,
        "ostili" => Stance::Hostile,
        _ => Stance::Neutral,
    }
}

/// Squad `s`, a local faction's men, takes stance `st`: friendly or neutral a ward of the player's side (not ours to
/// command), firing at will or only back; hostile a band of the raiders' side holding where its men stand, its index
/// in [`Battle::bands`] returned. A hostile squad stays hostile.
pub fn take_stance(ai: &crate::systems::ai::AiCfg, inf: &mut Infantry, b: &mut Battle, s: usize, st: Stance) -> Option<usize> {
    let q = inf.squads.get_mut(s)?;
    if q.side == Side::Raider {
        return None;
    }
    match st {
        Stance::Friend | Stance::Neutral => {
            q.ward = true;
            q.num = 0;
            q.ally = st == Stance::Friend;
            q.posture = if st == Stance::Friend { Posture::Free } else { Posture::Return };
            None
        }
        Stance::Hostile => {
            let alive: Vec<Vec2> = q.soldiers.iter().filter(|m| m.alive()).map(|m| m.pos).collect();
            let at = alive.iter().copied().sum::<Vec2>() / alive.len().max(1) as f32;
            (q.side, q.ward, q.posture, q.ally) = (Side::Raider, false, Posture::Free, false);
            b.add_band(ai, s, alive.len(), 2, vec![at]);
            Some(b.bands.len() - 1)
        }
    }
}

/// One of a faction's people who do not fight (design/fazioni.md 3, F1: the healer, the merchant, the reader) takes
/// stance `st`: never firing; friendly or neutral a ward of the player's side, its healer helping our men only friendly
/// ([`crate::systems::jobs`]); hostile on the raiders' side with no band, so that the tank may fire at them.
pub fn civil_stance(inf: &mut Infantry, s: usize, st: Stance) {
    let Some(q) = inf.squads.get_mut(s) else { return };
    if st == Stance::Hostile {
        (q.side, q.ward, q.ally) = (Side::Raider, false, false);
    } else {
        (q.ward, q.num, q.ally) = (true, 0, st == Stance::Friend);
    }
    q.posture = Posture::Hold;
}

/// A faction's men round `at` (design/fazioni.md 3, F0-F1): its armed men (`faction.<f>.militia`) and one more for each
/// step of its fortification `fort` (`militia_fort_k`), in squads of four at most, and each of its people who do not
/// fight (`.civil`) by himself; our models in the faction's clothes, standing as `st` says. With `perch` (a tower's top,
/// metres) its lookout, the first sniper, stands up there alone. Returns the armed squads, the people's squads and,
/// hostile, the armed squads' bands.
#[allow(clippy::too_many_arguments)]
pub fn militia(cfg: &GameConfig, cat: &super::catalog::Catalog, inf: &mut Infantry, map: &VoxelMap, b: &mut Battle, f: &str, at: Vec2, fort: u8, st: Stance, perch: Option<Vec3>) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
    let Some((men, civil)) = cat.militia.get(f) else { return (Vec::new(), Vec::new(), Vec::new()) };
    let mut roles = men.clone();
    if let Some(first) = men.first() {
        for _ in 0..u32::from(fort) * cat.r("factions.militia_fort_k").max(0.0) as u32 {
            roles.insert(0, first.clone());
        }
    }
    let short = cat.t(&format!("faction.{f}.short"));
    let name = |k: &str, or: &str| {
        let key = format!("faction.{f}.{k}");
        let t = cat.t(&key);
        format!("{} ({short})", if t == key { or.to_owned() } else { t })
    };
    // (armed, roles, name, spot, perch)
    let mut groups: Vec<(bool, Vec<String>, String, Vec2, Option<Vec3>)> = Vec::new();
    if let Some(top) = perch
        && let Some(i) = roles.iter().position(|r| r == "sniper")
    {
        roles.remove(i);
        groups.push((true, vec!["sniper".into()], name("lookout", "Vedetta"), Vec2::new(top.x, top.z), Some(top)));
    }
    groups.extend(roles.chunks(4).enumerate().map(|(k, c)| (true, c.to_vec(), name("militia", "Milizia"), at + Vec2::new(-4.0 + 8.0 * k as f32, -3.0), None)));
    groups.extend(civil.iter().enumerate().map(|(k, c)| (false, vec![c.clone()], name("civil", "Civile"), at + Vec2::new(1.5 + 2.5 * k as f32, 1.5), None)));
    let (mut squads, mut people, mut bands) = (Vec::new(), Vec::new(), Vec::new());
    for (armed, roles, name, p, top) in groups {
        let s = match inf.spawn_band(map, &cfg.infantry, &cfg.role, &cfg.pathing, p, &roles[0], roles.len(), cfg.infantry.hp, Side::Player) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("rustline campagna: gli uomini dei {f} non scendono, {e}");
                continue;
            }
        };
        for (x, role) in inf.squads[s].soldiers.iter_mut().zip(&roles) {
            if let Some(r) = cfg.role.iter().position(|d| &d.id == role) {
                x.role = r;
            }
        }
        // the lookout up on the tower's deck, where he waits (design/fazioni.md 3.1, fortification 2)
        if let (Some(top), Some(x)) = (top, inf.squads[s].soldiers.first_mut()) {
            (x.pos, x.prev, x.y, x.hold, x.dest) = (Vec2::new(top.x, top.z), Vec2::new(top.x, top.z), top.y, true, None);
            x.path.clear();
        }
        let q = &mut inf.squads[s];
        (q.name, q.named, q.faction, q.ward, q.num) = (name, true, Some(f.to_owned()), true, 0);
        if armed {
            bands.extend(take_stance(&cfg.ai, inf, b, s, st));
            squads.push(s);
        } else {
            civil_stance(inf, s, st);
            people.push(s);
        }
    }
    (squads, people, bands)
}

/// What the schede see of the sector, without the map: the campaign, the catalog, the dice. The caller fills in the
/// tank, the racks, the loadout and the men.
fn sector_view<'a>(run: &'a CampaignRun, camp: &'a mut super::region::Camp, dice: Dice) -> Sv<'a> {
    Sv {
        cat: &run.cat,
        camp,
        node: run.save.node,
        scrap: 0,
        hp: 1.0,
        max_hp: 1.0,
        ammo: Vec::new(),
        ammo_max: 0,
        weapons: Vec::new(),
        systems: Vec::new(),
        slot_free: false,
        std: Vec::new(),
        std_max: 0,
        men: Vec::new(),
        camp_near: None,
        kills: 0,
        t: 0.0,
        dice,
        out: Vec::new(),
        radio: Vec::new(),
    }
}

/// Once the camps and the mission stand: the people on the road, the settlement's, a thriving settlement's
/// volunteers (`setupSector`, `setupFactions`).
#[allow(clippy::too_many_arguments)]
pub fn setup(
    cfg: Res<GameConfig>,
    mut run: ResMut<CampaignRun>,
    play: Res<SectorPlay>,
    mut enc: ResMut<Encounters>,
    (map, mission, battle, inf): MapParts,
    mut link: ResMut<SquadLink>,
    mut tanks: Query<&mut Tank>,
    land: Option<Res<crate::world::MapLand>>,
) {
    let (Some(map), Some(m), Some(mut b), Some(mut inf)) = (map, mission, battle, inf) else { return };
    if enc.ready || !play.ready {
        return;
    }
    let Ok(mut t) = tanks.single_mut() else { return };
    enc.ready = true;
    let mut dice = Dice::new(run.save.sector_seed() as u32 ^ 0x5c4e_da17);
    let node = run.save.camp.nodes[run.save.node].clone();
    let side_m = map.side_m();
    let (start, exit) = (t.pos, m.exit);
    let cat = run.cat.clone();
    // the people met on the way: by the road, away from the camps
    let want = if node.fin { 0 } else { 1 + usize::from(dice.next() < 0.5) };
    let mut used = std::collections::BTreeSet::new();
    for k in 0..want {
        for _ in 0..30 {
            let side = if dice.next() < 0.5 { 7.0 } else { -7.0 };
            let q = along(start, exit, 0.18 + dice.next() as f32 * 0.6, side, side_m);
            if q.distance(start) < 18.0 || play.camps.iter().any(|c| c.at.distance(q) < 26.0) || enc.npcs.iter().any(|o| o.at.distance(q) < 24.0) {
                continue;
            }
            let mut camp = run.save.camp.clone();
            let mut sv = sector_view(&run, &mut camp, dice);
            let picked = storylets::pick_road(&cat, &mut sv, node.faction.as_deref(), &used, node.col == 0 && k == 0).cloned();
            dice = sv.dice;
            let Some(s) = picked else { break };
            used.insert(s.id.clone());
            enc.npcs.push(Npc { at: q, scheda: Some(s.id.clone()), kind: s.figura.clone().unwrap_or_else(|| "rifle".into()), n: s.figure.unwrap_or(2), ..Npc::default() });
            break;
        }
    }
    // the settlement's people (`setupFactions`)
    if let Some(f) = node.faction.clone().filter(|_| !node.fin) {
        // on the settlement's place (js `sites.settle`), else by the road
        let settle = land.as_ref().and_then(|l| l.made.settle);
        let pos = settle.map_or_else(|| along(start, exit, 0.45, 9.0, side_m), |s| Vec2::new(s.at[0] as f32, s.at[1] as f32) / 10.0);
        let host = rep_label(&cat, run.camp(), &f) == "ostili";
        enc.npcs.extend(settlement(&cat, run.camp(), run.save.node, pos, settle.is_some()));
        // F0-F1 (design/fazioni.md 3, 4.4): the settlement's armed men and people on its place, by the tank's standing;
        // the window opens by its people, the first of them (or its armed men)
        if settle.is_some() && peopled(&cat, run.camp(), run.save.node) {
            let fort = super::settle_fort(&cat, super::territory::fac_str(run.camp(), &f));
            let st = stance(&cat, run.camp(), &f);
            let perch = settle.and_then(|s| s.perch).map(|[x, y, z]| Vec3::new(x as f32, y as f32, z as f32) / 10.0);
            let (squads, people, bands) = militia(&cfg, &cat, &mut inf, &map, &mut b, &f, pos, fort, st, perch);
            println!("rustline campagna: milizia dei {f}, {} squadre e {} civili, {:?} (fortificazione {fort}{})", squads.len(), people.len(), st, if perch.is_some() { ", vedetta sulla torre" } else { "" });
            if let Some(at) = people.first().or(squads.first()).and_then(|&s| inf.squads[s].soldiers.first()).map(|m| m.pos)
                && let Some(p) = enc.npcs.last_mut()
            {
                p.at = at;
            }
            enc.militia.extend(squads.into_iter().map(|s| (s, f.clone())));
            enc.people.extend(people.into_iter().map(|s| (s, f.clone())));
            enc.groups.extend(bands.into_iter().map(|bi| (bi, f.clone(), false)));
        }
        // the automatic look at a settlement (`RUSTLINE_AUTO_FAC`, design/fazioni.md F0's photos): the tank on its alley
        // toward the start, facing it, its window shut (the camera follows the tank)
        if std::env::var_os("RUSTLINE_AUTO_FAC").is_some() && settle.is_some() {
            // on an alley, 20 m from the square's middle (the alleys run out of its sides)
            let mid = pos - Vec2::new(0.0, 3.0);
            let d = start - mid;
            // (away from the start: the game camera looks up the map, so the village stands ahead of the tank on screen)
            let off = -if d.x.abs() > d.y.abs() { Vec2::new(d.x.signum(), 0.0) } else { Vec2::new(0.0, d.y.signum()) };
            t.pos = mid + off * 20.0;
            // (the others' places, F1, have no alleys: the tank beside the place on open ground, the place up the
            // screen from it)
            if f != "coloni" {
                let open = |q: Vec2| inf.nav.cell_at(q).is_some_and(|c| inf.nav.standable(c, &cfg.pathing) && inf.nav.made[inf.nav.idx_of(c)] == crate::systems::pathing::TOP_GROUND);
                // (the camera's start yaw puts the screen's top toward -x +z: the tank on the other side)
                let u = Vec2::new(0.707, -0.707);
                let off = [(0.0, 14.0), (0.35, 14.0), (-0.35, 14.0), (0.0, 19.0), (0.6, 17.0), (-0.6, 17.0)].map(|(a, r)| Vec2::from_angle(a).rotate(u) * r).into_iter().find(|&o| open(pos + o)).unwrap_or(u * 14.0);
                t.pos = pos + off;
            }
            t.heading = if f == "coloni" { (-off.x).atan2(-off.y) } else { (pos.x - t.pos.x).atan2(pos.y - t.pos.y) };
            (t.turret_yaw, t.speed) = (t.heading, 0.0);
            if let Some(p) = enc.npcs.last_mut() {
                (p.seen, p.done) = (true, true);
            }
            println!("rustline campagna: prova, il carro sul vicolo del borgo dei {f} ({:.0} {:.0})", pos.x, pos.y);
            // friendly, a band of the Horde at the village from the far side: the militia fights it
            let band = (stance(&cat, run.camp(), &f) == Stance::Friend)
                .then(|| {
                    let from = (mid - off * 38.0).clamp(Vec2::splat(8.0), Vec2::splat(side_m - 8.0));
                    horde_band(&cfg, &cat, &map, &mut inf, &mut b, from, &["r_rifle", "r_rifle", "r_rifle", "r_mg"], 2, 1, vec![from, pos]).map(|x| x.0)
                })
                .flatten();
            enc.probe = Some((band, 0, 10.0));
        }
        if node.st.as_deref() == Some("fiorente") && !host && !node.volunteers {
            let ni = run.save.node;
            run.save.camp.nodes[ni].volunteers = true;
            let short = cat.t(&format!("faction.{f}.short"));
            join(&cfg, &run, &mut inf, &map, &mut link, &mut b, &["recruit".into(), "recruit".into()], &format!("Volontari ({short})"), pos, 0, 0);
            b.say(&short, "Le cose vanno bene, grazie a voi: due dei nostri vengono con voi.");
        }
    }
    // F1 (design/fazioni.md 3.6): a patrol of a faction that roams (the army) on the road, in its share of the sectors
    for (f, p) in cat.rovers.clone() {
        // (`RUSTLINE_AUTO_PATROL`: always, for the look at it)
        let p = if std::env::var_os("RUSTLINE_AUTO_PATROL").is_some() { 1.0 } else { p };
        if node.fin || dice.next() >= p {
            continue;
        }
        let side = if dice.next() < 0.5 { 6.0 } else { -6.0 };
        let at = along(start, exit, 0.55 + dice.next() as f32 * 0.15, side, side_m);
        // (the look at it: by the settlement the camera watches, if there is one)
        let at = match enc.npcs.iter().find(|p| p.settle).filter(|_| std::env::var_os("RUSTLINE_AUTO_PATROL").is_some()) {
            Some(p) => p.at + Vec2::new(9.0, -9.0),
            None => at,
        };
        let st = stance(&cat, run.camp(), &f);
        let (squads, _, bands) = militia(&cfg, &cat, &mut inf, &map, &mut b, &f, at, 0, st, None);
        println!("rustline campagna: pattuglia ({}) sulla strada ({:.0} {:.0}), {} squadre, {:?}", cat.t(&format!("faction.{f}.short")), at.x, at.y, squads.len(), st);
        if !squads.is_empty() {
            b.say("Radio", &format!("{} sulla strada.", cat.t(&format!("faction.{f}.sign"))));
        }
        enc.militia.extend(squads.into_iter().map(|s| (s, f.clone())));
        enc.groups.extend(bands.into_iter().map(|bi| (bi, f.clone(), false)));
    }
    enc.dice = Some(dice);
    println!(
        "rustline campagna: gente sulla strada: {}",
        enc.npcs.iter().map(|p| p.scheda.clone().unwrap_or_else(|| format!("insediamento {}", p.fac.clone().unwrap_or_default()))).collect::<Vec<_>>().join(", ")
    );
}

/// The settlement of sector `n` to talk to, at `at` (`placed`: on the place the map built for it, where the deserters
/// stop the tank at their checkpoint, from 12 m): a hostile faction's window stays shut. Where the Horde holds it
/// (`ops::horde_holds`, design/fazioni.md §3.1) none of theirs is left: no checkpoint, and whatever their standing
/// the window opens to say so (`ins_occupato`). `None` with no faction there, or at the last stand.
pub fn settlement(cat: &super::catalog::Catalog, c: &super::region::Camp, n: usize, at: Vec2, placed: bool) -> Option<Npc> {
    let node = c.nodes.get(n).filter(|x| !x.fin)?;
    let f = node.faction.clone()?;
    let horde = super::ops::horde_holds(c, n);
    let hostile = !horde && rep_label(cat, c, &f) == "ostili";
    let r = (f == "disertori" && placed && !horde).then_some(12.0);
    Some(Npc { at, settle: true, done: hostile, hostile, stato: node.st.clone(), kind: "rifle".into(), n: if f == "disertori" { 3 } else { 2 }, r, fac: Some(f), ..Npc::default() })
}

/// Whether its faction's people and armed men stand on the settlement of sector `n`: not where the Horde holds it,
/// its garrison is the Horde's base (`super::base_on`).
pub fn peopled(cat: &super::catalog::Catalog, c: &super::region::Camp, n: usize) -> bool {
    !super::ops::horde_holds(c, n) && c.nodes.get(n).filter(|x| !x.fin).and_then(|x| x.faction.as_ref()).is_some_and(|f| cat.militia.contains_key(f))
}

/// Whether the defence of the settlement of sector `n` (the side job "defend") is over with nothing to be paid for: the
/// Horde took it meanwhile, a siege won on the stage.
pub fn defence_over(c: &super::region::Camp, n: usize) -> bool {
    super::ops::horde_holds(c, n)
}

/// Men join near `at` (`joinSquad`): a squad of their own, each in his kind's role, at level `rank` (or `promote` for
/// the whole squad). With no room for another squad they leave scrap instead: returned.
#[allow(clippy::too_many_arguments)]
pub(super) fn join(cfg: &GameConfig, run: &CampaignRun, inf: &mut Infantry, map: &VoxelMap, link: &mut SquadLink, b: &mut Battle, kinds: &[String], name: &str, at: Vec2, rank: u32, promote: u32) -> i64 {
    let roles: Vec<&str> = cfg.role.iter().map(|r| r.id.as_str()).collect();
    let ours = inf.ours().len();
    if ours >= max_squads(&run.cat, false) {
        let v = 10 * kinds.len() as i64;
        b.say("Radio", &format!("Non abbiamo posto per altre squadre: ci lasciano {v} rottami."));
        return v;
    }
    let want: Vec<(String, String)> = kinds.iter().filter_map(|k| role_for(&run.cat, k, &roles).map(|r| (r, k.clone()))).collect();
    let Some(first) = want.first().map(|w| w.0.clone()) else { return 0 };
    match inf.spawn_band(map, &cfg.infantry, &cfg.role, &cfg.pathing, at, &first, want.len(), cfg.infantry.hp, Side::Player) {
        Ok(s) => {
            let lvl = if promote > 0 { promote } else { rank };
            for (x, (role, kind)) in inf.squads[s].soldiers.iter_mut().zip(&want) {
                if let Some(r) = cfg.role.iter().position(|d| &d.id == role) {
                    x.role = r;
                }
                let cap = morale_cap(&run.cat, train_of(kind, false, None), exp_of(kind, lvl));
                (x.morale, x.morale_max) = (cap, cap);
            }
            link.joined.push((s, name.to_owned(), want.iter().map(|w| w.1.clone()).collect()));
            link.ranks.push((s, lvl));
            b.say("Radio", &format!("{name}: {} con il carro.", if want.len() > 1 { format!("{} uomini", want.len()) } else { "un uomo".into() }));
        }
        Err(e) => eprintln!("rustline campagna: {name} non scendono, {e}"),
    }
    0
}

/// The window of people `p` as it stands now (`factionEvent`, `schedaWindow`, `withLeave`): `None` for a settlement
/// with no scheda that holds. A settlement's rolls are kept (`vetOk`).
fn open_window(run: &CampaignRun, enc: &mut Encounters, i: usize, scrap: i64) -> Option<Window> {
    let mut camp = run.save.camp.clone();
    let mut p = enc.npcs[i].clone();
    let dice = enc.dice.unwrap_or_else(|| Dice::new(3));
    let mut sv = sector_view(run, &mut camp, dice);
    sv.scrap = scrap;
    let s = match &p.scheda {
        Some(id) => run.cat.schede.iter().find(|s| &s.id == id)?,
        None => storylets::settlement_scheda(&run.cat, &mut sv, &mut p)?,
    };
    let mut w = storylets::window(s, &mut sv, &mut p);
    if !w.choices.iter().any(|c| c.leave) {
        w.choices.push(storylets::ChoiceView { i: usize::MAX, label: "Declini e te ne vai".into(), leave: true, can: true });
    }
    enc.dice = Some(sv.dice);
    enc.npcs[i].rolls = p.rolls;
    Some(w)
}

/// Each step: the people seen and talked to (the window opens, the game paused), the settlement open again, the side
/// jobs and the factions' fallen men.
#[allow(clippy::too_many_arguments)]
pub fn step(
    cfg: Res<GameConfig>,
    mut run: ResMut<CampaignRun>,
    mut enc: ResMut<Encounters>,
    play: Res<SectorPlay>,
    mut scrap: ResMut<Scrap>,
    mut vt: ResMut<Time<Virtual>>,
    (map, mission, battle, inf): MapParts,
    mut link: ResMut<SquadLink>,
    (mut tanks, mut sfx): (Query<&mut Tank>, ResMut<super::CampaignSfx>),
) {
    let (Some(map), Some(m), Some(mut b), Some(mut inf)) = (map, mission, battle, inf) else { return };
    if !enc.ready || enc.open.is_some() || m.outcome != Outcome::Playing || run.screen != super::ScreenMode::Shut {
        return;
    }
    let Ok(mut tk) = tanks.single_mut() else { return };
    let cat = run.cat.clone();
    let r0 = cat.r("campaign.npc_radius") as f32;
    // a super specialist of the Rats' earned: who he is, or who is trained (the first window shut)
    if let Some(g) = enc.ask.take().filter(|&g| gifts::at(run.camp(), g) == gifts::At::Waiting) {
        let (win, spots) = gifts::ask_window(&cat, &cfg, run.camp(), &inf, g);
        println!("rustline campagna: {}, {} scelte", win.title, spots.len());
        enc.open = Some(Open { win, gift: Some((g, spots)), ..Open::default() });
        enc.dirty = true;
        tk.speed = 0.0;
        vt.pause();
        return;
    }
    // the automatic look at a settlement: the militia's shots and the fight's state every 10 s, on the console
    if let Some((band, shots, next)) = enc.probe {
        let ours: std::collections::BTreeSet<usize> = enc.militia.iter().map(|m| m.0).collect();
        let shots = shots + b.tracers.iter().filter(|r| r.age < 0.017 && ours.contains(&r.by.0)).count() as u32;
        let next = if b.t >= next {
            let alive = |s: usize| inf.squads.get(s).map_or(0, |q| q.soldiers.iter().filter(|x| x.alive()).count());
            let horde = band.and_then(|bi| b.bands.get(bi)).map(|bd| alive(bd.squad));
            let sides: Vec<String> = enc.militia.iter().map(|m| format!("{:?}", inf.squads[m.0].side)).collect();
            println!("rustline campagna: prova borgo, t {:.0} s: milizia {} vivi ({}), circa {shots} colpi; Orda {horde:?} vivi; carro {:.0}/{:.0}", b.t, enc.militia.iter().map(|m| alive(m.0)).sum::<usize>(), sides.join(","), b.tank_hp, b.tank_max);
            next + 10.0
        } else {
            next
        };
        enc.probe = Some((band, shots, next));
    }
    // a settlement's men whose standing fell to hostile in the sector turn on the tank (design/fazioni.md 4.4)
    for (s, f) in enc.militia.clone() {
        if stance(&cat, run.camp(), &f) == Stance::Hostile
            && inf.squads.get(s).is_some_and(|q| q.side == Side::Player)
            && let Some(bi) = take_stance(&cfg.ai, &mut inf, &mut b, s, Stance::Hostile)
        {
            enc.groups.push((bi, f.clone(), false));
            b.say(&cat.t(&format!("faction.{f}.short")), "Ci avete traditi! Fuori dal borgo!");
        }
    }
    for (s, f) in enc.people.clone() {
        if stance(&cat, run.camp(), &f) == Stance::Hostile && inf.squads.get(s).is_some_and(|q| q.side == Side::Player) {
            civil_stance(&mut inf, s, Stance::Hostile);
        }
    }
    // a settlement to talk to again, while something is left to do there (iteration 156)
    for i in 0..enc.npcs.len() {
        let p = &enc.npcs[i];
        if (p.settle || p.shop) && p.done && !p.hostile && !p.spent && p.at.distance(tk.pos) > p.r.unwrap_or(r0) + 8.0 {
            let left = open_window(&run, &mut enc, i, i64::from(scrap.0)).is_some_and(|w| w.choices.iter().any(|c| !c.leave && c.i != usize::MAX));
            if left {
                enc.npcs[i].done = false;
            } else {
                enc.npcs[i].spent = true;
            }
        }
    }
    // people on the way: spotted from afar, talked to up close
    for i in 0..enc.npcs.len() {
        if enc.npcs[i].done {
            continue;
        }
        let d = enc.npcs[i].at.distance(tk.pos);
        if !enc.npcs[i].seen && d < 46.0 {
            let line = match &enc.npcs[i].fac {
                Some(_) if enc.npcs[i].settle && super::ops::horde_holds(run.camp(), run.save.node) => "Bandiere dell'Orda sull'insediamento: è occupato.".into(),
                Some(f) => format!("{} in vista. Avvicinati col carro per parlarci.", cat.t(&format!("faction.{f}.sign"))),
                None => "Gente in vista, sembrano neutrali. Avvicinati col carro per parlarci.".into(),
            };
            b.say("Radio", &line);
            enc.npcs[i].seen = true;
        }
        if d < enc.npcs[i].r.unwrap_or(r0) {
            enc.npcs[i].done = true;
            tk.speed = 0.0;
            if let Some(win) = open_window(&run, &mut enc, i, i64::from(scrap.0)) {
                println!("rustline campagna: si parla con {}", win.title);
                enc.open = Some(Open { npc: i, win, ..Open::default() });
                enc.dirty = true;
                vt.pause();
                return;
            }
        }
    }
    // the side jobs
    // the kills of a job never count the clock's waves (design/ia-generale.md §4.3)
    let (kills, now) = (b.kills_counted(&inf), b.t);
    let mut pay = Vec::new();
    for j in 0..enc.jobs.len() {
        let job = enc.jobs[j].clone();
        if job.done {
            continue;
        }
        if job.kind == "defend" && defence_over(run.camp(), run.save.node) {
            enc.jobs[j].done = true;
            b.say("Radio", "Il borgo che dovevamo difendere è caduto: niente paga.");
            println!("rustline campagna: incarico finito senza paga, il borgo è caduto ({})", job.text);
            continue;
        }
        let done = match job.kind.as_str() {
            "camp" => job.camp.as_ref().is_some_and(|n| play.camps.iter().any(|c| &c.name == n && c.how.is_some())),
            "kills" => kills.saturating_sub(job.k0) >= job.n,
            "deliver" => tk.pos.distance(m.exit) <= m.exit_r.max(8.0),
            "defend" => {
                if job.band.is_none() && now >= job.at {
                    // the raid (`raidOn`): from 40 m off, for the place
                    let site = job.site.unwrap_or(tk.pos);
                    let col = run.save.camp.nodes[run.save.node].col;
                    let men = (4.0 + f32::from(col) * 0.8).round() as usize;
                    let tier = (1 + (col >> 1)).min(3);
                    let dice = enc.dice.get_or_insert_with(|| Dice::new(7));
                    let a = dice.next() as f32 * std::f32::consts::TAU;
                    let from = (site + Vec2::new(a.sin(), a.cos()) * 40.0).clamp(Vec2::splat(8.0), Vec2::splat(map.side_m() - 8.0));
                    let q = foe_quality(&cat, tier, &run.doc, col, dice.next());
                    let kinds = squad_kinds(q, &run.doc, men, &mut || dice.next() as f32);
                    enc.jobs[j].band = horde_band(&cfg, &cat, &map, &mut inf, &mut b, from, &kinds, q, tier, vec![from, site]).map(|x| x.0);
                    b.say(&job.giver, "Arrivano! I predoni sono qui!");
                }
                enc.jobs[j].band.is_some_and(|bi| b.bands.get(bi).and_then(|band| inf.squads.get(band.squad)).is_some_and(|q| q.soldiers.iter().all(|x| !x.alive())))
            }
            _ => false,
        };
        if done {
            enc.jobs[j].done = true;
            pay.push(job);
        }
    }
    for job in pay {
        // a job done pays: the coin (js factions.js:203, :208)
        sfx.0.push(crate::presentation::sound::SfxKind::Coin);
        scrap.0 += job.scrap as i32;
        let mut lines = Vec::new();
        match job.kind.as_str() {
            "deliver" => {
                b.say(&job.giver, &format!("La cassa e' arrivata. Eccovi {} rottami.", job.scrap));
                if let Some(f) = &job.fac {
                    add_rep(&cat, &mut run.save.camp, f, 20, true, &mut lines);
                }
            }
            "defend" => {
                let n = run.save.node;
                let hf = run.save.camp.nodes[n].faction.clone().unwrap_or_else(|| "coloni".into());
                let site = job.site.unwrap_or(tk.pos);
                let short = cat.t(&format!("faction.{hf}.short"));
                scrap.0 += join(&cfg, &run, &mut inf, &map, &mut link, &mut b, &["recruit".into(), "recruit".into()], &format!("Milizia ({short})"), site, 0, 0) as i32;
                b.tank_hp = (b.tank_hp + b.tank_max * 0.3).min(b.tank_max);
                b.say(&job.giver, &format!("Siamo salvi! {} rottami, riparazioni e due dei nostri con voi.", job.scrap));
                add_rep(&cat, &mut run.save.camp, &hf, 25, true, &mut lines);
                let why = format!("Hai difeso {} {}: ora e' fiorente.", place_name(&run.save.camp.nodes[n]), fac_of(&cat, &hf));
                set_settle(&mut run.save.camp, n, "fiorente", Some(why));
                add_str(&mut run.save.camp, &cat, &hf, 1, "difesi dal carro");
                add_deed(&mut run.save.camp, "difesi", 1);
            }
            _ => {
                let more = if job.recruits.is_empty() { ".".to_owned() } else { format!(" e {} volontari.", job.recruits.len()) };
                b.say(&job.giver, &format!("Lavoro fatto. Eccovi {} rottami{more}", job.scrap));
                if !job.recruits.is_empty() {
                    let at = tk.pos - Vec2::splat(4.0);
                    scrap.0 += join(&cfg, &run, &mut inf, &map, &mut link, &mut b, &job.recruits, "Volontari", at, 0, 0) as i32;
                }
            }
        }
        for (w, l) in lines {
            b.say(&w, &l);
        }
        println!("rustline campagna: incarico compiuto, {} (+{} rottami)", job.text, job.scrap);
    }
    // a faction's men wiped out: it is weaker (`facGroups`, iteration 159)
    let mut fell = Vec::new();
    for g in &mut enc.groups {
        if !g.2 && b.bands.get(g.0).and_then(|band| inf.squads.get(band.squad)).is_some_and(|q| q.soldiers.iter().all(|x| !x.alive())) {
            g.2 = true;
            fell.push(g.1.clone());
        }
    }
    for f in fell {
        add_str(&mut run.save.camp, &cat, &f, -1, "i loro uomini caduti");
        b.say("Radio", &format!("Gli uomini dei {} sono a terra: la loro forza cala.", cat.t(&format!("faction.{f}.short"))));
    }
}

/// What a choice reaches on the map.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ChooseCtx<'w, 's> {
    cfg: Res<'w, GameConfig>,
    run: ResMut<'w, CampaignRun>,
    scrap: ResMut<'w, Scrap>,
    play: Res<'w, SectorPlay>,
    link: ResMut<'w, SquadLink>,
    map: Option<Res<'w, VoxelMap>>,
    battle: Option<ResMut<'w, Battle>>,
    inf: Option<ResMut<'w, Infantry>>,
    lo: Option<ResMut<'w, Loadout>>,
    lcat: Option<Res<'w, LCatalog>>,
    guns: Query<'w, 's, &'static mut Gun>,
    tanks: Query<'w, 's, &'static Tank>,
    sfx: ResMut<'w, super::CampaignSfx>,
    bl: Option<ResMut<'w, crate::systems::garrison::Buildings>>,
}

/// The window's input (`chooseEvent`): 1-9 or a click picks a choice; after the outcome Enter or a click goes on.
pub fn window_input(keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, windows: Query<&Win, With<PrimaryWindow>>, mut enc: ResMut<Encounters>, mut vt: ResMut<Time<Virtual>>, mut ctx: ChooseCtx) {
    let Some(open) = enc.open.clone() else { return };
    // the window holds the game paused (Space, the interface's tactical pause, would let it go on under it)
    if !vt.is_paused() {
        vt.pause();
    }
    let click = if mouse.just_pressed(MouseButton::Left) { windows.single().ok().and_then(Win::cursor_position) } else { None };
    let hit = click.and_then(|m| enc.hits.iter().find(|(r, _)| r.contains(m)).map(|h| h.1));
    if open.res.is_some() {
        if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) || hit == Some(usize::MAX) {
            close(&mut enc, &mut vt);
        }
        return;
    }
    let digits = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9];
    if let Some(k) = digits.iter().position(|k| keys.just_pressed(*k)).or(hit) {
        pick(&mut enc, &mut ctx, k);
    }
}

/// The window shut, the game going on.
pub fn close(enc: &mut Encounters, vt: &mut Time<Virtual>) {
    enc.open = None;
    enc.dirty = true;
    vt.unpause();
}

/// Choice `k` of the window (as shown) made, when it can be: its outcome in the window.
pub fn pick(enc: &mut Encounters, ctx: &mut ChooseCtx, k: usize) {
    let Some(open) = enc.open.clone() else { return };
    let Some(c) = open.win.choices.get(k).filter(|c| c.can) else { return };
    if let Some((g, spots)) = &open.gift {
        let res = spots.get(c.i).and_then(|&s| give(ctx, *g, s));
        if let Some(o) = enc.open.as_mut() {
            match res {
                Some(res) => {
                    println!("rustline campagna: {}: {res}", o.win.title);
                    o.res = Some(res);
                }
                None => o.win.choices[k].can = false,
            }
        }
        enc.dirty = true;
        return;
    }
    match choose(enc, ctx, open.npc, c.i) {
        Some(res) => {
            if let Some(o) = enc.open.as_mut() {
                o.res = Some(res);
            }
        }
        // the scrap went down since the window opened: the choice no longer paid for, shown as such, the window open
        None => {
            if let Some(ch) = enc.open.as_mut().and_then(|o| o.win.choices.get_mut(k)) {
                ch.can = false;
            }
            if let Some(b) = ctx.battle.as_deref_mut() {
                b.say("Radio", "Non bastano i rottami per questa scelta.");
            }
        }
    }
    enc.dirty = true;
}

/// The Rats' super specialist `g` given at `spot`, a new man coming down beside the tank ([`gifts::choose`]).
fn give(c: &mut ChooseCtx, g: Gift, spot: Spot) -> Option<String> {
    let (Some(map), Some(inf)) = (c.map.as_deref(), c.inf.as_deref_mut()) else { return None };
    let by = c.tanks.single().ok()?.pos - Vec2::splat(4.0);
    let cat = c.run.cat.clone();
    c.sfx.0.push(crate::presentation::sound::SfxKind::Radio);
    let mut f = gifts::Field { cfg: &c.cfg, map, inf, bl: c.bl.as_deref_mut(), link: &mut c.link };
    gifts::choose(&cat, &mut c.run.save.camp, &mut f, g, spot, by)
}

/// Choice `i` of the people `npc` made (`sAct`): the schede's view of the sector filled from the map, the choice's
/// rules, what changed written back, the orders carried out. Returns the outcome's text; `None`, and nothing changed,
/// when its price is more than the scrap held now.
pub fn choose(enc: &mut Encounters, c: &mut ChooseCtx, npc: usize, i: usize) -> Option<String> {
    if i == usize::MAX {
        return Some("Un cenno di saluto, e riparti.".into());
    }
    // an event chosen: the radio (js campaign.js:411 chooseEvent)
    c.sfx.0.push(crate::presentation::sound::SfxKind::Radio);
    let (Some(map), Some(b), Some(inf)) = (c.map.as_deref(), c.battle.as_deref_mut(), c.inf.as_deref_mut()) else { return Some(String::new()) };
    let Ok(tank) = c.tanks.single() else { return Some(String::new()) };
    let tank_pos = tank.pos;
    let run = &mut *c.run;
    let cat = run.cat.clone();
    let mut p = enc.npcs[npc].clone();
    let s = match &p.scheda {
        Some(id) => cat.schede.iter().find(|s| &s.id == id).cloned(),
        None => {
            let mut camp = run.save.camp.clone();
            let mut sv = sector_view(run, &mut camp, Dice::new(1));
            storylets::settlement_scheda(&cat, &mut sv, &mut p.clone()).cloned()
        }
    };
    let Some(s) = s else { return Some(String::new()) };
    // the sector as the schede see it
    let mut camp = run.save.camp.clone();
    let mut gun = c.guns.iter_mut().next();
    let (res, scrap, hp, ammo, out, radio, dice) = {
        let mut sv = sector_view(run, &mut camp, enc.dice.unwrap_or_else(|| Dice::new(9)));
        sv.scrap = i64::from(c.scrap.0);
        (sv.hp, sv.max_hp) = (f64::from(b.tank_hp), f64::from(b.tank_max));
        if let Some(g) = &gun {
            sv.ammo = c.cfg.shell.iter().map(|d| d.id.clone()).zip(g.ammo.iter().copied()).collect();
        }
        sv.ammo_max = c.cfg.gun.ammo;
        if let (Some(lo), Some(lc)) = (c.lo.as_deref(), c.lcat.as_deref()) {
            sv.weapons = lo.weapons_owned.clone();
            sv.systems = lc.systems.iter().filter(|d| !lo.owned.contains(&d.id)).map(|d| (d.id.clone(), d.active, d.name.clone())).collect();
            sv.slot_free = (lo.systems.len() as u32) < lc.slots;
            sv.std = STD_IDS.iter().map(|id| ((*id).to_owned(), lo.lvl(id), lc.std_def(id).map_or_else(|| (*id).to_owned(), |d| d.name.clone()))).collect();
            sv.std_max = lc.max_level;
        }
        sv.men = inf
            .squads
            .iter()
            .filter(|q| q.side == Side::Player && !q.ward)
            .flat_map(|q| q.soldiers.iter().filter(|x| x.alive()).map(|x| (c.cfg.role.get(x.role).map(|r| r.id.clone()).unwrap_or_default(), String::new())))
            .collect();
        sv.camp_near = c.play.camps.iter().filter(|k| k.how.is_none()).min_by(|a, z| a.at.distance(tank_pos).total_cmp(&z.at.distance(tank_pos))).map(|k| (k.name.clone(), k.at));
        (sv.kills, sv.t) = (b.kills_counted(&inf), b.t);
        // the price against the scrap held now, not when the window opened (nothing written back)
        if !storylets::affordable(&s, i, &sv, &p) {
            println!("rustline campagna: scheda {}, scelta {}: non bastano i rottami ({})", s.id, i + 1, sv.scrap);
            return None;
        }
        let res = storylets::act(&s, i, &mut sv, &mut p);
        (res, sv.scrap, sv.hp, sv.ammo, sv.out, sv.radio, sv.dice)
    };
    // what changed, written back
    run.save.camp = camp;
    enc.dice = Some(dice);
    c.scrap.0 = scrap as i32;
    b.tank_hp = hp as f32;
    if let Some(g) = gun.as_mut() {
        for (k, (_, n)) in ammo.iter().enumerate() {
            if let Some(a) = g.ammo.get_mut(k) {
                *a = *n;
            }
        }
    }
    enc.npcs[npc] = p;
    for (w, l) in radio {
        b.say(&w, &l);
    }
    let col = run.save.camp.nodes[run.save.node].col;
    for o in out {
        match o {
            Order::Join { kinds, name, d, own: _, rank, promote } => {
                let at = tank_pos - Vec2::splat(d);
                c.scrap.0 += join(&c.cfg, run, inf, map, &mut c.link, b, &kinds, &name, at, rank, promote) as i32;
            }
            Order::Attack { fac, men, at } => {
                let mut dice = enc.dice.unwrap_or_else(|| Dice::new(4));
                if let Some((bi, _, _)) = faction_attack(&c.cfg, run, inf, map, b, &fac, at, men, tank_pos, &mut dice) {
                    enc.groups.push((bi, fac.clone(), false));
                }
                enc.dice = Some(dice);
                for q in enc.npcs.iter_mut().filter(|q| q.fac.as_deref() == Some(fac.as_str())) {
                    (q.done, q.hostile) = (true, true);
                }
            }
            Order::Ambush(n) => {
                let tier = (1 + (col >> 1)).min(3);
                let mut dice = enc.dice.unwrap_or_else(|| Dice::new(5));
                let q = foe_quality(&cat, tier, &run.doc, col, dice.next());
                let kinds = squad_kinds(q, &run.doc, n, &mut || dice.next() as f32);
                enc.dice = Some(dice);
                let from = (tank_pos + Vec2::new(14.0, 10.0)).clamp(Vec2::splat(8.0), Vec2::splat(map.side_m() - 8.0));
                horde_band(&c.cfg, &cat, map, inf, b, from, &kinds, q, tier, vec![from, tank_pos]);
            }
            Order::CampsKnown => enc.camps_known = true,
            Order::Job(j) => {
                println!("rustline campagna: incarico, {}", j.text);
                enc.jobs.push(j);
            }
            Order::Ammo(k, n) => println!("rustline campagna: +{n} colpi {k}"),
            Order::System(id) => {
                if let (Some(lo), Some(lc)) = (c.lo.as_deref_mut(), c.lcat.as_deref()) {
                    lo.owned.push(id.clone());
                    if (lo.systems.len() as u32) < lc.slots {
                        let _ = lo.mount(lc, &id);
                    }
                }
            }
            Order::Module(id) => {
                if let (Some(lo), Some(k)) = (c.lo.as_deref_mut(), STD_IDS.iter().position(|s| *s == id)) {
                    lo.lv[k] += 1;
                }
            }
            Order::Weapon(w) => {
                if let Some(lo) = c.lo.as_deref_mut() {
                    lo.weapons_owned.push(w);
                }
            }
            Order::Barrier => {
                enc.barrier_up = true;
                println!("rustline campagna: la sbarra dei Disertori si alza");
            }
            Order::Reveal(r, at) => {
                enc.reveals.push(at);
                println!("rustline campagna: gli esploratori rivelano {r} m attorno (la nebbia della minimappa e' dell'interfaccia) e un obiettivo");
            }
            Order::Objective(k) => enc.acts.push(k),
            Order::Flag(k, v) => println!("rustline campagna: {k} = {v} (i relitti da spogliare non sono ancora nel porting)"),
        }
    }
    println!("rustline campagna: scheda {}, scelta {}: {res}", s.id, i + 1);
    Some(res)
}

/// The window over the sector (`drawEvent`), drawn again when it changed.
pub fn draw_window(mut commands: Commands, mut enc: ResMut<Encounters>, roots: Query<Entity, With<EventScreen>>, windows: Query<&Win, With<PrimaryWindow>>) {
    if !enc.dirty {
        return;
    }
    let Ok(win) = windows.single() else { return };
    enc.dirty = false;
    for e in &roots {
        commands.entity(e).despawn();
    }
    enc.hits.clear();
    let Some(open) = enc.open.clone() else { return };
    let (w, h) = (win.width(), win.height());
    // (more choices than the digits reach: two columns, in a wider window)
    let cols = if open.win.choices.len() > 9 { 2 } else { 1 };
    let pw = if cols > 1 { 900.0_f32 } else { 640.0 };
    let est = |s: &str| (plain(s).len() as f32 / (64.0 * (pw - 48.0) / 592.0)).ceil().max(1.0);
    let tl = est(&open.win.text);
    let rl = open.res.as_deref().map_or(0.0, est);
    let ph = 110.0 + tl * 22.0 + if open.res.is_some() { rl * 22.0 + 70.0 } else { open.win.choices.len().div_ceil(cols) as f32 * 46.0 };
    let (x0, y0) = ((w - pw) * 0.5, ((h - ph) * 0.5).max(10.0));
    let mut hits = Vec::new();
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            BackgroundColor(Color::srgba(0.055, 0.04, 0.03, 0.55)),
            GlobalZIndex(90),
            EventScreen,
        ))
        .with_children(|p| {
            super::screen::panel(p, x0, y0, pw, ph);
            super::screen::text(p, x0 + 24.0, y0 + 16.0, &open.win.title, 24.0, hex(HEAD, 1.0));
            super::screen::text_w(p, x0 + 24.0, y0 + 56.0, pw - 48.0, &open.win.text, 16.0, hex(TEXT, 1.0));
            let mut y = y0 + 70.0 + tl * 22.0;
            match &open.res {
                None => {
                    let cw = (pw - 48.0 + 8.0) / cols as f32;
                    for (k, c) in open.win.choices.iter().enumerate() {
                        let label = if k < 9 { format!("{}.  {}", k + 1, c.label) } else { c.label.clone() };
                        choice(p, &mut hits, x0 + 24.0 + (k % cols) as f32 * cw, y, cw - 8.0, &label, k, c.can);
                        if (k + 1) % cols == 0 {
                            y += 46.0;
                        }
                    }
                }
                Some(r) => {
                    super::screen::text_w(p, x0 + 24.0, y + 4.0, pw - 48.0, r, 16.0, hex(GOLD, 1.0));
                    choice(p, &mut hits, w * 0.5 - 100.0, y0 + ph - 52.0, 200.0, "Continua (Invio)", usize::MAX, true);
                }
            }
        });
    enc.hits = hits;
}

/// A choice's button.
#[allow(clippy::too_many_arguments)]
fn choice(p: &mut ChildSpawnerCommands, hits: &mut Vec<(Rect, usize)>, x: f32, y: f32, w: f32, label: &str, k: usize, ok: bool) {
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(x),
            top: Val::Px(y),
            width: Val::Px(w),
            height: Val::Px(38.0),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(5.0)),
            align_items: AlignItems::Center,
            padding: UiRect::left(Val::Px(16.0)),
            ..default()
        },
        BackgroundColor(if ok { hex("#4a3020", 1.0) } else { Color::srgba(0.2, 0.17, 0.14, 0.8) }),
        BorderColor::all(if ok { hex("#c08040", 1.0) } else { hex("#4a3a2a", 1.0) }),
    ))
    .with_children(|q| {
        q.spawn((Text::new(plain(label)), TextFont { font_size: bevy::text::FontSize::Px(15.0), ..default() }, TextColor(hex(if ok { TEXT } else { DIM }, 1.0))));
    });
    if ok {
        hits.push((Rect::new(x, y, x + w, y + 38.0), k));
    }
}

/// The people and the jobs' places on the minimap, as the JS had them there and not on the ground (js/campaign.js
/// `minimapMarks`): a green dot where people were seen, a gold ring on a job's place, the camps in red once known.
pub fn draw(enc: Res<Encounters>, play: Res<SectorPlay>, marks: Option<ResMut<crate::presentation::minimap::MiniMarks>>) {
    use crate::presentation::minimap::MiniMark;
    let Some(mut marks) = marks else { return };
    for p in enc.npcs.iter().filter(|p| p.seen && !p.done) {
        marks.next.push(MiniMark::Dot { at: p.at, r: 2.6, col: hex("#b9f59a", 1.0) });
    }
    for s in enc.jobs.iter().filter(|j| !j.done).filter_map(|j| j.site) {
        marks.next.push(MiniMark::Ring { at: s, r: 9.0, col: hex(GOLD, 1.0) });
    }
    if let Some(at) = enc.leader_at {
        marks.next.push(MiniMark::Far { at, r: 14.0, col: hex("#ff5a40", 1.0) });
    }
    if enc.camps_known {
        for c in play.camps.iter().filter(|c| c.how.is_none()) {
            marks.next.push(MiniMark::Ring { at: c.at, r: 11.0, col: hex("#ff5a40", 1.0) });
        }
    }
}

/// The side jobs still open, for the sector's line ("Incarico: ...").
pub fn job_lines(enc: &Encounters, kills: u32) -> Vec<String> {
    enc.jobs
        .iter()
        .filter(|j| !j.done)
        .map(|j| format!("Incarico: {}{}", j.text, if j.kind == "kills" { format!(" ({}/{})", kills.saturating_sub(j.k0).min(j.n), j.n) } else { String::new() }))
        .collect()
}

/// The automatic run (`--campaign`, the sector resumed): the window of the first people on the road opened where they
/// stand (a screenshot, `porting-campagna-d2-scheda.png`), its first choice that can be made, the outcome said on the
/// console, the window shut.
pub fn auto_scheda(mut commands: Commands, real: Res<Time<Real>>, mut enc: ResMut<Encounters>, mut vt: ResMut<Time<Virtual>>, mut ctx: ChooseCtx, mut st: Local<(u8, f32)>) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = ctx.run.auto.clone() else { return };
    // the look at a settlement's window (`RUSTLINE_AUTO_FAC` with `RUSTLINE_AUTO_TALK`, design/fazioni.md F3's photos):
    // the settlement's window opened 2 s after the sector is ready (the automatic run's Horde clock is 8 s), its
    // choices on the console, a screenshot (`fazione-finestra.png`), the window shut; some of a choice's words (four letters at least) in
    // `RUSTLINE_AUTO_TALK` make that choice first, its outcome taken too (`fazione-esito.png`). A settlement that falls
    // to the Horde during the stage (`RUSTLINE_SIEGE_FALL`) has its window opened once more (`fazione-caduto.png`)
    if std::env::var_os("RUSTLINE_AUTO_FAC").is_some() && std::env::var_os("RUSTLINE_AUTO_TALK").is_some() {
        if ctx.run.screen != super::ScreenMode::Shut || !enc.ready {
            return;
        }
        let now = real.elapsed_secs();
        match st.0 {
            0 => (st.0, st.1) = (5, now),
            5 if now - st.1 > 2.0 => {
                st.0 = 9;
                let Some(i) = enc.npcs.iter().rposition(|p| p.settle) else { return };
                let scrap = i64::from(ctx.scrap.0);
                if let Some(win) = open_window(&ctx.run, &mut enc, i, scrap) {
                    let list: Vec<String> = win.choices.iter().map(|c| format!("{}{}", if c.can { "" } else { "(no) " }, c.label)).collect();
                    println!("rustline campagna: prova, la finestra di {}: {}", win.title, list.join(" | "));
                    enc.open = Some(Open { npc: i, win, ..Open::default() });
                    enc.dirty = true;
                    vt.pause();
                    (st.0, st.1) = (6, now);
                }
            }
            6 if now - st.1 > 1.0 => {
                let _ = std::fs::create_dir_all(&dir);
                let path = dir.join("fazione-finestra.png");
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
                println!("rustline campagna: screenshot {}", path.display());
                (st.0, st.1) = (7, now);
            }
            7 if now - st.1 > 1.0 => {
                let words = std::env::var("RUSTLINE_AUTO_TALK").unwrap_or_default();
                if let Some(k) = enc.open.as_ref().and_then(|o| o.win.choices.iter().position(|c| words.len() > 3 && c.can && c.label.contains(&words))) {
                    pick(&mut enc, &mut ctx, k);
                    println!("rustline campagna: prova, esito: {}", enc.open.as_ref().and_then(|o| o.res.clone()).unwrap_or_default());
                }
                (st.0, st.1) = (8, now);
            }
            8 if now - st.1 > 1.0 => {
                if enc.open.as_ref().is_some_and(|o| o.res.is_some()) {
                    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join("fazione-esito.png")));
                }
                (st.0, st.1) = (10, now);
            }
            10 if now - st.1 > 1.0 => {
                close(&mut enc, &mut vt);
                st.0 = 9;
            }
            // the window for a super specialist of the Rats' (super::gifts): looked at (`fazione-dono.png`), the first
            // choice with some of `RUSTLINE_AUTO_GIFT`'s words, or the first, made
            9 if enc.open.as_ref().is_some_and(|o| o.gift.is_some()) => (st.0, st.1) = (20, now),
            20 if now - st.1 > 1.0 => {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join("fazione-dono.png")));
                (st.0, st.1) = (21, now);
            }
            21 if now - st.1 > 1.0 => {
                let words = std::env::var("RUSTLINE_AUTO_GIFT").unwrap_or_default();
                let k = enc.open.as_ref().and_then(|o| o.win.choices.iter().position(|c| c.can && c.label.contains(&words))).unwrap_or(0);
                pick(&mut enc, &mut ctx, k);
                (st.0, st.1) = (22, now);
            }
            22 if now - st.1 > 0.5 => {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join("fazione-dono-esito.png")));
                (st.0, st.1) = (10, now);
            }
            // free as the stage began, the Horde's now: a moment for the side jobs to see it, then its window
            9 if enc.npcs.iter().any(|p| p.settle && p.stato.as_deref() != Some("occupato")) && super::ops::horde_holds(ctx.run.camp(), ctx.run.save.node) => (st.0, st.1) = (11, now),
            11 if now - st.1 > 0.2 => {
                st.0 = 13;
                let Some(i) = enc.npcs.iter().rposition(|p| p.settle) else { return };
                let scrap = i64::from(ctx.scrap.0);
                if let Some(win) = open_window(&ctx.run, &mut enc, i, scrap) {
                    let jobs: Vec<String> = enc.jobs.iter().map(|j| format!("{} ({})", j.text, if j.done { "chiuso" } else { "aperto" })).collect();
                    println!("rustline campagna: prova, borgo caduto, la finestra di {}: {}; incarichi: {}; rottami {scrap}", win.title, win.choices.iter().map(|c| c.label.clone()).collect::<Vec<_>>().join(" | "), jobs.join(", "));
                    enc.open = Some(Open { npc: i, win, ..Open::default() });
                    enc.dirty = true;
                    vt.pause();
                    (st.0, st.1) = (12, now);
                }
            }
            12 if now - st.1 > 0.4 => {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join("fazione-caduto.png")));
                st.0 = 13;
            }
            _ => {}
        }
        return;
    }
    // the look at an ambush (sector.rs auto_ambush) wants the time running
    if ctx.run.screen != super::ScreenMode::Shut || !enc.ready || std::env::var_os("RUSTLINE_AUTO_AMBUSH").is_some() || std::env::var_os("RUSTLINE_AUTO_GARRISON").is_some() || std::env::var_os("RUSTLINE_AUTO_SCENERY").is_some() || std::env::var_os("RUSTLINE_AUTO_TABLE").is_some() || std::env::var_os("RUSTLINE_AUTO_KEYS").is_some() || std::env::var_os("RUSTLINE_AUTO_MARKS").is_some() || std::env::var_os("RUSTLINE_AUTO_SECTOR").is_some() || std::env::var_os("RUSTLINE_AUTO_SPECIALS").is_some() || std::env::var_os("RUSTLINE_AUTO_VEHICLES").is_some() || std::env::var_os("RUSTLINE_AUTO_FAC").is_some() {
        return;
    }
    let now = real.elapsed_secs();
    match st.0 {
        0 if now > 4.0 => {
            st.0 = 9;
            let Some(i) = enc.npcs.iter().position(|p| !p.done && p.scheda.is_some()).or_else(|| enc.npcs.iter().position(|p| !p.done)) else { return };
            let scrap = i64::from(ctx.scrap.0);
            if let Some(win) = open_window(&ctx.run, &mut enc, i, scrap) {
                println!("rustline campagna: prova, la finestra di {} ({} scelte)", win.title, win.choices.len());
                enc.npcs[i].done = true;
                enc.open = Some(Open { npc: i, win, ..Open::default() });
                enc.dirty = true;
                vt.pause();
                (st.0, st.1) = (1, now);
            }
        }
        1 if now - st.1 > 1.0 => {
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join("porting-campagna-d2-scheda.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
            println!("rustline campagna: screenshot {}", path.display());
            (st.0, st.1) = (2, now);
        }
        2 if now - st.1 > 1.0 => {
            let k = enc.open.as_ref().and_then(|o| o.win.choices.iter().position(|c| c.can && !c.leave));
            if let Some(k) = k {
                pick(&mut enc, &mut ctx, k);
                println!("rustline campagna: prova, esito: {}", enc.open.as_ref().and_then(|o| o.res.clone()).unwrap_or_default());
            }
            (st.0, st.1) = (3, now);
        }
        3 if now - st.1 > 1.0 => {
            close(&mut enc, &mut vt);
            st.0 = 9;
        }
        _ => {}
    }
}
