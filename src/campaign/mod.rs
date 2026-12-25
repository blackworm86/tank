//! The campaign (porting P7-P8, production/porting-plan.md): the JS prototype's campaign layer, translated near
//! literally from `prototypes/rustline-commander/js/` at commit 35266ce (the JS is frozen there, js-freeze).
//!
//! - [`region`]: the region of sectors, its roads, the Horde's front, the SITREP (js/campaign.js).
//! - [`territory`]: the factions' zones, settlements, strength, ambitions, wars and deeds (js/systems/territory.js).
//! - [`run`] and [`runsave`]: what crosses between sectors, and the saved run (js/systems/run.js, runsave.js).
//! - [`screen`]: the campaign screen, the SITREP line in a sector.
//! - [`factions`] and [`doctrine`]: the factions' standing, prices and armed welcome; the enemy's quality by the
//!   sector's doctrine; the soldiers' morale by training and rank.
//! - [`field`]: the field barracks on the campaign map: men, vehicles, the tank's repair.
//! - [`sector`]: the Horde's camps and their capture, the sector's mission, the hunter waves.
//! - [`squads`]: the squads carried, put back on the next sector's map.
//! - [`storylets`] and [`encounters`]: the schede, the people met on the road and in the settlements, the side jobs.
//! - [`intel`]: the camps' smoke and the bands heard before contact.
//! - [`trails`]: the trails over several sectors and their rewards. [`sector`] also holds the last stand.
//!
//! **How a run goes** (as the JS: "a sector is rebuilt from its seed"). `--run` reads the save: none, a new campaign
//! starts in its first sector; at a sector's entry, that sector is played again from its entry; on the campaign map,
//! the map opens over the sector just left. Every sector is its own process: entering one writes the save and starts
//! the game again on that sector's seed, so the world, the tank and the mission are built fresh as they always are.
//! Leaving by the exit carries the tank, the scrap and the men in radio reach to the campaign map; losing the tank
//! wipes the save.

pub mod banners;
pub mod barracks;
pub mod caravan;
pub mod catalog;
pub mod convoy;
pub mod dice;
pub mod doctrine;
pub mod economy;
pub mod encounters;
pub mod factions;
pub mod factobj;
pub mod field;
pub mod gifts;
pub mod hidden;
pub mod intel;
pub mod ops;
pub mod rats_men;
pub mod recon;
pub mod region;
pub mod run;
pub mod runsave;
pub mod screen;
pub mod sector;
pub mod siege;
pub mod squads;
pub mod storylets;
pub mod territory;
pub mod title;
pub mod trails;

use std::path::{Path, PathBuf};

use bevy::prelude::*;

