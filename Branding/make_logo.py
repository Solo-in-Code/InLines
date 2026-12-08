#!/usr/bin/env python3
# Copyright (C) 2026 the InLines project. All rights reserved.
# SPDX-License-Identifier: LicenseRef-InLines-Logo
# The InLines logo, its lettering and this script that draws them are NOT covered by the GNU GPL.
# See Branding/README.md for what you may do with them.
"""Draws the InLines logo, banners and brand kit.

The logo is the word LINES in IBM Plex Sans Bold on slate (#283438): L, E and S in ivory (#fffff0),
I and N in orange (#f15a30), with an orange line above and below "IN", so that it reads "IN LINES".
Banners add a line of text in IBM Plex Mono.

The letters are written as outlines, not as text, so the files look the same everywhere without the
fonts (GitHub shows SVG files as images, and an image cannot load a font). Every PNG carries the
rights notice in its "Copyright" text field; every SVG carries it as a comment.

Writes, in Branding/ (the masters used by the apps and the README):
  inlines-wordmark.svg                 the logo alone, transparent background
  inlines-logo.svg                     the logo on a rounded slate card
  inlines-banner.svg                   the README banner, 1154.78 x 408 (the size of SaveKey's)
  inlines-icon.svg / .png              the 1024 x 1024 app icon (full-bleed slate)
  inlines-icon-foreground.svg          Android adaptive icon foreground (transparent)
  inlines-social-preview.svg / .png    GitHub's social preview, 1280 x 640
and, in Branding/Kit/, the brand kit: every logo variant and banner as SVG and PNG in several sizes
(see Branding/Kit/README.md). Then run scripts/make-icons.sh for the platform icon files.

Needs: pip install fonttools uharfbuzz; the fonts IBM Plex Sans and IBM Plex Mono (SIL Open Font
License, https://github.com/IBM/plex; Debian/Ubuntu: sudo apt install fonts-ibm-plex; macOS: Font
Book); rsvg-convert for the PNG files (sudo apt install librsvg2-bin, or brew install librsvg).
Run:   python3 Branding/make_logo.py [--fonts FOLDER] [--brand FOLDER]
With --brand FOLDER it also writes the brand package (the "InLines Brand" zip, laid out like
SaveKey's): FOLDER/Logo, FOLDER/Banners, README.md and inlines.css. Add the IBM Plex Sans and IBM
Plex Mono font families, with their LICENSE.txt, as FOLDER/Fonts/IBM Plex Sans and IBM Plex Mono.
"""
import argparse
import os
import shutil
import subprocess
import sys
import zlib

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
BLACK, WHITE = "#000000", "#ffffff"
SANS, MONO = "IBMPlexSans-Bold", "IBMPlexMono-Regular"
FONT_FOLDERS = ["/usr/share/fonts/truetype/ibm-plex", "/usr/share/fonts/opentype/ibm-plex",
                os.path.expanduser("~/Library/Fonts"), "/Library/Fonts",
                os.path.expanduser("~/.local/share/fonts"), "/usr/share/fonts"]
BRANDING = os.path.dirname(os.path.abspath(__file__))
KIT = os.path.join(BRANDING, "Kit")
TAGLINE = "Post-quantum sync for KeePass databases"

# Proportions, as shares of the height of the capital letters ("cap").
BAR_THICKNESS = 0.11        # thickness of the two orange lines
BAR_GAP = 0.17              # space between a line and the letters
CARD_MARGIN = 0.55          # margin of the slate card around the logo
ICON_WORD_WIDTH = 0.74      # the word's width on the app icon, as a share of the icon
ADAPTIVE_WORD_WIDTH = 0.54  # the same on Android's adaptive icon layer (inside the safe circle)
CIRCLE_WORD_WIDTH = 0.62    # the same on the round icon
LINE_SIZE = 0.30            # font size of the tagline
LINE_GAP = 0.42             # from the lower orange line to the top of the tagline's capitals

# Colourways: (L E S, I N, the two lines)
COLOURWAYS = {
    "": (IVORY, ORANGE, ORANGE),         # standard, on slate or other dark backgrounds
    "-light": (SLATE, ORANGE, ORANGE),   # on white or other light backgrounds
    "-ivory": (IVORY, IVORY, IVORY),     # one colour, dark backgrounds
    "-slate": (SLATE, SLATE, SLATE),     # one colour, light backgrounds
    "-black": (BLACK, BLACK, BLACK),     # print, one colour
    "-white": (WHITE, WHITE, WHITE),     # print, reversed out of a dark colour
}

