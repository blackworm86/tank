//! The Rats' modular tank's weapons (design/ratti-nuove-unita.md §1.3): up to three main weapons, the one in use and
//! two in reserve on the rack behind the turret ([`Loadout::extra`]). Its Sistema d'arma robotizzato (`system.robot_arm`)
//! passes to the next one in battle too: its key starts the swap, the arm takes `swap_s` to change them, the main
//! weapon is silent meanwhile, and the key is back `cooldown_s` after. Each weapon keeps its own rounds and state while
//! in reserve ([`Stash`]); one never used comes with its racks full. [`Arsenal::swap_state`] tells the drawing which
//! weapon goes where and how far the arm is.

use std::collections::HashMap;

use bevy::prelude::*;

use super::{
    PlaySet, PlayerControls,
    active::Actives,
    combat::Battle,
    gunnery::Gun,
    hull::HullPick,
    loadout::{self, Catalog, Loadout},
    mission::{Mission, Outcome},
    tank::Tank,
};
use crate::{config::GameConfig, content::data::Content};

/// The Sistema d'arma robotizzato's system id.
pub const ARM_ID: &str = "robot_arm";

/// The swap of a hull with reserves and the robot arm (`system.robot_arm`).
#[derive(Clone, Debug, PartialEq)]
pub struct SwapRules {
    /// Seconds the arm takes to change the weapons.
    pub swap_s: f32,
    /// Seconds from a swap to the next.
    pub cd: f32,
}

impl SwapRules {
    /// The swap of hull `hull`: `None` unless it carries reserves (`extra_max`, not arms) and the robot arm may be
    /// mounted on it.
    pub fn from_content(c: &Content, hull: &str) -> Option<Self> {
        let h = c.entry("hull", hull)?;
        let arms = h.fields.get("arms").and_then(|v| v.as_bool()).unwrap_or(false);
        if arms || h.num("extra_max").unwrap_or(0.0) < 1.0 {
            return None;
        }
        let s = c.entry("system", ARM_ID)?;
        let on = s.fields.get("hulls").and_then(|v| v.as_array()).is_none_or(|a| a.iter().any(|v| v.as_str() == Some(hull)));
        on.then(|| Self { swap_s: s.num("swap_s").map_or(3.0, |v| v as f32).max(0.05), cd: s.num("cooldown_s").map_or(10.0, |v| v as f32) })
    }
}

/// What the drawing reads of a swap: the weapon taken off, the one put on, how far the arm is (0-1).
#[derive(Clone, Debug, PartialEq)]
pub struct SwapState {
    /// See the type.
    pub from: String,
    /// See the type.
    pub to: String,
    /// See the type.
    pub frac: f32,
}

/// A swap under way.
#[derive(Clone, Debug, PartialEq)]
pub struct Swap {
    /// The weapon taken off and the one put on.
    pub from: String,
    /// See `from`.
    pub to: String,
    /// Seconds gone and the seconds it takes.
    pub t: f32,
    /// See `t`.
    pub dur: f32,
}

impl Swap {
    /// The swap from the weapon in use to the next (the first in reserve); `None` with nothing in reserve.
    pub fn start(lo: &Loadout, r: &SwapRules) -> Option<Self> {
        let to = lo.extra.first()?.clone();
        Some(Self { from: lo.weapon.clone(), to, t: 0.0, dur: r.swap_s })
    }

    /// One step of `dt` s; true when the weapons are changed.
    pub fn tick(&mut self, dt: f32) -> bool {
        self.t = (self.t + dt).min(self.dur);
        self.t >= self.dur - 1e-6
    }

    /// Its state for the drawing.
    pub fn state(&self) -> SwapState {
        SwapState { from: self.from.clone(), to: self.to.clone(), frac: (self.t / self.dur.max(1e-6)).clamp(0.0, 1.0) }
    }
}

/// `to` (in reserve) goes in use; the one in use goes last in reserve: the key goes round the weapons.
pub fn rotate(lo: &mut Loadout, to: &str) {
    if lo.weapon == to {
        return;
    }
    let Some(i) = lo.extra.iter().position(|w| w == to) else { return };
    lo.extra.remove(i);
    let old = std::mem::replace(&mut lo.weapon, to.to_string());
    lo.extra.push(old);
}

/// The weapons in reserve's own guns: their rounds, reload, heat as they were taken off.
#[derive(Clone, Debug, Default)]
pub struct Stash(HashMap<String, Gun>);

impl Stash {
    /// Weapon `weapon` taken off with its gun's state `gun`.
    pub fn put(&mut self, weapon: &str, gun: Gun) {
        self.0.insert(weapon.to_string(), gun);
    }

    /// Weapon `weapon`'s gun as it was taken off; `None` for one never used.
    pub fn take(&mut self, weapon: &str) -> Option<Gun> {
        self.0.remove(weapon)
    }

