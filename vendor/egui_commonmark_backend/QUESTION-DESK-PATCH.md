# Patched egui_commonmark_backend 0.27.0

This is egui_commonmark_backend 0.27.0 from crates.io (MIT OR Apache-2.0, see the license files,
<https://github.com/lampsitter/egui_commonmark>), used through `[patch.crates-io]` in the root
`Cargo.toml`.

The only change is in `src/misc.rs` (`Style::to_richtext`): egui's `RichText::strong()` only
changes the text color, so `**bold**` and headings were not bold. When the app registers a font
family named `bold` (`BOLD_FAMILY`), bold text and headings of levels 1–4 use it; inline code
keeps its monospace font. Without that family nothing changes.

Remove this directory and the `[patch.crates-io]` entry once egui_commonmark renders bold text in
a bold face itself.
