// PROTOTYPE - NOT FOR PRODUCTION
// The material table of the voxel spike (DESIGN.md section 9), read from spike.toml.
// Ids: 0 air, 1-6 natural ground, 16 + FM index for the built materials of structs.js @fc9b0d0.
// Damage and statics fields are read from S3 and S4 on.
#![allow(dead_code)]

use serde::Deserialize;

/// Material ids used by the generator. The values live in spike.toml; these are only names for the ids,
/// checked against the table at load time (`MaterialTable::from_list`).
pub mod id {
    pub const AIR: u8 = 0;
    pub const BED: u8 = 1;
    pub const SAND: u8 = 2;
    pub const DIRT: u8 = 3;
    pub const ROCK: u8 = 4;
    pub const RED: u8 = 5;
    pub const ROAD: u8 = 6;
    /// S3.6: water as voxels.
    pub const WATER: u8 = 7;
    pub const CONC: u8 = 17;
    pub const BRICK: u8 = 18;
    pub const PLAST: u8 = 19;
    pub const WOOD: u8 = 21;
    pub const BEAM: u8 = 26;
    pub const TILE: u8 = 27;
    pub const GLASS: u8 = 34;
    pub const DECK: u8 = 36;
    pub const ASPH: u8 = 37;

    /// The names the ids above must carry in spike.toml.
    pub const NAMED: &[(u8, &str)] = &[
        (BED, "BED"), (SAND, "SAND"), (DIRT, "DIRT"), (ROCK, "ROCK"), (RED, "RED"), (ROAD, "ROAD"), (WATER, "WATER"),
        (CONC, "CONC"), (BRICK, "BRICK"), (PLAST, "PLAST"), (WOOD, "WOOD"), (BEAM, "BEAM"),
        (TILE, "TILE"), (GLASS, "GLASS"), (DECK, "DECK"), (ASPH, "ASPH"),
    ];
}

/// One material as written in spike.toml (`[[material]]`).
#[derive(Deserialize, Clone, Debug)]
pub struct MaterialDef {
    pub id: u8,
    pub name: String,
    /// sRGB colour, 0xRRGGBB.
    pub color: u32,
    /// Statics (structs.js FMW, FMC, FMM, FMS): weight, load, moment, overhang in metres. 0 for natural ground.
    #[serde(default)]
    pub weight: f32,
    #[serde(default)]
    pub load: f32,
    #[serde(default)]
    pub moment: f32,
    #[serde(default)]
    pub span_m: f32,
    /// Integrity (FMHP); 0 = never damaged (bedrock).
    pub hp: f32,
    /// Millimetres of penetration spent crossing one voxel (FMARM).
    pub armor_mm: f32,
    /// How much bullets and splinters bite it (FMSOFT).
    pub soft: f32,
    /// Blast radius multiplier (FMH, VHARD for the ground).
    pub hard: f32,
    /// Name of the material it breaks into when it collapses ("" = none).
    #[serde(default)]
    pub rubble: String,
    /// Bends rather than shatters (FMBEND).
    #[serde(default)]
    pub bend: bool,
    /// S3.6: how readily it burns (fire.js FMFIRE; 0 = never).
    #[serde(default)]
    pub burn: f32,
    /// S3.6: how readily a ground fire creeps over it (fire.js groundFuel; 0 = never).
    #[serde(default)]
    pub fuel: f32,
}

/// The table, indexed by id (256 slots, `None` where no material is defined).
pub struct MaterialTable {
    pub slots: Vec<Option<MaterialDef>>,
    /// Rubble id per material id (0 = none), resolved from the names.
    pub rubble: [u8; 256],
}

impl MaterialTable {
    /// Builds the table and checks it: unique ids, air left free, rubble names known, generator ids named right.
    pub fn from_list(list: &[MaterialDef]) -> Result<Self, String> {
        let mut slots: Vec<Option<MaterialDef>> = vec![None; 256];
        for m in list {
            if m.id == id::AIR {
                return Err(format!("material {} uses id 0, which is air", m.name));
            }
            if slots[m.id as usize].is_some() {
                return Err(format!("material id {} defined twice", m.id));
            }
            slots[m.id as usize] = Some(m.clone());
        }
        let mut rubble = [0u8; 256];
        for m in list {
            if m.rubble.is_empty() {
                continue;
            }
            let r = list
                .iter()
                .find(|o| o.name == m.rubble)
                .ok_or_else(|| format!("material {}: unknown rubble {}", m.name, m.rubble))?;
            rubble[m.id as usize] = r.id;
        }
        for &(i, name) in id::NAMED {
            match &slots[i as usize] {
                Some(m) if m.name == name => {}
                _ => return Err(format!("id {i} must be {name} in spike.toml")),
            }
        }
        Ok(Self { slots, rubble })
    }

    pub fn get(&self, i: u8) -> Option<&MaterialDef> {
        self.slots[i as usize].as_ref()
    }

    /// sRGB colour as [r, g, b]; magenta for an unknown id so it shows.
    pub fn rgb(&self, i: u8) -> [u8; 3] {
        match self.get(i) {
            Some(m) => [(m.color >> 16) as u8, (m.color >> 8) as u8, m.color as u8],
            None => [255, 0, 255],
        }
    }

    pub fn count(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> MaterialTable {
        let cfg = crate::load_config_from(&std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/spike.toml"
        )));
        MaterialTable::from_list(&cfg.material).expect("material table")
    }

    #[test]
    fn table_matches_design_section_9() {
        let t = table();
        assert_eq!(t.count(), 30, "6 natural + water + 23 built");
        assert_eq!(t.get(id::WOOD).unwrap().burn, 0.8, "fire.js FMFIRE");
        assert_eq!(t.get(id::CONC).unwrap().burn, 0.0);
        assert_eq!(t.get(id::DIRT).unwrap().fuel, 0.35, "config.js fuel_dirt");
        let conc = t.get(id::CONC).unwrap();
        assert_eq!((conc.hp, conc.armor_mm, conc.load, conc.span_m), (60.0, 60.0, 400.0, 6.0));
        let steel = t.get(38).unwrap();
        assert_eq!((steel.name.as_str(), steel.hp, steel.span_m), ("STEEL", 70.0, 12.0));
        assert_eq!(t.get(id::BED).unwrap().hp, 0.0, "bedrock never breaks");
        assert_eq!(t.get(id::DIRT).unwrap().hp, 6.0);
        assert_eq!(t.rubble[id::BRICK as usize], 25, "brick falls as RUBB");
        assert_eq!(t.rubble[id::WOOD as usize], id::BEAM);
        assert!(t.get(id::BEAM).unwrap().bend);
        assert_eq!(t.rgb(id::CONC), [0x9e, 0x96, 0x8b]);
    }

    #[test]
    fn duplicate_and_unknown_rubble_are_refused() {
        let base = MaterialDef {
            id: 40, name: "X".into(), color: 0, weight: 0.0, load: 0.0, moment: 0.0, span_m: 0.0,
            hp: 1.0, armor_mm: 1.0, soft: 0.0, hard: 1.0, rubble: String::new(), bend: false, burn: 0.0, fuel: 0.0,
        };
        let twice = vec![base.clone(), base.clone()];
        assert!(MaterialTable::from_list(&twice).is_err());
        let bad = vec![MaterialDef { rubble: "NOPE".into(), ..base }];
        assert!(MaterialTable::from_list(&bad).is_err());
    }
}
