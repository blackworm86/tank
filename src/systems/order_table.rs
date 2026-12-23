//! The orders' table, config/orders.toml (design/orders.md, schema v1): one row per order, with its name, what it
//! does, its gesture, what it is given on, who can receive it, its key and its sector. The right click's order, the
//! menu's rows and the keys are built from it (src/presentation/squad_view.rs); [`crate::systems::orders::give`]
//! applies every order.

use serde::Deserialize;

/// Every order the code knows, by id: the table must have a row for each and no other.
pub const IDS: &[&str] = &[
    "move_cover",
    "move_watch",
    "assault",
    "ambush",
    "supp_area",
    "escort",
    "stop_move",
    "stop_cover",
    "stop_assault",
    "attack",
    "suppress",
    "enter",
    "enter_watch",
    "storm",
    "leave",
    "leave_and_off",
    "follow",
    "board",
    "out_of_tank",
    "retreat",
    "ride",
    "get_off",
    "post",
    "hold",
    "storm_flash",
    "storm_nades",
    "overwatch",
    "recon",
    "heal",
    "stims",
    "ambush_vehicles",
    "charge",
    "charge_shaped",
    "rpg",
    "anti_mat",
    "mines",
];

/// The letters the game keeps for itself (interface v03, design/interfaccia-v01.md section 6): driving and panning, the radio held
/// (F) and opened (R), the view turned (Q, E), the fire rule (X) and the pace (Z), the workshop (K), the tank's screen (O), the map
/// (M), the cones (T), the formation (G), all the squads (H). C and V are rows of the table (follow, board).
pub const RESERVED: &[&str] = &["W", "A", "S", "D", "F", "R", "Q", "E", "X", "Z", "K", "O", "M", "T", "G", "H"];

/// How an order is given.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Gesture {
    /// The right click.
    Click,
    /// Click, drag, release: a point and a bearing.
    Drag,
    /// The menu held open.
    Hold,
    /// A key, no target.
    Key,
    /// With Shift, a stop on the path under way.
    Queue,
}

/// The mark an order leaves on the ground while it lasts (design/orders.md section 1).
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MarkKind {
    /// Where they go.
    Point,
    /// From the squad to whom the order is about, while that lasts.
    Arrow,
    /// The fan from where they go along the dragged bearing.
    Sector,
    /// None.
    None,
}

/// The cursor's icon before the click.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Icon {
    /// Going somewhere.
    Arrow,
    /// Firing at someone.
    Cross,
    /// A building.
    House,
    /// Along with someone.
    Chevron,
    /// A vehicle.
    Wheel,
    /// Staying.
    Square,
    /// A sector.
    Fan,
    /// Lying in wait.
    Eye,
}

/// What is under the cursor.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    /// The ground.
    Ground,
    /// A raider.
    Enemy,
    /// A building free or ours.
    Building,
    /// A building the enemy holds.
    EnemyBuilding,
    /// The command tank.
    Tank,
    /// One of our transports.
    Transport,
    /// A post of the tank's formation.
    Post,
    /// A squad of ours not picked.
    Mate,
    /// A raiders' vehicle (only the anti-tank's rocket from his card, design/soldati.md §5: the menu has none).
    EnemyVehicle,
    /// Nothing: the squad where it stands (a key's order).
    None,
}

/// One order.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct OrderRow {
    /// Its name in the code ([`IDS`]).
    pub id: String,
    /// What the menu says; `{x}` is the detail the game fills in.
    pub name: String,
    /// Its short name, for the cursor and the keys' help.
    pub short: String,
    /// What it does, at the menu's foot.
    pub desc: String,
    /// The row's colour, `#rrggbb`.
    pub color: String,
    /// How it is given.
    pub gesture: Gesture,
    /// What it is given on.
    pub targets: Vec<Target>,
    /// The roles that can receive it (`[[role]]` ids); `all`: any.
    pub roles: Vec<String>,
    /// Whether our support vehicles can receive it.
    pub vehicles: bool,
    /// The short name the cursor shows when it goes to our vehicles alone, where theirs differs ("Vai qui" for a
    /// squad's "Al riparo"); empty: `short`.
    #[serde(default)]
    pub vehicle_short: String,
    /// An equipment's row (design/soldati.md §5): no order of its own, it works by itself once open (the flashbangs in
    /// the storm). The menu shows it only grey, with the level that opens it, while the men have not reached it.
    #[serde(default)]
    pub equip: bool,
    /// Its key, a letter A-Z ([`RESERVED`] excepted), empty for none.
    pub key: String,
    /// A sector order's width, degrees (0: no sector).
    pub arc_deg: f32,
    /// A sector order's depth, metres (0: no sector).
    pub depth_m: f32,
    /// The mark it leaves on the ground while it lasts.
    pub mark: MarkKind,
    /// The cursor's icon before the click.
    pub icon: Icon,
}

