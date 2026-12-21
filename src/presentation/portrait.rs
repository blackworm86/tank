//! The soldiers' portraits (design/ritratti.md): from a soldier's face seed, a head and its pieces chosen by the
//! weights and exclusions of `config/ritratti.toml`, composed with his wounds into the faces he can make, and the
//! face his state calls for, as Doom's status-bar face (§7).
//!
//! The pieces are the kit of `tools/ritratti/kit.py` (`assets/ui/ritratti/kit.json` and `kit.rgba`): heads, pieces,
//! wounds and each head's expression patches, 40 x 71 on the director's test portrait's framing (eyes row 32, mouth
//! 45). A head without its expression patches gets the game's own: lids down, pupils moved, the mouth opened; the
//! other expressions stay neutral until drawn.
//!
//! The logic ([`Kit`], [`PortraitCfg`], [`choose`], [`compose`], [`pick_frame`], [`contact_sheet`]) is plain Rust.
//! In the game ([`Faces`], [`prepare_faces`]) each soldier's [`FRAMES`] faces are composed **once** into one picture
//! (frames side by side) and kept; they are composed again only when his wounds change degree. The squad card shows
//! rows `card_top`.. of the same picture.

use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use serde::{Deserialize, Serialize};

/// A portrait's width, pixels.
pub const W: usize = 40;
/// A portrait's height, pixels (the detail card's).
pub const H: usize = 71;
/// A frame's height: one row more than the portrait, so breathing can show it a pixel up.
pub const FH: usize = H + 1;
/// The squad card's portrait height.
pub const CARD_H: usize = 44;
/// The faces of a composed portrait, side by side ([`Frame`]).
pub const FRAMES: usize = 10;

/// One face of a composed portrait (design/ritratti.md §7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Frame {
    /// Neutral, looking ahead.
    Still = 0,
    /// Looking to the left.
    LookLeft = 1,
    /// Looking to the right.
    LookRight = 2,
    /// Eyes closed (a blink).
    Closed = 3,
    /// Pain (hit).
    Pain = 4,
    /// A shout (firing).
    Scream = 5,
    /// A grin (a kill, a promotion).
    Grin = 6,
    /// Fear (suppressed, morale broken).
    Fear = 7,
    /// Speaking on the radio: the mouth open, lighter than the shout when it has its own picture.
    Talk = 8,
    /// Fallen: eyes closed, greyed.
    Fallen = 9,
}

impl Frame {
    /// Every face, in the picture's order.
    pub const ALL: [Frame; FRAMES] = [
        Frame::Still,
        Frame::LookLeft,
        Frame::LookRight,
        Frame::Closed,
        Frame::Pain,
        Frame::Scream,
        Frame::Grin,
        Frame::Fear,
        Frame::Talk,
        Frame::Fallen,
    ];

    /// The expression patch it uses (the kit's names: sx, dx, chiusi, dolore, urlo, ghigno, paura); none for neutral.
    pub fn expr(self) -> Option<&'static str> {
        Some(match self {
            Frame::Still => return None,
            Frame::LookLeft => "sx",
            Frame::LookRight => "dx",
            Frame::Closed | Frame::Fallen => "chiusi",
            Frame::Pain => "dolore",
            Frame::Scream | Frame::Talk => "urlo",
            Frame::Grin => "ghigno",
            Frame::Fear => "paura",
        })
    }
}

// ------------------------------------------------------------------------------------------------------ the kit
/// Where a piece goes, from the bottom up (design/ritratti.md §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layer {
    /// A base head: shirt, neck, face, skin.
    Head,
    /// Scars, burns, dirt, tattoos.
    Mark,
    /// The wounds, by health (G1-G4).
    Wound,
    /// A head's expression: its eyes, brows and mouth changed.
    Expression,
    /// Beards and moustaches.
    Beard,
    /// Hair.
    Hair,
    /// Glasses and face covers.
    Face,
    /// Helmets, caps, bandanas.
    Headgear,
}

impl Layer {
    /// Whether its pieces are drawn on each skull and fit only heads of that skull (headgear and hair, which sit on
    /// the skull's outline); the others are drawn once on the face (design/ritratti.md §3).
    ///
    /// ```
    /// use rustline::presentation::portrait::Layer;
    /// assert!(Layer::Hair.fits_skull() && !Layer::Beard.fits_skull());
    /// ```
    pub fn fits_skull(self) -> bool {
        matches!(self, Layer::Hair | Layer::Headgear)
    }
}

/// How a piece is put on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Drawn over what is under it, by its alpha.
    Paint,
    /// A grey picture darkening (under 128) or lightening (over 128) the skin under it.
    Shade,
}

/// One head or piece of the kit (`kit.json`).
#[derive(Clone, Debug, Deserialize)]
pub struct KitItem {
    /// Its code in the prompts' tables (F01, A1, F2 ...); an expression's is its head's.
    pub code: String,
    /// Its layer.
    pub layer: Layer,
    /// How it is put on.
    pub mode: Mode,
    /// The skull it fits: medio or largo (the director dropped the narrow skull, design/ritratti.md §3).
    pub skull: String,
    /// A head's sex, "F" or "M".
    #[serde(default)]
    pub sex: Option<String>,
    /// A head's age: young, adult, old.
    #[serde(default)]
    pub age: Option<String>,
    /// A head's build: thin, average, heavy.
    #[serde(default)]
    pub build: Option<String>,
    /// An expression's name (sx, dx, chiusi, dolore, urlo, ghigno, paura); also a beard's drawing for that face
    /// (the neutral beard has none).
    #[serde(default)]
    pub expr: Option<String>,
    /// Drawn medium brown, recoloured on a hair colour's ramp.
    #[serde(default)]
    pub recolor: bool,
    /// A headgear's brim row as cut (kit.py); [`compose`] measures its own on the headgear put on the head.
    #[serde(default)]
    pub brim: Option<usize>,
    /// Drawn by code until the director's piece comes.
    #[serde(default)]
    pub provisional: bool,
    /// Drawn on its skull's mannequin and carried onto each head by [`fit`] (hair, headgear, beards).
    #[serde(default)]
    pub fit: bool,
    /// A head's marks, measured on its picture: where the fitted pieces are carried to.
    #[serde(default)]
    pub frame: Option<HeadFrame>,
}

/// A head's (or a mannequin's) marks, measured by kit.py on its picture (design/ritratti.md §8).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct HeadFrame {
    /// The skull's top row.
    pub top: usize,
    /// The brows' row (none on a mannequin): a headgear is raised above it.
    #[serde(default)]
    pub brow: Option<usize>,
    /// The chin's row.
    pub chin: usize,
    /// Each row's left and right edge of the head (`H` rows).
    pub edges: Vec<[i32; 2]>,
}

#[derive(Deserialize)]
struct KitFile {
    w: usize,
    h: usize,
    #[serde(default)]
    mannequins: HashMap<String, HeadFrame>,
    items: Vec<KitItem>,
}

/// The heads and pieces, their pixels RGBA, `W` x `H` each in the items' order.
#[derive(Clone, Debug)]
pub struct Kit {
    /// What each picture is.
    pub items: Vec<KitItem>,
    /// Each skull's mannequin's marks, the pieces were drawn on: what [`fit`] carries them from.
    pub mannequins: HashMap<String, HeadFrame>,
    pixels: Vec<u8>,
}

/// The kit shipped with the game, built in.
pub const SHIPPED_KIT: (&str, &[u8]) =
    (include_str!("../../assets/ui/ritratti/kit.json"), include_bytes!("../../assets/ui/ritratti/kit.rgba"));

static KIT: LazyLock<Kit> = LazyLock::new(|| Kit::parse(SHIPPED_KIT.0, SHIPPED_KIT.1).expect("the shipped portrait kit is valid"));

impl Kit {
    /// The kit shipped with the game ([`SHIPPED_KIT`]).
    pub fn builtin() -> &'static Kit {
        &KIT
    }

    /// Reads a kit: its JSON and its pictures' bytes. Errors: another size, bytes not matching the items, no heads.
    pub fn parse(json: &str, rgba: &[u8]) -> Result<Self, String> {
        let f: KitFile = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if (f.w, f.h) != (W, H) {
            return Err(format!("il kit è {} x {}, non {W} x {H}", f.w, f.h));
        }
        if rgba.len() != f.items.len() * W * H * 4 {
            return Err(format!("il kit ha {} byte per {} pezzi", rgba.len(), f.items.len()));
        }
        if !f.items.iter().any(|i| i.layer == Layer::Head) {
            return Err("il kit non ha teste".into());
        }
        let frames = f.items.iter().filter_map(|i| i.frame.as_ref()).chain(f.mannequins.values());
        if frames.into_iter().any(|fr| fr.edges.len() != H || fr.top >= H || fr.chin >= H) {
            return Err(format!("un contorno di testa non ha {H} righe"));
        }
        Ok(Self { items: f.items, mannequins: f.mannequins, pixels: rgba.to_vec() })
    }

    /// Picture `i`'s pixel at (x, y).
    pub fn px(&self, i: usize, x: usize, y: usize) -> [u8; 4] {
        let o = ((i * H + y) * W + x) * 4;
        [self.pixels[o], self.pixels[o + 1], self.pixels[o + 2], self.pixels[o + 3]]
    }

    /// The index of the piece with code `code` on skull `skull` (a beard's neutral drawing).
    pub fn find(&self, code: &str, skull: &str) -> Option<usize> {
        self.items.iter().position(|i| i.code == code && i.skull == skull && i.layer != Layer::Expression && i.expr.is_none())
    }

    /// The drawing of beard `beard` (its neutral one) for the face of expression `expr`: the beard follows the
    /// mouth; the neutral one when that face has none.
    pub fn beard_for(&self, beard: usize, expr: Option<&str>) -> usize {
        let code = &self.items[beard].code;
        expr.and_then(|e| self.items.iter().position(|i| i.layer == Layer::Beard && &i.code == code && i.expr.as_deref() == Some(e)))
            .unwrap_or(beard)
    }

    /// Head `head`'s expression patch `expr`, if drawn.
    pub fn expression(&self, head: &str, expr: &str) -> Option<usize> {
        self.items.iter().position(|i| i.layer == Layer::Expression && i.code == head && i.expr.as_deref() == Some(expr))
    }

    /// Wound degree `n` (1-4): the one on `skull`, else any.
    pub fn wound(&self, n: u8, skull: &str) -> Option<usize> {
        let code = format!("G{n}");
        let of = |i: &KitItem| i.layer == Layer::Wound && i.code == code;
        self.items.iter().position(|i| of(i) && i.skull == skull).or_else(|| self.items.iter().position(of))
    }
}

