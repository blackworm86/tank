# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/asset-pipeline.md), phase 5: the checks.
#   python tools/asset-pipeline/check.py
# For every spec in <game>/assets/specs: the model is built and newer than its spec and the kit; its nodes keep the
# contract (names, the hierarchy, one wheel a side per road wheel, sockets of known types with a size); triangles
# within the budget; the hull inside its collision circle; every file in assets/models and assets/specs listed in
# assets/provenance.yaml; the concept and evidence files a spec names exist; then the compatibility matrix, hulls by
# modules; the turret's free zone (no hull part, aerial or socket volume where the gun sweeps); fitted modules (one
# variant per hull, <id>@<hull>.glb). Exit 1 when anything fails. The result also goes to out/check.json, for the board (board.py).
import os, sys, json, glob, struct, re, time

HERE = os.path.dirname(os.path.abspath(__file__))
GAME = os.path.abspath(os.path.join(HERE, '..', '..', 'prototypes', 'rustline-commander'))
SOCKET_TYPES = {'glacis', 'side.L', 'side.R', 'rear', 'roof', 'turret.roof', 'mantlet', 'muzzle', 'cupola', 'antenna', 'tracks.L', 'tracks.R'}
SOLDIER_BONES = ['hips', 'spine', 'chest', 'neck', 'head'] + [f'{b}.{s}' for b in ('upperarm', 'forearm', 'hand', 'thigh', 'shin', 'foot') for s in 'LR']
SOLDIER_ANIMS = ['idle', 'walk', 'run', 'crouch', 'crouch_walk', 'prone', 'crawl', 'aim', 'crouch_aim', 'fire', 'reload', 'hit', 'death_1', 'death_2']  # the first round (throw, cover leans, climb, death_3 later)
RIDER_ANIMS = ['ride', 'idle', 'throw_l', 'hit', 'death_1']  # the raider bike's rider (soldier.py rider_anims)
CONTRACT = re.compile(r'^(HULL|TURRET|GUN|WHEEL\.[LR]\.\d\d|TYRE\.[LRC]\.\d\d|SPROCKET\.[LR]|IDLER\.[LR]|TRACK\.SHOE|KIT\.\w+|UPG\.\w+\.\d|ANT\.\d+|SOCK\..+\.\d+|FX\.[\w.]+|DEBRIS\.\w+|MODULE)$')


def read_glb(path):
    b = open(path, 'rb').read()
    n = struct.unpack('<I', b[12:16])[0]
    return json.loads(b[20:20 + n])


def tris(j, node):
    m = node.get('mesh')
    if m is None: return 0
    t = 0
    for pr in j['meshes'][m]['primitives']:
        acc = j['accessors'][pr['indices']] if 'indices' in pr else j['accessors'][pr['attributes']['POSITION']]
        t += acc['count'] // 3
    return t


def sock_type(name): return name[5:].rsplit('.', 1)[0]


