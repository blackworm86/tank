//! The factions on the region (js/systems/territory.js @35266ce, iterations 159-160).
//!
//! The director (iteration 159, "Approvo, procedi"): each faction takes root where the land is like it and holds a zone
//! of sectors; each of its settlements has a state (fiorente, tranquillo, in crisi, occupato, distrutto); each faction
//! has a strength 1-5 that sets how many men it sends and whether it grows. On every move the world takes a turn: the
//! Horde's front razes what it reaches, crises turn into occupations or ruins (a settlement the Horde can besiege only
//! by its siege, design/fazioni.md §4.2), strong factions spread and weak ones pull back. Iteration 160: ambitions on a clock, affinities, wars and the commander's deeds. The news say what
//! changed.

use super::{
    catalog::Catalog,
    dice::Dice,
    region::{Camp, Clock, Fac, Node, War},
};

/// A settlement's states: their id, name, colour and mark on the campaign map (`SETTLE_STATES`).
pub const SETTLE_STATES: [(&str, &str, &str, &str); 5] = [
    ("fiorente", "fiorente", "#9fe3a0", "+"),
    ("tranquillo", "tranquillo", "#e8d8c0", ""),
    ("crisi", "in crisi", "#ffb060", "!"),
    ("occupato", "occupato", "#ff9a7a", "^"),
    ("distrutto", "distrutto", "#9a8a7a", "x"),
];

/// A settlement state's name, colour and mark.
pub fn settle_state(id: &str) -> Option<(&'static str, &'static str, &'static str)> {
    SETTLE_STATES.iter().find(|s| s.0 == id).map(|s| (s.1, s.2, s.3))
}

/// Where faction `f` takes root (`FACTION_HOME`): the land first, then the faction that is like it.
pub fn faction_home(f: &str, n: &Node) -> bool {
    match f {
        "coloni" => n.wells,
        "mercanti" => n.road,
        "culto" => n.biome == "desert" || n.biome == "ash",
        "ratti" => n.city,
        "disertori" => n.pass,
        _ => false,
    }
}

/// The faction as a group of people in the news: "i Ratti", "i Cultisti" (not "i Culto").
pub fn fac_the(cat: &Catalog, f: &str, cap: bool) -> String {
    format!("{}{}", if cap { "I " } else { "i " }, plural(cat, f))
}

/// "dei Ratti", "dei Cultisti".
pub fn fac_of(cat: &Catalog, f: &str) -> String {
    format!("dei {}", plural(cat, f))
}

fn plural(cat: &Catalog, f: &str) -> String {
    if f == "culto" { "Cultisti".into() } else { cat.t(&format!("faction.{f}.short")) }
}

/// A faction's colour, `#rrggbb`.
pub fn fac_col(cat: &Catalog, f: &str) -> String {
    cat.colours.get(&format!("faction.{f}")).cloned().unwrap_or_else(|| "#e8d8c0".into())
}

/// Faction `f`'s colour for its names, bars and news on the dark panels (`faction.<id>.ui_colour`), else its own.
pub fn fac_ui_col(cat: &Catalog, f: &str) -> String {
    cat.colours.get(&format!("faction.{f}.ui")).cloned().unwrap_or_else(|| fac_col(cat, f))
}

