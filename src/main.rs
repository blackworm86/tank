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
    // --ritratti: the soldiers' portraits' contact sheet (design/ritratti.md), written without opening the window
    if let Some(path) = &cli.portraits {
        return portrait_sheet(path, cli.map.seed.unwrap_or(0));
    }
    // with --moduli, --biome names the stage's look (config/modules.toml), not a biome of the game's own maps
    let look_id = if cli.moduli { cli.map.biome.take() } else { None };
    // ... and --layout the mountain's impianto (altura, passo, diga: design/montagna.md M1)
    let layout_id = if cli.moduli { cli.map.layout.take() } else { None };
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
    // The game's data (ADR-0002): wrong data do not start the game, and the reason names file, entry and field.
    let root = game_root(&config_path);
    rustline::core::crash::install(&root);
    if cli.viewer {
        // the model viewer, for development: a window of its own, no game (src/presentation/visore.rs)
        return match rustline::presentation::visore::run(config, &root) {
            AppExit::Success => ExitCode::SUCCESS,
            AppExit::Error(code) => ExitCode::from(code.get()),
        };
    }
    let data_dir = root.join(&config.data.dir);
    let content = match data::load(&data_dir) {
        Ok((c, r)) => {
            println!("rustline dati: {} ({} avvisi)", c.counts(), r.warnings.len());
            c
        }
        Err(r) => return fail(&format!("i dati in {} sono sbagliati:
{r}", data_dir.display()), interactive),
    };
    // --banco: the balance bench (src/bench.rs), the fights of config/banco.toml played without opening the window
    // --banco-tappa: its stages alone (src/bench/stage.rs)
    if let Some((dir, stage_only)) = cli.bench.as_ref().map(|d| (d, false)).or(cli.bench_stage.as_ref().map(|d| (d, true))) {
        return bench_tables(&config, &content, &config_path.with_file_name("banco.toml"), dir, stage_only);
    }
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
    // The `--ai`, `--fx` and `--squad` runs play on the world their `seed` names (0: the usual one), so their proof can
    // be repeated: their checks (the crater floods, the leg burns, the men crouch by the house) must not depend on chance.
    let mut seed = GameSeed::resolve(rustline::core::wanted_seed(&mode, &config), clock_seed());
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
    // --moduli: a stage of modules (src/world/modular.rs) on config/modules.toml, its seed the run's
    let moduli = if cli.moduli {
        let path = root.join("config/modules.toml");
        let mut c: rustline::world::modular::ModCfg = match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| toml::from_str(&t).map_err(|e| e.to_string())) {
            Ok(c) => c,
            Err(e) => return fail(&format!("{}: {e}", path.display()), interactive),
        };
        if let Err(e) = rustline::world::modular::check_looks(&c) {
            return fail(&format!("{}: {e}", path.display()), interactive);
        }
        // --base (the development menu's «Base e prigione») or RUSTLINE_BASE=1: the Horde's base and its cage
        c.horde_base |= cli.base || rustline::world::modular::base_asked();
        c.prison |= c.horde_base;
        // --relay (the development menu's «Ponte radio») or RUSTLINE_RELAY=1: the Horde's radio relay
        c.relay |= cli.relay || rustline::world::modular::relay_asked();
        // --cantiere (the development menu's «Cantiere») or RUSTLINE_SITE=1: the building site of the Horde's outpost
        c.site |= cli.site || rustline::world::modular::site_asked();
        // --biome names the stage's look (verde, deserto, allagato, montagna); without it the seed picks one
        if let Some(id) = &look_id {
            if !c.looks.iter().any(|l| &l.id == id) {
                return fail(&format!("--biome {id}: aspetti {}", c.looks.iter().map(|l| l.id.as_str()).collect::<Vec<_>>().join(", ")), interactive);
            }
            c.force_look = Some(id.clone());
        }
        // --layout names an impianto of a grammar (src/world/modular.rs LAYOUTS: the development menu reads the same)
        if let Some(id) = &layout_id
            && let Err(e) = rustline::world::modular::force_layout(&mut c, id)
        {
            return fail(&e, interactive);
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
    let mut app = build_app(config, mode, seed, &root);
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
fn fail(message: &str, interactive: bool) -> ExitCode {
    eprintln!("Rustline Commander non parte: {message}");
    if interactive {
        eprintln!("Premi Invio per chiudere.");
        let _ = io::stdin().lock().lines().next();
    }
    ExitCode::from(2)
}

/// Plays the fights of the bench file at `file` (config/banco.toml) and writes `duelli.md`, `scontri.md`,
/// `obiettivi.md` (the balance's targets, green or red), `banco.csv` and, with its `[run]`, `corsa.md` into `dir`; with
/// its `[stage]`, `tappa.md` too (the Horde on whole stages, `rustline::bench::stage`), and that alone with
/// `stage_only`.
fn bench_tables(config: &GameConfig, content: &data::Content, file: &Path, dir: &Path, stage_only: bool) -> ExitCode {
    use rustline::bench::{Bench, BenchCfg, stage};
    let started = std::time::Instant::now();
    let cfg = match BenchCfg::load(file) {
        Ok(c) => c,
        Err(e) => return fail(&e, false),
    };
    let mut files: Vec<(&str, String)> = Vec::new();
    let (mut green, mut all) = (0, 0);
    if !stage_only {
        let bench = match Bench::new(config, content, &cfg) {
            Ok(b) => b,
            Err(e) => return fail(&e, false),
        };
        let rep = bench.run();
        files.extend([("duelli.md", bench.duels_md(&rep)), ("scontri.md", bench.fights_md(&rep)), ("obiettivi.md", bench.targets_md(&rep)), ("banco.csv", bench.csv(&rep))]);
        if let (Some(r), Some(rc)) = (&rep.runs, &cfg.run) {
            files.push(("corsa.md", rustline::bench::run::runs_md(r, rc)));
        }
        let games = (rep.duels.len() + rep.fights.len()) as u32 * cfg.runs;
        let checks = bench.checks(&rep);
        green += checks.iter().filter(|c| c.ok).count();
        all += checks.len();
        println!("rustline banco: {} duelli e {} righe di scontri, {games} partite in {:.0} s", rep.duels.len(), rep.fights.len(), started.elapsed().as_secs_f32());
    }
    match &cfg.stage {
        Some(sc) => {
            let stage_started = std::time::Instant::now();
            let mc = match rustline::world::modular::load_cfg(&file.with_file_name("modules.toml")) {
                Ok(c) => c,
                Err(e) => return fail(&e, false),
            };
            let rep = stage::play_stages(config, &mc, sc);
            let checks = stage::checks(sc, &rep);
            let ok = checks.iter().filter(|c| c.ok).count();
            green += ok;
            all += checks.len();
            files.push(("tappa.md", stage::stage_md(sc, &rep)));
            println!("rustline banco: {} tappe in {:.0} s ({} non nate), obiettivi della tappa {ok} verdi, {} rossi", rep.plays.len(), stage_started.elapsed().as_secs_f32(), rep.failed.len(), checks.len() - ok);
        }
        None if stage_only => return fail(&format!("{} non ha [stage]", file.display()), false),
        None => {}
    }
    if let Err(e) = std::fs::create_dir_all(dir) {
        return fail(&format!("non riesco a creare {}: {e}", dir.display()), false);
    }
    for (name, text) in files {
        if let Err(e) = std::fs::write(dir.join(name), text) {
            return fail(&format!("non riesco a scrivere {}: {e}", dir.join(name).display()), false);
        }
    }
    println!("rustline banco: obiettivi {green} verdi, {} rossi su {all}, tabelle in {}", all - green, dir.display());
    ExitCode::SUCCESS
}

/// A fresh seed from the clock, for a values file that asks for a new seed each run.
fn clock_seed() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0)
}

/// Writes the contact sheet of 48 generated portraits at `path`, three times larger (the faces of seeds `base`..),
/// and beside it `<name>-facce.png`: every face of the first ten, a wound degree worse a row.
fn portrait_sheet(path: &Path, base: u64) -> ExitCode {
    use rustline::presentation::portrait::{Kit, PortraitCfg, contact_sheet, face_seed, faces_sheet, save_png};
    let (kit, cfg) = (Kit::builtin(), PortraitCfg::builtin());
    let seeds: Vec<u64> = (0..48).map(|i| face_seed(&[base, i])).collect();
    let (w, h, px) = contact_sheet(&seeds, 8, kit, cfg);
    let faces = path.with_file_name(format!("{}-facce.png", path.file_stem().and_then(|s| s.to_str()).unwrap_or("ritratti")));
    let (fw, fh, fpx) = faces_sheet(&seeds[..10], kit, cfg);
    match save_png(path, w, h, &px, 3).and_then(|()| save_png(&faces, fw, fh, &fpx, 3)) {
        Ok(()) => {
            println!("rustline ritratti: {} ({} x {}), {}", path.display(), w * 3, h * 3, faces.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("rustline ritratti: {e}");
            ExitCode::FAILURE
        }
    }
}
