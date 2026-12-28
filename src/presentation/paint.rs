//! The 2D layer over the 3D view, drawn like the JS prototype's canvas (index.html `text`, js/hud.js `rrect`, `panel`,
//! `bar`, `button`): every frame the interface systems call [`Paint`]'s shapes in the JS's logical pixels (1280 x 720,
//! scaled to the window's height as the JS scales its canvas), and [`flush_paint`] lays them out on a pool of Bevy UI
//! nodes kept from frame to frame.
//!
//! Why Bevy UI and not a 2D camera with sprites: the JS HUD is panels with rounded corners and borders, text, bars and
//! buttons, which Bevy UI draws natively (border radius, borders, text with its font, clipping, z order, click
//! testing in the same pixels); the few drawn shapes that are not boxes (lines, arcs, the minimap's marks) are thin
//! rotated boxes and images. A shape list rebuilt each frame keeps the JS's draw order and lets the port follow the JS
//! function by function (production/porting-plan.md, "Interfaccia").
//!
//! The font is Fira Sans (SIL OFL, copied from Bevy's own `bevy_feathers` assets into `assets/fonts/`): the JS asks for
//! Trebuchet MS, a system font that cannot ship, and Bevy's built-in font has no accented letters.

use bevy::{prelude::*, text::FontSize, ui::Overflow};

/// The director's canvas: 1280 x 720 logical pixels (index.html `H`; interface v01). The window shows at least that
/// much: the canvas grows wider in a wide window, taller in a narrow one ([`canvas_scale`]).
pub const LOGICAL_H: f32 = 720.0;
/// See [`LOGICAL_H`].
pub const LOGICAL_W: f32 = 1280.0;

/// Screen pixels per pixel of the drawing for a window `win_w` by `win_h` screen pixels: the largest whole number that
/// keeps all of 1280 x 720 on screen (the director, 2026-12-19: «L'ingrandimento deve essere sempre intero»; every
/// pixel of the drawing the same size), the spare room given to the four blocks' layout (the director, 2026-12-17:
/// they keep to the screen's edges at any shape of window). A window smaller than 1280 x 720 shrinks the drawing to
/// fit, the one case a whole number cannot cover.
///
/// ```
/// use rustline::presentation::paint::canvas_scale;
/// assert_eq!(canvas_scale(1280.0, 720.0), 1.0);
/// assert_eq!(canvas_scale(1920.0, 1080.0), 1.0); // the canvas 1920 x 1080
/// assert_eq!(canvas_scale(2560.0, 1440.0), 2.0);
/// assert_eq!(canvas_scale(3440.0, 1440.0), 2.0); // 21:9: 1720 x 720
/// assert_eq!(canvas_scale(3840.0, 2160.0), 3.0);
/// assert_eq!(canvas_scale(640.0, 360.0), 0.5);
/// ```
pub fn canvas_scale(win_w: f32, win_h: f32) -> f32 {
    let fit = (win_w / LOGICAL_W).min(win_h / LOGICAL_H);
    // a hair under a whole number (a window's size read back as 2559.9999) is still that number
    if fit >= 1.0 { (fit + 1e-4).floor() } else { fit.max(0.1) }
}

/// A point in a window `win_w` by `win_h` (the cursor's, in the window's physical pixels, as the sizes) in the canvas'
/// logical pixels: the unit of every rectangle the HUD draws and keeps.
pub fn to_logical(win_w: f32, win_h: f32, at: Vec2) -> Vec2 {
    at / canvas_scale(win_w, win_h)
}

/// The interface's blocks (the director, 2026-12-17), each drawn at its place on the 1280 x 720 drawing and kept to
/// the screen's edges as the window's shape changes: the tank's top left, the view's (the view's buttons, the minimap,
/// the settings) top right, the radio between them, as far left as drawn and stretched over all the width there is to
/// spare ([`Paint::radio_extra`], [`Paint::piece_wide`]), the squads' and orders' bottom left; the big map in the
/// middle. [`Zone::Screen`] is the screen itself (what
/// stands over the world, the menus at the mouse).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Zone {
    /// See [`Zone`].
    #[default]
    Screen,
    /// See [`Zone`].
    Tank,
    /// See [`Zone`].
    Radio,
    /// See [`Zone`].
    View,
    /// See [`Zone`].
    Squads,
    /// See [`Zone`].
    Middle,
}

/// The fonts, loaded at start.
#[derive(Resource, Clone, Debug, Default)]
pub struct HudFonts {
    /// Fira Sans Regular.
    pub regular: Handle<Font>,
    /// Fira Sans Bold.
    pub bold: Handle<Font>,
    /// The Aseprite font (David Capello, CC BY 4.0, made a TrueType font by tools/ui-import): the interface's pixel
    /// letters, as the director draws them; 7 px a pixel of the font a pixel of the screen, 14 px two. No smoothing.
    pub pixel: Handle<Font>,
}

/// The Aseprite font's advance, in its pixels, of the codes 32 to 255 (tools/ui-import writes the file).
static PIXEL_WIDTHS: std::sync::LazyLock<Vec<u32>> =
    std::sync::LazyLock::new(|| include_str!("../../assets/fonts/AsepriteFont.widths").split_whitespace().filter_map(|w| w.parse().ok()).collect());

/// The director's pictures (assets/ui, from tools/ui-import): the soldiers' and vehicles' icons, white on black, and
/// their dead variants (black on white), the three pointers, the gear and the wrench.
#[derive(Clone, Debug, Default)]
pub struct UiArt {
    /// Soldiers, 24 x 24 each, four a row: recruit, scout, rifle, medic / machine gun, sniper, anti-tank, engineer.
    pub units: Handle<Image>,
    /// The same, dead.
    pub units_dead: Handle<Image>,
    /// Vehicles, 36 x 24 each: support tank, tank destroyer.
    pub vehicles: Handle<Image>,
    /// The same, destroyed.
    pub vehicles_dead: Handle<Image>,
    /// Pointers, 16 x 24 each, 24 apart: normal, over a command, attack.
    pub cursors: Handle<Image>,
    /// The scrap's gear.
    pub gear: Handle<Image>,
    /// The options' wrench.
    pub wrench: Handle<Image>,
    /// The director's interface v01 (design/interfaccia-v01.md), by piece or sprite name.
    pub v01: std::collections::HashMap<String, Handle<Image>>,
}

/// Where a kind's icon sits: (vehicle sheet, cell). The soldiers by their role, the raiders by theirs, the armoured
/// vehicles on the vehicles' sheet; None for what has no icon yet (dogs, civilians, soft vehicles).
pub fn icon_cell(kind: &str) -> Option<(bool, u32)> {
    let k = kind.strip_prefix("r_").unwrap_or(kind);
    Some(match k {
        "recruit" | "rabble" => (false, 0),
        "scout" => (false, 1),
        "rifle" | "radio" | "bomber" | "flame" | "mortar" | "boss" => (false, 2),
        "medic" => (false, 3),
        "mg" => (false, 4),
        "sniper" => (false, 5),
        "at" | "rpg" => (false, 6),
        "eng" => (false, 7),
        "ltank" | "tank" | "htrack" => (true, 0),
        "td" | "spg" => (true, 1),
        _ => return None,
    })
}

/// Loads [`HudFonts`] and the director's pictures into [`Paint::art`].
pub fn load_fonts(mut commands: Commands, assets: Res<AssetServer>, mut paint: ResMut<Paint>) {
    paint.art = Some(UiArt {
        units: assets.load("ui/units.png"),
        units_dead: assets.load("ui/units-dead.png"),
        vehicles: assets.load("ui/vehicles.png"),
        vehicles_dead: assets.load("ui/vehicles-dead.png"),
        cursors: assets.load("ui/cursors.png"),
        gear: assets.load("ui/gear.png"),
        wrench: assets.load("ui/wrench.png"),
        v01: super::v01::load_art(&assets),
    });
    commands.insert_resource(HudFonts {
        regular: assets.load("fonts/FiraSans-Regular.ttf"),
        bold: assets.load("fonts/FiraSans-Bold.ttf"),
        pixel: assets.load("fonts/AsepriteFont.ttf"),
    });
}

/// Where a text sits on its x (the canvas' `textAlign`); its y is always its middle (`textBaseline = 'middle'`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    /// x is the text's left end.
    Left,
    /// x is its middle.
    #[default]
    Center,
    /// x is its right end.
    Right,
}

/// One shape.
#[derive(Clone, Debug, PartialEq)]
enum Shape {
    /// A box: fill, border colour and width, corner radius, turned by `rot` radians clockwise round its centre.
    Rect { x: f32, y: f32, w: f32, h: f32, fill: Color, stroke: Color, lw: f32, r: f32, rot: f32 },
    /// A line of text.
    Text { x: f32, y: f32, s: String, size: f32, col: Color, align: Align, bold: bool, pixel: bool },
    /// An image stretched over a box, turned by `rot` radians clockwise round its centre.
    Image { x: f32, y: f32, w: f32, h: f32, img: Handle<Image>, tint: Color, rot: f32, src: Option<Rect> },
    /// An image cut round, over the box round the circle.
    Disc { x: f32, y: f32, r: f32, img: Handle<Image> },
}

/// A group of shapes clipped to a box (the canvas' `clip()`), drawn after the groups before it.
#[derive(Clone, Debug, Default)]
struct Layer {
    clip: Option<Rect>,
    shapes: Vec<Shape>,
}

