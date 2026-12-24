//! The command line: which values file to read and whether this is an automatic run.

use std::path::PathBuf;

use bevy::prelude::Resource;

use crate::config::RunCfg;

/// What the command line asked for, before the values file is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cli {
    /// The values file named with `--config`; `None` lets [`crate::config::find_config`] look for it.
    pub config_path: Option<PathBuf>,
    /// `--smoke`: start, draw a few frames, exit.
    pub smoke: bool,
    /// `--shot <file>`: start, take one screenshot, exit.
    pub shot: Option<PathBuf>,
    /// `--collapse <dir>`: start, cut the test row's buildings, take three screenshots into the folder, print the
    /// collapse checks, exit (P3).
    pub collapse: Option<PathBuf>,
    /// `--case <name>` with `--collapse`: that case of `[collapse_run]` only; without it each case runs in a process
    /// of its own, one after the other (design/collapse-progressive.md section 8.1).
    pub case: Option<String>,
    /// `--squad <dir>`: start, give the squad an order to cover in the tactical pause, take two screenshots into the
    /// folder, print where the men ended, exit (P4).
    pub squad: Option<PathBuf>,
    /// `--mission <dir>`: start, send the squad at the raiders with the coax firing, then the tank at the exit; four
    /// screenshots into the folder (start, fight, victory, defeat), the fight's numbers, exit (P5).
    pub mission: Option<PathBuf>,
    /// `--fx <dir>`: start, burst a shell on a river's bank and two incendiaries on the water tower's legs; four
    /// screenshots into the folder (the burst, the crater flooded, the fire, what it burnt), exit (P6).
    pub fx: Option<PathBuf>,
    /// `--ai <dir>`: start, walk the patrol band through its states (a gun heard, the squad sent at it, the squad gone);
    /// a screenshot of each with the F3 spheres, exit (design/enemy-ai.md A1).
    pub ai: Option<PathBuf>,
    /// `--map <dir>` with its picks (porting phase 9): generate a big map by the JS's rules, two screenshots of it into
    /// the folder (from high up and from the start's corner), exit. The picks work in play too.
    pub map: MapArgs,
    /// Play the campaign (porting P7-P8) from the title screen: the saved run picked up where it was saved, or a new
    /// one. What a start without arguments does (a double click on the executable); `--run` says it too.
    pub run: bool,
    /// `--test`: the test scene played straight, without title or campaign (the map's picks, `--gis` and `--hull`
    /// play it too).
    pub test: bool,
    /// `--sandbox`: the test scene as the sandbox (src/systems/sandbox.rs): the enemies' range, held still until
    /// asked, the workshop free, the tank put back and its hull changed without leaving. Plays the test scene too.
    pub sandbox: bool,
    /// `--campaign <dir>`: start a new campaign in that folder (its save there), take screenshots of the region and of
    /// the first sector entered, print the save checked back, exit (porting P7-P8).
    pub campaign: Option<PathBuf>,
    /// `--hud <dir>`: start, give the squad an order, then the HUD, the sector map, the tank screen and the workshop
    /// on screen, a screenshot of each into the folder, exit (porting phases 4 and 5).
    pub hud: Option<PathBuf>,
    /// `--aids <dir>`: start, set up the scenes of the command aids the port first left out (x-ray, the radio hold,
    /// the order previews, production/porting-gaps/ui-comandi.md), a screenshot of each into the folder, exit.
    pub aids: Option<PathBuf>,
    /// `--sight <dir>`: the gunner's sight on screen (porting gaps, "carro e puntamento"): the turret swinging and
    /// reloading, on line, a wall in the way, the coax held, a Horde vehicle under the ring and the tactical pause, a
    /// screenshot of each into the folder, exit.
    pub sight: Option<PathBuf>,
    /// `--gis <folder>`: the map of a real place, from a pack the converter wrote (tools/gis-import); the picks of the
    /// map do not go with it. Plays on it, or with `--map` takes the screenshots of it.
    pub gis: Option<PathBuf>,
    /// `--quality <0-3 | minima | bassa | media | alta>`: the graphics quality fixed, the automatic choice off (P14).
    pub quality: Option<String>,
    /// `--hull <apc | light | mbt>`: the command vehicle outside a campaign (a campaign's hull is its save's, picked on
    /// the title).
    pub hull: Option<String>,
    /// `--visore`: the model viewer, for development (src/presentation/visore.rs): every model of the game in 3D.
    pub viewer: bool,
    /// `--moduli`: play on a stage of modules (src/world/modular.rs, config/modules.toml), its seed `--seed`.
    pub moduli: bool,
    /// `--base`: with `--moduli`, the stage has the Horde's base and its cage where it has an outpost of the raiders'
    /// (design/ia-generale.md §4; the development menu's «Base e prigione»).
    pub base: bool,
    /// `--relay`: with `--moduli`, the stage has the Horde's radio relay by its outpost's camp (design/ia-generale.md
    /// §3.1; the development menu's «Ponte radio»).
    pub relay: bool,
    /// `--cantiere`: with `--moduli`, the stage has the building site of the Horde's outpost by its outpost's camp
    /// (design/ia-generale.md §3.1; the development menu's «Cantiere»).
    pub site: bool,
    /// `--ritratti <file.png>`: writes a contact sheet of 48 generated soldiers' portraits (design/ritratti.md) and
    /// exits, no window; `--seed` shifts the faces.
    pub portraits: Option<PathBuf>,
    /// `--banco <folder>`: plays the fights of config/banco.toml again and again without a window and writes their
    /// tables into the folder (the balance bench, `crate::bench`), then exits.
    pub bench: Option<PathBuf>,
    /// `--banco-tappa <folder>`: plays only the bench's stages (`[stage]` of config/banco.toml, `crate::bench::stage`)
    /// and writes `tappa.md` into the folder, then exits.
    pub bench_stage: Option<PathBuf>,
}

