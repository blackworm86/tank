//! The campaign's region (js/campaign.js @35266ce, iteration 158): an open region of sectors joined by roads, the start
//! on the left, the army's camp on the right; the Horde's front sweeping it one step per move; the roads the tank may
//! take; the SITREP of a sector.
//!
//! The director (iteration 158): "Regione aperta, ma l'avanzamento dell'Orda elimina opzioni". A sector: `u`, `v` its
//! place (0..1), `col` its depth 0..7 (the difficulty), `next` its roads (both ways). The front (`Camp::front`) sweeps
//! from the left one step per move; the sectors it reaches are lost for good.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{catalog::Catalog, dice::Dice};

/// The region is this many times wider than tall: distances on it are measured so (`REGION_AX`).
pub const REGION_AX: f64 = 1.8;

/// One sector of the region.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Node {
    /// Its index in [`Camp::nodes`].
    pub id: usize,
    /// Its place on the region, 0..1 each way.
    pub u: f64,
    /// See `u`.
    pub v: f64,
    /// Its roads, by sector id (both ways).
    pub next: Vec<usize>,
    /// Its depth 0..7: the difficulty.
    pub col: u8,
    /// The enemy's presence 1-3 and the scrap 1-3 (the SITREP's "bassa / media / alta", "pochi / discreti / molti").
    pub enemy: u8,
    /// See `enemy`.
    pub scrap: u8,
    /// Who holds it (js/systems/territory.js), `None` for no one.
    pub faction: Option<String>,
    /// A raiders' outpost on it.
    pub outpost: bool,
    /// Its land: biome, zone layout, geography (and a second one), shape and side in cells.
    pub biome: String,
    /// See `biome`.
    pub layout: String,
    /// See `biome`.
    pub geo: String,
    /// See `biome`.
    pub geo2: Option<String>,
    /// See `biome`.
    pub shape: String,
    /// See `biome`.
    pub size: u32,
    /// Its mission's id (`mission.<id>`).
    pub mission: String,
    /// On the great road; a city, wells, a pass.
    pub road: bool,
    /// See `road`.
    pub city: bool,
    /// See `road`.
    pub wells: bool,
    /// See `road`.
    pub pass: bool,
    /// The army's camp: the last stand.
    #[serde(rename = "final")]
    pub fin: bool,
    /// Its settlement's state (fiorente, tranquillo, crisi, occupato, distrutto) and who held it first.
    pub st: Option<String>,
    /// See `st`.
    pub orig: Option<String>,
    /// Turns its settlement has been in crisis.
    pub crisis_t: u32,
    /// The move on which a thriving settlement held the front back (one turn only).
    pub hold: Option<u32>,
    /// Behind the front: lost for good.
    pub lost: bool,
    /// The Horde got there first: the hunters come sooner.
    pub caught: bool,
    /// Its thriving settlement already sent two volunteers.
    pub volunteers: bool,
    /// A trail's step waits here (js/content/base/missions.js `chain`): the trail and the step.
    pub chain: Option<(String, u32)>,
}

/// A biome's patch: the region's land is the nearest patch's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BiomeSeed {
    /// Its place.
    pub u: f64,
    /// See `u`.
    pub v: f64,
    /// Its biome.
    pub b: String,
}

/// A faction on the region (js/systems/territory.js): its strength 0-5, whether it is still there, how many sectors
/// the front has taken from it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fac {
    /// Its strength, 0-5.
    pub str: i32,
    /// Still in the region.
    pub alive: bool,
    /// Sectors the front took from it.
    pub lost: u32,
}

/// A line of news, the move it came on and its colour.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct News {
    /// The move.
    pub turn: u32,
    /// The line.
    pub t: String,
    /// Its colour, `#rrggbb`.
    pub col: String,
}

/// A faction's ambition clock (iteration 160): its stage, the slices filled, the slices in all.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clock {
    /// 0 the ambition, 1 the war on its enemy, 2 done.
    pub stage: u32,
    /// Slices filled.
    pub seg: u32,
    /// Slices in all.
    pub max: u32,
}

