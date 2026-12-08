# The In Lines logo

The In Lines logo and the "In Lines" lettering are **not open source**. They are Copyright © 2026
the In Lines project, all rights reserved, and they are **not covered by the GNU GPL** that applies
to the rest of In Lines, nor by the [app store permission](../APP_STORE_EXCEPTION.md). Below, "the
logo" means both.

> **Status:** the final logo is being designed. Until it replaces them, the files below hold a
> temporary placeholder icon, under the same terms.

The logo is in these files:

- `Branding/inlines-icon.svg` (the placeholder master; the final masters will be
  `Branding/inlines-logo.svg` and `Branding/inlines-logo.png`)
- `apple/Sources/Resources/Assets.xcassets/AppIcon.appiconset/*.png` (iPhone, iPad and Mac app icon)
- `android/app/src/main/res/mipmap-*/ic_launcher*.png` and
  `android/app/src/main/res/playstore-icon.png` (Android app icon)
- `linux/data/icons/hicolor/*/apps/app.inlines.InLines.png` (Linux app icon)
- `windows/InLines/Assets/*.png` and `windows/InLines/Assets/InLines.ico` (Windows app icon and
  tiles)

`scripts/make-icons.sh`, the script that draws the platform icons from the master, is part of the
source code and is under the GNU GPL; the images it produces are covered by this page.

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

## Drawing the icons again

Put the master in `Branding/` (`inlines-logo.png` at 1024×1024, or `inlines-logo.svg`) and run:

```sh
scripts/make-icons.sh     # needs ImageMagick
```

It writes every platform's icon files listed above.
