//! Phase 6, slice 3: formations (src/systems/formation.rs), from the JS at commit 35266ce (js/systems/formation.js
//! formMarch, bodyOpen, trailPoint, escortPoint, escortAssign, escortPosts, assignPost). On a flat grid with the men
//! set by hand; the shipped values.

use std::path::PathBuf;

use bevy::prelude::*;
use rustline::{
    config::GameConfig,
    systems::{
        combat::Rules,
        formation::{self, Formation, TankAt},
        infantry::{Infantry, OrderKind, Side, Soldier, Squad},
        orders::{self, Command},
        pathing::NavGrid,
    },
};

const DT: f32 = 1.0 / 60.0;
/// The tank, standing, facing +z.
const TANK: TankAt = TankAt { pos: Vec2::new(100.0, 100.0), heading: 0.0, half: 3.0, gun: 0.0 };

fn shipped_config() -> GameConfig {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config/game.toml");
    GameConfig::load(&path).expect("config/game.toml loads")
}

fn rules(cfg: &GameConfig) -> Rules<'_> {
    Rules { combat: &cfg.combat, enemy: &cfg.enemy, ai: &cfg.ai, inf: &cfg.infantry, roles: &cfg.role, pc: &cfg.pathing, tank: &cfg.tank }
}

/// Our squads, each of four men round its point, on a flat 200 m grid.
fn setup(at: &[Vec2]) -> Infantry {
    let four = |c: Vec2| -> Vec<Soldier> {
        [Vec2::ZERO, Vec2::new(1.0, 0.0), Vec2::new(-1.0, 0.0), Vec2::new(0.0, -1.0)].iter().map(|&o| Soldier::new(0, c + o, 1.0, 0.0, 30.0)).collect()
    };
    Infantry { squads: at.iter().map(|&c| Squad::new(Side::Player, four(c))).collect(), nav: NavGrid::flat(200, 1.0), selected: None, links: Default::default() }
}

fn tank_at(cfg: &GameConfig) -> TankAt {
    TankAt { half: cfg.tank.half_length_m, ..TANK }
}

fn go(cfg: &GameConfig, inf: &mut Infantry, s: usize, at: Vec2) {
    let cmd = Command::Ground { kind: OrderKind::Move, at, face: None, quiet: false, append: false };
    orders::give(inf, s, cmd, &rules(cfg), &mut orders::Field::tank(None));
}

/// `secs` of the orders' upkeep and the men walking.
fn march(cfg: &GameConfig, inf: &mut Infantry, secs: f32) {
    let r = rules(cfg);
    for _ in 0..(secs / DT) as usize {
        orders::upkeep(inf, &r, DT);
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
    }
}

/// `secs` of the posts' upkeep and the men walking, the tank standing, from fight second 0.
fn escort(cfg: &GameConfig, inf: &mut Infantry, form: Formation, secs: f32) {
    let tank = tank_at(cfg);
    for k in 0..(secs / DT) as usize {
        formation::escort_upkeep(inf, form, tank, k as f32 * DT, DT, |_| false, |_| false, &cfg.infantry, &cfg.pathing);
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
    }
}

#[test]
fn on_the_march_the_men_keep_a_wedge_round_the_leader() {
    // Arrange: four men side by side, sent 40 m up the map.
    let cfg = shipped_config();
    let mut inf = setup(&[Vec2::new(50.0, 50.0)]);
    go(&cfg, &mut inf, 0, Vec2::new(50.0, 90.0));
    // Act: 3 s on the way.
    march(&cfg, &mut inf, 3.0);
    // Assert: each man near his slot of a wedge a step ahead of the leader (js formMarch; the slots move with him and
    // are set again every march_tick_s, so a man trails his by up to a couple of metres); the fourth, two slots out,
    // wide to the right and behind him, where a man walking to his own place would not be.
    let fc = &cfg.infantry.form;
    let men = &inf.squads[0].soldiers;
    let lead = men[0].pos;
    assert!(lead.y > 55.0 && lead.y < 85.0, "on the way: {lead}");
    let head = lead + Vec2::Y * fc.lead_m;
    for (i, m) in men.iter().enumerate().skip(1) {
        let slot = Formation::Wedge.point(i, fc.gap_m, head, 0.0);
        assert!(m.pos.distance(slot) < 3.0, "man {i} at {} off his slot {slot}", m.pos);
    }
    assert!(men[3].pos.x > lead.x + 3.0 && men[3].pos.y < lead.y - 1.0, "the fourth wide and behind: {} vs {lead}", men[3].pos);
}

