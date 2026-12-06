//! What a map is made of before its land is raised: the biome and the zone layout (they set the land's preset), the
//! geographies that stand between the start and the exit (ridges with their passes, a wide river, plateaus, hills)
//! and the map's shape (open, a valley between rock walls, a basin ringed by mountains).
//!
//! A port of js/biomes.js (`biomePreset`, `geoShape`, `mapGeoIds`) and js/content/base/lands.js (`registerGeo`,
//! `registerShape`) at commit 35266ce (porting phase 9, production/porting-plan.md). The numbers come from `data/`:
//! the rules of `rules.world` (their config.js names) and the entries `biome.<id>` and `layout.<id>` of
//! `data/base/lands.toml`, put into `[map]` of the config at load (src/content/rules_map.rs).

use std::f64::consts::FRAC_1_SQRT_2;

use serde::Deserialize;

use super::{
    noise::{LandRng, fbm, smooth, vnoise},
    relief::ReliefCfg,
};

/// A biome's map preset (js/content/base/lands.js `registerBiome`, its `map` and `fuel`): entry `biome.<id>`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BiomeDef {
    /// The entry's id (desert, forest, ice, ash).
    pub id: String,
    /// The mesa band and its canyon.
    pub mesa: bool,
    /// Lakes in the low ground.
    pub lakes: bool,
    /// Share of the map under woods, before the layout's factor.
    pub forest: f64,
    /// How tall the mountains grow, times config.js `mountain_amount`.
    pub mountains: f64,
    /// How readily its bare ground carries a fire (js/fire.js groundFuel).
    pub fuel: f64,
    /// The sky and the fog, 0xRRGGBB.
    pub sky: u32,
    /// The light from the sky, 0xRRGGBB.
    pub hemi_sky: u32,
    /// The light from the ground, 0xRRGGBB.
    pub hemi_ground: u32,
    /// The sky light's strength.
    pub hemi_k: f64,
    /// The sun's colour, 0xRRGGBB.
    pub sun_color: u32,
    /// The sun's strength.
    pub sun_k: f64,
    /// The water's colour, 0xRRGGBB.
    pub water_color: u32,
    /// How opaque the water is.
    pub water_alpha: f64,
    /// The ground's grass tint (js/ground.js groundPaint), 0xRRGGBB.
    pub tint_grass: u32,
    /// How much of the grass tint.
    pub tint_grass_k: f64,
    /// The ground's mud tint (js/ground.js groundPaint), 0xRRGGBB.
    pub tint_mud: u32,
    /// How much of the mud tint.
    pub tint_mud_k: f64,
    /// The ground's rock tint (js/ground.js groundPaint), 0xRRGGBB.
    pub tint_rock: u32,
    /// How much of the rock tint.
    pub tint_rock_k: f64,
    /// The ground's road tint (js/ground.js groundPaint), 0xRRGGBB.
    pub tint_road: u32,
    /// How much of the road tint.
    pub tint_road_k: f64,
    /// The ground's dirt tint (js/ground.js groundPaint), 0xRRGGBB.
    pub tint_dirt: u32,
    /// How much of the dirt tint.
    pub tint_dirt_k: f64,
    /// The trees: below the first share conifers, below the second broadleaves, the rest dead (js/terrain.js).
    pub trees: [f64; 2],
    /// The conifers' colours.
    pub conifer: Vec<u32>,
    /// The broadleaves' colours.
    pub leaf: Vec<u32>,
    /// The dead trees' colours.
    pub dead: Vec<u32>,
    /// The grass tufts' colours.
    pub tuft: Vec<u32>,
    /// Grass tufts, times config.js `grass_tufts`.
    pub tufts: f64,
    /// Mud patches, times config.js `mud_patches`.
    pub mud_k: f64,
    /// Snow on the roofs (js/view.js).
    pub snow: bool,
    /// Its huts are adobe (`hut: adobeHut`, the desert's), else a tin shack (phase 9c).
    pub adobe_hut: bool,
}

/// A zone layout's map preset (js/content/base/lands.js `registerLayout`): entry `layout.<id>`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LayoutDef {
    /// The entry's id (wild, rural, villages, city).
    pub id: String,
    /// How much of the biome's forest it keeps.
    pub forest_k: f64,
    /// Lone ruins, times config.js `ruin_count`.
    pub ruins_k: f64,
    /// Rock outcrops, times config.js `rock_count`.
    pub rocks_k: f64,
    /// Its roads' class (design/bridge-rules.md P3): 0 a track, 1 a road, 2 a main road; a bridge's width and kind
    /// follow it.
    pub road_class: u32,
    /// T6 (director, 6 December 2026): its farmsteads on a map the JS's size (more on a bigger one, by its area) ...
    pub farms: f64,
    /// ... its villages ...
    pub villages: f64,
    /// ... and its lone huts; each times its map type's `houses_k`.
    pub huts: f64,
}

/// A map type (design/terrain-rules.md T2, terrain rules v3 phase 1): what kind of land and water a map is, chosen
/// before anything else (entry `maptype.<id>` of data/base/lands.toml). A map need not have a river.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MapTypeDef {
    /// The entry's id (valley_river, plain_river, plain_canals, hills, ruined_city, dry).
    pub id: String,
    /// Its name in the SITREP line.
    pub name: String,
    /// The chance it has a river.
    pub river_chance: f64,
    /// The river runs wide, with its two fords (the river in a valley).
    pub wide_river: bool,
    /// How much the river's surface falls along its course, times `river_drop` (a slow river falls less).
    pub river_drop_k: f64,
    /// A network of canals, works of man (T3): the water phase draws them.
    pub canals: bool,
    /// Lakes where the biome has them.
    pub lakes: bool,
    /// The widest hollows hold water as ponds.
    pub ponds: bool,
    /// The most streams that drain the land.
    pub streams_max: u32,
    /// The land's mountains, times.
    pub mountain_k: f64,
    /// The low ground's rolling capped at this many metres (0: not capped).
    pub relief_max_m: f64,
    /// T6 (director, 6 December 2026): its layout's farmsteads, villages and huts, times this (few, scattered houses
    /// in the hills).
    pub houses_k: f64,
    /// The geographies it fits; a pick naming none draws one of these.
    pub geos: Vec<String>,
    /// The map shapes it fits.
    pub shapes: Vec<String>,
    /// The zone layouts it fits; a pick naming none takes the first.
    pub layouts: Vec<String>,
    /// How often it is drawn among the types that fit.
    pub weight: f64,
    /// The factions that hold this kind of land more often ...
    pub factions: Vec<String>,
    /// ... its weight times this when the sector's faction is one of them.
    pub faction_k: f64,
}