/// The zones, at a new campaign: each faction takes root in a sector like it, then grows along the roads to
/// `zone_min` (one more at random) sectors, the ones like it (or of the same land) first. What is left is no one's.
pub fn region_factions(cat: &Catalog, dice: &mut Dice, nodes: &mut [Node], start: usize, fin: usize) -> std::collections::BTreeMap<String, Fac> {
    let mut ids = cat.factions.clone();
    for i in (1..ids.len()).rev() {
        let j = dice.below(i + 1);
        ids.swap(i, j);
    }
    let mut fac = std::collections::BTreeMap::new();
    let mut zone: std::collections::BTreeMap<String, Vec<usize>> = std::collections::BTreeMap::new();
    let mut size = std::collections::BTreeMap::new();
    for f in &ids {
        fac.insert(f.clone(), Fac { str: 2 + dice.below(3) as i32, alive: true, lost: 0 });
        size.insert(f.clone(), cat.r("campaign.zone_min").round() as usize + dice.below(2));
        zone.insert(f.clone(), Vec::new());
    }
    let inner = |n: usize| n != start && n != fin;
    for f in &ids {
        let free: Vec<usize> = (0..nodes.len()).filter(|&n| inner(n) && nodes[n].faction.is_none()).collect();
        let home: Vec<usize> = free.iter().copied().filter(|&n| faction_home(f, &nodes[n])).collect();
        let pool = if home.is_empty() { free } else { home };
        let Some(&n) = dice.pick(&pool) else { continue };
        nodes[n].faction = Some(f.clone());
        zone.get_mut(f).expect("every faction has a zone").push(n);
    }
    let mut grew = true;
    while grew {
        grew = false;
        for f in &ids {
            let z = zone[f].clone();
            if z.is_empty() || z.len() >= size[f] {
                continue;
            }
            let mut cand: Vec<usize> = Vec::new();
            for &zz in &z {
                for &m in &nodes[zz].next {
                    if nodes[m].faction.is_none() && inner(m) && !cand.contains(&m) {
                        cand.push(m);
                    }
                }
            }
            if cand.is_empty() {
                continue;
            }
            let first_biome = nodes[z[0]].biome.clone();
            let mut scored: Vec<(i32, f64, usize)> = cand
                .iter()
                .map(|&c| (if faction_home(f, &nodes[c]) { 2 } else { 0 } + i32::from(nodes[c].biome == first_biome), dice.next(), c))
                .collect();
            scored.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)));
            let m = scored[0].2;
            nodes[m].faction = Some(f.clone());
            zone.get_mut(f).expect("every faction has a zone").push(m);
            grew = true;
        }
    }
    for n in nodes.iter_mut() {
        if let Some(f) = &n.faction {
            n.st = Some("tranquillo".into());
            n.orig = Some(f.clone());
        }
    }
    fac
}

/// A faction's strength, 0-5 (3 with no table: a test map).
pub fn fac_str(c: &Camp, f: &str) -> i32 {
    c.fac.get(f).map_or(3, |x| x.str)
}

/// Whether faction `f` is still in the region.
pub fn fac_alive(c: &Camp, f: &str) -> bool {
    c.fac.get(f).is_none_or(|x| x.alive)
}

/// Changes a faction's strength by `d` (0-5), saying why in the news; at 0 it is gone from the region.
pub fn add_str(c: &mut Camp, cat: &Catalog, f: &str, d: i32, why: &str) {
    let Some(x) = c.fac.get_mut(f) else { return };
    if !x.alive || d == 0 {
        return;
    }
    let was = x.str;
    x.str = (x.str + d).clamp(0, 5);
    let now = x.str;
    if now == was {
        return;
    }
    let why = if why.is_empty() { String::new() } else { format!(" ({why})") };
    let t = format!("{}{}{}: forza {now}.", fac_the(cat, f, true), if d > 0 { " sono più forti" } else { " sono più deboli" }, why);
    c.say_news(t, if d > 0 { "#9fe3a0" } else { "#ffb060" });
    if now <= 0 {
        fac_gone(c, cat, f);
    }
}

/// A faction that is no more: its sectors are no one's, its settlements ruins with survivors.
pub fn fac_gone(c: &mut Camp, cat: &Catalog, f: &str) {
    if let Some(x) = c.fac.get_mut(f) {
        x.alive = false;
    }
    for n in &mut c.nodes {
        if n.faction.as_deref() == Some(f) && !n.fin {
            n.faction = None;
            if n.st.is_some() {
                n.st = Some("distrutto".into());
            }
        }
    }
    c.say_news(format!("{} non esistono più. Chi è sopravvissuto vaga per la regione.", fac_the(cat, f, true)), "#ff9a7a");
}

/// A sector as the news name it (`placeName`).
pub fn place_name(n: &Node) -> String {
    let p = if n.city {
        "la città"
    } else if n.wells {
        "i pozzi"
    } else if n.pass {
        "il passo"
    } else if n.road {
        "il borgo sulla strada grande"
    } else {
        "il settore"
    };
    format!("{p} a profondità {}", n.col + 1)
}

