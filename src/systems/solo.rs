//! A sniper on his own (js jobs.js `setJob`:38 and squads.js `moveUnits`:966-992 @35266ce): a man who takes the
//! sniper's Job in a squad of more than `sniper_team` men leaves it for a new squad of his own at the end of the list,
//! "a free hunter" the radio says, whom a scout may later join.
//!
//! The HUD's Job choice asks for it ([`GoSolo`]); [`send_solo`] moves him out: out of the building he holds, out of
//! his squad's list (the men after him one place lower, in the buildings' rolls too), into a squad of one, which holds
//! where he stands. In a campaign the sector's carry is kept right ([`crate::campaign::squads::SquadLink::left`]): the
//! man he was is no longer carried in his old squad, and his new squad goes out at the sector's end as a squad that
//! came with no carry, his Job, level and experience as the field left them.

use bevy::prelude::*;

use super::{
    combat::Battle,
    garrison::{self, Buildings},
    infantry::{Aboard, Infantry, Side, Squad},
};
use crate::{
    config::GameConfig,
    presentation::sound::{Sfx, SfxKind},
};

/// The men to send off on their own: squad and man (the HUD's Job choice fills it).
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct GoSolo(pub Vec<(usize, usize)>);

/// Man `j` of squad `s` out of it into a new squad of his own at the end of the list (js `moveUnits([m], null)`):
/// he comes out of the building he holds, the buildings' rolls are moved one place down for the men after him, and
/// his new squad, "Squadra N", holds where he stands. `None` when he is no man of ours on his feet (one aboard stays,
/// as in the JS).
pub fn go_solo(inf: &mut Infantry, bl: Option<&mut Buildings>, cfg: &GameConfig, (s, j): (usize, usize)) -> Option<usize> {
    let q = inf.squads.get(s)?;
    let m = q.soldiers.get(j)?;
    if q.side != Side::Player || q.ward || !m.alive() || m.aboard != Aboard::Foot || q.soldiers.len() < 2 {
        return None;
    }
    match bl {
        Some(bl) => {
            if m.held.is_some() {
                garrison::exit(inf, bl, &cfg.pathing, &cfg.infantry, (s, j), 0);
            }
            bl.shift_out(s, j);
        }
        None => inf.squads[s].soldiers[j].held = None,
    }
    let mut m = inf.squads[s].soldiers.remove(j);
    m.drop_way();
    m.to_bld = None;
    // its men's places moved: what it remembered of them goes (crate::systems::tactics)
    inf.squads[s].orders_n = inf.squads[s].orders_n.wrapping_add(1);
    inf.number_squads();
    let n = inf.free_number();
    let mut q = Squad::new(Side::Player, vec![m]);
    (q.name, q.num) = (format!("Squadra {n}"), n);
    inf.squads.push(q);
    Some(inf.squads.len() - 1)
}

/// The limits of a regroup (js squads.js `moveUnits`): the most squads, the most men a squad, the squads' make-up.
pub struct Regroup<'a> {
    /// The most squads of ours (js `maxSquads`).
    pub max_squads: usize,
    /// The most men a squad (js `squad_max_size`).
    pub max_size: usize,
    /// The trades' rules for the make-up (js `compoBlock`).
    pub trade: &'a super::jobs::TradeRules,
}