/// Two factions at war and the turns it has lasted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct War {
    /// The two sides.
    pub a: String,
    /// See `a`.
    pub b: String,
    /// Turns it has lasted.
    pub t: u32,
}

/// A trail's progress (js/content/base/missions.js `state.camp.chains`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainState {
    /// The step it is at.
    pub step: u32,
    /// Paid out.
    pub done: bool,
}

/// The campaign (`state.camp`): the region, where the tank is and has been, the front, the factions, the news.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Camp {
    /// The campaign's seed (`campSeed`): `?seed=` replays it.
    pub seed: u32,
    /// The campaign's dice.
    pub dice: Dice,
    /// The sectors.
    pub nodes: Vec<Node>,
    /// The biome patches.
    pub seeds: Vec<BiomeSeed>,
    /// The sector the tank is in, and where it is heading on this move.
    pub cur: usize,
    /// See `cur`.
    pub dest: Option<usize>,
    /// The sectors it has entered.
    pub visited: Vec<usize>,
    /// Men left behind in the last sector.
    pub lost: u32,
    /// The stage number shown (the sectors played so far) and the sectors played.
    pub sector: u32,
    /// See `sector`.
    pub played: u32,
    /// Moves on the region.
    pub moves: u32,
    /// Each faction's standing with the tank, -100..100.
    pub rep: BTreeMap<String, i32>,
    /// The front's place on `u` and its step per move.
    pub front: f64,
    /// See `front`.
    pub front_step: f64,
    /// The front's bends.
    pub jag: [f64; 2],
    /// Moves on the shortest way from the start to the army.
    pub hops: u32,
    /// The factions on the region.
    pub fac: BTreeMap<String, Fac>,
    /// The news, the last 24.
    pub news: Vec<News>,
    /// The factions' ambitions, the wars, the commander's deeds.
    pub clocks: BTreeMap<String, Clock>,
    /// See `clocks`.
    pub wars: Vec<War>,
    /// See `clocks`.
    pub deeds: BTreeMap<String, u32>,
    /// The merchants hold the great road: a toll.
    pub toll: bool,
    /// The trails.
    pub chains: BTreeMap<String, ChainState>,
    /// The campaign's qualities (`state.camp.q`): numbers with a name the schede keep (js/systems/storylets.js).
    #[serde(default)]
    pub q: BTreeMap<String, i32>,
    /// The Horde finds the tank this much later on the stage being played, seconds: what the stage before earned
    /// (its radio post destroyed, design/ia-generale.md Q6). Set as a stage is left.
    #[serde(default)]
    pub wave_delay_s: f64,
    /// The Horde's operations on the region (design/ia-generale.md §3, [`super::ops`]).
    #[serde(default)]
    pub ops: Vec<super::ops::Op>,
    /// The Horde's pressure, 0 to `ops_pressure_max` (§3.2): what its operations ended and stopped add up to.
    #[serde(default)]
    pub pressure: u8,
    /// The hunts for the tank that are over, their leaders dead (step G6b): the next hunt's leader is another.
    #[serde(default)]
    pub hunts: u32,
}

/// The distance between two places on the region, the width counting `REGION_AX` times.
pub fn region_dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0) * REGION_AX).hypot(a.1 - b.1)
}

/// The biome at a place: the nearest patch's.
pub fn region_biome(seeds: &[BiomeSeed], u: f64, v: f64) -> String {
    let mut b = seeds.first().map(|s| s.b.clone()).unwrap_or_default();
    let mut bd = 9.0;
    for s in seeds {
        let d = ((s.u - u) * REGION_AX).hypot(s.v - v);
        if d < bd {
            bd = d;
            b = s.b.clone();
        }
    }
    b
}

