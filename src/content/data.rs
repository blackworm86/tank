//! The game's data in `data/` (ADR-0002, docs/architecture/adr-0002-game-data-content.md): packs of named entries that
//! add up, checked against `data/schema/fields.toml`.
//!
//! - A pack is a folder of `data/` with a `pack.toml` (`id`, `depends`). They load `base` first, then each after the
//!   packs it depends on.
//! - Entry files hold `[<kind>.<id>]` tables. An id met again merges field by field; `removed = true` drops the entry.
//! - `rules/<area>.toml` hold `[<area>] key = value`; `locale/<lang>.toml` hold `"<key>" = "<text>"`.
//! - [`check`] reports unknown fields, wrong types, values outside the limits and references to entries that do not
//!   exist, each with its file, entry and field: the rules of `tools/balance/validate.py`, the editor's check.
//!
//! [`assemble`] and [`check`] work on files already read ([`SourceFile`]), so they are tested without a disk;
//! [`load`] reads a folder.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    path::Path,
};

use bevy::prelude::*;
use toml::{Table, Value};

/// The status an entry may have (ADR-0002 §2): sketched, tried in a game, balanced.
pub const STATUS: [&str; 3] = ["draft", "tested", "balanced"];

/// The fields every entry may carry besides those of its kind.
pub const COMMON: [&str; 4] = ["status", "source", "removed", "replaces"];

/// `(kind, field)` → the kind of entry it names. A list names one per item, a list of lists too.
pub const REFS: [(&str, &str, &str); 13] = [
    ("unit", "weapon", "weapon"),
    ("power", "job", "job"),
    ("unit", "coax", "weapon"),
    ("unit", "armour", "armour"),
    ("job", "unit", "unit"),
    ("job", "next", "job"),
    ("hull", "weapon", "weapon"),
    ("hull", "kit", "unit"),
    ("hull", "armour", "armour"),
    ("faction", "figure", "unit"),
    ("system", "look", "module"),
    ("system", "module", "module"),
    ("obstacle", "armour", "armour"),
];

/// The kinds whose entries need a name in the locale (`<kind>.<id>.name`), the Horde's own weapons aside.
pub const NAMED: [&str; 6] = ["unit", "weapon", "system", "hull", "faction", "round"];

/// One file of `data/`, read: its path from `data/` with `/` (`base/units.toml`) and its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFile {
    /// The path from `data/`, with `/`.
    pub rel: String,
    /// The file's text.
    pub text: String,
}

impl SourceFile {
    /// A file at `rel` holding `text`.
    ///
    /// ```
    /// let f = rustline::content::data::SourceFile::new("base/pack.toml", "id = \"base\"");
    /// assert_eq!(f.rel, "base/pack.toml");
    /// ```
    pub fn new(rel: &str, text: &str) -> Self {
        Self { rel: rel.to_owned(), text: text.to_owned() }
    }
}

/// A pack, as its `pack.toml` describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Pack {
    /// Its id (`pack.toml` `id`, else the folder's name).
    pub id: String,
    /// Its folder under `data/`.
    pub folder: String,
    /// Its version (`pack.toml` `version`), recorded by a save.
    pub version: String,
    /// The packs it loads after.
    pub depends: Vec<String>,
}

/// An entry after every pack: its fields and the file that last set them.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Its fields, merged across the packs.
    pub fields: Table,
    /// The last file that touched it, from `data/`.
    pub file: String,
}

impl Entry {
    /// A number field (an integer reads as a float too).
    pub fn num(&self, field: &str) -> Option<f64> {
        match self.fields.get(field)? {
            Value::Float(f) => Some(*f),
            Value::Integer(i) => Some(*i as f64),
            _ => None,
        }
    }

    /// A text field.
    pub fn text(&self, field: &str) -> Option<&str> {
        self.fields.get(field)?.as_str()
    }

    /// Whether the entry declares the capability `t` in `traits` (ADR-0002 §5: the rules work on capabilities, not on
    /// the entries' names).
    pub fn has_trait(&self, t: &str) -> bool {
        self.fields.get("traits").and_then(Value::as_array).is_some_and(|a| a.iter().any(|v| v.as_str() == Some(t)))
    }
}

