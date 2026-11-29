# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/asset-pipeline.md): the board, to follow every asset through the phases.
#   python tools/asset-pipeline/board.py        (build_all.sh runs it last)
# Reads what the pipeline already holds - the specs, the build reports and previews in out/, out/check.json, the packed
# catalog, the concepts and the evidence - and what the game still draws in code (hulls, units, module looks), and
# writes out/board.html: one page, no network, the data inside. It shows; it decides nothing (the checks do that).
import os, re, json, glob, struct, time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..'))
GAME = os.path.join(ROOT, 'prototypes', 'rustline-commander')
OUT = os.path.join(HERE, 'out')

PHASES = [
    ('Catalogo', 'una scheda per unità, con il suo ruolo nel gioco'),
    ('Concept', 'tavola Gemini / Nano Banana scelta, in references/concepts'),
    ('Specifica', 'misure in metri e agganci: assets/specs/<id>.json'),
    ('Kit a nodi', 'i gruppi Geometry Nodes che la specifica usa (kit.py)'),
    ('Build', 'Blender senza finestra: .glb, .blend, anteprima (build.py)'),
    ('Controllo', 'contratto, budget, ingombro, provenance, matrice (check.py)'),
    ('In gioco', 'nel catalogo impacchettato, montato per ruolo (js/assets.js)'),
    ('Animazione', 'cingoli, sospensioni, antenne, esplosione; scheletro per i soldati'),
]
FAMILY = {'hull': 'Scafi', 'unit': 'Unità', 'look': 'Moduli', 'soldier': 'Soldati'}
NAMES = {'hull:apc': 'APC di comando', 'hull:light': 'Carro leggero (scafo del giocatore)', 'hull:mbt': 'Carro principale (scafo del giocatore)',
         'unit:apc': 'APC alleato', 'unit:jeep': 'Jeep', 'unit:ltank': 'Carro leggero alleato', 'unit:td': 'Cacciacarri', 'unit:htrack': 'Semicingolato',
         'soldier:all': 'Soldati (scheletro unico, clip con nomi fissi)'}
STEP = ['Aggiungi il ruolo a una specifica', 'Genera la tavola (prompt in design/models-plan.md) e salvala in references/concepts',
        'Scrivi assets/specs/<id>.json leggendo le misure dal concept', 'Aggiungi a kit.py i gruppi che mancano',
        'Lancia la build', 'Correggi ciò che il controllo segnala', 'Dai alla specifica il campo "use" e rilancia la build',
        'Animazione da fare']


def rel(p):  # a path from the board's folder (out/), for the page's images
    return os.path.relpath(p, OUT).replace('\\', '/')


def read(p):
    return open(p, encoding='utf-8').read()


def glb_nodes(path):
    b = open(path, 'rb').read(); n = struct.unpack('<I', b[12:16])[0]
    return json.loads(b[20:20 + n]).get('nodes', [])


def code_roles():
    """What the game asks for (and draws in code until a model covers it): hull looks, unit kinds, module looks."""
    view = read(os.path.join(GAME, 'js', 'view.js')); mods = read(os.path.join(GAME, 'js', 'modules.js'))
    roles = []
    m = re.search(r'const HULL_DIM = \{(.*?)\n\};', mods, re.S)
    for h in re.findall(r'^\s+(\w+): \{', m.group(1) if m else '', re.M): roles.append(('hull:' + h, NAMES.get('hull:' + h, h)))
    body = view[view.find('function modelFor'):]; body = body[:body.find('\n}\n')]
    for k in dict.fromkeys(re.findall(r"e\.kind === '(\w+)'", body)):
        if k != 'tank': roles.append(('unit:' + k, NAMES.get('unit:' + k, k)))
    for f in sorted(glob.glob(os.path.join(GAME, 'js', 'content', '**', '*.js'), recursive=True)):
        for i, n in re.findall(r"registerModule\('(\w+)',\s*\{\s*name:\s*'([^']+)'", read(f)): roles.append(('look:' + i, n))
    roles.append(('soldier:all', NAMES['soldier:all']))
    return roles


