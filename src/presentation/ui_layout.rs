//! The FTL-like panel's layout (design/interfaccia.md): every box, letter size, corner and colour of the tank's block,
//! the squads' cards and the soldier's card, read from `config/interfaccia.json`. The director draws them in the
//! drawing (Interface.aseprite) and the numbers go here; the game reads it again when it changes,
//! so a saved edit shows in play within half a second.
//!
//! Positions are in the interface's logical pixels (1280 x 720), measured on the director's drawing
//! (Interface.aseprite): the tank's rows from the window's corner, the cards' pieces from the card's corner.

use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::paint::hex;

/// The layout shipped with the game: the fallback when the file is missing or wrong.
pub const DEFAULT_JSON: &str = include_str!("../../config/interfaccia.json");

/// How often the file's time is checked, in seconds.
const POLL_S: f32 = 0.5;

/// A box, a line of text or a row of boxes. Fields a kind does not use stay 0.
#[derive(Deserialize, Serialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Bx {
    /// Left edge (right edge for a right-aligned text), from its group's corner.
    pub x: f32,
    /// Top edge (a text's middle), from its group's corner.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
    /// Corners' radius.
    pub r: f32,
    /// Frame's width, inside the box.
    pub border: f32,
    /// Letter size (Silkscreen is sharp at multiples of 8).
    pub size: f32,
    /// Space between the pieces of a row.
    pub gap: f32,
    /// Space between the frame and what is inside.
    pub pad: f32,
    /// How many pieces in a row (the integrity's segments).
    pub n: f32,
    /// From one line or piece to the next.
    pub step: f32,
}

/// The interface's colours, as `#rrggbb` or `#rrggbbaa` (design/interfaccia.md: one meaning each, none alike). A
/// colour missing from the file shows magenta.
#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Palette {
    /// Inside buttons and boxes.
    pub bg: String,
    /// Inside the squads' cards and the radio (see-through).
    pub card_bg: String,
    /// Frames and text.
    pub text: String,
    /// Off, waiting.
    pub dim: String,
    /// The empty part of a bar.
    pub empty: String,
    /// Health, integrity, the reload done.
    pub ok: String,
    /// Experience; a man ready for a new level; the loaded round's frame; an armed system.
    pub xp: String,
    /// The pace button; a soldier's level.
    pub level: String,
    /// Harm: low health or integrity, morale broken, dead.
    pub bad: String,
    /// Morale while it holds.
    pub morale: String,
    /// Scrap.
    pub gold: String,
    /// The squads, four at most.
    pub squads: Vec<String>,
    /// The rounds' letters: HEAT.
    pub he: String,
    /// Armour piercing.
    pub ap: String,
    /// Incendiary.
    pub inc: String,
    /// Fragmentation.
    pub frag: String,
    /// The tank's formations, in the game's order: protection (free), column, line, wedge, echelon right, left.
    pub forms: Vec<String>,
    /// The squads' posture tag.
    pub posture: String,
    /// The squads' gait.
    pub gait: String,
    /// A man suppressed.
    pub suppressed: String,
    /// A man pinned.
    pub pinned: String,
    /// Being noticed: the eye, its bar and its arc, below 100 (design/percezione-informazione.md §7) ...
    pub notice: String,
    /// ... and at 100, seen.
    pub spotted: String,
    /// A seen raider's cone.
    pub cone: String,
    /// A raider's last known place, his grey ghost.
    pub ghost: String,
    /// A shot heard and not seen: its "?" and its error circle.
    pub noise: String,
}

/// The tank's rows (the director's drawing, assets in config/interfaccia.json).
#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct TankBlock {
    /// The integrity: `n` segments `gap` apart in a white frame.
    pub integrity: Bx,
    /// The scrap: a white button, the gear and the number; it opens the tank's screen (K).
    pub scrap: Bx,
    /// The options button (the wrench).
    pub options: Bx,
    /// The reload.
    pub reload: Bx,
    /// The first round's cell; the next ones `gap` apart.
    pub rounds: Bx,
    /// The pace button.
    pub speed: Bx,
    /// The formation button.
    pub formation: Bx,
    /// The advanced systems' row: six cells across `w`; when there is one, the cards go under it.
    pub systems: Bx,
}

