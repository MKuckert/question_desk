use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontFamily, FontId, Frame, Margin, Shadow,
    Stroke, Style, TextStyle, Theme, Vec2,
    class::HasClasses as _,
    epaint::text::{FontInsert, FontPriority, InsertFontFamily},
    theme::{DefaultStyle, StyleProvider},
    vec2,
    widget_style::{ButtonStyle, StyleArgs, WidgetState},
};
use egui_commonmark_backend::misc::BOLD_FAMILY;
use egui_extras::loaders::svg_loader::SvgLoader;

pub const RADIUS: u8 = 4;
pub const RADIUS_LG: u8 = 8;
pub const RADIUS_MARK: u8 = 5;
pub const BORDER: f32 = 1.0;
pub const BORDER_THICK: f32 = 1.5;
pub const SPACE_XXS: f32 = 2.0;
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_S: f32 = 8.0;
pub const SPACE_M: f32 = 12.0;
pub const SPACE_L: f32 = 16.0;

pub const TEXT_SMALL: f32 = 12.0;
pub const TEXT_BODY: f32 = 15.0;
pub const TEXT_BUTTON: f32 = 14.0;
pub const TEXT_MONO: f32 = 13.0;
pub const TEXT_TITLE: f32 = 20.0;
pub const TEXT_HEADING: f32 = 24.0;

pub const ICON_SMALL: f32 = 14.0;
pub const ICON: f32 = 16.0;
pub const ICON_OUTCOME: f32 = 18.0;
pub const ICON_LOGO: f32 = 20.0;
pub const ICON_EMPTY: f32 = 40.0;
pub const SELECTION_MARK: f32 = 20.0;
pub const SELECTION_DOT_RADIUS: f32 = 4.0;
pub const KEY_BADGE_PADDING: i8 = 6;

pub const WINDOW: [f32; 2] = [1100.0, 800.0];
pub const WINDOW_MIN: [f32; 2] = [520.0, 400.0];
pub const PAGE_WIDTH: f32 = 960.0;
pub const WIDE_LAYOUT: f32 = 720.0;
pub const SIDEBAR: f32 = 260.0;
pub const SIDEBAR_MIN: f32 = 200.0;
pub const HISTORY_HEADER: f32 = 36.0;
pub const DIALOG_WIDTH: f32 = 420.0;
pub const SETTINGS_WIDTH: f32 = 440.0;
pub const PORT_FIELD: f32 = 96.0;
pub const COPY_BUTTON_MIN: Vec2 = vec2(64.0, 0.0);
pub const DAYS_FIELD: f32 = 56.0;
pub const FOOTER_BUTTON_MIN: Vec2 = vec2(112.0, 0.0);
pub const STEP_MIN: Vec2 = vec2(32.0, 28.0);
pub const STEP_HIT_HEIGHT: f32 = 3.0;
pub const BODY_MIN_HEIGHT: f32 = 120.0;
pub const PREVIEW_MAX_HEIGHT: f32 = 420.0;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub surface: Color32,
    pub sunken: Color32,
    pub hover: Color32,
    pub press: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub text_strong: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub success: Color32,
    pub warn: Color32,
    pub danger: Color32,
    pub on_danger: Color32,
}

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
    danger: Color32::from_rgb(0x98, 0x2B, 0x27),
    on_danger: Color32::WHITE,
};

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
    warn: Color32::from_rgb(0xAE, 0x50, 0x00),
    danger: Color32::from_rgb(0xAA, 0x00, 0x0E),
    on_danger: Color32::WHITE,
};

pub fn palette(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}

pub fn of(ui: &egui::Ui) -> &'static Palette {
    palette(ui.visuals().dark_mode)
}

pub fn hovered(color: Color32) -> Color32 {
    color.gamma_multiply(1.4)
}

/// Scales only the color channels; `gamma_multiply` would also make the fill translucent, which
/// turns it lighter on a light background.
pub fn pressed(color: Color32) -> Color32 {
    let [r, g, b, a] = color.to_array();
    let f = |c: u8| (c as f32 * 0.7).round() as u8;
    Color32::from_rgba_premultiplied(f(r), f(g), f(b), a)
}

pub fn tint(color: Color32, amount: f32) -> Color32 {
    color.gamma_multiply(amount)
}

pub fn filter_hit(p: &Palette) -> Color32 {
    tint(p.accent, 0.27)
}

/// egui's `strong()` only changes the color.
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

const SEMIBOLD: &str = "noto-sans-semibold";

pub const PRIMARY: &str = "primary";
pub const DANGER: &str = "danger";
pub const GHOST: &str = "ghost";
pub const STEP: &str = "step";
pub const STEP_CURRENT: &str = "step-current";
pub const STEP_DONE: &str = "step-done";
pub const NAV: &str = "nav";

struct ButtonTheme;

