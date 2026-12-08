"""The interface's palette as a picture and as an Aseprite palette, from config/interfaccia.json's colours.

    python tools/ui-import/palette.py

Writes design/palette-interfaccia.png and design/palette-interfaccia.gpl (Aseprite: Palette → Load Palette).
"""

import json
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
C = json.loads((ROOT / "config/interfaccia.json").read_text(encoding="utf8"))["colors"]
FORMS = ["protezione", "colonna", "riga", "cuneo", "scaglione dx", "scaglione sx"]
FAM = [
    ("INTERFACCIA", [("BG", C["bg"], "dentro pulsanti"), ("CARD", C["card_bg"], "fondo schede (50%)"), ("TEXT", C["text"], "testo, cornici"), ("DIM", C["dim"], "spento, attesa"), ("EMPTY", C["empty"], "barra vuota")]),
    ("SQUADRE (MASSIMO 4)", [(f"SQUADRA {i + 1}", c, n) for i, (c, n) in enumerate(zip(C["squads"], ["blu", "magenta", "turchese", "viola"]))]),
    ("STATO", [("OK", C["ok"], "salute, integrità"), ("XP", C["xp"], "esperienza, pronto"), ("LEVEL", C["level"], "livello, velocità"), ("BAD", C["bad"], "danno, morto"), ("MORALE", C["morale"], "morale"), ("GOLD", C["gold"], "rottami")]),
    ("SQUADRA: POSTURA, PASSO, FUOCO", [("POSTURA", C["posture"], "etichetta postura"), ("PASSO", C["gait"], "corsa, furtiva"), ("SOPPRESSO", C["suppressed"], "sotto fuoco"), ("INCHIODATO", C["pinned"], "non si muove")]),
    ("FORMAZIONI", [(n.upper(), c, "formazione") for n, c in zip(FORMS, C["forms"])]),
    ("COLPI", [("AP", C["ap"], "perforante: corazze"), ("HE", C["he"], "HEAT: carri leggeri"), ("FR", C["frag"], "frag: fanteria, muri"), ("IN", C["inc"], "incendiario")]),
]


def main():
    f = ROOT / "assets/fonts/"
    big = ImageFont.truetype(str(f / "AsepriteFont.ttf"), 28)
    head = ImageFont.truetype(str(f / "AsepriteFont.ttf"), 14)
    lab = ImageFont.truetype(str(f / "FiraSans-Bold.ttf"), 15)
    sub = ImageFont.truetype(str(f / "FiraSans-Regular.ttf"), 14)
    cw, sw, sh, m = 168, 144, 56, 40
    w = m * 2 + 6 * cw - (cw - sw)
    h = m + 60 + len(FAM) * (28 + sh + 66 + 20)
    img = Image.new("RGB", (w, h), "#141414")
    d = ImageDraw.Draw(img)
    d.text((m, m), "RUSTLINE · PALETTE INTERFACCIA", font=big, fill="#FFFFFF")
    y = m + 60
    for fam, items in FAM:
        d.text((m, y), fam, font=head, fill="#9AA4AE")
        y += 28
        for i, (name, hx, use) in enumerate(items):
            x = m + i * cw
            rgb = hx[:7]
            if fam == "COLPI":
                d.rectangle([x, y, x + sw - 1, y + sh - 1], fill="#000000", outline="#FFFFFF", width=2)
                d.text((x + 12, y + sh / 2), name, font=big, fill=rgb, anchor="lm")
            else:
                d.rectangle([x, y, x + sw - 1, y + sh - 1], fill=rgb, outline="#555555" if rgb in ("#000000", "#262626") else None)
            for t, fo, col, dy in ((name, lab, "#FFFFFF", sh + 8), (hx.upper(), sub, "#CFCFCF", sh + 27), (use, sub, "#9A9A9A", sh + 45)):
                assert d.textlength(t, font=fo) <= cw - 10, f"testo troppo lungo: {t}"
                d.text((x, y + dy), t, font=fo, fill=col)
        y += sh + 66 + 20
    img.save(ROOT / "design/palette-interfaccia.png")
    rows = [(name, hx) for _, items in FAM for name, hx, _ in items]
    gpl = "GIMP Palette\nName: Rustline interfaccia\nColumns: 6\n#\n" + "".join(
        "%3d %3d %3d\t%s\n" % (int(hx[1:3], 16), int(hx[3:5], 16), int(hx[5:7], 16), name) for name, hx in rows
    )
    (ROOT / "design/palette-interfaccia.gpl").write_text(gpl, encoding="utf8", newline="\n")
    print(f"palette: {len(rows)} colori, {img.size}")


if __name__ == "__main__":
    main()
