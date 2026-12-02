// PROTOTYPE - NOT FOR PRODUCTION
// Question: guidare il carro, anticipare la torretta lenta e dirigere squadre fragili entro il raggio radio su un terreno che si sbriciola è divertente per un run da 15-20 minuti?
// Date: 2026-11-26
// The order menu: right-click shows the orders that fit what is under the mouse. (split from sim.js: docs/architecture/rustline-modular-plan.md)
'use strict';

// ---- The order menu: right-click shows the orders that fit what is under the mouse ---------------------
/** Menu layout, shared by the drawing and the mouse. */
const MENU = { w: 300, row: 26, head: 26, pad: 6, foot: 36 };
/** Every order the selected squads can take at the clicked point (an enemy, a building, the own vehicle, open ground). */
function menuItems(g, append) {
  const sel = selectedSquads(), tk = state.tank, p = g.p, items = [];
  if (g.sector) return sectorItems(g, sel); // iteration 121: a dragged sector, for machine gunners (sectors.js)
  if (append) { // a stop on the drawn path: how to get there
    const n = Math.max(1, ...sel.map(sq => sq.order.t === 'move' && !sq.order.done && sq.order.pts ? sq.order.pts.length - (sq.order.i || 0) + 1 : 1));
    if (g.tgt && g.tgt.alive) { // Shift + right click on an enemy: what the path does about it
      const t = g.tgt, nm = UT[t.kind].name.toLowerCase(), has = sel.some(sq => sq.order.t === 'move' && !sq.order.done), last = n - 1;
      const sent = k => () => { const c = legAll(k); if (c) { sfx('radio'); mark(t.x, t.z, 0x9fd8ff); } else say('Radio', 'Prima traccia un percorso (click destro, poi Shift + click destro per le tappe).', '#e0a070'); };
      items.push({ key: 'G', label: 'Sopprimilo lungo il tratto ' + last, col: '#9fd8ff', desc: DESC.legSupp, off: !has, act: sent((o, p) => { p.supp = t; if (p.fire === 'none') p.fire = null; }) });
      items.push({ key: 'F', label: 'All\'arrivo: fermi lì, fuoco su di lui', col: '#ff8a6a', desc: DESC.final, off: !has, act: sent(o => { o.final = t; }) });
      items.push({ key: 'K', label: 'Entrambe le cose', col: '#ffb070', desc: DESC.both, off: !has, act: sent((o, p) => { p.supp = t; if (p.fire === 'none') p.fire = null; o.final = t; }) });
      return items;
    }
    items.push({ key: 'V', label: 'Tappa ' + n + ': vai', desc: DESC.move, act: () => issueOrder('move', true, p, g.face) });
    items.push({ key: 'N', label: 'Tappa ' + n + ': vai senza sparare', col: '#b8b0a0', desc: DESC.nofire, act: () => { if (issueOrder('move', true, p, g.face)) legAll((o, q) => { q.fire = 'none'; }); } });
    if (sel.some(sq => alive(sq).some(m => !m.veh))) items.push({ key: 'R', label: 'Tappa ' + n + ': vai al riparo', col: '#b9f59a', desc: DESC.cover, act: () => issueOrder('cover', true, p, g.face) });
    items.push({ key: 'F', label: 'Tappa ' + n + ': assalto', col: '#ff8a6a', desc: DESC.assault, act: () => issueOrder('attack', true, p, g.face, null) });
    return items;
  }
  return quickMenuItems(g, sel);
}
/**
 * The obvious order for what is under the mouse (iteration 115, design/vehicle-modules-v2.md: "Squadre, fase 2"), given
 * by a quick right-click and first in the menu: an enemy, attack; a building, go in; the command tank, climb in or
 * follow; a transport, climb on; the ground, go there into cover (an aggressive squad: assault there).
 */
