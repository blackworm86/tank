//! A hull's own wreck (design/ratti-nuove-unita.md §5: the Rats' `ratti_<id>_distrutto.glb`): when our tank dies, a hull
//! with a wreck in `tank_model.wrecks` shows it where it stood, in place of its whole model; a hull without one blows
//! up as before (vehicle_model.rs `blast`). The wreck goes when the tank is whole again (a new stage).

use bevy::prelude::*;

use crate::{
    config::GameConfig,
    presentation::{
        tank_view::TankModel,
        vehicle_model::{VehicleModels, build_vehicle_models, spawn_unit},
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
        app.add_systems(Update, (ask_wreck, show_wreck.after(build_vehicle_models)).chain());
    }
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
    let (Some(parts), Some(mat)) = (models.built.get(path), models.material.clone()) else { return };
    let s = cfg.tank_model.model_scale.max(1e-3);
    let root = commands.spawn((HullWreck, Transform { translation: at.translation, rotation: at.rotation, scale: Vec3::splat(s) }, Visibility::default())).id();
    spawn_unit(&mut commands, root, parts, &mat, ());
    *vis = Visibility::Hidden;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_hull_with_a_wreck_named_has_one() {
        let mut cfg = GameConfig::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("config/game.toml")).unwrap();
        assert_eq!(wreck_path(&cfg, "mech").map(String::as_str), Some("models/ratti_mech_distrutto.glb"));
        assert_eq!(wreck_path(&cfg, "light"), None);
        cfg.tank_model.wrecks.insert("light".into(), String::new());
        assert_eq!(wreck_path(&cfg, "light"), None, "an empty path is none");
    }
}
