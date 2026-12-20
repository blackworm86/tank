//! The run simulated (production/piano-ia-bilanciamento.md, steps 6-8): a campaign of `sectors` sectors played by
//! the bench, again and again, our army carried from one to the next.
//!
//! Each sector's Horde is made as the campaign makes it, by its own functions on the shipped data: its camps
//! (`node.enemy + 1` of them, each at [`camp_tier`], its band of [`foe_quality`], [`camp_men`] men of
//! [`squad_kinds`] and [`camp_extras`]), its ambush groups ([`ambush_count`], [`ambush_kinds`]), the hunter waves that
//! come once the Horde finds the tank (one at `campaign.horde_time`, then one every `campaign.wave_every` while we are
//! still there after `sector_s` seconds: [`wave_men`], [`wave_tier`], [`wave_kinds`], [`hunters`]), and in the last
//! sector the last stand's waves ([`final_men`]). Each is one fight of the bench ([`Bench::play`]) between all our men
//! and our tank and that band: a camp assaulted in its cover, an ambush at close range in the open, a wave held from
//! light cover.
//!
//! Our army carries on as the campaign carries it: the fallen are lost for good (D-4) and replaced by recruits, the
//! men gain the experience their hits and kills give them ([`super::Outcome::xp`]), `progression.xp_camp` for each
//! camp taken and `progression.xp_sector` for each sector left, and their rank by `rank.<n>.xp`; the tank keeps its
//! damage, and the scrap (a raider `scrap_infantry`, a camp `scrap_camp` × its tier × `camp_destroy_k`, the sector's
//! mission `mission_scrap`) repairs it and buys men between sectors. The run is lost when the tank is.
//!
//! Not played: the map, the player's route and choices beyond `[run]`'s, the Horde's vehicles, the
//! commander, our trades' specials, upgrades of the tank. A rough model of a run, for the balance's shapes, not a
//! prediction of a player's.

use serde::Deserialize;

use super::{Bench, End, FightDef, Mode, mix};
use crate::{
    campaign::{
        catalog::Catalog,
        doctrine::foe_quality,
        sector::{ambush_count, ambush_kinds, camp_men, camp_tier, final_men, sector_tier, tier_men, wave_men, wave_tier},
    },
    content::data::Content,
    horde::trades::{camp_extras, hunters, patrol_kinds, squad_kinds, wave_kinds},
};

/// The doctrine of the bands the run meets: the Horde's own.
const DOCTRINE: &str = "orda";

/// `[run]` of `config/banco.toml`: how the run is played.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RunCfg {
    /// Runs played, each on its own seed.
    pub runs: u32,
    /// Sectors in a run, the last one the last stand.
    pub sectors: u8,
    /// Our hull.
    pub hull: String,
    /// The first squad's trades.
    pub start: Vec<String>,
    /// A new squad's trades, bought when the scrap is there and there is room for it.
    pub buy: Vec<String>,
    /// What a fallen man is replaced by.
    pub recruit: String,
    /// The gun's rounds the gunner fires on men, in this order, each as many as its share of the rack
    /// (`round.<id>.rack_share` × `gun.ammo`). The rack is full at the run's start and carried, as the game carries
    /// it: a camp taken leaves its crate (`camp_rounds`), and between sectors the rack takes `restock` rounds more,
    /// the few the wrecks, the hidden caches and the Horde's vehicles leave.
    pub rounds: Vec<String>,
    /// Rounds the rack takes back between two sectors, one of each of `rounds` in turn, never past `gun.ammo`.
    pub restock: u32,
    /// Seconds we stay in a sector: the hunter waves past `campaign.horde_time` come while we are there.
    pub sector_s: f32,
    /// The share of a sector's camps we assault (the rest we pass by).
    pub camps_k: f32,
    /// The share of the sector's roaming patrols (`build.patrol_count` × the sector's share, as the campaign) the
    /// tank meets on its way, each a meeting fight at `patrol_m`.
    pub patrols_met: f32,
    /// See `patrols_met`.
    pub patrol_m: f32,
    /// Our men's cover in the last stand, 0-2: the minute of `campaign.final_prep` spent on sandbags and nests.
    pub final_cover: u8,
    /// The commander assaults a camp only while our men are worth at least `assault_k` x its men (0: always): a man
    /// worth `worth[rank]` common raiders (`worth[0]` Base … `worth[3]` Élite; a recruit at rank 0 worth 1), the tank
    /// `rack_worth` for each round left in its rack.
    pub assault_k: f32,
    /// See `assault_k`.
    pub worth: Vec<f32>,
    /// See `assault_k`.
    pub rack_worth: f32,
    /// Starting distances, metres: a camp assaulted, an ambush sprung, a wave met.
    pub camp_m: f32,
    /// See `camp_m`.
    pub ambush_m: f32,
    /// See `camp_m`.
    pub wave_m: f32,
    /// The sector (from 1) whose start loses, in the runs that try it ([`Loss`]), our biggest squad or all of them.
    pub loss_at: u8,
}

