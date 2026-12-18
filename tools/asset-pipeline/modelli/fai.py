# Rustline Commander, models pipeline (design/pipeline-modelli.md, sections 9.3-9.4): one command per asset.
# Runs Blender without a window on the asset's recipe (ricette/<id>.toml): costruisci.py builds the model, then the
# checks that block: check_moto.py on vehicles (moving parts, section 5) and blocchi.py (the model as the pixel filter
# sees it, section 2). Leaves everything in tools/asset-pipeline/out/modelli/<id>/ and prints one verdict.
#   python tools/asset-pipeline/modelli/fai.py <id> [--solo-controlli]
# The exit code is 0 when every check passes. Blender is BLENDER from the environment, or the usual install path.
import json, os, subprocess, sys, tomllib

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..', '..'))
BLENDER = os.environ.get('BLENDER', r'C:\Program Files\Blender Foundation\Blender 5.3\blender.exe')


def blender(script, *args):
    """Run one script of this folder in Blender without a window; what it printed (a traceback is shown)."""
    cmd = [BLENDER, '-b', '--factory-startup', '-P', os.path.join(HERE, script), '--', *args]
    p = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, encoding='utf-8', errors='replace',
                       stdin=subprocess.DEVNULL)
    if 'Traceback' in p.stdout + p.stderr:
        print('\n'.join((p.stdout + p.stderr).splitlines()[-12:]))
    return p.stdout


def last_json(out, tag):
    """The JSON after the last line that starts with `tag`, or None."""
    for line in reversed(out.splitlines()):
        if line.startswith(tag + ' '):
            return json.loads(line[len(tag) + 1:])
    return None


def main():
    if len(sys.argv) < 2:
        sys.exit('python tools/asset-pipeline/modelli/fai.py <id> [--solo-controlli]')
    aid = sys.argv[1]
    recipe = os.path.join(HERE, 'ricette', aid + '.toml')
    with open(recipe, 'rb') as f:
        R = tomllib.load(f)
    out_dir = os.path.join(ROOT, 'tools', 'asset-pipeline', 'out', 'modelli', aid)
    glb = os.path.join(ROOT, R.get('uscita', 'assets/models/%s.glb' % aid))
    ok = True
    if '--solo-controlli' not in sys.argv:
        built = last_json(blender('costruisci.py', recipe), 'COSTRUISCI')
        if not built:
            sys.exit('costruisci.py non ha finito: vedi sopra')
        print('costruito: %s, %d triangoli, colori %s' % (built['glb'], built['triangoli'], ', '.join(built['colori'])))
        if 'cannone' in built:
            c = built['cannone']
            print('cannone: inizia a z %.2f m, fessura davanti alla torretta %.0f cm%s' % (
                c['inizio_z'], c['fessura_cm'], ', tolto dallo scafo' if c.get('tolto') else ''))
    if R['famiglia'] in ('scafo', 'mezzo'):
        moto = last_json(blender('check_moto.py', glb, os.path.join(out_dir, 'moto.json')), 'MOTO')
        if moto is None:
            ok = False; print('movimenti: il controllo non ha finito')
        else:
            ok &= moto['faults'] == 0
            print('movimenti: %d errori %s; alzata del cannone su %d direzioni, al più %s°' % (
                moto['faults'], moto['per_parte'] or '', moto['alzata']['brandeggi'], moto['alzata']['massima']))
    scale = ['--scale', str(R['scala_gioco'])] if 'scala_gioco' in R else []
    bl = last_json(blender('blocchi.py', glb, os.path.join(out_dir, 'blocchi'), *scale), 'BLOCCHI')
    if bl is None:
        ok = False; print('prova a blocchi: non ha finito')
    else:
        ok &= not bl['errors']
        print('prova a blocchi: blocco %.0f cm, %d errori, %d avvisi (out/modelli/%s/blocchi/)' % (
            bl['block_m'] * 100, len(bl['errors']), bl['warnings'], aid))
        for e in bl['errors']:
            print('  errore:', e)
    print('FAI', 'passa' if ok else 'NON passa')
    sys.exit(0 if ok else 1)


main()