/// Men `men` (squad, man) of ours into squad `to`, or into a new squad at the end of the list (js `moveUnits`, Alt+1-9,
/// a soldier dragged onto a card or onto "+ nuova squadra"): the men aboard or not of ours stay; each comes out of the
/// building he holds, out of his squad's list (the buildings' rolls and the campaign's carry, `left`, kept right); the
/// squad he joins holds where it is and is named again unless the player named it. A squad left with nobody keeps its
/// place in the list, empty (the indices the other systems hold stay right), and shows no card. The squad they are in
/// now, or why not. `name` names a squad from its men's roles (`None`: "Squadra N" stays).
pub fn move_men(inf: &mut Infantry, mut bl: Option<&mut Buildings>, cfg: &GameConfig, men: &[(usize, usize)], to: Option<usize>, lim: &Regroup, name: impl Fn(&[String]) -> Option<String>) -> Result<usize, String> {
    let kind = |inf: &Infantry, (s, j): (usize, usize)| inf.squads[s].soldiers.get(j).and_then(|m| cfg.role.get(m.role)).map_or(String::new(), |r| r.id.clone());
    let mut us: Vec<(usize, usize)> = men
        .iter()
        .copied()
        .filter(|&(s, j)| Some(s) != to && inf.squads.get(s).is_some_and(|q| q.side == Side::Player && !q.ward && q.soldiers.get(j).is_some_and(|m| m.alive() && m.aboard == Aboard::Foot)))
        .collect();
    us.sort_unstable();
    us.dedup();
    if us.is_empty() {
        return Err("Scegli prima i soldati: click, riquadro o 1-9.".into());
    }
    let ours = inf.ours().len();
    if let Some(t) = to {
        if inf.squads.get(t).is_none_or(|q| q.side != Side::Player || q.ward) {
            return Err("Quella non è una nostra squadra.".into());
        }
    } else if ours >= lim.max_squads {
        return Err(format!("Massimo {} squadre.", lim.max_squads));
    }
    let have = to.map_or(0, |t| inf.squads[t].soldiers.iter().filter(|m| m.alive()).count());
    if have + us.len() > lim.max_size {
        return Err(format!("Al massimo {} soldati per squadra.", lim.max_size));
    }
    let mut kinds: Vec<String> = to.map_or(Vec::new(), |t| inf.squads[t].soldiers.iter().filter(|m| m.alive() && m.aboard == Aboard::Foot).filter_map(|m| cfg.role.get(m.role)).map(|r| r.id.clone()).collect());
    kinds.extend(us.iter().map(|&u| kind(inf, u)));
    let role_name = |k: &str| cfg.role.iter().find(|r| r.id == k).map_or(k.to_owned(), |r| r.name.clone());
    if let Some(why) = super::jobs::compo_block(lim.trade, &kinds, role_name) {
        return Err(why);
    }
    // out of their squads, the last first so the places before stay right
    let mut moved = Vec::new();
    for &(s, j) in us.iter().rev() {
        match bl.as_deref_mut() {
            Some(b) => {
                if inf.squads[s].soldiers[j].held.is_some() {
                    garrison::exit(inf, b, &cfg.pathing, &cfg.infantry, (s, j), 0);
                }
                b.shift_out(s, j);
            }
            None => inf.squads[s].soldiers[j].held = None,
        }
        let mut m = inf.squads[s].soldiers.remove(j);
        m.drop_way();
        m.to_bld = None;
        // its men's places moved: what it remembered of them goes (crate::systems::tactics)
        inf.squads[s].orders_n = inf.squads[s].orders_n.wrapping_add(1);
        moved.push((s, j, m));
    }
    moved.reverse();
    let to = match to {
        Some(t) => t,
        None => {
            inf.number_squads();
            let n = inf.free_number();
            let mut q = Squad::new(Side::Player, Vec::new());
            (q.name, q.num) = (format!("Squadra {n}"), n);
            inf.squads.push(q);
            inf.squads.len() - 1
        }
    };
    for (_, _, m) in moved {
        inf.squads[to].soldiers.push(m);
    }
    inf.squads[to].orders_n = inf.squads[to].orders_n.wrapping_add(1);
    let q = &mut inf.squads[to];
    if !q.named {
        let slots: Vec<String> = q.soldiers.iter().filter_map(|m| cfg.role.get(m.role)).map(|r| r.id.clone()).collect();
        if let Some(n) = name(&slots) {
            q.name = n;
        }
    }
    Ok(to)
}