/// The shortest way from `a` to `b` on the roads (Dijkstra, cost `w` per road), as a list of sector ids; `[a, b]`
/// when there is none.
pub fn region_path(nodes: &[Node], a: usize, b: usize, w: impl Fn(&Node, &Node) -> f64) -> Vec<usize> {
    let n = nodes.len();
    let mut d = vec![f64::INFINITY; n];
    let mut p: Vec<Option<usize>> = vec![None; n];
    let mut done = vec![false; n];
    d[a] = 0.0;
    loop {
        let mut u = None;
        for i in 0..n {
            if !done[i] && d[i] < f64::INFINITY && u.is_none_or(|k: usize| d[i] < d[k]) {
                u = Some(i);
            }
        }
        let Some(u) = u else { break };
        if u == b {
            break;
        }
        done[u] = true;
        for &v in &nodes[u].next {
            let dv = d[u] + w(&nodes[u], &nodes[v]);
            if dv < d[v] {
                d[v] = dv;
                p[v] = Some(u);
            }
        }
    }
    let mut out = vec![b];
    let mut i = b;
    while let Some(q) = p[i] {
        out.insert(0, q);
        i = q;
    }
    if out[0] == a { out } else { vec![a, b] }
}

/// A sector's mission: one roll over the chances, in registration order; before a mission's `min_col` it is its
/// `instead`; past the chances the fallback (js/campaign.js `pickMission`).
pub fn pick_mission(cat: &Catalog, dice: &mut Dice, col: u8) -> String {
    let m = dice.next();
    let mut acc = 0.0;
    for d in &cat.missions {
        if d.w <= 0.0 {
            continue;
        }
        acc += d.w;
        if m < acc {
            return if col < d.min_col { d.instead.clone().unwrap_or_else(|| d.id.clone()) } else { d.id.clone() };
        }
    }
    cat.missions.iter().find(|d| d.fallback).map(|d| d.id.clone()).unwrap_or_else(|| "exit".into())
}

/// Which side of the line p-q point r lies on (-1, 0, 1).
fn side(p: (f64, f64), q: (f64, f64), r: (f64, f64)) -> f64 {
    ((q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)).signum()
}

