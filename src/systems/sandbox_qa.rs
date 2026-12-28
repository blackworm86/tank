//! The sandbox's automatic player (`RUSTLINE_SANDBOX_QA=<folder>`, the director 2026-12-10: "Esegui un test accurato
//! anche tu, provando scafi, armi e nemici"): a script that plays the sandbox as a player would, with the mouse and
//! the buttons (it writes [`PlayerControls`] after the window's own reading), and measures what happens.
//!
//! `RUSTLINE_SANDBOX_QA_SCENARIO` picks the script (the director: "un test solo contro i nemici passivi, uno con
//! nemici attivi, uno concentrandoti sulla demolizione completa di vari tipi di edifici"):
//!
//! - unset: the first round (the coax against the cursor, the cannon on open ground, every Horde vehicle and every
//!   building hit once, a band of raiders);
//! - `passivi`: the enemies held still; the cannon on single men, the coax on every man till he falls, shots on the
//!   move, every Horde vehicle shot till it is a wreck, the other hulls' guns;
//! - `attivi`: the enemies let act; the tank first waits, then fights by itself, then drives into them, the field
//!   logged every 5 s;
//! - `fuoco`: two Horde vehicles burnt to wrecks, two FRAG on the ground, the flamethrower held 5 s: what burns, for
//!   the fire and smoke (filmed with `RUSTLINE_PLUME_VIDEO`);
//! - `colpi`: the pixel filter on (F12), the coax on the ground and on a raider, the cannon's three rounds on the
//!   ground, then their smoke left to thin away: the rounds, their strikes and the smoke in blocks (filmed with
//!   `RUSTLINE_PLUME_VIDEO`);
//! - `ritratti`: our squads filled to four of four men, the enemies let act and the tank fighting, a photo every
//!   1.5 s: the soldiers' portraits in a real fight (their faces, wounds and beards; production/qa/evidence/ritratti);
//! - `puntamento`: the coax with the cursor on the screen (its pixel read by the controls as the mouse's), the pixel
//!   filter on, the camera 70 degrees off the line of fire: a still, crouched or running raider, or four swept from
//!   one end to the other, 15, 30 and 60 m off, the tank still or driving, on flat ground, uphill and downhill;
//!   the turret 45 degrees off when the button is pressed. Rounds fired, rounds on the
//!   men, the time to the first round and to the first on a man, into `puntamento.csv` (the director, 2026-12-20
//!   and 2026-12-23).
//!   `RUSTLINE_QA_FILTER` keeps the cases whose name holds it, `RUSTLINE_QA_FRAMES` takes frames of every case;
//! - `demolizione`: the 105's FRAG on each building till nothing stands over its ground floor, the tank moving
//!   round it: the houses of the sandbox's procedural map nearest its start, one of each typology (masonry or frame,
//!   by storeys), the tallest first.
//! - `mezzi-orda`: every Horde vehicle of the range ([`super::sandbox::RANGE_HULLS`]) photographed standing, the tank
//!   9 m and 25 m off facing it, at two camera distances: how each reads in the game (design/pipeline-modelli.md 14, the
//!   hand-made Horde vehicles).
//!
//! In every script, once a second it looks for what is visibly wrong: a man or a vehicle inside a wall, hanging in
//! the air or sunk in the ground, the dead too.
//!
//! Each line it prints starts with `rustline qa:`. To save time it empties the gun's reload before each aimed shot
//! (not in the fights) and moves the tank by hand (the drive is not what it tests, but on the move). It quits when
//! done.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use super::{
    Blast, PlayerControls, ShotStats, TankPrev,
    combat::Battle,
    destruction::Destruction,
    gunnery::Gun,
    infantry::{Infantry, Side},
    tank::Tank,
    transport::Transports,
};
use crate::{
    config::GameConfig,
    horde::Fleet,
    presentation::camera::RtsCamera,
    world::VoxelMap,
};

/// What the script aims at; resolved when its step begins.
#[derive(Clone, Debug)]
enum At {
    /// The ground `ahead` metres along the tank's heading and `right` to its right.
    Ground(f32, f32),
    /// On the line to the nearest live raider, at `k` of his distance (1: his chest; 1.3: past him, on the ground).
    LineToRaider(f32),
    /// The ground `m` metres beside the nearest live raider, across the line to him.
    BesideRaider(f32),
    /// The live Horde vehicle of this kind, at its middle's height.
    Veh(&'static str),
    /// The building `i` of the map's pack: its face toward the tank, `dx` metres from its middle, 2 m up; `behind`
    /// metres inside it.
    Bld(usize, f32, f32),
    /// A point.
    Pt(Vec3),
}

/// One step of the script.
#[derive(Clone, Debug)]
enum Step {
    Wait(f32),
    Shot(String),
    Key(KeyCode),
    /// The tank back at the map's start, facing south.
    Home,
    /// In front of building `i`, `back` metres off its face, facing it.
    FaceBld(usize, f32),
    /// Off side `s` of building `i` (0 north, 1 east, 2 south, 3 west), `back` metres, facing it, the camera behind.
    FaceSide(usize, u8, f32),
    /// 25 m from the vehicle of this kind (on the side toward the map's start), facing it.
    FaceVeh(&'static str),
    /// As [`Step::FaceVeh`], `back` metres off it.
    NearVeh(&'static str, f32),
    /// `back` metres off our vehicle of this kind, a transport or a combat vehicle, facing it.
    NearOurs(&'static str, f32),
    Coax(&'static str, At, f32),
    Fire(&'static str, &'static str, At),
    Note(String),
    /// What a shot did, written once its effects have had time: what, Colpo, voxels and falls and raiders before,
    /// the vehicle's kind and hit points before.
    Report(&'static str, &'static str, usize, u32, usize, Option<(&'static str, f32)>),
    /// The drive held from now on (forward, turn; full speed); (0, 0) stops.
    Drive(f32, f32),
    /// The drive held from now on at the march (forward, turn; no Caps Lock); (0, 0) stops.
    Pace(f32, f32),
    /// The camera's distance, metres.
    View(f32),
    /// The coax on the nearest live raider till he falls (5 s at most), `n` men in turn.
    CoaxKill(u32),
    /// The Colpo on the vehicle of this kind till it is a wreck: shots so far, at most.
    KillVeh(&'static str, &'static str, u32, u32),
    /// The enemies watched for `secs`, the field logged every 5 s and photographed every 10 s.
    Watch(f32),
    /// The tank fights by itself for `secs`: the nearest vehicle (AP) or man (FRAG), the coax on men close.
    Fight(f32),
    /// The Colpo on building `i` till nothing stands over its ground floor: shots so far, at most.
    Demolish(usize, &'static str, u32, u32),
    /// Where the dead lie and the wrecks stand.
    Scan,
    /// The game paused and the camera on building `i` from the tank's side, `dist` metres off, for a photo.
    Look(usize, f32),
    /// The game going again after a [`Step::Look`].
    Resume,
    /// Our squads filled to [`super::sandbox::MAX_SQUADS`] of [`super::sandbox::MAX_MEN`] men, behind the tank.
    Squads,
    /// The field photographed every `secs` while watched (10 s unless set).
    ShotEvery(f32),
    /// The flamethrower mounted and held on the point for `secs`, then the gun mounted before put back; a photo by
    /// this name 60% of the way through, the stream lit.
    Flame(f32, At, Option<&'static str>),
    /// The Arma principale's level set to this.
    GunLevel(u32),
    /// The film (`RUSTLINE_PLUME_VIDEO`) rolling or stopped.
    Film(bool),
    /// The tank screen's choice of the main weapon opened (the workshop must be open: K in the sandbox).
    PickWeapon,
    /// This main weapon mounted (bought if need be) from now on.
    Mount(&'static str),
    /// The trigger held on the point for `secs` with the weapon mounted, its own reload running (a gun's or a heavy
    /// weapon's); a photo by this name 60% of the way through; the rounds fired and the Colpi spent written at the end.
    Hold(f32, At, Option<&'static str>),
    /// The salvo: Shift held, a left click on each point, Shift let go; a photo by this name a second after, the
    /// rockets the pod holds written (step G).
    Salvo(Vec<At>, Option<&'static str>),
    /// The hit points of the live Horde vehicle of this kind written.
    Hp(&'static str),
    /// The gas cannon loads gas (`true`) or smoke, as Tab switches it (step H).
    GasOn(bool),
    /// The tank `m` metres from the nearest live raider, facing him.
    FaceRaider(f32),
    /// The men of the band set down last ([`Step::Band`]) killed at once as `Fell` says (the director, 2026-12-20:
    /// how a death looks, seen where the camera is; how the battle kills is tests/deaths.rs's).
    Doom(super::infantry::Fell),
    /// Experience to our man (squad, man): his level rises as a fight's XP would raise it (the director, 2026-12-21:
    /// the choice of a new Job tried in play).
    Xp(usize, usize, f32),
    /// A left click on our man's card (squad, man) by the scripted mouse
    /// ([`crate::presentation::paint::ScriptPointer`]), as the player's mouse would give it.
    CardClick(usize, usize),
    /// A left click by the scripted mouse on row `i` of the choice of a new Job opened over our man's card (squad, man),
    /// where the HUD draws it; past the rows, its last (the row to stay in his Job).
    JobRow(usize, usize, usize),
    /// Our squad's order menu opened on the building nearest it, its rows as the game makes them (the specials its men
    /// have not the level for grey, design/soldati.md §5); the building counted as held by one raider, for the
    /// storm's rows to show. Shut first if one is open.
    StormMenu(usize),
    /// Our squad's order menu opened on the ground 6 m before it, its rows as the game makes them (the specials its
    /// men have not the level for grey). Shut first if one is open.
    GroundMenu(usize),
    /// Our squad given the order `id` (config/orders.toml) where it stands, as a click on the ground sends it.
    Give(usize, &'static str),
    /// The building nearest our squad held by the nearest live raider (in by its door, as he would go in), and the
    /// squad sent to storm it (P4: its riflemen of level 3 throw their grenades in).
    StormHeld(usize),
    /// The radio's lines so far and the raiders killed, in the log.
    Radio,
    /// Our squad's man (squad, man; our squads in their order) falls where he stands.
    Fall(usize, usize),
    /// Our squad's men all fall where they stand.
    FallAll(usize),
    /// The men of the band set down last go into the building nearest them, at the places it gives (its storeys, its
    /// roof), as one of them going in would be put ([`super::garrison::enter`]).
    Lodge,
    /// The camera held on our squad's man (squad, man; our squads in their order), alive or dead, `dist` metres off.
    SpotMan(usize, usize, f32),
    /// The camera held on the first man of the band set down last, alive or dead, `dist` metres off.
    SpotBand(f32),
    /// Our squad's man (squad, man; our squads in their order) set down standing still `ahead`, `right` metres from the
    /// tank (as [`Step::Band`] measures them), on the ground there.
    Place(usize, usize, f32, f32),
    /// Our squad's men put on the seats of our nearest transport of this kind at once (empty: off it, where they are).
    Ride(usize, &'static str),
    /// The camera back on the tank after a [`Step::SpotMan`].
    SpotOff,
    /// Our squad's men set down side by side outside the door of the building nearest them, the
    /// tank along its front.
    AtDoor(usize),
    /// [`Step::AtDoor`] at the smallest building of the map: a checkpoint's guard hut where there is one.
    AtHut(usize),
    /// The camera held on the live Horde vehicle of this kind, `dist` metres off, from `deg` degrees round its bow.
    SpotVeh(&'static str, f32, f32),
    /// Our squad's man (squad, man) sent to the ground `ahead`, `right` metres from the tank, his squad at a run: his
    /// pace written as he goes.
    GoMan(usize, usize, f32, f32),
    /// Our squad `s` set to a posture (as X cycles it): «Non sparare» holds the covert operative in his camouflage
    /// while he is photographed.
    Posture(usize, super::infantry::Posture),
    /// Our squad `s` sent into the building nearest it, as the menu's «Entra nell'edificio» sends it; its size and
    /// the places its men took in the log.
    Garrison(usize),
    /// The men of the band set down last put their hands up (`true`) or take up the fight again (`false`): how a
    /// surrender looks, not how the battle decides one (tests/general_surrender.rs).
    YieldBand(bool),
    /// Our squad's man (squad, man) puts his hands up, as no rule of the battle makes ours do (only the Horde's cage
    /// holds ours so, unarmed from the start): his model's weapon seen dropping.
    YieldMan(usize, usize),
    /// Our squad's man (squad, man) seen by the foe as just after a shot of his: the covert operative out of his
    /// camouflage for its `cloak_s`, photographed in his colours.
    Reveal(usize, usize),
    /// The first man alive of our squad `from` into our squad `to` (as a card dragged there does it).
    Join(usize, usize),
    /// The pointer over our squad's card at place `j` of its row, no click.
    OverCard(usize, usize),
    /// A power pressed on our man's card (squad, man; our squads in their order), order `id` of config/orders.toml
    /// (`recon`, `charge`, `heal`, `stims`, `supp_area`, `rpg`) at `dx`, `dz` metres from him (the sector's tip for
    /// `supp_area`, its apex 3 m his way; the nearest raiders' vehicle for `rpg`): «Un uomo solo», design/soldati.md §5.
    Man(usize, usize, &'static str, f32, f32),
    /// Our man (squad, man) given this trade (`at`) by turning it as the squads' panel does.
    Trade(usize, usize, &'static str),
    /// The camera held on the nearest live man of this role (`r_rpg`, `mg`), of either side, `dist` metres off and
    /// looking across the line from him to the tank, from now on.
    Spot(&'static str, f32),
    /// A band of the Horde of these trades set down `ahead` metres in front of the tank and `right` to its right,
    /// already fighting it (as `RUSTLINE_AUTO_TRADES` sets its band down).
    Band(&'static [&'static str], f32, f32),
    /// One case of the coax's measure ([`AimCase`]): the spot found ([`aim_spot`]), its men set down, the turret
    /// settled 45 degrees off them, then the coax held 2 s with the cursor on them, then the coax left to cool.
    AimCase(AimCase),
}

/// Whom an [`AimCase`] fires at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Who {
    Still,
    Crouch,
    Run,
    /// Four men across the line, 2 m apart, the cursor swept from one end to the other.
    Group,
}

/// The ground from the tank to its target in an [`AimCase`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slope {
    Flat,
    Up,
    Down,
}

/// One case of the coax's measure (`puntamento`): whom, how far, on what ground, the tank driving across the line or
/// not, frames taken or not.
#[derive(Clone, Copy, Debug)]
struct AimCase {
    who: Who,
    d: f32,
    slope: Slope,
    drive: bool,
    frames: bool,
}

impl AimCase {
    /// Its name, for the log, the table and the frames.
    fn name(&self) -> String {
        let who = match self.who {
            Who::Still => "fermo",
            Who::Crouch => "accucciato",
            Who::Run => "in-corsa",
            Who::Group => "gruppo",
        };
        let slope = match self.slope {
            Slope::Flat => "piano",
            Slope::Up => "salita",
            Slope::Down => "discesa",
        };
        format!("{slope}-{}-{who}-{:.0}m", if self.drive { "carro-in-moto" } else { "carro-fermo" }, self.d)
    }
}

/// Where an [`AimCase`] sets the tank and its men (pure over the map): the tank's spot, the bearing to the target,
/// the men's spots (one, or four across the line 2 m apart), searched outward from `from` every 8 m and 15 degrees.
/// The tank's ground even; the target's ground the case's slope from it (flat within 0.6 m, up or down 1.5-8 m); a
/// clear line from the coax to each man's chest (and from 6 m either way along the drive, when it drives, and to the
/// runner 4 m either side); the camera's line to the target clear (70 degrees off the line of fire, the near pitch);
/// dry ground; no other man alive near the line.
fn aim_spot(cfg: &GameConfig, map: &VoxelMap, inf: &Infantry, from: Vec2, case: &AimCase) -> Option<(Vec2, f32, Vec<Vec2>)> {
    let h = |p: Vec2| map.height_at(p.x, p.y);
    let side = map.side_m();
    let inside = |p: Vec2| p.x > 8.0 && p.y > 8.0 && p.x < side - 8.0 && p.y < side - 8.0;
    let dry = |p: Vec2| {
        let (ix, iz) = ((p.x / map.voxel_m) as usize, (p.y / map.voxel_m) as usize);
        let (g, top) = map.column(ix, iz);
        g == top
    };
    let clear = |a: Vec3, b: Vec3| {
        let n = (a.distance(b) / 0.5).ceil() as i32;
        (1..n).all(|k| {
            let p = a.lerp(b, k as f32 / n as f32);
            h(p.xz()) < p.y - 0.1
        })
    };
    let chest = |p: Vec2| Vec3::new(p.x, h(p) + 1.0, p.y);
    let gun = |p: Vec2| Vec3::new(p.x, h(p) + 2.1, p.y);
    let pitch = cfg.camera.pitch_near_deg.to_radians();
    // sloped ground is rarer: searched farther out
    let n: i32 = if case.slope == Slope::Flat { 10 } else { 18 };
    let mut spots: Vec<Vec2> = (-n..=n).flat_map(|i| (-n..=n).map(move |j| from + Vec2::new(i as f32, j as f32) * 8.0)).collect();
    spots.sort_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
    for p0 in spots {
        if !inside(p0) || !dry(p0) {
            continue;
        }
        let g0 = h(p0);
        if [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y].iter().any(|o| (h(p0 + *o * 2.5) - g0).abs() > 0.6) {
            continue;
        }
        for b in 0..24 {
            let a = b as f32 * 15f32.to_radians();
            let (f, r) = (Vec2::new(a.sin(), a.cos()), Vec2::new(a.cos(), -a.sin()));
            let t = p0 + f * case.d;
            if !inside(t) || !dry(t) {
                continue;
            }
            let gt = h(t);
            let dh = gt - g0;
            let sloped = match case.slope {
                Slope::Flat => dh.abs() < 0.6,
                Slope::Up => (1.0..=8.0).contains(&dh),
                Slope::Down => (-8.0..=-1.0).contains(&dh),
            };
            if !sloped {
                continue;
            }
            let men: Vec<Vec2> = if case.who == Who::Group { [-3.0, -1.0, 1.0, 3.0].iter().map(|o| t + r * *o).collect() } else { vec![t] };
            let mut ends = men.clone();
            if case.who == Who::Run {
                ends.extend([t - r * 4.0, t + r * 4.0]);
            }
            let even = if case.slope == Slope::Flat { 0.6 } else { 1.2 };
            if ends.iter().any(|m| !inside(*m) || !dry(*m) || (h(*m) - gt).abs() > even) {
                continue;
            }
            // driving across the line: heading a + 90 degrees, along r
            let froms: Vec<Vec2> = if case.drive { vec![p0 - r * 6.0, p0, p0 + r * 6.0] } else { vec![p0] };
            if froms.iter().any(|q| !inside(*q) || (h(*q) - g0).abs() > 1.0) {
                continue;
            }
            if !froms.iter().all(|q| ends.iter().all(|m| clear(gun(*q), chest(*m)))) {
                continue;
            }
            let yaw = a + std::f32::consts::PI + 70f32.to_radians();
            let back = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
            let c0 = Vec3::new(t.x, gt + 1.4, t.y);
            if !(1..80).all(|k| {
                let p = c0 + back * (k as f32 * 0.5);
                h(p.xz()) < p.y
            }) {
                continue;
            }
            let crowded = inf.squads.iter().flat_map(|q| q.soldiers.iter()).filter(|m| m.alive()).any(|m| {
                let o = m.pos - p0;
                let along = o.dot(f);
                along > -4.0 && along < case.d + 20.0 && o.dot(r).abs() < 9.0
            });
            if !crowded {
                return Some((p0, a, men));
            }
        }
    }
    None
}

/// The script's state.
#[derive(Default)]
pub(super) struct Qa {
    steps: Vec<Step>,
    i: usize,
    t: f32,
    clock: f32,
    started: bool,
    mouse: Option<Vec3>,
    drive: (f32, f32),
    /// The drive held is at the march ([`Step::Pace`]).
    march: bool,
    tracers: Vec<Vec3>,
    /// Where the first coax round of a step left from.
    coax_from: Option<Vec3>,
    /// The coax's photo taken in this step; how many taken.
    coax_shot: bool,
    coax_n: u32,
    fired: bool,
    shots0: u32,
    aim: Vec3,
    done: bool,
    /// The coax's man: squad, man; the raiders alive when it began.
    target: Option<(usize, usize)>,
    men0: usize,
    /// The houses the scripts use ([`houses`]).
    blds: Vec<Bld>,
    /// The ground and the voxels over 3 m of each building when its demolition began.
    bases: HashMap<usize, (f32, usize, usize)>,
    /// The anomalies seen in the last scan (seen twice in a row: told), and those told.
    seen: HashSet<String>,
    told: HashSet<String>,
    scan_t: f32,
    /// The field's log: when, the men's places and the vehicles' at the last line, the enemy's tracers since.
    watch: bool,
    log_t: f32,
    shot_t: f32,
    /// The photos' interval while watched; 0: 10 s.
    shot_every: f32,
    men_at: HashMap<(usize, usize), Vec2>,
    veh_at: HashMap<u32, Vec2>,
    enemy_tracers: u32,
    hp_log: f32,
    fight_shots: u32,
    tank_dead: bool,
    key_up: Option<KeyCode>,
    /// The weapon mounted before a [`Step::Flame`], and its photo taken.
    prev_weapon: Option<String>,
    /// See `prev_weapon`.
    flame_shot: bool,
    /// [`Step::AimCase`]'s rounds, those on its men, its frames and the next frame's time.
    cur_shots: u32,
    cur_hits: u32,
    cur_n: u32,
    cur_t: f32,
    /// The coax tracers already counted.
    cur_seen: Vec<(Vec3, Vec3)>,
    /// [`Step::AimCase`]: its men's spots, who they are (squad, man), the tank's spot and the bearing, the phase
    /// (0 settling, 1 firing, 2 cooling) and when it began, when the first round struck, the ground's rise to them.
    case_men: Vec<Vec2>,
    case_ids: Vec<(usize, usize)>,
    case_line: (Vec2, f32),
    case_phase: u8,
    case_t0: f32,
    case_first: Option<f32>,
    /// When the case's first coax round left, seconds into its burst.
    case_shot0: Option<f32>,
    case_dh: f32,
    /// Each frame's real duration (ms) once the script is past its first step, for the line at the end.
    frame_ms: Vec<f32>,
    /// The Colpi in the racks when a [`Step::Hold`] began.
    ammo0: u32,
    /// [`Step::Salvo`]: its marks laid.
    salvo_laid: bool,
}

fn script(scenario: &str, levels: &[i32]) -> Vec<Step> {
    let n_bld = levels.len();
    match scenario {
        "passivi" => passive(),
        "attivi" => active(),
        "ritratti" => portraits(),
        "fuoco" => fire(),
        "lanciafiamme" => flamer(),
        "colpi" => rounds(),
        "armi-d" => guns_d(),
        "armi-e" => guns_e(),
        "armi-f" => guns_f(),
        "armi-g" => guns_g(),
        "armi-h" => guns_h(),
        "armi-fx-1" => fx_flamer(),
        "armi-fx-2" => fx_gas(),
        "armi-fx-3" => fx_laser(),
        "armi-fx-4" => fx_rail(),
        "armi-fx-5" => fx_missiles(),
        "armi-fx-6" => fx_arc(),
        "armi-fx-7" => fx_guns(),
        "fanteria-colpi" => infantry_shots(),
        "senza-limite" => no_round_limit(),
        "tracce" => tread_fade(),
        "morti" => deaths(),
        "morte-esplosione" => blast_deaths(),
        "armi-cadute" => dropped_weapons(),
        "armi-cadute-30" => thirty_dead(),
        "armi-cadute-nostri" => our_dropped_weapons(),
        "armi-resa" => surrender_weapons(),
        "ratti-super" => rats_super_specialists(),
        "ratti-abilita" => rats_super_powers(),
        "ratti-misure" => rats_super_sizes(),
        "ratti-colori" => rats_super_colours(),
        "fanteria-misure" => men_sizes(),
        "fanteria-mezzi" => men_on_vehicles(),
        "fanteria-garitta" => men_at_hut(),
        "fanteria-fiamme" => men_in_flames(),
        "suoni-scafi" => hull_sounds(),
        "salto-ratti" => rats_mech_jump(),
        "ratti-j" => rats_j(),
        "mestieri" => job_choice(),
        "squadre-libere" => free_squads(),
        "recluta" => recruit_choice(),
        "poteri" => powers_by_level(),
            "medico" => medic_powers(),
        "p4" => p4_powers(),
        "carte-morti" => dead_cards(),
        "uomo-solo" => man_alone(),
        "poteri-p5" => powers_p5(),
        "poteri-p6" => powers_p6(),
        "buche" => holes(),
        "coassiale" => coax_look(),
        "puntamento" => aiming(),
        "demolizione" => demolition(levels),
        "edifici" => buildings(n_bld),
        "mezzi-orda" => horde_vehicles(),
        "mezzi-nostri" => our_vehicles(),
        _ => first(n_bld),
    }
}

/// The first round (see the module's doc).
fn first(n_bld: usize) -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), Note("scafo leggero, 75 mm".into())];
    // the coax
    s.push(Coax("terreno libero 20 m avanti, 8 m a destra", At::Ground(20.0, 8.0), 3.0));
    s.push(Coax("terreno vuoto 15 m avanti, 25 m a destra", At::Ground(15.0, 25.0), 3.0));
    s.push(Shot("qa-coax-vuoto.png".into()));
    s.push(Coax("cursore a metà strada verso un predone", At::LineToRaider(0.4), 3.0));
    s.push(Shot("qa-coax-meta.png".into()));
    s.push(Coax("cursore 4 m di fianco a un predone", At::BesideRaider(4.0), 3.0));
    s.push(Coax("cursore 10 m oltre un predone", At::LineToRaider(1.3), 3.0));
    s.push(Coax("cursore sul buggy", At::Veh("buggy"), 3.0));
    // the cannon on open ground
    for c in ["ap", "heat", "frag"] {
        for (a, r) in [(20.0, 25.0), (45.0, 30.0)] {
            s.push(Fire("mira a terra", c, At::Ground(a, r)));
        }
    }
    s.push(Shot("qa-cannone-terra.png".into()));
    // every Horde vehicle, from 25 m
    for k in ["bike", "buggy", "technical", "truck", "r_spg", "r_tank", "boss", "depot"] {
        s.push(FaceVeh(k));
        s.push(Wait(0.5));
        for c in ["ap", "heat", "frag"] {
            s.push(Fire("mezzo", c, At::Veh(k)));
        }
    }
    s.push(Shot("qa-mezzi.png".into()));
    // the 105 on every building
    s.push(Key(KeyCode::F8));
    s.push(Wait(3.0));
    s.push(Note("carro da battaglia, 105 mm".into()));
    for b in 0..n_bld {
        s.push(FaceBld(b, 30.0));
        s.push(Wait(1.0));
        s.push(Shot(format!("qa-edificio-{b}-prima.png")));
        s.push(Fire("edificio", "frag", At::Bld(b, -3.0, 0.0)));
        s.push(Fire("edificio", "heat", At::Bld(b, 0.0, 0.0)));
        s.push(Fire("edificio", "ap", At::Bld(b, 3.0, 0.0)));
        s.push(Wait(3.0));
        s.push(Shot(format!("qa-edificio-{b}-dopo.png")));
        if b == 0 {
            s.push(Coax("cursore 6 m dentro l'edificio, dietro il muro", At::Bld(b, 0.0, 6.0), 2.0));
        }
    }
    // a band of raiders, the 105's FRAG, then the 25 mm's
    s.push(Home);
    s.push(Wait(1.0));
    s.push(Fire("squadra", "frag", At::LineToRaider(1.0)));
    s.push(Key(KeyCode::F8));
    s.push(Wait(3.0));
    s.push(Note("APC, 25 mm".into()));
    s.push(Fire("squadra", "frag", At::LineToRaider(1.0)));
    s.push(Fire("squadra", "frag", At::LineToRaider(1.0)));
    s.push(Shot("qa-fanteria.png".into()));
    // the enemies let act
    s.push(Key(KeyCode::F5));
    s.push(Wait(15.0));
    s.push(Shot("qa-attivi.png".into()));
    s.push(Wait(2.0));
    s
}

/// The coax's tracers and the workshop's list of main weapons (the director, 2026-12-19: «i suoi proiettili sono
/// difficili da vedere», «hai eliminato delle armi»): the coax on the ground and on a raider, with the pixel filter
/// off and on, a photo right after each burst while its tracers still fly; then the workshop's choice of the weapon.
fn coax_look() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), Note("coassiale: traccianti, poi l'officina".into())];
    s.push(Coax("terreno 18 m avanti", At::Ground(18.0, 5.0), 2.0));
    s.push(Shot("coassiale-terreno.png".into()));
    s.push(Coax("cursore su un predone", At::LineToRaider(1.0), 2.0));
    s.push(Shot("coassiale-predone.png".into()));
    s.push(Key(KeyCode::F12));
    s.push(Coax("terreno 18 m avanti", At::Ground(18.0, 5.0), 2.0));
    s.push(Shot("coassiale-terreno-pixel.png".into()));
    s.push(Coax("cursore su un predone", At::LineToRaider(1.0), 2.0));
    s.push(Shot("coassiale-predone-pixel.png".into()));
    s.push(Key(KeyCode::F12));
    s.push(Key(KeyCode::KeyK));
    s.push(Wait(1.0));
    s.push(PickWeapon);
    s.push(Wait(0.5));
    s.push(Shot("officina-armi.png".into()));
    s.push(Wait(0.5));
    s
}

/// The coax with the cursor on the men as drawn (see the module's doc).
fn aiming() -> Vec<Step> {
    use Step::*;
    let keep = std::env::var("RUSTLINE_QA_FILTER").unwrap_or_default();
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), Key(KeyCode::F12), Note("puntamento: coassiale col cursore sullo schermo, filtro pixel".into())];
    let mut cases = Vec::new();
    for drive in [false, true] {
        for who in [Who::Still, Who::Crouch, Who::Run, Who::Group] {
            for d in [15.0, 30.0, 60.0] {
                cases.push(self::AimCase { who, d, slope: Slope::Flat, drive, frames: who == Who::Group && d == 30.0 && !drive });
            }
        }
    }
    for slope in [Slope::Up, Slope::Down] {
        for who in [Who::Still, Who::Run] {
            cases.push(self::AimCase { who, d: 30.0, slope, drive: false, frames: false });
        }
    }
    s.extend(cases.into_iter().filter(|c| c.name().contains(&keep)).map(AimCase));
    s.push(Wait(0.5));
    s
}

/// The enemies held still (see the module's doc).
/// The rounds and their strikes in the pixel filter's blocks (see the module's doc).
fn rounds() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), Key(KeyCode::F12), View(30.0), Note("colpi: coassiale, cannone, fumo, filtro pixel".into()), Film(true)];
    s.push(Coax("terreno 18 m avanti", At::Ground(18.0, 5.0), 2.5));
    s.push(Coax("cursore su un predone", At::LineToRaider(1.0), 2.5));
    for c in ["ap", "heat", "frag"] {
        s.push(Fire("mira a terra", c, At::Ground(24.0, 8.0)));
    }
    s.push(Wait(10.0));
    s.push(Film(false));
    s.push(Wait(1.0));
    s
}

/// What burns (see the module's doc).
fn fire() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), View(40.0), Note("fuoco e fumo: relitti, esplosioni, lanciafiamme".into())];
    for (k, c) in [("truck", "heat"), ("r_spg", "ap")] {
        s.push(FaceVeh(k));
        s.push(Wait(0.5));
        s.push(Film(true));
        s.push(KillVeh(k, c, 0, 10));
        s.push(Wait(2.5));
        s.push(Film(false));
    }
    s.push(Film(true));
    s.push(Fire("a terra", "frag", At::Ground(26.0, 7.0)));
    s.push(Fire("a terra", "frag", At::Ground(32.0, -6.0)));
    s.push(Wait(1.0));
    s.push(Flame(5.0, At::Ground(15.0, 2.0), None));
    s.push(Wait(6.0));
    s.push(Film(false));
    s.push(Wait(3.0));
    s
}

/// `lanciafiamme` (the director 2026-12-18: the stream «fisso a un punto», «a raffica», its fires «moderatissime», its
/// range «troppo limitata»): the stream near and far, held on one spot past its fuel, then at level 3.
fn flamer() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), View(45.0), Note("lanciafiamme: vicino, lontano, su un punto, livello 3".into())];
    // the tank refills between holds (7 s of fuel, 0.7 s back a second): each photo with the stream lit
    s.push(Flame(3.0, At::Ground(10.0, 0.0), Some("fiamma-10m.png")));
    s.push(Wait(6.0));
    s.push(Flame(3.0, At::Ground(26.0, -4.0), Some("fiamma-26m.png")));
    s.push(Wait(8.0));
    s.push(Flame(6.0, At::Ground(18.0, 8.0), Some("fiamma-su-un-punto.png")));
    s.push(Wait(0.5));
    s.push(Shot("pozza-dopo.png".into()));
    s.push(Wait(9.0));
    s.push(GunLevel(3));
    s.push(Flame(3.0, At::Ground(42.0, 0.0), Some("fiamma-livello3-42m.png")));
    s.push(Wait(3.0));
    s
}

