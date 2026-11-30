// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-30
// The enemy's quality, doctrine and squad leaders (iteration 127, design/vehicle-modules-v2.md: "Nemici: livelli,
// dottrine e capisquadra"; the director chose proposal C). Every raider group has a quality 1-5 (sbandati,
// predoni, milizia, veterani, élite) rolled from its tier and the campaign's column, bent by the doctrine of the
// faction that holds the sector (the Iron Rats stay low, the deserters high, the Cult fanatical). The quality makes
// the squad (squadKinds), the men's training and experience, and the way they fight (tactics.js raiderRole reads
// e.q). Each group has a leader, marked over his head: when he falls the group loses heart and its coordination;
// the rabble scatter, the raiders fight on alone, the militia, the veterans and the elite name a new one in time.
'use strict';

/** The five qualities' names (index 1-5). */
const FOE_Q = ['', 'Sbandati', 'Predoni', 'Milizia', 'Veterani', 'Élite'];
/** The training class a quality gives its men (morale.js trainOf), unless the doctrine sets its own. */
const Q_TRAIN = { 1: 'rabble', 2: 'raider', 3: 'regular', 4: 'regular', 5: 'elite' };
/**
 * The doctrines: the qualities a faction fields (min-max), a shift on the roll (k), its own training (the Cult's
 * zealots), and its taste in men: rab (rabble share), dogs (a pack along), bomb (bombers), flame (flamethrowers).
 */
const DOCTRINE = {
  orda: { name: "l'Orda", min: 1, max: 5, k: 0 },
  ratti: { name: 'i Ratti di Ferro', min: 1, max: 3, k: -1, rab: 0.4, dogs: true },
  culto: { name: 'il Culto della Ruggine', min: 2, max: 5, k: 0, train: 'fanatic', bomb: true, flame: true },
  disertori: { name: 'i Disertori', min: 3, max: 5, k: 1 },
  milizia: { name: 'la milizia', min: 2, max: 3, k: 0 },
};
/**
 * The doctrine of faction f's own fighters (the merchants' and settlers' are militia), or with no f of the raiders in
 * this sector: the holder's when it is the Rats, the Cult or the deserters, the Horde's under anyone else.
 */
function sectorDoctrine(f) {
  if (f) return f === 'ratti' || f === 'culto' || f === 'disertori' ? f : f === 'mercanti' || f === 'coloni' ? 'milizia' : 'orda';
  const h = state.node && state.node.faction;
  return h === 'ratti' || h === 'culto' || h === 'disertori' ? h : 'orda';
}
/**
 * A group's quality for tier t (1-3) under doctrine doc: the tier, one more in the campaign's last two columns, one
 * more with foe_q_up, one less with foe_q_down, the doctrine's shift, kept within the doctrine's range.
 */
function foeQuality(t, doc) {
  const D = DOCTRINE[doc] || DOCTRINE.orda, col = state.node ? state.node.col : 0, r = rng();
  const q = (t || 1) + (col >= 6 ? 1 : 0) + (r < tune.foe_q_up ? 1 : r > 1 - tune.foe_q_down ? -1 : 0) + D.k;
  return Math.max(D.min, Math.min(D.max, q));
}
/** Sets group g's doctrine and quality, once (tier t): the first raider set down asks for it. */
function groupQuality(g, t) {
  g.doc = g.doc || sectorDoctrine(g.fac);
  if (!g.q) g.q = foeQuality(t, g.doc);
  return g.q;
}
/**
 * The men of a squad of quality q under doctrine doc, n of them, the leader first: the rabble a mob with a few
 * rifles; the raiders rifles, a machine gun, a rocket; the militia two that cover, two that move, a machine gun and a
 * rocket; the veterans add an anti-tank pair and a sniper; the elite assault with flamers and rockets.
 */
function squadKinds(q, doc, n) {
  const D = DOCTRINE[doc] || DOCTRINE.orda, out = ['r_rifle'];
  const T = {
    1: ['r_rabble', 'r_rifle', 'r_rabble', 'r_rabble', 'r_rifle', 'r_rabble', 'r_rabble', 'r_rifle'],
    2: ['r_mg', 'r_rifle', 'r_rpg', 'r_rifle', 'r_rifle', 'r_rifle', 'r_rpg', 'r_rifle'],
    3: ['r_mg', 'r_rifle', 'r_rifle', 'r_rpg', 'r_rifle', 'r_mg', 'r_rifle', 'r_rpg'],
    4: ['r_mg', 'r_rifle', 'r_rpg', 'r_sniper', 'r_rifle', 'r_rpg', 'r_mg', 'r_rifle'],
    5: ['r_mg', 'r_flame', 'r_rpg', 'r_rifle', 'r_rpg', 'r_sniper', 'r_rifle', 'r_flame'],
  }[q] || [];
  for (let i = 1; i < n; i++) {
    let k = T[(i - 1) % T.length];
    if (D.rab && k === 'r_rifle' && rng() < D.rab) k = 'r_rabble';
    if (D.bomb && k === 'r_rifle' && q <= 3 && rng() < 0.3) k = 'r_bomber';
    if (D.flame && k === 'r_rifle' && q >= 3 && rng() < 0.25) k = 'r_flame';
    out.push(k);
  }
  if (D.dogs && rng() < 0.6) for (let i = 0; i < 2; i++) out.push('dog');
  return out;
}
/**
 * A raider joins group g (run.js addRaider): his quality, training and level from the group's; the first soldier on
 * foot is its leader (a level more, lead_hp times the health).
 */
