//! The director's pixel-art interface v01 (design/interfaccia-v01.md): the pieces `tools/ui-import/importa.py --v01`
//! exports from the Aseprite files into assets/ui/v01, their places on the 1280 x 720 canvas and the live parts
//! measured on the drawing (assets/ui/v01/layout.json). Every piece is drawn 1:1, never scaled; what changes (a bar's
//! fill, a count) is drawn over it in the boxes measured on the drawing.

use std::{collections::HashMap, sync::LazyLock};

use bevy::{
    image::{ImageLoaderSettings, ImageSampler},
    prelude::*,
};
use serde::Deserialize;

/// The layout the import writes, shipped inside the game.
pub const LAYOUT_JSON: &str = include_str!("../../assets/ui/v01/layout.json");

/// A box on the canvas: x, y, width, height, in pixels.
pub type PxBox = [f32; 4];

/// One ammunition box as drawn.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct AmmoSlot {
    /// The box without its shadow.
    #[serde(rename = "box")]
    pub frame: PxBox,
    /// The round's letters' ink.
    pub tag: PxBox,
    /// The count's ink.
    pub num: PxBox,
    /// The black under the count (the loaded round's box only).
    #[serde(default)]
    pub num_bg: Option<PxBox>,
}

/// The live parts of the drawing.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Slots {
    /// The tank's integrity: its 25 segments, left to right.
    pub health_segs: Vec<PxBox>,
    /// The reload bar's fill, full.
    pub reload_fill: PxBox,
    /// The four rounds' boxes, not loaded.
    pub ammo: Vec<AmmoSlot>,
    /// The same, loaded.
    pub ammo_selected: Vec<AmmoSlot>,
    /// The workshop's button and the game menu's.
    pub workshop: Workshop,
    /// The radio's panel, closed and open.
    pub radio: Radio,
    /// The minimap's panel.
    pub minimap: Minimap,
    /// The big map's panel (MAP_EXPANDED): its tab (▲) on its bottom-right corner closes it.
    pub bigmap: Minimap,
    /// The soldier's detail card, opened by the mouse over his card.
    pub detail: Detail,
    /// The squads' row of cards.
    pub cards: Cards,
    /// The order menu.
    pub order_menu: OrderMenuSlots,
}

/// The order menu as drawn, in three bands (ORDER_TOP with ORDER_BAND over it, ORDER_ROW a row, ORDER_FOOT), its
/// lines from the menu's corner (a row's from the row's top, the foot's from the foot's).
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct OrderMenuSlots {
    /// Its width, the shadow included.
    pub w: f32,
    /// The top band's height.
    pub top_h: f32,
    /// A row's.
    pub row_h: f32,
    /// The foot's.
    pub foot_h: f32,
    /// The title's ink corner.
    pub title: [f32; 2],
    /// A row's number's left end.
    pub num_x: f32,
    /// A row's order's left end.
    pub label_x: f32,
    /// From a row's top to its words' ink top.
    pub text_dy: f32,
    /// The chosen row's coloured box: its left end and width (as high as the row).
    pub bar_x: f32,
    /// Its width.
    pub bar_w: f32,
    /// "ROE:"'s ink corner, from the foot's corner.
    pub roe: [f32; 2],
    /// The fire rule's left end.
    pub roe_value_x: f32,
    /// "Andatura:"'s ink corner, from the foot's corner.
    pub pace: [f32; 2],
    /// The pace's left end.
    pub pace_value_x: f32,
    /// The first row's words' ink top as drawn (a pixel off the others; kept for the record).
    pub first_top: f32,
}

/// The squads' row as drawn: four squads of four cards, each a health bar and a card; the parts in the card's pixels.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Cards {
    /// The health bars' left edges, squad by squad, four a squad.
    pub bars: Vec<f32>,
    /// The cards' left edges, the same order.
    pub cards: Vec<f32>,
    /// The row's top.
    pub y: f32,
    /// A card's width (its shadow included).
    pub card_w: f32,
    /// A bar's width.
    pub bar_w: f32,
    /// The row's height (the shadow included).
    pub h: f32,
    /// The bar's inside, from the bar's corner: it empties from the top.
    pub bar_inner: PxBox,
    /// The role's box (Units_Big's cell) from the card's corner.
    pub icon: PxBox,
    /// The rank pips' corners from the card's corner, top to bottom.
    pub pips: Vec<[f32; 2]>,
    /// The portrait's box from the card's corner.
    pub portrait: PxBox,
}