function primaryOrder(g, sel) {
  const tk = state.tank, p = g.p, ms = sel.flatMap(sq => alive(sq)), inf = ms.some(m => !m.veh), riders = ms.some(m => canRide(m) && !m.inside);
  const onTank = Math.hypot(p.x - tk.x, p.z - tk.z) < tk.rad + 0.9 || (g.fu === tk && !g.tgt); // iteration 120: the tank under the cursor too, not only under the ground point
  const all = f => () => { let any = false; for (const sq of sel) { if (inRadio(sq)) { f(sq); any = true; } else say(sq.name, 'Fuori portata radio: non vi sentiamo.', '#e0a070'); } if (any) sfx('radio'); };
  // iteration 184: a right click on an escort post round the tank (its ring, shown while giving orders) puts the squads there
  const jp = !g.tgt && g.sx != null ? escortPostAt(g.sx, g.sy) : -1;
  if (jp >= 0) return { key: 'Z', label: 'Scorta: ' + escortPoint(jp, tk).name, col: '#4fe3e0', desc: DESC.follow, act: () => { for (const sq of sel) assignPost(sq, jp); } };
  const rv = !g.tgt && !onTank ? rideAt(p) || (g.fu && g.fu !== tk && seatsOf(g.fu) > 0 ? g.fu : null) : null; // the vehicle under the cursor too
  // iteration 144 (the director: "non c'è modo di far scendere i soldati da jeep e half track"): a right click on the
  // vehicle the squad rides, or on its own transport carrying men, gets them down
  if (rv && (ms.some(m => m.rideOn === rv) || (ms.includes(rv) && ridersOf(rv).length))) return { key: 'U', label: 'Scendi dal mezzo', col: '#4fe3e0', desc: DESC.getoff, act: all(quickOut) };
  if (rv && ms.some(m => canRide(m) && !m.inside)) return { key: 'J', label: 'Sali su ' + UT[rv.kind].name + ' (' + Math.max(0, rideFree(rv)) + ' posti)', col: '#4fe3e0', desc: DESC.ride, off: rideFree(rv) <= 0, act: all(sq => { if (alive(sq).some(m => canRide(m))) orderRide(sq, rv); }) };
  if (onTank) return riders && tankStats().seats > 0 ? { key: 'B', label: 'Sali a bordo (' + Math.max(0, seatsFree()) + ' posti)', desc: DESC.board, act: () => { let any = false; for (const sq of sel) if (inRadio(sq)) any = orderBoard(sq) || any; if (any) sfx('radio'); } }
    : { key: 'Z', label: 'Seguimi', desc: DESC.follow, act: all(orderFollow) };
  if (g.tgt) return { key: 'F', label: 'Attacca: ' + UT[g.tgt.kind].name.toLowerCase(), col: '#ff8a6a', desc: DESC.attack, act: () => issueOrder('attack', false, p, g.face, g.tgt) };
  const b = inf ? buildingAt(p.x, p.z) : null;
  if (b) {
    if (!b.ruined && buildingWalls(b) < b.walls0 * tune.garrison_ruin) b.ruined = true;
    const fo = bldFoes(b); if (!b.ruined && fo.length) { const fl = sel.reduce((a, sq) => a + Math.max(0, sq.flashes ?? tune.squad_flashes), 0); return { key: 'Y', label: 'Assalta l\'edificio' + (fl ? ' (flashbang ' + fl + ')' : ''), col: '#ff8a6a', desc: DESC.storm(), act: () => { let any = false; for (const sq of sel) if (inRadio(sq)) any = orderStorm(sq, b) || any; else say(sq.name, 'Fuori portata radio: non vi sentiamo.', '#e0a070'); if (any) sfx('radio'); } }; } // iteration 118
    if (!b.ruined) return { key: 'Y', label: 'Entra nell\'edificio (' + b.occ.length + '/' + b.cap + ')', col: '#b9f59a', desc: DESC.enter, act: () => issueOrder(null, false, p, g.face, null) }; // iteration 121: dragged, they hold that side
  }
  if (sel.every(sq => alive(sq).some(m => m.kind === 'sniper'))) return { key: 'V', label: 'Appostati qui', col: '#b9f59a', desc: DESC.perch, act: all(sq => orderPerch(sq, p.x, p.z, g.face)) }; // iteration 116
  if (sel.some(sq => postureOf(sq).k === 'aggr')) return { key: 'F', label: 'Assalto fin qui', col: '#ff8a6a', desc: DESC.assault, act: () => issueOrder('attack', false, p, g.face, null) };
  return { key: 'V', label: inf ? 'Vai qui, al riparo' : 'Vai qui', col: '#b9f59a', desc: inf ? DESC.cover : DESC.move, act: () => issueOrder(inf ? 'cover' : 'move', false, p, g.face) };
}
/**
 * The menu held open (iteration 115): at most four rows. The obvious order, then up to two that fit what is under the
 * mouse and the squads' trades (out of a building or off a vehicle, repair, suppress, grenade, the machine gun's nest,
 * smoke, pick up, escort), then fall back to the tank (or hold, on the tank). The rest is the posture's (squad card, I).
 */