function joinDoctrine(g, e, tier) {
  if (!g || e.team !== 1) return;
  const q = groupQuality(g, tier); e.q = q;
  if (!hasMorale(e)) return;
  if (!TRAIN_OF[e.kind]) e.train = (DOCTRINE[g.doc] && DOCTRINE[g.doc].train) || Q_TRAIN[q];
  e.rank = foeRank(Math.max(1, q - 1)) + (q >= 5 ? 1 : 0); e.rank = Math.min(3, e.rank); e.mor = null;
  if (!g.leader && !e.fixed && e.kind !== 'dog') makeLeader(g, e, true);
}
/** Makes e the leader of g (fresh: set down so, with the extra level and health). */
function makeLeader(g, e, fresh) {
  g.leader = e; e.leader = true; g.leaderless = null;
  if (fresh) { e.rank = Math.min(3, (e.rank || 0) + 1); e.maxhp = Math.round(e.maxhp * tune.lead_hp); e.hp = e.maxhp; e.mor = null; }
}
/** True when group g fights as one: its leader alive (a group with no leader at all never had one to lose). */
function led(g) { return !g || !g.leader || (g.leader.alive && g.leader.surr == null); }
/**
 * The leader of g is down: his men lose lead_mor of morale (more the rawer they are); the rabble scatter, the others
 * lose their coordination until a new leader is named (lead_repl_q seconds; the raiders never name one).
 */
function leaderDown(g) {
  if (g.leaderless) return;
  g.leaderless = state.t;
  const K = [0, 1.6, 1, 0.7, 0.4, 0.25][g.q || 2], ms = g.members.filter(m => m.alive && hasMorale(m));
  for (const m of ms) moraleHit(m, tune.lead_mor * K);
  if (g.alert || g.known) say('Radio', g.q <= 1 ? 'Il capobanda è a terra: gli sbandati scappano!' : 'Abbiamo abbattuto il loro caposquadra!', '#9fe3a0');
  if ((g.q || 2) <= 1) for (const m of ms) { m.role = 'retreat'; m.roleT = -99; g.scattered = true; }
  for (const m of ms) if (m.role === 'flank') m.role = 'pin'; // no one to lead the flank
}
/** Each plan (tactics.js groupPlan): a new leader for the militia, the veterans and the elite once lead_repl_q has passed. */
function leaderUpkeep(g) {
  if (!g.leaderless || (g.q || 2) < 3) return;
  if (state.t - g.leaderless < tune['lead_repl_' + Math.min(5, g.q)]) return;
  const ms = g.members.filter(m => m.alive && hasMorale(m) && !m.fixed && m.surr == null && m.kind !== 'dog').sort((a, b) => (b.rank || 0) - (a.rank || 0));
  if (!ms.length) return;
  makeLeader(g, ms[0], false);
  if (g.alert) say('Radio', 'Intercettato: hanno un nuovo caposquadra.', '#ff9a7a');
}
on('kill', e => { if (e.leader && e.group && e.group.leader === e) leaderDown(e.group); });
/** True when it is e's half's turn to move (fire and movement, the militia and up): the halves swap every bound_time. */
function boundsNow(e) { const g = e.group; return !g || (g.boundHalf || 0) === (e.half || 0); }
/** Each plan: the halves of a group of quality 3 or more swap their turn to move. */
function boundUpkeep(g) { if ((g.q || 2) >= 3 && state.t - (g.boundT || -99) > tune.bound_time) { g.boundT = state.t; g.boundHalf = 1 - (g.boundHalf || 0); } }
/**
 * A rocket man of the militia and up waits to fire at a hull until his group's machine gun has fired in the last 3 s
 * (the heads are down), unless no machine gun of his group is left.
 */
function rocketWaits(e, t) {
  const g = e.group; if (!g || (g.q || 2) < 3 || !t || !t.veh) return false;
  const mgs = g.members.filter(m => m.alive && m.kind === 'r_mg'); if (!mgs.length) return false;
  return !mgs.some(m => state.t - (m.firedT || -99) < 3);
}
/** An elite rifleman's grenade: every foe_nade_cd seconds at the nearest of ours on foot he sees (or in a building) within grenade_range. */
function foeGrenade(e) {
  if ((e.q || 2) < 5 || e.kind !== 'r_rifle' || e.veh || e.inside || state.t - (e.nadeT ?? -99) < tune.foe_nade_cd) return;
  let best = null, bd = tune.grenade_range ** 2;
  for (const o of state.ents) {
    if (!o.alive || o.team !== 0 || o.veh || o.inside || o.kind === 'tank') continue;
    const d = dist2(e, o); if (d < 9 || d >= bd) continue;
    if (o.garrison || canSee(e, o)) { bd = d; best = o; }
  }
  if (!best) return;
  e.nadeT = state.t;
  const D = Math.sqrt(bd), tx = best.x + (rng() - 0.5) * 1.6, tz = best.z + (rng() - 0.5) * 1.6;
  launch({ kind: 'mortar', grenade: true, team: 1, owner: e, dmg: tune.grenade_damage, blast: tune.grenade_blast, dtype: 'frag' }, e.x, e.y + 1.7, e.z, tx, best.y + 0.6, tz, D / (1.1 + D / 24), 14);
  floatText(e.x, e.y + 2.4, e.z, 'granata!', '#ff9a7a');
}
/** The radio's first word on a group: who they are (the quality and the doctrine). */
function groupSitrep(g) {
  if (g.sitrep || !g.q) return; g.sitrep = true;
  const D = DOCTRINE[g.doc] || DOCTRINE.orda;
  say('Radio', FOE_Q[g.q] + (g.doc && g.doc !== 'orda' ? ' (' + D.name + ')' : '') + ': ' + ['', 'una banda senza ordine.', 'predoni, il solito.', 'si muovono a coppie, coprendosi.', 'gente addestrata, attenti ai fianchi.', "truppe d'assalto, non si arrendono."][g.q], g.q >= 4 ? '#ff7a6a' : '#ffb08a');
}
