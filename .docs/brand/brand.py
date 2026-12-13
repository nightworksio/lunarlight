"""Draws Lunarlight's and Moth's artwork from the pixel grids below.

    python3 -I .docs/brand/brand.py

Every image here is written by this script, beside itself: the two cards,
each as a PNG for a link's preview and as an SVG for a README, the two marks
and the headings' glyph in its dark and light colours. A card is drawn in
whole pixels and its SVG is the same pixels as rectangles: each row is cut
into runs of one colour, and a run is grown down over every row below it that
has the same run, so the SVG stays sharp at any width and is a few kilobytes.

The colours are lunarlight.build's night set. Lunarlight's mark is a crescent
moon whose dark side is a frame of tiles, one of them lit: the components, and
the one a project takes. Moth's is a luna moth, the moth named for the moon,
in a pale green the night set holds, its eyespots in the lit tile's gold; on
its card it flies to that tile. It needs Pillow.
"""

from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent

COLOURS = {
    "N": "#070a19",  # the night sky, a card's ground
    "R": "#0c112b",  # raised: a card's border
    "F": "#3a3e63",  # the frame of the moon's dark side
    "H": "#ebe6d2",  # bone: the lit moon, a moth's body
    "S": "#d6cfb6",  # the seams of the lit side
    "O": "#ffc94a",  # the lit tile, the moth's eyespots
    "o": "#d9c07a",  # the moth's path to the light
    "T": "#fff1b8",  # a card's title
    "B": "#b9c6ff",  # a card's line under it
    "I": "#c9cce0",  # ink, in the swatches
    "L": "#9be0b0",  # the luna moth's forewings
    "l": "#68a080",  # its hindwings
    "d": "#425c54",  # the ends of its tails
    "M": "#8c92b4",  # its antennae and the edge of its wings
}

# The heading glyph on a light page: the same moon in the moonlit set's ink.
LIGHT = {"H": "#262b4d", "S": "#4d5378", "F": "#9aa0c0", "O": "#c98a1d"}


