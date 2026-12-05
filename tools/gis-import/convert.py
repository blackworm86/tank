"""Offline converter: a real place (a square of up to 992 m) into a map pack for the game (`--gis`).

Writes one folder, `maps/gis/<name>/`:
  pack.json      what the pack is: side, axes, file list, attributions, the heights' encoding
  heights.f32    the ground per 1 m cell, metres above the lowest cell, float32 little endian, index x + side*z
  water.u8 wood.u8 road.u8 building.u8   masks, one byte per cell (1 = yes), same index
  vectors.json  the footprints (buildings), the road and waterway lines, the water and wood areas

Sources (no key needed):
  * elevation: AWS Terrain Tiles, "terrarium" PNGs (height = R*256 + G + B/256 - 32768), mosaicked and sampled
    bilinearly at each 1 m cell centre;
  * features: the OpenStreetMap data of the square, from the Overpass API (ODbL: the attribution is in pack.json).
Every request carries the User-Agent below and nothing about the user.

Only the standard library, numpy and Pillow are needed. Run from the repository root or anywhere:
  python tools/gis-import/convert.py --bbox 41.9580,12.7800,41.9700,12.8000 --name tivoli
  python tools/gis-import/convert.py --offline ...   (uses only what is in the cache folder)
The vertical rescale to the game's 64 m world is done by the game (src/world/gis.rs), not here: the pack keeps the
real metres, so the same pack can be played at another scale.
"""

import argparse
import datetime
import hashlib
import json
import math
import pathlib
import sys

import numpy as np
from PIL import Image, ImageDraw

UA = "rustline-gis-import/0.1"
TERRARIUM = "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png"
OVERPASS = "https://overpass-api.de/api/interpreter"
PACK_FORMAT = "rustline-gis-pack/1"
R_EARTH = 6371000.0
SIDE_MIN, SIDE_MAX, SIDE_STEP = 192, 992, 16

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parent.parent
CACHE_DEFAULT = HERE / "cache"

# OSM highway class -> the road's width in metres (1 cell = 1 m)
ROAD_WIDTH = {
    "motorway": 14, "motorway_link": 8, "trunk": 12, "trunk_link": 7, "primary": 10, "primary_link": 6,
    "secondary": 8, "secondary_link": 5, "tertiary": 7, "tertiary_link": 5, "residential": 6,
    "living_street": 5, "unclassified": 5, "service": 4, "track": 3, "pedestrian": 3, "footway": 2,
    "path": 2, "cycleway": 2, "steps": 2,
}
# OSM waterway class -> width in metres (lines only; areas come from natural=water and the like)
WATERWAY_WIDTH = {"river": 14, "canal": 8, "stream": 4, "drain": 2, "ditch": 1}

ATTRIBUTIONS = [
    {"source": "OpenStreetMap", "contributors": "© OpenStreetMap contributors",
     "licence": "ODbL 1.0", "url": "https://www.openstreetmap.org/copyright", "used": "buildings, roads, waterways, water, woods"},
    {"source": "AWS Terrain Tiles (terrarium)", "contributors": "Terrain Tiles: the public elevation sources they merge (see the registry page)",
     "licence": "see https://registry.opendata.aws/terrain-tiles/", "url": "https://registry.opendata.aws/terrain-tiles/",
     "used": "ground heights"},
]


def log(msg):
    print(msg, flush=True)


# ---------------------------------------------------------------- geometry

def haversine_m(lat1, lon1, lat2, lon2):
    p1, p2 = math.radians(lat1), math.radians(lat2)
    dp, dl = p2 - p1, math.radians(lon2 - lon1)
    a = math.sin(dp / 2) ** 2 + math.cos(p1) * math.cos(p2) * math.sin(dl / 2) ** 2
    return 2 * R_EARTH * math.asin(math.sqrt(a))


