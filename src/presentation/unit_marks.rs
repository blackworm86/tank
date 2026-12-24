//! Where the marks on each unit stand on the screen (the director, 2026-12-20: «le icone del tipo e di status (rotta,
//! resa ecc) devono stare tutte SOPRA la testa del soldato, in modo da mostrare completamente il modello; sposta invece
//! la barra della vita SOTTO al modello. La barra della vita si deve vedere anche sotto ai soldati amici, e al carro del
//! giocatore»).
//!
//! A unit's [`Figure`] is the box its drawn volume fills on the screen. A Horde vehicle's and the tank's: the rows and
//! columns the boxes of the meshes of its model reach as drawn ([`Volumes`], measured each frame after the transforms
//! and the bounds). A man's: the
//! upright cylinder of his body times the size the men are drawn at, more with «unità grandi» ([`DrawnMan`], the
//! cursor's own), as tall as his model reaches when that is more (his skinned body's bounds by its bones as posed, so a
//! raised rifle counts). Every icon stands on its top or higher ([`Figure::over`]), its health bar under its foot
//! ([`Figure::bar`]), so none ever covers the figure, at any zoom and at either size of the men.

use std::collections::HashMap;

use bevy::camera::primitives::Aabb;
use bevy::prelude::*;

use crate::config::GameConfig;
use crate::systems::gunnery::DrawnMan;
use crate::systems::infantry::{InfantryCfg, Soldier};

/// A unit's drawn volume in the world: a box along the axes of its `frame` (the world's, or its model's root's, so it
/// turns with the hull), metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volume {
    /// Its lowest corner, in its frame.
    pub lo: Vec3,
    /// Its highest corner, in its frame.
    pub hi: Vec3,
    /// Its frame to the world.
    pub frame: bevy::math::Affine3A,
}

impl Volume {
    /// The upright cylinder `h` tall and `r` round standing on `feet`, boxed.
    ///
    /// ```
    /// use bevy::math::Vec3;
    /// use rustline::presentation::unit_marks::Volume;
    /// let v = Volume::upright(Vec3::new(10.0, 2.0, 5.0), 3.0, 0.5);
    /// assert_eq!((v.lo, v.hi), (Vec3::new(9.5, 2.0, 4.5), Vec3::new(10.5, 5.0, 5.5)));
    /// assert_eq!(v.top(), 5.0);
    /// ```
    pub fn upright(feet: Vec3, h: f32, r: f32) -> Self {
        Self { lo: feet - Vec3::new(r, 0.0, r), hi: feet + Vec3::new(r, h, r), frame: bevy::math::Affine3A::IDENTITY }
    }

    /// A man as he is drawn.
    pub fn man(d: &DrawnMan) -> Self {
        Self::upright(d.feet, d.h, d.r)
    }

    /// Its eight corners in the world.
    pub fn corners(&self) -> [Vec3; 8] {
        self.local_corners().map(|p| self.frame.transform_point3(p))
    }

    /// The highest point it reaches in the world, metres.
    pub fn top(&self) -> f32 {
        self.corners().iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max)
    }

    /// Its eight corners in its frame.
    fn local_corners(&self) -> [Vec3; 8] {
        let (a, b) = (self.lo, self.hi);
        [
            Vec3::new(a.x, a.y, a.z),
            Vec3::new(b.x, a.y, a.z),
            Vec3::new(a.x, b.y, a.z),
            Vec3::new(b.x, b.y, a.z),
            Vec3::new(a.x, a.y, b.z),
            Vec3::new(b.x, a.y, b.z),
            Vec3::new(a.x, b.y, b.z),
            Vec3::new(b.x, b.y, b.z),
        ]
    }

    /// A mesh's own bounds `a`, in its own axes, the mesh placed by `gt`: a part of a model, boxed as tight as its mesh
    /// allows (turned with it).
    pub fn of_mesh(a: &Aabb, gt: &GlobalTransform) -> Self {
        let (c, h) = (Vec3::from(a.center), Vec3::from(a.half_extents));
        Self { lo: c - h, hi: c + h, frame: gt.affine() }
    }

    /// Its figure on the screen through `project` (a world point to the drawing's pixels, y down), its axis through
    /// `axis`'s point ([`figure_of`]).
    pub fn figure(&self, axis: Vec3, project: impl Fn(Vec3) -> Option<Vec2>) -> Option<Figure> {
        figure_of(std::slice::from_ref(self), axis, project)
    }
}