impl OrderRow {
    /// Whether it is a role's special (design/orders.md table 3): the only rows for some roles, not `all`. They have
    /// no key for now (the director, 2026-12-12): the order menu gives them.
    pub fn is_special(&self) -> bool {
        !self.roles.iter().any(|r| r == "all")
    }

    /// The short name for our vehicles alone (`vehicle_short`, else `short`).
    pub fn short_for(&self, vehicles: bool) -> &str {
        if vehicles && !self.vehicle_short.is_empty() { &self.vehicle_short } else { &self.short }
    }

    /// Its name with the detail `x` filled in.
    pub fn label(&self, x: &str) -> String {
        self.name.replace("{x}", x)
    }

    /// Whether it is given on `t`.
    pub fn on(&self, t: Target) -> bool {
        self.targets.contains(&t)
    }

    /// Whether a squad with the roles `roles` can receive it.
    pub fn for_roles<'a>(&self, mut roles: impl Iterator<Item = &'a str>) -> bool {
        self.roles.iter().any(|r| r == "all") || roles.any(|r| self.roles.iter().any(|o| o == r))
    }
}

/// A role's sector (design/orders.md section 4): how wide and deep a sector dragged for a squad with it is.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SectorRow {
    /// The role (`[[role]]` id).
    pub role: String,
    /// The width, degrees.
    pub arc_deg: f32,
    /// The depth, metres.
    pub depth_m: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    order: Vec<OrderRow>,
    sector: Vec<SectorRow>,
}

/// The table, in the file's order.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderTable {
    /// The rows.
    pub rows: Vec<OrderRow>,
    /// The sector by role.
    pub sectors: Vec<SectorRow>,
}

/// The table shipped with the game, built in: what the tests and a missing file read.
pub const SHIPPED: &str = include_str!("../../config/orders.toml");

impl Default for OrderTable {
    fn default() -> Self {
        Self::builtin()
    }
}

impl OrderTable {
    /// The table shipped with the game ([`SHIPPED`]).
    pub fn builtin() -> Self {
        Self::parse(SHIPPED, &[]).expect("the shipped config/orders.toml is valid")
    }