/// Man `a` (squad, man) of ours and man `b` of another squad of ours change places (interface v03, a soldier dragged
/// onto a card of a full squad, design/interfaccia-v01.md section 6): each takes the other's place in the list, out
/// of the building he held, his way dropped; each squad holds where it is and is named again unless the player named
/// it. Both squads' make-ups are checked as they will be. Why not, when not.
pub fn swap_men(inf: &mut Infantry, mut bl: Option<&mut Buildings>, cfg: &GameConfig, a: (usize, usize), b: (usize, usize), lim: &Regroup, name: impl Fn(&[String]) -> Option<String>) -> Result<(), String> {
    let ok = |inf: &Infantry, (s, j): (usize, usize)| inf.squads.get(s).is_some_and(|q| q.side == Side::Player && !q.ward && q.soldiers.get(j).is_some_and(|m| m.alive() && m.aboard == Aboard::Foot));
    if a.0 == b.0 || !ok(inf, a) || !ok(inf, b) {
        return Err("Si scambiano due soldati a terra di due nostre squadre.".into());
    }
    let kind = |m: &crate::systems::infantry::Soldier| cfg.role.get(m.role).map_or(String::new(), |r| r.id.clone());
    let role_name = |k: &str| cfg.role.iter().find(|r| r.id == k).map_or(k.to_owned(), |r| r.name.clone());
    // each squad as it will be: its men on their feet but the one going, and the one coming
    for (out, inn) in [(a, b), (b, a)] {
        let mut kinds: Vec<String> = inf.squads[out.0].soldiers.iter().enumerate().filter(|&(j, m)| j != out.1 && m.alive() && m.aboard == Aboard::Foot).map(|(_, m)| kind(m)).collect();
        kinds.push(kind(&inf.squads[inn.0].soldiers[inn.1]));
        if let Some(why) = super::jobs::compo_block(lim.trade, &kinds, role_name) {
            return Err(why);
        }
    }
    for (s, j) in [a, b] {
        match bl.as_deref_mut() {
            Some(bd) => {
                if inf.squads[s].soldiers[j].held.is_some() {
                    garrison::exit(inf, bd, &cfg.pathing, &cfg.infantry, (s, j), 0);
                }
                bd.forget(s, j);
            }
            None => inf.squads[s].soldiers[j].held = None,
        }
    }
    let (lo, hi) = if a.0 < b.0 { (a, b) } else { (b, a) };
    let (left, right) = inf.squads.split_at_mut(hi.0);
    std::mem::swap(&mut left[lo.0].soldiers[lo.1], &mut right[0].soldiers[hi.1]);
    for (s, j) in [a, b] {
        let m = &mut inf.squads[s].soldiers[j];
        m.drop_way();
        m.to_bld = None;
        let q = &mut inf.squads[s];
        // its men's places changed: what it remembered of them goes (crate::systems::tactics)
        q.orders_n = q.orders_n.wrapping_add(1);
        if !q.named {
            let slots: Vec<String> = q.soldiers.iter().filter_map(|m| cfg.role.get(m.role)).map(|r| r.id.clone()).collect();
            if let Some(n) = name(&slots) {
                q.name = n;
            }
        }
    }
    Ok(())
}

/// Squad `s` takes number `k` (its card's block, interface v03: a soldier dragged into an empty block makes the squad
/// of that block) when no living squad of ours holds it; a plain "Squadra N" name follows the number.
pub fn take_number(inf: &mut Infantry, s: usize, k: u32) {
    let held = inf.squads.iter().enumerate().any(|(i, q)| i != s && q.side == Side::Player && !q.ward && q.num == k && q.soldiers.iter().any(|m| m.alive()));
    let Some(q) = inf.squads.get_mut(s) else { return };
    if held || k == 0 {
        return;
    }
    q.num = k;
    if !q.named && q.name.strip_prefix("Squadra ").is_some_and(|t| t.parse::<u32>().is_ok()) {
        q.name = format!("Squadra {k}");
    }
}

/// Sends off the men asked for ([`GoSolo`]): each into a squad of his own, the radio saying so (js `say`, `sfx('radio')`),
/// the campaign's carry kept right.
#[allow(clippy::too_many_arguments)]
pub fn send_solo(
    mut asked: ResMut<GoSolo>,
    cfg: Res<GameConfig>,
    inf: Option<ResMut<Infantry>>,
    mut bl: Option<ResMut<Buildings>>,
    mut link: Option<ResMut<crate::campaign::squads::SquadLink>>,
    mut battle: Option<ResMut<Battle>>,
    mut sfx: Option<ResMut<Messages<Sfx>>>,
) {
    if asked.0.is_empty() {
        return;
    }
    let Some(mut inf) = inf else {
        asked.0.clear();
        return;
    };
    let mut todo = std::mem::take(&mut asked.0);
    while !todo.is_empty() {
        let (s, j) = todo.remove(0);
        let Some(to) = go_solo(&mut inf, bl.as_deref_mut(), &cfg, (s, j)) else { continue };
        // the men after him in his old squad are one place lower: so are the asks still to do
        for t in todo.iter_mut().filter(|t| t.0 == s && t.1 > j) {
            t.1 -= 1;
        }
        if let Some(l) = link.as_deref_mut() {
            l.left(s, j);
        }
        let name = inf.squads[to].name.clone();
        if let Some(b) = battle.as_deref_mut() {
            b.say(&name, &format!("{name}: 1 soldato."));
            b.say(&name, "Il cecchino ora è un battitore libero: affiancagli un esploratore.");
        }
        if let Some(o) = sfx.as_deref_mut() {
            o.write(Sfx::ui(SfxKind::Radio));
        }
    }
}

