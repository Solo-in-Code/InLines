<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# Translations

InLines is translated into the same languages as SaveKey:

| Code | Language |
|---|---|
| `en` | English (source) |
| `de` | Deutsch |
| `es` | Español |
| `fr` | Français |
| `it` | Italiano |
| `nb` | Norsk bokmål |
| `nn` | Norsk nynorsk |
| `pt-BR` | Português (Brasil) |
| `pt-PT` | Português (Portugal) |

All texts live in the `strings_*.py` tables in this folder, one line of translations per text.
`make_strings.py` writes each platform's files from them:

| Platform | File | Looked up by |
|---|---|---|
| Android | `android/app/src/main/res/values*/strings.xml` | id (`R.string.new_vault`) |
| iPhone and Mac | `apple/Sources/Resources/*.lproj/Localizable.strings` | English text (`Text("New vault")`) |
| Linux | `linux/inlines-gtk/src/strings.rs` | English text (`tr("New vault")`) |

To change or add a text, edit a table and run:

```sh
python3 i18n/make_strings.py
```

CI runs `python3 i18n/make_strings.py --check` and fails when the generated files are out of date.

Placeholders are written as on Android: `%1$s` for text and `%1$d` for numbers. Every translation
must have the same placeholders as the English text (the script checks this). Counts ("1 device",
"2 devices") use `P(...)` with a one and an other form.

The same words are used for the same things everywhere (see the top of `strings_a_common.py`), and
words that SaveKey also uses (Settings, Appearance, Block screenshots…) use SaveKey's translations.