/// Every pack added up: the entries by kind and id, the rules by area, the texts by key.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Content {
    /// The packs, in the order they loaded.
    pub packs: Vec<Pack>,
    /// `kind → id → entry`.
    pub entries: BTreeMap<String, BTreeMap<String, Entry>>,
    /// `area → key → value`.
    pub rules: BTreeMap<String, Table>,
    /// `key → text` of the locale.
    pub texts: BTreeMap<String, String>,
}

impl Content {
    /// The entry `kind.id`, if any pack has it.
    pub fn entry(&self, kind: &str, id: &str) -> Option<&Entry> {
        self.entries.get(kind)?.get(id)
    }

    /// The entries of a kind, by id.
    pub fn of_kind(&self, kind: &str) -> impl Iterator<Item = (&String, &Entry)> {
        self.entries.get(kind).into_iter().flatten()
    }

    /// A rule (`rules/<area>.toml`), if any pack sets it.
    pub fn rule(&self, area: &str, key: &str) -> Option<&Value> {
        self.rules.get(area)?.get(key)
    }

    /// A text of the locale by its key.
    pub fn text(&self, key: &str) -> Option<&str> {
        self.texts.get(key).map(String::as_str)
    }

    /// How many entries of each kind, and the rules and texts: the line the game prints when the data load.
    pub fn counts(&self) -> String {
        let mut parts: Vec<String> = self.entries.iter().map(|(k, v)| format!("{k} {}", v.len())).collect();
        parts.push(format!("regole {}", self.rules.values().map(Table::len).sum::<usize>()));
        parts.push(format!("testi {}", self.texts.len()));
        parts.join(", ")
    }
}

/// A field's type in the schema.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldType {
    /// A whole number.
    Int,
    /// A number (a whole one too).
    Float,
    /// True or false.
    Bool,
    /// A text.
    String,
    /// A list.
    List,
    /// A table.
    Table,
}

impl FieldType {
    /// Whether `v` is of this type. A boolean is never a number.
    pub fn holds(self, v: &Value) -> bool {
        matches!(
            (self, v),
            (Self::Int, Value::Integer(_))
                | (Self::Float, Value::Integer(_) | Value::Float(_))
                | (Self::Bool, Value::Boolean(_))
                | (Self::String, Value::String(_))
                | (Self::List, Value::Array(_))
                | (Self::Table, Value::Table(_))
        )
    }

    fn name(self) -> &'static str {
        match self {
            Self::Int => "int",
            Self::Float => "float",
            Self::Bool => "bool",
            Self::String => "string",
            Self::List => "list",
            Self::Table => "table",
        }
    }
}

/// One field of the schema: its type, its limits and what it means.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldSpec {
    /// Its type (`float` when the schema does not say).
    pub ty: FieldType,
    /// The lowest value allowed.
    pub min: Option<f64>,
    /// The highest value allowed.
    pub max: Option<f64>,
    /// The editor's step.
    pub step: Option<f64>,
    /// What it means.
    pub desc: String,
}

/// `data/schema/fields.toml`: `"<kind>.<field>"` and `"rules.<area>.<key>"` → [`FieldSpec`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Schema(pub BTreeMap<String, FieldSpec>);

/// What [`check`] found: errors refuse the data, warnings do not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Each error with its file, entry and field.
    pub errors: Vec<String>,
    /// Entries without a status or without a name in the locale.
    pub warnings: Vec<String>,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for e in &self.errors {
            writeln!(f, "{e}")?;
        }
        write!(f, "{} errori, {} avvisi", self.errors.len(), self.warnings.len())
    }
}

/// Every `.toml` under `data`, as [`SourceFile`]s sorted by path.
pub fn read_dir(data: &Path) -> std::io::Result<Vec<SourceFile>> {
    let mut out = Vec::new();
    let mut stack = vec![data.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir)? {
            let p = e?.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "toml") {
                let rel = p.strip_prefix(data).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                out.push(SourceFile { rel, text: std::fs::read_to_string(&p)? });
            }
        }
    }
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(out)
}

