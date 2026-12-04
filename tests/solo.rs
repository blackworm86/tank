//! A sniper on his own (src/systems/solo.rs; js jobs.js `setJob`:38, squads.js `moveUnits` @35266ce): a man who takes
//! the sniper's Job in a squad too big for him leaves it for a new squad of his own, and the campaign's carry stays
//! right (the man he was no longer goes out with the old squad). The shipped values.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    campaign::squads::SquadLink,
    config::GameConfig,
    systems::{
        infantry::{Aboard, Infantry, Side, Soldier, Squad},
        pathing::NavGrid,
        solo::go_solo,
    },
};

fn shipped_config() -> GameConfig {
    GameConfig::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).expect("config/game.toml loads")
}

/// One squad of ours, four men in a row 1 m apart from x = 10, each with his hp his place (to tell them apart).
fn four() -> Infantry {
    let men = (0..4).map(|i| Soldier::new(0, Vec2::new(10.0 + i as f32, 10.0), 1.0, 0.0, 30.0 + i as f32)).collect();
    Infantry { squads: vec![Squad::new(Side::Player, men)], nav: NavGrid::flat(40, 1.0), selected: None, links: Default::default() }
}

#[test]
fn a_new_sniper_leaves_his_squad_for_one_of_his_own_and_the_carry_follows_the_men_left() {
    // Arrange: the four carried in from the campaign's first squad, man k the map's soldier k
    let cfg = shipped_config();
    let mut inf = four();
    let mut link = SquadLink { links: vec![(0, 0, vec![Some(0), Some(1), Some(2), Some(3)])], ..Default::default() };
    // Act: the third man (hp 32) takes the sniper's Job and leaves
    let to = go_solo(&mut inf, None, &cfg, (0, 2)).expect("he leaves");
    link.left(0, 2);
    // Assert: a squad of one at the end, where he stood; the old squad three, in their order
    assert_eq!((to, inf.squads.len()), (1, 2));
    let s = &inf.squads[1];
    assert_eq!((s.side, s.soldiers.len(), s.name.as_str()), (Side::Player, 1, "Squadra 2"));
    assert_eq!((s.soldiers[0].hp, s.soldiers[0].pos), (32.0, Vec2::new(12.0, 10.0)));
    let left: Vec<f32> = inf.squads[0].soldiers.iter().map(|m| m.hp).collect();
    assert_eq!(left, vec![30.0, 31.0, 33.0]);
    // the carry: the man he was is gone from the old squad, the fourth is now the map's soldier 2
    assert_eq!(link.links[0].2, vec![Some(0), Some(1), None, Some(2)]);
    assert_eq!(link.gone, vec![(0, 2)]);
}

#[test]
fn a_man_aboard_or_alone_stays_where_he_is() {
    // Arrange
    let cfg = shipped_config();
    let mut inf = four();
    inf.squads[0].soldiers[1].aboard = Aboard::Tank;
    // Act / Assert: one in the tank's bay does not leave (js moveUnits skips `inside`)
    assert!(go_solo(&mut inf, None, &cfg, (0, 1)).is_none());
    assert_eq!(inf.squads.len(), 1);
    // a squad of one has nobody to leave
    inf.squads[0].soldiers.truncate(1);
    assert!(go_solo(&mut inf, None, &cfg, (0, 0)).is_none());
    assert_eq!(inf.squads.len(), 1);
}
