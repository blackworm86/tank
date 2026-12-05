"""Self-test of the converter, offline: synthetic terrain tiles and an OSM fixture in a temporary cache.

    python -m unittest discover -s tools/gis-import/tests -v
"""

import hashlib
import io
import json
import pathlib
import sys
import tempfile
import unittest

import numpy as np
from PIL import Image

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import convert  # noqa: E402

CENTRE = (41.9637, 12.7985)


def box_around(lat, lon, half_m):
    dlat = half_m / convert.R_EARTH * 180 / np.pi
    dlon = half_m / (convert.R_EARTH * np.cos(np.radians(lat))) * 180 / np.pi
    return {"south": lat - dlat, "north": lat + dlat, "west": lon - dlon, "east": lon + dlon}


def terrarium_png(h):
    """A 256 x 256 terrarium PNG whose height is h (metres, array of 256 x 256)."""
    v = np.asarray(h, dtype=np.float64) + 32768.0
    r = np.floor(v / 256.0)
    g = np.floor(v - r * 256.0)
    b = np.floor((v - r * 256.0 - g) * 256.0)
    img = np.stack([r, g, b], axis=-1).clip(0, 255).astype(np.uint8)
    buf = io.BytesIO()
    Image.fromarray(img, "RGB").save(buf, format="PNG")
    return buf.getvalue()


def fixture_elements(grid):
    """A house, a road across, a river line and a wood, in lat/lon around the square."""
    def ll(x, z):
        return {"lat": grid.lat0 - (z - grid.side / 2) / grid.ky, "lon": grid.lon0 + (x - grid.side / 2) / grid.kx}
    s = grid.side
    house = [ll(s * 0.30, s * 0.30), ll(s * 0.40, s * 0.30), ll(s * 0.40, s * 0.40), ll(s * 0.30, s * 0.40)]
    house.append(house[0])
    road = [ll(0, s * 0.5), ll(s, s * 0.5)]
    river = [ll(s * 0.7, 0), ll(s * 0.7, s)]
    wood = [ll(s * 0.6, s * 0.6), ll(s * 0.9, s * 0.6), ll(s * 0.9, s * 0.9), ll(s * 0.6, s * 0.9)]
    wood.append(wood[0])
    return [
        {"type": "way", "id": 1, "tags": {"building": "yes", "building:levels": "3"}, "geometry": house},
        {"type": "way", "id": 2, "tags": {"highway": "residential"}, "geometry": road},
        {"type": "way", "id": 3, "tags": {"waterway": "river"}, "geometry": river},
        {"type": "way", "id": 4, "tags": {"natural": "wood"}, "geometry": wood},
    ]


class SquareTests(unittest.TestCase):
    def test_side_is_a_multiple_of_16_at_least_192(self):
        lat, lon = CENTRE
        self.assertEqual(convert.square_for(box_around(lat, lon, 25))[2], 192)
        self.assertEqual(convert.square_for(box_around(lat, lon, 100))[2], 208)
        self.assertEqual(convert.square_for(box_around(lat, lon, 236))[2], 480)

    def test_a_box_over_the_maximum_is_refused(self):
        lat, lon = CENTRE
        with self.assertRaises(ValueError):
            convert.square_for(box_around(lat, lon, 600))

    def test_bad_box_is_refused(self):
        with self.assertRaises(ValueError):
            convert.square_for({"south": 2, "west": 1, "north": 1, "east": 2})


class GeometryTests(unittest.TestCase):
    def test_grid_round_trip(self):
        g = convert.Grid(*CENTRE, 400)
        lat, lon = g.cell_latlon()
        x, z = g.to_m(lat[10, 20], lon[10, 20])
        self.assertAlmostEqual(x, 20.5, places=3)
        self.assertAlmostEqual(z, 10.5, places=3)

    def test_zoom_falls_back_when_too_many_tiles(self):
        g = convert.Grid(*CENTRE, 992)
        self.assertLessEqual(convert.pick_zoom(g, 19), 19)
        s, w, n, e = g.bbox_latlon()
        z = convert.pick_zoom(g, 16)
        x0, y0, x1, y1 = convert.tile_span(s, w, n, e, z)
        self.assertLessEqual((x1 - x0 + 1) * (y1 - y0 + 1), 36)

    def test_terrarium_decodes_back(self):
        h = np.full((256, 256), 123.456)
        back = convert.decode_terrarium(terrarium_png(h))
        self.assertTrue(np.allclose(back, h, atol=1 / 256 + 1e-9))