/// `--map <dir>` and the picks of the map: `--biome <id>`, `--layout <id>`, `--geo <id>[,<id>]`, `--shape <id>`,
/// `--size <m>`, `--seed <n>`. A pick without `--map` plays on that map.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MapArgs {
    /// The screenshots' folder.
    pub dir: Option<PathBuf>,
    /// The biome's id.
    pub biome: Option<String>,
    /// The layout's id.
    pub layout: Option<String>,
    /// The geographies, comma separated.
    pub geo: Option<String>,
    /// The shape's id.
    pub shape: Option<String>,
    /// The map type's id (design/terrain-rules.md T2).
    pub kind: Option<String>,
    /// The map's side, metres.
    pub size: Option<u32>,
    /// The run's seed, over `[sim] seed`.
    pub seed: Option<u64>,
}

impl MapArgs {
    /// True when any pick or `--map` was given.
    pub fn any(&self) -> bool {
        *self != MapArgs::default()
    }
}

impl Cli {
    /// How to call the game.
    pub const USAGE: &'static str = "usage: rustline [--config <file>] [--smoke | --shot <file.png> | --collapse <folder> [--case <name>] | --squad <folder> | --mission <folder> | --fx <folder> | --ai <folder> | --map <folder> | --run | --test | --sandbox | --campaign <folder> | --hud <folder> | --aids <folder> | --sight <folder>] [--moduli] [--base] [--relay] [--cantiere] [--biome <id>] [--layout <id>] [--geo <id>[,<id>]] [--shape <id>] [--type <id>] [--size <m>] [--seed <n>] [--quality <0-3>] [--hull <apc|light|mbt>] [--ritratti <file.png>] [--banco <folder>] [--banco-tappa <folder>] [--visore]";