// --------------------------------------------------------------------------------------------------- the config
/// A piece's weight for women and men.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct SexWeight {
    /// For women.
    pub f: f32,
    /// For men.
    pub m: f32,
}

/// How often things come (`[pick]`).
#[derive(Clone, Debug, Deserialize)]
pub struct Pick {
    /// The share of women.
    pub female: f32,
    /// Weights of the heads' ages (young, adult, old).
    pub age: HashMap<String, f32>,
    /// Weights of the heads' builds (thin, average, heavy).
    pub build: HashMap<String, f32>,
    /// Chance of a headgear.
    pub headgear: f32,
    /// Chance of a beard, men only.
    pub beard: f32,
    /// Chance of glasses or a face cover.
    pub face: f32,
    /// Chance of a mark.
    pub mark: f32,
    /// Chance of the skin a tone lighter or darker.
    pub skin_shift: f32,
    /// How much one tone changes the skin's light (0.1: 10%).
    pub skin_step: f32,
}

/// A hair colour (`[[hair]]`).
#[derive(Clone, Debug, Deserialize)]
pub struct HairColor {
    /// Its name.
    pub name: String,
    /// Its weight.
    pub w: f32,
    /// Its weight for the old.
    pub old: f32,
    /// Its ramp, darkest first, `#rrggbb`.
    pub ramp: Vec<String>,
}

/// The fixed rows and columns (`[anchors]`), first and last included.
#[derive(Clone, Debug, Deserialize)]
pub struct Anchors {
    /// The two eyes' columns.
    pub eyes_x: Vec<[usize; 2]>,
    /// The eyes' rows: the first becomes lid, the second lashes.
    pub eye_rows: [usize; 2],
    /// The row of skin under the eyes the lids are taken from.
    pub lid_from: usize,
    /// The mouth's columns.
    pub mouth_x: [usize; 2],
    /// The open mouth's rows.
    pub mouth_rows: [usize; 2],
    /// The squad card's first row.
    pub card_top: usize,
    /// The columns over which a headgear's brim hides the hair (its lowest row above the eyes there).
    pub brim_x: [usize; 2],
}

/// When the wounds show (`[wounds]`).
#[derive(Clone, Debug, Deserialize)]
pub struct Wounds {
    /// The shares of full health under which G1, G2, G3, G4 show, falling.
    pub below: Vec<f32>,
}

/// The faces' timings and thresholds (`[anim]`), seconds.
#[derive(Clone, Debug, Deserialize)]
pub struct Anim {
    /// Breathing's period.
    pub breath_s: f32,
    /// A blink comes every this much, from-to.
    pub blink_every_s: [f32; 2],
    /// A blink lasts.
    pub blink_s: f32,
    /// The glance changes every this much, from-to.
    pub glance_every_s: [f32; 2],
    /// Speaking lasts after a radio line of his squad.
    pub talk_s: f32,
    /// Mouth openings a second.
    pub talk_hz: f32,
    /// Pain, the head moved and the red flash, after a hit.
    pub hit_s: f32,
    /// The shout after his last shot.
    pub fire_s: f32,
    /// The grin after a kill or a promotion.
    pub grin_s: f32,
    /// The least experience gained at once that is a kill.
    pub kill_xp: f32,
    /// Fear from this suppression (0-100) ...
    pub fear_sup: f32,
    /// ... or under this share of his morale's most.
    pub fear_morale: f32,
    /// A fallen soldier's colour left (0 grey).
    pub fallen_color: f32,
}

/// `config/ritratti.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortraitCfg {
    /// How often things come.
    pub pick: Pick,
    /// Pieces' weights by sex; a piece not named weighs 1.
    #[serde(default)]
    pub weights: HashMap<String, SexWeight>,
    /// Pairs of codes that never go together.
    #[serde(default)]
    pub exclude: Vec<[String; 2]>,
    /// The hair colours.
    pub hair: Vec<HairColor>,
    /// The fixed rows and columns.
    pub anchors: Anchors,
    /// When the wounds show.
    pub wounds: Wounds,
    /// The faces' timings.
    pub anim: Anim,
}

/// The values shipped with the game, built in.
pub const SHIPPED_CFG: &str = include_str!("../../config/ritratti.toml");

static CFG: LazyLock<PortraitCfg> = LazyLock::new(|| PortraitCfg::parse(SHIPPED_CFG).expect("the shipped config/ritratti.toml is valid"));

impl PortraitCfg {
    /// The values shipped with the game ([`SHIPPED_CFG`]).
    pub fn builtin() -> &'static PortraitCfg {
        &CFG
    }

    /// Reads and checks the values: shares in 0-1, at least one hair colour, ramps of `#rrggbb`, four wound
    /// thresholds falling.
    pub fn parse(text: &str) -> Result<Self, String> {
        let c: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        let p = &c.pick;
        for (n, v) in [("female", p.female), ("headgear", p.headgear), ("beard", p.beard), ("face", p.face), ("mark", p.mark), ("skin_shift", p.skin_shift)] {
            if !(0.0..=1.0).contains(&v) {
                return Err(format!("[pick] {n} deve stare tra 0 e 1"));
            }
        }
        if c.hair.is_empty() {
            return Err("manca almeno un [[hair]]".into());
        }
        for h in &c.hair {
            if h.ramp.is_empty() || h.ramp.iter().any(|s| rgb(s).is_none()) {
                return Err(format!("[[hair]] {}: la scala vuole colori #rrggbb", h.name));
            }
        }
        let b = &c.wounds.below;
        if b.len() != 4 || b.windows(2).any(|w| w[1] >= w[0]) {
            return Err("[wounds] below vuole quattro soglie decrescenti".into());
        }
        Ok(c)
    }

    /// A piece's weight for a sex (`female`).
    pub fn weight(&self, code: &str, female: bool) -> f32 {
        self.weights.get(code).map_or(1.0, |w| if female { w.f } else { w.m })
    }

    /// Whether `a` and `b` never go together.
    pub fn excluded(&self, a: &str, b: &str) -> bool {
        self.exclude.iter().any(|[x, y]| (x == a && y == b) || (x == b && y == a))
    }

    /// The wounds' degree (0 none, 1-4) at `share` of full health.
    ///
    /// ```
    /// use rustline::presentation::portrait::PortraitCfg;
    /// let c = PortraitCfg::builtin();
    /// assert_eq!([1.0, 0.7, 0.4, 0.2, 0.05].map(|s| c.wound_level(s)), [0, 1, 2, 3, 4]);
    /// ```
    pub fn wound_level(&self, share: f32) -> u8 {
        self.wounds.below.iter().filter(|b| share < **b).count() as u8
    }
}

/// `#rrggbb` as bytes.
fn rgb(s: &str) -> Option<[u8; 3]> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

// ------------------------------------------------------------------------------------------------- the choice
/// A small seeded generator (SplitMix64): the same seed, the same draws.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// A generator from `seed`.
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// The next 64 bits.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number in 0-1.
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// An index drawn by `weights` (none if they are all 0).
    pub fn weighted(&mut self, weights: &[f32]) -> Option<usize> {
        let total: f32 = weights.iter().map(|w| w.max(0.0)).sum();
        if total <= 0.0 {
            return None;
        }
        let mut r = self.unit() * total;
        for (i, w) in weights.iter().enumerate() {
            r -= w.max(0.0);
            if r < 0.0 {
                return Some(i);
            }
        }
        weights.iter().rposition(|w| *w > 0.0)
    }
}

/// A face seed from a few numbers (FNV-1a over their bytes): a soldier's place when he is made, or his name.
///
/// ```
/// use rustline::presentation::portrait::face_seed;
/// assert_eq!(face_seed(&[1, 2]), face_seed(&[1, 2]));
/// assert_ne!(face_seed(&[1, 2]), face_seed(&[2, 1]));
/// ```
pub fn face_seed(parts: &[u64]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for b in p.to_le_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

/// A face seed from a name: the same name, the same face.
///
/// ```
/// use rustline::presentation::portrait::face_of_name;
/// assert_eq!(face_of_name("Rossi"), face_of_name("Rossi"));
/// assert_ne!(face_of_name("Rossi"), face_of_name("Bianchi"));
/// ```
pub fn face_of_name(name: &str) -> u64 {
    face_seed(&name.bytes().map(u64::from).collect::<Vec<_>>())
}

/// The seed a portrait is drawn from: soldier `seed` in the campaign of seed `salt` (0: no campaign, the seed as it
/// is). A man's seed comes from his place on the field, the same in every campaign; the campaign's own seed, kept in
/// its save, makes each new campaign's men look different and a saved one's look the same again.
///
/// ```
/// use rustline::presentation::portrait::salted;
/// assert_eq!(salted(7, 0), 7);
/// assert_eq!(salted(7, 3), salted(7, 3));
/// assert_ne!(salted(7, 3), salted(7, 4));
/// ```
pub fn salted(seed: u64, salt: u64) -> u64 {
    if salt == 0 { seed } else { face_seed(&[salt, seed]) }
}

/// What a soldier's portrait is made of: indices in the [`Kit`] and the colours.
#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    /// The head.
    pub head: usize,
    /// The skin a tone darker (-1), lighter (1) or as it is.
    pub skin: i8,
    /// The hair (none: the head's own shaved hair).
    pub hair: Option<usize>,
    /// The hair colour, in `[[hair]]`.
    pub hair_color: usize,
    /// The beard.
    pub beard: Option<usize>,
    /// Glasses or a face cover.
    pub face: Option<usize>,
    /// A mark.
    pub mark: Option<usize>,
    /// The headgear.
    pub headgear: Option<usize>,
    /// When in his blinking cycle he starts (0-1), and how many seconds the cycle lasts.
    pub blink_phase: f32,
    /// See `blink_phase`.
    pub blink_every: f32,
    /// How many seconds his glance holds.
    pub glance_every: f32,
}