RIGHTS = ("InLines logo. Copyright (C) 2026 the InLines project. All rights reserved. Not covered by "
          "the GNU GPL; see Branding/README.md at https://github.com/Solo-in-Code/InLines")
NOTICE = f"<!-- {RIGHTS}\n     SPDX-License-Identifier: LicenseRef-InLines-Logo -->"


def num(x, places=2):
    return f"{x:.{places}f}".rstrip("0").rstrip(".")


def find_font(name, folders):
    for folder in folders:
        for root, _, files in os.walk(folder):
            for ext in (".otf", ".ttf"):
                if name + ext in files:
                    return os.path.join(root, name + ext)
    return None


class Lettering:
    """Writes text as outlines with the font's own spacing (kerning included)."""

    def __init__(self, path):
        tt = TTFont(path)
        self.glyphs, self.order, self.upem = tt.getGlyphSet(), tt.getGlyphOrder(), tt["head"].unitsPerEm
        self.cap_height = tt["OS/2"].sCapHeight / self.upem
        self.font = hb.Font(hb.Face(hb.Blob.from_file_path(path)))

    def write(self, parts, size):
        """Writes `parts` [(text, colour)] at `size` px from x = 0 on the baseline (y = 0, y down).
        Returns (svg, box of all letters, box of each part); boxes are (left, top, right, bottom)."""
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
        found = [b for b in boxes if b]
        allbox = (min(b[0] for b in found), min(b[1] for b in found),
                  max(b[2] for b in found), max(b[3] for b in found))
        svg = "\n".join(f'<path d="{"".join(d)}" fill="{c}"/>' for c, d in paths.items())
        return svg, allbox, boxes


def wordmark(sans, cap, colourway=""):
    """The logo with capitals `cap` px tall, origin at its top left: (svg, width, height)."""
    letters, accent, lines = COLOURWAYS[colourway]
    size = cap / sans.cap_height
    svg, box, boxes = sans.write([("L", letters), ("IN", accent), ("ES", letters)], size)
    in_box = boxes[1]
    t, g = cap * BAR_THICKNESS, cap * BAR_GAP
    top, bottom = box[1] - g - t, box[3] + g + t
    bars = "\n".join(
        f'<rect x="{num(in_box[0])}" y="{num(y)}" width="{num(in_box[2] - in_box[0])}" '
        f'height="{num(t)}" fill="{lines}"/>' for y in (box[1] - g - t, box[3] + g))
    return (f'<g transform="translate({num(-box[0])} {num(-top)})">\n{svg}\n{bars}\n</g>',
            box[2] - box[0], bottom - top)


def document(width, height, body, label="InLines"):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{num(width)}" height="{num(height)}" '
            f'viewBox="0 0 {num(width)} {num(height)}" role="img" aria-label="{label}">\n'
            f'{NOTICE}\n<title>{label}</title>\n{body}\n</svg>\n')


def cap_for_width(sans, width):
    _, w, _ = wordmark(sans, 100.0)
    return 100.0 * width / w


def square(sans, size, word_share, background, radius=0.0):
    """A square with the logo centred, `word_share` of its width wide."""
    art, w, h = wordmark(sans, cap_for_width(sans, size * word_share))
    bg = (f'<rect width="{size}" height="{size}" rx="{num(radius)}" fill="{background}"/>\n'
          if background else "")
    return document(size, size, f'{bg}<g transform="translate({num((size - w) / 2)} {num((size - h) / 2)})">\n'
                                f'{art}\n</g>')


def card(sans, cap=200):
    art, w, h = wordmark(sans, cap)
    m = cap * CARD_MARGIN
    return document(w + 2 * m, h + 2 * m,
                    f'<rect width="{num(w + 2 * m)}" height="{num(h + 2 * m)}" rx="{num(cap * 0.3)}" '
                    f'fill="{SLATE}"/>\n<g transform="translate({num(m)} {num(m)})">\n{art}\n</g>')