impl Camp {
    /// A new campaign of seed `seed` (js/campaign.js `newCampaign`): the sectors, the roads (the shortest links first,
    /// none crossing another, at most four out of a sector, then no dead ends), the land (biome patches, the great
    /// road, two cities, three wells, three passes), each sector's own rolls, the start and the army's camp, the
    /// factions' zones (js/systems/territory.js) and the front.
    pub fn new(cat: &Catalog, seed: u32) -> Self {
        let mut dice = Dice::new(seed);
        let k = cat.r("campaign.region_sectors").round().max(1.0) as usize;
        let mut nodes: Vec<Node> = Vec::new();
        let mk = |nodes: &mut Vec<Node>, u: f64, v: f64| {
            nodes.push(Node { id: nodes.len(), u, v, ..Node::default() });
            nodes.len() - 1
        };
        let start = mk(&mut nodes, 0.03, 0.42 + dice.next() * 0.16);
        let mut min_d = 0.24;
        let mut tries = 0;
        while nodes.len() < k + 1 && tries < 6000 {
            if tries % 300 == 299 {
                min_d *= 0.93; // too tight: loosen
            }
            let c = (0.1 + dice.next() * 0.8, 0.06 + dice.next() * 0.88);
            if nodes.iter().all(|o| region_dist((o.u, o.v), c) > min_d) {
                mk(&mut nodes, c.0, c.1);
            }
            tries += 1;
        }
        let fin = mk(&mut nodes, 0.97, 0.4 + dice.next() * 0.2);
        // the roads: the shortest links first, none crossing another, at most 4 out of a sector
        let at = |n: &Node| (n.u, n.v);
        let mut edges: Vec<(usize, usize)> = Vec::new();
        let cross = |nodes: &[Node], a: usize, b: usize, c: usize, d: usize| {
            a != c
                && a != d
                && b != c
                && b != d
                && side(at(&nodes[a]), at(&nodes[b]), at(&nodes[c])) != side(at(&nodes[a]), at(&nodes[b]), at(&nodes[d]))
                && side(at(&nodes[c]), at(&nodes[d]), at(&nodes[a])) != side(at(&nodes[c]), at(&nodes[d]), at(&nodes[b]))
        };
        let free = |nodes: &[Node], edges: &[(usize, usize)], a: usize, b: usize| {
            a != b && !nodes[a].next.contains(&b) && !edges.iter().any(|&(c, d)| cross(nodes, a, b, c, d))
        };
        let link = |nodes: &mut Vec<Node>, edges: &mut Vec<(usize, usize)>, a: usize, b: usize| {
            nodes[a].next.push(b);
            nodes[b].next.push(a);
            edges.push((a, b));
        };
        let mut pairs = Vec::new();
        for i in 0..nodes.len() {
            for j in i + 1..nodes.len() {
                pairs.push((i, j, region_dist(at(&nodes[i]), at(&nodes[j]))));
            }
        }
        pairs.sort_by(|p, q| p.2.total_cmp(&q.2));
        for (a, b, d) in pairs {
            if d < 0.46 && nodes[a].next.len() < 4 && nodes[b].next.len() < 4 && free(&nodes, &edges, a, b) {
                link(&mut nodes, &mut edges, a, b);
            }
        }
        // no dead ends: every sector has a road deeper, so every one leads to the army (and the region is one piece)
        for a in 0..nodes.len() {
            if a == fin || nodes[a].next.iter().any(|&id| nodes[id].u > nodes[a].u) {
                continue;
            }
            let mut deeper: Vec<usize> = (0..nodes.len()).filter(|&o| nodes[o].u > nodes[a].u).collect();
            deeper.sort_by(|&p, &q| region_dist(at(&nodes[a]), at(&nodes[p])).total_cmp(&region_dist(at(&nodes[a]), at(&nodes[q]))));
            if let Some(&o) = deeper.iter().find(|&&o| free(&nodes, &edges, a, o)).or(deeper.first()) {
                link(&mut nodes, &mut edges, a, o);
            }
        }
        // the land: biome patches, then the places
        let mut seeds = Vec::new();
        for _ in 0..5 {
            let (u, v) = (dice.next(), dice.next());
            let b = dice.pick(&cat.biomes).cloned().unwrap_or_default();
            seeds.push(BiomeSeed { u, v, b });
        }
        let inner: Vec<usize> = (0..nodes.len()).filter(|&n| n != start && n != fin).collect();
        for id in region_path(&nodes, start, fin, |a, b| region_dist(at(a), at(b))) {
            nodes[id].road = true; // the great road: the shortest way across
        }
        for _ in 0..2 {
            let Some(&c) = dice.pick(&inner) else { break };
            nodes[c].city = true;
            for id in nodes[c].next.clone() {
                if id != start && id != fin && dice.next() < 0.5 {
                    nodes[id].city = true;
                }
            }
        }
        let (mut k, mut t) = (0, 0);
        while k < 3 && t < 40 {
            if let Some(&w) = dice.pick(&inner)
                && !nodes[w].city
                && !nodes[w].wells
            {
                nodes[w].wells = true;
                k += 1;
            }
            t += 1;
        }
        let (mut k, mut t) = (0, 0);
        while k < 3 && t < 40 {
            if let Some(&p) = dice.pick(&inner)
                && !nodes[p].city
                && !nodes[p].wells
                && !nodes[p].pass
            {
                nodes[p].pass = true;
                k += 1;
            }
            t += 1;
        }
        let plain: Vec<String> = cat.layouts.iter().filter(|l| *l != "city").cloned().collect();
        let geo_ids: Vec<String> = cat.geos.iter().map(|g| g.id.clone()).collect();
        for n in &mut nodes {
            let c = (n.u * 7.0).round().clamp(0.0, 7.0) as u8;
            n.col = c;
            let up = if dice.next() < 0.4 { 1 } else { 0 };
            let down = if dice.next() < 0.25 { 1 } else { 0 };
            n.enemy = (1 + i32::from(c) / 3 + up - down).clamp(1, 3) as u8;
            n.scrap = 1 + dice.below(3) as u8;
            n.faction = None; // who holds it: the zones, after the land (iteration 159)
            n.outpost = dice.next() < 0.3;
            n.biome = region_biome(&seeds, n.u, n.v);
            n.layout = if n.city {
                "city".into()
            } else if n.wells {
                if dice.next() < 0.5 { "villages".into() } else { "rural".into() }
            } else {
                dice.pick(&plain).cloned().unwrap_or_default()
            };
            n.geo = dice.pick(&geo_ids).cloned().unwrap_or_default();
            if dice.next() < cat.r("campaign.geo_combo") {
                let o: Vec<String> = geo_ids.iter().filter(|g| **g != n.geo && cat.geo_pairs(&n.geo, g)).cloned().collect();
                n.geo2 = dice.pick(&o).cloned();
            }
            let sh = dice.next();
            n.shape = if n.pass {
                "valley".into()
            } else if sh < 0.55 {
                "open".into()
            } else if sh < 0.7 {
                "valley".into()
            } else {
                "basin".into()
            };
            n.size = if n.shape == "valley" { 224 } else { [160, 192, 208][dice.below(3)] };
            n.mission = pick_mission(cat, &mut dice, c);
        }
        // the first sector: few raiders, prisoners to free and deserters to meet, so the tank finds its first men
        {
            let s = &mut nodes[start];
            s.enemy = 1;
            s.scrap = 2;
            s.faction = Some("coloni".into());
            s.outpost = false;
            s.mission = "rescue".into();
            s.layout = if dice.next() < 0.5 { "rural".into() } else { "villages".into() };
            s.st = Some("tranquillo".into());
            s.orig = Some("coloni".into());
        }
        {
            let f = &mut nodes[fin];
            f.fin = true;
            f.enemy = 3;
            f.faction = None;
            f.outpost = true;
            f.mission = "defend".into();
        }
        let fac = super::territory::region_factions(cat, &mut dice, &mut nodes, start, fin);
        // the front: as fast as the tank on the shortest way, front_spare moves behind
        let hops = (region_path(&nodes, start, fin, |_, _| 1.0).len() - 1).max(1) as u32;
        let step = (nodes[fin].u - nodes[start].u) / f64::from(hops);
        let front = nodes[start].u - 0.06 - cat.r("campaign.front_spare") * step;
        let jag = [dice.next() * 6.3, dice.next() * 6.3];
        let mut camp = Camp {
            seed,
            dice,
            nodes,
            seeds,
            cur: start,
            dest: None,
            visited: vec![start],
            lost: 0,
            sector: 1,
            played: 0,
            moves: 0,
            // the factions' first reputations (`faction.<id>.rep_start`, design/fazioni.md 8): the cult −20, the army +10
            rep: cat.rep_start.clone(),
            front,
            front_step: step,
            jag,
            hops,
            fac,
            news: Vec::new(),
            clocks: BTreeMap::new(),
            wars: Vec::new(),
            deeds: BTreeMap::new(),
            toll: false,
            chains: BTreeMap::new(),
            q: BTreeMap::new(),
            wave_delay_s: 0.0,
            ops: Vec::new(),
            pressure: 0,
            hunts: 0,
        };
        super::territory::init_clocks(&mut camp, cat);
        camp
    }

