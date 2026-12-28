# Patched egui_commonmark_backend 0.27.0

This is egui_commonmark_backend 0.27.0 from crates.io (MIT OR Apache-2.0, see the license files,
<https://github.com/lampsitter/egui_commonmark>), used through `[patch.crates-io]` in the root
`Cargo.toml`.

There are three changes, in `src/misc.rs`, `src/search.rs` and `src/elements.rs`; the second adds the dependency
`unicode-general-category` to `Cargo.toml`.

**Bold text** (`Style::to_richtext`): egui's `RichText::strong()` only changes the text color, so
`**bold**` and headings were not bold. When the app registers a font family named `bold`
(`BOLD_FAMILY`), bold text and headings of levels 1–4 use it; inline code keeps its monospace
font. Without that family nothing changes.

**Images** (`Image::end`, `CommonMarkCache::images`, `prepare_show`): this crate never loads an
image, because Agents choose the source and it could be any local file or network path. A card shows
the alt text, without its Markdown style, and the full source instead. The app sets `CommonMarkCache::images` before it shows a
body: which sources get a **Load image** button, and what it knows about them (loading, failed with
a reason, loaded with a texture). After that, `images.tapped` holds the source whose button was
tapped; loading it is up to the app. A loaded image replaces the card, scaled down to the available
width (280 px in a table). While an image is loading, `Image::end` returns the height `0.0`.

Rendering Markdown also installs no `egui_extras` image loaders; the app installs the one it needs.
`visible_source` writes invisible characters and direction controls as escapes. `unambiguous_source`,
used for the source of an image, also escapes combining marks and unusual blanks. The viewer's
`max_image_width` and `show_alt_text_on_hover` have no effect.

**Search matches**: a match in a code block or a quote (`recolor_matches`) has the normal text color
instead of its syntax or weak color, which can be too faint on the match's background. The frame around an image with
a match in its alt text (`Image::end`) has the full match color, not a darkened one.
`apply_search_highlights` skips a match that would split a character, which made egui panic.

Remove this directory and the `[patch.crates-io]` entry once egui_commonmark renders bold text in
a bold face itself and lets the app draw images.