impl Runs {
    /// The share of the runs that pass sector `s` (from 0) for the middle player: the mean of the gunner at his best
    /// and of the gun silent on men. `None` where fewer than a tenth of either's runs enter the sector: the mean of
    /// a handful of runs says nothing (read the gunner at his best alone there, `corsa_passa`).
    pub fn middle(&self, s: usize) -> Option<f32> {
        let enough = |r: &RunReport| r.entered.get(s).is_some_and(|e| *e * 10 >= r.runs);
        if !enough(&self.base) || !enough(&self.no_gun) {
            return None;
        }
        Some((self.base.pass(s)? + self.no_gun.pass(s)?) / 2.0)
    }
}

/// What the run takes from us at the start of `loss_at`, to see what a loss costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loss {
    /// Nothing.
    None,
    /// The biggest squad.
    One,
    /// Every squad: the tank alone.
    All,
}

/// The runs played four ways: as they come, with the gun silent on men, losing a squad, losing all of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Runs {
    /// As they come: the gunner sends the whole rack at the thickest knots he sees, every round where it does most.
    pub base: RunReport,
    /// The gun silent on men: the coax alone. A player's run lies between this and `base`.
    pub no_gun: RunReport,
    /// Losing the biggest squad at the start of `loss_at`.
    pub one: RunReport,
    /// Losing every squad there.
    pub all: RunReport,
    /// See [`RunCfg::loss_at`].
    pub loss_at: u8,
}

/// One of our men in the run.
#[derive(Clone, Debug, PartialEq)]
struct Man {
    kind: String,
    xp: f32,
    rank: u32,
    /// In the first squad from the start (the men whose ranks the run follows).
    first: bool,
}

/// What the runs give.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunReport {
    /// Runs played.
    pub runs: u32,
    /// By sector: runs that entered it and runs that left it with the tank.
    pub entered: Vec<u32>,
    /// See `entered`.
    pub passed: Vec<u32>,
    /// By sector: the Horde's men met, our men at the start, our men at its end (sums over the runs that entered;
    /// `ours_out` over those that passed).
    pub horde_men: Vec<f32>,
    /// See `horde_men`.
    pub ours_in: Vec<f32>,
    /// See `horde_men`.
    pub ours_out: Vec<f32>,
    /// By sector: the tank's integrity lost when it left (sum over the runs that passed).
    pub tank_out: Vec<f32>,
    /// By rank 1-3 (index 0-2): for each man of the first squad who reached it, the sector (from 1) he reached it
    /// in.
    pub rank_at: [Vec<u8>; 3],
    /// Men of the first squad, all runs.
    pub first_men: u32,
    /// By sector, by fight (0 camps, 1 ambushes, 2 hunter waves and the last stand, 3 patrols): our men fallen and
    /// the tank's integrity lost (sums over the runs that entered).
    pub lost_by: Vec<[f32; 4]>,
    /// See `lost_by`.
    pub tank_by: Vec<[f32; 4]>,
    /// By sector: the camps met and the camps the commander left alone, too strong for him (sums over the runs that
    /// entered).
    pub camps_met: Vec<f32>,
    /// See `camps_met`.
    pub camps_left: Vec<f32>,
    /// By sector: the experience of the first squad's men alive when it was left, each (`xp_n` of them).
    pub xp_first: Vec<Vec<f32>>,
    /// The ranks' thresholds of experience, rank 1 to 3.
    pub rank_xp: Vec<f32>,
}

impl RunReport {
    /// The share of the runs that entered sector `s` (from 0) and left it with the tank.
    pub fn pass(&self, s: usize) -> Option<f32> {
        let e = *self.entered.get(s)?;
        (e > 0).then(|| self.passed[s] as f32 / e as f32)
    }