    /// Reads the arguments after the program name.
    pub fn parse(args: &[String]) -> Result<Self, String> {
        let mut cli = Cli { config_path: None, smoke: false, shot: None, collapse: None, case: None, squad: None, mission: None, fx: None, ai: None, map: MapArgs::default(), run: false, test: false, sandbox: false, campaign: None, hud: None, aids: None, sight: None, gis: None, quality: None, hull: None, viewer: false, moduli: false, base: false, relay: false, site: false, portraits: None, bench: None, bench_stage: None };
        let mut it = args.iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "--config" => cli.config_path = Some(it.next().ok_or("--config needs a file")?.into()),
                "--smoke" => cli.smoke = true,
                "--shot" => cli.shot = Some(it.next().ok_or("--shot needs a file")?.into()),
                "--collapse" => cli.collapse = Some(it.next().ok_or("--collapse needs a folder")?.into()),
                "--case" => cli.case = Some(it.next().ok_or("--case needs a name")?.clone()),
                "--squad" => cli.squad = Some(it.next().ok_or("--squad needs a folder")?.into()),
                "--mission" => cli.mission = Some(it.next().ok_or("--mission needs a folder")?.into()),
                "--fx" => cli.fx = Some(it.next().ok_or("--fx needs a folder")?.into()),
                "--ai" => cli.ai = Some(it.next().ok_or("--ai needs a folder")?.into()),
                "--map" => cli.map.dir = Some(it.next().ok_or("--map needs a folder")?.into()),
                "--biome" => cli.map.biome = Some(it.next().ok_or("--biome needs a name")?.clone()),
                "--layout" => cli.map.layout = Some(it.next().ok_or("--layout needs a name")?.clone()),
                "--geo" => cli.map.geo = Some(it.next().ok_or("--geo needs a name")?.clone()),
                "--shape" => cli.map.shape = Some(it.next().ok_or("--shape needs a name")?.clone()),
                "--type" => cli.map.kind = Some(it.next().ok_or("--type needs a name")?.clone()),
                "--size" => cli.map.size = Some(it.next().ok_or("--size needs metres")?.parse().map_err(|_| "--size needs whole metres")?),
                "--seed" => cli.map.seed = Some(it.next().ok_or("--seed needs a number")?.parse().map_err(|_| "--seed needs a whole number")?),
                "--run" => cli.run = true,
                "--test" => cli.test = true,
                "--sandbox" => (cli.test, cli.sandbox) = (true, true),
                "--moduli" => cli.moduli = true,
                "--visore" => cli.viewer = true,
                "--base" => cli.base = true,
                "--relay" => cli.relay = true,
                "--cantiere" => cli.site = true,
                "--ritratti" => cli.portraits = Some(it.next().ok_or("--ritratti needs a file")?.into()),
                "--banco" => cli.bench = Some(it.next().ok_or("--banco needs a folder")?.into()),
                "--banco-tappa" => cli.bench_stage = Some(it.next().ok_or("--banco-tappa needs a folder")?.into()),
                "--gis" => cli.gis = Some(it.next().ok_or("--gis needs a folder")?.into()),
                "--campaign" => cli.campaign = Some(it.next().ok_or("--campaign needs a folder")?.into()),
                "--hud" => cli.hud = Some(it.next().ok_or("--hud needs a folder")?.into()),
                "--aids" => cli.aids = Some(it.next().ok_or("--aids needs a folder")?.into()),
                "--sight" => cli.sight = Some(it.next().ok_or("--sight needs a folder")?.into()),
                "--hull" => {
                    let h = it.next().ok_or("--hull needs a hull")?;
                    if !crate::systems::hull::HULL_IDS.contains(&h.as_str()) {
                        return Err(format!("--hull takes {}, not '{h}'", crate::systems::hull::HULL_IDS.join(", ")));
                    }
                    cli.hull = Some(h.clone());
                }
                "--quality" => {
                    let q = it.next().ok_or("--quality needs a level")?;
                    if crate::presentation::quality::parse_level(q).is_none() {
                        return Err(format!("--quality takes 0-3 or minima, bassa, media, alta, not '{q}'"));
                    }
                    cli.quality = Some(q.clone());
                }
                other => return Err(format!("unknown argument '{other}'")),
            }
        }
        if u8::from(cli.smoke) + u8::from(cli.shot.is_some()) + u8::from(cli.collapse.is_some()) + u8::from(cli.squad.is_some()) + u8::from(cli.mission.is_some()) + u8::from(cli.fx.is_some()) + u8::from(cli.ai.is_some()) + u8::from(cli.map.dir.is_some()) + u8::from(cli.run) + u8::from(cli.campaign.is_some()) + u8::from(cli.hud.is_some()) + u8::from(cli.aids.is_some()) + u8::from(cli.sight.is_some()) + u8::from(cli.test) > 1 {
            return Err("--smoke, --shot, --collapse, --squad, --mission, --fx, --ai, --map, --run, --test, --campaign, --hud, --aids and --sight are different runs: pick one".into());
        }
        if cli.case.is_some() && cli.collapse.is_none() {
            return Err("--case goes with --collapse".into());
        }
        // No run asked for, no map picked: the game as the player starts it, on the title screen.
        let other = cli.smoke || cli.shot.is_some() || cli.collapse.is_some() || cli.squad.is_some() || cli.mission.is_some() || cli.fx.is_some() || cli.ai.is_some() || cli.campaign.is_some() || cli.hud.is_some() || cli.aids.is_some() || cli.sight.is_some();
        if !cli.test && !other && !cli.map.any() && cli.gis.is_none() && cli.hull.is_none() {
            cli.run = true;
        }
        Ok(cli)
    }
}