impl Cards {
    /// The cards a squad has room for.
    pub const PER_SQUAD: usize = 4;

    /// Squad `s`'s card `j` (both from 0): its bar's and card's left edges, or None past the row.
    ///
    /// ```
    /// let c = &rustline::presentation::v01::layout().slots.cards;
    /// assert_eq!(c.slot(0, 0), Some((152.0, 160.0)));
    /// assert_eq!(c.slot(3, 3), Some((1160.0, 1168.0)));
    /// assert_eq!(c.slot(4, 0), None);
    /// ```
    pub fn slot(&self, s: usize, j: usize) -> Option<(f32, f32)> {
        if j >= Self::PER_SQUAD {
            return None;
        }
        let i = s * Self::PER_SQUAD + j;
        Some((*self.bars.get(i)?, *self.cards.get(i)?))
    }
}

/// A kind's cell in Units_Big and Units_Small (design/interfaccia-v01.md: — X \\ + m ⊥ ⁘ Λ), None for one without.
///
/// ```
/// use rustline::presentation::v01::role_cell;
/// assert_eq!((role_cell("rifle"), role_cell("r_sniper"), role_cell("eng"), role_cell("dog")), (Some(1), Some(6), Some(4), None));
/// ```
pub fn role_cell(kind: &str) -> Option<u32> {
    let k = kind.strip_prefix("r_").unwrap_or(kind);
    Some(match k {
        "recruit" | "rabble" => 0,
        "rifle" | "radio" | "bomber" | "flame" | "mortar" | "boss" => 1,
        "scout" => 2,
        "medic" => 3,
        "eng" => 4,
        // the Desert Rats' super specialists, for now with the symbol of the trade whose weapon they carry (design/
        // ratti-nuove-unita.md §2: the powered armour a machine gun, the operative a rifle of precision)
        "mg" | "exo" => 5,
        "sniper" | "cloak" => 6,
        "at" | "rpg" => 7,
        _ => return None,
    })
}

/// The colour of a soldier's health bar (the director, design/interfaccia-v01.md): green, orange under 75%, red
/// under 25%.
///
/// ```
/// use rustline::presentation::v01::{health_band, HealthBand};
/// assert_eq!((health_band(1.0), health_band(0.74), health_band(0.24)), (HealthBand::Good, HealthBand::Hurt, HealthBand::Bad));
/// ```
pub fn health_band(k: f32) -> HealthBand {
    if k < 0.25 {
        HealthBand::Bad
    } else if k < 0.75 {
        HealthBand::Hurt
    } else {
        HealthBand::Good
    }
}

/// A health bar's colour band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealthBand {
    /// 75% and over: green.
    Good,
    /// Under 75%: orange.
    Hurt,
    /// Under 25%: red.
    Bad,
}

/// The radio as drawn: closed it shows the last line, open the last lines that fit; the tab under its right end
/// opens and closes it.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Radio {
    /// The closed panel, its tab and shadow left out.
    pub panel: PxBox,
    /// The closed panel's tab (▼).
    pub tab: PxBox,
    /// The open panel.
    pub panel_open: PxBox,
    /// The open panel's tab (▲).
    pub tab_open: PxBox,
    /// The lines' left end.
    pub text_x: f32,
    /// The first line's ink top.
    pub line_top: f32,
    /// From a line to the next.
    pub line_step: f32,
}

impl Radio {
    /// How many lines the panel shows: one closed; open, the lines whose 14 px fit above the panel's foot with as much
    /// room under the last as the first has over it.
    ///
    /// ```
    /// let r = &rustline::presentation::v01::layout().slots.radio;
    /// assert_eq!((r.lines(false), r.lines(true)), (1, 3), "as in RADIO_EXP_TEXT: three lines, 34 to 112");
    /// ```
    pub fn lines(&self, open: bool) -> usize {
        if !open {
            return 1;
        }
        let margin = self.line_top - self.panel_open[1];
        let foot = self.panel_open[1] + self.panel_open[3] - margin;
        (0..).take_while(|&i| self.line_top + i as f32 * self.line_step + 14.0 <= foot).count().max(1)
    }
}