    /// The front's bend at height `v` of the region: it does not advance as a straight line. `6.28` is the JS's own
    /// number, not τ: the same front as the prototype.
    #[allow(clippy::approx_constant)]
    pub fn front_jag(&self, v: f64) -> f64 {
        0.035 * (6.28 * v * 1.3 + self.jag[0]).sin() + 0.02 * (6.28 * v * 3.1 + self.jag[1]).sin()
    }

    /// Whether sector `n` is behind the front at `f` (now, with `None`). The army's camp never is; a thriving
    /// settlement holds it back on the move it did so (iteration 159).
    pub fn overrun(&self, n: usize, f: Option<f64>) -> bool {
        let node = &self.nodes[n];
        if node.fin || (f.is_none() && node.hold == Some(self.moves)) {
            return false;
        }
        node.u + self.front_jag(node.v) < f.unwrap_or(self.front)
    }

    /// The roads the tank can take now: not to a lost sector, nor back to a visited one the front reaches with this
    /// move; cut off, only forward, through the Horde.
    pub fn reachable(&self) -> Vec<usize> {
        let Some(cur) = self.nodes.get(self.cur) else { return Vec::new() };
        let f = self.front + self.front_step;
        let r: Vec<usize> = cur.next.iter().copied().filter(|&n| !self.overrun(n, None) && !(self.visited.contains(&n) && self.overrun(n, Some(f)))).collect();
        if r.is_empty() { cur.next.iter().copied().filter(|&n| self.nodes[n].u > cur.u).collect() } else { r }
    }