function quickMenuItems(g, sel) {
  const tk = state.tank, p = g.p, ms = sel.flatMap(sq => alive(sq));
  const onTank = Math.hypot(p.x - tk.x, p.z - tk.z) < tk.rad + 0.9 || (g.fu === tk && !g.tgt); // iteration 120: the tank under the cursor too, not only under the ground point
  const all = f => () => { let any = false; for (const sq of sel) { if (inRadio(sq)) { f(sq); any = true; } else say(sq.name, 'Fuori portata radio: non vi sentiamo.', '#e0a070'); } if (any) sfx('radio'); };
  const has = k => sel.some(sq => inRadio(sq) && alive(sq).some(m => m.kind === k && !m.inside && !m.rideOn));
  const sendTask = (k, t, msg) => () => { const m = pickDoer(sel, k, p.x, p.z); if (!m) { say('Radio', 'Nessuno libero per farlo, o fuori portata radio.', '#e0a070'); return; } giveTask(m, t(), msg); };
  const extra = [];
  { const rodeV = ms.filter(m => seatsOf(m) > 0 && ridersOf(m).length), inB = ms.some(m => m.garrison), onV = ms.some(m => m.rideOn) || rodeV.length > 0;
    if (inB || onV) extra.push({ key: 'U', label: inB && onV ? 'Esci e scendi' : inB ? 'Esci dall\'edificio' : 'Scendi dal mezzo', col: '#4fe3e0', desc: inB && !onV ? 'Escono dalla porta e si fermano fuori.' : DESC.getoff, act: all(quickOut) });
    if (ms.some(m => m.inside)) extra.push({ key: 'U', label: 'Scendi dal carro', desc: 'Chi è a bordo scende accanto al carro comando.', act: () => unloadSelected() }); }
  const fu = g.fu, vfix = onTank ? (tk.hp < tk.maxhp ? tk : null) : fu && fu.veh && fu.hp < fu.maxhp ? fu : null;
  if (vfix && has('eng')) extra.push({ key: 'Y', label: 'Ripara: ' + (vfix === tk ? 'il carro' : UT[vfix.kind].name), col: '#9fd8ff', desc: DESC.fix, act: sendTask('eng', () => ({ k: 'fix', v: vfix }), 'Il geniere va a riparare.') });
  if (g.tgt) {
    const nm = UT[g.tgt.kind].name.toLowerCase();
    extra.push({ key: 'G', label: 'Soppressione su: ' + nm, col: '#9fd8ff', desc: DESC.suppress, act: () => issueOrder('suppress', false, p, g.face, g.tgt) });
    if (has('eng')) extra.push({ key: 'C', label: 'Granata su: ' + nm, col: '#ffd36a', desc: DESC.nade, act: sendTask('eng', () => ({ k: 'nade', x: g.tgt.x, z: g.tgt.z }), 'Granata in arrivo!') });
  }
  if (!onTank && !g.tgt && (has('mg') || has('eng'))) extra.push({ key: 'J', label: has('mg') ? 'Piazza la mitragliatrice qui' : 'Fortifica qui', col: '#e0c890', desc: DESC.fortify, act: () => issueOrder('fortify', false, p, g.face) });
  if (!onTank) { const left = sel.reduce((a, sq) => a + Math.max(0, sq.smokes ?? tune.squad_smokes), 0);
    if (left) extra.push({ key: 'K', label: 'Fumogeno qui (' + left + ')', col: '#cfc8bd', desc: DESC.smoke(), act: () => { const sq2 = sel.find(sq => inRadio(sq) && (sq.smokes ?? tune.squad_smokes) > 0); const m = sq2 && pickDoer([sq2], null, p.x, p.z); if (!m) { say('Radio', 'Nessuno libero per lanciarlo, o fuori portata radio.', '#e0a070'); return; } giveTask(m, { k: 'smoke', x: p.x, z: p.z }, 'Fumogeno!'); } }); }
  const pk = !onTank && !g.tgt ? pickupAt(p.x, p.z) : null;
  if (pk) extra.push({ key: 'Y', label: 'Raccogli: ' + (pk.ammo ? 'cassa di munizioni' : pk.loot ? 'cassa' : pk.value + ' rottami'), col: '#ffd36a', desc: DESC.fetch, act: sendTask(null, () => ({ k: 'fetch', p: pk }), 'Lo prendiamo e lo portiamo al carro.') });
  if (g.fr && !onTank) { const u = g.fr, nm = u.veh ? UT[u.kind].name : u.squad ? u.squad.name : UT[u.kind].name; extra.push({ key: 'Z', label: 'Scorta: ' + nm, col: '#9fe3a0', desc: DESC.escort, act: all(sq => orderEscort(sq, u)) }); }
  if (onTank && tankStats().seats > 0) extra.unshift({ key: 'Z', label: 'Seguimi', desc: DESC.follow, act: all(orderFollow) }); // on the tank: climb in first, or follow
  // iteration 120 (the director: "manca entra nel carro o sali su jeep/half track"): wherever the click, the menu offers to
  // climb into the command tank and onto the squad's own transport, first of the extras
  const riders = ms.some(m => canRide(m) && !m.inside), under = rideAt(p) || g.fu;
  const own = sel.map(sq => transportOf(sq)).filter(v => v && rideFree(v) > 0 && v !== under);
  if (riders && own.length) extra.unshift({ key: 'J', label: own.length === 1 ? 'Sali su ' + UT[own[0].kind].name + ' (' + rideFree(own[0]) + ' posti)' : 'Salite sui vostri mezzi', col: '#4fe3e0', desc: DESC.ride, act: all(sq => { const v = transportOf(sq); if (v && rideFree(v) > 0) orderRide(sq, v); }) });
  if (riders && !onTank && tk.alive && tankStats().seats > 0) extra.unshift({ key: 'B', label: 'Sali sul carro (' + Math.max(0, seatsFree()) + ' posti)', desc: DESC.board, off: seatsFree() <= 0, act: () => { let any = false; for (const sq of sel) if (inRadio(sq)) any = orderBoard(sq) || any; else say(sq.name, 'Fuori portata radio: non vi sentiamo.', '#e0a070'); if (any) sfx('radio'); } });
  const items = [primaryOrder(g, sel)];
  // iteration 153 (approved: "Avanti in ricognizione"): on the tank, a squad with men on foot can go ahead of it
  if (onTank && tk.alive && ms.some(m => !m.veh)) items.push({ key: 'R', label: 'Avanti in ricognizione', col: '#9fd8ff', desc: DESC.recon(), act: all(orderRecon) });
  // iteration 144: getting off a vehicle or out of a building is never pushed off the menu by the climb-on rows
  extra.sort((a, b) => (b.key === 'U') - (a.key === 'U'));
  for (const it of extra) { if (items.length >= 3) break; if (!items.some(o => o.label === it.label)) items.push(it); }
  items.push(onTank ? { key: 'H', label: 'Fermi qui', desc: DESC.hold, act: all(orderHold) } : { key: 'B', label: 'Ripiega sul carro', col: '#ff9a7a', desc: DESC.retreat, act: all(sq => orderRetreat(sq)) });
  return items;
}
/** What each order does, shown at the menu's foot under the highlighted row. */
const DESC = {
  recon: () => 'Vanno ' + Math.round(tune.recon_ahead) + ' m davanti al carro, in silenzio e di riparo in riparo; al primo contatto si fermano al coperto e dicono cosa vedono e dove.',
  sector: () => 'Ci vanno e tengono il settore della freccia (' + Math.round(tune.watch_arc) + '°, il cecchino ' + Math.round(tune.sector_arc_sniper) + '°): sparano a chi ci entra, mirando meglio; a chi arriva entro ' + Math.round(tune.sector_close) + ' m rispondono comunque.',
  areaSupp: () => 'Ci vanno e tengono un fuoco continuo sulla punta della freccia, anche senza vedere nessuno: chi è entro ' + tune.supp_area_r + ' m resta inchiodato a terra.',
  storm: () => 'Vanno alla porta, lanciano dentro un flashbang (i nemici restano storditi ' + Math.round(tune.flash_time) + ' s) ed entrano: dentro si combatte da vicino. ' + Math.round(tune.squad_flashes) + ' flashbang per squadra a settore.',
  perch: 'Il cecchino cerca lì vicino il posto più alto con la visuale libera, lontano dal nemico; il compagno resta con lui.',
  nade: 'Il geniere più vicino si avvicina a tiro e lancia una granata lì: le schegge passano coperture e finestre.',
  smoke: () => 'Un soldato lancia un fumogeno lì: per ' + Math.round(tune.smoke_nade_time) + ' s i nemici non vedono attraverso. ' + Math.round(tune.squad_smokes) + ' per squadra a settore.',
  fix: 'Il geniere va accanto al mezzo e lo ripara, lontano dal fuoco e pagando in rottami.',
  heal: 'Il medico va dal ferito e lo cura finché ha bende.',
  fortify: 'La squadra va lì: i genieri mettono sacchi di sabbia, i mitraglieri scavano il nido, verso il nemico o dove trascini.',
  fetch: 'Il soldato più vicino va a prenderlo e lo porta al carro; se cade, resta dove è caduto.',
  retreat: 'Corrono al carro senza fermarsi a sparare e si mettono dietro lo scafo, dal lato lontano dal nemico.',
  watch: () => 'Vanno lì e restano: sparano solo a chi entra nell\'arco di ' + Math.round(tune.watch_arc) + '° (trascina per orientarlo), mirando meglio.',
  escort: 'Restano alle spalle di quell\'unità, nella loro formazione, e la seguono dove va.',
  move: 'Ci vanno per la via più rapida, senza cercare riparo; in marcia sparano secondo le regole d\'ingaggio.',
  cover: 'Ci vanno e si mettono dietro la copertura migliore lì vicino, rivolti verso la freccia trascinata o verso il nemico.',
  assault: 'Avanzano fin qui sparando a ciò che incontrano, senza fermarsi né cercare riparo. Rapido ma esposto.',
  ambush: () => 'Si appostano al coperto e restano nascosti (il nemico li vede solo entro ' + tune.ambush_reveal + ' m). Aprono il fuoco tutti insieme quando il nemico arriva a ' + Math.round(tune.ambush_trigger * 100) + '% della loro portata, con mira migliore per 4 s.',
  stop: 'La squadra ci passa dopo l\'ultima tappa del percorso (anche Shift + click destro).',
  nofire: 'Ci vanno senza sparare un colpo, qualunque siano le regole d\'ingaggio: per passare senza farsi notare. Arrivati, tornano alle regole d\'ingaggio.',
  legSupp: 'Mentre percorrono il tratto verso l\'ultima tappa tracciata tengono il nemico sotto fuoco di soppressione (anche senza vederlo, se a tiro).',
  final: 'Arrivati all\'ultima tappa si fermano lì, rivolti al nemico, e gli sparano finché cade; poi tornano alle regole d\'ingaggio e ingaggiano il prossimo.',
  both: 'Soppressione sul nemico lungo il tratto verso l\'ultima tappa, poi fermi lì a sparargli finché cade.',
  follow: 'Seguono il carro comando restandogli dietro; se ingaggiati si fermano a combattere al riparo.',
  hold: 'Si fermano dove sono e sparano secondo le regole d\'ingaggio.',
  attack: 'Si avvicinano finché il bersaglio è a tiro e in vista, poi gli sparano anche se le regole d\'ingaggio dicono di non sparare. Abbattuto, si fermano.',
  suppress: 'Se serve si portano appena a tiro, poi restano lì e tengono il bersaglio sotto fuoco continuo, anche senza vederlo: ogni colpo, a segno o no, lo sopprime (mira e passo peggiori). Abbattuto, smettono.',
  board: 'La fanteria sale nel carro comando: viaggia al sicuro e scende dove serve.',
  ride: 'La fanteria raggiunge il mezzo (jeep, half track) e sale finché ci sono posti. A bordo va dove va il mezzo e spara con le sue armi dai finestrini, meno precisa in corsa. Sul mezzo della sua squadra, gli ordini alla squadra li porta il mezzo.',
  getoff: 'Chi è a bordo scende accanto al mezzo e si ferma lì.',
  enter: 'Entrano e sparano dalle finestre: l\'edificio li protegge finché non crolla.',
};
/** Opens the menu at the mouse for the order gesture g (its point, its dragged bearing, its enemy). */
/** The menu's keys (iteration 120): the rows are numbered 1, 2, 3... top to bottom, the same keys every time. */
function menuKeys(items) {
  items.forEach((it, i) => { it.key = i < 9 ? String(i + 1) : ''; });
  return items;
}
function openMenu(g, append) {
  const items = menuKeys(menuItems(g, append)); if (!items.length) return;
  // the foot: what the highlighted order does, as tall as the longest explanation needs
  const lines = Math.max(2, ...items.map(it => it.desc ? wrap(it.desc, MENU.w - 24, 11).length : 1)), foot = MENU.foot + (lines - 2) * 13;
  const h = MENU.head + items.length * MENU.row + MENU.pad + foot;
  const x = Math.min(MS.x + 6, W - MENU.w - 8), y = Math.max(8, Math.min(MS.y + 6, H - h - 8));
  const n = selectedSquads().length;
  state.menu = { g, append, x, y, h, foot, lines, items, p: g.p, face: g.face, title: append && g.tgt && g.tgt.alive ? 'Percorso → ' + UT[g.tgt.kind].name.toLowerCase() : (append ? 'Percorso · ' : '') + (n > 1 ? n + ' squadre' : selectedSquads()[0].name), sel: -1, mx: MS.x, my: MS.y };
}
/** The next order row that can be picked from row k, going dir (1 down, -1 up), wrapping round. */
function menuStep(m, k, dir) {
  for (let s = 1; s <= m.items.length; s++) { const j = ((k < 0 && dir < 0 ? 0 : k) + dir * s + m.items.length * 2) % m.items.length; if (!m.items[j].off && m.items[j].act) return j; }
  return -1;
}
/** Which menu row is under the mouse (-1: none). */
function menuHover() {
  const m = state.menu; if (!m) return -1;
  if (MS.x < m.x || MS.x > m.x + MENU.w || MS.y < m.y + MENU.head) return -1;
  const k = Math.floor((MS.y - m.y - MENU.head) / MENU.row); return k >= 0 && k < m.items.length ? k : -1;
}
/**
 * The menu's input: a click on a row or its number sends the order; Tab (Shift+Tab back) or the arrows move the
 * highlighted row and Enter or Space sends it; the mouse moving over a row highlights it; Esc or a click outside closes it.
 */
