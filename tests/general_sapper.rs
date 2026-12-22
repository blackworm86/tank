//! Step G2b of design/ia-generale.md (§2.9), its first part: the Horde's engineers lay mines and bar the road. At
//! quiet only mines; from the alarm on the barrier first. Their spot is on the main road, ahead of where the player
//! was last reported, never near one of ours known nor near another of their works. The rules called alone, on the
//! shipped values.

use std::path::Path;

use bevy::math::{Vec2, Vec3};
use rustline::{
    config::GameConfig,
    horde::sapper::{Work, barrier_props, breach_spot, bridge_blows, bridge_spot, cut_span, first_work, nest_due, next_work, road_spot, work_from, work_spot},
    systems::{
        command::Alert,
        gunnery::blast_crater,
        minefield::{Mine, trips},
    },
    world::{
        bridges::Spans,
        generate_map_with,
        geography::MapPick,
        plot::PropKind,
    },
};

fn cfg() -> GameConfig {
    GameConfig::load(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/config/game.toml"))).expect("config loads")
}

/// A straight main road up the y axis, a point a metre, from y = 0 to y = 199.
fn road() -> Vec<Vec2> {
    (0..200).map(|k| Vec2::new(50.0, k as f32)).collect()
}

#[test]
fn the_shipped_numbers_are_the_designs() {
    // Arrange
    let c = cfg().ai.command;

    // Act / Assert
    assert_eq!((c.eng_mine_s, c.eng_barrier_s), (12.0, 20.0), "a mine in 12 s, a barrier in 20 s");
    assert_eq!((c.eng_mines_carried, c.eng_mines_max), (2, 4), "2 mines carried, 4 a stage");
    assert_eq!(c.eng_mine_clear_m, 40.0, "never within 40 m of one of ours known");
}

#[test]
fn at_quiet_the_engineers_lay_mines_and_from_the_alarm_on_they_bar_the_road_first() {
    // Arrange / Act / Assert
    assert_eq!(next_work(Alert::Quiet, 2, 0, 4, false), Some(Work::Mine), "quiet: a mine, no barrier");
    assert_eq!(next_work(Alert::Quiet, 0, 0, 4, false), None, "no mine left on them: nothing to do at quiet");
    assert_eq!(next_work(Alert::Quiet, 2, 4, 4, false), None, "the stage has its mines");
    for alert in [Alert::Alarm, Alert::Battle, Alert::Crisis] {
        assert_eq!(next_work(alert, 2, 0, 4, false), Some(Work::Barrier), "{alert:?}: the barrier first");
        assert_eq!(next_work(alert, 2, 0, 4, true), Some(Work::Mine), "{alert:?}: then the mines");
        assert_eq!(next_work(alert, 0, 0, 4, true), None, "{alert:?}: nothing left");
    }
}

#[test]
fn the_work_goes_up_the_main_road_ahead_of_the_report_toward_the_exit() {
    // Arrange
    let road = road();
    let report = Vec2::new(52.0, 40.0);
    let exit = Vec2::new(50.0, 199.0);

    // Act
    let at = road_spot(&road, report, exit, 60.0, &[], 40.0, &[], 8.0).expect("a spot on the road");
    let back = road_spot(&road, Vec2::new(50.0, 150.0), Vec2::new(50.0, 0.0), 60.0, &[], 40.0, &[], 8.0).expect("a spot");

    // Assert
    assert_eq!(at, Vec2::new(50.0, 100.0), "60 m up the road from the report, toward the exit");
    assert_eq!(back, Vec2::new(50.0, 90.0), "the other way when the exit lies at the road's other end");
}

#[test]
fn never_near_one_of_ours_known_nor_another_of_their_works_and_none_past_the_road() {
    // Arrange
    let road = road();
    let ours = [Vec2::new(55.0, 100.0)];
    let taken = [Vec2::new(50.0, 141.0)];

    // Act
    let at = road_spot(&road, Vec2::new(50.0, 40.0), Vec2::new(50.0, 199.0), 60.0, &ours, 40.0, &taken, 8.0).expect("a spot");
    let none = road_spot(&road, Vec2::new(50.0, 150.0), Vec2::new(50.0, 199.0), 60.0, &[], 40.0, &[], 8.0);

    // Assert
    assert!(at.distance(ours[0]) >= 40.0 && at.distance(taken[0]) >= 8.0, "clear of ours and of their other work: {at}");
    assert_eq!(at, Vec2::new(50.0, 149.0), "the first point past both");
    assert_eq!(none, None, "60 m on runs past the road's end");
}

#[test]
fn a_narrow_within_reach_is_taken_first_else_the_plain_spot() {
    // Arrange: the report at y = 40, the exit up the road; a ford at y = 130 and another at y = 190
    let road = road();
    let (report, exit) = (Vec2::new(50.0, 40.0), Vec2::new(50.0, 199.0));
    let c = cfg().ai.command;
    let fords = [Vec2::new(51.0, 130.0), Vec2::new(50.0, 190.0)];
    let spot = |chokes: &[Vec2], ours: &[Vec2], taken: &[Vec2]| work_spot(&road, report, exit, 60.0, ours, 40.0, taken, 8.0, chokes, c.eng_choke_m, c.eng_choke_reach_m);

    // Act
    let on_ford = spot(&fords, &[], &[]).expect("a spot");
    let far = work_spot(&road, Vec2::new(50.0, 10.0), exit, 60.0, &[], 40.0, &[], 8.0, &[Vec2::new(50.0, 199.0)], c.eng_choke_m, c.eng_choke_reach_m);
    let next = spot(&fords, &[], &[Vec2::new(50.0, 129.0)]).expect("a spot");
    let none = spot(&[], &[], &[]).expect("a spot");

    // Assert
    assert_eq!((c.eng_choke_m, c.eng_choke_reach_m), (5.0, 120.0), "on a narrow within 5 m; one up to 120 m past the spot");
    assert!(on_ford.distance(fords[0]) <= c.eng_choke_m && on_ford.y < 130.0, "the first ford, its near edge: {on_ford}");
    assert_eq!(far, Some(Vec2::new(50.0, 70.0)), "a narrow 185 m past the spot, beyond the reach: the plain spot 60 m on");
    assert!(next.distance(fords[1]) <= c.eng_choke_m, "the first ford taken: the second, still within reach: {next}");
    assert_eq!(none, Vec2::new(50.0, 100.0), "no narrow: the plain spot 60 m on");
}

#[test]
fn at_quiet_from_their_post_in_a_crisis_from_the_last_structure_else_ahead_of_the_report() {
    // Arrange
    let (home, start, post, exit, report) = (Vec2::new(50.0, 150.0), Vec2::new(50.0, 0.0), Vec2::new(60.0, 180.0), Vec2::new(50.0, 199.0), Vec2::new(50.0, 40.0));

    // Act / Assert
    assert_eq!(work_from(Alert::Quiet, Some(report), home, start, Some(post), exit, 60.0), (home, start, 0.0), "quiet: from their post toward the start");
    assert_eq!(work_from(Alert::Battle, None, home, start, Some(post), exit, 60.0), (home, start, 0.0), "no report: as at quiet");
    for alert in [Alert::Alarm, Alert::Battle] {
        assert_eq!(work_from(alert, Some(report), home, start, Some(post), exit, 60.0), (report, exit, 60.0), "{alert:?}: 60 m ahead of the report");
    }
    assert_eq!(work_from(Alert::Crisis, Some(report), home, start, Some(post), exit, 60.0), (post, report, 0.0), "crisis: the way into the radio post");
    assert_eq!(work_from(Alert::Crisis, Some(report), home, start, None, exit, 60.0), (exit, report, 0.0), "crisis, the post gone: the exit");
}

#[test]
fn the_charge_on_cover_from_level_three_in_battle_the_bridge_in_a_crisis() {
    // Arrange
    let c = cfg().ai.command;
    let (wall, deck) = (Some(Vec2::new(10.0, 10.0)), Some(Vec2::new(50.0, 120.0)));

    // Act / Assert
    assert_eq!((c.eng_breach_level, c.eng_breach_s, c.eng_breach_fuse_s), (3, 6.0, 10.0), "from level 3, 6 s to set, 10 s of fuse");
    assert_eq!((c.eng_bridge_s, c.eng_bridge_blow_m, c.eng_nest_s), (25.0, 80.0, 8.0), "25 s on the bridge, blown with ours within 80 m; a nest in 8 s");
    assert_eq!(first_work(Alert::Battle, 3, 3, wall, None), Some((Work::Breach, wall.unwrap())), "battle, level 3: the charge on the wall");
    assert_eq!(first_work(Alert::Battle, 2, 3, wall, None), None, "level 2: no charge");
    assert_eq!(first_work(Alert::Alarm, 5, 3, wall, deck), None, "the alarm: neither");
    assert_eq!(first_work(Alert::Crisis, 1, 3, wall, deck), Some((Work::Bridge, deck.unwrap())), "a crisis at level 1: the bridge");
    assert_eq!(first_work(Alert::Crisis, 4, 3, wall, deck), Some((Work::Breach, wall.unwrap())), "a crisis at level 4: the wall first");
    assert_eq!(first_work(Alert::Battle, 4, 3, None, deck), None, "battle, no wall of ours known: the road's works");
    assert!(nest_due(Alert::Quiet, None, false), "quiet, no mine left: the nest");
    assert!(!nest_due(Alert::Quiet, Some(Work::Mine), false), "a mine left: the mine first");
    assert!(!nest_due(Alert::Quiet, None, true), "one nest");
    assert!(!nest_due(Alert::Alarm, None, false), "past the quiet: no nest");
}

#[test]
fn the_charge_goes_two_metres_short_of_ours_in_cover_where_they_are_reported() {
    // Arrange: ours reported at two spots; in cover by the far one and by the near one, in the open nowhere counted
    let eng = Vec2::new(0.0, 0.0);
    let known = [Vec2::new(30.0, 0.0), Vec2::new(0.0, 60.0)];
    let in_cover = [Vec2::new(31.0, 0.0), Vec2::new(0.0, 62.0)];

    // Act
    let at = breach_spot(eng, &known, &in_cover, 4.0, 2.0).expect("a wall");
    let far = breach_spot(eng, &known[1..], &in_cover, 4.0, 2.0).expect("a wall");
    let none = breach_spot(eng, &known, &[Vec2::new(40.0, 0.0)], 4.0, 2.0);

    // Assert
    assert!(at.distance(Vec2::new(29.0, 0.0)) < 1e-4, "2 m short of the man in cover nearest the engineer, on his side: {at}");
    assert!(far.distance(Vec2::new(0.0, 60.0)) < 1e-4, "the other report: {far}");
    assert_eq!(none, None, "nobody of ours in cover within 4 m of a report");
}

#[test]
fn the_bridge_of_the_players_way_blows_with_ours_near_never_with_the_tank_on_it() {
    // Arrange: a bridge at y = 120 on the road, another off it
    let road = road();
    let bridges = [Vec2::new(90.0, 60.0), Vec2::new(50.5, 120.0)];

    // Act
    let at = bridge_spot(&road, Vec2::new(50.0, 40.0), Vec2::new(50.0, 199.0), &bridges, 5.0);
    let behind = bridge_spot(&road, Vec2::new(50.0, 150.0), Vec2::new(50.0, 199.0), &bridges, 5.0);

    // Assert
    assert_eq!(at, Some(bridges[1]), "the bridge on the road between the report and the exit");
    assert_eq!(behind, None, "a bridge behind the player is not on his way");
    let deck = bridges[1];
    assert!(bridge_blows(deck, 10.0, &[Vec2::new(50.0, 50.0)], Vec2::new(50.0, 30.0), 80.0), "ours reported 70 m off: it blows");
    assert!(!bridge_blows(deck, 10.0, &[Vec2::new(50.0, 30.0)], Vec2::new(50.0, 20.0), 80.0), "ours 90 m off: it waits");
    assert!(!bridge_blows(deck, 10.0, &[Vec2::new(50.0, 110.0)], Vec2::new(50.0, 115.0), 80.0), "the tank on the deck: never");
}

#[test]
fn the_bridge_charge_cuts_the_span_nearest_the_decks_middle_and_it_comes_down() {
    // Arrange: a wooden bridge (a slow river across a plain) and a concrete one (a valley's river), their spans counted
    let cfg = cfg();
    for (biome, layout, geo, kind, seed) in [("desert", "rural", "plateau", "plain_river", 1), ("forest", "rural", "river", "valley_river", 4)] {
        let pick = MapPick { kind: Some(kind.into()), ..MapPick::from_ids(Some(biome), Some(layout), Some(geo), Some("open"), None).expect("pick") };
        let (mut m, land) = generate_map_with(&cfg, seed, &pick).expect("the map generates");
        let br = *land.bridges.first().expect("a bridge");
        let mut watch = Spans::default();
        watch.check(&mut m, 0.0, cfg.build.bridge_rubble as f32);
        let mid = Vec2::from(br.mid());
        let at = Vec3::new(mid.x, m.height_at(mid.x, mid.y) + 0.5, mid.y);

        // Act: the Horde's charge as the game blows it (the span cut, then the blast), the spans checked as the game does
        let cut = cut_span(&mut m, mid, cfg.world.skip_boxes_per_commit);
        let mut gone = Vec::new();
        blast_crater(&mut m, &cfg.damage, at, cfg.ai.command.eng_bridge_kg, &mut gone);
        m.world.commit(cfg.world.skip_boxes_per_commit);
        let fell = watch.check(&mut m, cfg.build.bridge_down as f32, cfg.build.bridge_rubble as f32);

        // Assert
        assert!(cut > 1000, "{biome} {kind}: the span's voxels cut ({cut})");
        assert!(fell >= 1, "{biome} {kind}: a span of its {:?} bridge down", br.kind);
    }
}

#[test]
fn a_barrier_is_two_hedgehogs_across_the_road() {
    // Arrange
    let at = Vec2::new(50.0, 100.0);

    // Act
    let [a, b] = barrier_props(at, Vec2::new(0.0, 1.0), 3.0);

    // Assert
    assert_eq!((a.kind, b.kind), (PropKind::Hedgehog, PropKind::Hedgehog));
    let (pa, pb) = (Vec2::new(a.at[0] as f32, a.at[2] as f32), Vec2::new(b.at[0] as f32, b.at[2] as f32));
    assert!((pa - pb).y.abs() < 1e-4 && (pa - pb).x.abs() > 3.0, "side by side across a road running along y: {pa} {pb}");
    assert!(((pa + pb) * 0.5).distance(at) < 1e-4, "centred on the spot");
    assert_eq!((a.at[1], b.at[1]), (3.0, 3.0), "on the ground");
}

#[test]
fn the_hordes_mine_is_anti_tank_unseen_and_only_our_hull_sets_it_off() {
    // Arrange
    let m = Mine::laid(Vec2::new(10.0, 20.0));
    let c = cfg().minefield;

    // Act / Assert
    assert!(m.anti_tank && !m.seen && !m.ours && !m.dead);
    assert!(trips(&c, m.anti_tank, true, 1.0), "our hull on it goes off");
    assert!(!trips(&c, m.anti_tank, false, 0.1), "a man on it does not");
    assert_eq!((c.tank_spot_m, c.tank_slow_m_s), (6.0, 1.5), "the tank at a walk sees it at 6 m");
}