/// Sets a settlement's state; `why`, if any, is the news line.
pub fn set_settle(c: &mut Camp, n: usize, st: &str, why: Option<String>) {
    let node = &mut c.nodes[n];
    if node.st.as_deref() == Some(st) || (node.faction.is_none() && st != "distrutto") {
        return;
    }
    node.st = Some(st.into());
    node.crisis_t = 0;
    if let Some(w) = why {
        let col = settle_state(st).map_or("#e8d8c0", |s| s.1);
        c.say_news(w, col);
    }
}

/// The sectors next to faction `f`'s zone that are not its own (not lost, not the army's camp nor the start).
pub fn border_of(c: &Camp, f: &str) -> Vec<usize> {
    let mut out = Vec::new();
    for z in c.nodes.iter().filter(|z| z.faction.as_deref() == Some(f)) {
        for &id in &z.next {
            let m = &c.nodes[id];
            if m.faction.as_deref() != Some(f) && !m.lost && !m.fin && m.id != 0 && !out.contains(&id) {
                out.push(id);
            }
        }
    }
    out
}

/// Where the tank is, and where it is heading: the world leaves them alone this turn.
pub fn busy_node(c: &Camp, n: usize) -> bool {
    n == c.cur || Some(n) == c.dest
}

/// One turn of the world, on each move, after the front's step (`worldTurn`): the front razes what it reaches (a
/// thriving settlement holds it one turn); crises end in an occupation or ruins; the strong spread, the weak pull back.
pub fn world_turn(c: &mut Camp, cat: &Catalog) {
    if c.fac.is_empty() {
        return;
    }
    // 1. the front razes what it reaches; a thriving settlement holds it for one turn
    for i in 0..c.nodes.len() {
        let n = &c.nodes[i];
        if n.fin || n.lost || n.u + c.front_jag(n.v) >= c.front {
            continue;
        }
        if let Some(f) = n.faction.clone()
            && n.st.as_deref() == Some("fiorente")
            && n.hold.is_none()
        {
            c.nodes[i].hold = Some(c.moves);
            let t = format!("{}: {} resiste all'Orda per un turno.", cat.t(&format!("faction.{f}.short")), place_name(&c.nodes[i]));
            c.say_news(t, "#9fe3a0");
            continue;
        }
        c.nodes[i].lost = true;
        // a settlement the Horde holds already (a siege done, design/fazioni.md §4.2) was lost once: the front does
        // not raze it and its faction does not pay for it again
        if super::ops::horde_holds(c, i) {
            continue;
        }
        if let Some(f) = c.nodes[i].faction.clone()
            && c.nodes[i].st.as_deref() != Some("distrutto")
        {
            c.nodes[i].st = Some("distrutto".into());
            let t = format!("L'Orda ha travolto {} {}.", place_name(&c.nodes[i]), fac_of(cat, &f));
            c.say_news(t, "#ff9a7a");
            let every = cat.r("campaign.front_loss_str").round().max(1.0) as u32;
            if let Some(x) = c.fac.get_mut(&f) {
                x.lost += 1;
                if x.lost % every == 0 {
                    add_str(c, cat, &f, -1, "terre perdute");
                }
            }
        }
    }
    // 2. crises: after crisis_turns turns a strong neighbour takes the place, or the raiders burn it
    for i in 0..c.nodes.len() {
        let Some(f) = c.nodes[i].faction.clone() else { continue };
        if c.nodes[i].st.as_deref() != Some("crisi") || c.nodes[i].lost || busy_node(c, i) {
            continue;
        }
        c.nodes[i].crisis_t += 1;
        // a settlement the Horde can besiege falls only to its siege, never by itself (design/fazioni.md §4.2, the
        // seventh operation: step F3); the merchants' stalls still change hands or burn
        if super::factobj::hooks::SIEGE_FACS.contains(&f.as_str()) {
            continue;
        }
        if c.nodes[i].crisis_t < cat.r("campaign.crisis_turns").round() as u32 {
            continue;
        }
        let mut nb: Vec<String> = c.nodes[i]
            .next
            .iter()
            .filter_map(|&id| c.nodes[id].faction.clone())
            .filter(|g| *g != f && fac_alive(c, g) && fac_str(c, g) >= 3)
            .collect();
        nb.sort_by_key(|g| -fac_str(c, g));
        if let Some(g) = nb.first().cloned() {
            let n = &mut c.nodes[i];
            n.orig = Some(f.clone());
            n.faction = Some(g.clone());
            n.st = Some("occupato".into());
            n.crisis_t = 0;
            let t = format!("{} hanno preso {}: {} sono profughi.", fac_the(cat, &g, true), place_name(&c.nodes[i]), fac_the(cat, &f, false));
            c.say_news(t, "#ff9a7a");
        } else {
            c.nodes[i].st = Some("distrutto".into());
            let t = format!("Nessuno ha aiutato {} {}: i predoni l'hanno bruciato.", place_name(&c.nodes[i]), fac_of(cat, &f));
            c.say_news(t, "#ff9a7a");
        }
        add_str(c, cat, &f, -1, "un insediamento perso");
    }
    // 3. the strong spread (to no one's land, or a raid on a weaker neighbour); the weak pull back
    let ids: Vec<String> = cat.factions.iter().filter(|f| fac_alive(c, f) && c.fac.contains_key(*f)).cloned().collect();
    for f in ids {
        let s = fac_str(c, &f);
        if s >= 4 && c.dice.next() < cat.r("campaign.expand_chance") {
            let b: Vec<usize> = border_of(c, &f)
                .into_iter()
                .filter(|&m| {
                    // (not a settlement the Horde holds: it is the Horde's, not its faction's)
                    !busy_node(c, m)
                        && !super::ops::horde_holds(c, m)
                        && c.nodes[m].faction.as_ref().is_none_or(|g| fac_str(c, g) < s && c.nodes[m].st.as_deref() != Some("crisi"))
                })
                .collect();
            let Some(&m) = c.dice.pick(&b) else { continue };
            match c.nodes[m].faction.clone() {
                None => {
                    let n = &mut c.nodes[m];
                    n.faction = Some(f.clone());
                    n.st = Some("tranquillo".into());
                    n.orig = Some(f.clone());
                    n.crisis_t = 0;
                    let t = format!("{} si allargano: ora tengono {}.", fac_the(cat, &f, true), place_name(&c.nodes[m]));
                    c.say_news(t, &fac_ui_col(cat, &f));
                }
                Some(g) => {
                    c.nodes[m].st = Some("crisi".into());
                    c.nodes[m].crisis_t = 0;
                    let t = format!("{} razziano {} {}: chiedono aiuto.", fac_the(cat, &f, true), place_name(&c.nodes[m]), fac_of(cat, &g));
                    c.say_news(t, "#ffb060");
                }
            }
        } else if s <= 1 && c.dice.next() < cat.r("campaign.retreat_chance") {
            let z: Vec<usize> = (0..c.nodes.len())
                .filter(|&i| c.nodes[i].faction.as_deref() == Some(&f) && !busy_node(c, i) && c.nodes[i].next.iter().any(|&id| c.nodes[id].faction.as_deref() != Some(&f)))
                .collect();
            let Some(&m) = c.dice.pick(&z) else { continue };
            c.nodes[m].faction = None;
            c.nodes[m].st = None;
            let t = format!("{} sono troppo deboli: abbandonano {}.", fac_the(cat, &f, true), place_name(&c.nodes[m]));
            c.say_news(t, "#c8b89a");
        }
    }
}