impl MapTypeDef {
    /// Whether it fits what a pick has already set: its layout (when named), every geography it names, its shape.
    #[must_use]
    pub fn fits(&self, pick: &MapPick) -> bool {
        pick.layout.as_ref().is_none_or(|l| self.layouts.contains(l))
            && pick.geos.as_ref().is_none_or(|gs| gs.iter().all(|g| self.geos.iter().any(|t| t == g.id())))
            && self.shapes.iter().any(|s| s == pick.shape.id())
    }

    /// Its weight for the sector's faction.
    #[must_use]
    pub fn weight_for(&self, faction: Option<&str>) -> f64 {
        self.weight * if faction.is_some_and(|f| self.factions.iter().any(|t| t == f)) { self.faction_k } else { 1.0 }
    }
}

/// `[map]` of the config: the rules of the geographies, the shapes and the hollows, all from `data/`
/// (`rules.world.<config.js name>`), and the biomes and layouts from their entries.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MapCfg {
    /// config.js `wall_height`: the rock walls round a valley or a basin, metres.
    pub wall_height_m: f64,
    /// config.js `valley_width`: a valley's half width, share of the map's side.
    pub valley_width: f64,
    /// T1.2: a basin's mean radius to the foot of its walls, share of the map's side (the JS's 0.47).
    pub basin_radius: f64,
    /// T1.2: how far the walls' ground is pushed about before their line is drawn, metres (no circle, no straight
    /// edge readable from above).
    pub wall_warp_m: f64,
    /// T1.2: the size of that push's lumps, metres.
    pub wall_warp_scale_m: f64,
    /// T1.2: how much a basin's radius or a valley's half width swells and shrinks along the rim, share.
    pub wall_radius_vary: f64,
    /// T1.2: the narrowest the foot of a wall rises over, metres.
    pub wall_rim_min_m: f64,
    /// T1.2: the widest, metres.
    pub wall_rim_max_m: f64,
    /// T1.2: how much the walls' top rises and falls along the rim, metres either way.
    pub wall_height_vary_m: f64,
    /// config.js `ridge_height`: how tall the ridges stand over the land, metres.
    pub ridge_height_m: f64,
    /// T1.2: how much each flank of a ridge swells and shrinks on its own, metres.
    pub ridge_flank_vary_m: f64,
    /// T1.2: how far a ridge's crest bends either way in broad curves, metres.
    pub ridge_bend_m: f64,
    /// config.js `plateau_height`: the plateaus' cliff, metres.
    pub plateau_height_m: f64,
    /// config.js `hills_k`: the hills geography's mountains, times.
    pub hills_k: f64,
    /// config.js `pond_max`: ponds a map keeps in its widest hollows (the lakes besides).
    pub pond_max: u32,
    /// config.js `pond_max_cells`: a hollow wider than this (m²) stays dry.
    pub pond_max_cells: u32,
    /// config.js `pond_depth`: the deepest a pond gets, metres.
    pub pond_depth_m: f64,
    /// config.js `land_pond_depth`: the deepest a lake's bowl fills, metres.
    pub land_pond_depth_m: f64,
    /// T1 phase 3: a closed hollow no deeper than this fills with earth to its lip, metres ...
    pub drain_fill_max_m: f64,
    /// ... a deeper one fills to this under its lip, and a notch is cut through the lip down to there, metres ...
    pub drain_breach_m: f64,
    /// ... its sides climbing at most this, metres a metre ...
    pub drain_notch_side: f64,
    /// ... and a filled hollow falls this much a metre toward its way out, so the rain runs off it, metres.
    pub drain_eps_m: f64,
    /// T8 (phase 5): the most earth cut away under a site's pad, uphill, metres ...
    pub place_cut_m: f64,
    /// ... and the most its stone base raises it, downhill, metres: a place whose ground ranges more is vetoed (T6).
    pub place_base_m: f64,
    /// T6: how far the start and the exit may move off their corner of the way to find level ground, metres.
    pub place_end_r_m: f64,
    /// T6: how much a place's score likes level ground.
    pub place_flat_k: f64,
    /// T6 (director, 6 December 2026): a city district's level kept in full this far past it, metres ...
    pub city_flat_pad_m: f64,
    /// ... its edge wandering out up to this much more by a slow noise, metres ...
    pub city_flat_wobble_m: f64,
    /// ... then given back to the land over this, metres.
    pub city_flat_blend_m: f64,
    /// config.js `river_chance`: the chance a map without the river geography has a river.
    pub river_chance: f64,
    /// The streams that drain the land (map redesign, phase 1).
    pub hydro: super::hydro::HydroCfg,
    /// The biomes, in their order (`biome_force` counts from 1 in it).
    pub biome: Vec<BiomeDef>,
    /// The layouts, in their order.
    pub layout: Vec<LayoutDef>,
    /// The map types (T2), in their order.
    pub maptype: Vec<MapTypeDef>,
}

impl MapCfg {
    /// The rules of the shapes' rock walls.
    #[must_use]
    pub fn walls(&self) -> Walls {
        Walls {
            valley_width: self.valley_width,
            basin_radius: self.basin_radius,
            warp_m: self.wall_warp_m,
            warp_scale_m: self.wall_warp_scale_m,
            radius_vary: self.wall_radius_vary,
            rim_min_m: self.wall_rim_min_m,
            rim_max_m: self.wall_rim_max_m,
        }
    }

    /// The biome `id`.
    pub fn biome(&self, id: &str) -> Option<&BiomeDef> {
        self.biome.iter().find(|b| b.id == id)
    }

    /// The layout `id`.
    pub fn layout(&self, id: &str) -> Option<&LayoutDef> {
        self.layout.iter().find(|l| l.id == id)
    }

    /// The map type `id`.
    pub fn maptype(&self, id: &str) -> Option<&MapTypeDef> {
        self.maptype.iter().find(|t| t.id == id)
    }
}