impl Recipe {
    /// The pieces put on the head, bottom up.
    pub fn pieces(&self) -> impl Iterator<Item = usize> + '_ {
        [self.mark, self.beard, self.hair, self.face, self.headgear].into_iter().flatten()
    }
}

/// The recipe of the face seed `seed` (design/ritratti.md §6): a head by sex, age and build, then a headgear, hair,
/// a beard (men), glasses, a mark, by its weight, never with one it is excluded with. Headgear and hair are those of
/// the head's skull ([`Layer::fits_skull`]); beards, glasses and marks are drawn once, on the face, for every head.
///
/// ```
/// use rustline::presentation::portrait::{Kit, PortraitCfg, choose};
/// let (kit, cfg) = (Kit::builtin(), PortraitCfg::builtin());
/// assert_eq!(choose(9, kit, cfg), choose(9, kit, cfg));
/// ```
pub fn choose(seed: u64, kit: &Kit, cfg: &PortraitCfg) -> Recipe {
    let mut rng = Rng::new(seed);
    let p = &cfg.pick;
    let female = rng.unit() < p.female;
    let sex = if female { "F" } else { "M" };
    let heads: Vec<usize> = (0..kit.items.len()).filter(|&i| kit.items[i].layer == Layer::Head).collect();
    let of_sex: Vec<usize> = heads.iter().copied().filter(|&i| kit.items[i].sex.as_deref() == Some(sex)).collect();
    let pool = if of_sex.is_empty() { &heads } else { &of_sex };
    let w: Vec<f32> = pool
        .iter()
        .map(|&i| {
            let it = &kit.items[i];
            let a = it.age.as_deref().and_then(|a| p.age.get(a)).copied().unwrap_or(1.0);
            let b = it.build.as_deref().and_then(|b| p.build.get(b)).copied().unwrap_or(1.0);
            a * b
        })
        .collect();
    let head = pool[rng.weighted(&w).unwrap_or(0)];
    let h = &kit.items[head];
    let female = h.sex.as_deref() == Some("F");
    let old = h.age.as_deref() == Some("old");
    let mut chosen: Vec<usize> = Vec::new();
    // one piece of `layer` with chance `chance`, by weight, on the head's skull, not excluded by those chosen
    let mut pick = |rng: &mut Rng, layer: Layer, chance: f32, none_w: f32| -> Option<usize> {
        let roll = rng.unit();
        let cands: Vec<usize> = (0..kit.items.len())
            .filter(|&i| {
                let it = &kit.items[i];
                it.layer == layer
                    && it.expr.is_none()
                    && (!layer.fits_skull() || it.skull == h.skull)
                    && !chosen.iter().any(|&c| cfg.excluded(&kit.items[c].code, &it.code))
            })
            .collect();
        if roll >= chance || cands.is_empty() {
            return None;
        }
        let mut w: Vec<f32> = cands.iter().map(|&i| cfg.weight(&kit.items[i].code, female)).collect();
        w.push(none_w);
        let k = rng.weighted(&w)?;
        let got = cands.get(k).copied();
        if let Some(g) = got {
            chosen.push(g);
        }
        got
    };
    let headgear = pick(&mut rng, Layer::Headgear, p.headgear, 0.0);
    let hair = pick(&mut rng, Layer::Hair, 1.0, 1.0);
    let beard = if female { None } else { pick(&mut rng, Layer::Beard, p.beard, 0.0) };
    let face = pick(&mut rng, Layer::Face, p.face, 0.0);
    let mark = pick(&mut rng, Layer::Mark, p.mark, 0.0);
    let hw: Vec<f32> = cfg.hair.iter().map(|c| if old { c.old } else { c.w }).collect();
    let hair_color = rng.weighted(&hw).unwrap_or(0);
    let skin = if rng.unit() < p.skin_shift { if rng.unit() < 0.5 { -1 } else { 1 } } else { 0 };
    let [a, b] = cfg.anim.blink_every_s;
    let blink_every = a + (b - a) * rng.unit();
    let blink_phase = rng.unit();
    let [a, b] = cfg.anim.glance_every_s;
    let glance_every = a + (b - a) * rng.unit();
    Recipe { head, skin, hair, hair_color, beard, face, mark, headgear, blink_phase, blink_every, glance_every }
}

// ---------------------------------------------------------------------------------------------- the composition
/// A composed portrait: its [`FRAMES`] faces of `W` x [`FH`] side by side, RGBA.
#[derive(Clone, Debug, PartialEq)]
pub struct Composed {
    /// The pixels, rows of `W * FRAMES`.
    pub rgba: Vec<u8>,
}

impl Composed {
    /// The width of the whole picture.
    pub const WIDTH: usize = W * FRAMES;

    /// Face `f`'s pixel at (x, y).
    pub fn px(&self, f: Frame, x: usize, y: usize) -> [u8; 4] {
        let o = (y * Self::WIDTH + f as usize * W + x) * 4;
        [self.rgba[o], self.rgba[o + 1], self.rgba[o + 2], self.rgba[o + 3]]
    }

    /// Face `f`, the detail card's 40 x 71, RGBA.
    pub fn detail(&self, f: Frame) -> Vec<u8> {
        (0..H).flat_map(|y| (0..W).flat_map(move |x| self.px(f, x, y))).collect()
    }

    /// Face `f`, the squad card's 40 x 44 (rows `top`..), RGBA.
    pub fn card(&self, f: Frame, top: usize) -> Vec<u8> {
        (top..top + CARD_H).flat_map(|y| (0..W).flat_map(move |x| self.px(f, x, y))).collect()
    }
}

type Pic = Vec<[u8; 4]>;

/// Whether a colour is skin (warm: red over green over blue, not the shirt's olive).
///
/// ```
/// use rustline::presentation::portrait::is_skin;
/// assert!(is_skin([200, 150, 120, 255]) && is_skin([80, 50, 35, 255]));
/// assert!(!is_skin([98, 88, 64, 255]), "the shirt's olive");
/// ```
pub fn is_skin(c: [u8; 4]) -> bool {
    let [r, g, b, a] = c.map(i32::from);
    a > 0 && r - g >= 14 && r - b >= 28 && g >= b - 6
}

fn light(c: [u8; 4], k: f32) -> [u8; 4] {
    let f = |v: u8| (f32::from(v) * k).round().clamp(0.0, 255.0) as u8;
    [f(c[0]), f(c[1]), f(c[2]), c[3]]
}

fn luma(c: [u8; 4]) -> u32 {
    (u32::from(c[0]) * 3 + u32::from(c[1]) * 6 + u32::from(c[2])) / 10
}

/// `top` over `under` by `top`'s alpha.
fn over(under: [u8; 4], top: [u8; 4]) -> [u8; 4] {
    let a = u32::from(top[3]);
    if a == 255 {
        return top;
    }
    let mix = |t: u8, u: u8| ((u32::from(t) * a + u32::from(u) * (255 - a)) / 255) as u8;
    [mix(top[0], under[0]), mix(top[1], under[1]), mix(top[2], under[2]), under[3].max(top[3])]
}

/// A recoloured hair pixel: its brightness picks a step of `ramp`.
fn recolor(c: [u8; 4], ramp: &[[u8; 3]]) -> [u8; 4] {
    let k = match luma(c) {
        0..45 => 0,
        45..70 => 1,
        70..100 => 2,
        100..135 => 3,
        _ => 4,
    };
    let [r, g, b] = ramp[k.min(ramp.len() - 1)];
    [r, g, b, c[3]]
}

/// Piece `i` carried from its mannequin `m` onto the head of frame `h` (design/ritratti.md §8): each row of the head
/// takes the mannequin's row its marks match (the skull's top, the eyes' row, the mouth's row, the chin, linearly
/// between them), and each pixel the one at the same place between the mannequin's edges and the middle (a pixel
/// outside the edges keeps its distance from them). Gemini drew the heads wider than the mannequins and their chins
/// lower: pieces fitted to the mannequin floated off the head (the director's reports of 21 December). The test
/// bench's `fit` (tools/ritratti/banco/ritratto.js) is the same, f64 for f64.
///
/// ```
/// use rustline::presentation::portrait::{Kit, PortraitCfg, Layer, fit, W, H};
/// let (kit, cfg) = (Kit::builtin(), PortraitCfg::builtin());
/// let g = kit.items.iter().position(|i| i.layer == Layer::Headgear && i.fit).unwrap();
/// let m = &kit.mannequins[&kit.items[g].skull];
/// let same = fit(kit, g, m, m, &cfg.anchors);
/// assert!((0..W * H).all(|k| same[k] == kit.px(g, k % W, k / W)), "on its own mannequin a piece stays as drawn");
/// ```
pub fn fit(kit: &Kit, i: usize, h: &HeadFrame, m: &HeadFrame, a: &Anchors) -> Vec<[u8; 4]> {
    let rows = |f: &HeadFrame| [0, f.top, a.eye_rows[1], a.mouth_rows[0], f.chin, H - 1].map(|v| v as i64);
    let (t, s) = (rows(h), rows(m));
    let c = (W as f64 - 1.0) / 2.0;
    let mut out = Vec::with_capacity(W * H);
    for y in 0..H as i64 {
        let mut k = 0;
        while k < t.len() - 2 && y > t[k + 1] {
            k += 1;
        }
        let sy = if t[k + 1] > t[k] { s[k] as f64 + ((y - t[k]) * (s[k + 1] - s[k])) as f64 / (t[k + 1] - t[k]) as f64 } else { s[k] as f64 };
        let syi = ((sy + 0.5).floor() as i64).clamp(0, H as i64 - 1) as usize;
        let [hl, hr] = h.edges[y as usize].map(f64::from);
        let [ml, mr] = m.edges[syi].map(f64::from);
        for x in 0..W {
            let x = x as f64;
            let sx = if x < c {
                if x >= hl && hl < c { c - ((c - x) * (c - ml)) / (c - hl) } else { x + (ml - hl) }
            } else if x <= hr && hr > c {
                c + ((x - c) * (mr - c)) / (hr - c)
            } else {
                x + (mr - hr)
            };
            let sxi = (sx + 0.5).floor() as i64;
            out.push(if (0..W as i64).contains(&sxi) { kit.px(i, sxi as usize, syi) } else { [0; 4] });
        }
    }
    out
}

