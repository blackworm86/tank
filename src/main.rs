//! Starts Rustline Commander: reads the command line and the values file, then runs the game.
//!
//! `cargo run --release` plays; `-- --smoke` draws a few frames and exits; `-- --shot <file.png>` takes one
//! screenshot and exits. Both automatic runs print one line with the frame numbers. Without `--config` the values
//! file is looked for under the working directory, next to the executable, then above it
//! ([`rustline::config::find_config`]), so a double click on the executable works too.

use std::{
    io::{self, BufRead as _},
    path::{Path, PathBuf},
    process::ExitCode,
    time::{SystemTime, UNIX_EPOCH},
};

use bevy::app::AppExit;
use rustline::{
    build_app,
    config::{DEFAULT_CONFIG_PATH, GameConfig, find_config, game_root},
    content::data,
    core::{Cli, GameSeed, RunMode},
};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let interactive = args.is_empty();
    let mut cli = match Cli::parse(&args) {
        Ok(c) => c,
        Err(e) => return fail(&format!("{e}\n{}", Cli::USAGE), interactive),
    };
    // with --moduli, --biome names the stage's look (config/modules.toml), not a biome of the game's own maps
    let look_id = if cli.moduli { cli.map.biome.take() } else { None };
    let Some(config_path) = cli.config_path.clone().or_else(locate_config) else {
        return fail(
            &format!("non trovo {DEFAULT_CONFIG_PATH} né qui, né accanto all'eseguibile, né sopra; indicalo con --config"),
            interactive,
        );
    };
    let config = match GameConfig::load(&config_path) {
        Ok(c) => c,
        Err(e) => return fail(&e.to_string(), interactive),
    };
    if let (Some(dir), None) = (&cli.collapse, &cli.case) {
        let names: Vec<String> = config.collapse_run.case.iter().map(|c| c.name.clone()).collect();
        return collapse_cases(&config_path, dir, &names);
    }
    if let Some(c) = &cli.case
        && !config.collapse_run.case.iter().any(|k| &k.name == c)
    {
        return fail(&format!("in [collapse_run] non c'è il caso «{c}»"), interactive);
    }
    // Step G1: the atlas of the tactical schemes, without the game
    if let Some(dir) = &cli.atlas {
        return atlas(&game_root(&config_path), dir, cli.map.biome.as_deref().unwrap_or("campagna"), cli.map.seed.unwrap_or(1), cli.count.unwrap_or(10));
    }
    // The game's data (ADR-0002): wrong data do not start the game, and the reason names file, entry and field.
    let root = game_root(&config_path);
    let data_dir = root.join(&config.data.dir);
    let content = match data::load(&data_dir) {
        Ok((c, r)) => {
            println!("rustline dati: {} ({} avvisi)", c.counts(), r.warnings.len());
            c
        }
        Err(r) => return fail(&format!("i dati in {} sono sbagliati:
{r}", data_dir.display()), interactive),
    };
    let reload_s = config.data.reload_s;
    let mode = RunMode::from_cli(&cli, &config.run);
    // Porting phase 9: a map picked on the command line (`--map`, `--biome`, ...), checked before the window opens.
    let mut config = config;
    // --gis: the map of a real place (tools/gis-import, a test the director rejected: the game's maps are procedural).
    // Its size is the pack's; the picks of the map do not go with it.
    let gis_dir = cli.gis.clone();
    let gis_pack = match &gis_dir {
        Some(dir) => {
            if cli.map.biome.is_some() || cli.map.layout.is_some() || cli.map.geo.is_some() || cli.map.shape.is_some() || cli.map.size.is_some() {
                return fail("--gis non va con --biome, --layout, --geo, --shape o --size: la mappa è quella del pacco", interactive);
            }
            let dir = if dir.is_absolute() { dir.clone() } else { root.join(dir) };
            match rustline::world::gis::GisPack::load(&dir) {
                Ok(p) => Some(p),
                Err(e) => return fail(&format!("il pacco {} non si legge: {e}", dir.display()), interactive),
            }
        }
        None => None,
    };
    let pick = if gis_pack.is_some() {
        None
    } else if cli.sandbox && {
        let mut m = cli.map.clone();
        m.seed = None;
        !m.any()
    } {
        // the sandbox's own procedural map, the same every time unless --seed picks another
        let p = config.sandbox.pick();
        if let Err(e) = p.check(&config.map) {
            return fail(&format!("[sandbox]: {e}"), interactive);
        }
        config.sim.seed = cli.map.seed.unwrap_or(config.sandbox.seed);
        Some(p)
    } else if cli.map.any() {
        let m = &cli.map;
        let p = match rustline::world::geography::MapPick::from_ids(m.biome.as_deref(), m.layout.as_deref(), m.geo.as_deref(), m.shape.as_deref(), m.size) {
            Ok(p) => rustline::world::geography::MapPick { kind: m.kind.clone(), ..p },
            Err(e) => return fail(&e, interactive),
        };
        if let Err(e) = p.check(&config.map) {
            return fail(&e, interactive);
        }
        if let Some(s) = m.seed {
            config.sim.seed = s;
        }
        if matches!(mode, RunMode::Map { .. }) {
            rustline::presentation::map_view::overview_config(&mut config);
        }
        Some(p)
    } else {
        None
    };
    // The `--ai` run plays on the world `[ai_run] seed` names (0: the usual one), so its proof can be repeated.
    let wanted = if matches!(mode, RunMode::Ai { .. }) && config.ai_run.seed != 0 { config.ai_run.seed } else { config.sim.seed };
    // The `--fx` run too, on `[fx_run] seed`: its checks (the crater floods, the leg burns) must not depend on chance.
    let wanted = if matches!(mode, RunMode::Fx { .. }) && config.fx_run.seed != 0 { config.fx_run.seed } else { wanted };
    let mut seed = GameSeed::resolve(wanted, clock_seed());
    // The campaign (--run, --campaign): the run's sector decides the seed (porting P7-P8).
    let campaign = match rustline::campaign::prepare_run(&cli, &root, &content, &mut config, &mut seed) {
        Ok(c) => c,
        Err(e) => return fail(&e, interactive),
    };
    // The sandbox (src/systems/sandbox.rs) applies a hull on the values file as it was before `--hull`.
    let sandbox = cli.sandbox.then(|| rustline::systems::sandbox::Sandbox::new(config.clone()));
    // The command vehicle: the campaign's (applied with its run), or `--hull` outside one; else the values file's light hull.
    let hull = match (&campaign, &cli.hull) {
        (Some(c), _) => c.save.hull.clone(),
        (None, Some(h)) => match rustline::systems::hull::apply(&mut config, &content, h) {
            Ok(_) => h.clone(),
            Err(e) => return fail(&e, interactive),
        },
        (None, None) => rustline::systems::hull::CONFIG_HULL.to_string(),
    };
    // A campaign's sector is built on its own land unless the command line picked one.
    let pick = pick.or_else(|| campaign.as_ref().map(|c| c.pick.clone()));
    // the map run as a campaign sector (`RUSTLINE_SECTOR=<faction>`, `nessuna`): its exit and settlement, to look at
    let pick = match (pick, std::env::var("RUSTLINE_SECTOR").ok().filter(|_| matches!(mode, RunMode::Map { .. }))) {
        (Some(mut p), Some(f)) => {
            p.camps = Some(2);
            let faction = (f != "nessuna").then_some(f);
            p.sector = Some(rustline::world::geography::SectorSites { outposts: 0, wrecks: 2, patrol_k: 0.35, fin: false, faction, ruins: false });
            Some(p)
        }
        (p, _) => p,
    };
    let pick = match &gis_pack {
        Some(p) => Some(rustline::world::geography::MapPick { size_m: Some(p.side as u32), ..Default::default() }),
        None => pick,
    };
    if gis_pack.is_some() && matches!(mode, RunMode::Map { .. }) {
        rustline::presentation::map_view::overview_config(&mut config);
    }
    // --tappa: a stage of the procedural map generator (src/world/stage.rs) on the biome's rules, its seed the run's
    let tappa = if cli.tappa {
        let path = root.join("config/biomes/campagna.toml");
        let c: rustline::world::scheme::SchemeCfg = match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| toml::from_str(&t).map_err(|e| e.to_string())) {
            Ok(c) => c,
            Err(e) => return fail(&format!("{}: {e}", path.display()), interactive),
        };
        let st = rustline::world::stage::plan(&c, seed.0);
        println!("rustline tappa: {} seme {}, {} × {} m in un quadrato di {} m, {} vie", c.name, seed.0, st.scheme.w, st.scheme.l, st.side, st.scheme.routes.len());
        Some(st)
    } else {
        None
    };
    let pick = match &tappa {
        Some(st) => Some(rustline::world::geography::MapPick { size_m: Some(st.side as u32), ..Default::default() }),
        None => pick,
    };
    // --moduli: a stage of modules (src/world/modular.rs) on config/modules.toml, its seed the run's
    let moduli = if cli.moduli {
        let path = root.join("config/modules.toml");
        let mut c: rustline::world::modular::ModCfg = match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| toml::from_str(&t).map_err(|e| e.to_string())) {
            Ok(c) => c,
            Err(e) => return fail(&format!("{}: {e}", path.display()), interactive),
        };
        // --biome names the stage's look (verde, deserto, allagato); without it the seed picks one
        if let Some(id) = &look_id {
            if !c.looks.iter().any(|l| &l.id == id) {
                return fail(&format!("--biome {id}: aspetti {}", c.looks.iter().map(|l| l.id.as_str()).collect::<Vec<_>>().join(", ")), interactive);
            }
            c.force_look = Some(id.clone());
        }
        let look = &c.looks[rustline::world::modular::look_of(&c, u64::from(seed.0))];
        println!("rustline moduli: {} seme {}, aspetto {}", c.name, seed.0, look.name);
        Some(c)
    } else {
        None
    };
    let pick = match &moduli {
        Some(c) => Some(rustline::world::geography::MapPick { size_m: Some((c.tile_m * c.tiles) as u32), ..Default::default() }),
        None => pick,
    };
    if moduli.is_some() && matches!(mode, RunMode::Map { .. }) {
        rustline::presentation::map_view::overview_config(&mut config);
    }
    if tappa.is_some() && matches!(mode, RunMode::Map { .. }) {
        rustline::presentation::map_view::overview_config(&mut config);
    }
    let mut app = build_app(config, mode, seed, &root);
    if let Some(st) = tappa {
        app.insert_resource(rustline::world::stage::StageMap(std::sync::Arc::new(st)));
    }
    if let Some(c) = moduli {
        app.insert_resource(rustline::world::modular::ModuleMap(std::sync::Arc::new(c)));
    }
    if let Some(p) = gis_pack {
        app.insert_resource(rustline::world::gis::GisMap(std::sync::Arc::new(p)));
    }
    if let Some(p) = pick {
        app.insert_resource(rustline::world::MapChoice(p));
    }
    if let Some(c) = campaign {
        app.insert_resource(c);
    }
    app.insert_resource(rustline::systems::hull::HullPick(hull));
    if let Some(sb) = sandbox {
        app.insert_resource(sb);
    }
    app.insert_resource(content);
    // P14: `--quality` fixes the graphics quality; without it the game picks it by itself.
    app.insert_resource(rustline::presentation::quality::QualityFixed(cli.quality.as_deref().and_then(rustline::presentation::quality::parse_level)));
    // In development the data reload with the game open (ADR-0002 §5); a release build reads them once.
    if cfg!(feature = "dev") {
        app.insert_resource(rustline::content::DataWatch::new(&data_dir, Some(&config_path), reload_s));
    }
    match app.run() {
        AppExit::Success => ExitCode::SUCCESS,
        AppExit::Error(code) => ExitCode::from(code.get()),
    }
}

