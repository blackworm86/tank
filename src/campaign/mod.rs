//! The campaign (porting P7-P8, production/porting-plan.md): the JS prototype's campaign layer, translated near
//! literally from `prototypes/rustline-commander/js/` at commit 35266ce (the JS is frozen there, js-freeze).
//!
//! - [`region`]: the region of sectors, its roads, the Horde's front, the SITREP (js/campaign.js).
//! - [`territory`]: the factions' zones, settlements, strength, ambitions, wars and deeds (js/systems/territory.js).
//! - [`run`] and [`runsave`]: what crosses between sectors, and the saved run (js/systems/run.js, runsave.js).
//! - [`screen`]: the campaign screen, the SITREP line in a sector.
//!
//! **How a run goes** (as the JS: "a sector is rebuilt from its seed"). `--run` reads the save: none, a new campaign
//! starts in its first sector; at a sector's entry, that sector is played again from its entry; on the campaign map,
//! the map opens over the sector just left. Every sector is its own process: entering one writes the save and starts
//! the game again on that sector's seed, so the world, the tank and the mission are built fresh as they always are.
//! Leaving by the exit carries the tank, the scrap and the men in radio reach to the campaign map; losing the tank
//! wipes the save.

pub mod barracks;
pub mod catalog;
pub mod dice;
pub mod economy;
pub mod region;
pub mod run;
pub mod runsave;
pub mod screen;
pub mod territory;

use std::path::{Path, PathBuf};

use bevy::prelude::*;

use crate::{
    config::GameConfig,
    content::data::Content,
    core::{Cli, GameSeed},
    systems::{
        combat::Battle,
        infantry::{Infantry, Side},
        mission::{Mission, Outcome},
        tank::Tank,
    },
};
use catalog::{Catalog, REGION_RULES};
use region::{Camp, Travel};
use run::{Carry, CarryMan, SectorResult};
use runsave::{RunSave, SAVE_VERSION, SaveAt, SaveSum};

/// The campaign screen: shut (playing the sector), open to pick the next road, or open to look (G, the game paused).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenMode {
    /// Playing the sector.
    Shut,
    /// After the exit: the next road to pick.
    Travel,
    /// Opened from a sector with G, to look at, not to travel (iteration 161).
    View,
}

/// The campaign run in this process: the catalog, the save and where it is kept, the sector being played.
#[derive(Resource, Clone, Debug)]
pub struct CampaignRun {
    /// What the campaign reads from `data/`.
    pub cat: Catalog,
    /// The save file.
    pub path: PathBuf,
    /// The run as saved: the campaign and what came into this sector (or out of it, on the map).
    pub save: RunSave,
    /// The automatic run's folder (`--campaign`): no new process, screenshots instead.
    pub auto: Option<PathBuf>,
    /// The screen.
    pub screen: ScreenMode,
    /// The screen must be drawn again.
    pub dirty: bool,
    /// The line under the title (`state.campMsg`).
    pub msg: String,
    /// Scrap entering this sector: [`economy::Scrap`] starts from it.
    pub scrap: i64,
    /// Raiders killed so far that have paid their scrap.
    pub kills_paid: u32,
    /// The Horde's clock: seconds before its hunters find the tank (`hordeT`).
    pub horde_t: f64,
    /// The carried integrity is on the tank; the sector was left; the run ended.
    pub hp_set: bool,
    /// See `hp_set`.
    pub departed: bool,
    /// See `hp_set`.
    pub ended: bool,
    /// A sector to enter in a new process (play) or here (the automatic run).
    pub enter: Option<usize>,
}

impl CampaignRun {
    /// The campaign.
    pub fn camp(&self) -> &Camp {
        &self.save.camp
    }

    /// What came into this sector, or out of the last one on the map.
    pub fn carry(&self) -> Carry {
        self.save.carry.clone().unwrap_or_else(|| Carry::fresh(&self.cat))
    }
}