def main():
    cp = os.path.join(OUT, 'check.json')
    chk = json.load(open(cp, encoding='utf-8')) if os.path.exists(cp) else {'passed': None, 'fails': [], 'matrix': {}, 'time': '-'}
    mp = os.path.join(GAME, 'assets', 'models', 'models.js'); packed = read(mp) if os.path.exists(mp) else ''
    tools_t = max(os.path.getmtime(os.path.join(HERE, f)) for f in ('kit.py', 'build.py'))
    assets, covered = [], set()
    for sp in sorted(glob.glob(os.path.join(GAME, 'assets', 'specs', '*.json'))):
        s = json.load(open(sp, encoding='utf-8'))
        if 'id' not in s: continue
        sid = s['id']; vid = sid; glb = os.path.join(GAME, 'assets', 'models', sid + '.glb')
        if s.get('fitted'):  # a fitted module: one model per hull; the board shows the first, and lists the hulls
            vs = sorted(glob.glob(os.path.join(GAME, 'assets', 'models', sid + '@*.glb')))
            if vs: glb = vs[0]; vid = os.path.basename(vs[0])[:-4]
            s['notes'] = s.get('notes', '') + ' Variants: ' + (', '.join(os.path.basename(v)[:-4] for v in vs) or 'none yet') + '.'
        rp = os.path.join(OUT, vid + '.report.json')
        report = json.load(open(rp, encoding='utf-8')) if os.path.exists(rp) else {}
        fails = [f for f in chk.get('fails', []) if f.startswith(sid + ':')]
        concept = s.get('concept'); has_c = bool(concept) and os.path.exists(os.path.join(ROOT, concept))
        fam = s['family']; module = fam == 'module'
        built = os.path.exists(glb); fresh = built and os.path.getmtime(glb) >= max(os.path.getmtime(sp), tools_t)
        ph = ['ok', 'ok' if has_c else 'todo', 'ok', 'ok' if report.get('by_kit') else 'todo',
              'ok' if fresh else ('warn' if built else 'todo'), 'fail' if fails else ('ok' if chk.get('passed') is not None and built else 'todo'),
              'ok' if ((f'"{sid}"' in packed or f'"{sid}@' in packed) and s.get('use')) else 'todo',
              'na' if module else ('ok' if s.get('running') else 'todo')]
        sockets = []
        if built:
            for n in glb_nodes(glb):
                if n.get('name', '').startswith('SOCK.'): sockets.append({'name': n['name'], 'size': (n.get('extras') or {}).get('size')})
        for u in s.get('use', []): covered.add(u)
        assets.append({
            'id': sid, 'name': s.get('name', sid), 'family': fam, 'group': 'Moduli' if module else 'Scafi',
            'status': s.get('status', 'abbozzo'), 'use': s.get('use', []), 'phases': ph, 'fails': fails,
            'tris': report.get('tris'), 'budget': s.get('budget'), 'byKit': report.get('by_kit', {}), 'warnings': report.get('warnings', []),
            'concept': rel(os.path.join(ROOT, concept)) if has_c else None,
            'preview': rel(os.path.join(OUT, vid + '.png')) if os.path.exists(os.path.join(OUT, vid + '.png')) else None,
            'evidence': [rel(os.path.join(ROOT, e)) for e in s.get('evidence', []) if os.path.exists(os.path.join(ROOT, e))],
            'fits': s.get('fits'), 'size': s.get('size'), 'running': s.get('running'), 'sockets': sockets, 'notes': s.get('notes', ''),
            'files': {'spec': os.path.relpath(sp, ROOT).replace('\\', '/'), 'glb': os.path.relpath(glb, ROOT).replace('\\', '/'),
                      'blend': os.path.relpath(os.path.join(OUT, vid + '.blend'), ROOT).replace('\\', '/')},
            'cmd': f'bash tools/asset-pipeline/build_all.sh {sid}',
            'built': time.strftime('%Y-%m-%d %H:%M', time.localtime(os.path.getmtime(glb))) if built else None,
        })
    backlog = [{'id': r, 'name': n, 'group': FAMILY[r.split(':')[0]], 'status': 'in codice', 'use': [r],
                'phases': ['ok'] + ['todo'] * 7} for r, n in code_roles() if r not in covered]
    styles = [rel(p) for p in sorted(glob.glob(os.path.join(ROOT, 'references', 'concepts', 'stile', '*')))]
    data = {'time': time.strftime('%Y-%m-%d %H:%M'), 'check': {'passed': chk.get('passed'), 'time': chk.get('time'), 'fails': chk.get('fails', [])},
            'matrix': chk.get('matrix', {}), 'phases': PHASES, 'steps': STEP, 'assets': assets, 'backlog': backlog,
            'style': next((p for p in styles if p.endswith('stile-v08.webp')), styles[-1] if styles else None)}
    os.makedirs(OUT, exist_ok=True)
    open(os.path.join(OUT, 'board.html'), 'w', encoding='utf-8').write(PAGE.replace('/*DATA*/null', json.dumps(data, ensure_ascii=False)))
    print('board:', len(assets), 'assets,', len(backlog), 'roles still in code ->', os.path.relpath(os.path.join(OUT, 'board.html'), ROOT))