/// The lens (super::lens) as a canvas has it, for the tags beside the cursor ([`Paint::tag_at`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum LensAt {
    /// Not on the screen.
    #[default]
    Off,
    /// Round the cursor, this many logical pixels to its ring.
    Ring(f32),
    /// The canvas is the lens's own.
    Inside,
}

/// The shapes of this frame, in the JS's logical pixels, and the mouse.
///
/// ```
/// use rustline::presentation::paint::{Align, Paint};
/// let mut p = Paint::default();
/// p.begin(2560.0, 1440.0, None, false);
/// assert_eq!((p.w, p.scale), (1280.0, 2.0));
/// p.panel(14.0, 14.0, 230.0, 106.0);
/// p.text("APC", 24.0, 29.0, 12.0, bevy::color::Color::WHITE, Align::Left);
/// assert_eq!(p.shape_count(), 3);
/// ```
#[derive(Resource, Clone, Debug, Default)]
pub struct Paint {
    layers: Vec<Layer>,
    cur: usize,
    /// The canvas' logical width (the window's width over [`Paint::scale`]) and height ([`LOGICAL_H`]).
    pub w: f32,
    /// See [`Paint::w`].
    pub h: f32,
    /// Window pixels per logical pixel: [`canvas_scale`]'s whole number of screen pixels over [`Paint::dpi`].
    pub scale: f32,
    /// Screen pixels per window pixel (Windows' zoom: 1.25 at 125 %), set before [`Paint::begin`]; 0 is 1.
    pub dpi: f32,
    /// The least width of a line or a dash, in logical pixels (0: as each caller asks; the interface's `line_px`).
    pub min_lw: f32,
    /// The mouse in logical pixels (off screen: far away).
    pub mouse: Vec2,
    /// The left button went down this frame and no button took it yet.
    pub click: bool,
    /// The squads' cards on screen, as the HUD last drew them: a click there is the card's, not the map's.
    pub cards: Vec<Rect>,
    /// Our men's role symbols this frame: a mark lying over another is drawn see-through (the director's rule R21); the
    /// cover shields check them.
    pub marks: Vec<Rect>,
    /// [`Paint::marks`] of the frame before, for marks drawn before the symbols in the frame.
    pub marks_was: Vec<Rect>,
    /// The cover shields drawn so far this frame: a shield over another is see-through too.
    pub shields: Vec<Rect>,
    /// The commands drawn this frame that name their key in their tooltip ("Officina … (K)"): with Alt held each
    /// shows its key on its corner.
    pub keyed: Vec<(Rect, String)>,
    /// A modal question is open: only the buttons drawn after [`Paint::modal`] answer.
    modal: bool,
    solid: Vec<Rect>,
    solid_was: Vec<Rect>,
    hot: bool,
    hot_was: bool,
    /// The tooltip of the command under the mouse: its words and the command's box.
    pub tip: Option<(String, Rect)>,
    /// The director's pictures, once loaded.
    pub art: Option<UiArt>,
    /// Real seconds since the game began, at this frame (for [`Paint::rested`]).
    pub now: f32,
    /// How long the mouse rests on a thing before what it shows opens (tooltips, the other states of a button, the
    /// soldier's detail card): `hover_delay_s` in config/interfaccia.json.
    pub linger_s: f32,
    /// The lens, for the tags beside the cursor ([`Paint::tag_at`]).
    pub lens: LensAt,
    rests: Vec<(u64, f32)>,
    rests_seen: Vec<u64>,
    /// The block being drawn ([`Paint::zone`]) and its offset from the drawing to the screen.
    zone: Zone,
    off: Vec2,
    /// The mouse on the screen ([`Paint::mouse`] is it in the block being drawn).
    mouse_raw: Vec2,
    /// The soldier's expanded card's box on the screen, the mouse in it (super::expanded_card): the mouse is the card's
    /// alone, no other box is under it ([`Paint::hover`]), it is over the interface ([`Paint::over_ui`]) and the
    /// left click goes to [`Paint::card_click`] only.
    pub grab: Option<Rect>,
    /// The left click, the mouse on the expanded card (see `grab`).
    pub card_click: bool,
}

impl Paint {
    /// Starts a frame: the window's size in logical window pixels, the cursor there, and whether the left button went
    /// down this frame. The shapes of the frame before are dropped.
    pub fn begin(&mut self, win_w: f32, win_h: f32, cursor: Option<Vec2>, click: bool) {
        // the whole number counted in the screen's own pixels, so a zoomed Windows keeps them even too
        let dpi = if self.dpi > 0.0 { self.dpi } else { 1.0 };
        self.scale = canvas_scale(win_w * dpi, win_h * dpi) / dpi;
        self.w = win_w / self.scale;
        self.h = win_h / self.scale;
        let scale = self.scale;
        self.mouse_raw = cursor.map_or(Vec2::splat(-1e6), |c| c / scale);
        self.zone = Zone::Screen;
        self.off = Vec2::ZERO;
        self.mouse = self.mouse_raw;
        self.click = click;
        self.modal = false;
        self.solid_was = std::mem::take(&mut self.solid);
        self.marks_was = std::mem::take(&mut self.marks);
        self.shields.clear();
        self.keyed.clear();
        self.hot_was = std::mem::take(&mut self.hot);
        self.tip = None;
        // a rest nobody asked about last frame is over: the mouse left it
        let seen = std::mem::take(&mut self.rests_seen);
        self.rests.retain(|(k, _)| seen.contains(k));
        for l in &mut self.layers {
            l.shapes.clear();
            l.clip = None;
        }
        if self.layers.is_empty() {
            self.layers.push(Layer::default());
        }
        self.layers.truncate(1);
        self.cur = 0;
    }

    /// Where a tag of the cursor's goes, of this `size`, `by` its usual step from `at`: with the lens round the cursor
    /// ([`LensAt`]) just outside its ring, above or below as `by` says and on the other side when there is no room, so
    /// it reads whole; `None` on the lens's own canvas, which would cut it.
    pub fn tag_at(&self, at: Vec2, by: Vec2, size: Vec2) -> Option<Vec2> {
        const GAP: f32 = 6.0;
        match self.lens {
            LensAt::Off => Some(at + by),
            LensAt::Inside => None,
            LensAt::Ring(r) => {
                let (up, down) = (at.y - r - GAP - size.y, at.y + r + GAP);
                let y = if (by.y < 0.0 && up >= 0.0) || down + size.y > self.h { up } else { down };
                Some(Vec2::new((at.x - size.x / 2.0).min(self.w - size.x).max(0.0), y))
            }
        }
    }

    /// Starts a frame of the lens's own canvas (super::lens), `d` pixels a side, from the screen's `of`: its scale, its
    /// pictures and its clock; the mouse in the middle, no click, nothing of the interface under it.
    pub fn begin_lens(&mut self, of: &Paint, d: f32) {
        self.dpi = of.dpi;
        // the window's size only feeds the scale and the canvas, both put right after
        self.begin(LOGICAL_W, LOGICAL_H, None, false);
        (self.w, self.h, self.scale) = (d, d, of.scale);
        (self.min_lw, self.now, self.linger_s) = (of.min_lw, of.now, of.linger_s);
        (self.mouse_raw, self.mouse) = (Vec2::splat(d / 2.0), Vec2::splat(d / 2.0));
        self.lens = LensAt::Inside;
        if self.art.is_none() {
            self.art.clone_from(&of.art);
        }
    }

    /// Drops the shapes that lie wholly off a canvas `d` pixels a side: the lens's are most of the field's.
    pub fn keep_within(&mut self, d: f32) {
        let canvas = Rect::new(0.0, 0.0, d, d);
        for l in &mut self.layers {
            l.shapes.retain(|s| {
                // a turned box or a line of text by the circle round it: enough for what is off the canvas
                let (at, half) = match s {
                    Shape::Rect { x, y, w, h, rot, .. } | Shape::Image { x, y, w, h, rot, .. } => {
                        let half = Vec2::new(*w, *h) / 2.0;
                        (Vec2::new(*x, *y) + half, if *rot == 0.0 { half } else { Vec2::splat(half.length()) })
                    }
                    Shape::Text { x, y, s, size, bold, pixel, .. } => {
                        let w = if *pixel { Self::measure_px(s, *size) } else { Self::measure(s, *size, *bold) };
                        (Vec2::new(*x, *y), Vec2::new(w, *size))
                    }
                    Shape::Disc { x, y, r, .. } => (Vec2::new(*x, *y), Vec2::splat(*r)),
                };
                !canvas.intersect(Rect::from_center_half_size(at, half.max(Vec2::splat(0.5)))).is_empty()
            });
        }
    }

    /// How many shapes this frame holds (all layers).
    pub fn shape_count(&self) -> usize {
        self.layers.iter().map(|l| l.shapes.len()).sum()
    }

    /// The texts drawn this frame, in order (for tests and the automatic runs).
    pub fn texts(&self) -> impl Iterator<Item = &str> {
        self.layers.iter().flat_map(|l| l.shapes.iter()).filter_map(|s| match s {
            Shape::Text { s, .. } => Some(s.as_str()),
            _ => None,
        })
    }

    /// From here on the shapes are clipped to the box (the canvas' `save(); rect(); clip()`), until [`Paint::unclip`].
    pub fn clip(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let r = self.zoned(Rect::new(x, y, x + w, y + h));
        self.layers.push(Layer { clip: Some(r), shapes: Vec::new() });
        self.cur = self.layers.len() - 1;
    }

