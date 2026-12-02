// Tool: snapshot every content table of the JS prototype (ADR-0002, D1).
// Run it in the browser console of prototypes/rustline-commander/index.html (any served copy) with
// tools/balance/recv.py listening on 127.0.0.1:8771: it records which config.js keys each value reads,
// evaluates every table and posts extract.json. Then: python tools/balance/extract_from_js.py extract.json
(() => {
const R = new Set(); let rec = false;
for (const k of Object.keys(CONFIG)) { const c = CONFIG[k]; if (!c || typeof c !== 'object' || !('value' in c)) continue;
  let v = c.value; Object.defineProperty(c, 'value', { get() { if (rec) R.add(k); return v; }, set(x) { v = x; }, enumerable: true, configurable: true }); }
const ev = f => { R.clear(); rec = true; let v; try { v = f(); } catch (err) { v = { __err: String(err) }; } rec = false; return { v, reads: [...R] }; };
const clean = (o, d = 0) => { if (o === null || o === undefined) return null; if (typeof o === 'function') return undefined;
  if (typeof o !== 'object') return typeof o === 'number' ? +o.toFixed(6) : o; if (d > 5) return null;
  if (Array.isArray(o)) return o.map(x => clean(x, d + 1)).filter(x => x !== undefined);
  const r = {}; for (const k of Object.keys(o)) { const x = clean(o[k], d + 1); if (x !== undefined) r[k] = x; } return r; };
// a table entry: its plain fields, its zero-argument functions evaluated (with the tune keys they read), the rest named as hooks
const entry = (o, extra) => { const out = { fields: {}, reads: {}, hooks: [] };
  for (const k of Object.keys(o)) { const x = o[k];
    if (typeof x === 'function') { if (x.length === 0 && k !== 'model' && k !== 'build') { const r = ev(x); const c = clean(r.v); if (c !== undefined && (typeof c !== 'object' || c === null || !('__err' in c))) { out.fields[k] = c; if (r.reads.length) out.reads[k] = r.reads; continue; } } out.hooks.push(k); }
    else out.fields[k] = clean(x); }
  if (extra) for (const [k, f] of Object.entries(extra)) { const r = ev(f); out.fields[k] = clean(r.v); if (r.reads.length) out.reads[k] = r.reads; }
  return out; };
const T = {};
T.units = {}; for (const k of Object.keys(UT)) { const d = UT[k]; const e = { kind: k, team: d.team, veh: !!d.veh, tier: 1, rank: 0, alive: true, x: 0, z: 0 };
  T.units[k] = entry(d, { hp: () => unitHp(e), speed: () => baseSpeed(e) });
  if (ENEMY[k]) { const en = entry(ENEMY[k]); T.units[k].enemy = en; } }
const INF = ['rifle','sniper','mg','bazooka','ltgun','ltcoax','recruit','carbine','scout','pistol','hmg','tdgun','jeepmg'];
T.weapons = {}; for (const k of INF) { const r = ev(() => weapon(k)); T.weapons[k] = { fields: clean(r.v), reads: { '*': r.reads }, hooks: [], src: 'units.js weapon()' }; }
const REG = registry('weapon'); for (const k of Object.keys(REG)) { const r = ev(() => REG[k]()); T.weapons['horde_' + k] = { fields: clean(r.v), reads: { '*': r.reads }, hooks: [], src: 'registry weapon ' + k }; }
T.tank_weapons = {}; for (const k of Object.keys(WEAPONS)) { const r = ev(() => weaponStats(k)); const m = entry(WEAPONS[k]); T.tank_weapons[k] = { fields: Object.assign({}, m.fields, clean(r.v)), reads: Object.assign({ '*': r.reads }, m.reads), hooks: m.hooks }; }
{ const r = ev(() => secWeapon()); T.tank_weapons.coax = { fields: clean(r.v), reads: { '*': r.reads }, hooks: [] }; }
T.rounds = {}; for (const k of Object.keys(SHELLS)) T.rounds[k] = entry(SHELLS[k], typeof shellCost === 'function' ? { cost: () => shellCost(k) } : null);
T.armour = clean(ARMOUR);
T.jobs = clean(JOBS);
T.hulls = {}; for (const k of Object.keys(HULLS)) T.hulls[k] = entry(HULLS[k]);
T.std_systems = {}; for (const S of STD_SYSTEMS) T.std_systems[S.id] = entry(S);
T.systems = {}; for (const k of Object.keys(SYSTEMS)) T.systems[k] = entry(SYSTEMS[k], typeof systemCost === 'function' ? { cost: () => systemCost(k) } : null);
T.modules = {}; for (const k of Object.keys(MODULES)) T.modules[k] = entry(MODULES[k]);
T.factions = {}; for (const k of Object.keys(FACTIONS)) T.factions[k] = entry(FACTIONS[k]);
T.doctrines = {}; for (const k of Object.keys(DOCTRINE)) T.doctrines[k] = entry(DOCTRINE[k]);
T.formations = {}; for (const f of FORMS) T.formations[f.k] = entry(f);
T.q_train = clean(Q_TRAIN); T.foe_q = clean(FOE_Q);
T.config = {}; for (const k of Object.keys(CONFIG)) { const c = CONFIG[k]; T.config[k] = (c && typeof c === 'object') ? { value: c.value, min: c.min, max: c.max, step: c.step } : c; }
const js = JSON.stringify(T);
return fetch('http://127.0.0.1:8771/extract194.json', { method: 'POST', body: 'data:application/json;base64,' + btoa(unescape(encodeURIComponent(js))) }).then(r => r.text()).then(t => 'saved ' + t + ' bytes; units ' + Object.keys(T.units).length + ' weapons ' + Object.keys(T.weapons).length);
})()