def main():
    fails, notes = [], []
    prov = open(os.path.join(GAME, 'assets', 'provenance.yaml'), encoding='utf-8').read()
    newest_tool = max(os.path.getmtime(os.path.join(HERE, f)) for f in ('kit.py', 'build.py'))
    hulls, modules, matrix = {}, {}, {}
    for sp in sorted(glob.glob(os.path.join(GAME, 'assets', 'specs', '*.json'))):
        s = json.load(open(sp, encoding='utf-8')); rel = os.path.relpath(sp, GAME).replace('\\', '/')
        if f'path: {rel}' not in prov: fails.append(f'{rel}: not in assets/provenance.yaml')
        if 'id' not in s: continue
        for k in ['concept'] + list(s.get('evidence', [])):
            f = s.get('concept') if k == 'concept' else k
            if f and not os.path.exists(os.path.join(GAME, '..', '..', f)): fails.append(f'{s["id"]}: {f} does not exist')
        sid = s['id']; g = os.path.join(GAME, 'assets', 'models', sid + '.glb')
        if s.get('fitted'):  # a fitted module: one model per hull, laid out to that hull's socket
            vs = sorted(glob.glob(os.path.join(GAME, 'assets', 'models', sid + '@*.glb'))); s['variants'] = {}
            if not vs: fails.append(f'{sid}: no variant built (tools/asset-pipeline/build_all.sh)')
            for v in vs:
                vid = os.path.basename(v)[:-4]; hid = vid.split('@', 1)[1]
                if os.path.getmtime(v) < max(os.path.getmtime(sp), newest_tool): fails.append(f'{vid}: the model is older than its spec or the kit: rebuild')
                j = read_glb(v); total = sum(tris(j, n) for n in j['nodes'])
                if total > s.get('budget', 1e9): fails.append(f'{vid}: {total} triangles, over its budget of {s["budget"]}')
                root = next((n for n in j['nodes'] if n.get('name') == 'MODULE'), None)
                if not root: fails.append(f'{vid}: no node MODULE')
                s['variants'][hid] = (root or {}).get('extras', {}).get('size')
                notes.append(f'{vid}: {total} triangles (budget {s.get("budget", "-")}), fitted to {hid}')
            modules[sid] = s
            continue
        if not os.path.exists(g): fails.append(f'{sid}: not built (tools/asset-pipeline/build_all.sh)'); continue
        if os.path.getmtime(g) < max(os.path.getmtime(sp), newest_tool): fails.append(f'{sid}: the model is older than its spec or the kit: rebuild')
        j = read_glb(g); nodes = j['nodes']; names = [n.get('name', '') for n in nodes]
        parent = {}
        for i, n in enumerate(nodes):
            for c in n.get('children', []): parent[c] = i
        byname = {n: i for i, n in enumerate(names)}
        # the upgrade levels (UPG.*) and the swap shapes (KIT.*) are counted apart, each level against its own budget
        def sub(i): return tris(j, nodes[i]) + sum(sub(c) for c in nodes[i].get('children', []))
        # a soldier's LODs (BODY_LOD1, BODY_LOD2) likewise, each against its share of the budget
        extra = {n: sub(i) for i, n in enumerate(names) if re.match(r'^(KIT\.\w+|UPG\.\w+\.\d|BODY_LOD\d)$', n)}
        total = sum(tris(j, n) for n in nodes) - sum(extra.values())
        if total > s.get('budget', 1e9): fails.append(f'{sid}: {total} triangles, over its budget of {s["budget"]}')
        ub = s.get('upgrade_budget', 400)
        for n, t in sorted(extra.items()):
            if n.startswith('UPG.') and t > ub: fails.append(f'{sid}: {n} {t} triangles, over the level budget of {ub}')
        if extra: notes.append(f'{sid}: counted apart, ' + ', '.join(f'{n} {t}' for n, t in sorted(extra.items())))
        socks = {}
        for i, n in enumerate(names):
            if n.startswith('SOCK.'):
                t = sock_type(n); size = (nodes[i].get('extras') or {}).get('size')
                if t not in SOCKET_TYPES: fails.append(f'{sid}: socket {n} of unknown type {t}')
                if not size or len(size) != 3: fails.append(f'{sid}: socket {n} has no size [x, y, z]')
                socks.setdefault(t, []).append(size or [0, 0, 0])
        if s['family'].startswith('hull.'):
            for k in ['HULL', 'TURRET', 'GUN', 'SPROCKET.L', 'SPROCKET.R', 'IDLER.L', 'IDLER.R', 'TRACK.SHOE']:
                if k not in byname: fails.append(f'{sid}: no node {k}')
            if 'TURRET' in byname and parent.get(byname['TURRET']) != byname.get('HULL'): fails.append(f'{sid}: TURRET is not a child of HULL')
            if 'GUN' in byname and parent.get(byname['GUN']) != byname.get('TURRET'): fails.append(f'{sid}: GUN is not a child of TURRET')
            for side in 'LR':
                w = [n for n in names if n.startswith(f'WHEEL.{side}.')]
                if len(w) != s['running']['wheels']: fails.append(f'{sid}: {len(w)} wheels on side {side}, the spec says {s["running"]["wheels"]}')
            hx = (nodes[byname['HULL']].get('extras') or {}) if 'HULL' in byname else {}
            for c in json.loads(hx.get('clearance') or '[]'): fails.append(f'{sid}: in the turret\'s free zone, {c}')
            for c in json.loads(hx.get('overlaps') or '[]'): fails.append(f'{sid}: parts going into each other, {c}')
            for c in json.loads(hx.get('audit') or '[]'): fails.append(f'{sid}: with every level on, {c}')  # build.py level_audit
            if hx.get('zone'):
                z = json.loads(hx['zone']); notes.append(f'{sid}: free zone {z["radius"]} m round the turret, nothing above {z["limit"]} m')
            hp = s['hull']['p']; r = s['collision']['radius']
            if hp['Width'] / 2 > r: fails.append(f'{sid}: {hp["Width"]} m wide, wider than its collision circle ({r} m radius)')
            if hp['Length'] / 2 > r * 1.4: fails.append(f'{sid}: {hp["Length"]} m long, too long for its collision circle ({r} m radius)')
            hulls[sid] = socks
        elif s['family'].startswith('unit.'):  # an allied or raider vehicle drawn whole (build.py build_unit)
            R = s['running']
            need = ['HULL', 'TURRET', 'GUN'] + (['SPROCKET.L', 'SPROCKET.R', 'IDLER.L', 'IDLER.R', 'TRACK.SHOE'] if R.get('wheels') else [])
            for k in need:
                if k not in byname: fails.append(f'{sid}: no node {k}')
            if 'TURRET' in byname and parent.get(byname['TURRET']) != byname.get('HULL'): fails.append(f'{sid}: TURRET is not a child of HULL')
            if 'GUN' in byname and parent.get(byname['GUN']) != byname.get('TURRET'): fails.append(f'{sid}: GUN is not a child of TURRET')
            want = sum(2 if t['x'] > 0 else 1 for t in R.get('tyres', []))
            got = len([n for n in names if n.startswith('TYRE.')])
            if got != want: fails.append(f'{sid}: {got} tyres, the spec says {want}')
            if R.get('wheels'):
                for side in 'LR':
                    w = [n for n in names if n.startswith(f'WHEEL.{side}.')]
                    if len(w) != R['wheels']: fails.append(f'{sid}: {len(w)} wheels on side {side}, the spec says {R["wheels"]}')
        elif s['family'] == 'soldier':  # a soldier (soldier.py): the contract's skeleton and animations
            if os.path.getmtime(g) < max(os.path.getmtime(sp), os.path.getmtime(os.path.join(HERE, 'soldier.py'))): fails.append(f'{sid}: the model is older than its spec or soldier.py: rebuild')
            for b in SOLDIER_BONES:
                if b not in byname: fails.append(f'{sid}: no bone {b}')
            got = {a.get('name') for a in j.get('animations', [])}
            for a in (RIDER_ANIMS if s.get('rider') else SOLDIER_ANIMS):  # a rider (iteration 186) only rides, throws, is hit and falls
                if a not in got: fails.append(f'{sid}: no animation {a}')
            if not j.get('skins'): fails.append(f'{sid}: not skinned')
            for k, share in (('BODY_LOD1', 0.45), ('BODY_LOD2', 0.15)):  # about 500 and 150 of a 1500 budget
                if k not in extra: fails.append(f'{sid}: no {k}')
                elif extra[k] > s['budget'] * share: fails.append(f'{sid}: {k} {extra[k]} triangles, over {round(s["budget"] * share)}')
            notes.append(f'{sid}: animations ' + ', '.join(sorted(got)) + '; LODs ' + ', '.join(f'{k} {extra.get(k)}' for k in ('BODY_LOD1', 'BODY_LOD2')))
        else:
            modules[sid] = s
        notes.append(f'{sid}: {total} triangles (budget {s.get("budget", "-")}), {len(nodes)} nodes, sockets: {", ".join(sorted(socks)) or "none"}')
    for f in glob.glob(os.path.join(GAME, 'assets', 'models', '*')):
        rel = os.path.relpath(f, GAME).replace('\\', '/')
        fam = rel.split('@')[0] + '@*.glb' if '@' in rel else None  # a fitted module's variants share one entry
        if f'path: {rel}' not in prov and not (fam and f'path: {fam}' in prov): fails.append(f'{rel}: not in assets/provenance.yaml')
    # the matrix: a module goes on a hull that has a socket of a type it fits, at least as big
    if modules and hulls:
        print('Compatibility (hull x module):')
        for h, socks in hulls.items():
            row = []
            for m, ms in modules.items():
                fit = [sz for t in ms['fits'] for sz in socks.get(t, [])]
                if ms.get('fitted'):
                    v = "yes (fitted)" if h in ms['variants'] else ("too small" if fit else "no socket")
                else:
                    ok = any(all(ms['size'][k] <= sz[k] + 1e-6 for k in range(3)) for sz in fit)
                    v = "yes" if ok else ("too big" if fit else "no socket")
                matrix.setdefault(h, {})[m] = v
                row.append(f'{m}: {v}')
            print(f'  {h}: ' + '; '.join(row))
    for n in notes: print('note:', n)
    for f in fails: print('FAIL:', f)
    print('check:', 'failed' if fails else 'passed', f'({len(fails)} problems)')
    os.makedirs(os.path.join(HERE, 'out'), exist_ok=True)  # for the board (board.py)
    json.dump({'time': time.strftime('%Y-%m-%d %H:%M'), 'passed': not fails, 'fails': fails, 'notes': notes, 'matrix': matrix},
              open(os.path.join(HERE, 'out', 'check.json'), 'w', encoding='utf-8'), ensure_ascii=False, indent=1)
    sys.exit(1 if fails else 0)


if __name__ == '__main__':
    main()
