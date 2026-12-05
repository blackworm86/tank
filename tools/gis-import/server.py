"""The GIS import tool: draw a place on the map, make a game map of it, play it.

    python tools/gis-import/server.py        then open http://127.0.0.1:8791

Stdlib only, on localhost. The page draws a box (at most 992 m a side), the server runs convert.py on it in the
background and keeps its log; "Gioca" starts the game on the pack (`--gis maps/gis/<name>`). The place search goes
through the server, which sends a generic User-Agent to Nominatim.
"""

import http.server
import json
import pathlib
import subprocess
import sys
import threading
import urllib.parse
import urllib.request
import uuid
import webbrowser

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parent.parent
sys.path.insert(0, str(HERE))
import convert  # noqa: E402

PORT = 8791
UA = convert.UA
NOMINATIM = "https://nominatim.openstreetmap.org/search"
JOBS = {}
JOBS_LOCK = threading.Lock()


def packs():
    out = []
    root = REPO / "maps" / "gis"
    if root.is_dir():
        for p in sorted(root.glob("*/pack.json")):
            try:
                meta = json.loads(p.read_text(encoding="utf8"))
            except (OSError, ValueError):
                continue
            out.append({"name": p.parent.name, "side_m": meta.get("side_m"), "centre": meta.get("centre"),
                        "created": meta.get("created")})
    return out


def run_job(job_id, bbox, name):
    def say(line):
        with JOBS_LOCK:
            JOBS[job_id]["log"].append(line)

    try:
        out = REPO / "maps" / "gis" / name
        convert.build_pack(bbox, name, out, convert.CACHE_DEFAULT, 15, False, None, say)
        state = "ok"
    except (ValueError, RuntimeError, FileNotFoundError, OSError) as err:
        say(f"errore: {err}")
        state = "error"
    with JOBS_LOCK:
        JOBS[job_id]["state"] = state


def start_game(name):
    pack = REPO / "maps" / "gis" / name
    if not (pack / "pack.json").is_file():
        raise FileNotFoundError(f"nessun pacco {name}")
    exe = REPO / "target" / "fast" / "rustline.exe"
    rel = str(pack.relative_to(REPO)).replace("\\", "/")
    if exe.is_file():
        cmd = [str(exe), "--gis", rel]
    else:
        cmd = ["cargo", "run", "--profile", "fast", "--", "--gis", rel]
    flags = getattr(subprocess, "CREATE_NEW_CONSOLE", 0)
    subprocess.Popen(cmd, cwd=str(REPO), creationflags=flags)
    return cmd


def search_place(q):
    url = NOMINATIM + "?" + urllib.parse.urlencode({"q": q, "format": "json", "limit": 5})
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=20) as r:
        hits = json.loads(r.read().decode("utf8"))
    return [{"name": h.get("display_name"), "lat": float(h["lat"]), "lon": float(h["lon"]),
             "box": [float(v) for v in h["boundingbox"]]} for h in hits]


class Handler(http.server.BaseHTTPRequestHandler):
    def _send(self, code, body, ctype="application/json; charset=utf-8"):
        data = body if isinstance(body, bytes) else json.dumps(body, ensure_ascii=False).encode("utf8")
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        url = urllib.parse.urlparse(self.path)
        qs = urllib.parse.parse_qs(url.query)
        if url.path in ("/", "/index.html"):
            self._send(200, (HERE / "index.html").read_bytes(), "text/html; charset=utf-8")
        elif url.path == "/api/packs":
            self._send(200, {"packs": packs(), "max_side_m": convert.SIDE_MAX})
        elif url.path == "/api/search":
            try:
                self._send(200, {"hits": search_place(qs.get("q", [""])[0])})
            except (OSError, ValueError, KeyError) as err:
                self._send(502, {"error": f"ricerca non riuscita: {err}"})
        elif url.path == "/api/job":
            with JOBS_LOCK:
                job = JOBS.get(qs.get("id", [""])[0])
                body = dict(job) if job else None
            self._send(200 if body else 404, body or {"error": "nessun lavoro"})
        else:
            self._send(404, {"error": "not found"})

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))).decode("utf8") or "{}")
        if self.path == "/api/convert":
            try:
                bbox = {k: float(body["bbox"][k]) for k in ("south", "west", "north", "east")}
                convert.square_for(bbox)  # refuse a box too big before the job starts
                name = convert.slug(str(body.get("name") or "mappa"))
            except (KeyError, TypeError, ValueError) as err:
                return self._send(400, {"error": f"riquadro non valido: {err}"})
            job_id = uuid.uuid4().hex[:12]
            with JOBS_LOCK:
                JOBS[job_id] = {"state": "running", "log": [], "name": name}
            threading.Thread(target=run_job, args=(job_id, bbox, name), daemon=True).start()
            self._send(200, {"job": job_id, "name": name})
        elif self.path == "/api/play":
            try:
                cmd = start_game(convert.slug(str(body.get("name", ""))))
                self._send(200, {"started": " ".join(cmd)})
            except (OSError, FileNotFoundError) as err:
                self._send(400, {"error": str(err)})
        else:
            self._send(404, {"error": "not found"})

    def log_message(self, fmt, *args):
        pass


if __name__ == "__main__":
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    url = f"http://127.0.0.1:{PORT}"
    print(f"Importa mappe reali: {url}  (Ctrl+C per chiudere)")
    if "--no-browser" not in sys.argv:
        webbrowser.open(url)
    srv.serve_forever()