class ClassifyTests(unittest.TestCase):
    def test_features_are_sorted_into_their_lists(self):
        g = convert.Grid(*CENTRE, 400)
        c = convert.classify(fixture_elements(g), g)
        self.assertEqual(len(c["buildings"]), 1)
        self.assertEqual(c["buildings"][0]["tags"]["building:levels"], "3")
        self.assertEqual(len(c["roads"]), 1)
        self.assertEqual(c["roads"][0]["width_m"], convert.ROAD_WIDTH["residential"])
        self.assertEqual(len(c["waterways"]), 1)
        self.assertEqual(len(c["woods"]), 1)

    def test_masks_have_the_features(self):
        g = convert.Grid(*CENTRE, 400)
        c = convert.classify(fixture_elements(g), g)
        m = convert.rasterize(c, 400)
        self.assertEqual(m["building"].shape, (400, 400))
        self.assertEqual(m["building"][int(400 * 0.35), int(400 * 0.35)], 1)
        self.assertEqual(m["road"][200, 200], 1)
        self.assertEqual(m["water"][200, 280], 1)
        self.assertEqual(m["wood"][int(400 * 0.75), int(400 * 0.75)], 1)
        self.assertEqual(m["wood"][10, 10], 0)

    def test_building_height_from_levels_or_height_tag(self):
        self.assertEqual(convert.building_height({"building:levels": "4"}), 12.0)
        self.assertEqual(convert.building_height({"height": "9.5 m"}), 9.5)
        self.assertIsNone(convert.building_height({}))


class PackTests(unittest.TestCase):
    """build_pack offline: a complete pack from the cache, and what it holds."""

    def test_pack_is_written_from_the_cache(self):
        lat, lon = CENTRE
        bbox = box_around(lat, lon, 110)
        lat0, lon0, side, _, _ = convert.square_for(bbox)
        g = convert.Grid(lat0, lon0, side)
        with tempfile.TemporaryDirectory() as tmp:
            cache = pathlib.Path(tmp) / "cache"
            out = pathlib.Path(tmp) / "pack"
            zoom = convert.pick_zoom(g, 16)
            s, w, n, e = g.bbox_latlon()
            x0, y0, x1, y1 = convert.tile_span(s, w, n, e, zoom)
            for ty in range(y0, y1 + 1):
                for tx in range(x0, x1 + 1):
                    # ground rising eastwards: 100 m at the west edge, +40 m at the east edge of the tile grid
                    xs = (np.arange(256) + tx * 256 - x0 * 256) / ((x1 - x0 + 1) * 256)
                    h = 100.0 + 40.0 * np.tile(xs, (256, 1))
                    p = cache / "terrarium" / str(zoom) / str(tx) / f"{ty}.png"
                    p.parent.mkdir(parents=True, exist_ok=True)
                    p.write_bytes(terrarium_png(h))
            query = convert.overpass_query(s, w, n, e)
            key = hashlib.sha1(query.encode("utf8")).hexdigest()[:16]
            (cache / "overpass").mkdir(parents=True, exist_ok=True)
            (cache / "overpass" / f"{key}.json").write_text(json.dumps({"elements": fixture_elements(g)}), encoding="utf8")

            pack = convert.build_pack(bbox, "test", out, cache, 16, offline=True, log_fn=lambda m: None)

            self.assertEqual(pack["format"], convert.PACK_FORMAT)
            self.assertEqual(pack["side_m"], side)
            heights = np.frombuffer((out / "heights.f32").read_bytes(), dtype="<f4")
            self.assertEqual(heights.size, side * side)
            self.assertAlmostEqual(float(heights.min()), 0.0, places=3)
            self.assertGreater(float(heights.max()), 5.0)  # the ramp rises about 10 m across this square
            for k in ("water", "wood", "road", "building"):
                self.assertEqual(np.frombuffer((out / f"{k}.u8").read_bytes(), dtype=np.uint8).size, side * side)
            vec = json.loads((out / "vectors.json").read_text(encoding="utf8"))
            self.assertEqual(len(vec["buildings"]), 1)
            self.assertEqual(len(vec["roads"]), 1)
            self.assertTrue(any("OpenStreetMap" in a["source"] for a in pack["attributions"]))


if __name__ == "__main__":
    unittest.main()