/// The portrait of recipe `r` with wounds of degree `wound` (0-4), every face (design/ritratti.md §4, §7): the head
/// with its skin tone, marks and wounds on the skin; the face's expression (its patch, else the game's own lids,
/// pupils and mouth); the beard, under the open mouth; hair (hidden above a headgear's brim), glasses, headgear.
///
/// ```
/// use rustline::presentation::portrait::{Kit, PortraitCfg, choose, compose, Composed, FH};
/// let (kit, cfg) = (Kit::builtin(), PortraitCfg::builtin());
/// let c = compose(&choose(5, kit, cfg), 0, kit, cfg);
/// assert_eq!(c.rgba.len(), Composed::WIDTH * FH * 4);
/// ```
pub fn compose(r: &Recipe, wound: u8, kit: &Kit, cfg: &PortraitCfg) -> Composed {
    let a = &cfg.anchors;
    let at = |x: usize, y: usize| y * W + x;
    let head = &kit.items[r.head];
    let mut base: Pic = (0..H).flat_map(|y| (0..W).map(move |x| (x, y))).map(|(x, y)| kit.px(r.head, x, y)).collect();
    let skin: Vec<bool> = base.iter().map(|&c| is_skin(c)).collect();
    let opaque: Vec<bool> = base.iter().map(|c| c[3] > 0).collect();
    if r.skin != 0 {
        let k = 1.0 + f32::from(r.skin) * cfg.pick.skin_step;
        for (c, s) in base.iter_mut().zip(&skin) {
            if *s {
                *c = light(*c, k);
            }
        }
    }
    let ramp: Vec<[u8; 3]> = cfg.hair.get(r.hair_color).map_or(Vec::new(), |h| h.ramp.iter().filter_map(|s| rgb(s)).collect());
    // the pieces that follow the head's shape, carried from their mannequin onto it
    let fitted = |i: usize| -> Option<Pic> {
        let it = &kit.items[i];
        let (h, m) = (head.frame.as_ref()?, kit.mannequins.get(&it.skull)?);
        it.fit.then(|| fit(kit, i, h, m, a))
    };
    // piece `i` (its pixels `src`, else its fitted ones, else as drawn) on `pic`: only where `clip` holds, in each
    // column not above row `cut_above[x]`, only rows `rows` if given
    let put = |pic: &mut Pic, i: usize, clip: Option<&[bool]>, cut_above: Option<&[usize]>, rows: Option<(usize, usize)>, src: Option<&Pic>| {
        let it = &kit.items[i];
        let own = if src.is_none() { fitted(i) } else { None };
        let got = src.or(own.as_ref());
        let (y0, y1) = rows.unwrap_or((0, H - 1));
        for y in y0..=y1.min(H - 1) {
            for x in 0..W {
                if cut_above.is_some_and(|cut| y < cut[x]) {
                    continue;
                }
                let c = got.map_or_else(|| kit.px(i, x, y), |p| p[at(x, y)]);
                if c[3] == 0 || clip.is_some_and(|m| !m[at(x, y)]) {
                    continue;
                }
                let o = &mut pic[at(x, y)];
                match it.mode {
                    Mode::Shade => {
                        if skin[at(x, y)] {
                            *o = light(*o, f32::from(c[0]) / 128.0);
                        }
                    }
                    Mode::Paint => *o = over(*o, if it.recolor && !ramp.is_empty() { recolor(c, &ramp) } else { c }),
                }
            }
        }
    };
    // a beard grows on the face and a pixel past it, never on the background far from the head
    let near: Vec<bool> = (0..W * H)
        .map(|i| {
            let (x, y) = ((i % W) as i32, (i / W) as i32);
            (-1..=1).any(|dy| {
                (-1..=1).any(|dx| {
                    let (nx, ny) = (x + dx, y + dy);
                    (0..W as i32).contains(&nx) && (0..H as i32).contains(&ny) && opaque[at(nx as usize, ny as usize)]
                })
            })
        })
        .collect();
    if let Some(m) = r.mark {
        put(&mut base, m, Some(&opaque), None, None, None);
    }
    if wound > 0
        && let Some(w) = kit.wound(wound.min(4), &head.skull)
    {
        put(&mut base, w, Some(&opaque), None, None, None);
    }
    // the headgear, carried onto the head and raised until its lowest row over the eyes is above the brows (it came
    // down over the eyes); the hair is hidden above its edge: in each column the headgear covers above the eyes, above
    // its lowest row there; in the others, above the brim (its lowest row over the face's middle, `brim_x`)
    let mut gear: Option<Pic> = None;
    let mut brim: Option<Vec<usize>> = None;
    if let Some(g) = r.headgear {
        let mut p = fitted(g).unwrap_or_else(|| (0..W * H).map(|k| kit.px(g, k % W, k / W)).collect());
        let lowest = |p: &Pic, cols: &mut dyn Iterator<Item = usize>| -> Option<usize> {
            let cols: Vec<usize> = cols.collect();
            (0..a.eye_rows[1]).rev().find(|&y| cols.iter().any(|&x| p[at(x, y)][3] > 0))
        };
        let eyes = || a.eyes_x.iter().flat_map(|&[x0, x1]| x0..=x1);
        if let (Some(brow), Some(low)) = (head.frame.as_ref().and_then(|f| f.brow), lowest(&p, &mut eyes()))
            && low >= brow
        {
            let lift = low - brow + 1;
            p = (0..W * H).map(|k| if k / W + lift < H { p[k + lift * W] } else { [0; 4] }).collect();
        }
        if let Some(b) = lowest(&p, &mut (a.brim_x[0]..=a.brim_x[1])) {
            brim = Some((0..W).map(|x| lowest(&p, &mut std::iter::once(x)).unwrap_or(b)).collect());
        }
        gear = Some(p);
    }
    // the game's own faces, for a head without its patches: the lids down, the pupils moved, the mouth open
    let shut = |pic: &mut Pic| {
        for [x0, x1] in &a.eyes_x {
            for x in *x0..=*x1 {
                let lid = pic[at(x, a.lid_from)];
                if opaque[at(x, a.eye_rows[0])] {
                    pic[at(x, a.eye_rows[0])] = lid;
                    pic[at(x, a.eye_rows[1])] = light(lid, 0.55);
                }
            }
        }
    };
    let glance = |pic: &mut Pic, left: bool| {
        for [x0, x1] in &a.eyes_x {
            for y in a.eye_rows[0]..=a.eye_rows[1] {
                let row: Vec<[u8; 4]> = (*x0..=*x1).map(|x| pic[at(x, y)]).collect();
                for (k, x) in (*x0..=*x1).enumerate() {
                    let from = if left { (k + 1).min(row.len() - 1) } else { k.saturating_sub(1) };
                    pic[at(x, y)] = row[from];
                }
            }
        }
    };
    let open = |pic: &mut Pic| {
        let [x0, x1] = a.mouth_x;
        for x in x0..=x1 {
            pic[at(x, a.mouth_rows[0])] = [52, 18, 16, 255];
        }
        for x in x0 + 1..x1 {
            pic[at(x, a.mouth_rows[1])] = [74, 28, 24, 255];
        }
    };
    // the mouth's rows, where an open mouth wins over the beard
    let mouth = (a.mouth_rows[0].saturating_sub(3), a.mouth_rows[1] + 3);
    let face_of = |f: Frame| -> Pic {
        let mut pic = base.clone();
        let patch = f.expr().and_then(|e| kit.expression(&head.code, e));
        let own_mouth = patch.is_none() && matches!(f, Frame::Scream | Frame::Talk);
        match patch {
            Some(p) => put(&mut pic, p, None, None, None, None),
            None => match f {
                Frame::Closed | Frame::Fallen => shut(&mut pic),
                Frame::LookLeft => glance(&mut pic, true),
                Frame::LookRight => glance(&mut pic, false),
                _ => {}
            },
        }
        if let Some(b) = r.beard {
            put(&mut pic, kit.beard_for(b, f.expr()), Some(&near), None, None, None);
        }
        match patch {
            Some(p) if matches!(f, Frame::Scream | Frame::Talk | Frame::Pain | Frame::Grin | Frame::Fear) => put(&mut pic, p, None, None, Some(mouth), None),
            _ if own_mouth => open(&mut pic),
            _ => {}
        }
        if let Some(h) = r.hair {
            put(&mut pic, h, None, brim.as_deref(), None, None);
        }
        if let Some(fc) = r.face {
            put(&mut pic, fc, None, None, None, None);
        }
        if let Some(g) = r.headgear {
            put(&mut pic, g, None, None, None, gear.as_ref());
        }
        if f == Frame::Fallen {
            let k = cfg.anim.fallen_color.clamp(0.0, 1.0);
            for c in &mut pic {
                let l = luma(*c) as f32 * 0.8;
                let mix = |v: u8| (l + (f32::from(v) - l) * k).round().clamp(0.0, 255.0) as u8;
                *c = [mix(c[0]), mix(c[1]), mix(c[2]), c[3]];
            }
        }
        pic
    };
    let mut rgba = vec![0u8; Composed::WIDTH * FH * 4];
    for f in Frame::ALL {
        let pic = face_of(f);
        for y in 0..FH {
            for x in 0..W {
                // the extra row repeats the last, so a portrait shown a pixel up has no hole at its foot
                let c = pic[at(x, y.min(H - 1))];
                let o = (y * Composed::WIDTH + f as usize * W + x) * 4;
                rgba[o..o + 4].copy_from_slice(&c);
            }
        }
    }
    Composed { rgba }
}