/// The figure on the screen of a model made of `parts` through `project` (a world point to the drawing's pixels, y
/// down): the rows and columns the corners of its parts reach, which hold every point of every part; its axis through
/// `axis`'s point. `None` with no part, or when a corner is off the camera.
pub fn figure_of(parts: &[Volume], axis: Vec3, project: impl Fn(Vec3) -> Option<Vec2>) -> Option<Figure> {
    let x = project(axis)?.x;
    let (mut top, mut foot, mut half_w) = (f32::INFINITY, f32::NEG_INFINITY, 0.0f32);
    for p in parts.iter().flat_map(|v| v.corners()) {
        let q = project(p)?;
        top = top.min(q.y);
        foot = foot.max(q.y);
        half_w = half_w.max((q.x - x).abs());
    }
    (!parts.is_empty()).then_some(Figure { x, top, foot, half_w })
}

/// A model as drawn: its parts' boxes, and the point its root stands on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    /// Each mesh shown, boxed in its own axes ([`Volume::of_mesh`]).
    pub parts: Vec<Volume>,
    /// Where its root stands.
    pub feet: Vec3,
}

impl Model {
    /// The highest point it reaches, metres.
    pub fn top(&self) -> f32 {
        self.parts.iter().map(Volume::top).fold(f32::NEG_INFINITY, f32::max)
    }
}

/// A unit's figure on the screen, the drawing's pixels (y down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure {
    /// Its axis: the screen's x of the point it stands on.
    pub x: f32,
    /// The highest row its drawn volume reaches.
    pub top: f32,
    /// The lowest.
    pub foot: f32,
    /// How far it reaches either side of its axis.
    pub half_w: f32,
}

impl Figure {
    /// The point `gap` over its top on its axis, whole pixels: the foot of the lowest icon.
    pub fn head(&self, gap: f32) -> Vec2 {
        Vec2::new(self.x.round(), (self.top - gap).floor())
    }

    /// An icon `w` by `h` centred on its axis, its foot `lift` over [`Figure::head`] (the icons under it).
    ///
    /// ```
    /// use rustline::presentation::unit_marks::Figure;
    /// let f = Figure { x: 100.4, top: 50.6, foot: 90.0, half_w: 6.0 };
    /// let r = f.over(2.0, 16.0, 16.0, 0.0);
    /// assert_eq!((r.min.x, r.min.y, r.max.x, r.max.y), (92.0, 32.0, 108.0, 48.0));
    /// ```
    pub fn over(&self, gap: f32, w: f32, h: f32, lift: f32) -> Rect {
        let p = self.head(gap);
        let x0 = p.x - (w * 0.5).round();
        let y1 = p.y - lift;
        Rect::new(x0, y1 - h, x0 + w, y1)
    }

    /// The health bar `w` by `h` centred on its axis, `gap` under its foot, whole pixels.
    ///
    /// ```
    /// use rustline::presentation::unit_marks::Figure;
    /// let f = Figure { x: 100.4, top: 50.0, foot: 90.2, half_w: 6.0 };
    /// let r = f.bar(2.0, 22.0, 4.0);
    /// assert_eq!((r.min.x, r.min.y, r.max.x, r.max.y), (89.0, 93.0, 111.0, 97.0));
    /// ```
    pub fn bar(&self, gap: f32, w: f32, h: f32) -> Rect {
        let x0 = (self.x - w * 0.5).round();
        let y0 = (self.foot + gap).ceil();
        Rect::new(x0, y0, x0 + w, y0 + h)
    }

