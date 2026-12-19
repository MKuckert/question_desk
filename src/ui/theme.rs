//! The bespoke look: design tokens, fonts, both egui themes and the class-based button theme.
//!
//! Every color, radius and spacing the window uses comes from here. Light and dark share the
//! tokens and differ only in their [`Palette`].

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontFamily, FontId, Frame, Margin, Shadow,
    Stroke, Style, TextStyle, Theme,
    class::HasClasses as _,
    epaint::text::{FontInsert, FontPriority, InsertFontFamily},
    theme::{DefaultStyle, StyleProvider},
    widget_style::{ButtonStyle, StyleArgs, WidgetState},
};

// ---- Tokens -------------------------------------------------------------------------------

/// Corner radius of widgets, cards and chips' container frames.
pub const RADIUS: u8 = 4;
/// Corner radius of windows and dialogs.
pub const RADIUS_LG: u8 = 8;
/// Spacing scale.
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_S: f32 = 8.0;
pub const SPACE_M: f32 = 12.0;
pub const SPACE_L: f32 = 16.0;

/// Text sizes.
pub const TEXT_SMALL: f32 = 12.0;
pub const TEXT_BODY: f32 = 15.0;
pub const TEXT_BUTTON: f32 = 14.0;
pub const TEXT_MONO: f32 = 13.0;
pub const TEXT_TITLE: f32 = 20.0;
pub const TEXT_HEADING: f32 = 24.0;

/// The colors of one theme.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    /// Behind the page.
    pub bg: Color32,
    /// Top bar, footer and sidebar.
    pub panel: Color32,
    /// Cards, inputs, dialogs.
    pub surface: Color32,
    /// Preview and code blocks.
    pub sunken: Color32,
    /// A hovered surface.
    pub hover: Color32,
    /// A pressed surface.
    pub press: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub text_strong: Color32,
    pub muted: Color32,
    pub accent: Color32,
    /// Text and icons on an accent fill.
    pub on_accent: Color32,
    pub success: Color32,
    pub warn: Color32,
    pub danger: Color32,
    pub on_danger: Color32,
}

/// OpenBridge "dusk": neutral greys with the light dusk blue as accent.
pub const DARK: Palette = Palette {
    bg: Color32::from_rgb(0x14, 0x14, 0x14),
    panel: Color32::from_rgb(0x1A, 0x1A, 0x1A),
    surface: Color32::from_rgb(0x24, 0x24, 0x24),
    sunken: Color32::from_rgb(0x0A, 0x0A, 0x0A),
    hover: Color32::from_rgb(0x30, 0x30, 0x30),
    press: Color32::from_rgb(0x3E, 0x3E, 0x3E),
    border: Color32::from_rgb(0x30, 0x30, 0x30),
    border_strong: Color32::from_rgb(0x4B, 0x4B, 0x4B),
    text: Color32::from_rgb(0xEC, 0xEC, 0xEC),
    text_strong: Color32::WHITE,
    muted: Color32::from_rgb(0xAE, 0xAE, 0xAE),
    accent: Color32::from_rgb(0x94, 0xC2, 0xFD),
    on_accent: Color32::from_rgb(0x19, 0x25, 0x34),
    success: Color32::from_rgb(0x84, 0xBD, 0x7A),
    warn: Color32::from_rgb(0xFA, 0x7D, 0x00),
    // Darker than OpenBridge's alarm red so white labels keep 4.5:1 at rest, hovered and pressed.
    danger: Color32::from_rgb(0x98, 0x2B, 0x27),
    on_danger: Color32::WHITE,
};

/// OpenBridge "day": near-white surfaces with the deep navy as accent.
pub const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xF0, 0xF0, 0xF0),
    panel: Color32::from_rgb(0xF7, 0xF7, 0xF7),
    surface: Color32::WHITE,
    sunken: Color32::from_rgb(0xEE, 0xEE, 0xEE),
    hover: Color32::from_rgb(0xEE, 0xEE, 0xEE),
    press: Color32::from_rgb(0xDD, 0xDD, 0xDD),
    border: Color32::from_rgb(0xDD, 0xDD, 0xDD),
    border_strong: Color32::from_rgb(0xBB, 0xBB, 0xBB),
    text: Color32::from_rgb(0x1F, 0x1F, 0x1F),
    text_strong: Color32::BLACK,
    muted: Color32::from_rgb(0x52, 0x52, 0x52),
    accent: Color32::from_rgb(0x18, 0x3A, 0x61),
    on_accent: Color32::from_rgb(0xE6, 0xF0, 0xFD),
    success: Color32::from_rgb(0x18, 0x81, 0x00),
    // OpenBridge's warning orange (#F58402) is too light for text; this keeps 4.5:1 on `bg` and
    // under `on_accent` chip labels.
    warn: Color32::from_rgb(0xAE, 0x50, 0x00),
    // Darker than OpenBridge's alarm red so white labels keep 4.5:1 at rest, hovered and pressed.
    danger: Color32::from_rgb(0xAA, 0x00, 0x0E),
    on_danger: Color32::WHITE,
};