def crescent(r, cell, lit=(-1, 0), terminator=None):
    """The moon: a disc of radius `r` cut into tiles `cell` cells wide, lit on
    its right and, on its dark side, only its frame and the tile `lit`."""
    terminator = r * 0.42 if terminator is None else terminator
    size, c = 2 * r + 3, r + 1

    def disc(i, j, radius):
        return i * i + j * j <= radius * radius + radius * 0.8

    rows = []
    for y in range(size):
        row = ""
        for x in range(size):
            i, j = x - c, y - c
            seam = i % cell == 0 or j % cell == 0
            if not disc(i, j, r):
                row += "."
            elif (i + terminator) ** 2 + j * j > (r - 0.5) ** 2:
                row += "S" if seam else "H"
            elif (i // cell, j // cell) == lit and not seam and disc(i, j, r - 1):
                row += "O"
            elif seam or not disc(i, j, r - 1):
                row += "F"
            else:
                row += "."
        rows.append(row)
    return rows


MOTH = [
    "............M.....M............",
    ".............M...M.............",
    "..............MHM..............",
    "..MMMM........HHH........MMMM..",
    ".MLLLLLMM.....HHH.....MMLLLLLM.",
    "MLLLLLLLLLM...HHH...MLLLLLLLLLM",
    "MLLLLLLLLLLL..HHH..LLLLLLLLLLLM",
    ".LLLLLSOSLLLLLHHHLLLLLSOSLLLLL.",
    ".LLLLLOFOLLLLLHHHLLLLLOFOLLLLL.",
    "..LLLLSOSLLLLLHHHLLLLLSOSLLLL..",
    "...LLLLLLLLLLLHHHLLLLLLLLLLL...",
    ".....llllllllLHHHLllllllll.....",
    "......lllllllLHHHLlllllll......",
    ".......lllOlllLHLlllOlll.......",
    "........lllllll.lllllll........",
    ".........lllll...lllll.........",
    "..........llll...llll..........",
    "...........lll...lll...........",
    "...........ll.....ll...........",
    "..........ll.......ll..........",
    "..........l.........l..........",
    ".........dl.........ld.........",
    ".........d...........d.........",
]

MOTH_SMALL = [
    ".......M...M.......",
    "........MHM........",
    ".MMM.....H.....MMM.",
    "MLLLLM...H...MLLLLM",
    "LLLLLLL..H..LLLLLLL",
    "LLLOLLLLLHLLLLLOLLL",
    ".LLLLLLLLHLLLLLLLL.",
    "...llllllHllllll...",
    "....lllll.lllll....",
    ".....llll.llll.....",
    "......ll...ll......",
    "......l.....l......",
    ".....l.......l.....",
    "....d.........d....",
]

# The cards' letters: fifteen rows, a capital's eleven from the top, a small
# letter's eight from the fourth, a tail's three below. Strokes are two wide.
FONT = {
    " ": ["...."] * 15,
    ".": [".."] * 9 + ["##"] * 2 + [".."] * 4,
    "A": ["..####", "..####", "##..##", "##..##", "##..##", "######", "######", "##..##", "##..##", "##..##", "##..##"],
    "L": ["##...."] * 9 + ["######"] * 2,
    "M": ["##....##", "###..###", "########", "########", "##.##.##", "##.##.##"] + ["##....##"] * 5,
    "N": ["##...##", "##...##", "###..##", "###..##", "####.##", "#######", "##.####", "##..###", "##..###", "##...##", "##...##"],
    "W": ["##....##"] * 5 + ["##.##.##"] * 2 + ["########"] * 2 + ["###..###", "##....##"],
    "a": ["......"] * 3 + ["..####"] * 2 + ["##..##"] * 4 + ["..####"] * 2,
    "c": ["....."] * 3 + ["..###"] * 2 + ["##..."] * 4 + ["..###"] * 2,
    "e": ["......"] * 3 + ["######"] * 2 + ["##..##"] + ["######"] * 2 + ["##...."] + ["######"] * 2,
    "f": ["..###", "..###", "##...", "#####", "#####"] + ["##..."] * 6,
    "g": ["......"] * 3 + ["..####"] * 2 + ["##..##"] * 4 + ["..####"] * 2 + ["....##", "#####.", "#####."],
    "h": ["##...."] * 3 + ["######"] * 2 + ["##..##"] * 6,
    "i": ["##", "##", ".."] + ["##"] * 8,
    "j": ["..##", "..##", "...."] + ["..##"] * 9 + ["####"] * 2,
    "k": ["##...."] * 3 + ["##..##"] * 2 + ["####.."] * 3 + ["##..##"] * 3,
    "l": ["##.."] * 9 + ["####"] * 2,
    "m": ["........"] * 3 + ["#######.", "########"] + ["##.##.##"] * 6,
    "n": ["......"] * 3 + ["######"] * 2 + ["##..##"] * 6,
    "o": ["......"] * 3 + [".####.", "######"] + ["##..##"] * 4 + ["######", ".####."],
    "p": ["......"] * 3 + ["####.."] * 2 + ["##..##"] * 4 + ["####.."] * 2 + ["##...."] * 3,
    "r": ["....."] * 3 + ["#####"] * 2 + ["##..."] * 6,
    "s": ["......"] * 3 + ["######"] * 2 + ["##...."] + ["######"] * 2 + ["....##"] + ["######"] * 2,
    "t": [".....", "##...", "##...", "#####", "#####"] + ["##..."] * 4 + ["..###"] * 2,
    "u": ["......"] * 3 + ["##..##"] * 6 + ["######"] * 2,
    "w": ["........"] * 3 + ["##....##"] * 4 + ["##.##.##"] * 2 + ["########"] * 2,
}


def lettered(text):
    """The rows of `text` in the cards' letters, one column between letters."""
    glyphs = [FONT[ch] for ch in text]
    rows = []
    for y in range(15):
        rows.append(".".join(g[y] if y < len(g) else "." * len(g[0]) for g in glyphs))
    return [row.replace("#", "%") for row in rows]


class Canvas:
    """A card, in whole pixels."""

    def __init__(self, width, height):
        self.image = Image.new("RGB", (width, height), COLOURS["N"])

    def box(self, x, y, w, h, key):
        self.image.paste(COLOURS[key], (x, y, x + w, y + h))

    def stamp(self, rows, x, y, unit, colour=None):
        for j, row in enumerate(rows):
            for i, key in enumerate(row):
                if key != ".":
                    self.box(x + i * unit, y + j * unit, unit, unit, colour if key == "%" else key)


def card(art, art_unit, art_at, title, line):
    """A card of 1200 by 630: the art on the left, the title and its line beside it."""
    c = Canvas(1200, 630)
    c.box(32, 24, 1136, 8, "R")
    c.box(24, 32, 8, 566, "R")
    c.box(1168, 32, 8, 566, "R")
    c.box(32, 598, 1136, 8, "R")
    for n, key in enumerate("RIBT"):
        c.box(136 + 40 * n, 534, 40, 40, key)
    c.stamp(art, art_at[0], art_at[1], art_unit)
    c.stamp(lettered(title), 528, 172, 9, "T")
    c.stamp(lettered(line), 528, 338, 4, "B")
    return c.image


def runs(row):
    found, x = [], 0
    while x < len(row):
        start = x
        while x < len(row) and row[x] == row[start]:
            x += 1
        found.append((start, x, row[start]))
    return found


def svg(grid, alt, size=None, ground=True):
    """The grid (rows of colours) as rectangles, grown down over identical runs."""
    height, width = len(grid), len(grid[0])
    rows = [set(runs(row)) for row in grid]
    paths = {}
    for y, row in enumerate(rows):
        for start, end, colour in sorted(row):
            if colour is None or (y > 0 and (start, end, colour) in rows[y - 1]):
                continue
            bottom = y + 1
            while bottom < height and (start, end, colour) in rows[bottom]:
                bottom += 1
            paths.setdefault(colour, []).append(f"M{start} {y}h{end - start}v{bottom - y}h{start - end}z")
    background = COLOURS["N"] if ground else None
    body = "".join(f'<path fill="{colour}" d="{"".join(d)}"/>' for colour, d in sorted(paths.items()) if colour != background)
    shown = f' width="{size[0]}" height="{size[1]}"' if size else ""
    label = f' role="img" aria-label="{alt}"><title>{alt}</title>' if alt else ' aria-hidden="true">'
    ground_rect = f'<rect width="{width}" height="{height}" fill="{background}"/>' if ground else ""
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}"{shown} '
            f'shape-rendering="crispEdges"{label}{ground_rect}{body}</svg>\n')