impl StyleProvider<ButtonStyle> for ButtonTheme {
    fn style(&mut self, args: &StyleArgs<'_>) -> ButtonStyle {
        let mut style: ButtonStyle = StyleProvider::<ButtonStyle>::style(&mut DefaultStyle, args);
        let p = palette(args.style.visuals.dark_mode);
        let state = args.state;
        let selected = args.classes.has_class(&egui::Button::CLASS_SELECTED);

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
        let border = border.map_or(Stroke::NONE, |c| Stroke::new(BORDER, c));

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

pub fn install(ctx: &egui::Context) {
    install_icon_loader(ctx);
    install_fonts(ctx);
    ctx.style_mut_of(Theme::Dark, |style| apply(style, &DARK));
    ctx.style_mut_of(Theme::Light, |style| apply(style, &LIGHT));
    ctx.add_widget_theme::<ButtonStyle>(ButtonTheme);
}

/// Not `egui_extras::install_image_loaders`: it would also install a file or HTTP loader as soon as
/// any crate enables that feature, and Agents choose the image sources in a `body`.
fn install_icon_loader(ctx: &egui::Context) {
    if !ctx.is_loader_installed(SvgLoader::ID) {
        ctx.add_image_loader(Arc::new(SvgLoader::default()));
    }
}

fn install_fonts(ctx: &egui::Context) {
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
            InsertFontFamily {
                family: FontFamily::Name(BOLD_FAMILY.into()),
                priority: FontPriority::Highest,
            },
        ],
    ));
}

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
    style.url_in_tooltip = true;

    let spacing = &mut style.spacing;
    spacing.item_spacing = egui::vec2(SPACE_S, SPACE_S);
    spacing.button_padding = egui::vec2(SPACE_M, SPACE_XS + SPACE_XXS);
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
    v.selection.stroke = Stroke::new(BORDER, p.accent);
    v.text_cursor.stroke = Stroke::new(2.0, p.accent);
    v.window_stroke = Stroke::new(BORDER, p.border);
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
    w.noninteractive.bg_stroke = Stroke::new(BORDER, p.border);
    w.noninteractive.fg_stroke = Stroke::new(BORDER, p.text);
    w.inactive.bg_fill = p.surface;
    w.inactive.weak_bg_fill = p.surface;
    w.inactive.bg_stroke = Stroke::new(BORDER, p.border);
    w.inactive.fg_stroke = Stroke::new(BORDER, p.text);
    w.hovered.bg_fill = p.hover;
    w.hovered.weak_bg_fill = p.hover;
    w.hovered.bg_stroke = Stroke::new(BORDER, p.border_strong);
    w.hovered.fg_stroke = Stroke::new(1.5, p.text_strong);
    w.active.bg_fill = p.press;
    w.active.weak_bg_fill = p.press;
    w.active.bg_stroke = Stroke::new(BORDER, p.accent);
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

pub fn chip(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    let text = egui::RichText::new(text)
        .font(semibold(TEXT_SMALL))
        .color(fg);
    chip_with(ui, text, bg);
}

pub fn chip_with(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>, bg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(RADIUS)
        .inner_margin(Margin::symmetric(SPACE_S as i8, SPACE_XXS as i8))
        .show(ui, |ui| ui.label(text));
}

pub fn neutral_chip(ui: &mut egui::Ui, text: &str) {
    let p = of(ui);
    chip(ui, text, p.text, p.press);
}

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
        assert_eq!(family_of("strong"), FontFamily::Name(BOLD_FAMILY.into()));
        assert_eq!(family_of("plain"), FontFamily::Proportional);
        assert_eq!(family_of("code"), FontFamily::Monospace);
    }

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

    /// WCAG 2 contrast ratio of two opaque colors.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let luminance = |c: Color32| {
            let [r, g, b, _] = egui::Rgba::from(c).to_array();
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn labels_on_danger_warn_and_muted_text_are_readable() {
        const READABLE: f32 = 4.5;
        for p in [DARK, LIGHT] {
            for fill in [p.danger, hovered(p.danger), pressed(p.danger)] {
                assert!(contrast(p.on_danger, fill) >= READABLE, "{fill:?}");
            }
            assert!(contrast(p.warn, p.bg) >= READABLE);
            assert!(contrast(p.warn, p.sunken) >= READABLE);
            assert!(contrast(p.on_accent, p.warn) >= READABLE);
            assert!(contrast(p.muted, p.panel) >= READABLE);
        }
    }

    #[test]
    fn a_filter_hit_is_readable_on_every_background() {
        const READABLE: f32 = 4.5;
        for p in [DARK, LIGHT] {
            for bg in [p.bg, p.surface, p.sunken, p.press] {
                let hit = bg.blend(filter_hit(&p));
                assert!(contrast(p.text, hit) >= READABLE, "{bg:?}");
            }
            for bg in [p.surface, p.sunken] {
                let link = bg.blend(filter_hit(&p));
                assert!(contrast(p.accent, link) >= READABLE, "a link on {bg:?}");
            }
        }
    }

    #[test]
    fn a_pressed_fill_stays_opaque() {
        for color in [LIGHT.accent, LIGHT.danger, DARK.accent, DARK.danger] {
            assert_eq!(pressed(color).a(), u8::MAX);
        }
    }
}
