"""Prepares the portrait test bench's data (design/ritratti.md, tools/ritratti/banco/index.html).

Writes into the folder given (default: tools/ritratti/banco/dati, not committed):
  cfg.json   config/ritratti.toml as JSON, as the page and verifica.mjs read it
  kit.json   assets/ui/ritratti/kit.json as it is
  kit.bin    assets/ui/ritratti/kit.rgba as it is (the pieces' exact bytes: a PNG through a canvas would
             change the colours of the half-transparent pixels), for verifica.mjs
  kit.gz.txt the same bytes gzipped, in base64: what the page loads (the artifact serves no .bin)

    python tools/ritratti/banco/costruisci.py [cartella]
"""

import base64
import gzip
import json
import shutil
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]


def main() -> None:
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parent / "dati"
    out.mkdir(parents=True, exist_ok=True)
    cfg = tomllib.loads((ROOT / "config" / "ritratti.toml").read_text(encoding="utf-8"))
    (out / "cfg.json").write_text(json.dumps(cfg, ensure_ascii=False), encoding="utf-8")
    shutil.copyfile(ROOT / "assets" / "ui" / "ritratti" / "kit.json", out / "kit.json")
    shutil.copyfile(ROOT / "assets" / "ui" / "ritratti" / "kit.rgba", out / "kit.bin")
    raw = (ROOT / "assets" / "ui" / "ritratti" / "kit.rgba").read_bytes()
    (out / "kit.gz.txt").write_text(base64.b64encode(gzip.compress(raw, 9, mtime=0)).decode("ascii"), encoding="ascii")
    print(f"banco dei ritratti: dati in {out}")


if __name__ == "__main__":
    main()