pub fn palette(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}

/// The palette of the theme `ui` is painted in.
pub fn of(ui: &egui::Ui) -> &'static Palette {
    palette(ui.visuals().dark_mode)
}

/// A hovered fill: brighter.
pub fn hovered(color: Color32) -> Color32 {
    color.gamma_multiply(1.4)
}

/// A pressed fill: darker. Scales only the color channels; `gamma_multiply` would also make it
/// translucent, which turns it lighter on a light background.
pub fn pressed(color: Color32) -> Color32 {
    let [r, g, b, a] = color.to_array();
    let f = |c: u8| (c as f32 * 0.7).round() as u8;
    Color32::from_rgba_premultiplied(f(r), f(g), f(b), a)
}

/// A translucent tint of `color` over any background, e.g. for selected cards.
pub fn tint(color: Color32, amount: f32) -> Color32 {
    color.gamma_multiply(amount)
}

/// The Noto Sans SemiBold family, for titles and labels that need weight. egui's `strong()` only
/// changes the color.
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

const SEMIBOLD: &str = "noto-sans-semibold";

// ---- Button classes -----------------------------------------------------------------------

/// The main action of a view: accent fill.
pub const PRIMARY: &str = "primary";
/// A destructive confirmation: danger fill.
pub const DANGER: &str = "danger";
/// A quiet action: no frame until hovered.
pub const GHOST: &str = "ghost";
/// A step bar pill; combine with [`STEP_CURRENT`] or [`STEP_DONE`].
pub const STEP: &str = "step";
pub const STEP_CURRENT: &str = "step-current";
pub const STEP_DONE: &str = "step-done";
/// A full-width, left-aligned sidebar entry; selection via `Button::selected`.
pub const NAV: &str = "nav";

/// Computes the style of every button: classed buttons get the bespoke look, all others egui's
/// default look on top of the tokenized visuals.
struct ButtonTheme;

impl StyleProvider<ButtonStyle> for ButtonTheme {
    fn style(&mut self, args: &StyleArgs<'_>) -> ButtonStyle {
        let mut style: ButtonStyle = StyleProvider::<ButtonStyle>::style(&mut DefaultStyle, args);
        let p = palette(args.style.visuals.dark_mode);
        let state = args.state;
        let selected = args.classes.has_class(&egui::Button::CLASS_SELECTED);

        // (fill, text, border) in the inactive state; hover and press shift the fill.
        let (fill, text, border) = if args.has_class(PRIMARY) {
            (p.accent, p.on_accent, None)
        } else if args.has_class(DANGER) {
            (p.danger, p.on_danger, None)
        } else if args.has_class(STEP_CURRENT) {
            (p.accent, p.on_accent, None)
        } else if args.has_class(STEP_DONE) {
            (
                tint(p.success, 0.22),
                p.text_strong,
                Some(tint(p.success, 0.6)),
            )
        } else if args.has_class(STEP) {
            (Color32::TRANSPARENT, p.muted, Some(p.border_strong))
        } else if args.has_class(NAV) {
            let fill = if selected {
                tint(p.accent, 0.18)
            } else {
                Color32::TRANSPARENT
            };
            (fill, p.text, None)
        } else if args.has_class(GHOST) {
            (Color32::TRANSPARENT, p.muted, None)
        } else {
            return style;
        };

        let transparent = fill == Color32::TRANSPARENT;
        let (fill, text) = match state {
            WidgetState::Hovered if transparent => (p.hover, p.text_strong),
            WidgetState::Active if transparent => (p.press, p.text_strong),
            WidgetState::Hovered => (hovered(fill), text),
            WidgetState::Active => (pressed(fill), text),
            WidgetState::Inactive | WidgetState::Noninteractive => (fill, text),
        };
        let border = border.map_or(Stroke::NONE, |c| Stroke::new(1.0, c));

        let layout = &mut style.atom_layout;
        layout.frame = Frame::new()
            .fill(fill)
            .corner_radius(RADIUS)
            .inner_margin(layout.frame.inner_margin)
            .apply_stroke_and_expansion_without_layout_shift(border, 0.0);
        layout.text_style.color = text;
        if args
            .classes
            .has_class(&egui::Button::CLASS_IMAGE_TINT_FOLLOWS_TEXT_COLOR)
        {
            layout.image_tint = text;
        }
        if args.has_class(NAV) {
            layout.align2 = Some(Align2::LEFT_CENTER);
        }
        if args.has_class(STEP) {
            layout.text_style.font_id = semibold(TEXT_BUTTON);
            layout.align2 = Some(Align2::CENTER_CENTER);
        }
        style
    }
}

