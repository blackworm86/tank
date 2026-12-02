//! The content layer (contenuti): data entries with their behaviours. "A content is an entry" and "the core does not
//! know the contents" hold here as in the JS prototype (docs/architecture/rustline-modular-plan.md).
//!
//! - [`data`]: the packs of `data/` (ADR-0002), added up into one [`data::Content`] and checked against the schema.
//! - P2: the tank's rounds ([`shells`]), read from `[[shell]]` of config/game.toml (they move to `data/` with D3).

pub mod data;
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
    pub fn new(dir: &Path, every_s: f32) -> Self {
        Self { dir: dir.to_path_buf(), every_s, stamp: stamp(dir), since_s: 0.0 }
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

/// Every `every_s` real seconds: if a file under `data/` changed, the data are read and checked again; good, they
/// replace the content; wrong, the content stays as it was and the errors are printed and kept in [`DataProblem`].
pub fn reload_data(
    time: Res<Time<Real>>,
    mut watch: ResMut<DataWatch>,
    mut problem: ResMut<DataProblem>,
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
    match data::load(&watch.dir) {
        Ok((c, r)) => {
            println!("rustline dati: ricaricati, {} ({} avvisi)", c.counts(), r.warnings.len());
            commands.insert_resource(c);
            problem.0 = None;
        }
        Err(r) => {
            eprintln!("rustline dati: i dati nuovi sono sbagliati, resta la versione buona:\n{r}");
            problem.0 = Some(r.to_string());
        }
    }
}
