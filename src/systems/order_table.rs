//! The orders' table, config/orders.toml (design/orders.md, schema v1): one row per order, with its name, what it
//! does, its gesture, what it is given on, who can receive it, its key and its sector. The right click's order, the
//! menu's rows and the keys are built from it (src/presentation/squad_view.rs); [`crate::systems::orders::give`]
//! applies every order.

use serde::Deserialize;

/// Every order the code knows, by id: the table must have a row for each and no other.
pub const IDS: &[&str] = &[
    "move_cover",
    "move_watch",
    "move_quiet",
    "assault",
    "ambush",
    "supp_area",
    "escort",
    "stop_move",
    "stop_quiet",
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
];

/// The letters the game keeps for itself: driving and panning, the radio, the camera, the posture, the plan, the
/// tank's and the workshop's screens, the sound.
pub const RESERVED: &[&str] = &["W", "A", "S", "D", "F", "Q", "X", "V", "K", "O", "M"];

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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    order: Vec<OrderRow>,
}

/// The table, in the file's order.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderTable {
    /// The rows.
    pub rows: Vec<OrderRow>,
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
        let t = Self { rows: f.order };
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
                if t.rows[..i].iter().any(|o| o.key == r.key) {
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

    /// The order on key `key` (a letter).
    pub fn by_key(&self, key: &str) -> Option<&OrderRow> {
        self.rows.iter().find(|r| !r.key.is_empty() && r.key == key)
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
        assert_eq!(keys, [("C", "move_cover"), ("R", "ambush"), ("G", "follow"), ("B", "board"), ("Z", "hold")], "design/orders.md section 5");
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
        let key = SHIPPED.replacen("key = \"R\"", "key = \"C\"", 1);
        assert!(OrderTable::parse(&key, &[]).unwrap_err().contains("taken"));
        let own = SHIPPED.replacen("key = \"R\"", "key = \"F\"", 1);
        assert!(OrderTable::parse(&own, &[]).unwrap_err().contains("game's own"), "F stays the radio");
        let sector = SHIPPED.replacen("arc_deg = 90.0", "arc_deg = 400.0", 1);
        assert!(OrderTable::parse(&sector, &[]).unwrap_err().contains("sector"));
        let role = SHIPPED.replacen("roles = [\"all\"]", "roles = [\"pilot\"]", 1);
        assert!(OrderTable::parse(&role, &["rifle", "mg"]).unwrap_err().contains("pilot"));
    }
}
