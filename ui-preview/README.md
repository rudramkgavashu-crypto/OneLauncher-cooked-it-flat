# UI preview

Rendered mockups of the **Settings → Rust clients** page, produced without
running the app (this sandbox has no display, no toolchain and no browser).

They are not screenshots. `render.py` draws the page from the app's own
numbers so the result is what the code composes to:

| Source | Used for |
|---|---|
| `packages/oneclient_app/assets/themes/dark.json` | every colour (PolyGlass Dark, the default palette) |
| `src/layout/settings_shell.rs` | 225 px sidebar, 33 px rows, paddings `(0, 40, 40, 32)`, 40 px gap, header at 24 px, `search_width_for()` |
| `src/components/button.rs` | Medium button: 6/12 padding, radius 8, 14 px label |
| `src/components/text_input.rs` | search field: 8/12 padding, radius 8, 14 px |
| `src/view/app/settings/rust_clients.rs` | card padding 16, spacing 8, radius 12, label sizes and line heights |
| `assets/icons/*.svg` | the real icons, parsed and tinted like `Icon` does |

Text is measured with the shipped font metrics, so the wrapping is where the
real labels break — but the typeface is DejaVu Sans, not the app's Poppins.

| File | State shown |
|---|---|
| `rust-clients-dark-available.png` | Pomme installable, Horizon links out |
| `rust-clients-dark-installed.png` | Pomme installed with an update, "Show in folder" |
| `rust-clients-dark-downloading.png` | mid-install: progress bar with "Downloading 13 MB of 31 MB" |

Regenerate with `python3 ui-preview/render.py available` (also `installed`, `downloading`).