// ---- Installation -------------------------------------------------------------------------

/// Installs fonts, both themes, the button theme and the SVG loader.
pub fn install(ctx: &egui::Context) {
    egui_extras::install_image_loaders(ctx);
    install_fonts(ctx);
    ctx.style_mut_of(Theme::Dark, |style| apply(style, &DARK));
    ctx.style_mut_of(Theme::Light, |style| apply(style, &LIGHT));
    ctx.add_widget_theme::<ButtonStyle>(ButtonTheme);
}

fn install_fonts(ctx: &egui::Context) {
    // Noto Sans goes first in the proportional family; egui's defaults and the system font
    // provider (color emoji) stay behind it as fallbacks.
    ctx.add_font(FontInsert::new(
        "noto-sans",
        FontData::from_static(include_bytes!("../../assets/fonts/NotoSans-Regular.ttf")),
        vec![InsertFontFamily {
            family: FontFamily::Proportional,
            priority: FontPriority::Highest,
        }],
    ));
    ctx.add_font(FontInsert::new(
        SEMIBOLD,
        FontData::from_static(include_bytes!("../../assets/fonts/NotoSans-SemiBold.ttf")),
        vec![
            InsertFontFamily {
                family: FontFamily::Name(SEMIBOLD.into()),
                priority: FontPriority::Highest,
            },
            // Bold Markdown and headings in question bodies (see vendor/egui_commonmark_backend).
            InsertFontFamily {
                family: FontFamily::Name(MARKDOWN_BOLD.into()),
                priority: FontPriority::Highest,
            },
        ],
    ));
}

/// The family the patched egui_commonmark_backend uses for bold text (`BOLD_FAMILY` there).
const MARKDOWN_BOLD: &str = "bold";

fn apply(style: &mut Style, p: &Palette) {
    for (text_style, font) in [
        (TextStyle::Small, FontId::proportional(TEXT_SMALL)),
        (TextStyle::Body, FontId::proportional(TEXT_BODY)),
        (TextStyle::Button, FontId::proportional(TEXT_BUTTON)),
        (TextStyle::Monospace, FontId::monospace(TEXT_MONO)),
        (TextStyle::Heading, semibold(TEXT_HEADING)),
    ] {
        style.text_styles.insert(text_style, font);
    }

    let spacing = &mut style.spacing;
    spacing.item_spacing = egui::vec2(SPACE_S, SPACE_S);
    spacing.button_padding = egui::vec2(SPACE_M, SPACE_XS + 2.0);
    spacing.interact_size.y = 32.0;
    spacing.window_margin = Margin::same(SPACE_L as i8);
    spacing.menu_margin = Margin::same(SPACE_S as i8);
    spacing.indent = SPACE_L;
    spacing.icon_spacing = SPACE_S;

    let v = &mut style.visuals;
    v.panel_fill = p.panel;
    v.window_fill = p.surface;
    v.faint_bg_color = p.surface;
    v.extreme_bg_color = p.sunken;
    v.code.bg_color = p.sunken;
    v.text_edit_bg_color = Some(p.surface);
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.danger;
    v.weak_text_color = Some(p.muted);
    v.selection.bg_fill = tint(p.accent, 0.25);
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.text_cursor.stroke = Stroke::new(2.0, p.accent);
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(RADIUS_LG);
    v.menu_corner_radius = CornerRadius::same(RADIUS);
    let shadow_alpha = if v.dark_mode { 110 } else { 28 };
    v.window_shadow = Shadow {
        offset: [0, 8],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(shadow_alpha),
    };
    v.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(shadow_alpha / 2),
    };

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.panel;
    w.noninteractive.weak_bg_fill = p.panel;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    w.inactive.bg_fill = p.surface;
    w.inactive.weak_bg_fill = p.surface;
    w.inactive.bg_stroke = Stroke::new(1.0, p.border);
    w.inactive.fg_stroke = Stroke::new(1.0, p.text);
    w.hovered.bg_fill = p.hover;
    w.hovered.weak_bg_fill = p.hover;
    w.hovered.bg_stroke = Stroke::new(1.0, p.border_strong);
    w.hovered.fg_stroke = Stroke::new(1.5, p.text_strong);
    w.active.bg_fill = p.press;
    w.active.weak_bg_fill = p.press;
    w.active.bg_stroke = Stroke::new(1.0, p.accent);
    w.active.fg_stroke = Stroke::new(2.0, p.text_strong);
    w.open = w.hovered;
    for state in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        state.corner_radius = CornerRadius::same(RADIUS);
        state.expansion = 0.0;
    }
}