def banner(sans, mono, width, height, cap, line=TAGLINE, radius=0.0):
    """A slate banner: the logo centred with `cap` px capitals, `line` under it in IBM Plex Mono."""
    art, w, h = wordmark(sans, cap)
    size = cap * LINE_SIZE
    text, box, _ = mono.write([(line, IVORY)], size)
    line_cap = mono.cap_height * size
    gap = cap * LINE_GAP
    top = (height - (h + gap + line_cap)) / 2
    return document(width, height, "\n".join([
        f'<rect width="{num(width)}" height="{num(height)}" rx="{num(radius)}" fill="{SLATE}"/>',
        f'<g transform="translate({num((width - w) / 2)} {num(top)})">\n{art}\n</g>',
        f'<g transform="translate({num((width - (box[2] - box[0])) / 2 - box[0])} '
        f'{num(top + h + gap + line_cap)})">\n{text}\n</g>']))


def add_png_copyright(path):
    """Writes the rights notice into a PNG file as its standard "Copyright" text field."""
    with open(path, "rb") as f:
        data = f.read()
    assert data[:8] == b"\x89PNG\r\n\x1a\n" and data[12:16] == b"IHDR", "not a PNG file"
    ihdr_end = 8 + 12 + int.from_bytes(data[8:12], "big")
    text = b"Copyright\0" + RIGHTS.encode("latin-1")
    chunk = len(text).to_bytes(4, "big") + b"tEXt" + text + zlib.crc32(b"tEXt" + text).to_bytes(4, "big")
    with open(path, "wb") as f:
        f.write(data[:ihdr_end] + chunk + data[ihdr_end:])


class Writer:
    def __init__(self, rsvg):
        self.rsvg = rsvg

    def svg(self, path, text):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(text)
        return path

    def png(self, svg_path, png_path, width=None, height=None):
        args = [self.rsvg]
        if width:
            args += ["-w", str(width)]
        if height:
            args += ["-h", str(height)]
        subprocess.run(args + [svg_path, "-o", png_path], check=True)
        add_png_copyright(png_path)


# The README banner has the dimensions of SaveKey's: 1154.78 x 408, with the same corner radius.
README_BANNER = (1154.78, 408, 132, 44.1)  # width, height, cap height, corner radius
BANNERS = {  # name: (width, height, cap height) — the same sizes as SaveKey's banners
    "social-preview-1280x640": (1280, 640, 160),
    "header-1500x500": (1500, 500, 130),
    "linkedin-1584x396": (1584, 396, 100),
}


def write_masters(out, sans, mono):
    def b(name):
        return os.path.join(BRANDING, name)

    art, w, h = wordmark(sans, 200)
    out.svg(b("inlines-wordmark.svg"), document(w, h, art))
    out.svg(b("inlines-logo.svg"), card(sans))
    bw, bh, cap, radius = README_BANNER
    out.svg(b("inlines-banner.svg"), banner(sans, mono, bw, bh, cap, radius=radius))
    icon = out.svg(b("inlines-icon.svg"), square(sans, 1024, ICON_WORD_WIDTH, SLATE))
    out.png(icon, b("inlines-icon.png"), 1024, 1024)
    out.svg(b("inlines-icon-foreground.svg"), square(sans, 1024, ADAPTIVE_WORD_WIDTH, None))
    w, h, cap = BANNERS["social-preview-1280x640"]
    social = out.svg(b("inlines-social-preview.svg"), banner(sans, mono, w, h, cap))
    out.png(social, b("inlines-social-preview.png"))


