# Trama app icon

**Figure:** Charles Babbage (1791–1871). His Analytical Engine took its programs from the punched cards of
the Jacquard loom, which wove a picture thread by thread, row by row: a design laid on a grid, as an
interface is (*trama* is the weft).

**Style:** the figure in flat colours, head and shoulders, with skin, hair and clothes each in
their own tones and the features in a layer of ink, full colour, over one big drawing of its trade: the punched cards of a Jacquard loom. Pure vector:
no raster, no gradients. Nodalia icon family: one historical figure per app, one treatment per suite.

**Tile:** Trama purple, `#7B27CC`; 512 × 512 viewBox,
rounded square `rx=112`, clipped; no border or roundel.

**Provenance:** the drawing is made after the photograph "Charles Babbage - 1860.jpg" (author unknown) on
[Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Charles_Babbage_-_1860.jpg)
(public domain). It was redrawn in flat pieces with nodalia-design's
`tools/app-icon`. Licence: see [LICENSE.txt](LICENSE.txt).

## Files

| File | What |
|---|---|
| `trama.svg` | master: the vector drawing on the full-bleed tile (canonical) |
| `trama-linux.svg` | the Colloid grid used by the Linux icon theme and nodalix-icon-theme: a 224 tile at 16 on a 256 canvas, corner radius 51.5, with a soft shadow below |
| `trama-<size>.png` (16–1024) | renders on the macOS grid; `packaging/macos/package.sh` builds the `.icns` from them |
| `trama.ico` | Windows icon, 16–256 px, embedded in the `.exe` by `apps/trama/build.rs` |
| `hicolor/<size>/apps/dev.danielmiguelt.Trama.png` (16–512), `hicolor/scalable/…svg` | Linux icon theme (from `trama-linux.svg`); the 256 px one is also the runtime window icon off macOS |

## Regenerate

From a checkout of [nodalia-design](https://github.com/getnodalia/nodalia-design):

```sh
python3 tools/app-icon/apply.py trama PATH/TO/trama --old PATH/TO/trama/assets/app-icon/trama-1024.png
```

It writes every file here again, each in its own format, size and grid.

`cargo xtask icon` renders the PNG and `.ico` files again from `trama.svg` and `trama-linux.svg`.