    /// Reads and checks a table: every id known and given once, every row with a target, a colour `#rrggbb`, a sector
    /// with both width (up to 360 degrees) and depth or neither, a key a letter not [`RESERVED`] and on one row only, and
    /// roles among `roles` (when not empty) or `all`.
    pub fn parse(text: &str, roles: &[&str]) -> Result<Self, String> {
        let f: File = toml::from_str(text).map_err(|e| e.to_string())?;
        let t = Self { rows: f.order, sectors: f.sector };
        for (i, sr) in t.sectors.iter().enumerate() {
            let at = |m: String| format!("sector {}: {m}", sr.role);
            if !(sr.arc_deg > 0.0 && sr.arc_deg <= 360.0 && sr.depth_m > 0.0 && sr.depth_m.is_finite()) {
                return Err(at(format!("{} degrees, {} m: both above 0, at most 360 degrees", sr.arc_deg, sr.depth_m)));
            }
            if t.sectors[..i].iter().any(|o| o.role == sr.role) || (!roles.is_empty() && !roles.contains(&sr.role.as_str())) {
                return Err(at("given twice, or no such role".into()));
            }
        }
        for (i, r) in t.rows.iter().enumerate() {
            let at = |m: String| format!("order {}: {m}", r.id);
            if !IDS.contains(&r.id.as_str()) {
                return Err(at("no such order in the game".into()));
            }
            if t.rows[..i].iter().any(|o| o.id == r.id) {
                return Err(at("given twice".into()));
            }
            if r.name.trim().is_empty() || r.short.trim().is_empty() || r.targets.is_empty() || r.roles.is_empty() {
                return Err(at("a name, a short name, a target and a role are needed".into()));
            }
            let hex = r.color.len() == 7 && r.color.starts_with('#') && r.color[1..].chars().all(|c| c.is_ascii_hexdigit());
            if !hex {
                return Err(at(format!("colour {} is not #rrggbb", r.color)));
            }
            if r.arc_deg < 0.0 || r.depth_m < 0.0 {
                return Err(at("a sector below 0".into()));
            }
            let sector = r.arc_deg > 0.0 || r.depth_m > 0.0;
            if sector && !(r.arc_deg > 0.0 && r.arc_deg <= 360.0 && r.depth_m > 0.0 && r.depth_m.is_finite()) {
                return Err(at(format!("sector {} degrees, {} m: both above 0, at most 360 degrees", r.arc_deg, r.depth_m)));
            }
            if r.mark == MarkKind::Sector && !sector {
                return Err(at("a sector mark needs a sector's width and depth".into()));
            }
            if !r.key.is_empty() {
                let letter = r.key.len() == 1 && r.key.chars().all(|c| c.is_ascii_uppercase());
                if !letter {
                    return Err(at(format!("key {} is not a letter A-Z", r.key)));
                }
                if RESERVED.contains(&r.key.as_str()) {
                    return Err(at(format!("key {} is the game's own", r.key)));
                }
                // a key on several rows only for roles apart (the roles' specials once had one)
                let apart = |o: &OrderRow| !o.roles.iter().any(|x| x == "all") && !r.roles.iter().any(|x| x == "all") && !o.roles.iter().any(|x| r.roles.contains(x));
                if t.rows[..i].iter().any(|o| o.key == r.key && !apart(o)) {
                    return Err(at(format!("key {} already taken", r.key)));
                }
            }
            if let Some(bad) = r.roles.iter().find(|x| *x != "all" && !roles.is_empty() && !roles.contains(&x.as_str())) {
                return Err(at(format!("no role {bad}")));
            }
        }
        if let Some(missing) = IDS.iter().find(|id| !t.rows.iter().any(|r| r.id == **id)) {
            return Err(format!("order {missing}: missing from the table"));
        }
        Ok(t)
    }