/// A soldier's square and its marks on the card.
#[derive(Deserialize, Serialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Men {
    /// The first square's corner, from the card's corner.
    pub x: f32,
    /// See `x`.
    pub y: f32,
    /// From one square to the next.
    pub step: f32,
    /// The square's side (the icons are 24).
    pub size: f32,
    /// The morale and health bars' width.
    pub bar_w: f32,
    /// Their distance from the square.
    pub bar_gap: f32,
    /// The experience bar's height.
    pub xp_h: f32,
    /// Its distance under the square.
    pub xp_gap: f32,
    /// A level's square.
    pub pip: f32,
    /// From one level square to the next.
    pub pip_step: f32,
    /// Their distance over the square.
    pub pip_gap: f32,
}

/// A squad's card.
#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Card {
    /// The first card on screen: x, y (under the tank's rows), w, h; `gap` to the next one.
    pub panel: Bx,
    /// The selection's strip.
    pub strip: Bx,
    /// The number and name: x, the letters' middle y.
    pub name: Bx,
    /// The posture's tag: `x` its right edge, `pad` round the word.
    pub posture: Bx,
    /// The gait, right-aligned at `x`.
    pub gait: Bx,
    /// The order's line, right-aligned at `x`.
    pub status: Bx,
    /// The soldiers.
    pub men: Men,
    /// The buttons on the right: the first at x, y; the second `gap` under it; `size` the arrow.
    pub side: Bx,
}

/// The soldier's card under the mouse.
#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct SoldierCard {
    /// The card: x from the squad's buttons' right edge, w, h; it stands level with the soldier.
    pub panel: Bx,
    /// The icon's corner.
    pub icon: Bx,
    /// The role's name.
    pub name: Bx,
    /// The experience bar.
    pub xp: Bx,
    /// The morale bar.
    pub morale: Bx,
    /// The health bar.
    pub health: Bx,
    /// The bars' words: at `x`, each on its bar's middle; `size` 0 hides them.
    pub labels: Bx,
}

/// The whole layout.
/// When the soldier's expanded card opens and closes, seconds (the director's mockup, design/interfaccia-v01/
/// carta-espansa/gioco.js `tick`).
#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(default)]
pub struct CardTimes {
    /// The mouse rests this long on a soldier's card before his expanded card opens.
    pub open_s: f32,
    /// With a card open, the mouse rests this long on the card beside it before the expanded card moves there.
    pub next_s: f32,
    /// The mouse off both cards this long, the expanded card closes.
    pub close_s: f32,
}

impl Default for CardTimes {
    fn default() -> Self {
        Self { open_s: 0.3, next_s: 0.12, close_s: 0.25 }
    }
}

#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Layout {
    /// The colours.
    pub colors: Palette,
    /// The tank's rows.
    pub tank: TankBlock,
    /// A squad's card.
    pub card: Card,
    /// The soldier's card.
    pub soldier: SoldierCard,
    /// A command's tooltip: `pad` round the words, `h` high, `gap` from the command, letters `size`.
    pub tooltip: Bx,
    /// The radio's box: lines `step` apart, `pad` from its edge.
    pub radio: Bx,
    /// Seconds the mouse rests on a thing before its tooltip, the other states of its button or a soldier's detail
    /// card open (the director, 2026-12-15: "almeno un secondo").
    pub hover_delay_s: f32,
    /// The soldier's expanded card (the director, 2026-12-22; super::expanded_card): its own times, apart from
    /// `hover_delay_s`, which stays for the tooltips.
    pub card_open: CardTimes,
    /// Seconds the closed radio stays after its last message, then it fades in a second to its tab alone (legibility
    /// test of 2026-12-15); 0, as shipped, it never fades: the director's four blocks (2026-12-17) keep the radio
    /// always between the two top ones. Open (R or the tab) it always shows.
    pub radio_hide_s: f32,
    /// The least width, in the drawing's pixels (1280x720), of every line drawn over the field: the 3D marks on the
    /// ground (gizmos) and the 2D strokes (sight, fans, minimap); 0 keeps each line its own width. The director chose 4
    /// (2026-12-16, after photos at 2, 4 and 6 px). `RUSTLINE_LINE_PX` overrides it for a photo run.
    pub line_px: f32,
    /// The squad's one sign over the field (the director, 2026-12-17: fewer signs in a fight): its number in a box `w`
    /// by `h` with digits `size`, the morale bar on its left and the suppression bar on its right, `step` wide and
    /// `gap` from the box; lifted `pad` when the men's own icons show under it (the squad chosen, the tactical pause).
    pub sign: Bx,
    /// The sector's lines under the minimap: `gap` under its tab, at most `w` wide (longer lines wrap), letters
    /// `size`, lines `step` apart, `pad` round them on a dark ground.
    pub objective: Bx,
    /// The wedge toward whoever last hurt the tank: on the edge of the field's box (`x` in from the sides, `y` down from
    /// the top, `pad` up from the foot, clear of the panels), `size` long, for `hit_s` seconds of the fight, fading.
    pub hit: Bx,
    /// See `hit`.
    pub hit_s: f32,
    /// The marks on each unit over the field: its icons over its figure, its health bar under it
    /// ([`super::unit_marks`]; the director, 2026-12-20).
    pub marks: super::unit_marks::MarksCfg,
}