    /// The sectors of depth `c` (0..7), the nearest depth when none; the army's camp for 7 (`nodesAtDepth`).
    pub fn nodes_at_depth(&self, c: u8) -> Vec<usize> {
        if c >= 7 {
            return self.nodes.iter().filter(|n| n.fin).map(|n| n.id).collect();
        }
        for d in 0..8u8 {
            let l: Vec<usize> = self.nodes.iter().filter(|n| !n.fin && n.col.abs_diff(c) == d).map(|n| n.id).collect();
            if !l.is_empty() {
                return l;
            }
        }
        vec![0]
    }

    /// The roads from `n` that lead deeper, toward the army (`aheadOf`).
    pub fn ahead_of(&self, n: usize) -> Vec<usize> {
        self.nodes[n].next.iter().copied().filter(|&id| self.nodes[id].u > self.nodes[n].u).collect()
    }

    /// The sector the tank has just entered (`startNode`'s campaign part): it is visited and played.
    pub fn enter(&mut self, n: usize) {
        self.cur = n;
        if !self.visited.contains(&n) {
            self.visited.push(n);
        }
        self.played += 1;
        self.sector = self.played;
    }

    /// One move on the region (`travelTo`): the front steps, the world takes its turn (territory and politics), and a
    /// sector the Horde reached first is `caught`. Returns whether the sector is new (to be played) or only crossed.
    pub fn travel_to(&mut self, cat: &Catalog, n: usize) -> Travel {
        self.front += self.front_step;
        self.moves += 1;
        self.dest = Some(n);
        super::territory::world_turn(self, cat);
        super::territory::politics_turn(self, cat);
        // the Horde's operations count the move and new ones start (design/ia-generale.md §3)
        super::ops::turn(self, cat);
        if self.overrun(n, None) {
            self.nodes[n].caught = true;
        }
        if self.visited.contains(&n) {
            self.cur = n;
            Travel::Crossed
        } else {
            Travel::Play
        }
    }

    /// A sector's name on the region: its place and its land (`regionName`).
    pub fn region_name(&self, cat: &Catalog, n: usize) -> String {
        let node = &self.nodes[n];
        if node.fin {
            return "il campo dell'esercito".into();
        }
        let place = if node.city {
            "la città"
        } else if node.wells {
            "i pozzi"
        } else if node.pass {
            "il passo"
        } else {
            "il settore"
        };
        format!("{place} ({})", cat.t(&format!("biome.{}.name", node.biome)).to_lowercase())
    }

    /// The news of this move.
    pub fn news_now(&self) -> Vec<&News> {
        self.news.iter().filter(|e| e.turn == self.moves).collect()
    }

    /// Adds a line of news for this move; the last 24 are kept.
    pub fn say_news(&mut self, t: String, col: &str) {
        self.news.push(News { turn: self.moves, t, col: col.into() });
        if self.news.len() > 24 {
            let cut = self.news.len() - 24;
            self.news.drain(..cut);
        }
    }
}