/// A geography: what stands between the start and the exit (js/content/base/lands.js `registerGeo`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Geo {
    /// "creste e passi": rock ridges across the map, crossed only at their passes.
    Ridges,
    /// "fiume largo": the river always there, wide, with two fords.
    River,
    /// "altipiani": plateaus with sheer sides.
    Plateau,
    /// "colline": tall hills and narrow valleys (pairs only with the river).
    Hills,
}

impl Geo {
    /// Every geography, in the JS's order (`geo_force` counts from 1 in it).
    pub const ALL: [Geo; 4] = [Geo::Ridges, Geo::River, Geo::Plateau, Geo::Hills];

    /// The JS's id.
    pub fn id(self) -> &'static str {
        match self {
            Geo::Ridges => "ridges",
            Geo::River => "river",
            Geo::Plateau => "plateau",
            Geo::Hills => "hills",
        }
    }

    /// The geography of a JS id.
    pub fn from_id(id: &str) -> Option<Geo> {
        Geo::ALL.into_iter().find(|g| g.id() == id)
    }

    /// The SITREP name.
    pub fn name(self) -> &'static str {
        match self {
            Geo::Ridges => "creste e passi",
            Geo::River => "fiume largo",
            Geo::Plateau => "altipiani",
            Geo::Hills => "colline",
        }
    }

    /// How strongly it sets the land round it (the highest wins): hills, then ridges and plateaus, then the river.
    fn land_rank(self) -> u32 {
        match self {
            Geo::Hills => 3,
            Geo::Ridges | Geo::Plateau => 2,
            Geo::River => 1,
        }
    }

    /// Can two geographies share a sector (`geoPairs`)? The hills pair only with the river.
    pub fn pairs(self, other: Geo) -> bool {
        let only = |g: Geo| if g == Geo::Hills { Some([Geo::River]) } else { None };
        only(self).is_none_or(|o| o.contains(&other)) && only(other).is_none_or(|o| o.contains(&self))
    }

    /// The geography's change to the land preset (`land(P)`).
    fn land(self, p: &mut ReliefCfg, m: &MapCfg) {
        match self {
            // flatLand: flat land round it, so its ridges and plateaus read as walls
            Geo::Ridges | Geo::Plateau => {
                p.mountain_amount *= 0.2;
                p.mesa = false;
                p.land_relief = p.land_relief.min(6.0);
            }
            Geo::River => {
                p.mountain_amount *= 0.5;
                p.mesa = false;
            }
            Geo::Hills => {
                p.mountain_amount = p.mountain_amount.max(1.0) * m.hills_k;
                p.land_relief += 4.0;
            }
        }
    }
}

/// The map's shape (js/content/base/lands.js `registerShape`): where its rock walls stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Shape {
    /// "aperta": no walls.
    #[default]
    Open,
    /// "valle tra pareti di roccia": walls along both sides of the way through.
    Valley,
    /// "conca tra le montagne": a ring of mountains.
    Basin,
}

impl Shape {
    /// Every shape, in the JS's order (`shape_force` counts from 1 in it).
    pub const ALL: [Shape; 3] = [Shape::Open, Shape::Valley, Shape::Basin];

    /// The JS's id.
    pub fn id(self) -> &'static str {
        match self {
            Shape::Open => "open",
            Shape::Valley => "valley",
            Shape::Basin => "basin",
        }
    }

    /// The shape of a JS id.
    pub fn from_id(id: &str) -> Option<Shape> {
        Shape::ALL.into_iter().find(|s| s.id() == id)
    }

    /// How much of the rock wall stands at a canonical point, 0 none to 1 all of it (`wall(cx, cz, N, ns, C)`).
    ///
    /// The point is first pushed about by a wide noise (`w.warp_m`), then the line is drawn: a basin's radius and a
    /// valley's half width swell and shrink at two scales, and the wall's foot is as wide as a third noise says
    /// (`w.rim_min_m` to `w.rim_max_m`), so no circle and no straight edge reads from above (design/terrain-rules.md
    /// T1.2, the director on phase 1's s3).
    ///
    /// ```
    /// use rustline::world::geography::{Shape, Walls};
    /// let w = Walls { valley_width: 0.24, basin_radius: 0.44, warp_m: 14.0, warp_scale_m: 70.0, radius_vary: 0.18, rim_min_m: 6.0, rim_max_m: 22.0 };
    /// assert_eq!(Shape::Open.wall(10.0, 10.0, 192, 5, &w), 0.0);
    /// // the middle of a basin is open ground, its rim a wall
    /// assert_eq!(Shape::Basin.wall(96.0, 96.0, 192, 5, &w), 0.0);
    /// assert_eq!(Shape::Basin.wall(0.0, 0.0, 192, 5, &w), 1.0);
    /// ```
    pub fn wall(self, cx: f64, cz: f64, n: usize, ns: i32, w: &Walls) -> f64 {
        let nf = n as f64;
        let c = nf / 2.0;
        if self == Shape::Open {
            return 0.0;
        }
        // the push: two fields of wide lumps, one per axis
        let s = w.warp_scale_m.max(1.0);
        let px = cx + (fbm(cx / s, cz / s, ns + 53, 3) - 0.5) * 2.0 * w.warp_m;
        let pz = cz + (fbm(cx / s + 17.0, cz / s + 5.0, ns + 54, 3) - 0.5) * 2.0 * w.warp_m;
        let rim = |t: f64| w.rim_min_m + (w.rim_max_m - w.rim_min_m).max(0.0) * t;
        match self {
            Shape::Open => 0.0,
            Shape::Valley => {
                let v_ax = ((px - c) - (pz - c)) * FRAC_1_SQRT_2;
                let u_ax = ((px - c) + (pz - c)) * FRAC_1_SQRT_2;
                let swell = 1.0 + (vnoise(u_ax / 90.0, 7.5 + v_ax.signum() * 20.0, ns + 57) - 0.5) * 2.0 * w.radius_vary;
                let hw = nf * w.valley_width * swell + (vnoise(u_ax / 30.0, 3.5, ns + 50) - 0.5) * 16.0;
                let foot = rim(fbm(u_ax / 40.0, 11.5 + v_ax.signum() * 20.0, ns + 56, 2));
                smooth(hw, hw + foot, v_ax.abs())
            }
            Shape::Basin => {
                // the angle's noise runs round a circle in the noise's plane, so the rim closes on itself
                let a = (pz - c).atan2(px - c);
                let (ac, as_) = (a.cos(), a.sin());
                let lumps = fbm(ac * 0.8 + 9.0, as_ * 0.8 + 9.0, ns + 51, 2);
                // and two broad lobes of the seed's own phase, so no seed's rim comes out round: three and five to a
                // turn, weaker than the noise, so they make no regular figure of their own
                let phase = |k: i32| super::noise::hash2(k, 0, ns + 58) * std::f64::consts::TAU;
                let lobes = 0.3 * (3.0 * a + phase(3)).cos() + 0.2 * (5.0 * a + phase(5)).cos();
                let r = nf * w.basin_radius * (1.0 + ((lumps - 0.5) * 2.0 + lobes) * w.radius_vary);
                let foot = rim(fbm(ac * 1.7 + 30.0, as_ * 1.7 + 30.0, ns + 56, 2));
                smooth(r, r + foot, (px - c).hypot(pz - c))
            }
        }
    }
}