function menuInput() {
  const m = state.menu; let pick = null;
  if (MS.x !== m.mx || MS.y !== m.my) { m.mx = MS.x; m.my = MS.y; const k = menuHover(); if (k >= 0 && !m.items[k].off) m.sel = k; }
  const back = down.has('ShiftLeft') || down.has('ShiftRight');
  if (pressed('Tab')) m.sel = menuStep(m, m.sel, back ? -1 : 1);
  if (pressed('ArrowDown')) m.sel = menuStep(m, m.sel, 1);
  if (pressed('ArrowUp')) m.sel = menuStep(m, m.sel, -1);
  if ((pressed('Enter') || pressed('NumpadEnter') || pressed('Space')) && m.sel >= 0) pick = m.items[m.sel];
  for (const it of m.items) if (!pick && !it.off && it.act && it.key && (pressed('Digit' + it.key) || pressed('Numpad' + it.key))) { pick = it; break; }
  if (!pick && MS.lp) {
    const k = menuHover(); MS.lp = false; MS.drag = null; state.menuBlock = true; // this click is the menu's, not the cannon's
    if (k < 0) { if (!(MS.x >= m.x && MS.x <= m.x + MENU.w && MS.y >= m.y && MS.y <= m.y + m.h)) state.menu = null; return; }
    pick = m.items[k];
  }
  if (MS.lr) MS.lr = false;
  if (pressed('Escape')) { state.menu = null; return; }
  if (pick && !pick.off && pick.act) {
    if (pick.keep) { pick.act(); const k = m.items.indexOf(pick); m.items = menuKeys(menuItems(m.g, m.append)); m.sel = Math.min(k, m.items.length - 1); return; } // a setting: the next one, and the menu stays
    state.menu = null; pick.act();
  }
}
/** WASD (or the arrows) slide the view over the map, at a speed that follows the zoom. */
function panCamera(dt) {
  const ax = (down.has('KeyD') || down.has('ArrowRight') ? 1 : 0) - (down.has('KeyA') || down.has('ArrowLeft') ? 1 : 0);
  const az = (down.has('KeyW') || down.has('ArrowUp') ? 1 : 0) - (down.has('KeyS') || down.has('ArrowDown') ? 1 : 0);
  const v = tune.pause_pan * cam.dist / 84 * dt, sy = Math.sin(cam.vyaw ?? cam.yaw), cy = Math.cos(cam.vyaw ?? cam.yaw); // the view's real bearing (iteration 109)
  cam.x += (cy * ax - sy * az) * v; cam.z += (-sy * ax - cy * az) * v;
  cam.x = Math.max(0, Math.min(world.N, cam.x)); cam.z = Math.max(0, Math.min(world.N, cam.z));
  cam.y += (Math.min(40, hAt(cam.x, cam.z)) - cam.y) * Math.min(1, dt * 3);
}
/**
 * Space: the tactical pause (Comando mode), the one place orders are given. Time stops; the squads are
 * picked and told what to do, the view moves with WASD; the orders start the moment play resumes.
 */
