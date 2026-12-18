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

/// Corner radius of widgets: text fields, sidebar entries, key caps' containers.
pub const RADIUS: u8 = 10;
/// Corner radius of cards (Options, previews, review entries).
pub const RADIUS_CARD: u8 = 16;
/// Corner radius of the floating glass bars, windows and dialogs.
pub const RADIUS_LG: u8 = 22;
/// A capsule: egui clamps every corner radius to half the shape's height.
pub const RADIUS_PILL: u8 = u8::MAX;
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
pub const TEXT_TITLE: f32 = 21.0;
pub const TEXT_HEADING: f32 = 26.0;

/// The colors of one theme. Liquid Glass: the surfaces are translucent and float over a soft,
/// tinted backdrop, so most surface colors carry alpha.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    /// The backdrop's base color, behind everything.
    pub bg: Color32,
    /// The backdrop's two soft color glows (top left, bottom right).
    pub glow: [Color32; 2],
    /// The floating glass bars: header, footer and sidebar.
    pub panel: Color32,
    /// Dialogs, menus and tooltips: glass thick enough to read over anything.
    pub popover: Color32,
    /// Glass cards and inputs.
    pub surface: Color32,
    /// Preview and code blocks: glass with a darker tint.
    pub sunken: Color32,
    /// A hovered surface.
    pub hover: Color32,
    /// A pressed surface; also the fill of neutral chips.
    pub press: Color32,
    /// The hairline around glass.
    pub border: Color32,
    pub border_strong: Color32,
    /// The bright inner edge that makes glass catch the light.
    pub sheen: Color32,
    /// The soft shadow under floating glass.
    pub shadow: Color32,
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

/// A translucent color from straight (unmultiplied) channels and an alpha in 0..=255.
const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    const fn m(c: u8, a: u8) -> u8 {
        ((c as u16 * a as u16 + 127) / 255) as u8
    }
    Color32::from_rgba_premultiplied(m(r, a), m(g, a), m(b, a), a)
}

/// Dark glass: smoky translucent white over a deep blue-violet night backdrop, with the system
/// blue as accent.
pub const DARK: Palette = Palette {
    bg: Color32::from_rgb(0x0C, 0x0E, 0x16),
    glow: [rgba(0x46, 0x50, 0xE0, 0x90), rgba(0x10, 0x9C, 0xB4, 0x70)],
    panel: rgba(0x24, 0x28, 0x38, 0xA0),
    popover: rgba(0x24, 0x26, 0x30, 0xF4),
    surface: rgba(0xFF, 0xFF, 0xFF, 0x12),
    sunken: rgba(0x00, 0x00, 0x00, 0x48),
    hover: rgba(0xFF, 0xFF, 0xFF, 0x1E),
    press: rgba(0xFF, 0xFF, 0xFF, 0x2A),
    border: rgba(0xFF, 0xFF, 0xFF, 0x1C),
    border_strong: rgba(0xFF, 0xFF, 0xFF, 0x3A),
    sheen: rgba(0xFF, 0xFF, 0xFF, 0x2C),
    shadow: rgba(0x00, 0x00, 0x00, 0x70),
    text: Color32::from_rgb(0xEC, 0xEC, 0xF2),
    text_strong: Color32::WHITE,
    muted: Color32::from_rgb(0xA4, 0xA8, 0xB8),
    accent: Color32::from_rgb(0x0A, 0x84, 0xFF),
    on_accent: Color32::WHITE,
    success: Color32::from_rgb(0x30, 0xD1, 0x58),
    warn: Color32::from_rgb(0xFF, 0x9F, 0x0A),
    // Deeper than the system red so white labels stay legible at rest, hovered and pressed.
    danger: Color32::from_rgb(0xC8, 0x2E, 0x28),
    on_danger: Color32::WHITE,
};

/// Light glass: frosted white over a pale sky-and-lilac backdrop, with a deep system blue as
/// accent (white labels keep 4.5:1 on it).
pub const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xEC, 0xEF, 0xF6),
    glow: [rgba(0x9C, 0xC4, 0xFF, 0x90), rgba(0xE4, 0xC8, 0xF4, 0x90)],
    panel: rgba(0xFF, 0xFF, 0xFF, 0xA8),
    popover: rgba(0xF8, 0xF9, 0xFC, 0xF4),
    surface: rgba(0xFF, 0xFF, 0xFF, 0xB0),
    sunken: rgba(0x6A, 0x74, 0x90, 0x16),
    hover: rgba(0xFF, 0xFF, 0xFF, 0xE8),
    press: rgba(0x78, 0x78, 0x88, 0x26),
    border: rgba(0x3C, 0x46, 0x64, 0x1E),
    border_strong: rgba(0x3C, 0x46, 0x64, 0x40),
    sheen: rgba(0xFF, 0xFF, 0xFF, 0xD0),
    shadow: rgba(0x28, 0x34, 0x5A, 0x24),
    text: Color32::from_rgb(0x1D, 0x1D, 0x1F),
    text_strong: Color32::BLACK,
    muted: Color32::from_rgb(0x58, 0x5C, 0x68),
    accent: Color32::from_rgb(0x00, 0x66, 0xCC),
    on_accent: Color32::WHITE,
    success: Color32::from_rgb(0x1E, 0x7E, 0x34),
    // The system orange is too light for text; this keeps 4.5:1 on the glass.
    warn: Color32::from_rgb(0xB2, 0x50, 0x00),
    danger: Color32::from_rgb(0xC9, 0x25, 0x2C),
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