/// Before the app is built: with `--run` or `--campaign`, the run to play. The save is read (or a new campaign made
/// and saved), the sector's seed replaces `seed` so the world is that sector's, and the sector's clock is set.
/// `None` for a game without campaign.
pub fn prepare_run(cli: &Cli, root: &Path, content: &Content, config: &mut GameConfig, seed: &mut GameSeed) -> Result<Option<CampaignRun>, String> {
    let (path, auto) = match (&cli.campaign, cli.run) {
        (Some(dir), _) => (dir.join("run.toml"), Some(dir.clone())),
        (None, true) => (runsave::save_path(root), None),
        (None, false) => return Ok(None),
    };
    let cat = Catalog::from_content(content);
    let missing = cat.missing(&REGION_RULES);
    if !missing.is_empty() {
        return Err(format!("la campagna non parte: in data/ mancano le regole {}", missing.join(", ")));
    }
    if cat.biomes.is_empty() || cat.layouts.is_empty() || cat.geos.is_empty() || cat.shapes.is_empty() {
        return Err("la campagna non parte: in data/ mancano le terre (biome.*, layout.*, geo.*, shape.*)".into());
    }
    let saved = if auto.is_some() { None } else { runsave::load_save(&path) };
    if auto.is_none() && saved.is_none() && runsave::old_save(&path) {
        println!("rustline campagna: il salvataggio in {} è di una versione vecchia, non si riprende: nuova campagna", path.display());
    }
    let mut save = match saved {
        Some(s) => s,
        None => {
            // A new campaign (`newCampaign`, then `startNode` on its first sector). The automatic run takes the values
            // file's seed so its screenshots are the same each time.
            let camp_seed = (seed.0 ^ (seed.0 >> 32)) as u32 | 1;
            let mut camp = Camp::new(&cat, camp_seed);
            camp.enter(camp.cur);
            let carry = Carry::fresh(&cat);
            new_save(&cat, camp, Some(carry), SaveAt::Sector, 0)
        }
    };
    if auto.is_some() {
        // The automatic run starts on the campaign map, as after its first sector.
        save.at = SaveAt::Map;
    }
    *seed = GameSeed(save.sector_seed());
    config.sim.seed = seed.0;
    let node = &save.camp.nodes[save.node];
    let horde_t = cat.r("campaign.horde_time") * if node.caught { cat.r("campaign.front_caught_k") } else { 1.0 };
    let scrap = save.carry.as_ref().map_or_else(|| Carry::fresh(&cat).scrap, |c| c.scrap);
    if save.at == SaveAt::Sector
        && auto.is_none()
        && let Err(e) = runsave::write_save(&path, &save)
    {
        eprintln!("rustline campagna: {e}");
    }
    let screen = if save.at == SaveAt::Map { ScreenMode::Travel } else { ScreenMode::Shut };
    println!(
        "rustline campagna: {} · tappa {} · {}",
        if save.at == SaveAt::Map { "mappa della campagna" } else { "settore" },
        save.camp.sector,
        save.camp.region_name(&cat, save.node)
    );
    Ok(Some(CampaignRun {
        cat,
        path,
        save,
        auto,
        screen,
        dirty: true,
        msg: String::new(),
        scrap,
        kills_paid: 0,
        horde_t,
        hp_set: false,
        departed: screen == ScreenMode::Travel,
        ended: false,
        enter: None,
    }))
}

/// A save of `camp` at `at`, in (or just out of) sector `node`, carrying `carry`.
pub fn new_save(cat: &Catalog, camp: Camp, carry: Option<Carry>, at: SaveAt, node: usize) -> RunSave {
    let c = carry.clone().unwrap_or_else(|| Carry::fresh(cat));
    let sector = if at == SaveAt::Map { camp.sector + 1 } else { camp.sector };
    RunSave {
        v: SAVE_VERSION,
        at,
        when: runsave::now_s(),
        node,
        carry_t: c.time,
        hull: "apc".into(),
        sum: SaveSum { sector, hull: "apc".into(), scrap: c.scrap, men: c.men(), at },
        camp,
        carry,
    }
}