// ---- Shared pieces ------------------------------------------------------------------------

/// A small rounded label, e.g. a header or "Recommended".
pub fn chip(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(RADIUS)
        .inner_margin(Margin::symmetric(SPACE_S as i8, 2))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text)
                    .font(semibold(TEXT_SMALL))
                    .color(fg),
            )
        });
}

/// A neutral chip for headers.
pub fn neutral_chip(ui: &mut egui::Ui, text: &str) {
    let p = of(ui);
    chip(ui, text, p.text, p.press);
}

/// An accent chip, e.g. "Recommended".
pub fn accent_chip(ui: &mut egui::Ui, text: &str) {
    let p = of(ui);
    let fg = if ui.visuals().dark_mode {
        p.accent
    } else {
        pressed(p.accent)
    };
    chip(ui, text, fg, tint(p.accent, 0.16));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `**bold**` in a Markdown body is set in the SemiBold face, not just a brighter color;
    /// plain text and inline code keep their fonts.
    #[test]
    fn bold_markdown_uses_the_bold_face() {
        let ctx = egui::Context::default();
        install(&ctx);
        let mut cache = egui_commonmark::CommonMarkCache::default();
        let mut families = Vec::new();
        for _ in 0..2 {
            // The first frame loads the fonts.
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                egui_commonmark::CommonMarkViewer::new().show(
                    ui,
                    &mut cache,
                    "plain **strong** `code`",
                );
            });
            output.textures_delta.clear();
            families = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) => Some(text.galley.clone()),
                    _ => None,
                })
                .flat_map(|galley| {
                    galley
                        .job
                        .sections
                        .iter()
                        .map(|s| {
                            let range = s.byte_range.start.0..s.byte_range.end.0;
                            let text = galley.job.text[range].trim().to_owned();
                            (text, s.format.font_id.family.clone())
                        })
                        .collect::<Vec<_>>()
                })
                .filter(|(text, _)| !text.is_empty())
                .collect();
        }
        let family_of = |word: &str| {
            families
                .iter()
                .find(|(text, _)| text == word)
                .map(|(_, family)| family.clone())
                .unwrap_or_else(|| panic!("{word:?} not rendered; got {families:?}"))
        };
        assert_eq!(family_of("strong"), FontFamily::Name(MARKDOWN_BOLD.into()));
        assert_eq!(family_of("plain"), FontFamily::Proportional);
        assert_eq!(family_of("code"), FontFamily::Monospace);
    }

    /// Every button class lays out and paints in both themes, switching between frames.
    #[test]
    fn button_classes_render_in_both_themes() {
        let ctx = egui::Context::default();
        install(&ctx);
        for preference in [
            egui::ThemePreference::Light,
            egui::ThemePreference::Dark,
            egui::ThemePreference::Light,
        ] {
            ctx.set_theme(preference);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                egui::global_theme_preference_buttons(ui);
                for class in [PRIMARY, DANGER, GHOST, STEP, NAV] {
                    ui.add(egui::Button::new(class).with_class(class));
                }
                ui.add(
                    egui::Button::new("3")
                        .with_class(STEP)
                        .with_class(STEP_CURRENT),
                );
                ui.add(
                    egui::Button::new("2")
                        .with_class(STEP)
                        .with_class(STEP_DONE),
                );
                ui.add(egui::Button::new("nav").with_class(NAV).selected(true));
                ui.add(egui::Button::new("plain"));
            });
            // No renderer consumes the font atlas uploads here.
            output.textures_delta.clear();
        }
    }
}