PAGE = r'''<!doctype html>
<html lang="it"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Pipeline degli asset</title>
<style>
:root{--bg:#17140f;--panel:#221d16;--panel2:#2b251c;--line:#3b3326;--text:#efe6d2;--dim:#a89b82;--ok:#7fbf5a;--warn:#e0b040;--fail:#e0573c;--todo:#4a4133;--na:#2f291f;--accent:#d9a441}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--text);font:14px/1.45 system-ui,Segoe UI,sans-serif}
header{display:flex;gap:16px;align-items:center;flex-wrap:wrap;padding:14px 20px;border-bottom:1px solid var(--line);background:var(--panel)}
header h1{font-size:18px;margin:0;font-weight:650}header .meta{color:var(--dim);font-size:12px}
.badge{padding:3px 10px;border-radius:12px;font-size:12px;font-weight:600}.badge.ok{background:#2f4a22;color:#bfe7a5}.badge.fail{background:#5a2218;color:#ffb8a8}.badge.none{background:var(--panel2);color:var(--dim)}
main{padding:16px 20px;display:grid;gap:16px;max-width:1400px;margin:0 auto}
.rail{display:grid;grid-template-columns:repeat(8,1fr);gap:6px}
.ph{background:var(--panel);border:1px solid var(--line);border-radius:8px;padding:8px 10px;cursor:pointer}
.ph:hover,.ph.on{border-color:var(--accent)}.ph .n{font-size:11px;color:var(--dim)}.ph .t{font-weight:650;font-size:13px}
.ph .c{font-size:20px;font-weight:700;margin-top:2px}.ph .c small{font-size:12px;color:var(--dim);font-weight:400}
.ph .d{font-size:11px;color:var(--dim);margin-top:4px}
.bar{height:4px;background:var(--todo);border-radius:2px;margin-top:6px;overflow:hidden}.bar i{display:block;height:100%;background:var(--ok)}
.tools{display:flex;gap:8px;flex-wrap:wrap;align-items:center}
.tab{background:var(--panel);border:1px solid var(--line);color:var(--text);padding:5px 12px;border-radius:14px;cursor:pointer;font:inherit;font-size:13px}
.tab.on{background:var(--accent);color:#1b160e;border-color:var(--accent)}
input[type=search]{background:var(--panel);border:1px solid var(--line);color:var(--text);padding:6px 10px;border-radius:8px;font:inherit;min-width:200px}
.grid{display:grid;grid-template-columns:minmax(0,1.35fr) minmax(0,1fr);gap:16px;align-items:start}
table{width:100%;border-collapse:collapse;background:var(--panel);border:1px solid var(--line);border-radius:8px;overflow:hidden}
th{font-size:11px;text-transform:uppercase;letter-spacing:.04em;color:var(--dim);text-align:left;padding:8px;border-bottom:1px solid var(--line);font-weight:600}
td{padding:7px 8px;border-bottom:1px solid var(--line);vertical-align:middle}tr.row{cursor:pointer}tr.row:hover td{background:var(--panel2)}tr.sel td{background:#33291b}
tr.grp td{background:var(--bg);color:var(--accent);font-weight:650;font-size:12px;text-transform:uppercase;letter-spacing:.05em}
.nm{font-weight:600}.id{color:var(--dim);font-size:11px;font-family:ui-monospace,Consolas,monospace}
.dots{display:flex;gap:3px}.dot{display:inline-block;width:15px;height:15px;border-radius:3px;background:var(--todo)}
.dot.ok{background:var(--ok)}.dot.warn{background:var(--warn)}.dot.fail{background:var(--fail)}.dot.na{background:var(--na);border:1px dashed var(--line)}
.st{font-size:11px;padding:2px 8px;border-radius:10px;background:var(--panel2);color:var(--dim);white-space:nowrap}.st.abbozzo{color:#e8cf8f}.st.dettaglio{color:#9fd0ff}.st.finale{color:#bfe7a5}
.tri{font-size:11px;color:var(--dim);white-space:nowrap}.tbar{width:70px;height:5px;background:var(--todo);border-radius:3px;overflow:hidden;margin-top:3px}.tbar i{display:block;height:100%}
.thumb{width:54px;height:36px;object-fit:cover;border-radius:4px;border:1px solid var(--line);background:#0e0c09}
.card{background:var(--panel);border:1px solid var(--line);border-radius:8px;padding:14px;position:sticky;top:12px}
.card h2{margin:0 0 2px;font-size:17px}.card h3,.sec{font-size:12px;text-transform:uppercase;letter-spacing:.05em;color:var(--dim);margin:14px 0 6px;font-weight:600}
.imgs{display:grid;grid-template-columns:1fr 1fr;gap:8px}.imgs figure{margin:0}.imgs img{width:100%;aspect-ratio:16/10;object-fit:cover;border-radius:6px;border:1px solid var(--line);background:#0e0c09;cursor:zoom-in}
.imgs figcaption{font-size:11px;color:var(--dim);margin-top:2px}
.steps{display:grid;gap:4px}.step{display:flex;gap:8px;align-items:flex-start;font-size:13px}.step .dot{flex:none;margin-top:2px}.step .w{color:var(--accent);font-size:12px}
code,.mono{font-family:ui-monospace,Consolas,monospace;font-size:12px}.cmd{background:#0e0c09;border:1px solid var(--line);border-radius:6px;padding:7px 9px;display:flex;justify-content:space-between;gap:8px;align-items:center}
.cmd button{background:var(--panel2);border:1px solid var(--line);color:var(--text);border-radius:5px;cursor:pointer;font-size:11px;padding:3px 8px}
.kits{display:grid;gap:3px}.kit{display:grid;grid-template-columns:110px 1fr 44px;gap:6px;align-items:center;font-size:12px}.kit .b{height:8px;background:var(--accent);border-radius:2px}
.kv{display:grid;grid-template-columns:auto 1fr;gap:2px 10px;font-size:12px}.kv b{color:var(--dim);font-weight:500}
.fails{color:#ffb8a8;font-size:12px}.empty{color:var(--dim);font-size:13px;margin:0}
.mx td,.mx th{text-align:center}.mx td:first-child,.mx th:first-child{text-align:left}.y{color:var(--ok)}.no{color:var(--fail)}
.lb{position:fixed;inset:0;background:rgba(0,0,0,.85);display:none;align-items:center;justify-content:center;z-index:9}.lb img{max-width:94vw;max-height:92vh}
.legend{display:flex;gap:12px;font-size:12px;color:var(--dim);align-items:center;flex-wrap:wrap}.legend span{display:inline-flex;gap:5px;align-items:center}
@media (max-width:900px){main{padding:12px 16px}.rail{grid-template-columns:repeat(4,1fr)}.ph .d{display:none}.grid{grid-template-columns:1fr}.card{position:static}.hide-s{display:none}}
</style></head><body>
<header><h1>Pipeline degli asset</h1><span id="chk" class="badge"></span><span class="meta" id="meta"></span></header>
<main>
<div class="rail" id="rail"></div>
<div class="tools"><div id="tabs" class="tools"></div><input type="search" id="q" placeholder="Cerca per nome, id o ruolo">
<div class="legend"><span><i class="dot ok"></i>fatto</span><span><i class="dot warn"></i>da rifare</span><span><i class="dot fail"></i>fallito</span><span><i class="dot"></i>da fare</span><span><i class="dot na"></i>non serve</span></div></div>
<div class="grid"><div><table><thead><tr><th>Asset</th><th>Stato</th><th>Fasi 0-7</th><th class="hide-s">Triangoli</th><th class="hide-s">Concept</th><th class="hide-s">Blender</th></tr></thead><tbody id="rows"></tbody></table></div>
<div id="card" class="card"></div></div>
<div><div class="sec">Compatibilità scafi × moduli</div><div id="mx"></div></div>
</main><div class="lb" id="lb"><img id="lbi" alt=""></div>
<script>
const D = /*DATA*/null;
const $ = id => document.getElementById(id), esc = s => String(s ?? '').replace(/[&<>"]/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
const ALL = [...D.assets, ...D.backlog], GROUPS = ['Scafi', 'Unità', 'Moduli', 'Soldati'];
const WORD = {ok: 'fatto', warn: 'da rifare', fail: 'fallito', todo: 'da fare', na: 'non serve'};
let tab = 'Tutti', phase = -1, sel = (D.assets[0] || ALL[0] || {}).id;
const firstOpen = a => a.phases.findIndex(p => p !== 'ok' && p !== 'na');
const B = $('chk'); B.className = 'badge ' + (D.check.passed === true ? 'ok' : D.check.passed === false ? 'fail' : 'none');
B.textContent = D.check.passed === true ? 'controllo superato' : D.check.passed === false ? D.check.fails.length + ' problemi' : 'controllo non eseguito';
$('meta').textContent = 'Aggiornata il ' + D.time + ' · ' + D.assets.length + ' asset da Blender, ' + D.backlog.length + ' ruoli ancora disegnati in codice · si rigenera con build_all.sh';
function rail() {
  $('rail').innerHTML = D.phases.map(([t, d], i) => {
    const done = ALL.filter(a => a.phases[i] === 'ok' || a.phases[i] === 'na').length, at = ALL.filter(a => firstOpen(a) === i).length;
    return `<div class="ph ${phase === i ? 'on' : ''}" data-i="${i}" title="Clic: gli asset fermi a questa fase"><div class="n">Fase ${i}</div><div class="t">${esc(t)}</div><div class="c">${done}<small> / ${ALL.length}</small></div><div class="bar"><i style="width:${ALL.length ? done / ALL.length * 100 : 0}%"></i></div><div class="d">${at ? at + (at > 1 ? ' fermi' : ' fermo') + ' qui · ' : ''}${esc(d)}</div></div>`;
  }).join('');
  document.querySelectorAll('.ph').forEach(e => e.onclick = () => { const i = +e.dataset.i; phase = phase === i ? -1 : i; draw(); });
}
function tabs() {
  $('tabs').innerHTML = ['Tutti', ...GROUPS].map(g => `<button class="tab ${tab === g ? 'on' : ''}" data-g="${g}">${g} <span style="opacity:.7">${g === 'Tutti' ? ALL.length : ALL.filter(a => a.group === g).length}</span></button>`).join('');
  document.querySelectorAll('.tab').forEach(e => e.onclick = () => { tab = e.dataset.g; draw(); });
}
function rows() {
  const q = $('q').value.trim().toLowerCase();
  const list = ALL.filter(a => (tab === 'Tutti' || a.group === tab) && (phase < 0 || firstOpen(a) === phase) && (!q || (a.name + ' ' + a.id + ' ' + a.use.join(' ')).toLowerCase().includes(q)));
  let h = '';
  for (const g of GROUPS) {
    const L = list.filter(a => a.group === g); if (!L.length) continue;
    h += `<tr class="grp"><td colspan="6">${g} · ${L.length}</td></tr>`;
    for (const a of L) {
      const tb = a.tris != null && a.budget ? Math.min(1, a.tris / a.budget) : 0, tc = tb > 0.97 ? 'var(--warn)' : 'var(--ok)';
      h += `<tr class="row ${a.id === sel ? 'sel' : ''}" data-id="${esc(a.id)}"><td><div class="nm">${esc(a.name)}</div><div class="id">${esc(a.use.join(' · ') || a.id)}</div></td>
      <td><span class="st ${esc(a.status)}">${esc(a.status)}</span></td>
      <td><div class="dots">${a.phases.map((p, i) => `<i class="dot ${p}" title="${i} ${esc(D.phases[i][0])}: ${WORD[p]}"></i>`).join('')}</div></td>
      <td class="hide-s">${a.tris != null ? `<div class="tri">${a.tris} / ${a.budget}</div><div class="tbar"><i style="width:${tb * 100}%;background:${tc}"></i></div>` : '<span class="tri">-</span>'}</td>
      <td class="hide-s">${a.concept ? `<img class="thumb" src="${esc(a.concept)}" alt="">` : ''}</td><td class="hide-s">${a.preview ? `<img class="thumb" src="${esc(a.preview)}" alt="">` : ''}</td></tr>`;
    }
  }
  $('rows').innerHTML = h || '<tr><td colspan="6" class="empty">Nessun asset con questi filtri.</td></tr>';
  document.querySelectorAll('tr.row').forEach(e => e.onclick = () => { sel = e.dataset.id; draw(); });
}
function card() {
  const a = ALL.find(x => x.id === sel); if (!a) { $('card').innerHTML = '<p class="empty">Scegli un asset.</p>'; return; }
  const k = firstOpen(a), imgs = [];
  if (a.concept) imgs.push([a.concept, 'Concept scelto']); if (a.preview) imgs.push([a.preview, 'Anteprima della build Blender']);
  (a.evidence || []).forEach((e, i) => imgs.push([e, 'In gioco · prova ' + (i + 1)]));
  if (!a.concept && D.style && a.group !== 'Moduli') imgs.push([D.style, 'Tavola di stile (riferimento)']);
  let h = `<h2>${esc(a.name)}</h2><div class="id">${esc(a.use.join(' · '))} · <span class="st ${esc(a.status)}">${esc(a.status)}</span>${a.built ? ' · build del ' + esc(a.built) : ''}</div>`;
  h += `<h3>Fasi</h3><div class="steps">${a.phases.map((p, i) => `<div class="step"><i class="dot ${p}" title="${WORD[p]}"></i><div><b>${i} ${esc(D.phases[i][0])}</b>${i === k ? ` <span class="w">← prossimo passo: ${esc(D.steps[i])}</span>` : ''}</div></div>`).join('')}</div>`;
  if (a.fails && a.fails.length) h += `<h3>Problemi</h3><div class="fails">${a.fails.map(esc).join('<br>')}</div>`;
  if (imgs.length) h += `<h3>Immagini</h3><div class="imgs">${imgs.map(([s, c]) => `<figure><img src="${esc(s)}" alt=""><figcaption>${esc(c)}</figcaption></figure>`).join('')}</div>`;
  if (a.status === 'in codice') h += `<h3>Oggi</h3><p class="empty">Il gioco lo disegna con il kit in codice (js/models.js, js/modules.js). Quando una specifica dichiara il ruolo <code>${esc(a.use[0])}</code> nel campo "use", il modello Blender lo sostituisce senza toccare il codice.</p>`;
  if (a.byKit && Object.keys(a.byKit).length) { const mx = Math.max(...Object.values(a.byKit)); h += `<h3>Triangoli per pezzo del kit</h3><div class="kits">${Object.entries(a.byKit).map(([n, v]) => `<div class="kit"><span class="mono">${esc(n.replace('RL.', ''))}</span><div class="b" style="width:${v / mx * 100}%"></div><span class="tri">${v}</span></div>`).join('')}</div>`; }
  if (a.running) h += `<h3>Treno di rotolamento</h3><div class="kv">${Object.entries(a.running).map(([n, v]) => `<b>${esc(n)}</b><span class="mono">${esc(JSON.stringify(v))}</span>`).join('')}</div>`;
  if (a.sockets && a.sockets.length) h += `<h3>Agganci (${a.sockets.length})</h3><div class="kv">${a.sockets.map(s => `<b class="mono">${esc(s.name)}</b><span class="mono">${s.size ? s.size.join(' × ') + ' m' : '-'}</span>`).join('')}</div>`;
  if (a.fits) h += `<h3>Si monta su</h3><div class="kv"><b>agganci</b><span class="mono">${esc(a.fits.join(', '))}</span><b>ingombro</b><span class="mono">${esc((a.size || []).join(' × '))} m</span></div>`;
  if (a.files) h += `<h3>File</h3><div class="kv"><b>specifica</b><span class="mono">${esc(a.files.spec)}</span><b>modello</b><span class="mono">${esc(a.files.glb)}</span><b>Blender</b><span class="mono">${esc(a.files.blend)}</span></div>`;
  if (a.cmd) h += `<h3>Ricostruire</h3><div class="cmd"><code>${esc(a.cmd)}</code><button data-c="${esc(a.cmd)}">Copia</button></div>`;
  if (a.notes) h += `<h3>Note</h3><p class="empty">${esc(a.notes)}</p>`;
  $('card').innerHTML = h;
  document.querySelectorAll('.cmd button').forEach(b => b.onclick = () => { try { navigator.clipboard.writeText(b.dataset.c); b.textContent = 'Copiato'; } catch (e) {} });
  document.querySelectorAll('.imgs img').forEach(i => i.onclick = () => { $('lbi').src = i.src; $('lb').style.display = 'flex'; });
}
function matrix() {
  const H = Object.keys(D.matrix), M = [...new Set(H.flatMap(h => Object.keys(D.matrix[h])))];
  if (!H.length) { $('mx').innerHTML = '<p class="empty">Serve almeno uno scafo e un modulo costruiti.</p>'; return; }
  const name = id => (D.assets.find(a => a.id === id) || {}).name || id, lab = {yes: '<span class="y">sì</span>', 'too big': '<span class="no">troppo grande</span>', 'no socket': '<span class="no">nessun aggancio</span>'};
  $('mx').innerHTML = `<table class="mx"><thead><tr><th>Scafo</th>${M.map(m => `<th>${esc(name(m))}</th>`).join('')}</tr></thead><tbody>${H.map(h => `<tr><td>${esc(name(h))}</td>${M.map(m => `<td>${lab[D.matrix[h][m]] || '-'}</td>`).join('')}</tr>`).join('')}</tbody></table>`;
}
function draw() { rail(); tabs(); rows(); card(); }
$('q').oninput = rows; $('lb').onclick = () => $('lb').style.display = 'none';
draw(); matrix();
</script></body></html>
'''

if __name__ == '__main__':
    main()