/// `armi-d` (production/piano-armi.md D): the 25 mm's burst at level 0 and at level 3 on a band, the 75 mm held on a
/// vehicle (its reload halved on target), the 105's AP and FRAG on a vehicle and a house; the last photos in the pixel
/// filter's blocks.
fn guns_d() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), View(35.0), Note("passo D: 25, 75 e 105 mm col foglio".into())];
    s.push(Mount("ac25"));
    s.push(Hold(1.6, At::LineToRaider(1.0), Some("d-25mm-raffica-livello0.png")));
    s.push(GunLevel(3));
    s.push(Wait(1.0));
    s.push(Hold(1.6, At::LineToRaider(1.0), Some("d-25mm-raffica-livello3.png")));
    s.push(GunLevel(0));
    s.push(Mount("c75"));
    s.push(FaceVeh("truck"));
    s.push(Wait(3.5));
    s.push(Hold(7.0, At::Veh("truck"), Some("d-75mm-sul-camion.png")));
    s.push(Mount("c105"));
    s.push(FaceVeh("r_tank"));
    s.push(Wait(5.5));
    s.push(Fire("carro rottame", "ap", At::Veh("r_tank")));
    s.push(FaceBld(0, 30.0));
    s.push(Wait(1.0));
    s.push(Key(KeyCode::F12));
    s.push(Shot("d-105-edificio-prima.png".into()));
    for dx in [-3.0, 0.0, 3.0] {
        s.push(Fire("edificio", "frag", At::Bld(0, dx, 0.0)));
    }
    s.push(Wait(4.0));
    s.push(Shot("d-105-edificio-dopo.png".into()));
    s.push(Home);
    s.push(Wait(1.0));
    s.push(Fire("squadra", "ap", At::LineToRaider(1.0)));
    s.push(Wait(1.0));
    s
}

/// `armi-e` (production/piano-armi.md E): the Gatling held till it overheats, the 120 mm, the twin barrel, the drum
/// and the high-velocity gun on the ground in the pixel filter's blocks; then the 105's HEAT and AP on a scrap tank
/// side by side (the AP goes through it).
fn guns_e() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), Key(KeyCode::F12), View(32.0), Note("passo E: Gatling, 120, doppia canna, tamburo, alta velocità".into())];
    s.push(Mount("gat40"));
    s.push(Hold(8.0, At::Ground(30.0, 4.0), Some("e-gatling.png")));
    s.push(Wait(1.0));
    s.push(Mount("c120"));
    s.push(Wait(1.5));
    s.push(Hold(1.4, At::Ground(34.0, -4.0), Some("e-120.png")));
    s.push(Mount("twin"));
    s.push(Wait(1.5));
    s.push(Hold(1.6, At::Ground(30.0, 6.0), Some("e-doppia-canna.png")));
    s.push(Mount("drum"));
    s.push(Wait(1.5));
    s.push(Hold(4.0, At::Ground(32.0, 0.0), Some("e-tamburo.png")));
    s.push(Mount("hv"));
    s.push(Wait(1.5));
    s.push(Hold(1.3, At::Ground(45.0, -6.0), Some("e-alta-velocita.png")));
    s.push(Mount("c105"));
    s.push(FaceVeh("r_tank"));
    s.push(Wait(6.0));
    s.push(Fire("carro rottame", "heat", At::Veh("r_tank")));
    s.push(Wait(5.5));
    s.push(Fire("carro rottame", "ap", At::Veh("r_tank")));
    s.push(Wait(1.0));
    s
}

/// `armi-f` (production/piano-armi.md F): the grenade launcher's four grenades a Colpo on a band, the mortar's high
/// arc, the mine layer's field at level 0 and at level 3, the howitzer at level 3 on a point nobody sees; then the
/// twin barrel and the high-velocity gun held longer than in `armi-e`, and the 105's AP through a truck.
fn guns_f() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), Key(KeyCode::F12), View(40.0), Note("passo F: lanciagranate, mortaio, lancia-mine, obice".into())];
    s.push(Mount("gl"));
    s.push(Wait(1.5));
    s.push(Hold(3.0, At::LineToRaider(1.0), Some("f-lanciagranate.png")));
    s.push(Mount("mortar"));
    s.push(Wait(1.5));
    s.push(Hold(4.0, At::Ground(45.0, 0.0), Some("f-mortaio-in-volo.png")));
    s.push(Wait(3.0));
    s.push(Shot("f-mortaio-arrivo.png".into()));
    s.push(Mount("minelayer"));
    s.push(Wait(1.5));
    s.push(Hold(1.5, At::Ground(28.0, -6.0), None));
    s.push(Wait(3.0));
    s.push(GunLevel(3));
    s.push(Wait(12.0));
    s.push(Hold(1.5, At::Ground(34.0, 8.0), None));
    s.push(Wait(3.0));
    s.push(Shot("f-campi-minati-livello0-e-3.png".into()));
    s.push(Mount("howitzer"));
    s.push(Wait(1.5));
    s.push(Hold(3.0, At::Ground(62.0, -12.0), Some("f-obice-livello3.png")));
    s.push(Wait(4.0));
    s.push(Shot("f-obice-arrivo.png".into()));
    s.push(GunLevel(0));
    s.push(Mount("twin"));
    s.push(Wait(1.5));
    s.push(Hold(3.0, At::Ground(30.0, 6.0), Some("e-doppia-canna.png")));
    s.push(Mount("hv"));
    s.push(Wait(1.5));
    s.push(Hold(3.0, At::Ground(45.0, -6.0), Some("e-alta-velocita.png")));
    s.push(Mount("c105"));
    s.push(FaceVeh("truck"));
    s.push(Wait(6.0));
    s.push(Fire("camion", "ap", At::Veh("truck")));
    s.push(Wait(1.0));
    s
}

fn guns_g() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), Key(KeyCode::F12), View(40.0), Note("passo G: lanciarazzi, filoguidato, a ricerca".into())];
    s.push(Mount("atgm"));
    s.push(FaceVeh("truck"));
    s.push(Wait(3.0));
    s.push(Hold(4.0, At::Veh("truck"), Some("g-filoguidato.png")));
    s.push(Wait(2.0));
    s.push(Hp("truck"));
    s.push(Mount("seeker"));
    s.push(FaceVeh("buggy"));
    s.push(Wait(3.0));
    s.push(Hold(5.0, At::Veh("buggy"), Some("g-ricerca-aggancio.png")));
    s.push(Wait(2.0));
    s.push(Hp("buggy"));
    s.push(FaceVeh("r_tank"));
    s.push(GunLevel(3));
    s.push(Wait(11.0));
    s.push(Hold(3.5, At::Veh("r_tank"), Some("g-ricerca-livello3.png")));
    s.push(Wait(2.0));
    s.push(Hp("r_tank"));
    s.push(Home);
    s.push(GunLevel(0));
    s.push(Mount("mlrs"));
    s.push(Wait(6.0));
    let marks = |n: usize| (0..n).map(|i| At::Ground(40.0 + (i / 3) as f32 * 5.0, (i % 3) as f32 * 6.0 - 6.0)).collect::<Vec<_>>();
    s.push(Salvo(marks(7), Some("g-lanciarazzi-livello0.png")));
    s.push(GunLevel(3));
    s.push(Wait(30.0));
    s.push(Salvo(marks(12), Some("g-lanciarazzi-livello3.png")));
    s.push(Wait(26.0));
    s.push(Salvo(marks(12), Some("g-lanciarazzi-livello3-pieno.png")));
    s.push(GunLevel(0));
    s
}

/// The director's trial (2026-12-20, «togliere il limite di proiettili alle armi»): a band met by the 75 mm, the
/// gun then held a long while on the ground (more rounds than its rack), the howitzer's and the wire-guided's HUD
/// lines, the workshop's rounds; all with the pixel filter on.
fn no_round_limit() -> Vec<Step> {
    use Step::*;
    // the pixel filter on from the start since the director's 2026-12-20 ([pixel] on): no F12 here
    let mut s = vec![Wait(7.0), Home, Wait(1.0), Key(KeyCode::F4), View(30.0), Note("senza limite di colpi: scontro col 75 mm, filtro acceso".into())];
    s.push(Band(&["r_rifle", "r_mg", "r_rifle", "r_rifle", "r_mg", "r_rifle"], 22.0, -3.0));
    s.push(Wait(0.5));
    s.push(Spot("r_mg", 20.0));
    s.push(Hold(10.0, At::LineToRaider(1.0), Some("senza-limite-scontro.png")));
    s.push(Shot("senza-limite-pannello.png".into()));
    s.push(Note("il 75 mm tenuto 120 s: più colpi della sua rastrelliera di 30".into()));
    s.push(Hold(120.0, At::Ground(30.0, 0.0), None));
    s.push(Shot("senza-limite-pannello-dopo.png".into()));
    s.push(Mount("atgm"));
    s.push(Wait(2.0));
    s.push(Shot("senza-limite-filoguidato.png".into()));
    // the howitzer at level 3 fires where nobody sees: its slower reload, never out of Colpi
    s.push(Mount("howitzer"));
    s.push(GunLevel(3));
    s.push(Wait(2.0));
    s.push(Hold(50.0, At::Ground(30.0, 0.0), Some("senza-limite-obice.png")));
    s.push(GunLevel(0));
    s.push(Mount("c75"));
    s.push(Key(KeyCode::KeyK));
    s.push(Wait(1.0));
    s.push(Shot("senza-limite-officina.png".into()));
    s.push(Wait(0.5));
    s
}

fn guns_h() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), Key(KeyCode::F12), View(40.0), Note("passo H: railgun, laser, arco, lanciafiamme, gas".into())];
    s.push(Mount("railgun"));
    s.push(FaceVeh("truck"));
    s.push(Wait(3.0));
    s.push(Hold(3.5, At::Veh("truck"), Some("h-railgun-carica.png")));
    s.push(Wait(1.0));
    s.push(Shot("h-railgun-colpo.png".into()));
    s.push(Hp("truck"));
    s.push(Mount("laser"));
    s.push(Wait(1.5));
    s.push(Hold(4.0, At::LineToRaider(1.0), Some("h-laser.png")));
    s.push(Mount("arc"));
    s.push(FaceRaider(18.0));
    s.push(Wait(3.0));
    s.push(Hold(0.25, At::LineToRaider(1.0), Some("h-arco-livello0.png")));
    s.push(GunLevel(3));
    s.push(FaceRaider(18.0));
    s.push(Wait(5.0));
    s.push(Hold(0.25, At::LineToRaider(1.0), Some("h-arco-livello3.png")));
    s.push(FaceVeh("buggy"));
    s.push(Wait(5.0));
    s.push(Hold(0.25, At::Veh("buggy"), Some("h-arco-sul-mezzo.png")));
    s.push(GunLevel(0));
    s.push(Flame(4.0, At::Ground(20.0, 0.0), Some("h-lanciafiamme.png")));
    s.push(Mount("gas"));
    s.push(Home);
    s.push(Wait(1.5));
    s.push(Hold(1.5, At::Ground(30.0, -8.0), None));
    s.push(Wait(3.0));
    s.push(GasOn(true));
    s.push(FaceRaider(30.0));
    s.push(Wait(4.0));
    s.push(Hold(1.5, At::LineToRaider(1.0), None));
    s.push(Wait(4.0));
    s.push(Shot("h-gas-fumo-e-gas.png".into()));
    s.push(Wait(2.0));
    s
}

/// The flamethrower's look on the Studio's sheet m51 (production/piano-armi.md, effects 1): the stream on the ground
/// and on a vehicle, the pools, the burnt ground, with the pixel filter on and off.
fn fx_flamer() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), Key(KeyCode::F12), View(24.0), Note("effetti 1: lanciafiamme".into())];
    s.push(Home);
    s.push(Wait(2.0));
    s.push(Flame(3.0, At::Ground(14.0, 0.0), Some("fx1-getto-f12.png")));
    s.push(Flame(2.0, At::Ground(16.0, 3.0), None));
    s.push(Wait(1.0));
    s.push(Shot("fx1-pozze-f12.png".into()));
    s.push(Key(KeyCode::F12));
    s.push(Flame(3.0, At::Ground(14.0, -2.0), Some("fx1-getto-senza-filtro.png")));
    s.push(Wait(1.0));
    s.push(Shot("fx1-pozze-senza-filtro.png".into()));
    s.push(Key(KeyCode::F12));
    s.push(Wait(26.0));
    s.push(Shot("fx1-terra-bruciata-f12.png".into()));
    s.push(Wait(1.0));
    s
}

/// Effects 2: the gas cannon's round in flight, its smoke cloud, then its gas cloud (sheet m50), with the pixel filter
/// on and off.
fn fx_gas() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), Key(KeyCode::F12), View(26.0), Note("effetti 2: gas".into())];
    s.push(Mount("gas"));
    s.push(Home);
    s.push(Wait(2.0));
    s.push(GasOn(false));
    s.push(Hold(1.25, At::Ground(20.0, -3.0), Some("fx2-fumo-scia-f12.png")));
    s.push(Wait(3.0));
    s.push(Shot("fx2-fumo-f12.png".into()));
    s.push(GasOn(true));
    s.push(Wait(2.0));
    s.push(Hold(0.55, At::Ground(19.0, -1.0), Some("fx2-proiettile-gas-f12.png")));
    s.push(Wait(3.0));
    s.push(Shot("fx2-gas-f12.png".into()));
    s.push(Key(KeyCode::F12));
    s.push(Wait(0.5));
    s.push(Shot("fx2-gas-senza-filtro.png".into()));
    s.push(Key(KeyCode::F12));
    s.push(Wait(8.0));
    s.push(Shot("fx2-gas-deriva-f12.png".into()));
    s.push(Wait(1.0));
    s
}

/// Effects 3: the laser's beam with its white core, sparks and smoke where it burns (sheet m45), with the pixel filter
/// on and off; then held until hot, its radiator glowing, and locked, its radiator smoking.
fn fx_laser() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), Key(KeyCode::F12), View(24.0), Note("effetti 3: laser".into())];
    s.push(Mount("laser"));
    s.push(Home);
    s.push(Wait(2.0));
    s.push(Hold(3.0, At::Ground(16.0, -3.0), Some("fx3-raggio-f12.png")));
    s.push(Key(KeyCode::F12));
    s.push(Hold(1.6, At::Ground(16.0, 2.0), Some("fx3-raggio-senza-filtro.png")));
    s.push(Key(KeyCode::F12));
    s.push(Hold(4.0, At::Ground(18.0, 0.0), Some("fx3-radiatore-rovente-f12.png")));
    s.push(Hold(2.0, At::Ground(18.0, 0.0), None));
    s.push(Wait(1.0));
    s.push(Shot("fx3-surriscaldato-f12.png".into()));
    s.push(Wait(1.0));
    s
}

/// Effects 4: the railgun charging, arcs on its rails (sheet m46), then its shot through a building: the thick beam,
/// the glowing holes, the white smoke; with the pixel filter on and off.
fn fx_rail() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), Key(KeyCode::F12), View(24.0), Note("effetti 4: railgun".into())];
    s.push(Mount("railgun"));
    s.push(Home);
    s.push(Wait(2.0));
    s.push(Hold(3.5, At::Ground(22.0, 6.0), Some("fx4-carica-f12.png")));
    s.push(Wait(0.15));
    s.push(Shot("fx4-colpo-f12.png".into()));
    s.push(Wait(1.0));
    s.push(Shot("fx4-fori-fumo-f12.png".into()));
    s.push(Key(KeyCode::F12));
    s.push(Wait(3.0));
    s.push(Hold(3.5, At::Ground(22.0, 9.0), Some("fx4-carica-senza-filtro.png")));
    s.push(Wait(0.15));
    s.push(Shot("fx4-colpo-senza-filtro.png".into()));
    s.push(Key(KeyCode::F12));
    s.push(Wait(1.0));
    s
}