// ------------------------------------------------------------------------------------------------- the face shown
/// What happened to a soldier lately, real seconds, for [`pick_frame`].
#[derive(Clone, Debug, PartialEq)]
pub struct FaceState {
    /// His seed (the glances' draws).
    pub seed: u64,
    /// His blinking: cycle seconds and phase (0-1).
    pub blink_every: f32,
    /// See `blink_every`.
    pub blink_phase: f32,
    /// How long his glance holds.
    pub glance_every: f32,
    /// When he was last hit, and the side the head moves to (-1 left, 1 right).
    pub hit_at: f32,
    /// See `hit_at`.
    pub hit_side: f32,
    /// When he last fired.
    pub fired_at: f32,
    /// When he last killed or was promoted.
    pub grin_at: f32,
    /// Suppressed or his morale broken.
    pub afraid: bool,
}

impl FaceState {
    /// Nothing happened yet.
    pub fn calm(seed: u64, r: &Recipe) -> Self {
        let never = f32::NEG_INFINITY;
        Self {
            seed,
            blink_every: r.blink_every,
            blink_phase: r.blink_phase,
            glance_every: r.glance_every,
            hit_at: never,
            hit_side: 1.0,
            fired_at: never,
            grin_at: never,
            afraid: false,
        }
    }
}

/// The face shown now: which, a pixel up when breathing in, moved sideways, flashed red.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    /// The face.
    pub frame: Frame,
    /// 1 when breathing in: the portrait a pixel up.
    pub up: usize,
    /// Pixels sideways (the head toward a hit).
    pub dx: f32,
    /// The hit's red flash.
    pub flash: bool,
}

/// The face of a soldier in state `s` at real second `now` (design/ritratti.md §7), the strongest state winning:
/// fallen, hit, afraid, a kill, firing, talking (`talking`), else at rest (glances and blinks). He breathes in every
/// state but fallen.
///
/// ```
/// use rustline::presentation::portrait::{Frame, FaceState, PortraitCfg, Kit, choose, pick_frame};
/// let (kit, cfg) = (Kit::builtin(), PortraitCfg::builtin());
/// let mut s = FaceState::calm(1, &choose(1, kit, cfg));
/// assert_eq!(pick_frame(&cfg.anim, &s, false, false, 5.0).frame, Frame::Fallen);
/// s.hit_at = 4.9;
/// s.afraid = true;
/// assert_eq!(pick_frame(&cfg.anim, &s, true, true, 5.0).frame, Frame::Pain, "a hit is stronger than fear");
/// ```
pub fn pick_frame(anim: &Anim, s: &FaceState, alive: bool, talking: bool, now: f32) -> Shown {
    if !alive {
        return Shown { frame: Frame::Fallen, up: 0, dx: 0.0, flash: false };
    }
    let up = usize::from(((now / anim.breath_s.max(0.1) + s.blink_phase).fract()) < 0.5);
    let shown = |frame| Shown { frame, up, dx: 0.0, flash: false };
    if now - s.hit_at < anim.hit_s {
        return Shown { frame: Frame::Pain, up, dx: s.hit_side.signum(), flash: true };
    }
    if s.afraid {
        return shown(Frame::Fear);
    }
    if now - s.grin_at < anim.grin_s {
        return shown(Frame::Grin);
    }
    if now - s.fired_at < anim.fire_s {
        return shown(Frame::Scream);
    }
    if talking {
        return shown(if (now * anim.talk_hz).fract() < 0.5 { Frame::Talk } else { Frame::Still });
    }
    let every = s.blink_every.max(anim.blink_s * 2.0);
    if (now + s.blink_phase * every).rem_euclid(every) < anim.blink_s {
        return shown(Frame::Closed);
    }
    let g = s.glance_every.max(0.1);
    let k = ((now + s.blink_phase * g) / g).floor() as i64 as u64;
    shown(match face_seed(&[s.seed, k]) % 3 {
        0 => Frame::LookLeft,
        1 => Frame::Still,
        _ => Frame::LookRight,
    })
}

/// A contact sheet of the portraits of `seeds` (the dev view, design/ritratti.md §8): `cols` a row, each the detail
/// portrait with the squad card's beside it, on dark grey; RGBA, its width and height.
pub fn contact_sheet(seeds: &[u64], cols: usize, kit: &Kit, cfg: &PortraitCfg) -> (usize, usize, Vec<u8>) {
    let cells: Vec<Vec<(usize, usize, Vec<u8>)>> = seeds
        .iter()
        .map(|&seed| {
            let c = compose(&choose(seed, kit, cfg), 0, kit, cfg);
            vec![(W, H, c.detail(Frame::Still)), (W, CARD_H, c.card(Frame::Still, cfg.anchors.card_top))]
        })
        .collect();
    grid(&cells, cols)
}

/// Every face of the portraits of `seeds`, a row each, the wounds one degree worse a row (the dev view of the
/// expressions); RGBA, its width and height.
pub fn faces_sheet(seeds: &[u64], kit: &Kit, cfg: &PortraitCfg) -> (usize, usize, Vec<u8>) {
    let cells: Vec<Vec<(usize, usize, Vec<u8>)>> = seeds
        .iter()
        .enumerate()
        .map(|(n, &seed)| {
            let c = compose(&choose(seed, kit, cfg), (n % 5) as u8, kit, cfg);
            Frame::ALL.iter().map(|&f| (W, H, c.detail(f))).collect()
        })
        .collect();
    grid(&cells, 1)
}

/// Cells of pictures (each a few pictures side by side), `cols` cells a row, on dark grey.
fn grid(cells: &[Vec<(usize, usize, Vec<u8>)>], cols: usize) -> (usize, usize, Vec<u8>) {
    const PAD: usize = 4;
    let cols = cols.max(1);
    let cell_w = cells.iter().map(|c| c.iter().map(|p| p.0 + PAD).sum::<usize>() + PAD).max().unwrap_or(0);
    let cell_h = cells.iter().flat_map(|c| c.iter().map(|p| p.1)).max().unwrap_or(0) + PAD * 2;
    let rows = cells.len().div_ceil(cols);
    let (sw, sh) = (cols * cell_w + PAD, rows * cell_h + PAD);
    let mut out = [28u8, 28, 28, 255].repeat(sw * sh);
    for (n, cell) in cells.iter().enumerate() {
        let mut ox = PAD + (n % cols) * cell_w + PAD;
        let oy = PAD + (n / cols) * cell_h + PAD;
        for (w, h, px) in cell {
            for y in 0..*h {
                for x in 0..*w {
                    let s = &px[(y * w + x) * 4..(y * w + x) * 4 + 4];
                    let o = ((oy + y) * sw + ox + x) * 4;
                    let c = over([42, 42, 42, 255], [s[0], s[1], s[2], s[3]]);
                    out[o..o + 4].copy_from_slice(&c);
                }
            }
            ox += w + PAD;
        }
    }
    (sw, sh, out)
}