/// The pack folders in load order: `base` first, then each after what it depends on. An error for a pack that needs
/// one not in `data/`, or packs that depend on each other in a ring.
fn pack_order(found: &BTreeMap<String, Pack>) -> Result<Vec<String>, String> {
    fn visit(id: &str, found: &BTreeMap<String, Pack>, chain: &mut Vec<String>, order: &mut Vec<String>) -> Result<(), String> {
        if order.iter().any(|o| o == id) {
            return Ok(());
        }
        if chain.iter().any(|c| c == id) {
            chain.push(id.to_owned());
            return Err(format!("i pacchetti dipendono l'uno dall'altro in cerchio: {}", chain.join(" -> ")));
        }
        chain.push(id.to_owned());
        for d in &found[id].depends {
            if !found.contains_key(d) {
                return Err(format!("il pacchetto {id} richiede il pacchetto {d}, che non è in data/"));
            }
            visit(d, found, chain, order)?;
        }
        chain.pop();
        order.push(id.to_owned());
        Ok(())
    }
    let mut order = Vec::new();
    let first = found.contains_key("base").then(|| "base".to_owned());
    for id in first.into_iter().chain(found.keys().cloned()) {
        visit(&id, found, &mut Vec::new(), &mut order)?;
    }
    Ok(order)
}

/// The packs among `files`, added up in load order. The errors are files that are not valid TOML, entries that are
/// not tables, a missing pack or a ring of dependencies (then the content is empty).
pub fn assemble(files: &[SourceFile]) -> (Content, Vec<String>) {
    let mut errors = Vec::new();
    let mut found = BTreeMap::new();
    for f in files.iter().filter(|f| f.rel.matches('/').count() == 1 && f.rel.ends_with("/pack.toml")) {
        let folder = f.rel.trim_end_matches("/pack.toml").to_owned();
        let meta: Table = match toml::from_str(&f.text) {
            Ok(t) => t,
            Err(e) => {
                errors.push(format!("{}: non è TOML valido: {}", f.rel, e.message()));
                continue;
            }
        };
        let id = meta.get("id").and_then(Value::as_str).unwrap_or(&folder).to_owned();
        let version = meta.get("version").and_then(Value::as_str).unwrap_or_default().to_owned();
        let depends = meta
            .get("depends")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default();
        found.insert(id.clone(), Pack { id, folder, version, depends });
    }
    let order = match pack_order(&found) {
        Ok(o) => o,
        Err(e) => {
            errors.push(e);
            return (Content::default(), errors);
        }
    };
    let mut c = Content::default();
    for id in order {
        let pack = found[&id].clone();
        let prefix = format!("{}/", pack.folder);
        for f in files.iter().filter(|f| f.rel.starts_with(&prefix) && f.rel != format!("{prefix}pack.toml")) {
            let doc: Table = match toml::from_str(&f.text) {
                Ok(t) => t,
                Err(e) => {
                    errors.push(format!("{}: non è TOML valido: {}", f.rel, e.message()));
                    continue;
                }
            };
            let path = format!("/{}", f.rel);
            if path.contains("/locale/") {
                for (k, v) in doc {
                    match v {
                        Value::String(s) => {
                            c.texts.insert(k, s);
                        }
                        _ => errors.push(format!("{}: il testo \"{k}\" non è una stringa", f.rel)),
                    }
                }
            } else if path.contains("/rules/") {
                for (area, keys) in doc {
                    match keys {
                        Value::Table(t) => c.rules.entry(area).or_default().extend(t),
                        _ => errors.push(format!("{}: [{area}] non è una tabella", f.rel)),
                    }
                }
            } else {
                for (kind, items) in doc {
                    let Value::Table(items) = items else {
                        errors.push(format!("{}: {kind} non è una tabella di voci", f.rel));
                        continue;
                    };
                    for (id, fields) in items {
                        let Value::Table(fields) = fields else {
                            errors.push(format!("{}: [{kind}.{id}] non è una tabella", f.rel));
                            continue;
                        };
                        let of_kind = c.entries.entry(kind.clone()).or_default();
                        if fields.get("removed").and_then(Value::as_bool) == Some(true) {
                            of_kind.remove(&id);
                            continue;
                        }
                        let e = of_kind.entry(id).or_insert_with(|| Entry { fields: Table::new(), file: String::new() });
                        e.fields.extend(fields);
                        e.file = f.rel.clone();
                    }
                }
            }
        }
        c.packs.push(pack);
    }
    (c, errors)
}