use crate::{
    config::GameConfig,
    content::data::Content,
    core::{Cli, GameSeed},
    presentation::sound::{Sfx, SfxKind},
    systems::{
        combat::Battle,
        infantry::{Infantry, Side},
        mission::{Mission, Outcome},
        tank::Tank,
    },
    world::geography::MapPick,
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
    /// The title and the hull picker, over the sector (js/hud.js drawTitle).
    Title,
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
    /// The sector's land for the world (`MapChoice`, porting: mappe grandi), checked against `[map]`.
    pub pick: MapPick,
    /// The sector's stage of modules (config/modules.toml, its look the sector's biome's), built instead of the
    /// `pick`'s land; `None` for the last stand, which keeps its old map with the Horde's fortress.
    pub modules: Option<std::sync::Arc<crate::world::modular::ModCfg>>,
    /// The field barracks is open on the map; its last line; the recruits of the next new squad.
    pub shop: bool,
    /// See `shop`.
    pub shop_msg: String,
    /// See `shop`.
    pub recruit_n: usize,
    /// The tank's whole integrity (`[combat] tank_hp`), for the repair.
    pub tank_max: f64,
    /// The doctrine of the sector's raiders and their bands' qualities (the patrol, then `[[mission.band]]`).
    pub doc: String,
    /// See `doc`.
    pub foes: Vec<u8>,
    /// The title, while it is open.
    pub title: Option<title::Title>,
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
    // The automatic run starts a new campaign; a second one in the same folder plays the sector the first one entered.
    let saved = match &auto {
        Some(_) => runsave::load_save(&path).filter(|s| s.at == SaveAt::Sector),
        None => runsave::load_save(&path),
    };
    let resumed = saved.is_some();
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
            trails::seed_chains(&cat, &mut camp); // `campaignStart`: two trails in the early sectors
            camp.enter(camp.cur);
            let carry = if auto.is_some() { auto_carry(&cat, config) } else { Carry::fresh(&cat) };
            // the automatic run keeps the light hull its carry was made for; a new campaign the APC, until the title's pick
            new_save(&cat, camp, Some(carry), SaveAt::Sector, 0, if auto.is_some() { "light" } else { "apc" })
        }
    };
    if auto.is_some() && !resumed {
        // The automatic run starts on the campaign map, as after its first sector.
        save.at = SaveAt::Map;
    }
    // a test of the Horde's operations (design/ia-generale.md §3, step G6): the automatic run starts with an outpost
    // being built and a radio relay in force on the sectors ahead, both known, and the pressure at 2 (said on the
    // console)
    if auto.is_some() && !resumed && std::env::var_os("RUSTLINE_AUTO_OPS").is_some() {
        let c = &mut save.camp;
        let spots = ops::ahead(c, c.cur, cat.r("campaign.ops_reach").round() as u32);
        for (k, &node) in spots.iter().take(2).enumerate() {
            let kind = [ops::OpKind::Fob, ops::OpKind::Relay][k];
            let op = ops::Op { kind, node, left: if k == 0 { ops::moves(&cat, kind) } else { 0 }, known: true, up: k == 1 };
            let place = c.region_name(&cat, node);
            c.say_news(format!("Scoperta un'operazione dell'Orda verso {place}: {}.", ops::label(&op)), "#ff7a6a");
            c.ops.push(op);
        }
        // and, step G6b: a hunt on our track, known, and the front reinforced on the sectors the tank can go to;
        // with RUSTLINE_AUTO_OPS=relay (step G6c), instead of all those, one known radio relay in force on the
        // sector the run plays
        if std::env::var("RUSTLINE_AUTO_OPS").is_ok_and(|v| v == "relay") {
            c.ops.clear();
            if let Some(node) = auto_road(c) {
                c.ops.push(ops::Op { kind: ops::OpKind::Relay, node, left: 0, known: true, up: true });
            }
        } else if std::env::var("RUSTLINE_AUTO_OPS").is_ok_and(|v| v == "site") {
            // step G6c: an outpost being built, known, on the sector the run plays (two moves left: the move there
            // spends one), and one built beside it
            c.ops.clear();
            if let Some(node) = auto_road(c) {
                c.ops.push(ops::Op { kind: ops::OpKind::Fob, node, left: 2, known: true, up: false });
                if let Some(&by) = c.nodes[node].next.iter().find(|&&m| m != c.cur && !c.nodes[m].fin) {
                    c.ops.push(ops::Op { kind: ops::OpKind::Fob, node: by, left: 0, known: true, up: true });
                }
            }
        } else if std::env::var("RUSTLINE_AUTO_OPS").is_ok_and(|v| v == "siege") {
            // step G6d: a siege, known, on the settlement of the sector the run plays (two moves left: the move there
            // spends one), a settlement of the Free Peoples', whose militia stands with the tank
            c.ops.clear();
            if let Some(node) = auto_road(c) {
                (c.nodes[node].faction, c.nodes[node].orig, c.nodes[node].st) = (Some("coloni".into()), Some("coloni".into()), Some("crisi".into()));
                c.ops.push(ops::Op { kind: ops::OpKind::Siege, node, left: 2, known: true, up: false });
            }
        } else if let Ok(v @ ("convoy" | "supply")) = std::env::var("RUSTLINE_AUTO_OPS").as_deref() {
            // step G6c: a convoy, of prisoners (`convoy`) or of supplies (`supply`), known, on the sector the run
            // plays (two moves left: the move there spends one)
            let kind = if v == "convoy" { ops::OpKind::Prisoners } else { ops::OpKind::Supply };
            c.ops.clear();
            if let Some(node) = auto_road(c) {
                c.ops.push(ops::Op { kind, node, left: 2, known: true, up: false });
            }
        } else {
            c.ops.push(ops::Op { kind: ops::OpKind::Hunt, node: c.cur, left: 0, known: true, up: true });
            for node in c.reachable() {
                if c.ops.iter().all(|o| o.node != node) {
                    c.ops.push(ops::Op { kind: ops::OpKind::Reinforce, node, left: 0, known: true, up: true });
                }
            }
        }
        c.pressure = 2;
        println!("rustline campagna: prova, RUSTLINE_AUTO_OPS: {} operazioni note sulla carta ({}), pressione {}", c.ops.len(), ops::hunt_sign(c).unwrap_or_default(), c.pressure);
    }
    // a test of the last stand: the automatic run's second launch plays the army's camp (said on the console)
    if auto.is_some() && resumed && std::env::var_os("RUSTLINE_AUTO_FINAL").is_some()
        && let Some(fin) = save.camp.nodes.iter().position(|n| n.fin)
    {
        save.node = fin;
        save.camp.cur = fin;
        println!("rustline campagna: prova, RUSTLINE_AUTO_FINAL: si gioca il campo dell'esercito (settore {fin})");
    }
    // a test of a later sector: the automatic run's second launch plays the first sector of column RUSTLINE_AUTO_COL
    // (its camps of tier 2 or 3 bring their vehicles, P15)
    if auto.is_some()
        && resumed
        && let Some(col) = std::env::var("RUSTLINE_AUTO_COL").ok().and_then(|v| v.parse::<u8>().ok())
        && let Some(n) = save.camp.nodes.iter().position(|n| n.col == col && !n.fin)
    {
        save.node = n;
        save.camp.cur = n;
        println!("rustline campagna: prova, RUSTLINE_AUTO_COL: si gioca il settore {n} della colonna {col}");
    }
    // a test of a faction's settlement (design/fazioni.md F0): the automatic run's second launch plays the earliest
    // sector faction RUSTLINE_AUTO_FAC holds (the fewest camps), its standing RUSTLINE_AUTO_REP if given
    if auto.is_some()
        && resumed
        && let Ok(f) = std::env::var("RUSTLINE_AUTO_FAC")
        && let Some(n) = {
            // (the RUSTLINE_AUTO_NTH-th of them by column, if given)
            let mut ns: Vec<usize> = (0..save.camp.nodes.len()).filter(|&i| { let n = &save.camp.nodes[i]; n.faction.as_deref() == Some(f.as_str()) && !n.fin && n.st.as_deref() != Some("distrutto") }).collect();
            ns.sort_by_key(|&i| save.camp.nodes[i].col);
            let k = std::env::var("RUSTLINE_AUTO_NTH").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
            ns.get(k.min(ns.len().saturating_sub(1))).copied()
        }
    {
        save.node = n;
        save.camp.cur = n;
        if let Some(r) = std::env::var("RUSTLINE_AUTO_REP").ok().and_then(|v| v.parse::<i32>().ok()) {
            save.camp.rep.insert(f.clone(), r);
        }
        // its strength RUSTLINE_AUTO_STR if given (F1: the walled, manned village with its lookout)
        if let Some(n) = std::env::var("RUSTLINE_AUTO_STR").ok().and_then(|v| v.parse::<i32>().ok())
            && let Some(x) = save.camp.fac.get_mut(&f)
        {
            x.str = n;
        }
        println!("rustline campagna: prova, RUSTLINE_AUTO_FAC: si gioca il settore {n} dei {f} (reputazione {})", save.camp.rep.get(&f).copied().unwrap_or(0));
    }
    let mut pick = sector_pick(&save.camp, save.node)?;
    // the Horde's front reinforced on this sector: more patrols (design/ia-generale.md §3.1, step G6b); none in more
    // on the next stage of the great road after the merchants' toll paid (design/fazioni.md §4.3, step G6d)
    if let Some(s) = pick.sector.as_mut() {
        let tolled = ops::toll_stage(&cat, &mut save.camp, save.node, s.patrol_k);
        if tolled {
            println!("rustline campagna: pedaggio dei Mercanti pagato, nessuna pattuglia in più su questa tappa della strada grande");
            save.camp.say_news("I Mercanti hanno pagato il pedaggio all'Orda: su questa tappa della strada grande nessuna pattuglia in più.".to_owned(), "#9fe3a0");
        }
        let k = if tolled { s.patrol_k } else { ops::patrols(&cat, &save.camp, save.node, s.patrol_k) };
        if k != s.patrol_k {
            println!("rustline campagna: fronte rinforzato su questo settore, quota di pattuglie da {:.2} a {k:.2}", s.patrol_k);
        }
        s.patrol_k = k;
    }
    // the command vehicle of the run (the title's pick, saved): its chassis, plates, fords and model; a new campaign
    // starts with the hull's own squad (run.js `addSquad(HULLS[hull].kit)`)
    let hull = crate::systems::hull::apply(config, content, &save.hull)?;
    if !hull.kit.is_empty() {
        config.infantry.squad = hull.kit.clone();
    }
    // The tank's own squad is the first one carried (`restoreSquads`); the others come down once the mission stands.
    let roles: Vec<String> = config.role.iter().map(|r| r.id.clone()).collect();
    let roles: Vec<&str> = roles.iter().map(String::as_str).collect();
    let carry = save.carry.clone().unwrap_or_else(|| Carry::fresh(&cat));
    if let Some(sq) = squads::first_squad(&cat, &carry, save.camp.played <= 1, &roles) {
        config.infantry.squad = sq;
    }
    pick.check(&config.map)?;
    // the sector on a stage of modules (the director 2026-12-17: "includi le nuove mappe nel gioco"), its look its
    // biome's, its impianto the seed's; the last stand keeps its old map with the Horde's fortress
    let modules = sector_stage(root, &cat, &save.camp, save.node)?;
    if let Some(c) = &modules {
        pick.size_m = Some((c.tile_m * c.tiles) as u32);
    }
    // The sector's raiders by its holder's doctrine (`sectorDoctrine`, `foeQuality`): the patrol and each band take
    // their quality from their tier (the values file's quality, 1-3), the column and the doctrine; A4 fights by it.
    let (doc, foes) = {
        let node = &save.camp.nodes[save.node];
        let holder = if node.fin { None } else { node.faction.as_deref() };
        let doc = doctrine::sector_doctrine(None, holder).to_owned();
        let mut tiers = vec![config.mission.patrol_quality.clamp(1, 3)];
        tiers.extend(config.mission.band.iter().map(|b| b.quality.clamp(1, 3)));
        let foes = doctrine::sector_qualities(&cat, &doc, node.col, &tiers, save.sector_seed() as u32);
        config.mission.patrol_quality = foes[0];
        for (b, q) in config.mission.band.iter_mut().zip(&foes[1..]) {
            b.quality = *q;
        }
        (doc, foes)
    };
    *seed = GameSeed(save.sector_seed());
    config.sim.seed = seed.0;
    // the last stand: `final_prep` seconds to set up before the first wave; the others by the Horde's clock, its
    // pressure and its hunt (design/ia-generale.md §3.2, §3.1)
    let mut horde_t = ops::stage_clock(&cat, &save.camp, save.node);
    if auto.is_some() && resumed {
        horde_t = 8.0;
        println!("rustline campagna: prova, l'Orda ci trova tra 8 s");
    }
    let scrap = save.carry.as_ref().map_or_else(|| Carry::fresh(&cat).scrap, |c| c.scrap);
    if save.at == SaveAt::Sector
        && auto.is_none()
        && let Err(e) = runsave::write_save(&path, &save)
    {
        eprintln!("rustline campagna: {e}");
    }
    let cat_max_squad = cat.r("economy.squad_max_size").round().max(1.0) as usize;
    let screen = if save.at == SaveAt::Map { ScreenMode::Travel } else { ScreenMode::Shut };
    // the achievements this run has reached at its entry (`checkAch`: the stage, the camps cleared), and the title the
    // game opens on (not in the automatic run, nor in the process a new run or a sector started)
    let meta_path = crate::systems::hull::Meta::path(root);
    let mut meta = crate::systems::hull::Meta::load(&meta_path);
    if cat.r("campaign.all_hulls_open") > 0.5 {
        meta.open_all(&crate::systems::hull::HULL_IDS);
    }
    if auto.is_none() {
        let camps = save.carry.as_ref().map_or(0, |c| c.camps);
        let techs = save.carry.as_ref().map_or(0, |c| c.techs);
        let mut said = false;
        for a in crate::systems::hull::earned(save.camp.sector, techs, camps, false) {
            if let Some(line) = meta.grant(a) {
                println!("rustline: {line}");
                said = true;
            }
        }
        if said {
            meta.save(&meta_path);
        }
    }
    let title = (auto.is_none() && std::env::var_os("RUSTLINE_NO_TITLE").is_none()).then(|| title_of(content, config, &save, meta, meta_path, resumed, screen, runsave::old_save(&path)));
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
        screen: if title.is_some() { ScreenMode::Title } else { screen },
        title,
        dirty: true,
        msg: String::new(),
        scrap,
        kills_paid: 0,
        horde_t,
        hp_set: false,
        departed: screen == ScreenMode::Travel,
        ended: false,
        enter: None,
        pick,
        modules,
        shop: false,
        shop_msg: String::new(),
        recruit_n: 4.min(cat_max_squad),
        tank_max: f64::from(config.combat.tank_hp),
        doc,
        foes,
    }))
}