    /// The row of icons over it (the director, 2026-12-20: «Le icone devono essere disegnate a destra dell'icona del
    /// tipo di unità, in una riga»): one slot for each width of `ws`, their feet on [`Figure::head`], the first (the
    /// unit's type, or its first state when it has no type icon) centred on its axis, so it never moves when a state
    /// comes or goes, the others to its right `icon_gap` apart, whole pixels. All in the drawing's pixels, which the
    /// whole scale of the interface multiplies.
    ///
    /// ```
    /// use rustline::presentation::unit_marks::Figure;
    /// let f = Figure { x: 100.4, top: 50.6, foot: 90.0, half_w: 6.0 };
    /// let r = f.row(2.0, 2.0, &[16.0, 16.0, 32.0]);
    /// assert_eq!((r[0].min.x, r[0].max.y), (92.0, 48.0));
    /// assert_eq!((r[1].min.x, r[1].max.x), (110.0, 126.0));
    /// assert_eq!((r[2].min.x, r[2].min.y, r[2].max.y), (128.0, 16.0, 48.0));
    /// ```
    pub fn row(&self, gap: f32, icon_gap: f32, ws: &[f32]) -> Vec<Rect> {
        let p = self.head(gap);
        let mut x = p.x - (ws.first().copied().unwrap_or(0.0) * 0.5).round();
        ws.iter()
            .map(|&w| {
                let r = Rect::new(x, p.y - w, x + w, p.y);
                x += w + icon_gap;
                r
            })
            .collect()
    }

    /// The box it fills on the screen.
    pub fn rect(&self) -> Rect {
        Rect::new(self.x - self.half_w, self.top, self.x + self.half_w, self.foot)
    }
}

/// What an icon in a unit's row stands for (design/icone-unita-16.md), in the row's order left to right: the unit's
/// type first, then its states by how much they matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Status {
    /// Its type (role, vehicle): the director's `Units_Small`.
    Type,
    /// Its band has surrendered: the white flag.
    Yielded,
    /// Its band's state: «?» investigating, «!» engaged, the arrow retreating, pinned.
    Band,
    /// He is shaken (morale under `ai.morale.shaken`): «!».
    Shaken,
    /// He is being tended (a medic, a healer, the medical bay): the green cross.
    Healing,
    /// He carries the band's radio: its waves.
    Radio,
    /// The cover he has, with its bar toward the threat (in the tactical pause).
    Cover,
}

/// The icons of a unit's row in their order ([`Status`]), at most `max` (the least important dropped).
///
/// ```
/// use rustline::presentation::unit_marks::{Status, row_of};
/// assert_eq!(row_of(&[Status::Cover, Status::Shaken, Status::Type], 4), vec![Status::Type, Status::Shaken, Status::Cover]);
/// assert_eq!(row_of(&[Status::Cover, Status::Radio, Status::Band, Status::Type, Status::Shaken], 4).len(), 4);
/// ```
pub fn row_of(icons: &[Status], max: usize) -> Vec<Status> {
    let mut v = icons.to_vec();
    v.sort();
    v.dedup();
    v.truncate(max);
    v
}

/// One of our men's row: his type, «!» when shaken (`shaken_at`), the green cross while he is tended (`healing`), his
/// cover shield when it shows (`cover`).
pub fn man_row(m: &Soldier, shaken_at: f32, healing: bool, cover: bool, max: usize) -> Vec<Status> {
    let mut v = vec![Status::Type];
    if m.morale < shaken_at {
        v.push(Status::Shaken);
    }
    if healing {
        v.push(Status::Healing);
    }
    if cover {
        v.push(Status::Cover);
    }
    row_of(&v, max)
}

/// A raider's row: his type when it shows (`typed`: in the tactical pause, as ours), his band's sign when he leads it
/// and it shows (`band`: [`Status::Band`] or [`Status::Yielded`]), the radio when he carries it and it shows.
///
/// ```
/// use rustline::presentation::unit_marks::{Status, raider_row};
/// assert_eq!(raider_row(false, Some(Status::Band), true, 4), vec![Status::Band, Status::Radio]);
/// assert_eq!(raider_row(true, None, false, 4), vec![Status::Type]);
/// ```
pub fn raider_row(typed: bool, band: Option<Status>, radio: bool, max: usize) -> Vec<Status> {
    let mut v = Vec::new();
    if typed {
        v.push(Status::Type);
    }
    v.extend(band);
    if radio {
        v.push(Status::Radio);
    }
    row_of(&v, max)
}