/// `data/schema/fields.toml`, read.
pub fn parse_schema(text: &str) -> Result<Schema, String> {
    let doc: Table = toml::from_str(text).map_err(|e| format!("schema/fields.toml: non è TOML valido: {}", e.message()))?;
    let mut out = BTreeMap::new();
    for (path, spec) in doc {
        let Value::Table(s) = spec else { return Err(format!("schema/fields.toml: [\"{path}\"] non è una tabella")) };
        let ty = match s.get("type").and_then(Value::as_str).unwrap_or("float") {
            "int" => FieldType::Int,
            "float" => FieldType::Float,
            "bool" => FieldType::Bool,
            "string" => FieldType::String,
            "list" => FieldType::List,
            "table" => FieldType::Table,
            other => return Err(format!("schema/fields.toml: [\"{path}\"] ha il tipo sconosciuto \"{other}\"")),
        };
        let num = |k: &str| match s.get(k) {
            Some(Value::Float(f)) => Some(*f),
            Some(Value::Integer(i)) => Some(*i as f64),
            _ => None,
        };
        let desc = s.get("desc").and_then(Value::as_str).unwrap_or_default().to_owned();
        out.insert(path, FieldSpec { ty, min: num("min"), max: num("max"), step: num("step"), desc });
    }
    Ok(Schema(out))
}

/// Every name a reference field holds: one, or one per item of a list (of lists).
fn names(v: &Value) -> Vec<&str> {
    match v {
        Value::String(s) => vec![s.as_str()],
        Value::Array(a) => a.iter().flat_map(names).collect(),
        _ => Vec::new(),
    }
}

/// The value `v` at `path` against the schema: an error at `at` when the field is unknown, of another type or outside
/// its limits.
fn value_ok(schema: &Schema, path: &str, v: &Value, at: &str, errors: &mut Vec<String>) {
    let Some(s) = schema.0.get(path) else {
        errors.push(format!("{at}: campo non nello schema ({path})"));
        return;
    };
    if !s.ty.holds(v) {
        errors.push(format!("{at}: {v} non è un {}", s.ty.name()));
        return;
    }
    let n = match v {
        Value::Integer(i) => *i as f64,
        Value::Float(f) => *f,
        _ => return,
    };
    if let Some(min) = s.min.filter(|&m| n < m) {
        errors.push(format!("{at}: {v} è sotto il minimo {min}"));
    }
    if let Some(max) = s.max.filter(|&m| n > m) {
        errors.push(format!("{at}: {v} è sopra il massimo {max}"));
    }
}

/// The content against the schema (ADR-0002 §4): unknown fields, wrong types, values outside the limits, references
/// to entries that do not exist, a status that is not one of [`STATUS`]. Warnings: an entry without a status, a named
/// kind's entry without a name in the locale.
pub fn check(c: &Content, schema: &Schema) -> Report {
    let mut r = Report::default();
    let ids = |kind: &str| -> BTreeSet<&str> { c.entries.get(kind).map(|m| m.keys().map(String::as_str).collect()).unwrap_or_default() };
    for (kind, items) in &c.entries {
        for (id, e) in items {
            let at0 = format!("{} [{kind}.{id}]", e.file);
            for (k, v) in &e.fields {
                let at = format!("{at0} {k}");
                if COMMON.contains(&k.as_str()) {
                    if k == "status" && !v.as_str().is_some_and(|s| STATUS.contains(&s)) {
                        r.errors.push(format!("{at}: lo stato dev'essere draft, tested o balanced"));
                    }
                    continue;
                }
                value_ok(schema, &format!("{kind}.{k}"), v, &at, &mut r.errors);
                if let Some(&(_, _, target)) = REFS.iter().find(|(rk, rf, _)| rk == kind && rf == k) {
                    let known = ids(target);
                    for x in names(v) {
                        if !known.contains(x) {
                            r.errors.push(format!("{at}: \"{x}\" non è un {target} (manca [{target}.{x}])"));
                        }
                    }
                }
            }
            if !e.fields.contains_key("status") {
                r.warnings.push(format!("{at0}: senza stato"));
            }
            if NAMED.contains(&kind.as_str()) && !id.starts_with("horde_") && !c.texts.contains_key(&format!("{kind}.{id}.name")) {
                r.warnings.push(format!("{at0}: senza nome nella lingua (\"{kind}.{id}.name\")"));
            }
        }
    }
    for (area, keys) in &c.rules {
        for (k, v) in keys {
            value_ok(schema, &format!("rules.{area}.{k}"), v, &format!("rules/{area}.toml {k}"), &mut r.errors);
        }
    }
    r
}