// ---- Politics (iteration 160): ambitions, affinities, wars, deeds --------------------------------------------

/// Faction `f`'s enemies (`faction.<id>.foes`, design/fazioni.md 2.1, the director's D5): the rule of the third passes
/// only between them, one step only.
pub fn foes_of<'a>(cat: &'a Catalog, f: &str) -> &'a [String] {
    cat.foes.get(f).map_or(&[], Vec::as_slice)
}

/// Faction `f`'s enemy on the region's map, if it has one: its first enemy that holds sectors there (the army has
/// none).
pub fn enemy_of(cat: &Catalog, f: &str) -> Option<String> {
    foes_of(cat, f).iter().find(|e| cat.factions.contains(e)).cloned()
}

/// A faction's ambition: its name and its clock's slices (`AMBITIONS`).
pub fn ambition(f: &str) -> (&'static str, u32) {
    match f {
        "ratti" => ("il deposito", 4),
        "culto" => ("la reliquia", 4),
        "mercanti" => ("la strada", 5),
        "coloni" => ("l'acqua di tutti", 4),
        "disertori" => ("il passo", 4),
        _ => ("", 4),
    }
}

/// A sector taken by `f`: occupied if someone held it, quiet if no one did.
pub fn take_sector(c: &mut Camp, n: usize, f: &str) {
    let node = &mut c.nodes[n];
    match node.faction.clone() {
        Some(g) if g != f => {
            node.orig = Some(g);
            node.st = Some("occupato".into());
        }
        _ => {
            node.orig = node.orig.clone().or_else(|| Some(f.into()));
            node.st = Some("tranquillo".into());
        }
    }
    node.faction = Some(f.into());
    node.crisis_t = 0;
}