    /// Weapon `weapon`'s gun in reserve, left where it is: what the tank's bar shows of it (its heat, its reload).
    pub fn peek(&self, weapon: &str) -> Option<&Gun> {
        self.0.get(weapon)
    }
}

/// The swaps in play: the rules of the hull, the swap under way, the guns in reserve.
#[derive(Resource, Clone, Debug, Default)]
pub struct Arsenal {
    /// The rules of the hull in play; `None`: it has no robot arm.
    pub rules: Option<SwapRules>,
    /// The hull they are of.
    pub hull: String,
    /// The swap under way.
    pub swap: Option<Swap>,
    /// The weapons in reserve's guns.
    pub stash: Stash,
    /// The key pressed, waiting for the next step.
    pub press: bool,
    /// The weapon just put on, whose gun comes back once the loadout is written into the numbers.
    pub pending: Option<String>,
    /// The weapons in reserve's own heavy state, by weapon (arm_heavy.rs `keep`): a rail gun's charge, a salvo's pod
    /// and marks, a flamethrower's fuel, as they were taken off.
    pub heavy: HashMap<String, super::heavy::Heavy>,
}

impl Arsenal {
    /// The swap's state for the drawing (the arm); `None` with no swap.
    pub fn swap_state(&self) -> Option<SwapState> {
        self.swap.as_ref().map(Swap::state)
    }
}

/// The modular tank's robot arm in play.
pub struct ArsenalPlugin;

impl Plugin for ArsenalPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Arsenal>()
            .add_systems(
                RunFixedMainLoop,
                (arsenal_demo, arsenal_input)
                    .chain()
                    .after(crate::presentation::tank_view::read_controls)
                    .after(crate::presentation::tank_view::script_controls)
                    .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
            )
            .add_systems(FixedUpdate, arsenal_step.after(PlaySet::Tank).before(PlaySet::Shells).run_if(crate::core::battle_runs));
    }
}

/// The modular tank's film (`RUSTLINE_ARSENAL_DEMO=1`, with `--shot` on it): at half a second the 105 and the 60 mm
/// put in reserve (as two picks in the workshop would), then the robot arm's key pressed at 2 s, at 5 s (not back
/// yet), at 13 s and at 24 s: round the three weapons and back to the first.
fn arsenal_demo(time: Res<Time>, cat: Option<Res<Catalog>>, lo: Option<ResMut<Loadout>>, mut ars: ResMut<Arsenal>, mut done: Local<u8>) {
    if ars.rules.is_none() || std::env::var_os("RUSTLINE_ARSENAL_DEMO").is_none() {
        return;
    }
    let t = time.elapsed_secs();
    if *done == 0
        && t > 0.5
        && let (Some(cat), Some(mut lo)) = (cat, lo)
    {
        *done = 1;
        for w in ["c105", "hv"] {
            if !lo.weapons_owned.iter().any(|o| o == w) {
                lo.weapons_owned.push(w.to_string());
            }
        }
        let w = lo.weapon.clone();
        lo.equip_with_extra(&cat, "hv");
        lo.equip_with_extra(&cat, "c105");
        lo.equip_with_extra(&cat, &w);
        println!("rustline armi montate: {} in tiro, riserve {:?}", lo.weapon, lo.extra);
    }
    for (k, at) in [(1u8, 2.0f32), (2, 5.0), (3, 13.0), (4, 24.0)] {
        if *done == k && t > at {
            *done = k + 1;
            ars.press = true;
        }
    }
}

/// Before the fixed steps: the robot arm's key taken from the systems' queue; while the arm works the main weapon
/// does not fire.
pub(crate) fn arsenal_input(mut c: ResMut<PlayerControls>, mut ars: ResMut<Arsenal>, actives: Option<ResMut<Actives>>) {
    if ars.rules.is_none() {
        return;
    }
    if let Some(mut a) = actives
        && a.press.iter().any(|id| id == ARM_ID)
    {
        a.press.retain(|id| id != ARM_ID);
        ars.press = true;
    }
    if ars.swap.is_some() || ars.pending.is_some() {
        c.trigger = false;
    }
}

