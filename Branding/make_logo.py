#!/usr/bin/env python3
# Copyright (C) 2026 the In Lines project. All rights reserved.
# SPDX-License-Identifier: LicenseRef-InLines-Logo
# The In Lines logo, its lettering and this script that draws them are NOT covered by the GNU GPL.
# See Branding/README.md for what you may do with them.
"""Draws the In Lines logo: the word LINES in IBM Plex Sans Bold on slate (#283438), with L, E and S in
ivory (#fffff0) and I and N in orange (#f15a30), and two orange lines, one above and one below "IN",
so that the word reads "IN LINES".

The letters are written as outlines, not as text, so the files look the same everywhere without the
font (GitHub shows SVG files as images, and an image cannot load a font).

Writes, in Branding/:
  inlines-wordmark.svg                 the logo alone, transparent background, cropped to the logo
  inlines-logo.svg                     the logo on a rounded slate card (README, documents)
  inlines-icon.svg / inlines-icon.png  the 1024 x 1024 app icon (full-bleed slate; the platforms
                                       round the corners themselves)
  inlines-icon-foreground.svg          Android adaptive icon foreground (transparent)
  inlines-social-preview.svg / .png    GitHub's social preview, 1280 x 640
Then run scripts/make-icons.sh to write every platform's icon files from inlines-icon.svg.

Needs: pip install fonttools uharfbuzz; the font IBM Plex Sans (SIL Open Font License,
https://github.com/IBM/plex; Debian/Ubuntu: sudo apt install fonts-ibm-plex; macOS: Font Book);
rsvg-convert for the PNG files (sudo apt install librsvg2-bin, or brew install librsvg).
Run:   python3 Branding/make_logo.py [--font PATH]
"""
import argparse
import os
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True

try:
    import uharfbuzz as hb
    from fontTools.pens.boundsPen import BoundsPen
    from fontTools.pens.svgPathPen import SVGPathPen
    from fontTools.pens.transformPen import TransformPen
    from fontTools.ttLib import TTFont
except ImportError:
    sys.exit("make_logo.py needs fonttools and uharfbuzz: pip install fonttools uharfbuzz")

SLATE, IVORY, ORANGE = "#283438", "#fffff0", "#f15a30"
WORD = [("L", IVORY), ("IN", ORANGE), ("ES", IVORY)]
FONT_NAME = "IBMPlexSans-Bold"
FONT_FOLDERS = ["/usr/share/fonts/truetype/ibm-plex", "/usr/share/fonts/opentype/ibm-plex",
                os.path.expanduser("~/Library/Fonts"), "/Library/Fonts",
                os.path.expanduser("~/.local/share/fonts"), "/usr/share/fonts"]
BRANDING = os.path.dirname(os.path.abspath(__file__))

# Proportions, as shares of the height of the capital letters.
BAR_THICKNESS = 0.11   # thickness of the two orange lines
BAR_GAP = 0.17         # space between a line and the letters
BAR_OVERHANG = 0.0     # how far the lines reach past the sides of "IN"
ICON_WORD_WIDTH = 0.74 # the word's width on the app icon, as a share of the icon
ADAPTIVE_WORD_WIDTH = 0.54  # the same on Android's adaptive icon layer (must stay in the safe circle)
CARD_MARGIN = 0.55     # the card's margin around the logo (shares of cap height)

RIGHTS = ("In Lines logo. Copyright (C) 2026 the In Lines project. All rights reserved. Not covered by "
          "the GNU GPL; see Branding/README.md at https://github.com/Solo-in-Code/InLines")
NOTICE = f"<!-- {RIGHTS}\n     SPDX-License-Identifier: LicenseRef-InLines-Logo -->"


def num(x, places=2):
    return f"{x:.{places}f}".rstrip("0").rstrip(".")


def find_font(explicit):
    if explicit:
        return explicit
    for folder in FONT_FOLDERS:
        for root, _, files in os.walk(folder):
            for ext in (".otf", ".ttf"):
                if FONT_NAME + ext in files:
                    return os.path.join(root, FONT_NAME + ext)
    sys.exit(f"{FONT_NAME} not found: install IBM Plex Sans or pass --font PATH")