    /// The row of order `id` (the table has one for each of [`IDS`]).
    pub fn row(&self, id: &str) -> &OrderRow {
        self.rows.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("order {id} missing from the table"))
    }

    /// The rows given with `g` on `t`, in the table's order.
    pub fn rows_on(&self, t: Target, g: Gesture) -> impl Iterator<Item = &OrderRow> {
        self.rows.iter().filter(move |r| r.gesture == g && r.on(t))
    }

    /// The order given with `g` on `t`: the first such row.
    pub fn first(&self, t: Target, g: Gesture) -> Option<&OrderRow> {
        self.rows_on(t, g).next()
    }

    /// The sector order `row` holds for a squad with the roles `roles` (design/orders.md section 4): the width
    /// (radians) and depth (metres) of its narrowest role in the table's sectors, else the row's own.
    pub fn sector_for<'a>(&self, row: &OrderRow, roles: impl Iterator<Item = &'a str>) -> (f32, f32) {
        let mut best: Option<&SectorRow> = None;
        for r in roles {
            if let Some(sr) = self.sectors.iter().find(|x| x.role == r)
                && best.is_none_or(|b| sr.arc_deg < b.arc_deg)
            {
                best = Some(sr);
            }
        }
        best.map_or((row.arc_deg.to_radians(), row.depth_m), |b| (b.arc_deg.to_radians(), b.depth_m))
    }

    /// The order on key `key` (a letter); for a key several rows share, the first.
    pub fn by_key(&self, key: &str) -> Option<&OrderRow> {
        self.rows.iter().find(|r| !r.key.is_empty() && r.key == key)
    }

    /// The order on key `key` for a squad with the roles `roles`: the first row on that key that admits them.
    pub fn by_key_for<'a>(&self, key: &str, roles: impl Iterator<Item = &'a str> + Clone) -> Option<&OrderRow> {
        self.rows.iter().find(|r| !r.key.is_empty() && r.key == key && r.for_roles(roles.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_table_has_every_order_once() {
        let t = OrderTable::builtin();
        assert_eq!(t.rows.len(), IDS.len());
        assert_eq!(t.first(Target::Enemy, Gesture::Click).map(|r| r.id.as_str()), Some("attack"));
        let keys: Vec<(&str, &str)> = t.rows.iter().filter(|r| !r.key.is_empty()).map(|r| (r.key.as_str(), r.id.as_str())).collect();
        // interface v03 (design/interfaccia-v01.md section 6): cover, ambush and hold only from the menu
        assert_eq!(keys, [("C", "follow"), ("V", "board")], "design/interfaccia-v01.md section 6");
        // the roles' specials, one row for each of the six roles (table 3), keyless: the order menu gives them (the
        // director, 2026-12-12)
        let e: Vec<&str> = t.rows.iter().filter(|r| r.is_special()).map(|r| r.id.as_str()).collect();
        assert_eq!(e, ["supp_area", "storm_flash", "storm_nades", "overwatch", "recon", "heal", "stims", "ambush_vehicles", "charge", "charge_shaped", "rpg", "mines", "anti_mat"], "design/orders.md table 3");
        assert!(t.rows.iter().filter(|r| r.is_special()).all(|r| r.key.is_empty()), "no key for a special yet");
    }

    #[test]
    fn a_sector_is_as_wide_as_the_squads_narrowest_role() {
        let t = OrderTable::builtin();
        let row = t.row("move_watch");
        let deg = |roles: &[&str]| {
            let (a, d) = t.sector_for(row, roles.iter().copied());
            (a.to_degrees().round(), d)
        };
        assert_eq!(deg(&["rifle", "rifle"]), (90.0, 50.0));
        assert_eq!(deg(&["rifle", "mg", "scout"]), (45.0, 80.0));
        assert_eq!(deg(&["sniper", "scout"]), (30.0, 150.0));
        assert_eq!(deg(&["scout", "medic"]), (90.0, 60.0), "no role listed: the order's own");
    }

    #[test]
    fn a_row_the_game_does_not_know_or_a_missing_one_is_refused() {
        let extra = format!("{SHIPPED}\n[[order]]\nid = \"fly\"\nname = \"Vola\"\nshort = \"Vola\"\ndesc = \"\"\ncolor = \"#ffffff\"\ngesture = \"click\"\ntargets = [\"ground\"]\nroles = [\"all\"]\nvehicles = false\nkey = \"\"\narc_deg = 0.0\ndepth_m = 0.0\nmark = \"none\"\nicon = \"square\"\n");
        assert!(OrderTable::parse(&extra, &[]).unwrap_err().contains("fly"));
        let cut = SHIPPED.replace("id = \"hold\"", "id = \"attack\"");
        assert!(OrderTable::parse(&cut, &[]).is_err());
    }

    #[test]
    fn a_bad_colour_key_or_sector_is_refused() {
        let colour = SHIPPED.replacen("color = \"#b9f59a\"", "color = \"green\"", 1);
        assert!(OrderTable::parse(&colour, &[]).unwrap_err().contains("colour"));
        let key = SHIPPED.replacen("key = \"V\"", "key = \"C\"", 1);
        assert!(OrderTable::parse(&key, &[]).unwrap_err().contains("taken"));
        // the sectors by role come first in the file: the first 45 degrees is the machine gunner's
        let narrow = SHIPPED.replacen("arc_deg = 45.0", "arc_deg = 0.0", 1);
        assert!(OrderTable::parse(&narrow, &[]).unwrap_err().contains("sector mg"));
        let own = SHIPPED.replacen("key = \"V\"", "key = \"F\"", 1);
        assert!(OrderTable::parse(&own, &[]).unwrap_err().contains("game's own"), "F stays the radio");
        let sector = SHIPPED.replacen("arc_deg = 90.0", "arc_deg = 400.0", 1);
        assert!(OrderTable::parse(&sector, &[]).unwrap_err().contains("sector"));
        let role = SHIPPED.replacen("roles = [\"all\"]", "roles = [\"pilot\"]", 1);
        assert!(OrderTable::parse(&role, &["rifle", "mg", "sniper"]).unwrap_err().contains("pilot"));
    }
}
