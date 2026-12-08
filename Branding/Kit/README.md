# InLines brand kit

Every version of the InLines logo and banner, ready to use, as SVG (vector, any size) and PNG.
All files are drawn by [`Branding/make_logo.py`](../make_logo.py); do not edit them by hand.

> **Rights.** The InLines logo is Copyright © 2026 the In Lines project, all rights reserved, and is
> **not** covered by the GNU GPL. You may use these files to refer to InLines (articles, reviews,
> links, talks) without changing them and without suggesting endorsement. See
> [Branding/README.md](../README.md) for everything you may and may not do.

## The logo

The word **LINES** in IBM Plex Sans Bold. L, E and S are ivory; I and N are orange, with an orange
line above and one below them, so that the logo reads **IN LINES**.

## Files

### `Logo/` — the wordmark, transparent background

| File | Use it on | Colours |
|---|---|---|
| `inlines-wordmark` | slate or other dark backgrounds (**standard**) | ivory + orange |
| `inlines-wordmark-light` | white or other light backgrounds | slate + orange |
| `inlines-wordmark-ivory` | dark backgrounds, one colour | ivory |
| `inlines-wordmark-slate` | light backgrounds, one colour | slate |
| `inlines-wordmark-black` | print, one colour | black |
| `inlines-wordmark-white` | print, reversed out of a dark colour | white |
| `inlines-logo-card` | anywhere: the logo on its own slate card | ivory + orange on slate |

Each comes as `.svg` and as PNG `-2048`, `-1024`, `-512` and `-256` px wide (the card: 2048, 1024,
512).

### `Icon/` — the app icon

| File | Shape |
|---|---|
| `inlines-icon` | square, full bleed (app stores round the corners themselves) |
| `inlines-icon-rounded` | rounded square, transparent corners (presentations, websites) |
| `inlines-icon-circle` | circle (avatars, social profiles) |

Each comes as `.svg` and as PNG 1024, 512, 256, 128, 64 and 32 px.

### `Banners/` — logo with the tagline "Post-quantum sync for KeePass databases"

| File | Size (px) | For |
|---|---|---|
| `inlines-banner` | 1154.78 × 408, rounded corners (PNG 1155 × 408 and 2310 × 816) | top of the README, documents (the size of SaveKey's banner) |
| `inlines-social-preview-1280x640` | 1280 × 640 | GitHub social preview, link previews |
| `inlines-header-1500x500` | 1500 × 500 | X / Mastodon / Bluesky header |
| `inlines-linkedin-1584x396` | 1584 × 396 | LinkedIn banner |

## Colours

| Name | Hex | RGB | Where |
|---|---|---|---|
| Slate | `#283438` | 40 52 56 | background |
| Ivory | `#fffff0` | 255 255 240 | L, E, S; tagline |
| Orange | `#f15a30` | 241 90 48 | I, N and the two lines |

## Typography

- Logo: **IBM Plex Sans Bold**, capitals.
- Tagline and secondary text: **IBM Plex Mono Regular**.

Both are [IBM Plex](https://github.com/IBM/plex), under the SIL Open Font License 1.1 (that license
covers the fonts, not the logo). In the logo files the letters are outlines, so no font is needed to
show them.

## Using the logo well

- **Clear space:** keep free space around the logo at least half the height of its capital letters.
- **Minimum size:** the wordmark at least 96 px wide on screen or 20 mm in print; below that, use
  the icon.
- **Contrast:** standard or ivory versions on dark backgrounds; light or slate versions on light
  backgrounds.
- **Don't** recolour, stretch, rotate, outline, add shadows, change the letters or the lines, move
  the lines away from "IN", or set the word in another font.

## Making the files again

```sh
python3 Branding/make_logo.py   # needs fonttools, uharfbuzz, IBM Plex Sans + Mono, rsvg-convert
scripts/make-icons.sh           # the platform app icons
```
