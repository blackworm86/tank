//! The command tank's loadout (porting phase 5, "officina e moduli"): the nine standard systems bought level by level,
//! the main weapon, the advanced systems in the hull's slots, the rounds and the repairs, and the tank's numbers that
//! follow from them.
//!
//! The JS at commit 35266ce: js/modules.js (`STD_SYSTEMS`, `stdCost`, `raiseStd`, `upgradeStd`, `stdMods`, `armorTake`),
//! js/loadout.js (`weaponStats`, `equipWeapon`, `buyAmmo`, `mountSystem`, `unmountSystem`, `buySystem`, `applyMods`,
//! `tankModDmg`), js/systems/vehicle.js (`tankStats`) and js/systems/barracks.js (`repair`). The numbers come from
//! `data/` (ADR-0002): `rules/upgrades.toml`, `weapon.<id>`, `system.<id>`, `hull.<id>`, `round.<id>.cost`,
//! `rules/economy.toml repair_cost`.
//!
//! The port's tank is the light hull with the 75 mm (production/porting-plan.md, P2): its numbers in
//! `config/game.toml` are the factory vehicle ([`Base`]); the levels, the weapon and the systems act on top of them as
//! `tankStats` does on the JS's tank. Every operation returns the workshop's line (`state.shopMsg`), Ok when it did
//! something and Err when it said why not.
//!
//! The scrap belongs to the campaign: [`Scrap`] is `campaign::economy::Scrap`, re-exported here for the workshop.

use bevy::prelude::*;

use crate::content::data::Content;

/// The standard systems, in the JS's order (js/modules.js `STD_SYSTEMS`).
pub const STD_IDS: [&str; 9] = ["turret", "stab", "gun", "coax", "armor", "engine", "tracks", "bay", "radio"];

/// The run's scrap (rottami): the campaign's resource; the campaign fills it, the workshop spends it.
pub use crate::campaign::economy::Scrap;

/// A main weapon's numbers (`weapon.<id>` with `mount = "tank"`).
#[derive(Clone, Debug, PartialEq)]
pub struct WeaponDef {
    /// Its id (`c75`).
    pub id: String,
    /// Its name from the locale.
    pub name: String,
    /// Its description from the locale.
    pub desc: String,
    /// `shell` (counted rounds) or a heavy kind (`rail`, `laser`, `howitzer`, `salvo`: crate::systems::heavy).
    pub kind: String,
    /// Scrap to buy it once.
    pub cost: i32,
    /// Damage, reload, range, blast, penetration, rounds carried, spread factor, weight and spread on the move.
    pub damage: f32,
    /// See `damage`.
    pub reload_s: f32,
    /// See `damage`.
    pub range_m: f32,
    /// See `damage`.
    pub min_m: f32,
    /// See `damage`.
    pub blast_m: f32,
    /// Its calibre, mm: its shell's weight and so its Colpi's charges (production/piano-armi.md C2); 0 for a weapon
    /// that fires no Colpi.
    pub calibre_mm: f32,
    /// See `damage`.
    pub pen_mm: f32,
    /// See `damage`.
    pub ammo: u32,
    /// See `damage`.
    pub spread_k: f32,
    /// See `damage`.
    pub weight_k: f32,
    /// See `damage`.
    pub move_k: f32,
    /// The barrel's length, metres: the muzzle is this far past the gun's mount (js `tankMuzzle(tk, 1.2 + S.barrel)`).
    pub barrel_m: f32,
    /// The round's speed and its fall as factors of the factory shell's (js vehicle.js `speedK`, `gK`: the grenade
    /// launcher lobs its round).
    pub speed_k: f32,
    /// See `speed_k`.
    pub g_k: f32,
    /// B6: rounds a pull fires and the seconds between them, the reload after a round on target (0: the usual), the
    /// damage its AP keeps through a man (0: none).
    pub burst: u32,
    /// See `burst`.
    pub burst_gap_s: f32,
    /// See `burst`.
    pub hit_reload_s: f32,
    /// The director's trial (2026-12-20): with no round limit its reload times this (1: as it is), the heavy weapons
    /// slower; `free_reload_k_lv` sets it level by level.
    pub free_reload_k: f32,
    /// See `burst`.
    pub overpen_k: f32,
    /// B2: how far its round flies before it falls unseen, metres (0: the flight's time plus the usual margin).
    pub range_max_m: f32,
    /// Metres of range more each level of the Arma principale (0: the same at every level; the flamethrower, the
    /// director 2026-12-18).
    pub range_lvl_m: f32,
    /// Its numbers that change with the level of the Arma principale: each `<field>_lv = [l0, l1, l2, l3]` of its
    /// entry, by field (production/piano-armi.md D-I: the sheet's level 2 and 3 are the Arma principale's).
    pub lv: Vec<(String, [f32; 4])>,
    /// Its own ways of firing (spin, heat, drum, open aim, twin barrels, tracer: production/piano-armi.md E).
    pub own: crate::systems::gunnery::GunOwn,
    /// The Colpi it loads (`rounds`, round ids); empty: every round not kept for a weapon (production/piano-armi.md F).
    pub rounds: Vec<String>,
}

impl WeaponDef {
    /// Its `field` at level `lvl` of the Arma principale (the top one past 3), if it has a `<field>_lv`.
    pub fn at(&self, field: &str, lvl: u32) -> Option<f32> {
        self.lv.iter().find(|(f, _)| f == field).map(|(_, v)| v[(lvl as usize).min(3)])
    }

    /// Its `field` at level `lvl`, else `or`.
    pub fn at_or(&self, field: &str, lvl: u32, or: f32) -> f32 {
        self.at(field, lvl).unwrap_or(or)
    }

    /// The port fires the counted-round guns (js/loadout.js `countedGun`) and the heavy weapons ported so far
    /// ([`crate::systems::heavy::PORTED`], the flamethrower among them).
    pub fn ported(&self) -> bool {
        self.kind == "shell" || crate::systems::heavy::PORTED.contains(&self.kind.as_str())
    }

    /// A heavy weapon (js/systems/heavyweapons.js `HEAVY_KINDS`): fired by crate::systems::heavy, not the gun.
    pub fn heavy(&self) -> bool {
        crate::systems::heavy::HEAVY_KINDS.contains(&self.kind.as_str())
    }
}

/// An advanced system (`system.<id>` with `kind = "advanced"`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SystemDef {
    /// Its id (`skirts`).
    pub id: String,
    /// Its name, short name and description from the locale.
    pub name: String,
    /// See `name`.
    pub short: String,
    /// See `name`.
    pub desc: String,
    /// Fired with a key (1-6) and recharging, or working while mounted.
    pub active: bool,
    /// Scrap at a garage.
    pub cost: i32,
    /// An active one: seconds it waits after use; points it is aimed at with Shift (0: fired at once).
    pub cd: f32,
    /// See `cd`.
    pub aim_n: usize,
    /// Its one point is picked with the left button once armed, no Shift held (`aim.click`).
    pub aim_click: bool,
}

/// A standard system's texts (`system.<id>` with `kind = "standard"`).
#[derive(Clone, Debug, PartialEq)]
pub struct StdDef {
    /// Its id, name, short name, description and HUD icon.
    pub id: String,
    /// See `id`.
    pub name: String,
    /// See `id`.
    pub short: String,
    /// See `id`.
    pub desc: String,
    /// See `id`.
    pub icon: String,
}