/// Effects 5: the wire-guided missile with its motor, trail and wire left on the ground (sheet m48); the seeker's
/// lock ring and missile (m49), with the pixel filter on and off; the rocket salvo's launch cloud and trails (m47).
fn fx_missiles() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), Key(KeyCode::F12), View(32.0), Note("effetti 5: missili e razzi".into())];
    s.push(Mount("atgm"));
    s.push(FaceVeh("truck"));
    s.push(Wait(3.0));
    s.push(Hold(4.0, At::Veh("truck"), Some("fx5-filoguidato-f12.png")));
    s.push(Wait(1.5));
    s.push(Shot("fx5-filo-a-terra-f12.png".into()));
    s.push(Mount("seeker"));
    s.push(FaceVeh("buggy"));
    s.push(Wait(3.0));
    s.push(Hold(2.2, At::Veh("buggy"), Some("fx5-aggancio-f12.png")));
    s.push(Hold(4.5, At::Veh("buggy"), Some("fx5-ricerca-f12.png")));
    s.push(Key(KeyCode::F12));
    s.push(Wait(3.0));
    s.push(Hold(4.5, At::Veh("buggy"), Some("fx5-ricerca-senza-filtro.png")));
    s.push(Key(KeyCode::F12));
    s.push(Home);
    s.push(Mount("mlrs"));
    s.push(Wait(6.0));
    let marks = (0..7).map(|i| At::Ground(36.0 + (i / 3) as f32 * 5.0, (i % 3) as f32 * 6.0 - 6.0)).collect::<Vec<_>>();
    s.push(Salvo(marks, Some("fx5-salva-f12.png")));
    s.push(Wait(1.0));
    s.push(Shot("fx5-salva-nube-f12.png".into()));
    s.push(Wait(1.0));
    s
}

/// Effects 6: the arc's bolts with their forks and the struck men glowing, then on a vehicle, arcs running over it
/// while it stands stunned (sheet m52); with the pixel filter on and off.
fn fx_arc() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), Key(KeyCode::F12), View(26.0), Note("effetti 6: arco".into())];
    s.push(Mount("arc"));
    s.push(GunLevel(3));
    s.push(FaceRaider(16.0));
    s.push(Wait(4.0));
    s.push(Hold(0.25, At::LineToRaider(1.0), Some("fx6-arco-uomini-f12.png")));
    s.push(FaceVeh("buggy"));
    s.push(Wait(5.0));
    s.push(Hold(0.25, At::Veh("buggy"), Some("fx6-arco-mezzo-f12.png")));
    s.push(Wait(1.2));
    s.push(Shot("fx6-mezzo-stordito-f12.png".into()));
    s.push(Key(KeyCode::F12));
    s.push(Wait(0.3));
    s.push(Shot("fx6-mezzo-stordito-senza-filtro.png".into()));
    s.push(Wait(3.0));
    s.push(Hold(0.25, At::Veh("buggy"), Some("fx6-arco-mezzo-senza-filtro.png")));
    s.push(Key(KeyCode::F12));
    s.push(GunLevel(0));
    s.push(Wait(1.0));
    s
}

/// Effects 7: the other guns (sheets m32-m44): the 105 mm's high explosive, its burst with the black column, its
/// crater smoking; its muzzle's flash and smoke ring; the 25 mm's burst; with the pixel filter on and off.
fn fx_guns() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), Key(KeyCode::F12), View(30.0), Note("effetti 7: gli altri cannoni".into())];
    s.push(Mount("c105"));
    s.push(Home);
    s.push(Wait(2.0));
    s.push(Fire("105 mm", "he", At::Ground(14.0, -4.0)));
    s.push(Shot("fx7-scoppio-f12.png".into()));
    s.push(Wait(1.5));
    s.push(Shot("fx7-cratere-fuma-f12.png".into()));
    s.push(Hold(0.3, At::Ground(15.0, 1.0), Some("fx7-bocca-f12.png")));
    s.push(Wait(1.5));
    s.push(Key(KeyCode::F12));
    s.push(Fire("105 mm", "he", At::Ground(13.0, 3.0)));
    s.push(Shot("fx7-scoppio-senza-filtro.png".into()));
    s.push(Hold(0.3, At::Ground(16.0, -2.0), Some("fx7-bocca-senza-filtro.png")));
    s.push(Key(KeyCode::F12));
    s.push(Mount("ac25"));
    s.push(Wait(1.0));
    s.push(Hold(1.6, At::Ground(16.0, 0.0), Some("fx7-25mm-raffica-f12.png")));
    s.push(Wait(1.0));
    s
}

/// The men's shots out of their weapons (the director, 2026-12-19: «i proiettili non partono dalla loro arma»): the
/// tank at the start, our four squads behind it (an anti-tank man in two), a band of the Horde fighting it 22 m ahead
/// (two rocket men, a rifle, a machine gun), the pixel filter on, the camera on a rocket man; the enemies let act and a
/// photo every 0.2 s while both sides fire.
fn infantry_shots() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Key(KeyCode::F4),
        Key(KeyCode::F12),
        // the rocket men first, against the tank alone: with our squads there they fall while they turn and aim
        Band(&["r_rpg", "r_rifle", "r_mg", "r_rpg"], 20.0, -4.0),
        Wait(0.5),
        Spot("r_rpg", 12.0),
        Note("colpi della fanteria: banda dell'Orda a 22 m (due razzieri, fuciliere, mitragliere) contro il carro solo, filtro acceso".into()),
        ShotEvery(0.2),
        Key(KeyCode::F5),
        Watch(8.0),
        Note("le nostre squadre dietro il carro, una seconda banda a 30 m".into()),
        Squads,
        Trade(0, 3, "at"),
        Trade(1, 3, "at"),
        Band(&["r_rifle", "r_rifle", "r_mg", "r_rifle"], 30.0, 6.0),
        Wait(1.0),
        Note("il nostro mitragliere".into()),
        Spot("mg", 12.0),
        Watch(5.0),
        Note("il nostro fuciliere".into()),
        Spot("rifle", 12.0),
        Watch(5.0),
        Note("il fuciliere dell'Orda".into()),
        Spot("r_rifle", 12.0),
        Watch(4.0),
        Wait(0.5),
    ]
}

/// The tread marks fading (the director, 2026-12-20: they never went): the tank drives a few seconds and stops, the
/// field photographed as the marks behind it age past `[treads] fade_s`.
fn tread_fade() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Key(KeyCode::F4),
        Key(KeyCode::F12),
        View(30.0),
        // round and round on the open ground at the start, a few seconds, so the marks lie in view
        Drive(0.8, 0.6),
        Wait(8.0),
        Drive(0.0, 0.0),
        Wait(1.0),
        Shot("tracce-000s.png".into()),
        Wait(30.0),
        Shot("tracce-030s.png".into()),
        Wait(35.0),
        Shot("tracce-065s.png".into()),
        Wait(1.0),
    ]
}

/// How the dead die and go (the director, 2026-12-20): a band of rabble run over by the tank (blood, flattened), a
/// band struck by fragmentation shells (torn apart or burnt), one burnt by the flamethrower (black, smoking); then the
/// bodies watched past `corpse_stay_s` as they sink and go.
fn deaths() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Key(KeyCode::F4),
        Key(KeyCode::F12),
        View(16.0),
        // (on the open sand either side of the road at the start: ahead of the tank lie walls and houses)
        Note("schiacciamento: quattro straccioni sulla sabbia a destra, il carro gira in tondo e li investe".into()),
        Band(&["r_rabble", "r_rabble", "r_rabble", "r_rabble"], 3.0, 9.0),
        Wait(0.3),
        ShotEvery(0.2),
        Drive(0.9, 0.7),
        Watch(5.0),
        Drive(0.0, 0.0),
        // (the next two close behind the tank, on the sand its round ran over, killed outright as a blast kills: a
        // shell's or the flamethrower's aim set fire to the trees, and the smoke hid all; after its round the tank
        // faces the trees)
        View(12.0),
        Note("dilaniati: tre fucilieri a 7 m, un colpo che li prende in pieno".into()),
        Band(&["r_rifle", "r_rifle", "r_rifle"], -7.0, 0.0),
        Wait(0.5),
        ShotEvery(0.2),
        Doom(super::infantry::Fell::Blast(4.0)),
        Watch(2.0),
        Note("bruciati: tre fucilieri a 7 m, al bordo di uno scoppio".into()),
        Band(&["r_rifle", "r_rifle", "r_rifle"], -7.0, 4.0),
        Wait(0.5),
        ShotEvery(0.5),
        Doom(super::infantry::Fell::Blast(0.5)),
        Watch(8.0),
        Note("i corpi dopo corpse_stay_s: affondano e spariscono".into()),
        Wait(55.0),
        ShotEvery(1.0),
        Watch(60.0),
        Wait(0.5),
    ]
}

/// The third death (the coordinator, 2026-12-21): the Horde's four new men (rifleman, rabble, machine gunner, rocket
/// man) standing on one side of the road, the same four thrown back by a blast on the other (`death_3`, Mixamo
/// «morte_esplosione»; the rifleman has none and falls as before).
fn blast_deaths() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Key(KeyCode::F4),
        View(11.0),
        // (ahead of the tank, on the sand either side of the road: our squad stands behind it)
        // (to the right of the road a house stands: the men set there climb its roof)
        Note("i quattro predoni nuovi in piedi: fuciliere, straccione, mitragliere, lanciarazzi, sulla sabbia oltre la strada".into()),
        Band(&["r_rifle", "r_rabble", "r_mg", "r_rpg"], 11.0, 8.0),
        Wait(0.5),
        Note("scoppio: gli stessi quattro sulla strada, sbalzati all'indietro (death_3)".into()),
        Band(&["r_rifle", "r_rabble", "r_mg", "r_rpg"], 8.0, 2.0),
        Wait(0.5),
        ShotEvery(0.15),
        Doom(super::infantry::Fell::Blast(0.3)),
        Watch(3.0),
        Wait(0.5),
    ]
}

/// The weapons the dead drop (the director, 2026-12-23: «quando un soldato muore, lascia cadere l'arma»): four of
/// the Horde with a weapon of their own (rifleman, sniper, machine gunner, rabble) shot down (`death_1`, `death_2`
/// by turns), four thrown back by a blast (`death_3`), four torn apart, four run over; the pixel filter on, the
/// camera close, a frame every 0.1 s.
fn dropped_weapons() -> Vec<Step> {
    use Step::*;
    const MEN: &[&str] = &["r_rifle", "r_sniper", "r_mg", "r_rabble"];
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Key(KeyCode::F4),
        Key(KeyCode::F12),
        View(9.0),
        Note("colpiti: death_1 e death_2 a turno, l'arma lascia la mano e si ferma a terra".into()),
        Band(MEN, 10.0, 4.0),
        Wait(1.0),
        ShotEvery(0.1),
        Doom(super::infantry::Fell::Shot),
        Watch(2.5),
        Note("sbalzati da uno scoppio (death_3): l'arma vola un po' piu' lontano".into()),
        Band(MEN, 12.0, 11.0),
        Wait(1.0),
        ShotEvery(0.1),
        Doom(super::infantry::Fell::Blast(0.3)),
        Watch(2.5),
        Note("dilaniati: il corpo sparisce, l'arma vola e resta".into()),
        Band(MEN, 16.0, 5.0),
        Wait(1.0),
        ShotEvery(0.1),
        Doom(super::infantry::Fell::Blast(4.0)),
        Watch(2.5),
        Note("schiacciati: l'arma resta accanto".into()),
        Band(MEN, 6.0, 7.0),
        Wait(1.0),
        ShotEvery(0.1),
        Doom(super::infantry::Fell::Crushed),
        Watch(2.5),
        Wait(0.5),
    ]
}

/// Our men's weapons dropped (the coordinator, 2026-12-24: our eight hold theirs in a node of their own since 54dc858e,
/// and the weapon stopped under the right boot): our rifleman, sniper, machine gunner and anti-tank man fall one by one
/// where they stand, each seen close, the pixel filter on, a frame every 0.1 s (the other squads' men all medics, so no
/// one else has their roles); then a raider lodged in the house nearest him, on a storey or its roof, killed there: he
/// lies on his floor and his weapon drops on it.
fn our_dropped_weapons() -> Vec<Step> {
    use Step::*;
    const OURS: [&str; 4] = ["rifle", "sniper", "mg", "at"];
    let mut s = vec![Wait(7.0), Home, Wait(1.0), Key(KeyCode::F4), Key(KeyCode::F12), Squads, Wait(1.0)];
    for (j, id) in OURS.into_iter().enumerate() {
        s.push(Trade(0, j, id));
    }
    for k in 1..super::sandbox::MAX_SQUADS {
        for j in 0..super::sandbox::MAX_MEN {
            s.push(Trade(k, j, "medic"));
        }
    }
    s.push(Wait(2.0));
    for (j, id) in OURS.into_iter().enumerate() {
        // each on the open sand right of the road ahead of the tank, apart from the others
        let (ahead, right) = [(10.0, -4.0), (10.0, -7.5), (13.5, -4.0), (13.5, -7.5)][j];
        s.extend([
            Note(format!("il nostro {id} cade, l'arma si posa fuori dal corpo, dalla parte della mano")),
            Place(0, j, ahead, right),
            SpotMan(0, j, 6.0),
            Wait(0.4),
            ShotEvery(0.1),
            Fall(0, j),
            Watch(2.6),
        ]);
    }
    s.extend([
        Note("un predone in una casa, a un piano o sul tetto: cade li', resta sul suo solaio, l'arma si posa".into()),
        Band(&["r_rifle"], 10.0, -8.0),
        Wait(0.5),
        Lodge,
        Wait(0.6),
        SpotBand(8.0),
        Wait(0.6),
        ShotEvery(0.1),
        Doom(super::infantry::Fell::Shot),
        Watch(4.0),
        Wait(0.5),
    ]);
    s
}

/// The Desert Rats' two super specialists in our squad on the sand (design/ratti-nuove-unita.md §2): the covert
/// operative in his optical camouflage before he has fired, from 84 m with the pixel filter on and off; the powered
/// armour and the operative each running; a band of the Horde set down before them, each firing; the operative from 84
/// m again just after his shots, filter on and off. A frame every 0.1 s while watched.
fn rats_super_specialists() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Key(KeyCode::F4),
        Trade(0, 0, "exo"),
        Trade(0, 1, "cloak"),
        Give(0, "leave"),
        Posture(0, super::infantry::Posture::Hold),
        Wait(1.5),
        Note("l'operativo mimetizzato, non ha ancora sparato: da 84 m, filtro acceso e spento".into()),
        Place(0, 0, 6.0, -10.0),
        Place(0, 1, 2.0, -13.0),
        Give(0, "stop_move"),
        Watch(0.2),
        SpotMan(0, 1, 84.0),
        Wait(1.5),
        Shot("velato-84m-filtro.png".into()),
        SpotMan(0, 1, 30.0),
        Wait(0.5),
        Shot("velato-30m-filtro.png".into()),
        Key(KeyCode::F12),
        SpotMan(0, 1, 84.0),
        Wait(1.0),
        Shot("velato-84m-senza.png".into()),
        SpotMan(0, 1, 30.0),
        Wait(0.5),
        Shot("velato-30m-senza.png".into()),
        Key(KeyCode::F12),
        Watch(0.2),
        Posture(0, super::infantry::Posture::Free),
        Note("l'armatura potenziata corre".into()),
        SpotMan(0, 0, 9.0),
        Wait(0.5),
        ShotEvery(0.1),
        GoMan(0, 0, 30.0, -3.0),
        Watch(2.5),
        Note("l'operativo corre".into()),
        SpotMan(0, 1, 9.0),
        GoMan(0, 1, 32.0, -9.0),
        Watch(3.0),
        // back on the open sand by the tank, left of the little bunker, the band out in the open before them (at 28 m
        // ahead it came down in a ruin, and every round struck its walls)
        Place(0, 0, 6.0, -10.0),
        Place(0, 1, 2.0, -13.0),
        Give(0, "stop_move"),
        Note("una banda dell'Orda all'aperto: l'armatura spara col plasma".into()),
        Band(&["r_rifle", "r_rifle", "r_mg"], 12.0, -20.0),
        SpotMan(0, 0, 10.0),
        Watch(6.0),
        Note("l'operativo spara col railgun".into()),
        SpotMan(0, 1, 10.0),
        Watch(6.0),
        Note("l'operativo scoperto, subito dopo i suoi colpi: da 84 m, filtro acceso e spento".into()),
        SpotMan(0, 1, 84.0),
        Wait(0.3),
        Shot("scoperto-84m-filtro.png".into()),
        Key(KeyCode::F12),
        Wait(0.3),
        Shot("scoperto-84m-senza.png".into()),
        Key(KeyCode::F12),
        Watch(4.0),
        Wait(0.5),
    ]
}

/// The Desert Rats' super specialists' size and cases (design/ratti-nuove-unita.md §2, stage 3): their squad sent
/// into the house nearest it, the powered armour waiting at its door; then the armour falls, his weapon dropping, and
/// the operative gives himself up.
/// The Rats' two super specialists in our squad in our colours (the director, 2026-12-24: «I miei colori»), beside one
/// of our riflemen, the operative out of his camouflage: at 30 and 84 m, the pixel filter on and off.
/// The Rats' hulls put down with J in the open (the coordinator, 2026-12-25): the mech as a foe (the fifth pick), as an
/// ally (the sixth), none (the seventh), then the mech as a foe again, each photographed from high up.
fn rats_j() -> Vec<Step> {
    use Step::*;
    let j = |n: usize| (0..n).flat_map(|_| [Key(KeyCode::KeyJ), Wait(0.3)]).collect::<Vec<_>>();
    let mut v = vec![Wait(7.0), Home, View(70.0), Wait(1.0)];
    v.extend(j(5));
    v.extend([Wait(4.0), Shot("j-nemico.png".into())]);
    v.extend(j(1));
    v.extend([Wait(4.0), Shot("j-alleato.png".into())]);
    v.extend(j(1));
    v.extend([Wait(2.0), Shot("j-nessuno.png".into())]);
    v.extend(j(5));
    v.extend([Wait(4.0), Shot("j-rimesso.png".into()), Wait(1.0)]);
    v
}

/// The Rats' mech jumping a building to reach us (the coordinator, 2026-12-25), with `RUSTLINE_SOUND_LOG=1`: our tank
/// 10 m off the face of building `RUSTLINE_QA_BLD` (0), the Rats' mech put down 45 m ahead of it as a foe (the fifth
/// pick of J), then F5 lets it act.
fn rats_mech_jump() -> Vec<Step> {
    use Step::*;
    let b = std::env::var("RUSTLINE_QA_BLD").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut v = vec![Wait(7.0), FaceBld(b, 10.0), Wait(1.0)];
    for _ in 0..5 {
        v.extend([Key(KeyCode::KeyJ), Wait(0.3)]);
    }
    v.extend([Wait(1.0), Shot("messo.png".into()), Key(KeyCode::F5), Wait(8.0), Shot("dopo-8s.png".into()), Wait(37.0), Shot("fine.png".into())]);
    v
}

/// The walking and flying hulls' sounds heard (the coordinator, 2026-12-24), with `--hull mech` or `--hull hovertank`
/// and `RUSTLINE_SOUND_LOG=1`: at the march, then setting off at full speed, cruising, a turn, braking to a stop,
/// setting off again, stopping (with
/// `RUSTLINE_MECH_DEMO=1 RUSTLINE_MECH_DEMO_JUMP_S=16` the mech jumps when it has stopped; with a Rats hull put down,
/// `RUSTLINE_RATTI_MEZZO=<kind>[:alleato]`, F5 lets it act and the scene lasts half a minute more).
fn hull_sounds() -> Vec<Step> {
    use Step::*;
    let mut v = vec![Wait(7.0), Home, Wait(1.0)];
    let rats = std::env::var_os("RUSTLINE_RATTI_MEZZO").is_some();
    if rats {
        v.push(Key(KeyCode::F5));
    }
    v.extend([Pace(1.0, 0.0), Wait(3.0), Drive(1.0, 0.0), Wait(3.0), Drive(1.0, 0.7), Wait(1.5), Drive(0.0, 0.0), Wait(2.5), Drive(1.0, 0.0), Wait(2.0), Drive(0.0, 0.0), Wait(6.0)]);
    if rats {
        v.push(Wait(30.0));
    }
    v
}

fn rats_super_colours() -> Vec<Step> {
    use Step::*;
    let mut v = vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Key(KeyCode::F4),
        Trade(0, 0, "rifle"),
        Trade(0, 1, "exo"),
        Trade(0, 2, "cloak"),
        Give(0, "leave"),
        Posture(0, super::infantry::Posture::Hold),
        Wait(1.5),
        Note("i due super specialisti nei nostri colori accanto a un nostro fuciliere, l'operativo scoperto".into()),
        // on the open sand behind the tank's left side, clear of the trees ahead of it and of the little bunker
        Place(0, 0, 1.0, -9.5),
        Place(0, 1, -3.0, -9.5),
        Place(0, 2, -7.0, -9.5),
        Watch(0.2),
    ];
    for (filter, name) in [(false, "filtro"), (true, "senza")] {
        if filter {
            v.push(Key(KeyCode::F12));
        }
        for d in [30.0, 84.0] {
            v.extend([Reveal(0, 2), SpotMan(0, 1, d), Wait(1.0), Shot(format!("nostri-{d:.0}m-{name}.png"))]);
        }
    }
    v.extend([Key(KeyCode::F12), Reveal(0, 2), SpotMan(0, 1, 9.0), Wait(1.0), Shot("nostri-vicino.png".into()), Watch(0.2)]);
    v
}

/// The men's size (`fanteria-misure`; the director, 2026-12-28: «la fanteria NON DEVE ESSERE PIU INGRANDITA»): ours
/// beside the tank and at a house's door, the Horde's on foot, on their roofs and beside their vehicles, each from
/// near and at the game's distance.
fn men_sizes() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Home, Wait(1.0), Key(KeyCode::F4), Note("fanteria-misure".into()), Give(0, "stop_move")];
    s.extend([Place(0, 0, 3.0, 2.6), Place(0, 1, 0.0, 2.8), Place(0, 2, -2.5, 2.8), Wait(0.5)]);
    for (d, tag) in [(12.0, "vicino"), (35.0, "zoom-min"), (84.0, "gioco"), (160.0, "zoom-max")] {
        s.extend([View(d), SpotMan(0, 1, d), Wait(1.0), Shot(format!("carro-{tag}.png")), Wait(0.3)]);
    }
    s.extend([Trade(0, 1, "exo"), Trade(0, 2, "cloak"), Wait(1.5), SpotMan(0, 1, 12.0), Wait(1.0), Shot("carro-super.png".into()), Wait(0.3), Trade(0, 1, "mg"), Trade(0, 2, "scout"), AtDoor(0), Wait(1.0)]);
    for (d, tag) in [(12.0, "vicino"), (84.0, "gioco")] {
        s.extend([SpotMan(0, 0, d), Wait(1.0), Shot(format!("porta-{tag}.png")), Wait(0.3)]);
    }
    s.extend([Band(&["r_rifle", "r_flame", "r_rpg", "r_mg"], 14.0, 3.0), Wait(1.0)]);
    for (d, tag) in [(12.0, "vicino"), (84.0, "gioco")] {
        s.extend([SpotBand(d), Wait(1.0), Shot(format!("orda-{tag}.png")), Wait(0.3)]);
    }
    s.extend([Lodge, Wait(1.0), SpotBand(16.0), Wait(1.0), Shot("orda-edificio.png".into()), Wait(1.0)]);
    s
}