/// The campaign in play: the carried integrity on the tank, the Horde's clock, the exit to the campaign map, the
/// run's end, the screen and its roads. Needs a [`CampaignRun`] (no campaign: it does nothing).
pub struct CampaignPlugin;

impl Plugin for CampaignPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<screen::Hover>().init_resource::<economy::Scrap>().add_systems(
            Update,
            (apply_carry, pay_kills, horde_clock, watch_mission, screen::screen_input, enter_sector, screen::draw_screen, screen::sector_line, screen::auto_run)
                .chain()
                .run_if(resource_exists::<CampaignRun>),
        );
    }
}

/// Once the fight is set: the tank's integrity is what it carried in, the run's scrap what it carried in.
fn apply_carry(mut run: ResMut<CampaignRun>, battle: Option<ResMut<Battle>>, mut scrap: ResMut<economy::Scrap>) {
    let Some(mut b) = battle else { return };
    if run.hp_set {
        return;
    }
    run.hp_set = true;
    scrap.0 = run.scrap as i32;
    if let Some(c) = &run.save.carry {
        b.tank_hp = run::tank_hp_in(c, f64::from(b.tank_max)) as f32;
    }
}

/// Each raider killed pays `scrap_infantry` (js/systems/combat.js `kill`).
fn pay_kills(mut run: ResMut<CampaignRun>, battle: Option<Res<Battle>>, mut scrap: ResMut<economy::Scrap>) {
    let Some(b) = battle else { return };
    if run.hp_set && b.kills > run.kills_paid {
        scrap.0 += economy::kill_scrap(&run.cat, false) * (b.kills - run.kills_paid) as i32;
        run.kills_paid = b.kills;
    }
}

/// The Horde's clock runs while the sector is played.
fn horde_clock(time: Res<Time>, mut run: ResMut<CampaignRun>, mission: Option<Res<Mission>>) {
    if run.screen == ScreenMode::Shut && mission.is_some_and(|m| m.outcome == Outcome::Playing) {
        run.horde_t = (run.horde_t - f64::from(time.delta_secs())).max(0.0);
    }
}

/// The sector won (out by the exit): what comes along is carried to the campaign map, saved there (`departSector`).
/// The tank lost: the run is over and its save wiped (`endRun`).
fn watch_mission(cfg: Res<GameConfig>, mut run: ResMut<CampaignRun>, scrap: Res<economy::Scrap>, mission: Option<Res<Mission>>, battle: Option<Res<Battle>>, inf: Option<Res<Infantry>>, tanks: Query<&Tank>) {
    let (Some(m), Some(b)) = (mission, battle) else { return };
    match m.outcome {
        Outcome::Won if !run.departed => {
            run.departed = true;
            let tank_pos = tanks.single().map(|t| t.pos).unwrap_or_default();
            let mut squads = Vec::new();
            if let Some(inf) = &inf {
                for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Player) {
                    let heard = inf.in_radio(s, tank_pos, &cfg.infantry);
                    let men = q
                        .soldiers
                        .iter()
                        .map(|x| {
                            let kind = cfg.role.get(x.role).map(|r| r.id.clone()).unwrap_or_default();
                            let near = x.pos.distance(tank_pos) <= cfg.infantry.radio_range_m;
                            (x.alive(), heard && near, CarryMan { kind, rank: 0, xp: 0.0, hp: 1.0, name: String::new() })
                        })
                        .collect();
                    squads.push((format!("Squadra {}", s + 1), false, men));
                }
            }
            let before = run.carry();
            let r = SectorResult {
                tank_hp: f64::from(b.tank_hp),
                tank_max: f64::from(b.tank_max),
                scrap: i64::from(scrap.0),
                kills: b.kills,
                camps: 0,
                t: f64::from(m.t),
                squads,
            };
            let carry = run::carry_out(&run.cat, &before, &r);
            run.save.camp.lost = carry.lost;
            let node = run.save.camp.cur;
            let camp = run.save.camp.clone();
            run.save = new_save(&run.cat, camp, Some(carry), SaveAt::Map, node);
            if run.auto.is_none()
                && let Err(e) = runsave::write_save(&run.path, &run.save)
            {
                eprintln!("rustline campagna: {e}");
            }
            run.screen = ScreenMode::Travel;
            run.msg.clear();
            run.dirty = true;
        }
        Outcome::Lost if !run.ended => {
            run.ended = true;
            if run.auto.is_none() {
                runsave::clear_save(&run.path); // iteration 155: a run that ended leaves no save behind
            }
            println!("rustline campagna: {}", run::end_line(false, run.save.camp.sector));
        }
        _ => {}
    }
}

