// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-25
// Every tuning value lives here, each with value, min, max and step. The game reads them live
// through tune.<name> (index.html); the tweak panel, an add-on, writes them back here.
// One file on purpose (the tweak panel, the brief's pins and the grow step read it whole), laid out in
// one section a system: each section names the files that read its keys. A content pack adds its own
// values with registerTune() (js/core.js); a key written here wins over a pack's.
window.CONFIG = {
  // ---- Core: seed and sound (index.html, js/systems/sound.js) ----
  seed: 0, // every gameplay random call reads rng(), seeded from this (or ?seed= in the address); 0 = a new seed each campaign (checks use 1)
  volume: { value: 0.5, min: 0, max: 1, step: 0.05 },
  max_steps_frame: { value: 4, min: 1, max: 15, step: 1 },      // iteration 146: most simulation steps (1/60 s) a frame catches up; past it a heavy moment slows the game instead of making it crawl

  // ---- World: map generation (js/world.js, js/biomes.js, js/terrain.js, js/content/base/lands.js) ----
  map_simple: { value: 0, min: 0, max: 1, step: 1 },            // 1: the simple test map (128, gentle ground, one river, 3 camps); 0: the full map below
  map_size: { value: 192, min: 96, max: 256, step: 16 },        // voxels per side
  water_level: { value: 4, min: 2, max: 8, step: 1 },           // water surface height, voxels
  mountain_amount: { value: 1, min: 0, max: 2, step: 0.1 },     // how tall the ridges grow
  land_relief: { value: 11, min: 0, max: 20, step: 0.5 },        // iteration 148: the rolling of the low ground (m; was fixed at 11)
  road_camp_gap: { value: 18, min: 6, max: 40, step: 1 },        // iteration 148: the road passes this far off a camp's pad, under its eyes, never through it
  // iteration 149: the tactical map (js/systems/tacmap.js)
  tac_high_q: { value: 0.75, min: 0.5, max: 0.95, step: 0.05 },   // the dry land above this share of heights, standing over its round, is high ground
  tac_overlook_prom: { value: 2.5, min: 1, max: 8, step: 0.5 },   // how far an overlook stands over the land 24 m round it (m)
  tac_overlooks: { value: 5, min: 0, max: 10, step: 1 },          // overlooks a map has at most
  tac_overlook_gap: { value: 40, min: 15, max: 80, step: 5 },     // metres between two overlooks at least
  tac_choke_w: { value: 12, min: 4, max: 30, step: 1 },           // a road point where the way across is narrower than this (m) is a chokepoint
  tac_cache_road: { value: 26, min: 6, max: 40, step: 2 },        // a hidden cache lies at least this far from any road
  tac_caches: { value: 2, min: 0, max: 5, step: 1 },              // hidden caches a map has
  // iterations 148, 150, 152: signs before contact, overlooks, caches, the quiet tank, mines (js/systems/intel.js)
  camp_smoke_t: { value: 0.8, min: 0.2, max: 5, step: 0.1 },      // seconds between two puffs of a camp's smoke column (seen over the trees)
  intel_hear: { value: 75, min: 20, max: 150, step: 5 },          // a camp is heard this far from the tank or our men (a patrol 0.75 of it, an ambush 0.45 and by a scout only)
  intel_scout_k: { value: 1.35, min: 1, max: 2, step: 0.05 },     // a scout hears this much farther
  overlook_r: { value: 4, min: 2, max: 10, step: 0.5 },           // metres from an overlook's top that count as standing on it
  overlook_time: { value: 1.5, min: 0, max: 6, step: 0.5 },       // seconds up there before the land round is surveyed
  overlook_reveal: { value: 85, min: 30, max: 160, step: 5 },     // metres an overlook's survey explores (camps marked to 1.3 times it)
  overlook_hint: { value: 110, min: 30, max: 200, step: 10 },     // an overlook shows on the minimap within this of the tank, or once explored
  cache_scrap: { value: 45, min: 0, max: 200, step: 5 },          // scrap in a hidden cache (with ammo and a chance of loot)
  cache_hint: { value: 70, min: 0, max: 200, step: 5 },           // a cache shows as "?" on the minimap within this of the tank
  quiet_k: { value: 0.65, min: 0.3, max: 1, step: 0.05 },         // at infantry pace the tank is noticed at this share of the raiders' sight
  scout_hide_k: { value: 0.6, min: 0.3, max: 1, step: 0.05 },     // a scout standing still is noticed at this share of it
  mine_spot_scout: { value: 12, min: 3, max: 30, step: 1 },       // a scout sees a mine this far (with a line to it)
  mine_spot_eng: { value: 10, min: 3, max: 30, step: 1 },         // an engineer the same
  mine_eng_go: { value: 25, min: 0, max: 60, step: 1 },           // an engineer this near a seen mine, with no fight about, goes to make it safe
  mine_disarm: { value: 3, min: 0.5, max: 10, step: 0.5 },        // seconds to make a mine safe
  mine_dmg: { value: 140, min: 0, max: 400, step: 10 },           // an anti-tank mine on a hull
  ied_dmg: { value: 70, min: 0, max: 300, step: 5 },              // a roadside bomb
  terrain_look: { value: 0, min: 0, max: 1, step: 1 },          // 0 = voxel ground with sloped ramps (the test look), 1 = the smooth detailed ground (grass, mud, rock, asphalt)
  terrain_detail: { value: 3, min: 1, max: 4, step: 1 },        // ground mesh subdivisions per voxel: more = finer relief
  terrain_grain: { value: 0.16, min: 0, max: 0.6, step: 0.02 }, // small bumps in the ground, metres
  mud_patches: { value: 0.4, min: 0, max: 1, step: 0.05 },      // how much mud lies in hollows away from water
  forest_amount: { value: 0.45, min: 0, max: 1, step: 0.05 },    // share of the map under woods and forests
  forest_density: { value: 0.26, min: 0.05, max: 0.5, step: 0.01 }, // trees per cell inside a forest
  tree_scatter: { value: 0.003, min: 0, max: 0.05, step: 0.002 }, // lone trees per cell elsewhere
  // trees (iteration 91, js/trees.js): a standing trunk stops vehicles and is heavy cover; HE fells it, fire burns it
  tree_thin: { value: 0.27, min: 0, max: 1, step: 0.01 },          // share of the living trees young and thin enough for the MBT to push over (dead ones always are)
  tree_hide_dist: { value: 18, min: 0, max: 80, step: 1 },         // a soldier under a green crown is not seen from a vehicle farther than this (metres)
  tree_hits: { value: 3, min: 1, max: 10, step: 1 },               // AP or FRAG hits that bring a tree down (one HE does)
  tree_burn_s: { value: 16, min: 2, max: 60, step: 1 },            // seconds a crown burns before it stands charred
  tree_fire_r: { value: 3.2, min: 1, max: 8, step: 0.1 },          // metres a burning crown reaches the crowns round it
  tree_fire_spread: { value: 0.06, min: 0, max: 1, step: 0.01 },   // chance a half second each crown in reach catches (a thick wood burns through, a thin one dies out)
  tree_ignite: { value: 0.8, min: 0, max: 1, step: 0.05 },         // chance each crown in an incendiary's reach catches
  tree_catch: { value: 0.25, min: 0, max: 1, step: 0.05 },         // chance a half second a burning patch of ground lights the tree over it
  tree_smoke_r: { value: 4, min: 0, max: 12, step: 0.5 },          // a burning wood's smoke: a screen this wide nobody sees through (0: none)
  grass_tufts: { value: 1.4, min: 0, max: 3, step: 0.1 },       // dry grass tufts per grassy cell (looks only)
  stone_density: { value: 0.04, min: 0, max: 0.4, step: 0.01 }, // loose stones and boulders (looks only)
  terrain_smooth: { value: 3, min: 0, max: 5, step: 1 },        // blur passes over the hills: more = gentler ramps (cliffs stay)
  road_half_width: { value: 3, min: 1, max: 4, step: 1 },       // road is 2*this+1 voxels wide (map rule M4: 7 wide)
  road_shoulder: { value: 6, min: 2, max: 10, step: 1 },        // how far the 1-per-voxel ramp beside a road reaches
  camp_count: { value: 5, min: 2, max: 8, step: 1 },            // raider camps per run
  patrol_count: { value: 8, min: 0, max: 14, step: 1 },         // roaming raider patrols
  ruin_count: { value: 10, min: 0, max: 50, step: 1 },          // ruined buildings and walls
  struct_res: { value: 4, min: 2, max: 4, step: 2 },           // fine cells a metre in houses and blocks of flats (4 = 25 cm), read when a map is built (js/structs.js)
  struct_fill: { value: 0.375, min: 0.1, max: 0.9, step: 0.025 }, // share of a 1 m cell's fine cells that makes it solid for paths, cover and garrisons
  struct_ruin: { value: 0.55, min: 0, max: 1, step: 0.05 },     // how ruined the buildings stand at the start (0 whole, 1 stumps)
  struct_rubble: { value: 1, min: 0, max: 2, step: 0.1 },       // how high the rubble heaps under the ruins' holes
  struct_chip: { value: 0.2, min: 0.05, max: 0.6, step: 0.05 },  // metres a round chips off a wall where it strikes (heavy rounds 1.8 times)
  struct_settle: { value: 0.3, min: 0.1, max: 2, step: 0.1 },    // seconds between the chipped walls' updates (what falls, cover, paths, the drawn walls)
  industry_p: { value: 0.6, min: 0, max: 1, step: 0.05 },       // the chance a map holds an industrial zone (hangar, containers, steel water tower, walls, hedgehogs)
  pylon_gap: { value: 30, min: 0, max: 80, step: 5 },            // metres between the pylons of the power line across the map (0: none)
  trap_clusters: { value: 2, min: 0, max: 10, step: 1 },          // clusters of hedgehogs beside the roads a map
  city_tower: { value: 0.2, min: 0, max: 1, step: 0.05 },       // the chance a wide city lot holds a tower of 8 to 15 storeys (40% of them shot to a skeleton)
  statics_span: { value: 1, min: 0.3, max: 3, step: 0.1 },      // how far each material may reach out from what bears it (concrete 6 m, metal 4, wood 3, brick 1.5), times
  statics_load: { value: 1, min: 0.2, max: 5, step: 0.1 },       // the load a post or a wall carries before it is crushed, times
  statics_moment: { value: 1, min: 0.2, max: 5, step: 0.1 },     // the overhang (weight times metres) a post or a wall holds before it snaps, times
  statics_tip: { value: 0.3, min: 0, max: 2, step: 0.05 },      // metres the centre of what stands on a floor may lie outside what bears it before it tips over
  struct_dmg: { value: 8, min: 0.5, max: 40, step: 0.5 },         // a hit's strength on structures: this times its damage to struct_dmg_exp (cell integrity FMHP: concrete 60, brick 40, plaster 30, wood 30)
  struct_dmg_exp: { value: 0.7, min: 0.3, max: 1, step: 0.05 },   // how a bigger gun's damage counts on walls (1: in proportion)
  struct_he_r: { value: 1.2, min: 0.5, max: 3, step: 0.05 },      // a blast's reach on structures, times its radius (the damage falls off with the square of the distance)
  struct_ap_k: { value: 1.6, min: 0.2, max: 5, step: 0.1 },       // a piercing round's or a shaped charge's strength on each cell it crosses, times
  struct_ap_hole: { value: 0.6, min: 0.1, max: 2, step: 0.05 },   // the rim of a piercing round's hole, times its blast radius (a 105 makes a wider hole than a 25)
  struct_bullet: { value: 6, min: 0, max: 40, step: 0.5 },        // a bullet's damage on a wall cell, times its softness (heavy machine gun: 3 times)
  struct_weak: { value: 0.8, min: 0, max: 1, step: 0.05 },        // share of its load and moment a cell about to give way no longer bears
  model_veh_scale: { value: 1.0, min: 0.5, max: 1.2, step: 0.05 }, // V1 (models plan): vehicles are built in real metres and drawn at this scale; iteration 145: 1 unit = 1 m (was 0.8, a man stood 2.97 m against the vehicles)
  model_man_scale: { value: 1.1, min: 0.8, max: 1.6, step: 0.05 }, // iteration 145: the soldier's figure (1.64 tall) at this scale: 1.8 m, the same metres as the vehicles (was 1.45, 2.38 m)
  fig_scale: { value: 1.3, min: 1, max: 1.8, step: 0.05 },        // iteration 187: men on foot, dogs and bikes (rider and all) drawn this much larger than their metres, to read at the game's camera; only the drawing
  fig_scale_far: { value: 1.0, min: 1, max: 1.8, step: 0.05 },    // ... and this much more again with the camera pulled all the way back (cam_dist_max), in between with the zoom; 1 = the same size at every zoom
  fig_scale_far_steps: { value: 4, min: 2, max: 5, step: 1 },     // iteration 188: how many steps the selector under the minimap goes through, from 1 (off) to fig_scale_far's max in equal steps
  soldier_models: { value: 1, min: 0, max: 1, step: 1 },          // iteration 165: the soldiers built in Blender (js/soldiers.js) in play; 0 the code-built figures
  soldier_lod1: { value: 55, min: 10, max: 200, step: 5 },        // iteration 165: metres from the camera past which a soldier is drawn with his LOD1 (about 40% of the triangles)
  soldier_lod2: { value: 115, min: 20, max: 300, step: 5 },       // ... and with his LOD2 (about 14%), his animation stepped every other frame
  soldier_twist_rate: { value: 5, min: 1, max: 20, step: 0.5 },   // iteration 170: radians a second the torso turns (and tilts) toward its target: eased, no jumps
  soldier_tilt_sign: { value: 1, min: -1, max: 1, step: 2 },     // which way the chest's X axis tilts up (the rig's frame)
  soldier_tilt_lean: { value: 1, min: -1, max: 1, step: 0.1 },  // how much of the legs' clip's pelvis lean (its hips_pitch against the aim's) the chest takes back
  veh_rust: { value: 0.75, min: 0, max: 1, step: 0.05 },        // V6: rust patches and runs on the vehicles' paint
  veh_chip: { value: 0.6, min: 0, max: 1, step: 0.05 },         // V6: paint chipped to the bare steel
  veh_grime: { value: 0.55, min: 0, max: 1, step: 0.05 },       // V6: mud on the running gear and the lower hull, dust on top
  veh_dull: { value: 0.3, min: 0, max: 1, step: 0.05 },         // V6: how faded the vehicles' paint is
  veh_turret_toss: { value: 0.75, min: 0, max: 1, step: 0.05 }, // design/asset-pipeline.md: how often a vehicle blowing up throws its turret
  struct_wear: { value: 0.7, min: 0, max: 1, step: 0.05 },     // A4 (iteration 82): how worn everything built looks: stains, dust on top, wood gone grey
  struct_rust: { value: 0.75, min: 0, max: 1, step: 0.05 },     // A7: how much of the metal is rust, and its orange runs
  struct_streak: { value: 0.35, min: 0, max: 0.8, step: 0.05 },  // A4: dark streaks running down the walls
  struct_grime: { value: 0.3, min: 0, max: 0.8, step: 0.05 },   // A4: damp and dirt at the foot of the walls (the first 1.8 m)
  struct_cellvar: { value: 0.22, min: 0, max: 0.6, step: 0.02 }, // A4: how much each 25 cm cell differs from the next
  struct_peel: { value: 0.8, min: 0, max: 1, step: 0.05 },      // A4: plaster flaking off to the brick under it
  struct_dull: { value: 0.35, min: 0, max: 1, step: 0.05 },     // A4: how faded and grey the colours are
  struct_soot: { value: 0.55, min: 0, max: 0.9, step: 0.05 },   // A4: how black a wall over scorched ground goes
  win_frame: { value: 0.35, min: 0, max: 1, step: 0.05 },      // A5 (iteration 83): the share of windows that keep the wreck of their wooden frame
  roof_holes: { value: 0.32, min: 0, max: 0.8, step: 0.02 },    // A3: how much of a pitched roof has lost its tiles or sheets (more on a ruined house)
  rebar: { value: 0.16, min: 0, max: 0.6, step: 0.02 },        // A5 (iteration 84): the chance a broken concrete edge shows its bars (half that on a broken wall top)
  lived_ruin: { value: 0.3, min: 0, max: 1, step: 0.05 },      // A6 (iteration 85): the most a house people live in is ruined (its roof still on)
  lived_board: { value: 0.7, min: 0, max: 1, step: 0.05 },     // A6: the share of a lived-in house's windows boarded up (sandbagged by raiders)
  village_lived: { value: 0.5, min: 0, max: 1, step: 0.05 },   // A6: the chance a village still has people (its houses patched up)
  struct_crack_dark: { value: 0.5, min: 0, max: 0.8, step: 0.05 }, // how much darker the most cracked cells are drawn
  collapse_impact: { value: 0.5, min: 0, max: 2, step: 0.05 },   // how hard a falling piece strikes a roof or a wall it lands on: crater radius a cube root of m3, times its speed
  collapse_tip: { value: 3, min: 0, max: 8, step: 0.5 },         // metres a second (and a turn) a piece that tips over goes that way as it falls
  statics_iter: { value: 3, min: 1, max: 10, step: 1 },          // rounds of a collapse worked out a settle (the rest at the next one)
  struct_mesh_ms: { value: 6, min: 1, max: 30, step: 1 },       // milliseconds a frame may spend redrawing changed structures (at least one a frame)
  collapse_dmg: { value: 80, min: 0, max: 300, step: 5 },        // damage a falling piece does a cubic metre to whoever is under it (soldiers have inf_hp 30)
  collapse_cap: { value: 3, min: 0.5, max: 10, step: 0.5 },      // cubic metres of a piece that count for its damage at most
  collapse_veh: { value: 0.35, min: 0, max: 1, step: 0.05 },     // a light vehicle takes this share (then its roof armour, armor_top)
  collapse_heavy: { value: 0.1, min: 0, max: 1, step: 0.05 },    // a tank takes this share (then its roof armour)
  collapse_min: { value: 0.06, min: 0.01, max: 0.5, step: 0.01 }, // cubic metres below which a loose bit crumbles to dust instead of falling
  collapse_delay: { value: 0.7, min: 0, max: 3, step: 0.05 },     // seconds a failing structure creaks (dust, a groan) before it gives way, give or take half
  collapse_hinge: { value: 1.6, min: 0.3, max: 5, step: 0.1 },    // how fast a tall piece going over turns on its edge
  collapse_chunk: { value: 2.6, min: 0.3, max: 5, step: 0.1 },    // metres the blocks a piece breaks into when it lands at 7 m/s (harder: smaller; wood and metal: twice)
  collapse_frac: { value: 0.15, min: 0, max: 1, step: 0.05 },      // share of the cells along the cracks between blocks that break off as rubble
  collapse_block: { value: 0.08, min: 0.01, max: 1, step: 0.01 }, // cubic metres below which a block goes to rubble
  collapse_spread: { value: 0.8, min: 0, max: 3, step: 0.1 },     // metres the blocks scatter from where the piece lands, at 10 m/s
  collapse_g: { value: 12, min: 4, max: 30, step: 1 },           // how fast the pieces fall, m/s2
  rock_count: { value: 12, min: 0, max: 60, step: 1 },          // rounded rock outcrops (map rule M3: no pillars or arches)
  map_max_grade: { value: 1.1, min: 0.3, max: 3, step: 0.1 },
  map_cliff: { value: 3, min: 2, max: 6, step: 1 },              // a ground step at least this high is a cliff wall: never a slope, never driven (M1)
  rock_min_width: { value: 7, min: 0, max: 15, step: 2 },      // iteration 141: ground standing a cliff above the land round it must be at least this many metres wide; narrower pillars and slabs come down (0 = off)
  ramp_run: { value: 2, min: 1, max: 4, step: 1 },               // cells a ramp takes to climb 1 voxel: 2 = 1 m every 2 m, about 27 degrees (M1)
  biome_force: { value: 0, min: 0, max: 4, step: 1 },          // 0 = the campaign's biome; 1 desert, 2 forest, 3 ice, 4 burnt lands (testing)
  layout_force: { value: 0, min: 0, max: 4, step: 1 },         // 0 = the campaign's layout; 1 open lands, 2 farmland, 3 villages, 4 ruined city (testing)
  site_markers: { value: 1, min: 0, max: 1, step: 1 },         // 1 = floating labels over the garage, the camps and the exit once explored
  shape_force: { value: 0, min: 0, max: 3, step: 1 },          // 0 = the campaign's map shape; 1 open, 2 valley, 3 basin (testing)
  valley_width: { value: 0.24, min: 0.12, max: 0.45, step: 0.01 }, // a valley map's half width (share of the map side)
  wall_height: { value: 14, min: 14, max: 28, step: 1 },         // the rock walls round a valley or a basin
  // the natural land (iteration 80, js/land.js) and the water (js/water.js)
  land_warp: { value: 18, min: 0, max: 40, step: 1 },              // how far the rolling ground is pushed about (m): no straight lines, no grid
  land_erosion: { value: 1, min: 0, max: 3, step: 0.1 },           // rain wearing the land: gullies down the slopes, the valleys filled in
  land_erode_max: { value: 2.5, min: 0, max: 6, step: 0.1 },       // the most the rain cuts any place down (m)
  river_drop: { value: 2.5, min: 0, max: 5, step: 0.1 },           // how much a river's surface falls from where it enters the map to where it leaves (m)
  camp_high_k: { value: 1, min: 0, max: 3, step: 0.1 },             // how much raiders want the high ground for a camp (js/settle.js)
  pond_max: { value: 3, min: 0, max: 12, step: 1 },                // ponds a map keeps in its widest hollows (the lakes besides)
  pond_max_cells: { value: 500, min: 50, max: 3000, step: 50 },    // a hollow wider than this (m2) stays dry: a pond is no inland sea
  pond_depth: { value: 1.6, min: 0.5, max: 4, step: 0.1 },         // the deepest a pond gets (m)
  land_pond_depth: { value: 3, min: 1, max: 6, step: 0.5 },        // the deepest a hollow fills with water (m); a hollow shallower than 1 m fills with earth
  water_deep: { value: 1.3, min: 0.6, max: 2, step: 0.05 },         // water this deep (m) is no way through, and drowns
  water_damp: { value: 0.985, min: 0.9, max: 1, step: 0.001 },      // how long a flow keeps going (each step of the water): lower settles a flood sooner
  water_pin: { value: 3, min: 0.5, max: 10, step: 0.5 },            // how fast a river comes back to its level (a second): it is fed from upstream
  water_hz: { value: 20, min: 5, max: 40, step: 1 },                // steps of the water a second
  water_current: { value: 0.6, min: 0, max: 2, step: 0.05 },        // a river's drawn current before the water has run (m/s)
  ground_warp: { value: 0.45, min: 0, max: 1, step: 0.05 },         // how far a cliff's edge wanders on the 25 cm grid (m)
  ground_rough: { value: 0.5, min: 0, max: 1.5, step: 0.05 },       // the little relief of open ground on the 25 cm grid (m; rock twice)
  river_chance: { value: 0.65, min: 0, max: 1, step: 0.05 },     // chance a sector without the river geography still has a river
  river_fords: { value: 1, min: 0, max: 3, step: 1 },            // fords on a river that is not the wide one (the wide river always has 2)
  bridges_on: { value: 0, min: 0, max: 1, step: 1 },              // iteration 137: 0 = a road crosses water by a ford (the bridges' look is on hold), 1 = by a bridge (js/bridges.js)
  ford_depth: { value: 0.6, min: 0.2, max: 1.2, step: 0.05 },      // metres of water over a ford's bed (under water_deep: a tank and a man wade it)
  bridge_rubble: { value: 1, min: 1, max: 1, step: 1 },          // a blown bridge deck lies this many metres under the water: a ford of wreckage, never a gap
  bridge_high: { value: 8, min: 0, max: 20, step: 1 },          // a bridge's deck stands at the higher bank, at most this many metres over its least height
  bridge_clear: { value: 1.3, min: 0.1, max: 3, step: 0.1 },     // metres a bridge's deck stands over the water at least (js/bridges.js)
  bridge_min_cells: { value: 12, min: 1, max: 40, step: 1 },     // a crossing over fewer road cells than this is a causeway of earth, not a bridge
  bridge_conc: { value: 0.3, min: 0, max: 1, step: 0.05 },        // chance a bridge out of the city is concrete rather than wood (js/bridges.js)
  bridge_wear: { value: 0.7, min: 0, max: 1, step: 0.05 },        // A8 (iteration 87): how much of a bridge is missing, broken or patched (planks, railings, parapets, plates)
  bridge_rebuilt: { value: 0.35, min: 0, max: 1, step: 0.05 },     // A8: chance a bridge of two spans or more has one rebuilt (logs on wood, steel girders on concrete)
  bridge_wood_len: { value: 12, min: 4, max: 40, step: 1 },       // B8 (iteration 137): a bridge longer than this (m) is not wooden; the bays and piers are the kit's (assets/voxspecs)
  bridge_steel_len: { value: 40, min: 12, max: 120, step: 1 },     // a bridge longer than this is a steel truss
  bridge_steel: { value: 0.3, min: 0, max: 1, step: 0.05 },        // chance a bridge longer than bridge_wood_len is a steel truss anyway
  terrace_on: { value: 1, min: 0, max: 1, step: 1 },             // iteration 136: the land settles on levels (1) or keeps its free relief (0)
  terrace_step: { value: 4, min: 1, max: 6, step: 0.5 },          // metres between two levels (iteration 148: 4, was 3: fewer, clearer tiers)
  terrace_levels: { value: 2, min: 1, max: 6, step: 1 },          // levels over the low ground at most (iteration 148: 2, was 3; approved 2-3 levels, at most 15 m) (a valley's or basin's rock wall one more)
  terrace_low_k: { value: 0.2, min: 0, max: 1, step: 0.05 },     // iteration 148: how much of its rolling the low ground keeps (1 = all, as before)
  terrace_share: { value: 0.4, min: 0.1, max: 0.8, step: 0.05 },  // the share of the dry land on the first level or above (half of it on the second, and so on)
  tower_max: { value: 2, min: 0, max: 8, step: 1 },               // iteration 136: towers on a city map at most (landmarks)
  tower_floors_min: { value: 6, min: 3, max: 15, step: 1 },       // a tower's storeys, least
  tower_floors_max: { value: 8, min: 3, max: 15, step: 1 },       // and most
  // ---- Iteration 138, the director's building rules (B1-B7, B9: design/vehicle-modules-v2.md) ----
  building_tint: { value: 1, min: 0, max: 1, step: 1 },          // B6: each building's wall material in its own shade (1) or all alike (0)
  infill_loss: { value: 0.35, min: 0, max: 1, step: 0.05 },      // B4: how much of a ruined frame's infill is gone, in patches (times its ruin)
  core_floors: { value: 3, min: 2, max: 15, step: 1 },           // B4: a frame block of this many storeys or more has a concrete stair core
  sag_chance: { value: 0.8, min: 0, max: 1.5, step: 0.05 },      // B4: the chance (times its ruin) a frame block lost a pillar and its slabs sag
  shell_bias: { value: 0.7, min: 0, max: 1, step: 0.05 },        // B5: the share of a building's breaches and shell holes on the side that faced the guns
  shell_stray: { value: 0.25, min: 0, max: 1, step: 0.05 },      // B5: the share of buildings hit from any side (the street fighting)
  street_w: { value: 5, min: 3, max: 9, step: 1 },               // B1: a city street's carriageway, metres between the sidewalks (a metre each)
  city_rows: { value: 0.45, min: 0, max: 1, step: 0.05 },        // B1: the share of city lots built as terraces of row houses (then flats 30%, frame blocks 17%, the rest empty)
  shop_share: { value: 0.4, min: 0, max: 1, step: 0.05 },        // B2: the share of row houses (and masonry flats) with a shop on the ground floor
  asph_broken: { value: 0.2, min: 0, max: 0.6, step: 0.02 },     // B7: how much of a city street's asphalt is broken to the gravel (a noise threshold)
  pave_broken: { value: 0.06, min: 0, max: 0.5, step: 0.02 },    // B1: the share of a sidewalk's slabs gone
  lamp_share: { value: 0.6, min: 0, max: 1, step: 0.05 },        // B7: the share of a city's street lamps still standing
  dumpster_share: { value: 0.45, min: 0, max: 1, step: 0.05 },   // B7: the chance of each of a city lot's two dumpsters
  plot_margin: { value: 2, min: 0, max: 4, step: 1 },            // B1: metres of yard between a village house and its plot's wall or fence (0: no plots)
  bell_h: { value: 13, min: 8, max: 20, step: 0.5 },             // B2: a village bell tower's height to its cornice (the roof and cross over it)
  pole_h: { value: 7.5, min: 5, max: 11, step: 0.5 },            // B7: a wooden power pole's height
  pole_gap: { value: 18, min: 0, max: 40, step: 1 },             // B7: road cells between two power poles along the main road (0: none)
  pylon_h: { value: 22, min: 12, max: 34, step: 1 },             // B9: a power-line pylon's height (was 13 m)
  wtower_h: { value: 9, min: 5, max: 14, step: 0.5 },            // B9: a water tower's legs, to its deck (was 6.5 m)
  geo_force: { value: 0, min: 0, max: 4, step: 1 },            // 0 = the campaign's geography; 1 ridges, 2 wide river, 3 plateaus, 4 hills (testing)
  ridge_height: { value: 9, min: 4, max: 20, step: 1 },        // how tall the ridges stand over the land (passes cut through)
  plateau_height: { value: 6, min: 3, max: 16, step: 1 },      // the plateaus' cliff height
  hills_k: { value: 1.3, min: 1, max: 3, step: 0.1 },           // the hills geography: how much taller the mountains grow

  // ---- Camera and orders menu (js/view.js, js/systems/play.js, js/systems/ordermenu.js) ----
  menu_hold: { value: 0.3, min: 0.1, max: 1.5, step: 0.05 },        // iteration 115: seconds the right button is held still to open the menu; a quicker click gives the obvious order
  context_menu: { value: 1, min: 0, max: 1, step: 1 },          // 1: right-click opens the menu of orders; 0: right-click orders at once (move/attack/enter)
  // iteration 182: orders without stopping. F held is the radio: the mouse gives orders as in the pause, F+1-4 picks a
  // squad, WASD still drives, the turret holds its bearing and time runs at radio_slow. An order given with V held
  // waits for the go: a tap of V sends every waiting squad at once. Backspace halts the chosen squads (all, driving).
  radio_hold: { value: 1, min: 0, max: 1, step: 1 },            // 0: no radio key, orders only in the pause
  radio_slow: { value: 0.4, min: 0.1, max: 1, step: 0.05 },     // how fast time runs while F is held (1: not slowed)
  cam_pitch: { value: 52, min: 35, max: 75, step: 1 },          // degrees down from horizon, zoomed out (bird's eye)
  cam_pitch_near: { value: 20, min: 15, max: 60, step: 1 },     // degrees down from horizon, zoomed in (over the tank's shoulders, RTS-style)
  cam_ahead: { value: 4, min: 0, max: 30, step: 1 },            // metres the camera looks ahead of the tank, zoomed in (none zoomed out)
  vox_jitter: { value: 0.03, min: 0, max: 0.2, step: 0.01 },   // per-voxel brightness variation (the larger, the more the surface looks gridded)
  // the ground's reading (iteration 77): high ground lighter, low ground darker; the edge of a drop the tank cannot
  // drive lit, its foot and the rock faces darker, so plateaus, cliffs and steps read at a glance
  height_tint: { value: 0.5, min: 0, max: 1, step: 0.05 },     // brightness change over 16 m of height
  cliff_rim: { value: 1.3, min: 1, max: 1.6, step: 0.02 },     // the top of a cliff's edge
  cliff_foot: { value: 0.8, min: 0.4, max: 1, step: 0.02 },     // the ground at a cliff's foot
  side_dark: { value: 0.7, min: 0.3, max: 1, step: 0.02 },      // the rock faces of the steps and cliffs
  cam_fov: { value: 32, min: 20, max: 60, step: 1 },            // degrees
  cam_dist: { value: 84, min: 30, max: 140, step: 1 },          // starting zoom distance
  cam_dist_min: { value: 35, min: 20, max: 80, step: 1 },
  cam_dist_max: { value: 160, min: 80, max: 220, step: 1 },
  pause_pan: { value: 40, min: 10, max: 120, step: 5 },        // camera pan speed with WASD during the tactical pause (m/s at default zoom)

  // ---- Fog, sight and stealth (js/systems/fog.js, js/view.js, js/systems/unitstep.js) ----
  fog: { value: 1, min: 0, max: 1, step: 1 },                   // 1: fog of war, raiders shown only while seen by the tank or a friend in radio reach
  tank_sight: { value: 50, min: 10, max: 120, step: 1 },          // how far the command tank's crew spots enemies
  fog_shot_reveal: { value: 1.5, min: 0, max: 6, step: 0.5 },    // seconds a raider's shot gives its place away (near the radio ring)
  fog_unknown: { value: 1, min: 0, max: 1, step: 0.01 },         // how black the ground nobody has explored yet (1: solid, as in a classic RTS)
  fog_lid: { value: 4, min: 0, max: 30, step: 1 },               // how high the unexplored black sits over the highest tree trunk or roof near it (iteration 154: over a smoothed top, not the ground; 4 m clears the crowns)
  fog_dark: { value: 0.72, min: 0, max: 0.9, step: 0.02 },      // how thick the grey veil over ground seen before but watched by nobody now
  posture_memory: { value: 8, min: 1, max: 30, step: 1 },        // seconds a squad counts as 'shot at' (the Rispondi al fuoco rule of engagement)
  stealth_speed: { value: 0.7, min: 0.3, max: 1, step: 0.05 },   // a soldier's speed in the Furtiva gait
  run_speed: { value: 1.25, min: 1, max: 2.5, step: 0.05 },      // a soldier's speed in the Di corsa gait, the usual one (iteration 114: was 1.4 and held fire on the move; now it fires, worse: run_acc)
  run_acc: { value: 0.7, min: 0.2, max: 1, step: 0.05 },         // a running soldier's aim, x
  sight_range: { value: 34, min: 10, max: 80, step: 1 },        // how far any soldier spots enemies

  // ---- Command tank: hull (js/systems/vehicle.js, js/systems/tank.js) ----
  tank_speed: { value: 7, min: 2, max: 16, step: 0.5 },         // forward units/s
  march_speed: { value: 3.8, min: 2, max: 8, step: 0.1 },        // the tank's infantry pace (the default; Caps Lock: full speed, Shift held: the other one)
  tank_reverse: { value: 3.5, min: 1, max: 10, step: 0.5 },     // reverse units/s
  tank_accel: { value: 6, min: 1, max: 20, step: 0.5 },         // units/s^2
  tank_turn: { value: 60, min: 20, max: 140, step: 5 },         // hull degrees/s
  tank_ground_climb: { value: 2.3, min: 1, max: 4, step: 0.1 }, // max step on natural ground (a slope, not a wall) for the tank and vehicle paths (voxels)
  tank_unstick_time: { value: 0.8, min: 0.2, max: 3, step: 0.1 }, // seconds pushing without moving before the hull slides free
  tank_climb: { value: 1.25, min: 0.5, max: 3, step: 0.05 },    // max step one point of the hull can climb at once (voxels)
  tank_slope_span: { value: 5.5, min: 2, max: 10, step: 0.5 },  // max height difference across the hull footprint: steeper is impassable (iteration 81: 3.5 stopped the tank on the 1-a-cell ramps the paths take where roads meet)
  tank_step_max: { value: 1.5, min: 0.5, max: 3, step: 0.1 },   // max rise between two neighbouring points of the hull on the ground: a cliff edge is more
  tank_glance: { value: 70, min: 0, max: 180, step: 5 },        // deg/s the hull steers itself off a corner it is caught on
  tank_hp: { value: 300, min: 50, max: 1500, step: 10 },        // base integrity
  tank_armor: { value: 0.3, min: 0, max: 0.9, step: 0.05 },     // fraction of heavy damage blocked
  small_arms_vs_tank: { value: 0.12, min: 0, max: 1, step: 0.01 }, // share of rifle/MG damage that gets through
  raider_flee: { value: 10, min: 0, max: 30, step: 1 },           // raiders on foot dive aside from a hull driving at them within this
  rpg_flank_angle: { value: 70, min: 0, max: 180, step: 5 },       // a rocket man fires once this far off a vehicle's nose (degrees): its flank or rear
  crush_speed: { value: 2, min: 0, max: 10, step: 0.5 },        // speed above which the tank crushes infantry

  // ---- Command tank: turret and fire solution, the hook (js/systems/vehicle.js, js/systems/tank.js) ----
  turret_speed: { value: 50, min: 10, max: 200, step: 5 },      // turret degrees/s
  cannon_damage: { value: 110, min: 20, max: 400, step: 5 },    // direct hit damage
  cannon_blast: { value: 2.1, min: 0.5, max: 5, step: 0.1 },    // explosion radius, voxels
  cannon_reload: { value: 2.6, min: 0.3, max: 8, step: 0.1 },   // seconds
  shell_speed: { value: 70, min: 20, max: 150, step: 5 },       // units/s
  shell_gravity: { value: 14, min: 0, max: 40, step: 1 },       // units/s^2 (arc of the shell)
  spread_min: { value: 0.012, min: 0, max: 0.1, step: 0.002 },  // radians, standing still and settled
  spread_move: { value: 0.09, min: 0, max: 0.3, step: 0.005 },  // radians added at full speed
  spread_turn: { value: 0.05, min: 0, max: 0.3, step: 0.005 },  // radians added while hull or turret turns
  spread_fire: { value: 0.04, min: 0, max: 0.3, step: 0.005 },  // radians added by each shot
  spread_long: { value: 1.6, min: 1, max: 3, step: 0.1 },       // the cannon's scatter is an ellipse this many times longer (along the shot) than wide, same area as the circle
  aim_time: { value: 1.1, min: 0.1, max: 4, step: 0.05 },       // seconds for the circle to close by ~63%
  aligned_deg: { value: 2, min: 0.2, max: 10, step: 0.2 },      // turret counts as "on target" under this
  gun_elev_speed: { value: 30, min: 5, max: 120, step: 5 },     // deg/s the main gun rises or dips toward the shot's angle
  gun_elev_max: { value: 35, min: 5, max: 70, step: 1 },        // deg the gun can rise over the hull
  gun_depress: { value: 8, min: 0, max: 20, step: 1 },          // deg the gun can dip under the hull

  // ---- Command vehicle hulls: multipliers on the battle tank's tank_* values (js/systems/vehicle.js) ----
  hull_mbt_seats: { value: 0, min: 0, max: 12, step: 1 },      // infantry it carries before parts
  hull_light_hp: { value: 0.7, min: 0.2, max: 2, step: 0.05 },
  hull_light_speed: { value: 1.3, min: 0.5, max: 2.5, step: 0.05 },
  hull_light_turn: { value: 1.25, min: 0.5, max: 2.5, step: 0.05 },
  hull_light_armor: { value: 1.35, min: 0.5, max: 3, step: 0.05 }, // damage taken, x
  hull_light_seats: { value: 2, min: 0, max: 12, step: 1 },
  hull_apc_hp: { value: 0.85, min: 0.2, max: 2, step: 0.05 },
  hull_apc_speed: { value: 1.2, min: 0.5, max: 2.5, step: 0.05 },
  hull_apc_turn: { value: 1.1, min: 0.5, max: 2.5, step: 0.05 },
  hull_apc_armor: { value: 1.2, min: 0.5, max: 3, step: 0.05 },
  hull_apc_seats: { value: 4, min: 0, max: 12, step: 1 },
  board_radius: { value: 3, min: 1, max: 8, step: 0.5 },        // how close to the hull infantry climb in

  // ---- Radio (js/systems/vehicle.js, js/loadout.js) ----
  radio_range: { value: 28, min: 8, max: 120, step: 1 },        // base radio radius, units

  // ---- Main weapons, coax and rounds (js/loadout.js) ----
  tank_ac_damage: { value: 22, min: 2, max: 150, step: 1 },     // autocannon round
  tank_ac_reload: { value: 0.45, min: 0.1, max: 3, step: 0.05 }, // iteration 112 balance (design/vehicle-modules-v2.md, "Bilanciamento"): was 0.35
  tank_ac_blast: { value: 0.75, min: 0.2, max: 3, step: 0.05 },
  tank_mg_damage: { value: 5, min: 1, max: 60, step: 1 },       // light hull's machine gun // iteration 112 balance (design/vehicle-modules-v2.md, "Bilanciamento"): was 7
  tank_mg_rate: { value: 0.09, min: 0.03, max: 1, step: 0.01 },  // seconds between rounds
  tank_hmg_damage: { value: 11, min: 1, max: 80, step: 1 },     // APC heavy machine gun
  tank_hmg_rate: { value: 0.13, min: 0.03, max: 1, step: 0.01 },
  mg_heat_time: { value: 3.2, min: 0.5, max: 30, step: 0.1 },   // seconds of steady coax fire from cold to locked (base barrel)
  mg_cool: { value: 0.28, min: 0.05, max: 2, step: 0.01 },      // heat shed per second once it stops firing
  mg_cool_wait: { value: 0.35, min: 0, max: 3, step: 0.05 },    // seconds after the last round before it cools
  mg_unjam: { value: 0.3, min: 0, max: 0.9, step: 0.05 },       // a locked coax fires again when cooled to this
  mg_heat_spread: { value: 0.7, min: 0, max: 3, step: 0.1 },    // extra scatter at full heat
  tank_mg_range: { value: 46, min: 10, max: 100, step: 1 },
  // iteration 181: the gunner fires the coax on his own at men in the open close to the gun's line, in command mode
  // and, from coax_auto_level of the Coassiale up, while driving when the right button is not held
  coax_auto_cmd: { value: 1, min: 0, max: 1, step: 1 },
  coax_auto_level: { value: 2, min: 1, max: 4, step: 1 },          // 4: never while driving
  coax_auto_deg: { value: 15, min: 2, max: 45, step: 1 },          // how far off the gun's line, degrees
  ammo_ac: { value: 60, min: 1, max: 400, step: 5 },              // rounds the 25mm autocannon's racks hold
  ammo_gl: { value: 36, min: 1, max: 300, step: 1 },              // grenade launcher
  ammo_c75: { value: 30, min: 1, max: 200, step: 1 },             // 75mm cannon
  ammo_c105: { value: 20, min: 1, max: 200, step: 1 },            // 105mm cannon
  rl_damage: { value: 130, min: 20, max: 500, step: 5 },          // shaped-charge rocket launcher (test map, garage) // iteration 112 balance (design/vehicle-modules-v2.md, "Bilanciamento"): was 150
  rl_reload: { value: 2.6, min: 0.5, max: 8, step: 0.1 },
  rl_blast: { value: 0.9, min: 0.2, max: 3, step: 0.05 },
  ammo_rl: { value: 14, min: 1, max: 100, step: 1 },
  rl_weight: { value: 0.4, min: 0, max: 3, step: 0.1 },
  gl_reload: { value: 1.1, min: 0.2, max: 5, step: 0.1 },
  // iteration 75: each main weapon its own way of fighting. *_move: its scatter while moving (times the hull's);
  // the grenade launcher lobs (speed and gravity of its grenades, times a shell's): over walls and cover
  ac25_move: { value: 0.6, min: 0.2, max: 3, step: 0.05 },        // the 25mm: steady on the move, for a tank that never stops
  gl_move: { value: 1, min: 0.2, max: 3, step: 0.05 },
  gl_speed_k: { value: 0.45, min: 0.2, max: 1, step: 0.05 },
  gl_g_k: { value: 3, min: 1, max: 6, step: 0.1 },
  c75_move: { value: 0.85, min: 0.2, max: 3, step: 0.05 },        // the 75mm: the balanced gun
  c105_move: { value: 1.6, min: 0.2, max: 3, step: 0.05 },        // the 105mm: stop and shoot
  rl_move: { value: 1.1, min: 0.2, max: 3, step: 0.05 },
  flamer_dps: { value: 75, min: 5, max: 300, step: 5 },           // the flamethrower: damage a second to whoever is in the stream (fire type: dk_fire_*), cover or not // iteration 112 balance (design/vehicle-modules-v2.md, "Bilanciamento"): was 60
  flamer_range: { value: 20, min: 4, max: 40, step: 1 },          // metres the stream reaches // iteration 112 balance (design/vehicle-modules-v2.md, "Bilanciamento"): was 16
  flamer_cone: { value: 12, min: 2, max: 45, step: 1 },           // half the stream's width, degrees
  flamer_fuel: { value: 7, min: 1, max: 30, step: 0.5 },          // seconds of stream in the tank
  flamer_regen: { value: 0.7, min: 0, max: 5, step: 0.05 },       // seconds of fuel back each second it is not firing
  flamer_wait: { value: 0.8, min: 0, max: 5, step: 0.1 },         // seconds after a stream before the fuel comes back
  flamer_ignite: { value: 0.25, min: 0.05, max: 2, step: 0.05 },  // seconds between the fires the stream lights where it ends
  flamer_move: { value: 1, min: 0.2, max: 3, step: 0.05 },
  flamer_weight: { value: 0.3, min: 0, max: 3, step: 0.1 },
  // iteration 106: each gun's own range (metres; aiming past it the shot falls at the range, the ring greys);
  // iteration 109: every range fits in the widest view (about 72 m ahead at cam_dist_max, so at most 70), set by the weapon's role
  range_ac25: { value: 48, min: 10, max: 300, step: 5 },
  range_gl: { value: 40, min: 10, max: 300, step: 5 },
  gl_min: { value: 8, min: 0, max: 40, step: 1 },                 // the grenade launcher's least distance
  range_c75: { value: 55, min: 10, max: 300, step: 5 },
  range_c105: { value: 60, min: 10, max: 300, step: 5 },
  range_rl: { value: 55, min: 10, max: 300, step: 5 },
  c75_reload: { value: 2.2, min: 0.3, max: 8, step: 0.1 },        // the 75mm's own reload (the quick gun)
  // iteration 105: the four new main weapons (design/vehicle-modules-v2.md, section F)
  rail_damage: { value: 270, min: 20, max: 800, step: 10 },       // railgun: damage of a full charge on each unit along the line // iteration 112 balance (design/vehicle-modules-v2.md, "Bilanciamento"): was 240
  rail_pen: { value: 320, min: 0, max: 600, step: 10 },           // mm it gets through: any armour
  rail_reload: { value: 4.5, min: 1, max: 12, step: 0.1 },        // seconds after a shot before it charges again
  rail_charge: { value: 1.5, min: 0.3, max: 6, step: 0.1 },         // seconds to a full charge standing still // iteration 112 balance (design/vehicle-modules-v2.md, "Bilanciamento"): was 2
  rail_charge_move: { value: 2.3, min: 1, max: 5, step: 0.1 },    // the charge takes this many times longer on the move
  rail_min: { value: 0.25, min: 0, max: 1, step: 0.05 },          // the least charge a release fires
  rail_hold: { value: 2.5, min: 0.5, max: 10, step: 0.5 },        // seconds a full charge can be held before it overheats and is lost
  rail_range: { value: 68, min: 30, max: 300, step: 5 },         // metres a full charge flies
  rail_pierce: { value: 7, min: 0, max: 30, step: 0.5 },          // metres of solid a full charge bores through
  rail_veh_cost: { value: 2, min: 0, max: 10, step: 0.5 },        // metres of that each vehicle it goes through costs
  rail_bore: { value: 0.75, min: 0.2, max: 2, step: 0.05 },       // radius of the tunnel it leaves
  rail_reveal: { value: 70, min: 0, max: 200, step: 5 },          // metres: raiders this near are alerted by the flash
  rail_weight: { value: 1.2, min: 0, max: 3, step: 0.1 },
  rail_l1: { value: 0.75, min: 0.3, max: 1, step: 0.05 },         // Arma principale level 1 (cooling fins): charge time x
  rail_l2: { value: 1.4, min: 1, max: 3, step: 0.05 },            // level 2 (long rails): solid bored x (iteration 109: not the range)
  laser_dps: { value: 26, min: 2, max: 200, step: 1 },            // laser: damage a second on first touch
  laser_build: { value: 1.6, min: 0, max: 10, step: 0.1 },        // the damage factor grows this much a second on the same target
  laser_build_max: { value: 3, min: 1, max: 10, step: 0.5 },      // up to this many times the first touch
  laser_pen: { value: 45, min: 0, max: 300, step: 5 },            // mm it burns through at the first touch (x the factor)
  laser_range: { value: 45, min: 10, max: 200, step: 5 },         // metres the beam reaches
  laser_heat: { value: 4, min: 0.5, max: 20, step: 0.5 },         // seconds of beam from cold to locked
  laser_cool: { value: 0.35, min: 0.05, max: 2, step: 0.05 },     // heat shed a second when it rests
  laser_unlock: { value: 0.35, min: 0, max: 0.9, step: 0.05 },    // a locked laser fires again when cooled to this
  laser_cut: { value: 0.3, min: 0.05, max: 3, step: 0.05 },       // seconds on one spot to cut a cell of wall, tree or cloth
  laser_ignite: { value: 0.5, min: 0.05, max: 3, step: 0.05 },    // seconds between the fires it lights where it touches
  laser_smoke: { value: 0.3, min: 0, max: 1, step: 0.05 },        // share left through smoke, dust or a fire
  laser_weight: { value: 0.6, min: 0, max: 3, step: 0.1 },
  laser_l1: { value: 1.4, min: 1, max: 3, step: 0.05 },           // level 1 (bigger radiators): heat time x
  laser_l2: { value: 1.6, min: 1, max: 3, step: 0.05 },           // level 2 (second lens): build-up x, and the smoke lets this much more through
  aim_fill: { value: 0, min: 0, max: 1, step: 0.02 },             // opacity of the painted aim circles (orange: the gun, yellow: the coax); 0 since iteration 126: only their edges, the target stays in view
  aim_dot: { value: 0.18, min: 0, max: 1, step: 0.02 },          // iteration 141: radius in metres of the solid dot where the round goes, at the centre of its scatter (on the surface it meets)
  cursor_gap: { value: 13, min: 4, max: 30, step: 1 },              // iteration 126: the clear centre of the gun cross, px
  cursor_bracket_r: { value: 30, min: 16, max: 60, step: 1 },       // the reload (left) and coax heat (right) brackets: their radius, px
  cursor_bracket_deg: { value: 110, min: 40, max: 170, step: 5 },   // and how far round each bracket runs, degrees
  // iteration 181, the convergence sight (design/vehicle-modules-v2.md): a small cross for where you want to fire, one
  // ring on the surface for where the gun would hit now, drawn on the HUD from the 3D points so lines keep their width
  reticle_style: { value: 1, min: 0, max: 1, step: 1 },          // 1 the convergence sight, 0 the old rings and brackets
  ret_ring_w: { value: 2, min: 1, max: 5, step: 0.5 },            // the ring's line, px (ready: +0.6 and a glow)
  ret_reload_pad: { value: 0.45, min: 0.1, max: 2, step: 0.05 },  // metres between the ring and the reload arc round it
  ret_snap: { value: 0.18, min: 0, max: 0.6, step: 0.02 },        // how much the ring swells when the gun comes on line, then settles in 0.25 s
  ret_tether: { value: 1, min: 0, max: 1, step: 1 },               // the thin line from the cross to the ring while the turret turns
  ret_traverse_deg: { value: 30, min: 0, max: 180, step: 5 },      // past this many degrees to go, an arc round the turret shows the swing
  ret_traverse_r: { value: 7.5, min: 3, max: 20, step: 0.5 },      // its radius, metres
  ret_cross_gap: { value: 3, min: 0, max: 20, step: 1 },           // the cross's clear centre, px
  ret_cross_len: { value: 6, min: 2, max: 20, step: 1 },           // the length of each of its arms, px
  ret_coax_dim: { value: 0.3, min: 0, max: 1, step: 0.05 },        // the gun's ring while the coax is held (one sight at a time)
  ret_faces: { value: 1, min: 0, max: 1, step: 1 },                // a vehicle under the ring shows its four faces and what this round would do to the one it hits
  shell_overfly: { value: 1.5, min: 0, max: 20, step: 0.5 },     // metres a shell may fly past its aim point before it drops (it falls in its circle)
  laser_beam_w: { value: 0.16, min: 0.02, max: 1, step: 0.01 },  // radius of the beam's red glow, metres
  laser_core_w: { value: 0.06, min: 0.01, max: 0.5, step: 0.01 }, // radius of its white-hot core
  laser_sparks: { value: 3, min: 0, max: 12, step: 1 },           // sparks a frame thrown where it touches a unit (half on walls)
  laser_twin: { value: 0.7, min: 0.2, max: 2, step: 0.05 },       // level 3 (twin emitters): metres between the two beams
  how_damage: { value: 170, min: 20, max: 600, step: 10 },        // howitzer: direct hit damage
  how_blast: { value: 4.2, min: 1, max: 8, step: 0.1 },           // blast radius
  how_bld: { value: 1.8, min: 0.5, max: 5, step: 0.1 },           // strength on walls
  how_reload: { value: 5.5, min: 1, max: 20, step: 0.5 }, // iteration 112 balance (design/vehicle-modules-v2.md, "Bilanciamento"): was 7
  how_range: { value: 70, min: 40, max: 400, step: 10 },         // metres
  how_min: { value: 22, min: 0, max: 80, step: 1 },               // the least distance it can fire at
  how_flight: { value: 2.6, min: 0.5, max: 6, step: 0.1 },        // seconds in the air
  how_g: { value: 30, min: 5, max: 80, step: 1 },                 // the shell's gravity: how high the arc
  how_scatter: { value: 4, min: 0, max: 15, step: 0.25 },         // landing error, metres (any distance)
  how_lock: { value: 1.5, min: 0, max: 5, step: 0.1 },            // seconds the hull stays in battery after a shot
  how_weight: { value: 1.4, min: 0, max: 3, step: 0.1 },
  how_l1: { value: 0.8, min: 0.3, max: 1, step: 0.05 },           // level 1 (rammer): reload x // iteration 112 balance (design/vehicle-modules-v2.md, "Bilanciamento"): was 0.7
  how_l2: { value: 0.6, min: 0.1, max: 1, step: 0.05 },          // level 2 (long barrel): its least distance x (iteration 109: the range stays inside the view)
  how_l3: { value: 0.5, min: 0.1, max: 1, step: 0.05 },           // level 3 (ballistic computer): scatter x, and the fall drawn
  salvo_damage: { value: 55, min: 5, max: 300, step: 5 },         // rocket salvo: each rocket's direct hit
  salvo_blast: { value: 2.3, min: 0.5, max: 6, step: 0.1 },
  salvo_pod: { value: 12, min: 1, max: 40, step: 1 },             // rockets in one pod (one salvo at most)
  salvo_pod2: { value: 6, min: 0, max: 40, step: 1 },             // level 2 (second pod): rockets it adds (iteration 112 balance: was a whole pod, 12)
  salvo_ripple: { value: 0.16, min: 0.03, max: 1, step: 0.01 },   // seconds between rockets
  salvo_gap: { value: 2.5, min: 0.5, max: 10, step: 0.25 },       // metres between two marks the cursor lays
  salvo_range: { value: 65, min: 20, max: 300, step: 5 },
  salvo_min: { value: 10, min: 0, max: 40, step: 1 },
  salvo_scatter: { value: 2.5, min: 0, max: 10, step: 0.25 },     // each rocket's landing error, metres
  salvo_speed: { value: 48, min: 10, max: 150, step: 1 },
  salvo_hspeed: { value: 24, min: 5, max: 80, step: 1 },          // iteration 113: a salvo rocket's speed over the ground, on its high arc (salvoArc)
  salvo_loft: { value: 0.4, min: 0.05, max: 1.5, step: 0.05 },    // the arc's top over the pod, a share of the distance
  salvo_apex_min: { value: 10, min: 2, max: 40, step: 1 },        // the arc's top at least this many metres up
  salvo_reload: { value: 12, min: 1, max: 40, step: 0.5 },        // seconds standing still to reload an empty pod
  salvo_back: { value: 7, min: 0, max: 20, step: 0.5 },           // metres behind the pod the blast reaches
  salvo_back_dmg: { value: 10, min: 0, max: 100, step: 1 },       // damage it does to your own soldiers there
  salvo_reveal: { value: 60, min: 0, max: 200, step: 5 },
  salvo_weight: { value: 0.8, min: 0, max: 3, step: 0.1 },
  salvo_l1: { value: 0.65, min: 0.2, max: 1, step: 0.05 },        // level 1 (reload rack): reload x
  salvo_turn: { value: 2.2, min: 0, max: 10, step: 0.1 },         // level 3 (guided): how hard a rocket marked on a vehicle steers to it
  gl_weight: { value: 0.2, min: 0, max: 3, step: 0.1 },           // speed the weapon costs the hull (APC x1, light x0.5, MBT x0.15)
  c75_weight: { value: 0.7, min: 0, max: 3, step: 0.1 },
  c105_blast_k: { value: 1.71, min: 1, max: 3, step: 0.01 },      // the 105's blast, x cannon_blast (iteration 112 balance: was 1.45, 3,05 m; now 3,6)
  c105_weight: { value: 1, min: 0, max: 3, step: 0.1 }, // iteration 112 balance (design/vehicle-modules-v2.md, "Bilanciamento"): was 1.3
  ammo_cost: { value: 5, min: 0, max: 50, step: 1 },              // scrap per round at the garage
  ammo_crates: { value: 1, min: 0, max: 10, step: 1 },            // crates of rounds lying by the road of each map
  ammo_crate_size: { value: 6, min: 1, max: 30, step: 1 },
  ammo_drop_wreck: { value: 0.08, min: 0, max: 1, step: 0.05 },    // chance a wreck hides a few rounds
  ammo_drop_veh: { value: 0.15, min: 0, max: 1, step: 0.05 },     // chance a destroyed raider vehicle leaves rounds
  ammo_drop_camp: { value: 0.35, min: 0, max: 1, step: 0.05 },     // chance a cleared camp leaves rounds

  // ---- Advanced systems (js/loadout.js, js/content/base/arsenal.js) ----
  sys_cost: { value: 170, min: 0, max: 1000, step: 10 },          // an advanced system at a garage (active ones x1.35)
  mod_medbay: { value: 2, min: 0, max: 20, step: 0.5 },           // hp/s the field hospital gives soldiers near the hull
  smoke_radius: { value: 13, min: 2, max: 20, step: 1 },                 // the tank's smoke launcher: the cloud's radius
  smoke_time: { value: 25, min: 2, max: 60, step: 1 },                   // seconds its cloud lasts
  smoke_launch_range: { value: 40, min: 10, max: 120, step: 5 },        // metres it throws its grenade (aimed with Shift, iteration 108)
  sys_rocket_range: { value: 60, min: 10, max: 200, step: 5 },          // the rocket salvo system: how far it reaches
  sys_rocket_scatter: { value: 1.2, min: 0, max: 8, step: 0.1 },        // metres each rocket may miss its point by
  mod_rocket_damage: { value: 70, min: 5, max: 300, step: 5 },    // rocket pod (second weapon)
  mod_cage: { value: 0.45, min: 0, max: 0.9, step: 0.05 },        // rocket damage the cage stops
  mod_skirts: { value: 0.3, min: 0, max: 0.9, step: 0.05 },       // side and rear damage the skirts stop
  mod_blade: { value: 0.25, min: 0, max: 0.9, step: 0.05 },       // front damage the dozer blade stops
  mod_blade_climb: { value: 0.5, min: 0, max: 4, step: 0.1 },    // metres more the blade lets the hull climb
  mod_radar_map: { value: 95, min: 0, max: 300, step: 5 },       // the search radar: map revealed this far
  mod_radar_blip: { value: 85, min: 0, max: 300, step: 5 },      // enemies shown as blips this far
  mod_radar_every: { value: 5, min: 0.5, max: 20, step: 0.5 },   // seconds between sweeps
  mod_thermal: { value: 1.4, min: 1, max: 3, step: 0.05 },        // tank sight multiplier
  mod_autorep: { value: 1.5, min: 0, max: 20, step: 0.5 },        // hp/s once out of fire
  mod_autorep_wait: { value: 6, min: 0, max: 30, step: 1 },
  mod_rack_ammo: { value: 1.5, min: 1, max: 3, step: 0.1 },       // rounds carried multiplier

  // ---- The 9 standard systems (js/modules.js; iteration 61): each level costs std_cost x the level ----
  std_max_level: { value: 3, min: 1, max: 6, step: 1 },          // levels each standard system has
  std_cost: { value: 50, min: 0, max: 500, step: 5 },            // scrap for level 1 (level n: n times this)
  std_turret_k: { value: 0.35, min: 0, max: 1, step: 0.05 },     // turret traverse per level
  std_stab_k: { value: 0.2, min: 0, max: 0.4, step: 0.02 },      // spread on the move cut per level (aim half of it)
  std_gun_k: { value: 0.06, min: 0, max: 0.25, step: 0.01 },      // reload cut per level (damage and spread 0.8 of it) // iteration 112 balance (design/vehicle-modules-v2.md, "Bilanciamento"): was 0.1
  std_coax_k: { value: 0.6, min: 0, max: 2, step: 0.05 },        // coax heat it bears per level (cooling half, rate 0.12)
  std_armor_k: { value: 0.12, min: 0, max: 0.3, step: 0.01 },    // damage the armour stops per level (rear half)
  std_armor_hp: { value: 40, min: 0, max: 200, step: 5 },        // integrity per armour level
  std_engine_k: { value: 0.1, min: 0, max: 0.4, step: 0.02 },    // speed per level (acceleration 4x)
  std_tracks_k: { value: 0.1, min: 0, max: 0.4, step: 0.02 },    // turn per level (climb: 1.5 m times it; at the top it stays under map_cliff)
  std_bay_k: { value: 2, min: 0, max: 6, step: 1 },              // seats per level
  std_radio_k: { value: 0.35, min: 0, max: 1, step: 0.05 },      // radio range per level


  // ---- Friendly soldiers (js/systems/units.js, js/systems/entities.js, js/systems/unitstep.js) ----
  turret_return: { value: 2, min: 0.2, max: 6, step: 0.1 },      // rad/s an idle vehicle turret swings back to the front
  inf_speed: { value: 4.2, min: 1, max: 10, step: 0.1 },        // units/s
  fallen_show: { value: 4, min: 0, max: 15, step: 0.5 },          // seconds a fallen soldier stays crossed out on his squad's card before he leaves it
  inf_hp: { value: 30, min: 5, max: 150, step: 1 },
  rifle_range: { value: 22, min: 5, max: 60, step: 1 },
  rifle_damage: { value: 6, min: 1, max: 50, step: 1 },
  rifle_rate: { value: 1.2, min: 0.1, max: 5, step: 0.05 },     // seconds between shots
  rifle_acc: { value: 0.5, min: 0.05, max: 1, step: 0.05 },
  sniper_range: { value: 80, min: 10, max: 90, step: 1 },
  sniper_sight: { value: 54, min: 20, max: 100, step: 1 },        // how far a sniper spots enemies
  sniper_standoff: { value: 24, min: 8, max: 50, step: 1 },       // a sniper keeps this far from the enemy
  climb_max: { value: 12, min: 2, max: 30, step: 1 },              // the tallest natural rock face a sniper or a scout scales (m)
  climb_anim: { value: 2.6, min: 0.5, max: 8, step: 0.1 },     // radians of the climbing stroke per metre climbed (the hands' pace on a rock face)
  climb_rate: { value: 1.1, min: 0.2, max: 4, step: 0.1 },         // metres a second up or down a rock face
  climb_cost: { value: 1.2, min: 0.2, max: 6, step: 0.1 },         // path cost per metre climbed (higher: they look longer for a way round)
  ambush_trigger: { value: 0.6, min: 0.2, max: 1, step: 0.05 },   // an ambush opens fire when the enemy is within this share of its range
  ambush_reveal: { value: 8, min: 2, max: 30, step: 1 },          // raiders see an unsprung ambush only this close
  ambush_bonus: { value: 1.6, min: 1, max: 3, step: 0.1 },        // aim multiplier for 4 s after an ambush springs
  suppress_time: { value: 2.5, min: 0.5, max: 8, step: 0.5 },     // seconds a machine-gun burst pins infantry down
  suppress_acc: { value: 0.5, min: 0.1, max: 1, step: 0.05 },     // aim while pinned down
  suppress_speed: { value: 0.6, min: 0.2, max: 1, step: 0.05 },   // speed while pinned down
  sniper_damage: { value: 28, min: 5, max: 100, step: 1 },
  sniper_rate: { value: 3.4, min: 0.5, max: 10, step: 0.1 },
  sniper_acc: { value: 0.85, min: 0.05, max: 1, step: 0.05 },
  mg_range: { value: 25, min: 5, max: 60, step: 1 },
  mg_damage: { value: 4, min: 1, max: 30, step: 1 },
  mg_rate: { value: 0.16, min: 0.03, max: 1, step: 0.01 },
  mg_acc: { value: 0.3, min: 0.05, max: 1, step: 0.05 },
  mortar_range: { value: 44, min: 10, max: 90, step: 1 },
  mortar_min: { value: 8, min: 0, max: 30, step: 1 },
  mortar_damage: { value: 45, min: 5, max: 200, step: 5 },
  mortar_blast: { value: 1.9, min: 0.5, max: 5, step: 0.1 },
  mortar_rate: { value: 6, min: 1, max: 20, step: 0.5 },
  mortar_scatter: { value: 3, min: 0, max: 10, step: 0.25 },    // landing error, units
  cover_factor: { value: 0.35, min: 0, max: 1, step: 0.05 },    // hit chance multiplier when in cover
  cover_chip: { value: 0.15, min: 0, max: 1, step: 0.05 },      // chance a miss chips a soft cover voxel
  cover_light: { value: 0.65, min: 0, max: 1, step: 0.05 },     // hit chance multiplier behind light cover (sandbags, junk, a 1-voxel ledge)
  cover_blast_light: { value: 0.8, min: 0, max: 1, step: 0.05 }, // blast damage multiplier behind light cover (sandbags, junk)
  cover_show: { value: 6, min: 2, max: 12, step: 1 },            // metres around the mouse the cover map shows (command mode, infantry selected)
  cover_blast: { value: 0.55, min: 0, max: 1, step: 0.05 },     // blast damage multiplier for infantry in heavy cover from the blast side
  unstick_time: { value: 1.6, min: 0.5, max: 6, step: 0.1 },    // seconds without headway before a unit looks for another way

  // ---- Experience and ranks (js/systems/combat.js, js/systems/entities.js, js/systems/unitstep.js) ----
  xp_kill: { value: 10, min: 0, max: 50, step: 1 },               // xp for a kill (x3 for a vehicle)
  xp_hit: { value: 1, min: 0, max: 10, step: 1 },                 // xp for each hit on an enemy
  xp_camp: { value: 8, min: 0, max: 50, step: 1 },                // xp to every soldier alive when a camp falls
  rank_xp_1: { value: 15, min: 1, max: 200, step: 1 },            // xp for Esperto
  rank_xp_2: { value: 40, min: 1, max: 400, step: 1 },            // xp for Veterano
  rank_xp_3: { value: 80, min: 1, max: 800, step: 1 },            // xp for Elite
  xp_ref_hp: { value: 26, min: 1, max: 300, step: 1 },           // an enemy with this much health (a raider) is worth xp_kill; vehicles count twice
  xp_falloff: { value: 0.25, min: 0, max: 1, step: 0.05 },        // XP lost for each level a soldier stands above the enemy (0-9 ladder)
  spec_level: { value: 2, min: 1, max: 3, step: 1 },              // the Job level that unlocks its specialisation
  // iteration 147 (the director: "l'esperienza dei soldati dovrebbe salire anche se sopravvivono alla fine di una mappa"; a
  // soldier alive at the end of the 8 sectors Elite, specialists by the 3rd-4th): XP for more than killing
  xp_sector: { value: 15, min: 0, max: 60, step: 1 },             // to every soldier who leaves a sector with the tank (8 sectors: 120, with the camps past Elite)
  xp_heal: { value: 0.1, min: 0, max: 1, step: 0.01 },            // a medic's XP per hp he heals (his bag, 100 hp a sector: 10)
  xp_save: { value: 4, min: 0, max: 20, step: 1 },                // a medic who saves a man from dying
  xp_repair: { value: 0.05, min: 0, max: 1, step: 0.01 },         // an engineer's XP per hp of a vehicle he repairs
  xp_build: { value: 2, min: 0, max: 10, step: 0.5 },             // an engineer's sandbags laid
  xp_spot: { value: 2, min: 0, max: 10, step: 0.5 },              // the soldier who first sights an enemy (a scout or a sniper twice)
  xp_keep: { value: 1, min: 0, max: 1, step: 1 },                 // 1 = XP past the threshold carries into the new Job or specialisation (0: it starts from nothing)
  recruit_k: { value: 0.75, min: 0.3, max: 1, step: 0.05 },       // a Recruit's damage and aim against a rifleman's
  rank_speed: { value: 0.06, min: 0, max: 0.3, step: 0.01 },      // speed per rank
  rank_acc: { value: 0.1, min: 0, max: 0.5, step: 0.01 },         // aim per rank
  rank_hp: { value: 0.1, min: 0, max: 0.5, step: 0.01 },          // health per rank
  rank_rate: { value: 0.07, min: 0, max: 0.2, step: 0.01 },       // shorter time between shots per rank

  // ---- Soldier trades: medic, engineer, scout (js/loadout.js) ----
  medic_heal: { value: 6, min: 0, max: 30, step: 0.5 },         // hp/s to hurt allies nearby
  medic_radius: { value: 6, min: 1, max: 20, step: 0.5 },
  post_leash: { value: 3, min: 0, max: 15, step: 0.5 },           // iteration 133: metres round the spot the player sent a soldier to within which he may look for better cover
  dodge_back: { value: 1.2, min: 0, max: 6, step: 0.2 },          // seconds after a dodged shell bursts before the soldier goes back to his post
  ca_range: { value: 45, min: 10, max: 90, step: 5 },             // iteration 136: metres within which an elite group looks for a weak squad of ours to counterattack
  ca_loss: { value: 0.33, min: 0.1, max: 0.9, step: 0.01 },       // a squad that has lost this share of its men is weak
  ca_down: { value: 0.5, min: 0.1, max: 1, step: 0.05 },          // or one with this share pinned, shaken or broken
  ca_time: { value: 30, min: 5, max: 90, step: 5 },               // seconds a counterattack lasts at most
  ca_cost: { value: 0.3, min: 0.1, max: 1, step: 0.05 },          // it stops when it has cost the group this share of its men
  ca_cd: { value: 40, min: 5, max: 180, step: 5 },                // seconds between two counterattacks of a group
  reflank_ang: { value: 50, min: 10, max: 120, step: 5 },         // iteration 134: a former flanker this near the pinners' bearing from the target goes round again
  reflank_cd: { value: 12, min: 3, max: 60, step: 1 },            // and at most this often (seconds)
  foe_bld_give: { value: 20, min: 5, max: 90, step: 5 },          // seconds a raider tries to reach a building's door before he gives it up
  dog_hunt: { value: 60, min: 10, max: 150, step: 5 },            // metres a dog hunts a man its side sees
  dog_nose: { value: 25, min: 0, max: 80, step: 5 },              // metres a dog smells a man it does not see
  dog_keep: { value: 8, min: 3, max: 25, step: 1 },               // with no man to hunt, a dog keeps this far off a hull
  medic_seek: { value: 16, min: 0, max: 50, step: 1 },            // a medic walks to wounded friends this near
  medic_save: { value: 0.5, min: 0, max: 1, step: 0.05 },         // chance a soldier falling near a medic is saved
  medic_save_radius: { value: 10, min: 0, max: 40, step: 1 },
  eng_radius: { value: 4, min: 1, max: 15, step: 0.5 },           // engineers repair our vehicles this close
  eng_repair: { value: 4, min: 0, max: 30, step: 0.5 },           // hp/s
  eng_build_time: { value: 7, min: 1, max: 60, step: 1 },         // seconds between sandbag rows
  medic_power: { value: 100, min: 0, max: 500, step: 10 },        // a medic's healing each sector, hp for hp (iteration 63)
  medic_save_cost: { value: 25, min: 0, max: 100, step: 5 },      // power a save from death costs him
  eng_calm: { value: 5, min: 0, max: 30, step: 0.5 },             // seconds out of the fight before an engineer repairs
  eng_scrap_hp: { value: 0.3, min: 0, max: 3, step: 0.05 },       // scrap each hp his repairs cost
  grenade_cd: { value: 9, min: 1, max: 60, step: 0.5 },           // seconds between an engineer's grenades
  grenade_range: { value: 16, min: 4, max: 40, step: 1 },
  grenade_damage: { value: 40, min: 5, max: 200, step: 5 },
  grenade_blast: { value: 1.6, min: 0.5, max: 4, step: 0.1 },
  nest_time: { value: 4, min: 0, max: 30, step: 0.5 },            // seconds a machine gunner stands before his nest is up
  nest_arc: { value: 75, min: 0, max: 90, step: 5 },              // iteration 116: the nest's sandbags, a crescent from -arc to +arc degrees
  nest_radius: { value: 2, min: 1, max: 3, step: 0.1 },         // and how far in front of the gunner
  sniper_team: { value: 2, min: 1, max: 4, step: 1 },             // iteration 116: a sniper's squad holds him and at most one other
  spec_max: { value: 1, min: 1, max: 4, step: 1 },                // medics, engineers, radiomen, anti-tank: at most this many of each per squad
  mg_max: { value: 2, min: 1, max: 4, step: 1 },                  // machine gunners per squad
  spotter_k: { value: 1.2, min: 1, max: 2, step: 0.05 },          // a scout beside a sniper: his range and sight, x
  eng_nest_k: { value: 0.5, min: 0.1, max: 1, step: 0.05 },       // an engineer in the squad: nest and sandbag time, x
  // iteration 117: morale (js/systems/morale.js, design/vehicle-modules-v2.md "Squadre, fase 3")
  mor_train_rabble: { value: 40, min: 10, max: 100, step: 5 },    // iteration 123: the morale of each training, at level 0 (both sides): rabble, dogs
  mor_train_raider: { value: 55, min: 10, max: 100, step: 5 },    // raiders, our recruits
  mor_train_regular: { value: 65, min: 10, max: 100, step: 5 },   // our soldiers, the deserters
  mor_train_elite: { value: 75, min: 10, max: 100, step: 5 },     // a faction's picked troops
  mor_train_fanatic: { value: 90, min: 10, max: 100, step: 5 },   // kamikaze, the cult
  mor_rank_up: { value: 8, min: 0, max: 20, step: 1 },            // and how much more a level of experience
  mor_rank_k: { value: 0.1, min: 0, max: 0.3, step: 0.02 },       // veterans lose this much less a level (both sides)
  mor_rally_rank: { value: 5, min: 0, max: 15, step: 1 },         // a broken man rallies this much sooner a level
  mor_fall_d: { value: 10, min: 3, max: 25, step: 1 },            // an expert or a veteran falls back to cover this far from the enemy
  foe_rank_up: { value: 0.25, min: 0, max: 1, step: 0.05 },       // an enemy's level is his camp's tier less 1, one more with this chance
  foe_rank_down: { value: 0.25, min: 0, max: 1, step: 0.05 },     // and one less with this one
  mor_sup_drain: { value: 6, min: 0, max: 30, step: 0.5 },        // lost each second pinned down
  mor_hit: { value: 40, min: 0, max: 150, step: 5 },              // lost for a wound, x the share of health it took
  mor_death: { value: 15, min: 0, max: 60, step: 1 },             // lost when a comrade falls within mor_death_r
  mor_death_r: { value: 12, min: 2, max: 40, step: 1 },
  mor_kill: { value: 4, min: 0, max: 30, step: 1 },               // gained when a foe falls within mor_death_r
  mor_tank: { value: 5, min: 0, max: 30, step: 0.5 },             // the enemy loses each second our tank is within mor_tank_r
  mor_tank_r: { value: 14, min: 4, max: 40, step: 1 },
  mor_calm: { value: 4, min: 0, max: 20, step: 0.5 },             // seconds without a loss before it comes back
  mor_regen: { value: 4, min: 0, max: 30, step: 0.5 },            // regained each second, calm
  mor_cover_k: { value: 1.25, min: 1, max: 3, step: 0.05 },       // x in cover
  mor_tank_aura: { value: 15, min: 0, max: 40, step: 1 },         // ours within this of the command tank
  mor_aura_k: { value: 1.5, min: 1, max: 4, step: 0.1 },          // regain x near the tank, and x with a radioman in the squad
  mor_safe_k: { value: 3, min: 1, max: 6, step: 0.5 },            // a broken man behind the hull: x
  mor_shaken: { value: 50, min: 0, max: 100, step: 5 },           // below: shaken
  mor_shaken_acc: { value: 0.75, min: 0.2, max: 1, step: 0.05 },  // a shaken soldier's aim, x
  mor_break: { value: 25, min: 0, max: 100, step: 5 },            // below: broken, he runs and does not fire
  mor_rally: { value: 45, min: 0, max: 100, step: 5 },            // a broken man is himself again over this
  mor_flee_cd: { value: 2, min: 0.5, max: 10, step: 0.5 },        // seconds between a broken man's new escape points
  mor_msg_cd: { value: 8, min: 0, max: 60, step: 1 },             // seconds between a squad's morale lines on the radio
  surr_r: { value: 7, min: 2, max: 20, step: 0.5 },               // a broken enemy with one of ours this close gives up
  surr_time: { value: 6, min: 1, max: 30, step: 0.5 },            // seconds before a prisoner is taken away
  dodge_min: { value: 0.5, min: 0, max: 3, step: 0.1 },           // our soldiers dodge a shell landing more than this many seconds away
  dodge_margin: { value: 1.5, min: 0, max: 5, step: 0.1 },        // within its blast and this much more
  nest_rate: { value: 0.75, min: 0.3, max: 1, step: 0.05 },       // his time between bursts in the nest
  nest_sup: { value: 1.6, min: 1, max: 4, step: 0.1 },            // and how much longer it pins them down
  radio_op_range: { value: 18, min: 4, max: 60, step: 1 },        // a radio operator's own ring
  high_acc: { value: 0.05, min: 0, max: 0.2, step: 0.01 },       // aim per metre above the target (iteration 65), less per metre below
  high_max: { value: 10, min: 0, max: 30, step: 1 },              // metres of height that count
  high_sight: { value: 1.2, min: 0, max: 4, step: 0.1 },          // metres more he spots per metre above
  bld_acc: { value: 1.2, min: 1, max: 2, step: 0.05 },            // aim from a window
  bld_cover: { value: 0.55, min: 0.1, max: 1, step: 0.05 },       // aim at a man behind a window
  bld_taken: { value: 0.7, min: 0.1, max: 1, step: 0.05 },        // what gets through to a man inside (walls)
  scout_sight: { value: 54, min: 10, max: 120, step: 1 },
  scout_speed: { value: 1.25, min: 0.5, max: 2, step: 0.05 },

  // ---- Squads, orders and garrisons (js/systems/squads.js, js/systems/ordermenu.js) ----
  smart_soldiers: { value: 1, min: 0, max: 1, step: 1 },        // 1 = soldiers score cover against every threat and take positions by role
  bld_tick: { value: 1, min: 0.2, max: 5, step: 0.1 },            // iteration 118: seconds between checks of every held building
  bld_look: { value: 60, min: 10, max: 120, step: 5 },            // how far the soldiers inside look for the enemy to face
  bld_repos: { value: 3, min: 1, max: 20, step: 0.5 },            // seconds between the soldiers' moves to better places inside
  bld_leave: { value: 0.7, min: 0.3, max: 1, step: 0.05 },        // share of the walls below which, under fire, they leave (above garrison_ruin)
  bld_fire_leave: { value: 2, min: 1, max: 20, step: 1 },         // fires in the building that make them leave
  bld_fire_mor: { value: 10, min: 0, max: 50, step: 1 },          // morale they lose leaving a burning building
  cqb_hit: { value: 0.45, min: 0.05, max: 1, step: 0.05 },        // close quarters: chance a soldier inside hits an enemy inside, each tick
  cqb_stun_k: { value: 1.8, min: 1, max: 3, step: 0.1 },          // x against a stunned man
  cqb_dmg: { value: 30, min: 5, max: 100, step: 1 },              // damage of a hit inside
  squad_flashes: { value: 2, min: 0, max: 6, step: 1 },           // flashbangs each squad has per sector
  flash_throw: { value: 4, min: 1, max: 12, step: 0.5 },          // from how near the door it is thrown
  flash_fuse: { value: 1.2, min: 0.3, max: 4, step: 0.1 },        // seconds before it goes off
  flash_time: { value: 4, min: 1, max: 12, step: 0.5 },           // seconds the enemies inside are stunned (no fire)
  flash_r: { value: 4, min: 1, max: 10, step: 0.5 },              // and those outside within this many metres
  flash_mor: { value: 25, min: 0, max: 60, step: 1 },             // morale it takes from them
  storm_time: { value: 40, min: 10, max: 120, step: 5 },          // seconds an assault may take before it is called off
  garrison_cap: { value: 6, min: 1, max: 12, step: 1 },          // most soldiers one building takes
  garrison_ruin: { value: 0.45, min: 0.1, max: 0.9, step: 0.05 }, // share of its walls left below which a building throws its soldiers out
  garrison_hurt: { value: 12, min: 0, max: 50, step: 1 },        // damage to each soldier thrown out by a collapse   // steepest smoothed rise between cells the tank takes (map report)

  // ---- Friendly vehicles: armoured car, anti-tank gun, support tank (js/systems/units.js, js/systems/entities.js) ----
  veh_gap: { value: 1.2, min: 0.2, max: 4, step: 0.1 },          // metres two vehicles keep between their hulls: arrival spots, giving way
  veh_convoy_gap: { value: 0.9, min: 0, max: 4, step: 0.1 },     // iteration 144: seconds between the departures of vehicles sent together (the nearest to its spot first)
  veh_yield_max: { value: 5, min: 1, max: 20, step: 0.5 },       // iteration 144: seconds a vehicle waits for another before it takes a way round it (or stops, if within 6 m of its spot)
  veh_accel: { value: 4, min: 1, max: 20, step: 0.5 },          // every vehicle but the command tank: speed gained or lost a second (m/s2)
  veh_lookahead: { value: 3.5, min: 1, max: 8, step: 0.5 },     // how far ahead along its path a driver steers (m): wider curves, no zigzag
  path_nodes_far: { value: 40000, min: 9000, max: 80000, step: 1000 }, // the wider search when a way stops short of where it was sent (cells searched)
  path_fail_wait: { value: 4, min: 0, max: 10, step: 0.5 },     // iteration 191: seconds a unit does not search again for a goal it could not reach (0: always searches)
  path_fail_r: { value: 8, min: 1, max: 20, step: 1 },          // iteration 191: metres the goal may move and still count as the one not reached (at least 0.3 of the way to it)
  veh_exact_time: { value: 4, min: 0, max: 10, step: 0.5 }, // after backing out of a wedge, seconds a vehicle follows its new way cell by cell (no shortcuts)
  veh_wheel_turn: { value: 0.35, min: 0, max: 1, step: 0.05 },  // a wheeled vehicle's turning at a standstill, of its full turn rate (tracks pivot: 1)
  turret_scan: { value: 0.6, min: 0, max: 1.5, step: 0.05 },    // how far a vehicle's turret sweeps either side of its watch bearing with no target (rad)
  jeep_hp: { value: 90, min: 20, max: 400, step: 5 },            // jeep: open, fast, thin-skinned (rifles hurt it)
  jeep_speed: { value: 10.5, min: 2, max: 18, step: 0.5 },
  jeep_turret: { value: 160, min: 20, max: 400, step: 5 },       // its pintle machine gun, degrees a second
  jeep_seats: { value: 4, min: 0, max: 4, step: 1 },             // soldiers it carries in the open: they fire their own weapons from it
  jeep_acc: { value: 0.55, min: 0.05, max: 1, step: 0.01 },
  at_range: { value: 34, min: 10, max: 90, step: 1 },          // the Anti-tank soldier's rocket
  at_damage: { value: 95, min: 10, max: 400, step: 5 },
  at_rate: { value: 8, min: 0.5, max: 30, step: 0.5 },          // seconds between his rockets
  at_speed: { value: 70, min: 20, max: 160, step: 5 },          // round speed, units/s
  ltank_hp: { value: 260, min: 50, max: 1000, step: 10 },
  ltank_speed: { value: 5.5, min: 1, max: 14, step: 0.5 },
  ltank_range: { value: 38, min: 10, max: 80, step: 1 },
  ltank_damage: { value: 60, min: 5, max: 300, step: 5 },
  ltank_reload: { value: 4, min: 0.5, max: 15, step: 0.25 },
  htrack_hp: { value: 200, min: 30, max: 800, step: 10 },        // the half-track (iteration 64)
  htrack_speed: { value: 8, min: 2, max: 16, step: 0.5 },
  htrack_seats: { value: 6, min: 0, max: 6, step: 1 },
  hmg_k: { value: 1.6, min: 0.5, max: 4, step: 0.1 },             // its heavy machine gun's damage against a machine gun's
  td_hp: { value: 300, min: 50, max: 1200, step: 10 },            // the tank destroyer
  td_speed: { value: 5, min: 1, max: 14, step: 0.5 },
  td_range: { value: 55, min: 10, max: 90, step: 1 },
  td_damage: { value: 170, min: 10, max: 600, step: 10 },
  td_reload: { value: 6, min: 1, max: 20, step: 0.5 },
  td_elev_speed: { value: 12, min: 2, max: 60, step: 1 },         // iteration 166: degrees a second its gun rises or dips; it never turns sideways in the casemate, the hull turns (hull_turn_td)
  td_aim_tol: { value: 3, min: 0.5, max: 15, step: 0.5 },         // iteration 166: degrees off the target its hull may point and still fire

  // ---- Damage types and armour thickness (js/damage.js, js/systems/combat.js) ----
  pen_ac25: { value: 30, min: 0, max: 300, step: 5 },             // mm a piercing round of the 25mm gets through at point blank
  pen_gl: { value: 20, min: 0, max: 300, step: 5 },
  pen_c75: { value: 110, min: 0, max: 300, step: 5 }, // iteration 112 balance (design/vehicle-modules-v2.md, "Bilanciamento"): was 90
  pen_c105: { value: 140, min: 0, max: 300, step: 5 },
  pen_rl: { value: 180, min: 0, max: 400, step: 5 },              // shaped charge: the same at any range
  pen_ap: { value: 90, min: 0, max: 300, step: 5 },               // a piercing round with none of its own (the anti-tank gun)
  pen_heat: { value: 120, min: 0, max: 400, step: 5 },            // a rocket with none of its own (RPG)
  pen_he: { value: 15, min: 0, max: 100, step: 1 },               // blast: only thin plate
  pen_frag: { value: 4, min: 0, max: 50, step: 1 },
  pen_bullet: { value: 4, min: 0, max: 50, step: 1 },
  pen_heavy: { value: 18, min: 0, max: 80, step: 1 },             // heavy machine gun
  ap_falloff: { value: 400, min: 50, max: 2000, step: 25 },       // metres over which a piercing round loses all its bite (never under 40%)
  armor_mm_light: { value: 10, min: 0, max: 100, step: 1 },       // front plate of jeeps, buggies, technicals, armoured cars
  armor_mm_medium: { value: 40, min: 0, max: 200, step: 5 },      // support tank, armoured lorry, guns
  armor_mm_heavy: { value: 100, min: 0, max: 300, step: 5 },      // tanks
  armor_mm_side: { value: 0.6, min: 0.1, max: 1, step: 0.05 },    // the sides' thickness, a share of the front's
  armor_mm_rear: { value: 0.4, min: 0.1, max: 1, step: 0.05 },
  armor_mm_top: { value: 0.25, min: 0.05, max: 1, step: 0.05 },
  ricochet_r: { value: 0.7, min: 0.1, max: 1, step: 0.05 },       // a piercing round under this share of the plate glances off
  ricochet_k: { value: 0.04, min: 0, max: 0.5, step: 0.01 },      // the share of damage a ricochet still does
  dk_bullet_inf: { value: 1, min: 0, max: 3, step: 0.05 },        // damage types: share that counts on soldiers (inf) and vehicles (veh)
  dk_bullet_veh: { value: 1, min: 0, max: 3, step: 0.05 },
  dk_frag_inf: { value: 0.8, min: 0, max: 3, step: 0.05 },
  dk_frag_veh: { value: 0.3, min: 0, max: 3, step: 0.05 },
  dk_he_inf: { value: 1.1, min: 0, max: 3, step: 0.05 },
  dk_he_veh: { value: 0.6, min: 0, max: 3, step: 0.05 },
  dk_ap_inf: { value: 0.5, min: 0, max: 3, step: 0.05 },
  dk_ap_veh: { value: 1.4, min: 0, max: 3, step: 0.05 },
  dk_heat_inf: { value: 0.6, min: 0, max: 3, step: 0.05 },
  dk_heat_veh: { value: 1.3, min: 0, max: 3, step: 0.05 },
  dk_fire_inf: { value: 1, min: 0, max: 3, step: 0.05 },
  dk_fire_veh: { value: 0.15, min: 0, max: 3, step: 0.05 },
  // the main gun's rounds (iteration 74): unit, the blast's reach on men and vehicles; ground, the crater it digs in earth
  // and rock; bld, its strength on walls (times the hit's damage); all times the weapon's own blast and damage
  shell_he_unit: { value: 1, min: 0.1, max: 3, step: 0.05 },     // explosive: the all-rounder, breaches walls and cover
  shell_he_ground: { value: 1, min: 0, max: 3, step: 0.05 },
  shell_he_bld: { value: 1, min: 0, max: 3, step: 0.05 },
  shell_ap_unit: { value: 0.4, min: 0.1, max: 3, step: 0.05 },   // piercing: armour; a narrow hole through a wall, next to no blast
  shell_ap_ground: { value: 0.35, min: 0, max: 3, step: 0.05 },
  shell_ap_bld: { value: 0.7, min: 0, max: 3, step: 0.05 },
  shell_frag_unit: { value: 2, min: 0.1, max: 3, step: 0.05 },   // fragmentation: a wide hail on men, scarcely a scratch on walls and ground
  shell_frag_ground: { value: 0.3, min: 0, max: 3, step: 0.05 },
  shell_frag_bld: { value: 0.15, min: 0, max: 3, step: 0.05 },
  shell_frag_cover: { value: 0.5, min: 0, max: 1, step: 0.05 },  // splinters over cover: how much of the cover's protection still counts (light cover none)
  shell_inc_unit: { value: 1.1, min: 0.1, max: 3, step: 0.05 },  // incendiary: fire on what burns, no crater
  shell_inc_ground: { value: 0.25, min: 0, max: 3, step: 0.05 },
  shell_inc_bld: { value: 0.2, min: 0, max: 3, step: 0.05 },
  splash_veh: { value: 0.45, min: 0, max: 1, step: 0.05 },        // share of a blast's splash a vehicle takes (then its armour)
  splash_pierce: { value: 0.4, min: 0, max: 1, step: 0.05 },      // a piercing or shaped-charge round's splash, a share of a blast's
  dmg_numbers: { value: 1, min: 0, max: 1, step: 1 },             // 1: damage numbers over the units hit
  dmg_merge: { value: 0.35, min: 0, max: 2, step: 0.05 },         // seconds within which hits on a unit add up into one number

  // ---- Fire (js/fire.js) ----
  fire_burn: { value: 0.12, min: 0.01, max: 1, step: 0.01 },      // share of a burning cell's integrity gone a second (a plank lasts about 8 s)
  fire_spread: { value: 0.08, min: 0, max: 1, step: 0.01 },       // chance a half second a fire catches a burnable neighbour, times how readily it burns (upward twice)
  fire_max: { value: 400, min: 0, max: 2000, step: 50 },          // fires burning at once at most
  fire_dps: { value: 14, min: 0, max: 100, step: 1 },             // damage a second to whoever stands within fire_r of a fire (fire type: dk_fire_*)
  fire_r: { value: 1.3, min: 0.3, max: 4, step: 0.1 },
  fire_ground_spread: { value: 0.16, min: 0, max: 1, step: 0.01 }, // chance (fire_ground_tries times a half second) a burning patch catches the ground next to it, times how readily it burns (iteration 79)
  fire_ground_gens: { value: 3, min: 0, max: 30, step: 1 },        // how far a ground fire creeps: spreads from where it was lit, at most
  fire_ground_s: { value: 6, min: 0, max: 30, step: 0.5 },        // seconds a burning patch on the ground lasts
  fire_ground_tries: { value: 1, min: 0, max: 4, step: 1 },     // iteration 141: neighbours a burning patch tries to light each half second (was 2)
  fire_ground_max: { value: 40, min: 0, max: 400, step: 5 },     // iteration 141: burning patches of ground at most from a creeping fire (what an incendiary lights itself always burns)
  fuel_dirt: { value: 0.35, min: 0, max: 2, step: 0.05 },        // iteration 141: how readily bare dirt carries a ground fire (grass 1.2, a wood 1.6); was 0.7
  fuel_sand: { value: 0.12, min: 0, max: 2, step: 0.05 },        // iteration 141: bare sand; was 0.45
  fire_ignite: { value: 0.35, min: 0.01, max: 1, step: 0.01 },    // chance a burnable cell in an incendiary's reach catches, times how readily it burns
  fire_ignite_max: { value: 24, min: 1, max: 200, step: 1 },      // cells an incendiary sets alight at most (the fire spreads from them)
  // how fire and smoke look (iteration 78, js/particles.js)
  fx_flame_size: { value: 1, min: 0.3, max: 3, step: 0.05 },      // flames' size
  fx_pilot_size: { value: 0.45, min: 0.05, max: 1.5, step: 0.05 }, // the flamethrower's pilot flame at the nozzle, always lit while it is mounted (metres tall / 2)
  fx_pilot_flicker: { value: 0.25, min: 0, max: 0.8, step: 0.05 }, // how much the pilot flame's size flickers
  fx_glow: { value: 1, min: 0, max: 3, step: 0.05 },              // the soft glow around flames and blasts
  fx_smoke_alpha: { value: 0.62, min: 0.1, max: 1, step: 0.02 },  // how thick a puff of smoke is
  fx_wind_x: { value: 0.7, min: -4, max: 4, step: 0.1 },          // the wind that carries smoke and flames, metres a second
  fx_wind_z: { value: 0.35, min: -4, max: 4, step: 0.1 },
  fx_fire_occlude: { value: 0.35, min: 0, max: 1, step: 0.05 },  // how much a flame dims what is behind it (0: pure glow, washes out on pale ground)
  fx_black_smoke: { value: 0.85, min: 0.1, max: 1, step: 0.02 },  // how thick a fire's black smoke is
  fx_embers: { value: 1, min: 0, max: 4, step: 0.1 },             // sparks from fires and blasts
  fx_bloom: { value: 1, min: 0, max: 3, step: 0.05 },             // the glow of what is brighter than white: fire, blasts, muzzle flashes (iteration 94, js/post.js; 0: off)
  fx_bloom_threshold: { value: 1, min: 0.5, max: 4, step: 0.05 }, // how bright a pixel must be to glow
  // iteration 192 (the director: "è difficile vedere i colpi propri e dei nemici"): tracers as glowing rods, rounds that glow
  fx_tracer_life: { value: 0.24, min: 0.08, max: 0.8, step: 0.02 }, // seconds a tracer is on screen (its head flies the path in the first half)
  fx_tracer_len: { value: 0.22, min: 0.05, max: 0.7, step: 0.01 },  // the glowing streak's length, share of the path (at least fx_tracer_min_m)
  fx_tracer_min_m: { value: 1.4, min: 0.2, max: 6, step: 0.1 },     // the streak's shortest length, metres
  fx_tracer_px: { value: 3.5, min: 1, max: 10, step: 0.5 },         // the glow's width in pixels at any zoom (the white-hot core is 35 % of it)
  fx_tracer_hdr: { value: 2.6, min: 1, max: 6, step: 0.1 },         // how much brighter than white a tracer burns (it blooms)
  fx_round_glow: { value: 2.4, min: 1, max: 6, step: 0.1 },         // the same for a shell's body and its streak
  fx_round_px: { value: 5, min: 1, max: 14, step: 0.5 },            // a shell's streak never thinner than this, pixels
  fx_bullet_puff: { value: 0.75, min: 0, max: 1, step: 0.05 },      // chance a bullet that strikes the ground or a wall throws a puff of that material (stone sparks)
  fx_he_ring: { value: 1, min: 0, max: 2, step: 0.1 },              // the dust ring a high-explosive burst throws along the ground, times its blast radius (0: none)
  fx_rocket_smoke: { value: 1.8, min: 0.3, max: 5, step: 0.1 },     // seconds a rocket's smoke trail lingers
  fx_flip: { value: 1, min: 0, max: 1, step: 1 },                 // fire, smoke and the napalm stream from fluid simulations baked in Blender (iteration 94, js/fxfire.js); 0: the sprites
  fx_fire_hdr: { value: 6, min: 0.5, max: 12, step: 0.1 },       // how much brighter than white the fire's core burns (it blooms)
  fx_flip_fps: { value: 24, min: 8, max: 48, step: 1 },          // frames a second the baked fire plays at
  fx_fire_cluster: { value: 3, min: 1, max: 8, step: 0.5 },      // fires closer than this (metres) are drawn as one blaze
  fx_water: { value: 1, min: 0, max: 3, step: 0.1 },              // spray and foam (iteration 92): shells and bullets in the water, hulls in a river (0: none)
  fx_napalm_drops: { value: 12, min: 1, max: 30, step: 1 },        // drops of burning liquid the flamethrower throws each pulse
  fx_napalm_speed: { value: 20, min: 6, max: 50, step: 1 },       // their speed out of the nozzle, metres a second (the arc follows)
  fx_napalm_g: { value: 9.8, min: 1, max: 20, step: 0.2 },        // the gravity that bends the stream down
  fx_napalm_pools: { value: 160, min: 0, max: 600, step: 10 },    // burning pools on the ground at most
  fx_napalm_pool_s: { value: 5, min: 0.5, max: 20, step: 0.5 },   // seconds a pool burns (on water it floats and drifts with the wind)
  fire_light: { value: 30, min: 0, max: 120, step: 0.5 },           // the flickering light a fire or a blast throws on the ground
  fire_inc_r: { value: 0.9, min: 0.5, max: 4, step: 0.1 },        // reach of an incendiary's flames, times its blast radius

  // ---- Directional armour, hull turning and arcs of fire (js/systems/combat.js, js/systems/entities.js, js/systems/units.js) ----
  armor_front: { value: 0.5, min: 0.1, max: 2, step: 0.05 },
  armor_side: { value: 1, min: 0.1, max: 3, step: 0.05 },
  armor_rear: { value: 1.7, min: 0.1, max: 4, step: 0.05 },
  armor_top: { value: 1.4, min: 0.1, max: 4, step: 0.05 },      // mortar rounds and plunging hits
  armor_front_arc: { value: 45, min: 10, max: 80, step: 5 },    // half-angle of the front face, degrees
  armor_rear_arc: { value: 45, min: 10, max: 80, step: 5 },     // half-angle of the rear face, degrees
  // iteration 193 (design/armour-model.md; the director: "Approvo, (b), ma voglio provare il nuovo sistema di danni in JS"):
  // one armour rule for every vehicle, ours too (js/armour.js): plates with a slope, the angle, ricochets, components
  arm_scale: { value: 1, min: 0.3, max: 3, step: 0.05 },           // every plate's thickness, x
  arm_pen_var: { value: 0.08, min: 0, max: 0.3, step: 0.01 },      // a round's penetration varies this much shot to shot, ±
  arm_norm_ap: { value: 5, min: 0, max: 15, step: 1 },             // degrees a piercing round straightens as it bites the plate
  arm_ric_ap: { value: 70, min: 40, max: 89, step: 1 },            // impact angle (from the plate's normal) a piercing round glances off at
  arm_ric_heat: { value: 80, min: 40, max: 89, step: 1 },          // the same for a shaped charge (its fuze fails)
  arm_nopen_ap: { value: 0.05, min: 0, max: 0.5, step: 0.01 },     // damage share of a piercing round that did not get through
  arm_nopen_heat: { value: 0.08, min: 0, max: 0.5, step: 0.01 },
  arm_he_k: { value: 0.3, min: 0, max: 1, step: 0.05 },            // blast on a plate it cannot break: this share times its bite over the plate
  arm_graze: { value: 0.05, min: 0, max: 0.3, step: 0.01 },        // the least share any hit does, bullets on our tank too (the director chose "(b)")
  arm_crit: { value: 0.4, min: 0, max: 1, step: 0.05 },            // chance a round that got through breaks a component (times how cleanly)
  arm_ext_ap: { value: 0.15, min: 0, max: 1, step: 0.05 },         // chance a piercing round that did not get through breaks a track or the gun
  arm_ext_he: { value: 0.3, min: 0, max: 1, step: 0.05 },          // the same for a blast on the plate
  arm_track_fix_s: { value: 20, min: 3, max: 90, step: 1 },        // seconds to put a broken track back on
  arm_gun_jam_s: { value: 10, min: 2, max: 60, step: 1 },          // seconds a hit gun stays jammed
  arm_engine_k: { value: 0.4, min: 0.1, max: 1, step: 0.05 },      // speed share with a damaged engine
  arm_engine_fire: { value: 0.25, min: 0, max: 1, step: 0.05 },    // chance a hit engine catches fire
  arm_fuel_fire: { value: 0.6, min: 0, max: 1, step: 0.05 },       // the same for the fuel tank
  arm_burn_s: { value: 8, min: 1, max: 30, step: 1 },              // seconds a vehicle burns
  arm_burn_dps: { value: 6, min: 0, max: 40, step: 1 },            // damage a second while it burns
  arm_ammo_boom: { value: 0.2, min: 0, max: 1, step: 0.05 },       // chance a hit on the ammunition blows the vehicle up
  arm_ammo_boom_own: { value: 0.05, min: 0, max: 1, step: 0.01 },  // the same on our tank (its racks are wet stowed)
  arm_crew_k: { value: 0.6, min: 0.1, max: 1, step: 0.05 },        // a wounded crewman does his job this well
  // iteration 195 (the director: "il sistema di danni a zone separate per il carro del giocatore è punitivo e non divertente",
  // road B): our tank's components are gentler and always on show (the STATO CARRO panel); the Horde's vehicles keep the full rule
  arm_own_ext: { value: 0, min: 0, max: 1, step: 1 },              // 1: a round that does not get through can still break our tracks or gun (0: only one that does)
  arm_own_track_k: { value: 0.4, min: 0, max: 1, step: 0.05 },     // our speed share with a broken track (the Horde's vehicles stop: 0)
  arm_own_track_fix_s: { value: 8, min: 2, max: 60, step: 1 },      // seconds our crew takes to put a track back on
  arm_own_gun_jam_s: { value: 5, min: 1, max: 30, step: 1 },        // seconds our gun stays jammed after a hit
  arm_own_wreck: { value: 0, min: 0, max: 1, step: 1 },             // 1: our engine and gun can be wrecked for good (0: a hit only damages or jams them)
  arm_std_mm: { value: 8, min: 0, max: 40, step: 1 },              // mm each standard armour level adds to our tank's faces (rear half)
  arm_blade_mm: { value: 25, min: 0, max: 100, step: 5 },          // the dozer blade on the hull's front
  arm_skirt_heat: { value: 60, min: 0, max: 200, step: 5 },        // the skirts against a shaped charge (it goes off early)
  arm_skirt_ke: { value: 8, min: 0, max: 50, step: 1 },            // the skirts against everything else
  arm_era_heat: { value: 200, min: 0, max: 400, step: 10 },        // a reactive block against a shaped charge
  arm_era_ke: { value: 20, min: 0, max: 100, step: 5 },            // and against a piercing round
  pen_r_gun: { value: 75, min: 0, max: 300, step: 5 },             // the raiders' tank gun fires a piercing round at vehicles
  // ---- The Horde's band AI (iteration 194, js/systems/bandai.js, design/enemy-ai.md sections 4-9) ----
  ai_band: { value: 1, min: 0, max: 1, step: 1 },                  // 1 = the bands see, hear, remember, fix and flank (design/enemy-ai.md); 0 = the old rules
  ai_sight: { value: 32, min: 10, max: 80, step: 1 },              // a raider on foot sees this far, whatever his weapon reaches (+2 m a rank)
  ai_sniper_sight: { value: 55, min: 20, max: 100, step: 1 },      // a sniper
  ai_veh_sight: { value: 38, min: 10, max: 100, step: 1 },         // a vehicle's crew
  ai_high_max: { value: 12, min: 0, max: 30, step: 1 },            // at most this many metres more from above
  ai_fov_deg: { value: 140, min: 60, max: 360, step: 10 },         // the cone a calm or suspicious band watches (all round once it fights)
  ai_notice_k: { value: 0.65, min: 0.3, max: 1, step: 0.05 },      // a quiet foe (slow tank, still scout, crawling man) is noticed within this share of the sight; beyond, only a suspicion
  ai_hear_gun: { value: 90, min: 0, max: 200, step: 5 },           // a cannon shot is heard this far
  ai_hear_gun_err: { value: 12, min: 0, max: 40, step: 1 },        // at a point off by up to this
  ai_hear_mg: { value: 55, min: 0, max: 150, step: 5 },            // a machine gun
  ai_hear_mg_err: { value: 8, min: 0, max: 40, step: 1 },
  ai_hear_engine: { value: 35, min: 0, max: 100, step: 5 },        // the tank's engine at a fast pace
  ai_hear_engine_err: { value: 6, min: 0, max: 40, step: 1 },
  ai_hit_err: { value: 12, min: 0, max: 40, step: 1 },             // a man hit by a foe nobody in the band sees: they fight, but guess where from by this much
  ai_engage_k: { value: 0.9, min: 0.5, max: 1, step: 0.05 },       // a band opens fire within this share of its weapon's range
  ai_sus_s: { value: 10, min: 2, max: 40, step: 1 },               // seconds a suspicious band looks before it calms down
  ai_lose_s: { value: 8, min: 2, max: 30, step: 1 },               // seconds unseen before the band starts searching
  ai_search_s: { value: 20, min: 5, max: 60, step: 1 },            // seconds it searches before the whole band goes back
  ai_leash_camp: { value: 30, min: 5, max: 80, step: 1 },          // how far each kind of band follows from its anchor (one table)
  ai_leash_fort: { value: 15, min: 5, max: 60, step: 1 },
  ai_leash_ambush: { value: 18, min: 5, max: 60, step: 1 },
  ai_leash_patrol: { value: 40, min: 5, max: 100, step: 1 },       // from the nearest point of its round (hunts and reinforcements: none)
  ai_hunt_rumor_s: { value: 15, min: 5, max: 60, step: 1 },        // a hunt with no report gets a rumour of the tank every this many seconds
  ai_hunt_err: { value: 25, min: 0, max: 80, step: 1 },            // off by up to this
  ai_report_s: { value: 30, min: 5, max: 120, step: 5 },           // a report on the Horde's board is good this long
  ai_fix_wait_s: { value: 6, min: 1, max: 20, step: 0.5 },         // the manoeuvre leaves when the target is suppressed, or after this
  ai_suppress_s: { value: 14, min: 3, max: 40, step: 1 },          // the fire base fires blind on the last known point at most this long
  ai_flank_tries: { value: 4, min: 2, max: 8, step: 1 },           // flank points tried each side, on the arc 70-130 degrees from the front
  ai_flank_w_cov: { value: 1.5, min: 0, max: 5, step: 0.1 },       // a flank point's score: its cover,
  ai_flank_w_len: { value: 0.5, min: 0, max: 5, step: 0.1 },       // the walk (per 20 m),
  ai_flank_w_ang: { value: 1.2, min: 0, max: 5, step: 0.1 },       // the angle off the target's front,
  ai_flank_w_ally: { value: 2, min: 0, max: 5, step: 0.1 },        // and another band's flank point near it
  ai_flank_min: { value: -0.3, min: -2, max: 3, step: 0.1 },       // no point scores this: no flanking, the band pins
  ai_tgt_hull_k: { value: 4, min: 1, max: 10, step: 0.5 },         // a band's rifle or machine gun picks a hull it cannot hurt this x later (section 4.3)
  ai_tgt_open_k: { value: 0.7, min: 0.3, max: 1, step: 0.05 },     // and a man moving in the open this x sooner
  ai_flank_go_s: { value: 25, min: 5, max: 60, step: 1 },          // the manoeuvre's walk, at most; then it fires from where it is
  ai_mor_shaken: { value: 50, min: 0, max: 100, step: 1 },         // band morale (the living, the leader counting twice) under this: no flanking
  ai_mor_retreat: { value: 30, min: 0, max: 100, step: 1 },        // under this: back to the rally point
  ai_mor_rout: { value: 15, min: 0, max: 100, step: 1 },           // under this: it breaks and runs
  ai_regroup_s: { value: 15, min: 3, max: 60, step: 1 },           // at the rally point this long without a hit: it regroups and defends there
  ai_chain_r: { value: 25, min: 0, max: 60, step: 1 },             // a routed band within this takes heart from the bands near it
  ai_chain_mor: { value: 10, min: 0, max: 40, step: 1 },           // this much
  ai_chain_cd: { value: 10, min: 1, max: 60, step: 1 },            // at most every this many seconds a band
  sup_near: { value: 1.5, min: 0.5, max: 4, step: 0.1 },           // the suppression meter (0-100, both sides): a round passing within this of a man, or hitting him, adds
  sup_rifle: { value: 4, min: 0, max: 30, step: 1 },               // a rifle round
  sup_mg: { value: 7, min: 0, max: 30, step: 1 },                  // a machine-gun round
  sup_frag: { value: 25, min: 0, max: 100, step: 1 },              // a grenade, rocket or mortar, x how near
  sup_cannon: { value: 40, min: 0, max: 100, step: 1 },            // a cannon shell, x how near
  sup_fire: { value: 10, min: 0, max: 40, step: 1 },               // each second beside a fire
  sup_cover_heavy: { value: 0.5, min: 0, max: 1, step: 0.05 },     // heavy cover keeps this share
  sup_cover_light: { value: 0.75, min: 0, max: 1, step: 0.05 },    // light cover
  sup_rank_k: { value: 0.1, min: 0, max: 0.3, step: 0.01 },        // less a rank
  sup_recover: { value: 12, min: 1, max: 50, step: 1 },            // points a second back down,
  sup_recover_after: { value: 1.5, min: 0, max: 5, step: 0.1 },    // after this long without a round
  sup_soppresso: { value: 35, min: 5, max: 95, step: 1 },          // suppressed: worse aim and pace, he seeks cover
  sup_inchiodato: { value: 75, min: 10, max: 100, step: 1 },       // pinned: down, he does not move (but crawls to cover), fires only close
  sup_pin_fire: { value: 10, min: 0, max: 30, step: 1 },           // the metres within which a pinned man still fires
  sup_pin_mor: { value: 5, min: 0, max: 20, step: 0.5 },           // morale lost each second pinned
  hull_turn_boss: { value: 22, min: 5, max: 120, step: 1 },     // deg/s a still hull turns to face its enemy
  hull_turn_technical: { value: 80, min: 5, max: 200, step: 5 },
  hull_turn_enemy: { value: 90, min: 5, max: 300, step: 5 },      // the Horde's other vehicles (bikes and buggies turn on the spot, tanks slowly: see enemies.js)
  hull_turn_jeep: { value: 130, min: 5, max: 300, step: 5 },
  hull_turn_ltank: { value: 45, min: 5, max: 200, step: 5 },
  hull_turn_td: { value: 40, min: 5, max: 200, step: 5 },
  hull_turn_htrack: { value: 80, min: 5, max: 300, step: 5 },
  mg_arc: { value: 40, min: 10, max: 180, step: 5 },           // half-angle, degrees
  mg_turn: { value: 70, min: 10, max: 360, step: 5 },          // deg/s

  // ---- The Horde: enemies (js/systems/horde.js, js/content/base/raiders.js, js/content/base/enemies.js) ----
  cap_r: { value: 9, min: 4, max: 20, step: 0.5 },                // iteration 119: the ring round a camp's centre our infantry must hold to take it
  cap_time: { value: 20, min: 3, max: 90, step: 1 },              // seconds one soldier takes to capture a camp nobody contests
  cap_per_man: { value: 0.25, min: 0, max: 1, step: 0.05 },       // each soldier more: this much faster
  cap_max_k: { value: 2, min: 1, max: 4, step: 0.1 },             // but at most this many times
  cap_decay: { value: 0.5, min: 0, max: 2, step: 0.05 },          // the bar going back with nobody of ours in the ring, x the capture speed
  cap_tick: { value: 0.25, min: 0.05, max: 1, step: 0.05 },       // seconds between capture checks
  camp_destroy_frac: { value: 0.45, min: 0.1, max: 0.9, step: 0.05 }, // share of the bunker's walls below which the camp is destroyed
  camp_cap_k: { value: 1.5, min: 0.5, max: 3, step: 0.05 },       // the camp's bonus when captured, x (and a crate more likely)
  camp_destroy_k: { value: 0.6, min: 0, max: 2, step: 0.05 },     // when destroyed, x (no crate: the stores burn)
  camp_men_k: { value: 1.3, min: 0.5, max: 3, step: 0.1 },       // raiders in a camp, times the old count
  bomb_damage: { value: 120, min: 20, max: 400, step: 10 },      // a bomber's charge
  bomber_speed: { value: 1.5, min: 0.5, max: 3, step: 0.1 },     // bombers run (times the infantry speed)
  dog_speed: { value: 2.0, min: 0.5, max: 4, step: 0.1 },        // war dogs (times the infantry speed)
  dog_damage: { value: 9, min: 1, max: 60, step: 1 },            // a bite
  flame_damage: { value: 11, min: 1, max: 60, step: 1 },         // a flamethrower's burst (each 0.3 s)
  bike_hp: { value: 50, min: 10, max: 300, step: 10 },
  bike_speed: { value: 11, min: 2, max: 20, step: 0.5 },
  rider_throw_delay: { value: 0.55, min: 0, max: 1.5, step: 0.05 }, // iteration 186: from the rider's throw starting (throw_l) to the bottle leaving his left hand
  buggy_hp: { value: 80, min: 10, max: 400, step: 10 },
  buggy_speed: { value: 10, min: 2, max: 20, step: 0.5 },
  truck_hp: { value: 240, min: 50, max: 900, step: 10 },
  truck_speed: { value: 6.5, min: 1, max: 15, step: 0.5 },
  truck_unload: { value: 26, min: 6, max: 60, step: 1 },          // how near the fight an armoured truck drops its men
  rtank_hp: { value: 340, min: 50, max: 1500, step: 10 },          // the raiders' scrap tank
  rtank_speed: { value: 4, min: 1, max: 12, step: 0.5 },
  spg_hp: { value: 220, min: 50, max: 1000, step: 10 },            // the self-propelled gun
  spg_range: { value: 95, min: 30, max: 160, step: 5 },
  spg_damage: { value: 70, min: 10, max: 300, step: 5 },
  spg_reload: { value: 9, min: 2, max: 30, step: 0.5 },
  spg_scatter: { value: 5, min: 0, max: 15, step: 0.5 },
  depot_hp: { value: 400, min: 50, max: 2000, step: 10 },          // a fuel depot to blow up
  raider_hp: { value: 26, min: 5, max: 150, step: 1 },
  raider_sight: { value: 30, min: 10, max: 80, step: 1 },
  raider_acc: { value: 0.4, min: 0.05, max: 1, step: 0.05 },
  rpg_range: { value: 24, min: 5, max: 60, step: 1 },
  rpg_damage: { value: 70, min: 5, max: 300, step: 5 },
  rpg_rate: { value: 6, min: 1, max: 20, step: 0.5 },
  rpg_speed: { value: 26, min: 5, max: 80, step: 1 },
  technical_hp: { value: 120, min: 20, max: 600, step: 10 },
  technical_speed: { value: 8.5, min: 1, max: 20, step: 0.5 },
  boss_hp: { value: 900, min: 100, max: 4000, step: 50 },
  boss_damage: { value: 85, min: 10, max: 400, step: 5 },
  boss_reload: { value: 4.5, min: 1, max: 15, step: 0.5 },
  boss_turret_speed: { value: 24, min: 5, max: 120, step: 1 },
  tier_scale: { value: 0.25, min: 0, max: 1, step: 0.05 },      // extra hp and numbers per camp tier

  // ---- Tactics: how squads and raiders move under fire (js/tactics.js, js/systems/unitstep.js) ----
  smart_raiders: { value: 1, min: 0, max: 1, step: 1 },         // 1 = raider groups pin, flank, use buildings, call help and fall back
  bounding: { value: 1, min: 0, max: 1, step: 1 },              // 1 = squads ordered to move under fire advance in bounds, half covering
  cover_rethink: { value: 3, min: 1, max: 8, step: 0.5 },       // seconds between a unit's looks for a better position
  cover_margin: { value: 4, min: 0, max: 15, step: 1 },         // how much better a spot must score before a unit moves to it
  ai_exp_k: { value: 0.1, min: 0, max: 0.2, step: 0.01 },         // per level (0-9): how much sooner and readier a soldier repositions (iteration 66)
  ai_high_k: { value: 0.25, min: 0, max: 1, step: 0.05 },         // per level: how much he wants height
  ai_sense_cd: { value: 20, min: 2, max: 120, step: 1 },          // seconds between a squad's own decisions (a building, a retreat)
  ai_retreat_alive: { value: 0.5, min: 0, max: 1, step: 0.05 },   // share of the squad left, hurt, that makes it fall back
  ai_retreat_odds: { value: 2.5, min: 1, max: 6, step: 0.5 },     // or enemies near it (vehicles x3) per soldier
  ai_bld_level: { value: 4, min: 0, max: 9, step: 1 },            // squad level that takes buildings on its own
  ai_bld_range: { value: 14, min: 4, max: 40, step: 1 },          // how far it looks for one
  flank_share: { value: 0.5, min: 0, max: 0.6, step: 0.02 },   // share of a raider group's riflemen sent round the flank
  flank_dist: { value: 16, min: 8, max: 30, step: 1 },          // how far to the side of the target the flankers go
  task_time: { value: 40, min: 10, max: 120, step: 5 },          // seconds a soldier keeps at a task the player gave before giving up (iteration 71)
  smoke_throw: { value: 22, min: 8, max: 40, step: 1 },           // how far a soldier throws a smoke grenade
  smoke_nade_r: { value: 4.5, min: 2, max: 10, step: 0.5 },       // the smoke cloud's radius
  smoke_nade_time: { value: 25, min: 4, max: 60, step: 1 },       // seconds the smoke lasts
  squad_smokes: { value: 2, min: 0, max: 6, step: 1 },            // smoke grenades each squad has per sector
  retreat_speed: { value: 1.25, min: 1, max: 1.8, step: 0.05 }, // falling back on the tank, the soldiers run this much faster (iteration 70)
  watch_arc: { value: 90, min: 30, max: 180, step: 5 },          // degrees of the sector a watching squad covers
  drag_px: { value: 22, min: 8, max: 60, step: 2 },             // iteration 131: pixels the mouse must go with the right button down before it is a drag (a hurried click stays a click)
  rel_grace: { value: 0.12, min: 0, max: 0.5, step: 0.01 },      // iteration 135: seconds a released right button must stay up before the order goes (a bouncing button pressed again within it carries on the drag)
  bld_snap: { value: 0.75, min: 0, max: 3, step: 0.25 },          // metres before a building's box along the mouse ray that still count as the building
  bld_roof: { value: 4, min: 0, max: 8, step: 0.5 },             // metres over a building's walls its roof may rise (the silhouette a click on it hits)
  bld_fire_h: { value: 1.5, min: 0.5, max: 4, step: 0.25 },        // height over a building's floor its men fire from: where a building's order arrow and cone sit
  bld_facade_out: { value: 0.6, min: 0, max: 2, step: 0.1 },      // how far outside the wall a building's sector starts (clear of its own walls)
  sight_step: { value: 0.5, min: 0.25, max: 2, step: 0.25 },      // iteration 132: metres between the steps along each ray of a painted sight
  sight_cell: { value: 0.5, min: 0.25, max: 2, step: 0.25 },      // the side of a painted square of ground or roof
  sight_rays: { value: 160, min: 16, max: 400, step: 8 },         // at most this many rays from each eye over the arc
  sight_redraw: { value: 0.12, min: 0.03, max: 1, step: 0.01 },   // seconds between two workings-out of a sight while it changes
  sight_alpha: { value: 0.55, min: 0.05, max: 1, step: 0.01 },    // how strong the paint is near the eye (it fades to a third at the reach)
  eye_h: { value: 1.5, min: 0.5, max: 2.5, step: 0.1 },           // a man's eye over what he stands on
  hpref_sniper: { value: 30, min: 0, max: 60, step: 1 },          // iteration 132: the height (m) each trade wants in a building: the sniper as high as he can
  hpref_at: { value: 4.5, min: 0, max: 20, step: 0.5 },           // the anti-tank a storey or two up, over a hull's thin roof
  hpref_mg: { value: 1.5, min: 0, max: 20, step: 0.5 },           // the machine gunner low, for grazing fire
  hpref_rifle: { value: 3, min: 0, max: 20, step: 0.5 },          // the rest (rifles, scouts, recruits, the radio)
  hpref_medic: { value: 0, min: 0, max: 20, step: 0.5 },          // the medic and the engineer on the ground floor, by the door
  hpref_eng: { value: 0, min: 0, max: 20, step: 0.5 },
  h_off: { value: 0.5, min: 0, max: 3, step: 0.05 },              // score lost for each metre away from that height
  h_steep: { value: 0.5, min: 0.1, max: 2, step: 0.05 },          // never higher than this times the distance to the enemy (he would be under the sill)
  turn_r: { value: 4, min: 1, max: 10, step: 0.5 },              // iteration 128: a bearing dragged within this of the squad turns it in place
  at_flank_ang: { value: 120, min: 60, max: 180, step: 5 },       // where our anti-tank soldier goes round a hull: degrees off its front (180: dead astern)
  foe_q_up: { value: 0.25, min: 0, max: 0.6, step: 0.05 },        // iteration 127: chance a group is one quality above its tier (doctrine.js)
  foe_q_down: { value: 0.25, min: 0, max: 0.6, step: 0.05 },      // and one below
  lead_hp: { value: 1.3, min: 1, max: 2.5, step: 0.1 },           // a squad leader's health, times a man's
  lead_mor: { value: 40, min: 0, max: 100, step: 5 },             // morale his men lose when he falls (x1.6 rabble, x1 raiders, x0.7 militia, x0.4 veterans, x0.25 elite)
  lead_repl_3: { value: 12, min: 2, max: 60, step: 1 },           // seconds before the militia name a new leader
  lead_repl_4: { value: 6, min: 2, max: 60, step: 1 },            // the veterans
  lead_repl_5: { value: 3, min: 1, max: 60, step: 1 },            // the elite
  bound_time: { value: 5, min: 2, max: 15, step: 0.5 },           // fire and movement: seconds each half moves while the other fires
  q1_scatter: { value: 0.3, min: 0.1, max: 0.8, step: 0.05 },     // the share of a rabble band lost before it scatters
  q5_band: { value: 0.6, min: 0.3, max: 1, step: 0.05 },          // the elite's fighting distance, times the others': close enough to throw grenades
  foe_nade_cd: { value: 9, min: 3, max: 30, step: 1 },            // seconds between an elite rifleman's grenades
  ai_foe_rocket_men: { value: 2.5, min: 1, max: 6, step: 0.5 },   // iteration 125: a raider rocket man keeps his rockets for hulls: men this x later
  friendly_fire: { value: 0, min: 0, max: 1, step: 1 },           // iteration 170 (the director: "togli il fuoco amico, è fin troppo punitivo"): 0 = nobody is hurt by his own side (rounds, blasts, fire, the salvo's back-blast) and nobody holds fire for a friend in the line; 1 = iteration 125's friendly fire
  rocket_clear_end: { value: 2, min: 0, max: 6, step: 0.5 },     // iteration 170: a man's rocket is launched only when its path is clear to within this of the target
  rocket_window: { value: 6, min: 0, max: 20, step: 1 },           // iteration 170: in a building, the score of a window the rocket goes out of (against the height he likes, 1 a metre off)
  rocket_block_say: { value: 15, min: 3, max: 60, step: 1 },       // iteration 170: seconds between two radio calls of a rocket man with no shot
  ff_safe: { value: 2.5, min: 0, max: 6, step: 0.5 },              // friendly fire: nobody within this of the shooter is hit by his round or blocks him
  ff_lane: { value: 0.6, min: 0.2, max: 1.5, step: 0.05 },         // half-width of a man in a round's way
  ff_stray: { value: 0.35, min: 0, max: 1, step: 0.05 },           // chance a missed round hits the first man in its way
  order_walk_max: { value: 40, min: 10, max: 120, step: 5 },       // seconds a squad may take to board or go into a building before it gives up
  ai_min_hurt: { value: 0.05, min: 0, max: 0.5, step: 0.01 },    // iteration 124: our soldiers ignore a hull their rounds hurt less than this share
  ai_threat_k: { value: 0.5, min: 0.1, max: 1, step: 0.05 },      // a machine gunner, rocketeer, sniper, mortar, flamer or bomber: this x his distance², sooner
  ai_sniper_inf_k: { value: 0.5, min: 0.1, max: 1, step: 0.05 },  // a sniper's pick of men over hulls
  ai_light_veh_k: { value: 2, min: 1, max: 6, step: 0.5 },        // a light hull rifles only dent: later (more the thicker)
  ai_broken_k: { value: 2.5, min: 1, max: 6, step: 0.5 },         // a man running away: later
  sector_arc_sniper: { value: 50, min: 15, max: 120, step: 5 }, // iteration 121: degrees of a sniper squad's sector (sectors.js)
  veh_reverse_d: { value: 0, min: 0, max: 40, step: 1 },        // iteration 122: a vehicle told to face the other way backs up only this last stretch (0: never, it turns once there)
  veh_unwedge: { value: 1.5, min: 0.3, max: 4, step: 0.1 },      // iteration 122: how far a hull wedged both ways may ease off the wall
  veh_corner_r: { value: 2, min: 0.5, max: 5, step: 0.5 },      // iteration 122: how wide a berth the new way gives a corner the hull could not turn at
  veh_pivot_wait: { value: 1.2, min: 0.3, max: 5, step: 0.1 },   // seconds a pivot blocked by a wall waits before backing out for a new way
  cover_tight_r: { value: 3, min: 1, max: 6, step: 0.5 },        // iteration 122: a dragged order looks for cover only this near the point
  cover_tight_ahead: { value: 1, min: 0, max: 4, step: 0.5 },    // and never more than this past it along the arrow
  sector_close: { value: 10, min: 0, max: 30, step: 1 },          // an enemy this close is answered even outside the sector
  supp_area_r: { value: 5, min: 2, max: 12, step: 0.5 },          // metres round the arrow's tip a suppressed sector pins down
  watch_acc: { value: 1.15, min: 1, max: 1.6, step: 0.05 },      // aim of a squad set in its sector
  watch_draw: { value: 20, min: 8, max: 40, step: 1 },            // metres of the sector's fan drawn on the ground
  form_gap: { value: 1.8, min: 1, max: 4, step: 0.1 },          // metres between soldiers in a formation (iteration 68)
  form_veh_gap: { value: 5, min: 3, max: 10, step: 0.5 },       // metres between a squad's vehicles in a formation
  form_sq_gap: { value: 9, min: 5, max: 18, step: 1 },          // metres between the squads following the tank in its formation
  form_lead: { value: 1.8, min: 0, max: 4, step: 0.2 },         // the march slots are set this far ahead of the leader, so the men keep pace with him
  form_radio_k: { value: 0.55, min: 0.3, max: 0.9, step: 0.05 }, // the tank's formation fits within this share of the radio's reach
  form_catch_d: { value: 8, min: 3, max: 20, step: 1 },         // a following unit this far from its slot in the tank's formation hurries
  form_catch_speed: { value: 1.3, min: 1, max: 1.8, step: 0.05 }, // how much it hurries
  form_join: { value: 7, min: 2, max: 15, step: 1 },            // the leader this close to the end: the formation breaks and each goes to his place
  form_lead_speed: { value: 0.85, min: 0.5, max: 1, step: 0.05 }, // the leader of a formation walks this much slower, so his men keep up
  form_wait_lag: { value: 3, min: 1, max: 8, step: 0.5 },       // a man this far behind his slot makes the leader wait
  form_wait_speed: { value: 0.4, min: 0.1, max: 1, step: 0.05 }, // the leader's pace while he waits
  form_col_speed: { value: 1.1, min: 1, max: 1.4, step: 0.05 }, // a column on the march moves this much faster
  form_line_acc: { value: 1.1, min: 1, max: 1.5, step: 0.05 },  // a line's aim at targets ahead of it
  form_line_flank: { value: 1.15, min: 1, max: 1.6, step: 0.05 }, // damage a line takes from the flank or back
  form_wedge_acc: { value: 1.05, min: 1, max: 1.3, step: 0.05 }, // a wedge's or an echelon's aim
  // iteration 183: the squad as one body. On a move order the leader walks the one path; the others keep a wedge round
  // him where the ground is open and file along his steps where it is not (a gap, a door, a ledge), then each takes
  // his own cover at the end. Only for a squad with no formation of its own (Libera).
  squad_body: { value: 1, min: 0, max: 1, step: 1 },            // 0: each man his own path, as before
  body_file_gap: { value: 1.4, min: 0.8, max: 3, step: 0.1 },   // metres between men filing along the leader's steps
  body_step_h: { value: 1.1, min: 0.5, max: 2, step: 0.1 },     // a rise this high between the leader and a slot: not open, file instead
  // iteration 183: Seguimi as an escort. Each following squad has its post round the tank (front left, front right,
  // rear, left flank, right flank), turned with the hull; once the tank has stood escort_settle seconds they take the
  // cover nearest their post, facing the threat or the gun. Only with the tank's formation on Libera.
  escort_posts: { value: 1, min: 0, max: 1, step: 1 },          // 0: the old loose ring behind the tank
  escort_off: { value: 2.4, min: 1, max: 6, step: 0.2 },        // metres from the hull's edge to a post
  escort_gap: { value: 1.5, min: 0.8, max: 3, step: 0.1 },      // metres between the men at a post
  escort_stack: { value: 3.4, min: 2, max: 8, step: 0.2 },     // iteration 184: a second squad on the same post stands this much further out
  escort_cover_r: { value: 6, min: 2, max: 12, step: 0.5 },     // the cover looked for this far from the post
  escort_settle: { value: 1.2, min: 0.3, max: 4, step: 0.1 },   // seconds the tank stands before they go to cover
  // iteration 183: cover read from afar. A shield over each squad (the cover most of its men have against the nearest
  // enemy seen, a tick toward him); in orders mode one per man, by his icon. A shield whose cover just crumbled blinks.
  cover_shields: { value: 1, min: 0, max: 1, step: 1 },
  veh_cover_reach: { value: 2.2, min: 1, max: 4, step: 0.1 },  // a man this far past a vehicle's radius, with it between him and the shooter, is in heavy cover (was 1.5)
  cover_blink: { value: 2.5, min: 0.5, max: 6, step: 0.5 },     // seconds a shield blinks after its cover crumbles
  foe_band: { value: 0.75, min: 0.3, max: 1, step: 0.05 },      // raiders on foot hold at this share of their weapon's range (iteration 67)
  foe_cover_r: { value: 9, min: 3, max: 14, step: 1 },          // how far round a raider looks for cover
  foe_high_k: { value: 0.8, min: 0, max: 3, step: 0.1 },        // score a raider gives each metre of height
  foe_bld_range: { value: 18, min: 0, max: 30, step: 1 },       // a raider takes a free building with its door this close
  foe_veh_band: { value: 0.7, min: 0.3, max: 1, step: 0.05 },   // an enemy vehicle stops at this share of its gun's range once it sees its target
  reinforce_loss: { value: 0.3, min: 0.1, max: 0.9, step: 0.05 }, // losses at which a raider group calls the nearest calm group
  reinforce_range: { value: 90, min: 20, max: 200, step: 5 },   // how far that call reaches
  retreat_loss: { value: 0.6, min: 0.3, max: 1, step: 0.05 },   // losses at which a raider group falls back
  retreat_time: { value: 20, min: 5, max: 60, step: 1 },        // seconds a beaten group stays back before fighting on
  circle_radius: { value: 18, min: 8, max: 35, step: 1 },       // the distance technicals circle their target at
  leash: { value: 22, min: 5, max: 80, step: 1 },               // how far camp raiders chase from home
  // iteration 151 (approved: "posture (guardia preparata, imboscata, pattuglia), ritirata ordinata, rinforzi via radio")
  reinforce_delay: { value: 8, min: 0, max: 30, step: 1 },      // seconds their radioman needs on the radio before help is sent (kill him first and none comes)
  guard_counter: { value: 26, min: 5, max: 60, step: 1 },       // a camp's riflemen leave their posts only when the enemy is this close to the camp's centre
  guard_r: { value: 6, min: 2, max: 15, step: 1 },              // how far round his post a guard looks for cover
  ambush_groups: { value: 2, min: 0, max: 4, step: 1 },         // most ambush groups at the chokepoints in a sector (none in the first sector)
  ambush_leash: { value: 16, min: 6, max: 40, step: 1 },        // how far an ambush group follows from its post
  foe_ambush_kill: { value: 26, min: 8, max: 60, step: 1 },     // a hidden ambush holds its fire until a target is this close
  foe_ambush_seen: { value: 14, min: 4, max: 40, step: 1 },     // until it opens fire an ambush shows only this close (a scout 1.6 times as far)
  // iteration 153 (approved: "ricognizione alleata, carro e fanteria che si proteggono a vicenda, vie di fuga"): js/systems/recon.js
  recon_ahead: { value: 30, min: 10, max: 60, step: 1 },        // metres ahead of the tank a squad on recon goes
  recon_step: { value: 8, min: 3, max: 20, step: 1 },           // the tank moves this far before the recon squad moves on to a new point
  recon_resume: { value: 12, min: 3, max: 40, step: 1 },        // seconds without a contact before the recon squad goes on
  callfire_cd: { value: 15, min: 5, max: 60, step: 1 },         // seconds between one squad's calls for fire
  callfire_keep: { value: 20, min: 5, max: 60, step: 1 },       // seconds the called enemy stays marked
  callfire_k: { value: 0.4, min: 0.1, max: 1, step: 0.05 },     // our others weigh the called enemy as this much nearer
  guard_tank_r: { value: 30, min: 5, max: 60, step: 1 },        // a rocket man this close to the tank...
  guard_rocket_k: { value: 0.25, min: 0.05, max: 1, step: 0.05 }, // ...weighs this much nearer to our infantry: they take him first
  escape_r: { value: 10, min: 3, max: 25, step: 1 },            // a soldier falling back keeps this far round each enemy he sees
  // iteration 152 (approved: "mezzi in scafo coperto, nemici e alleati"): js/systems/hulldown.js
  hd_on: { value: 1, min: 0, max: 1, step: 1 },                 // vehicles look for hull-down spots (0: never)
  hd_taken: { value: 0.5, min: 0.1, max: 1, step: 0.05 },       // share of each hit a hull-down vehicle takes from the side it is covered on
  hd_min: { value: 0.8, min: 0.3, max: 2, step: 0.1 },          // the crest in front rises at least this much above the hull's ground...
  hd_max: { value: 2.2, min: 1, max: 4, step: 0.1 },            // ...and no more than this, so the gun clears it
  hd_gun_h: { value: 2.6, min: 1.5, max: 4, step: 0.1 },        // the gun's height for the check that it still sees its target
  hd_seek: { value: 14, min: 3, max: 25, step: 1 },             // how far a vehicle looks for a hull-down spot (14: half the places have one in reach)
  hd_rethink: { value: 4, min: 1, max: 15, step: 0.5 },         // seconds between its looks

  // ---- Campaign, waves and missions (js/campaign.js, js/content/base/missions.js) ----
  horde_time: { value: 420, min: 30, max: 900, step: 10 },       // seconds on a sector before the Horde's hunters come
  region_sectors: { value: 22, min: 12, max: 36, step: 1 },     // iteration 158: sectors in the campaign's region, besides the start and the army's camp
  front_spare: { value: 3, min: 0, max: 8, step: 1 },           // iteration 158: moves the Horde's front leaves to spare on the shortest way to the army
  front_caught_k: { value: 0.5, min: 0.1, max: 1, step: 0.05 }, // iteration 158: the hunters' clock when the front reached the sector first
  zone_min: { value: 3, min: 1, max: 6, step: 1 },              // iteration 159: sectors a faction's zone grows to at least (one more at random)
  crisis_turns: { value: 2, min: 1, max: 6, step: 1 },          // iteration 159: turns a settlement stays in crisis before it is taken or burnt
  expand_chance: { value: 0.35, min: 0, max: 1, step: 0.05 },   // iteration 159: each turn, a faction of strength 4-5 spreads or raids with this chance
  retreat_chance: { value: 0.3, min: 0, max: 1, step: 0.05 },   // iteration 159: each turn, a faction of strength 1 gives up a border sector with this chance
  thrive_discount: { value: 0.15, min: 0, max: 0.5, step: 0.05 }, // iteration 159: a thriving settlement's prices are this much lower
  front_loss_str: { value: 2, min: 1, max: 5, step: 1 },        // iteration 159: a faction is weaker by one for every this many sectors the front takes from it
  clock_base: { value: 0.25, min: 0, max: 1, step: 0.05 },      // iteration 160: each turn an ambition's clock moves one slice with this chance...
  clock_per_str: { value: 0.08, min: 0, max: 0.3, step: 0.01 }, // ...plus this much for each point of the faction's strength
  toll_k: { value: 0.15, min: 0, max: 0.5, step: 0.05 },        // iteration 160: on the great road held by the merchants, prices this much higher (lower for their friends)
  war_battle: { value: 0.5, min: 0, max: 1, step: 0.05 },       // iteration 160: chance to find the battle already on, in a sector at war next to its foe
  war_hold: { value: 150, min: 30, max: 600, step: 10 },        // iteration 160: seconds to drive the assault off before the settlement falls into crisis
  wave_every: { value: 45, min: 10, max: 180, step: 5 },          // seconds between hunter waves
  wave_size: { value: 4, min: 1, max: 12, step: 1 },              // raiders in the first wave
  wave_grow: { value: 1, min: 0, max: 5, step: 0.5 },             // more raiders each wave
  exit_radius: { value: 10, min: 4, max: 20, step: 1 },           // how close to the exit the tank must be to leave
  hold_time: { value: 120, min: 20, max: 600, step: 10 },        // seconds to hold the spot for the engineers
  hold_radius: { value: 16, min: 6, max: 40, step: 1 },          // the ring the tank must stay in
  hold_wave: { value: 28, min: 8, max: 120, step: 2 },           // seconds between attacks on the held spot
  escort_count: { value: 5, min: 1, max: 12, step: 1 },          // refugees to bring to the exit
  escort_pay: { value: 10, min: 0, max: 100, step: 1 },          // scrap per refugee saved
  warlord_hp: { value: 1.6, min: 1, max: 5, step: 0.1 },         // a warlord vehicle is this much tougher
  npc_radius: { value: 7, min: 3, max: 15, step: 1 },             // how close the tank must come to talk to people
  mission_scrap: { value: 25, min: 0, max: 400, step: 10 },       // scrap for a sector's mission
  final_waves: { value: 6, min: 1, max: 15, step: 1 },            // waves in the last stand (the last brings the Chief)
  final_prep: { value: 60, min: 10, max: 300, step: 5 },          // seconds to set up before the first wave of the last stand
  final_gap: { value: 70, min: 20, max: 200, step: 5 },           // seconds between last-stand waves (sooner once a wave is beaten)
  max_squads: { value: 4, min: 1, max: 9, step: 1 },
  vet_squad_chance: { value: 0.3, min: 0, max: 1, step: 0.05 },   // chance a checkpoint of the 4th offers its squad of veterans (iteration 76: whole squads are rare)
  geo_combo: { value: 0.4, min: 0, max: 1, step: 0.05 },         // chance a sector has a second geography
  cache_bonus: { value: 15, min: 0, max: 200, step: 5 },        // extra scrap in a mission's cache

  // ---- Factions (js/factions.js) ----
  rep_friend: { value: 30, min: 10, max: 80, step: 5 },          // reputation at which a faction is a friend (and minus it, an enemy)
  rep_discount: { value: 0.35, min: 0, max: 0.8, step: 0.05 },   // price change at full reputation (friends pay less, enemies more)
  job_scrap: { value: 45, min: 20, max: 300, step: 10 },         // pay for a faction job (delivery, defence)
  raid_delay: { value: 30, min: 5, max: 120, step: 5 },           // seconds before the raid on the settlers' hamlet
  toll: { value: 40, min: 0, max: 200, step: 5 },                 // the deserters' toll at their checkpoint
  scout_reveal: { value: 60, min: 20, max: 160, step: 5 },        // radius the rats' scouts reveal

  // ---- Economy and barracks (js/systems/economy.js, js/systems/barracks.js, js/systems/units.js) ----
  loot_camp: { value: 0.12, min: 0, max: 1, step: 0.05 },          // chance a cleared camp leaves a hull module
  loot_technical: { value: 0.06, min: 0, max: 1, step: 0.05 },    // chance a destroyed technical leaves one
  loot_wreck: { value: 0.02, min: 0, max: 1, step: 0.05 },         // chance a wreck hides one
  cost_eng: { value: 50, min: 0, max: 300, step: 5 },
  cost_radio: { value: 45, min: 0, max: 300, step: 5 },
  cost_scout: { value: 40, min: 0, max: 300, step: 5 },
  start_scrap: { value: 40, min: 0, max: 2000, step: 10 },
  scrap_infantry: { value: 1, min: 0, max: 100, step: 1 },      // per raider killed
  scrap_vehicle: { value: 8, min: 0, max: 300, step: 5 },
  scrap_camp: { value: 15, min: 0, max: 600, step: 10 },        // bonus per camp cleared (x tier)
  scrap_wreck: { value: 6, min: 0, max: 200, step: 5 },        // per wreck picked up
  repair_cost: { value: 0.5, min: 0, max: 5, step: 0.1 },       // scrap per integrity point
  cost_recruit: { value: 20, min: 0, max: 300, step: 5 },        // every new soldier is a Recruit (iteration 62)
  cost_rifle: { value: 30, min: 0, max: 300, step: 5 },
  cost_sniper: { value: 60, min: 0, max: 300, step: 5 },
  cost_mg: { value: 55, min: 0, max: 300, step: 5 },
  cost_medic: { value: 50, min: 0, max: 300, step: 5 },
  cost_jeep: { value: 140, min: 0, max: 1000, step: 10 },
  cost_at: { value: 110, min: 0, max: 500, step: 5 },
  cost_ltank: { value: 340, min: 0, max: 1500, step: 10 },
  cost_td: { value: 360, min: 0, max: 1500, step: 10 },
  cost_htrack: { value: 220, min: 0, max: 1000, step: 10 },
  squad_max_size: { value: 6, min: 1, max: 8, step: 1 },        // iteration 146 (the brief: "6 soldati per squadra"): most soldiers in one squad, recruited, rescued or moved with Alt+N (squad_size 8 is gone)

  // ---- Effects (js/systems/combat.js, js/systems/tank.js) ----
  debris_max: { value: 500, min: 0, max: 2000, step: 50 },
  debris_life: { value: 5, min: 0.5, max: 20, step: 0.5 },      // seconds a debris cube stays
  shake: { value: 0.6, min: 0, max: 3, step: 0.1 },
};