/// Each fixed step after the tank's: the rules of the hull picked; the key: a swap to the next weapon if it is back
/// and there is one; the swap under way, and at its end the weapons changed (the one taken off keeps its gun); then,
/// once the numbers are the new weapon's, its own gun back.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn arsenal_step(
    cfg: Res<GameConfig>,
    time: Res<Time>,
    (content, pick, mission): (Option<Res<Content>>, Option<Res<HullPick>>, Option<Res<Mission>>),
    (cat, lo, link): (Option<Res<Catalog>>, Option<ResMut<Loadout>>, Option<Res<crate::presentation::interface::LoadoutLink>>),
    mut ars: ResMut<Arsenal>,
    (mut battle, mut actives, mut heavy): (Option<ResMut<Battle>>, Option<ResMut<Actives>>, Option<ResMut<super::heavy::Heavy>>),
    mut guns: Query<&mut Gun, With<Tank>>,
    fresh: Query<(), Added<Tank>>,
) {
    let hull = pick.as_deref().map_or(super::hull::CONFIG_HULL, |p| p.0.as_str());
    if ars.hull != hull {
        let rules = content.as_deref().and_then(|c| SwapRules::from_content(c, hull));
        *ars = Arsenal { rules, hull: hull.to_string(), ..default() };
    }
    let Some(r) = ars.rules.clone() else { return };
    let (Some(cat), Some(mut lo), Ok(mut gun)) = (cat, lo, guns.single_mut()) else { return };
    if !fresh.is_empty() {
        // a new sector: every weapon with its racks full, the arm at rest
        (ars.swap, ars.pending, ars.stash, ars.press) = (None, None, Stash::default(), false);
        ars.heavy.clear();
    }
    let name = cat.system(ARM_ID).map_or_else(|| "Sistema d'arma robotizzato".to_string(), |s| s.name.clone());
    let wname = |w: &str| cat.weapon(w).map_or_else(|| w.to_string(), |d| d.name.clone());
    let playing = mission.as_deref().is_none_or(|m| m.outcome == Outcome::Playing) && battle.as_deref().is_none_or(|b| b.tank_hp > 0.0);
    if std::mem::take(&mut ars.press) && playing && lo.systems.iter().any(|s| s == ARM_ID) {
        let wait = actives.as_deref().map_or(0.0, |a| a.wait(ARM_ID));
        if wait > 0.0 {
            println!("rustline braccio robotizzato: pronto tra {wait:.1} s");
        }
        let line = if ars.swap.is_some() || ars.pending.is_some() {
            None
        } else if wait > 0.0 {
            Some(format!("{name}: pronto tra {} s.", wait.ceil()))
        } else {
            match Swap::start(&lo, &r) {
                Some(s) => {
                    let line = format!("{name}: dal {} al {}.", wname(&s.from), wname(&s.to));
                    println!("rustline cambio arma: {} -> {}", s.from, s.to);
                    gun.burst_left = 0;
                    ars.swap = Some(s);
                    if let Some(a) = actives.as_deref_mut() {
                        a.used(ARM_ID, r.cd);
                    }
                    Some(line)
                }
                None => Some(format!("{name}: nessun'arma di riserva (si montano nel menu K).")),
            }
        };
        if let (Some(l), Some(b)) = (line, battle.as_deref_mut()) {
            b.say("Equipaggio", &l);
        }
    }
    if let Some(mut s) = ars.swap.take() {
        if s.tick(time.delta_secs()) {
            println!("rustline in riserva: {}, colpi {}, ricarica {:.2} s", s.from, gun.ammo.iter().sum::<u32>(), gun.reload);
            ars.stash.put(&s.from, gun.clone());
            // a heavy weapon's own state goes with it, the one coming back finds its own (an unused one: fresh)
            if let Some(h) = heavy.as_deref_mut() {
                let k = super::arm_heavy::keep(h);
                ars.heavy.insert(s.from.clone(), k);
                if let Some(k) = ars.heavy.remove(&s.to) {
                    super::arm_heavy::put_back(h, k);
                }
            }
            rotate(&mut lo, &s.to);
            ars.pending = Some(s.to);
        } else {
            ars.swap = Some(s);
        }
    }
    // the numbers are the new weapon's once apply_loadout has written them: then its gun as it was left
    if let Some(to) = ars.pending.clone()
        && link.as_deref().and_then(|l| l.applied.as_ref()).is_none_or(|(_, l)| l.weapon == to)
    {
        let g = ars.stash.take(&to).unwrap_or_else(|| {
            let mut g = Gun::new(&cfg.gun, &cfg.shell, 11);
            let ids: Vec<&str> = cfg.shell.iter().map(|d| d.id.as_str()).collect();
            let only: Vec<&str> = cfg.shell.iter().filter(|d| d.only).map(|d| d.id.as_str()).collect();
            let allowed = cat.weapon(&to).map(|w| w.rounds.clone()).unwrap_or_default();
            loadout::fit_rounds(&mut g.ammo, &mut g.loaded, &ids, &only, &allowed);
            g
        });
        *gun = g;
        ars.pending = None;
        println!("rustline in tiro: {to}, ricarica {:.2} s, danno {:.0}, colpi {}", cfg.gun.reload_s, cfg.gun.damage, gun.ammo.iter().sum::<u32>());
        if let Some(b) = battle.as_deref_mut() {
            b.say("Equipaggio", &format!("{} in tiro.", wname(&to)));
        }
    }
}
