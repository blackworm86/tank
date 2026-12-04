//! The old Chief's fortress (js/systems/run.js @35266ce, a map with no campaign sector; the director: "parti con la
//! fortezza"): on the map's fortress site the Chief's tank stands at the yard facing the gate (the side toward the
//! start), a machine gunner on each of the four blocks of flats, eight raiders round the yard and two technicals
//! beside it, all tier 3, all holding the fort.
//!
//! As the JS's: every third of the eight is a rocket man, and the four on the towers are machine gunners, each a band
//! of one. The JS's gunners never move; here they hold the fort's short leash.

use bevy::prelude::*;

use super::{Fleet, Spawn, rule};
use crate::{
    config::GameConfig,
    content::data::Content,
    systems::{
        ai::Post,
        combat::Battle,
        infantry::{Infantry, Side},
    },
    world::{
        MapLand, VoxelMap,
        plot::{Site, SiteKind},
    },
};

/// The fortress's places: its yard's middle, the gate's direction (toward the start, on the main axis), the four
/// towers' middles (`buildFortress`: four 7 m blocks, 13 m off the middle on the near side and 6 m on the far).
pub fn layout(f: &Site, start: Option<&Site>) -> (Vec2, Vec2, [Vec2; 4]) {
    let at = Vec2::new(f.x as f32 + 0.5, f.z as f32 + 0.5);
    let (sx, sz) = start.map_or((22, 22), |s| (s.x, s.z));
    let (dx, dz) = (sx - f.x, sz - f.z);
    let gate = if dx.abs() >= dz.abs() { Vec2::new(dx.signum() as f32, 0.0) } else { Vec2::new(0.0, dz.signum() as f32) };
    let mid = |a: i32, c: i32| if a < 0 { c - 13 } else { c + 6 } as f32 + 3.5;
    let towers = [(-1, -1), (1, -1), (-1, 1), (1, 1)].map(|(ax, az)| Vec2::new(mid(ax, f.x), mid(az, f.z)));
    (at, gate, towers)
}

/// Once, when a game with no campaign has its fight: the fortress manned. Does nothing in a campaign (its sectors end
/// in an exit, and the last stand brings the Chief by its waves) or on a map with no fortress.
#[allow(clippy::too_many_arguments)]
pub fn garrison(
    cfg: Res<GameConfig>,
    (campaign, content): (Option<Res<crate::campaign::CampaignRun>>, Option<Res<Content>>),
    land: Option<Res<MapLand>>,
    map: Option<Res<VoxelMap>>,
    inf: Option<ResMut<Infantry>>,
    battle: Option<ResMut<Battle>>,
    mut fleet: ResMut<Fleet>,
    mut done: Local<bool>,
) {
    if *done || campaign.is_some() {
        return;
    }
    let (Some(c), Some(land), Some(map), Some(mut inf), Some(mut b)) = (content, land, map, inf, battle) else { return };
    *done = true;
    let Some(f) = land.sites.iter().find(|s| s.kind == SiteKind::Fortress) else { return };
    let (at, gate, towers) = layout(f, land.sites.iter().find(|s| s.kind == SiteKind::Start));
    let hp = cfg.enemy.hp * (1.0 + rule(&c, "horde", "tier_scale") * 2.0); // tier 3, as the camps' men (`horde_band`)
    let band = |inf: &mut Infantry, b: &mut Battle, centre: Vec2, kinds: &[&str]| -> Option<usize> {
        let n = kinds.len();
        let s = inf.spawn_band(&map, &cfg.infantry, &cfg.role, &cfg.pathing, centre, &cfg.enemy.role, n, hp, Side::Raider).inspect_err(|e| eprintln!("rustline orda: la fortezza non si presidia, {e}")).ok()?;
        super::trades::assign(&cfg.role, inf, s, kinds);
        b.add_band(&cfg.ai, s, n, 3, vec![centre]);
        let bi = b.bands.len() - 1;
        b.bands[bi].post = Post::Fort;
        Some(bi)
    };
    let yard_men: Vec<&str> = (0..8).map(|i| if i % 3 == 2 { "r_rpg" } else { "r_rifle" }).collect();
    let Some(yard) = band(&mut inf, &mut b, at, &yard_men) else { return };
    for t in towers {
        band(&mut inf, &mut b, t, &["r_mg"]);
    }
    let ask = |kind: &str, p: Vec2, spread: f32| Spawn { kind: kind.into(), at: p, spread, tier: 3, band: Some(yard), wps: vec![p, p + gate * 12.0], alert: None, hp_k: 1.0, title: None };
    fleet.ask(ask("boss", at, 3.0));
    fleet.ask(ask("technical", at + Vec2::new(-8.0, 2.0), 3.0));
    fleet.ask(ask("technical", at + Vec2::new(8.0, 2.0), 3.0));
    println!("rustline orda: la fortezza del Capo a {:.0} {:.0}, il cancello verso {:?}: il Capo, 2 tecniche, 8 uomini, 4 sulle torri", at.x, at.y, gate);
}