/// The colours, parsed.
#[derive(Clone, Debug)]
pub struct Pal {
    /// See [`Palette`].
    pub bg: Color,
    /// See [`Palette`].
    pub card_bg: Color,
    /// See [`Palette`].
    pub text: Color,
    /// See [`Palette`].
    pub dim: Color,
    /// See [`Palette`].
    pub empty: Color,
    /// See [`Palette`].
    pub ok: Color,
    /// See [`Palette`].
    pub xp: Color,
    /// See [`Palette`].
    pub level: Color,
    /// See [`Palette`].
    pub bad: Color,
    /// See [`Palette`].
    pub morale: Color,
    /// See [`Palette`].
    pub gold: Color,
    /// See [`Palette`].
    pub squads: Vec<Color>,
    /// See [`Palette`].
    pub he: Color,
    /// See [`Palette`].
    pub ap: Color,
    /// See [`Palette`].
    pub inc: Color,
    /// See [`Palette`].
    pub frag: Color,
    /// See [`Palette`].
    pub forms: Vec<Color>,
    /// See [`Palette`].
    pub posture: Color,
    /// See [`Palette`].
    pub gait: Color,
    /// See [`Palette`].
    pub suppressed: Color,
    /// See [`Palette`].
    pub pinned: Color,
    /// See [`Palette`].
    pub notice: Color,
    /// See [`Palette`].
    pub spotted: Color,
    /// See [`Palette`].
    pub cone: Color,
    /// See [`Palette`].
    pub ghost: Color,
    /// See [`Palette`].
    pub noise: Color,
}

impl Pal {
    /// Squad `i`'s colour (round the four).
    pub fn squad(&self, i: usize) -> Color {
        self.squads.get(i % self.squads.len().max(1)).copied().unwrap_or(self.text)
    }

    /// Formation `i`'s colour.
    pub fn form(&self, i: usize) -> Color {
        self.forms.get(i).copied().unwrap_or(self.text)
    }

    /// A round's colour, by its id in config/game.toml.
    pub fn shell(&self, id: &str) -> Color {
        match id {
            "he" => self.he,
            "ap" => self.ap,
            "inc" => self.inc,
            "frag" => self.frag,
            _ => self.text,
        }
    }
}

impl Layout {
    /// A layout from the file's text.
    ///
    /// ```
    /// use rustline::presentation::ui_layout::{Layout, DEFAULT_JSON};
    /// let l = Layout::parse(DEFAULT_JSON).unwrap();
    /// assert!(l.tank.integrity.n >= 1.0);
    /// assert_eq!(l.colors.squads.len(), 4);
    /// assert!(Layout::parse("{ not json").is_err());
    /// ```
    pub fn parse(s: &str) -> Result<Self, String> {
        serde_json::from_str(s).map_err(|e| e.to_string())
    }