/// The main action of a view: a prominent, accent-tinted glass capsule.
pub const PRIMARY: &str = "primary";
/// A destructive confirmation: danger-tinted capsule.
pub const DANGER: &str = "danger";
/// A quiet action: no glass until hovered.
pub const GHOST: &str = "ghost";
/// A step bar capsule; combine with [`STEP_CURRENT`] or [`STEP_DONE`].
pub const STEP: &str = "step";
pub const STEP_CURRENT: &str = "step-current";
pub const STEP_DONE: &str = "step-done";
/// A full-width, left-aligned sidebar entry; selection via `Button::selected`.
pub const NAV: &str = "nav";
/// One segment of a [`glass_group`], e.g. the theme switcher; selection via
/// `Button::selected`, which lifts the segment out as a brighter capsule.
pub const SEGMENT: &str = "segment";

/// Computes the style of every button: classed buttons get the glass look, all others a plain
/// glass capsule on top of the tokenized visuals.
struct ButtonTheme;

impl StyleProvider<ButtonStyle> for ButtonTheme {
    fn style(&mut self, args: &StyleArgs<'_>) -> ButtonStyle {
        let mut style: ButtonStyle = StyleProvider::<ButtonStyle>::style(&mut DefaultStyle, args);
        let p = palette(args.style.visuals.dark_mode);
        let state = args.state;
        let selected = args.classes.has_class(&egui::Button::CLASS_SELECTED);

        // (fill, text, border, lifted) in the inactive state; hover and press shift the fill.
        // Lifted buttons float above the glass with a small shadow.
        let (fill, text, border, lifted) = if args.has_class(PRIMARY) {
            (p.accent, p.on_accent, Some(p.sheen), true)
        } else if args.has_class(DANGER) {
            (p.danger, p.on_danger, Some(p.sheen), true)
        } else if args.has_class(STEP_CURRENT) {
            (p.accent, p.on_accent, Some(p.sheen), true)
        } else if args.has_class(STEP_DONE) {
            (
                tint(p.success, 0.2),
                p.text_strong,
                Some(tint(p.success, 0.55)),
                false,
            )
        } else if args.has_class(STEP) {
            (p.surface, p.muted, Some(p.border), false)
        } else if args.has_class(NAV) {
            let fill = if selected {
                tint(p.accent, 0.16)
            } else {
                Color32::TRANSPARENT
            };
            (fill, p.text, None, false)
        } else if args.has_class(SEGMENT) {
            if selected {
                (p.hover, p.text_strong, Some(p.border), true)
            } else {
                (Color32::TRANSPARENT, p.muted, None, false)
            }
        } else if args.has_class(GHOST) {
            (Color32::TRANSPARENT, p.muted, None, false)
        } else {
            // A plain button keeps egui's frame logic (menus hide it until hovered), drawn from
            // the glass widget visuals, and becomes a capsule.
            style.atom_layout.frame.corner_radius = CornerRadius::same(RADIUS_PILL);
            return style;
        };

        let transparent = fill == Color32::TRANSPARENT;
        let (fill, text) = match state {
            WidgetState::Hovered if transparent => (p.hover, p.text_strong),
            WidgetState::Active if transparent => (p.press, p.text_strong),
            WidgetState::Hovered if fill == p.surface => (p.hover, p.text_strong),
            WidgetState::Active if fill == p.surface => (p.press, p.text_strong),
            WidgetState::Hovered => (hovered(fill), text),
            WidgetState::Active => (pressed(fill), text),
            WidgetState::Inactive | WidgetState::Noninteractive => (fill, text),
        };
        let border = border.map_or(Stroke::NONE, |c| Stroke::new(1.0, c));
        let radius = if args.has_class(NAV) {
            RADIUS
        } else {
            RADIUS_PILL
        };

        let layout = &mut style.atom_layout;
        let mut frame = Frame::new()
            .fill(fill)
            .corner_radius(radius)
            .inner_margin(layout.frame.inner_margin)
            .apply_stroke_and_expansion_without_layout_shift(border, 0.0);
        if lifted && state != WidgetState::Active {
            frame = frame.shadow(Shadow {
                offset: [0, 2],
                blur: 8,
                spread: 0,
                color: p.shadow,
            });
        }
        layout.frame = frame;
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
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = p.popover;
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
    v.window_stroke = Stroke::new(1.0, p.sheen);
    v.window_corner_radius = CornerRadius::same(RADIUS_LG);
    v.menu_corner_radius = CornerRadius::same(RADIUS + 4);
    let shadow_alpha = if v.dark_mode { 140 } else { 48 };
    v.window_shadow = Shadow {
        offset: [0, 16],
        blur: 44,
        spread: 0,
        color: Color32::from_black_alpha(shadow_alpha),
    };
    v.popup_shadow = Shadow {
        offset: [0, 6],
        blur: 18,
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

// ---- Glass surfaces -----------------------------------------------------------------------

/// Paints the backdrop the glass floats over: the base color with two soft color glows. egui
/// has no backdrop blur, so the glass gets its depth from this tinted light showing through.
pub fn paint_backdrop(painter: &egui::Painter, rect: egui::Rect, p: &Palette) {
    painter.rect_filled(rect, 0.0, p.bg);
    let reach = rect.width().max(rect.height());
    let mut mesh = egui::Mesh::default();
    radial_glow(
        &mut mesh,
        rect.left_top() + egui::vec2(rect.width() * 0.12, rect.height() * 0.05),
        reach * 0.75,
        p.glow[0],
    );
    radial_glow(
        &mut mesh,
        rect.right_bottom() - egui::vec2(rect.width() * 0.08, rect.height() * 0.1),
        reach * 0.65,
        p.glow[1],
    );
    painter.add(mesh);
}

/// A soft radial glow: `color` in the center, fading out smoothly towards `radius`.
fn radial_glow(mesh: &mut egui::Mesh, center: egui::Pos2, radius: f32, color: Color32) {
    const SEGMENTS: u32 = 72;
    // (fraction of the radius, strength): an eased falloff instead of a hard cone.
    const RINGS: [(f32, f32); 6] = [
        (0.0, 1.0),
        (0.2, 0.86),
        (0.4, 0.6),
        (0.6, 0.32),
        (0.8, 0.11),
        (1.0, 0.0),
    ];
    let base = mesh.vertices.len() as u32;
    for (fraction, strength) in RINGS {
        for i in 0..SEGMENTS {
            let angle = i as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            let pos = center + radius * fraction * egui::vec2(angle.cos(), angle.sin());
            mesh.colored_vertex(pos, color.gamma_multiply(strength));
        }
    }
    for ring in 0..RINGS.len() as u32 - 1 {
        for i in 0..SEGMENTS {
            let j = (i + 1) % SEGMENTS;
            let (a, b) = (base + ring * SEGMENTS + i, base + ring * SEGMENTS + j);
            let (c, d) = (a + SEGMENTS, b + SEGMENTS);
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(b, d, c);
        }
    }
}

/// A floating glass bar (header, footer, sidebar): translucent, with a bright rim and a soft
/// shadow. Its `outer_margin` keeps it off the window edges and must leave room for the shadow,
/// which panels clip.
pub fn glass_bar(p: &Palette, outer_margin: Margin) -> Frame {
    Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.sheen))
        .corner_radius(RADIUS_LG)
        .outer_margin(outer_margin)
        .shadow(Shadow {
            offset: [0, 2],
            blur: 10,
            spread: 0,
            color: p.shadow,
        })
}

/// A glass card with `fill` and `stroke`, lifted by a soft shadow.
pub fn card(p: &Palette, fill: Color32, stroke: Stroke) -> Frame {
    Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(RADIUS_CARD)
        .inner_margin(SPACE_M + 2.0)
        .shadow(Shadow {
            offset: [0, 3],
            blur: 12,
            spread: 0,
            color: p.shadow.gamma_multiply(0.6),
        })
}

/// Controls grouped on one glass capsule, e.g. the theme switcher's [`SEGMENT`]s.
pub fn glass_group<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let p = of(ui);
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.sheen))
        .corner_radius(RADIUS_PILL)
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            add_contents(ui)
        })
        .inner
}

// ---- Shared pieces ------------------------------------------------------------------------

/// A small capsule label, e.g. a header or "Recommended".
pub fn chip(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(RADIUS_PILL)
        .inner_margin(Margin::symmetric(SPACE_S as i8 + 2, 2))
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
        hovered(p.accent)
    } else {
        p.accent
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
                for class in [PRIMARY, DANGER, GHOST, STEP, NAV, SEGMENT] {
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