/// The rules of the shapes' rock walls (design/terrain-rules.md T1.2), from [`MapCfg::walls`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walls {
    /// A valley's half width, share of the map's side.
    pub valley_width: f64,
    /// A basin's mean radius, share of the map's side.
    pub basin_radius: f64,
    /// How far a point is pushed about before the wall's line is drawn, metres.
    pub warp_m: f64,
    /// The size of the push's lumps, metres.
    pub warp_scale_m: f64,
    /// How much the radius or half width swells and shrinks, share.
    pub radius_vary: f64,
    /// The narrowest foot of the wall, metres.
    pub rim_min_m: f64,
    /// The widest, metres.
    pub rim_max_m: f64,
}

/// One ridge of the ridges geography: where it runs across the way (`u`), its passes, its noise seed and height.
#[derive(Clone, Debug, PartialEq)]
pub struct Ridge {
    /// Its place along the way (start to exit), canonical metres.
    pub u: f64,
    /// Where it is crossed, along it.
    pub passes: Vec<f64>,
    /// Its noise seed.
    pub s: i32,
    /// Its height, metres.
    pub h: f64,
}

/// The sector's geographies together in canonical space (`geoShape`): the height they add and where no site may sit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GeoShape {
    /// The ridges (ridges geography).
    pub ridges: Vec<Ridge>,
    /// The plateaus' noise seed and cliff height (plateau geography).
    pub plateau: Option<(i32, f64)>,
    /// T1.2: how much each flank of a ridge swells and shrinks on its own, metres (0: the JS's parallel flanks).
    pub flank_vary: f64,
    /// T1.2: how far a ridge's crest bends either way in broad curves, metres (0: the JS's crest).
    pub bend: f64,
}

impl GeoShape {
    /// The shapes of `geos` for a map `n` metres across, its noise seed `ns` and the start and exit `sc`, `ec`
    /// (canonical). The ridges draw their passes and heights from `rng`, as the JS's `shape()` does.
    pub fn new(geos: &[Geo], n: usize, ns: i32, sc: [f64; 2], ec: [f64; 2], m: &MapCfg, rng: &mut LandRng) -> Self {
        let mut s = GeoShape { flank_vary: m.ridge_flank_vary_m, bend: m.ridge_bend_m, ..GeoShape::default() };
        let nf = n as f64;
        for g in geos {
            match g {
                Geo::Ridges => {
                    let u0 = (sc[0] + sc[1]) * FRAC_1_SQRT_2;
                    let u1 = (ec[0] + ec[1]) * FRAC_1_SQRT_2;
                    let ts: &[f64] = if n >= 176 { &[0.26, 0.78] } else { &[0.28] };
                    for (r, t) in ts.iter().enumerate() {
                        let mut passes = vec![(rng.next_f64() - 0.5) * nf * 0.6];
                        if rng.next_f64() < 0.55 {
                            let side = if rng.next_f64() < 0.5 { 1.0 } else { -1.0 };
                            passes.push(passes[0] + side * (30.0 + rng.next_f64() * 30.0));
                        }
                        let h = m.ridge_height_m * (0.85 + rng.next_f64() * 0.3);
                        s.ridges.push(Ridge { u: u0 + (u1 - u0) * t, passes, s: ns + 40 + r as i32 * 7, h });
                    }
                }
                Geo::Plateau => s.plateau = Some((ns + 30, m.plateau_height_m)),
                Geo::River | Geo::Hills => {}
            }
        }
        s
    }

    /// The height the geographies add at a canonical point (`raise`).
    pub fn raise(&self, cx: f64, cz: f64) -> f64 {
        let mut total = 0.0;
        if !self.ridges.is_empty() {
            let mut h = 0.0f64;
            let u = (cx + cz) * FRAC_1_SQRT_2;
            let v = (cx - cz) * FRAC_1_SQRT_2;
            for r in &self.ridges {
                let uc = self.crest(r, v);
                let side = if u > uc { 1.0 } else { -1.0 };
                // T1.2: each flank swells and shrinks on its own, so the two never run parallel
                let hw = 3.0 + vnoise(v / 12.0, 1.5, r.s) * 3.0 + (vnoise(v / 30.0, 4.5 + side * 9.0, r.s + 3) - 0.5) * 2.0 * self.flank_vary;
                let hw = hw.max(1.5);
                let d = (u - uc).abs();
                if d > hw + 3.0 {
                    continue;
                }
                let gap = r.passes.iter().fold(1.0f64, |g, pv| g.min(smooth(4.0, 8.0, (v - pv).abs())));
                h = h.max(r.h * smooth(hw + 2.5, hw, d) * gap);
            }
            total += h;
        }
        if let Some((s, ph)) = self.plateau {
            total += ph * smooth(0.5, 0.535, fbm(cx / 42.0, cz / 42.0, s, 3));
        }
        total
    }

    /// Where a ridge's crest runs at `v` across the way: its wobble and (T1.2) a broad bend, so the crest is no straight
    /// line across the map.
    fn crest(&self, r: &Ridge, v: f64) -> f64 {
        r.u + (vnoise(v / 28.0, 0.5, r.s) - 0.5) * 22.0 + (vnoise(v / 80.0, 2.5, r.s + 5) - 0.5) * 2.0 * self.bend
    }

