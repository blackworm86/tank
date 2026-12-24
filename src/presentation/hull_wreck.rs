//! A hull's own wreck (design/ratti-nuove-unita.md §5: the Rats' `ratti_<id>_distrutto.glb`): when our tank dies, a hull
//! with a wreck in `tank_model.wrecks` shows it where it stood, in place of its whole model; a hull without one blows
//! up as before (vehicle_model.rs `blast`). The wreck goes when the tank is whole again (a new stage).

use bevy::prelude::*;

use crate::{
    config::GameConfig,
    presentation::{
        tank_view::TankModel,
        vehicle_model::{VehicleModels, VehicleParts, build_vehicle_models, spawn_unit},
    },
    systems::{combat::Battle, hull::HullPick},
};

/// The wreck of our tank on the stage.
#[derive(Component)]
pub struct HullWreck;

/// The wreck asked for with the models and shown when the tank dies.
pub struct HullWreckPlugin;

impl Plugin for HullWreckPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (ask_wreck, show_wreck.after(build_vehicle_models)).chain()).add_systems(Update, wreck_demo.before(show_wreck));
    }
}

/// The wreck's proof (`RUSTLINE_WRECK_DEMO=<frame>`, the evidence of production/qa/evidence): at that frame the tank
/// takes a hit of all its integrity, as an enemy's would take it, and the wreck shows in its place.
fn wreck_demo(mut n: Local<u32>, battle: Option<ResMut<Battle>>) {
    let Some(f) = std::env::var("RUSTLINE_WRECK_DEMO").ok().and_then(|v| v.parse::<u32>().ok()) else { return };
    *n += 1;
    if *n != f {
        return;
    }
    let Some(mut b) = battle else { return };
    let hp = b.tank_hp;
    let k = b.hull_aid.taken_k.max(1e-3);
    let lost = b.hurt_tank(hp / k + 1.0);
    println!("rustline relitto: colpo di {lost:.0} al fotogramma {f}, integrità {:.0}", b.tank_hp);
}

/// The wreck's model of the hull picked, if it has one.
pub fn wreck_path<'a>(cfg: &'a GameConfig, hull: &str) -> Option<&'a String> {
    cfg.tank_model.wrecks.get(hull).filter(|p| !p.is_empty())
}

/// Asks for the wreck's model once, with the others (`VehicleModels`).
fn ask_wreck(cfg: Res<GameConfig>, pick: Option<Res<HullPick>>, server: Option<Res<AssetServer>>, models: Option<ResMut<VehicleModels>>) {
    let (Some(pick), Some(server), Some(mut models)) = (pick, server, models) else { return };
    let Some(path) = wreck_path(&cfg, &pick.0) else { return };
    if !models.asked.contains_key(path) {
        models.asked.insert(path.clone(), server.load(path.clone()));
    }
}

/// The tank dead: its whole model hidden and the wreck in its place, at the model's scale; whole again: the wreck gone
/// and the model back.
#[allow(clippy::type_complexity)]
fn show_wreck(
    mut commands: Commands,
    cfg: Res<GameConfig>,
    pick: Option<Res<HullPick>>,
    battle: Option<Res<Battle>>,
    models: Option<Res<VehicleModels>>,
    mut tanks: Query<(&Transform, &mut Visibility), (With<TankModel>, Without<HullWreck>)>,
    wrecks: Query<Entity, With<HullWreck>>,
) {
    let (Some(pick), Some(battle), Some(models)) = (pick, battle, models) else { return };
    let Some(path) = wreck_path(&cfg, &pick.0) else { return };
    let Ok((at, mut vis)) = tanks.single_mut() else { return };
    if battle.tank_hp > 0.0 {
        if !wrecks.is_empty() {
            for e in &wrecks {
                commands.entity(e).despawn();
            }
            *vis = Visibility::Inherited;
        }
        return;
    }
    if !wrecks.is_empty() {
        return;
    }
    let (Some(parts), Some(mat)) = (wreck_parts(&models, path), models.material.clone()) else { return };
    let s = cfg.tank_model.model_scale.max(1e-3);
    let root = commands.spawn((HullWreck, Transform { translation: at.translation, rotation: at.rotation, scale: Vec3::splat(s) }, Visibility::default())).id();
    spawn_unit(&mut commands, root, parts, &mat, ());
    *vis = Visibility::Hidden;
    println!("rustline relitto: {path} a ({:.1}, {:.1}), nei colori del giocatore: {}", at.translation.x, at.translation.z, models.players.contains_key(path));
}

/// The player's wreck's parts: in the player's colours when the model has the Rats' (the director, 2026-12-24: «se
/// sono usati dal giocatore, abbiano i colori del giocatore, non dei ratti!»), as built otherwise.
fn wreck_parts<'a>(models: &'a VehicleModels, path: &str) -> Option<&'a VehicleParts> {
    models.for_player(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_players_wreck_is_drawn_in_the_players_colours() {
        let path = "models/ratti_mech_distrutto.glb";
        let mut models = VehicleModels::default();
        models.built.insert(path.into(), VehicleParts { shoe_half: 1.0, ..default() });
        assert_eq!(wreck_parts(&models, path).map(|p| p.shoe_half), Some(1.0), "a model without the Rats' paint as built");
        models.players.insert(path.into(), VehicleParts { shoe_half: 2.0, ..default() });
        assert_eq!(wreck_parts(&models, path).map(|p| p.shoe_half), Some(2.0), "the Rats' wreck in the player's colours");
    }

    #[test]
    fn only_a_hull_with_a_wreck_named_has_one() {
        let mut cfg = GameConfig::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).unwrap();
        assert_eq!(wreck_path(&cfg, "mech").map(String::as_str), Some("models/ratti_mech_distrutto.glb"));
        assert_eq!(wreck_path(&cfg, "light"), None);
        cfg.tank_model.wrecks.insert("light".into(), String::new());
        assert_eq!(wreck_path(&cfg, "light"), None, "an empty path is none");
    }
}
