"""Draw the 16x16 unit icons from design/icone-unita-16.md and a preview grid.

Type icons: the director's Units_Small frame (white 2 px rounded border, black inside), glyph in the 10x10 inner area.
Status icons: coloured glyph with a 1 px black outline (4-neighbour), transparent background.
"""
import math
import sys
from PIL import Image, ImageDraw, ImageFont

OUT = sys.argv[1]
W = (255, 255, 255, 255)
K = (0, 0, 0, 255)
RED = (255, 36, 36, 255)
YEL = (255, 242, 61, 255)
ORA = (255, 140, 26, 255)
GRN = (77, 255, 61, 255)
COL = {"#": W, "o": ORA, "r": RED, "y": YEL, "g": GRN, "k": K}

FRAME = [
    "  ############  ",
    " ############## ",
] + ["##............##"] * 12 + [
    " ############## ",
    "  ############  ",
]

# 10x10 glyphs for the type icons, drawn inside the frame at (3,3)
TYPES = {
    "lanciafiamme": [
        ".....o....",
        "....oo....",
        "....ooo...",
        "...oooo.o.",
        "...ooooooo",
        "..oooooooo",
        "..ooo.oooo",
        "..oo...ooo",
        "..oo...oo.",
        "...ooooo..",
    ],
    "mortaio": [
        "..####....",
        ".##..##...",
        "##....##..",
        "#......##.",
        "#.......#.",
        "#.......#.",
        "#.........",
        "#.......##",
        "#.......##",
        "..........",
    ],
    "kamikaze": [
        "........#.",
        ".......#.#",
        "........#.",
        ".......#..",
        "..####.#..",
        ".######...",
        "########..",
        "########..",
        ".######...",
        "..####....",
    ],
    "cane": [
        "..........",
        ".##.......",
        ".###......",
        ".#####....",
        "##########",
        "###.######",
        "#######...",
        "####......",
        "####......",
        "####......",
    ],
    "capo": [
        "..........",
        "#...#....#",
        "##..##..##",
        "##.###.###",
        "##########",
        "##########",
        "##########",
        ".########.",
        "..........",
        "..........",
    ],
    "moto": [
        "..........",
        "..........",
        "......###.",
        ".....##...",
        ".######...",
        "..##.##...",
        ".###..###.",
        "#..#.#..#.",
        "#..#.#..#.",
        ".##...##..",
    ],
    "buggy": [
        "..........",
        "...#####..",
        "...#...#..",
        "..#.....#.",
        ".#########",
        "##########",
        ".##....##.",
        "#..#..#..#",
        "#..#..#..#",
        ".##....##.",
    ],
    "tecnica": [
        "........#.",
        ".......#..",
        ".###..##..",
        ".#.#.##...",
        "##########",
        "##########",
        "##########",
        ".##....##.",
        "#..#..#..#",
        ".##....##.",
    ],
    "camion_corazzato": [
        "..........",
        ".#######..",
        ".#.#.#.##.",
        ".#######.#",
        "##########",
        "##########",
        "##########",
        ".##.##.##.",
        "#..#..#..#",
        ".##.##.##.",
    ],
    "carro_rottami": [
        "..........",
        "...####...",
        "..#.####..",
        "..######.#",
        "...####.#.",
        ".#########",
        "##########",
        "#.#.#.#.##",
        ".########.",
        "..........",
    ],
    "semovente": [
        ".........#",
        "........#.",
        ".......#..",
        "......#...",
        "...###....",
        ".#########",
        "##########",
        "#.#.#.#.##",
        ".########.",
        "..........",
    ],
    "carro_capo": [
        "..#.#.#...",
        "..#####...",
        "..#####...",
        ".#######..",
        ".#########",
        "##########",
        "##########",
        "#.#.#.#.##",
        ".########.",
        "..........",
    ],
    "jeep": [
        "..........",
        "...#......",
        "...#......",
        "...#......",
        "#########.",
        "##########",
        "##########",
        ".##....##.",
        "#..#..#..#",
        ".##....##.",
    ],
    "camion": [
        "..........",
        "...######.",
        "..########",
        "##########",
        "##########",
        "##########",
        "##########",
        ".##...##.#",
        "#..#.#..#.",
        ".##...##..",
    ],
    "semicingolato": [
        "..........",
        "..........",
        "..#......#",
        "..########",
        "##########",
        "##########",
        "##########",
        ".##.######",
        "#..##.#.#.",
        ".##.######",
    ],
    "guaritrice": [
        ".......###",
        ".....#####",
        "....######",
        "...###.###",
        "..###.####",
        "..##.#####",
        ".##.#####.",
        ".#.####...",
        "#.##......",
        "#.........",
    ],
    "mercante": [
        "..######..",
        ".########.",
        "####..####",
        "###....###",
        "##......##",
        "##......##",
        "###....###",
        "####..####",
        ".########.",
        "..######..",
    ],
    "lettore": [
        "..........",
        "..........",
        "#........#",
        "###....###",
        "#.###.##.#",
        "###.###.##",
        "#.###.##.#",
        "####.#.###",
        "....##....",
        "..........",
    ],
}


def type_icon(glyph):
    im = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    for y, row in enumerate(FRAME):
        for x, c in enumerate(row):
            if c == "#":
                im.putpixel((x, y), W)
            elif c == ".":
                im.putpixel((x, y), K)
    for y, row in enumerate(glyph):
        for x, c in enumerate(row[:10]):
            if c in COL:
                im.putpixel((3 + x, 3 + y), COL[c])
    return im


