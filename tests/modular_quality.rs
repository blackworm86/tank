//! The maps of modules measured (step M1, reports/Mappe tattiche modulari procedurali.md): the gates of
//! src/world/quality.rs on the stages of `--moduli` as built, before any retry. The report over many seeds is the
//! ignored test: `cargo test --profile fast --test modular_quality -- --ignored --nocapture` (`QUALITY_SEEDS` sets
//! the count).

use std::path::PathBuf;

use rustline::{
    config::GameConfig,
    world::{
        modular::{self, ModCfg},
        quality,
    },
};

#[test]
#[ignore = "the report over the seeds: run by hand"]
fn the_report_over_the_seeds_counts_the_stages_the_gates_turn_down() {
    // Arrange
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = GameConfig::load(&root.join("config/game.toml")).expect("config");
    let mut mc: ModCfg = toml::from_str(&std::fs::read_to_string(root.join("config/modules.toml")).expect("modules.toml")).expect("parses");
    // `QUALITY_LOOK` measures every seed under one look (verde, deserto, allagato, montagna)
    mc.force_look = std::env::var("QUALITY_LOOK").ok();
    // `QUALITY_LAYOUT` one mountain impianto (0 altura, 1 passo, 2 diga)
    if let (Some(k), Some(m)) = (std::env::var("QUALITY_LAYOUT").ok().and_then(|v| v.parse().ok()), mc.mountain.as_mut()) {
        m.force_layout = Some(k);
    }
    // `QUALITY_DESERT` one desert impianto (0 dune, 1 mese, 2 uadi, 3 oasi)
    if let (Some(k), Some(d)) = (std::env::var("QUALITY_DESERT").ok().and_then(|v| v.parse().ok()), mc.desert.as_mut()) {
        d.force_layout = Some(k);
    }
    // `QUALITY_CAMPAGNA` one countryside impianto (0 bocage, 1 campi e fiume, 2 cascina a corte)
    if let (Some(k), Some(b)) = (std::env::var("QUALITY_CAMPAGNA").ok().and_then(|v| v.parse().ok()), mc.campagna.as_mut()) {
        b.force_layout = Some(k);
    }
    let count: u32 = std::env::var("QUALITY_SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(30);
    let hull = modular::gate_hull(&cfg);
    println!("seme | carro | senza ciascun attraversamento | obiettivi a piedi | scoperto m (dove) | sulla strada | ms");
    // Act: each seed built without the gates and measured by them
    let mut failed = 0;
    for seed in 1..=count {
        let t = std::time::Instant::now();
        let (map, land) = modular::build(&cfg, &mc, seed, &mut |_| {}).expect("the stage generates");
        let (cuts, goals) = modular::gate_marks(&mc, seed, &land);
        let g = quality::gates(&map, &land, &cfg.pathing, &cfg.quality, &hull, &cuts, &goals);
        let ms = t.elapsed().as_millis();
        // the gates the game turns a stage down for, the rises' tops reached included
        let fail = modular::gate_failures(&cfg, &mc, seed, &map, &land);
        let lay = modular::plan(&mc, u64::from(seed));
        let at = |v: Option<bevy::math::Vec2>| v.map_or("-".to_owned(), |v| format!("{:.0},{:.0}", v.x, v.y));
        let pois = format!(
            "D{} R{} B{} C{} | {}{}{}",
            at(lay.depot),
            at(lay.wreck),
            at(lay.checkpoint.map(|c| c.0)),
            at(lay.camp),
            if lay.stone { "pietra " } else if lay.ford_at.is_some() { "guado " } else { "" },
            if lay.fallen_at.is_some() { "crollato " } else { "" },
            if lay.foot_at.is_some() { "passerella " } else { "" }
        ) + &format!(
            "{}{}{}",
            if lay.branch.is_empty() { "" } else if lay.branch_deep { "ramo " } else if lay.stones_at.is_some() { "ruscello+pietre " } else { "ruscello " },
            if lay.pond.is_some() { "stagno " } else { "" },
            if lay.canal.is_some() { "canale" } else { "" }
        );
        // M7: how deep the dam's flood stands over the camp
        let flood = lay.mount.as_ref().and_then(|m| m.dam.as_ref()).map_or(String::new(), |dm| {
            let n = lay.side;
            let (hf, wt) = (&land.land.hf, &land.land.wt);
            let held = |i: usize| {
                let p = bevy::math::Vec2::new((i % n) as f32 + 0.5, (i / n) as f32 + 0.5);
                wt[i] >= 0.0 || dm.across(p) >= 0.0 && p.distance(dm.lake) < dm.r + 6.0
            };
            let camp = lay.camp.map_or(0, |c| c.x as usize + n * c.y as usize);
            let vol: f32 = (0..n * n).filter(|&i| wt[i] >= 0.0).map(|i| wt[i] - hf[i]).sum();
            match rustline::world::mountain::flood_pour(hf, wt, n, dm.ledge, &held) {
                Some((l, under)) => format!(" lago {vol:.0} m3, piena {:.2} m sul campo su {} m2", l - hf[camp], under.iter().filter(|u| **u).count()),
                None => format!(" lago {vol:.0} m3, piena dispersa"),
            }
        });
        failed += usize::from(!fail.is_empty());
        println!(
            "{seed} {pois}{flood} | {} | {:?} | {}/{} | {:.0} {:?} | {} | {ms} {}",
            g.hull_reach,
            g.hull_without,
            g.foot_goals.iter().filter(|x| **x).count(),
            g.foot_goals.len(),
            g.open_run_m,
            g.open_run_at.map(|v| v as i32),
            g.on_road,
            fail.join("; ")
        );
        // what stands on a carriageway, by the name of the zone it was built as (one cell is four voxels)
        for c in quality::road_things(&map, &land).into_iter().take(if g.on_road > 0 { usize::MAX } else { 0 }) {
            let per = 4;
            let names: Vec<&str> = map.zones.iter().filter(|z| z.lo[0] <= (c[0] + 1) * per && z.hi[0] >= c[0] * per && z.lo[2] <= (c[1] + 1) * per && z.hi[2] >= c[1] * per).map(|z| z.name.as_str()).collect();
            println!("   sulla strada: ({}, {}) {}", c[0], c[1], names.join(", "));
        }
    }
    // Assert: the report is a count; the gates themselves are tested in src/world/modular.rs
    println!("scartate {failed} su {count}");
    assert!(failed as u32 <= count);
}

