# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/asset-pipeline.md, Contratti: Soldati): writes the soldiers' specs.
#   python tools/asset-pipeline/soldier_specs.py [id ...]
# Each soldier is a file in tools/asset-pipeline/soldiers/ that builds its SPEC from the shared pieces of
# soldier_kit.py (the body measured on the rifleman's concept, headgear, kit, the weapons); the spec is written to
# <game>/assets/specs/<SPEC id>.json, which tools/asset-pipeline/soldier.py builds in Blender. The procedure, from a
# concept to a soldier in the game: design/soldier-procedure.md.
import os, sys, json, glob, importlib.util

HERE = os.path.dirname(os.path.abspath(__file__))
SPECS = os.path.abspath(os.path.join(HERE, '..', '..', 'prototypes', 'rustline-commander', 'assets', 'specs'))
sys.path.insert(0, HERE)


def rounded(v):
    if isinstance(v, float): return round(v, 4)
    if isinstance(v, list): return [rounded(x) for x in v]
    if isinstance(v, dict): return {k: rounded(x) for k, x in v.items()}
    return v


def load(path):
    m = importlib.util.spec_from_file_location('soldier_' + os.path.basename(path)[:-3], path)
    mod = importlib.util.module_from_spec(m); m.loader.exec_module(mod); return mod.SPEC


if __name__ == '__main__':
    want = set(sys.argv[1:])
    for f in sorted(glob.glob(os.path.join(HERE, 'soldiers', '*.py'))):
        if want and os.path.basename(f)[:-3] not in want: continue
        S = rounded(load(f)); p = os.path.join(SPECS, S['id'] + '.json')
        json.dump(S, open(p, 'w', encoding='utf-8'), indent=1)
        print('wrote', p, len(S['parts']), 'parts')