def write_kit(out, sans, mono):
    logo_dir, icon_dir, banner_dir = (os.path.join(KIT, d) for d in ("Logo", "Icon", "Banners"))

    for suffix in COLOURWAYS:
        art, w, h = wordmark(sans, 200, suffix)
        path = out.svg(os.path.join(logo_dir, f"inlines-wordmark{suffix}.svg"), document(w, h, art))
        for width in (2048, 1024, 512, 256):
            out.png(path, os.path.join(logo_dir, f"inlines-wordmark{suffix}-{width}.png"), width=width)

    path = out.svg(os.path.join(logo_dir, "inlines-logo-card.svg"), card(sans))
    for width in (2048, 1024, 512):
        out.png(path, os.path.join(logo_dir, f"inlines-logo-card-{width}.png"), width=width)

    icons = {
        "inlines-icon": square(sans, 1024, ICON_WORD_WIDTH, SLATE),
        "inlines-icon-rounded": square(sans, 1024, ICON_WORD_WIDTH, SLATE, radius=1024 * 0.225),
        "inlines-icon-circle": square(sans, 1024, CIRCLE_WORD_WIDTH, SLATE, radius=512),
    }
    for name, svg in icons.items():
        path = out.svg(os.path.join(icon_dir, name + ".svg"), svg)
        for s in (1024, 512, 256, 128, 64, 32):
            out.png(path, os.path.join(icon_dir, f"{name}-{s}.png"), s, s)

    bw, bh, cap, radius = README_BANNER
    path = out.svg(os.path.join(banner_dir, "inlines-banner.svg"), banner(sans, mono, bw, bh, cap, radius=radius))
    out.png(path, os.path.join(banner_dir, "inlines-banner-1155x408.png"), width=1155)
    out.png(path, os.path.join(banner_dir, "inlines-banner-2310x816.png"), width=2310)
    for name, (w, h, cap) in BANNERS.items():
        path = out.svg(os.path.join(banner_dir, f"inlines-{name}.svg"), banner(sans, mono, w, h, cap))
        out.png(path, os.path.join(banner_dir, f"inlines-{name}.png"))


BRAND_README = """# InLines brand files

The InLines logo and banners, ready to use. Each one comes as an SVG file (vector: sharp at any size, for printing
and design apps) and as PNG pictures.

## The logo

The word LINES: L, E and S in ivory, I and N in orange, with an orange line above and one below "IN", so that the
logo reads "IN LINES".

## Colours

- Ivory   #FFFFF0  (RGB 255, 255, 240): the letters L, E and S, and text on slate
- Orange  #F15A30  (RGB 241, 90, 48): the letters I and N, and the two lines
- Slate   #283438  (RGB 40, 52, 56): the background

## Fonts

- IBM Plex Sans (--font-sans): the word LINES is IBM Plex Sans Bold.
- IBM Plex Mono (--font-mono): the line under the logo on the banners is IBM Plex Mono Regular.

Both families are in the Fonts folder: double-click a font file to install it (Font Book on a Mac). They are free
fonts, under the SIL Open Font License (LICENSE.txt in each font folder). inlines.css has the colours and the fonts
as CSS variables, for a website.

## Logo

- Logo/inlines-icon: the square icon on slate (PNG 1024, 512 and 256 px). Use it as a profile picture (GitHub,
  social media): the word stays inside the circle those pictures are cropped to.
- Logo/inlines-icon-rounded: the icon with rounded corners, like the app icon (PNG 1024 and 512 px).
- Logo/inlines-logo: the word LINES alone, on a transparent background, for dark backgrounds ({logo}).
- Logo/inlines-logo-light: the same for white and other light backgrounds: L, E and S in slate ({logo}).
- Logo/inlines-logo-ivory, inlines-logo-slate: the logo in one colour, for dark or light backgrounds.
- Logo/inlines-logo-black, inlines-logo-white: one colour, for printing.

The transparent files without "-light" are for dark backgrounds: their ivory parts would disappear on white. On a
light background, use inlines-logo-light, the icon, or Banners/inlines-banner, which bring their own colours.

## Banners

- Banners/inlines-banner (PNG 2310 x 816 px): the banner at the top of the GitHub README. It also works as the
  logo on any background, light or dark.
- Banners/inlines-social-preview (1280 x 640 px): the picture shown when someone shares a link to the repository.
  Upload the PNG in the repository's Settings > General > Social preview. It also suits a website's link preview.
- Banners/inlines-header-1500x500: a profile header for X, Bluesky or Mastodon. The bottom left stays empty for
  the profile picture.
- Banners/inlines-linkedin-1584x396: a LinkedIn background picture.

## Rights

The InLines logo and lettering, and every file in the Logo and Banners folders, are Copyright (C) 2026 the InLines
project, all rights reserved. They are not covered by the GNU GPL that applies to InLines' source code; see
Branding/README.md in the repository (https://github.com/Solo-in-Code/InLines). The IBM Plex fonts are (C) IBM
Corp., free under the SIL Open Font License 1.1.

The Logo and Banners files are drawn by Branding/make_logo.py in the repository:
`python3 Branding/make_logo.py --brand FOLDER` makes this set again.
"""

