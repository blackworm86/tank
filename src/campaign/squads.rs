//! The squads the tank carries, put back on the map of the next sector (js/campaign.js `restoreSquads` @35266ce).
//!
//! The first squad carried is the tank's own (`[infantry] squad`, set before the world is built); the others are
//! placed behind it as more of the player's squads. Each man keeps his kind, rank, experience and name in the carry:
//! on the map he plays the role of his kind, or the rifleman's when the port has no role for that kind yet. Vehicles
//! and transports stay with the tank (the port has no vehicles of ours on the map yet) and come along whole. Each man's
//! morale starts at his training's and experience's (`moraleCap`).

use bevy::prelude::*;

use super::{
    CampaignRun,
    barracks::{TRANSPORTS, is_vehicle},
    catalog::Catalog,
    doctrine::{exp_of, morale_cap, train_of},
    run::{Carry, CarryMan},
};
use crate::{
    config::GameConfig,
    systems::{
        combat::Battle,
        infantry::{Infantry, Side},
        tank::Tank,
    },
    world::VoxelMap,
};

/// The role played on the map by a man of kind `kind`, among the port's `roles`: his own, else the rifleman's (the
/// first role when there is no rifleman). `None` for a vehicle or a transport: it stays with the tank.
pub fn role_for(cat: &Catalog, kind: &str, roles: &[&str]) -> Option<String> {
    if is_vehicle(cat, kind) || TRANSPORTS.contains(&kind) {
        return None;
    }
    if roles.contains(&kind) {
        return Some(kind.to_owned());
    }
    roles.iter().find(|r| **r == "rifle").or_else(|| roles.first()).map(|r| (*r).to_owned())
}

/// Each man of squad `s` of `carry`: the role he plays, `None` if he stays with the tank.
pub fn squad_roles(cat: &Catalog, carry: &Carry, s: usize, roles: &[&str]) -> Vec<Option<String>> {
    carry.squads.get(s).map(|q| q.mem.iter().map(|m| role_for(cat, &m.kind, roles)).collect()).unwrap_or_default()
}

/// The tank's own squad for `[infantry] squad`: the first squad carried. `None` keeps the values file's squad: a run
/// that has played no sector yet (`fresh`) starts with the APC's kit, as the JS's first sector.
pub fn first_squad(cat: &Catalog, carry: &Carry, fresh: bool, roles: &[&str]) -> Option<Vec<String>> {
    if fresh && carry.squads.is_empty() {
        return None;
    }
    Some(squad_roles(cat, carry, 0, roles).into_iter().flatten().collect())
}

/// Which of the map's squads is which carried squad: (the map's squad, the carried squad, for each carried man the
/// index of his soldier in the map's squad, `None` if he stayed with the tank).
#[derive(Resource, Default, Clone, Debug)]
pub struct SquadLink {
    /// The carried squads are on the map.
    pub placed: bool,
    /// See the type.
    pub links: Vec<(usize, usize, Vec<Option<usize>>)>,
    /// Squads that joined in the sector (freed prisoners): the map's squad, its name, its men's kinds.
    pub joined: Vec<(usize, String, Vec<String>)>,
    /// The level of a squad that joined (the map's squad, its level), when it came with one.
    pub ranks: Vec<(usize, u32)>,
    /// The level of each man of a squad that joined, where they differ (the map's squad, its men's levels in their
    /// order): the specialist freed from a base of the Horde's.
    pub man_ranks: Vec<(usize, Vec<u32>)>,
    /// Deeds done in the sector, for the commander's title (`addDeed`).
    pub deeds: Vec<String>,
    /// Carried men who left their squad in the sector for one of their own (a new sniper, [`crate::systems::solo`]):
    /// the carried squad and the man's place in it. They go out with their new squad, not with the old one.
    pub gone: Vec<(usize, usize)>,
}

impl SquadLink {
    /// Man `j` of the map's squad `s` changed places with a man of another squad ([`crate::systems::solo::swap_men`]):
    /// the carried man he was is marked gone (he goes out with his new squad); the men after him keep their places.
    pub fn swapped(&mut self, s: usize, j: usize) {
        let mut gone = Vec::new();
        for (_, cs, idx) in self.links.iter_mut().filter(|l| l.0 == s) {
            for (k, e) in idx.iter_mut().enumerate() {
                if *e == Some(j) {
                    gone.push((*cs, k));
                    *e = None;
                }
            }
        }
        self.gone.extend(gone);
    }