    /// Ends a [`Paint::clip`]: the next shapes go over everything drawn so far, unclipped.
    pub fn unclip(&mut self) {
        self.layers.push(Layer::default());
        self.cur = self.layers.len() - 1;
    }

    fn push(&mut self, mut s: Shape) {
        if self.off != Vec2::ZERO {
            let (Shape::Rect { x, y, .. } | Shape::Text { x, y, .. } | Shape::Image { x, y, .. } | Shape::Disc { x, y, .. }) = &mut s;
            *x += self.off.x;
            *y += self.off.y;
        }
        self.layers[self.cur].shapes.push(s);
    }

    /// Where block `z`'s drawing lies on the screen: its offset from the drawing's place, the spare width and height
    /// of the canvas (over 1280 x 720) given to the edges it keeps to.
    ///
    /// ```
    /// use bevy::math::Vec2;
    /// use rustline::presentation::paint::{Paint, Zone};
    /// let mut p = Paint::default();
    /// p.begin(3440.0, 1440.0, None, false); // 21:9 at 2x, the canvas 1720 x 720
    /// assert_eq!(p.zone_off(Zone::Tank), Vec2::ZERO);
    /// assert_eq!(p.zone_off(Zone::View), Vec2::new(440.0, 0.0));
    /// assert_eq!(p.zone_off(Zone::Radio), Vec2::ZERO); // it grows instead: radio_extra
    /// assert_eq!(p.radio_extra(), 440.0);
    /// p.begin(2560.0, 1600.0, None, false); // 16:10 at 2x, the canvas 800 high
    /// assert_eq!(p.zone_off(Zone::Squads), Vec2::new(0.0, 80.0));
    /// assert_eq!(p.zone_off(Zone::View), Vec2::ZERO);
    /// p.begin(1920.0, 1080.0, None, false); // 1x: the canvas 1920 x 1080
    /// assert_eq!(p.zone_off(Zone::View), Vec2::new(640.0, 0.0));
    /// assert_eq!(p.zone_off(Zone::Squads), Vec2::new(0.0, 360.0));
    /// assert_eq!(p.zone_off(Zone::Middle), Vec2::new(320.0, 180.0));
    /// ```
    pub fn zone_off(&self, z: Zone) -> Vec2 {
        // whole pixels of the drawing: a block half a pixel over would draw its pixels uneven
        let (ex, ey) = ((self.w - LOGICAL_W).max(0.0).floor(), (self.h - LOGICAL_H).max(0.0).floor());
        match z {
            Zone::Screen | Zone::Tank | Zone::Radio => Vec2::ZERO,
            Zone::View => Vec2::new(ex, 0.0),
            Zone::Squads => Vec2::new(0.0, ey),
            Zone::Middle => Vec2::new((ex / 2.0).floor(), (ey / 2.0).floor()),
        }
    }

    /// From here on the shapes are drawn, and the mouse read, in block `z` ([`Zone`]): at the drawing's own
    /// coordinates, moved onto the screen by the block's offset. A system that draws in a block goes back to
    /// [`Zone::Screen`] before it ends.
    pub fn zone(&mut self, z: Zone) {
        self.zone = z;
        self.off = self.zone_off(z);
        self.mouse = self.mouse_raw - self.off;
    }

    /// The block being drawn.
    pub fn current_zone(&self) -> Zone {
        self.zone
    }

    /// A box of the block being drawn, on the screen (for the boxes kept past the frame: the cards, the buttons other
    /// systems test).
    pub fn zoned(&self, r: Rect) -> Rect {
        Rect::from_corners(r.min + self.off, r.max + self.off)
    }

    /// The mouse on the screen, whatever block is being drawn.
    pub fn mouse_screen(&self) -> Vec2 {
        self.mouse_raw
    }

