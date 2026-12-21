//! Our men from squad to squad (js squads.js `moveUnits` @35266ce): into another squad, into a new one, two men
//! changing places, a man into a squad of his own ([`go_solo`]). Only the most squads and the most men a squad hold
//! them back: any make-up of Jobs is a squad, four snipers or four medics too (the director, 2026-12-21; until then a
//! sniper's squad held two men at most and left a big squad on his own, a squad one medic, engineer and anti-tank and
//! two machine gunners).
//!
//! A man going out of his squad leaves the building he holds and his squad's list (the men after him one place
//! lower, in the buildings' rolls too). In a campaign the sector's carry is kept right
//! ([`crate::campaign::squads::SquadLink::left`]).

use bevy::prelude::*;

use super::{
    garrison::{self, Buildings},
    infantry::{Aboard, Infantry, Side, Squad},
};
use crate::config::GameConfig;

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

/// The limits of a regroup (js squads.js `moveUnits`): the most squads, the most men a squad. No make-up of Jobs is
/// held back.
pub struct Regroup {
    /// The most squads of ours (js `maxSquads`).
    pub max_squads: usize,
    /// The most men a squad (js `squad_max_size`).
    pub max_size: usize,
}

/// Men `men` (squad, man) of ours into squad `to`, or into a new squad at the end of the list (js `moveUnits`, Alt+1-9,
/// a soldier dragged onto a card or onto "+ nuova squadra"): the men aboard or not of ours stay; each comes out of the
/// building he holds, out of his squad's list (the buildings' rolls and the campaign's carry, `left`, kept right); the
/// squad he joins holds where it is and is named again unless the player named it. A squad left with nobody keeps its
/// place in the list, empty (the indices the other systems hold stay right), and shows no card. The squad they are in
/// now, or why not. `name` names a squad from its men's roles (`None`: "Squadra N" stays).
pub fn move_men(inf: &mut Infantry, mut bl: Option<&mut Buildings>, cfg: &GameConfig, men: &[(usize, usize)], to: Option<usize>, lim: &Regroup, name: impl Fn(&[String]) -> Option<String>) -> Result<usize, String> {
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
/// it. Why not, when not.
pub fn swap_men(inf: &mut Infantry, mut bl: Option<&mut Buildings>, cfg: &GameConfig, a: (usize, usize), b: (usize, usize), name: impl Fn(&[String]) -> Option<String>) -> Result<(), String> {
    let ok = |inf: &Infantry, (s, j): (usize, usize)| inf.squads.get(s).is_some_and(|q| q.side == Side::Player && !q.ward && q.soldiers.get(j).is_some_and(|m| m.alive() && m.aboard == Aboard::Foot));
    if a.0 == b.0 || !ok(inf, a) || !ok(inf, b) {
        return Err("Si scambiano due soldati a terra di due nostre squadre.".into());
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::infantry::Soldier;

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
        let cfg = cfg();
        let lim = Regroup { max_squads: 3, max_size: 4 };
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
    fn two_men_of_two_full_squads_change_places_whatever_their_jobs() {
        // Arrange: two full squads; squad 0's man 1 is a medic, squad 1's man 2 too
        let cfg = cfg();
        let medic = cfg.role.iter().position(|r| r.id == "medic").expect("a medic role");
        let mut inf = squads(&[4, 4]);
        inf.squads[0].soldiers[1].role = medic;
        inf.squads[1].soldiers[2].role = medic;
        inf.squads[1].soldiers[2].pos = Vec2::new(9.0, 9.0);
        // Act: a rifleman for the other squad's medic: squad 0 has two medics, as the player wants
        let two = swap_men(&mut inf, None, &cfg, (0, 0), (1, 2), |_| Some("Scambiata".into()));
        // Assert
        assert_eq!(two, Ok(()));
        assert_eq!(inf.squads[0].soldiers[0].pos, Vec2::new(9.0, 9.0), "squad 1's medic in squad 0's place");
        assert_eq!(inf.squads[0].soldiers.iter().filter(|m| m.role == medic).count(), 2);
        assert_eq!((inf.squads[0].soldiers.len(), inf.squads[1].soldiers.len()), (4, 4));
        assert_eq!(inf.squads[1].name, "Scambiata");
        assert!(swap_men(&mut inf, None, &cfg, (0, 0), (0, 1), |_| None).is_err(), "one squad");
    }

    #[test]
    fn any_four_men_make_a_squad_four_snipers_or_four_medics_too_but_never_five() {
        // Arrange: the director, 2026-12-21: «una squadra può essere fatta anche da 4 cecchini»
        let cfg = cfg();
        let lim = Regroup { max_squads: 4, max_size: 4 };
        for job in ["sniper", "medic", "eng", "at", "mg"] {
            let r = cfg.role.iter().position(|d| d.id == job).expect("the role");
            let mut inf = squads(&[1, 3, 1]);
            for q in &mut inf.squads {
                for m in &mut q.soldiers {
                    m.role = r;
                }
            }
            // Act: three of that Job join a fourth, then one more
            let to = move_men(&mut inf, None, &cfg, &[(1, 0), (1, 1), (1, 2)], Some(0), &lim, |_| None);
            let fifth = move_men(&mut inf, None, &cfg, &[(2, 0)], Some(0), &lim, |_| None);
            // Assert
            assert_eq!(to, Ok(0), "four of {job}");
            assert_eq!(inf.squads[0].soldiers.len(), 4);
            assert_eq!(fifth, Err("Al massimo 4 soldati per squadra.".into()), "the most men a squad stays");
        }
    }

    #[test]
    fn a_new_squad_takes_the_number_of_the_block_it_was_dropped_in_when_free() {
        // Arrange: squads 1 and 2 of ours, a man moved into a new one (number 3 by default)
        let cfg = cfg();
        let lim = Regroup { max_squads: 4, max_size: 4 };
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
