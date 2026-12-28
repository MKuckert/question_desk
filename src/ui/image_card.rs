//! How an image in a `body` is drawn: as a card, until the app has loaded it (ADR 0009).

use std::collections::HashMap;

use eframe::egui::{self, RichText, TextStyle, load::SizedTexture};

use super::{image_source::is_loadable, visible_source::unambiguous_source};

#[derive(Debug, Clone, Default)]
pub enum ImageState {
    #[default]
    NotLoaded,
    Loading,
    /// The reason is shown as it is, so untrusted text in it has to be escaped.
    Failed(String),
    Loaded(SizedTexture),
}

#[derive(Clone, Default)]
struct ShownImages {
    states: HashMap<String, ImageState>,
    tapped: Option<String>,
}

/// Runs `show`, in which [`draw_image`] draws the images as `states` says, by source. Also returns
/// the source whose button was tapped.
pub fn with_images<R>(
    ui: &mut egui::Ui,
    states: HashMap<String, ImageState>,
    show: impl FnOnce(&mut egui::Ui) -> R,
) -> (R, Option<String>) {
    let images = ShownImages {
        states,
        tapped: None,
    };
    ui.data_mut(|data| data.insert_temp(egui::Id::NULL, images));
    let shown = show(ui);
    let images = ui.data_mut(|data| data.remove_temp::<ShownImages>(egui::Id::NULL));
    (shown, images.and_then(|images| images.tapped))
}

/// An [`egui_commonmark_backend::RenderImageFn`].
pub fn draw_image(ui: &mut egui::Ui, source: &str, alt: &str) -> (egui::Rect, bool) {
    let state = ui.data_mut(|data| {
        let images = data.get_temp_mut_or_default::<ShownImages>(egui::Id::NULL);
        images.states.get(source).cloned().unwrap_or_default()
    });
    let rect = match &state {
        ImageState::Loaded(texture) => loaded_image(ui, source, alt, *texture),
        _ => image_placeholder(ui, source, alt, &state),
    };
    (rect, matches!(state, ImageState::Loading))
}

const TABLE_IMAGE_WIDTH: f32 = 280.0;
const PLACEHOLDER_SPACING: f32 = 2.0;
const PLACEHOLDER_BUTTON_GAP: f32 = 6.0;

fn rect_on_own_line_or_in_table_row(ui: &mut egui::Ui, height: f32) -> egui::Rect {
    let mut rect = ui.available_rect_before_wrap();
    if in_table(ui) {
        // The grid centers a cell of one line in its row, and egui lets taller content grow
        // downwards from there, into the next row.
        rect.min.y = (ui.max_rect().center().y - height / 2.0).round();
    } else if rect.left() > ui.max_rect().left() {
        ui.end_row();
        rect = ui.available_rect_before_wrap();
    }
    rect
}

/// Table cells don't wrap, and offer the width their column had in the last frame: nothing at
/// first, and more in every frame if two images in a cell both used it.
fn in_table(ui: &egui::Ui) -> bool {
    !ui.layout().main_wrap()
}

fn loaded_image(ui: &mut egui::Ui, source: &str, alt: &str, texture: SizedTexture) -> egui::Rect {
    let in_table = in_table(ui);
    let max_width = if in_table {
        TABLE_IMAGE_WIDTH
    } else {
        ui.max_rect().width()
    };
    let size = texture.size * (max_width / texture.size.x).min(1.0);
    let rect = rect_on_own_line_or_in_table_row(ui, size.y);
    let layout = egui::Layout::top_down(egui::Align::LEFT);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(layout), |ui| {
        if !in_table {
            ui.set_min_width(max_width);
        }
        ui.add(
            egui::Image::from_texture(texture)
                .fit_to_exact_size(size)
                .alt_text(alt),
        )
        .on_hover_ui(|ui| {
            if !alt.trim().is_empty() {
                ui.label(alt);
            }
            ui.monospace(unambiguous_source(source));
        })
        .rect
    })
    .inner
}

fn image_placeholder(ui: &mut egui::Ui, source: &str, alt: &str, state: &ImageState) -> egui::Rect {
    let frame = egui::Frame::group(ui.style()).fill(ui.visuals().extreme_bg_color);
    let width = if in_table(ui) {
        TABLE_IMAGE_WIDTH
    } else {
        (ui.available_width() - frame.total_margin().sum().x).max(0.0)
    };

    let loading = matches!(state, ImageState::Loading);
    let title = if loading {
        "Loading image…"
    } else {
        "Image not loaded"
    };
    let mut lines: Vec<egui::WidgetText> = vec![RichText::new(title).small().weak().into()];
    if !alt.trim().is_empty() {
        lines.push(alt.into());
    }
    lines.push(RichText::new(unambiguous_source(source)).monospace().into());
    if let ImageState::Failed(reason) = state {
        let color = ui.visuals().warn_fg_color;
        lines.push(RichText::new(reason).color(color).into());
    }
    let has_button = is_loadable(source);
    let wrap = Some(egui::TextWrapMode::Wrap);
    let lines: Vec<_> = lines
        .into_iter()
        .map(|line| line.into_galley(ui, wrap, width, TextStyle::Body))
        .collect();

    let mut height = lines.iter().map(|line| line.size().y).sum::<f32>()
        + PLACEHOLDER_SPACING * (lines.len() - 1) as f32
        + frame.total_margin().sum().y;
    if has_button {
        let text = ui.text_style_height(&TextStyle::Button);
        height += PLACEHOLDER_BUTTON_GAP
            + (text + 2.0 * ui.spacing().button_padding.y).max(ui.spacing().interact_size.y);
    }
    let rect = rect_on_own_line_or_in_table_row(ui, height);

    let layout = egui::Layout::top_down(egui::Align::LEFT);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(layout), |ui| {
        frame.show(ui, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = PLACEHOLDER_SPACING;
            for line in lines {
                ui.label(line);
            }
            if has_button {
                ui.add_space(PLACEHOLDER_BUTTON_GAP - PLACEHOLDER_SPACING);
                let button = egui::Button::new("Load image");
                if ui.add_enabled(!loading, button).clicked() {
                    ui.data_mut(|data| {
                        let images = data.get_temp_mut_or_default::<ShownImages>(egui::Id::NULL);
                        images.tapped = Some(source.to_owned());
                    });
                }
            }
        });
    })
    .response
    .rect
}