    /// The median sector (from 1) a man of the first squad reached rank `r` (1-3) in, and the share of them who did.
    pub fn rank_sector(&self, r: usize) -> Option<(f32, f32)> {
        let v = self.rank_at.get(r.checked_sub(1)?)?;
        if v.is_empty() {
            return None;
        }
        let mut s = v.clone();
        s.sort_unstable();
        Some((f32::from(s[s.len() / 2]), v.len() as f32 / self.first_men.max(1) as f32))
    }
}

/// Plays `rc.runs` runs on `bench` (made over the config with `rc.hull` applied) and the shipped data, with `loss`;
/// `gun`: the gun fires `rc.rounds` on men.
pub fn play_runs(bench: &Bench, content: &Content, rc: &RunCfg, seed: u64, loss: Loss, gun: bool) -> RunReport {
    let cat = Catalog::from_content(content);
    let n = usize::from(rc.sectors.max(1));
    let mut rep = RunReport { runs: rc.runs, entered: vec![0; n], passed: vec![0; n], horde_men: vec![0.0; n], ours_in: vec![0.0; n], ours_out: vec![0.0; n], tank_out: vec![0.0; n], lost_by: vec![[0.0; 4]; n], tank_by: vec![[0.0; 4]; n], camps_met: vec![0.0; n], camps_left: vec![0.0; n], xp_first: vec![Vec::new(); n], ..Default::default() };
    rep.rank_xp = (1..=3).map(|r| cat.rank_xp.get(&r).copied().unwrap_or(0.0) as f32).collect();
    let cost = |k: &str| content.entry("unit", k).and_then(|e| e.num("cost")).unwrap_or(30.0) as f32;
    let tank_max = bench.cfg.combat.tank_hp;
    for run in 0..rc.runs {
        let mut rng = mix(seed ^ mix(u64::from(run) ^ 0x5e5));
        let mut roll = move || {
            rng = mix(rng);
            (rng >> 40) as f32 / (1u64 << 24) as f32
        };
        let mut squads: Vec<Vec<Man>> = vec![rc.start.iter().map(|k| Man { kind: k.clone(), xp: 0.0, rank: 0, first: true }).collect()];
        rep.first_men += rc.start.len() as u32;
        let (mut hurt, mut scrap) = (0.0f32, cat.r("economy.start_scrap") as f32);
        // rounds back in the rack, one of each of `rc.rounds` in turn, never past `gun.ammo`
        let refill = |rack: &mut Vec<String>, n: usize| {
            for k in 0..n {
                if rack.len() < bench.cfg.gun.ammo as usize && !rc.rounds.is_empty() {
                    rack.push(rc.rounds[k % rc.rounds.len()].clone());
                }
            }
        };
        // the rack full at the run's start, fired on men in the order of `rc.rounds`, carried from sector to sector
        let mut rack: Vec<String> = rc.rounds.iter().filter(|_| gun).flat_map(|id| {
            let share = bench.cfg.shell.iter().find(|d| &d.id == id).map_or(0.0, |d| d.rack_share);
            std::iter::repeat_n(id.clone(), (share * bench.cfg.gun.ammo as f32).round() as usize)
        }).collect();
        for s in 0..n {
            if s > 0 && gun {
                refill(&mut rack, rc.restock as usize);
            }
            if s + 1 == usize::from(rc.loss_at) {
                match loss {
                    Loss::None => {}
                    Loss::All => squads.clear(),
                    Loss::One => {
                        if let Some(i) = (0..squads.len()).max_by_key(|&i| squads[i].len()) {
                            squads.remove(i);
                        }
                    }
                }
            }
            rep.entered[s] += 1;
            rep.ours_in[s] += squads.iter().map(Vec::len).sum::<usize>() as f32;
            let fights = sector_bands(&cat, rc, (bench.cfg.build.patrol_count, bench.cfg.mission.roam_men, bench.cfg.mission.roam_men_more), s as u8, s + 1 == n, &mut roll);
            rep.horde_men[s] += fights.iter().map(|f| f.0.kinds.len()).sum::<usize>() as f32;
            let mut camps_taken = 0usize;
            let mut dead = false;
            for (k, (mut f, camp)) in fights.into_iter().enumerate() {
                if camp.is_some() {
                    rep.camps_met[s] += 1.0;
                    let worth: f32 = squads.iter().flatten().map(|m| if m.kind == rc.recruit && m.rank == 0 { 1.0 } else { rc.worth.get(m.rank as usize).copied().unwrap_or(1.0) }).sum::<f32>() + rack.len() as f32 * rc.rack_worth;
                    if worth < rc.assault_k * f.kinds.len() as f32 {
                        rep.camps_left[s] += 1.0;
                        continue;
                    }
                }
                let men: Vec<(usize, usize)> = squads.iter().enumerate().flat_map(|(q, sq)| (0..sq.len()).map(move |i| (q, i))).collect();
                f.ours = men.iter().map(|&(q, i)| squads[q][i].kind.clone()).collect();
                f.ranks = men.iter().map(|&(q, i)| squads[q][i].rank).collect();
                f.tank_hurt = hurt;
                f.gun = rack.clone();
                let fight_seed = mix(seed ^ mix((u64::from(run) << 16) ^ ((s as u64) << 8) ^ k as u64));
                let o = bench.play(&f, f.kinds.len(), fight_seed);
                // the director's trial (no round limit): the rack is never spent
                if bench.cfg.gun.counted() {
                    rack.drain(..o.gun_used.min(rack.len()));
                }
                let kind = if camp.is_some() { 0 } else if f.id == PATROL { 3 } else if matches!(f.mode, Mode::Stand) { 1 } else { 2 };
                rep.lost_by[s][kind] += o.alive.iter().filter(|a| !**a).count() as f32;
                rep.tank_by[s][kind] += (o.tank_lost - hurt).max(0.0);
                hurt = o.tank_lost;
                if hurt >= 1.0 - 1e-4 {
                    dead = true;
                    break;
                }
                for (j, &(q, i)) in men.iter().enumerate() {
                    squads[q][i].xp += o.xp.get(j).copied().unwrap_or(0.0);
                }
                // the fallen, from the back so the indices hold
                for &(q, i) in men.iter().enumerate().filter(|(j, _)| !o.alive.get(*j).copied().unwrap_or(true)).map(|(_, m)| m).rev() {
                    squads[q].remove(i);
                }
                squads.retain(|q| !q.is_empty());
                // the hunters of the clock pay nothing (design/ia-generale.md §4.3)
                if !f.hunters {
                    scrap += o.foes_lost as f32 * cat.r("economy.scrap_infantry") as f32;
                }
                if let Some(t) = camp
                    && matches!(o.end, End::Won | End::Repelled)
                {
                    camps_taken += 1;
                    scrap += cat.r("economy.scrap_camp") as f32 * f32::from(t) * cat.r("horde.camp_destroy_k") as f32;
                    // its crate of rounds, taken by the tank (src/campaign/economy.rs `camp_rounds`)
                    if gun {
                        let left = crate::campaign::economy::camp_rounds(&cat, "cleared", f64::from(roll()));
                        refill(&mut rack, left as usize);
                    }
                }
            }
            if dead {
                break;
            }
            rep.passed[s] += 1;
            rep.ours_out[s] += squads.iter().map(Vec::len).sum::<usize>() as f32;
            rep.tank_out[s] += hurt;
            scrap += cat.r("campaign.mission_scrap") as f32;
            // the sector left: its experience, the ranks (a recruit stops at the first)
            let gain = cat.r("progression.xp_sector") as f32 + cat.r("progression.xp_camp") as f32 * camps_taken as f32;
            for m in squads.iter_mut().flatten() {
                m.xp += gain;
                let cap = if m.kind == rc.recruit { 1 } else { 3 };
                let rank = cat.rank_xp.iter().filter(|(_, need)| f64::from(m.xp) >= **need).map(|(r, _)| *r).max().unwrap_or(0).min(cap);
                for r in (m.rank + 1)..=rank {
                    if m.first {
                        rep.rank_at[r as usize - 1].push(s as u8 + 1);
                    }
                }
                m.rank = m.rank.max(rank);
                if m.first {
                    rep.xp_first[s].push(m.xp);
                }
            }
            // between sectors: the tank repaired, the squads filled with recruits, a new squad when there is room
            let per_hp = cat.r("economy.repair_cost").max(1e-3) as f32;
            let fix = (hurt * tank_max).min(scrap / per_hp);
            hurt = (hurt - fix / tank_max.max(1.0)).max(0.0);
            scrap -= fix * per_hp;
            let size = cat.r("economy.squad_max_size") as usize;
            for q in squads.iter_mut() {
                while q.len() < size && scrap >= cost(&rc.recruit) {
                    scrap -= cost(&rc.recruit);
                    q.push(Man { kind: rc.recruit.clone(), xp: 0.0, rank: 0, first: false });
                }
            }
            let price: f32 = rc.buy.iter().map(|k| cost(k)).sum();
            if squads.len() < cat.r("campaign.max_squads") as usize && scrap >= price && !rc.buy.is_empty() {
                scrap -= price;
                squads.push(rc.buy.iter().map(|k| Man { kind: k.clone(), xp: 0.0, rank: 0, first: false }).collect());
            }
        }
    }
    rep
}

