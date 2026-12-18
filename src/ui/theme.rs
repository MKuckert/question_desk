//! The slashwhy look: design tokens, fonts, both egui themes and the class-based button theme.
//!
//! Every color, radius and spacing the window uses comes from here. Light and dark share the
//! tokens and differ only in their [`Palette`]. The palettes follow the slashwhy brand: Black Ink
//! and white surfaces with grays for hierarchy (about 60/30), and Grapefruit as the one
//! interaction color (at most about 10%). Ultra Violet carries warnings, Azure Green success and
//! Yale Blue information. Text colors are the brand's WCAG-checked web values, not the raw hex.
//! Dark mode is the brand's primary style.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontFamily, FontId, Frame, Margin, Shadow,
    Stroke, Style, TextStyle, Theme,
    class::HasClasses as _,
    epaint::text::{FontInsert, FontPriority, InsertFontFamily},
    theme::{DefaultStyle, StyleProvider},
    widget_style::{ButtonStyle, StyleArgs, WidgetState},
};

// ---- Tokens -------------------------------------------------------------------------------

/// Corner radius of widgets, cards and chips' container frames: crisp, like the brand's
/// square and triangle shapes and its 2 px icon radius.
pub const RADIUS: u8 = 2;
/// Corner radius of windows and dialogs.
pub const RADIUS_LG: u8 = 4;
/// Spacing scale on the brand's 8 px base (1, 2, 3 × 8), with a half step for tight groups.
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_S: f32 = 8.0;
pub const SPACE_M: f32 = 16.0;
pub const SPACE_L: f32 = 24.0;

/// Text sizes, after the brand's type ladder (UI text 15, H5 24, H4 32).
pub const TEXT_SMALL: f32 = 12.0;
pub const TEXT_BODY: f32 = 15.0;
pub const TEXT_BUTTON: f32 = 14.0;
pub const TEXT_MONO: f32 = 13.0;
pub const TEXT_TITLE: f32 = 22.0;
pub const TEXT_HEADING: f32 = 28.0;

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
    /// A pressed surface, and the selected sidebar entry.
    pub press: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub text_strong: Color32,
    pub muted: Color32,
    /// Grapefruit: the main action, the selected Option, new rounds. Safe as text.
    pub accent: Color32,
    /// The accent fill of a hovered and a pressed main action; `on_accent` keeps 4.5:1 on both.
    pub accent_hover: Color32,
    pub accent_press: Color32,
    /// Text and icons on an accent, warning or info fill.
    pub on_accent: Color32,
    /// Yale Blue: informational highlights such as "Recommended".
    pub info: Color32,
    /// Azure Green.
    pub success: Color32,
    /// Ultra Violet: the brand has no amber.
    pub warn: Color32,
    /// Deep Grapefruit: destructive confirmations.
    pub danger: Color32,
    pub danger_hover: Color32,
    pub danger_press: Color32,
    pub on_danger: Color32,
}

/// The brand's primary style: Black Ink, white headings, light gray body text.
pub const DARK: Palette = Palette {
    bg: Color32::from_rgb(0x14, 0x14, 0x14),           // Black Ink
    panel: Color32::from_rgb(0x19, 0x19, 0x19),        // sidebar
    surface: Color32::from_rgb(0x1C, 0x1C, 0x1C),      // elevated
    sunken: Color32::from_rgb(0x14, 0x14, 0x14),       // Black Ink
    hover: Color32::from_rgb(0x28, 0x28, 0x28),        // Dark Gray
    press: Color32::from_rgb(0x30, 0x30, 0x30),        // between Dark and Muted Gray
    border: Color32::from_rgb(0x28, 0x28, 0x28),       // Dark Gray
    border_strong: Color32::from_rgb(0x52, 0x52, 0x52), // Muted Gray
    text: Color32::from_rgb(0xD7, 0xD7, 0xD7),         // Light Gray
    text_strong: Color32::WHITE,
    muted: Color32::from_rgb(0x99, 0x99, 0x99), // Mid Gray
    accent: Color32::from_rgb(0xEA, 0x42, 0x5B), // Grapefruit 100
    accent_hover: Color32::from_rgb(0xFF, 0x85, 0x98), // Grapefruit Shade
    accent_press: Color32::from_rgb(0xEA, 0x7A, 0x8B), // Mid Skin
    // Black Ink on Grapefruit is 4.8:1; white would be 3.9:1.
    on_accent: Color32::from_rgb(0x14, 0x14, 0x14),
    info: Color32::from_rgb(0x40, 0x8A, 0xF5),
    success: Color32::from_rgb(0x00, 0xEA, 0xBD), // Azure Green 100
    warn: Color32::from_rgb(0xBD, 0x59, 0xF8),
    danger: Color32::from_rgb(0xB7, 0x34, 0x50),       // Grapefruit 300
    danger_hover: Color32::from_rgb(0xD6, 0x3C, 0x53), // Grapefruit 200
    danger_press: Color32::from_rgb(0x7A, 0x22, 0x37), // Grapefruit 400
    on_danger: Color32::WHITE,
};