class Lettering:
    """Writes text as outlines with the font's own spacing (kerning included)."""

    def __init__(self, path):
        tt = TTFont(path)
        self.glyphs, self.order, self.upem = tt.getGlyphSet(), tt.getGlyphOrder(), tt["head"].unitsPerEm
        self.cap_height = tt["OS/2"].sCapHeight / self.upem
        self.font = hb.Font(hb.Face(hb.Blob.from_file_path(path)))

    def write(self, parts, size):
        """Writes `parts` [(text, colour)] at `size` px from x = 0 on the baseline (y = 0, y down).
        Returns (paths by colour, box of all letters, box of each part)."""
        text = "".join(t for t, _ in parts)
        part_of = [i for i, (t, _) in enumerate(parts) for _ in t]
        buf = hb.Buffer()
        buf.add_str(text)
        buf.guess_segment_properties()
        hb.shape(self.font, buf, {"kern": True, "liga": False})
        scale = size / self.upem
        paths, pen_x, boxes = {}, 0, [None] * len(parts)
        for info, pos in zip(buf.glyph_infos, buf.glyph_positions):
            name = self.order[info.codepoint]
            dx, dy = (pen_x + pos.x_offset) * scale, -pos.y_offset * scale
            pen = SVGPathPen(self.glyphs, ntos=num)
            self.glyphs[name].draw(TransformPen(pen, (scale, 0, 0, -scale, dx, dy)))
            part = part_of[info.cluster]
            paths.setdefault(parts[part][1], []).append(pen.getCommands())
            bounds = BoundsPen(self.glyphs)
            self.glyphs[name].draw(bounds)
            if bounds.bounds:
                x0, y0, x1, y1 = bounds.bounds
                e = (dx + x0 * scale, dy - y1 * scale, dx + x1 * scale, dy - y0 * scale)
                b = boxes[part]
                boxes[part] = e if b is None else (min(b[0], e[0]), min(b[1], e[1]), max(b[2], e[2]), max(b[3], e[3]))
            pen_x += pos.x_advance
        allbox = (min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes))
        return paths, allbox, boxes


def wordmark(font, cap):
    """The logo with capitals `cap` px tall, origin at its top left: (svg, width, height)."""
    size = cap / font.cap_height
    paths, box, boxes = font.write(WORD, size)
    in_box = boxes[1]
    t, g, o = cap * BAR_THICKNESS, cap * BAR_GAP, cap * BAR_OVERHANG
    top = box[1] - g - t            # top of the upper line (y, baseline at 0)
    bottom = box[3] + g + t         # bottom of the lower line
    left, right = min(box[0], in_box[0] - o), max(box[2], in_box[2] + o)
    dx, dy = -left, -top
    letters = "\n".join(f'<path d="{"".join(d)}" fill="{c}"/>' for c, d in paths.items())
    bars = "\n".join(
        f'<rect x="{num(in_box[0] - o)}" y="{num(y)}" width="{num(in_box[2] - in_box[0] + 2 * o)}" '
        f'height="{num(t)}" fill="{ORANGE}"/>'
        for y in (box[1] - g - t, box[3] + g))
    svg = f'<g transform="translate({num(dx)} {num(dy)})">\n{letters}\n{bars}\n</g>'
    return svg, right - left, bottom - top


def document(width, height, body, label="In Lines"):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{num(width)}" height="{num(height)}" '
            f'viewBox="0 0 {num(width)} {num(height)}" role="img" aria-label="{label}">\n'
            f'{NOTICE}\n<title>{label}</title>\n{body}\n</svg>\n')


def centred(font, width, height, word_width, background, radius=0):
    cap = 100.0
    _, w, _ = wordmark(font, cap)
    cap *= word_width / w
    art, w, h = wordmark(font, cap)
    bg = f'<rect width="{num(width)}" height="{num(height)}" rx="{num(radius)}" fill="{background}"/>\n' if background else ""
    return document(width, height, f'{bg}<g transform="translate({num((width - w) / 2)} {num((height - h) / 2)})">\n{art}\n</g>')


def png(svg_path, png_path, width, height):
    tool = shutil.which("rsvg-convert")
    if not tool:
        print(f"rsvg-convert not found: {png_path} not written")
        return
    subprocess.run([tool, "-w", str(width), "-h", str(height), "-o", png_path, svg_path], check=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--font", help="path to IBMPlexSans-Bold.ttf/.otf")
    font = Lettering(find_font(ap.parse_args().font))

    def out(name, text):
        with open(os.path.join(BRANDING, name), "w") as f:
            f.write(text)
        return os.path.join(BRANDING, name)

    art, w, h = wordmark(font, 200)
    out("inlines-wordmark.svg", document(w, h, art))

    cap = 200
    art, w, h = wordmark(font, cap)
    m = cap * CARD_MARGIN
    out("inlines-logo.svg", document(w + 2 * m, h + 2 * m,
        f'<rect width="{num(w + 2 * m)}" height="{num(h + 2 * m)}" rx="{num(cap * 0.3)}" fill="{SLATE}"/>\n'
        f'<g transform="translate({num(m)} {num(m)})">\n{art}\n</g>'))

    icon = out("inlines-icon.svg", centred(font, 1024, 1024, 1024 * ICON_WORD_WIDTH, SLATE))
    png(icon, os.path.join(BRANDING, "inlines-icon.png"), 1024, 1024)

    # Android adaptive icon foreground: transparent, the word inside the 66/108 safe circle.
    out("inlines-icon-foreground.svg", centred(font, 1024, 1024, 1024 * ADAPTIVE_WORD_WIDTH, None))

    social = out("inlines-social-preview.svg", centred(font, 1280, 640, 1280 * 0.5, SLATE))
    png(social, os.path.join(BRANDING, "inlines-social-preview.png"), 1280, 640)
    print("logo files written to", BRANDING)


if __name__ == "__main__":
    main()