    /// A filled box (`fillRect`).
    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: Color) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        self.push(Shape::Rect { x, y, w, h, fill: col, stroke: Color::NONE, lw: 0.0, r: 0.0, rot: 0.0 });
    }

    /// A box's edge only (`strokeRect`).
    pub fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: Color, lw: f32) {
        self.push(Shape::Rect { x: x - lw / 2.0, y: y - lw / 2.0, w: w + lw, h: h + lw, fill: Color::NONE, stroke: col, lw, r: 0.0, rot: 0.0 });
    }

    /// A box with corners of radius `r`, filled, and framed `lw` wide inside its edge (the interface layout's boxes,
    /// src/presentation/ui_layout.rs).
    #[allow(clippy::too_many_arguments)]
    pub fn boxed(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, fill: Color, edge: Color, lw: f32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        self.push(Shape::Rect { x, y, w, h, fill, stroke: if lw > 0.0 { edge } else { Color::NONE }, lw: lw.max(0.0), r: r.max(0.0), rot: 0.0 });
    }

    /// A box with rounded corners, filled and edged (js/hud.js `rrect`: the edge 1.5 px).
    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, fill: Option<Color>, stroke: Option<Color>) {
        self.push(Shape::Rect {
            x,
            y,
            w,
            h,
            fill: fill.unwrap_or(Color::NONE),
            stroke: stroke.unwrap_or(Color::NONE),
            lw: if stroke.is_some() { 1.5 } else { 0.0 },
            r,
            rot: 0.0,
        });
    }

    /// A box turned by `rot` radians clockwise round its centre (cx, cy).
    pub fn rot_rect(&mut self, cx: f32, cy: f32, w: f32, h: f32, rot: f32, fill: Color) {
        self.push(Shape::Rect { x: cx - w / 2.0, y: cy - h / 2.0, w, h, fill, stroke: Color::NONE, lw: 0.0, r: 0.0, rot });
    }

    /// A disc and/or a ring (`arc(0, 2π)`).
    pub fn circle(&mut self, x: f32, y: f32, r: f32, fill: Option<Color>, stroke: Option<(Color, f32)>) {
        let (sc, lw) = stroke.unwrap_or((Color::NONE, 0.0));
        let rr = r + lw / 2.0;
        self.push(Shape::Rect { x: x - rr, y: y - rr, w: rr * 2.0, h: rr * 2.0, fill: fill.unwrap_or(Color::NONE), stroke: sc, lw, r: rr, rot: 0.0 });
    }

    /// A straight line `lw` wide (a thin turned box).
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, col: Color, lw: f32) {
        let lw = lw.max(self.min_lw);
        let d = Vec2::new(x1 - x0, y1 - y0);
        let len = d.length();
        if len < 0.01 {
            return;
        }
        self.rot_rect((x0 + x1) / 2.0, (y0 + y1) / 2.0, len, lw, d.y.atan2(d.x), col);
    }

    /// The canvas with `margin` logical pixels round it: what lies outside is never drawn, so a line or a dash
    /// pattern is cut to it first ([`clip_segment`]).
    pub fn canvas(&self, margin: f32) -> Rect {
        Rect::new(-margin, -margin, self.w + margin, self.h + margin)
    }

    /// A dashed line (`setLineDash([on, off])`), its dashes only where it crosses the canvas: a point projected far
    /// off the screen would otherwise make one dash every few pixels of its whole length.
    #[allow(clippy::too_many_arguments)]
    pub fn dashed(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, col: Color, lw: f32, on: f32, off: f32) {
        let lw = lw.max(self.min_lw);
        let a = Vec2::new(x0, y0);
        let d = Vec2::new(x1, y1) - a;
        let len = d.length();
        if len < 0.01 {
            return;
        }
        let Some((t0, t1)) = clip_segment(a, Vec2::new(x1, y1), self.canvas(CANVAS_MARGIN)) else { return };
        let (len, period) = (t1 * len, (on + off).max(0.1));
        let u = d / d.length();
        // from the first whole period at or before where the line enters the canvas, so the pattern stays put
        let mut t = ((t0 * d.length()) / period).floor() * period;
        while t < len {
            let e = (t + on).min(len);
            self.line(a.x + u.x * t, a.y + u.y * t, a.x + u.x * e, a.y + u.y * e, col, lw);
            t += on + off;
        }
    }

    /// A polyline through the points.
    pub fn polyline(&mut self, pts: &[Vec2], col: Color, lw: f32) {
        for p in pts.windows(2) {
            self.line(p[0].x, p[0].y, p[1].x, p[1].y, col, lw);
        }
    }

    /// An arc of a circle round (x, y) from angle a0 to a1 (radians, canvas convention: 0 to the right, clockwise),
    /// in straight pieces.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, x: f32, y: f32, r: f32, a0: f32, a1: f32, col: Color, lw: f32) {
        let n = (((a1 - a0).abs() * r / 4.0).ceil() as usize).clamp(4, 48);
        let mut prev = Vec2::new(x + r * a0.cos(), y + r * a0.sin());
        for i in 1..=n {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            let p = Vec2::new(x + r * a.cos(), y + r * a.sin());
            self.line(prev.x, prev.y, p.x, p.y, col, lw);
            prev = p;
        }
    }

    /// A small diamond, filled (the order stops).
    pub fn diamond(&mut self, x: f32, y: f32, r: f32, fill: Color) {
        let s = r * std::f32::consts::SQRT_2;
        self.rot_rect(x, y, s, s, std::f32::consts::FRAC_PI_4, fill);
    }

    /// A filled triangle, drawn as a fan of thin lines (enough for marks a few pixels big).
    pub fn triangle(&mut self, a: Vec2, b: Vec2, c: Vec2, fill: Color) {
        let n = ((b - a).length().max((c - a).length()) / 1.2).ceil().clamp(2.0, 40.0) as usize;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let p = b.lerp(c, t);
            self.line(a.x, a.y, p.x, p.y, fill, 1.6);
        }
    }

    /// A line of text, its middle at y (index.html `text`).
    pub fn text(&mut self, s: impl Into<String>, x: f32, y: f32, size: f32, col: Color, align: Align) {
        self.push(Shape::Text { x, y, s: s.into(), size, col, align, bold: false, pixel: false });
    }

    /// A line of bold text (`ctx.font = 'bold ...'`).
    pub fn text_b(&mut self, s: impl Into<String>, x: f32, y: f32, size: f32, col: Color, align: Align) {
        self.push(Shape::Text { x, y, s: s.into(), size, col, align, bold: true, pixel: false });
    }

    /// A line in the pixel letters (the Aseprite font, no smoothing): `size` a multiple of 7 keeps them sharp.
    pub fn text_px(&mut self, s: impl Into<String>, x: f32, y: f32, size: f32, col: Color, align: Align) {
        self.push(Shape::Text { x, y, s: s.into(), size, col, align, bold: false, pixel: true });
    }

    /// The width of a line in the pixel letters (the Aseprite font's own widths).
    pub fn measure_px(s: &str, size: f32) -> f32 {
        let w: u32 = s.chars().map(|c| PIXEL_WIDTHS.get((c as usize).wrapping_sub(32)).copied().unwrap_or(5)).sum();
        w as f32 * size / 7.0
    }

    /// A piece of the interface v01 (design/interfaccia-v01.md) 1:1 with its corner at (x, y), its white tinted
    /// `tint` (white: as drawn). Nothing if the piece is unknown.
    pub fn piece_at(&mut self, name: &str, x: f32, y: f32, tint: Color) {
        let Some(&[_, _, w, h]) = super::v01::layout().pieces.get(name) else { return };
        let Some(img) = self.art.as_ref().and_then(|a| a.v01.get(name)).cloned() else { return };
        self.push(Shape::Image { x: x.round(), y: y.round(), w, h, img, tint, rot: 0.0, src: None });
    }

    /// A piece of the interface v01 at its place, `extra` pixels wider: its columns from `cut.0` to `cut.1` (all alike in
    /// the drawing) drawn that much longer, its two ends as drawn, so no pixel of the drawing is stretched out of shape
    /// (the radio between the top blocks, the director 2026-12-17).
    pub fn piece_wide(&mut self, name: &str, extra: f32, cut: (f32, f32), tint: Color) {
        let Some(&[x, y, w, h]) = super::v01::layout().pieces.get(name) else { return };
        if extra <= 0.0 {
            self.piece_at(name, x, y, tint);
            return;
        }
        let Some(img) = self.art.as_ref().and_then(|a| a.v01.get(name)).cloned() else { return };
        let (a, b) = cut;
        let (x, y) = (x.round(), y.round());
        let extra = extra.round();
        for (sx0, sx1, dx, dw) in [(0.0, a, x, a), (a, b, x + a, b - a + extra), (b, w, x + b + extra, w - b)] {
            self.push(Shape::Image { x: dx, y, w: dw, h, img: img.clone(), tint, rot: 0.0, src: Some(Rect::new(sx0, 0.0, sx1, h)) });
        }
    }

    /// How much wider than drawn the radio is: all the width the canvas has over 1280 (paint.rs [`Zone::Radio`]).
    pub fn radio_extra(&self) -> f32 {
        (self.w - LOGICAL_W).max(0.0).floor()
    }

    /// A picture of the interface v01 by name (a card's part, a sheet), `w` x `h` with its corner at (x, y), from the
    /// part `src` of it if given, its white tinted `tint`.
    #[allow(clippy::too_many_arguments)]
    pub fn v01_sprite(&mut self, name: &str, src: Option<Rect>, x: f32, y: f32, w: f32, h: f32, tint: Color) {
        let Some(img) = self.art.as_ref().and_then(|a| a.v01.get(name)).cloned() else { return };
        self.push(Shape::Image { x: x.round(), y: y.round(), w, h, img, tint, rot: 0.0, src });
    }

    /// A picture of the interface v01 by name, whole, turned by `rot` radians clockwise round its centre (the
    /// retreat's arrow toward where the band flees).
    #[allow(clippy::too_many_arguments)]
    pub fn v01_sprite_turned(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32, tint: Color, rot: f32) {
        let Some(img) = self.art.as_ref().and_then(|a| a.v01.get(name)).cloned() else { return };
        self.push(Shape::Image { x: x.round(), y: y.round(), w, h, img, tint, rot, src: None });
    }

    /// A piece of the interface v01 in its place on the drawing.
    pub fn piece(&mut self, name: &str, tint: Color) {
        let Some(&[x, y, _, _]) = super::v01::layout().pieces.get(name) else { return };
        self.piece_at(name, x, y, tint);
    }

    /// A line of pixel letters (14 px: two screen pixels a pixel of the font) with its ink's top at `top` and its ink's
    /// left (Left) or right (Right) end at `x`, as measured on the director's drawing.
    pub fn ink_text(&mut self, s: impl Into<String>, x: f32, top: f32, col: Color, align: Align) {
        let x = if align == Align::Right { x + 2.0 } else { x };
        self.text_px(s, x, top + 6.0, 14.0, col, align);
    }

    /// An image over a box, turned by `rot` radians clockwise round its centre.
    #[allow(clippy::too_many_arguments)]
    pub fn image(&mut self, img: &Handle<Image>, x: f32, y: f32, w: f32, h: f32, tint: Color, rot: f32) {
        self.push(Shape::Image { x, y, w, h, img: img.clone(), tint, rot, src: None });
    }

    /// An image cut round: the circle of radius `r` round (x, y) (the lens, super::lens).
    pub fn disc(&mut self, img: &Handle<Image>, x: f32, y: f32, r: f32) {
        self.push(Shape::Disc { x, y, r, img: img.clone() });
    }

    /// The part `src` (in the image's pixels) of a sheet over a box, its white tinted `tint` (the director's icons and
    /// cursors, assets/ui).
    #[allow(clippy::too_many_arguments)]
    pub fn sprite(&mut self, img: &Handle<Image>, src: Rect, x: f32, y: f32, w: f32, h: f32, tint: Color) {
        self.push(Shape::Image { x, y, w, h, img: img.clone(), tint, rot: 0.0, src: Some(src) });
    }

    /// A kind's icon (the director's, assets/ui) with its corner at (x, y), `w` wide (24 a soldier, 36 a vehicle at
    /// one to one), its white tinted `tint`; dead, the filled variant. False when the kind has none.
    #[allow(clippy::too_many_arguments)]
    pub fn icon(&mut self, kind: &str, x: f32, y: f32, w: f32, tint: Color, dead: bool) -> bool {
        let (Some(art), Some((veh, i))) = (self.art.clone(), icon_cell(kind)) else { return false };
        let (cw, ch, cols) = if veh { (36.0, 24.0, 2) } else { (24.0, 24.0, 4) };
        let src = Rect::new((i % cols) as f32 * cw, (i / cols) as f32 * ch, (i % cols + 1) as f32 * cw, (i / cols + 1) as f32 * ch);
        let img = match (veh, dead) {
            (false, false) => &art.units,
            (false, true) => &art.units_dead,
            (true, false) => &art.vehicles,
            (true, true) => &art.vehicles_dead,
        };
        self.sprite(img, src, x.round(), y.round(), w.round(), (w * ch / cw).round(), tint);
        true
    }

    /// A box with pixel corners, as the director draws them: `lw` pixels of `edge` round a `fill`; the outer edge
    /// steps in by `outer[r]` pixels on row r from the top (and the bottom), the fill by `lw + inner[r - lw]`. The
    /// pieces never overlap, so a see-through fill shows no edge under it.
    #[allow(clippy::too_many_arguments)]
    pub fn pframe(&mut self, x: f32, y: f32, w: f32, h: f32, lw: f32, outer: &[f32], inner: &[f32], edge: Color, fill: Color) {
        let (x, y, w, h) = (x.round(), y.round(), w.round(), h.round());
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let rows = h as usize;
        let lwi = lw.max(0.0) as usize;
        let step = |v: &[f32], i: usize| v.get(i).copied().unwrap_or(0.0);
        // per row: the outer span's inset, the fill's inset (None: all edge)
        let row = |r: usize| -> (f32, Option<f32>) {
            let m = r.min(rows - 1 - r);
            let o = step(outer, m);
            if m < lwi { (o, None) } else { (o, Some(lw + step(inner, m - lwi))) }
        };
        let mut r = 0;
        while r < rows {
            let cur = row(r);
            let mut n = 1;
            while r + n < rows && row(r + n) == cur {
                n += 1;
            }
            let (yy, hh) = (y + r as f32, n as f32);
            let (o, f) = cur;
            match f {
                None => self.fill_rect(x + o, yy, w - 2.0 * o, hh, edge),
                Some(fi) => {
                    if fi > o {
                        self.fill_rect(x + o, yy, fi - o, hh, edge);
                        self.fill_rect(x + w - fi, yy, fi - o, hh, edge);
                    }
                    self.fill_rect(x + fi, yy, w - 2.0 * fi, hh, fill);
                }
            }
            r += n;
        }
    }

    /// The director's usual frame: 2 pixels of `edge`, corners stepped 3-2-1, the fill inside.
    pub fn frame2(&mut self, x: f32, y: f32, w: f32, h: f32, edge: Color, fill: Color) {
        self.pframe(x, y, w, h, 2.0, &[3.0, 2.0, 1.0], &[2.0, 1.0], edge, fill);
    }

    /// The thin frame (tooltips, rounds): 1 pixel of `edge`, the corner pixel cut.
    pub fn frame1(&mut self, x: f32, y: f32, w: f32, h: f32, edge: Color, fill: Color) {
        self.pframe(x, y, w, h, 1.0, &[1.0], &[], edge, fill);
    }

    /// A box of the interface: a click there is the interface's, not the world's (it fires nothing).
    pub fn solid(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let r = self.zoned(Rect::new(x, y, x + w, y + h));
        self.solid.push(r);
    }

    /// The mouse is over the interface (the boxes of the frame before, the expanded card).
    pub fn over_ui(&self) -> bool {
        self.grabbed() || self.solid_was.iter().chain(self.cards.iter()).any(|r| r.contains(self.mouse_raw))
    }

    /// The mouse is over something to click this frame that is not a command (a key of the expanded card): the
    /// pointer turns white.
    pub fn mark_hot(&mut self) {
        self.hot = true;
    }

    /// The mouse is the expanded card's alone ([`Paint::grab`]).
    pub fn grabbed(&self) -> bool {
        self.grab.is_some_and(|r| r.contains(self.mouse_raw))
    }

    /// The mouse is over a command of the interface (the frame before): the pointer turns white.
    pub fn hot_ui(&self) -> bool {
        self.hot_was
    }

    /// Marks the mouse over a command this frame, with its tooltip (words and hotkey).
    pub fn command(&mut self, x: f32, y: f32, w: f32, h: f32, tip: impl Into<String>) {
        self.solid(x, y, w, h);
        let t = tip.into();
        if let Some(k) = Self::key_of(&t) {
            let r = self.zoned(Rect::new(x, y, x + w, y + h));
            self.keyed.push((r, k));
        }
        if self.hover(x, y, w, h) {
            self.hot = true;
            if !t.is_empty() {
                self.tip = Some((t, self.zoned(Rect::new(x, y, x + w, y + h))));
            }
        }
    }

    /// The key a tooltip names in brackets, the last such: "(K)", "(F1)", "(Bloc Maiusc)", "(M o Esc)"; words that are not
