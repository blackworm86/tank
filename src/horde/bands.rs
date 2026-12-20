//! The Horde's small bands (design/ia-generale.md §2.1, step G1): the men of a camp, a wave or a patrol, the same men
//! as before, parted into bands of `band_max` at most, each with a leader and the specialist that gives it its role
//! ([`BandRole`]). A camp and a wave ask for the roles of the document's table ([`wanted`]); where the men bring no
//! such specialist, a rifleman or one of the rabble takes the trade. No Bevy, no dice of its own.

use crate::systems::command::BandRole;

/// The leader's trade, and the men who fill a band.
const RIFLE: &str = "r_rifle";
/// See [`RIFLE`].
const RABBLE: &str = "r_rabble";
/// The roles a band with no role asked of it takes from the specialists left over, the rarest first.
const NATURAL: [BandRole; 6] = [BandRole::Engineers, BandRole::Mortar, BandRole::Marksmen, BandRole::Assault, BandRole::AntiTank, BandRole::FireBase];

/// A band made: its role and its men's trades, the leader first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Formed {
    /// Its role.
    pub role: BandRole,
    /// Its men, the leader first.
    pub kinds: Vec<&'static str>,
}

/// What asks for bands by the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// A camp's men.
    Camp,
    /// A wave of hunters.
    Wave,
}

/// The roles a group of `tier` (1 to 3) asks for, in the order its bands are made (§2.1, «Come si compongono campi,
/// ondate e pattuglie»); `r` in 0..1 picks where the table gives a choice.
///
/// ```
/// use rustline::horde::bands::{wanted, Group};
/// use rustline::systems::command::BandRole::*;
/// assert_eq!(wanted(Group::Camp, 1, 0.0), [FireBase, AntiTank]);
/// assert_eq!(wanted(Group::Camp, 2, 0.2), [FireBase, AntiTank, Assault]);
/// assert_eq!(wanted(Group::Camp, 3, 0.8), [FireBase, AntiTank, Marksmen, Mortar]);
/// assert_eq!(wanted(Group::Wave, 1, 0.0), [AntiTank, FireBase]);
/// assert_eq!(wanted(Group::Wave, 2, 0.0), [AntiTank, FireBase, AntiTank]);
/// assert_eq!(wanted(Group::Wave, 3, 0.9), [AntiTank, FireBase, Pack]);
/// ```
pub fn wanted(group: Group, tier: u8, r: f32) -> Vec<BandRole> {
    use BandRole::{AntiTank, Assault, FireBase, Marksmen, Mortar, Pack};
    match (group, tier.clamp(1, 3)) {
        (Group::Camp, 1) => vec![FireBase, AntiTank],
        (Group::Camp, 2) => vec![FireBase, AntiTank, if r < 0.5 { Assault } else { Marksmen }],
        (Group::Camp, _) => vec![FireBase, AntiTank, if r < 0.5 { Assault } else { Marksmen }, Mortar],
        (Group::Wave, 1) => vec![AntiTank, FireBase],
        (Group::Wave, 2) => vec![AntiTank, FireBase, AntiTank],
        (Group::Wave, _) => vec![AntiTank, FireBase, if r < 0.5 { Assault } else { Pack }],
    }
}

/// The role the men of a band give it when none was asked: its rarest specialist's ([`form`] with no roles wanted).
///
/// ```
/// use rustline::horde::bands::role_of;
/// use rustline::systems::command::BandRole;
/// assert_eq!(role_of(&["r_rifle", "r_mg", "r_rifle", "r_rpg"]), BandRole::AntiTank);
/// assert_eq!(role_of(&["r_rifle", "dog", "dog"]), BandRole::Pack);
/// assert_eq!(role_of(&["r_rifle", "r_rabble"]), BandRole::Rifles);
/// ```
pub fn role_of(kinds: &[&str]) -> BandRole {
    let has = |role: BandRole| kinds.iter().any(|k| role.specialists().contains(k));
    NATURAL.into_iter().find(|r| has(*r)).unwrap_or(if has(BandRole::Pack) { BandRole::Pack } else { BandRole::Rifles })
}

