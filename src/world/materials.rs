//! The voxel materials: an id (1-255, 0 is air), a name and a colour per material, from `[[material]]` in
//! config/game.toml. Code never names an id: it asks the table for a name ([`MaterialTable::id_of`]), and the map
//! generator's materials are resolved once into [`GroundIds`].

use serde::Deserialize;

use super::brickmap::VoxelKind;

/// One material as written in config/game.toml.
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct MaterialDef {
    /// Voxel id, 1-255 (0 is air).
    pub id: u8,
    /// Name the code looks it up by.
    pub name: String,
    /// Colour, sRGB 0xRRGGBB.
    pub color: u32,
    /// Integrity: the strength of hit that takes one voxel out (0: never damaged). See [`crate::world::damage`].
    #[serde(default)]
    pub hp: f32,
    /// Millimetres of penetration one voxel stops.
    #[serde(default)]
    pub armor_mm: f32,
    /// How hard bullets bite it, 0-1 (the machine gun comes later; kept so the table matches the spike's).
    #[serde(default)]
    pub soft: f32,
    /// P3: built (it stands only while the statics hold it) rather than natural ground. Water is neither: the
    /// collapses treat it as air.
    #[serde(default)]
    pub built: bool,
    /// P3 statics (js/structs.js FMW, FMC, FMM, FMS @fc9b0d0): the weight of one voxel, the load and moment it bears,
    /// and how far it reaches past its support, metres. See [`crate::world::statics`].
    #[serde(default)]
    pub weight: f32,
    /// See `weight`.
    #[serde(default)]
    pub load: f32,
    /// See `weight`.
    #[serde(default)]
    pub moment: f32,
    /// See `weight`.
    #[serde(default)]
    pub span_m: f32,
    /// P3: the material it turns into as rubble, by name (js/structs.js rubbleOf; empty: itself).
    #[serde(default)]
    pub rubble: String,
    /// P3: it bends rather than shatters; its blocks in a break are twice the side (js/structs.js FMBEND).
    #[serde(default)]
    pub bend: bool,
    /// P6 fire (js/fire.js FMFIRE): how readily a voxel of it catches and passes fire, 0-1 (0: never).
    #[serde(default)]
    pub burn: f32,
    /// P6 fire (js/fire.js groundFuel): how readily ground topped with it carries a creeping fire (0: never).
    #[serde(default)]
    pub fuel: f32,
}

/// The materials by id.
#[derive(Clone, Debug)]
pub struct MaterialTable {
    slots: Vec<Option<MaterialDef>>,
}

impl MaterialTable {
    /// Builds the table and checks it: no id 0, no id or name twice.
    ///
    /// ```
    /// use rustline::world::materials::{MaterialDef, MaterialTable};
    /// let dirt = MaterialDef { id: 3, name: "DIRT".into(), color: 0x9e6c47, ..Default::default() };
    /// let t = MaterialTable::new(&[dirt]).unwrap();
    /// assert_eq!(t.id_of("DIRT"), Some(3));
    /// ```
    pub fn new(defs: &[MaterialDef]) -> Result<Self, String> {
        let mut slots: Vec<Option<MaterialDef>> = vec![None; 256];
        for d in defs {
            if d.id == 0 {
                return Err(format!("{} uses id 0, which is air", d.name));
            }
            if slots[d.id as usize].is_some() {
                return Err(format!("id {} is used twice", d.id));
            }
            if defs.iter().filter(|o| o.name == d.name).count() > 1 {
                return Err(format!("name {} is used twice", d.name));
            }
            slots[d.id as usize] = Some(d.clone());
        }
        Ok(Self { slots })
    }

    /// The material with this id.
    pub fn get(&self, id: u8) -> Option<&MaterialDef> {
        self.slots[id as usize].as_ref()
    }

    /// The id of the material with this name.
    pub fn id_of(&self, name: &str) -> Option<u8> {
        self.slots.iter().flatten().find(|d| d.name == name).map(|d| d.id)
    }

    /// What every id is to the collapses: built, natural ground, or air-like (`water` and the ids not defined).
    pub fn kinds(&self, water: u8) -> [VoxelKind; 256] {
        std::array::from_fn(|i| match self.slots[i].as_ref() {
            None => VoxelKind::Empty,
            Some(_) if i == water as usize => VoxelKind::Empty,
            Some(d) if d.built => VoxelKind::Built,
            Some(_) => VoxelKind::Natural,
        })
    }

    /// The rubble id of every id (itself when it names none). Errors name a rubble that is not in the table.
    ///
    /// ```
    /// use rustline::world::materials::{MaterialDef, MaterialTable};
    /// let conc = MaterialDef { id: 17, name: "CONC".into(), rubble: "RUBC".into(), ..Default::default() };
    /// let rubc = MaterialDef { id: 24, name: "RUBC".into(), ..Default::default() };
    /// let r = MaterialTable::new(&[conc, rubc]).unwrap().rubble_ids().unwrap();
    /// assert_eq!((r[17], r[24]), (24, 24));
    /// ```
    pub fn rubble_ids(&self) -> Result<[u8; 256], String> {
        let mut out: [u8; 256] = std::array::from_fn(|i| i as u8);
        for d in self.slots.iter().flatten() {
            if !d.rubble.is_empty() {
                out[d.id as usize] =
                    self.id_of(&d.rubble).ok_or_else(|| format!("{} turns into rubble {}, which is not a material", d.name, d.rubble))?;
            }
        }
        Ok(out)
    }

    /// The materials that bend rather than shatter, by id.
    pub fn bends(&self) -> [bool; 256] {
        std::array::from_fn(|i| self.slots[i].as_ref().is_some_and(|d| d.bend))
    }