/// keys ("(da qualche lato)") are not.
///
/// ```
/// use rustline::presentation::paint::Paint;
/// let key_of = Paint::key_of;
/// assert_eq!(key_of("Officina: rottami, riparazioni e modifiche del carro (K)").as_deref(), Some("K"));
/// assert_eq!(key_of("Squadra 1: clic per sceglierla (F1). Doppio clic per rinominarla").as_deref(), Some("F1"));
/// assert_eq!(key_of("Al passo della fanteria (Bloc Maiusc)").as_deref(), Some("Bloc Maiusc"));
/// assert_eq!(key_of("Chiudi la mappa (M o Esc)").as_deref(), Some("M o Esc"));
/// assert_eq!(key_of("Allo scoperto (da qualche lato)"), None);
/// assert_eq!(key_of("Cannone carico"), None);
/// ```
pub fn key_of(tip: &str) -> Option<String> {
    const WORDS: [&str; 9] = ["Esc", "Spazio", "Bloc", "Maiusc", "Tab", "Ctrl", "Invio", "Alt", "o"];
    let is_key = |w: &str| {
        WORDS.contains(&w)
            || (w.chars().count() == 1 && w.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()))
            || (w.len() <= 5 && w.starts_with('F') && w[1..].chars().all(|c| c.is_ascii_digit() || c == '-') && w.len() > 1)
    };
    tip.match_indices('(')
        .filter_map(|(i, _)| tip[i + 1..].find(')').map(|j| &tip[i + 1..i + 1 + j]))
        .filter(|inner| !inner.is_empty() && inner.split(' ').all(is_key) && inner.split(' ').any(|w| w != "o"))
        .last()
        .map(str::to_owned)
}

/// A small tab's click zone: its drawn box `pad` larger on every side (legibility test of 2026-12-15: the ▼ tabs are
/// 24 x 16, hard to hit).
///
/// ```
/// assert_eq!(rustline::presentation::paint::Paint::tab_zone([100.0, 50.0, 24.0, 16.0], 6.0), [94.0, 44.0, 36.0, 28.0]);
/// ```
pub fn tab_zone(b: [f32; 4], pad: f32) -> [f32; 4] {
    [b[0] - pad, b[1] - pad, b[2] + 2.0 * pad, b[3] + 2.0 * pad]
}

/// js/hud.js `panel`: the dark box with the rust edge and its thin top stripe.
    pub fn panel(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.rrect(x, y, w, h, 6.0, Some(hc::PANEL), Some(hc::EDGE));
        self.fill_rect(x + 6.0, y + 3.0, w - 12.0, 2.0, Color::srgba(142.0 / 255.0, 75.0 / 255.0, 39.0 / 255.0, 0.55));
    }

    /// js/hud.js `bar`: the back, the fill to k (0-1) and a faint edge.
    #[allow(clippy::too_many_arguments)]
    pub fn bar(&mut self, x: f32, y: f32, w: f32, h: f32, k: f32, col: Color, back: Option<Color>) {
        self.fill_rect(x, y, w, h, back.unwrap_or(Color::srgba(0.0, 0.0, 0.0, 0.5)));
        self.fill_rect(x, y, w * k.clamp(0.0, 1.0), h, col);
        self.stroke_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, Color::srgba(1.0, 1.0, 1.0, 0.25), 1.0);
    }

    /// A key for [`Paint::rested`] from anything hashable (a name and the box's place, say).
    pub fn key(parts: impl std::hash::Hash) -> u64 {
        use std::hash::Hasher;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        parts.hash(&mut h);
        h.finish()
    }

    /// True once the mouse has rested [`Paint::linger_s`] seconds: it came into `start` and has not left `keep` since
    /// (`keep` holds `start` and what opens from it, so the mouse can go there). Ask every frame; a frame not asked,
    /// or the mouse out of `keep`, starts it again.
    ///
    /// ```
    /// use bevy::math::{Rect, Vec2};
    /// use rustline::presentation::paint::Paint;
    /// let mut p = Paint::default();
    /// p.linger_s = 1.0;
    /// let b = Rect::new(0.0, 0.0, 10.0, 10.0);
    /// p.begin(1280.0, 720.0, Some(Vec2::new(5.0, 5.0)), false);
    /// assert!(!p.rested(7, b, b));
    /// p.now = 0.9;
    /// p.begin(1280.0, 720.0, Some(Vec2::new(5.0, 5.0)), false);
    /// assert!(!p.rested(7, b, b));
    /// p.now = 1.0;
    /// p.begin(1280.0, 720.0, Some(Vec2::new(5.0, 5.0)), false);
    /// assert!(p.rested(7, b, b));
    /// ```
    pub fn rested(&mut self, key: u64, start: Rect, keep: Rect) -> bool {
        if !keep.contains(self.mouse) {
            return false;
        }
        if let Some(&(_, t)) = self.rests.iter().find(|(k, _)| *k == key) {
            self.rests_seen.push(key);
            return self.now - t >= self.linger_s;
        }
        if start.contains(self.mouse) {
            self.rests.push((key, self.now));
            self.rests_seen.push(key);
            return self.linger_s <= 0.0;
        }
        false
    }

    /// True while the mouse is over the box (never with the mouse on the expanded card, [`Paint::grab`]).
    pub fn hover(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        !self.grabbed() && self.mouse.x >= x && self.mouse.x <= x + w && self.mouse.y >= y && self.mouse.y <= y + h
    }

    /// js/hud.js `button`: draws it (active, off, hovered) and returns true when the left button went down on it this
    /// frame. A click is taken once; behind a [`Paint::modal`] question only the buttons drawn after it answer.
    #[allow(clippy::too_many_arguments)]
    pub fn button(&mut self, x: f32, y: f32, w: f32, h: f32, label: &str, opts: ButtonOpts) -> bool {
        let hover = self.hover(x, y, w, h);
        let fill = if opts.active {
            Color::srgba(86.0 / 255.0, 105.0 / 255.0, 58.0 / 255.0, 0.9)
        } else if opts.off {
            Color::srgba(50.0 / 255.0, 40.0 / 255.0, 34.0 / 255.0, 0.8)
        } else if hover {
            Color::srgba(120.0 / 255.0, 70.0 / 255.0, 40.0 / 255.0, 0.95)
        } else {
            Color::srgba(70.0 / 255.0, 46.0 / 255.0, 32.0 / 255.0, 0.92)
        };
        self.rrect(x, y, w, h, 5.0, Some(fill), Some(if opts.active { hex("#b6d77a") } else { hc::EDGE }));
        if !label.is_empty() {
            self.text(label, x + w / 2.0, y + h / 2.0, opts.size, if opts.off { hex("#9a8a78") } else { hc::TEXT }, Align::Center);
        }
        if hover && self.click {
            self.click = false;
            return true;
        }
        false
    }

    /// Dims everything drawn so far and keeps the click for the buttons drawn after it (the workshop's question): the
    /// caller draws the question's buttons next, so any click they do not take is dropped.
    pub fn modal(&mut self) {
        self.modal = true;
        self.fill_rect(0.0, 0.0, self.w, self.h, Color::srgba(10.0 / 255.0, 8.0 / 255.0, 6.0 / 255.0, 0.6));
    }

    /// True after [`Paint::modal`] this frame.
    pub fn is_modal(&self) -> bool {
        self.modal
    }

    /// The width of a text in logical pixels, from Fira Sans' widths by kind of letter (the canvas' `measureText`;
    /// within a few percent, enough to lay out a row of labels).
    pub fn measure(s: &str, size: f32, bold: bool) -> f32 {
        let em: f32 = s
            .chars()
            .map(|c| match c {
                'i' | 'l' | 'j' | 'I' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' => 0.25,
                ' ' => 0.24,
                'f' | 't' | 'r' | '(' | ')' | '-' | '/' => 0.34,
                'm' | 'M' | 'W' => 0.82,
                'w' => 0.72,
                '0'..='9' => 0.55,
                'A'..='Z' => 0.6,
                _ => 0.5,
            })
            .sum();
        em * size * if bold { 1.06 } else { 1.0 }
    }

    /// js/hud.js `wrap`: the words of `s` in lines no wider than `max_w`.
    pub fn wrap(s: &str, max_w: f32, size: f32) -> Vec<String> {
        let mut out = Vec::new();
        let mut line = String::new();
        for w in s.split(' ') {
            let t = if line.is_empty() { w.to_string() } else { format!("{line} {w}") };
            if Paint::measure(&t, size, false) > max_w && !line.is_empty() {
                out.push(std::mem::replace(&mut line, w.to_string()));
            } else {
                line = t;
            }
        }
        if !line.is_empty() {
            out.push(line);
        }
        out
    }
}