/// How this run ends.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub enum RunMode {
    /// The player closes the window.
    Play,
    /// Exits cleanly after `frames` frames and prints the frame numbers.
    Smoke {
        /// Frames drawn before exiting.
        frames: u32,
    },
    /// Takes a screenshot on frame `at`, prints the frame numbers and exits `exit_after` frames later.
    Shot {
        /// The image file.
        path: PathBuf,
        /// The frame of the screenshot.
        at: u32,
        /// Frames waited after it so the file is written.
        exit_after: u32,
    },
    /// Cuts the test row's buildings (`[collapse_run]`), takes screenshots before, during and after into `dir`, prints
    /// the collapse checks and exits `exit_after` frames after the last screenshot.
    Collapse {
        /// The folder of the screenshots.
        dir: PathBuf,
        /// Frames waited after the last screenshot so the file is written.
        exit_after: u32,
        /// The case of `[collapse_run]` (its name); `None` for the first.
        case: Option<String>,
    },
    /// Gives the squad an order to cover by the brick house in the tactical pause (`[squad_run]`), takes screenshots
    /// of the orders and of the men in cover into `dir`, prints where they ended and exits `exit_after` frames later.
    Squad {
        /// The folder of the screenshots.
        dir: PathBuf,
        /// Frames waited after the last screenshot so the file is written.
        exit_after: u32,
    },
    /// Plays the mission by itself (`[mission_run]`): the squad at the raiders with the coax firing, then the tank at
    /// the exit and Enter; screenshots of the start, the fight, the victory and the defeat screens into `dir`; prints
    /// the fight's numbers and exits `exit_after` frames later.
    Mission {
        /// The folder of the screenshots.
        dir: PathBuf,
        /// Frames waited after the last screenshot so the file is written.
        exit_after: u32,
    },
    /// Bursts a shell on a river's bank and two incendiaries on the water tower's legs (`[fx_run]`), takes screenshots
    /// of the burst, the flooded crater, the fire and what it burnt into `dir`, prints what happened and exits
    /// `exit_after` frames later (P6).
    Fx {
        /// The folder of the screenshots.
        dir: PathBuf,
        /// Frames waited after the last screenshot so the file is written.
        exit_after: u32,
    },
    /// Walks the patrol band through its states (`[ai_run]`), a screenshot of each into `dir` with the F3 spheres,
    /// prints how long each took and exits `exit_after` frames later (design/enemy-ai.md A1).
    Ai {
        /// The folder of the screenshots.
        dir: PathBuf,
        /// Frames waited after the last screenshot so the file is written.
        exit_after: u32,
    },
    /// Shows the generated map from high up and from the start's corner, a screenshot of each into `dir`, and exits
    /// `exit_after` frames later (porting phase 9).
    Map {
        /// The folder of the screenshots.
        dir: PathBuf,
        /// Frames waited after the last screenshot so the file is written.
        exit_after: u32,
    },
    /// The interface on screen (porting phases 4 and 5): the HUD with the squad under orders, the sector map, the
    /// tank screen and the workshop's two tabs, a screenshot of each into `dir`; exits `exit_after` frames later.
    Hud {
        /// The folder of the screenshots.
        dir: PathBuf,
        /// Frames waited after the last screenshot so the file is written.
        exit_after: u32,
    },
    /// The gunner's sight on screen (porting gaps, "carro e puntamento"): a screenshot of each of its states into
    /// `dir` (src/presentation/reticle.rs `drive_sight_run`); exits `exit_after` frames later.
    Sight {
        /// The folder of the screenshots.
        dir: PathBuf,
        /// Frames waited after the last screenshot so the file is written.
        exit_after: u32,
    },
    /// The command aids on screen (production/porting-gaps/ui-comandi.md): each aid's scene set up and a screenshot of
    /// it into `dir`; exits `exit_after` frames later.
    Aids {
        /// The folder of the screenshots.
        dir: PathBuf,
        /// Frames waited after the last screenshot so the file is written.
        exit_after: u32,
    },
}