/// A unit's type icon: a cell of the director's `Units_Small` (our eight roles, and the Horde's men of the same
/// trades), or one of the 16 x 16 icons ([`super::v01::ICONS16`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeIcon {
    /// A cell of `Units_Small`.
    Cell(u32),
    /// An icon of `icone16/`.
    Icon(&'static str),
}

/// The bars' colour of our side: our men, the tank, our transports, an allied faction's men and vehicles.
pub const BAR_OURS: &str = "#8fd86a";
/// The bars' colour of the foes: the raiders, the Horde's vehicles, a hostile faction's.
pub const BAR_FOES: &str = "#e0503a";

/// Whether one of the fleet's vehicles takes a foe's marks (the red bar, the attack cursor, the armour readout under
/// the gun's ring, the red see-through): all of them but those beside us, an allied Rats hull (src/horde/rats.rs),
/// which takes our allies' (the green bar and see-through, as our transports). Its body keeps its own colours.
pub fn fleet_foe(fleet: &crate::horde::Fleet, v: &crate::horde::Veh) -> bool {
    !fleet.ally(v)
}

/// A bar's colour by its side: [`BAR_FOES`] for a foe, else [`BAR_OURS`].
pub fn bar_colour(foe: bool) -> Color {
    super::paint::hex(if foe { BAR_FOES } else { BAR_OURS })
}

/// The type icon of a man's role or a vehicle's kind, by its id in the content (design/icone-unita-16.md): the Horde's
/// flamer, mortar, bomber and dog, its vehicles, our transports; the other men their trade's cell of `Units_Small`.
///
/// ```
/// use rustline::presentation::unit_marks::{TypeIcon, type_icon};
/// assert_eq!(type_icon("r_flame"), Some(TypeIcon::Icon("lanciafiamme")));
/// assert_eq!(type_icon("truck"), Some(TypeIcon::Icon("camion_corazzato")));
/// assert_eq!(type_icon("r_mg"), Some(TypeIcon::Cell(5)));
/// assert_eq!(type_icon("tank"), None);
/// ```
pub fn type_icon(id: &str) -> Option<TypeIcon> {
    let icon = match id {
        "r_flame" | "flame" => "lanciafiamme",
        "r_mortar" | "mortar" => "mortaio",
        "r_bomber" | "bomber" => "kamikaze",
        "dog" => "cane",
        "bike" => "moto",
        "buggy" => "buggy",
        "technical" => "tecnica",
        "truck" => "camion_corazzato",
        "r_tank" => "carro_rottami",
        "r_spg" => "semovente",
        "boss" => "carro_capo",
        "jeep" => "jeep",
        "htrack" => "semicingolato",
        _ => return super::v01::role_cell(id).map(TypeIcon::Cell),
    };
    Some(TypeIcon::Icon(icon))
}

/// The type icon over one of the Horde's vehicles, by its kind's id, whether it carries a warlord's title (`titled`) and
/// whether it is a structure that never moves (`inert`: a depot, the radio post).
pub fn veh_icon(id: &str, titled: bool, inert: bool) -> Option<TypeIcon> {
    // a structure none (its title stays written over it); the Chief his own tank; a warlord the crown («capo»,
    // design/icone-unita-16.md 5); the others their kind's
    if inert {
        None
    } else if titled && id != "boss" {
        Some(TypeIcon::Icon("capo"))
    } else {
        type_icon(id)
    }
}

/// Whether one of the Horde's vehicles with title `title` carries a warlord, the crown over it ([`veh_icon`]): any
/// title but the convoy's ([`crate::campaign::convoy::TRUCK_TITLE`], design/ia-generale.md §3.2), an armoured truck
/// with no warlord in it, which keeps its kind's icon.
pub fn warlord(title: Option<&str>) -> bool {
    title.is_some_and(|t| t != crate::campaign::convoy::TRUCK_TITLE)
}

/// The type icon of one of a faction's people who do not fight, by the faction (design/fazioni.md 3: the Free
/// Peoples' healer, the merchants' merchant, the rats' reader).
pub fn person_icon(faction: &str) -> Option<TypeIcon> {
    Some(TypeIcon::Icon(match faction {
        "coloni" => "guaritore",
        "mercanti" => "mercante",
        "ratti" => "lettore",
        _ => return None,
    }))
}