/// The minimap as drawn.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Minimap {
    /// The panel, its tab and shadow left out.
    pub panel: PxBox,
    /// The tab (▼) that opens the big map.
    pub tab: PxBox,
    /// The black square the map is drawn in.
    pub inner: PxBox,
}

/// The soldier's detail card as drawn (SQUAD_Soldier_Detail): the template `DETAIL` in the squad's colour and the
/// portrait over it, from the card's corner; the black box on its right is still the director's to fill (their
/// answer R4: probably the name and the special abilities).
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Detail {
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
    /// The portrait's box.
    pub portrait: PxBox,
    /// The black box.
    #[serde(rename = "box")]
    pub frame: PxBox,
}

/// The workshop's button (the gear and the scrap) and the settings' wrench, as drawn (interface v03).
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Workshop {
    /// The workshop's button, its shadow included.
    pub scrap: PxBox,
    /// The game menu's button, its shadow included.
    pub menu: PxBox,
    /// The scrap count's ink.
    pub num: PxBox,
}

/// The squads' blocks and the tank's systems as drawn in interface v03 (design/interfaccia-v01.md section 6).
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Blocks {
    /// From a squad's block to the next, in pixels: squad `s`'s name button and buttons sit `s * pitch` right of
    /// squad 1's.
    pub pitch: f32,
    /// The name's ink corner from the name button's corner.
    pub name_text: [f32; 2],
    /// The same on the chosen squad's button.
    pub name_text_sel: [f32; 2],
    /// The four systems' boxes' corners, keys 1 to 4.
    pub systems: Vec<[f32; 2]>,
}

/// assets/ui/v01/layout.json.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct V01Layout {
    /// Every exported piece's box on the canvas, by its layer's name.
    pub pieces: HashMap<String, PxBox>,
    /// The live parts.
    pub slots: Slots,
    /// Interface v03's buttons, each state's box as drawn (squad 1's for a squad's), by name: `SQ_GAIT_2` is the
    /// third pace's button. A name starting `SQ_` has a frame apart (`_FRAME`) tinted with the squad's colour.
    #[serde(default)]
    pub buttons: HashMap<String, PxBox>,
    /// Interface v03's blocks.
    #[serde(default)]
    pub blocks: Blocks,
}

static LAYOUT: LazyLock<V01Layout> = LazyLock::new(|| serde_json::from_str(LAYOUT_JSON).expect("assets/ui/v01/layout.json"));

/// The drawing's layout.
///
/// ```
/// let l = rustline::presentation::v01::layout();
/// assert_eq!(l.slots.health_segs.len(), 20);
/// assert_eq!(l.slots.ammo.len(), 4);
/// assert_eq!(l.pieces["TANK_HEALT_BAR"], [28.0, 12.0, 330.0, 42.0]);
/// ```
pub fn layout() -> &'static V01Layout {
    &LAYOUT
}

/// The pictures besides the pieces: the cursors, the animated cursors and the Horde's signs (frame strips), the role
/// symbols, the cover shields (COVER_0 in the open, COVER_1 light, COVER_2 heavy: white, tinted by the palette).
pub const SPRITES: [&str; 29] = [
    "ORDER_TOP",
    "ORDER_BAND",
    "ORDER_ROW",
    "ORDER_FOOT",
    "CARD",
    "PIP",
    "PORTRAIT_TEST",
    "DETAIL",
    "PORTRAIT_DETAIL_TEST",
    "HEALTH_BAR",
    "UNIT_SYMBOLS",
    "Cursor_Idle",
    "Cursor_Select",
    "Cursor_Attack",
    "Cursor_Multi_Idle",
    "Cursor_Multi_Select",
    "Cursor_Load",
    "Cursor_Unload",
    "Enemy_Alert",
    "Enemy_Investigate",
    "Enemy_Pinned",
    "Enemy_Retreat",
    "Enemy_Radio",
    "Eye_Detection",
    "Units_Big",
    "Units_Small",
    "COVER_0",
    "COVER_1",
    "COVER_2",
];

