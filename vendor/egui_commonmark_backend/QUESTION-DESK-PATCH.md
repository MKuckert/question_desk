# Patched egui_commonmark_backend 0.27.0

This is egui_commonmark_backend 0.27.0 from crates.io (MIT OR Apache-2.0, see the license files,
<https://github.com/lampsitter/egui_commonmark>), used through `[patch.crates-io]` in the root
`Cargo.toml`.

There are two changes, both in `src/misc.rs`.

**Bold text** (`Style::to_richtext`): egui's `RichText::strong()` only changes the text color, so
`**bold**` and headings were not bold. When the app registers a font family named `bold`
(`BOLD_FAMILY`), bold text and headings of levels 1–4 use it; inline code keeps its monospace
font. Without that family nothing changes.

**Images** (`Image::end`, `prepare_show`): an image is never loaded, because Agents choose the
source and it could be any local file or network path. A card shows the alt text and the full
source instead. Rendering Markdown also installs no `egui_extras` image loaders; the app installs
the one it needs. `visible_source` writes invisible characters and direction controls in the source
as escapes. The viewer's `max_image_width` and `show_alt_text_on_hover` have no effect on the card.

Remove this directory and the `[patch.crates-io]` entry once egui_commonmark renders bold text in
a bold face itself and lets the app draw images.