/// A full ambition clock fires: what it changes in the region, as the news line.
fn fire_ambition(c: &mut Camp, cat: &Catalog, f: &str) -> String {
    let n_ids = 0..c.nodes.len();
    match f {
        "ratti" => {
            let cities: Vec<usize> = n_ids
                .filter(|&i| {
                    let n = &c.nodes[i];
                    n.city && !n.lost && n.faction.as_deref() != Some(f) && !busy_node(c, i) && n.next.iter().any(|&id| c.nodes[id].faction.as_deref() == Some(f))
                })
                .take(2)
                .collect();
            for &n in &cities {
                take_sector(c, n, f);
            }
            add_str(c, cat, f, 1, "il deposito");
            let tail = match cities.len() {
                0 => String::new(),
                1 => " e una città presa".into(),
                k => format!(" e {k} città prese"),
            };
            format!("{} hanno trovato il deposito dell'esercito: armi nuove{tail}.", fac_the(cat, f, true))
        }
        "culto" => {
            if let Some(m) = border_of(c, f).into_iter().find(|&m| !busy_node(c, m)) {
                take_sector(c, m, f);
            }
            start_war(c, cat, f, "ratti");
            format!("{} hanno la reliquia: è crociata contro i Ratti.", fac_the(cat, f, true))
        }
        "mercanti" => {
            let mut k = 0;
            for i in n_ids {
                let n = &c.nodes[i];
                if n.road && !n.lost && !n.fin && n.id != 0 && n.faction.as_deref() != Some(f) && !busy_node(c, i) {
                    take_sector(c, i, f);
                    k += 1;
                }
            }
            c.toll = true;
            format!("{} controllano la strada grande ({k} settori): pedaggio per chi non è loro amico.", fac_the(cat, f, true))
        }
        "coloni" => {
            for i in n_ids {
                if c.nodes[i].wells && !c.nodes[i].lost && !busy_node(c, i) {
                    if c.nodes[i].faction.is_none() {
                        take_sector(c, i, f);
                    }
                    if c.nodes[i].faction.as_deref() == Some(f) {
                        c.nodes[i].st = Some("fiorente".into());
                    }
                }
            }
            format!("{} hanno rimesso in funzione i pozzi: i loro borghi fioriscono.", fac_the(cat, f, true))
        }
        "disertori" => {
            let mut k = 0;
            for i in n_ids {
                let n = &c.nodes[i];
                if n.pass && !n.lost && n.faction.as_deref() != Some(f) && !busy_node(c, i) {
                    take_sector(c, i, f);
                    k += 1;
                }
            }
            format!("{} tengono i passi ({k}): posti di blocco su ogni valle.", fac_the(cat, f, true))
        }
        _ => String::new(),
    }
}

/// The clocks at a new campaign.
pub fn init_clocks(c: &mut Camp, cat: &Catalog) {
    c.clocks.clear();
    for f in &cat.factions {
        c.clocks.insert(f.clone(), Clock { stage: 0, seg: 0, max: ambition(f).1 });
    }
}

/// What faction `f`'s clock is counting to (`None`: done, or the faction is gone).
pub fn clock_name(c: &Camp, cat: &Catalog, f: &str) -> Option<String> {
    let k = c.clocks.get(f)?;
    if !fac_alive(c, f) {
        return None;
    }
    if k.stage == 0 {
        return Some(ambition(f).0.into());
    }
    match enemy_of(cat, f) {
        Some(e) if k.stage == 1 && fac_alive(c, &e) => Some(format!("guerra ai {}", plural(cat, &e))),
        _ => None,
    }
}