def outlined(mask, colour, holes=()):
    """mask: set of (x,y) glyph pixels; holes: pixels drawn black inside the glyph."""
    im = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    for (x, y) in mask:
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            p = (x + dx, y + dy)
            if 0 <= p[0] < 16 and 0 <= p[1] < 16 and p not in mask:
                im.putpixel(p, K)
    for p in mask:
        im.putpixel(p, colour)
    for p in holes:
        im.putpixel(p, K)
    return im


def grid_mask(rows, ox=0, oy=0, ch="#"):
    return {(ox + x, oy + y) for y, r in enumerate(rows) for x, c in enumerate(r) if c == ch}


def alert():
    rows = ["##"] * 9 + ["", ""] + ["##", "##"]
    return outlined(grid_mask(rows, 7, 1), RED)


def investigate(colour):
    rows = [
        "..######..",
        ".########.",
        "##......##",
        "........##",
        ".......##.",
        ".....###..",
        "....##....",
        "....##....",
        "..........",
        "....##....",
        "....##....",
    ]
    return outlined(grid_mask(rows, 3, 2), colour)


def fist_down():
    rows = [
        "....####....",
        "....####....",
        "....####....",
        "...######...",
        ".##########.",
        "############",
        "############",
        "############",
        "############",
        "############",
        ".##########.",
        "..########..",
    ]
    mask = grid_mask(rows, 2, 1)
    holes = {(x, y) for x in (5, 8, 11) for y in (9, 10, 11)}  # the fingers' gaps, knuckles at the bottom
    holes |= {(4, 6), (5, 6), (6, 6)}  # the thumb's line across the front
    return outlined(mask, RED, holes & mask)


def retreat():
    rows = [
        "....#.........",
        "...##.........",
        "..###.........",
        ".#############",
        "##############",
        ".#############",
        "..###.........",
        "...##.........",
        "....#.........",
    ]
    return outlined(grid_mask(rows, 1, 3), W)


def radio(frame):
    cx, cy = 8.0, 13.0
    mask = {(7, 12), (8, 12), (7, 13), (8, 13)}
    for r in (3.5, 6.5, 9.5)[:frame]:
        for y in range(16):
            for x in range(16):
                dx, dy = x + 0.5 - cx, y + 0.5 - cy
                d = math.hypot(dx, dy)
                ang = math.degrees(math.atan2(-dy, dx))
                if abs(d - r) < 0.55 and 45 <= ang <= 135:
                    mask.add((x, y))
    return outlined(mask, YEL)


def eye(frame):
    hw, hh = 6.5, [0.6, 2.1, 2.9, 3.7, 4.6][frame]
    cx, cy = 8.0, 8.0
    mask, holes = set(), set()
    for y in range(16):
        for x in range(16):
            px, py = x + 0.5 - cx, y + 0.5 - cy
            if frame == 0:
                if abs(py) < 0.6 and abs(px) < hw:
                    mask.add((x, y))
                continue
            v = (px / hw) ** 2 + (py / hh) ** 2
            if v <= 1.0:
                mask.add((x, y))
                inner = (px / (hw - 1.3)) ** 2 + (py / max(hh - 1.2, 0.3)) ** 2
                if inner <= 1.0:
                    holes.add((x, y))
    if frame >= 2:
        r = min(hh - 0.6, 2.6)
        iris = {(x, y) for y in range(16) for x in range(16) if math.hypot(x + 0.5 - cx, y + 0.5 - cy) <= r}
        holes -= iris
        pupil = {(x, y) for y in range(16) for x in range(16) if math.hypot(x + 0.5 - cx, y + 0.5 - cy) <= max(r - 1.6, 0.8)}
        holes |= pupil
    return outlined(mask, W, holes)


def flag():
    pole = {(3, y) for y in range(1, 15)} | {(4, y) for y in range(1, 15)}
    cloth = grid_mask([
        "#########.",
        "##########",
        "##########",
        "#########.",
        "########..",
        "#########.",
    ], 5, 2)
    return outlined(pole | cloth, W)


def cross():
    rows = ["...###...", "...###...", "...###...", "#########", "#########", "#########", "...###...", "...###...", "...###..."]
    return outlined(grid_mask(rows, 3, 3), GRN)


icons = [(k, type_icon(g)) for k, g in TYPES.items()]
icons += [("allerta", alert()), ("indaga", investigate(YEL)), ("indaga_cerca", investigate(RED)),
          ("inchiodato", fist_down()), ("ritirata", retreat())]
icons += [(f"radio_{i}", radio(i)) for i in range(4)]
icons += [(f"occhio_{i}", eye(i)) for i in range(5)]
icons += [("resa", flag()), ("in_cura", cross())]

for name, im in icons:
    im.save(f"{OUT}/{name}.png")

# the preview: each icon at 8x over the game's grey, with its name, 6 a row
S, PAD, COLS = 8, 18, 6
cell_w, cell_h = 16 * S + PAD, 16 * S + PAD + 22
nrows = (len(icons) + COLS - 1) // COLS
sheet = Image.new("RGBA", (COLS * cell_w + PAD, nrows * cell_h + PAD), (92, 88, 80, 255))
d = ImageDraw.Draw(sheet)
try:
    font = ImageFont.truetype("arial.ttf", 16)
except OSError:
    font = ImageFont.load_default()
for i, (name, im) in enumerate(icons):
    x = PAD + (i % COLS) * cell_w
    y = PAD + (i // COLS) * cell_h
    sheet.alpha_composite(im.resize((16 * S, 16 * S), Image.NEAREST), (x, y))
    d.text((x, y + 16 * S + 3), name, fill=(255, 255, 255, 255), font=font)
sheet.save(f"{OUT}/griglia-icone-16.png")
print(len(icons), "icone")
