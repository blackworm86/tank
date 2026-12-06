//! The content layer (contenuti): data entries with their behaviours. "A content is an entry" and "the core does not
//! know the contents" hold here as in the JS prototype (docs/architecture/rustline-modular-plan.md).
//!
//! - [`data`]: the packs of `data/` (ADR-0002), added up into one [`data::Content`] and checked against the schema.
//! - [`rules_map`]: where each rule the port moved to `data/` comes from (D3).
//! - P2: the tank's rounds ([`shells`]), built from `round.<id>` of `data/` ([`rules_map::shells`]).

pub mod data;
pub mod rules_map;
pub mod shells;

use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};

use bevy::prelude::*;

/// Where the data were read from, and how often to look whether they changed (ADR-0002 §5: in development they reload
/// with the game open). Without it the data never reload.
#[derive(Resource, Clone, Debug)]
pub struct DataWatch {
    /// The `data/` folder.
    pub dir: PathBuf,
    /// The values file: on a good reload the config is read again with the new rules.
    pub config: Option<PathBuf>,
    /// Real seconds between two looks.
    pub every_s: f32,
    /// The newest file time and the file count at the last look.
    pub stamp: Option<(SystemTime, usize)>,
    /// Real seconds since the last look.
    pub since_s: f32,
}

impl DataWatch {
    /// A watch on `dir`, looking every `every_s` seconds; the stamp is taken now, so the first reload comes with the
    /// first change.
    pub fn new(dir: &Path, config: Option<&Path>, every_s: f32) -> Self {
        Self { dir: dir.to_path_buf(), config: config.map(Path::to_path_buf), every_s, stamp: stamp(dir), since_s: 0.0 }
    }
}

/// The newest modification time under `dir` and how many files it holds: a change, an added or a removed file
/// changes it.
pub fn stamp(dir: &Path) -> Option<(SystemTime, usize)> {
    let mut newest = SystemTime::UNIX_EPOCH;
    let mut n = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).ok()?.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if let Ok(t) = e.metadata().and_then(|m| m.modified()) {
                newest = newest.max(t);
                n += 1;
            }
        }
    }
    Some((newest, n))
}

/// The last reload that failed: its errors, until good data come (the game keeps the good version meanwhile).
#[derive(Resource, Clone, Debug, Default)]
pub struct DataProblem(pub Option<String>);

/// The content layer: with a [`DataWatch`] (development builds, the `dev` feature), the data reload when they change.
///
/// ```
/// let mut app = bevy::prelude::App::new();
/// app.add_plugins(rustline::content::ContentPlugin);
/// ```
pub struct ContentPlugin;

impl Plugin for ContentPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DataProblem>().add_systems(Update, reload_data.run_if(resource_exists::<DataWatch>));
    }
}

/// Every `every_s` real seconds: if a file under `data/` changed, the data are read and checked again, and the config
/// with them; good, they replace the content and the config, so a rule changed by hand plays at once; wrong, both stay
/// as they were and the errors are printed and kept in [`DataProblem`].
pub fn reload_data(
    time: Res<Time<Real>>,
    mut watch: ResMut<DataWatch>,
    mut problem: ResMut<DataProblem>,
    old: Option<Res<crate::config::GameConfig>>,
    mut commands: Commands,
) {
    watch.since_s += time.delta_secs();
    if watch.since_s < watch.every_s {
        return;
    }
    watch.since_s = 0.0;
    let now = stamp(&watch.dir);
    if now == watch.stamp {
        return;
    }
    watch.stamp = now;
    let loaded = data::load(&watch.dir).map_err(|r| r.to_string()).and_then(|(c, r)| {
        let Some(path) = &watch.config else { return Ok((c, r, None)) };
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let cfg = crate::config::GameConfig::from_toml_str(&text, &path.display().to_string(), &c).and_then(|g| g.with_orders(path)).map_err(|e| e.to_string())?;
        Ok((c, r, Some(cfg)))
    });
    match loaded {
        Ok((c, r, cfg)) => {
            println!("rustline dati: ricaricati, {} ({} avvisi)", c.counts(), r.warnings.len());
            commands.insert_resource(c);
            if let Some(cfg) = cfg {
                if old.is_some_and(|o| *o != cfg) {
                    println!("rustline dati: le regole in gioco cambiano");
                }
                commands.insert_resource(cfg);
            }
            problem.0 = None;
        }
        Err(e) => {
            eprintln!("rustline dati: i dati nuovi sono sbagliati, resta la versione buona:\n{e}");
            problem.0 = Some(e);
        }
    }
}