fn take(pool: &mut Vec<&'static str>, kind: &str) -> Option<&'static str> {
    pool.iter().position(|k| *k == kind).map(|i| pool.remove(i))
}

/// One of the rabble, else a rifleman, from the back of the pool: the man who takes a trade the group lacks.
fn filler(pool: &mut Vec<&'static str>) -> Option<&'static str> {
    [RABBLE, RIFLE].into_iter().find_map(|kind| pool.iter().rposition(|k| *k == kind).map(|i| pool.remove(i)))
}

/// The men `men` parted into bands of `band_max` at most: as few bands as hold them all, the roles of `want` first,
/// then the roles the specialists left over give (a pack for dogs and kamikazes, riflemen with none). Each band gets a
/// leader (a rifleman, else one of the rabble) and its specialist, `at_n` of them for an anti-tank band; a role wanted
/// whose specialist the men lack takes a filler for it. The men left go to a band of their own trade's role with
/// room, else to the smallest. The same men come out as went in, but for the fillers who took a trade.
///
/// ```
/// use rustline::horde::bands::form;
/// use rustline::systems::command::BandRole::*;
/// // a camp of the first sectors: rabble and rifles, a kamikaze; it asks for a fire base and an anti-tank band
/// let men = ["r_rifle", "r_rabble", "r_rifle", "r_rabble", "r_rabble", "r_rifle", "r_rabble", "r_rabble", "r_rifle", "r_bomber"];
/// let bands = form(&men, &[FireBase, AntiTank], 6, 1);
/// assert_eq!(bands.len(), 2);
/// assert_eq!((bands[0].role, bands[0].kinds[0], bands[0].kinds.contains(&"r_mg")), (FireBase, "r_rifle", true));
/// assert_eq!((bands[1].role, bands[1].kinds[0], bands[1].kinds.contains(&"r_rpg")), (AntiTank, "r_rifle", true));
/// assert!(bands.iter().all(|b| b.kinds[1] == "r_rifle" || b.kinds[1] == "r_rabble"), "the second man, who may carry the radio, is no specialist");
/// assert_eq!(bands.iter().map(|b| b.kinds.len()).sum::<usize>(), men.len());
/// assert!(bands.iter().all(|b| b.kinds.len() <= 6));
/// // a patrol asks for nothing: its men make its role
/// assert_eq!(form(&["r_rifle", "r_rifle", "r_flame", "r_bomber", "r_rpg"], &[], 6, 1)[0].role, Assault);
/// ```
pub fn form(men: &[&'static str], want: &[BandRole], band_max: usize, at_n: usize) -> Vec<Formed> {
    let band_max = band_max.max(2);
    if men.is_empty() {
        return Vec::new();
    }
    let bands_n = men.len().div_ceil(band_max);
    let even = men.len().div_ceil(bands_n);
    let mut pool: Vec<&'static str> = men.to_vec();
    let mut out: Vec<Formed> = Vec::with_capacity(bands_n);
    for i in 0..bands_n {
        let has = |pool: &[&'static str], role: BandRole| pool.iter().any(|k| role.specialists().contains(k));
        let role = want.get(i).copied().unwrap_or_else(|| NATURAL.into_iter().find(|r| has(&pool, *r)).unwrap_or(if has(&pool, BandRole::Pack) { BandRole::Pack } else { BandRole::Rifles }));
        let mut kinds: Vec<&'static str> = take(&mut pool, RIFLE).or_else(|| take(&mut pool, RABBLE)).into_iter().collect();
        match role {
            BandRole::Rifles => {}
            // a pack takes the dogs and the kamikazes, an even band's worth of them
            BandRole::Pack => {
                while kinds.len() < even.min(band_max) {
                    let Some(k) = role.specialists().iter().find_map(|s| take(&mut pool, s)) else { break };
                    kinds.push(k);
                }
                if !kinds.iter().any(|k| role.specialists().contains(k)) && filler(&mut pool).is_some() {
                    kinds.push(role.specialists()[0]);
                }
            }
            _ => {
                let spec = role.specialists()[0];
                for _ in 0..if role == BandRole::AntiTank { at_n.clamp(1, band_max - 1) } else { 1 } {
                    if take(&mut pool, spec).is_some() || filler(&mut pool).is_some() {
                        kinds.push(spec);
                    }
                }
            }
        }
        out.push(Formed { role, kinds });
    }
    // the men left: the specialists first, to a band of their trade's role, then the fillers, to the smallest band
    pool.sort_by_key(|k| *k == RIFLE || *k == RABBLE);
    for k in pool {
        let room = |b: &Formed| b.kinds.len() < band_max;
        let own = (0..out.len()).filter(|&i| room(&out[i]) && out[i].role.specialists().contains(&k)).min_by_key(|&i| out[i].kinds.len());
        let Some(i) = own.or_else(|| (0..out.len()).filter(|&i| room(&out[i])).min_by_key(|&i| out[i].kinds.len())) else { break };
        out[i].kinds.push(k);
    }
    // a band whose specialist never came (no filler left to take the trade) is a band of riflemen
    for b in &mut out {
        if b.role != BandRole::Rifles && !b.kinds.iter().any(|k| b.role.specialists().contains(k)) {
            b.role = BandRole::Rifles;
        }
    }
    // the second man carries the band's radio when it has one: a filler, not the specialist, where there is one
    for b in &mut out {
        if b.kinds.len() >= 3
            && b.kinds[1] != RIFLE
            && b.kinds[1] != RABBLE
            && let Some(j) = (2..b.kinds.len()).find(|&j| b.kinds[j] == RIFLE || b.kinds[j] == RABBLE)
        {
            b.kinds.swap(1, j);
        }
    }
    out.retain(|b| !b.kinds.is_empty());
    out
}

/// A band of engineers of `n` men (§2.9): its leader, its engineer, riflemen to cover him.
///
/// ```
/// use rustline::horde::bands::engineers;
/// assert_eq!(engineers(4), ["r_rifle", "r_rifle", "r_eng", "r_rifle"]);
/// ```
pub fn engineers(n: usize) -> Vec<&'static str> {
    let mut out = vec![RIFLE; n.max(2)];
    let at = (out.len() - 1).min(2);
    out[at] = BandRole::Engineers.specialists()[0];
    out
}

/// How many bands of engineers a stage has for the share `x` of its level (`eng_bands`): the whole part, and one more
/// when `roll` falls under the rest.
///
/// ```
/// use rustline::horde::bands::engineer_bands;
/// assert_eq!((engineer_bands(0.5, 0.4), engineer_bands(0.5, 0.6), engineer_bands(1.0, 0.9), engineer_bands(1.5, 0.2)), (1, 0, 1, 2));
/// ```
pub fn engineer_bands(x: f32, roll: f32) -> usize {
    let x = x.max(0.0);
    x.floor() as usize + usize::from(roll < x.fract())
}