/// The rules and entries the loadout reads, gathered from [`Content`] once.
#[derive(Resource, Clone, Debug, PartialEq, Default)]
pub struct Catalog {
    /// `std_max_level`, `std_cost` (level n costs n times it).
    pub max_level: u32,
    /// See `max_level`.
    pub std_cost: f32,
    /// `std_<id>_k` in [`STD_IDS`] order.
    pub k: [f32; 9],
    /// `std_armor_hp`: integrity a level of armour adds.
    pub armor_hp: f32,
    /// `std_coax_rate_k`: the coax's rounds a second a level adds, a share of its level-0 rate (the director,
    /// 2026-12-23: «cadenza che aumenta col miglioramento della coassiale»).
    pub coax_rate_k: f32,
    /// `mod_rack_ammo`, `mod_thermal`, `mod_skirts`: the passive systems.
    pub rack_ammo: f32,
    /// See `rack_ammo`.
    pub thermal: f32,
    /// See `rack_ammo`.
    pub skirts: f32,
    /// `tank_sight`: how far the crew spots enemies.
    pub sight: f32,
    /// `repair_cost`: scrap per integrity point.
    pub repair_cost: f32,
    /// The hull's slots and weight factor (`hull.light`), and its seats (`hull_light_seats`).
    pub slots: u32,
    /// See `slots`.
    pub hull_weight_k: f32,
    /// See `slots`.
    pub hull_seats: u32,
    /// The advanced systems the hull mounts free at a run's start (`hull.<id>.start`).
    pub hull_start: Vec<String>,
    /// The standard systems the hull cannot raise (`hull.<id>.locked`: the mech's bay, it carries no one).
    pub hull_locked: Vec<String>,
    /// The main weapons the hull carries besides the one in use (`hull.<id>.extra_max`: the mech's right arm 1, the
    /// modular tank's reserves 2), and those it starts with there (`extra`).
    pub extra_max: usize,
    /// See `extra_max`.
    pub hull_extra: Vec<String>,
    /// The seconds a weapon that fires as long as it is held goes on from cold or full, by its kind: the laser till it
    /// overheats (`tank_weapons.laser_heat`), the flamethrower till its fuel ends (`tank_weapons.flamer_fuel`).
    pub run_s: Vec<(String, f32)>,
    /// Its other weapons are arms (`hull.<id>.arms`, the mech): the right one takes no heavy weapon, which is fired by
    /// crate::systems::heavy for the one in use only.
    pub hull_arms: bool,
    /// The hull's name.
    pub hull_name: String,
    /// The hull's short name.
    pub hull_short: String,
    /// The weapon the factory vehicle carries (the port's `[gun]`).
    pub base_weapon: String,
    /// The main weapons, the standard and the advanced systems.
    pub weapons: Vec<WeaponDef>,
    /// See `weapons`.
    pub std: Vec<StdDef>,
    /// See `weapons`.
    pub systems: Vec<SystemDef>,
    /// Scrap per round, by round id.
    pub round_cost: Vec<(String, i32)>,
    /// `rules.tank_weapons.ammo_limited` 1: the racks count the rounds; 0 (the director's trial, 2026-12-20): no
    /// limit, each weapon on its reload times its `free_reload_k`, the rack system with nothing to do.
    pub counted: bool,
}

fn num(c: &Content, area: &str, key: &str) -> Result<f32, String> {
    c.rule(area, key)
        .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
        .map(|v| v as f32)
        .ok_or_else(|| format!("data/: manca la regola {area}.{key}"))
}

fn text(c: &Content, key: &str) -> String {
    c.text(key).unwrap_or(key).to_string()
}