/// A road picked on the campaign map: one move on the region (`travelTo`). A sector already visited is crossed and
/// the map stays; a new one is entered: saved at its entry, then played in a new process on its seed (the automatic
/// run enters it here, without a new map).
fn enter_sector(mut run: ResMut<CampaignRun>, mut exit: MessageWriter<AppExit>) {
    let Some(n) = run.enter.take() else { return };
    let cat = run.cat.clone();
    match run.save.camp.travel_to(&cat, n) {
        Travel::Crossed => {
            run.msg = format!("Attraversi {} senza fermarti. Il fronte dell'Orda avanza.", run.save.camp.region_name(&cat, n));
            let carry = run.save.carry.clone();
            let camp = run.save.camp.clone();
            run.save = new_save(&cat, camp, carry, SaveAt::Map, n);
            if run.auto.is_none()
                && let Err(e) = runsave::write_save(&run.path, &run.save)
            {
                eprintln!("rustline campagna: {e}");
            }
        }
        Travel::Play => {
            run.save.camp.enter(n);
            let carry = run.save.carry.clone();
            let camp = run.save.camp.clone();
            run.save = new_save(&cat, camp, carry, SaveAt::Sector, n);
            if let Err(e) = runsave::write_save(&run.path, &run.save) {
                eprintln!("rustline campagna: {e}");
            }
            if run.auto.is_none() {
                match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(std::env::args_os().skip(1)).spawn()) {
                    Ok(_) => {
                        exit.write(AppExit::Success);
                    }
                    Err(e) => eprintln!("rustline campagna: il settore non parte, {e}"),
                }
                return;
            }
            run.screen = ScreenMode::Shut;
            run.departed = false;
            run.horde_t = cat.r("campaign.horde_time") * if run.save.camp.nodes[n].caught { cat.r("campaign.front_caught_k") } else { 1.0 };
        }
    }
    run.dirty = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_without_the_flags_is_no_campaign() {
        let (content, _) = crate::content::data::load(Path::new("data")).unwrap();
        let mut cfg = GameConfig::load(Path::new("config/game.toml")).unwrap();
        let mut seed = GameSeed(5);
        let cli = Cli::parse(&[]).unwrap();
        assert!(prepare_run(&cli, Path::new("."), &content, &mut cfg, &mut seed).unwrap().is_none());
        assert_eq!(seed, GameSeed(5));
    }

    #[test]
    fn the_automatic_run_starts_a_new_campaign_on_its_map_with_the_sectors_seed() {
        let (content, _) = crate::content::data::load(Path::new("data")).unwrap();
        let mut cfg = GameConfig::load(Path::new("config/game.toml")).unwrap();
        let mut seed = GameSeed(1955);
        let dir = std::env::temp_dir().join(format!("rustline_campaign_prep_{}", std::process::id()));
        let cli = Cli::parse(&["--campaign".to_owned(), dir.display().to_string()]).unwrap();
        let run = prepare_run(&cli, Path::new("."), &content, &mut cfg, &mut seed).unwrap().unwrap();
        assert_eq!(run.screen, ScreenMode::Travel);
        assert_eq!(run.save.camp.played, 1);
        assert_eq!(seed.0, run.save.sector_seed());
        assert_eq!(cfg.sim.seed, seed.0);
        assert_eq!(run.scrap, 40);
        assert!(!dir.join("run.toml").exists(), "the automatic run writes only when it enters a sector");
    }
}