/// The automatic look (`RUSTLINE_AUTO_SOLO` set to a folder): 3 s into the fight, the first man of our first squad
/// of more than `sniper_team` who is no sniper takes the sniper's role and is asked off on his own, as the HUD's Job
/// choice does; a second later `porting-campagna-cecchino-solo.png` in that folder (the squads' cards and the radio).
pub fn auto_solo(
    mut commands: Commands,
    real: Res<Time<Real>>,
    cfg: Res<GameConfig>,
    jobs: Option<Res<super::jobs::Jobs>>,
    inf: Option<ResMut<Infantry>>,
    mut asked: ResMut<GoSolo>,
    mut st: Local<(u8, f32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = std::env::var_os("RUSTLINE_AUTO_SOLO").map(std::path::PathBuf::from) else { return };
    let (Some(mut inf), Some(jobs)) = (inf, jobs) else { return };
    let now = real.elapsed_secs();
    match st.0 {
        0 if now > 3.0 => {
            let Some(r) = cfg.role.iter().position(|d| d.id == "sniper") else {
                eprintln!("rustline cecchino: nessun ruolo sniper tra i [[role]]");
                st.0 = 9;
                return;
            };
            let team = jobs.trade.sniper_team;
            let at = inf.squads.iter().enumerate().find_map(|(s, q)| {
                (q.side == Side::Player && !q.ward && q.soldiers.iter().filter(|m| m.alive()).count() > team).then(|| q.soldiers.iter().position(|m| m.alive() && m.role != r).map(|j| (s, j))).flatten()
            });
            let Some((s, j)) = at else {
                eprintln!("rustline cecchino: nessuna squadra di più di {team} uomini");
                st.0 = 9;
                return;
            };
            inf.squads[s].soldiers[j].role = r;
            asked.0.push((s, j));
            println!("rustline cecchino: l'uomo {j} della {} diventa cecchino e lascia la squadra", inf.squads[s].name);
            *st = (1, now);
        }
        1 if now - st.1 > 1.0 => {
            let cards: Vec<String> = inf.squads.iter().filter(|q| q.side == Side::Player && !q.ward).map(|q| format!("{} ({})", q.name, q.soldiers.len())).collect();
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join("porting-campagna-cecchino-solo.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
            println!("rustline cecchino: squadre {}; screenshot {}", cards.join(", "), path.display());
            st.0 = 9;
        }
        _ => {}
    }
}

/// Registers [`GoSolo`], [`send_solo`] and the automatic look.
pub struct SoloPlugin;

impl Plugin for SoloPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GoSolo>().add_systems(Update, (auto_solo, send_solo).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::{infantry::Soldier, jobs::TradeRules};

    fn cfg() -> GameConfig {
        GameConfig::load(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml").as_ref()).expect("the shipped config")
    }

    fn squads(sizes: &[usize]) -> Infantry {
        let mut inf = Infantry { squads: Vec::new(), nav: crate::systems::pathing::NavGrid::flat(8, 1.0), selected: None, links: Default::default() };
        for &n in sizes {
            inf.squads.push(Squad::new(Side::Player, (0..n).map(|j| Soldier::new(0, Vec2::new(j as f32, 0.0), 0.0, 0.0, 30.0)).collect()));
        }
        inf
    }

    #[test]
    fn men_moved_into_a_new_squad_leave_theirs_and_the_limits_say_why_not() {
        let (cfg, trade) = (cfg(), TradeRules { sniper_team: 2, spec_max: 9, mg_max: 9, ..Default::default() });
        let lim = Regroup { max_squads: 3, max_size: 4, trade: &trade };
        let mut inf = squads(&[4, 3]);
        let to = move_men(&mut inf, None, &cfg, &[(0, 1), (0, 3)], None, &lim, |_| None).expect("a new squad");
        assert_eq!((to, inf.squads[0].soldiers.len(), inf.squads[2].soldiers.len()), (2, 2, 2));
        assert_eq!(inf.squads[2].soldiers[0].pos, Vec2::new(1.0, 0.0), "the men keep their order");
        assert_eq!(inf.squads[2].name, "Squadra 3");
        // full: no fourth squad; squad 1 holds 3 men, 3 + 2 > 4
        assert_eq!(move_men(&mut inf, None, &cfg, &[(0, 0)], None, &lim, |_| None), Err("Massimo 3 squadre.".into()));
        assert_eq!(move_men(&mut inf, None, &cfg, &[(2, 0), (2, 1)], Some(1), &lim, |_| None), Err("Al massimo 4 soldati per squadra.".into()));
        assert!(move_men(&mut inf, None, &cfg, &[], Some(1), &lim, |_| None).is_err(), "nobody picked");
        // a squad the player named keeps its name
        inf.squads[1].named = true;
        inf.squads[1].name = "Vedette".into();
        move_men(&mut inf, None, &cfg, &[(2, 0)], Some(1), &lim, |_| Some("Fucilieri".into())).expect("one more");
        assert_eq!((inf.squads[1].name.as_str(), inf.squads[1].soldiers.len()), ("Vedette", 4));
        // the last man out: the squad stays in the list, empty, and leaves the cards
        move_men(&mut inf, None, &cfg, &[(2, 0)], Some(0), &lim, |_| None).expect("the last");
        assert!(inf.squads[2].soldiers.is_empty() && !inf.ours().contains(&2));
    }

    #[test]
    fn two_men_of_two_full_squads_change_places_and_the_make_up_is_checked_as_it_will_be() {
        // Arrange: two full squads; squad 0's man 1 is a medic, squad 1's man 2 too
        let (cfg, trade) = (cfg(), TradeRules { sniper_team: 2, spec_max: 1, mg_max: 9, ..Default::default() });
        let lim = Regroup { max_squads: 4, max_size: 4, trade: &trade };
        let medic = cfg.role.iter().position(|r| r.id == "medic").expect("a medic role");
        let mut inf = squads(&[4, 4]);
        inf.squads[0].soldiers[1].role = medic;
        inf.squads[1].soldiers[2].role = medic;
        inf.squads[1].soldiers[2].pos = Vec2::new(9.0, 9.0);
        // Act: a rifleman for the other squad's medic, so squad 0 would have two medics
        let two = swap_men(&mut inf, None, &cfg, (0, 0), (1, 2), &lim, |_| None);
        // the medic for the medic: each keeps one
        let even = swap_men(&mut inf, None, &cfg, (0, 1), (1, 2), &lim, |_| Some("Scambiata".into()));
        // Assert
        assert!(two.is_err(), "two medics in squad 0");
        assert_eq!(even, Ok(()));
        assert_eq!(inf.squads[0].soldiers[1].pos, Vec2::new(9.0, 9.0), "squad 1's medic in squad 0's place");
        assert_eq!((inf.squads[0].soldiers.len(), inf.squads[1].soldiers.len()), (4, 4));
        assert_eq!(inf.squads[1].name, "Scambiata");
        assert!(swap_men(&mut inf, None, &cfg, (0, 0), (0, 1), &lim, |_| None).is_err(), "one squad");
    }

    #[test]
    fn a_new_squad_takes_the_number_of_the_block_it_was_dropped_in_when_free() {
        // Arrange: squads 1 and 2 of ours, a man moved into a new one (number 3 by default)
        let (cfg, trade) = (cfg(), TradeRules { sniper_team: 2, spec_max: 9, mg_max: 9, ..Default::default() });
        let lim = Regroup { max_squads: 4, max_size: 4, trade: &trade };
        let mut inf = squads(&[4, 3]);
        inf.number_squads();
        let to = move_men(&mut inf, None, &cfg, &[(0, 3)], None, &lim, |_| None).expect("a new squad");
        // Act: dropped in block 4; then asked for number 1, held by squad 0
        take_number(&mut inf, to, 4);
        take_number(&mut inf, to, 1);
        // Assert
        assert_eq!((inf.number(to), inf.squads[to].name.as_str()), (4, "Squadra 4"));
    }
}