impl Catalog {
    /// Reads the catalogue from the data: the hull is `hull` (the port's tank: `light`), its factory weapon `base`.
    pub fn from_content(c: &Content, hull: &str, base: &str) -> Result<Self, String> {
        let mut k = [0.0; 9];
        for (i, id) in STD_IDS.iter().enumerate() {
            k[i] = num(c, "upgrades", &format!("std_{id}_k"))?;
        }
        let h = c.entry("hull", hull).ok_or_else(|| format!("data/: manca hull.{hull}"))?;
        // the director's trial (2026-12-20): with no round limit a weapon's text says no Colpi (`desc_free`)
        let counted = num(c, "tank_weapons", "ammo_limited")? > 0.0;
        let mut weapons = Vec::new();
        for (id, e) in c.of_kind("weapon") {
            if e.text("mount") != Some("tank") || id == "tank_coax" {
                continue;
            }
            let n = |f: &str| e.num(f).unwrap_or(0.0) as f32;
            weapons.push(WeaponDef {
                id: id.clone(),
                name: text(c, &format!("weapon.{id}.name")),
                desc: c.text(&format!("weapon.{id}.desc_free")).filter(|_| !counted).map_or_else(|| text(c, &format!("weapon.{id}.desc")), str::to_string),
                kind: e.text("kind").unwrap_or("shell").to_string(),
                cost: n("cost") as i32,
                damage: n("damage"),
                reload_s: n("reload_s"),
                range_m: n("range_m"),
                min_m: n("min_range_m"),
                blast_m: n("blast_m"),
                calibre_mm: n("calibre_mm"),
                pen_mm: n("pen_mm"),
                ammo: n("ammo") as u32,
                spread_k: n("spread_k"),
                weight_k: n("weight_k"),
                move_k: e.num("move_k").map_or(1.0, |v| v as f32),
                barrel_m: e.num("barrel_m").map_or(2.6, |v| v as f32),
                speed_k: e.num("speed_k").map_or(1.0, |v| v as f32),
                g_k: e.num("g_k").map_or(1.0, |v| v as f32),
                burst: e.num("burst").map_or(1, |v| v as u32),
                burst_gap_s: n("burst_gap_s"),
                hit_reload_s: n("hit_reload_s"),
                free_reload_k: e.num("free_reload_k").map_or(1.0, |v| v as f32),
                overpen_k: n("overpen_k"),
                range_max_m: n("range_max_m"),
                range_lvl_m: n("range_lvl_m"),
                lv: e
                    .fields
                    .iter()
                    .filter_map(|(k, v)| {
                        let f = k.strip_suffix("_lv")?;
                        let a = v.as_array()?;
                        let x = |i: usize| a.get(i.min(a.len().saturating_sub(1))).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).unwrap_or(0.0) as f32;
                        Some((f.to_string(), [x(0), x(1), x(2), x(3)]))
                    })
                    .collect(),
                own: crate::systems::gunnery::GunOwn {
                    per_colpo: n("per_colpo") as u32,
                    spin_lo_hz: n("spin_lo_hz"),
                    spin_hi_hz: n("spin_hi_hz"),
                    spin_s: n("spin_s"),
                    heat_s: n("heat_s"),
                    heat_lock_s: n("heat_lock_s"),
                    mag: n("mag") as u32,
                    mag_gap_s: n("mag_gap_s"),
                    open_s: n("open_s"),
                    open_k: n("open_k"),
                    shake_k: n("shake_k"),
                    twin_m: n("twin_m"),
                    tracer: e.num("tracer").unwrap_or(0.0) as u32,
                    tracer_r_k: n("tracer_r_k"),
                    rate_k: 0.0,
                },
                rounds: e.fields.get("rounds").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default(),
            });
        }
        // The JS's order (js/content/base/arsenal.js registers them so): the cheap guns first.
        let order = ["ac25", "gl", "c75", "rl", "c105", "gat40", "twin", "drum", "c120", "hv", "flamer", "railgun", "laser", "howitzer", "mortar", "minelayer", "mlrs", "atgm", "seeker", "arc", "gas"];
        weapons.sort_by_key(|w| order.iter().position(|o| *o == w.id).unwrap_or(99));
        // the systems this hull has not (`hull.<id>.without`: the mech's coax) are out of its workshop
        let without: Vec<String> = h.fields.get("without").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
        let std = STD_IDS
            .iter()
            .filter(|id| !without.iter().any(|w| w == *id))
            .map(|id| {
                let e = c.entry("system", id);
                // a hull may name a system after what it has (`hull.<id>.system.<sys>.*`: the mech's legs)
                let say = |what: &str| c.text(&format!("hull.{hull}.system.{id}.{what}")).map(str::to_string).unwrap_or_else(|| text(c, &format!("system.{id}.{what}")));
                StdDef {
                    id: id.to_string(),
                    name: say("name"),
                    short: say("short"),
                    desc: text(c, &format!("system.{id}.desc")),
                    icon: e.and_then(|e| e.text("icon")).unwrap_or(id).to_string(),
                }
            })
            .collect();
        let order = ["cage", "skirts", "era", "thermal", "autorep", "rack", "blade", "radar", "medbay", "smoke", "turbo", "repair", "ping", "salvo", "jump_jets", "pulse_shield", "robot_arm", "auto_turret", "scout_drone"];
        let mut systems: Vec<SystemDef> = c
            .of_kind("system")
            .filter(|(_, e)| e.text("kind") == Some("advanced"))
            // a system only some hulls mount (`hulls`: the mech's Jump Jets) is not in the others' catalogue
            .filter(|(_, e)| e.fields.get("hulls").and_then(|v| v.as_array()).is_none_or(|a| a.iter().any(|v| v.as_str() == Some(hull))))
            .map(|(id, e)| SystemDef {
                id: id.clone(),
                name: text(c, &format!("system.{id}.name")),
                short: text(c, &format!("system.{id}.short")),
                desc: text(c, &format!("system.{id}.desc")),
                active: e.fields.get("active").and_then(|v| v.as_bool()).unwrap_or(false),
                cost: e.num("cost").unwrap_or(0.0) as i32,
                cd: e.num("cooldown_s").unwrap_or(0.0) as f32,
                aim_n: e.fields.get("aim").and_then(|v| v.as_table()).and_then(|t| t.get("n")).and_then(|v| v.as_integer()).unwrap_or(0) as usize,
                aim_click: e.fields.get("aim").and_then(|v| v.as_table()).and_then(|t| t.get("click")).and_then(|v| v.as_bool()).unwrap_or(false),
            })
            .collect();
        systems.sort_by_key(|s| order.iter().position(|o| *o == s.id).unwrap_or(99));
        // with no round limit the extra rack has nothing to carry: out of the shops, the loot and the workshop (kept in
        // the data, back with `ammo_limited` 1)
        if !counted {
            systems.retain(|s| s.id != "rack");
        }
        let round_cost = c.of_kind("round").map(|(id, e)| (id.clone(), e.num("cost").unwrap_or(5.0) as i32)).collect();
        Ok(Self {
            max_level: num(c, "upgrades", "std_max_level")? as u32,
            std_cost: num(c, "upgrades", "std_cost")?,
            k,
            armor_hp: num(c, "upgrades", "std_armor_hp")?,
            coax_rate_k: num(c, "upgrades", "std_coax_rate_k")?,
            rack_ammo: num(c, "upgrades", "mod_rack_ammo")?,
            thermal: num(c, "upgrades", "mod_thermal")?,
            skirts: num(c, "upgrades", "mod_skirts")?,
            sight: num(c, "sight", "tank_sight")?,
            repair_cost: num(c, "economy", "repair_cost")?,
            slots: h.num("slots").unwrap_or(3.0) as u32,
            hull_weight_k: h.num("weight_k").unwrap_or(1.0) as f32,
            hull_seats: num(c, "tank", &format!("hull_{hull}_seats")).unwrap_or(0.0) as u32,
            hull_start: h.fields.get("start").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default(),
            hull_locked: h.fields.get("locked").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default(),
            extra_max: h.num("extra_max").unwrap_or(0.0) as usize,
            hull_extra: h.fields.get("extra").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default(),
            run_s: vec![("laser".into(), num(c, "tank_weapons", "laser_heat").unwrap_or(0.0)), ("flame".into(), num(c, "tank_weapons", "flamer_fuel").unwrap_or(0.0))],
            hull_arms: h.fields.get("arms").and_then(|v| v.as_bool()).unwrap_or(false),
            hull_name: text(c, &format!("hull.{hull}.name")),
            hull_short: text(c, &format!("hull.{hull}.short")),
            base_weapon: base.to_string(),
            weapons,
            std,
            systems,
            round_cost,
            counted,
        })
    }

    /// A main weapon by id.
    pub fn weapon(&self, id: &str) -> Option<&WeaponDef> {
        self.weapons.iter().find(|w| w.id == id)
    }

    /// An advanced system by id.
    pub fn system(&self, id: &str) -> Option<&SystemDef> {
        self.systems.iter().find(|s| s.id == id)
    }

    /// A standard system's texts by id.
    pub fn std_def(&self, id: &str) -> Option<&StdDef> {
        self.std.iter().find(|s| s.id == id)
    }

    /// Scrap per round of kind `id` (js/loadout.js `shellCost`).
    pub fn round_cost(&self, id: &str) -> i32 {
        self.round_cost.iter().find(|(r, _)| r == id).map_or(5, |(_, c)| *c)
    }
}

/// The factory vehicle's numbers: the port's `[tank]`, `[gun]`, `[combat]` and `[infantry]` before any level.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Base {
    /// Hull: speed, reverse, turn (deg/s), step it climbs, turret (deg/s), acceleration, integrity.
    pub speed: f32,
    /// See `speed`.
    pub reverse: f32,
    /// See `speed`.
    pub turn: f32,
    /// See `speed`.
    pub climb: f32,
    /// See `speed`.
    pub turret: f32,
    /// See `speed`.
    pub accel: f32,
    /// See `speed`.
    pub hp: f32,
    /// Gun: reload, damage, blast, range, penetration, rounds, spread factor, spread on the move, aim time.
    pub reload: f32,
    /// See `reload`.
    pub damage: f32,
    /// See `reload`.
    pub blast: f32,
    /// The gun's calibre, mm (its Colpi's charges).
    pub calibre: f32,
    /// See `reload`.
    pub range: f32,
    /// See `reload`.
    pub pen: f32,
    /// See `reload`.
    pub ammo: u32,
    /// See `reload`.
    pub spread_k: f32,
    /// See `reload`.
    pub move_k: f32,
    /// See `reload`.
    pub aim_s: f32,
    /// The shell's speed (m/s) and gravity (m/s²); the closest the gun aims, metres (js `minD = max(5, S.minRange)`).
    pub shell_speed: f32,
    /// See `shell_speed`.
    pub shell_gravity: f32,
    /// See `shell_speed`.
    pub min_range: f32,
    /// The main weapon's burst, its gap, its reload on target and its AP's through a man (B6; see [`WeaponDef`]).
    pub burst: u32,
    /// See `burst`.
    pub burst_gap: f32,
    /// See `burst`.
    pub hit_reload: f32,
    /// See `burst`.
    pub overpen: f32,
    /// B2: its round's longest flight, metres.
    pub range_max: f32,
    /// The coax's seconds between rounds.
    pub coax_rate: f32,
    /// The radio's reach, metres.
    pub radio: f32,
    /// The main weapon's own ways of firing (production/piano-armi.md E).
    pub own: crate::systems::gunnery::GunOwn,
    /// Damage taken on the front, side and rear (`armor_front` ...).
    pub armor: [f32; 3],
}