def square_for(bbox):
    """The square a drawn box is converted to: its centre, its side in metres (a multiple of 16, 192 to 992).

    `bbox` has south, west, north, east in degrees. A box wider than 992 m is refused, not clamped, so the user
    sees why. Returns (lat0, lon0, side_m, width_m, height_m).
    """
    s, w, n, e = bbox["south"], bbox["west"], bbox["north"], bbox["east"]
    if not (-90 <= s < n <= 90 and -180 <= w < e <= 180):
        raise ValueError("bbox out of range or empty")
    lat0, lon0 = (s + n) / 2, (w + e) / 2
    width = haversine_m(lat0, w, lat0, e)
    height = haversine_m(s, lon0, n, lon0)
    need = max(width, height)
    if need > SIDE_MAX + 0.5:
        raise ValueError(f"the box is {need:.0f} m: at most {SIDE_MAX} m a side")
    side = int(math.ceil((need - 0.5) / SIDE_STEP) * SIDE_STEP)  # 0.5 m of rounding is not a step
    side = max(SIDE_MIN, min(SIDE_MAX, side))
    return lat0, lon0, side, width, height


class Grid:
    """The square of the pack: metres east (x) from its west edge and south (z) from its north edge; cell (x, z) is
    the metre [x, x+1) x [z, z+1). Equirectangular round the centre: at 1 km the error is well under a metre."""

    def __init__(self, lat0, lon0, side):
        self.lat0, self.lon0, self.side = lat0, lon0, side
        self.kx = math.radians(1) * R_EARTH * math.cos(math.radians(lat0))
        self.ky = math.radians(1) * R_EARTH

    def to_m(self, lat, lon):
        """(x, z) metres from the square's west and north edges, for a lat/lon."""
        return ((lon - self.lon0) * self.kx + self.side / 2, (self.lat0 - lat) * self.ky + self.side / 2)

    def cell_latlon(self):
        """Lat and lon arrays (side x side, row z) of every cell's centre."""
        c = np.arange(self.side, dtype=np.float64) + 0.5
        x = c[None, :]
        z = c[:, None]
        lat = self.lat0 - (z - self.side / 2) / self.ky
        lon = self.lon0 + (x - self.side / 2) / self.kx
        return np.broadcast_to(lat, (self.side, self.side)), np.broadcast_to(lon, (self.side, self.side))

    def bbox_latlon(self, margin_m=20.0):
        half = self.side / 2 + margin_m
        s = self.lat0 - half / self.ky
        n = self.lat0 + half / self.ky
        w = self.lon0 - half / self.kx
        e = self.lon0 + half / self.kx
        return s, w, n, e


# ---------------------------------------------------------------- elevation

def merc_px(lat, lon, z):
    """Global pixel (256 px tiles) of a lat/lon on zoom z, Web Mercator."""
    n = 2 ** z * 256
    px = (lon + 180.0) / 360.0 * n
    lr = np.radians(np.clip(lat, -85.0, 85.0))
    py = (1.0 - np.log(np.tan(lr) + 1.0 / np.cos(lr)) / math.pi) / 2.0 * n
    return px, py


def tile_span(s, w, n, e, z):
    """Tile columns and rows covering a lat/lon box on zoom z."""
    x0, y0 = merc_px(n, w, z)
    x1, y1 = merc_px(s, e, z)
    return int(math.floor(x0 / 256)), int(math.floor(y0 / 256)), int(math.floor(x1 / 256)), int(math.floor(y1 / 256))


def decode_terrarium(png_bytes):
    """Heights (metres) of a terrarium PNG, 256 x 256."""
    import io
    img = np.asarray(Image.open(io.BytesIO(png_bytes)).convert("RGB"), dtype=np.float64)
    return img[..., 0] * 256.0 + img[..., 1] + img[..., 2] / 256.0 - 32768.0


def fetch_tile_cached(z, x, y, cache, offline, session):
    """The PNG bytes of one terrarium tile, from the cache or the network. Not published (404): None."""
    path = cache / "terrarium" / str(z) / str(x) / f"{y}.png"
    if path.exists():
        return path.read_bytes()
    if offline:
        raise FileNotFoundError(f"offline: no cached tile {path}")
    import requests
    url = TERRARIUM.format(z=z, x=x, y=y)
    for attempt in range(3):
        try:
            r = session.get(url, headers={"User-Agent": UA}, timeout=40)
            if r.status_code == 404:
                return None
            r.raise_for_status()
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(r.content)
            return r.content
        except requests.RequestException as err:
            if attempt == 2:
                raise RuntimeError(f"terrain tile {z}/{x}/{y} failed: {err}") from err
    return None