/// The title over the sector: each hull's card as it would start, the hull picked (the save's if open, else the APC),
/// the saved run's line when one was resumed.
#[allow(clippy::too_many_arguments)]
fn title_of(content: &Content, config: &GameConfig, save: &RunSave, meta: crate::systems::hull::Meta, meta_path: PathBuf, resumed: bool, after: ScreenMode, old: bool) -> title::Title {
    use crate::systems::hull::{self, HullDef};
    let cards = HullDef::all(content)
        .into_iter()
        .map(|def| {
            let mut c = config.clone();
            let _ = hull::apply(&mut c, content, &def.id);
            let e = content.entry("hull", &def.id);
            let w = content.entry("weapon", &def.weapon);
            // the speed with its own weapon's weight in place of the 75 mm's (Loadout::stats)
            let w75 = content.entry("weapon", hull::CONFIG_WEAPON).and_then(|e| e.num("weight_k")).unwrap_or(0.0) as f32;
            let ww = w.and_then(|e| e.num("weight_k")).unwrap_or(0.0) as f32;
            let seats = content.rule("tank", &format!("hull_{}_seats", def.id)).and_then(|v| v.as_integer().or_else(|| v.as_float().map(|f| f as i64))).unwrap_or(0) as u32;
            title::HullCard {
                hp: c.combat.tank_hp,
                speed: (c.tank.speed_m_s - (ww - w75) * def.weight_k).max(2.0),
                weapon: content.text(&format!("weapon.{}.name", def.weapon)).unwrap_or(&def.weapon).to_string(),
                slots: e.and_then(|e| e.num("slots")).unwrap_or(0.0) as u32,
                seats,
                def,
            }
        })
        .collect();
    let pick = if meta.open(&save.hull) { save.hull.clone() } else { "apc".to_string() };
    title::Title {
        cards,
        pick,
        meta,
        meta_path,
        saved: resumed.then(|| save.line()),
        after,
        old,
        msg: String::new(),
        dirty: true,
        hits: Vec::new(),
        dev: None,
    }
}

/// Starts the game again in a new process on the saved run (a sector entered, a new run), straight to play.
pub fn relaunch(exit: &mut MessageWriter<AppExit>) {
    match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(std::env::args_os().skip(1)).env("RUSTLINE_NO_TITLE", "1").spawn()) {
        Ok(_) => {
            exit.write(AppExit::Success);
        }
        Err(e) => eprintln!("rustline campagna: il settore non parte, {e}"),
    }
}

/// Out to the title (js `goTitle`): the game started again in a new process on its title, the run saved as it is (it
/// takes up again from the entry of the sector, or from the campaign's map).
pub fn relaunch_title(exit: &mut MessageWriter<AppExit>) {
    match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(std::env::args_os().skip(1)).env_remove("RUSTLINE_NO_TITLE").spawn()) {
        Ok(_) => {
            exit.write(AppExit::Success);
        }
        Err(e) => eprintln!("rustline campagna: il titolo non parte, {e}"),
    }
}

/// The land of sector `n` as the world builds it (`startNode` hands the sector's biome, layout, geographies, shape and
/// size to `newMap`).
pub fn sector_pick(camp: &Camp, n: usize) -> Result<MapPick, String> {
    let s = camp.node_spec(n);
    let mut p = MapPick::from_ids(Some(&s.biome), Some(&s.layout), Some(&s.geos.join(",")), Some(&s.shape), Some(s.size))?;
    // the sector's camps, each with its bunker (js world.js wgSites `P.camps`), its outposts, wrecks and patrols
    p.camps = Some(if s.fin { 0 } else { s.camps });
    p.sector = Some(crate::world::geography::SectorSites { outposts: s.outposts, wrecks: s.wrecks, patrol_k: s.patrol_k, fin: s.fin, faction: s.faction.clone(), ruins: s.ruins });
    Ok(p)
}

/// The stage of modules sector `n` is played on: config/modules.toml with the look of the sector's biome (or the city's,
/// for a city), `None` for the last stand or when the file has no `[campaign]` table or no look for that biome. A
/// faction holding the sector with a settlement on the field (one with `militia`, design/fazioni.md step F0: the Free
/// Peoples) has its village there ([`settle_stage`]).
pub fn sector_stage(root: &Path, cat: &Catalog, camp: &Camp, n: usize) -> Result<Option<std::sync::Arc<crate::world::modular::ModCfg>>, String> {
    let s = camp.node_spec(n);
    if s.fin {
        return Ok(None);
    }
    let mut c = crate::world::modular::load_cfg(&root.join("config/modules.toml"))?;
    let Some(look) = crate::world::modular::campaign_look(&c, &s.biome, &s.layout).map(str::to_owned) else { return Ok(None) };
    println!("rustline campagna: il settore su una tappa a moduli, aspetto {look} (bioma {}, impianto {})", s.biome, s.layout);
    c.force_look = Some(look);
    c.sector_biome = Some(s.biome.clone());
    if let Some(f) = s.faction.as_deref() {
        settle_stage(&mut c, cat, f, territory::fac_str(camp, f));
    }
    // the Horde's base, by the sector's column and seed (design/ia-generale.md §4)
    let roll = dice::Dice::new(runsave::sector_seed(camp.seed, n) as u32 ^ BASE_ROLL).next();
    if base_on(cat, camp, n, roll) {
        c.horde_base = true;
        println!("rustline campagna: l'Orda ha una base su questa tappa");
    }
    // its radio relay, in force or being set up on this sector (§3.1, step G6c): the high antenna by the outpost
    if ops::relay_here(camp, n).is_some() {
        c.relay = true;
        println!("rustline campagna: l'Orda ha un ponte radio su questa tappa");
    }
    // the outpost it is building on this sector (§3.1, step G6c): the building site by the outpost's camp
    if ops::site_here(camp, n).is_some() {
        c.site = true;
        println!("rustline campagna: l'Orda costruisce un avamposto su questa tappa");
    }
    // its prisoners: in a base, and where the mission is their rescue (§4, step G5d)
    // (a base holds them or a hoard of scrap, by the sector's dice: `sector::base_prisoners`)
    c.prison |= (c.horde_base && sector::base_prisoners(cat, runsave::sector_seed(camp.seed, n)).is_some()) || camp.nodes[n].mission == "rescue";
    Ok(Some(std::sync::Arc::new(c)))
}

/// Whether the Horde has a base on the stage of sector `n` of `camp`, for the roll `r` of the sector's seed: by the
/// dice ([`base_here`]), and always on a settlement it took by siege ([`ops::horde_holds`], design/ia-generale.md
/// §3.1).
pub fn base_on(cat: &Catalog, camp: &Camp, n: usize, r: f64) -> bool {
    base_here(cat, camp.nodes[n].col, camp.nodes[n].fin, r) || ops::horde_holds(camp, n) || ops::fob_built(camp, n)
}

/// The road the automatic run takes from the region: to a faction's zone if one is open (the test of the armed
/// welcome), else the first open (`screen.rs`, its phase 1); the operations of `RUSTLINE_AUTO_OPS` go there.
pub fn auto_road(c: &Camp) -> Option<usize> {
    let r = c.reachable();
    r.iter().copied().find(|&n| c.nodes[n].faction.is_some() && !c.nodes[n].fin).or(r.first().copied())
}

/// The salt of the roll for the Horde's base on a sector's stage ([`base_here`]).
const BASE_ROLL: u32 = 0xba5e_f0b0;

/// Whether the Horde has a base on the stage of a sector in column `col` (design/ia-generale.md §4, step G5c), for the
/// roll `r` in [0, 1) of the sector's seed: never on the last stand nor before column `base_col_min`, else on
/// `base_chance` of the stages. Until the Horde's operations build its bases (step G6).
pub fn base_here(cat: &Catalog, col: u8, fin: bool, r: f64) -> bool {
    !fin && f64::from(col) >= cat.r("campaign.base_col_min") && r < cat.r("campaign.base_chance")
}

/// A settlement's fortification by its faction's strength (design/fazioni.md 3.1, 8 `settle_fort_by_str`): 0 open,
/// 1 from `factions.fort_str_1` (the palisade), 2 from `fort_str_2` (the palisade and the tower manned).
pub fn settle_fort(cat: &Catalog, strength: i32) -> u8 {
    let at = |k: &str| f64::from(strength) >= cat.r(&format!("factions.{k}")).max(1.0);
    u8::from(at("fort_str_1")) + u8::from(at("fort_str_2"))
}

