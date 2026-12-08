# The In Lines logo

The In Lines logo and the "In Lines" lettering are **not open source**. They are Copyright © 2026
the In Lines project, all rights reserved, and they are **not covered by the GNU GPL** that applies
to the rest of In Lines, nor by the [app store permission](../APP_STORE_EXCEPTION.md). Below, "the
logo" means both.

The logo is the word **LINES** in IBM Plex Sans Bold: L, E and S in ivory, I and N in orange, with
an orange line above and below "IN", so that it reads "IN LINES".

The logo is in these files:

- `Branding/inlines-wordmark.svg`, `Branding/inlines-logo.svg`, `Branding/inlines-banner.svg`,
  `Branding/inlines-icon.svg`, `Branding/inlines-icon.png`, `Branding/inlines-icon-foreground.svg`,
  `Branding/inlines-social-preview.svg` and `.png` (the masters)
- everything in `Branding/Kit/` (the brand kit: every logo variant and banner, in several sizes;
  see [Kit/README.md](Kit/README.md))
- `Branding/make_logo.py` (the script that draws them)
- `apple/Sources/Resources/Assets.xcassets/AppIcon.appiconset/*.png` (iPhone, iPad and Mac app icon)
- `android/app/src/main/res/mipmap-*/ic_launcher*.png` and
  `android/app/src/main/res/playstore-icon.png` (Android app icon)
- `linux/data/icons/hicolor/*/apps/app.inlines.InLines.*` (Linux app icon)
- `windows/InLines/Assets/*.png` and `windows/InLines/Assets/InLines.ico` (Windows app icon and
  tiles)

`scripts/make-icons.sh`, which writes the platform icon files from the masters, is part of the
source code and is under the GNU GPL; the images it writes are covered by this page.

## What you may do

- **Build In Lines for yourself** with the logo, changed or unchanged, as long as the build is for
  your own personal use.
- **Pass on official In Lines releases** exactly as they are.
- **Show the logo to refer to In Lines**, for example in an article, a review or a link to the
  project, without changing it and without suggesting that the In Lines project endorses you.

## What you may not do

- **Distribute your own builds of In Lines, or of a version based on it, with the logo**, in an app
  store or anywhere else, unless you do it on behalf of the In Lines project. Replace the icon files
  listed above with your own (put your master in `Branding/` and run `scripts/make-icons.sh`), and
  use a logo that can't be confused with In Lines'.
- **Use the logo, or something that looks like it, for another app, product or service.**

The source code stays free under the GNU GPL: replacing these image files is all a version of your
own needs. For any other use of the logo, ask the In Lines project by opening an issue at
<https://github.com/Solo-in-Code/InLines/issues>.

## Colours and font

| Colour | Where |
|---|---|
| Slate `#283438` | the background |
| Ivory `#fffff0` | L, E, S |
| Orange `#f15a30` | I, N and the two lines |

The lettering is IBM Plex Sans Bold, and the tagline on the banners is IBM Plex Mono, both used under the SIL Open Font License 1.1 (that license covers
the font, not the logo). The files contain the letters as outlines, so no font is needed to show
them. The SVG files carry the rights notice as a comment.

## Drawing the files again

```sh
python3 Branding/make_logo.py   # masters + brand kit (needs fonttools, uharfbuzz, IBM Plex Sans + Mono, rsvg-convert)
scripts/make-icons.sh           # every platform's icon files (needs rsvg-convert, ImageMagick)
```

GitHub shows the social preview when someone shares a link to the repository, once
`inlines-social-preview.png` is uploaded in the repository's **Settings › General › Social
preview**.