def sample_dem(grid, zoom, cache, offline, session, log_fn=log):
    """The ground per cell (metres, float64 side x side), bilinear from the mosaic of the terrain tiles."""
    s, w, n, e = grid.bbox_latlon()
    x0, y0, x1, y1 = tile_span(s, w, n, e, zoom)
    ntiles = (x1 - x0 + 1) * (y1 - y0 + 1)
    log_fn(f"  tegole terreno z{zoom}: {ntiles} ({x1 - x0 + 1} x {y1 - y0 + 1})")
    mosaic = np.zeros(((y1 - y0 + 1) * 256, (x1 - x0 + 1) * 256), dtype=np.float64)
    missing = 0
    for ty in range(y0, y1 + 1):
        for tx in range(x0, x1 + 1):
            png = fetch_tile_cached(zoom, tx, ty, cache, offline, session)
            if png is None:
                missing += 1
                continue
            mosaic[(ty - y0) * 256:(ty - y0 + 1) * 256, (tx - x0) * 256:(tx - x0 + 1) * 256] = decode_terrarium(png)
    if missing:
        # a missing tile is not sea level: the map would be flattened there without a word
        raise RuntimeError(f"{missing} tegole del terreno non disponibili al livello z{zoom}")
    lat, lon = grid.cell_latlon()
    px, py = merc_px(lat, lon, zoom)
    fx = px - x0 * 256 - 0.5
    fy = py - y0 * 256 - 0.5
    ix = np.clip(np.floor(fx).astype(int), 0, mosaic.shape[1] - 2)
    iy = np.clip(np.floor(fy).astype(int), 0, mosaic.shape[0] - 2)
    tx_ = np.clip(fx - ix, 0.0, 1.0)
    ty_ = np.clip(fy - iy, 0.0, 1.0)
    h = (mosaic[iy, ix] * (1 - tx_) * (1 - ty_) + mosaic[iy, ix + 1] * tx_ * (1 - ty_)
         + mosaic[iy + 1, ix] * (1 - tx_) * ty_ + mosaic[iy + 1, ix + 1] * tx_ * ty_)
    return h


def pick_zoom(grid, want):
    """`want` if the square fits in at most 36 tiles, else one zoom out (fewer, coarser tiles)."""
    s, w, n, e = grid.bbox_latlon()
    z = want
    while z > 10:
        x0, y0, x1, y1 = tile_span(s, w, n, e, z)
        if (x1 - x0 + 1) * (y1 - y0 + 1) <= 36:
            break
        z -= 1
    return z


# ---------------------------------------------------------------- OpenStreetMap

def overpass_query(s, w, n, e):
    box = f"{s:.6f},{w:.6f},{n:.6f},{e:.6f}"
    return (
        "[out:json][timeout:180];\n("
        f'way["building"]({box});'
        f'way["highway"]({box});'
        f'way["waterway"]({box});'
        f'way["natural"="water"]({box});'
        f'way["water"]({box});'
        f'way["landuse"="reservoir"]({box});'
        f'way["natural"="wood"]({box});'
        f'way["landuse"="forest"]({box});'
        f'relation["type"="multipolygon"]["natural"="water"]({box});'
        f'relation["type"="multipolygon"]["natural"="wood"]({box});'
        ");\nout geom;\n"
    )


def fetch_overpass(query, cache, offline, session):
    key = hashlib.sha1(query.encode("utf8")).hexdigest()[:16]
    path = cache / "overpass" / f"{key}.json"
    if path.exists():
        return json.loads(path.read_text(encoding="utf8"))
    if offline:
        raise FileNotFoundError(f"offline: no cached OSM data {path}")
    import requests
    for attempt in range(3):
        try:
            r = session.post(OVERPASS, data={"data": query}, headers={"User-Agent": UA}, timeout=240)
            r.raise_for_status()
            data = r.json()
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps(data), encoding="utf8")
            return data
        except (requests.RequestException, ValueError) as err:
            if attempt == 2:
                raise RuntimeError(f"Overpass failed: {err}") from err
    return {"elements": []}


def ring_of(geometry, grid):
    return [grid.to_m(p["lat"], p["lon"]) for p in geometry or []]


