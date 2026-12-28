//! Linux: show emoji in color although a monochrome system font has them too.
//!
//! For an emoji, eframe's system font provider tries every font that fontconfig sorts under
//! `sans-serif` before it tries the `emoji` family. DejaVu Sans, FreeSans and Unifont have emoji
//! glyphs and win there. This provider puts the color emoji font into every fallback chain up
//! front, behind the bundled fonts and ahead of any font found on demand.

use std::sync::Arc;

use eframe::egui::{
    self, FontData, FontFamily,
    epaint::text::{FontInsert, FontProvider},
};
use fontique::{
    Collection, CollectionOptions, GenericFamily, QueryFamily, QueryStatus, SourceCache,
};
use skrifa::raw::TableProvider as _;

struct ColorEmojiFont(FontInsert);

impl FontProvider for ColorEmojiFont {
    fn fonts_for_family(&self, _family: &FontFamily) -> Vec<FontInsert> {
        vec![self.0.clone()]
    }
}

pub fn install(ctx: &egui::Context) {
    install_from(
        ctx,
        &mut Collection::new(CollectionOptions {
            shared: false,
            system_fonts: true,
        }),
    );
}

fn install_from(ctx: &egui::Context, fonts: &mut Collection) {
    match color_emoji_font(fonts) {
        Some(font) => {
            log::debug!("Emoji font: {}", font.name);
            ctx.add_font_provider(Arc::new(ColorEmojiFont(font)));
        }
        None => log::warn!("No color emoji font is installed; emoji may show in monochrome"),
    }
}

fn color_emoji_font(fonts: &mut Collection) -> Option<FontInsert> {
    let mut sources = SourceCache::default();
    let mut query = fonts.query(&mut sources);
    query.set_families([QueryFamily::Generic(GenericFamily::Emoji)]);
    let mut found = None;
    query.matches_with(|font| {
        let has_emoji = font
            .charmap()
            .and_then(|charmap| charmap.map('😀'))
            .is_some_and(|glyph| glyph != 0);
        if has_emoji && has_color_glyphs(font.blob.as_ref(), font.index) {
            found = Some(font.clone());
            QueryStatus::Stop
        } else {
            QueryStatus::Continue
        }
    });
    drop(query);
    let font = found?;
    let name = fonts.family_name(font.family.0).unwrap_or("unknown");
    Some(FontInsert {
        name: format!("emoji:{name}"),
        data: FontData::from_blob(font.blob.into_raw_parts().0, font.index),
        families: Vec::new(),
    })
}

/// Whether the font has a table egui can draw in color.
fn has_color_glyphs(data: &[u8], index: u32) -> bool {
    skrifa::FontRef::from_index(data, index)
        .is_ok_and(|font| font.colr().is_ok() || font.cbdt().is_ok() || font.sbix().is_ok())
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Color32, FontId, epaint::text::FallbackRequest};
    use fontique::Blob;

    use super::*;

    const COLOR: &[u8] = include_bytes!("tests/color-emoji.ttf");
    const MONOCHROME: &[u8] = include_bytes!("tests/monochrome-emoji.ttf");

    fn collection(emoji_family: &[&'static [u8]]) -> Collection {
        let mut fonts = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        for font in emoji_family {
            let registered = fonts.register_fonts(Blob::new(Arc::new(*font)), None);
            fonts.append_generic_families(
                GenericFamily::Emoji,
                registered.into_iter().map(|(family, _)| family),
            );
        }
        fonts
    }

    /// Like eframe on a desktop where a monochrome font with emoji comes first.
    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        ctx.add_font_provider(Arc::new(|_: &FallbackRequest<'_>| {
            Some(FontInsert {
                name: "monochrome".into(),
                data: FontData::from_static(MONOCHROME),
                families: Vec::new(),
            })
        }));
        ctx
    }

    fn in_color(ctx: &egui::Context, text: &str, family: FontFamily) -> Vec<bool> {
        let mut colors = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = FontId::new(16.0, family.clone());
            let galley = ui.fonts_mut(|f| f.layout_no_wrap(text.into(), font, Color32::RED));
            colors = galley.rows[0].glyphs.iter().map(|g| g.is_color).collect();
        });
        output.textures_delta.clear();
        colors
    }

    #[test]
    fn emoji_are_in_color_although_a_monochrome_fallback_font_has_them() {
        let ctx = context();
        install_from(&ctx, &mut collection(&[COLOR]));

        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            assert_eq!(in_color(&ctx, "⌥😀", family), [false, true]);
        }
    }

    #[test]
    fn a_monochrome_font_in_the_emoji_family_is_skipped() {
        let font = color_emoji_font(&mut collection(&[MONOCHROME, COLOR]));

        assert_eq!(font.unwrap().name, "emoji:Test Color Emoji");
    }

    #[test]
    fn without_a_color_emoji_font_the_fallback_stays_as_it_is() {
        let ctx = context();
        install_from(&ctx, &mut collection(&[MONOCHROME]));

        assert_eq!(in_color(&ctx, "😀", FontFamily::Proportional), [false]);
    }
}
