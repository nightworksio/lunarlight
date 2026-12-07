"""Writes lunarlight.svg, the README's artwork, from lunarlight-social.png.

The social card is pixel art in seven flat colours, drawn for
lunarlight.build. Its SVG twin is the same pixels as rectangles: each row is
cut into runs of one colour, and a run is grown down over every row below it
that has the same run, so a block of art is one rectangle. The SVG stays
sharp at any width and is a few kilobytes.

    python3 -I .docs/brand/vectorise.py

It needs Pillow, and writes beside itself.
"""

from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent


def runs(pixels, width, y):
    """The runs of one colour in row `y`, as (start, end, colour)."""
    found, x = [], 0
    while x < width:
        colour, start = pixels[x, y], x
        while x < width and pixels[x, y] == colour:
            x += 1
        found.append((start, x, colour))
    return found


def rectangles(image):
    """Every run, grown down over the identical runs below it."""
    width, height = image.size
    pixels = image.load()
    rows = [set(runs(pixels, width, y)) for y in range(height)]
    found = []
    for y, row in enumerate(rows):
        for run in sorted(row):
            if y > 0 and run in rows[y - 1]:
                continue
            bottom = y + 1
            while bottom < height and run in rows[bottom]:
                bottom += 1
            found.append((run, y, bottom))
    return found


def svg(image, alt):
    width, height = image.size
    found = rectangles(image)
    background = max(
        {colour for (_, _, colour), _, _ in found},
        key=lambda colour: sum(
            (end - start) * (bottom - top)
            for (start, end, c), top, bottom in found
            if c == colour
        ),
    )
    paths = {}
    for (start, end, colour), top, bottom in found:
        if colour == background:
            continue
        paths.setdefault(colour, []).append(
            f"M{start} {top}h{end - start}v{bottom - top}h{start - end}z"
        )
    hex_of = lambda c: "#{:02x}{:02x}{:02x}".format(*c)
    body = "".join(
        f'<path fill="{hex_of(colour)}" d="{"".join(d)}"/>'
        for colour, d in sorted(paths.items())
    )
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" '
        f'shape-rendering="crispEdges" role="img" aria-label="{alt}">'
        f"<title>{alt}</title>"
        f'<rect width="{width}" height="{height}" fill="{hex_of(background)}"/>'
        f"{body}</svg>\n"
    )


def main():
    image = Image.open(HERE / "lunarlight-social.png").convert("RGB")
    alt = "Lunarlight: a pixel-art moon divided into blocks, beside the word Lunarlight"
    (HERE / "lunarlight.svg").write_text(svg(image, alt), encoding="utf-8")


if __name__ == "__main__":
    main()