/// A patrol's fight, by its id.
const PATROL: &str = "pattuglia";

/// The bands of sector `col` (from 0) as fights of the bench, each with the camp's tier when it is a camp: its camps
/// and ambushes, then its hunter waves; in the last sector the last stand's waves.
/// `roam`: `build.patrol_count` and a patrol's men (`mission.roam_men`, `roam_men_more`).
fn sector_bands(cat: &Catalog, rc: &RunCfg, roam: (f64, usize, usize), col: u8, last: bool, roll: &mut impl FnMut() -> f32) -> Vec<(FightDef, Option<u8>)> {
    let tier = sector_tier(col);
    let mut out = Vec::new();
    let band = |kinds: Vec<&'static str>, q: u8, mode: Mode, start_m: f32, cover: u8, foe_cover: u8, hunt: bool| FightDef {
        id: "corsa".into(),
        kinds: kinds.iter().map(|k| (*k).to_owned()).collect(),
        foes_n: vec![kinds.len()],
        quality: q,
        mode,
        start_m,
        cover,
        foe_cover,
        tank: true,
        coax: true,
        hunters: hunt,
        ..Default::default()
    };
    if last {
        for k in 1..=cat.r("campaign.final_waves").max(1.0) as u32 {
            let t = (1 + k).min(3) as u8;
            let q = foe_quality(cat, t, DOCTRINE, col, f64::from(roll()));
            let kinds = squad_kinds(q, DOCTRINE, final_men(cat, k), roll);
            out.push((band(kinds, q, Mode::Hold, rc.wave_m, rc.final_cover, 0, false), None));
        }
        return out;
    }
    // the camps: node.enemy + 1 of them (src/campaign/region.rs), the first sector's enemy 1
    let up = u8::from(roll() < 0.4);
    let down = u8::from(roll() < 0.25);
    let enemy = if col == 0 { 1 } else { (1 + col / 3 + up).saturating_sub(down).clamp(1, 3) };
    let camps = usize::from(enemy) + 1;
    for i in 0..camps {
        if roll() >= rc.camps_k {
            continue;
        }
        let t = camp_tier(tier, i, camps);
        let q = foe_quality(cat, t, DOCTRINE, col, f64::from(roll()));
        let mut kinds = squad_kinds(q, DOCTRINE, camp_men(cat, t), roll);
        kinds.extend(camp_extras(t, roll));
        out.push((band(kinds, q, Mode::Assault, rc.camp_m, 0, 1, false), Some(t)));
    }
    // the roaming patrols met on the way (src/systems/mission.rs: `patrol_count` × the sector's share, src/campaign/
    // region.rs; 2 men and up to 2 more, the tier by the distance from the start, a third of the map each)
    let share = [0.0, 0.35, 0.7, 1.1][usize::from(enemy.min(3))];
    for _ in 0..(roam.0 * share).round().max(0.0) as usize {
        if roll() >= rc.patrols_met {
            continue;
        }
        let t = 1 + ((roll() * 3.0) as u8).min(2);
        let men = roam.1 + ((roll() * (roam.2 + 1) as f32) as usize).min(roam.2);
        let r = f64::from(roll());
        let (kinds, q) = patrol_kinds(t, r, false, men, roll);
        if !kinds.is_empty() {
            let mut f = band(kinds, q, Mode::Stand, rc.patrol_m, 0, 0, false);
            f.id = PATROL.into();
            out.push((f, None));
        }
    }
    for _ in 0..ambush_count(tier, 3, cat.r("tactics.ambush_groups") as usize) {
        out.push((band(ambush_kinds(tier), 2, Mode::Stand, rc.ambush_m, 0, 0, false), None));
    }
    // the hunters: the first at horde_time, then one every wave_every while we stay
    let (h, every) = (cat.r("campaign.horde_time") as f32, cat.r("campaign.wave_every").max(1.0) as f32);
    let waves = if rc.sector_s >= h { ((rc.sector_s - h) / every).floor() as u32 + 1 } else { 0 };
    for wn in 1..=waves {
        let t = wave_tier(cat, col, wn);
        let men = tier_men(cat, wave_men(cat, col, wn) as f64, t).round() as usize;
        let q = foe_quality(cat, t, DOCTRINE, col, f64::from(roll()));
        let r = f64::from(roll());
        let mut kinds = wave_kinds(q, DOCTRINE, men, wn, t, r, roll);
        hunters(&mut kinds, cat.r("horde.hunter_rpg") as f32);
        out.push((band(kinds, q, Mode::Hold, rc.wave_m, 1, 0, true), None));
    }
    out
}