impl Base {
    /// The factory vehicle from the values file.
    pub fn from_config(cfg: &crate::config::GameConfig) -> Self {
        Self {
            speed: cfg.tank.speed_m_s,
            reverse: cfg.tank.reverse_m_s,
            turn: cfg.tank.turn_deg_s,
            climb: cfg.tank.step_max_m,
            turret: cfg.tank.turret_deg_s,
            accel: cfg.tank.accel_m_s2,
            hp: cfg.combat.tank_hp,
            reload: cfg.gun.reload_s,
            damage: cfg.gun.damage,
            blast: cfg.gun.blast_m,
            calibre: cfg.gun.calibre_mm,
            range: cfg.gun.range_m,
            pen: cfg.gun.pen_mm,
            ammo: cfg.gun.ammo,
            spread_k: cfg.gun.spread_k,
            move_k: cfg.gun.move_k,
            aim_s: cfg.gun.aim_time_s,
            shell_speed: cfg.gun.shell_speed,
            shell_gravity: cfg.gun.shell_gravity,
            min_range: cfg.gun.min_range_m,
            burst: cfg.gun.burst,
            burst_gap: cfg.gun.burst_gap_s,
            hit_reload: cfg.gun.hit_reload_s,
            overpen: cfg.gun.overpen_k,
            range_max: cfg.gun.range_max_m,
            coax_rate: cfg.combat.coax_rate_s,
            radio: cfg.infantry.radio_range_m,
            own: cfg.gun.own,
            armor: [cfg.combat.armor_front, cfg.combat.armor_side, cfg.combat.armor_rear],
        }
    }

    /// Writes the numbers back into the values file's sections (the tank's systems read them there).
    pub fn write(&self, cfg: &mut crate::config::GameConfig) {
        cfg.tank.speed_m_s = self.speed;
        cfg.tank.reverse_m_s = self.reverse;
        cfg.tank.turn_deg_s = self.turn;
        cfg.tank.step_max_m = self.climb;
        cfg.tank.turret_deg_s = self.turret;
        cfg.tank.accel_m_s2 = self.accel;
        cfg.combat.tank_hp = self.hp;
        cfg.gun.reload_s = self.reload;
        cfg.gun.damage = self.damage;
        cfg.gun.blast_m = self.blast;
        cfg.gun.calibre_mm = self.calibre;
        cfg.gun.range_m = self.range;
        cfg.gun.pen_mm = self.pen;
        cfg.gun.ammo = self.ammo;
        cfg.gun.spread_k = self.spread_k;
        cfg.gun.move_k = self.move_k;
        cfg.gun.aim_time_s = self.aim_s;
        cfg.gun.shell_speed = self.shell_speed;
        cfg.gun.shell_gravity = self.shell_gravity;
        cfg.gun.min_range_m = self.min_range;
        cfg.gun.burst = self.burst;
        cfg.gun.burst_gap_s = self.burst_gap;
        cfg.gun.hit_reload_s = self.hit_reload;
        cfg.gun.overpen_k = self.overpen;
        cfg.gun.own = self.own;
        cfg.gun.range_max_m = self.range_max;
        cfg.combat.coax_rate_s = self.coax_rate;
        cfg.infantry.radio_range_m = self.radio;
        cfg.combat.armor_front = self.armor[0];
        cfg.combat.armor_side = self.armor[1];
        cfg.combat.armor_rear = self.armor[2];
    }
}

/// The tank's live numbers (js/systems/vehicle.js `tankStats`): [`Base`] with the levels, the weapon and the systems.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct TankStats {
    /// What the hull, the gun and the radio do now (the fields of [`Base`]).
    pub live: Base,
    /// Shown only: the coax's heat it bears (x), seats aboard, slots for advanced systems, how far the crew sees.
    pub mg_heat: f32,
    /// How fast the coax cools, x (modules.js: half the Coassiale's level on top of 1).
    pub mg_cool: f32,
    /// See `mg_heat`.
    pub seats: u32,
    /// See `mg_heat`.
    pub slots: u32,
    /// See `mg_heat`.
    pub sight: f32,
    /// Spread on the move, aim time and the gun's spread as factors of the factory's (the workshop's lines).
    pub move_spread: f32,
    /// See `move_spread`.
    pub aim: f32,
    /// See `move_spread`.
    pub fire_spread: f32,
    /// The main weapon's name.
    pub wname: String,
}

/// The loadout: levels, weapon, systems.
///
/// ```
/// use rustline::systems::loadout::Loadout;
/// let l = Loadout::new("c75");
/// assert_eq!(l.lvl("turret"), 0);
/// ```
#[derive(Resource, Clone, Debug, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Loadout {
    /// The level of each standard system, [`STD_IDS`] order.
    pub lv: [u32; 9],
    /// The main weapon mounted, and those bought (swapped free after).
    pub weapon: String,
    /// See `weapon`.
    pub weapons_owned: Vec<String>,
    /// The advanced systems mounted, in their slots' order, and those owned (mounted or in the store).
    pub systems: Vec<String>,
    /// See `systems`.
    pub owned: Vec<String>,
    /// The main weapons carried besides `weapon` (design/ratti-nuove-unita.md §1): the mech's right arm's, the modular
    /// tank's two reserves; each one owned. The mech's may be the same as `weapon` (owned once, one on each arm). Empty
    /// on the other hulls, and in a save of before.
    #[serde(default)]
    pub extra: Vec<String>,
}

/// Where standard system `id` sits in [`Loadout::lv`] (`None` for an id that is not one).
pub fn std_index(id: &str) -> Option<usize> {
    STD_IDS.iter().position(|s| *s == id)
}

impl Loadout {
    /// A factory vehicle with weapon `weapon`.
    pub fn new(weapon: &str) -> Self {
        Self { lv: [0; 9], weapon: weapon.to_string(), weapons_owned: vec![weapon.to_string()], systems: Vec::new(), owned: Vec::new(), extra: Vec::new() }
    }

    /// A run's first vehicle on hull `cat`: weapon `weapon`, and the hull's starting systems (`hull_start`) owned and
    /// mounted free in its slots, as many as fit (the director, 2026-12-18).
    pub fn factory(cat: &Catalog, weapon: &str) -> Self {
        let mut l = Self::new(weapon);
        for id in cat.hull_start.iter().filter(|id| cat.system(id).is_some()).take(cat.slots as usize) {
            l.owned.push(id.clone());
            l.systems.push(id.clone());
        }
        // the hull's other weapons (the mech's right arm), owned with it
        for w in cat.hull_extra.iter().filter(|w| cat.weapon(w).is_some()).take(cat.extra_max) {
            l.extra.push(w.clone());
            if !l.weapons_owned.contains(w) {
                l.weapons_owned.push(w.clone());
            }
        }
        l
    }

    /// A standard system's level (js/modules.js `lvl`).
    pub fn lvl(&self, id: &str) -> u32 {
        std_index(id).map_or(0, |i| self.lv[i])
    }

    /// True when advanced system `id` is mounted (`modOn`).
    pub fn mod_on(&self, id: &str) -> bool {
        self.systems.iter().any(|s| s == id)
    }

    /// Scrap for the next level of `id`, `None` at the top (`stdCost`) or on a hull that cannot raise it
    /// (`hull_locked`).
    pub fn std_cost(&self, cat: &Catalog, id: &str) -> Option<i32> {
        let l = self.lvl(id);
        (l < cat.max_level && !cat.hull_locked.iter().any(|x| x == id)).then(|| (cat.std_cost * (l + 1) as f32).round() as i32)
    }

    /// The share of a hit on `face` (0 front, 1 side, 2 rear) the standard armour lets through (`armorTake`): each
    /// level stops `std_armor_k`, half of it on the rear, never under 0.2.
    pub fn armor_take(&self, cat: &Catalog, face: usize) -> f32 {
        let k = cat.k[std_index("armor").unwrap_or(4)];
        (1.0 - self.lvl("armor") as f32 * k * if face == 2 { 0.5 } else { 1.0 }).max(0.2)
    }