    /// Sets the sRGB colour of material `id` (a biome's tint, phase 9b); an id with no material is left as it is.
    pub fn set_color(&mut self, id: u8, color: u32) {
        if let Some(d) = self.slots[id as usize].as_mut() {
            d.color = color;
        }
    }

    /// B6 (phase 9e): the id of material `base` in the shade `color`, added on the first free id as a copy of it (its
    /// name `BASE~rrggbb`, everything but the colour its own) the first time a building asks for it. An error when
    /// `base` is not a material or no id is left.
    ///
    /// ```
    /// use rustline::world::materials::{MaterialDef, MaterialTable};
    /// let plast = MaterialDef { id: 3, name: "PLAST".into(), color: 0xcccccc, hp: 30.0, ..Default::default() };
    /// let mut t = MaterialTable::new(&[plast]).unwrap();
    /// let ochre = t.shade(3, 0xd9a55a).unwrap();
    /// assert_eq!(t.shade(3, 0xd9a55a).unwrap(), ochre);
    /// let d = t.get(ochre).unwrap();
    /// assert_eq!((d.name.as_str(), d.color, d.hp), ("PLAST~d9a55a", 0xd9a55a, 30.0));
    /// ```
    pub fn shade(&mut self, base: u8, color: u32) -> Result<u8, String> {
        let b = self.get(base).ok_or_else(|| format!("no material with id {base} to shade"))?.clone();
        let name = format!("{}~{color:06x}", b.name);
        if let Some(id) = self.id_of(&name) {
            return Ok(id);
        }
        let id = (1..=255u8).find(|&i| self.slots[i as usize].is_none()).ok_or_else(|| format!("no id left for {name}"))?;
        self.slots[id as usize] = Some(MaterialDef { id, name, color, ..b });
        Ok(id)
    }

    /// A variant of material `base` standing hits `k` times its integrity (a bridge's kind, design/bridge-rules.md P8):
    /// the same colour, burn and rubble, its `hp` times `k`. The same variant is shared. Errors when no id is left.
    pub fn toughen(&mut self, base: u8, k: f32) -> Result<u8, String> {
        let b = self.get(base).ok_or_else(|| format!("no material with id {base} to toughen"))?.clone();
        let name = format!("{}*{:.2}", b.name, k);
        if let Some(id) = self.id_of(&name) {
            return Ok(id);
        }
        let id = (1..=255u8).find(|&i| self.slots[i as usize].is_none()).ok_or_else(|| format!("no id left for {name}"))?;
        self.slots[id as usize] = Some(MaterialDef { id, name, hp: b.hp * k, ..b });
        Ok(id)
    }

    /// The sRGB colour of every id (magenta where no material is defined, so a missing one shows).
    pub fn colors(&self) -> [u32; 256] {
        let mut out = [0xff00ff; 256];
        for d in self.slots.iter().flatten() {
            out[d.id as usize] = d.color;
        }
        out
    }
}

/// The materials the map generator writes, resolved from the table by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroundIds {
    /// The bottom metre, never broken.
    pub bed: u8,
    /// Beaches and sandy ground.
    pub sand: u8,
    /// Soil.
    pub dirt: u8,
    /// Rock strata.
    pub rock: u8,
    /// The red bands of the strata.
    pub red: u8,
    /// Water.
    pub water: u8,
    /// A dune's soft sand (design/deserto.md D1); the sand's id where the table has no DUNE.
    pub dune: u8,
}

impl GroundIds {
    /// The names the generator needs, in the order of the fields.
    pub const NAMES: [&'static str; 6] = ["BED", "SAND", "DIRT", "ROCK", "RED", "WATER"];

    /// Looks every name up; the error names the first one missing.
    pub fn resolve(t: &MaterialTable) -> Result<Self, String> {
        let id = |name: &str| t.id_of(name).ok_or_else(|| format!("no material named {name}"));
        Ok(Self {
            bed: id("BED")?,
            sand: id("SAND")?,
            dirt: id("DIRT")?,
            rock: id("ROCK")?,
            red: id("RED")?,
            water: id("WATER")?,
            dune: t.id_of("DUNE").map_or_else(|| id("SAND"), Ok)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(id: u8, name: &str) -> MaterialDef {
        MaterialDef { id, name: name.into(), color: 0x123456, ..Default::default() }
    }

    #[test]
    fn id_zero_is_refused() {
        assert!(MaterialTable::new(&[def(0, "AIR")]).unwrap_err().contains("air"));
    }

    #[test]
    fn an_id_or_a_name_used_twice_is_refused() {
        assert!(MaterialTable::new(&[def(1, "A"), def(1, "B")]).is_err());
        assert!(MaterialTable::new(&[def(1, "A"), def(2, "A")]).is_err());
    }

    #[test]
    fn the_ground_names_resolve_or_name_the_missing_one() {
        let all: Vec<MaterialDef> = GroundIds::NAMES.iter().enumerate().map(|(i, n)| def(i as u8 + 1, n)).collect();
        let g = GroundIds::resolve(&MaterialTable::new(&all).unwrap()).unwrap();
        assert_eq!((g.bed, g.water), (1, 6));
        let err = GroundIds::resolve(&MaterialTable::new(&all[..5]).unwrap()).unwrap_err();
        assert!(err.contains("WATER"), "{err}");
    }

    #[test]
    fn an_undefined_id_shows_magenta() {
        let t = MaterialTable::new(&[def(5, "X")]).unwrap();
        let c = t.colors();
        assert_eq!((c[5], c[6]), (0x123456, 0xff00ff));
    }
}