/// `files` added up and checked against `schema_text`: the content and its warnings, or every error.
pub fn build(files: &[SourceFile], schema_text: &str) -> Result<(Content, Report), Report> {
    let schema = parse_schema(schema_text).map_err(|e| Report { errors: vec![e], warnings: Vec::new() })?;
    let (c, mut errors) = assemble(files);
    let mut r = check(&c, &schema);
    errors.append(&mut r.errors);
    r.errors = errors;
    if r.errors.is_empty() { Ok((c, r)) } else { Err(r) }
}

/// The folder `data` read, added up and checked against its `schema/fields.toml`.
pub fn load(data: &Path) -> Result<(Content, Report), Report> {
    let fail = |e: String| Report { errors: vec![e], warnings: Vec::new() };
    let files = read_dir(data).map_err(|e| fail(format!("non riesco a leggere {}: {e}", data.display())))?;
    let schema = files
        .iter()
        .find(|f| f.rel == "schema/fields.toml")
        .ok_or_else(|| fail(format!("manca {}/schema/fields.toml", data.display())))?
        .text
        .clone();
    build(&files, &schema)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCHEMA: &str = r#"
["weapon.damage"]
type = "float"
min = 0
max = 100
["weapon.traits"]
type = "list"
["unit.weapon"]
type = "string"
["unit.hp"]
type = "int"
min = 1
["rules.combat.k"]
type = "float"
max = 2
"#;

    fn base() -> Vec<SourceFile> {
        vec![
            SourceFile::new("base/pack.toml", "id = \"base\"\nversion = \"0.1.0\""),
            SourceFile::new("base/units.toml", "[unit.rifle]\nweapon = \"rifle\"\nhp = 30\nstatus = \"tested\""),
            SourceFile::new("base/weapons.toml", "[weapon.rifle]\ndamage = 6.0\ntraits = [\"aimed\"]\nstatus = \"tested\""),
            SourceFile::new("base/rules/combat.toml", "[combat]\nk = 1.5"),
            SourceFile::new("base/locale/it.toml", "\"unit.rifle.name\" = \"Fuciliere\"\n\"weapon.rifle.name\" = \"Fucile\""),
        ]
    }

    #[test]
    fn the_base_alone_loads_clean_with_its_entries_rules_and_texts() {
        let (c, r) = build(&base(), SCHEMA).expect("clean");
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        assert_eq!(c.entry("weapon", "rifle").and_then(|e| e.num("damage")), Some(6.0));
        assert!(c.entry("weapon", "rifle").unwrap().has_trait("aimed"));
        assert_eq!(c.rule("combat", "k").and_then(Value::as_float), Some(1.5));
        assert_eq!(c.text("unit.rifle.name"), Some("Fuciliere"));
    }

    #[test]
    fn an_expansion_merges_field_by_field_adds_new_ids_and_removes_with_removed() {
        let mut files = base();
        files.push(SourceFile::new("zeta/pack.toml", "id = \"more\"\ndepends = [\"base\"]"));
        files.push(SourceFile::new(
            "zeta/weapons.toml",
            "[weapon.rifle]\ndamage = 9.0\n[weapon.sniper]\ndamage = 20.0\nstatus = \"draft\"",
        ));
        files.push(SourceFile::new("zeta/units.toml", "[unit.rifle]\nremoved = true"));
        files.push(SourceFile::new("zeta/locale/it.toml", "\"weapon.sniper.name\" = \"Fucile di precisione\""));
        let (c, _) = build(&files, SCHEMA).expect("clean");
        let rifle = c.entry("weapon", "rifle").unwrap();
        assert_eq!(rifle.num("damage"), Some(9.0), "the expansion's damage");
        assert!(rifle.has_trait("aimed") && rifle.text("status") == Some("tested"), "the base's other fields stay");
        assert_eq!(rifle.file, "zeta/weapons.toml");
        assert!(c.entry("weapon", "sniper").is_some(), "a new id is added");
        assert!(c.entry("unit", "rifle").is_none(), "removed = true drops it");
        assert_eq!(c.packs.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["base", "more"]);
    }

    #[test]
    fn a_pack_loads_after_what_it_depends_on_whatever_its_folder_name() {
        let mut files = base();
        files.push(SourceFile::new("a_late/pack.toml", "id = \"late\"\ndepends = [\"mid\"]"));
        files.push(SourceFile::new("a_late/weapons.toml", "[weapon.rifle]\ndamage = 3.0"));
        files.push(SourceFile::new("b_mid/pack.toml", "id = \"mid\"\ndepends = [\"base\"]"));
        files.push(SourceFile::new("b_mid/weapons.toml", "[weapon.rifle]\ndamage = 2.0"));
        let (c, _) = build(&files, SCHEMA).expect("clean");
        assert_eq!(c.packs.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["base", "mid", "late"]);
        assert_eq!(c.entry("weapon", "rifle").unwrap().num("damage"), Some(3.0), "the last pack wins");
    }

    #[test]
    fn errors_name_the_file_the_entry_and_the_field() {
        let mut files = base();
        files[1] = SourceFile::new("base/units.toml", "[unit.rifle]\nweapon = \"laser\"\nhp = 0\nspeed = 3\nstatus = \"ok\"");
        files[2] = SourceFile::new("base/weapons.toml", "[weapon.rifle]\ndamage = \"lots\"\nstatus = \"tested\"");
        files[3] = SourceFile::new("base/rules/combat.toml", "[combat]\nk = 2.5");
        let r = build(&files, SCHEMA).expect_err("refused");
        let want = [
            "base/units.toml [unit.rifle] weapon: \"laser\" non è un weapon (manca [weapon.laser])",
            "base/units.toml [unit.rifle] hp: 0 è sotto il minimo 1",
            "base/units.toml [unit.rifle] speed: campo non nello schema (unit.speed)",
            "base/units.toml [unit.rifle] status: lo stato dev'essere draft, tested o balanced",
            "base/weapons.toml [weapon.rifle] damage: \"lots\" non è un float",
            "rules/combat.toml k: 2.5 è sopra il massimo 2",
        ];
        for w in want {
            assert!(r.errors.iter().any(|e| e == w), "missing «{w}» in {:#?}", r.errors);
        }
        assert_eq!(r.errors.len(), want.len(), "{:#?}", r.errors);
    }

    #[test]
    fn a_missing_pack_or_a_ring_of_packs_is_an_error() {
        let mut files = base();
        files.push(SourceFile::new("x/pack.toml", "id = \"x\"\ndepends = [\"nowhere\"]"));
        let r = build(&files, SCHEMA).expect_err("refused");
        assert_eq!(r.errors, ["il pacchetto x richiede il pacchetto nowhere, che non è in data/"]);
        let mut files = base();
        files.push(SourceFile::new("x/pack.toml", "id = \"x\"\ndepends = [\"y\"]"));
        files.push(SourceFile::new("y/pack.toml", "id = \"y\"\ndepends = [\"x\"]"));
        let r = build(&files, SCHEMA).expect_err("refused");
        assert!(r.errors[0].starts_with("i pacchetti dipendono l'uno dall'altro in cerchio"), "{:?}", r.errors);
    }

    #[test]
    fn an_entry_without_status_or_name_is_a_warning_not_an_error() {
        let mut files = base();
        files[2] = SourceFile::new("base/weapons.toml", "[weapon.rifle]\ndamage = 6.0\n[weapon.horde_claw]\ndamage = 1.0\n[weapon.bow]\ndamage = 2.0");
        let (_, r) = build(&files, SCHEMA).expect("warnings only");
        assert_eq!(
            r.warnings,
            [
                "base/weapons.toml [weapon.bow]: senza stato",
                "base/weapons.toml [weapon.bow]: senza nome nella lingua (\"weapon.bow.name\")",
                "base/weapons.toml [weapon.horde_claw]: senza stato",
                "base/weapons.toml [weapon.rifle]: senza stato",
            ]
        );
    }
}