def classify(elements, grid):
    """Splits the OSM elements into the square's buildings, roads, waterways, water areas and woods, in metres."""
    out = {"buildings": [], "roads": [], "waterways": [], "water": [], "woods": []}
    for el in elements:
        tags = el.get("tags", {})
        if el["type"] == "relation":
            pts = []
            for m in el.get("members", []):
                if m.get("role", "outer") == "outer" and m.get("geometry"):
                    pts.append(ring_of(m["geometry"], grid))
            target = "water" if tags.get("natural") == "water" else "woods"
            for ring in pts:
                if len(ring) >= 3:
                    out[target].append({"poly": ring, "id": el["id"]})
            continue
        if el["type"] != "way":
            continue
        geom = el.get("geometry")
        if not geom or len(geom) < 2:
            continue
        pts = ring_of(geom, grid)
        closed = len(geom) >= 4 and geom[0] == geom[-1]
        if "building" in tags and closed:
            out["buildings"].append({"poly": pts[:-1], "id": el["id"], "tags": tags})
        elif "highway" in tags and tags["highway"] in ROAD_WIDTH:
            out["roads"].append({"pts": pts, "width_m": ROAD_WIDTH[tags["highway"]], "kind": tags["highway"], "id": el["id"]})
        elif "waterway" in tags and tags["waterway"] in WATERWAY_WIDTH and not closed:
            out["waterways"].append({"pts": pts, "width_m": WATERWAY_WIDTH[tags["waterway"]], "kind": tags["waterway"], "id": el["id"]})
        elif closed and (tags.get("natural") == "water" or "water" in tags or tags.get("landuse") == "reservoir"):
            out["water"].append({"poly": pts[:-1], "id": el["id"]})
        elif closed and (tags.get("natural") == "wood" or tags.get("landuse") == "forest"):
            out["woods"].append({"poly": pts[:-1], "id": el["id"]})
    return out


def building_height(tags):
    try:
        if "height" in tags:
            return float(str(tags["height"]).replace("m", "").strip())
    except ValueError:
        pass
    try:
        if "building:levels" in tags:
            return 3.0 * float(tags["building:levels"])
    except ValueError:
        pass
    return None


def rasterize(classified, side):
    """The four masks (1 byte per cell, row z) from the classified features."""
    masks = {}
    for name in ("water", "wood", "road", "building"):
        masks[name] = Image.new("L", (side, side), 0)
    dw = {name: ImageDraw.Draw(img) for name, img in masks.items()}
    for w_ in classified["water"]:
        dw["water"].polygon([tuple(p) for p in w_["poly"]], fill=255)
    for wl in classified["waterways"]:
        dw["water"].line([tuple(p) for p in wl["pts"]], fill=255, width=max(1, int(wl["width_m"])), joint="curve")
    for wd in classified["woods"]:
        dw["wood"].polygon([tuple(p) for p in wd["poly"]], fill=255)
    for r in classified["roads"]:
        dw["road"].line([tuple(p) for p in r["pts"]], fill=255, width=max(1, int(r["width_m"])), joint="curve")
    for b in classified["buildings"]:
        dw["building"].polygon([tuple(p) for p in b["poly"]], fill=255)
    return {k: (np.asarray(img, dtype=np.uint8) > 0).astype(np.uint8) for k, img in masks.items()}


def vector_json(classified):
    """The vector side of the pack: each building with its footprint's bounding box, levels and height."""
    buildings = []
    for b in classified["buildings"]:
        xs = [p[0] for p in b["poly"]]
        zs = [p[1] for p in b["poly"]]
        if not xs:
            continue
        tags = b["tags"]
        levels = None
        try:
            levels = int(float(tags["building:levels"])) if "building:levels" in tags else None
        except ValueError:
            levels = None
        buildings.append({
            "id": b["id"],
            "poly": [[round(x, 2), round(z, 2)] for x, z in b["poly"]],
            "bbox": [round(min(xs), 2), round(min(zs), 2), round(max(xs), 2), round(max(zs), 2)],
            "levels": levels,
            "height_m": building_height(tags),
            "kind": tags.get("building", "yes"),
        })
    return {
        "buildings": buildings,
        "roads": [{"id": r["id"], "kind": r["kind"], "width_m": r["width_m"],
                   "pts": [[round(x, 2), round(z, 2)] for x, z in r["pts"]]} for r in classified["roads"]],
        "waterways": [{"id": w_["id"], "kind": w_["kind"], "width_m": w_["width_m"],
                       "pts": [[round(x, 2), round(z, 2)] for x, z in w_["pts"]]} for w_ in classified["waterways"]],
        "water": [{"id": w_["id"], "poly": [[round(x, 2), round(z, 2)] for x, z in w_["poly"]]} for w_ in classified["water"]],
        "woods": [{"id": w_["id"], "poly": [[round(x, 2), round(z, 2)] for x, z in w_["poly"]]} for w_ in classified["woods"]],
    }


