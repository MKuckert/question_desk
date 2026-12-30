# 5. egui/eframe for the GUI, with color emoji support as a hard gate

Status: accepted (2026-11-12)

## Context

The user wants a Rust GUI built with egui. Typing emoji via the native OS input (e.g. the macOS emoji picker) and seeing them rendered in color is a must-have. egui's `epaint` has a color-glyph path, and the official `egui_system_font_provider` crate loads system fonts on demand, including `sbix` (Apple Color Emoji), `COLR` and `CBDT` glyphs. Spike 1 ([since removed](https://github.com/MKuckert/question_desk/tree/4035384410e30066728b42e5d65a37acc72adc99/spikes/01-egui-emoji-ime)) confirmed this on macOS.

## Decision

Use `eframe`/`egui` with `egui_commonmark` for Markdown and `egui_system_font_provider` for emoji and fallback glyphs. Before any UI work, a spike must show on macOS: emoji picker input arrives in a text field, emoji render in color, umlauts/IME input work. If the spike fails, we switch the GUI library before building the UI.

macOS is the MVP platform; Linux and Windows are explicit targets, so platform-specific code is avoided unless necessary.

## Consequences

- The spike is the first piece of work and can invalidate this ADR.
- egui renders text itself; anything the spike does not cover (e.g. complex scripts, CJK IME candidate window placement) may need later attention.
- Spike 1 passed (2026-11-13), with two app-side workarounds the `ui` module must carry:
  - **macOS emoji picker bridge.** The winit version eframe uses has no Edit menu, so Ctrl+Cmd+Space does nothing. It also drops text the Character Viewer inserts outside an IME composition. We add Edit → "Emoji & Symbols" and wrap `WinitView`'s `insertText:replacementRange:` to feed such text to egui via `raw_input_hook`. Fixed upstream in winit 0.31; remove the bridge when eframe adopts it. This and the Linux emoji font below are the two deliberate pieces of platform-specific code.
  - **Grapheme-aware editing.** egui deletes and moves by `char`, which splits ZWJ, flag and skin-tone emoji. Note fields use a `TextBuffer` wrapper that deletes whole grapheme clusters and snap the cursor to cluster boundaries.
- Keep eframe's default fonts without `monochrome_emoji_fonts`; the bundled monochrome emoji fonts would otherwise shadow the system color emoji font.
- **Linux needs the emoji font up front.** `egui_system_font_provider` tries every font that fontconfig sorts under the text's generic family (such as `sans-serif`) before the `emoji` family, and monochrome fonts with emoji win there: DejaVu Sans has 😀 and ❤️, FreeSans has 🇩🇪 and ✅, Unifont has nearly all. `src/ui/linux_emoji_font.rs` puts the color font from fontconfig's `emoji` family right behind the bundled fonts. Remove it when the provider tries `emoji` first for emoji. What holds on Linux (#42):
  - With Noto Color Emoji (`CBDT`) installed, emoji show in color, including ZWJ sequences, flags and skin tones. This was checked in the app on a virtual display, on Ubuntu 24.04 only, once with only DejaVu besides the emoji font and once with DejaVu, FreeSans and Unifont too. Other distributions and `COLR` builds of the font are untested.
  - Without a color emoji font, emoji stay monochrome or missing; the app bundles none and logs a warning.
  - Characters the bundled fonts have keep their text form, also in an emoji sequence: 1️⃣ shows as a plain 1.
  - Other symbols that the emoji font has, such as ↩ and ⚠, show as emoji even without a variation selector, because egui picks the font by the first character alone. So the key hints say `Enter` instead of ↩ outside macOS, and `Shift` to match.