/// `--collapse <folder>` without `--case`: each case of `[collapse_run]` in a process of its own, so each starts on a
/// fresh map (design/collapse-progressive.md section 8.1); fails when one does.
fn collapse_cases(config: &Path, dir: &Path, cases: &[String]) -> ExitCode {
    let Ok(exe) = std::env::current_exe() else { return fail("non trovo l'eseguibile per i casi del crollo", false) };
    let mut failed = Vec::new();
    for c in cases {
        println!("rustline crolli: caso «{c}»");
        let ok = std::process::Command::new(&exe)
            .arg("--config")
            .arg(config)
            .arg("--collapse")
            .arg(dir)
            .arg("--case")
            .arg(c)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            failed.push(c.as_str());
        }
    }
    println!("rustline crolli: {} casi, falliti {:?}", cases.len(), failed);
    if failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The values file under the working directory, next to the executable or above it.
fn locate_config() -> Option<PathBuf> {
    let cwd = std::env::current_dir().unwrap_or_default();
    let exe = std::env::current_exe().ok();
    find_config(&cwd, exe.as_deref().and_then(Path::parent), Path::is_file)
}

/// Prints why the game cannot start. Started with a double click (no arguments), the console would close at once:
/// it waits for Enter so the reason can be read.
/// `--atlas <dir>`: the biome's tactical schemes drawn into `<dir>/atlante.html` (rustline::world::atlas).
fn atlas(root: &Path, dir: &Path, biome: &str, seed: u64, count: u32) -> ExitCode {
    let file = root.join("config").join("biomes").join(format!("{biome}.toml"));
    let cfg: rustline::world::scheme::SchemeCfg = match std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| toml::from_str(&t).map_err(|e| e.to_string())) {
        Ok(c) => c,
        Err(e) => return fail(&format!("{}: {e}", file.display()), false),
    };
    match rustline::world::atlas::write(dir, &cfg, seed, count.max(1)) {
        Ok(n) => {
            println!("rustline atlante: {} schemi in {}, {n} passano tutte le misure", count.max(1), dir.join("atlante.html").display());
            ExitCode::SUCCESS
        }
        Err(e) => fail(&format!("l'atlante in {}: {e}", dir.display()), false),
    }
}

fn fail(message: &str, interactive: bool) -> ExitCode {
    eprintln!("Rustline Commander non parte: {message}");
    if interactive {
        eprintln!("Premi Invio per chiudere.");
        let _ = io::stdin().lock().lines().next();
    }
    ExitCode::from(2)
}

/// A fresh seed from the clock, for a values file that asks for a new seed each run.
fn clock_seed() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0)
}