# ---------------------------------------------------------------- the pack

def build_pack(bbox, name, out_dir, cache, zoom=15, offline=False, session=None, log_fn=log):
    """Makes the pack of a drawn box into `out_dir`. Returns the pack.json dict."""
    if session is None and not offline:
        import requests
        session = requests.Session()
    lat0, lon0, side, width, height = square_for(bbox)
    grid = Grid(lat0, lon0, side)
    log_fn(f"[1/4] quadrato {side} m x {side} m (box {width:.0f} x {height:.0f} m) centrato su {lat0:.5f}, {lon0:.5f}")
    z = pick_zoom(grid, zoom)
    dem = sample_dem(grid, z, cache, offline, session, log_fn)
    dem_min = float(dem.min())
    heights = (dem - dem_min).astype("<f4")
    log_fn(f"  quota: da {dem_min:.1f} m a {dem_min + float(heights.max()):.1f} m")
    log_fn("[2/4] dati OpenStreetMap (Overpass)")
    s, w, n, e = grid.bbox_latlon()
    data = fetch_overpass(overpass_query(s, w, n, e), cache, offline, session)
    classified = classify(data.get("elements", []), grid)
    counts = {k: len(v) for k, v in classified.items()}
    log_fn(f"  {counts}")
    log_fn("[3/4] maschere e vettori")
    masks = rasterize(classified, side)
    vectors = vector_json(classified)
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "heights.f32").write_bytes(heights.tobytes())
    for key, arr in masks.items():
        (out_dir / f"{key}.u8").write_bytes(arr.tobytes())
    (out_dir / "vectors.json").write_text(json.dumps(vectors, ensure_ascii=False), encoding="utf8")
    pack = {
        "format": PACK_FORMAT,
        "name": name,
        "created": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
        "centre": {"lat": round(lat0, 7), "lon": round(lon0, 7)},
        "drawn_box": {"south": bbox["south"], "west": bbox["west"], "north": bbox["north"], "east": bbox["east"]},
        "drawn_m": [round(width, 1), round(height, 1)],
        "side_m": side,
        "cell_m": 1.0,
        "axes": "x east from the square's west edge, z south from its north edge; cell (x, z) at index x + side_m * z",
        "heights": {"file": "heights.f32", "encoding": "float32 little endian", "unit": "m",
                    "zero": "the lowest cell of the square", "raw_range_m": round(float(heights.max()), 2),
                    "dem_min_m_asl": round(dem_min, 2), "terrain_zoom": z},
        "masks": {k: {"file": f"{k}.u8", "encoding": "uint8, 1 = yes"} for k in ("water", "wood", "road", "building")},
        "vectors": {"file": "vectors.json", "counts": counts},
        "attributions": ATTRIBUTIONS,
        "generator": "tools/gis-import/convert.py",
    }
    (out_dir / "pack.json").write_text(json.dumps(pack, indent=2, ensure_ascii=False), encoding="utf8")
    log_fn(f"[4/4] pacco scritto in {out_dir}")
    return pack


def slug(name):
    keep = "".join(c if c.isalnum() or c in "-_" else "-" for c in name.strip().lower())
    return keep.strip("-") or "mappa"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--bbox", required=True, help="south,west,north,east in degrees")
    ap.add_argument("--name", default="mappa")
    ap.add_argument("--out", help="the pack folder (default: maps/gis/<name>)")
    ap.add_argument("--cache", default=str(CACHE_DEFAULT))
    ap.add_argument("--zoom", type=int, default=15, help="terrain zoom (the bucket publishes up to 15)")
    ap.add_argument("--offline", action="store_true", help="use only the cache (no network)")
    a = ap.parse_args(argv)
    s, w, n, e = (float(v) for v in a.bbox.split(","))
    name = slug(a.name)
    out = pathlib.Path(a.out) if a.out else REPO / "maps" / "gis" / name
    try:
        build_pack({"south": s, "west": w, "north": n, "east": e}, name, out, pathlib.Path(a.cache), a.zoom, a.offline)
    except (ValueError, RuntimeError, FileNotFoundError) as err:
        print(f"errore: {err}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