BRAND_CSS = """/* InLines' colours and fonts, as CSS variables.
   IBM Plex Sans and IBM Plex Mono are free fonts (SIL Open Font License). On a website, load them with
   @font-face from the files in the Fonts folder, or from Google Fonts. */
:root {
  --font-sans: "IBM Plex Sans", -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
  --font-mono: "IBM Plex Mono", ui-monospace, "SF Mono", Menlo, Consolas, "Liberation Mono", monospace;

  --color-ivory: #fffff0;  /* L, E, S; text on slate */
  --color-orange: #f15a30; /* I, N, the two lines; accents */
  --color-slate: #283438;  /* backgrounds */
}
"""


def write_brand(out, sans, mono, folder):
    """The brand package, laid out like SaveKey's brand zip."""
    logo_dir, banner_dir = os.path.join(folder, "Logo"), os.path.join(folder, "Banners")

    def put(directory, name, svg, pngs):
        path = out.svg(os.path.join(directory, name + ".svg"), svg)
        for suffix, w, h in pngs:
            out.png(path, os.path.join(directory, name + suffix + ".png"), w, h)
        return path

    put(logo_dir, "inlines-icon", square(sans, 1024, ICON_WORD_WIDTH, SLATE),
        [(f"-{s}", s, s) for s in (1024, 512, 256)])
    put(logo_dir, "inlines-icon-rounded", square(sans, 1024, ICON_WORD_WIDTH, SLATE, radius=1024 * 0.225),
        [(f"-{s}", s, s) for s in (1024, 512)])
    cap = 300 / (1 + 2 * (BAR_GAP + BAR_THICKNESS))  # the logo 300 px tall, like SaveKey's
    sizes = None
    for suffix in COLOURWAYS:
        art, w, h = wordmark(sans, cap, suffix)
        name = "inlines-logo" + suffix
        put(logo_dir, name, document(w, h, art), [("", round(w * 2), round(h * 2))])
        sizes = sizes or f"PNG {round(w * 2)} x {round(h * 2)} px"

    bw, bh, bcap, radius = README_BANNER
    put(banner_dir, "inlines-banner", banner(sans, mono, bw, bh, bcap, radius=radius), [("", 2310, 816)])
    for name, file in (("social-preview-1280x640", "inlines-social-preview"),
                       ("header-1500x500", "inlines-header-1500x500"),
                       ("linkedin-1584x396", "inlines-linkedin-1584x396")):
        w, h, c = BANNERS[name]
        put(banner_dir, file, banner(sans, mono, w, h, c), [("", w, h)])

    with open(os.path.join(folder, "README.md"), "w") as f:
        f.write(BRAND_README.replace("{logo}", sizes))
    with open(os.path.join(folder, "inlines.css"), "w") as f:
        f.write(BRAND_CSS)


def main():
    ap = argparse.ArgumentParser(description="Draws the InLines logo, banners and brand kit.")
    ap.add_argument("--fonts", help=f"a folder that holds {SANS} and {MONO} (.ttf or .otf)")
    ap.add_argument("--brand", metavar="FOLDER", help="also write the brand package into FOLDER")
    a = ap.parse_args()
    folders = ([a.fonts] if a.fonts else []) + FONT_FOLDERS
    found = {name: find_font(name, folders) for name in (SANS, MONO)}
    missing = [name for name, path in found.items() if not path]
    if missing:
        sys.exit(f"Not found: {', '.join(missing)}. Install IBM Plex Sans and IBM Plex Mono, or use --fonts")
    rsvg = shutil.which("rsvg-convert")
    if not rsvg:
        sys.exit("rsvg-convert was not found: sudo apt install librsvg2-bin (or brew install librsvg)")
    sans, mono = Lettering(found[SANS]), Lettering(found[MONO])
    out = Writer(rsvg)
    write_masters(out, sans, mono)
    write_kit(out, sans, mono)
    if a.brand:
        write_brand(out, sans, mono, a.brand)
        print("brand package written to", a.brand)
    print("logo, banners and brand kit written to", BRANDING)


if __name__ == "__main__":
    main()
