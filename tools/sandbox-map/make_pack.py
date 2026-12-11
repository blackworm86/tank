"""A drawn test map, once the sandbox's (the director, 2026-12-10: "la mappa di test è troppo complessa, disegnane una
più semplice, con ogni tipo di nemico, edificio, strada, terreno, con dislivelli limitati").

Since 2026-12-11 the sandbox plays on a procedural map (`[sandbox]` in config/game.toml; the director: "le mappe del
gioco devono essere generate proceduralmente"). This pack is left only as a fixture for the tests that read a pack
(tests/building_cap.rs, tests/elements_fall.rs).

Writes a map pack (the format of tools/gis-import/convert.py, read by src/world/gis.rs) to maps/sandbox/: a square of
256 m, x east and z south, 1 m cells. Run from the repo root:

    python tools/sandbox-map/make_pack.py

The layout, kept simple on purpose:
- the tank starts at the south (128, 232) facing north, up the main road (the pack is written turned, the start at
  the north facing south, as the camera looks); the range of enemies stands ahead of it
  (src/systems/sandbox.rs RANGE_BANDS, RANGE_HULLS);
- the ground is almost flat (gentle swells under 1 m), with a low hill to the north-west (3 m) and a rise to the
  east (2 m): at most about 4 m of relief;
- roads: the main road north-south (7 m), a street east-west (6 m) through the village, a track (3 m) to the wood,
  a service lane (4 m) into the yard;
- buildings along the street, one of each wall the game builds: plaster houses (low and tall), concrete shops and
  offices, a metal warehouse and barn, brick buildings (low, a church, a tower);
- a wood to the north-east, a pond to the south-east, a stream to the west, a rocky spur west of the range;
- the forest biome's ground: soil and sand, grass in patches, mud under the water, rock on the spur's sides.
"""
import json
import math
import struct
from pathlib import Path

N = 256
OUT = Path("maps/sandbox")


def bump(x, z, cx, cz, r, h):
    """A smooth mound of height h and radius r at (cx, cz)."""
    d = math.hypot(x - cx, z - cz) / r
    return h * (0.5 + 0.5 * math.cos(math.pi * d)) if d < 1 else 0.0


def height(x, z):
    swell = 0.4 * math.sin(x / 23.0) * math.cos(z / 29.0) + 0.3 * math.sin((x + z) / 41.0)
    # a rocky spur (2.5 m, steep sides: the ground shows its rock) west of the range
    spur = 2.5 if math.hypot(x - 75, z - 205) < 8 else 0.0
    return 1.0 + swell + spur + bump(x, z, 55, 60, 40, 3.0) + bump(x, z, 225, 150, 30, 2.0)


def line_mask(mask, pts, width):
    """Marks every cell within width/2 of the polyline pts."""
    r = width / 2.0
    for (ax, az), (bx, bz) in zip(pts, pts[1:]):
        x0, x1 = int(min(ax, bx) - r) - 1, int(max(ax, bx) + r) + 2
        z0, z1 = int(min(az, bz) - r) - 1, int(max(az, bz) + r) + 2
        dx, dz = bx - ax, bz - az
        ll = dx * dx + dz * dz or 1.0
        for z in range(max(z0, 0), min(z1, N)):
            for x in range(max(x0, 0), min(x1, N)):
                px, pz = x + 0.5, z + 0.5
                t = max(0.0, min(1.0, ((px - ax) * dx + (pz - az) * dz) / ll))
                if math.hypot(px - ax - t * dx, pz - az - t * dz) <= r:
                    mask[x + N * z] = 1


