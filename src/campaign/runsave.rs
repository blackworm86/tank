//! The saved run (js/systems/runsave.js @35266ce, iteration 155).
//!
//! The director: "aggiungi l'opzione di salvare la run in corso; se ne inizio una nuova, la vecchia si perde". One saved
//! run, written at two checkpoints: entering a sector, and reaching the campaign map. It holds what crosses between
//! sectors (the campaign, the carry, the dice). A sector is rebuilt from its seed, so a run resumed mid-sector starts
//! that sector again from its entry. A new run overwrites the save; the run's end (won or lost) wipes it.
//!
//! The JS kept it in the browser's storage; the game keeps it in a TOML file (`saves/run.toml` beside `config/`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{region::Camp, run::Carry};

/// The save's version: 2, the campaign is a region (a version-1 save cannot be resumed).
pub const SAVE_VERSION: u32 = 2;

/// Where a save was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SaveAt {
    /// At a sector's entry: resumed, the sector starts again from its entry.
    Sector,
    /// On the campaign map, the next sector still to pick.
    Map,
}

/// One line's worth of the save, for the title (`sum`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SaveSum {
    /// The stage number.
    pub sector: u32,
    /// The hull.
    pub hull: String,
    /// Scrap.
    pub scrap: i64,
    /// Men in the squads.
    pub men: u32,
    /// Where it was written.
    pub at: SaveAt,
}

/// The saved run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunSave {
    /// [`SAVE_VERSION`].
    pub v: u32,
    /// Where it was written.
    pub at: SaveAt,
    /// When, seconds since 1970.
    pub when: u64,
    /// The sector the save was written in (`Sector`) or just left (`Map`).
    pub node: usize,
    /// The game seconds of the sectors before this one.
    pub carry_t: f64,
    /// The hull picked.
    pub hull: String,
    /// The campaign.
    pub camp: Camp,
    /// What crosses into the sector (`Sector`: what came in; `Map`: what came out).
    pub carry: Option<Carry>,
    /// One line's worth of it.
    pub sum: SaveSum,
}

impl RunSave {
    /// The seed of the sector's map: one per sector of the campaign, so a sector is the same map each time it is
    /// entered from its entry.
    pub fn sector_seed(&self) -> u64 {
        sector_seed(self.camp.seed, self.node)
    }

    /// One line about the save for the title (`runSaveLine`): stage, where, hull, scrap, men.
    pub fn line(&self) -> String {
        let s = &self.sum;
        format!(
            "Tappa {}{} · {} · {} rottami · {} uomini",
            s.sector,
            if s.at == SaveAt::Map { " (mappa della campagna)" } else { "" },
            s.hull,
            s.scrap,
            s.men
        )
    }
}

/// The seed of sector `node`'s map in the campaign of seed `camp_seed`.
pub fn sector_seed(camp_seed: u32, node: usize) -> u64 {
    (u64::from(camp_seed) << 16 ^ node as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1
}

/// The save file in the game's folder `root`.
pub fn save_path(root: &Path) -> PathBuf {
    root.join("saves").join("run.toml")
}

/// Writes the save at `path` (its folder made if needed). A save that cannot be written is said, not fatal: the run
/// goes on unsaved, as the JS in a private window.
pub fn write_save(path: &Path, r: &RunSave) -> Result<(), String> {
    let text = toml::to_string(r).map_err(|e| format!("il salvataggio non si scrive: {e}"))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The save at `path`, if there is one of [`SAVE_VERSION`] (`loadRunSave`); an old or broken one reads as none.
pub fn load_save(path: &Path) -> Option<RunSave> {
    let text = std::fs::read_to_string(path).ok()?;
    let r: RunSave = toml::from_str(&text).ok()?;
    (r.v == SAVE_VERSION).then_some(r)
}

/// Whether the file at `path` is a save this game cannot resume (`oldRunSave`): the title says so.
pub fn old_save(path: &Path) -> bool {
    path.is_file() && load_save(path).is_none()
}

/// Wipes the save (the run ended).
pub fn clear_save(path: &Path) {
    let _ = std::fs::remove_file(path);
}

/// Seconds since 1970, now.
pub fn now_s() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::catalog::tests::base;

    fn save(at: SaveAt) -> RunSave {
        let camp = Camp::new(&base(), 77);
        RunSave {
            v: SAVE_VERSION,
            at,
            when: 1_764_000_000,
            node: 0,
            carry_t: 0.0,
            hull: "apc".into(),
            camp,
            carry: Some(Carry { hp: 0.8, scrap: 55, kills: 3, camps: 1, ..Carry::default() }),
            sum: SaveSum { sector: 1, hull: "apc".into(), scrap: 55, men: 4, at },
        }
    }

    #[test]
    fn a_save_reads_back_as_it_was_written() {
        let dir = std::env::temp_dir().join(format!("rustline_save_test_{}", std::process::id()));
        let path = dir.join("run.toml");
        let r = save(SaveAt::Map);
        write_save(&path, &r).unwrap();
        assert_eq!(load_save(&path), Some(r));
        clear_save(&path);
        assert_eq!(load_save(&path), None, "the run's end wipes it");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_old_save_is_not_resumed_and_says_so() {
        let dir = std::env::temp_dir().join(format!("rustline_save_old_{}", std::process::id()));
        let path = dir.join("run.toml");
        let mut r = save(SaveAt::Sector);
        r.v = 1;
        write_save(&path, &r).unwrap();
        assert!(load_save(&path).is_none());
        assert!(old_save(&path));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn each_sector_has_its_own_map_seed() {
        assert_ne!(sector_seed(5, 1), sector_seed(5, 2));
        assert_ne!(sector_seed(5, 1), sector_seed(6, 1));
        assert_eq!(sector_seed(5, 1), sector_seed(5, 1));
        assert!(save(SaveAt::Map).line().contains("Tappa 1 (mappa della campagna)"));
    }
}