    /// The tank's numbers (`tankStats`, `stdMods`, `applyMods`, `tankModDmg` for the passive plates).
    pub fn stats(&self, base: &Base, cat: &Catalog) -> TankStats {
        let l = |id: &str| self.lvl(id) as f32 * std_index(id).map_or(0.0, |i| cat.k[i]);
        let mut s = *base;
        // The main weapon: its own numbers, its weight against the factory gun's.
        let w0 = cat.weapon(&cat.base_weapon);
        let w = cat.weapon(&self.weapon).filter(|w| w.ported());
        if let (Some(w), Some(w0)) = (w, w0) {
            if w.id != w0.id {
                s.reload = w.reload_s;
                s.damage = w.damage;
                s.blast = w.blast_m;
                s.calibre = w.calibre_mm;
                s.range = w.range_m;
                s.pen = w.pen_mm;
                s.ammo = w.ammo;
                s.spread_k = base.spread_k * w.spread_k / w0.spread_k.max(0.01);
                s.move_k = base.move_k * w.move_k / w0.move_k.max(0.01);
                s.shell_speed = base.shell_speed * w.speed_k;
                s.shell_gravity = base.shell_gravity * w.g_k;
                s.min_range = base.min_range.max(w.min_m);
                s.burst = w.burst;
                s.burst_gap = w.burst_gap_s;
                s.hit_reload = w.hit_reload_s;
                s.overpen = w.overpen_k;
                s.range_max = w.range_max_m;
                s.range += self.lvl("gun") as f32 * w.range_lvl_m;
                let dw = (w.weight_k - w0.weight_k) * cat.hull_weight_k;
                s.speed = (base.speed - dw).max(2.0);
                s.reverse = (base.reverse - dw * 0.5).max(1.0);
            }
        }
        // Its own numbers at this level (the sheet's levels 2 and 3, production/piano-armi.md D-I): the 25 mm's burst.
        if let Some(w) = w {
            let g = self.lvl("gun");
            s.burst = w.at("burst", g).map_or(s.burst, |b| b as u32);
            // the grenade launcher's range at levels 2 and 3 (range_m_lv)
            s.range = w.at("range_m", g).unwrap_or(s.range);
            // its own ways of firing, the spin's gaps shortened as the reload is
            let rk = (1.0 - l("gun")).max(0.4);
            s.own = crate::systems::gunnery::GunOwn { rate_k: if rk < 1.0 { rk } else { 0.0 }, ..w.own };
        }
        // The standard systems' levels.
        s.turret *= 1.0 + l("turret");
        let move_spread = (1.0 - l("stab")).max(0.2);
        let aim = (1.0 - l("stab") * 0.5).max(0.5);
        s.move_k *= move_spread;
        s.aim_s *= aim;
        let fire_spread = (1.0 - l("gun") * 0.8).max(0.4);
        s.reload = (s.reload * (1.0 - l("gun")).max(0.4)).max(0.3);
        // the sheet's reload by level, in place of the formula (the railgun, production/piano-armi.md H)
        if let Some(r) = w.and_then(|w| w.at("reload_s", self.lvl("gun"))) {
            s.reload = r;
        }
        // the director's trial (no round limit): each weapon's own cadence in place of its rounds
        if !cat.counted
            && let Some(w) = w
        {
            let k = w.at_or("free_reload_k", self.lvl("gun"), w.free_reload_k);
            s.reload *= k;
            s.hit_reload *= k;
        }
        s.damage *= 1.0 + l("gun") * 0.8;
        s.spread_k *= fire_spread;
        let mg_heat = 1.0 + l("coax");
        let mg_cool = 1.0 + l("coax") * 0.5;
        s.coax_rate /= 1.0 + self.lvl("coax") as f32 * cat.coax_rate_k;
        s.hp += self.lvl("armor") as f32 * cat.armor_hp;
        s.speed *= 1.0 + l("engine");
        s.reverse *= 1.0 + l("engine");
        s.accel *= 1.0 + l("engine") * 4.0;
        s.turn *= 1.0 + l("tracks");
        s.climb += l("tracks") * 1.5;
        s.radio *= 1.0 + l("radio");
        for (face, a) in s.armor.iter_mut().enumerate() {
            *a *= self.armor_take(cat, face);
        }
        // The passive advanced systems the port has a rule for.
        let mut sight = cat.sight;
        if self.mod_on("thermal") {
            sight *= cat.thermal;
        }
        if self.mod_on("skirts") {
            s.armor[1] *= 1.0 - cat.skirts;
            s.armor[2] *= 1.0 - cat.skirts;
        }
        if self.mod_on("rack") {
            s.ammo = (s.ammo as f32 * cat.rack_ammo).round() as u32;
        }
        TankStats {
            live: s,
            mg_heat,
            mg_cool,
            seats: cat.hull_seats + if cat.hull_locked.iter().any(|x| x == "bay") { 0 } else { l("bay").round() as u32 },
            slots: cat.slots,
            sight,
            move_spread,
            aim,
            fire_spread,
            wname: cat.weapon(&self.weapon).map_or_else(|| self.weapon.clone(), |w| w.name.clone()),
        }
    }

    /// Buys the next level of `id` (`upgradeStd`).
    pub fn upgrade_std(&mut self, cat: &Catalog, id: &str, scrap: &mut i32) -> Result<String, String> {
        let i = std_index(id).ok_or_else(|| format!("{id}: non è un sistema standard."))?;
        let c = self.std_cost(cat, id).ok_or_else(|| if cat.hull_locked.iter().any(|x| x == id) { format!("{}: questo scafo non lo migliora.", cat.hull_short) } else { "Al livello massimo.".to_string() })?;
        if *scrap < c {
            return Err(format!("Servono {c} rottami."));
        }
        *scrap -= c;
        self.lv[i] += 1;
        Ok(format!("{} al livello {}.", cat.std_def(id).map_or(id, |d| d.name.as_str()), self.lv[i]))
    }

    /// The sandbox's "−": one level down on `id` (`lowerStd`).
    pub fn lower_std(&mut self, cat: &Catalog, id: &str) -> Result<String, String> {
        let i = std_index(id).ok_or_else(|| format!("{id}: non è un sistema standard."))?;
        if self.lv[i] == 0 {
            return Err("Già al livello 0.".into());
        }
        self.lv[i] -= 1;
        Ok(format!("{} al livello {}.", cat.std_def(id).map_or(id, |d| d.name.as_str()), self.lv[i]))
    }

    /// Buys (once) or mounts a main weapon (`equipWeapon`); the caller scales the racks ([`scale_ammo`]).
    pub fn equip_weapon(&mut self, cat: &Catalog, id: &str, scrap: &mut i32) -> Result<String, String> {
        let w = cat.weapon(id).ok_or_else(|| format!("{id}: arma sconosciuta."))?;
        if self.weapon == id {
            return Err("Già montata.".into());
        }
        if !w.ported() {
            return Err(format!("{}: non ancora disponibile.", w.name));
        }
        if !self.weapons_owned.iter().any(|o| o == id) {
            if *scrap < w.cost {
                return Err(format!("Servono {} rottami.", w.cost));
            }
            *scrap -= w.cost;
            self.weapons_owned.push(id.to_string());
        }
        // rats3: extra weapons
        if cat.extra_max > 0 {
            return Ok(self.equip_with_extra(cat, id));
        }
        // rats3: extra weapons end
        self.weapon = id.to_string();
        Ok(format!("{} montata.", w.name))
    }