/// What a move on the region leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Travel {
    /// A new sector: its map is played.
    Play,
    /// A sector already visited: crossed without stopping.
    Crossed,
}

/// What a sector's map holds, from its SITREP (`nodeSpec`): its land, how many camps and wrecks, the patrols' share,
/// the raiders' tier 1-3.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectorSpec {
    /// The army's camp: the last stand.
    #[serde(rename = "final")]
    pub fin: bool,
    /// Who holds the sector (none for ruins).
    pub faction: Option<String>,
    /// A settlement destroyed: its ruins.
    pub ruins: bool,
    /// The land.
    pub biome: String,
    /// See `biome`.
    pub layout: String,
    /// See `biome`.
    pub geos: Vec<String>,
    /// See `biome`.
    pub shape: String,
    /// See `biome`.
    pub size: u32,
    /// Raider camps, outposts and wrecks on the map; the patrols' share.
    pub camps: u32,
    /// See `camps`.
    pub outposts: u32,
    /// See `camps`.
    pub wrecks: u32,
    /// See `camps`.
    pub patrol_k: f64,
    /// The raiders' tier, 1-3.
    pub tier: u8,
}

impl Camp {
    /// The map of sector `n`, from its SITREP.
    pub fn node_spec(&self, n: usize) -> SectorSpec {
        let node = &self.nodes[n];
        let geos: Vec<String> = std::iter::once(node.geo.clone()).chain(node.geo2.clone()).collect();
        if node.fin {
            return SectorSpec {
                fin: true,
                faction: None,
                ruins: false,
                biome: node.biome.clone(),
                layout: node.layout.clone(),
                geos: vec!["hills".into()],
                shape: "open".into(),
                size: 176,
                camps: 0,
                outposts: 0,
                wrecks: 5,
                patrol_k: 0.0,
                tier: 3,
            };
        }
        let ruins = node.st.as_deref() == Some("distrutto");
        SectorSpec {
            fin: false,
            faction: if ruins { None } else { node.faction.clone() },
            ruins,
            biome: node.biome.clone(),
            layout: node.layout.clone(),
            geos,
            shape: node.shape.clone(),
            size: node.size,
            camps: u32::from(node.enemy) + 1,
            outposts: 0,
            wrecks: [0, 1, 2, 3][usize::from(node.scrap.min(3))],
            patrol_k: [0.0, 0.35, 0.7, 1.1][usize::from(node.enemy.min(3))],
            tier: (1 + node.col / 3).min(3),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::catalog::tests::base;

    #[test]
    fn a_new_campaign_is_one_piece_from_the_start_to_the_army() {
        for seed in [1, 7, 1955, 424_242] {
            let c = Camp::new(&base(), seed);
            let fin = c.nodes.iter().position(|n| n.fin).unwrap();
            assert_eq!(c.nodes.len(), 24, "22 sectors, the start and the army (seed {seed})");
            for n in &c.nodes {
                assert!(n.next.len() <= 5, "few roads out of a sector");
                if !n.fin {
                    assert!(n.next.iter().any(|&m| c.nodes[m].u > n.u), "no dead ends (seed {seed}, sector {})", n.id);
                }
                for &m in &n.next {
                    assert!(c.nodes[m].next.contains(&n.id), "roads go both ways");
                }
            }
            let way = region_path(&c.nodes, 0, fin, |_, _| 1.0);
            assert_eq!((way[0], *way.last().unwrap()), (0, fin));
            assert_eq!(c.hops as usize, way.len() - 1);
            assert!(c.nodes[0].road && c.nodes[fin].road, "the great road runs from the start to the army");
        }
    }

    #[test]
    fn the_same_seed_makes_the_same_region() {
        assert_eq!(Camp::new(&base(), 99), Camp::new(&base(), 99));
        assert_ne!(Camp::new(&base(), 99).nodes, Camp::new(&base(), 100).nodes);
    }

    #[test]
    fn the_start_and_the_army_are_set_by_hand() {
        let c = Camp::new(&base(), 5);
        let s = &c.nodes[0];
        assert_eq!((s.enemy, s.mission.as_str(), s.faction.as_deref()), (1, "rescue", Some("coloni")));
        let f = c.nodes.iter().find(|n| n.fin).unwrap();
        assert_eq!((f.enemy, f.mission.as_str(), f.col), (3, "defend", 7));
        assert!(c.nodes.iter().all(|n| (1..=3).contains(&n.enemy) && (1..=3).contains(&n.scrap)));
    }

    #[test]
    fn the_front_keeps_front_spare_moves_behind_the_shortest_way() {
        let cat = base();
        let mut c = Camp::new(&cat, 11);
        // On the shortest way, moving each turn, the tank keeps ahead of the front.
        let fin = c.nodes.iter().position(|n| n.fin).unwrap();
        let way = region_path(&c.nodes, 0, fin, |_, _| 1.0);
        for &n in &way[1..] {
            assert!(c.reachable().contains(&n) || c.reachable().iter().all(|&m| c.nodes[m].u > c.nodes[c.cur].u), "the next step on the way is open");
            assert_eq!(c.travel_to(&cat, n), Travel::Play);
            c.enter(n);
            assert!(!c.overrun(n, None) || c.nodes[n].fin, "the tank keeps ahead on the shortest way");
        }
        assert!(c.nodes[c.cur].fin);
    }

    #[test]
    fn the_front_eats_the_left_of_the_region_and_cuts_the_way_back() {
        let cat = base();
        let mut c = Camp::new(&cat, 3);
        let start = c.cur;
        let first = c.reachable()[0];
        c.travel_to(&cat, first);
        c.enter(first);
        for _ in 0..(cat.r("campaign.front_spare") as usize + 2) {
            c.front += c.front_step;
        }
        assert!(c.overrun(start, None), "the start is behind the front");
        assert!(!c.reachable().contains(&start), "and no road leads back to it");
        assert!(!c.reachable().is_empty(), "forward is always open");
    }

    #[test]
    fn a_visited_sector_is_only_crossed_and_the_move_counts() {
        let cat = base();
        let mut c = Camp::new(&cat, 21);
        let a = c.reachable()[0];
        c.travel_to(&cat, a);
        c.enter(a);
        let f0 = c.front;
        assert_eq!(c.travel_to(&cat, 0), Travel::Crossed);
        assert_eq!((c.cur, c.moves, c.played), (0, 2, 1));
        assert!(c.front > f0);
    }

    #[test]
    fn missions_follow_their_chances_and_their_columns() {
        let cat = base();
        let mut d = Dice::new(4);
        let mut seen = BTreeMap::<String, u32>::new();
        for _ in 0..4000 {
            *seen.entry(pick_mission(&cat, &mut d, 0)).or_default() += 1;
        }
        assert!(!seen.contains_key("hunt"), "before column 2 the hunt is a cache");
        assert!(!seen.contains_key("defend"), "the last stand is never rolled");
        let camp = f64::from(seen["camp"]) / 4000.0;
        assert!((camp - 0.17).abs() < 0.03, "{camp}");
        let mut late = BTreeMap::<String, u32>::new();
        for _ in 0..2000 {
            *late.entry(pick_mission(&cat, &mut d, 5)).or_default() += 1;
        }
        assert!(late.contains_key("hunt"));
    }

    #[test]
    fn a_sectors_spec_follows_its_sitrep() {
        let c = Camp::new(&base(), 8);
        let n = c.nodes.iter().find(|n| !n.fin && n.col >= 6).unwrap().id;
        let s = c.node_spec(n);
        assert_eq!(s.tier, 3);
        assert_eq!(s.camps, u32::from(c.nodes[n].enemy) + 1);
        let fin = c.nodes.iter().position(|n| n.fin).unwrap();
        assert!(c.node_spec(fin).fin);
    }
}