/// The runs as Markdown: by sector, how many entered and passed, the Horde's men, ours, the tank's damage; when the
/// first squad's men reached their ranks; what a squad lost, and all of them, cost at `loss_at`.
pub fn runs_md(r: &Runs, rc: &RunCfg) -> String {
    use std::fmt::Write as _;
    let b = &r.base;
    let mut s = String::new();
    let _ = writeln!(s, "# Banco di prova: la corsa simulata\n");
    let _ = writeln!(s, "{} corse di {} settori, carro «{}», prima squadra {}; {:.0} s in ogni settore, {:.0}% delle tende provate (assaltate solo se le nostre forze bastano). Ogni tenda, pattuglia, imboscata e ondata è uno scontro del banco contro tutti i nostri uomini e il carro (`src/bench/run.rs`). Non giocati: mappa, percorso, mezzi dell'Orda, comandante, mestieri dei nostri, migliorie del carro.\n", b.runs, rc.sectors, rc.hull, rc.start.join(" + "), rc.sector_s, rc.camps_k * 100.0);
    let _ = writeln!(s, "| Settore | Entrate | Passato | Predoni incontrati | Nostri all'ingresso | Nostri all'uscita | Carro perso all'uscita |");
    let _ = writeln!(s, "|---:|---:|---:|---:|---:|---:|---:|");
    for i in 0..b.entered.len() {
        let (e, p) = (b.entered[i].max(1) as f32, b.passed[i].max(1) as f32);
        let _ = writeln!(s, "| {} | {} | {:.0}% | {:.1} | {:.1} | {:.1} | {:.0}% |", i + 1, b.entered[i], b.pass(i).unwrap_or(0.0) * 100.0, b.horde_men[i] / e, b.ours_in[i] / e, b.ours_out[i] / p, b.tank_out[i] / p * 100.0);
    }
    let finished = b.passed.last().copied().unwrap_or(0);
    let _ = writeln!(s, "\nCorse finite: {:.0}%. Qui il cannoniere manda tutta la rastrelliera sui gruppi più fitti che vede, ogni colpo dove fa di più: il meglio che un giocatore possa fare.\n", finished as f32 * 100.0 / b.runs.max(1) as f32);
    let ng = &r.no_gun;
    let _ = writeln!(s, "Dove si perde (medie sulle corse entrate): nostri caduti e carro perso, per tende / pattuglie / imboscate / ondate.\n");
    let _ = writeln!(s, "| Settore | Tende assaltate | Caduti alle tende | alle pattuglie | alle imboscate | alle ondate | Carro alle tende | alle pattuglie | alle imboscate | alle ondate |");
    let _ = writeln!(s, "|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for i in 0..b.entered.len() {
        let e = b.entered[i].max(1) as f32;
        let (l, t) = (b.lost_by[i], b.tank_by[i]);
        let _ = writeln!(s, "| {} | {:.1} di {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.0}% | {:.0}% | {:.0}% | {:.0}% |", i + 1, (b.camps_met[i] - b.camps_left[i]) / e, b.camps_met[i] / e, l[0] / e, l[3] / e, l[1] / e, l[2] / e, t[0] / e * 100.0, t[3] / e * 100.0, t[1] / e * 100.0, t[2] / e * 100.0);
    }
    let _ = writeln!(s);
    let _ = writeln!(s, "Esperienza degli uomini della prima squadra ancora vivi all'uscita (soglie dei gradi: {}).\n", b.rank_xp.iter().map(|x| format!("{x:.0}")).collect::<Vec<_>>().join(" / "));
    let _ = writeln!(s, "| Settore | Uomini | Esperienza: quarto basso | mediana | quarto alto |");
    let _ = writeln!(s, "|---:|---:|---:|---:|---:|");
    for (i, xs) in b.xp_first.iter().enumerate() {
        let mut v = xs.clone();
        v.sort_by(f32::total_cmp);
        let q = |f: f32| v.get(((v.len() as f32 - 1.0) * f).round() as usize).copied().unwrap_or(0.0);
        let _ = writeln!(s, "| {} | {} | {:.0} | {:.0} | {:.0} |", i + 1, v.len(), q(0.25), q(0.5), q(0.75));
    }
    let _ = writeln!(s);
    let _ = writeln!(s, "## Col cannone muto sui fanti (solo coassiale)\n");
    let _ = writeln!(s, "| Settore | Entrate | Passato | Nostri all'uscita | Carro perso all'uscita |");
    let _ = writeln!(s, "|---:|---:|---:|---:|---:|");
    for i in 0..ng.entered.len() {
        let p = ng.passed[i].max(1) as f32;
        let _ = writeln!(s, "| {} | {} | {:.0}% | {:.1} | {:.0}% |", i + 1, ng.entered[i], ng.pass(i).unwrap_or(0.0) * 100.0, ng.ours_out[i] / p, ng.tank_out[i] / p * 100.0);
    }
    let _ = writeln!(s, "\nCorse finite: {:.0}%. La corsa di un giocatore sta tra queste due tabelle: dove, lo dirà la prova del direttore.\n", ng.passed.last().copied().unwrap_or(0) as f32 * 100.0 / ng.runs.max(1) as f32);
    let _ = writeln!(s, "## Il giocatore medio\n");
    let _ = writeln!(s, "La media delle due corse, settore per settore: è la curva che il contratto vuole dal 75% al 55%. Un trattino dove col cannone muto arriva meno di una corsa su dieci: lì la media non dice niente, e vale la prima tabella.\n");
    let _ = writeln!(s, "| Settore | {} |", (1..=b.entered.len()).map(|i| i.to_string()).collect::<Vec<_>>().join(" | "));
    let _ = writeln!(s, "|---|{}", "---:|".repeat(b.entered.len()));
    let _ = writeln!(s, "| Passa | {} |\n", (0..b.entered.len()).map(|i| r.middle(i).map_or("—".to_owned(), |v| format!("{:.0}%", v * 100.0))).collect::<Vec<_>>().join(" | "));
    let _ = writeln!(s, "## I gradi della prima squadra\n");
    let _ = writeln!(s, "| Grado | Settore mediano | Uomini che ci arrivano |");
    let _ = writeln!(s, "|---|---:|---:|");
    for (k, name) in ["Esperto", "Veterano", "Élite"].iter().enumerate() {
        match b.rank_sector(k + 1) {
            Some((sec, share)) => {
                let _ = writeln!(s, "| {name} | {sec:.0} | {:.0}% |", share * 100.0);
            }
            None => {
                let _ = writeln!(s, "| {name} | — | 0% |");
            }
        }
    }
    let at = usize::from(r.loss_at.max(1)) - 1;
    let pct = |v: Option<f32>| v.map_or_else(|| "—".to_owned(), |v| format!("{:.0}%", v * 100.0));
    let _ = writeln!(s, "\n## Perdite all'inizio del settore {}\n", r.loss_at);
    let _ = writeln!(s, "| Come entra | Settore passato | Corse finite |");
    let _ = writeln!(s, "|---|---:|---:|");
    for (name, x) in [("con tutte le squadre", b), ("senza la squadra più grande", &r.one), ("col solo carro", &r.all)] {
        let _ = writeln!(s, "| {name} | {} | {:.0}% |", pct(x.pass(at)), x.passed.last().copied().unwrap_or(0) as f32 * 100.0 / x.runs.max(1) as f32);
    }
    s
}