/// Moves faction `f`'s clock by `d` (the world's turn, or a scheda's effect); a full clock fires.
pub fn clock_step(c: &mut Camp, cat: &Catalog, f: &str, d: i32) {
    if clock_name(c, cat, f).is_none() {
        return;
    }
    let Some(k) = c.clocks.get_mut(f) else { return };
    k.seg = (k.seg as i32 + d).clamp(0, k.max as i32) as u32;
    if k.seg < k.max {
        return;
    }
    if k.stage == 0 {
        let line = fire_ambition(c, cat, f);
        c.say_news(line, &fac_ui_col(cat, f));
        let k = c.clocks.get_mut(f).expect("the clock is there");
        k.stage = 1;
        k.seg = 0;
        k.max = 3;
    } else {
        if let Some(e) = enemy_of(cat, f) {
            start_war(c, cat, f, &e);
        }
        c.clocks.get_mut(f).expect("the clock is there").stage = 2;
    }
}

/// Two factions at war (both alive, not already).
pub fn start_war(c: &mut Camp, cat: &Catalog, a: &str, b: &str) {
    if !fac_alive(c, a) || !fac_alive(c, b) || at_war(c, a, b) {
        return;
    }
    c.wars.push(War { a: a.into(), b: b.into(), t: 0 });
    c.say_news(format!("Guerra: {} contro {}.", fac_the(cat, a, false), fac_the(cat, b, false)), "#ff7a6a");
}

/// Whether `a` and `b` are at war.
pub fn at_war(c: &Camp, a: &str, b: &str) -> bool {
    c.wars.iter().any(|w| (w.a == a && w.b == b) || (w.a == b && w.b == a))
}

/// The factions at war with `f`.
pub fn war_foes(c: &Camp, f: &str) -> Vec<String> {
    c.wars.iter().filter_map(|w| if w.a == f { Some(w.b.clone()) } else if w.b == f { Some(w.a.clone()) } else { None }).collect()
}

/// Each turn of the world (`politicsTurn`): the clocks, the wars that start and the wars that go on.
pub fn politics_turn(c: &mut Camp, cat: &Catalog) {
    if c.fac.is_empty() {
        return;
    }
    if c.clocks.is_empty() {
        init_clocks(c, cat);
    }
    for f in &cat.factions {
        if fac_alive(c, f) && c.dice.next() < cat.r("campaign.clock_base") + cat.r("campaign.clock_per_str") * f64::from(fac_str(c, f)) {
            clock_step(c, cat, f, 1);
        }
    }
    // enemies, both strong, sharing a border: war
    for f in &cat.factions {
        if let Some(e) = enemy_of(cat, f)
            && fac_alive(c, f)
            && fac_alive(c, &e)
            && fac_str(c, f) >= 3
            && fac_str(c, &e) >= 3
            && border_of(c, f).iter().any(|&n| c.nodes[n].faction.as_deref() == Some(e.as_str()))
        {
            start_war(c, cat, f, &e);
        }
    }
    for w in c.wars.clone() {
        if !fac_alive(c, &w.a) || !fac_alive(c, &w.b) || fac_str(c, &w.a) <= 1 || fac_str(c, &w.b) <= 1 {
            c.wars.retain(|x| x != &w);
            c.say_news(format!("Fine della guerra tra {} e {}.", fac_the(cat, &w.a, false), fac_the(cat, &w.b, false)), "#c8b89a");
            continue;
        }
        let Some(wi) = c.wars.iter().position(|x| x == &w) else { continue };
        c.wars[wi].t += 1;
        let t = c.wars[wi].t;
        let (sa, sb) = (f64::from(fac_str(c, &w.a)), f64::from(fac_str(c, &w.b)));
        let (att, def) = if c.dice.next() < sa / (sa + sb) { (w.a.clone(), w.b.clone()) } else { (w.b.clone(), w.a.clone()) };
        let targets: Vec<usize> = border_of(c, &att)
            .into_iter()
            .filter(|&n| {
                let st = c.nodes[n].st.as_deref();
                c.nodes[n].faction.as_deref() == Some(&def) && !busy_node(c, n) && st != Some("crisi") && st != Some("distrutto")
            })
            .collect();
        if let Some(&m) = c.dice.pick(&targets) {
            c.nodes[m].st = Some("crisi".into());
            c.nodes[m].crisis_t = 0;
            let line = format!("{} attaccano {} {}.", fac_the(cat, &att, true), place_name(&c.nodes[m]), fac_of(cat, &def));
            c.say_news(line, "#ffb060");
        }
        if t.is_multiple_of(2) {
            add_str(c, cat, &w.a, -1, "la guerra");
            add_str(c, cat, &w.b, -1, "la guerra");
        }
    }
    // the defender's name has gone round: who falls into crisis calls on the radio
    if c.deeds.get("difesi").copied().unwrap_or(0) >= 2
        && let Some(n) =
            (0..c.nodes.len()).find(|&i| c.nodes[i].st.as_deref() == Some("crisi") && c.nodes[i].crisis_t == 0 && c.nodes[i].faction.is_some() && !busy_node(c, i))
    {
        let f = c.nodes[n].faction.clone().unwrap_or_default();
        let line = format!("Radio da {} {}: chiamano il Difensore, sono in crisi.", place_name(&c.nodes[n]), fac_of(cat, &f));
        c.say_news(line, "#ffd36a");
    }
}

