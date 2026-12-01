//! The voxel materials: an id (1-255, 0 is air), a name and a colour per material, from `[[material]]` in
//! config/game.toml. Code never names an id: it asks the table for a name ([`MaterialTable::id_of`]), and the map
//! generator's materials are resolved once into [`GroundIds`].

use serde::Deserialize;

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