/// The men on our transports' seats, the Horde's bike with its rider, and a man fallen beside his weapon
/// (`fanteria-mezzi`): the men's size against what they ride, the pixel filter off.
fn men_on_vehicles() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(9.0), Key(KeyCode::F4), Note("fanteria-mezzi: senza filtro pixel".into()), Key(KeyCode::F12)];
    for kind in super::sandbox::OUR_TRANSPORTS {
        s.extend([NearOurs(kind, 9.0), Ride(0, kind), Wait(0.5), SpotMan(0, 0, 12.0), Wait(1.0), Shot(format!("sul-mezzo-{kind}.png")), Wait(0.3)]);
    }
    s.extend([NearVeh("bike", 14.0), SpotOff]);
    for (deg, tag) in [(50.0, "davanti"), (90.0, "fianco"), (215.0, "dietro")] {
        s.extend([SpotVeh("bike", 35.0, deg), Wait(1.0), Shot(format!("moto-{tag}.png")), Wait(0.3)]);
    }
    s.push(SpotOff);
    s.extend([Ride(0, ""), Home, Place(0, 0, 3.0, 2.6), Place(0, 1, 0.0, 2.8), Place(0, 2, -2.5, 2.8), Fall(0, 1), SpotMan(0, 1, 12.0), Wait(3.0), Shot("caduto.png".into()), Wait(1.0)]);
    s
}

/// The men at a guard hut's door, on a map with a checkpoint (`fanteria-garitta` with `--moduli --seed 5`), the pixel filter off, then on at the
/// game's distance.
fn men_at_hut() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(9.0), Key(KeyCode::F4), Note("fanteria-garitta".into()), Key(KeyCode::F12), Give(0, "stop_move"), AtHut(0), Wait(1.0)];
    for d in [35.0, 50.0] {
        // (set back at the door before each photo: they take to the sandbags by themselves)
        s.extend([SpotMan(0, 1, d), Wait(0.6), AtHut(0), Wait(0.25), Shot(format!("garitta-{d:.0}m.png")), Wait(0.3)]);
    }
    s.extend([Key(KeyCode::F12), SpotMan(0, 1, 84.0), Wait(0.6), AtHut(0), Wait(0.25), Shot("garitta-gioco.png".into()), Wait(0.5)]);
    s
}

/// Raiders in the flamethrower's stream, falling in it, and burnt on the ground (`fanteria-fiamme`), the pixel filter on.
fn men_in_flames() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Home, Wait(1.0), Key(KeyCode::F4), Note("fanteria-fiamme".into()), Band(&["r_rifle", "r_mg", "r_rpg"], 14.0, 0.0), Wait(0.5), SpotBand(12.0), Wait(1.0), Shot("fiamme-prima.png".into())];
    s.extend([Flame(0.7, At::LineToRaider(1.0), Some("fiamme-getto.png")), Wait(0.6), Shot("fiamme-caduta.png".into()), Wait(2.0), Shot("fiamme-corpo.png".into()), Wait(1.0)]);
    s
}

fn rats_super_sizes() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Key(KeyCode::F4),
        View(16.0),
        Note("ratti-misure: la squadra entra nella casa vicina, l'armatura resta alla porta".into()),
        Trade(0, 0, "exo"),
        Trade(0, 1, "cloak"),
        Wait(1.0),
        Garrison(0),
        SpotMan(0, 0, 14.0),
        Wait(10.0),
        Shot("armatura-alla-porta.png".into()),
        Give(0, "leave"),
        Wait(3.0),
        Note("ratti-misure: l'armatura cade, l'arma gli scivola dalle pinze".into()),
        SpotMan(0, 0, 7.0),
        Wait(0.5),
        ShotEvery(0.1),
        Fall(0, 0),
        Watch(3.5),
        Note("ratti-misure: l'operativo si arrende e lascia l'arma".into()),
        SpotMan(0, 1, 5.0),
        Wait(0.5),
        YieldMan(0, 1),
        Watch(3.0),
        Wait(0.5),
    ]
}

/// The Desert Rats' super specialists' powers by level (design/ratti-nuove-unita.md §2, stage 2): the powered
/// armour's and the covert operative's cards and their squad's menu on the ground at level 1, then at level 3.
fn rats_super_powers() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Key(KeyCode::F4),
        View(16.0),
        Note("ratti-abilita: armatura e operativo al livello 1, le carte e il menu della squadra".into()),
        Trade(0, 0, "exo"),
        Trade(0, 1, "cloak"),
        Trade(0, 2, "recruit"),
        Wait(1.0),
        Xp(0, 0, 0.0),
        Xp(0, 1, 0.0),
        Wait(0.5),
        CardClick(0, 0),
        Wait(0.6),
        Shot("armatura-carta-livello-1.png".into()),
        CardClick(0, 1),
        Wait(0.6),
        Shot("operativo-carta-livello-1.png".into()),
        CardClick(0, 1),
        Wait(0.3),
        Key(KeyCode::Space),
        Wait(0.3),
        GroundMenu(0),
        Wait(0.8),
        Shot("squadra-menu-livello-1.png".into()),
        Key(KeyCode::Escape),
        Wait(0.3),
        Key(KeyCode::Space),
        Note("ratti-abilita: al livello 3".into()),
        Xp(0, 0, 400.0),
        Xp(0, 1, 400.0),
        Wait(1.0),
        CardClick(0, 0),
        Wait(0.6),
        Shot("armatura-carta-livello-3.png".into()),
        CardClick(0, 1),
        Wait(0.6),
        Shot("operativo-carta-livello-3.png".into()),
        CardClick(0, 1),
        Wait(0.3),
        Key(KeyCode::Space),
        Wait(0.3),
        GroundMenu(0),
        Wait(0.8),
        Shot("squadra-menu-livello-3.png".into()),
        Key(KeyCode::Escape),
        Wait(0.5),
    ]
}

/// The weapon of a man who surrenders (the director, 2026-12-24: «Sì, la lascia cadere»): one of ours (our rifleman,
/// his hands put up by the script: in a fight ours never surrender) and a raider each put their hands up on the sand,
/// the weapon leaving their hands as they go up and lying aside; the raider then shot (no second weapon); a machine
/// gunner who surrenders and takes up the fight again (his weapon back in his hands); a raider surrendering in a house
/// (his weapon on his floor). The pixel filter on, a frame every 0.1 s.
fn surrender_weapons() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Key(KeyCode::F4),
        Key(KeyCode::F12),
        Trade(0, 0, "rifle"),
        Wait(1.0),
        Note("il nostro fuciliere alza le mani: l'arma lascia le mani e si posa di lato".into()),
        Place(0, 0, 14.0, -3.0),
        SpotMan(0, 0, 4.5),
        Wait(0.5),
        ShotEvery(0.1),
        YieldMan(0, 0),
        Watch(2.5),
        Note("un fuciliere dell'Orda alza le mani; poi cade colpito: nessuna seconda arma".into()),
        Band(&["r_rifle"], 14.0, -9.0),
        Wait(0.6),
        SpotBand(4.5),
        Wait(0.3),
        YieldBand(true),
        Watch(2.5),
        Doom(super::infantry::Fell::Shot),
        Watch(2.5),
        Note("un mitragliere dell'Orda si arrende e torna a combattere: l'arma torna nelle sue mani".into()),
        Band(&["r_mg"], 17.0, -6.0),
        Wait(0.6),
        SpotBand(4.5),
        YieldBand(true),
        Watch(2.0),
        YieldBand(false),
        Watch(1.5),
        Note("un predone si arrende dentro una casa: l'arma resta sul suo solaio".into()),
        Band(&["r_rifle"], 10.0, -8.0),
        Wait(0.3),
        Lodge,
        Wait(0.6),
        SpotBand(6.0),
        YieldBand(true),
        Watch(3.0),
        Wait(0.5),
    ]
}

/// Thirty of the Horde lying dead round the tank, their weapons dropped, then the field watched 20 s at the quality
/// asked: the frame times with them (with `RUSTLINE_DROP=0` the weapons stay in the hands, the time before).
fn thirty_dead() -> Vec<Step> {
    use Step::*;
    const SIX: &[&str] = &["r_rifle", "r_sniper", "r_mg", "r_rabble", "r_rpg", "r_rifle"];
    let mut s = vec![Wait(7.0), Home, Wait(1.0), Key(KeyCode::F4), View(22.0)];
    for (ahead, right) in [(10.0, 6.0), (10.0, -6.0), (16.0, 0.0), (6.0, 10.0), (6.0, -10.0)] {
        s.extend([Band(SIX, ahead, right), Wait(0.5), Doom(super::infantry::Fell::Shot), Wait(0.3)]);
    }
    s.extend([Note("trenta morti a terra con le loro armi".into()), Wait(3.0), ShotEvery(10.0), Watch(20.0), Wait(0.5)]);
    s
}

/// The choice of a new Job (the director, 2026-12-21: «non é più possibile al momento farò avanzare di grado i
/// soldati e scegliere la nuova specializzazione»): our first squad's men raised past the level that opens it, then
/// the game left running a long while for the choice to be tried with the real mouse.
fn job_choice() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Key(KeyCode::F4),
        View(16.0),
        Note("mestieri: la prima squadra a 60 XP, oltre il livello che apre la scelta".into()),
        Xp(0, 0, 60.0),
        Xp(0, 1, 60.0),
        Xp(0, 2, 60.0),
        Wait(1.0),
        Shot("mestieri-pronti.png".into()),
        CardClick(0, 0),
        Wait(0.6),
        Shot("mestieri-scelta-0.png".into()),
        JobRow(0, 0, 0),
        Wait(0.6),
        Shot("mestieri-preso-0.png".into()),
        CardClick(0, 2),
        Wait(0.6),
        Shot("mestieri-scelta-2.png".into()),
        JobRow(0, 2, 9),
        Wait(0.6),
        Shot("mestieri-resta-2.png".into()),
        CardClick(0, 2),
        Wait(0.6),
        Shot("mestieri-resta-2-chiuso.png".into()),
        Xp(0, 2, 60.0),
        Wait(2.0),
    ]
}

/// The powers by level (design/soldati.md §5): a rifleman at level 1 sees the flashbang storm grey in his squad's
/// menu, at level 2 it is open.
fn powers_by_level() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Key(KeyCode::F4),
        View(16.0),
        Note("poteri: il fuciliere al livello 1, poi al 2, e il menu della squadra su un edificio".into()),
        Trade(0, 0, "rifle"),
        Wait(1.0),
        Xp(0, 0, 0.0),
        Key(KeyCode::Space),
        Wait(0.3),
        StormMenu(0),
        Wait(0.8),
        Shot("poteri-menu-livello-1.png".into()),
        Key(KeyCode::Escape),
        Wait(0.3),
        Key(KeyCode::Space),
        Xp(0, 0, 60.0),
        Wait(1.0),
        Key(KeyCode::Space),
        Wait(0.3),
        StormMenu(0),
        Wait(0.8),
        Shot("poteri-menu-livello-2.png".into()),
        Wait(1.0),
    ]
}

/// The medic's powers (design/soldati.md §5, P3): at level 1 his squad's menu has Stimolanti grey, at level 2 open;
/// given, the squad is on them (the radio says so).
fn medic_powers() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Key(KeyCode::F4),
        View(16.0),
        Note("medico: il medico al livello 1, poi al 2, il menu della squadra sul terreno, poi gli Stimolanti".into()),
        Trade(0, 0, "medic"),
        Wait(1.0),
        Xp(0, 0, 0.0),
        Key(KeyCode::Space),
        Wait(0.3),
        GroundMenu(0),
        Wait(0.8),
        Shot("medico-menu-livello-1.png".into()),
        Key(KeyCode::Escape),
        Wait(0.3),
        Key(KeyCode::Space),
        Xp(0, 0, 60.0),
        Wait(1.0),
        Key(KeyCode::Space),
        Wait(0.3),
        GroundMenu(0),
        Wait(0.8),
        Shot("medico-menu-livello-2.png".into()),
        Key(KeyCode::Escape),
        Wait(0.3),
        Key(KeyCode::Space),
        Give(0, "stims"),
        Wait(1.0),
        Shot("medico-stimolanti.png".into()),
        Give(0, "stims"),
        Wait(1.0),
        Shot("medico-stimolanti-non-pronti.png".into()),
        Wait(1.0),
    ]
}

/// P4 (design/soldati.md §5): the rifleman's grenades and the engineer's shaped charges grey in the menu before
/// their level 3, then in its rows by themselves; a storm by a rifleman of level 3 on a house a raider holds, its
/// grenades thrown in from the door.
fn p4_powers() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Key(KeyCode::F4),
        View(16.0),
        Note("p4: fuciliere al livello 1 e 3, geniere al 2 e 3, poi un assalto con le granate".into()),
        Trade(0, 0, "rifle"),
        Trade(0, 1, "eng"),
        Wait(1.0),
        Xp(0, 0, 0.0),
        Xp(0, 1, 60.0),
        Key(KeyCode::Space),
        Wait(0.3),
        StormMenu(0),
        Wait(0.8),
        Shot("p4-assalto-livello-1.png".into()),
        Key(KeyCode::Escape),
        Wait(0.3),
        GroundMenu(0),
        Wait(0.8),
        Shot("p4-geniere-livello-2.png".into()),
        Key(KeyCode::Escape),
        Wait(0.3),
        Key(KeyCode::Space),
        Xp(0, 0, 400.0),
        Xp(0, 1, 400.0),
        Wait(1.0),
        Key(KeyCode::Space),
        Wait(0.3),
        StormMenu(0),
        Wait(0.8),
        Shot("p4-assalto-livello-3.png".into()),
        Key(KeyCode::Escape),
        Wait(0.3),
        GroundMenu(0),
        Wait(0.8),
        Shot("p4-geniere-livello-3.png".into()),
        Key(KeyCode::Escape),
        Wait(0.3),
        Key(KeyCode::Space),
        Band(&["r_rifle"], 30.0, 0.0),
        Wait(0.5),
        StormHeld(0),
        Spot("rifle", 14.0),
        Wait(1.0),
        Shot("p4-assalto-1.png".into()),
        Wait(0.6),
        Shot("p4-assalto-2.png".into()),
        Wait(0.6),
        Shot("p4-assalto-3.png".into()),
        Wait(1.5),
        Shot("p4-assalto-4.png".into()),
        Wait(3.0),
        Shot("p4-assalto-5.png".into()),
        Radio,
        Wait(1.0),
    ]
}

/// The director, 2026-12-22: «i soldati morti rimangono bloccati nella squadra. i morti dovrebbero sparire dopo
/// qualche secondo, lasciando spazio per nuovi soldati». A man falls: his card for a few seconds, then his place
/// empty; another falls and a man of another squad joins at once; a squad falls whole and its block goes; the
/// pointer on the bar with a squad picked, the cover's badge not over it.
fn dead_cards() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Squads,
        View(16.0),
        Wait(2.0),
        Note("carte-morti: un caduto, la sua carta qualche secondo, poi il posto libero; un nuovo entra; una squadra intera cade".into()),
        Shot("carte-morti-prima.png".into()),
        Fall(0, 1),
        Wait(1.0),
        Shot("carte-morti-caduto.png".into()),
        Wait(4.0),
        Shot("carte-morti-posto-libero.png".into()),
        Fall(0, 2),
        Wait(0.5),
        Join(1, 0),
        Wait(0.8),
        Shot("carte-morti-nuovo-entra.png".into()),
        FallAll(2),
        Wait(1.0),
        Shot("carte-morti-squadra-caduta.png".into()),
        Wait(4.5),
        Shot("carte-morti-squadra-sparita.png".into()),
        Key(KeyCode::F1),
        Wait(0.3),
        OverCard(0, 0),
        Wait(0.8),
        Shot("carte-morti-puntatore-sulla-barra.png".into()),
        Wait(0.5),
    ]
}

/// «Un uomo solo» (design/soldati.md §5; the director, 2026-12-22: «Solo lui»): the first squad made of a scout, a
/// machine gunner, a medic at level 2 and an anti-tank; the scout sent alone on a recon, the machine gunner alone on a
/// sector, the medic's Stimolanti, the anti-tank's rocket on the nearest vehicle; his mates keep their place; then an
/// order to the squad calls them all back.
fn man_alone() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Squads,
        View(22.0),
        Note("uomo-solo: un potere premuto sulla carta, agisce solo lui; un ordine alla squadra lo richiama".into()),
        Trade(0, 0, "scout"),
        Trade(0, 1, "mg"),
        Trade(0, 2, "medic"),
        Trade(0, 3, "at"),
        Wait(1.0),
        Xp(0, 2, 60.0),
        Key(KeyCode::F4),
        View(34.0),
        Wait(1.5),
        Shot("uomo-solo-prima.png".into()),
        Man(0, 0, "recon", -6.0, 28.0),
        Wait(3.5),
        Shot("uomo-solo-ricognizione.png".into()),
        Man(0, 1, "supp_area", 10.0, 20.0),
        Wait(3.0),
        Shot("uomo-solo-soppressione.png".into()),
        Man(0, 2, "stims", 0.0, 0.0),
        Man(0, 3, "rpg", 0.0, 0.0),
        Wait(3.0),
        Shot("uomo-solo-rpg.png".into()),
        Radio,
        Give(0, "move_cover"),
        Wait(5.0),
        Shot("uomo-solo-richiamati.png".into()),
        Radio,
        Wait(1.0),
    ]
}

/// P5 of the powers (design/soldati.md §5): a sniper and a machine gunner of level 2, each from his card: the
/// anti-materiel shot at the nearest raiders' vehicle, the suppression cone with its anti-infantry rounds.
fn powers_p5() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Squads,
        View(22.0),
        Note("poteri-p5: colpo antimateriale del cecchino e cono di soppressione del mitragliere, dalle loro carte".into()),
        Trade(0, 0, "sniper"),
        Trade(0, 1, "mg"),
        Wait(1.0),
        Xp(0, 0, 60.0),
        Xp(0, 1, 60.0),
        Key(KeyCode::F4),
        View(34.0),
        Wait(1.5),
        Shot("p5-prima.png".into()),
        Man(0, 0, "anti_mat", 0.0, 0.0),
        Wait(12.0),
        Shot("p5-antimateriale.png".into()),
        Radio,
        Man(0, 1, "supp_area", 10.0, 20.0),
        Wait(5.0),
        Shot("p5-soppressione.png".into()),
        Radio,
        Wait(1.0),
    ]
}

/// P6 of the powers (design/soldati.md §5): an anti-tank man of level 2 lays his minefield ahead, a scout runs his
/// Ricognizione out and back, both from their cards.
fn powers_p6() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Squads,
        View(22.0),
        Note("poteri-p6: campo minato del controcarro e ricognizione di corsa dell'esploratore, dalle loro carte".into()),
        Trade(0, 0, "at"),
        Trade(0, 1, "scout"),
        Wait(1.0),
        Xp(0, 0, 60.0),
        Xp(0, 1, 120.0),
        Key(KeyCode::F4),
        View(34.0),
        Wait(1.5),
        Shot("p6-prima.png".into()),
        Man(0, 0, "mines", 0.0, 14.0),
        Wait(8.0),
        Shot("p6-mine.png".into()),
        Radio,
        Man(0, 1, "recon", -8.0, 26.0),
        Wait(4.0),
        Shot("p6-ricognizione.png".into()),
        Radio,
        Wait(1.0),
    ]
}

/// The holes (the director, 2026-12-23: «un geniere che ho fatto rientrare in un cratere creato da una sua carica
/// satchel; ha piazzato un'altra carica, e non è riuscito a scappare»): our engineer, at his level 3, sets a shaped
/// charge ahead from his card; once it has gone off he is sent back into its crater, sets another at its bottom and
/// climbs out with his hands before it goes. Filmed when `RUSTLINE_PLUME_VIDEO` is set.
fn holes() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Squads,
        View(22.0),
        Note("buche: il geniere rientra nel cratere della sua carica cava, ne piazza un'altra e ne esce prima dello scoppio".into()),
        Trade(0, 0, "eng"),
        Wait(1.0),
        Xp(0, 0, 120.0),
        Key(KeyCode::F4),
        View(18.0),
        Wait(1.5),
        Man(0, 0, "charge", 0.0, 9.0),
        Wait(24.0),
        Shot("buche-cratere.png".into()),
        Radio,
        Film(true),
        Man(0, 0, "charge", 0.0, 9.0),
        Wait(7.0),
        Shot("buche-dentro.png".into()),
        Wait(3.0),
        Shot("buche-esce.png".into()),
        Wait(4.0),
        Shot("buche-fuori.png".into()),
        Radio,
        Wait(8.0),
        Shot("buche-scoppio.png".into()),
        Radio,
        Film(false),
        Wait(1.0),
    ]
}

/// A Recruit's choice (the director, 2026-12-21: «fuciliere + uno a sorte»; «il livello 0 è solo della Recluta»): our
/// first squad's first man made a Recruit at level 1, his card's choice opened, the drawn Job taken: he is at its level 1.
fn recruit_choice() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Key(KeyCode::F4),
        View(16.0),
        Note("recluta: fuciliere più un mestiere a sorte, il nuovo mestiere al livello 1".into()),
        Trade(0, 0, "recruit"),
        Wait(0.5),
        Xp(0, 0, 30.0),
        Wait(0.5),
        CardClick(0, 0),
        Wait(0.6),
        Shot("recluta-scelta.png".into()),
        JobRow(0, 0, 1),
        Wait(1.0),
        Xp(0, 0, 0.0),
        Shot("recluta-presa.png".into()),
        Wait(1.0),
    ]
}

/// Squads of any make-up (the director, 2026-12-21: «una squadra può essere fatta anche da 4 cecchini»): our first
/// squad's scout takes the sniper's Job on his card and stays in it, then its other men become snipers too.
fn free_squads() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Home,
        Wait(1.0),
        Key(KeyCode::F4),
        View(16.0),
        Note("squadre-libere: l'esploratore diventa cecchino e resta, poi una squadra di soli cecchini".into()),
        Xp(0, 2, 60.0),
        Wait(0.5),
        CardClick(0, 2),
        Wait(0.6),
        Shot("squadre-scelta-cecchino.png".into()),
        JobRow(0, 2, 0),
        Wait(1.5),
        Shot("squadre-cecchino-resta.png".into()),
        Trade(0, 0, "sniper"),
        Trade(0, 1, "sniper"),
        Wait(1.5),
        Shot("squadre-tre-cecchini.png".into()),
        Wait(1.0),
    ]
}