/// The 16 x 16 icons of the units' rows (design/icone-unita-16.md, first draft 2026-12-20, retouched by the director),
/// each its own picture in `ui/v01/icone16/`, named `icone16/<name>` among the art: the types (a black square, a white
/// sign), then the states (a coloured sign edged black); the radio's and the eye's frames one file each.
pub const ICONS16: [&str; 34] = [
    "lanciafiamme",
    "mortaio",
    "kamikaze",
    "cane",
    "capo",
    "moto",
    "buggy",
    "tecnica",
    "camion_corazzato",
    "carro_rottami",
    "semovente",
    "carro_capo",
    "jeep",
    "camion",
    "semicingolato",
    "guaritore",
    "mercante",
    "lettore",
    "allerta",
    "indaga",
    "indaga_cerca",
    "inchiodato",
    "ritirata",
    "radio_0",
    "radio_1",
    "radio_2",
    "radio_3",
    "occhio_0",
    "occhio_1",
    "occhio_2",
    "occhio_3",
    "occhio_4",
    "resa",
    "in_cura",
];

/// The powers' icons of the soldier's expanded card (the director's mockup, design/interfaccia-v01/carta-espansa/
/// icone.js: 12 x 12 cells of 2 px with their white edge, 28 px), each its own picture in `ui/v01/poteri/`, named
/// `poteri/<power id>` among the art; `lock` the padlock of a power not yet opened.
pub const POWER_ICONS: [&str; 20] = [
    "learn_fast", "storm", "flash", "grenades", "recon", "binoculars", "thermal", "satchel", "toolbox", "shaped", "heal",
    "stims", "cold_blood", "suppress", "anti_inf", "anti_mat", "fifty", "rpg", "mines", "lock",
];

/// The active modules drawn as icons in the tank's system boxes (design/ratti-nuove-unita.md §3), each its own 28 x 28
/// picture in `ui/v01/moduli/` (tools/icone16/moduli.py), named `moduli/<id>` among the art, with its grey twin
/// `moduli/<id>_spento` made at load (expanded_card.rs `grey_icons`): the pulse shield, the automatic turret, the scout
/// drone, the Jump Jets, the robot arm.
pub const MODULE_ICONS: [&str; 5] = ["pulse_shield", "auto_turret", "scout_drone", "jump_jets", "robot_arm"];

/// Loads every piece and sprite, sampled pixel by pixel (a pixel of the drawing stays one block at any scale).
pub fn load_art(assets: &AssetServer) -> HashMap<String, Handle<Image>> {
    layout()
        .pieces
        .keys()
        .map(String::as_str)
        .chain(SPRITES)
        .map(str::to_owned)
        .chain(ICONS16.iter().map(|n| format!("icone16/{n}")))
        .chain(POWER_ICONS.iter().map(|n| format!("poteri/{n}")))
        .chain(MODULE_ICONS.iter().map(|n| format!("moduli/{n}")))
        .chain(layout().buttons.keys().flat_map(|k| {
            let frame = k.starts_with("SQ_").then(|| format!("{k}_FRAME"));
            std::iter::once(k.clone()).chain(frame)
        }))
        .map(|name| {
            let h = assets
                .load_builder()
                .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
                .load(format!("ui/v01/{name}.png"));
            (name, h)
        })
        .collect()
}

/// How many of `n` segments a fraction `k` lights: a segment a 1/n, any part of one lights it, none at 0.
///
/// ```
/// use rustline::presentation::v01::lit_segments;
/// assert_eq!((lit_segments(1.0, 25), lit_segments(0.5, 25), lit_segments(0.001, 25), lit_segments(0.0, 25)), (25, 13, 1, 0));
/// ```
pub fn lit_segments(k: f32, n: usize) -> usize {
    ((k.clamp(0.0, 1.0) * n as f32).ceil() as usize).min(n)
}