impl RunMode {
    /// The run the command line asked for, with its frame counts from the values file.
    pub fn from_cli(cli: &Cli, run: &RunCfg) -> Self {
        if let Some(dir) = &cli.collapse {
            return RunMode::Collapse { dir: dir.clone(), exit_after: run.shot_exit_frames, case: cli.case.clone() };
        }
        if let Some(dir) = &cli.squad {
            return RunMode::Squad { dir: dir.clone(), exit_after: run.shot_exit_frames };
        }
        if let Some(dir) = &cli.mission {
            return RunMode::Mission { dir: dir.clone(), exit_after: run.shot_exit_frames };
        }
        if let Some(dir) = &cli.fx {
            return RunMode::Fx { dir: dir.clone(), exit_after: run.shot_exit_frames };
        }
        if let Some(dir) = &cli.ai {
            return RunMode::Ai { dir: dir.clone(), exit_after: run.shot_exit_frames };
        }
        if let Some(dir) = &cli.map.dir {
            return RunMode::Map { dir: dir.clone(), exit_after: run.shot_exit_frames };
        }
        if let Some(dir) = &cli.hud {
            return RunMode::Hud { dir: dir.clone(), exit_after: run.shot_exit_frames };
        }
        if let Some(dir) = &cli.aids {
            return RunMode::Aids { dir: dir.clone(), exit_after: run.shot_exit_frames };
        }
        if let Some(dir) = &cli.sight {
            return RunMode::Sight { dir: dir.clone(), exit_after: run.shot_exit_frames };
        }
        match (&cli.shot, cli.smoke) {
            (Some(path), _) => {
                RunMode::Shot { path: path.clone(), at: run.shot_after_frames, exit_after: run.shot_exit_frames }
            }
            (None, true) => RunMode::Smoke { frames: run.smoke_frames },
            (None, false) => RunMode::Play,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn run_cfg() -> RunCfg {
        RunCfg { smoke_frames: 7, shot_after_frames: 11, shot_exit_frames: 3, script_aim_m: 30.0, script_aim_deg: 0.0, script_fire_after_s: 1.0 }
    }

    #[test]
    fn no_arguments_is_the_campaign_on_the_title_with_the_values_file_left_to_find() {
        let cli = Cli::parse(&[]).unwrap();
        assert_eq!(cli.config_path, None);
        assert!(cli.run && !cli.test, "a double click opens the title screen");
        assert_eq!(RunMode::from_cli(&cli, &run_cfg()), RunMode::Play);
        assert!(Cli::parse(&args(&["--config", "x.toml", "--quality", "bassa"])).unwrap().run);
    }

    #[test]
    fn the_test_scene_is_asked_for() {
        assert!(Cli::parse(&args(&["--sandbox"])).is_ok_and(|c| c.test && c.sandbox && !c.run), "the sandbox plays the test scene");
        let cli = Cli::parse(&args(&["--test"])).unwrap();
        assert!(cli.test && !cli.run);
        assert_eq!(RunMode::from_cli(&cli, &run_cfg()), RunMode::Play);
        assert!(!Cli::parse(&args(&["--seed", "4"])).unwrap().run, "a map's pick plays the test scene");
        assert!(!Cli::parse(&args(&["--hull", "mbt"])).unwrap().run);
        assert!(!Cli::parse(&args(&["--smoke"])).unwrap().run);
        assert!(Cli::parse(&args(&["--test", "--run"])).is_err());
    }

    #[test]
    fn smoke_takes_its_frames_from_the_values_file() {
        let cli = Cli::parse(&args(&["--smoke"])).unwrap();
        assert_eq!(RunMode::from_cli(&cli, &run_cfg()), RunMode::Smoke { frames: 7 });
    }

    #[test]
    fn shot_takes_its_file_and_frames() {
        let cli = Cli::parse(&args(&["--config", "x.toml", "--shot", "a.png"])).unwrap();
        assert_eq!(cli.config_path, Some(PathBuf::from("x.toml")));
        assert_eq!(
            RunMode::from_cli(&cli, &run_cfg()),
            RunMode::Shot { path: "a.png".into(), at: 11, exit_after: 3 }
        );
    }

    #[test]
    fn collapse_takes_its_folder_and_is_one_run_only() {
        let cli = Cli::parse(&args(&["--collapse", "out"])).unwrap();
        assert_eq!(RunMode::from_cli(&cli, &run_cfg()), RunMode::Collapse { dir: "out".into(), exit_after: 3, case: None });
        assert!(Cli::parse(&args(&["--collapse", "out", "--smoke"])).is_err());
        let cli = Cli::parse(&args(&["--collapse", "out", "--case", "mezzo"])).unwrap();
        assert_eq!(RunMode::from_cli(&cli, &run_cfg()), RunMode::Collapse { dir: "out".into(), exit_after: 3, case: Some("mezzo".into()) });
        assert!(Cli::parse(&args(&["--case", "mezzo"])).is_err(), "--case alone");
    }

    #[test]
    fn squad_takes_its_folder_and_is_one_run_only() {
        let cli = Cli::parse(&args(&["--squad", "out"])).unwrap();
        assert_eq!(RunMode::from_cli(&cli, &run_cfg()), RunMode::Squad { dir: "out".into(), exit_after: 3 });
        assert!(Cli::parse(&args(&["--squad", "out", "--collapse", "x"])).is_err());
    }

    #[test]
    fn mission_takes_its_folder_and_is_one_run_only() {
        let cli = Cli::parse(&args(&["--mission", "out"])).unwrap();
        assert_eq!(RunMode::from_cli(&cli, &run_cfg()), RunMode::Mission { dir: "out".into(), exit_after: 3 });
        assert!(Cli::parse(&args(&["--mission", "out", "--squad", "x"])).is_err());
    }

    #[test]
    fn hud_takes_its_folder_and_is_one_run_only() {
        let cli = Cli::parse(&args(&["--hud", "out"])).unwrap();
        assert_eq!(RunMode::from_cli(&cli, &run_cfg()), RunMode::Hud { dir: "out".into(), exit_after: 3 });
        let cli = Cli::parse(&args(&["--aids", "out"])).unwrap();
        assert_eq!(RunMode::from_cli(&cli, &run_cfg()), RunMode::Aids { dir: "out".into(), exit_after: 3 });
        assert!(Cli::parse(&args(&["--aids", "out", "--hud", "x"])).is_err());
        assert!(Cli::parse(&args(&["--hud", "out", "--mission", "x"])).is_err());
    }

    #[test]
    fn a_flag_without_its_file_is_refused() {
        assert!(Cli::parse(&args(&["--shot"])).is_err());
        assert!(Cli::parse(&args(&["--config"])).is_err());
    }

    #[test]
    fn an_unknown_argument_is_refused_naming_it() {
        assert!(Cli::parse(&args(&["--fast"])).unwrap_err().contains("--fast"));
    }

    #[test]
    fn smoke_and_shot_together_are_refused() {
        assert!(Cli::parse(&args(&["--smoke", "--shot", "a.png"])).is_err());
    }

    #[test]
    fn map_takes_its_folder_and_picks() {
        let cli = Cli::parse(&args(&["--map", "out", "--biome", "ice", "--geo", "river,hills", "--size", "224", "--seed", "7"])).unwrap();
        assert_eq!(cli.map.dir, Some(PathBuf::from("out")));
        assert_eq!((cli.map.biome.as_deref(), cli.map.geo.as_deref(), cli.map.size, cli.map.seed), (Some("ice"), Some("river,hills"), Some(224), Some(7)));
        assert_eq!(RunMode::from_cli(&cli, &run_cfg()), RunMode::Map { dir: "out".into(), exit_after: run_cfg().shot_exit_frames });
        assert!(Cli::parse(&args(&["--map", "out", "--ai", "x"])).is_err());
        assert!(Cli::parse(&args(&["--size", "big"])).is_err());
        assert_eq!(Cli::parse(&args(&["--quality", "bassa"])).unwrap().quality.as_deref(), Some("bassa"));
        assert!(Cli::parse(&args(&["--quality", "9"])).is_err());
        assert_eq!(Cli::parse(&args(&["--hull", "mbt"])).unwrap().hull.as_deref(), Some("mbt"));
        assert!(Cli::parse(&args(&["--hull", "tiger"])).is_err());
        assert!(Cli::parse(&args(&["--biome", "ash"])).unwrap().map.any());
    }

    #[test]
    fn the_campaign_flags_are_play_and_one_run_only() {
        let cli = Cli::parse(&args(&["--run"])).unwrap();
        assert!(cli.run);
        assert_eq!(RunMode::from_cli(&cli, &run_cfg()), RunMode::Play);
        let cli = Cli::parse(&args(&["--campaign", "out"])).unwrap();
        assert_eq!(cli.campaign, Some(PathBuf::from("out")));
        assert!(Cli::parse(&args(&["--run", "--mission", "x"])).is_err());
        assert!(Cli::parse(&args(&["--campaign"])).is_err());
    }
}