    /// Man `j` of the map's squad `s` left it ([`crate::systems::solo`]): the carried man he was is marked gone, and
    /// the men after him in the map's squad are one place lower.
    pub fn left(&mut self, s: usize, j: usize) {
        let mut gone = Vec::new();
        for (_, cs, idx) in self.links.iter_mut().filter(|l| l.0 == s) {
            for (k, e) in idx.iter_mut().enumerate() {
                match *e {
                    Some(x) if x == j => {
                        gone.push((*cs, k));
                        *e = None;
                    }
                    Some(x) if x > j => *e = Some(x - 1),
                    _ => {}
                }
            }
        }
        self.gone.extend(gone);
    }
}

/// The portrait seed of `man` coming down in sector `sector` as man `k` of carried squad `s`: the face he carried
/// out of the last sector; a new man (none carried) one of his own, by the sector and his place (design/ritratti.md).
///
/// ```
/// use rustline::campaign::{run::CarryMan, squads::face_of};
/// let old = CarryMan { face: 42, ..CarryMan::default() };
/// assert_eq!(face_of(&old, 3, 0, 1), 42);
/// let new = CarryMan::default();
/// assert_ne!(face_of(&new, 3, 0, 1), face_of(&new, 3, 0, 2));
/// ```
pub fn face_of(man: &CarryMan, sector: u32, s: usize, k: usize) -> u64 {
    if man.face != 0 {
        return man.face;
    }
    crate::presentation::portrait::face_seed(&[0xFACE, u64::from(sector), s as u64, k as u64])
}