/// The brand's secondary style: white surfaces, Black Ink headings.
pub const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    panel: Color32::from_rgb(0xF4, 0xF4, 0xF4), // Haze
    surface: Color32::WHITE,
    sunken: Color32::from_rgb(0xF4, 0xF4, 0xF4), // Haze
    hover: Color32::from_rgb(0xEB, 0xEB, 0xEB),  // between Haze and Light Gray
    press: Color32::from_rgb(0xE1, 0xE1, 0xE1),
    border: Color32::from_rgb(0xD7, 0xD7, 0xD7), // Light Gray
    border_strong: Color32::from_rgb(0x99, 0x99, 0x99), // Mid Gray
    text: Color32::from_rgb(0x28, 0x28, 0x28),   // Dark Gray
    text_strong: Color32::from_rgb(0x14, 0x14, 0x14), // Black Ink
    muted: Color32::from_rgb(0x6B, 0x6B, 0x6B),
    accent: Color32::from_rgb(0xB7, 0x34, 0x50), // Grapefruit 300, AA as text on white
    accent_hover: Color32::from_rgb(0xD6, 0x3C, 0x53), // Grapefruit 200
    accent_press: Color32::from_rgb(0x7A, 0x22, 0x37), // Grapefruit 400
    on_accent: Color32::WHITE,
    info: Color32::from_rgb(0x00, 0x52, 0xD6), // Yale Blue 200
    success: Color32::from_rgb(0x00, 0x7A, 0x6E), // Azure Green 400
    warn: Color32::from_rgb(0x99, 0x00, 0xF4),  // Ultra Violet 100
    danger: Color32::from_rgb(0xB7, 0x34, 0x50), // Grapefruit 300
    danger_hover: Color32::from_rgb(0xD6, 0x3C, 0x53),
    danger_press: Color32::from_rgb(0x7A, 0x22, 0x37),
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
            // Inverted neutral: the step bar is navigation, Grapefruit stays with the main action.
            (p.text_strong, p.bg, None)
        } else if args.has_class(STEP_DONE) {
            (p.press, p.text_strong, Some(p.border_strong))
        } else if args.has_class(STEP) {
            (Color32::TRANSPARENT, p.muted, Some(p.border))
        } else if args.has_class(NAV) {
            let fill = if selected {
                p.press
            } else {
                Color32::TRANSPARENT
            };
            let text = if selected { p.text_strong } else { p.text };
            (fill, text, None)
        } else if args.has_class(GHOST) {
            (Color32::TRANSPARENT, p.muted, None)
        } else {
            return style;
        };

        let transparent = fill == Color32::TRANSPARENT;
        let (fill, text) = match state {
            WidgetState::Hovered if transparent => (p.hover, p.text_strong),
            WidgetState::Active if transparent => (p.press, p.text_strong),
            // Brand steps, not computed shades, so the label keeps its contrast.
            WidgetState::Hovered if fill == p.accent => (p.accent_hover, text),
            WidgetState::Active if fill == p.accent => (p.accent_press, text),
            WidgetState::Hovered if fill == p.danger => (p.danger_hover, text),
            WidgetState::Active if fill == p.danger => (p.danger_press, text),
            WidgetState::Hovered if fill == p.press => (p.hover, text),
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
    let shadow_alpha = if v.dark_mode { 120 } else { 20 };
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

/// An info chip, e.g. "Recommended": Yale Blue, so Grapefruit stays with the selection.
pub fn info_chip(ui: &mut egui::Ui, text: &str) {
    let p = of(ui);
    chip(ui, text, p.info, tint(p.info, 0.14));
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