/// Draws type icon `t` in `r` (16 x 16), `tint` over it.
pub fn draw_type(p: &mut super::paint::Paint, t: TypeIcon, r: Rect, tint: Color) {
    match t {
        TypeIcon::Cell(c) => p.v01_sprite("Units_Small", Some(Rect::new(c as f32 * 16.0, 0.0, c as f32 * 16.0 + 16.0, 16.0)), r.min.x, r.min.y, r.width(), r.height(), tint),
        TypeIcon::Icon(n) => p.v01_sprite(&format!("icone16/{n}"), None, r.min.x, r.min.y, r.width(), r.height(), tint),
    }
}

/// Draws the 16 x 16 state icon `name` (`icone16/<name>`) in `r`.
pub fn draw_icon(p: &mut super::paint::Paint, name: &str, r: Rect) {
    p.v01_sprite(&format!("icone16/{name}"), None, r.min.x, r.min.y, r.width(), r.height(), Color::WHITE);
}

/// Who is being tended now: a man's health that rose (only tending raises it: a medic, a healer, the medical bay) in
/// the last `HEAL_SHOW_S` seconds ([`track_healing`]).
#[derive(Resource, Clone, Debug, Default)]
pub struct Healing(HashMap<(usize, usize), (f32, f32)>);

/// A tended man keeps his green cross this long after his health last rose, seconds (the fight steps between).
pub const HEAL_SHOW_S: f32 = 0.6;

impl Healing {
    /// Whether man `mi` of squad `si` is being tended at `now` (real seconds).
    pub fn on(&self, si: usize, mi: usize, now: f32) -> bool {
        self.0.get(&(si, mi)).is_some_and(|&(_, t)| now - t < HEAL_SHOW_S)
    }

    /// One look: each man's health now, `now` real seconds; a rise marks him tended.
    pub fn look(&mut self, men: impl Iterator<Item = ((usize, usize), f32)>, now: f32) {
        for (k, hp) in men {
            let e = self.0.entry(k).or_insert((hp, f32::NEG_INFINITY));
            if hp > e.0 + 1e-4 {
                e.1 = now;
            }
            e.0 = hp;
        }
    }
}

/// Each frame: who is being tended ([`Healing`]).
pub fn track_healing(inf: Option<Res<crate::systems::infantry::Infantry>>, real: Res<Time<Real>>, mut heal: ResMut<Healing>) {
    let Some(inf) = inf else { return };
    let now = real.elapsed_secs();
    heal.look(inf.squads.iter().enumerate().flat_map(|(s, q)| q.soldiers.iter().enumerate().filter(|(_, m)| m.alive()).map(move |(i, m)| ((s, i), m.hp))), now);
}

/// How many times their body the men are drawn: `world.fig_scale`, times `aids.fig_big_scale` with «unità grandi»
/// (`big`), as the cursor reckons them ([`crate::presentation::tank_view::drawn_raiders`]).
pub fn man_k(cfg: &GameConfig, big: bool) -> f32 {
    cfg.soldier_model.fig_scale * if big { cfg.aids.fig_big_scale } else { 1.0 }
}

/// Man `m`'s figure, drawn `k` times his body ([`man_k`]).
pub fn man_figure(ic: &InfantryCfg, k: f32, m: &Soldier, project: impl Fn(Vec3) -> Option<Vec2>) -> Option<Figure> {
    let d = DrawnMan::of(ic, m, k);
    Volume::man(&d).figure(d.feet, project)
}

/// The men's size now: the settings' pick ([`super::aids::BigFigures`]), else the config's start (`aids.fig_big`).
pub fn big_now(cfg: &GameConfig, fig: Option<&super::aids::BigFigures>) -> bool {
    fig.and_then(|f| f.0).unwrap_or(cfg.aids.fig_big)
}

