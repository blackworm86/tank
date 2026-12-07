//! The FTL-like panel's layout (design/interfaccia.md): every box, letter size, corner and colour of the tank's block,
//! the squads' cards and the soldier's card, read from `config/interfaccia.json`. The director draws them in the
//! visual editor (`tools/ui-editor/index.html`), which writes the same file; the game reads it again when it changes,
//! so a saved edit shows in play within half a second.
//!
//! Positions are in the interface's logical pixels (1280 x 720): the tank's elements from the panel's corner, the
//! cards' from the card's corner, the soldier card's from its own corner.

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
}

/// The panel's colours, as `#rrggbb` or `#rrggbbaa`.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Palette {
    /// Background of panels and buttons.
    pub bg: String,
    /// Frames and text.
    pub text: String,
    /// Off, empty, waiting.
    pub dim: String,
    /// The empty part of a bar.
    pub empty: String,
    /// Health, integrity.
    pub ok: String,
    /// Experience, the loaded round.
    pub xp: String,
    /// Level, pace.
    pub level: String,
    /// Harm.
    pub bad: String,
    /// Morale while it holds.
    pub morale: String,
    /// Scrap.
    pub gold: String,
    /// The formation's button.
    pub form: String,
}

impl Default for Palette {
    fn default() -> Self {
        let s = |v: &str| v.to_owned();
        Self {
            bg: s("#000000eb"),
            text: s("#ffffff"),
            dim: s("#8a8a8a"),
            empty: s("#1f1f1f"),
            ok: s("#7cff5a"),
            xp: s("#e8e04a"),
            level: s("#ff9a2a"),
            bad: s("#ff2a2a"),
            morale: s("#ffffff"),
            gold: s("#ffd36a"),
            form: s("#9a7cff"),
        }
    }
}

/// The tank's block.
#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct TankBlock {
    /// The block's background: x, y, w on screen; its height follows the lowest row plus `pad`.
    pub panel: Bx,
    /// The vehicle's name.
    pub title: Bx,
    /// The scrap: the gear and the number.
    pub scrap: Bx,
    /// The tank's screen button (K).
    pub k: Bx,
    /// The integrity's segmented bar.
    pub integrity: Bx,
    /// The reload's cell (the coax's heat a thin line at its bottom).
    pub reload: Bx,
    /// The rounds' row: up to four cells across `w`.
    pub rounds: Bx,
    /// The pace button.
    pub speed: Bx,
    /// The formation button.
    pub formation: Bx,
    /// The advanced systems' row: six cells across `w`.
    pub systems: Bx,
}

/// A soldier's square and its marks on the card.
#[derive(Deserialize, Serialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Men {
    /// The first square's middle, from the card's corner.
    pub x: f32,
    /// See `x`.
    pub y: f32,
    /// From one square's middle to the next.
    pub step: f32,
    /// The square's side.
    pub size: f32,
    /// The square's frame.
    pub border: f32,
    /// The square's corners.
    pub r: f32,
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
    /// The card's background: x on screen, y the space under the tank's block, w and h, `gap` to the next card.
    pub panel: Bx,
    /// The frame in the squad's colour.
    pub frame: Bx,
    /// The selection's strip.
    pub strip: Bx,
    /// The number and name.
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
    /// The card: x from the squad card's right edge, y from the hovered square's middle; w, h, r, border.
    pub panel: Bx,
    /// The big square: x, y its middle, w its side.
    pub icon: Bx,
    /// The level squares: the first at x, y; `w` their side, `gap` between them.
    pub pips: Bx,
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
#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Layout {
    /// The colours.
    pub colors: Palette,
    /// The tank's block.
    pub tank: TankBlock,
    /// A squad's card.
    pub card: Card,
    /// The soldier's card.
    pub soldier: SoldierCard,
}

/// The colours, parsed.
#[derive(Clone, Copy, Debug)]
pub struct Pal {
    /// See [`Palette`].
    pub bg: Color,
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
    pub form: Color,
}

impl Layout {
    /// A layout from the file's text.
    ///
    /// ```
    /// use rustline::presentation::ui_layout::{Layout, DEFAULT_JSON};
    /// let l = Layout::parse(DEFAULT_JSON).unwrap();
    /// assert!(l.tank.integrity.n >= 1.0);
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
            text: hex(&c.text),
            dim: hex(&c.dim),
            empty: hex(&c.empty),
            ok: hex(&c.ok),
            xp: hex(&c.xp),
            level: hex(&c.level),
            bad: hex(&c.bad),
            morale: hex(&c.morale),
            gold: hex(&c.gold),
            form: hex(&c.form),
        }
    }

    /// The tank block's height, with or without the systems' row.
    pub fn tank_h(&self, systems: bool) -> f32 {
        let t = &self.tank;
        let low = if systems { t.systems.y + t.systems.h } else { (t.speed.y + t.speed.h).max(t.formation.y + t.formation.h) };
        low + t.panel.pad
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
