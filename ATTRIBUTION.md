# Attribution

Every asset bundled in this repository (images, icons, fonts, data files) is listed here with its
author, source and licence. `cargo xtask assets` fails if a file under `assets/` or
`docs/images/` is missing from this list.

Trama's user-interface icons are drawn in code (`crates/ui-egui/src/icons.rs`): original work,
MIT OR Apache-2.0. No third-party icon sets are used.

## Assets in this repository

| Path | Author | Source | Licence | Notes |
|---|---|---|---|---|
| `assets/app-icon/` (all files: `trama.svg`, `trama-linux.svg`, `trama-*.png`, `trama.ico`, `hicolor/`) | Nodalia; source portrait: photograph of Charles Babbage, 1860 (author unknown) | Portrait: ["Charles Babbage - 1860.jpg"](https://commons.wikimedia.org/wiki/File:Charles_Babbage_-_1860.jpg), Wikimedia Commons; cut out, black and white, on Trama's purple; SVGs by `scripts/icon-svg.py`, derived files by `cargo xtask icon` | MIT OR Apache-2.0 (derived image), [`assets/app-icon/LICENSE.txt`](assets/app-icon/LICENSE.txt); source portrait: public domain | Trama app icon (portrait of Charles Babbage) |
| `packaging/macos/dmg/` (`background.svg`, `background.tiff`, `DS_Store`) | Nodalia (drawn by `tools/dmg-background/draw_background.py` in [nodalia-design](https://github.com/getnodalia/nodalia-design); text outlined from Sora, OFL-1.1) | Original work; `background.tiff` and `DS_Store` written by `packaging/macos/dmg/generate.py` | MIT OR Apache-2.0 (Sora outlines: OFL-1.1) | The macOS DMG window |
| `assets/splash/trama.jpg` | Wassily Kandinsky (1866–1944), *Composition 8*, 1923 | [Wikimedia Commons, "Vassily Kandinsky, 1923 - Composition 8"](https://commons.wikimedia.org/wiki/File:Vassily_Kandinsky,_1923_-_Composition_8,_huile_sur_toile,_140_cm_x_201_cm,_Mus%C3%A9e_Guggenheim,_New_York.jpg) | Public domain | The loading banner's picture, scaled down to 1280 px. SHA-256 `43237637418eebd18fe7ead7fc9c4ce622076541fed31a180a4c72e987a4e596` |
| `docs/images/` (`art-*.png`) | FigCraft contributors | PNG exports by Trama's renderer of the synthetic demo documents in `examples/` | MIT OR Apache-2.0 | No third-party artwork |
| `docs/images/` (`ui-*.png`) | Nodalia | Screenshots of Trama in Nodalia Design (light and dark), showing the synthetic demo documents in `examples/`, taken through the control channel | MIT OR Apache-2.0 | Original; no third-party artwork |
| `examples/*.trama` | FigCraft contributors | Synthetic demo documents built through Trama's command API; invented copy, shapes and vectors drawn from scratch, no images or embedded fonts | MIT OR Apache-2.0 | Text uses Inter (OFL, from craft-fonts or the system); no third-party artwork |

## Fonts (build input, not in this repository)

Release builds embed fonts from the optional craft-fonts build input
([getnodalia/foundation (vendor/craft-fonts/main)](https://github.com/getnodalia/foundation/tree/vendor/craft-fonts/main), `CRAFT_FONTS_DIR`). Its own
`ATTRIBUTION.md` and licence files are authoritative; the packages ship each font's licence.

| Family | Licence | Upstream |
|---|---|---|
| Inter (embedded through nodalia-design's `nodalia-typography` crate as the unmodified variable font, not through the build input) | SIL Open Font License 1.1 | https://github.com/rsms/inter |
| Archivo | SIL Open Font License 1.1 | [Google Fonts / Archivo](https://github.com/google/fonts/tree/6c70c829f09ea345d3590406693220ea35c6553f/ofl/archivo) |
| Roboto, Montserrat, Lato, Open Sans, Poppins, Nunito Sans, Merriweather, Playfair Display, Carlito, Caladea | SIL Open Font License 1.1 | Google Fonts / upstream repositories (see craft-fonts) |
| Liberation Sans, Serif, Mono | SIL Open Font License 1.1 | https://github.com/liberationfonts |
| BIZ UDPGothic, BIZ UDMincho, Shippori Mincho, Noto Sans Arabic, Noto Sans Georgian | SIL Open Font License 1.1 | Google Fonts (see craft-fonts) |

The central catalog also contains Adobe-authored Source Sans 3 and Source Serif 4.
Trama filters both families from every build in accordance with its asset policy.

egui's default fonts (compiled into the `egui`/`epaint` crates) keep their own licences (OFL / Apache-2.0 / Ubuntu Font Licence); see those crates.

## egui dependency font icons

| Asset | Author | Source | Licence | Use |
|---|---|---|---|---|
| `epaint_default_fonts::EGUI_ICONS`, `epaint_default_fonts::EMOJI_ICON` (dependency font inputs) | John Slegers | [egui 6d518fc7](https://github.com/storytold/egui/tree/6d518fc799681571963842f95b55a6b68431b15a/crates/epaint_default_fonts/fonts), [emoji-icon-font](https://github.com/jslegers/emoji-icon-font) | MIT (Copyright (c) 2014 John Slegers; full upstream text in `NOTICE`) | egui-icons.ttf is the five-glyph subset, included by default_fonts independently of monochrome_emoji_fonts; emoji-icon-font.ttf is the full monochrome fallback. Dependency assets unmodified here; no font file copied into this repository. |

## Spelling

The dictionaries that ship inside the app (`crates/engine/assets/language-packs/<locale>/`, written beside the settings at start-up by `trama_engine::spell::install_bundled`) are the unmodified Language packs of Foundation's `language-data` manifest, whose licence table marks them Embeddable. The pack's hyphenation patterns are left out (Trama does not hyphenate); everything else is as published, with its licence texts in `LICENCES/`.

| Path | Author | Source | Licence | SHA-256 |
|---|---|---|---|---|
| `crates/engine/assets/language-packs/es/spelling.aff`, `spelling.dic` (Spanish) | The authors named in `es/LICENCES/README_hunspell_es.txt`, as published in LibreOffice's dictionaries | [LibreOffice/dictionaries `es/es_ES.aff` and `.dic` at 4f1df64](https://github.com/LibreOffice/dictionaries/tree/4f1df64b2e8e14751aa7c2205d170ca016071315/es), through Foundation's `language-packs-2` | MPL-2.0 (texts in `es/LICENCES/`; the pack also carries an MIT notice) | `.aff` e73a9bf8e1383f4986a5dc9e2fbed49371c0c61f511c626d15586bd433c1cad9; `.dic` 6975dddec3d5d2c676069537bc67b4b5f786c65c5d4cf6703a82acf779ac9ec1 |
| `crates/engine/assets/language-packs/es/pack.toml`, `LICENCES/*` | Foundation (pack metadata); upstream notices as published | Same pack | As each file states | n/a |
| `crates/engine/assets/language-packs/fr/spelling.aff`, `spelling.dic` (French) | Olivier R. (Grammalecte) and the contributors named in `fr/LICENCES/README_dict_fr.txt`, as published in LibreOffice's dictionaries | [LibreOffice/dictionaries `fr_FR/dictionaries/fr.aff` and `.dic` at 4f1df64](https://github.com/LibreOffice/dictionaries/tree/4f1df64b2e8e14751aa7c2205d170ca016071315/fr_FR/dictionaries), through Foundation's `language-packs-2` | MPL-2.0 (texts in `fr/LICENCES/`; the pack also carries an MIT notice) | `.aff` c176610cd5dc4846806a65ddd029f422d87978bf58f224aa44222662a16a2de5; `.dic` b78a868e31dd6e373b6c3217969afb898a9acde828a5e7ef97308da42218c88c |
| `crates/engine/assets/language-packs/fr/pack.toml`, `LICENCES/*` | Foundation (pack metadata); upstream notices as published | Same pack | As each file states | n/a |
| English word list read by `nodalia-proof` (`crates/engine/src/spell.rs`) | As recorded in [getnodalia/foundation's `ATTRIBUTION.md`](https://github.com/getnodalia/foundation/blob/main/ATTRIBUTION.md) for `crates/proof/data/` (Moby word list, public domain; SCOWL when the build embeds it) | `nodalia-proof`, pinned by commit in `Cargo.toml` | Per Foundation's attribution | n/a |

Other languages are checked only with a Hunspell dictionary installed on the computer. German, Italian, Czech, Swedish, Korean and others are under GPL or LGPL, which Foundation's table marks Download-only, so they are not embedded.

## Arabic interface catalog

| Path | Contributor | Source | Licence | Review |
|---|---|---|---|---|
| `crates/ui-egui/locales/ar.toml` | @hussain-hz with OpenAI Codex (AI-assisted) | Original Arabic wording from Trama's English catalog and engine command labels; no proprietary localisation consulted | MIT OR Apache-2.0 | Draft; native-speaker review and maintainer approval pending |
