# Attribution

Every asset bundled in this repository (images, icons, fonts, data files) is listed here with its
author, source and licence. `cargo xtask assets` fails if a file under `assets/` or
`docs/images/` is missing from this list.

Trama's user-interface icons are drawn in code (`crates/ui-egui/src/icons.rs`): original work,
MIT OR Apache-2.0. No third-party icon sets are used.

## Assets in this repository

| Path | Author | Source | Licence | Notes |
|---|---|---|---|---|
| `assets/app-icon/` (all files: `trama.svg`, `trama-linux.svg`, `trama-*.png`, `trama.ico`, `hicolor/`) | Nodalia | The face in flat shapes; the pointer in the corner. Drawn in code with nodalia-design `packages/app-icon` | MIT OR Apache-2.0, [`assets/app-icon/LICENSE.txt`](assets/app-icon/LICENSE.txt) | Trama app icon (drawing of Charles Babbage) |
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
| Nodalia Arco, Nodalia Arco Mono and their Korean, Arabic and Armenian faces (the interface; embedded through nodalia-design's `nodalia-arco` crate, not through the build input) | SIL Open Font License 1.1 | https://github.com/getnodalia/foundation/tree/nodalia/fonts |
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

## Nodalia Arco 1.250, Arco Mono 1.310

Interface typefaces by The Nodalia Project Authors. [Foundation](https://github.com/getnodalia/foundation/tree/0c41421d1a217f16a18f9a32880b49d112cf9420/fonts) supplies the static UI and monospace fonts under SIL OFL 1.1. Include the following licence with redistributed application assets.

Copyright 2026 The Nodalia Project Authors (https://github.com/getnodalia/foundation)

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
http://scripts.sil.org/OFL

-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION AND CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.


## Nodalia Emoji 1.0

Nodalia Emoji 1.0 by The Nodalia Project Authors uses the same SIL OFL 1.1 licence as Arco. The [Nodalia Design adapter](https://github.com/getnodalia/nodalia-design/tree/e115cb22e4e54606663efa1d3e023f11930dbf6b/packages/gtk/crate/fonts/nodalia-emoji) bundles the Foundation colour font. Keep the OFL and Unicode data notices with the distributed fonts.

UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 2001-2024 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.

SPDX-License-Identifier: Unicode-3.0