def colours_of(rows, palette):
    return [[palette.get(k) if k != "." else None for k in row] for row in rows]


def pixels(image):
    hexes = {}
    width, height = image.size
    data = image.load()
    out = []
    for y in range(height):
        row = []
        for x in range(width):
            rgb = data[x, y]
            row.append(hexes.setdefault(rgb, "#{:02x}{:02x}{:02x}".format(*rgb)))
        out.append(row)
    return out


def scene():
    """Moth flying to the lit tile: the moth on the dark side, its path, the moon."""
    moon = crescent(13, 6)
    rows = [["."] * 62 for _ in range(34)]
    for j, row in enumerate(moon):
        for i, k in enumerate(row):
            if k != ".":
                rows[j + 2][i + 29] = k
    for j, row in enumerate(MOTH_SMALL):
        for i, k in enumerate(row):
            if k != ".":
                rows[j + 3][i + 2] = k
    for x, y in ((22, 12), (25, 14), (28, 16)):
        rows[y][x] = "o"
    return ["".join(r) for r in rows]


def write():
    palette = dict(COLOURS)
    light = {**COLOURS, **LIGHT}
    moon = crescent(13, 6)

    lunarlight_alt = "Lunarlight: a pixel-art crescent moon whose dark side is a frame of tiles, one of them lit, beside the word Lunarlight"
    image = card(moon, 11, (118, 133), "Lunarlight", "A NightWorks.io project")
    image.save(HERE / "lunarlight-social.png", optimize=True)
    (HERE / "lunarlight.svg").write_text(svg(pixels(image), lunarlight_alt))
    (HERE / "lunarlight-mark.svg").write_text(
        svg(colours_of(moon, palette), "Lunarlight's mark, a crescent moon whose dark side is a frame of tiles, one of them lit", ground=False))

    moth_alt = "Moth: a pixel-art luna moth flying to the lit tile of Lunarlight's moon, beside the word Moth and the line A Lunarlight framework"
    image = card(scene(), 7, (62, 196), "Moth", "A Lunarlight framework")
    image.save(HERE / "moth-social.png", optimize=True)
    (HERE / "moth.svg").write_text(svg(pixels(image), moth_alt))
    (HERE / "moth-mark.svg").write_text(
        svg(colours_of(MOTH, palette), "Moth's mark, a luna moth with eyespots of Lunarlight's lit gold", ground=False))

    glyph = crescent(5, 3, lit=(-1, 0))
    (HERE / "heading-dark.svg").write_text(svg(colours_of(glyph, palette), None, (18, 18), ground=False))
    (HERE / "heading-light.svg").write_text(svg(colours_of(glyph, light), None, (18, 18), ground=False))


if __name__ == "__main__":
    write()