    // rats3: equip with extra
    /// On a hull carrying other weapons ([`Catalog::extra_max`]): `id` (owned) goes in use, and the one in use goes
    /// first among the others (the mech's right arm, the modular tank's first reserve); the last falls off when they
    /// are too many. One already among them changes place with the one in use. Two alike on the mech's arms are mounted
    /// from the tank screen's boxes, one an arm (presentation/tankscreen.rs `put_in_slot`).
    pub fn equip_with_extra(&mut self, cat: &Catalog, id: &str) -> String {
        let name = |w: &str| cat.weapon(w).map_or_else(|| w.to_string(), |d| d.name.clone());
        let old = std::mem::replace(&mut self.weapon, id.to_string());
        let mut extra: Vec<String> = self.extra.iter().filter(|w| *w != id).cloned().collect();
        extra.insert(0, old);
        // rats5: any weapon on either arm, two heavy ones too (each fires with its own state, arm_heavy.rs)
        extra.truncate(cat.extra_max);
        self.extra = extra;
        let others: Vec<String> = self.extra.iter().map(|w| name(w)).collect();
        match (cat.hull_arms, others.first()) {
            (true, Some(r)) => format!("{} sul braccio sinistro, {r} sul destro.", name(&self.weapon)),
            (true, None) => format!("{} sul braccio sinistro.", name(&self.weapon)),
            (false, _) if others.is_empty() => format!("{} montata.", name(&self.weapon)),
            (false, _) => format!("{} in tiro; di riserva: {}.", name(&self.weapon), others.join(", ")),
        }
    }
    // rats3: equip with extra end

    /// Mounts an owned system in a free slot (`mountSystem`).
    pub fn mount(&mut self, cat: &Catalog, id: &str) -> Result<String, String> {
        if self.mod_on(id) {
            return Err("Già montato.".into());
        }
        if self.systems.len() as u32 >= cat.slots {
            return Err("Nessuno slot libero: smonta prima un sistema.".into());
        }
        self.systems.push(id.to_string());
        let s = cat.system(id);
        let key = s.filter(|s| s.active).and_then(|_| self.sys_key(cat, id));
        Ok(format!("{} montato{}", s.map_or(id, |s| s.name.as_str()), key.map_or(".".to_string(), |k| format!(" (tasto {k})."))))
    }

    /// Takes a system off; it stays in the store (`unmountSystem`).
    pub fn unmount(&mut self, cat: &Catalog, id: &str) -> Result<String, String> {
        let i = self.systems.iter().position(|s| s == id).ok_or_else(|| "Non è montato.".to_string())?;
        self.systems.remove(i);
        Ok(format!("{} smontato.", cat.system(id).map_or(id, |s| s.name.as_str())))
    }

    /// Buys a system; mounted at once when a slot is free, else kept in the store (`buySystem`).
    pub fn buy_system(&mut self, cat: &Catalog, id: &str, scrap: &mut i32) -> Result<String, String> {
        let s = cat.system(id).ok_or_else(|| format!("{id}: sistema sconosciuto."))?;
        if self.owned.iter().any(|o| o == id) {
            return Err("Già tuo.".into());
        }
        if *scrap < s.cost {
            return Err(format!("Servono {} rottami.", s.cost));
        }
        *scrap -= s.cost;
        self.owned.push(id.to_string());
        if (self.systems.len() as u32) < cat.slots {
            self.mount(cat, id)
        } else {
            Ok(format!("{} comprato: in magazzino.", s.name))
        }
    }

    /// The key (1-6) of a mounted active system, in the order the active ones are mounted (`sysKey`).
    pub fn sys_key(&self, cat: &Catalog, id: &str) -> Option<u32> {
        let k = self.systems.iter().filter(|s| cat.system(s).is_some_and(|d| d.active)).position(|s| s == id)?;
        (k < 6).then_some(k as u32 + 1)
    }
}

/// The garage sells rounds of kind `k` (index into `ids`): `n` of them, or 0 to fill the racks (`buyAmmo`).
pub fn buy_ammo(cat: &Catalog, ids: &[&str], ammo: &mut [u32], max: u32, k: usize, n: u32, scrap: &mut i32) -> Result<String, String> {
    if max == 0 {
        return Err("Questa arma non usa colpi contati.".into());
    }
    let room = max.saturating_sub(ammo.iter().sum());
    if room == 0 {
        return Err("Rastrelliere piene.".into());
    }
    let cost = cat.round_cost(ids[k]).max(1);
    let want = if n > 0 { n.min(room) } else { room };
    let take = want.min((*scrap / cost).max(0) as u32);
    if take == 0 {
        return Err("Non bastano i rottami.".into());
    }
    *scrap -= take as i32 * cost;
    ammo[k] += take;
    Ok(format!("+{take} colpi."))
}

/// Rounds over the racks after a change (a smaller weapon, the rack system taken off): the first kinds that have some
/// lose one each until they fit (`unmountSystem`, `setHull`).
pub fn trim_ammo(ammo: &mut [u32], max: u32) {
    while ammo.iter().sum::<u32>() > max {
        if let Some(a) = ammo.iter_mut().find(|a| **a > 0) {
            *a -= 1;
        }
    }
}

/// The racks scaled to a new weapon (`equipWeapon`): each kind keeps its share.
pub fn scale_ammo(ammo: &mut [u32], max0: u32, max1: u32) {
    for a in ammo.iter_mut() {
        *a = if max0 > 0 { (*a as f32 * max1 as f32 / max0 as f32).round() as u32 } else { 0 };
    }
    trim_ammo(ammo, max1);
}

/// The racks fitted to the Colpi the weapon loads (production/piano-armi.md F): the rounds of a kind it does not load
/// go to the first kind it does, and a kind it does not load is not left loaded. `ids` are the racks' round ids;
/// `only` the ids kept for the weapons that name them; `allowed` the weapon's own list (empty: all but `only`).
pub fn fit_rounds(ammo: &mut [u32], loaded: &mut usize, ids: &[&str], only: &[&str], allowed: &[String]) {
    let ok = |i: usize| ids.get(i).is_some_and(|id| if allowed.is_empty() { !only.contains(id) } else { allowed.iter().any(|a| a == id) });
    let Some(first) = (0..ammo.len()).find(|&i| ok(i)) else { return };
    for i in 0..ammo.len() {
        if !ok(i) && ammo[i] > 0 {
            ammo[first] += std::mem::take(&mut ammo[i]);
        }
    }
    if !ok(*loaded) {
        *loaded = first;
    }
}

/// Scrap for `n` integrity points (`repairCost`).
pub fn repair_cost(cat: &Catalog, n: f32) -> i32 {
    (n * cat.repair_cost).ceil() as i32
}

