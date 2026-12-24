# Trama app icon

**Figure:** Charles Babbage (1791–1871). His Analytical Engine took its programs from the punched cards of
the Jacquard loom, which wove a picture thread by thread, row by row: a design laid on a grid, as an
interface is (*trama* is the weft).

**Style:** the tile is the figure's face, in flat geometric shapes, and one feature is a piece of what
the app does: the pointer in the corner. Pure vector: no raster, no gradients. Nodalia icon family: one historical
figure per app, one treatment per suite. This is the official icon; Preferences offers two more
drawings of the same idea, which come from the `nodalia-app-icon` crate.

**Tile:** Trama purple, `#7B27CC`; 512 × 512 viewBox,
rounded square `rx=112`, clipped; no border or roundel.

**Provenance:** an original drawing by Nodalia, written in code in
[nodalia-design](https://github.com/getnodalia/nodalia-design)'s `packages/app-icon`. No portrait or
other picture is traced or copied.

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