#[test]
fn the_leader_holds_back_on_the_march_and_all_but_waits_for_a_man_far_off_his_slot() {
    // Arrange: sent 40 m up the map.
    let cfg = shipped_config();
    let fc = &cfg.infantry.form;
    let mut inf = setup(&[Vec2::new(50.0, 50.0)]);
    go(&cfg, &mut inf, 0, Vec2::new(50.0, 90.0));
    // Act and assert: the first look, all near: the leader at lead_k.
    orders::upkeep(&mut inf, &rules(&cfg), DT);
    assert_eq!(inf.squads[0].soldiers[0].march_k, fc.lead_k);
    // A man 20 m back: the next look, the leader at wait_k.
    inf.squads[0].soldiers[3].pos = Vec2::new(50.0, 30.0);
    orders::upkeep(&mut inf, &rules(&cfg), fc.march_tick_s);
    assert_eq!(inf.squads[0].soldiers[0].march_k, fc.wait_k);
}

#[test]
fn a_man_whose_slot_is_behind_a_wall_files_along_the_leaders_steps() {
    // Arrange: the leader at (50, 50) going up the map, his last steps behind him; a 3 m wall just to his right.
    let cfg = shipped_config();
    let mut inf = setup(&[Vec2::new(50.0, 50.0)]);
    go(&cfg, &mut inf, 0, Vec2::new(50.0, 90.0));
    for z in 40..60 {
        inf.nav.top[51 + 200 * z] = 4.0;
    }
    inf.squads[0].trail = [Vec2::new(50.5, 44.0), Vec2::new(50.5, 47.0)].into();
    for (m, p) in inf.squads[0].soldiers.iter_mut().zip([Vec2::new(50.5, 50.0), Vec2::new(49.5, 46.0), Vec2::new(48.5, 49.0), Vec2::new(49.5, 45.0)]) {
        m.pos = p;
    }
    // Act: one look of the march.
    formation::march(&mut inf, 0, &cfg.infantry, &cfg.pathing);
    // Assert: the man whose wedge slot is over the wall walks to a point on the leader's steps behind him (js
    // trailPoint); the one on the open side to his slot there, abreast of the leader on the left.
    let men = &inf.squads[0].soldiers;
    let filed = men[1].dest.expect("sent");
    assert!((filed.x - 50.5).abs() < 0.3 && filed.y < 50.0, "on the leader's steps: {filed}");
    let open = men[2].dest.expect("sent");
    assert!(open.x < 49.0 && (open.y - 50.0).abs() < 0.5, "his slot on the left: {open}");
}

#[test]
fn seguimi_puts_two_squads_on_two_posts_round_the_tank_and_there_they_stay() {
    // Arrange: two squads 15 m behind the tank, both following.
    let cfg = shipped_config();
    let mut inf = setup(&[Vec2::new(95.0, 85.0), Vec2::new(105.0, 85.0)]);
    for s in 0..2 {
        formation::set_follow(&mut inf, s, true);
    }
    // Act: 10 s, the tank standing.
    escort(&cfg, &mut inf, Formation::Free, 10.0);
    // Assert: squad 1 on the post ahead on the left, squad 2 ahead on the right (js ESCORT_POSTS in order), each man
    // within the cover's reach of it.
    let tank = tank_at(&cfg);
    for (s, j) in [(0, 0), (1, 1)] {
        let post = formation::escort_point(j, 0, tank, Formation::Free, 5, cfg.infantry.radio_range_m, &cfg.infantry.form).at;
        for m in &inf.squads[s].soldiers {
            assert!(m.pos.distance(post) <= cfg.infantry.form.escort_cover_m, "squad {s}: a man at {} from its post {post}", m.pos);
        }
    }
    let p0 = formation::escort_point(0, 0, tank, Formation::Free, 5, cfg.infantry.radio_range_m, &cfg.infantry.form).at;
    assert!(p0.y > tank.pos.y && p0.x > tank.pos.x, "avanti sinistra: ahead, and to +x facing +z ({p0})");
}

#[test]
fn a_post_order_puts_the_squad_there_and_the_others_keep_the_posts_they_hold() {
    // Arrange: two squads following, on posts 0 and 1.
    let cfg = shipped_config();
    let mut inf = setup(&[Vec2::new(95.0, 85.0), Vec2::new(105.0, 85.0)]);
    for s in 0..2 {
        formation::set_follow(&mut inf, s, true);
    }
    // Act: squad 2 to the rear post.
    let said = orders::give(&mut inf, 1, Command::Post { j: 2, n: 5, form: Formation::Free }, &rules(&cfg), &mut orders::Field::tank(None));
    // Assert (js assignPost): squad 2 on post 2, still following; squad 1 keeps post 0.
    assert_eq!(said.as_deref(), Some("Ricevuto, scorta dietro."));
    assert_eq!((inf.squads[1].post, inf.squads[1].follows), (Some(2), true));
    assert_eq!(inf.squads[0].post, Some(0));
    assert_eq!(formation::escort_assign(&inf, 5), vec![(0, 0, 0), (1, 2, 0)]);
}