/// Once the mission stands: the carried squads after the first placed behind the tank, each man in his role, and the
/// links kept for the sector's end.
pub fn place_squads(
    run: Res<CampaignRun>,
    cfg: Res<GameConfig>,
    map: Option<Res<VoxelMap>>,
    inf: Option<ResMut<Infantry>>,
    battle: Option<Res<Battle>>,
    tanks: Query<&Tank>,
    mut link: ResMut<SquadLink>,
    trs: Option<ResMut<crate::systems::transport::Transports>>,
    mut commands: Commands,
) {
    let (Some(map), Some(mut inf), Some(_)) = (map, inf, battle) else { return };
    if link.placed {
        return;
    }
    let Ok(t) = tanks.single() else { return };
    link.placed = true;
    let carry = run.carry();
    // the campaign's names, kept apart from those the field gives its new men (crate::systems::names)
    commands.insert_resource(crate::systems::names::TakenNames(carry.squads.iter().flat_map(|q| &q.mem).map(|m| m.name.clone()).filter(|n| !n.is_empty()).collect()));
    let roles: Vec<&str> = cfg.role.iter().map(|r| r.id.as_str()).collect();
    if run.save.camp.played <= 1 && carry.squads.is_empty() {
        return; // the APC's kit: a new squad, made at the sector's end
    }
    let back = Vec2::new(t.heading.sin(), t.heading.cos());
    let side = Vec2::new(back.y, -back.x);
    let mut trs = trs;
    for s in 0..carry.squads.len() {
        let want = squad_roles(&run.cat, &carry, s, &roles);
        let n = want.iter().flatten().count();
        let at = if s == 0 {
            inf.squads.iter().position(|q| q.side == Side::Player)
        } else if n == 0 {
            None
        } else {
            let k = s as f32;
            let centre = t.pos - back * (cfg.infantry.spawn_behind_m + 2.0 * k) + side * (if s % 2 == 0 { 3.0 } else { -3.0 }) * k.min(2.0);
            let first = want.iter().flatten().next().cloned().unwrap_or_default();
            match inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, centre, &first, n, cfg.infantry.hp, Side::Player) {
                Ok(i) => Some(i),
                Err(e) => {
                    eprintln!("rustline campagna: la squadra {} non scende, {e}", s + 1);
                    None
                }
            }
        };
        let mut idx = Vec::new();
        let mut k = 0;
        for w in &want {
            match (w, at) {
                (Some(role), Some(i)) if k < inf.squads[i].soldiers.len() => {
                    let man = &carry.squads[s].mem[idx.len()];
                    let x = &mut inf.squads[i].soldiers[k];
                    if let Some(r) = cfg.role.iter().position(|d| &d.id == role) {
                        x.role = r;
                        // his trade's health (the powered armour's 150%, design/ratti-nuove-unita.md §2), then his level's
                        let hp = crate::systems::jobs::base_hp(&cfg, r);
                        (x.max_hp, x.hp) = (hp, hp);
                    }
                    // his face as he carried it: the same man, the same portrait, sector after sector
                    x.face = face_of(man, run.save.camp.sector, s, idx.len());
                    // his name as he carried it; none (a new man, an old save): crate::systems::names gives him one
                    x.name = man.name.clone();
                    // his morale by his training and experience (`moraleCap`): a recruit 55, a regular 65, +8 a level
                    let cap = morale_cap(&run.cat, train_of(&man.kind, false, None), exp_of(&man.kind, man.rank));
                    (x.morale, x.morale_max) = (cap, cap);
                    // his level and experience in his Job, and the health a level gives (crate::systems::jobs, `rankK`)
                    (x.job.rank, x.job.xp, x.job.stay) = (man.rank.min(3), man.xp as f32, man.stay);
                    if man.kind != "recruit" {
                        let k = 1.0 + man.rank.min(3) as f32 * run.cat.r("progression.rank_hp") as f32;
                        (x.max_hp, x.hp) = (x.max_hp * k, x.hp * k);
                    }
                    idx.push(Some(k));
                    k += 1;
                }
                _ => idx.push(None),
            }
        }
        // its jeep or half-track comes down beside it (crate::systems::transport)
        if let (Some(i), Some(trs)) = (at, trs.as_deref_mut()) {
            for m in carry.squads[s].mem.iter().filter(|m| super::barracks::TRANSPORTS.contains(&m.kind.as_str())) {
                trs.ask(i, &m.kind);
            }
        }
        // its number as it was (none yet: the lowest free one, given below)
        if let Some(i) = at {
            inf.set_number(i, carry.squads[s].num);
        }
        link.links.push((at.unwrap_or(usize::MAX), s, idx));
    }
    inf.number_squads();
    let on_foot: usize = link.links.iter().map(|l| l.2.iter().flatten().count()).sum();
    println!("rustline campagna: {} squadre con il carro, {on_foot} uomini a terra", carry.squads.len());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::{
        catalog::tests::base,
        run::{CarryMan, CarrySquad},
    };

    fn squad(kinds: &[&str]) -> CarrySquad {
        CarrySquad {
            name: "Alfa".into(),
            slots: kinds.iter().map(|k| (*k).to_owned()).collect(),
            mem: kinds.iter().map(|k| CarryMan { kind: (*k).to_owned(), rank: 1, xp: 5.0, hp: 1.0, name: "Rossi".into(), face: 0, stay: false }).collect(),
            ..CarrySquad::default()
        }
    }

    const ROLES: [&str; 4] = ["rifle", "mg", "scout", "r_rifle"];

    #[test]
    fn a_kind_plays_its_role_or_the_riflemans_and_vehicles_stay_with_the_tank() {
        let mut cat = base();
        cat.vehicles.insert("ltank".into());
        assert_eq!(role_for(&cat, "mg", &ROLES).as_deref(), Some("mg"));
        assert_eq!(role_for(&cat, "medic", &ROLES).as_deref(), Some("rifle"), "no medic in the port yet");
        assert_eq!(role_for(&cat, "ltank", &ROLES), None);
        assert_eq!(role_for(&cat, TRANSPORTS[0], &ROLES), None);
        assert_eq!(role_for(&cat, "medic", &["mg"]).as_deref(), Some("mg"), "no rifleman: the first role");
    }

    #[test]
    fn the_first_carried_squad_is_the_tanks_own_and_a_new_run_keeps_the_kit() {
        let mut cat = base();
        cat.vehicles.insert("ltank".into());
        let mut c = Carry::fresh(&cat);
        assert_eq!(first_squad(&cat, &c, true, &ROLES), None, "the first sector: the APC's kit");
        assert_eq!(first_squad(&cat, &c, false, &ROLES), Some(vec![]), "all fell: no one on foot");
        c.squads = vec![squad(&["mg", "medic", "ltank", "scout"]), squad(&["rifle"])];
        assert_eq!(first_squad(&cat, &c, false, &ROLES), Some(vec!["mg".to_owned(), "rifle".into(), "scout".into()]));
        assert_eq!(squad_roles(&cat, &c, 0, &ROLES)[2], None);
        assert!(squad_roles(&cat, &c, 5, &ROLES).is_empty());
    }

    /// The director's play (2026-12-20): from the first sector to the second every soldier of ours showed one same face,
    /// frozen on the hit's. Each man must keep his own face, the faces stay different, and each comes down calm.
    #[test]
    fn a_new_sector_keeps_each_mans_own_face_all_different_and_calm() {
        use crate::{
            campaign::run::{SectorResult, carry_out},
            presentation::portrait::{Faces, face_seed, prepare_faces},
            systems::{
                infantry::{Soldier, Squad},
                pathing::NavGrid,
            },
        };
        use std::time::Duration;
        const MEN: [usize; 2] = [3, 2];
        // a field of ours as the director had it: a squad of three and one of two, each man at his level's health
        let field = |face: &dyn Fn(usize, usize) -> u64| Infantry {
            squads: MEN
                .iter()
                .enumerate()
                .map(|(s, &n)| {
                    let men = (0..n)
                        .map(|k| {
                            let hp = 30.0 * (1.0 + 0.1 * k as f32);
                            let mut x = Soldier::new(0, Vec2::new(2.0 + k as f32, 2.0 + s as f32), 0.0, 0.0, hp);
                            x.face = face(s, k);
                            x
                        })
                        .collect();
                    Squad::new(Side::Player, men)
                })
                .collect(),
            nav: NavGrid::flat(12, 1.0),
            selected: None,
            links: Default::default(),
        };
        // a sector is a process of its own (crate::campaign::relaunch): its world, its portraits, its frames
        let play = |inf: Infantry, frames: usize| {
            let mut w = World::new();
            w.init_resource::<Faces>();
            w.init_resource::<Assets<Image>>();
            w.init_resource::<Time<Real>>();
            w.insert_resource(inf);
            let mut frame = Schedule::default();
            frame.add_systems(prepare_faces);
            for _ in 0..frames {
                w.resource_mut::<Time<Real>>().advance_by(Duration::from_secs_f32(0.5));
                frame.run(&mut w);
            }
            w
        };
        // Arrange: the first sector with the faces Infantry::spawn gives; at its end every man comes along, his face
        // with him (crate::campaign::watch_mission), and the carry crosses in the save
        let first: Vec<Vec<u64>> = MEN.iter().enumerate().map(|(s, &n)| (0..n).map(|k| face_seed(&[s as u64 + 1, k as u64, 0])).collect()).collect();
        let w = play(field(&|s, k| first[s][k]), 2);
        let cat = base();
        let out = w.resource::<Infantry>().squads.iter().map(|q| ("Squadra".to_owned(), false, q.soldiers.iter().map(|x| (true, true, CarryMan::of_soldier("rifle".into(), x))).collect(), 0)).collect();
        let carry = carry_out(&cat, &Carry::fresh(&cat), &SectorResult { tank_max: 300.0, tank_hp: 300.0, squads: out, ..SectorResult::default() });
        let carry: Carry = toml::from_str(&toml::to_string(&carry).expect("the carry is written")).expect("and read back");
        // Act: the second sector: each man comes down with the face place_squads gives him
        let w = play(field(&|s, k| face_of(&carry.squads[s].mem[k], 2, s, k)), 4);
        // Assert
        let now: Vec<Vec<u64>> = w.resource::<Infantry>().squads.iter().map(|q| q.soldiers.iter().map(|x| x.face).collect()).collect();
        assert_eq!(now, first, "every man keeps his own face");
        let mut all: Vec<u64> = now.iter().flatten().copied().collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 5, "the faces stay different");
        let (faces, t) = (w.resource::<Faces>(), w.resource::<Time<Real>>().elapsed_secs());
        for seed in &all {
            let f = &faces.map[seed];
            assert!(f.state.hit_at == f32::NEG_INFINITY && !f.state.afraid, "each comes down calm, not on the hit's face");
            assert_eq!(faces.draw(*seed, true, false, t, true).map(|d| d.tint), Some(Color::WHITE), "no hit's red");
        }
    }
}
