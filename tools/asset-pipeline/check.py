# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/asset-pipeline.md), phase 5: the checks.
#   python tools/asset-pipeline/check.py
# For every spec in <game>/assets/specs: the model is built and newer than its spec and the kit; its nodes keep the
# contract (names, the hierarchy, one wheel a side per road wheel, sockets of known types with a size); triangles
# within the budget; the hull inside its collision circle; every file in assets/models and assets/specs listed in
# assets/provenance.yaml; the concept and evidence files a spec names exist; then the compatibility matrix, hulls by
# modules. Exit 1 when anything fails. The result also goes to out/check.json, for the board (board.py).
import os, sys, json, glob, struct, re, time

HERE = os.path.dirname(os.path.abspath(__file__))
GAME = os.path.abspath(os.path.join(HERE, '..', '..', 'prototypes', 'rustline-commander'))
SOCKET_TYPES = {'glacis', 'side.L', 'side.R', 'rear', 'roof', 'turret.roof', 'mantlet', 'muzzle', 'cupola', 'antenna', 'tracks.L', 'tracks.R'}
CONTRACT = re.compile(r'^(HULL|TURRET|GUN|WHEEL\.[LR]\.\d\d|SPROCKET\.[LR]|IDLER\.[LR]|TRACK\.SHOE|ANT\.\d+|SOCK\..+\.\d+|FX\.[\w.]+|DEBRIS\.\w+|MODULE)$')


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
        if not os.path.exists(g): fails.append(f'{sid}: not built (tools/asset-pipeline/build_all.sh)'); continue
        if os.path.getmtime(g) < max(os.path.getmtime(sp), newest_tool): fails.append(f'{sid}: the model is older than its spec or the kit: rebuild')
        j = read_glb(g); nodes = j['nodes']; names = [n.get('name', '') for n in nodes]
        parent = {}
        for i, n in enumerate(nodes):
            for c in n.get('children', []): parent[c] = i
        byname = {n: i for i, n in enumerate(names)}
        total = sum(tris(j, n) for n in nodes)
        if total > s.get('budget', 1e9): fails.append(f'{sid}: {total} triangles, over its budget of {s["budget"]}')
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
            hp = s['hull']['p']; r = s['collision']['radius']
            if hp['Width'] / 2 > r: fails.append(f'{sid}: {hp["Width"]} m wide, wider than its collision circle ({r} m radius)')
            if hp['Length'] / 2 > r * 1.4: fails.append(f'{sid}: {hp["Length"]} m long, too long for its collision circle ({r} m radius)')
            hulls[sid] = socks
        else:
            modules[sid] = s
        notes.append(f'{sid}: {total} triangles (budget {s.get("budget", "-")}), {len(nodes)} nodes, sockets: {", ".join(sorted(socks)) or "none"}')
    for f in glob.glob(os.path.join(GAME, 'assets', 'models', '*')):
        rel = os.path.relpath(f, GAME).replace('\\', '/')
        if f'path: {rel}' not in prov: fails.append(f'{rel}: not in assets/provenance.yaml')
    # the matrix: a module goes on a hull that has a socket of a type it fits, at least as big
    if modules and hulls:
        print('Compatibility (hull x module):')
        for h, socks in hulls.items():
            row = []
            for m, ms in modules.items():
                fit = [sz for t in ms['fits'] for sz in socks.get(t, [])]
                ok = any(all(ms['size'][k] <= sz[k] + 1e-6 for k in range(3)) for sz in fit)
                v = "yes" if ok else ("too big" if fit else "no socket"); matrix.setdefault(h, {})[m] = v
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