/// A button's look (js/hud.js `button` opts).
#[derive(Clone, Copy, Debug)]
pub struct ButtonOpts {
    /// Chosen: green.
    pub active: bool,
    /// Not available: dim (it still answers a click, as in the JS, which then says why not).
    pub off: bool,
    /// Its label's size.
    pub size: f32,
}

impl Default for ButtonOpts {
    fn default() -> Self {
        Self { active: false, off: false, size: 16.0 }
    }
}

impl ButtonOpts {
    /// A button with its label at `size`.
    pub fn size(size: f32) -> Self {
        Self { size, ..Self::default() }
    }

    /// The same, chosen or not.
    pub fn active(self, active: bool) -> Self {
        Self { active, ..self }
    }

    /// The same, available or not.
    pub fn off(self, off: bool) -> Self {
        Self { off, ..self }
    }
}

/// js/hud.js `HC`: the HUD's colours.
pub mod hc {
    use bevy::color::Color;
    /// `rgba(28,20,16,0.82)`.
    pub const PANEL: Color = Color::srgba(28.0 / 255.0, 20.0 / 255.0, 16.0 / 255.0, 0.82);
    /// `#8e4b27`.
    pub const EDGE: Color = Color::srgb(142.0 / 255.0, 75.0 / 255.0, 39.0 / 255.0);
    /// `#f1e4cc`.
    pub const TEXT: Color = Color::srgb(241.0 / 255.0, 228.0 / 255.0, 204.0 / 255.0);
    /// `#c9b79a`.
    pub const DIM: Color = Color::srgb(201.0 / 255.0, 183.0 / 255.0, 154.0 / 255.0);
    /// `#9fe3a0`.
    pub const OK: Color = Color::srgb(159.0 / 255.0, 227.0 / 255.0, 160.0 / 255.0);
    /// `#ffb070`.
    pub const WARN: Color = Color::srgb(1.0, 176.0 / 255.0, 112.0 / 255.0);
    /// `#ff7a6a`.
    pub const BAD: Color = Color::srgb(1.0, 122.0 / 255.0, 106.0 / 255.0);
    /// `#4fe3e0`.
    pub const CYAN: Color = Color::srgb(79.0 / 255.0, 227.0 / 255.0, 224.0 / 255.0);
    /// `#ffd36a`.
    pub const GOLD: Color = Color::srgb(1.0, 211.0 / 255.0, 106.0 / 255.0);
}

/// Logical pixels round the canvas that cut lines still reach, so a thick line's end stays off screen.
pub const CANVAS_MARGIN: f32 = 64.0;

/// The part of the segment `a`-`b` inside `bounds`, as its share along the segment (0 at `a`, 1 at `b`), or `None`
/// when it misses (Liang-Barsky). A point projected far off the screen keeps only the stretch that can show.
///
/// ```
/// use bevy::math::{Rect, Vec2};
/// use rustline::presentation::paint::clip_segment;
/// let r = Rect::new(0.0, 0.0, 100.0, 100.0);
/// assert_eq!(clip_segment(Vec2::new(10.0, 10.0), Vec2::new(90.0, 90.0), r), Some((0.0, 1.0)));
/// assert_eq!(clip_segment(Vec2::new(-100.0, 50.0), Vec2::new(100.0, 50.0), r), Some((0.5, 1.0)));
/// assert_eq!(clip_segment(Vec2::new(-10.0, -10.0), Vec2::new(-5.0, 200.0), r), None);
/// ```
pub fn clip_segment(a: Vec2, b: Vec2, bounds: Rect) -> Option<(f32, f32)> {
    let d = b - a;
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (p, q) in [(-d.x, a.x - bounds.min.x), (d.x, bounds.max.x - a.x), (-d.y, a.y - bounds.min.y), (d.y, bounds.max.y - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let r = q / p;
        if p < 0.0 {
            t0 = t0.max(r);
        } else {
            t1 = t1.min(r);
        }
        if t0 > t1 {
            return None;
        }
    }
    Some((t0, t1))
}

/// A colour from a CSS hex (`#rgb`, `#rrggbb`); anything else is magenta, so a typo shows.
///
/// ```
/// use rustline::presentation::paint::hex;
/// assert_eq!(hex("#ff0000"), bevy::color::Color::srgb(1.0, 0.0, 0.0));
/// ```
pub fn hex(s: &str) -> Color {
    Srgba::hex(s.trim_start_matches('#')).map_or(Color::srgb(1.0, 0.0, 1.0), Color::from)
}

/// A colour from 0-255 channels and an alpha (the canvas' `rgba(...)`).
pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::srgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

/// A colour with its alpha scaled (the canvas' `globalAlpha` on one shape).
pub fn alpha(c: Color, a: f32) -> Color {
    c.with_alpha(c.alpha() * a)
}

/// Marks the paint's root node (a full-window box over everything but the end screen).
#[derive(Component)]
pub struct PaintRoot;

/// Marks a layer's box: its index.
#[derive(Component)]
pub struct PaintLayer(pub usize);

/// What a pooled node draws.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum PaintNode {
    /// Boxes.
    Rect,
    /// Texts.
    Text,
    /// Images.
    Image,
}

/// The pooled nodes of each layer, by kind, in their order.
#[derive(Resource, Default)]
pub struct PaintPool {
    root: Option<Entity>,
    layers: Vec<LayerPool>,
}

impl PaintPool {
    /// The node its layers hang from.
    pub fn set_root(&mut self, root: Entity) {
        self.root = Some(root);
    }
}

struct LayerPool {
    node: Entity,
    rects: Vec<Entity>,
    texts: Vec<Entity>,
    images: Vec<Entity>,
    /// Frames in a row with far more nodes kept than drawn ([`pool_keep`]).
    excess: u32,
}

/// Frames a layer may keep far more nodes than it draws before the extra ones go: a few seconds, so a panel that
/// opens and closes (the big map) keeps its nodes, while one frame that drew thousands of shapes does not slow every
/// frame after it (Bevy lays out hidden nodes too).
const POOL_SHRINK_FRAMES: u32 = 300;

/// How many pooled nodes of a kind a layer keeps when it has `len` and drew `used` this frame: `None` while the pool
/// is not far over what is drawn, else the size to cut it to.
///
/// ```
/// use rustline::presentation::paint::pool_keep;
/// assert_eq!(pool_keep(300, 200), None);
/// assert_eq!(pool_keep(213_169, 200), Some(656));
/// ```
pub fn pool_keep(len: usize, used: usize) -> Option<usize> {
    let keep = used * 2 + 256;
    (len > used * 4 + 1024).then_some(keep)
}

/// Spawns the paint's root: absolute over the window, under the end screen (its `GlobalZIndex` 10).
pub fn spawn_paint_root(mut commands: Commands, mut pool: ResMut<PaintPool>) {
    let root = commands
        .spawn((
            Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            GlobalZIndex(5),
            PaintRoot,
        ))
        .id();
    pool.root = Some(root);
}

/// A mouse driven by a sandbox QA run (crate::systems::sandbox_qa) in place of the real one: where it is on the screen,
/// in the canvas's logical pixels, and a left click given once on the next frame. The real mouse is left alone.
#[derive(Resource, Default)]
pub struct ScriptPointer {
    /// Where the scripted mouse is; None: the real mouse.
    pub at: Option<Vec2>,
    /// A left click for the next frame's paint, taken once.
    pub click: bool,
}