/// The camera held on a man of a role ([`Step::Spot`]): the role's id and the camera's distance.
#[derive(Resource, Default)]
pub(super) struct QaSpot(Option<(&'static str, f32)>);

/// The camera held on one man, alive or dead ([`Step::SpotMan`], [`Step::SpotBand`]): his place in the squads and the
/// camera's distance. Over [`QaSpot`] while set.
#[derive(Resource, Default)]
pub(super) struct QaSpotOn(Option<((usize, usize), f32)>);

/// The camera held on a Horde vehicle ([`Step::SpotVeh`]): its kind, the camera's distance and its bearing round the
/// vehicle's bow, degrees. Over [`QaSpotOn`] while set.
#[derive(Resource, Default)]
pub(super) struct QaSpotVeh(Option<(&'static str, f32, f32)>);

/// The camera held on [`QaSpotVeh`]'s vehicle, after [`spot_camera`].
pub(super) fn spot_vehicle(on: Option<Res<QaSpotVeh>>, cfg: Res<GameConfig>, fleet: Option<Res<Fleet>>, mut cams: Query<&mut RtsCamera>) {
    let (Some((kind, dist, deg)), Some(fleet)) = (on.and_then(|o| o.0), fleet) else { return };
    let Some(v) = fleet.vehs.iter().find(|v| v.hit.alive() && fleet.defs.get(v.kind).is_some_and(|d| d.id == kind)) else { return };
    for mut cam in cams.iter_mut() {
        (cam.focus, cam.focus_y) = (v.d.pos, v.y + 0.8);
        cam.dist = dist.clamp(cfg.camera.dist_min_m, cfg.camera.dist_max_m);
        cam.yaw = v.d.heading + deg.to_radians();
        cam.yaw_target = cam.yaw;
    }
}

/// Each frame, after the camera followed the tank: its focus on the nearest live man of [`QaSpot`]'s role, of either
/// side, looking across the line from him to the tank (his weapon seen from its side).
pub(super) fn spot_camera(spot: Res<QaSpot>, on: Option<Res<QaSpotOn>>, cfg: Res<GameConfig>, inf: Option<Res<Infantry>>, tanks: Query<&Tank>, mut cams: Query<&mut RtsCamera>) {
    let (Some(inf), Ok(tank)) = (inf, tanks.single()) else { return };
    // one man, alive or dead ([`QaSpotOn`]), over the nearest live man of a role
    let one = on.and_then(|o| o.0).and_then(|((k, i), d)| inf.squads.get(k)?.soldiers.get(i).map(|m| (m, d)));
    let (m, dist) = match one {
        Some(x) => x,
        None => {
            let Some((id, dist)) = spot.0 else { return };
            let role = cfg.role.iter().position(|r| r.id == id);
            let Some(m) = inf.squads.iter().flat_map(|q| q.soldiers.iter().filter(|m| m.alive() && m.afoot() && Some(m.role) == role)).min_by(|a, b| a.pos.distance(tank.pos).total_cmp(&b.pos.distance(tank.pos))) else { return };
            (m, dist)
        }
    };
    let line = (tank.pos - m.pos).normalize_or(Vec2::Y);
    for mut cam in cams.iter_mut() {
        cam.focus = m.pos;
        cam.focus_y = m.y + 1.0;
        cam.dist = dist.clamp(cfg.camera.dist_min_m, cfg.camera.dist_max_m);
        cam.yaw = (-line.y).atan2(line.x);
        cam.yaw_target = cam.yaw;
    }
}

fn passive() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), View(70.0), Note("nemici fermi; scafo leggero, 75 mm".into()), Shot("pas-inizio.png".into())];
    // the cannon on single men of the near bands
    for c in ["frag", "heat", "ap"] {
        s.push(Fire("un uomo", c, At::LineToRaider(1.0)));
    }
    s.push(Shot("pas-cannone-uomini.png".into()));
    // the coax on every man left
    s.push(CoaxKill(14));
    s.push(Shot("pas-coax.png".into()));
    s.push(Scan);
    // on the move: full speed down the road, three AP at the ground 40 m ahead
    s.push(Home);
    s.push(Wait(0.5));
    s.push(Drive(1.0, 0.0));
    s.push(Wait(2.0));
    for _ in 0..3 {
        s.push(Fire("in corsa", "ap", At::Ground(40.0, 0.0)));
    }
    s.push(Drive(1.0, 0.6));
    s.push(Fire("in curva", "ap", At::Ground(35.0, 0.0)));
    s.push(Drive(0.0, 0.0));
    s.push(Wait(1.0));
    s.push(Shot("pas-in-corsa.png".into()));
    // every vehicle till it is a wreck, AP and HEAT in turn
    for (k, c, max) in [
        ("bike", "ap", 6),
        ("buggy", "heat", 6),
        ("technical", "ap", 8),
        ("truck", "heat", 8),
        ("r_spg", "ap", 10),
        ("r_tank", "heat", 10),
        ("boss", "ap", 30),
        ("depot", "heat", 12),
    ] {
        s.push(FaceVeh(k));
        s.push(Wait(0.5));
        s.push(KillVeh(k, c, 0, max));
        s.push(Wait(2.0));
        s.push(Shot(format!("pas-relitto-{k}.png")));
    }
    s.push(Scan);
    // the other hulls' guns, from a standstill on the ground 40 m ahead
    for (hull, c) in [("carro da battaglia, 105 mm", "ap"), ("APC, 25 mm", "frag")] {
        s.push(Key(KeyCode::F8));
        s.push(Wait(3.0));
        s.push(Note(hull.into()));
        for r in [-10.0, 10.0] {
            s.push(Fire("da fermo", c, At::Ground(40.0, r)));
        }
    }
    s.push(Shot("pas-fine.png".into()));
    s.push(Wait(2.0));
    s
}

/// The enemies let act (see the module's doc).
fn active() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        View(110.0),
        Note("nemici attivi; scafo leggero, 75 mm; il carro fermo".into()),
        Key(KeyCode::F5),
        Watch(40.0),
        Note("il carro combatte da fermo".into()),
        Fight(60.0),
        Note("il carro avanza combattendo".into()),
        Drive(1.0, 0.0),
        Fight(12.0),
        Drive(0.0, 0.0),
        Fight(20.0),
        Note("il carro si ferma e guarda".into()),
        Watch(20.0),
        Scan,
        Wait(2.0),
    ]
}

/// The portraits in a fight (see the module's doc): four squads of four, the enemies acting, a photo every 1.5 s.
fn portraits() -> Vec<Step> {
    use Step::*;
    vec![
        Wait(7.0),
        Squads,
        Wait(2.0),
        View(70.0),
        ShotEvery(1.5),
        Note("ritratti: quattro squadre di quattro, nemici attivi".into()),
        Key(KeyCode::F5),
        Watch(40.0),
        Note("il carro combatte".into()),
        Fight(50.0),
        Watch(10.0),
        Wait(1.0),
    ]
}

/// Every kind of wall brought down (see the module's doc): the pack's index, the shots at most.
fn demolition(levels: &[i32]) -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F8), Wait(3.0), View(90.0), Note("demolizione; carro da battaglia, 105 mm, FRAG".into())];
    // the houses in their order (the tallest first: their fall reaches the others), as many rounds at most as A.5
    // asks for their kind and more
    for (b, &lv) in levels.iter().enumerate() {
        let max = match lv {
            ..=1 => 8,
            2 => 25,
            3..=4 => 35,
            _ => 40,
        };
        s.push(Demolish(b, "frag", 0, max));
    }
    s.push(Scan);
    s.push(Wait(2.0));
    s
}

/// Every Horde vehicle of the range photographed standing, near and at play distance (`mezzi-orda`).
fn horde_vehicles() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), Key(KeyCode::F4), Note("mezzi dell'Orda: ognuno vicino e alla distanza di gioco".into())];
    for (_, _, kind) in super::sandbox::RANGE_HULLS.iter().filter(|h| h.2 != "depot") {
        for (back, d, tag) in [(9.0, 14.0, "vicino"), (25.0, 45.0, "gioco")] {
            s.push(NearVeh(kind, back));
            s.push(View(d));
            s.push(Wait(1.5));
            s.push(Shot(format!("mezzo-{kind}-{tag}.png")));
        }
    }
    // the last shot is saved a frame later: the run must not end on it
    s.push(Wait(1.0));
    s
}

/// Our vehicles (`mezzi-nostri`, set down by the sandbox for this script: super::sandbox::OUR_HULLS and
/// OUR_TRANSPORTS), each close and at the game's distance.
fn our_vehicles() -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(9.0), Key(KeyCode::F4), Note("i nostri mezzi: ognuno vicino e alla distanza di gioco".into())];
    for kind in super::sandbox::OUR_TRANSPORTS.into_iter().chain(super::sandbox::OUR_HULLS.map(|h| h.2)) {
        for (back, d, tag) in [(9.0, 14.0, "vicino"), (25.0, 45.0, "gioco")] {
            s.push(NearOurs(kind, back));
            s.push(View(d));
            s.push(Wait(1.5));
            s.push(Shot(format!("mezzo-{kind}-{tag}.png")));
        }
    }
    // the last shot is saved a frame later: the run must not end on it
    s.push(Wait(1.0));
    s
}

/// Every building photographed from its north side, then from its south side (`edifici`): how they stand.
fn buildings(n_bld: usize) -> Vec<Step> {
    use Step::*;
    let mut s = vec![Wait(7.0), View(75.0)];
    for b in 0..n_bld {
        for side in [0u8, 2] {
            s.push(FaceSide(b, side, 30.0));
            s.push(Wait(1.5));
            s.push(Look(b, 55.0));
            s.push(Wait(0.6));
            s.push(Shot(format!("edificio-{b}-{side}.png")));
            s.push(Wait(0.3));
            s.push(Resume);
        }
    }
    s.push(Wait(2.0));
    s
}

/// The nearest live raider to `p`: his squad and man, position and ground height.
fn nearest_man(inf: &Infantry, p: Vec2) -> Option<(usize, usize, Vec2, f32)> {
    inf.squads
        .iter()
        .enumerate()
        .filter(|(_, q)| q.side == Side::Raider)
        .flat_map(|(s, q)| q.soldiers.iter().enumerate().filter(|(_, m)| m.alive()).map(move |(i, m)| (s, i, m.pos, m.y)))
        .min_by(|a, b| a.2.distance(p).total_cmp(&b.2.distance(p)))
}

/// The nearest live raider to `p`: his position and ground height.
fn nearest_raider(inf: &Infantry, p: Vec2) -> Option<(Vec2, f32)> {
    nearest_man(inf, p).map(|(_, _, p, y)| (p, y))
}

fn raiders_alive(inf: &Infantry) -> usize {
    inf.squads.iter().filter(|q| q.side == Side::Raider).flat_map(|q| q.soldiers.iter()).filter(|m| m.alive()).count()
}

/// The live vehicle of kind `k`: its position, its middle's height, its hit points.
fn veh(fleet: &Fleet, k: &str) -> Option<(Vec2, f32, f32)> {
    fleet.vehs.iter().find(|v| v.hit.alive() && fleet.defs.get(v.kind).is_some_and(|d| d.id == k)).map(|v| (v.d.pos, v.y + v.hit.top * 0.5, v.hit.hp))
}

fn kind_of(fleet: &Fleet, k: usize) -> &str {
    fleet.defs.get(k).map_or("?", |d| d.id.as_str())
}

/// The elements of the house over building `b` (A6's log): per kind, the most used and how many past 0.7 and 1.
fn elems(d: &Destruction, b: [f32; 4], vm: f32) -> String {
    let c = [((b[0] + b[2]) * 0.5 / vm) as i32, ((b[1] + b[3]) * 0.5 / vm) as i32];
    let Some(s) = d.col.zones.list.iter().find(|s| s.zone.plan.is_some() && (s.zone.lo[0]..s.zone.hi[0]).contains(&c[0]) && (s.zone.lo[2]..s.zone.hi[2]).contains(&c[1]))
    else {
        return "nessuna distinta".into();
    };
    let (Some(plan), Some(bill)) = (s.zone.plan.as_deref(), s.bill.as_deref()) else { return "distinta non misurata".into() };
    let np = crate::world::elements::Reader::new(plan).pil.len();
    let mut by: std::collections::BTreeMap<String, (f32, usize, usize, usize)> = std::collections::BTreeMap::new();
    for (e, &u) in s.elem_util.iter().enumerate() {
        if bill.at0.n.get(e).copied().unwrap_or(0) == 0 {
            continue;
        }
        let k = by.entry(format!("{:?}", plan.kind(e as u32, np).0)).or_default();
        k.0 = k.0.max(u);
        k.1 += usize::from(u > 0.7);
        k.2 += usize::from(u > 1.0);
        k.3 += 1;
    }
    let parts: Vec<String> = by.iter().map(|(k, v)| format!("{k} {} max {:.2} >0.7:{} >1:{}", v.3, v.0, v.1, v.2)).collect();
    // what is past its capacity: kind, storey, and the share of its section left
    let over: Vec<String> = s
        .elem_util
        .iter()
        .enumerate()
        .filter(|&(e, &u)| u > 1.0 && bill.at0.n.get(e).copied().unwrap_or(0) > 0)
        .map(|(e, _)| {
            let (k, st, rest) = plan.kind(e as u32, np);
            format!("{k:?}{st}.{rest}")
        })
        .collect();
    format!("{} {} | oltre: {}", if plan.frame { "telaio" } else { "muratura" }, parts.join(" | "), over.join(" "))
}

/// A house the scripts use: its footprint's box, metres (west, north, east, south: x, z), its name and typology, its
/// storeys.
type Bld = ([f32; 4], String, i32);

/// The houses of the map the scripts use: of those with a bill of elements, the nearest to `start` of each typology
/// (masonry or frame, and their storeys), at most eight, the tallest first (their fall reaches the others).
fn houses(map: &VoxelMap, start: Vec2) -> Vec<Bld> {
    let vm = map.voxel_m;
    let mut all: Vec<(f32, bool, Bld)> = map
        .zones
        .iter()
        .filter_map(|z| {
            let pl = z.plan.as_deref()?;
            let x0 = (pl.org[0] + pl.off) as f32 * vm;
            let z0 = (pl.org[2] + pl.off) as f32 * vm;
            let b = [x0, z0, x0 + (pl.w * pl.f) as f32 * vm, z0 + (pl.d * pl.f) as f32 * vm];
            let c = Vec2::new((b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5);
            let typ = if pl.frame { "telaio" } else { "muratura" };
            Some((c.distance(start), pl.frame, (b, format!("{} ({typ})", z.name), pl.fl)))
        })
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut seen = HashSet::new();
    let mut out: Vec<Bld> = all.into_iter().filter(|(_, frame, b)| seen.insert((*frame, b.2))).map(|(_, _, b)| b).take(8).collect();
    out.sort_by_key(|b| -b.2);
    out
}

/// A voxel that is not air nor water at `p`, metres.
fn solid(map: &VoxelMap, p: Vec3) -> bool {
    let v = map.voxel_m;
    let m = map.world.get((p.x / v).floor() as i32, (p.y / v).floor() as i32, (p.z / v).floor() as i32).0;
    m != 0 && m != map.ids.water
}

/// Anything (water too) at `p`, metres.
fn filled(map: &VoxelMap, p: Vec3) -> bool {
    let v = map.voxel_m;
    map.world.get((p.x / v).floor() as i32, (p.y / v).floor() as i32, (p.z / v).floor() as i32).0 != 0
}

/// What stands on a building's box over its ground `base`: voxels over 0.5 m, voxels over 3 m, the top over the
/// ground, and the middle of what stands over 3 m.
fn standing(map: &VoxelMap, b: [f32; 4], base: f32) -> (usize, usize, f32, Vec3) {
    let v = map.voxel_m;
    let [nx, _, _] = map.world.dims();
    let hs = map.world.heights();
    let (x0, x1, z0, z1) = ((b[0] / v) as i32, (b[2] / v) as i32, (b[1] / v) as i32, (b[3] / v) as i32);
    let (y05, y3) = (((base + 0.5) / v) as i32, ((base + 3.0) / v) as i32);
    let (mut n05, mut n3, mut top, mut sum) = (0usize, 0usize, 0i32, Vec3::ZERO);
    for z in z0..z1 {
        for x in x0..x1 {
            let h = i32::from(hs[x as usize + nx * z as usize]);
            for y in y05..h {
                let m = map.world.get(x, y, z).0;
                if m != 0 && m != map.ids.water {
                    n05 += 1;
                    top = top.max(y + 1);
                    if y >= y3 {
                        n3 += 1;
                        sum += Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5) * v;
                    }
                }
            }
        }
    }
    let mid = if n3 > 0 { sum / n3 as f32 } else { Vec3::new((b[0] + b[2]) * 0.5, base + 1.5, (b[1] + b[3]) * 0.5) };
    (n05, n3, (top as f32 * v - base).max(0.0), mid)
}

/// The lowest ground on a ring 3 m round a building's box: its ground floor's level.
fn base_of(map: &VoxelMap, b: [f32; 4]) -> f32 {
    let (cx, cz) = ((b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5);
    [(b[0] - 3.0, cz), (b[2] + 3.0, cz), (cx, b[1] - 3.0), (cx, b[3] + 3.0), (b[0] - 3.0, b[1] - 3.0), (b[2] + 3.0, b[3] + 3.0)]
        .iter()
        .map(|&(x, z)| map.height_at(x, z))
        .fold(f32::MAX, f32::min)
}

/// Puts the tank at `p` facing `face` (radians), on the first pose that fits.
fn put(cfg: &GameConfig, map: &VoxelMap, tank: &mut Tank, prev: &mut TankPrev, p: Vec2, face: f32) {
    if let Some(t) = Tank::spawn_near(&cfg.tank, map, p, face) {
        *tank = t.clone();
        prev.0 = t;
    }
}

/// The camera looking along `d` (x, z).
fn look(cams: &mut Query<&mut RtsCamera>, d: Vec2) {
    if d.length_squared() < 1e-6 {
        return;
    }
    for mut cam in cams.iter_mut() {
        cam.yaw = (-d.x).atan2(-d.y);
        cam.yaw_target = cam.yaw;
    }
}

/// Once a second: a man, a corpse, a vehicle or a wreck inside a wall, hanging in the air or sunk; told when seen in
/// two scans in a row, once each.
fn scan(qa: &mut Qa, map: &VoxelMap, inf: &Infantry, fleet: &Fleet, tank: &Tank, cfg: &GameConfig) {
    let mut now = HashSet::new();
    for (s, q) in inf.squads.iter().enumerate() {
        for (i, m) in q.soldiers.iter().enumerate() {
            let side = if q.side == Side::Raider { "predone" } else { "nostro" };
            let who = format!("{side} {s}.{i} ({}{})", cfg.role.get(m.role).map_or("?", |r| r.id.as_str()), if m.alive() { "" } else { ", morto" });
            let p = Vec3::new(m.pos.x, m.y, m.pos.y);
            if m.alive() && solid(map, p + Vec3::Y * 1.0) && solid(map, p + Vec3::Y * 1.5) {
                now.insert(format!("{who} dentro un muro a ({:.1}, {:.1}, {:.1})", p.x, p.y, p.z));
            }
            if !filled(map, p - Vec3::Y * 0.15) && !filled(map, p - Vec3::Y * 0.4) {
                now.insert(format!("{who} sospeso in aria a ({:.1}, {:.1}, {:.1}), suolo sotto a {:.1} m", p.x, p.y, p.z, map.height_at(p.x, p.z)));
            }
            if solid(map, p + Vec3::Y * 0.3) && solid(map, p + Vec3::Y * 0.8) && solid(map, p + Vec3::Y * 1.6) {
                now.insert(format!("{who} sepolto a ({:.1}, {:.1}, {:.1})", p.x, p.y, p.z));
            }
        }
    }
    for v in &fleet.vehs {
        let who = format!("mezzo {} #{}{}", kind_of(fleet, v.kind), v.d.id, if v.hit.alive() { "" } else { " (relitto)" });
        let p = Vec3::new(v.d.pos.x, v.y, v.d.pos.y);
        if solid(map, p + Vec3::Y * (v.hit.top * 0.5)) && solid(map, p + Vec3::Y * (v.hit.top * 0.9)) {
            now.insert(format!("{who} dentro il terreno o un muro a ({:.1}, {:.1}, {:.1})", p.x, p.y, p.z));
        }
        if !filled(map, p - Vec3::Y * 0.3) && !filled(map, p - Vec3::Y * 0.8) {
            now.insert(format!("{who} sospeso a ({:.1}, {:.1}, {:.1}), suolo sotto a {:.1} m", p.x, p.y, p.z, map.height_at(p.x, p.z)));
        }
    }
    let tp = Vec3::new(tank.pos.x, tank.y, tank.pos.y);
    if !filled(map, tp - Vec3::Y * 0.3) && !filled(map, tp - Vec3::Y * 0.8) {
        now.insert(format!("il carro sospeso a ({:.1}, {:.1}, {:.1}), suolo sotto a {:.1} m", tp.x, tp.y, tp.z, map.height_at(tp.x, tp.z)));
    }
    if solid(map, tp + Vec3::Y * 1.2) && solid(map, tp + Vec3::Y * 2.0) {
        now.insert(format!("il carro dentro un muro a ({:.1}, {:.1}, {:.1})", tp.x, tp.y, tp.z));
    }
    // a key without coordinates, so a thing that stays put is told once
    let key = |a: &String| a.split(" a (").next().unwrap_or(a).to_string();
    for a in &now {
        let k = key(a);
        if qa.seen.iter().any(|s| key(s) == k) && qa.told.insert(k) {
            println!("rustline qa: ANOMALIA {a}");
        }
    }
    qa.seen = now;
}

/// Every 5 s while watching: the field in one line.
fn log_field(qa: &mut Qa, inf: &Infantry, fleet: &Fleet, tank: &Tank, battle: &Battle, cfg: &GameConfig) {
    let mut alive = 0;
    let mut moved = 0;
    let mut dsum = 0.0;
    let mut covered = 0;
    let mut at = HashMap::new();
    for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Raider) {
        for (i, m) in q.soldiers.iter().enumerate().filter(|(_, m)| m.alive()) {
            alive += 1;
            dsum += m.pos.distance(tank.pos);
            covered += usize::from(m.cover > 0);
            if qa.men_at.get(&(s, i)).is_some_and(|p| p.distance(m.pos) > 1.0) {
                moved += 1;
            }
            at.insert((s, i), m.pos);
        }
    }
    qa.men_at = at;
    let mut vs = Vec::new();
    let mut vat = HashMap::new();
    for v in fleet.vehs.iter().filter(|v| v.hit.alive()) {
        let sp = qa.veh_at.get(&v.d.id).map_or(0.0, |p| p.distance(v.d.pos) / 5.0);
        vs.push(format!("{} {:.0} m {:.1} m/s {:.0} pv", kind_of(fleet, v.kind), v.d.pos.distance(tank.pos), sp, v.hit.hp));
        vat.insert(v.d.id, v.d.pos);
    }
    qa.veh_at = vat;
    let mean = if alive > 0 { dsum / alive as f32 } else { 0.0 };
    println!(
        "rustline qa: [{:>5.1} s] predoni vivi {alive} (mossi {moved}, al coperto {covered}, a {mean:.0} m in media); traccianti nemici {} ; carro {:.0}/{:.0} pv ({:+.0}); colpi del carro {}; mezzi: {}",
        qa.clock,
        qa.enemy_tracers,
        battle.tank_hp,
        battle.tank_max,
        battle.tank_hp - qa.hp_log,
        qa.fight_shots,
        if vs.is_empty() { "nessuno".into() } else { vs.join(" · ") }
    );
    // the Desert Rats' super specialists of ours (design/ratti-nuove-unita.md §2): health, the nearest raider, the last
    // shot, the camouflage
    for (s, q) in inf.squads.iter().enumerate().filter(|(_, q)| q.side == Side::Player) {
        for (i, m) in q.soldiers.iter().enumerate().filter(|(_, m)| cfg.role.get(m.role).is_some_and(|r| r.id == "exo" || r.id == "cloak")) {
            let near = inf.squads.iter().filter(|o| o.side == Side::Raider).flat_map(|o| o.soldiers.iter()).filter(|o| o.alive()).map(|o| o.pos.distance(m.pos)).fold(f32::INFINITY, f32::min);
            let shot = battle.fired.get(&(s, i)).map_or("mai".to_owned(), |t| format!("{:.1} s fa", battle.t - t));
            println!(
                "rustline qa:   {} (squadra {s}, uomo {i}): vita {:.0}/{:.0}, predone più vicino a {near:.0} m, ultimo colpo {shot}, mimetizzato {}",
                cfg.role[m.role].id,
                m.hp,
                m.max_hp,
                if battle.cloaked.contains_key(&(s, i)) { "sì" } else { "no" }
            );
        }
    }
    qa.enemy_tracers = 0;
    qa.hp_log = battle.tank_hp;
}