/// The automatic look at the fortress (a game with no campaign and `RUSTLINE_AUTO_FORT` set to a folder): once the
/// Chief's tank stands, our tank is set 32 m out from the gate facing it, the camera pulled back, and two photos in
/// that folder (`porting-orda-e-fortezza.png` at 5 s, `porting-orda-e-fortezza-fuoco.png` at 14 s); each second the
/// Chief's integrity, the garrison's vehicles and our tank's on the console.
#[allow(clippy::too_many_arguments)]
pub fn auto_fort(
    mut commands: Commands,
    real: Res<Time<Real>>,
    land: Option<Res<MapLand>>,
    fleet: Res<Fleet>,
    battle: Option<Res<Battle>>,
    mut tanks: Query<&mut crate::systems::tank::Tank>,
    mut cams: Query<&mut crate::presentation::camera::RtsCamera>,
    mut st: Local<(u8, f32, u32)>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let Some(dir) = std::env::var_os("RUSTLINE_AUTO_FORT").map(std::path::PathBuf::from) else { return };
    let (Some(land), Ok(mut t)) = (land, tanks.single_mut()) else { return };
    let Some(boss) = fleet.vehs.iter().find(|v| fleet.defs[v.kind].id == "boss") else { return };
    let now = real.elapsed_secs();
    if st.0 == 0 {
        let Some(f) = land.sites.iter().find(|s| s.kind == SiteKind::Fortress) else { return };
        let (at, gate, _) = layout(f, land.sites.iter().find(|s| s.kind == SiteKind::Start));
        t.pos = at + gate * 32.0;
        t.heading = (-gate.x).atan2(-gate.y);
        t.turret_yaw = t.heading;
        t.speed = 0.0;
        for mut c in &mut cams {
            c.dist = 75.0;
        }
        println!("rustline orda: prova fortezza, il carro a 32 m dal cancello, il Capo a {:.0} {:.0}", boss.d.pos.x, boss.d.pos.y);
        (st.0, st.1) = (1, now);
        return;
    }
    if st.0 == 1 && now - st.1 > 1.0 {
        st.1 = now;
        st.2 += 1;
        let garrison: Vec<String> = fleet.vehs.iter().filter(|v| v.hit.alive()).map(|v| format!("{} {:.0} m", fleet.defs[v.kind].id, v.d.pos.distance(t.pos))).collect();
        println!("rustline orda: prova fortezza, {} s: Capo {:.0}/{:.0}, carro {:.0}, mezzi {:?}", st.2, boss.hit.hp, boss.hit.max_hp, battle.as_ref().map_or(0.0, |b| b.tank_hp), garrison);
        for (k, name) in [(5, "porting-orda-e-fortezza.png"), (14, "porting-orda-e-fortezza-fuoco.png")] {
            if st.2 == k {
                let _ = std::fs::create_dir_all(&dir);
                let path = dir.join(name);
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
                println!("rustline orda: screenshot {}", path.display());
            }
        }
        if st.2 >= 14 {
            st.0 = 9;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(kind: SiteKind, x: i32, z: i32) -> Site {
        Site { kind, x, z, cx: 0.0, cz: 0.0, g: 0 }
    }

    #[test]
    fn the_gate_faces_the_start_on_the_main_axis_and_the_towers_stand_round_the_yard() {
        let f = site(SiteKind::Fortress, 200, 180);
        let (at, gate, towers) = layout(&f, Some(&site(SiteKind::Start, 20, 40)));
        assert_eq!(at, Vec2::new(200.5, 180.5));
        assert_eq!(gate, Vec2::new(-1.0, 0.0), "the start lies farther off in x");
        assert_eq!(towers, [Vec2::new(190.5, 170.5), Vec2::new(209.5, 170.5), Vec2::new(190.5, 189.5), Vec2::new(209.5, 189.5)]);
        let (_, gate, _) = layout(&f, Some(&site(SiteKind::Start, 190, 20)));
        assert_eq!(gate, Vec2::new(0.0, -1.0));
    }
}