    /// True where no site may sit: on or near a ridge (`block`), wherever its bend has taken it.
    pub fn block(&self, cx: f64, cz: f64) -> bool {
        let u = (cx + cz) * FRAC_1_SQRT_2;
        let v = (cx - cz) * FRAC_1_SQRT_2;
        // the JS kept 22 m off the line the crest wobbles about; that line now bends with the crest
        self.ridges.iter().any(|r| (u - (self.crest(r, v) - (vnoise(v / 28.0, 0.5, r.s) - 0.5) * 22.0)).abs() < 22.0)
    }
}

/// What the map is to be: chosen by the campaign's sector, by the command line or, for the P1 test map, nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapPick {
    /// The biome's id; `None` is the P1 test map's land (`[relief]` as it is, no geography, no hollows).
    pub biome: Option<String>,
    /// The layout's id (`wild` when `None`).
    pub layout: Option<String>,
    /// The geographies; `None` draws one as the JS does with no sector (`mapGeoIds`).
    pub geos: Option<Vec<Geo>>,
    /// The shape.
    pub shape: Shape,
    /// The map's side, metres (`[relief] map_size_m` when `None`); rounded to 16 as the JS does.
    pub size_m: Option<u32>,
    /// How many raider camps (a campaign sector's SITREP, js world.js `wgSites` `P.camps`); `world.camp_count` when
    /// `None`.
    pub camps: Option<u32>,
    /// The campaign sector's other site counts (js world.js `world.spec`); `None` on a map with no sector.
    pub sector: Option<SectorSites>,
    /// The map type's id (T2, `--type`); `None` draws one among those that fit the rest of the pick.
    pub kind: Option<String>,
}

/// What a campaign sector sets of its map's sites (js world.js `S`, `world.spec`): the far end is its exit (the
/// Horde's gate on the last), the start has no outpost ("the tank comes alone"), and its own outposts, wrecks and
/// patrols.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SectorSites {
    /// Friendly outposts along the way (0, 1 or 2; js `S.outposts`).
    pub outposts: u32,
    /// Wrecks to strip (js `S.wrecks`).
    pub wrecks: u32,
    /// The share of `patrol_count` that roams the sector (js `S.patrolK`).
    pub patrol_k: f64,
    /// The last sector: the Horde's gate rather than an exit, and no old wall on the road (js `S.final`).
    pub fin: bool,
    /// The faction holding the sector: its settlement stands on the map (js `S.faction`, `buildSettlement`).
    pub faction: Option<String>,
    /// The settlement was destroyed: its ruins instead (js `S.ruins`).
    pub ruins: bool,
}

impl MapPick {
    /// The P1 test map.
    pub fn test() -> Self {
        MapPick::default()
    }

    /// The pick of the command line's ids (`--biome`, `--layout`, `--geo a,b`, `--shape`, `--size`): the JS's own map
    /// when none is named (desert, open lands, one geography drawn, open shape).
    ///
    /// ```
    /// use rustline::world::geography::{Geo, MapPick, Shape};
    /// let p = MapPick::from_ids(Some("ice"), None, Some("river,hills"), Some("valley"), Some(224)).unwrap();
    /// assert_eq!((p.geos, p.shape), (Some(vec![Geo::River, Geo::Hills]), Shape::Valley));
    /// assert!(MapPick::from_ids(None, None, Some("sea"), None, None).is_err());
    /// ```
    pub fn from_ids(biome: Option<&str>, layout: Option<&str>, geo: Option<&str>, shape: Option<&str>, size_m: Option<u32>) -> Result<Self, String> {
        let geos = match geo {
            None => None,
            Some(list) => Some(
                list.split(',')
                    .map(|g| Geo::from_id(g.trim()).ok_or_else(|| format!("geografia sconosciuta: {g} (ci sono ridges, river, plateau, hills)")))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
        };
        let shape = match shape {
            None => Shape::Open,
            Some(s) => Shape::from_id(s).ok_or_else(|| format!("forma sconosciuta: {s} (ci sono open, valley, basin)"))?,
        };
        // a valley sector is 224 m across (js/campaign.js, js/content/base/leveltest.js)
        let size_m = size_m.or(if shape == Shape::Valley { Some(224) } else { None });
        Ok(MapPick { biome: Some(biome.unwrap_or("desert").to_owned()), layout: layout.map(str::to_owned), geos, shape, size_m, camps: None, sector: None, kind: None })
    }

    /// True for the P1 test map.
    pub fn is_test(&self) -> bool {
        self.biome.is_none()
    }

    /// Checks the ids against `m` and the geographies' pairs. The error names what is wrong, in Italian.
    pub fn check(&self, m: &MapCfg) -> Result<(), String> {
        if let Some(b) = &self.biome
            && m.biome(b).is_none()
        {
            let ids: Vec<&str> = m.biome.iter().map(|b| b.id.as_str()).collect();
            return Err(format!("bioma sconosciuto: {b} (ci sono {})", ids.join(", ")));
        }
        if let Some(l) = &self.layout
            && m.layout(l).is_none()
        {
            let ids: Vec<&str> = m.layout.iter().map(|l| l.id.as_str()).collect();
            return Err(format!("disposizione sconosciuta: {l} (ci sono {})", ids.join(", ")));
        }
        if let Some(k) = &self.kind {
            let Some(t) = m.maptype(k) else {
                let ids: Vec<&str> = m.maptype.iter().map(|t| t.id.as_str()).collect();
                return Err(format!("tipo di mappa sconosciuto: {k} (ci sono {})", ids.join(", ")));
            };
            if !t.fits(self) {
                return Err(format!("il tipo {k} non sta con questa disposizione, geografia o forma (va con {}; {}; {})", t.layouts.join(", "), t.geos.join(", "), t.shapes.join(", ")));
            }
        }
        if let Some(g) = &self.geos {
            if g.len() > 2 {
                return Err("al massimo due geografie".into());
            }
            if g.len() == 2 && !g[0].pairs(g[1]) {
                return Err(format!("{} e {} non stanno insieme", g[0].id(), g[1].id()));
            }
        }
        Ok(())
    }
}

/// What the map turned out to be: the pick with its draws made.
#[derive(Clone, Debug, PartialEq)]
pub struct MapSpec {
    /// The biome (`None`: the P1 test map).
    pub biome: Option<BiomeDef>,
    /// The layout (`None`: the P1 test map).
    pub layout: Option<LayoutDef>,
    /// The geographies.
    pub geos: Vec<Geo>,
    /// The shape.
    pub shape: Shape,
    /// The geographies' shapes in canonical space.
    pub geo: GeoShape,
    /// Share of the map under woods (biome times layout).
    pub forest: f64,
    /// The map type (T2; `None` on the P1 test map, or when no type fits the pick).
    pub kind: Option<MapTypeDef>,
}

impl MapSpec {
    /// The P1 test map's spec: nothing drawn.
    pub fn test() -> Self {
        MapSpec { biome: None, layout: None, geos: Vec::new(), shape: Shape::Open, geo: GeoShape::default(), forest: 0.0, kind: None }
    }