/// Repairs the tank: 50 points, or all that is missing; fewer when the scrap does not reach (`repair`).
pub fn repair(cat: &Catalog, hp: &mut f32, max: f32, all: bool, scrap: &mut i32) -> Result<String, String> {
    let miss = (max - *hp).ceil();
    if miss <= 0.0 {
        return Err("Il carro è integro.".into());
    }
    let mut n = if all { miss } else { miss.min(50.0) };
    if *scrap < repair_cost(cat, n) {
        n = (*scrap as f32 / cat.repair_cost.max(0.01)).floor();
    }
    if n <= 0.0 {
        return Err("Non bastano i rottami.".into());
    }
    *scrap -= repair_cost(cat, n);
    *hp = (*hp + n).min(max);
    Ok(format!("Riparati {n:.0} punti."))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers of data/base at the JS's commit, written out (the unit tests read no files).
    fn cat() -> Catalog {
        let w = |id: &str, kind: &str, cost: i32, damage: f32, reload_s: f32, ammo: u32, weight_k: f32| WeaponDef {
            id: id.into(),
            name: id.to_uppercase(),
            desc: String::new(),
            kind: kind.into(),
            cost,
            damage,
            reload_s,
            range_m: 55.0,
            min_m: 0.0,
            blast_m: 2.1,
            calibre_mm: 75.0,
            pen_mm: 110.0,
            ammo,
            spread_k: 1.0,
            weight_k,
            move_k: 0.85,
            barrel_m: 2.6,
            speed_k: 1.0,
            g_k: 1.0,
            burst: 1,
            burst_gap_s: 0.0,
            hit_reload_s: 0.0,
            free_reload_k: 1.0,
            overpen_k: 0.0,
            range_max_m: 0.0,
            range_lvl_m: 0.0,
            lv: Vec::new(),
            own: Default::default(),
            rounds: Vec::new(),
        };
        let sys =|id: &str, active: bool, cost: i32| SystemDef { id: id.into(), name: id.into(), short: id.into(), desc: String::new(), active, cost, ..Default::default() };
        Catalog {
            max_level: 3,
            std_cost: 50.0,
            k: [0.35, 0.2, 0.06, 0.6, 0.12, 0.1, 0.1, 2.0, 0.35],
            armor_hp: 40.0,
            coax_rate_k: 0.22,
            rack_ammo: 1.5,
            thermal: 1.4,
            skirts: 0.3,
            sight: 50.0,
            repair_cost: 0.5,
            slots: 3,
            hull_weight_k: 0.5,
            hull_seats: 2,
            hull_start: Vec::new(),
            hull_locked: Vec::new(),
            extra_max: 0,
            hull_extra: Vec::new(),
            run_s: Vec::new(),
            hull_arms: false,
            hull_name: "Carro leggero".into(),
            hull_short: "Leggero".into(),
            base_weapon: "c75".into(),
            weapons: vec![w("c75", "shell", 280, 110.0, 2.2, 30, 0.7), w("c105", "shell", 420, 187.0, 3.6, 22, 1.6), w("laser", "laser", 500, 26.0, 0.0, 0, 0.8)],
            std: STD_IDS.iter().map(|id| StdDef { id: id.to_string(), name: id.to_string(), short: id.to_string(), desc: String::new(), icon: id.to_string() }).collect(),
            systems: vec![sys("skirts", false, 170), sys("rack", false, 170), sys("smoke", true, 230), sys("turbo", true, 230)],
            round_cost: vec![("he".into(), 5), ("ap".into(), 7), ("inc".into(), 7)],
            counted: true,
        }
    }

    fn base() -> Base {
        Base {
            speed: 8.75,
            reverse: 4.375,
            turn: 75.0,
            climb: 1.5,
            turret: 50.0,
            accel: 6.0,
            hp: 300.0,
            reload: 2.2,
            damage: 110.0,
            blast: 2.1,
            calibre: 75.0,
            range: 55.0,
            pen: 110.0,
            ammo: 30,
            spread_k: 1.0,
            move_k: 0.85,
            aim_s: 1.0,
            shell_speed: 55.0,
            shell_gravity: 14.0,
            min_range: 5.0,
            burst: 1,
            burst_gap: 0.0,
            hit_reload: 0.0,
            overpen: 0.0,
            range_max: 0.0,
            coax_rate: 0.1,
            radio: 28.0,
            own: Default::default(),
            armor: [0.5, 0.8, 1.2],
        }
    }

    #[test]
    fn the_grenade_launcher_lobs_slower_rounds_and_will_not_aim_under_its_least_range() {
        // Arrange: the gl of data/base (speed_k 0.45, g_k 3, min_range_m 8).
        let mut c = cat();
        let mut gl = c.weapons[0].clone();
        (gl.id, gl.speed_k, gl.g_k, gl.min_m) = ("gl".into(), 0.45, 3.0, 8.0);
        c.weapons.push(gl);
        // Act
        let s = Loadout::new("gl").stats(&base(), &c);
        // Assert (js vehicle.js `shotSpeed`, `shotG`, tank.js `minD = max(5, S.minRange)`)
        assert!((s.live.shell_speed - 55.0 * 0.45).abs() < 1e-4);
        assert!((s.live.shell_gravity - 42.0).abs() < 1e-4);
        assert_eq!(s.live.min_range, 8.0);
        let c75 = Loadout::new("c75").stats(&base(), &c);
        assert_eq!((c75.live.shell_gravity, c75.live.min_range), (14.0, 5.0));
    }

    #[test]
    fn the_25mm_bursts_three_then_five_then_seven_with_the_main_weapon() {
        // Arrange: the 25 mm of the sheet, burst_lv = [3, 3, 5, 7] (production/piano-armi.md D)
        let mut c = cat();
        let mut ac = c.weapons[0].clone();
        (ac.id, ac.burst) = ("ac25".into(), 3);
        ac.lv = vec![("burst".into(), [3.0, 3.0, 5.0, 7.0])];
        c.weapons.push(ac);
        let mut l = Loadout::new("ac25");
        // Act: the burst at each level of the Arma principale
        let at = |l: &Loadout| l.stats(&base(), &c).live.burst;
        let mut got = vec![at(&l)];
        for _ in 0..3 {
            l.lv[std_index("gun").unwrap()] += 1;
            got.push(at(&l));
        }
        // Assert
        assert_eq!(got, vec![3, 3, 5, 7]);
        assert_eq!(c.weapon("ac25").unwrap().at("burst", 9), Some(7.0), "past the top: the top");
        assert_eq!(c.weapon("c75").unwrap().at("burst", 2), None);
    }

    #[test]
    fn the_grenade_launcher_loads_only_frag_and_inc_and_reaches_further_at_levels_2_and_3() {
        // Arrange: racks of AP, HEAT, FRAG, INC, SMOKE (kept for the gas cannon), the AP loaded
        let ids = ["ap", "heat", "frag", "inc", "smoke"];
        let (mut ammo, mut loaded) = (vec![9, 9, 6, 6, 2], 0);
        let allowed = vec!["frag".to_string(), "inc".to_string()];
        // Act
        fit_rounds(&mut ammo, &mut loaded, &ids, &["smoke"], &allowed);
        // Assert: every round kept, in the kinds it loads, FRAG loaded
        assert_eq!(ammo, vec![0, 0, 26, 6, 0]);
        assert_eq!(loaded, 2);
        // a gun that names none loads all but the gas cannon's
        let (mut a2, mut l2) = (vec![9, 9, 6, 6, 2], 4);
        fit_rounds(&mut a2, &mut l2, &ids, &["smoke"], &[]);
        assert_eq!((a2, l2), (vec![11, 9, 6, 6, 0], 0));
        // its range at each level (range_m_lv)
        let mut c = cat();
        let mut gl = c.weapons[0].clone();
        gl.id = "gl".into();
        gl.lv = vec![("range_m".into(), [50.6, 50.6, 53.7, 56.4])];
        c.weapons.push(gl);
        let mut l = Loadout::new("gl");
        let mut got = vec![];
        for _ in 0..4 {
            got.push(l.stats(&base(), &c).live.range);
            l.lv[std_index("gun").unwrap()] += 1;
        }
        assert_eq!(got, vec![50.6, 50.6, 53.7, 56.4]);
    }

    #[test]
    fn a_factory_vehicle_has_the_values_files_numbers() {
        let s = Loadout::new("c75").stats(&base(), &cat());
        assert_eq!(s.live, base());
        assert_eq!((s.seats, s.slots, s.sight), (2, 3, 50.0));
    }

    #[test]
    fn levels_cost_n_times_std_cost_and_stop_at_the_top() {
        let c = cat();
        let mut l = Loadout::new("c75");
        let mut scrap = 1000;
        for (lv, cost) in [(1, 50), (2, 100), (3, 150)] {
            assert_eq!(l.std_cost(&c, "turret"), Some(cost));
            assert!(l.upgrade_std(&c, "turret", &mut scrap).is_ok());
            assert_eq!(l.lvl("turret"), lv);
        }
        assert_eq!(scrap, 700);
        assert_eq!(l.std_cost(&c, "turret"), None);
        assert_eq!(l.upgrade_std(&c, "turret", &mut scrap), Err("Al livello massimo.".into()));
        let mut poor = 40;
        assert_eq!(l.upgrade_std(&c, "gun", &mut poor), Err("Servono 50 rottami.".into()));
        assert_eq!(poor, 40, "nothing spent on a refusal");
    }

    #[test]
    fn each_standard_system_acts_as_std_mods_says() {
        let c = cat();
        let mut l = Loadout::new("c75");
        l.lv = [1, 1, 1, 1, 1, 1, 1, 1, 1];
        let s = l.stats(&base(), &c);
        let b = base();
        let close = |a: f32, e: f32| (a - e).abs() < 1e-4;
        assert!(close(s.live.turret, b.turret * 1.35), "turret {}", s.live.turret);
        assert!(close(s.move_spread, 0.8) && close(s.aim, 0.9));
        assert!(close(s.live.reload, 2.2 * 0.94) && close(s.live.damage, 110.0 * 1.048));
        assert!(close(s.mg_heat, 1.6) && close(s.live.coax_rate, 0.1 / 1.22));
        assert!(close(s.live.hp, 340.0));
        assert!(close(s.live.speed, 8.75 * 1.1) && close(s.live.accel, 6.0 * 1.4));
        assert!(close(s.live.turn, 75.0 * 1.1) && close(s.live.climb, 1.65));
        assert_eq!(s.seats, 4);
        assert!(close(s.live.radio, 28.0 * 1.35));
        assert!(close(s.live.armor[0], 0.5 * 0.88) && close(s.live.armor[2], 1.2 * 0.94), "the rear takes half the armour's effect");
    }

    #[test]
    fn the_flamethrower_reaches_further_at_each_level_of_the_main_weapon() {
        // Arrange: the real data's light hull and its flamethrower (the director 2026-12-18)
        let content = crate::content::data::load("data".as_ref()).unwrap().0;
        let c = Catalog::from_content(&content, "light", "c75").unwrap();
        let w = c.weapon("flamer").expect("the flamethrower").clone();
        let mut l = Loadout::new("flamer");
        // Act
        let reach = |l: &Loadout| l.stats(&base(), &c).live.range;
        let at0 = reach(&l);
        l.lv[std_index("gun").unwrap()] = 3;
        let at3 = reach(&l);
        // Assert: its own range at level 0, range_lvl_m more a level
        assert_eq!(at0, w.range_m);
        assert!(w.range_lvl_m > 0.0 && (at3 - (w.range_m + 3.0 * w.range_lvl_m)).abs() < 1e-4, "{at0} m then {at3} m");
    }

    #[test]
    fn armour_never_lets_less_than_a_fifth_through() {
        let mut c = cat();
        c.k[4] = 0.5;
        let mut l = Loadout::new("c75");
        l.lv[4] = 3;
        assert_eq!(l.armor_take(&c, 0), 0.2);
    }

    #[test]
    fn a_new_weapon_is_bought_once_then_swapped_free_and_weighs_on_the_hull() {
        let c = cat();
        let mut l = Loadout::new("c75");
        let mut scrap = 500;
        assert_eq!(l.equip_weapon(&c, "c105", &mut scrap), Ok("C105 montata.".into()));
        assert_eq!(scrap, 80);
        let s = l.stats(&base(), &c);
        assert_eq!((s.live.ammo, s.live.damage, s.live.reload), (22, 187.0, 3.6));
        assert!((s.live.speed - (8.75 - 0.9 * 0.5)).abs() < 1e-4, "heavier by 0.9 on a hull of 0.5");
        assert!(l.equip_weapon(&c, "c75", &mut scrap).is_ok());
        assert!(l.equip_weapon(&c, "c105", &mut scrap).is_ok());
        assert_eq!(scrap, 80, "owned: free");
        assert!(l.equip_weapon(&c, "laser", &mut scrap).is_err(), "not ported yet");
    }

    #[test]
    fn systems_fill_the_slots_then_go_to_the_store_and_active_ones_take_keys() {
        let mut c = cat();
        c.slots = 2;
        let mut l = Loadout::new("c75");
        let mut scrap = 1000;
        assert!(l.buy_system(&c, "smoke", &mut scrap).unwrap().contains("tasto 1"));
        assert!(l.buy_system(&c, "skirts", &mut scrap).unwrap().contains("montato"));
        assert_eq!(l.buy_system(&c, "turbo", &mut scrap), Ok("turbo comprato: in magazzino.".into()));
        assert_eq!(scrap, 1000 - 230 - 170 - 230);
        assert!(l.mount(&c, "turbo").is_err(), "no free slot");
        l.unmount(&c, "smoke").unwrap();
        assert!(l.mount(&c, "turbo").unwrap().contains("tasto 1"));
        assert_eq!(l.sys_key(&c, "skirts"), None, "passive: no key");
    }

    #[test]
    fn skirts_and_the_rack_change_the_numbers() {
        let c = cat();
        let mut l = Loadout::new("c75");
        l.systems = vec!["skirts".into(), "rack".into()];
        let s = l.stats(&base(), &c);
        assert!((s.live.armor[1] - 0.8 * 0.7).abs() < 1e-5 && (s.live.armor[0] - 0.5).abs() < 1e-5);
        assert_eq!(s.live.ammo, 45);
    }

    #[test]
    fn rounds_fill_the_room_left_and_stop_at_the_scrap() {
        let c = cat();
        let ids = ["he", "ap", "inc"];
        let mut ammo = [10, 5, 0];
        let mut scrap = 100;
        assert_eq!(buy_ammo(&c, &ids, &mut ammo, 30, 1, 5, &mut scrap), Ok("+5 colpi.".into()));
        assert_eq!((ammo, scrap), ([10, 10, 0], 65));
        assert_eq!(buy_ammo(&c, &ids, &mut ammo, 30, 0, 0, &mut scrap), Ok("+10 colpi.".into()));
        assert_eq!((ammo, scrap), ([20, 10, 0], 15));
        assert_eq!(buy_ammo(&c, &ids, &mut ammo, 30, 0, 0, &mut scrap), Err("Rastrelliere piene.".into()));
        let mut a2 = [0, 0, 0];
        let mut s2 = 6;
        assert_eq!(buy_ammo(&c, &ids, &mut a2, 30, 1, 0, &mut s2), Err("Non bastano i rottami.".into()));
    }

    #[test]
    fn racks_scale_to_a_new_weapon_and_trim_to_fit() {
        let mut a = [18, 12, 0];
        scale_ammo(&mut a, 30, 22);
        assert!(a.iter().sum::<u32>() <= 22);
        assert_eq!(a, [13, 9, 0]);
        let mut b = [5, 5, 5];
        trim_ammo(&mut b, 10);
        assert_eq!(b, [0, 5, 5]);
    }

    #[test]
    fn repairs_cost_half_a_scrap_a_point_and_stop_at_the_scrap() {
        let c = cat();
        let (mut hp, mut scrap) = (200.0, 100);
        assert_eq!(repair(&c, &mut hp, 300.0, false, &mut scrap), Ok("Riparati 50 punti.".into()));
        assert_eq!((hp, scrap), (250.0, 75));
        let mut poor = 10;
        assert_eq!(repair(&c, &mut hp, 300.0, true, &mut poor), Ok("Riparati 20 punti.".into()));
        assert_eq!((hp, poor), (270.0, 0));
        let mut whole = 300.0;
        assert!(repair(&c, &mut whole, 300.0, true, &mut scrap).is_err());
    }
}