/// Starts the frame's paint: the window's size, the mouse and the click.
pub fn begin_paint(
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut paint: ResMut<Paint>,
    real: Res<Time<Real>>,
    lay: Option<Res<super::ui_layout::UiLayout>>,
    script: Option<ResMut<ScriptPointer>>,
    card: Option<Res<super::expanded_card::Expanded>>,
) {
    let Ok(win) = windows.single() else { return };
    paint.now = real.elapsed_secs();
    paint.linger_s = lay.map_or(1.0, |l| l.l.hover_delay_s);
    paint.dpi = win.scale_factor();
    paint.begin(win.width(), win.height(), win.cursor_position(), buttons.just_pressed(MouseButton::Left));
    if let Some(mut s) = script
        && let Some(at) = s.at
    {
        (paint.mouse_raw, paint.mouse) = (at, at);
        paint.click |= std::mem::take(&mut s.click);
    }
    // the mouse on the expanded card is the card's alone: its click too
    paint.grab = card.as_deref().filter(|c| c.open.is_some()).and_then(|c| c.grab);
    paint.card_click = paint.grabbed() && std::mem::take(&mut paint.click);
}

fn set<T: PartialEq + Component<Mutability = bevy::ecs::component::Mutable>>(c: &mut Mut<T>, v: T) {
    if **c != v {
        **c = v;
    }
}

