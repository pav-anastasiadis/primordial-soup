"""Draws the README images from recorded data. Needs Pillow.

    python pages/figures.py

images/crash.gif  seed 6 over time, from soup-crash/frames.json
images/birth.svg  the meeting that made seed 5's founder, from
                  analysis/founding.json (see analysis/founder.js)
"""

import json
from html import escape
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).parent.parent
IMAGES = ROOT / "images"
OPS = "<>{}-+.,[]"

BACK = (4, 38, 41)
PLAIN = (18, 86, 90)
CORAL = (255, 122, 102)
YELLOW = (255, 224, 122)
INK = (241, 251, 247)
DIM = (169, 207, 203)

# Animation
GRID = 64
CELL = 7
MAP = GRID * CELL
WIDTH = 900
PANEL = MAP + 32
FRAME_MS = 90
HOLD_MS = 3000
CHART = (PANEL + 40, 250, WIDTH - 20, MAP - 38)  # left, top, right, bottom
CHART_MAX = 80
STAGES = [
    (1900, "Noise. Almost nothing copies itself yet."),
    (1948, "Copiers spread, and leave zeros behind."),
    (1976, "The zeros stop their copy loops."),
    (2100, "They die out in the soup they poisoned."),
    (2562, "A new kind ignores zeros and takes over."),
]

# Birth diagram
LETTER = 13
MARGIN = 24
ROW = 20
TOPS = {"left": 52, "founder": 214, "right": 376}


def font(names, size):
    for name in names:
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            continue

    return ImageFont.load_default(size)


TITLE = font(["georgiab.ttf", "DejaVuSerif-Bold.ttf"], 40)
NUMBER = font(["georgiab.ttf", "DejaVuSerif-Bold.ttf"], 30)
TEXT = font(["seguisb.ttf", "DejaVuSans-Bold.ttf"], 18)
SMALL = font(["seguisb.ttf", "DejaVuSans-Bold.ttf"], 14)


def shade(code):
    """Colour of one program: its label, darker the more zeros it holds."""
    label, bucket = divmod(code, 8)
    fade = 1 - bucket * (0.055 if label else 0.125)
    return tuple(round(part * fade) for part in (PLAIN, CORAL, YELLOW)[label])


def chart_point(frames, frame, key):
    left, top, right, bottom = CHART
    first, last = frames[0]["e"], frames[-1]["e"]
    x = left + (frame["e"] - first) / (last - first) * (right - left)
    return x, bottom - frame[key] / CHART_MAX * (bottom - top)


def draw_chart(draw, frames, now):
    left, top, right, bottom = CHART

    for level in (0, 40, 80):
        y = bottom - level / CHART_MAX * (bottom - top)
        draw.line((left, y, right, y), fill=PLAIN)
        draw.text((left - 8, y), f"{level}%", font=SMALL, fill=DIM, anchor="rm")

    for key, colour in (("zero", INK), ("fragile", CORAL), ("immune", YELLOW)):
        line = [chart_point(frames, frame, key) for frame in frames[: now + 1]]
        if len(line) > 1:
            draw.line(line, fill=colour, width=3)

    draw.text((left, bottom + 12), "white: share of bytes that are 0", font=SMALL, fill=DIM)


def draw_frame(frames, now):
    frame = frames[now]
    image = Image.new("RGB", (WIDTH, MAP), BACK)

    soup = Image.new("RGB", (GRID, GRID))
    soup.putdata([shade(ord(code) - ord("A")) for code in frame["c"]])
    image.paste(soup.resize((MAP, MAP), Image.Resampling.NEAREST), (0, 0))

    draw = ImageDraw.Draw(image)
    stage = [text for start, text in STAGES if start <= frame["e"]][-1]
    draw.text((PANEL, 18), f"Epoch {frame['e']:,}", font=TITLE, fill=INK)
    draw.text((PANEL, 80), stage, font=TEXT, fill=INK)

    for x, key, colour, name in (
        (PANEL, "fragile", CORAL, "copiers stopped by zeros"),
        (PANEL + 200, "immune", YELLOW, "copiers not stopped"),
    ):
        draw.text((x, 132), f"{frame[key]:.0f}%", font=NUMBER, fill=colour)
        draw.text((x, 172), name, font=SMALL, fill=DIM)

    draw_chart(draw, frames, now)
    return image