/// What a drawer needs to find the figures on the screen this frame: the camera, the drawing's scale, the models'
/// volumes, the men's size and the marks' gap.
pub struct Marker<'a> {
    /// The models as drawn ([`measure_volumes`]).
    pub vols: Option<&'a Volumes>,
    /// The field's camera.
    pub cam: &'a Camera,
    /// Where it stands.
    pub gt: &'a GlobalTransform,
    /// The drawing's scale ([`super::paint::Paint::scale`]).
    pub scale: f32,
    /// The men's bodies.
    pub ic: &'a InfantryCfg,
    /// How many times their body they are drawn ([`man_k`]).
    pub k: f32,
    /// [`MarksCfg::gap`].
    pub gap: f32,
}

impl<'a> Marker<'a> {
    /// For the camera `cam` at `gt`, the drawing at `scale`, the models `vols`, the men's size picked in `fig`, the
    /// gap `gap`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(cam: &'a Camera, gt: &'a GlobalTransform, scale: f32, cfg: &'a GameConfig, vols: Option<&'a Volumes>, fig: Option<&super::aids::BigFigures>, gap: f32) -> Self {
        Self { vols, cam, gt, scale, ic: &cfg.infantry, k: man_k(cfg, big_now(cfg, fig)), gap }
    }

    /// A world point on the drawing.
    pub fn project(&self, p: Vec3) -> Option<Vec2> {
        super::interface::to_screen(self.cam, self.gt, p, self.scale)
    }

    /// The figure of man `m`, place `mi` of squad `si`, on the point his model stands on: his body's upright cylinder
    /// as drawn, its top raised to the highest row his posed model reaches (a rifle raised, held out); its foot stays
    /// the cylinder's, as a skinned body's bounds by its bones reach far wider than his feet and the bar would float
    /// off him.
    pub fn man(&self, si: usize, mi: usize, m: &Soldier) -> Option<Figure> {
        let d = DrawnMan::of(self.ic, m, self.k);
        match self.vols.and_then(|v| v.men.get(&(si, mi))) {
            Some(md) => {
                let body = self.volume(Volume::upright(md.feet, d.h, d.r), md.feet)?;
                let posed = figure_of(&md.parts, md.feet, |p| self.project(p));
                Some(Figure { top: posed.map_or(body.top, |f| f.top.min(body.top)), ..body })
            }
            None => self.volume(Volume::upright(d.feet, d.h, d.r), d.feet),
        }
    }

    /// The tank's figure: its model's as drawn, or a box `half` round on `feet` before it shows.
    pub fn tank(&self, feet: Vec3, half: f32) -> Option<Figure> {
        match self.vols.and_then(|v| v.tank.as_ref()) {
            Some(md) => figure_of(&md.parts, md.feet, |p| self.project(p)),
            None => self.volume(Volume::upright(feet, VEH_FALLBACK_H_M, half), feet),
        }
    }

    /// Our transport `id`'s figure: its model's as drawn, or a box `rad` round on `feet` before it shows.
    pub fn transport(&self, id: u32, feet: Vec3, rad: f32) -> Option<Figure> {
        match self.vols.and_then(|v| v.trans.get(&id)) {
            Some(md) => figure_of(&md.parts, md.feet, |p| self.project(p)),
            None => self.volume(Volume::upright(feet, VEH_FALLBACK_H_M, rad), feet),
        }
    }

    /// Horde vehicle `id`'s figure: its model's as drawn, or a box `rad` round on `feet` before it shows.
    pub fn veh(&self, id: u32, feet: Vec3, rad: f32) -> Option<Figure> {
        match self.vols.and_then(|v| v.vehs.get(&id)) {
            Some(md) => figure_of(&md.parts, md.feet, |p| self.project(p)),
            None => self.volume(Volume::upright(feet, VEH_FALLBACK_H_M, rad), feet),
        }
    }

    /// The figure of volume `v` standing on `axis`.
    pub fn volume(&self, v: Volume, axis: Vec3) -> Option<Figure> {
        v.figure(axis, |p| self.project(p))
    }

    /// The height a man is drawn standing, metres.
    pub fn man_h(&self) -> f32 {
        self.ic.body_h_m * self.k
    }
}