/// Faction `f`, `strength` strong, holds the sector of stage `c` (its look forced): when it has a settlement on the field
/// (`faction.<f>.militia`) and the look's grammar builds a village round a square, the stage builds it always, the
/// Free Peoples' countryside village in its «Campi e fiume» impianto, the desert's in its oasis, walled by its strength
/// (`factions.fort_str_1`, `fort_str_2`); the others' places (F1: the market, the checkpoint, the shrine, the enclave)
/// and the mountain's and the city's villages by the settlement builder. A faction that roams has none.
pub fn settle_stage(c: &mut crate::world::modular::ModCfg, cat: &Catalog, f: &str, strength: i32) -> bool {
    if !cat.militia.contains_key(f) || cat.rovers.contains_key(f) {
        return false;
    }
    // the Free Peoples' well village wants fields or an oasis round it (F0); the other places, and the mountain's and
    // the city's villages, stand on any look (F1: the settlement builder after the dressings)
    let grammar = c.force_look.as_ref().and_then(|id| c.looks.iter().find(|l| &l.id == id)).and_then(|l| l.grammar.clone());
    match grammar.as_deref() {
        Some("campagna") if f == "coloni" => {
            if let Some(b) = c.campagna.as_mut() {
                b.force_layout = Some(crate::world::bocage::FIELDS);
            }
        }
        Some("deserto") if f == "coloni" => {
            if let Some(d) = c.desert.as_mut() {
                d.force_layout = Some(crate::world::desert::OASIS);
            }
        }
        _ => {}
    }
    c.settle = Some(f.to_owned());
    c.settle_fort = settle_fort(cat, strength);
    c.settle_col = u32::from_str_radix(territory::fac_col(cat, f).trim_start_matches('#'), 16).unwrap_or(0);
    println!("rustline campagna: il borgo dei {f} sulla tappa (fortificazione {})", c.settle_fort);
    true
}

/// Before the world is made: the sector's stage of modules, if it has one, is the map the world builds.
fn sector_modules(run: Res<CampaignRun>, mut commands: Commands) {
    if let Some(c) = &run.modules {
        commands.insert_resource(crate::world::modular::ModuleMap(c.clone()));
    }
}

/// What the automatic run carries out of its first sector, to try the barracks on: the APC's kit with its machine
/// gunner fallen, the tank at 55 % with its armour a level up, the smoke and half its racks, 600 scrap. Said on the console: it is a test's carry, not the game's.
fn auto_carry(cat: &Catalog, config: &GameConfig) -> Carry {
    let mut kit = config.infantry.squad.clone();
    let fallen = kit.iter().position(|k| k == "mg").map(|i| kit.remove(i));
    let mem = kit.iter().map(|k| CarryMan { kind: k.clone(), rank: 1, xp: 12.0, hp: 1.0, name: String::new(), face: 0, stay: false }).collect();
    let squad = run::CarrySquad { name: barracks::squad_name(cat, &kit), named: false, slots: kit, mem, fallen: fallen.into_iter().collect(), num: 0 };
    // the tank as a sector left it: the armour a level up, the smoke mounted, the racks half empty
    let mut lo = crate::systems::loadout::Loadout::new("c75");
    lo.lv[4] = 1;
    lo.owned.push("smoke".into());
    lo.systems.push("smoke".into());
    println!("rustline campagna: corsa automatica, il carico di prova: 600 rottami, carro al 55% (corazza +1, fumogeni, colpi 6/4), una squadra con un caduto");
    Carry { hp: 0.55, scrap: 600, squads: vec![squad], loadout: Some(lo), ammo: vec![6, 4], ..Carry::fresh(cat) }
}

/// A save of `camp` at `at`, in (or just out of) sector `node`, carrying `carry`, with the command vehicle `hull`.
pub fn new_save(cat: &Catalog, camp: Camp, carry: Option<Carry>, at: SaveAt, node: usize, hull: &str) -> RunSave {
    let c = carry.clone().unwrap_or_else(|| Carry::fresh(cat));
    let sector = if at == SaveAt::Map { camp.sector + 1 } else { camp.sector };
    RunSave {
        v: SAVE_VERSION,
        at,
        when: runsave::now_s(),
        node,
        carry_t: c.time,
        hull: hull.into(),
        sum: SaveSum { sector, hull: crate::systems::hull::hull_name(hull).into(), scrap: c.scrap, men: c.men(), at },
        camp,
        carry,
    }
}

/// The campaign in play: the carried integrity on the tank, the Horde's clock, the exit to the campaign map, the
/// run's end, the screen and its roads. Needs a [`CampaignRun`] (no campaign: it does nothing).
pub struct CampaignPlugin;

impl Plugin for CampaignPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::horde::HordePlugin);
        // the sector's stage of modules goes in before the world is made (`Startup`)
        app.add_systems(PreStartup, sector_modules.run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, sector::auto_boss.after(sector::step).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, sector::auto_sabotage.after(sector::step).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, sector::auto_bunker.after(sector::step).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, sector::auto_ambush.after(sector::step).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, sector::auto_garrison.after(sector::step).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, sector::auto_numbers.after(sector::step).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, sector::auto_scenery.after(sector::step).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, sector::auto_table.after(sector::step).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, sector::auto_sector.after(sector::step).before(crate::presentation::squad_view::squad_input).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, sector::auto_marks.after(sector::step).before(crate::presentation::squad_view::squad_input).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, sector::auto_vehicles.after(sector::step).before(crate::presentation::squad_view::squad_input).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, sector::auto_specials.after(sector::step).before(crate::presentation::squad_view::squad_input).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, sector::auto_keys.after(sector::step).before(crate::presentation::squad_view::squad_input).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, sector::auto_escort.after(sector::step).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, play_sounds.after(watch_mission).run_if(resource_exists::<CampaignRun>));
        // P8 (design/percezione-informazione.md): our scouts' watches and our snipers' marks, in every mode's fight
        app.add_systems(Update, recon::watch_step.run_if(crate::core::battle_runs));
        app.add_systems(PreUpdate, title::state_shot.after(bevy::input::InputSystems).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, title::play_shot.run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, title::scrap_shot.run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, title::camp_shot.run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, title::cover_shot.run_if(resource_exists::<CampaignRun>));
        // a Horde vehicle destroyed leaves its wreck and is not paid as a man
        app.add_systems(Update, pay_prisoners.after(pay_kills).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, pay_structures.after(pay_prisoners).run_if(resource_exists::<CampaignRun>));
        app.add_systems(Update, intel::vehicle_wrecks.after(crate::systems::hittable::HitSet::Take).before(pay_kills).run_if(resource_exists::<CampaignRun>));
        app.add_systems(PreUpdate, title::leave_shot.after(bevy::input::InputSystems).run_if(resource_exists::<CampaignRun>));
        app.init_resource::<screen::Hover>().init_resource::<economy::Scrap>().init_resource::<squads::SquadLink>().init_resource::<field::Hits>().init_resource::<Welcome>().init_resource::<sector::SectorPlay>().init_resource::<encounters::Encounters>().init_resource::<caravan::Caravans>().init_resource::<hidden::HiddenObjs>().init_resource::<factobj::FacObjs>().init_resource::<trails::SideTrail>().init_resource::<intel::Intel>().init_resource::<recon::Recon>().init_resource::<CampaignSfx>().add_systems(
            Update,
            (title::title_input, title::draw_title, title::title_shot, apply_carry, restore_tank, squads::place_squads, sector_welcome, sector::setup, sector::step, sector::draw, pay_kills.after(crate::systems::hittable::HitSet::Take), horde_clock, watch_mission, screen::screen_input, field::shop_input, enter_sector, screen::draw_screen, screen::sector_line, screen::auto_run)
                .chain()
                .run_if(resource_exists::<CampaignRun>),
        )
        .add_systems(
            Update,
            (encounters::setup, trails::setup, encounters::step, trails::step, encounters::window_input, encounters::auto_scheda, encounters::draw_window, encounters::draw, trails::draw, intel::build_tac, sector::place_ambushes, intel::step, intel::field_step, intel::draw, intel::field_draw, recon::step, recon::draw, recon::auto_recon, sector::auto_fleet, sector::auto_fleet_b)
                .chain()
                .after(sector::step)
                .before(watch_mission)
                .run_if(resource_exists::<CampaignRun>),
        )
        // the stage's unlockable objectives (design/ia-generale.md §4.2, step G5b)
        .add_systems(Update, (hidden::setup, factobj::setup, hidden::step, factobj::step, hidden::draw).chain().after(intel::field_step).before(watch_mission).run_if(resource_exists::<CampaignRun>))
        // what the stage tells of the Horde's operations on the region (§3.1, step G6)
        .add_systems(Update, (ops::field_step, ops::hunt_step, ops::relay_step, ops::site_step, convoy::step, siege::step, rats_men::step, rats_men::shots).before(watch_mission).run_if(resource_exists::<CampaignRun>))
        // the Merchants' caravan (design/fazioni.md §6.1): sent and drawn along with the hulls' own drive
        .add_systems(Update, (caravan::setup, caravan::escort::setup, caravan::step, caravan::draw).chain().after(encounters::setup).after(crate::systems::hittable::HitSet::Take).before(watch_mission).run_if(resource_exists::<CampaignRun>))
        .add_systems(FixedUpdate, (caravan::lead.before(crate::systems::transport::drive_all), caravan::draw_trailer.after(crate::systems::transport::drive_all)).run_if(resource_exists::<CampaignRun>))
        // the settlement's flag and the Horde's drapes, after a siege that ended this frame (design/fazioni.md §3.1)
        .add_systems(Update, banners::step.after(siege::step).after(encounters::setup).run_if(resource_exists::<CampaignRun>));
    }
}