/// Writes RGBA pixels `w` x `h` as a PNG at `path`, `scale` times larger.
pub fn save_png(path: &std::path::Path, w: usize, h: usize, rgba: &[u8], scale: usize) -> Result<(), String> {
    let s = scale.max(1);
    let mut big = vec![0u8; w * s * h * s * 4];
    for y in 0..h * s {
        for x in 0..w * s {
            let src = ((y / s) * w + x / s) * 4;
            let dst = (y * w * s + x) * 4;
            big[dst..dst + 4].copy_from_slice(&rgba[src..src + 4]);
        }
    }
    let img = Image::new(
        Extent3d { width: (w * s) as u32, height: (h * s) as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        big,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    let dynamic = img.try_into_dynamic().map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    dynamic.save(path).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------------------------------------------ in the game
/// One soldier's portrait in the game: its picture, what made it, and what happened to him lately.
#[derive(Clone, Debug)]
pub struct Face {
    /// The composed picture, faces side by side.
    pub img: Handle<Image>,
    /// What it is made of.
    pub recipe: Recipe,
    /// The wounds' degree it was composed with.
    pub wound: u8,
    /// What happened lately.
    pub state: FaceState,
    /// His health, weapon's wait, experience and level last seen (what changed tells a hit, a shot, a kill).
    pub hp: f32,
    /// See `hp`.
    pub cool: f32,
    /// See `hp`.
    pub xp: f32,
    /// See `hp`.
    pub rank: u32,
}

/// The portraits composed so far, by face seed.
#[derive(Resource, Default, Debug)]
pub struct Faces {
    /// By seed.
    pub map: HashMap<u64, Face>,
    /// The seeds worn last frame: a face that comes back (a new sector's man) comes back calm.
    pub worn: HashSet<u64>,
}

/// What a card draws of a portrait now: the picture, the part of it, the tint and the shift.
#[derive(Clone, Debug)]
pub struct FaceDraw {
    /// The picture.
    pub img: Handle<Image>,
    /// Its part (a face, the card's or the detail's rows, a pixel up when breathing in).
    pub src: Rect,
    /// The hit's red, else white.
    pub tint: Color,
    /// The head moved toward a hit, pixels.
    pub dx: f32,
}

impl Faces {
    /// What to draw of the portrait of `seed` now (`card`: the squad card's rows, else the detail's); none if not
    /// composed yet.
    pub fn draw(&self, seed: u64, alive: bool, talking: bool, now: f32, card: bool) -> Option<FaceDraw> {
        let cfg = PortraitCfg::builtin();
        let f = self.map.get(&seed)?;
        let s = pick_frame(&cfg.anim, &f.state, alive, talking, now);
        let x0 = (s.frame as usize * W) as f32;
        let (top, h) = if card { (cfg.anchors.card_top, CARD_H) } else { (0, H) };
        let y0 = (top + s.up) as f32;
        let src = Rect::new(x0, y0, x0 + W as f32, y0 + h as f32);
        let tint = if s.flash { Color::srgb(1.0, 0.45, 0.4) } else { Color::WHITE };
        Some(FaceDraw { img: f.img.clone(), src, tint, dx: s.dx })
    }
}

fn image_of(c: Composed) -> Image {
    let mut img = Image::new(
        Extent3d { width: Composed::WIDTH as u32, height: FH as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        c.rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::nearest();
    img
}

/// Composes the portrait of every soldier of the player's squads not composed yet (again when his wounds change
/// degree), and notes what happened to him since the last frame: hit (his health went down), fired (his weapon's
/// wait went up), a kill or a promotion (his experience rose by `kill_xp` at once, or his level), afraid (his
/// suppression or his morale past `[anim]`'s thresholds). A face not worn last frame (a new field's man) starts calm. A
/// face is read once a frame, from the first man who wears it: two men never take turns on one face. In a campaign the
/// recipe is drawn from the man's seed [`salted`] by the campaign's seed.
pub fn prepare_faces(
    inf: Option<Res<crate::systems::infantry::Infantry>>,
    run: Option<Res<crate::campaign::CampaignRun>>,
    real: Res<Time<Real>>,
    mut faces: ResMut<Faces>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(inf) = inf else {
        faces.worn.clear();
        return;
    };
    let now = real.elapsed_secs();
    let (kit, cfg) = (Kit::builtin(), PortraitCfg::builtin());
    let a = &cfg.anim;
    let worn = std::mem::take(&mut faces.worn);
    let salt = run.map_or(0, |r| u64::from(r.save.camp.seed));
    let mut seen = HashSet::new();
    for sq in inf.squads.iter().filter(|q| q.side == crate::systems::infantry::Side::Player) {
        for m in &sq.soldiers {
            if !seen.insert(m.face) {
                continue;
            }
            let wound = if m.alive() { cfg.wound_level(m.hp / m.max_hp.max(1e-3)) } else { 0 };
            if let Some(f) = faces.map.get_mut(&m.face) {
                if !worn.contains(&m.face) {
                    (f.state, f.hp, f.cool, f.xp, f.rank) = (FaceState::calm(m.face, &f.recipe), m.hp, m.cool, m.job.xp, m.job.rank);
                }
                if m.hp < f.hp - 1e-3 {
                    f.state.hit_at = now;
                    f.state.hit_side = if face_seed(&[m.face, m.hp.to_bits().into()]).is_multiple_of(2) { -1.0 } else { 1.0 };
                }
                if m.cool > f.cool + 0.05 {
                    f.state.fired_at = now;
                }
                if m.job.xp >= f.xp + a.kill_xp || m.job.rank > f.rank {
                    f.state.grin_at = now;
                }
                f.state.afraid = m.alive() && (m.sup >= a.fear_sup || (m.morale_max > 0.0 && m.morale < a.fear_morale * m.morale_max));
                (f.hp, f.cool, f.xp, f.rank) = (m.hp, m.cool, m.job.xp, m.job.rank);
                if f.wound != wound && m.alive() {
                    f.wound = wound;
                    let img = image_of(compose(&f.recipe, wound, kit, cfg));
                    let old = std::mem::replace(&mut f.img, images.add(img));
                    images.remove(&old);
                }
                continue;
            }
            let r = choose(salted(m.face, salt), kit, cfg);
            let img = images.add(image_of(compose(&r, wound, kit, cfg)));
            let state = FaceState::calm(m.face, &r);
            faces.map.insert(m.face, Face { img, recipe: r, wound, state, hp: m.hp, cool: m.cool, xp: m.job.xp, rank: m.job.rank });
        }
    }
    faces.worn = seen;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kit() -> &'static Kit {
        Kit::builtin()
    }

    fn cfg() -> &'static PortraitCfg {
        PortraitCfg::builtin()
    }

    /// The shipped kit without its drawn expressions, for the game's own faces.
    fn bare_kit() -> Kit {
        let k = kit();
        let keep: Vec<usize> = (0..k.items.len()).filter(|&i| k.items[i].layer != Layer::Expression).collect();
        let pixels = keep.iter().flat_map(|&i| k.pixels[i * W * H * 4..(i + 1) * W * H * 4].iter().copied()).collect();
        Kit { items: keep.iter().map(|&i| k.items[i].clone()).collect(), mannequins: k.mannequins.clone(), pixels }
    }

    /// An item as kit.json writes it.
    fn item_json(i: &KitItem) -> serde_json::Value {
        let layer = format!("{:?}", i.layer).to_lowercase();
        let mode = format!("{:?}", i.mode).to_lowercase();
        serde_json::json!({"code": i.code, "layer": layer, "mode": mode, "skull": i.skull, "sex": i.sex, "age": i.age,
            "build": i.build, "expr": i.expr, "recolor": i.recolor, "brim": i.brim, "provisional": i.provisional, "fit": i.fit, "frame": i.frame})
    }

    fn portrait(seed: u64, wound: u8) -> Composed {
        compose(&choose(seed, kit(), cfg()), wound, kit(), cfg())
    }

    #[test]
    fn the_shipped_kit_and_values_read() {
        assert!(kit().items.iter().filter(|i| i.layer == Layer::Head).count() >= 3);
        assert!((1..=4).all(|n| kit().wound(n, "medio").is_some()), "four wounds");
        assert!(!cfg().hair.is_empty());
    }

    #[test]
    fn the_same_seed_gives_the_same_pixels() {
        for seed in [0u64, 1, 42, u64::MAX] {
            for w in 0..=4 {
                assert_eq!(portrait(seed, w), portrait(seed, w), "seed {seed} wound {w}");
            }
        }
    }

    /// The test bench's reference (tools/ritratti/banco): the recipes of 300 seeds and the checksums of their portraits
    /// at each wound degree, and 300 recipes put together by hand (excluded pairs included), written as JSON where
    /// `RUSTLINE_RITRATTI_REF` says. `verifica.mjs` checks the page's port against it. Run it on its own:
    /// `RUSTLINE_RITRATTI_REF=ref.json cargo test --profile fast --lib -- --ignored the_test_benchs_reference`.
    #[test]
    #[ignore = "writes the test bench's reference file"]
    fn the_test_benchs_reference() {
        let Some(path) = std::env::var_os("RUSTLINE_RITRATTI_REF") else { return };
        let fnv = |b: &[u8]| b.iter().fold(0x811c_9dc5u32, |h, &x| (h ^ u32::from(x)).wrapping_mul(0x0100_0193));
        let rec = |r: &Recipe| {
            serde_json::json!({
                "head": r.head, "skin": r.skin, "hair": r.hair, "hair_color": r.hair_color, "beard": r.beard, "face": r.face,
                "mark": r.mark, "headgear": r.headgear, "blink_phase": r.blink_phase, "blink_every": r.blink_every,
                "glance_every": r.glance_every,
            })
        };
        let hashes = |r: &Recipe| (0..=4u8).map(|w| fnv(&compose(r, w, kit(), cfg()).rgba)).collect::<Vec<u32>>();
        let seeds: Vec<serde_json::Value> = (0..300u64)
            .map(|i| {
                let seed = if i < 150 { face_seed(&[i]) } else { salted(face_seed(&[1, i % 3, i % 3]), i) };
                let r = choose(seed, kit(), cfg());
                serde_json::json!({ "seed": seed.to_string(), "recipe": rec(&r), "hashes": hashes(&r) })
            })
            .collect();
        // by hand: any head with any piece of each layer (or none), on its skull where it must be
        let items = &kit().items;
        let of = |l: Layer| (0..items.len()).filter(|&i| items[i].layer == l && items[i].expr.is_none()).collect::<Vec<_>>();
        let mut rng = Rng::new(2026_12_21);
        let any = |v: &[usize], rng: &mut Rng| if v.is_empty() || rng.unit() < 0.25 { None } else { Some(v[(rng.next_u64() % v.len() as u64) as usize]) };
        let manual: Vec<serde_json::Value> = (0..300)
            .map(|_| {
                let heads = of(Layer::Head);
                let head = heads[(rng.next_u64() % heads.len() as u64) as usize];
                let skull = items[head].skull.clone();
                let fits = |l: Layer| of(l).into_iter().filter(|&i| items[i].skull == skull).collect::<Vec<_>>();
                let r = Recipe {
                    head,
                    skin: (rng.next_u64() % 3) as i8 - 1,
                    hair: any(&fits(Layer::Hair), &mut rng),
                    hair_color: (rng.next_u64() % cfg().hair.len() as u64) as usize,
                    beard: any(&of(Layer::Beard), &mut rng),
                    face: any(&of(Layer::Face), &mut rng),
                    mark: any(&of(Layer::Mark), &mut rng),
                    headgear: any(&fits(Layer::Headgear), &mut rng),
                    blink_phase: 0.0,
                    blink_every: 4.0,
                    glance_every: 3.0,
                };
                serde_json::json!({ "recipe": rec(&r), "hashes": hashes(&r) })
            })
            .collect();
        let out = serde_json::json!({ "seeds": seeds, "manual": manual });
        std::fs::write(path, serde_json::to_string(&out).expect("the reference is JSON")).expect("the reference is written");
    }

    /// The director (2026-12-21): "il gioco non randomizza le teste dei soldati a inizio partita, vedo sempre le solite
    /// 3". The tank's squad comes down on the same places in every campaign, so its seeds are always the same.
    #[test]
    fn a_new_campaign_rolls_new_heads_and_a_saved_one_the_same() {
        // Arrange: the seeds Infantry::spawn gives the light hull's three men, in campaigns of seed 1 to 40
        let men: Vec<u64> = (0..3u64).map(|i| face_seed(&[1, i, i])).collect();
        let heads = |camp: u64| -> Vec<usize> { men.iter().map(|&m| choose(salted(m, camp), kit(), cfg()).head).collect() };
        // Act
        let squads: Vec<Vec<usize>> = (1..=40u64).map(heads).collect();
        // Assert
        let mut distinct = squads.clone();
        distinct.sort();
        distinct.dedup();
        assert!(distinct.len() >= 35, "only {} different squads in 40 campaigns", distinct.len());
        let seen: std::collections::HashSet<usize> = squads.iter().flatten().copied().collect();
        assert!(seen.len() >= 20, "only {} heads of {} in 40 campaigns", seen.len(), kit().items.iter().filter(|i| i.layer == Layer::Head).count());
        assert_eq!(heads(17), heads(17), "a saved campaign: the same heads again");
    }

    #[test]
    fn different_seeds_give_different_portraits() {
        let pics: Vec<Vec<u8>> = (0..48u64).map(|s| portrait(face_seed(&[s]), 0).detail(Frame::Still)).collect();
        let mut distinct = pics.clone();
        distinct.sort();
        distinct.dedup();
        assert!(distinct.len() >= 40, "only {} different portraits of 48", distinct.len());
        let heads: std::collections::HashSet<usize> = (0..48u64).map(|s| choose(face_seed(&[s]), kit(), cfg()).head).collect();
        assert!(heads.len() >= 3, "every head comes out");
    }

    #[test]
    fn every_recipe_respects_the_exclusions_skulls_and_sexes() {
        for s in 0..2000u64 {
            let r = choose(face_seed(&[s]), kit(), cfg());
            let head = &kit().items[r.head];
            assert_eq!(head.layer, Layer::Head);
            let codes: Vec<&str> = r.pieces().map(|i| kit().items[i].code.as_str()).collect();
            for (i, a) in codes.iter().enumerate() {
                for b in &codes[i + 1..] {
                    assert!(!cfg().excluded(a, b), "seed {s}: {a} with {b}");
                }
            }
            for i in r.pieces() {
                let it = &kit().items[i];
                assert!(!it.layer.fits_skull() || it.skull == head.skull, "seed {s}: a piece of another skull");
                assert!(it.expr.is_none(), "seed {s}: a recipe holds a beard's neutral drawing");
            }
            if head.sex.as_deref() == Some("F") {
                assert!(r.beard.is_none(), "seed {s}: a woman with a beard");
            }
            for (slot, layer) in [(r.hair, Layer::Hair), (r.beard, Layer::Beard), (r.face, Layer::Face), (r.mark, Layer::Mark), (r.headgear, Layer::Headgear)] {
                if let Some(i) = slot {
                    assert_eq!(kit().items[i].layer, layer, "seed {s}");
                }
            }
        }
    }

    #[test]
    fn an_excluded_pair_never_comes_even_when_both_are_likely() {
        let mut c = cfg().clone();
        let hat = kit().items.iter().find(|i| i.layer == Layer::Headgear).unwrap().code.clone();
        let hair = kit().items.iter().find(|i| i.layer == Layer::Hair).unwrap().code.clone();
        c.exclude = vec![[hair.clone(), hat.clone()]];
        c.pick.headgear = 1.0;
        for s in 0..500u64 {
            let r = choose(s, kit(), &c);
            let codes: Vec<&str> = r.pieces().map(|i| kit().items[i].code.as_str()).collect();
            assert!(!(codes.contains(&hat.as_str()) && codes.contains(&hair.as_str())), "seed {s}");
        }
    }

    #[test]
    fn the_card_is_rows_12_to_55_of_the_detail() {
        let c = portrait(7, 0);
        let top = cfg().anchors.card_top;
        assert_eq!(top, 12);
        let card = c.card(Frame::Still, top);
        assert_eq!(card.len(), W * CARD_H * 4);
        let detail = c.detail(Frame::Still);
        assert_eq!(&card[..], &detail[top * W * 4..(top + CARD_H) * W * 4]);
        assert_eq!(c.rgba.len(), W * FRAMES * FH * 4);
    }

    #[test]
    fn the_games_own_faces_differ_only_where_they_should() {
        // the game's own faces, on a kit without the drawn expressions; no glasses (sunglasses hide the eyes,
        // rightly), no headgear and no beard (each face has its own beard)
        let kit = bare_kit();
        let mut r = choose(3, &kit, cfg());
        (r.face, r.headgear, r.beard) = (None, None, None);
        let c = compose(&r, 0, &kit, cfg());
        let a = &cfg().anchors;
        let still = c.detail(Frame::Still);
        let rows = |p: &[u8], y0: usize, y1: usize| p[y0 * W * 4..(y1 + 1) * W * 4].to_vec();
        for f in [Frame::Closed, Frame::LookLeft, Frame::LookRight] {
            let d = c.detail(f);
            assert_eq!(rows(&still, 0, a.eye_rows[0] - 1), rows(&d, 0, a.eye_rows[0] - 1), "{f:?} touches only the eyes");
            assert_eq!(rows(&still, a.eye_rows[1] + 1, H - 1), rows(&d, a.eye_rows[1] + 1, H - 1), "{f:?}");
        }
        let talk = c.detail(Frame::Talk);
        assert_eq!(rows(&still, 0, a.mouth_rows[0] - 1), rows(&talk, 0, a.mouth_rows[0] - 1), "talking touches only the mouth");
        assert_ne!(still, talk);
        assert_ne!(still, c.detail(Frame::Closed));
    }

    #[test]
    fn the_open_mouth_wins_over_the_beard_and_the_beard_follows_the_face() {
        let kit = kit();
        let (s, r) = (0..4000u64).map(|s| (s, choose(s, kit, cfg()))).find(|(_, r)| r.beard.is_some()).expect("a bearded recipe");
        let b = r.beard.unwrap();
        assert_ne!(kit.beard_for(b, Frame::Scream.expr()), b, "the shout has its own beard");
        assert_eq!(kit.beard_for(b, None), b);
        let head = &kit.items[r.head];
        let p = kit.expression(&head.code, "urlo").expect("every head has its shout");
        let c = portrait(s, 0);
        let a = &cfg().anchors;
        let rows = a.mouth_rows[0].saturating_sub(3)..=a.mouth_rows[1] + 3;
        let (x, y) = rows
            .flat_map(|y| (0..W).map(move |x| (x, y)))
            .find(|&(x, y)| kit.px(p, x, y)[3] == 255 && r.hair.is_none_or(|h| kit.px(h, x, y)[3] == 0) && r.face.is_none_or(|f| kit.px(f, x, y)[3] == 0))
            .expect("the shout changes the mouth");
        assert_eq!(c.px(Frame::Scream, x, y), kit.px(p, x, y));
    }

    #[test]
    fn wounds_change_the_face_and_get_worse() {
        let base = portrait(21, 0).detail(Frame::Still);
        let mut changed = 0;
        for w in 1..=4u8 {
            let d = portrait(21, w).detail(Frame::Still);
            let n = d.chunks(4).zip(base.chunks(4)).filter(|(a, b)| a != b).count();
            assert!(n >= changed, "wound {w} shows less than the one before");
            changed = n;
        }
        assert!(changed > 0);
    }

    #[test]
    fn an_expression_patch_replaces_the_games_own_face() {
        // a kit with one patch: head 0's "dolore", a red square on the mouth
        let k = &bare_kit();
        let mut json = serde_json::json!({"w": W, "h": H, "mannequins": k.mannequins, "items": serde_json::to_value(k.items.iter().map(item_json).collect::<Vec<_>>()).unwrap()});
        let head = k.items.iter().position(|i| i.layer == Layer::Head).unwrap();
        let code = k.items[head].code.clone();
        let item = serde_json::json!({"code": code, "layer": "expression", "mode": "paint", "skull": k.items[head].skull, "expr": "dolore"});
        json["items"].as_array_mut().unwrap().push(item);
        let mut bytes = k.pixels.clone();
        let mut patch = vec![0u8; W * H * 4];
        for y in 44..47 {
            for x in 17..23 {
                patch[(y * W + x) * 4..(y * W + x) * 4 + 4].copy_from_slice(&[200, 0, 0, 255]);
            }
        }
        bytes.extend(patch);
        let kit2 = Kit::parse(&json.to_string(), &bytes).unwrap();
        let mut r = choose(0, &kit2, cfg());
        r.head = head;
        (r.beard, r.face, r.headgear, r.hair, r.mark) = (None, None, None, None, None);
        let c = compose(&r, 0, &kit2, cfg());
        assert_eq!(c.px(Frame::Pain, 20, 45), [200, 0, 0, 255]);
        assert_ne!(c.px(Frame::Still, 20, 45), [200, 0, 0, 255]);
    }

    // ----------------------------------------------------------------- the assembly (the director's reports, 21 Dec)

    /// A recipe of these pieces on `head`, nothing else.
    fn dressed(head: usize, headgear: Option<usize>, hair: Option<usize>, beard: Option<usize>) -> Recipe {
        Recipe { head, skin: 0, hair, hair_color: 0, beard, face: None, mark: None, headgear, blink_phase: 0.0, blink_every: 4.0, glance_every: 3.0 }
    }

    /// The still face of `r`, W x H.
    fn still(r: &Recipe) -> Vec<[u8; 4]> {
        let c = compose(r, 0, kit(), cfg());
        (0..W * H).map(|k| c.px(Frame::Still, k % W, k / W)).collect()
    }

    /// No piece and every piece of layer `l` fitting `skull`.
    fn any_of(l: Layer, skull: &str) -> Vec<Option<usize>> {
        let items = &kit().items;
        std::iter::once(None).chain((0..items.len()).filter(|&i| items[i].layer == l && items[i].expr.is_none() && items[i].skull == skull).map(Some)).collect()
    }

    fn heads() -> Vec<usize> {
        (0..kit().items.len()).filter(|&i| kit().items[i].layer == Layer::Head).collect()
    }

    /// What a piece changes: the pixels of `with` unlike those of `without`.
    fn footprint(with: &Recipe, without: &Recipe) -> Vec<bool> {
        still(with).iter().zip(still(without)).map(|(a, b)| *a != b).collect()
    }

    /// The connected groups of true cells of `mask` (W x H).
    fn groups(mask: &[bool], diagonal: bool) -> Vec<Vec<usize>> {
        let mut seen = vec![false; W * H];
        let mut out = Vec::new();
        for s in 0..W * H {
            if !mask[s] || seen[s] {
                continue;
            }
            seen[s] = true;
            let (mut todo, mut group) = (vec![s], Vec::new());
            while let Some(k) = todo.pop() {
                group.push(k);
                let (x, y) = ((k % W) as i32, (k / W) as i32);
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    if !diagonal && dx != 0 && dy != 0 {
                        continue;
                    }
                    let (nx, ny) = (x + dx, y + dy);
                    if (0..W as i32).contains(&nx) && (0..H as i32).contains(&ny) {
                        let n = ny as usize * W + nx as usize;
                        if mask[n] && !seen[n] {
                            seen[n] = true;
                            todo.push(n);
                        }
                    }
                }
            }
            out.push(group);
        }
        out
    }

    /// "capelli corti: ciocche staccate ai lati delle orecchie", "copricapo e capelli: pezzo staccato a destra": no
    /// strand floats beside a head, whatever hair and headgear it wears (at most two loose pixels, a beanie's tuft).
    #[test]
    fn no_piece_floats_off_the_head() {
        for head in heads() {
            let skull = &kit().items[head].skull;
            let on_head: Vec<bool> = (0..W * H).map(|k| kit().px(head, k % W, k / W)[3] > 0).collect();
            for g in any_of(Layer::Headgear, skull) {
                for h in any_of(Layer::Hair, skull) {
                    // Act
                    let img = still(&dressed(head, g, h, None));
                    // Assert: the opaque groups off the head touching neither it nor what touches it
                    let off: Vec<bool> = (0..W * H).map(|k| !on_head[k] && img[k][3] > 0).collect();
                    let touches = |k: usize| {
                        let (x, y) = (k % W, k / W);
                        (x > 0 && on_head[k - 1]) || (x + 1 < W && on_head[k + 1]) || (y > 0 && on_head[k - W]) || (y + 1 < H && on_head[k + W])
                    };
                    let loose: usize = groups(&off, true).iter().filter(|g| !g.iter().any(|&k| touches(k))).map(Vec::len).sum();
                    assert!(loose <= 2, "{} with {g:?} and {h:?}: {loose} pixels off the head", kit().items[head].code);
                }
            }
        }
    }

    /// "berretto che copre sopracciglia e occhi": every headgear on every head stays above its brows.
    #[test]
    fn a_headgear_stays_above_the_brows() {
        let a = &cfg().anchors;
        for head in heads() {
            let brow = kit().items[head].frame.as_ref().and_then(|f| f.brow).expect("every head has its brows measured");
            for g in any_of(Layer::Headgear, &kit().items[head].skull).into_iter().flatten() {
                // Act
                let worn = footprint(&dressed(head, Some(g), None, None), &dressed(head, None, None, None));
                // Assert
                let over: usize = (brow..=a.eye_rows[1]).map(|y| a.eyes_x.iter().flat_map(|&[x0, x1]| x0..=x1).filter(|&x| worn[y * W + x]).count()).sum();
                assert_eq!(over, 0, "{} on {}: {over} pixels over the brows and eyes", kit().items[g].code, kit().items[head].code);
            }
        }
    }

    /// "elmetto con una macchia color pelle", "benda con un buco": a headgear put on shows no holes of the head under
    /// it (at most two pixels, a fold of the bandana).
    #[test]
    fn a_headgear_has_no_holes() {
        for head in heads() {
            for g in any_of(Layer::Headgear, &kit().items[head].skull).into_iter().flatten() {
                // Act
                let worn = footprint(&dressed(head, Some(g), None, None), &dressed(head, None, None, None));
                // Assert: small groups not worn, enclosed by what is
                let free: Vec<bool> = worn.iter().map(|w| !w).collect();
                let edge = |k: usize| k % W == 0 || k % W == W - 1 || k < W || k >= W * (H - 1);
                let holes: usize = groups(&free, false).iter().filter(|g| g.len() <= 30 && !g.iter().any(|&k| edge(k))).map(Vec::len).sum();
                assert!(holes <= 2, "{} on {}: {holes} pixels of holes", kit().items[g].code, kit().items[head].code);
            }
        }
    }

    /// "barba sotto il collo come un sottogola": a beard drawn down to the mannequin's chin reaches each head's chin,
    /// lower and wider than the mannequin's.
    #[test]
    fn a_beard_reaches_the_heads_chin() {
        let items = &kit().items;
        let middle = 17..=22;
        let lowest = |px: &dyn Fn(usize, usize) -> bool| (0..H).rev().find(|&y| middle.clone().any(|x| px(x, y)));
        for head in heads().into_iter().filter(|&h| items[h].sex.as_deref() == Some("M")) {
            let chin = items[head].frame.as_ref().unwrap().chin;
            for b in any_of(Layer::Beard, "medio").into_iter().flatten() {
                let m = &kit().mannequins[&items[b].skull];
                let Some(drawn) = lowest(&|x, y| kit().px(b, x, y)[3] > 0) else { continue };
                if drawn + 1 < m.chin {
                    continue; // a moustache or a goatee, not down to the chin
                }
                // Act
                let worn = footprint(&dressed(head, None, None, Some(b)), &dressed(head, None, None, None));
                // Assert
                let low = lowest(&|x, y| worn[y * W + x]).unwrap_or(0);
                assert!(low + 1 >= chin, "{} on {}: the beard ends at row {low}, the chin is at {chin}", items[b].code, items[head].code);
            }
        }
    }

    #[test]
    fn the_fallen_face_is_grey() {
        let f = portrait(11, 0).detail(Frame::Fallen);
        let spread = f.chunks(4).filter(|p| p[3] > 0).map(|p| i32::from(p[0].max(p[1]).max(p[2])) - i32::from(p[0].min(p[1]).min(p[2]))).max().unwrap();
        assert!(spread < 30, "a fallen portrait keeps little colour: {spread}");
    }

    #[test]
    fn the_states_go_by_priority() {
        let anim = &cfg().anim;
        let mut s = FaceState::calm(5, &choose(5, kit(), cfg()));
        let at = |s: &FaceState, talking: bool, now: f32| pick_frame(anim, s, true, talking, now).frame;
        // at rest: glances and blinks, and breath
        let rest: Vec<Shown> = (0..3000).map(|i| pick_frame(anim, &s, true, false, i as f32 * 0.01)).collect();
        for f in [Frame::Closed, Frame::LookLeft, Frame::Still, Frame::LookRight] {
            assert!(rest.iter().any(|x| x.frame == f), "{f:?} at rest");
        }
        assert!(rest.iter().any(|x| x.up == 1) && rest.iter().any(|x| x.up == 0), "he breathes");
        assert!((0..100).any(|i| at(&s, true, i as f32 * 0.01) == Frame::Talk));
        s.fired_at = 10.0;
        assert_eq!(at(&s, true, 10.1), Frame::Scream, "firing over talking");
        assert_ne!(at(&s, false, 10.0 + anim.fire_s + 0.01), Frame::Scream);
        s.grin_at = 10.0;
        assert_eq!(at(&s, false, 10.1), Frame::Grin, "a kill over firing");
        s.afraid = true;
        assert_eq!(at(&s, false, 10.1), Frame::Fear, "fear over a kill");
        s.hit_at = 10.0;
        let hit = pick_frame(anim, &s, true, false, 10.1);
        assert_eq!((hit.frame, hit.flash, hit.dx.abs()), (Frame::Pain, true, 1.0), "a hit over fear");
        let dead = pick_frame(anim, &s, false, true, 10.1);
        assert_eq!((dead.frame, dead.up), (Frame::Fallen, 0), "fallen over all, no breath");
    }

    #[test]
    fn bad_values_are_refused() {
        assert!(PortraitCfg::parse(&SHIPPED_CFG.replace("female = 0.5", "female = 2.0")).is_err());
        assert!(PortraitCfg::parse(&SHIPPED_CFG.replace("\"#120e0c\"", "\"nero\"")).is_err());
        assert!(PortraitCfg::parse(&SHIPPED_CFG.replace("below = [0.75, 0.5, 0.25, 0.1]", "below = [0.5, 0.75, 0.25, 0.1]")).is_err());
        assert!(Kit::parse(SHIPPED_KIT.0, &SHIPPED_KIT.1[..100]).is_err());
    }

    #[test]
    fn the_sheets_hold_every_seed() {
        let seeds: Vec<u64> = (0..48).collect();
        let (w, h, px) = contact_sheet(&seeds, 8, kit(), cfg());
        assert_eq!(px.len(), w * h * 4);
        assert!(w >= 8 * W * 2 && h >= 6 * H);
        let (w, h, px) = faces_sheet(&seeds[..5], kit(), cfg());
        assert_eq!(px.len(), w * h * 4);
        assert!(w >= FRAMES * W && h >= 5 * H);
    }
}