def main():
    heights = [height(x, z) for z in range(N) for x in range(N)]
    water, wood, road, building = (bytearray(N * N) for _ in range(4))

    roads = [
        ("primary", 7, [[128, 0], [128, 256]]),
        ("residential", 6, [[0, 140], [256, 140]]),
        ("track", 3, [[128, 100], [160, 80], [200, 60], [230, 30]]),
        ("service", 4, [[165, 140], [165, 158]]),
    ]
    for _, w, pts in roads:
        line_mask(road, pts, w)

    # the pond (south-east) and the stream (west), clear of the roads
    for z in range(N):
        for x in range(N):
            if math.hypot(x - 205, z - 205) < 13:
                water[x + N * z] = 1
    stream = [[18, 0], [24, 40], [16, 80], [22, 118], [18, 132]]
    line_mask(water, stream, 4)

    # the wood (north-east) and a row of trees along the west field
    for z in range(N):
        for x in range(N):
            if math.hypot(x - 205, z - 45) < 32 or (40 <= x <= 46 and 170 <= z <= 240):
                wood[x + N * z] = 1

    # one building of each wall: [kind, levels, west, north, east, south]
    bld = [
        ("house", 2, 58, 118, 70, 131),
        ("apartments", 5, 78, 112, 94, 131),
        ("commercial", 1, 146, 116, 162, 131),
        ("office", 3, 172, 113, 188, 131),
        ("yes", 2, 58, 149, 72, 163),
        ("church", 3, 82, 149, 98, 170),
        ("tower", 6, 104, 149, 114, 159),
        ("warehouse", 1, 172, 150, 200, 168),
        ("barn", 1, 206, 150, 220, 164),
        ("hospital", 2, 30, 149, 46, 163),
        ("shack", 1, 140, 151, 146, 156),  # A5: planks and posts, 2-4 rounds
    ]
    buildings = []
    for i, (kind, lv, w, n, e, s) in enumerate(bld):
        for z in range(n, s):
            for x in range(w, e):
                building[x + N * z] = 1
        buildings.append({"id": i + 1, "poly": [[w, n], [e, n], [e, s], [w, s]], "bbox": [w, n, e, s], "levels": lv, "height_m": lv * 3.0, "kind": kind})

    # drawn with the start at the south; written turned north for south, so the camera (its default turn) looks up
    # the road from the start toward the range and the village
    flip = lambda m: [m[x + N * (N - 1 - z)] for z in range(N) for x in range(N)]
    heights = flip(heights)
    water, wood, road, building = (bytearray(flip(m)) for m in (water, wood, road, building))
    fz = lambda pts: [[x, N - z] for x, z in pts]
    roads = [(k, w, fz(p)) for k, w, p in roads]
    stream = fz(stream)
    for b in buildings:
        w, n, e, s = b["bbox"]
        b["bbox"] = [w, N - s, e, N - n]
        b["poly"] = fz(b["poly"])

    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "heights.f32").write_bytes(struct.pack(f"<{N * N}f", *heights))
    for name, m in [("water", water), ("wood", wood), ("road", road), ("building", building)]:
        (OUT / f"{name}.u8").write_bytes(bytes(m))
    vectors = {
        "buildings": buildings,
        "roads": [{"id": i + 1, "kind": k, "width_m": w, "pts": p} for i, (k, w, p) in enumerate(roads)],
        "waterways": [{"id": 100, "kind": "stream", "width_m": 4, "pts": stream}],
    }
    (OUT / "vectors.json").write_text(json.dumps(vectors, indent=1), encoding="utf-8")
    meta = {
        "format": "rustline-gis-pack/1",
        "name": "sandbox",
        "side_m": N,
        "cell_m": 1.0,
        "axes": "x east from the square's west edge, z south from its north edge; cell (x, z) at index x + side_m * z",
        "attributions": [],
        "sites": False,
        "biome": "forest",
        "generator": "tools/sandbox-map/make_pack.py",
    }
    (OUT / "pack.json").write_text(json.dumps(meta, indent=1), encoding="utf-8")
    print(f"maps/sandbox: {len(buildings)} edifici, {len(roads)} strade, rilievo {max(heights) - min(heights):.1f} m")


if __name__ == "__main__":
    main()