/// The tank as it was carried (`state.carry`'s tank): once the interface has made the loadout, the carried one takes
/// its place; once that is on the tank (`LoadoutLink::applied`), its racks and its share of integrity. Nothing carried
/// (a run's first sector): the factory vehicle.
#[allow(clippy::type_complexity)]
fn restore_tank(
    mut run: ResMut<CampaignRun>,
    mut done: Local<u8>,
    (lo, link): (Option<ResMut<crate::systems::loadout::Loadout>>, Option<Res<crate::presentation::interface::LoadoutLink>>),
    mut guns: Query<&mut crate::systems::gunnery::Gun>,
    cfg: Res<GameConfig>,
    battle: Option<ResMut<Battle>>,
) {
    if *done == 2 || run.screen == ScreenMode::Travel {
        return;
    }
    let Some(c) = run.save.carry.clone() else {
        *done = 2;
        return;
    };
    let Some(saved) = c.loadout.clone() else {
        *done = 2;
        return;
    };
    let Some(mut lo) = lo else { return };
    if *done == 0 {
        *lo = saved;
        *done = 1;
        return;
    }
    // the interface has put it on the tank: the racks and the integrity as they were
    let (Some(link), Some(mut b)) = (link, battle) else { return };
    if link.applied.as_ref().is_none_or(|a| a.1 != *lo) {
        return;
    }
    // the director's trial (no round limit): the racks stay full, whatever the save carried
    if cfg.gun.counted()
        && let Some(mut g) = guns.iter_mut().next()
    {
        for (k, a) in g.ammo.iter_mut().enumerate() {
            *a = c.ammo.get(k).copied().unwrap_or(0);
        }
        crate::systems::loadout::trim_ammo(&mut g.ammo, cfg.gun.ammo);
    }
    b.tank_hp = run::tank_hp_in(&c, f64::from(b.tank_max)) as f32;
    run.tank_max = f64::from(b.tank_max);
    println!("rustline campagna: il carro come era: {}, sistemi {:?}, colpi {:?}, {}/{} integrita'", lo.weapon, lo.systems, guns.iter().next().map(|g| g.ammo.clone()).unwrap_or_default(), b.tank_hp, b.tank_max);
    *done = 2;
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

/// The campaign's own sounds of this frame, heard at full volume (js `sfx('coin')`, `sfx('radio')`): scrap gained or
/// spent, a scene of the campaign opening, an event chosen, a report on the radio. [`play_sounds`] plays them.
#[derive(Resource, Default, Clone, Debug)]
pub struct CampaignSfx(pub Vec<SfxKind>);

/// Plays the campaign's sounds, and the radio when its screen changes (js campaign.js: the map, `sfx('radio')`).
pub fn play_sounds(run: Res<CampaignRun>, mut q: ResMut<CampaignSfx>, out: Option<ResMut<Messages<Sfx>>>, mut was: Local<Option<ScreenMode>>) {
    if was.is_some_and(|w| w != run.screen) {
        q.0.push(SfxKind::Radio);
    }
    *was = Some(run.screen);
    let sounds = std::mem::take(&mut q.0);
    if let Some(mut out) = out {
        for k in sounds {
            out.write(Sfx::ui(k));
        }
    }
}

/// The sector's welcome (`setupFactions`, `groupSitrep`, `factionAttack`): what happened so far.
#[derive(Resource, Default, Clone, Debug)]
pub struct Welcome {
    /// The zone's SITREP is said.
    pub started: bool,
    /// Each band's first word on the radio is said; each band's doctrine (the sector's unless its own).
    pub said: Vec<bool>,
    /// See `said`.
    pub docs: Vec<String>,
    /// When a hostile holder's men come (`facRaidT`, mission seconds).
    pub raid_at: Option<f32>,
    /// Their band, their faction, and whether their fall was counted against the faction's strength.
    pub raid: Option<(usize, String, bool)>,
}

/// Entering a sector: the holder's SITREP; each band named on the radio the first time it stirs (its quality and
/// doctrine); a hostile holder's armed men sent at the tank after `raid_after_s` (8 s in the JS), and their fall
/// weakens the faction.
#[allow(clippy::too_many_arguments)]
fn sector_welcome(
    cfg: Res<GameConfig>,
    mut run: ResMut<CampaignRun>,
    mut w: ResMut<Welcome>,
    battle: Option<ResMut<Battle>>,
    mut inf: Option<ResMut<Infantry>>,
    map: Option<Res<crate::world::VoxelMap>>,
    mission: Option<Res<Mission>>,
    tanks: Query<&Tank>,
) {
    let Some(mut b) = battle else { return };
    let node = run.save.camp.nodes[run.save.node].clone();
    let holder = if node.fin { None } else { node.faction.clone() };
    if !w.started {
        w.started = true;
        let cat = &run.cat;
        for l in factions::zone_sitrep(cat, run.camp(), &node).unwrap_or_default() {
            b.say("SITREP", &l);
        }
        if let Some(f) = &holder {
            let short = cat.t(&format!("faction.{f}.short"));
            if factions::rep_label(cat, run.camp(), f) == "ostili" {
                b.say(&short, "Sei sulla nostra lista, comandante. Non uscirai vivo da qui.");
                w.raid_at = Some(b.t + 8.0);
            }
            if f == "culto" {
                b.say("Radio", "Attento: il Culto della Ruggine considera sacri i relitti. Spogliarli li offende.");
            }
        }
        println!("rustline campagna: dottrina {} - bande di qualità {:?}", run.doc, run.foes);
    }
    // each band named the first time it stirs
    let n = b.bands.len();
    w.said.resize(n, false);
    let doc = run.doc.clone();
    w.docs.resize(n, doc);
    let mut lines = Vec::new();
    for (i, band) in b.bands.iter().enumerate() {
        if !w.said[i] && band.state != crate::systems::ai::BandState::Calm {
            w.said[i] = true;
            lines.push(doctrine::group_sitrep(&run.cat, band.quality, &w.docs[i]));
        }
    }
    for l in lines {
        b.say("Radio", &l);
    }
    // the hostile holder's men
    let playing = mission.as_ref().is_some_and(|m| m.outcome == Outcome::Playing);
    if let (Some(at), Some(f), Some(inf), Some(map), Some(m), Ok(t)) = (w.raid_at, &holder, inf.as_mut(), map, mission, tanks.single())
        && playing
        && b.t >= at
    {
        w.raid_at = None;
        let mut d = dice::Dice::new(run.save.sector_seed() as u32 ^ 0x0fac_7104);
        let centre = t.pos + (m.exit - t.pos).normalize_or_zero() * 35.0;
        if let Some((bi, q, fdoc)) = encounters::faction_attack(&cfg, &run, inf, &map, &mut b, f, centre, 5, t.pos, &mut d) {
            w.docs.resize(bi + 1, String::new());
            w.docs[bi] = fdoc.to_owned();
            w.said.resize(bi + 1, false);
            w.said[bi] = true;
            // said in the same step: the HUD's radio takes the lines of one moment together
            b.say("Radio", &doctrine::group_sitrep(&run.cat, q, fdoc));
            w.raid = Some((bi, f.clone(), false));
        }
        return;
    }
    // wiped out, the faction is weaker (`facGroups`, iteration 159)
    if let (Some((bi, f, false)), Some(inf)) = (w.raid.clone(), inf.as_ref())
        && let Some(band) = b.bands.get(bi)
        && inf.squads.get(band.squad).is_some_and(|q| q.soldiers.iter().all(|x| !x.alive()))
    {
        w.raid = Some((bi, f.clone(), true));
        let cat = run.cat.clone();
        territory::add_str(&mut run.save.camp, &cat, &f, -1, "i loro uomini caduti");
        b.say("Radio", &format!("Gli uomini dei {} sono a terra: la loro forza cala.", cat.t(&format!("faction.{f}.short"))));
    }
}

/// Each raider killed pays `scrap_infantry` (js/systems/combat.js `kill`); never a man of the clock's waves.
fn pay_kills(mut run: ResMut<CampaignRun>, battle: Option<Res<Battle>>, inf: Option<Res<crate::systems::infantry::Infantry>>, mut scrap: ResMut<economy::Scrap>) {
    let (Some(b), Some(inf)) = (battle, inf) else { return };
    // the men and the vehicles of the clock's waves pay nothing (design/ia-generale.md §4.3)
    let kills = b.kills_counted(&inf);
    if run.hp_set && kills > run.kills_paid {
        scrap.0 += economy::kill_scrap(&run.cat, false) * (kills - run.kills_paid) as i32;
        run.kills_paid = kills;
    }
}

/// Each band taken after it surrendered pays `scrap_surrender` a man and `scrap_surrender_spec` a specialist
/// (design/ia-generale.md §2.5); its men walk off the map and are no kills.
fn pay_prisoners(run: Res<CampaignRun>, battle: Option<ResMut<Battle>>, mut scrap: ResMut<economy::Scrap>) {
    let Some(mut b) = battle else { return };
    if !run.hp_set || b.taken.is_empty() {
        return;
    }
    let paid: i32 = std::mem::take(&mut b.taken).iter().map(|t| economy::surrender_scrap(&run.cat, t.men, t.specialists)).sum();
    scrap.0 += paid;
    b.say("Radio", &format!("Prigionieri: +{paid} rottami."));
}

/// The seconds before the Horde finds the tank on a stage (`horde_time`, halved by `front_caught_k` where the front
/// has caught the sector), and `delay_s` more: what the stage before earned (its radio post destroyed,
/// design/ia-generale.md Q6). The Horde's `pressure` takes its seconds off the stage's time first (§3.2,
/// [`ops::clock_cut`]). The last stand has its own time to prepare, `final_prep`, no delay and no pressure.
pub fn horde_time(cat: &Catalog, fin: bool, caught: bool, delay_s: f64, pressure: u8) -> f64 {
    if fin {
        return cat.r("campaign.final_prep");
    }
    (cat.r("campaign.horde_time") - ops::clock_cut(cat, pressure)).max(0.0) * if caught { cat.r("campaign.front_caught_k") } else { 1.0 } + delay_s.max(0.0)
}

/// The Horde's depots and radio post taken or destroyed since the last look (design/ia-generale.md §4, Q15). A depot
/// taken pays its scrap and leaves a crate of rounds by it, taken as a wreck's; one blown up takes the stores still
/// lying in its yard with it; the radio post destroyed is told for what it earns on the next stage.
fn pay_structures(run: Res<CampaignRun>, cfg: Res<GameConfig>, battle: Option<ResMut<Battle>>, mut scrap: ResMut<economy::Scrap>, intel: Option<ResMut<intel::Intel>>) {
    let Some(mut b) = battle else { return };
    if !run.hp_set || b.struct_events.is_empty() {
        return;
    }
    let mut intel = intel;
    for e in std::mem::take(&mut b.struct_events) {
        match (e.radio, e.taken) {
            (false, true) => {
                let (paid, rounds) = economy::depot_loot(&run.cat);
                scrap.0 += paid;
                if let Some(i) = intel.as_mut().filter(|_| rounds > 0) {
                    i.wrecks.push(intel::Wreck { at: e.at + Vec2::new(-3.0, -3.0), stripped: true, loot: None, rounds, scrap: 0 });
                }
                b.say("Radio", &if rounds > 0 { format!("Deposito preso: +{paid} rottami e una cassa di colpi. Passaci col carro.") } else { format!("Deposito preso: +{paid} rottami.") });
            }
            (false, false) => {
                if let Some(i) = intel.as_mut() {
                    i.wrecks.retain(|w| w.stripped || w.at.distance(e.at) > sector::DEPOT_YARD_M);
                }
            }
            (true, false) => {
                if !run.save.camp.nodes[run.save.node].fin {
                    b.say("Radio", &format!("Senza il suo posto radio l'Orda perde le nostre tracce: nella prossima tappa i cacciatori arriveranno {:.0} s più tardi.", cfg.ai.command.radio_cut_next_s));
                }
            }
            (true, true) => {}
        }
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
#[allow(clippy::too_many_arguments)]
fn watch_mission(
    cfg: Res<GameConfig>,
    mut run: ResMut<CampaignRun>,
    scrap: Res<economy::Scrap>,
    link: Res<squads::SquadLink>,
    play: Res<sector::SectorPlay>,
    trail: Res<trails::SideTrail>,
    (lo, guns): (Option<Res<crate::systems::loadout::Loadout>>, Query<&crate::systems::gunnery::Gun>),
    mission: Option<Res<Mission>>,
    battle: Option<Res<Battle>>,
    (inf, trs): (Option<Res<Infantry>>, Option<Res<crate::systems::transport::Transports>>),
    tanks: Query<&Tank>,
) {
    let (Some(m), Some(b)) = (mission, battle) else { return };
    match m.outcome {
        // the last stand held: the run is won and its save wiped (`endRun(true)`)
        Outcome::Won if play.last.is_some() && !run.ended => {
            run.ended = true;
            run.departed = true;
            if run.auto.is_none() {
                runsave::clear_save(&run.path);
            }
            run.msg = run::end_line(true, run.save.camp.sector);
            if run.auto.is_none() {
                // `checkAch` at the run's end: the last stand won
                let path = run.path.with_file_name("meta.toml");
                let mut meta = crate::systems::hull::Meta::load(&path);
                let camps = run.save.carry.as_ref().map_or(0, |c| c.camps);
                let techs = run.save.carry.as_ref().map_or(0, |c| c.techs);
                let lines: Vec<String> = crate::systems::hull::earned(run.save.camp.sector, techs, camps, true).into_iter().filter_map(|a| meta.grant(a)).collect();
                if !lines.is_empty() {
                    meta.save(&path);
                    run.msg = format!("{} {}", run.msg, lines.join(" "));
                }
            }
            println!("rustline campagna: {}", run.msg);
        }
        Outcome::Won if !run.departed && play.last.is_none() => {
            run.departed = true;
            let tank_pos = tanks.single().map(|t| t.pos).unwrap_or_default();
            let mut squads = Vec::new();
            let before = run.carry();
            if let Some(inf) = &inf {
                // The carried squads: each man as he was carried, alive or fallen, heard or left behind on the map.
                for (at, cs, idx) in &link.links {
                    let Some(c) = before.squads.get(*cs) else { continue };
                    let q = inf.squads.get(*at);
                    let heard = inf.in_radio(*at, tank_pos, &cfg.infantry);
                    // a transport destroyed in the sector is lost with it (`transportOf` finds none alive)
                    let wrecked = trs.as_ref().is_some_and(|t| t.list.iter().any(|t| t.squad == *at && !t.hit.alive()));
                    let men = c
                        .mem
                        .iter()
                        .zip(idx)
                        .enumerate()
                        // a man who left for a squad of his own goes out with it (crate::systems::solo)
                        .filter(|(n, _)| !link.gone.contains(&(*cs, *n)))
                        .map(|(_, x)| x)
                        .filter(|(m, _)| !(wrecked && barracks::TRANSPORTS.contains(&m.kind.as_str())))
                        .map(|(m, k)| match (q, k) {
                            (Some(q), Some(k)) => {
                                let x = &q.soldiers[*k];
                                // the camps' experience to every man who comes along (`giveXp`); his Job, level and
                                // experience as the field left them (crate::systems::jobs: a new Job taken on the card)
                                let mut m = m.clone();
                                if let Some(r) = cfg.role.get(x.role).filter(|_| !barracks::TRANSPORTS.contains(&m.kind.as_str())) {
                                    (m.kind, m.rank, m.xp) = (r.id.clone(), x.job.rank, f64::from(x.job.xp));
                                }
                                // his face as the field gave it, for the next sector (design/ritratti.md)
                                m.face = x.face;
                                // and his name (crate::systems::names)
                                m.name = x.name.clone();
                                m.xp += play.xp;
                                (x.alive(), heard && x.pos.distance(tank_pos) <= cfg.infantry.radio_range_m, m)
                            }
                            _ => (true, true, m.clone()), // with the tank
                        })
                        .collect::<Vec<_>>();
                    // men who joined it in the sector by a regroup (presentation/cards.rs) go out with it too
                    let mut men = men;
                    if let Some(q) = q {
                        for (_, x) in q.soldiers.iter().enumerate().filter(|(k, _)| !idx.contains(&Some(*k))) {
                            let kind = cfg.role.get(x.role).map(|r| r.id.clone()).unwrap_or_default();
                            let near = heard && x.pos.distance(tank_pos) <= cfg.infantry.radio_range_m;
                            let mut m = CarryMan::of_soldier(kind, x);
                            m.xp += play.xp;
                            men.push((x.alive(), near, m));
                        }
                    }
                    // a squad the player named in the sector keeps the name (js `sq.named`); one emptied by a regroup goes
                    let (name, named) = match q {
                        Some(q) if q.named => (q.name.clone(), true),
                        _ => (c.name.clone(), c.named),
                    };
                    if !men.is_empty() {
                        squads.push((name, named, men, q.map_or(c.num, |q| q.num)));
                    }
                }
                // The squads that came with no carry (the APC's kit of a new run).
                let linked: Vec<usize> = link.links.iter().map(|l| l.0).collect();
                // (not the refugees: they go their way, js missions.js escort `leave`)
                for (s, q) in inf.squads.iter().enumerate().filter(|(s, q)| q.side == Side::Player && !q.ward && !linked.contains(s)) {
                    let heard = inf.in_radio(s, tank_pos, &cfg.infantry);
                    let men = q
                        .soldiers
                        .iter()
                        .map(|x| {
                            let kind = cfg.role.get(x.role).map(|r| r.id.clone()).unwrap_or_default();
                            let near = x.pos.distance(tank_pos) <= cfg.infantry.radio_range_m;
                            (x.alive(), heard && near, CarryMan::of_soldier(kind, x))
                        })
                        .collect();
                    let mut slots: Vec<String> = q.soldiers.iter().filter_map(|x| cfg.role.get(x.role).map(|r| r.id.clone())).collect();
                    let mut men: Vec<(bool, bool, CarryMan)> = men;
                    let mut name = None;
                    // a squad that joined in the sector keeps its own name and kinds (the freed prisoners are recruits)
                    if let Some((_, n, kinds)) = link.joined.iter().find(|j| j.0 == s) {
                        name = Some(n.clone());
                        slots = kinds.clone();
                        // and the level it joined at (a scheda's veterans)
                        let rank = link.ranks.iter().find(|r| r.0 == s).map_or(0, |r| r.1);
                        // (each man's own where they differ: the specialist freed from a base)
                        let own = link.man_ranks.iter().find(|r| r.0 == s).map(|r| &r.1);
                        for (i, (m, k)) in men.iter_mut().zip(kinds).enumerate() {
                            let rank = own.and_then(|o| o.get(i).copied()).unwrap_or(rank);
                            m.2.kind = k.clone();
                            m.2.rank = rank;
                            m.2.xp = run.cat.rank_xp.get(&rank).copied().unwrap_or(0.0);
                        }
                    }
                    if men.is_empty() {
                        continue; // emptied by a regroup (presentation/cards.rs)
                    }
                    let named = q.named;
                    if named {
                        name = Some(q.name.clone());
                    }
                    squads.push((name.unwrap_or_else(|| barracks::squad_name(&run.cat, &slots)), named, men, q.num));
                }
            }
            let r = SectorResult {
                tank_hp: f64::from(b.tank_hp),
                tank_max: f64::from(b.tank_max),
                scrap: i64::from(scrap.0),
                kills: b.kills,
                camps: play.camps_taken,
                techs: b.techs,
                t: f64::from(m.t),
                squads,
                // the tank as it leaves: its loadout and racks go along
                loadout: lo.as_deref().cloned(),
                ammo: guns.iter().next().map(|g| g.ammo.clone()).unwrap_or_default(),
            };
            let carry = run::carry_out(&run.cat, &before, &r);
            for d in &link.deeds {
                territory::add_deed(&mut run.save.camp, d, 1);
            }
            // a trail's step left undone follows into the sectors ahead (`chainLeave`)
            if let Some(s) = trail.side.as_ref().filter(|s| !s.done) {
                let n = run.save.node;
                trails::leave(&mut run.save.camp, n, &s.id, s.step);
            }
            run.save.camp.lost = carry.lost;
            // its radio post destroyed on this stage: the Horde finds us later on the next (design/ia-generale.md Q6)
            // and the Free Peoples' hiding, if it was dealt for on this stage (design/fazioni.md §4.3)
            let cat = run.cat.clone();
            ops::carry_delay(&cat, &mut run.save.camp, if b.command.as_ref().is_some_and(|c| c.cut) { f64::from(cfg.ai.command.radio_cut_next_s) } else { 0.0 });
            // a caravan of the Merchants' left to the Horde, a stage of their discount spent (design/fazioni.md §4.1)
            if factobj::hooks::stage_left(&cat, &mut run.save.camp) {
                println!("rustline campagna: la carovana dei Mercanti lasciata all'Orda, pressione {}", run.save.camp.pressure);
            }
            // a super specialist of the Rats' lost, with the rule that lets him be earned again (design/ratti-nuove-unita.md §2)
            for g in gifts::forget_dead(&cat, &mut run.save.camp, &carry) {
                println!("rustline campagna: {} perduto, la missione dei Ratti si riapre", g.kind(&run.save.camp));
            }
            // its base fallen: the front loses a move (§4), so the next move only brings it back where it was
            if play.base_fell {
                run.save.camp.front -= run.save.camp.front_step;
                // and the Horde's pressure a point (§3.2)
                ops::ease(&mut run.save.camp);
                println!("rustline campagna: base dell'Orda caduta, il fronte perde una mossa, pressione {}", run.save.camp.pressure);
                // the base of an outpost built: the outpost is gone with it (§3.1, step G6c)
                let here = run.save.camp.cur;
                if ops::fob_fallen(&mut run.save.camp, here) {
                    println!("rustline campagna: l'avamposto dell'Orda non c'è più");
                    // by a village of the Free Peoples', their thanks (design/fazioni.md §4.2)
                    let mut lines = Vec::new();
                    factobj::hooks::outpost_gone(&cat, &mut run.save.camp, here, &mut lines);
                    for (who, what) in lines {
                        run.save.camp.say_news(format!("{who}: {what}"), "#9fe3a0");
                    }
                }
            }
            // an operation still under way on this sector is stopped by the stage's mission done (`ops_stop_mission`:
            // until each operation has its own objective on the stage, steps G6b and G6c)
            let here = run.save.camp.cur;
            let mut thanks = Vec::new();
            // (a siege played on the stage ends there, step G6d: [`siege`])
            if cat.r("campaign.ops_stop_mission") > 0.5
                && play.obj.done
                && !play.siege.as_ref().is_some_and(|s| s.played)
                && let Some(kind) = ops::stop_here(&cat, &mut run.save.camp, here, &mut thanks)
            {
                println!("rustline campagna: operazione dell'Orda fermata, {}: pressione {}", kind.name(), run.save.camp.pressure);
                run.save.camp.say_news(format!("Fermata un'operazione dell'Orda: {}.", kind.name()), "#9fe3a0");
                // a siege broken: its faction's thanks (design/fazioni.md §4.2)
                for (who, what) in thanks {
                    run.save.camp.say_news(format!("{who}: {what}"), "#9fe3a0");
                }
            }
            let node = run.save.camp.cur;
            let camp = run.save.camp.clone();
            let hull = run.save.hull.clone();
            run.save = new_save(&run.cat, camp, Some(carry), SaveAt::Map, node, &hull);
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
            let hull = run.save.hull.clone();
            run.save = new_save(&cat, camp, carry, SaveAt::Map, n, &hull);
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
            let hull = run.save.hull.clone();
            run.save = new_save(&cat, camp, carry, SaveAt::Sector, n, &hull);
            if let Err(e) = runsave::write_save(&run.path, &run.save) {
                eprintln!("rustline campagna: {e}");
            }
            if run.auto.is_none() {
                relaunch(&mut exit);
                return;
            }
            run.screen = ScreenMode::Shut;
            run.departed = false;
            run.horde_t = ops::stage_clock(&cat, &run.save.camp, n);
        }
    }
    run.dirty = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Step G5c (design/ia-generale.md §4): the Horde has a base from `base_col_min` on, on `base_chance` of the
    /// stages, never on the last stand.
    #[test]
    fn the_horde_has_bases_from_a_column_on_and_never_on_the_last_stand() {
        // Arrange
        let mut c = catalog::tests::base();
        c.rules.insert("campaign.base_col_min".into(), 2.0);
        c.rules.insert("campaign.base_chance".into(), 0.4);

        // Act, assert
        assert!(!base_here(&c, 1, false, 0.0), "before the column");
        assert!(base_here(&c, 2, false, 0.39), "from the column on, under the chance");
        assert!(!base_here(&c, 2, false, 0.4), "over the chance");
        assert!(!base_here(&c, 7, true, 0.0), "never on the last stand");
    }

    /// Step G5a (design/ia-generale.md Q6): after a stage whose radio post was destroyed the Horde finds the tank
    /// later; the last stand keeps its own time to prepare.
    #[test]
    fn the_horde_finds_the_tank_later_after_a_radio_post_destroyed() {
        // Arrange
        let mut c = catalog::tests::base();
        c.rules.insert("campaign.final_prep".into(), 60.0);
        let (plain, caught_k) = (c.r("campaign.horde_time"), c.r("campaign.front_caught_k"));
        const DELAY: f64 = 90.0;

        // Act, assert
        assert_eq!(horde_time(&c, false, false, 0.0, 0), plain);
        assert_eq!(horde_time(&c, false, false, DELAY, 0), plain + DELAY);
        assert_eq!(horde_time(&c, false, true, DELAY, 0), plain * caught_k + DELAY, "the front's catch halves the stage's time, not the delay");
        assert_eq!(horde_time(&c, true, false, DELAY, 0), 60.0, "the last stand: its own time, no delay");
    }

    /// Step F0 (design/fazioni.md 3.1): the Free Peoples' sector builds their village in the countryside's «Campi e
    /// fiume» and the desert's oasis, walled by their strength; the mountain has no such village yet, and a faction with
    /// no militia in the data (the others, till F1) none.
    #[test]
    fn the_free_peoples_sector_builds_their_village_walled_by_their_strength() {
        // Arrange
        let (content, _) = crate::content::data::load(Path::new("data")).unwrap();
        let cat = Catalog::from_content(&content);
        let base = crate::world::modular::load_cfg(Path::new("config/modules.toml")).unwrap();
        let on = |look: &str| {
            let mut c = base.clone();
            c.force_look = Some(look.into());
            c
        };
        // Act, assert
        let mut c = on("verde");
        assert!(settle_stage(&mut c, &cat, "coloni", 3));
        assert_eq!(c.settle.as_deref(), Some("coloni"));
        assert_eq!(c.campagna.as_ref().and_then(|b| b.force_layout), Some(crate::world::bocage::FIELDS));
        assert_eq!(c.settle_col, 0x2e63b8, "the art bible's ultramarine, from the data");
        let mut d = on("deserto");
        assert!(settle_stage(&mut d, &cat, "coloni", 3));
        assert_eq!(d.desert.as_ref().and_then(|b| b.force_layout), Some(crate::world::desert::OASIS));
        // F1: the mountain's village and the merchants' market too, never the army's (it roams)
        assert!(settle_stage(&mut on("montagna"), &cat, "coloni", 3));
        let mut m = on("verde");
        assert!(settle_stage(&mut m, &cat, "mercanti", 3) && m.campagna.as_ref().is_none_or(|b| b.force_layout.is_none()));
        assert!(!settle_stage(&mut on("verde"), &cat, "esercito", 3));
        assert_eq!([1, 2, 3, 4, 5].map(|k| settle_fort(&cat, k)), [0, 0, 1, 1, 2]);
    }

    /// Step F0's measure (design/fazioni.md 6): in 10 campaigns, every sector the Free Peoples hold on a stage of the
    /// countryside or the desert has their village. Slow (every such stage is built): `cargo test -- --ignored
    /// every_free_peoples_sector`.
    #[test]
    #[ignore]
    fn every_free_peoples_sector_of_ten_campaigns_has_their_village() {
        let (content, _) = crate::content::data::load(Path::new("data")).unwrap();
        let cat = Catalog::from_content(&content);
        let gc = GameConfig::load(Path::new("config/game.toml")).unwrap();
        let (mut built, mut other) = (0, 0);
        for seed in 1..=10u32 {
            let camp = Camp::new(&cat, seed * 7919 | 1);
            for n in (0..camp.nodes.len()).filter(|&n| camp.nodes[n].faction.as_deref() == Some("coloni") && !camp.nodes[n].fin) {
                let Some(c) = sector_stage(Path::new("."), &cat, &camp, n).unwrap() else { continue };
                if c.settle.is_none() {
                    other += 1;
                    continue;
                }
                let (_, land) = crate::world::modular::generate(&gc, &c, runsave::sector_seed(camp.seed, n) as u32, &mut |_| {}).unwrap();
                assert!(land.made.settle.is_some(), "campagna {seed}, settore {n}: nessun borgo");
                built += 1;
            }
        }
        println!("borghi dei Popoli Liberi: {built} costruiti, {other} settori in montagna o in città (gente sulla strada)");
        assert!(built >= 10, "solo {built} borghi in 10 campagne");
    }

    /// Step F0 (design/fazioni.md 4.4): a settlement's men stand by the standing: friends a ward firing at will,
    /// neutral a ward firing only back, hostile a band of the raiders'; once hostile they stay so.
    #[test]
    fn a_settlements_men_stand_by_the_tanks_standing_and_stay_hostile() {
        use crate::systems::{infantry::{Posture, Side, Soldier, Squad}, pathing::NavGrid};
        use encounters::{Stance, take_stance};
        // Arrange
        let cfg = GameConfig::load(Path::new("config/game.toml")).unwrap();
        let mut b = crate::systems::combat::Battle::new(&cfg.combat, 1);
        let man = |x: f32| Soldier::new(0, Vec2::new(x, 2.5), 1.0, 0.0, 30.0);
        let mut inf = crate::systems::infantry::Infantry { squads: vec![Squad::new(Side::Player, vec![man(1.5), man(2.5)])], nav: NavGrid::flat(12, 1.0), selected: None, links: Default::default() };
        // Act, assert
        assert_eq!(take_stance(&cfg.ai, &mut inf, &mut b, 0, Stance::Friend), None);
        assert!(inf.squads[0].ward && inf.squads[0].posture == Posture::Free && inf.squads[0].side == Side::Player);
        assert!(inf.squads[0].ally, "friends: their healer tends our men too (F1)");
        take_stance(&cfg.ai, &mut inf, &mut b, 0, Stance::Neutral);
        assert_eq!(inf.squads[0].posture, Posture::Return, "neutral: only back at who fires");
        assert!(!inf.squads[0].ally, "neutral: their healer tends only their own");
        assert!(inf.ours().is_empty(), "never one of ours to command");
        let bands = b.bands.len();
        let bi = take_stance(&cfg.ai, &mut inf, &mut b, 0, Stance::Hostile);
        assert_eq!(bi, Some(bands));
        assert!(inf.squads[0].side == Side::Raider && !inf.squads[0].ward);
        assert_eq!(b.bands[bands].squad, 0);
        assert_eq!(take_stance(&cfg.ai, &mut inf, &mut b, 0, Stance::Friend), None);
        assert_eq!(inf.squads[0].side, Side::Raider, "once hostile, hostile for the sector");
    }

    /// Step F1 (design/fazioni.md 3): a faction's people who do not fight never fire; friends or neutral a ward (the
    /// healer helping ours only as friends), hostile on the raiders' side with no band of their own.
    #[test]
    fn a_factions_people_never_fire_and_join_no_band() {
        use crate::systems::{infantry::{Posture, Side, Soldier, Squad}, pathing::NavGrid};
        use encounters::{Stance, civil_stance};
        // Arrange
        let man = Soldier::new(0, Vec2::new(2.0, 2.5), 1.0, 0.0, 30.0);
        let mut inf = crate::systems::infantry::Infantry { squads: vec![Squad::new(Side::Player, vec![man])], nav: NavGrid::flat(12, 1.0), selected: None, links: Default::default() };
        // Act, assert
        for (st, ally) in [(Stance::Friend, true), (Stance::Neutral, false)] {
            civil_stance(&mut inf, 0, st);
            let q = &inf.squads[0];
            assert!(q.ward && q.ally == ally && q.posture == Posture::Hold && q.side == Side::Player, "{st:?}");
        }
        civil_stance(&mut inf, 0, Stance::Hostile);
        let q = &inf.squads[0];
        assert!(q.side == Side::Raider && !q.ward && !q.ally && q.posture == Posture::Hold);
    }

    #[test]
    fn the_test_scene_is_no_campaign() {
        let (content, _) = crate::content::data::load(Path::new("data")).unwrap();
        let mut cfg = GameConfig::load(Path::new("config/game.toml")).unwrap();
        let mut seed = GameSeed(5);
        let cli = Cli::parse(&["--test".to_string()]).unwrap();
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
        assert_eq!(run.scrap, 600, "the automatic run's test carry");
        assert_eq!(run.carry().squads[0].fallen, vec!["mg".to_owned()]);
        assert!(!cfg.infantry.squad.contains(&"mg".to_owned()), "the tank's squad is the one carried");
        assert!(!dir.join("run.toml").exists(), "the automatic run writes only when it enters a sector");
        // the world is built on a stage of modules with the look of the sector's biome (its sites from the sector)
        let spec = run.save.camp.node_spec(run.save.node);
        assert_eq!(run.pick.biome.as_deref(), Some(spec.biome.as_str()));
        assert_eq!(run.pick.layout.as_deref(), Some(spec.layout.as_str()));
        assert_eq!(run.pick.geos.as_ref().map(Vec::len), Some(spec.geos.len()));
        let stage = run.modules.as_ref().expect("a sector's stage of modules");
        let look = crate::world::modular::campaign_look(stage, &spec.biome, &spec.layout).expect("the biome's look");
        assert_eq!(stage.force_look.as_deref(), Some(look));
        assert_eq!(run.pick.size_m, Some((stage.tile_m * stage.tiles) as u32));
    }

    #[test]
    fn every_sector_of_a_region_is_a_land_the_world_can_build() {
        let (content, _) = crate::content::data::load(Path::new("data")).unwrap();
        let cfg = GameConfig::load(Path::new("config/game.toml")).unwrap();
        let cat = Catalog::from_content(&content);
        for seed in [1_u32, 77, 4242] {
            let camp = Camp::new(&cat, seed);
            for n in 0..camp.nodes.len() {
                let p = sector_pick(&camp, n).unwrap_or_else(|e| panic!("seed {seed}, sector {n}: {e}"));
                p.check(&cfg.map).unwrap_or_else(|e| panic!("seed {seed}, sector {n}: {e}"));
            }
        }
    }
}