function setTacticalPause(on) {
  state.tpause = on; state.mode = on ? 'cmd' : 'tank'; MS.drag = null; state.gest = null;
  if (!on) { state.menu = null; state.dragSoldier = null; } state.cardDrag = null;
  const before = state.pauseOrders || new Map(), n = on ? 0 : state.squads.filter(sq => before.has(sq) && before.get(sq) !== sq.order).length;
  state.pauseOrders = on ? new Map(state.squads.map(sq => [sq, sq.order])) : null; // to tell at the resume who got new orders
  say('Radio', on ? 'Pausa tattica: scegli le squadre e dai gli ordini; partono quando riprendi (Spazio).' : n ? 'Ordini ricevuti, si parte!' : 'Si riprende.', '#ffd27a');
}
function enemyUnderMouse() {
  let best = null, bd = 26 * 26;
  for (const e of state.ents) {
    if (!e.alive || e.team !== 1 || hiddenFoe(e)) continue;
    const p = toScreen(e.x, e.y + 1, e.z); if (!p.on) continue;
    const d = (p.x - MS.x) ** 2 + (p.y - MS.y) ** 2; if (d < bd) { bd = d; best = e; }
  }
  return best;
}
function friendlyUnderMouse() {
  let best = null, bd = 24 * 24;
  for (const e of state.ents) {
    if (!e.alive || !e.squad || e.inside) continue;
    const p = toScreen(e.x, e.y + 1, e.z); if (!p.on) continue;
    const d = (p.x - MS.x) ** 2 + (p.y - MS.y) ** 2; if (d < bd) { bd = d; best = e; }
  }
  return best;
}
function selectSquad(sq, add) {
  if (!add) for (const s of state.squads) s.selected = false;
  if (!sq) return;
  if (!alive(sq).length) { say('Radio', sq.name + ': nessuno risponde.', '#e0a070'); return; }
  if (!inRadio(sq)) { say(sq.name, 'Fuori portata radio.', '#e0a070'); sq.selected = false; return; }
  sq.selected = true; sfx('radio');
}