/// The units' models as drawn ([`Model`]: each mesh's box and the point it stands on), measured after the transforms
/// each frame ([`measure_volumes`]): what the marks over and under them stand clear of.
#[derive(Resource, Clone, Debug, Default)]
pub struct Volumes {
    /// Our tank's model.
    pub tank: Option<Model>,
    /// Each Horde vehicle's model by its id, while it shows.
    pub vehs: HashMap<u32, Model>,
    /// Each man's model by his squad and place, while it shows.
    pub men: HashMap<(usize, usize), Model>,
    /// Each of our transports' model by its id, while it shows.
    pub trans: HashMap<u32, Model>,
}

/// Before a model shows (or with none), a vehicle's volume: an upright box `rad` round and this tall, metres.
pub const VEH_FALLBACK_H_M: f32 = 2.6;

/// Each frame after the transforms and the bounds: the box of every mesh shown under the tank's model, each Horde
/// vehicle's and each man's (a skinned body's bounds follow its bones: Bevy's `DynamicSkinnedMeshBounds`, the glTF
/// loader's default), with the point the model's root stands on.
pub fn measure_volumes(
    mut vols: ResMut<Volumes>,
    roots: Query<&GlobalTransform>,
    tanks: Query<Entity, With<super::vehicle_model::TankRig>>,
    vehs: Query<(Entity, &crate::horde::view::VehBox)>,
    men: Query<(Entity, &super::squad_view::SoldierModel, &InheritedVisibility)>,
    trans: Query<(Entity, &super::transport_view::TransportModel)>,
    kids: Query<&Children>,
    meshes: Query<(&Aabb, &GlobalTransform, &InheritedVisibility)>,
) {
    let measure = |root: Entity| -> Option<Model> {
        let feet = roots.get(root).ok()?.translation();
        let parts: Vec<Volume> = std::iter::once(root)
            .chain(kids.iter_descendants(root))
            .filter_map(|e| meshes.get(e).ok())
            .filter(|(_, _, v)| v.get())
            .map(|(a, gt, _)| Volume::of_mesh(a, gt))
            .collect();
        (!parts.is_empty()).then_some(Model { parts, feet })
    };
    vols.tank = tanks.iter().next().and_then(measure);
    vols.vehs.clear();
    for (e, b) in &vehs {
        if let Some(v) = measure(e) {
            vols.vehs.insert(b.0, v);
        }
    }
    vols.trans.clear();
    for (e, t) in &trans {
        if let Some(v) = measure(e) {
            vols.trans.insert(t.id, v);
        }
    }
    vols.men.clear();
    for (e, key, shown) in &men {
        if shown.get()
            && let Some(v) = measure(e)
        {
            vols.men.insert((key.0, key.1), v);
        }
    }
}

/// The marks' measures, the drawing's pixels (config/interfaccia.json `marks`).
#[derive(serde::Deserialize, serde::Serialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(default)]
pub struct MarksCfg {
    /// Between a figure's top and the lowest icon over it, and between its foot and its bar.
    pub gap: f32,
    /// A man's health bar, `w` by `h`.
    pub man_bar: super::ui_layout::Bx,
    /// A Horde vehicle's.
    pub veh_bar: super::ui_layout::Bx,
    /// The Chief's long one (`big_bar`).
    pub big_bar: super::ui_layout::Bx,
    /// Our tank's.
    pub tank_bar: super::ui_layout::Bx,
    /// The bar of the taking of a band that surrendered, white, under its leader's health bar (the director,
    /// 2026-12-20), `gap` under it.
    pub take_bar: super::ui_layout::Bx,
    /// An icon of a unit's row, square (the director: all 16 x 16).
    pub icon: f32,
    /// Between two icons of the row.
    pub icon_gap: f32,
    /// The most icons in a row, its type's among them.
    pub row_max: usize,
}

impl MarksCfg {
    /// The taking's bar under the health bar `health` (a man's, from [`Figure::bar`]).
    pub fn take_under(&self, health: Rect) -> Rect {
        let x0 = (health.center().x - self.take_bar.w * 0.5).round();
        let y0 = health.max.y + self.gap;
        Rect::new(x0, y0, x0 + self.take_bar.w, y0 + self.take_bar.h)
    }
}
