# Patched egui_commonmark_backend 0.27.0

We want to drop this directory some day and use the crate from crates.io again. Until then, the
patch stays as small as possible: only what cannot be done from our own code, as hooks that
upstream could accept. The behaviour of the app belongs in `src/`.

This is egui_commonmark_backend 0.27.0 from crates.io (MIT OR Apache-2.0, see the license files,
<https://github.com/lampsitter/egui_commonmark>), used through `[patch.crates-io]` in the root
`Cargo.toml`. Every change is marked `question-desk patch`. To see them all, unpack
<https://crates.io/api/v1/crates/egui_commonmark_backend/0.27.0/download> and compare it with
`diff -ru`.

| Change | Why not from outside | What upstream needs |
|---|---|---|
| **Drawing images**: `RenderImageFn` (`lib.rs`), `CommonMarkCache::image_fn`, `Image::end` (`misc.rs`) | Upstream loads every image itself, and Agents choose the sources (ADR 0009). | A hook such as `CommonMarkViewer::render_image_fn`. Ours is in the cache because the viewer is in `egui_commonmark`, which is not patched. |
| **No image loaders**: `prepare_show` (`misc.rs`) | The first rendering installs all loaders of `egui_extras`, in every cache. The app could only take them out of egui's list again afterwards, and one forgotten place would break ADR 0009. | A way to turn that off, or no installation when the app draws the images. |
| **Bold font**: `BOLD_FAMILY`, `Style::to_richtext` (`misc.rs`) | egui's `RichText::strong()` only changes the color, and the app cannot choose a font for bold text. Only the largest heading has a text style of its own. | An option for the font family of bold text and headings. |
| **Text color of a match**: `label_with_search_highlight` (`elements.rs`), `CodeBlock::end` (`misc.rs`) | The app can only set the background of a match. Changing the text afterwards would mean replacing shapes that egui has already painted, and the text selection in them would be lost. | Readable text on a match, or an option for its color. |
| **Color of the frame around an image with a match**: `Image::end` (`misc.rs`) | The frame uses the background color of a match, darkened by its transparency. An opaque color would hide the difference between a match and what is behind it. | `Color32::to_opaque` instead of the premultiplied channels. |
| **Match that ends inside a character**: `apply_search_highlights` (`search.rs`) | The text of `&nGt;` is longer than its source, so a match in it also reaches into the next text, where it can split a character; egui then panics. No other source range highlights the first text without reaching the next. | The same check, or source ranges that stay within one text. |

Without `image_fn`, the crate shows the source of an image as text and loads nothing. The viewer's
`max_image_width` and `show_alt_text_on_hover` have no effect.

## New versions and advisories

Neither Dependabot nor `cargo audit` reports anything for this crate, so check both by hand, at the
latest when updating egui:

- **New version**: `cargo search egui_commonmark_backend --limit 1` prints the latest one. Dependabot
  leaves out patched crates, and `.github/dependabot.yml` ignores this one and `egui_commonmark`.
- **Advisories**: <https://github.com/rustsec/advisory-db/tree/main/crates> has a directory
  `egui_commonmark_backend` if there are any. `cargo audit` skips packages without a `source` in
  `Cargo.lock`, such as this one. It does check the crate's dependencies.