    /// The SITREP line of the map: biome, layout, geographies and shape, in Italian.
    pub fn line(&self) -> String {
        let Some(b) = &self.biome else { return "mappa di prova (P1)".into() };
        let geos: Vec<&str> = self.geos.iter().map(|g| g.name()).collect();
        let shape = match self.shape {
            Shape::Open => "aperta",
            Shape::Valley => "valle tra pareti di roccia",
            Shape::Basin => "conca tra le montagne",
        };
        let kind = self.kind.as_ref().map_or(String::new(), |k| format!(", {}", k.name));
        format!("bioma {}, {}, {}, mappa {}{kind}", b.id, self.layout.as_ref().map_or("wild", |l| l.id.as_str()), geos.join(" + "), shape)
    }
}

/// The map type of a pick (T2, the first thing chosen): the one it names, else one drawn by `rng` among those that fit
/// what it has already set, each by its weight for the sector's faction; `None` when none fits.
pub fn pick_type(pick: &MapPick, m: &MapCfg, rng: &mut LandRng) -> Option<MapTypeDef> {
    if let Some(k) = &pick.kind {
        return m.maptype(k).cloned();
    }
    let faction = pick.sector.as_ref().and_then(|s| s.faction.as_deref());
    let fit: Vec<(&MapTypeDef, f64)> = m.maptype.iter().filter(|t| t.fits(pick)).map(|t| (t, t.weight_for(faction))).filter(|(_, w)| *w > 0.0).collect();
    let total: f64 = fit.iter().map(|f| f.1).sum();
    if fit.is_empty() || total <= 0.0 {
        return None;
    }
    let mut r = rng.next_f64() * total;
    for (t, w) in &fit {
        if r < *w {
            return Some((*t).clone());
        }
        r -= w;
    }
    fit.last().map(|f| f.0.clone())
}

/// The land's preset for a pick (js/world.js `mapPreset` with `biomePreset`, then the strongest geography's `land`),
/// with the map type chosen first (T2) and the geographies drawn: `rng` draws the type when the pick names none, then a
/// geography of the type's when the pick names none, after the frame's two draws. The type sets the water (river,
/// lakes) and the land's relief over the geography's. The P1 test map keeps `base` as it is and draws nothing.
pub fn preset(base: &ReliefCfg, pick: &MapPick, m: &MapCfg, rng: &mut LandRng) -> (ReliefCfg, MapSpec) {
    let mut p = base.clone();
    let Some(bid) = &pick.biome else { return (p, MapSpec::test()) };
    let kind = pick_type(pick, m, rng);
    let b = m.biome(bid).cloned();
    let layout_id = pick.layout.clone().or_else(|| kind.as_ref().and_then(|k| k.layouts.first().cloned())).unwrap_or_else(|| "wild".to_owned());
    let l = m.layout(&layout_id).cloned();
    if let Some(s) = pick.size_m {
        p.map_size_m = ((f64::from(s) / 16.0).round() * 16.0) as u32;
    }
    let mut forest = 0.0;
    if let Some(b) = &b {
        p.mesa = b.mesa;
        p.lakes = b.lakes;
        p.mountain_amount *= b.mountains;
        forest = (b.forest * l.as_ref().map_or(1.0, |l| l.forest_k)).min(1.0);
    }
    p.river_chance = m.river_chance;
    // the director's rule (nature curved): the game's river bends more and sooner than the JS's
    if m.hydro.river_bend_len_m > 0.0 {
        (p.river_bend_m, p.river_bend_len_m) = (m.hydro.river_bend_m, m.hydro.river_bend_len_m);
    }
    let geos = match (&pick.geos, &kind) {
        (Some(g), _) => g.clone(),
        (None, Some(k)) if !k.geos.is_empty() => {
            let ids: Vec<Geo> = k.geos.iter().filter_map(|g| Geo::from_id(g)).collect();
            vec![ids[((rng.next_f64() * ids.len() as f64).floor() as usize).min(ids.len() - 1)]]
        }
        _ => vec![Geo::ALL[((rng.next_f64() * Geo::ALL.len() as f64).floor() as usize).min(Geo::ALL.len() - 1)]],
    };
    p.wide_river = geos.contains(&Geo::River);
    // the strongest geography sets the land (the first of the strongest, as the JS's stable sort)
    let mut strongest: Option<Geo> = None;
    for g in &geos {
        if strongest.is_none_or(|s| g.land_rank() > s.land_rank()) {
            strongest = Some(*g);
        }
    }
    if let Some(g) = strongest {
        g.land(&mut p, m);
    }
    // the type sets the water and the relief over the geography's: the river geography always has its river
    if let Some(k) = &kind {
        p.river_chance = if geos.contains(&Geo::River) { 1.0 } else { k.river_chance };
        p.wide_river = k.wide_river;
        p.river_drop *= k.river_drop_k;
        p.lakes = p.lakes && k.lakes;
        p.mountain_amount *= k.mountain_k;
        if k.relief_max_m > 0.0 {
            p.land_relief = p.land_relief.min(k.relief_max_m);
        }
    }
    (p, MapSpec { biome: b, layout: l, geos, shape: pick.shape, geo: GeoShape::default(), forest, kind })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The `[map]` the shipped data give (data/base/rules/world.toml, data/base/lands.toml).
    pub(crate) fn map_cfg() -> MapCfg {
        let b = |id: &str, mesa, lakes, forest, mountains, fuel| BiomeDef {
            id: id.into(),
            mesa,
            lakes,
            forest,
            mountains,
            fuel,
            sky: 0xdcc6a0,
            hemi_sky: 0xffeedd,
            hemi_ground: 0x5e5238,
            hemi_k: 1.35,
            sun_color: 0xfff0d8,
            sun_k: 2.5,
            water_color: 0x4a6a5a,
            water_alpha: 0.84,
            tint_grass: 0xd8b47a,
            tint_grass_k: 0.78,
            tint_mud: 0x8a6a4a,
            tint_mud_k: 0.45,
            tint_rock: 0xb27a58,
            tint_rock_k: 0.3,
            tint_road: 0xb8a080,
            tint_road_k: 0.12,
            tint_dirt: 0xcfa26a,
            tint_dirt_k: 0.55,
            trees: [0.04, 0.42],
            conifer: vec![0x4a5232],
            leaf: vec![0x7d7440],
            dead: vec![0x7a6a58],
            tuft: vec![0xc8b070],
            tufts: 0.45,
            mud_k: 0.3,
            snow: false,
            adobe_hut: id == "desert",
        };
        let l = |id: &str, forest_k, ruins_k, rocks_k| {
            let (farms, villages, huts) = match id {
                "rural" => (6.0, 0.0, 0.0),
                "villages" => (2.0, 3.0, 0.0),
                "wild" => (0.0, 0.0, 4.0),
                _ => (0.0, 0.0, 0.0),
            };
            LayoutDef { id: id.into(), forest_k, ruins_k, rocks_k, road_class: 1, farms, villages, huts }
        };
        MapCfg {
            wall_height_m: 14.0,
            valley_width: 0.24,
            basin_radius: 0.44,
            wall_warp_m: 14.0,
            wall_warp_scale_m: 70.0,
            wall_radius_vary: 0.25,
            wall_rim_min_m: 6.0,
            wall_rim_max_m: 22.0,
            wall_height_vary_m: 6.0,
            ridge_height_m: 9.0,
            ridge_flank_vary_m: 3.0,
            ridge_bend_m: 20.0,
            plateau_height_m: 6.0,
            hills_k: 1.3,
            pond_max: 3,
            pond_max_cells: 500,
            pond_depth_m: 1.6,
            land_pond_depth_m: 3.0,
            drain_fill_max_m: 2.0,
            drain_breach_m: 1.5,
            drain_notch_side: 0.15,
            drain_eps_m: 0.002,
            place_cut_m: 1.0,
            place_base_m: 1.5,
            place_end_r_m: 32.0,
            place_flat_k: 1.0,
            city_flat_pad_m: 12.0,
            city_flat_wobble_m: 6.0,
            city_flat_blend_m: 30.0,
            river_chance: 0.65,
            hydro: crate::world::hydro::HydroCfg {
                stream_area_m2: 1800.0,
                streams_max: 4,
                stream_min_m: 30.0,
                stream_w_min_m: 1.2,
                stream_w_max_m: 2.6,
                stream_depth_min_m: 0.5,
                stream_depth_max_m: 1.7,
                stream_depth_vary: 0.55,
                stream_bank_m: 0.7,
                stream_bank_slope: 0.15,
                stream_site_clear_m: 30.0,
                stream_ford_len_m: 4.0,
                stream_ford_max_m: 1.5,
                stream_smooth: 4.0,
                stream_meander_m: 2.0,
                stream_meander_len_m: 22.0,
                river_bend_m: 14.0,
                river_bend_len_m: 220.0,
                bank_run_m: 8.0,
                bank_side: 0.6,
                bank_side_vary: 0.45,
                river_half_m: 4.2,
                river_wide_m: 3.2,
                river_depth_m: 2.6,
                river_shore_m: 3.0,
                river_floodplain_m: 6.0,
                river_floodplain_h_m: 0.4,
                river_freeboard_m: 0.8,
                river_ford_depth_m: 0.7,
                canal_half_m: 3.0,
                canal_depth_m: 1.4,
                canal_bank_h_m: 0.8,
                canal_wall_m: 0.5,
                canal_berm_m: 3.0,
                canal_branches: 2,
                canal_clear_m: 35.0,
            },
            biome: vec![
                b("desert", true, false, 0.12, 1.0, 0.7),
                b("forest", false, true, 1.0, 0.8, 1.0),
                b("ice", false, true, 0.45, 1.3, 0.15),
                b("ash", true, false, 0.35, 1.0, 0.45),
            ],
            layout: vec![l("wild", 1.0, 1.0, 1.0), l("rural", 0.7, 0.3, 1.0), l("villages", 0.8, 0.3, 1.0), l("city", 0.2, 0.0, 0.4)],
            maptype: maptypes(),
        }
    }

    /// The map types the shipped data give (data/base/lands.toml).
    pub(crate) fn maptypes() -> Vec<MapTypeDef> {
        let all: toml::Table = toml::from_str(include_str!("../../data/base/lands.toml")).unwrap();
        let mut out = Vec::new();
        for (id, v) in all["maptype"].as_table().unwrap() {
            let mut t = v.as_table().unwrap().clone();
            t.remove("status");
            t.remove("source");
            t.insert("id".into(), toml::Value::String(id.clone()));
            out.push(toml::Value::Table(t).try_into().unwrap());
        }
        out
    }

    fn base() -> ReliefCfg {
        let all: toml::Table = toml::from_str(include_str!("../../config/game.toml")).unwrap();
        all["relief"].clone().try_into().unwrap()
    }

    #[test]
    fn the_hills_pair_only_with_the_river() {
        assert!(Geo::Hills.pairs(Geo::River) && Geo::River.pairs(Geo::Hills));
        assert!(!Geo::Hills.pairs(Geo::Ridges) && !Geo::Plateau.pairs(Geo::Hills));
        assert!(Geo::Ridges.pairs(Geo::Plateau) && Geo::River.pairs(Geo::Ridges));
    }

    #[test]
    fn a_ridge_stands_off_its_passes_and_falls_in_them() {
        let r = Ridge { u: 100.0, passes: vec![0.0], s: 3, h: 9.0 };
        let gs = GeoShape { ridges: vec![r], plateau: None, flank_vary: 0.0, bend: 0.0 };
        // u = (cx + cz) / sqrt 2, v = (cx - cz) / sqrt 2: walk across the ridge far from the pass ...
        let at = |u: f64, v: f64| gs.raise((u + v) * FRAC_1_SQRT_2, (u - v) * FRAC_1_SQRT_2);
        let best_far = (-40..=40).map(|du| at(100.0 + f64::from(du) * 0.5, 60.0)).fold(0.0, f64::max);
        assert!(best_far > 8.0, "the ridge stands {best_far} m");
        // ... and in the pass it is gone
        let best_pass = (-40..=40).map(|du| at(100.0 + f64::from(du) * 0.5, 0.0)).fold(0.0, f64::max);
        assert!(best_pass < 0.01, "the pass is open: {best_pass} m");
        assert!(gs.block(100.0 * FRAC_1_SQRT_2, 100.0 * FRAC_1_SQRT_2));
        assert!(!gs.block(0.0, 0.0));
    }

    #[test]
    fn a_valley_is_open_down_its_middle_and_walled_at_its_sides() {
        let n = 224;
        let c = n as f64 / 2.0;
        // along the way (the diagonal) there is no wall
        for k in 0..20 {
            let t = f64::from(k) * 10.0;
            assert_eq!(Shape::Valley.wall(t, t, n, 7, &map_cfg().walls()), 0.0);
        }
        // across it, far off the way, all wall
        assert_eq!(Shape::Valley.wall(c + 100.0, c - 100.0, n, 7, &map_cfg().walls()), 1.0);
    }

    #[test]
    fn the_preset_follows_the_biome_and_the_strongest_geography() {
        let m = map_cfg();
        let base = base();
        let mut rng = LandRng::new(1);
        let pick = MapPick { biome: Some("forest".into()), layout: Some("city".into()), geos: Some(vec![Geo::River, Geo::Hills]), shape: Shape::Open, size_m: Some(210), camps: None, sector: None, kind: None };
        let (p, spec) = preset(&base, &pick, &m, &mut rng);
        assert_eq!(spec.geos, vec![Geo::River, Geo::Hills]);
        assert_eq!(p.map_size_m, 208, "rounded to 16");
        // the city's only type is the ruined city: no lakes, a narrow river (the river geography always has it)
        let k = spec.kind.clone().expect("a type fits");
        assert_eq!(k.id, "ruined_city");
        assert!(!p.mesa && !p.lakes && !p.wide_river && p.river_chance == 1.0);
        // the hills win: mountains max(1, 0.8) x 1.3, relief + 4; then the type's: mountains x its k, relief capped
        assert!((p.mountain_amount - 1.3 * k.mountain_k).abs() < 1e-9);
        assert!((p.land_relief - (base.land_relief + 4.0).min(k.relief_max_m)).abs() < 1e-9);
        assert!((spec.forest - 0.2).abs() < 1e-9, "forest 1 x city 0.2");
        // the test map keeps its preset and draws nothing
        let mut r2 = LandRng::new(1);
        let (q, s2) = preset(&base, &MapPick::test(), &m, &mut r2);
        assert_eq!((q, s2), (base, MapSpec::test()));
        assert_eq!(r2.next_f64(), LandRng::new(1).next_f64());
    }

    #[test]
    fn the_type_comes_first_and_fits_what_the_pick_has_set() {
        // Arrange
        let m = map_cfg();
        let base = base();
        // Act, assert: a river geography in an open map is a river's type; hills in a valley are never a plain, and a
        // type with no river gives none
        for seed in 0..40 {
            let pick = MapPick { biome: Some("forest".into()), layout: Some("rural".into()), geos: Some(vec![Geo::River]), ..MapPick::default() };
            let k = pick_type(&pick, &m, &mut LandRng::new(seed)).expect("a type fits");
            assert!(["valley_river", "plain_river"].contains(&k.id.as_str()), "{}", k.id);
            let hills = MapPick { biome: Some("forest".into()), layout: Some("villages".into()), geos: Some(vec![Geo::Hills]), shape: Shape::Valley, ..MapPick::default() };
            let (p, spec) = preset(&base, &hills, &m, &mut LandRng::new(seed));
            let k = spec.kind.expect("a type fits");
            assert!(["valley_river", "hills", "dry"].contains(&k.id.as_str()), "seed {seed}: {}", k.id);
            assert!(k.river_chance > 0.0 || p.river_chance == 0.0, "seed {seed}");
        }
        // a pick naming no geography draws one of its type's, and its layout is the type's first
        let pick = MapPick { biome: Some("ice".into()), kind: Some("plain_canals".into()), ..MapPick::default() };
        let (p, spec) = preset(&base, &pick, &m, &mut LandRng::new(3));
        let k = spec.kind.clone().unwrap();
        assert!(spec.geos.iter().all(|g| k.geos.iter().any(|t| t == g.id())));
        assert_eq!(spec.layout.map(|l| l.id), Some(k.layouts[0].clone()));
        assert!(!p.lakes && p.river_chance == 0.0);
    }

    #[test]
    fn the_sectors_faction_draws_its_own_kind_of_land_more_often() {
        // Arrange: a plateau in the open fits several types; the colonists hold the plain with its canals
        let m = map_cfg();
        let plateau = |f: Option<&str>| MapPick {
            biome: Some("forest".into()),
            geos: Some(vec![Geo::Plateau]),
            sector: Some(SectorSites { faction: f.map(str::to_owned), ..SectorSites::default() }),
            ..MapPick::default()
        };
        // Act
        let count = |f: Option<&str>| (0..400).filter(|s| pick_type(&plateau(f), &m, &mut LandRng::new(*s)).is_some_and(|k| k.id == "plain_canals")).count();
        // Assert
        assert!(count(Some("coloni")) > count(None) + 40, "{} with the colonists, {} with none", count(Some("coloni")), count(None));
    }

    #[test]
    fn a_pick_names_what_is_wrong() {
        let m = map_cfg();
        let bad = MapPick { biome: Some("moon".into()), ..MapPick::default() };
        assert!(bad.check(&m).unwrap_err().contains("moon"));
        let pair = MapPick { biome: Some("ice".into()), geos: Some(vec![Geo::Hills, Geo::Plateau]), ..MapPick::default() };
        assert!(pair.check(&m).is_err());
        assert!(MapPick { biome: Some("ice".into()), ..MapPick::default() }.check(&m).is_ok());
        let kind = MapPick { biome: Some("ice".into()), kind: Some("sea".into()), ..MapPick::default() };
        assert!(kind.check(&m).unwrap_err().contains("sea"));
        let unfit = MapPick { biome: Some("ice".into()), kind: Some("plain_canals".into()), shape: Shape::Valley, ..MapPick::default() };
        assert!(unfit.check(&m).is_err(), "the canals' plain is open land");
    }
}