// ---- Deeds: what is said of the commander --------------------------------------------------------------------

/// The deeds: id, name, bad or good, the title they earn (`DEEDS`).
pub const DEEDS: [(&str, &str, bool, &str); 6] = [
    ("rapine", "rapine", true, "il Predone"),
    ("tradimenti", "tradimenti", true, "il Traditore"),
    ("abbandonati", "lasciati alla crisi", true, "quello che passa oltre"),
    ("difesi", "insediamenti difesi", false, "il Difensore"),
    ("liberati", "prigionieri liberati", false, "il Liberatore"),
    ("accolti", "profughi accolti", false, "l'amico dei profughi"),
];

/// One more deed `k`; on its second, the region starts talking.
pub fn add_deed(c: &mut Camp, k: &str, d: u32) {
    let v = c.deeds.entry(k.into()).or_default();
    *v += d;
    if *v == 2
        && let Some(x) = DEEDS.iter().find(|x| x.0 == k)
    {
        c.say_news(format!("Si comincia a parlare di te: {}.", x.3), if x.2 { "#ff9a7a" } else { "#9fe3a0" });
    }
}

/// The commander's name in the region: the deed done most, at least twice.
pub fn commander_title(c: &Camp) -> &'static str {
    let mut best = None;
    let mut bv = 1;
    for x in DEEDS {
        let v = c.deeds.get(x.0).copied().unwrap_or(0);
        if v > bv {
            bv = v;
            best = Some(x.3);
        }
    }
    best.unwrap_or("un comandante senza nome")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::catalog::tests::base;

    #[test]
    fn every_faction_takes_a_zone_of_zone_min_sectors_or_more_and_holds_it_quietly() {
        let cat = base();
        for seed in [2, 9, 77] {
            let c = Camp::new(&cat, seed);
            for f in &cat.factions {
                let z: Vec<&Node> = c.nodes.iter().filter(|n| n.faction.as_deref() == Some(f) && n.id != 0).collect();
                assert!(!z.is_empty(), "{f} has a zone (seed {seed})");
                assert!(z.len() <= 4, "{f}: {} sectors", z.len());
                assert!(z.iter().all(|n| n.st.as_deref() == Some("tranquillo") && n.orig.as_deref() == Some(f.as_str())));
                assert!((2..=4).contains(&c.fac[f].str));
            }
            assert!(c.nodes.iter().find(|n| n.fin).unwrap().faction.is_none(), "the army's camp is no faction's");
        }
    }

    #[test]
    fn the_front_razes_settlements_and_weakens_their_faction() {
        let cat = base();
        let mut c = Camp::new(&cat, 13);
        let held = c.nodes.iter().position(|n| n.id != 0 && n.faction.is_some() && !n.fin).unwrap();
        let f = c.nodes[held].faction.clone().unwrap();
        c.fac.get_mut(&f).unwrap().lost = 1; // the next loss is the second
        c.front = c.nodes[held].u + 0.2;
        let s0 = c.fac[&f].str;
        world_turn(&mut c, &cat);
        assert!(c.nodes[held].lost);
        assert_eq!(c.nodes[held].st.as_deref(), Some("distrutto"));
        assert!(c.fac[&f].str < s0 || c.fac[&f].str == 0, "front_loss_str sectors lost: one less strength");
        assert!(c.news.iter().any(|n| n.t.contains("L'Orda ha travolto")));
    }

    #[test]
    fn a_thriving_settlement_holds_the_front_one_turn() {
        let cat = base();
        let mut c = Camp::new(&cat, 13);
        let held = c.nodes.iter().position(|n| n.id != 0 && n.faction.is_some() && !n.fin).unwrap();
        c.nodes[held].st = Some("fiorente".into());
        c.front = c.nodes[held].u + 0.2;
        world_turn(&mut c, &cat);
        assert!(!c.nodes[held].lost && !c.overrun(held, None), "held this turn");
        c.moves += 1;
        world_turn(&mut c, &cat);
        assert!(c.nodes[held].lost, "and lost the next");
    }

    #[test]
    fn a_merchants_crisis_left_alone_ends_in_ruins_or_an_occupation() {
        let cat = base();
        let mut c = Camp::new(&cat, 5);
        let n = c.nodes.iter().position(|n| n.id != 0 && n.faction.is_some() && !n.fin && n.u > 0.5).unwrap();
        // (the merchants: a settlement the Horde can besiege falls only to its siege, design/fazioni.md §4.2)
        c.nodes[n].faction = Some("mercanti".into());
        c.nodes[n].st = Some("crisi".into());
        for _ in 0..cat.r("campaign.crisis_turns") as u32 {
            world_turn(&mut c, &cat);
        }
        let st = c.nodes[n].st.clone().unwrap();
        assert!(st == "distrutto" || st == "occupato", "{st}");
    }

    #[test]
    fn a_full_clock_fires_its_ambition_then_counts_to_war() {
        let cat = base();
        let mut c = Camp::new(&cat, 31);
        for _ in 0..ambition("mercanti").1 {
            clock_step(&mut c, &cat, "mercanti", 1);
        }
        assert!(c.toll, "the merchants hold the great road");
        assert_eq!(c.clocks["mercanti"].stage, 1);
        // their enemy is the Free Peoples (design/fazioni.md 2.1, D5)
        assert_eq!(clock_name(&c, &cat, "mercanti").as_deref(), Some("guerra ai Coloni"));
        for _ in 0..3 {
            clock_step(&mut c, &cat, "mercanti", 1);
        }
        assert!(at_war(&c, "mercanti", "coloni") || !fac_alive(&c, "coloni"));
        assert_eq!(clock_name(&c, &cat, "coloni").as_deref(), Some("l'acqua di tutti"));
    }

    #[test]
    fn a_faction_at_zero_strength_is_gone_and_its_land_in_ruins() {
        let cat = base();
        let mut c = Camp::new(&cat, 40);
        add_str(&mut c, &cat, "ratti", -9, "prova");
        assert!(!fac_alive(&c, "ratti"));
        assert!(c.nodes.iter().all(|n| n.faction.as_deref() != Some("ratti")));
        assert_eq!(clock_name(&c, &cat, "ratti"), None);
    }

    #[test]
    fn the_commander_earns_the_title_of_the_deed_done_most() {
        let mut c = Camp::new(&base(), 1);
        assert_eq!(commander_title(&c), "un comandante senza nome");
        add_deed(&mut c, "difesi", 1);
        add_deed(&mut c, "difesi", 1);
        assert_eq!(commander_title(&c), "il Difensore");
        assert!(c.news.iter().any(|n| n.t.contains("il Difensore")));
    }

    #[test]
    fn many_turns_of_the_world_keep_the_region_sound() {
        let cat = base();
        let mut c = Camp::new(&cat, 64);
        for _ in 0..12 {
            let next = c.reachable()[0];
            c.travel_to(&cat, next);
            c.enter(next);
        }
        for (f, x) in &c.fac {
            assert!((0..=5).contains(&x.str), "{f}");
        }
        assert!(c.news.len() <= 24);
    }
}