/// The script, one frame: after the window's reading of the controls, before the fixed step.
#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    mut qa: Local<Qa>,
    mut commands: Commands,
    real: Res<Time<Real>>,
    cfg: Res<GameConfig>,
    (map, inf, fleet, battle, destr, start): (
        Option<Res<VoxelMap>>,
        Option<Res<Infantry>>,
        Option<Res<Fleet>>,
        Option<Res<Battle>>,
        Option<Res<Destruction>>,
        Option<Res<super::StartPos>>,
    ),
    tr: Option<Res<Transports>>,
    stats: Res<ShotStats>,
    mut c: ResMut<PlayerControls>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut blasts: MessageReader<Blast>,
    mut tanks: Query<(&mut Tank, &mut TankPrev, &mut Gun)>,
    mut cams: Query<&mut RtsCamera>,
    mut vt: ResMut<Time<Virtual>>,
    mut exit: MessageWriter<AppExit>,
    (mut lo, mut heavy, mut film, mut ui): (
        Option<ResMut<crate::systems::loadout::Loadout>>,
        ResMut<super::heavy::Heavy>,
        Option<ResMut<crate::presentation::plumes::FilmGate>>,
        Option<ResMut<crate::presentation::interface::UiState>>,
    ),
) {
    let Some(dir) = std::env::var_os("RUSTLINE_SANDBOX_QA").map(std::path::PathBuf::from) else { return };
    let bursts: Vec<Vec3> = blasts.read().map(|b| b.at).collect();
    if qa.done {
        return;
    }
    let (Some(map), Some(inf), Some(fleet), Some(battle), Some(start)) = (map, inf, fleet, battle, start) else { return };
    let Ok((mut tank, mut prev, mut gun)) = tanks.single_mut() else { return };
    if !qa.started {
        qa.started = true;
        let scenario = std::env::var("RUSTLINE_SANDBOX_QA_SCENARIO").unwrap_or_default();
        qa.blds = houses(&map, start.0);
        for (i, b) in qa.blds.iter().enumerate() {
            println!("rustline qa: edificio {i}: «{}», {} piani, {:.0}x{:.0} m", b.1, b.2, b.0[2] - b.0[0], b.0[3] - b.0[1]);
        }
        let levels: Vec<i32> = qa.blds.iter().map(|b| b.2).collect();
        qa.steps = script(&scenario, &levels);
        qa.hp_log = battle.tank_hp;
        let _ = std::fs::create_dir_all(&dir);
        println!("rustline qa: copione «{}»", if scenario.is_empty() { "primo giro" } else { &scenario });
    }
    let blds = qa.blds.clone();
    let dt = real.delta_secs();
    let first = qa.t == 0.0;
    qa.t += dt;
    qa.clock += dt;
    if qa.i > 0 {
        qa.frame_ms.push(dt * 1000.0);
    }
    c.trigger = false;
    c.coax = false;
    if let Some(k) = qa.key_up.take() {
        keys.release(k);
    }
    if qa.drive != (0.0, 0.0) {
        c.drive.fwd = qa.drive.0;
        c.drive.turn = qa.drive.1;
        c.drive.fast = !qa.march;
    }
    if let Some(m) = qa.mouse {
        c.mouse = Some(m);
    }
    // what the enemy fires, the anomalies, the field
    qa.enemy_tracers += battle.tracers.iter().filter(|t| t.side != Side::Player && t.age < dt * 0.999).count() as u32;
    qa.scan_t += dt;
    if qa.scan_t >= 1.0 {
        qa.scan_t = 0.0;
        scan(&mut qa, &map, &inf, &fleet, &tank, &cfg);
    }
    if battle.tank_hp <= 0.0 && !qa.tank_dead {
        qa.tank_dead = true;
        println!("rustline qa: [{:.1} s] IL CARRO È DISTRUTTO; lo rimetto alla partenza (F7)", qa.clock);
        keys.press(KeyCode::F7);
        qa.key_up = Some(KeyCode::F7);
    } else if battle.tank_hp > 0.0 {
        qa.tank_dead = false;
    }
    if qa.watch {
        qa.log_t += dt;
        qa.shot_t += dt;
        if qa.log_t >= 5.0 {
            qa.log_t = 0.0;
            log_field(&mut qa, &inf, &fleet, &tank, &battle, &cfg);
        }
        if qa.shot_t >= if qa.shot_every > 0.0 { qa.shot_every } else { 10.0 } {
            use bevy::render::view::screenshot::{Screenshot, save_to_disk};
            qa.shot_t = 0.0;
            // a photo more than once a second: its tenths in the name too
            let name = if qa.shot_every > 0.0 && qa.shot_every < 1.0 { format!("att-{:05.1}s.png", qa.clock) } else { format!("att-{:03.0}s.png", qa.clock) };
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(&name)));
            println!("rustline qa: foto {name}");
        }
    }
    let Some(step) = qa.steps.get(qa.i).cloned() else {
        qa.done = true;
        let mut ms = std::mem::take(&mut qa.frame_ms);
        ms.sort_by(f32::total_cmp);
        if let Some(&worst) = ms.last() {
            let mean = ms.iter().sum::<f32>() / ms.len() as f32;
            let p99 = ms[(ms.len() * 99 / 100).min(ms.len() - 1)];
            println!("rustline qa: fotogramma medio {mean:.2} ms, p99 {p99:.2}, peggiore {worst:.2} ({} fotogrammi)", ms.len());
        }
        println!("rustline qa: fine");
        exit.write(AppExit::Success);
        return;
    };
    let ground = |p: Vec2| Vec3::new(p.x, map.height_at(p.x, p.y), p.y);
    let falls = || destr.as_ref().map_or(0, |d| d.stats.falls);
    let resolve = |at: &At, tank: &Tank| -> Option<Vec3> {
        let fwd = Vec2::new(tank.heading.sin(), tank.heading.cos());
        let right = Vec2::new(-fwd.y, fwd.x);
        match *at {
            At::Ground(a, r) => Some(ground(tank.pos + fwd * a + right * r)),
            At::LineToRaider(k) => nearest_raider(&inf, tank.pos).map(|(p, y)| {
                if (k - 1.0).abs() < 1e-3 { Vec3::new(p.x, y + 1.0, p.y) } else { ground(tank.pos + (p - tank.pos) * k) }
            }),
            At::BesideRaider(m) => nearest_raider(&inf, tank.pos).map(|(p, _)| {
                let d = (p - tank.pos).normalize_or_zero();
                ground(p + Vec2::new(-d.y, d.x) * m)
            }),
            At::Veh(k) => veh(&fleet, k).map(|(p, y, _)| Vec3::new(p.x, y, p.y)),
            At::Bld(i, dx, behind) => blds.get(i).cloned().map(|(b, _, _)| {
                let cx = (b[0] + b[2]) * 0.5 + dx;
                Vec3::new(cx, map.height_at(cx, b[1] - 1.0) + 2.0, b[1] + behind)
            }),
            At::Pt(p) => Some(p),
        }
    };
    let mut advance = false;
    match step {
        Step::Wait(s) => advance = qa.t >= s,
        Step::ShotEvery(s) => {
            qa.shot_every = s;
            advance = true;
        }
        Step::Squads => {
            let (at, heading) = (tank.pos, tank.heading);
            commands.queue(move |w: &mut World| {
                if !w.contains_resource::<Infantry>() {
                    return;
                }
                w.resource_scope(|w, mut inf: Mut<Infantry>| {
                    let (cfg, map) = (w.resource::<GameConfig>(), w.resource::<VoxelMap>());
                    use super::sandbox::{MAX_MEN, MAX_SQUADS, SquadEdit, edit_squads};
                    while inf.ours().len() < MAX_SQUADS && edit_squads(&mut inf, cfg, map, SquadEdit::NewSquad, at, heading).is_ok() {}
                    for s in inf.ours() {
                        while inf.squads[s].soldiers.len() < MAX_MEN && edit_squads(&mut inf, cfg, map, SquadEdit::AddMan(s), at, heading).is_ok() {}
                    }
                    println!("rustline qa: squadre nostre {}", inf.ours().len());
                });
            });
            advance = true;
        }
        Step::Film(on) => {
            if let Some(f) = film.as_mut() {
                f.0 = on;
            }
            advance = true;
        }
        Step::PickWeapon => {
            if let Some(u) = ui.as_mut() {
                u.pick = Some(crate::presentation::interface::Pick::Weapon);
            }
            advance = true;
        }
        Step::GunLevel(n) => {
            if let (Some(lo), Some(i)) = (lo.as_mut(), crate::systems::loadout::std_index("gun")) {
                lo.lv[i] = n;
                println!("rustline qa: arma principale al livello {n}");
            }
            advance = true;
        }
        Step::Mount(id) => {
            if let Some(lo) = lo.as_mut() {
                lo.weapon = id.into();
                if !lo.weapons_owned.iter().any(|w| w == id) {
                    lo.weapons_owned.push(id.into());
                }
                println!("rustline qa: {id} montato");
            }
            advance = true;
        }
        Step::Hold(secs, ref at, shot) => {
            if first {
                qa.shots0 = gun.shots;
                qa.ammo0 = gun.ammo.iter().sum();
            }
            qa.mouse = resolve(at, &tank);
            c.mouse = qa.mouse;
            // the seeker locks by the mouse on the body, whatever the turret does (a player's button never flickers)
            let go = qa.t > 1.0 && (tank.aligned || heavy.kind == Some("seeker"));
            if heavy.kind.is_some() {
                heavy.auto_aim = qa.mouse;
                heavy.auto_hold = go;
            } else if go {
                c.trigger = true;
            }
            if let Some(name) = shot
                && !qa.flame_shot
                && qa.t >= 1.0 + secs * 0.6
            {
                use bevy::render::view::screenshot::{Screenshot, save_to_disk};
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
                println!("rustline qa: foto {name}");
                qa.flame_shot = true;
            }
            if qa.t >= secs + 1.0 {
                qa.flame_shot = false;
                heavy.auto_aim = None;
                heavy.auto_hold = false;
                qa.mouse = None;
                let spent = qa.ammo0.saturating_sub(gun.ammo.iter().sum());
                let w = lo.as_ref().map_or(String::new(), |l| l.weapon.clone());
                println!("rustline qa: {w} tenuto {secs:.1} s: {} proiettili, {spent} Colpi", gun.shots - qa.shots0);
                advance = true;
            }
        }
        Step::Salvo(ref ats, shot) => {
            // Shift down first, the clicks a few steps later (the weapon drops clicks made without Shift), then up
            if qa.t > 1.0 && qa.t <= 1.9 {
                heavy.auto_shift = true;
            }
            if qa.t > 1.3 && !qa.salvo_laid {
                let pts: Vec<Vec3> = ats.iter().filter_map(|a| resolve(a, &tank)).collect();
                println!("rustline qa: {} bersagli segnati, razzi nel cassone {:?}", pts.len(), heavy.pod);
                heavy.clicks.extend(pts);
                qa.salvo_laid = true;
            } else if qa.salvo_laid && qa.t > 1.9 {
                heavy.auto_shift = false;
            }
            if let Some(name) = shot
                && !qa.flame_shot
                && qa.t >= 2.9
            {
                use bevy::render::view::screenshot::{Screenshot, save_to_disk};
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
                println!("rustline qa: foto {name}");
                qa.flame_shot = true;
            }
            if qa.t >= 6.0 {
                println!("rustline qa: salva partita, razzi nel cassone {:?}", heavy.pod);
                (qa.flame_shot, qa.salvo_laid) = (false, false);
                advance = true;
            }
        }
        Step::Flame(secs, ref at, shot) => {
            if let Some(lo) = lo.as_mut()
                && lo.weapon != "flamer"
            {
                qa.prev_weapon = Some(std::mem::replace(&mut lo.weapon, "flamer".into()));
                if !lo.weapons_owned.iter().any(|w| w == "flamer") {
                    lo.weapons_owned.push("flamer".into());
                }
                println!("rustline qa: lanciafiamme montato");
            }
            heavy.auto_aim = resolve(at, &tank);
            heavy.auto_hold = qa.t > 1.0;
            if let Some(name) = shot
                && !qa.flame_shot
                && qa.t >= 1.0 + secs * 0.6
            {
                use bevy::render::view::screenshot::{Screenshot, save_to_disk};
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(name)));
                let fuel = heavy.fuel.unwrap_or(0.0);
                println!("rustline qa: foto {name} (carburante {fuel:.1} s, vuoto {})", heavy.flame_dry);
                qa.flame_shot = true;
            }
            if qa.t >= secs + 1.0 {
                qa.flame_shot = false;
                heavy.auto_aim = None;
                heavy.auto_hold = false;
                if let (Some(lo), Some(w)) = (lo.as_mut(), qa.prev_weapon.take()) {
                    lo.weapon = w;
                }
                println!("rustline qa: lanciafiamme tenuto {secs:.0} s");
                advance = true;
            }
        }
        Step::Note(n) => {
            println!("rustline qa: --- {n}");
            advance = true;
        }
        Step::Shot(name) => {
            use bevy::render::view::screenshot::{Screenshot, save_to_disk};
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(&name)));
            println!("rustline qa: foto {name}");
            advance = true;
        }
        Step::Key(k) => {
            if first {
                keys.press(k);
            } else {
                keys.release(k);
                advance = true;
            }
        }
        Step::Home => {
            put(&cfg, &map, &mut tank, &mut prev, start.0, 0.0);
            advance = true;
        }
        Step::Drive(f, t) => {
            qa.drive = (f, t);
            qa.march = false;
            if (f, t) == (0.0, 0.0) {
                c.drive.fwd = 0.0;
                c.drive.turn = 0.0;
                c.drive.fast = false;
            }
            advance = true;
        }
        Step::Pace(f, t) => {
            qa.drive = (f, t);
            qa.march = true;
            if (f, t) == (0.0, 0.0) {
                c.drive.fwd = 0.0;
                c.drive.turn = 0.0;
                c.drive.fast = false;
            }
            advance = true;
        }
        Step::View(d) => {
            for mut cam in cams.iter_mut() {
                cam.dist = d.clamp(cfg.camera.dist_min_m, cfg.camera.dist_max_m);
            }
            advance = true;
        }
        Step::FaceBld(i, back) => {
            if let Some((b, kind, _)) = blds.get(i).cloned() {
                put(&cfg, &map, &mut tank, &mut prev, Vec2::new((b[0] + b[2]) * 0.5, b[1] - back), 0.0);
                println!("rustline qa: edificio {i} «{kind}» {:.0}x{:.0} m, il carro a {back:.0} m dalla facciata", b[2] - b[0], b[3] - b[1]);
            }
            advance = true;
        }
        Step::FaceSide(i, side, back) => {
            if let Some((b, _, _)) = blds.get(i).cloned() {
                let (cx, cz) = ((b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5);
                let (p, h, name) = match side {
                    0 => (Vec2::new(cx, b[1] - back), 0.0, "nord"),
                    1 => (Vec2::new(b[2] + back, cz), -std::f32::consts::FRAC_PI_2, "est"),
                    2 => (Vec2::new(cx, b[3] + back), std::f32::consts::PI, "sud"),
                    _ => (Vec2::new(b[0] - back, cz), std::f32::consts::FRAC_PI_2, "ovest"),
                };
                put(&cfg, &map, &mut tank, &mut prev, p, h);
                look(&mut cams, Vec2::new(cx, cz) - tank.pos);
                println!("rustline qa:   il carro sul lato {name}, a {:.0} m dal centro (chiesto {p:.0}, messo {:.0})", tank.pos.distance(Vec2::new(cx, cz)), tank.pos);
            }
            advance = true;
        }
        Step::Band(kinds, ahead, right) => {
            let fwd = Vec2::new(tank.heading.sin(), tank.heading.cos());
            let at = tank.pos + fwd * ahead + Vec2::new(-fwd.y, fwd.x) * -right;
            let tp = tank.pos;
            commands.queue(move |w: &mut World| {
                w.resource_scope(|w, mut inf: Mut<Infantry>| {
                    w.resource_scope(|w, mut b: Mut<Battle>| {
                        let (cfg, map) = (w.resource::<GameConfig>(), w.resource::<VoxelMap>());
                        match inf.spawn_band(map, &cfg.infantry, &cfg.role, &cfg.pathing, at, &cfg.enemy.role, kinds.len(), cfg.enemy.hp, Side::Raider) {
                            Ok(s) => {
                                crate::horde::trades::assign(&cfg.role, &mut inf, s, kinds);
                                b.add_band(&cfg.ai, s, kinds.len(), 3, vec![at, tp]);
                                let t = b.t;
                                if let Some(band) = b.bands.last_mut() {
                                    band.state = crate::systems::ai::BandState::Engaged;
                                    band.contact = Some(crate::systems::ai::Contact { at: tp, err_m: 0.0, t, seen: true, why: crate::systems::ai::Why::Order });
                                }
                                println!("rustline qa: una banda di {} a {ahead:.0} m davanti al carro", kinds.len());
                            }
                            Err(e) => println!("rustline qa: la banda non scende, {e}"),
                        }
                    });
                });
            });
            advance = true;
        }
        Step::Spot(id, dist) => {
            commands.insert_resource(QaSpot(Some((id, dist))));
            println!("rustline qa: la telecamera su {id}");
            advance = true;
        }
        Step::SpotMan(s, j, dist) => {
            if let Some(&sq) = inf.ours().get(s) {
                commands.insert_resource(QaSpotOn(Some(((sq, j), dist))));
                println!("rustline qa: la telecamera sull'uomo {j} della squadra {s}");
            }
            advance = true;
        }
        Step::SpotBand(dist) => {
            if let Some(k) = (0..inf.squads.len()).rev().find(|&k| inf.squads[k].side == Side::Raider) {
                commands.insert_resource(QaSpotOn(Some(((k, 0), dist))));
                println!("rustline qa: la telecamera sulla banda ultima");
            }
            advance = true;
        }
        Step::Place(s, j, ahead, right) => {
            let fwd = Vec2::new(tank.heading.sin(), tank.heading.cos());
            let at = tank.pos + fwd * ahead + Vec2::new(-fwd.y, fwd.x) * -right;
            commands.queue(move |w: &mut World| {
                w.resource_scope(|w, mut inf: Mut<Infantry>| {
                    let map = w.resource::<VoxelMap>();
                    let Some(&sq) = inf.ours().get(s) else { return };
                    let Some(m) = inf.squads[sq].soldiers.get_mut(j) else { return };
                    (m.pos, m.prev, m.y, m.dest, m.fdest) = (at, at, super::infantry::ground_y(map, at), None, None);
                    m.path.clear();
                    println!("rustline qa: l'uomo {j} della squadra {s} a {ahead:.0} m davanti al carro, {right:.0} di lato");
                });
            });
            advance = true;
        }
        Step::SpotOff => {
            commands.insert_resource(QaSpotOn(None));
            commands.insert_resource(QaSpotVeh(None));
            advance = true;
        }
        Step::Ride(s, kind) => {
            commands.queue(move |w: &mut World| {
                let Some(id) = w.get_resource::<super::transport::Transports>().map(|tr| tr.list.iter().find(|t| t.hit.alive() && tr.defs.get(t.kind).is_some_and(|d| d.id == kind)).map(|t| t.d.id)) else { return };
                let mut inf = w.resource_mut::<Infantry>();
                let Some(&sq) = inf.ours().get(s) else { return };
                inf.squads[sq].task = id.map_or(super::orders::Task::Free, |veh| super::orders::Task::Ride { veh, walked_s: 0.0, done: true });
                for (seat, m) in inf.squads[sq].soldiers.iter_mut().enumerate() {
                    m.aboard = id.map_or(super::infantry::Aboard::Foot, |id| super::infantry::Aboard::Seat { veh: id, seat });
                    m.path.clear();
                }
                println!("rustline qa: la squadra {s} sui sedili di «{kind}»: {id:?}");
            });
            advance = true;
        }
        Step::SpotVeh(kind, dist, deg) => {
            commands.insert_resource(QaSpotVeh(Some((kind, dist, deg))));
            advance = true;
        }
        Step::AtDoor(s) | Step::AtHut(s) => {
            let hut = matches!(step, Step::AtHut(_));
            commands.queue(move |w: &mut World| {
                w.resource_scope(|w, mut inf: Mut<Infantry>| {
                    let (map, bl) = (w.resource::<VoxelMap>(), w.resource::<super::garrison::Buildings>());
                    let Some(&sq) = inf.ours().get(s) else { return };
                    let mid = inf.squads[sq].soldiers.first().map_or(Vec2::ZERO, |m| m.pos);
                    let least = bl.list.iter().filter(|b| !b.ruined).map(|b| b.w * b.d).min().unwrap_or(0);
                    if hut {
                        let vm = map.voxel_m;
                        let named: Vec<String> = map.zones.iter().map(|z| format!("{} ({:.0}, {:.0})", z.name, z.lo[0] as f32 * vm, z.lo[2] as f32 * vm)).filter(|n| n.starts_with("posto di blocco") || n.starts_with("torre di guardia")).collect();
                        println!("rustline qa: l'edificio più piccolo: {least} m²; garitte e torri: {named:?}");
                    }
                    let doors = bl.list.iter().filter(|b| !b.ruined && (!hut || b.w * b.d == least)).map(|b| (b.door, b.out));
                    let Some((d, o)) = doors.min_by(|a, b| a.0.distance(mid).total_cmp(&b.0.distance(mid))) else { return };
                    let out = (o - d).normalize_or(Vec2::Y);
                    for (j, m) in inf.squads[sq].soldiers.iter_mut().enumerate() {
                        let at = o + out.perp() * (j as f32 - 1.0) * 1.1;
                        (m.pos, m.prev, m.y, m.dest, m.fdest, m.heading) = (at, at, super::infantry::ground_y(map, at), None, None, out.x.atan2(out.y));
                        m.path.clear();
                    }
                    println!("rustline qa: la squadra {s} alla porta ({:.0}, {:.0})", d.x, d.y);
                    // the tank along the front, so the camera ([`spot_camera`]) looks at the door
                    let p = o + Vec2::new(out.y, -out.x) * 7.0;
                    let mut q = w.query::<(&mut Tank, &mut TankPrev)>();
                    w.resource_scope(|w, map: Mut<VoxelMap>| {
                        let cfg = w.resource::<GameConfig>().clone();
                        if let Ok((mut t, mut prev)) = q.single_mut(w) {
                            put(&cfg, &map, &mut t, &mut prev, p, out.x.atan2(out.y));
                        }
                    });
                });
            });
            advance = true;
        }
        Step::Garrison(s) => {
            commands.queue(move |w: &mut World| {
                w.resource_scope(|w, mut bl: Mut<super::garrison::Buildings>| {
                    w.resource_scope(|w, mut inf: Mut<Infantry>| {
                        let (cfg, map) = (w.resource::<GameConfig>(), w.resource::<VoxelMap>());
                        let Some(&sq) = inf.ours().get(s) else { return };
                        let q = &inf.squads[sq];
                        let mid = q.soldiers.iter().map(|m| m.pos).sum::<Vec2>() / q.soldiers.len().max(1) as f32;
                        let Some(b) = (0..bl.list.len()).filter(|&b| !bl.list[b].ruined).min_by(|&a, &c| bl.list[a].centre().distance(mid).total_cmp(&bl.list[c].centre().distance(mid))) else { return };
                        let line = super::garrison::order_garrison(&mut inf, &mut bl, map, cfg, sq, b);
                        println!("rustline qa: la squadra {s} nell'edificio {b}, {}x{} m: {line:?}", bl.list[b].w, bl.list[b].d);
                    });
                });
            });
            advance = true;
        }
        Step::Posture(s, p) => {
            commands.queue(move |w: &mut World| {
                let mut inf = w.resource_mut::<Infantry>();
                let Some(&sq) = inf.ours().get(s) else { return };
                inf.squads[sq].posture = p;
                println!("rustline qa: la squadra {s} a «{}»", p.names().0);
            });
            advance = true;
        }
        Step::GoMan(s, j, ahead, right) => {
            let fwd = Vec2::new(tank.heading.sin(), tank.heading.cos());
            let at = tank.pos + fwd * ahead + Vec2::new(-fwd.y, fwd.x) * -right;
            commands.queue(move |w: &mut World| {
                let pc = w.resource::<GameConfig>().pathing.clone();
                let mut inf = w.resource_mut::<Infantry>();
                let Some(&sq) = inf.ours().get(s) else { return };
                inf.squads[sq].pace = super::infantry::Pace::Run;
                let Infantry { squads, nav, .. } = &mut *inf;
                if let Some(m) = squads[sq].soldiers.get_mut(j) {
                    m.go_to(nav, &pc, at);
                }
                println!("rustline qa: l'uomo {j} della squadra {s} corre a {ahead:.0} m davanti al carro, {right:.0} di lato");
            });
            advance = true;
        }
        Step::YieldBand(up) => {
            commands.queue(move |w: &mut World| {
                let mut inf = w.resource_mut::<Infantry>();
                if let Some(q) = inf.squads.iter_mut().rev().find(|q| q.side == Side::Raider) {
                    for m in q.soldiers.iter_mut().filter(|m| m.alive()) {
                        (m.yielded, m.dest) = (up, None);
                        m.path.clear();
                    }
                }
            });
            println!("rustline qa: la banda ultima {}", if up { "alza le mani" } else { "torna a combattere" });
            advance = true;
        }
        Step::Reveal(s, j) => {
            commands.queue(move |w: &mut World| {
                let Some(&sq) = w.resource::<Infantry>().ours().get(s) else { return };
                let mut b = w.resource_mut::<Battle>();
                let t = b.t;
                b.fired.insert((sq, j), t);
                println!("rustline qa: l'uomo {j} della squadra {s} scoperto, come appena dopo un colpo");
            });
            advance = true;
        }
        Step::YieldMan(s, j) => {
            commands.queue(move |w: &mut World| {
                let mut inf = w.resource_mut::<Infantry>();
                let Some(&sq) = inf.ours().get(s) else { return };
                if let Some(m) = inf.squads[sq].soldiers.get_mut(j) {
                    (m.yielded, m.dest) = (true, None);
                    m.path.clear();
                }
                println!("rustline qa: l'uomo {j} della squadra {s} alza le mani");
            });
            advance = true;
        }
        Step::Lodge => {
            commands.queue(move |w: &mut World| {
                w.resource_scope(|w, mut bl: Mut<super::garrison::Buildings>| {
                    w.resource_scope(|w, mut inf: Mut<Infantry>| {
                        let (cfg, map, battle) = (w.resource::<GameConfig>(), w.resource::<VoxelMap>(), w.resource::<Battle>());
                        let Some(k) = (0..inf.squads.len()).rev().find(|&k| inf.squads[k].side == Side::Raider) else { return };
                        let mid = inf.squads[k].soldiers.iter().map(|m| m.pos).sum::<Vec2>() / inf.squads[k].soldiers.len().max(1) as f32;
                        let Some(b) = (0..bl.list.len()).filter(|&b| !bl.list[b].ruined).min_by(|&a, &c| bl.list[a].centre().distance(mid).total_cmp(&bl.list[c].centre().distance(mid))) else { return };
                        let men: Vec<usize> = (0..inf.squads[k].soldiers.len()).filter(|&i| inf.squads[k].soldiers[i].alive()).collect();
                        for i in men {
                            super::garrison::enter(&mut inf, &mut bl, map, cfg, battle, b, (k, i));
                        }
                        let ups: Vec<String> = inf.squads[k].soldiers.iter().map(|m| format!("{:.1}", m.y - bl.list[b].g)).collect();
                        println!("rustline qa: la banda ultima nell'edificio {b}, a {} m sul suo piano terra", ups.join(", "));
                    });
                });
            });
            advance = true;
        }
        Step::Trade(s, m, id) => {
            commands.queue(move |w: &mut World| {
                if !w.contains_resource::<Infantry>() {
                    return;
                }
                w.resource_scope(|w, mut inf: Mut<Infantry>| {
                    let (cfg, map) = (w.resource::<GameConfig>(), w.resource::<VoxelMap>());
                    let ours = inf.ours();
                    let Some(&sq) = ours.get(s) else { return };
                    let want = cfg.role.iter().position(|r| r.id == id);
                    for _ in 0..12 {
                        if inf.squads[sq].soldiers.get(m).is_none_or(|x| Some(x.role) == want) {
                            break;
                        }
                        let _ = super::sandbox::edit_squads(&mut inf, cfg, map, super::sandbox::SquadEdit::Trade(sq, m), Vec2::ZERO, 0.0);
                    }
                    println!("rustline qa: squadra {s} uomo {m}: {}", inf.squads[sq].soldiers.get(m).map_or("?", |x| cfg.role[x.role].id.as_str()));
                });
            });
            advance = true;
        }
        Step::AimCase(case) => {
            use crate::presentation::reticle::ScriptCursor;
            use std::f32::consts::PI;
            const SETTLE_S: f32 = 2.5;
            const BURST_S: f32 = 2.0;
            const COOL_S: f32 = 8.0;
            let name = case.name();
            let ic = cfg.infantry.clone();
            if first {
                let old = std::mem::take(&mut qa.case_men);
                match aim_spot(&cfg, &map, &inf, start.0, &case) {
                    None => {
                        println!("rustline qa: puntamento, {name}: nessun posto adatto");
                        let _ = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("puntamento.csv")).and_then(|mut f| {
                            use std::io::Write;
                            writeln!(f, "{name};;;;;nessun posto")
                        });
                        advance = true;
                    }
                    Some((p0, a, men)) => {
                        put(&cfg, &map, &mut tank, &mut prev, p0, if case.drive { a + PI / 2.0 } else { a });
                        qa.case_line = (p0, a);
                        qa.case_men = men.clone();
                        qa.case_ids.clear();
                        qa.case_phase = 0;
                        qa.case_t0 = qa.t;
                        qa.case_first = None;
                        qa.case_shot0 = None;
                        qa.case_dh = map.height_at(men[0].x, men[0].y) - map.height_at(p0.x, p0.y);
                        (qa.cur_shots, qa.cur_hits, qa.cur_n, qa.cur_t) = (0, 0, 0, 0.2);
                        qa.cur_seen.clear();
                        qa.mouse = None;
                        let n = men.len();
                        commands.queue(move |w: &mut World| {
                            w.resource_scope(|w, mut inf: Mut<Infantry>| {
                                // the last case's men go, out of this one's way
                                for o in &old {
                                    for m in inf.squads.iter_mut().filter(|q| q.side == Side::Raider).flat_map(|q| q.soldiers.iter_mut()).filter(|m| m.alive() && m.pos.distance(*o) < 6.0) {
                                        m.hp = 0.0;
                                    }
                                }
                                w.resource_scope(|w, mut b: Mut<Battle>| {
                                    let (cfg, map) = (w.resource::<GameConfig>(), w.resource::<VoxelMap>());
                                    match inf.spawn_band(map, &cfg.infantry, &cfg.role, &cfg.pathing, men[0], &cfg.enemy.role, n, 1.0e5, Side::Raider) {
                                        Ok(s) => {
                                            let kinds = vec!["r_rifle"; n];
                                            crate::horde::trades::assign(&cfg.role, &mut inf, s, &kinds);
                                            b.add_band(&cfg.ai, s, n, 1, vec![men[0]]);
                                            for (i, p) in men.iter().enumerate() {
                                                if let Some(m) = inf.squads[s].soldiers.get_mut(i) {
                                                    (m.pos, m.prev, m.y) = (*p, *p, super::infantry::ground_y(map, *p));
                                                    m.path.clear();
                                                }
                                            }
                                        }
                                        Err(e) => println!("rustline qa: i predoni non scendono, {e}"),
                                    }
                                });
                            });
                        });
                    }
                }
            } else {
                let (p0, a) = qa.case_line;
                let (f, r) = (Vec2::new(a.sin(), a.cos()), Vec2::new(a.cos(), -a.sin()));
                if qa.case_ids.len() != qa.case_men.len() {
                    qa.case_ids = qa
                        .case_men
                        .iter()
                        .filter_map(|p| {
                            inf.squads
                                .iter()
                                .enumerate()
                                .filter(|(_, q)| q.side == Side::Raider)
                                .flat_map(|(s, q)| q.soldiers.iter().enumerate().map(move |(i, m)| (s, i, m)))
                                .filter(|(_, _, m)| m.alive() && m.pos.distance(*p) < 0.5)
                                .map(|(s, i, _)| (s, i))
                                .next()
                        })
                        .collect();
                }
                // the men held as the case wants them: standing, crouched, or the runner across the line
                let t_run = qa.t;
                let run_v = cfg.infantry.speed;
                let spot = qa.case_men.first().copied().unwrap_or(p0 + f * case.d);
                let ids = qa.case_ids.clone();
                commands.queue(move |w: &mut World| {
                    w.resource_scope(|w, mut inf: Mut<Infantry>| {
                        let map = w.resource::<VoxelMap>();
                        for &(s, i) in &ids {
                            let Some(m) = inf.squads.get_mut(s).and_then(|q| q.soldiers.get_mut(i)) else { continue };
                            m.crouch = case.who == Who::Crouch;
                            if case.who == Who::Run {
                                let off = 4.0 * (t_run * run_v / 4.0).sin();
                                let p = spot + r * off;
                                m.prev = m.pos;
                                m.pos = p;
                                m.y = super::infantry::ground_y(map, p);
                                let v = r * (t_run * run_v / 4.0).cos();
                                m.heading = v.x.atan2(v.y);
                            }
                        }
                    });
                });
                let men: Vec<&super::infantry::Soldier> = qa.case_ids.iter().filter_map(|&(s, i)| inf.squads.get(s).and_then(|q| q.soldiers.get(i))).collect();
                let centre = if men.is_empty() { p0 + f * case.d } else { men.iter().map(|m| m.pos).sum::<Vec2>() / men.len() as f32 };
                // the camera as a player holds it: near, 70 degrees off the line of fire, on the tank and the men
                for mut cam in cams.iter_mut() {
                    cam.focus = tank.pos.lerp(centre, 0.6);
                    cam.focus_y = tank.vy;
                    cam.dist = (case.d * 1.1).clamp(cfg.camera.dist_min_m, cfg.camera.dist_max_m);
                    cam.yaw = a + PI + 70f32.to_radians();
                    cam.yaw_target = cam.yaw;
                }
                let el = qa.t - qa.case_t0;
                match qa.case_phase {
                    // the turret settles 45 degrees off them, the cursor there
                    0 => {
                        let off = a - 45f32.to_radians();
                        let q = tank.pos + Vec2::new(off.sin(), off.cos()) * case.d;
                        commands.insert_resource(ScriptCursor(Some(Vec3::new(q.x, map.height_at(q.x, q.y), q.y))));
                        if el >= SETTLE_S + 6.0 && men.len() != qa.case_men.len() {
                            // the men never stood where the case put them: said, and the next case
                            println!("rustline qa: puntamento, {name}: i predoni non sono al loro posto ({} di {})", men.len(), qa.case_men.len());
                            let _ = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("puntamento.csv")).and_then(|mut f| {
                                use std::io::Write;
                                writeln!(f, "{name};;;;;predoni fuori posto")
                            });
                            advance = true;
                        } else if el >= SETTLE_S && men.len() == qa.case_men.len() {
                            qa.case_phase = 1;
                            qa.case_t0 = qa.t;
                            qa.cur_seen = battle.tracers.iter().filter(|t| t.by == crate::systems::combat::COAX_BY).map(|t| (t.from, t.to)).collect();
                        }
                    }
                    // the coax held, the cursor on the man as drawn (60% of his figure), or swept across the four
                    1 => {
                        c.coax = true;
                        if case.drive {
                            c.drive.fwd = 0.6;
                            c.drive.turn = 0.0;
                            c.drive.fast = false;
                        }
                        let on = if case.who == Who::Group && men.len() == 4 {
                            let u = (el / BURST_S).clamp(0.0, 1.0);
                            let p = men[0].pos.lerp(men[3].pos, u);
                            Vec3::new(p.x, map.height_at(p.x, p.y) + ic.body_h_m * 0.6, p.y)
                        } else {
                            men.first().map_or(Vec3::new(centre.x, map.height_at(centre.x, centre.y), centre.y), |m| {
                                let d = crate::systems::gunnery::DrawnMan::of(&ic, m);
                                d.feet + Vec3::Y * d.h * 0.6
                            })
                        };
                        commands.insert_resource(ScriptCursor(Some(on)));
                        let body = |m: &super::infantry::Soldier, p: Vec3| {
                            let (h, r) = ic.figure(m);
                            p.xz().distance(m.pos) <= r + 0.05 && p.y >= m.y - 0.05 && p.y <= m.y + h + 0.05
                        };
                        // a tracer lives tracer_s (longer than a frame), and a slow frame may run two fixed steps that
                        // age it: one not there the frame before is new, whatever its age
                        let fresh: Vec<(Vec3, Vec3)> = battle.tracers.iter().filter(|t| t.side == Side::Player && t.by == crate::systems::combat::COAX_BY).map(|t| (t.from, t.to)).collect();
                        let seen = std::mem::replace(&mut qa.cur_seen, fresh.clone());
                        for (_, to) in fresh.iter().filter(|t| !seen.contains(t)) {
                            qa.cur_shots += 1;
                            qa.case_shot0.get_or_insert(el);
                            if men.iter().any(|m| body(m, *to)) {
                                qa.cur_hits += 1;
                                qa.case_first.get_or_insert(el);
                            }
                        }
                        if (case.frames || std::env::var_os("RUSTLINE_QA_FRAMES").is_some()) && el >= qa.cur_t && qa.cur_n < 8 {
                            use bevy::render::view::screenshot::{Screenshot, save_to_disk};
                            qa.cur_n += 1;
                            qa.cur_t += 0.2;
                            let file = format!("{name}-{:02}.png", qa.cur_n);
                            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(&file)));
                        }
                        if el >= BURST_S {
                            qa.case_phase = 2;
                            qa.case_t0 = qa.t;
                        }
                    }
                    // the coax cools (it locks hot), then the line of the table
                    _ => {
                        commands.insert_resource(ScriptCursor(None));
                        if (battle.coax_heat < 0.05 && !battle.coax_jam) || el >= COOL_S {
                            let first = qa.case_first.map_or("-".to_string(), |t| format!("{t:.2}"));
                            let shot0 = qa.case_shot0.map_or("-".to_string(), |t| format!("{t:.2}"));
                            let pct = 100.0 * qa.cur_hits as f32 / qa.cur_shots.max(1) as f32;
                            println!(
                                "rustline qa: puntamento, {name}: {} colpi, {} a segno ({pct:.0}%), primo colpo dopo {shot0} s, primo a segno dopo {first} s, dislivello {:+.1} m",
                                qa.cur_shots, qa.cur_hits, qa.case_dh
                            );
                            let _ = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("puntamento.csv")).and_then(|mut fl| {
                                use std::io::Write;
                                writeln!(fl, "{name};{};{};{pct:.0};{shot0};{first};{:+.1}", qa.cur_shots, qa.cur_hits, qa.case_dh)
                            });
                            advance = true;
                        }
                    }
                }
            }
        }
        Step::Xp(s, i, n) => {
            commands.queue(move |w: &mut World| {
                let jobs = w.get_resource::<super::jobs::Jobs>().cloned();
                let cfg = w.resource::<GameConfig>().clone();
                let Some(jobs) = jobs else { return };
                let mut floats = super::jobs::JobFloats::default();
                let mut inf = w.resource_mut::<Infantry>();
                super::jobs::give(&jobs, &cfg, &mut inf, None, &mut floats, (s, i), n);
                if let Some(m) = inf.squads.get(s).and_then(|q| q.soldiers.get(i)) {
                    let kind = cfg.role.get(m.role).map_or("", |r| r.id.as_str());
                    let opts = jobs.rules.offer(kind, &m.job, m.face);
                    println!("rustline qa: soldato {s}.{i} ({kind}): livello {}, {} XP, scelte {opts:?}", m.job.rank, m.job.xp);
                }
            });
            advance = true;
        }
        Step::StormMenu(s) => {
            commands.queue(move |w: &mut World| {
                use crate::presentation::{
                    ordermenu::OrderMenu,
                    paint::{Paint, ScriptPointer},
                    squad_view::{Fill, Under, locked_orders, menu_rows_locked, renumber},
                };
                let cfg = w.resource::<GameConfig>().clone();
                let (Some(jobs), Some(bl)) = (w.get_resource::<super::jobs::Jobs>().cloned(), w.get_resource::<super::garrison::Buildings>()) else { return };
                let inf = w.resource::<Infantry>();
                let Some(q) = inf.squads.get(s) else { return };
                let mid = q.soldiers.iter().map(|m| m.pos).sum::<Vec2>() / q.soldiers.len().max(1) as f32;
                let Some((b, bd)) = bl.list.iter().enumerate().filter(|(_, x)| !x.ruined).min_by(|a, b| a.1.centre().distance(mid).total_cmp(&b.1.centre().distance(mid))) else { return };
                let gc = &cfg.infantry.garrison;
                let flashes = if super::garrison::can_flash(inf, s) { super::garrison::flashes_left(bl, gc, s) } else { 0 };
                let nades = if super::garrison::grenadiers(inf, s).is_empty() { 0 } else { super::garrison::nades_left(bl, gc, s) };
                let what = Under::Building { b, occ: bd.occ.len(), cap: bd.cap, foes: 1, flashes, nades };
                let roles = crate::presentation::squad_view::squad_roles(&cfg, inf, s).into_iter().map(str::to_owned).collect();
                let fill = Fill { flash_s: gc.flash_time_s, flashes: gc.flashes, area_r: cfg.ai.doctrine.area_r_m, roles };
                let locked = locked_orders(&cfg.infantry.orders, &cfg, &jobs.rules, inf, &[s]);
                let rows = renumber(menu_rows_locked(&cfg.infantry.orders, inf, what, bd.centre(), None, &[s], |_| String::new(), fill, &locked));
                println!("rustline qa: menu della squadra {s} sull'edificio {b}: {:?}, chiusi {locked:?}", rows.iter().map(|r| r.label.as_str()).collect::<Vec<_>>());
                let at = w.resource::<Paint>().w * 0.5;
                w.insert_resource(ScriptPointer { at: Some(Vec2::new(at - 140.0, 220.0)), click: false });
                let mut menu = w.resource_mut::<OrderMenu>();
                (menu.open, menu.want, menu.want_items) = (None, Some(s), Some(rows));
            });
            advance = true;
        }
        Step::GroundMenu(s) => {
            commands.queue(move |w: &mut World| {
                use crate::presentation::{
                    ordermenu::OrderMenu,
                    paint::{Paint, ScriptPointer},
                    squad_view::{Fill, Under, locked_orders, menu_rows_locked, renumber},
                };
                let cfg = w.resource::<GameConfig>().clone();
                let Some(jobs) = w.get_resource::<super::jobs::Jobs>().cloned() else { return };
                let inf = w.resource::<Infantry>();
                let Some(q) = inf.squads.get(s) else { return };
                let at = q.soldiers.iter().map(|m| m.pos).sum::<Vec2>() / q.soldiers.len().max(1) as f32 + Vec2::new(0.0, 6.0);
                let gc = &cfg.infantry.garrison;
                let roles = crate::presentation::squad_view::squad_roles(&cfg, inf, s).into_iter().map(str::to_owned).collect();
                let fill = Fill { flash_s: gc.flash_time_s, flashes: gc.flashes, area_r: cfg.ai.doctrine.area_r_m, roles };
                let locked = locked_orders(&cfg.infantry.orders, &cfg, &jobs.rules, inf, &[s]);
                let rows = renumber(menu_rows_locked(&cfg.infantry.orders, inf, Under::Ground, at, None, &[s], |_| String::new(), fill, &locked));
                println!("rustline qa: menu della squadra {s} sul terreno: {:?}, chiusi {locked:?}", rows.iter().map(|r| r.label.as_str()).collect::<Vec<_>>());
                let x = w.resource::<Paint>().w * 0.5;
                w.insert_resource(ScriptPointer { at: Some(Vec2::new(x - 140.0, 220.0)), click: false });
                let mut menu = w.resource_mut::<OrderMenu>();
                (menu.open, menu.want, menu.want_items) = (None, Some(s), Some(rows));
            });
            advance = true;
        }
        Step::Give(s, id) => {
            commands.queue(move |w: &mut World| {
                let inf = w.resource::<Infantry>();
                let Some(q) = inf.squads.get(s) else { return };
                let at = q.soldiers.iter().map(|m| m.pos).sum::<Vec2>() / q.soldiers.len().max(1) as f32;
                let cmd = crate::presentation::squad_view::command(id, inf, crate::presentation::squad_view::Under::Ground, at, None, &[s]);
                let state: Vec<(f32, f32)> = q.soldiers.iter().map(|m| (m.stims, m.morale)).collect();
                println!("rustline qa: ordine {id} alla squadra {s}: {cmd:?}; stimolanti e morale prima {state:?}");
                if let Some(cmd) = cmd {
                    w.resource_mut::<super::orders::SquadTasks>().0.push(super::orders::TaskRequest { squad: s, cmd });
                }
            });
            advance = true;
        }
        Step::StormHeld(s) => {
            commands.queue(move |w: &mut World| {
                w.resource_scope(|w, mut bl: Mut<super::garrison::Buildings>| {
                    w.resource_scope(|w, mut inf: Mut<Infantry>| {
                        let (cfg, map, battle) = (w.resource::<GameConfig>(), w.resource::<VoxelMap>(), w.resource::<Battle>());
                        let Some(q) = inf.squads.get(s) else { return };
                        let mid = q.soldiers.iter().map(|m| m.pos).sum::<Vec2>() / q.soldiers.len().max(1) as f32;
                        let Some(b) = (0..bl.list.len()).filter(|&b| !bl.list[b].ruined && bl.list[b].centre().distance(mid) > 8.0).min_by(|&a, &c| bl.list[a].centre().distance(mid).total_cmp(&bl.list[c].centre().distance(mid))) else { return };
                        let at = bl.list[b].centre();
                        let foe = (0..inf.squads.len()).filter(|&k| inf.squads[k].side == Side::Raider).flat_map(|k| (0..inf.squads[k].soldiers.len()).map(move |i| (k, i))).filter(|&(k, i)| inf.squads[k].soldiers[i].alive()).min_by(|a, c| inf.squads[a.0].soldiers[a.1].pos.distance(at).total_cmp(&inf.squads[c.0].soldiers[c.1].pos.distance(at)));
                        let Some(foe) = foe else { return println!("rustline qa: nessun predone da mettere nell'edificio") };
                        super::garrison::enter(&mut inf, &mut bl, map, cfg, battle, b, foe);
                        let nades = super::garrison::grenadiers(&inf, s).len();
                        println!("rustline qa: edificio {b} a {at} tenuto dal predone {foe:?} ({} dentro); la squadra {s} lo assalta, {nades} lanciatori di granate", bl.list[b].occ.len());
                        w.resource_mut::<super::orders::SquadTasks>().0.push(super::orders::TaskRequest { squad: s, cmd: super::orders::Command::Storm(b) });
                    });
                });
            });
            advance = true;
        }
        Step::Radio => {
            commands.queue(|w: &mut World| {
                let Some(b) = w.get_resource::<Battle>() else { return };
                for r in &b.radio {
                    println!("rustline qa: radio {:.1} s, {}: {}", r.t, r.who, r.text);
                }
                println!("rustline qa: predoni uccisi {}", b.kills);
            });
            advance = true;
        }
        Step::Man(s, j, id, dx, dz) => {
            commands.queue(move |w: &mut World| {
                let inf = w.resource::<Infantry>();
                let Some(&sq) = inf.ours().get(s) else { return };
                let Some(m) = inf.squads[sq].soldiers.get(j) else { return };
                let at = m.pos + Vec2::new(dx, dz);
                let toward = Vec2::new(dx, dz).normalize_or(Vec2::Y);
                let veh = w.get_resource::<Battle>().and_then(|b| b.hulls.iter().min_by(|a, c| a.at.xz().distance(m.pos).total_cmp(&c.at.xz().distance(m.pos))).map(|h| h.id));
                use super::orders::Command;
                let cmd = match id {
                    "recon" => Some(Command::Recon { at }),
                    "charge" => Some(Command::Charge { at }),
                    "mines" => Some(Command::Mines { at }),
                    "heal" => Some(Command::Heal { at }),
                    "stims" => Some(Command::Stims),
                    "supp_area" => Some(Command::SuppArea { at: m.pos + toward * 3.0, tip: at, face: toward.x.atan2(toward.y) }),
                    "rpg" => veh.map(Command::Rpg),
                    "anti_mat" => veh.map(Command::AntiMat),
                    _ => None,
                };
                let mates: Vec<Vec2> = inf.squads[sq].soldiers.iter().map(|x| x.pos).collect();
                println!("rustline qa: potere {id} premuto sulla carta dell'uomo {j} della squadra {s}: {cmd:?}; la squadra è a {mates:?}");
                if let Some(cmd) = cmd {
                    w.resource_mut::<super::orders::ManTasks>().0.push(super::orders::ManTask { squad: sq, man: j, cmd });
                }
            });
            advance = true;
        }
        Step::Fall(s, j) => {
            commands.queue(move |w: &mut World| {
                let mut inf = w.resource_mut::<Infantry>();
                let Some(&sq) = inf.ours().get(s) else { return };
                if let Some(m) = inf.squads[sq].soldiers.get_mut(j) {
                    m.hp = 0.0;
                    m.path.clear();
                }
                println!("rustline qa: cade l'uomo {j} della squadra {s}");
            });
            advance = true;
        }
        Step::FallAll(s) => {
            commands.queue(move |w: &mut World| {
                let mut inf = w.resource_mut::<Infantry>();
                let Some(&sq) = inf.ours().get(s) else { return };
                for m in inf.squads[sq].soldiers.iter_mut() {
                    m.hp = 0.0;
                    m.path.clear();
                }
                println!("rustline qa: cade tutta la squadra {s}");
            });
            advance = true;
        }
        Step::Join(from, to) => {
            commands.queue(move |w: &mut World| {
                let cfg = w.resource::<GameConfig>().clone();
                let mut inf = w.resource_mut::<Infantry>();
                let ours = inf.ours();
                let (Some(&f), Some(&t)) = (ours.get(from), ours.get(to)) else { return };
                let Some(j) = inf.squads[f].soldiers.iter().position(|m| m.alive()) else { return };
                let lim = super::solo::Regroup { max_squads: 4, max_size: 4 };
                let r = super::solo::move_men(&mut inf, None, &cfg, &[(f, j)], Some(t), &lim, |_| None);
                let alive = inf.squads[t].soldiers.iter().filter(|m| m.alive()).count();
                println!("rustline qa: un uomo della squadra {from} nella squadra {to}: {r:?}, vivi {alive}, nella lista {}", inf.squads[t].soldiers.len());
            });
            advance = true;
        }
        Step::OverCard(s, j) => {
            commands.queue(move |w: &mut World| {
                use crate::presentation::paint::{Paint, ScriptPointer, Zone};
                let inf = w.resource::<Infantry>();
                let Some(&sq) = inf.ours().get(s) else { return };
                let n = inf.number(sq).saturating_sub(1);
                let cv = &crate::presentation::v01::layout().slots.cards;
                let Some((_, cx)) = cv.slot(n, j) else { return };
                let at = w.resource::<Paint>().zone_off(Zone::Squads) + Vec2::new(cx + cv.card_w / 2.0, cv.y + cv.h / 2.0);
                println!("rustline qa: il puntatore sulla carta {s}.{j} a {at}");
                w.insert_resource(ScriptPointer { at: Some(at), click: false });
            });
            advance = true;
        }
        Step::CardClick(s, j) => {
            commands.queue(move |w: &mut World| {
                use crate::presentation::paint::{Paint, ScriptPointer, Zone};
                let n = w.resource::<Infantry>().number(s).saturating_sub(1);
                let cv = &crate::presentation::v01::layout().slots.cards;
                let Some((_, cx)) = cv.slot(n, j) else { return };
                let at = w.resource::<Paint>().zone_off(Zone::Squads) + Vec2::new(cx + cv.card_w / 2.0, cv.y + cv.h / 2.0);
                println!("rustline qa: clic sulla carta {s}.{j} a {at}");
                w.insert_resource(ScriptPointer { at: Some(at), click: true });
            });
            advance = true;
        }
        Step::JobRow(s, j, i) => {
            commands.queue(move |w: &mut World| {
                use crate::presentation::paint::{Paint, ScriptPointer, Zone};
                let n = w.resource::<Infantry>().number(s).saturating_sub(1);
                let cv = &crate::presentation::v01::layout().slots.cards;
                let Some((_, cx)) = cv.slot(n, j) else { return };
                let rows = {
                    let (Some(jobs), Some(m)) = (w.get_resource::<super::jobs::Jobs>(), w.resource::<Infantry>().squads.get(s).and_then(|q| q.soldiers.get(j))) else { return };
                    let kind = w.resource::<GameConfig>().role.get(m.role).map_or(String::new(), |r| r.id.clone());
                    jobs.rules.offer(&kind, &m.job, m.face).len() + usize::from(jobs.rules.may_stay(&kind, &m.job))
                };
                let i = i.min(rows.saturating_sub(1));
                // the panel as hud.rs draws it: 330 wide, a 40 px row each under a 26 px title, over the man's card
                let p = w.resource::<Paint>();
                let (pw, rh) = (330.0, 40.0);
                let ph = 30.0 + rows as f32 * rh;
                let (px, py) = (cx.min(p.w - pw - 8.0).max(8.0), (cv.y - ph - 8.0).max(8.0));
                let at = p.zone_off(Zone::Squads) + Vec2::new(px + pw / 2.0, py + 26.0 + i as f32 * rh + (rh - 4.0) / 2.0);
                println!("rustline qa: clic sulla riga {i} della scelta di {s}.{j} a {at}");
                w.insert_resource(ScriptPointer { at: Some(at), click: true });
            });
            advance = true;
        }
        Step::Doom(fell) => {
            commands.queue(move |w: &mut World| {
                let mut inf = w.resource_mut::<Infantry>();
                if let Some(q) = inf.squads.iter_mut().rev().find(|q| q.side == Side::Raider) {
                    for m in q.soldiers.iter_mut().filter(|m| m.alive()) {
                        (m.hp, m.fell) = (0.0, fell);
                        m.path.clear();
                    }
                }
            });
            println!("rustline qa: la banda ultima cade: {fell:?}");
            advance = true;
        }
        Step::FaceRaider(dm) => {
            match nearest_raider(&inf, tank.pos) {
                Some((p, _)) => {
                    let d = (tank.pos - p).normalize_or(Vec2::NEG_Y);
                    put(&cfg, &map, &mut tank, &mut prev, p + d * dm, (-d.x).atan2(-d.y));
                    look(&mut cams, -d);
                    println!("rustline qa: davanti al predone più vicino, a {dm:.0} m");
                }
                None => println!("rustline qa: nessun predone vivo"),
            }
            advance = true;
        }
        Step::GasOn(on) => {
            heavy.gas_on = on;
            println!("rustline qa: cannone a gas carico di {}", if on { "gas" } else { "fumo" });
            advance = true;
        }
        Step::Hp(k) => {
            match veh(&fleet, k) {
                Some((_, _, hp)) => println!("rustline qa: mezzo {k}: {hp:.0} pv"),
                None => println!("rustline qa: mezzo {k}: distrutto"),
            }
            advance = true;
        }
        Step::FaceVeh(_) | Step::NearVeh(..) => {
            let (k, back) = match step { Step::NearVeh(k, b) => (k, b), Step::FaceVeh(k) => (k, 25.0), _ => unreachable!() };
            match veh(&fleet, k) {
                Some((p, _, hp)) => {
                    let d = (start.0 - p).normalize_or(Vec2::NEG_Y);
                    put(&cfg, &map, &mut tank, &mut prev, p + d * back, (-d.x).atan2(-d.y));
                    look(&mut cams, -d);
                    println!("rustline qa: mezzo {k}: {hp:.0} pv");
                }
                None => println!("rustline qa: mezzo {k}: non c'è (già distrutto o mai nato)"),
            }
            advance = true;
        }
        Step::NearOurs(k, back) => {
            let ride = tr.as_deref().and_then(|tr| tr.list.iter().find(|t| t.hit.alive() && tr.defs.get(t.kind).is_some_and(|d| d.id == k)).map(|t| t.d.pos));
            match ride.or_else(|| veh(&fleet, k).map(|v| v.0)) {
                Some(p) => {
                    let d = (start.0 - p).normalize_or(Vec2::NEG_Y);
                    put(&cfg, &map, &mut tank, &mut prev, p + d * back, (-d.x).atan2(-d.y));
                    look(&mut cams, -d);
                    println!("rustline qa: il nostro {k}");
                }
                None => println!("rustline qa: il nostro {k}: non c'è"),
            }
            advance = true;
        }
        Step::Coax(what, at, secs) => {
            if first {
                qa.mouse = resolve(&at, &tank);
                qa.tracers.clear();
                if qa.mouse.is_none() {
                    println!("rustline qa: coassiale, {what}: bersaglio non trovato");
                    advance = true;
                }
            } else {
                c.coax = true;
                // the camera close on the tank and the mouse, as a player looks at them
                if let Some(m) = qa.mouse {
                    for mut cam in cams.iter_mut() {
                        cam.focus = tank.pos.lerp(m.xz(), 0.4);
                        cam.focus_y = tank.vy;
                        cam.dist = 22.0_f32.clamp(cfg.camera.dist_min_m, cfg.camera.dist_max_m);
                    }
                }
                // a tracer is new while younger than this frame (the fixed steps age it); counted once the turret is
                // on the mouse (while it swings the coax fires along its line, wherever that is)
                let new: Vec<_> = battle.tracers.iter().filter(|t| t.side == Side::Player && t.by == crate::systems::combat::COAX_BY && t.age < dt * 0.999).collect();
                if let Some(t) = new.first().filter(|_| qa.coax_from.is_none()) {
                    qa.coax_from = Some(t.from);
                }
                if tank.aligned {
                    qa.tracers.extend(new.iter().map(|t| t.to));
                }
                // a photo while it fires
                if qa.t >= secs * 0.8 && !qa.coax_shot {
                    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
                    qa.coax_shot = true;
                    qa.coax_n += 1;
                    let name = format!("qa-coax-{}-fuoco.png", qa.coax_n);
                    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(&name)));
                    println!("rustline qa: foto {name}");
                }
                if qa.t >= secs {
                    if let Some(f) = qa.coax_from.take() {
                        let mouth = crate::systems::gunnery::coax_muzzle(&cfg.gun, &tank);
                        println!(
                            "rustline qa: coassiale: bocca a {:.2} m dal centro dello scafo, {:.2} m su; perno della torretta {:?}, bocca sulla torretta {:?}; primo tracciante da {:.2} m dalla bocca",
                            (f.xz() - tank.pos).length(),
                            f.y - tank.vy,
                            tank.turret_at,
                            tank.coax_at,
                            f.distance(mouth)
                        );
                    }
                    let m = qa.mouse.unwrap_or_default();
                    let from = Vec3::new(tank.pos.x, tank.y + cfg.combat.tank_mid_m, tank.pos.y);
                    let dm = (m.xz() - from.xz()).length();
                    let n = qa.tracers.len().max(1) as f32;
                    let dist: Vec<f32> = qa.tracers.iter().map(|t| t.xz().distance(m.xz())).collect();
                    let mean = dist.iter().sum::<f32>() / n;
                    let max = dist.iter().copied().fold(0.0, f32::max);
                    let past = qa.tracers.iter().filter(|t| (t.xz() - from.xz()).length() > dm + 1.0).count();
                    let short = qa.tracers.iter().filter(|t| (t.xz() - from.xz()).length() < dm - 1.0).count();
                    let up = qa.tracers.iter().filter(|t| t.y > map.height_at(t.x, t.z) + 0.6).count();
                    println!(
                        "rustline qa: coassiale, {what}: cursore a {dm:.1} m; {} traccianti, distanza dal cursore media {mean:.1} m, max {max:.1} m; {past} oltre il cursore, {short} prima, {up} finiti in aria (oltre 0,6 m dal suolo)",
                        qa.tracers.len()
                    );
                    qa.mouse = None;
                    qa.coax_shot = false;
                    advance = true;
                }
            }
        }
        Step::CoaxKill(n) => {
            if first {
                match nearest_man(&inf, tank.pos) {
                    Some((s, m, _, _)) => {
                        qa.target = Some((s, m));
                        qa.tracers.clear();
                        qa.men0 = raiders_alive(&inf);
                    }
                    None => {
                        println!("rustline qa: coassiale: nessun predone vivo");
                        advance = true;
                    }
                }
            } else if let Some((s, i)) = qa.target {
                let man = &inf.squads[s].soldiers[i];
                // the mouse on the ground at his feet, as a player points him (the gunner aims his chest, B3)
                let chest = Vec3::new(man.pos.x, man.y, man.pos.y);
                qa.mouse = Some(chest);
                c.mouse = Some(chest);
                c.coax = true;
                let new = battle.tracers.iter().filter(|t| t.side == Side::Player && t.by == crate::systems::combat::COAX_BY && t.age < dt * 0.999).map(|t| t.to);
                qa.tracers.extend(new);
                if !man.alive() || qa.t > 5.0 {
                    let d = man.pos.distance(tank.pos);
                    let n_t = qa.tracers.len();
                    let near = qa.tracers.iter().filter(|t| t.xz().distance(man.pos) < 1.5).count();
                    let others = (qa.men0 - raiders_alive(&inf)).saturating_sub(usize::from(!man.alive()));
                    let role = cfg.role.get(man.role).map_or("?", |r| r.id.as_str());
                    println!(
                        "rustline qa: coassiale su {role} a {d:.0} m: {} in {:.1} s, {n_t} traccianti ({near} finiti entro 1,5 m da lui), altri predoni caduti {others}",
                        if man.alive() { format!("ANCORA VIVO ({:.0}/{:.0} pv)", man.hp, man.max_hp) } else { "morto".into() },
                        qa.t
                    );
                    qa.mouse = None;
                    qa.target = None;
                    if n > 1 {
                        let i = qa.i;
                        qa.steps.insert(i + 1, Step::CoaxKill(n - 1));
                    }
                    advance = true;
                }
            }
        }
        Step::KillVeh(k, colpo, done, max) => {
            match veh(&fleet, k) {
                Some(_) if done < max => {
                    let i = qa.i;
                    qa.steps.insert(i + 1, Step::Fire("per distruggere", colpo, At::Veh(k)));
                    qa.steps.insert(i + 2, Step::KillVeh(k, colpo, done + 1, max));
                }
                Some((_, _, hp)) => println!("rustline qa: MEZZO {k}: ancora vivo dopo {done} colpi {colpo} ({hp:.0} pv)"),
                None => {
                    let wreck = fleet.vehs.iter().filter(|v| !v.hit.alive() && kind_of(&fleet, v.kind) == k).last();
                    let w = wreck.map_or("nessun relitto".to_string(), |v| {
                        format!("relitto a ({:.1}, {:.1}), {:.2} m sopra il suolo", v.d.pos.x, v.d.pos.y, v.y - map.height_at(v.d.pos.x, v.d.pos.y))
                    });
                    println!("rustline qa: mezzo {k}: distrutto con {done} colpi {colpo}; {w}");
                }
            }
            advance = true;
        }
        Step::Watch(secs) => {
            if first {
                qa.watch = true;
                qa.log_t = 5.0;
            }
            if qa.t >= secs {
                qa.watch = false;
                advance = true;
            }
        }
        Step::Fight(secs) => {
            if first {
                qa.watch = true;
                qa.log_t = 5.0;
                qa.shots0 = gun.shots;
            }
            let tp = tank.pos;
            let vt = fleet
                .vehs
                .iter()
                .filter(|v| v.hit.alive() && v.d.pos.distance(tp) < 130.0)
                .min_by(|a, b| a.d.pos.distance(tp).total_cmp(&b.d.pos.distance(tp)))
                .map(|v| Vec3::new(v.d.pos.x, v.y + v.hit.top * 0.5, v.d.pos.y));
            let rt = nearest_man(&inf, tp).filter(|m| m.2.distance(tp) < 110.0).map(|(_, _, p, y)| Vec3::new(p.x, y + 1.0, p.y));
            let close = rt.is_some_and(|r| r.xz().distance(tp) < 45.0);
            let pick = match (vt, rt) {
                (_, Some(r)) if close => Some((r, "frag")),
                (Some(v), _) => Some((v, "ap")),
                (None, Some(r)) => Some((r, "frag")),
                _ => None,
            };
            if let Some((aim, colpo)) = pick {
                qa.mouse = Some(aim);
                c.mouse = Some(aim);
                if let Some(i) = cfg.shell.iter().position(|s| s.id == colpo)
                    && gun.loaded != i
                {
                    gun.loaded = i;
                }
                c.trigger = tank.aligned;
                c.coax = close;
            }
            if gun.shots > qa.shots0 {
                qa.fight_shots += gun.shots - qa.shots0;
                qa.shots0 = gun.shots;
            }
            if qa.t >= secs {
                qa.watch = false;
                qa.mouse = None;
                advance = true;
            }
        }
        Step::Demolish(i, colpo, done, max) => {
            if let Some((b, kind, levels)) = blds.get(i).cloned() {
                let base = match qa.bases.get(&i) {
                    Some(&(b0, _, _)) => b0,
                    None => {
                        let b0 = base_of(&map, b);
                        let (n05, n3, _, _) = standing(&map, b, b0);
                        qa.bases.insert(i, (b0, n3, n05));
                        println!(
                            "rustline qa: --- demolizione edificio {i} «{kind}», {levels} piani, {:.0}x{:.0} m",
                            b[2] - b[0],
                            b[3] - b[1]
                        );
                        b0
                    }
                };
                let n30 = qa.bases[&i].1.max(1);
                let (n05, n3, top, mid) = standing(&map, b, base);
                // a one-storey building (the shack) is down when what stood half a metre up is mostly gone
                let low_down = levels <= 1 && n05 * 4 < qa.bases[&i].2;
                println!(
                    "rustline qa:   edificio {i} dopo {done} colpi: {n3} voxel sopra 3 m ({:.0}% di prima), {n05} sopra 0,5 m, cima a {top:.1} m, crolli finora {}",
                    n3 as f32 * 100.0 / n30 as f32,
                    falls()
                );
                if let Some(d) = destr.as_ref() {
                    println!("rustline qa:     elementi: {}", elems(d, b, map.voxel_m));
                }
                // down: under a tenth of what stood above 3 m (a heap's top may still stand over it)
                let down = if levels <= 1 { low_down } else { top < 3.5 || n3 * 10 < n30 };
                if down || done >= max {
                    println!(
                        "rustline qa: EDIFICIO {i} «{kind}»: {} dopo {done} colpi {colpo} (resta {:.0}% sopra 3 m, cima a {top:.1} m)",
                        if down { "demolito" } else { "NON demolito" },
                        n3 as f32 * 100.0 / n30 as f32
                    );
                    let j = qa.i;
                    for (k, st) in [Step::Wait(3.0), Step::Look(i, 60.0), Step::Wait(0.6), Step::Shot(format!("demo-{i}-fine.png")), Step::Wait(0.3), Step::Resume]
                        .into_iter()
                        .enumerate()
                    {
                        qa.steps.insert(j + 1 + k, st);
                    }
                } else {
                    let mut add = Vec::new();
                    let c = Vec2::new((b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5);
                    // a frame (its pillars bear): the automatic player goes round it a side every twelve rounds;
                    // masonry a side every six, its first six at a corner (A.5's targets): in a city a side may stand
                    // behind another house
                    let frame = destr.as_ref().is_some_and(|d| {
                        let vm = map.voxel_m;
                        let cc = [(c.x / vm) as i32, (c.y / vm) as i32];
                        d.col.zones.list.iter().any(|s| {
                            s.zone.plan.as_ref().is_some_and(|pl| pl.frame)
                                && (s.zone.lo[0]..s.zone.hi[0]).contains(&cc[0])
                                && (s.zone.lo[2]..s.zone.hi[2]).contains(&cc[1])
                        })
                    });
                    if done % 6 == 0 {
                        add.push(Step::FaceSide(i, if frame { ((done / 12) % 4) as u8 } else { ((done / 6) % 4) as u8 }, 14.0));
                        add.push(Step::Wait(1.0));
                        add.push(Step::Look(i, 60.0));
                        add.push(Step::Wait(0.6));
                        add.push(Step::Shot(format!("demo-{i}-{done:02}.png")));
                        add.push(Step::Wait(0.3));
                        add.push(Step::Resume);
                    }
                    // as a player brings a building down (A6): at the ground floor of the side the tank faces, along it
                    // left, middle, right; the middle of what stands once the ground floor is gone
                    let near = tank.pos.clamp(Vec2::new(b[0], b[1]), Vec2::new(b[2], b[3]));
                    let d = (tank.pos - c).normalize_or_zero();
                    let x_side = d.x.abs() >= d.y.abs();
                    let half = if x_side { b[3] - b[1] } else { b[2] - b[0] } * 0.5;
                    // masonry: its first six at a corner (a metre and a half in), then left, middle, right
                    let k = if done < 6 { -(half - 1.5).max(0.0) / 2.5 } else { (done % 3) as f32 - 1.0 };
                    let along = Vec2::new(-d.y, d.x) * k * 2.5;
                    let p = (near - d * 0.6 + along).clamp(Vec2::new(b[0], b[1]), Vec2::new(b[2], b[3]));
                    // a frame: at its pillars along the side it faces, three rounds each (the target: 2-3 cut one)
                    let p = if frame {
                        let (lo, hi) = if x_side { (b[1], b[3]) } else { (b[0], b[2]) };
                        let mut lines: Vec<f32> = (0..).map(|k| lo + 0.5 + 4.0 * k as f32).take_while(|v| *v < hi - 0.5).collect();
                        lines.push(hi - 0.5);
                        let at = lines[(done as usize / 3) % lines.len()];
                        let edge = near - d * 0.5;
                        if x_side { Vec2::new(edge.x, at) } else { Vec2::new(at, edge.y) }
                    } else {
                        p
                    };
                    let ground_floor = Vec3::new(p.x, base + 1.5, p.y);
                    // a one-storey building: every other round at the middle of what still stands (the front is soon
                    // open, and the rounds fly through it)
                    let at = if n05 > 0 && (n3 * 100 < n30 * 15 || (levels <= 1 && done % 2 == 1)) { mid } else { ground_floor };
                    add.push(Step::Fire("demolizione", colpo, At::Pt(at)));
                    add.push(Step::Demolish(i, colpo, done + 1, max));
                    let j = qa.i;
                    for (k, s) in add.into_iter().enumerate() {
                        qa.steps.insert(j + 1 + k, s);
                    }
                }
            }
            advance = true;
        }
        Step::Look(i, dist) => {
            if let Some((b, _, _)) = blds.get(i).cloned() {
                let c = Vec2::new((b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5);
                vt.pause();
                look(&mut cams, c - tank.pos);
                for mut cam in cams.iter_mut() {
                    cam.focus = c;
                    cam.focus_y = map.height_at(c.x, c.y).min(base_of(&map, b) + 4.0);
                    cam.dist = dist.clamp(cfg.camera.dist_min_m, cfg.camera.dist_max_m);
                }
            }
            advance = true;
        }
        Step::Resume => {
            vt.unpause();
            advance = true;
        }
        Step::Scan => {
            let mut dead = 0;
            let mut off = Vec::new();
            for q in inf.squads.iter().filter(|q| q.side == Side::Raider) {
                for m in q.soldiers.iter().filter(|m| !m.alive()) {
                    dead += 1;
                    let g = map.height_at(m.pos.x, m.pos.y);
                    if (m.y - g).abs() > 0.4 {
                        off.push(format!("({:.0}, {:.0}) {:+.1} m", m.pos.x, m.pos.y, m.y - g));
                    }
                }
            }
            let wrecks: Vec<String> = fleet
                .vehs
                .iter()
                .filter(|v| !v.hit.alive())
                .map(|v| format!("{} {:+.2} m", kind_of(&fleet, v.kind), v.y - map.height_at(v.d.pos.x, v.d.pos.y)))
                .collect();
            println!(
                "rustline qa: rassegna: {dead} predoni morti, {} non sul suolo ({}); relitti {} ({})",
                off.len(),
                off.join(", "),
                wrecks.len(),
                wrecks.join(", ")
            );
            advance = true;
        }
        Step::Fire(what, colpo, at) => {
            if first {
                qa.mouse = resolve(&at, &tank);
                qa.fired = false;
                qa.shots0 = gun.shots;
                if let Some(i) = cfg.shell.iter().position(|s| s.id == colpo) {
                    gun.loaded = i;
                }
                if qa.mouse.is_none() {
                    println!("rustline qa: {what} {colpo}: bersaglio non trovato");
                    advance = true;
                }
            } else if !qa.fired {
                // the trigger held from the turret on the aim till the round leaves; the reload emptied only before
                // it, so one round goes
                if gun.shots == qa.shots0 {
                    gun.reload = 0.0;
                    if tank.aligned && qa.t > 0.3 {
                        c.trigger = true;
                    }
                }
                if gun.shots > qa.shots0 {
                    qa.fired = true;
                    qa.aim = qa.mouse.unwrap_or_default();
                    let hp = if let At::Veh(k) = at { veh(&fleet, k).map(|v| (k, v.2)) } else { None };
                    let report = Step::Report(what, colpo, stats.voxels_gone, falls(), raiders_alive(&inf), hp);
                    let i = qa.i;
                    qa.steps.insert(i + 1, Step::Wait(2.0));
                    qa.steps.insert(i + 2, report);
                } else if qa.t > 8.0 {
                    println!("rustline qa: {what} {colpo}: la torretta non si è allineata in 8 s");
                    advance = true;
                }
            } else if let Some(b) = bursts.first() {
                let d = (tank.pos - qa.aim.xz()).length();
                let off = b.xz().distance(qa.aim.xz());
                let long = (b.xz() - tank.pos).length() - d;
                println!(
                    "rustline qa: {what} {colpo}: mira a {d:.1} m, scoppio a {off:.2} m dal punto mirato ({long:+.2} m in lunghezza, {:+.2} m in quota)",
                    b.y - qa.aim.y
                );
                qa.mouse = None;
                advance = true;
            } else if qa.t > 14.0 {
                println!("rustline qa: {what} {colpo}: nessuno scoppio entro 6 s dallo sparo");
                qa.mouse = None;
                advance = true;
            }
        }
        Step::Report(what, colpo, vox, fl, men, hp) => {
            let vox = stats.voxels_gone.saturating_sub(vox);
            let fl = falls().saturating_sub(fl);
            let men = men.saturating_sub(raiders_alive(&inf));
            let veh_txt = hp.map_or(String::new(), |(k, h)| format!(", {k}: {h:.0} → {:.0} pv", veh(&fleet, k).map_or(0.0, |v| v.2)));
            println!("rustline qa:   effetto {what} {colpo}: {vox} voxel tolti, {fl} crolli, {men} predoni giù{veh_txt}");
            advance = true;
        }
    }
    if advance {
        qa.i += 1;
        qa.t = 0.0;
    }
}
