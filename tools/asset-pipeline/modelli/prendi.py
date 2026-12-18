# Rustline Commander, models pipeline (design/pipeline-modelli.md, section 11): takes the Meshy models the director
# saved in references/meshy/arrivi/ (the Studio's page cannot keep a .glb: its uploads take images, video, PDF, fonts
# and text only) and files each one as references/meshy/<id>/<id>-mNN.glb, the next free NN.
#   python tools/asset-pipeline/modelli/prendi.py                 lists what is waiting, newest first, with its size
#   python tools/asset-pipeline/modelli/prendi.py <id> [file]     files the newest one (or the named one) as <id>
# Prints the filed model's size, triangles and texture, read from the GLB's own header.
import json, os, shutil, struct, sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..', '..'))
INBOX = os.path.join(ROOT, 'references', 'meshy', 'arrivi')


def waiting():
    """The .glb files in the inbox, newest first."""
    os.makedirs(INBOX, exist_ok=True)
    fs = [os.path.join(INBOX, f) for f in os.listdir(INBOX) if f.lower().endswith('.glb')]
    return sorted(fs, key=os.path.getmtime, reverse=True)


def describe(path):
    """Size in MB, triangles, texture bytes, from the GLB's JSON chunk."""
    b = open(path, 'rb').read()
    n = struct.unpack('<I', b[12:16])[0]
    j = json.loads(b[20:20 + n])
    tris = sum(j['accessors'][p['indices']]['count'] // 3 for m in j['meshes'] for p in m['primitives'] if 'indices' in p)
    tex = sum(j['bufferViews'][i['bufferView']]['byteLength'] for i in j.get('images', []) if 'bufferView' in i)
    return '%.1f MB, %d triangoli, texture %.1f MB' % (len(b) / 1e6, tris, tex / 1e6)


def main():
    fs = waiting()
    if len(sys.argv) < 2:
        for f in fs:
            print(os.path.basename(f), '-', describe(f))
        if not fs:
            print('nessun .glb in', INBOX)
        return
    aid = sys.argv[1]
    src = os.path.join(INBOX, sys.argv[2]) if len(sys.argv) > 2 else (fs[0] if fs else None)
    if not src or not os.path.exists(src):
        sys.exit('nessun .glb da prendere in ' + INBOX)
    dst_dir = os.path.join(ROOT, 'references', 'meshy', aid); os.makedirs(dst_dir, exist_ok=True)
    k = 1
    while os.path.exists(os.path.join(dst_dir, '%s-m%02d.glb' % (aid, k))):
        k += 1
    dst = os.path.join(dst_dir, '%s-m%02d.glb' % (aid, k))
    shutil.move(src, dst)
    print('PRESO', os.path.basename(src), '->', os.path.relpath(dst, ROOT).replace('\\', '/'), '-', describe(dst))


main()