    /// The colours, parsed (a wrong one shows magenta).
    pub fn pal(&self) -> Pal {
        let c = &self.colors;
        Pal {
            bg: hex(&c.bg),
            card_bg: hex(&c.card_bg),
            text: hex(&c.text),
            dim: hex(&c.dim),
            empty: hex(&c.empty),
            ok: hex(&c.ok),
            xp: hex(&c.xp),
            level: hex(&c.level),
            bad: hex(&c.bad),
            morale: hex(&c.morale),
            gold: hex(&c.gold),
            squads: c.squads.iter().map(|s| hex(s)).collect(),
            he: hex(&c.he),
            ap: hex(&c.ap),
            inc: hex(&c.inc),
            frag: hex(&c.frag),
            forms: c.forms.iter().map(|s| hex(s)).collect(),
            posture: hex(&c.posture),
            gait: hex(&c.gait),
            suppressed: hex(&c.suppressed),
            pinned: hex(&c.pinned),
            notice: hex(&c.notice),
            spotted: hex(&c.spotted),
            cone: hex(&c.cone),
            ghost: hex(&c.ghost),
            noise: hex(&c.noise),
        }
    }

    /// Where the first squad card starts: under the systems' row when the tank has systems.
    pub fn cards_y(&self, systems: bool) -> f32 {
        let t = &self.tank;
        if systems { self.card.panel.y.max(t.systems.y + t.systems.h + self.card.panel.gap) } else { self.card.panel.y }
    }

    /// How much of the radio's box shows (1 all, 0 its tab alone): open, always; closed, `last` the time of its last
    /// message (None: none yet) and `now` the clock's.
    pub fn radio_shown(&self, open: bool, last: Option<f32>, now: f32) -> f32 {
        if open || self.radio_hide_s <= 0.0 {
            return 1.0;
        }
        last.map_or(0.0, |t| (self.radio_hide_s + 1.0 - (now - t)).clamp(0.0, 1.0))
    }
}

/// The layout in use, and where it came from.
#[derive(Resource, Debug)]
pub struct UiLayout {
    /// The layout.
    pub l: Layout,
    /// Its colours.
    pub pal: Pal,
    path: Option<PathBuf>,
    stamp: Option<SystemTime>,
    wait: f32,
}

impl Default for UiLayout {
    fn default() -> Self {
        let l = Layout::parse(DEFAULT_JSON).unwrap_or_default();
        Self { pal: l.pal(), l, path: None, stamp: None, wait: 0.0 }
    }
}

impl UiLayout {
    /// The layout read from `path`, watched for changes; the shipped one if it cannot be read.
    pub fn watch(path: &Path) -> Self {
        let mut me = Self { path: Some(path.to_path_buf()), ..default() };
        me.reload();
        me
    }

    /// Reads the file again if its time changed. True when a new layout was taken; a wrong file keeps the old one.
    pub fn reload(&mut self) -> bool {
        let Some(path) = &self.path else { return false };
        let stamp = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        if stamp.is_none() || stamp == self.stamp {
            return false;
        }
        self.stamp = stamp;
        match std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|s| Layout::parse(&s)) {
            Ok(l) => {
                self.pal = l.pal();
                self.l = l;
                true
            }
            Err(e) => {
                eprintln!("rustline: {} non si legge, resta l'interfaccia di prima: {e}", path.display());
                false
            }
        }
    }
}

impl UiLayout {
    /// [`Layout::line_px`], or `RUSTLINE_LINE_PX` when set (photo runs comparing widths).
    pub fn line_px(&self) -> f32 {
        static OVERRIDE: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
        OVERRIDE.get_or_init(|| std::env::var("RUSTLINE_LINE_PX").ok().and_then(|v| v.parse().ok())).unwrap_or(self.l.line_px)
    }
}

/// Reads the layout's file again when it changes (the editor saved it).
pub fn reload_layout(time: Res<Time<Real>>, mut lay: ResMut<UiLayout>) {
    lay.wait -= time.delta_secs();
    if lay.wait > 0.0 {
        return;
    }
    lay.wait = POLL_S;
    if lay.reload() {
        println!("rustline: interfaccia ricaricata");
    }
}