/// The pooled nodes' parts, as [`lay_out`] writes them.
#[derive(bevy::ecs::system::SystemParam)]
#[allow(clippy::type_complexity)]
pub struct NodeQueries<'w, 's> {
    nodes: Query<'w, 's, (&'static mut Node, &'static mut UiTransform, &'static mut ZIndex), With<PaintNode>>,
    rects: Query<'w, 's, (&'static mut BackgroundColor, &'static mut BorderColor), With<PaintNode>>,
    texts: Query<'w, 's, (&'static mut Text, &'static mut TextFont, &'static mut TextColor, &'static mut TextLayout, &'static mut bevy::text::LineHeight), With<PaintNode>>,
    images: Query<'w, 's, &'static mut ImageNode, With<PaintNode>>,
}

/// The screen's paint on its nodes ([`lay_out`]); hidden under the title.
#[allow(clippy::type_complexity)]
pub fn flush_paint(
    paint: Res<Paint>,
    fonts: Option<Res<HudFonts>>,
    mut pool: ResMut<PaintPool>,
    mut commands: Commands,
    mut nodes: NodeQueries,
    mut layer_nodes: Query<&mut Node, (With<PaintLayer>, Without<PaintNode>)>,
    (run, mut hidden): (Option<Res<crate::campaign::CampaignRun>>, Local<bool>),
) {
    let Some(root) = pool.root else { return };
    // the title (src/campaign/title.rs) stands in for the HUD, as the JS draws its title alone
    let title = run.is_some_and(|r| r.screen == crate::campaign::ScreenMode::Title);
    if title != *hidden {
        *hidden = title;
        commands.entity(root).insert(if title { Visibility::Hidden } else { Visibility::Inherited });
    }
    let Some(fonts) = fonts else { return };
    lay_out(&paint, &fonts, &mut pool, &mut commands, &mut nodes, &mut layer_nodes);
}

/// Lays the frame's shapes on the pooled nodes: a node per shape, more spawned when needed, the rest hidden. A node
/// keeps its kind; only what changed is written, so an unchanged HUD costs no layout.
#[allow(clippy::type_complexity)]
pub fn lay_out(
    paint: &Paint,
    fonts: &HudFonts,
    pool: &mut PaintPool,
    commands: &mut Commands,
    q: &mut NodeQueries,
    layer_nodes: &mut Query<&mut Node, (With<PaintLayer>, Without<PaintNode>)>,
) {
    let Some(root) = pool.root else { return };
    let NodeQueries { nodes, rects, texts, images } = q;
    let s = paint.scale;
    let px = |v: f32| Val::Px(v * s);
    while pool.layers.len() < paint.layers.len() {
        let i = pool.layers.len();
        let node = commands.spawn((Node { position_type: PositionType::Absolute, ..default() }, ZIndex(i as i32), PaintLayer(i), ChildOf(root))).id();
        pool.layers.push(LayerPool { node, rects: Vec::new(), texts: Vec::new(), images: Vec::new(), excess: 0 });
    }
    for (li, lp) in pool.layers.iter_mut().enumerate() {
        let layer = paint.layers.get(li);
        let clip = layer.and_then(|l| l.clip);
        // The layer's box: the clip, or the whole window.
        if let Ok(mut n) = layer_nodes.get_mut(lp.node) {
            let want = match clip {
                Some(c) => Node { position_type: PositionType::Absolute, left: px(c.min.x), top: px(c.min.y), width: px(c.width()), height: px(c.height()), overflow: Overflow::clip(), ..default() },
                None => Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    display: if layer.is_some() { Display::Flex } else { Display::None },
                    ..default()
                },
            };
            if *n != want {
                *n = want;
            }
        }
        let (ox, oy) = clip.map_or((0.0, 0.0), |c| (c.min.x, c.min.y));
        let (mut nr, mut nt, mut ni) = (0usize, 0usize, 0usize);
        let shapes: &[Shape] = layer.map_or(&[], |l| &l.shapes);
        for (z, shape) in shapes.iter().enumerate() {
            let (pool_v, idx, kind) = match shape {
                Shape::Rect { .. } => (&mut lp.rects, &mut nr, PaintNode::Rect),
                Shape::Text { .. } => (&mut lp.texts, &mut nt, PaintNode::Text),
                Shape::Image { .. } | Shape::Disc { .. } => (&mut lp.images, &mut ni, PaintNode::Image),
            };
            let (node, rot, shift) = match shape {
                Shape::Rect { x, y, w, h, lw, r, rot, .. } => (
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(x - ox),
                        top: px(y - oy),
                        width: px(*w),
                        height: px(*h),
                        border: UiRect::all(px(*lw)),
                        border_radius: BorderRadius::all(px(*r)),
                        ..default()
                    },
                    *rot,
                    0.0,
                ),
                // The pixel letters on whole pixels: the box from its measured left end, the capitals' middle on y
                // (their 6 rows over the baseline, the line exactly one size high).
                Shape::Text { x, y, size, align, pixel: true, s: st, .. } => {
                    let lw = Paint::measure_px(st, *size);
                    let lx = match align {
                        Align::Left => 0.0,
                        Align::Center => (lw / 2.0).floor(),
                        Align::Right => lw,
                    };
                    (Node { position_type: PositionType::Absolute, left: px((x - ox - lx).round()), top: px((y - oy - size * 3.0 / 7.0).round()), ..default() }, 0.0, 0.0)
                }
                Shape::Text { x, y, size, align, .. } => {
                    // The box as wide as its line, from x, then moved back by half or all its own width (Bevy's
                    // `Justify` aligns the lines within the block, not within the box); the line's middle on y.
                    let shift = match align {
                        Align::Left => 0.0,
                        Align::Center => -50.0,
                        Align::Right => -100.0,
                    };
                    (Node { position_type: PositionType::Absolute, left: px(x - ox), top: px(y - oy - size * 0.62), ..default() }, 0.0, shift)
                }
                Shape::Disc { x, y, r, .. } => (
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(x - r - ox),
                        top: px(y - r - oy),
                        width: px(r * 2.0),
                        height: px(r * 2.0),
                        border_radius: BorderRadius::all(px(*r)),
                        ..default()
                    },
                    0.0,
                    0.0,
                ),
                Shape::Image { x, y, w, h, rot, .. } => {
                    (Node { position_type: PositionType::Absolute, left: px(x - ox), top: px(y - oy), width: px(*w), height: px(*h), ..default() }, *rot, 0.0)
                }
            };
            let e = if let Some(&e) = pool_v.get(*idx) {
                e
            } else {
                let mut ec = commands.spawn((node.clone(), UiTransform::IDENTITY, ZIndex(z as i32), kind, ChildOf(lp.node)));
                match shape {
                    Shape::Rect { .. } => {
                        ec.insert((BackgroundColor(Color::NONE), BorderColor::all(Color::NONE)));
                    }
                    Shape::Text { .. } => {
                        ec.insert((Text::new(""), TextFont::default(), TextColor(Color::WHITE), TextLayout::default()));
                    }
                    // filling its box exactly: a part of a picture drawn wider than it is (the radio's alike columns,
                    // Paint::piece_wide) is stretched, not kept to its own proportions and centred
                    Shape::Image { .. } | Shape::Disc { .. } => {
                        ec.insert(ImageNode { image_mode: bevy::ui::widget::NodeImageMode::Stretch, ..default() });
                    }
                }
                let e = ec.id();
                pool_v.push(e);
                *idx += 1;
                // Its content is written next frame, when the node exists.
                continue;
            };
            *idx += 1;
            let Ok((mut n, mut t, mut zi)) = nodes.get_mut(e) else { continue };
            set(&mut n, node);
            set(&mut t, UiTransform { translation: Val2::new(Val::Percent(shift), Val::ZERO), rotation: Rot2::radians(rot), ..UiTransform::IDENTITY });
            set(&mut zi, ZIndex(z as i32));
            match shape {
                Shape::Rect { fill, stroke, .. } => {
                    if let Ok((mut bg, mut bc)) = rects.get_mut(e) {
                        set(&mut bg, BackgroundColor(*fill));
                        set(&mut bc, BorderColor::all(*stroke));
                    }
                }
                Shape::Text { s: st, size, col, align, bold, pixel, .. } => {
                    if let Ok((mut tx, mut tf, mut tc, mut tl, mut lh)) = texts.get_mut(e) {
                        if tx.0 != *st {
                            tx.0.clone_from(st);
                        }
                        let (face, smooth) = if *pixel {
                            (fonts.pixel.clone(), bevy::text::FontSmoothing::None)
                        } else {
                            (if *bold { fonts.bold.clone() } else { fonts.regular.clone() }, bevy::text::FontSmoothing::AntiAliased)
                        };
                        let font = TextFont { font: face.into(), font_size: FontSize::Px(size * s), font_smoothing: smooth, ..default() };
                        set(&mut tf, font);
                        set(&mut lh, if *pixel { bevy::text::LineHeight::Px(size * s) } else { bevy::text::LineHeight::default() });
                        set(&mut tc, TextColor(*col));
                        let j = match align {
                            Align::Left => Justify::Left,
                            Align::Center => Justify::Center,
                            Align::Right => Justify::Right,
                        };
                        if tl.justify != j || tl.linebreak != bevy::text::LineBreak::NoWrap {
                            *tl = TextLayout::new(j, bevy::text::LineBreak::NoWrap);
                        }
                    }
                }
                Shape::Disc { img, .. } => {
                    if let Ok(mut im) = images.get_mut(e)
                        && (im.image != *img || im.color != Color::WHITE || im.rect.is_some())
                    {
                        im.image = img.clone();
                        im.color = Color::WHITE;
                        im.rect = None;
                    }
                }
                Shape::Image { img, tint, src, .. } => {
                    if let Ok(mut im) = images.get_mut(e) {
                        if im.image != *img || im.color != *tint || im.rect != *src {
                            im.image = img.clone();
                            im.color = *tint;
                            im.rect = *src;
                        }
                    }
                }
            }
        }
        // Hide the nodes this frame did not use.
        for (v, used) in [(&lp.rects, nr), (&lp.texts, nt), (&lp.images, ni)] {
            for &e in &v[used.min(v.len())..] {
                if let Ok((mut n, _, _)) = nodes.get_mut(e) {
                    if n.display != Display::None {
                        n.display = Display::None;
                    }
                }
            }
        }
        // Let go of the nodes a burst left behind, once the layer has drawn far fewer for a while.
        let over = [(lp.rects.len(), nr), (lp.texts.len(), nt), (lp.images.len(), ni)].iter().any(|&(len, used)| pool_keep(len, used).is_some());
        lp.excess = if over { lp.excess + 1 } else { 0 };
        if lp.excess >= POOL_SHRINK_FRAMES {
            lp.excess = 0;
            for (v, used) in [(&mut lp.rects, nr), (&mut lp.texts, nt), (&mut lp.images, ni)] {
                if let Some(keep) = pool_keep(v.len(), used) {
                    for e in v.drain(keep..) {
                        commands.entity(e).despawn();
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_holds_the_mouse_for_the_next_frame_and_shows_its_tooltip() {
        let mut p = Paint::default();
        p.begin(1280.0, 720.0, Some(Vec2::new(20.0, 20.0)), true);
        p.command(10.0, 10.0, 30.0, 30.0, "Prova (K)");
        assert_eq!(p.tip.as_ref().map(|t| t.0.as_str()), Some("Prova (K)"));
        // the next frame: the mouse there is the interface's (no shot, no order) and the pointer white
        p.begin(1280.0, 720.0, Some(Vec2::new(20.0, 20.0)), false);
        assert!(p.over_ui() && p.hot_ui());
        // off it, the world's again
        p.begin(1280.0, 720.0, Some(Vec2::new(200.0, 200.0)), false);
        assert!(!p.over_ui() && !p.hot_ui());
    }

    #[test]
    fn the_pixel_letters_measure_by_their_own_widths() {
        // the Aseprite font: "I" is 2 pixels with its gap, "M" 6, at 7 px one pixel each
        assert!(Paint::measure_px("M", 7.0) > Paint::measure_px("I", 7.0));
        assert_eq!(Paint::measure_px("II", 14.0), 2.0 * Paint::measure_px("I", 14.0));
    }

    #[test]
    fn the_canvas_is_1280_by_720_at_least_and_grows_with_the_window() {
        let mut p = Paint::default();
        p.begin(2560.0, 1440.0, Some(Vec2::new(200.0, 40.0)), true);
        assert_eq!((p.w, p.h, p.scale), (1280.0, 720.0, 2.0));
        assert_eq!(p.mouse, Vec2::new(100.0, 20.0));
        p.begin(1920.0, 1080.0, None, false); // 1x, not 1.5x: the room over 1280 x 720 is the layout's
        assert_eq!((p.w, p.h, p.scale), (1920.0, 1080.0, 1.0));
        p.begin(3440.0, 1440.0, None, false);
        assert_eq!((p.w, p.h), (1720.0, 720.0));
        p.begin(1024.0, 768.0, None, false); // smaller than the drawing: shrunk to fit, 4:3: 1280 x 960
        assert_eq!((p.w, p.h), (1280.0, 960.0));
    }

    #[test]
    fn the_scale_is_a_whole_number_of_screen_pixels_under_a_zoomed_windows() {
        // Arrange: a 1920 x 1080 screen at Windows' 150 %: the window 1280 x 720 of its own pixels
        let mut p = Paint { dpi: 1.5, ..Paint::default() };
        // Act
        p.begin(1280.0, 720.0, Some(Vec2::new(150.0, 30.0)), false);
        // Assert: one screen pixel a pixel of the drawing, the canvas 1920 x 1080, the mouse in its pixels
        assert_eq!(p.scale * p.dpi, 1.0);
        assert_eq!((p.w, p.h), (1920.0, 1080.0));
        assert_eq!(p.mouse, Vec2::new(225.0, 45.0));
    }

    #[test]
    fn the_blocks_sit_on_whole_pixels_of_the_drawing() {
        // Arrange: 2561 screen pixels at 2x: the canvas 1280.5 wide
        let mut p = Paint::default();
        // Act
        p.begin(2561.0, 1441.0, None, false);
        // Assert
        assert_eq!(p.zone_off(Zone::View), Vec2::ZERO);
        assert_eq!(p.zone_off(Zone::Middle), Vec2::ZERO);
        assert_eq!(p.radio_extra(), 0.0);
    }

    #[test]
    fn a_block_moves_its_shapes_its_boxes_and_its_mouse_together() {
        let mut p = Paint::default();
        // 16:10, the canvas 1280 x 800: the squads' block 80 lower; the mouse on its button as drawn, 80 lower
        p.begin(1280.0, 800.0, Some(Vec2::new(60.0, 680.0)), true);
        p.zone(Zone::Squads);
        assert!(p.hover(50.0, 590.0, 20.0, 20.0), "the drawing's box, read in the block");
        p.solid(50.0, 590.0, 20.0, 20.0);
        p.fill_rect(50.0, 590.0, 20.0, 20.0, Color::WHITE);
        p.zone(Zone::Screen);
        assert!(!p.hover(50.0, 590.0, 20.0, 20.0), "on the screen the box is 80 lower");
        assert!(p.hover(50.0, 670.0, 20.0, 20.0));
        p.begin(1280.0, 800.0, Some(Vec2::new(60.0, 680.0)), false);
        assert!(p.over_ui(), "the solid box was kept where it shows");
    }

    #[test]
    fn a_click_is_taken_by_one_button_only() {
        let mut p = Paint::default();
        p.begin(1280.0, 720.0, Some(Vec2::new(20.0, 20.0)), true);
        assert!(p.button(10.0, 10.0, 40.0, 20.0, "a", ButtonOpts::default()));
        assert!(!p.button(10.0, 10.0, 40.0, 20.0, "b", ButtonOpts::default()), "the click was taken");
        p.begin(1280.0, 720.0, Some(Vec2::new(100.0, 100.0)), true);
        assert!(!p.button(10.0, 10.0, 40.0, 20.0, "a", ButtonOpts::default()), "not over it");
    }

    #[test]
    fn wrap_breaks_on_words_within_the_width() {
        let lines = Paint::wrap("Questa arma non usa colpi contati e altro ancora", 120.0, 13.0);
        assert!(lines.len() >= 2);
        assert!(lines.iter().all(|l| Paint::measure(l, 13.0, false) <= 120.0 || !l.contains(' ')));
        assert_eq!(lines.join(" "), "Questa arma non usa colpi contati e altro ancora");
    }

    #[test]
    fn hex_reads_css_colours() {
        assert_eq!(hex("#8e4b27"), hc::EDGE);
        assert_eq!(hex("nope"), Color::srgb(1.0, 0.0, 1.0));
    }

    #[test]
    fn clipped_shapes_go_in_their_own_layer() {
        let mut p = Paint::default();
        p.begin(1280.0, 720.0, None, false);
        p.fill_rect(0.0, 0.0, 10.0, 10.0, Color::WHITE);
        p.clip(100.0, 20.0, 180.0, 180.0);
        p.fill_rect(90.0, 10.0, 400.0, 400.0, Color::WHITE);
        p.unclip();
        p.text("x", 1.0, 1.0, 12.0, Color::WHITE, Align::Left);
        assert_eq!(p.layers.len(), 3);
        assert_eq!(p.layers[1].clip, Some(Rect::new(100.0, 20.0, 280.0, 200.0)));
        assert_eq!(p.shape_count(), 3);
    }
}