#[test]
fn any_other_order_ends_seguimi() {
    let cfg = shipped_config();
    let mut inf = setup(&[Vec2::new(95.0, 85.0)]);
    formation::set_follow(&mut inf, 0, true);
    go(&cfg, &mut inf, 0, Vec2::new(60.0, 60.0));
    assert!(!inf.squads[0].follows && inf.squads[0].post.is_none());
}

#[test]
fn in_column_the_posts_trail_behind_the_tank_within_radio_reach() {
    // js escortPoint with a tank formation: slot j + 1 with the tank in slot 0, at least form_gap × 3 apart, the
    // farthest within form_radio_k of the radio's reach.
    let cfg = shipped_config();
    let fc = &cfg.infantry.form;
    let tank = tank_at(&cfg);
    let n = formation::post_count(Formation::Column, 2);
    assert_eq!(n, 5, "five posts at least");
    let gap = (fc.gap_m * 3.0).max(fc.sq_gap_m * (cfg.infantry.radio_range_m * fc.radio_k / (n as f32 * fc.sq_gap_m)).min(1.0));
    for j in 0..n {
        let p = formation::escort_point(j, 0, tank, Formation::Column, n, cfg.infantry.radio_range_m, fc);
        let want = tank.pos - Vec2::Y * (j + 1) as f32 * gap;
        assert!(p.at.distance(want) < 1e-4, "post {j} at {} not {want}", p.at);
        assert_eq!(p.name, format!("colonna {}", j + 1));
    }
}

#[test]
fn at_the_end_of_the_march_a_man_goes_to_his_place_even_after_a_slot_out_of_reach() {
    // Arrange: sent to (50, 60); man 2 was last sent to a march slot walled in 5 m from his place, out of reach (his
    // search for it failed, and a goal near it is not searched for again for a while).
    let cfg = shipped_config();
    let mut inf = setup(&[Vec2::new(50.0, 50.0)]);
    go(&cfg, &mut inf, 0, Vec2::new(50.0, 60.0));
    for (x, z) in (52..60).flat_map(|x| (54..62).map(move |z| (x, z))) {
        if !(54..58).contains(&x) || !(56..60).contains(&z) {
            inf.nav.top[x + 200 * z] = 6.0;
        }
    }
    let place = inf.squads[0].soldiers[1].fdest.expect("his place");
    let nav = inf.nav.clone();
    inf.squads[0].soldiers[1].go_to(&nav, &cfg.pathing, Vec2::new(55.5, 57.5));
    assert!(inf.squads[0].soldiers[1].path.back().is_none_or(|p| p.distance(Vec2::new(55.5, 57.5)) > 1.0), "the slot is out of reach");
    inf.squads[0].soldiers[0].pos = Vec2::new(50.0, 57.0);
    // Act: the leader within join_m of his end: the body breaks.
    formation::march(&mut inf, 0, &cfg.infantry, &cfg.pathing);
    // Assert: man 2 walks to his own place.
    let end = inf.squads[0].soldiers[1].path.back().copied();
    assert!(end.is_some_and(|p| p.distance(place) < 0.5), "his way ends at {end:?}, his place is {place}");
}

#[test]
fn on_seguimi_the_escort_leaves_the_sniper_to_his_own_post() {
    // js formation.js escortPosts: `m.kind === 'sniper'` is busy, his post is his (squads.js sniperUpkeep,
    // crate::systems::tactics); production/porting-gaps/ia-fanteria.md
    let cfg = shipped_config();
    let mut inf = setup(&[Vec2::new(95.0, 85.0)]);
    let sniper = 7;
    inf.squads[0].soldiers[3].role = sniper;
    let start = inf.squads[0].soldiers[3].pos;
    formation::set_follow(&mut inf, 0, true);
    let tank = tank_at(&cfg);
    for k in 0..(10.0 / DT) as usize {
        formation::escort_upkeep(&mut inf, Formation::Free, tank, k as f32 * DT, DT, |_| false, |r| r == sniper, &cfg.infantry, &cfg.pathing);
        inf.walk_all(&cfg.infantry, &cfg.role, &cfg.pathing, |_| 1.0, DT);
    }
    let post = formation::escort_point(0, 0, tank, Formation::Free, 5, cfg.infantry.radio_range_m, &cfg.infantry.form).at;
    assert!(inf.squads[0].soldiers[0].pos.distance(post) <= cfg.infantry.form.escort_cover_m, "the others go to the post");
    assert!(inf.squads[0].soldiers[3].pos.distance(start) < 0.5, "the sniper stays where he is: {}", inf.squads[0].soldiers[3].pos);
}