def make_crash():
    path = ROOT / "pages" / "soup-crash" / "frames.json"
    frames = json.loads(path.read_text(encoding="utf-8"))
    images = [draw_frame(frames, now) for now in range(len(frames))]

    # One palette for all frames. The last frame has every colour in use.
    sample = Image.new("RGB", (WIDTH, 2 * MAP))
    sample.paste(images[len(images) // 5], (0, 0))
    sample.paste(images[-1], (0, MAP))
    palette = sample.quantize(64)
    images = [image.quantize(palette=palette, dither=Image.Dither.NONE) for image in images]

    durations = [FRAME_MS] * (len(images) - 1) + [HOLD_MS]
    images[0].save(
        IMAGES / "crash.gif",
        save_all=True,
        append_images=images[1:],
        duration=durations,
        loop=0,
    )


def css(colour):
    return "#%02x%02x%02x" % colour


def letter(byte):
    return chr(byte) if chr(byte) in OPS else "·"


def draw_row(program, top, colours):
    cells = []

    for cell, byte in enumerate(program):
        x = MARGIN + cell * LETTER
        cells.append(
            f'<rect x="{x}" y="{top}" width="{LETTER - 1}" height="{ROW}" rx="2" '
            f'fill="{css(colours[cell])}"/>'
            f'<text x="{x + LETTER / 2 - 0.5}" y="{top + 15}" class="c">{escape(letter(byte))}</text>'
        )

    return "".join(cells)


def make_birth():
    data = json.loads((ROOT / "analysis" / "founding.json").read_text(encoding="utf-8"))
    size = len(data["founder"])
    parents = [CORAL if origin < size else YELLOW for origin in data["origins"]]
    centre = lambda cell: MARGIN + cell * LETTER + (LETTER - 1) / 2

    threads = []
    for cell, origin in enumerate(data["origins"]):
        above = origin < size
        start = TOPS["left"] + ROW if above else TOPS["right"]
        end = TOPS["founder"] if above else TOPS["founder"] + ROW
        middle = (start + end) / 2
        x0, x1 = centre(origin % size), centre(cell)
        threads.append(
            f'<path d="M{x0} {start}C{x0} {middle} {x1} {middle} {x1} {end}" '
            f'stroke="{css(parents[cell])}"/>'
        )

    label = lambda y, text: f'<text x="{MARGIN}" y="{y}" class="t">{text}</text>'
    width = 2 * MARGIN + size * LETTER
    svg = (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} 440" role="img" '
        'aria-label="Bytes of two parent programs crossing over into a mirrored founder">'
        "<style>.c{font:700 11px Consolas,Menlo,monospace;text-anchor:middle;"
        f"fill:{css(BACK)}}}.t{{font:600 15px Segoe UI,Helvetica,Arial,sans-serif;fill:{css(INK)}}}"
        "path{fill:none;stroke-width:1.5;opacity:.75}</style>"
        f'<rect width="{width}" height="440" rx="10" fill="{css(BACK)}"/>'
        + "".join(threads)
        + draw_row(data["left"], TOPS["left"], [CORAL] * size)
        + draw_row(data["founder"], TOPS["founder"], parents)
        + draw_row(data["right"], TOPS["right"], [YELLOW] * size)
        + label(38, "Left parent: a copy loop with no closing bracket. Not a replicator.")
        + label(TOPS["right"] + 42, "Right parent: happens to start with ]. Not a replicator.")
        + "</svg>\n"
    )
    (IMAGES / "birth.svg").write_text(svg, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    IMAGES.mkdir(exist_ok=True)
    make_crash()
    make_birth()
