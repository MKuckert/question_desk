//! The Question Desk window: renders the `desk` read model and dispatches user intents.

mod grapheme;
mod header;
mod icons;
#[cfg(target_os = "macos")]
mod macos_text_input;
mod theme;
mod time;

use std::{
    net::IpAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::SystemTime,
};

use eframe::egui::{
    self, Color32, FontId, Frame, Key, KeyboardShortcut, Margin, Modifiers, RichText, ScrollArea,
    Sense, Stroke, TextEdit, class::HasClasses as _,
};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

use crate::{
    config::{self, Config},
    desk::{
        Desk, DeskEvent, FinishedView, HistoryEntry, OptionView, QuestionState, QuestionView,
        RedeliveryView, RoundSummary, RoundView, SessionView, Step, StorageSettings,
    },
    format::Outcome,
    server::{DEFAULT_HOST, DEFAULT_PORT, ServerControl},
};
use grapheme::GraphemeText;
use icons::{button_icon, icon};
use theme::{SPACE_L, SPACE_M, SPACE_S, SPACE_XS};

const ZOOM_KEY: &str = "zoom_factor";
/// Expands and collapses the History section.
const HISTORY_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);
/// Focuses the filter field.
const FILTER_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::F);
/// Below this width of the page the preview panel moves under the Options.
const WIDE_LAYOUT: f32 = 720.0;
/// The widest the page content gets.
const PAGE_WIDTH: f32 = 960.0;

/// Starts the MCP server with `config`, then the window, and blocks until it is closed. If
/// the config could not be loaded, the server stays off until the user saves the settings.
pub fn run(
    desk: Desk,
    mut server: ServerControl,
    config: Result<Config, String>,
) -> eframe::Result {
    let (config, status) = match config {
        Ok(config) => {
            let status = server_status(server.restart(config.server_settings()));
            (config, status)
        }
        Err(e) => {
            log::error!("{e}");
            (
                Config::default(),
                format!("The settings could not be read: {e}"),
            )
        }
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 800.0])
            .with_min_inner_size([520.0, 400.0])
            .with_title("Question Desk")
            .with_icon(
                // Rendered from `assets/app-icon/icon.svg` with `resvg -w 512`.
                eframe::icon_data::from_png_bytes(include_bytes!("../../assets/app-icon/icon.png"))
                    .expect("bundled app icon is a valid PNG"),
            ),
        ..Default::default()
    };
    eframe::run_native(
        "question-desk",
        options,
        Box::new(move |cc| {
            #[cfg(target_os = "macos")]
            macos_text_input::install(&cc.egui_ctx);
            let zoom = cc
                .storage
                .and_then(|s| s.get_string(ZOOM_KEY))
                .and_then(|z| z.parse::<f32>().ok())
                .unwrap_or(1.0);
            cc.egui_ctx.set_zoom_factor(zoom);
            theme::install(&cc.egui_ctx);

            let attention = Arc::new(AtomicBool::new(false));
            let ctx = cc.egui_ctx.clone();
            let flag = attention.clone();
            desk.on_change(move |event| {
                if event == DeskEvent::RoundOpened {
                    flag.store(true, Ordering::Relaxed);
                }
                ctx.request_repaint();
            });
            Ok(Box::new(App {
                desk,
                server,
                storage: config.storage(),
                config,
                status,
                attention,
                restore_window_level: false,
                sidebar_open: true,
                history_open: false,
                history_header_height: 36.0,
                filter: String::new(),
                export: None,
                notice: None,
                dialog: None,
                settings: None,
                closing: false,
                hovered_option: None,
                note_focus: None,
                markdown: CommonMarkCache::default(),
                zoom: None,
            }))
        }),
    )
}

/// The Option card under the mouse: Ticket, Question index, Option index.
#[derive(Debug, Clone, PartialEq, Eq)]
struct HoveredOption {
    ticket: String,
    question: usize,
    option: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoteFocus {
    Enter,
    Leave,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Dialog {
    Cancel,
    SubmitUnanswered,
    Close,
    /// Quit although this many rounds could not be written to disk?
    CloseUnsaved(usize),
    /// Delete the round with this id.
    DeleteRound(String),
    /// Delete every round of the Agent Session with this label.
    DeleteSession(String),
    ClearHistory,
    /// Save the settings form although its retention deletes finished rounds.
    SavePruning(u32),
}

struct App {
    desk: Desk,
    server: ServerControl,
    /// The settings the server runs with.
    config: Config,
    /// The storage settings the desk runs with: read at startup, applied by a restart.
    storage: StorageSettings,
    /// Shown in the empty state: the MCP URL or why the server is not running.
    status: String,
    /// Set by the desk when a new round arrives.
    attention: Arc<AtomicBool>,
    /// The window was raised above others last frame and must go back to normal.
    restore_window_level: bool,
    sidebar_open: bool,
    /// The History section is expanded; collapsed, only its header shows at the bottom.
    history_open: bool,
    /// The History header's height last frame, separator included: reserved below the
    /// open rounds so the header never runs into the window edge.
    history_header_height: f32,
    /// The sidebar's filter query, as typed.
    filter: String,
    /// The id of the round to export after this frame.
    export: Option<String>,
    /// A message for the user, e.g. why an export failed, shown until dismissed.
    notice: Option<String>,
    dialog: Option<Dialog>,
    /// The open settings dialog.
    settings: Option<SettingsForm>,
    /// The user confirmed closing; let the next close request through.
    closing: bool,
    /// The Option card under the mouse, for the preview panel.
    hovered_option: Option<HoveredOption>,
    /// Focus change for the Note field, decided before egui handles Tab/Esc itself.
    note_focus: Option<NoteFocus>,
    markdown: CommonMarkCache,
    /// Last seen zoom factor (`Cmd +/-`), saved with the window size.
    zoom: Option<f32>,
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        #[cfg(target_os = "macos")]
        raw_input.events.extend(
            macos_text_input::take_pending()
                .into_iter()
                .map(egui::Event::Text),
        );
        self.take_note_keys(ctx, raw_input);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        // Window size is persisted by eframe; the zoom we keep ourselves.
        if let Some(zoom) = self.zoom {
            storage.set_string(ZOOM_KEY, zoom.to_string());
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

impl App {
    fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.zoom = Some(ctx.zoom_factor());
        self.request_attention(&ctx);
        self.handle_close_request(&ctx);

        let terms = self.desk.filter_terms();
        ctx.data_mut(|d| d.insert_temp(filter_terms_id(), terms));
        let sessions = self.desk.sessions();
        let redeliveries = self.desk.redeliveries();
        let history = self.desk.history();
        let round = self.desk.current();
        // Only an open round takes answers; a finished one is shown read-only.
        let open_round = round.as_ref().filter(|r| r.finished.is_none());

        let p = theme::of(ui);
        theme::paint_backdrop(ui.painter(), ui.max_rect(), p);
        let edge = (SPACE_S + 2.0) as i8;
        let gap = SPACE_S as i8;
        let bar_padding = Margin::symmetric(SPACE_M as i8, SPACE_S as i8 - 2);
        egui::Panel::top("top")
            .show_separator_line(false)
            .frame(
                theme::glass_bar(
                    p,
                    Margin {
                        left: edge,
                        right: edge,
                        top: edge,
                        bottom: gap / 2,
                    },
                )
                .inner_margin(bar_padding),
            )
            .show(ui, |ui| self.top_bar(ui, round.as_ref()));
        if let Some(round) = open_round {
            egui::Panel::bottom("footer")
                .show_separator_line(false)
                .frame(
                    theme::glass_bar(
                        p,
                        Margin {
                            left: edge,
                            right: edge,
                            top: gap / 2,
                            bottom: edge,
                        },
                    )
                    .inner_margin(Margin::symmetric(SPACE_L as i8, SPACE_M as i8)),
                )
                .show(ui, |ui| self.footer(ui, round));
        }
        let mut sidebar_open = self.sidebar_open;
        egui::Panel::left("sidebar")
            .resizable(true)
            .show_separator_line(false)
            .default_size(260.0)
            .min_size(200.0)
            .frame(
                theme::glass_bar(
                    p,
                    Margin {
                        left: edge,
                        right: 0,
                        top: gap / 2,
                        bottom: gap / 2,
                    },
                )
                .inner_margin(SPACE_M),
            )
            .show_collapsible(ui, &mut sidebar_open, |ui| {
                self.sidebar(ui, &sessions, &redeliveries, &history, round.as_ref())
            });
        self.sidebar_open = sidebar_open;
        egui::CentralPanel::default()
            .frame(Frame::new().inner_margin(Margin::symmetric(0, SPACE_L as i8)))
            .show(ui, |ui| {
                page_column(ui, |ui| match &round {
                    None => self.empty_state(ui),
                    Some(round) => match (&round.finished, round.step) {
                        (Some(finished), _) => self.finished_page(ui, round, finished),
                        (None, Step::Question(i)) => self.question_page(ui, round, i),
                        (None, Step::Review) => self.review_page(ui, round),
                    },
                })
            });

        if let Some(round) = open_round {
            self.shortcuts(&ctx, round);
        }
        let settings = KeyboardShortcut::new(Modifiers::COMMAND, Key::Comma);
        if !self.modal_open() && ctx.input_mut(|i| i.consume_shortcut(&settings)) {
            self.open_settings();
        }
        if !self.modal_open() && ctx.input_mut(|i| i.consume_shortcut(&HISTORY_SHORTCUT)) {
            self.toggle_history();
        }
        if !self.modal_open() && ctx.input_mut(|i| i.consume_shortcut(&FILTER_SHORTCUT)) {
            self.sidebar_open = true;
            ctx.memory_mut(|m| m.request_focus(filter_id()));
        }
        if self.notice.is_none()
            && let Some(unavailable) = self.desk.take_storage_unavailable()
        {
            self.notice = Some(format!(
                "Question rounds cannot be stored in {}: {}. This window keeps them in \
                 memory only, so they are gone when you quit.",
                home_relative(&unavailable.data_dir),
                unavailable.reason
            ));
        }
        self.settings_dialog(&ctx);
        self.dialogs(&ctx, round.as_ref());
        self.notice_dialog(&ctx);
        if let Some(id) = self.export.take() {
            self.export_round(&id);
        }
    }

    /// Asks where to save the round and writes it there: JSON for a `.json` file name,
    /// else Markdown.
    fn export_round(&mut self, id: &str) {
        let Some(round) = self.desk.export(id) else {
            return;
        };
        let Some(path) = rfd::FileDialog::new()
            .set_title("Export round")
            .set_file_name(format!("{}.md", round.id))
            .add_filter("Markdown", &["md"])
            .add_filter("JSON", &["json"])
            .save_file()
        else {
            return;
        };
        let text = if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        {
            crate::store::to_json(&round)
        } else {
            crate::export::markdown(&round, &jiff::tz::TimeZone::system())
        };
        if let Err(e) = std::fs::write(&path, text) {
            log::error!("cannot export to {}: {e}", path.display());
            self.notice = Some(format!(
                "The round could not be exported to {}: {e}",
                path.display()
            ));
        }
    }

    fn notice_dialog(&mut self, ctx: &egui::Context) {
        let Some(notice) = &self.notice else { return };
        let style = ctx.global_style();
        let frame = Frame::window(&style).inner_margin(theme::SPACE_L + theme::SPACE_S);
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("notice"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(notice.as_str());
                ui.add_space(SPACE_L);
                close = ui.button("OK").clicked() || ui.input(|i| i.key_pressed(Key::Enter));
            });
        if close || modal.should_close() {
            self.notice = None;
        }
    }

    fn modal_open(&self) -> bool {
        self.dialog.is_some() || self.settings.is_some() || self.notice.is_some()
    }

    /// On a new round: bring the window to the front and ask for attention (dock bounce,
    /// taskbar flash) without taking keyboard focus.
    fn request_attention(&mut self, ctx: &egui::Context) {
        if self.restore_window_level {
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                egui::WindowLevel::Normal,
            ));
            self.restore_window_level = false;
        }
        if self.attention.swap(false, Ordering::Relaxed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                egui::WindowLevel::AlwaysOnTop,
            ));
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                egui::UserAttentionType::Informational,
            ));
            self.restore_window_level = true;
            ctx.request_repaint();
        }
    }

    /// With a store, open rounds survive the quit; without one, closing cancels them,
    /// so the user confirms first. Changes that cannot be written are confirmed, too.
    fn handle_close_request(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if !self.closing {
            let dialog = if !self.desk.is_persistent() {
                self.desk.has_open().then_some(Dialog::Close)
            } else {
                let failed = self.desk.flush();
                (failed > 0).then_some(Dialog::CloseUnsaved(failed))
            };
            if dialog.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.dialog = dialog;
                return;
            }
        }
        self.desk.close();
    }

    // ---- Chrome ---------------------------------------------------------------------------

    fn top_bar(&mut self, ui: &mut egui::Ui, round: Option<&RoundView>) {
        ui.horizontal(|ui| {
            // The buttons on the right get their space first; the round details on the left
            // take what is left (see `header`).
            let compact = ui.available_width() < header::COMPACT_BELOW;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.top_bar_actions(ui, round, compact);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    self.top_bar_details(ui, round);
                });
            });
        });
    }

    /// The header's right side, laid out right to left: settings, theme, export, step. In a
    /// `compact` header the export button is shorter and the question counter, which the step
    /// bar also shows, is left out.
    fn top_bar_actions(&mut self, ui: &mut egui::Ui, round: Option<&RoundView>, compact: bool) {
        let p = theme::of(ui);
        if ui
            .add(
                egui::Button::image(button_icon(icons::SETTINGS))
                    .image_tint_follows_text_color(true)
                    .with_class(theme::GHOST),
            )
            .on_hover_text(format!("Settings ({}{})", cmd_symbol(), ","))
            .clicked()
        {
            self.open_settings();
        }
        theme::glass_group(ui, theme_buttons);
        let Some(round) = round else { return };
        if ui
            .add(
                egui::Button::new(if compact {
                    "Export…"
                } else {
                    "Export round…"
                })
                .with_class(theme::GHOST),
            )
            .on_hover_text("Save this round as Markdown or JSON")
            .clicked()
        {
            self.export = Some(round.id.clone());
        }
        ui.add_space(SPACE_S);
        if let Some(finished) = &round.finished {
            theme::neutral_chip(ui, outcome_label(finished.outcome));
            return;
        }
        match round.step {
            Step::Question(i) => {
                if !compact {
                    ui.label(
                        RichText::new(format!("{} / {}", i + 1, round.questions.len()))
                            .font(theme::semibold(theme::TEXT_BUTTON))
                            .color(p.muted),
                    );
                }
                theme::neutral_chip(ui, &round.questions[i].header);
            }
            Step::Review => theme::neutral_chip(ui, "Review"),
        }
    }

    /// The header's left side: sidebar toggle, logo, and the round's details, shortened or left
    /// out as the width requires.
    fn top_bar_details(&mut self, ui: &mut egui::Ui, round: Option<&RoundView>) {
        let p = theme::of(ui);
        let start = ui.available_width();
        let (toggle, tip) = if self.sidebar_open {
            (icons::PANEL_CLOSE, "Hide open rounds")
        } else {
            (icons::PANEL_OPEN, "Show open rounds")
        };
        if ui
            .add(
                egui::Button::image(button_icon(toggle))
                    .image_tint_follows_text_color(true)
                    .with_class(theme::GHOST),
            )
            .on_hover_text(tip)
            .clicked()
        {
            self.sidebar_open = !self.sidebar_open;
        }
        ui.add(icon(icons::LOGO, 20.0, p.accent));
        let wordmark = RichText::new("Question Desk")
            .font(theme::semibold(theme::TEXT_BODY))
            .color(p.text_strong);
        let Some(round) = round else {
            ui.label(wordmark);
            return;
        };

        let gap = ui.spacing().item_spacing.x;
        let width = |ui: &egui::Ui, text: &str, font: FontId| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER)
                .size()
                .x
                + gap
        };
        let body = FontId::proportional(theme::TEXT_BODY);
        let semibold = theme::semibold(theme::TEXT_BODY);
        let mut times = format!("opened {}", time::clock(round.opened_at));
        if let Some(finished) = &round.finished {
            times += &format!(
                " · {} {}",
                outcome_verb(finished.outcome),
                time::clock(finished.finished_at)
            );
        }
        let disconnected = !round.connected && round.finished.is_none();
        const WARNING: &str = "Agent disconnected";
        let widths = header::Widths {
            fixed: start - ui.available_width() + width(ui, "/", body.clone()),
            wordmark: width(ui, "Question Desk", semibold.clone()),
            session: width(ui, &round.session, body.clone()),
            title: round
                .title
                .as_deref()
                .map_or(0.0, |t| width(ui, t, semibold.clone())),
            times: width(ui, &times, FontId::proportional(theme::TEXT_SMALL)),
            warning_icon: if disconnected { 16.0 + gap } else { 0.0 },
            warning_text: if disconnected {
                width(ui, WARNING, body.clone())
            } else {
                0.0
            },
        };
        // Each width includes the spacing after its item; the last item needs none.
        let plan = header::plan(start + gap, widths);

        if plan.wordmark {
            ui.label(wordmark);
        }
        if plan.session.is_some() || plan.title.is_some() {
            ui.label(RichText::new("/").color(p.border_strong));
        }
        if let Some(budget) = plan.session {
            truncated_label(
                ui,
                RichText::new(&round.session).color(p.muted),
                budget - gap,
            );
        }
        if let (Some(title), Some(budget)) = (&round.title, plan.title) {
            truncated_label(
                ui,
                RichText::new(title).font(semibold).color(p.text),
                budget - gap,
            );
        }
        if plan.times {
            ui.label(RichText::new(times).size(theme::TEXT_SMALL).color(p.muted));
        }
        if disconnected {
            const TIP: &str = "No Agent call is waiting for this round. Your answers are kept; \
                               the Agent can pick them up with its ticket.";
            let icon = ui.add(icon(icons::WARN, 16.0, p.warn));
            if plan.warning_text {
                ui.label(RichText::new(WARNING).color(p.warn))
                    .on_hover_text(TIP);
            } else {
                icon.on_hover_text(format!("{WARNING}. {TIP}"));
            }
        }
    }

    fn sidebar(
        &mut self,
        ui: &mut egui::Ui,
        sessions: &[SessionView],
        redeliveries: &[RedeliveryView],
        history: &[HistoryEntry],
        current: Option<&RoundView>,
    ) {
        let p = theme::of(ui);
        self.filter_field(ui);
        ui.add_space(SPACE_S);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("OPEN ROUNDS")
                    .font(theme::semibold(theme::TEXT_SMALL))
                    .color(p.muted),
            );
            let open: usize =
                sessions.iter().map(|s| s.rounds.len()).sum::<usize>() + redeliveries.len();
            if open > 0 {
                theme::neutral_chip(ui, &open.to_string());
            }
        });
        ui.add_space(SPACE_XS);
        // Collapsed, the History header sits at the bottom; expanded, it takes the lower half.
        let history_header = self.history_header_height + SPACE_S;
        let open_height = if self.history_open {
            ui.available_height() * 0.5
        } else {
            ui.available_height() - history_header
        };
        ScrollArea::vertical()
            .id_salt("open-rounds")
            .auto_shrink([false, false])
            .max_height(open_height.max(0.0))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = SPACE_XS;
                if sessions.is_empty() && redeliveries.is_empty() {
                    // A nav entry, so a History round can be left for the empty state again.
                    let button = egui::Button::new(RichText::new("Nothing waiting").color(p.muted))
                        .selected(current.is_none())
                        .with_class(theme::NAV)
                        .min_size(egui::vec2(ui.available_width(), 0.0));
                    if ui.add(button).clicked() {
                        self.desk.deselect();
                    }
                }
                for request in redeliveries {
                    self.redelivery_banner(ui, request);
                }
                for session in sessions {
                    ui.add_space(SPACE_S);
                    ui.label(
                        RichText::new(&session.label)
                            .size(theme::TEXT_SMALL)
                            .color(p.muted),
                    );
                    for round in &session.rounds {
                        let selected = current.is_some_and(|c| c.id == round.id);
                        let text = round_entry(ui, round, selected);
                        let mut button = egui::Button::new(text);
                        if round.new {
                            button = button.right_text(new_badge(ui));
                        }
                        let button = button
                            .selected(selected)
                            .with_class(theme::NAV)
                            .min_size(egui::vec2(ui.available_width(), 0.0));
                        let response = ui.add(button);
                        if response.clicked() {
                            self.desk.select(&round.id);
                        }
                        self.round_menu(&response, &round.id, &session.label);
                    }
                }
            });
        self.history_section(ui, history, current);
    }

    /// Filters open rounds and History as the user types; Esc clears it.
    fn filter_field(&mut self, ui: &mut egui::Ui) {
        let response = ui.add(
            TextEdit::singleline(&mut self.filter)
                .id(filter_id())
                .hint_text(format!("Filter rounds ({}F)", cmd_symbol()))
                .desired_width(f32::INFINITY),
        );
        // egui drops the focus on Esc itself, so check the frame it was lost in too. The
        // key is consumed: the shortcuts later this frame must not cancel the round.
        if (response.has_focus() || response.lost_focus())
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.filter.clear();
            response.surrender_focus();
        }
        self.desk.set_filter(&self.filter);
    }

    /// The context menu of a round's sidebar entry.
    fn round_menu(&mut self, response: &egui::Response, id: &str, session: &str) {
        response.context_menu(|ui| {
            if ui.button("Export round…").clicked() {
                self.export = Some(id.to_owned());
            }
            ui.separator();
            if ui.button("Delete round…").clicked() {
                self.dialog = Some(Dialog::DeleteRound(id.to_owned()));
            }
            if ui.button("Delete Agent Session…").clicked() {
                self.dialog = Some(Dialog::DeleteSession(session.to_owned()));
            }
        });
    }

    fn toggle_history(&mut self) {
        self.history_open = !self.history_open;
    }

    /// The History header, and the finished rounds below it when expanded.
    fn history_section(
        &mut self,
        ui: &mut egui::Ui,
        history: &[HistoryEntry],
        current: Option<&RoundView>,
    ) {
        let p = theme::of(ui);
        let top = ui.cursor().top();
        ui.separator();
        let arrow = if self.history_open { "▾" } else { "▸" };
        let header = egui::Button::new(
            RichText::new(format!("{arrow}  HISTORY"))
                .font(theme::semibold(theme::TEXT_SMALL))
                .color(p.muted),
        )
        .right_text(RichText::new(history.len().to_string()).color(p.muted))
        .with_class(theme::NAV)
        .min_size(egui::vec2(ui.available_width(), 0.0));
        let tip = format!(
            "{} History ({}Y)",
            if self.history_open {
                "Collapse"
            } else {
                "Expand"
            },
            cmd_symbol()
        );
        let response = ui.add(header).on_hover_text(tip);
        self.history_header_height = response.rect.bottom() - top;
        if response.clicked() {
            self.toggle_history();
        }
        if !self.history_open {
            return;
        }
        ScrollArea::vertical()
            .id_salt("history")
            .auto_shrink([false, false])
            .max_height((ui.available_height() - SPACE_S).max(0.0))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = SPACE_XS;
                if history.is_empty() {
                    ui.label(RichText::new("No finished rounds yet").color(p.muted));
                }
                for entry in history {
                    let selected = current.is_some_and(|c| c.id == entry.id);
                    let mut button = egui::Button::new(history_entry(ui, entry, selected));
                    if entry.awaiting_pickup {
                        button = button.right_text(badge(ui, "Awaiting Pickup", p.warn));
                    }
                    let button = button
                        .selected(selected)
                        .with_class(theme::NAV)
                        .min_size(egui::vec2(ui.available_width(), 0.0));
                    let response = ui.add(button);
                    if response.clicked() {
                        self.desk.select(&entry.id);
                    }
                    self.round_menu(&response, &entry.id, &entry.session);
                }
            });
    }

    /// A Re-delivery Request: who wants which Delivered result again, and the decision.
    fn redelivery_banner(&mut self, ui: &mut egui::Ui, request: &RedeliveryView) {
        let p = theme::of(ui);
        card_frame(ui, theme::tint(p.warn, 0.12), Stroke::new(1.0, p.warn)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.add(icon(icons::WARN, 16.0, p.warn));
                ui.label(
                    RichText::new(format!(
                        "{} wants to receive answers for “{}”, already delivered {}.",
                        request.requesters.join(", "),
                        request.title,
                        time::when(request.delivered_at)
                    ))
                    .color(p.text_strong),
                );
            });
            ui.add_space(SPACE_XS);
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new("Deliver again").with_class(theme::PRIMARY))
                    .clicked()
                {
                    self.desk.deliver_again(&request.id);
                }
                if ui.button("Decline").clicked() {
                    self.desk.decline_redelivery(&request.id);
                }
            });
        });
    }

    fn empty_state(&mut self, ui: &mut egui::Ui) {
        let p = theme::of(ui);
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() / 3.0);
            ui.add(icon(icons::INBOX, 40.0, p.muted));
            ui.add_space(SPACE_M);
            ui.heading("No open questions");
            ui.add_space(SPACE_S);
            ui.label(RichText::new(&self.status).color(p.muted));
        });
    }

    fn footer(&mut self, ui: &mut egui::Ui, round: &RoundView) {
        ui.horizontal(|ui| {
            let cancel = egui::Button::image_and_text(button_icon(icons::CLOSE), "Cancel round")
                .image_tint_follows_text_color(true)
                .with_class(theme::GHOST);
            if ui.add(cancel).clicked() {
                self.dialog = Some(Dialog::Cancel);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let primary = match round.step {
                    Step::Question(_) => ("Next", icons::NEXT),
                    Step::Review => ("Submit", icons::SEND),
                };
                let button = egui::Button::new((primary.0, button_icon(primary.1)))
                    .image_tint_follows_text_color(true)
                    .with_class(theme::PRIMARY)
                    .min_size(egui::vec2(112.0, 0.0));
                if ui.add(button).clicked() {
                    match round.step {
                        Step::Question(_) => self.desk.next(),
                        Step::Review => self.submit(round),
                    }
                }
                let at_start = round.step == Step::Question(0);
                let back = egui::Button::image_and_text(button_icon(icons::BACK), "Back")
                    .image_tint_follows_text_color(true);
                if ui.add_enabled(!at_start, back).clicked() {
                    self.desk.back();
                }
            });
        });
        ui.add_space(SPACE_XS);
        shortcut_hints(ui, round.step);
    }

    fn step_bar(&mut self, ui: &mut egui::Ui, round: &RoundView) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_XS + 2.0;
            for (i, question) in round.questions.iter().enumerate() {
                let class = match question.state {
                    QuestionState::Current => Some(theme::STEP_CURRENT),
                    QuestionState::Answered => Some(theme::STEP_DONE),
                    QuestionState::Unanswered => None,
                };
                let button = egui::Button::new((i + 1).to_string())
                    .with_class(theme::STEP)
                    .with_class_if(class.unwrap_or_default(), class.is_some())
                    .min_size(egui::vec2(32.0, 28.0));
                if ui.add(button).on_hover_text(&question.question).clicked() {
                    self.desk.go_to(i);
                }
            }
            let review = round.step == Step::Review;
            let button = egui::Button::new("Review")
                .with_class(theme::STEP)
                .with_class_if(theme::STEP_CURRENT, review)
                .min_size(egui::vec2(32.0, 28.0));
            if ui.add(button).clicked() {
                self.desk.review();
            }
        });
    }

    // ---- Question page --------------------------------------------------------------------

    fn question_page(&mut self, ui: &mut egui::Ui, round: &RoundView, index: usize) {
        let p = theme::of(ui);
        let question = &round.questions[index];
        self.step_bar(ui, round);
        ui.add_space(SPACE_L);
        ScrollArea::vertical()
            .id_salt(("page", &round.ticket, index))
            .show(ui, |ui| {
                ui.label(marked(
                    ui,
                    &question.question,
                    theme::semibold(theme::TEXT_TITLE),
                    p.text_strong,
                ));
                ui.add_space(SPACE_S);
                if let Some(body) = &question.body {
                    card_frame(ui, p.surface, Stroke::new(1.0, p.sheen)).show(ui, |ui| {
                        ScrollArea::vertical()
                            .id_salt(("body", &round.ticket, index))
                            .max_height((ui.ctx().content_rect().height() * 0.35).max(120.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                CommonMarkViewer::new().show(ui, &mut self.markdown, body);
                            });
                    });
                    ui.add_space(SPACE_M);
                }
                if let Some(recommendation) = &question.recommendation_text {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(icon(icons::SPARKLES, 16.0, p.accent));
                        theme::accent_chip(ui, "Recommended");
                        ui.label(recommendation);
                    });
                    ui.add_space(SPACE_S);
                }
                self.options_and_preview(ui, round, question, index);
                ui.add_space(SPACE_L);
                self.note_field(ui, round, question, index);
            });
    }

    fn options_and_preview(
        &mut self,
        ui: &mut egui::Ui,
        round: &RoundView,
        question: &QuestionView,
        index: usize,
    ) {
        if question.options.is_empty() {
            ui.label(
                RichText::new("Open question: answer in the note below.")
                    .color(theme::of(ui).muted),
            );
            return;
        }
        let preview = self.preview(round, question, index);
        // The layout must not depend on what is hovered: switching to columns moves and
        // re-identifies the cards, which drops the hover and switches back, every frame.
        let has_previews = question.options.iter().any(|o| o.preview.is_some());
        let wide = ui.available_width() >= WIDE_LAYOUT;
        if has_previews && wide {
            ui.columns(2, |columns| {
                self.option_cards(&mut columns[0], round, question, index);
                preview_panel(&mut columns[1], preview.as_deref());
            });
        } else {
            self.option_cards(ui, round, question, index);
            if let Some(preview) = &preview {
                ui.add_space(SPACE_S);
                preview_panel(ui, Some(preview));
            }
        }
    }

    /// The preview of the hovered Option, else of the first selected one that has one.
    fn preview(&self, round: &RoundView, question: &QuestionView, index: usize) -> Option<String> {
        let hovered = self
            .hovered_option
            .as_ref()
            .filter(|h| h.ticket == round.ticket && h.question == index)
            .and_then(|h| question.options.get(h.option))
            .and_then(|o| o.preview.clone());
        hovered.or_else(|| {
            question
                .options
                .iter()
                .filter(|o| o.selected)
                .find_map(|o| o.preview.clone())
        })
    }

    fn option_cards(
        &mut self,
        ui: &mut egui::Ui,
        round: &RoundView,
        question: &QuestionView,
        index: usize,
    ) {
        let mut hovered = None;
        for (i, option) in question.options.iter().enumerate() {
            let response = option_card(ui, option, i, question.multi_select);
            if response.hovered() {
                hovered = Some(i);
            }
            if response.clicked() {
                self.desk.toggle_option(i);
            }
            ui.add_space(SPACE_XS);
        }
        let on_this_question = |h: &HoveredOption| h.ticket == round.ticket && h.question == index;
        if hovered.is_some() || self.hovered_option.as_ref().is_some_and(on_this_question) {
            self.hovered_option = hovered.map(|option| HoveredOption {
                ticket: round.ticket.clone(),
                question: index,
                option,
            });
        }
    }

    fn note_field(
        &mut self,
        ui: &mut egui::Ui,
        round: &RoundView,
        question: &QuestionView,
        index: usize,
    ) {
        let hint = if question.options.is_empty() {
            "Your answer"
        } else if question.options.iter().any(|o| o.selected) {
            "Note (optional): caveats, reasons, “yes, but …”"
        } else {
            "Note: without a selected option, this text is your answer"
        };
        ui.label(
            RichText::new("Note")
                .font(theme::semibold(theme::TEXT_BUTTON))
                .color(theme::of(ui).text_strong),
        );
        let mut note = question.note.clone();
        let mut buffer = GraphemeText(&mut note);
        let edit = TextEdit::multiline(&mut buffer)
            .id(note_id(&round.ticket, index))
            .hint_text(hint)
            .desired_rows(3)
            .margin(Margin::same(SPACE_M as i8))
            .desired_width(f32::INFINITY);
        let response = grapheme::show(ui, edit);
        if response.changed() {
            self.desk.set_note(&note);
        }
    }

    // ---- Finished round -------------------------------------------------------------------

    /// A finished round, read-only: every Question with all its Options, the chosen ones
    /// marked, and the Notes.
    fn finished_page(&mut self, ui: &mut egui::Ui, round: &RoundView, finished: &FinishedView) {
        let p = theme::of(ui);
        ui.horizontal_wrapped(|ui| {
            let (mark, color) = match finished.outcome {
                Outcome::Submitted => (icons::DONE, p.success),
                Outcome::Cancelled => (icons::CLOSE, p.muted),
            };
            ui.add(icon(mark, 18.0, color));
            ui.heading(format!(
                "{} {}",
                outcome_label(finished.outcome),
                time::when(finished.finished_at)
            ));
        });
        ui.add_space(SPACE_XS);
        ui.horizontal_wrapped(|ui| match finished.delivered_at {
            Some(delivered) => {
                ui.label(
                    RichText::new(format!("Delivered to the Agent {}.", time::when(delivered)))
                        .color(p.muted),
                );
            }
            None => {
                theme::chip(ui, "Awaiting Pickup", p.on_accent, p.warn);
                ui.label(RichText::new("No Agent has received these answers yet.").color(p.muted));
                if finished.can_reopen
                    && ui
                        .add(egui::Button::new("Reopen and change answers"))
                        .clicked()
                {
                    self.desk.reopen();
                }
            }
        });
        ui.add_space(SPACE_L);
        ScrollArea::vertical()
            .id_salt(("finished", &round.id))
            .show(ui, |ui| {
                for (i, question) in round.questions.iter().enumerate() {
                    card_frame(ui, p.surface, Stroke::new(1.0, p.sheen)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        self.finished_question(ui, round, question, i);
                    });
                    ui.add_space(SPACE_S);
                }
            });
    }

    fn finished_question(
        &mut self,
        ui: &mut egui::Ui,
        round: &RoundView,
        question: &QuestionView,
        index: usize,
    ) {
        let p = theme::of(ui);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{}.", index + 1)).color(p.muted));
            theme::neutral_chip(ui, &question.header);
            ui.label(marked(
                ui,
                &question.question,
                theme::semibold(theme::TEXT_BODY),
                p.text_strong,
            ));
        });
        if let Some(body) = &question.body {
            ui.add_space(SPACE_XS);
            ui.push_id(("finished-body", &round.id, index), |ui| {
                CommonMarkViewer::new().show(ui, &mut self.markdown, body);
            });
        }
        ui.add_space(SPACE_S);
        for option in &question.options {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_S;
                selection_mark(ui, question.multi_select, option.selected);
                let color = if option.selected {
                    p.text_strong
                } else {
                    p.text
                };
                ui.label(marked(
                    ui,
                    &option.label,
                    theme::semibold(theme::TEXT_BODY),
                    color,
                ));
                if option.recommended {
                    theme::accent_chip(ui, "Recommended");
                }
                if !option.description.is_empty() {
                    ui.label(marked(ui, &option.description, body_font(ui), p.muted));
                }
            });
        }
        if question.options.is_empty()
            || question.answer.is_none()
            || question.answer_note.is_some()
        {
            ui.add_space(SPACE_XS);
        }
        match (
            &question.answer,
            question.options.iter().any(|o| o.selected),
        ) {
            (None, _) => {
                ui.label(RichText::new("Unanswered").italics().color(p.warn));
            }
            // Without a selection, the Note is the Answer.
            (Some(answer), false) => {
                ui.label(marked(
                    ui,
                    &format!("Answer: {answer}"),
                    body_font(ui),
                    p.text,
                ));
            }
            (Some(_), true) => {}
        }
        if let Some(note) = &question.answer_note {
            ui.label(marked(ui, &format!("Note: {note}"), body_font(ui), p.muted));
        }
    }

    // ---- Review page ----------------------------------------------------------------------

    fn review_page(&mut self, ui: &mut egui::Ui, round: &RoundView) {
        let p = theme::of(ui);
        self.step_bar(ui, round);
        ui.add_space(SPACE_L);
        ui.heading("Review your answers");
        let unanswered = round.unanswered().len();
        if unanswered > 0 {
            ui.horizontal(|ui| {
                ui.add(icon(icons::WARN, 16.0, p.warn));
                ui.label(
                    RichText::new(format!("{unanswered} question(s) unanswered")).color(p.warn),
                );
            });
        }
        ui.add_space(SPACE_S);
        ScrollArea::vertical()
            .id_salt(("review", &round.ticket))
            .show(ui, |ui| {
                for (i, question) in round.questions.iter().enumerate() {
                    let answered = question.answer.is_some();
                    let response = clickable_card(
                        ui,
                        |hovered| {
                            let border = match (answered, hovered) {
                                (false, _) => p.warn,
                                (true, true) => p.border_strong,
                                (true, false) => p.sheen,
                            };
                            let fill = if hovered { p.hover } else { p.surface };
                            (fill, Stroke::new(1.0, border))
                        },
                        |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let (mark, color) = if answered {
                                    (icons::DONE, p.success)
                                } else {
                                    (icons::WARN, p.warn)
                                };
                                ui.add(icon(mark, 16.0, color));
                                ui.label(RichText::new(format!("{}.", i + 1)).color(p.muted));
                                theme::neutral_chip(ui, &question.header);
                                ui.label(marked(
                                    ui,
                                    &question.question,
                                    theme::semibold(theme::TEXT_BODY),
                                    p.text_strong,
                                ));
                            });
                            ui.add_space(SPACE_XS);
                            match &question.answer {
                                Some(answer) => {
                                    ui.label(marked(ui, answer, body_font(ui), p.text));
                                }
                                None => {
                                    ui.label(RichText::new("Unanswered").italics().color(p.warn));
                                }
                            }
                            if let Some(note) = &question.answer_note {
                                ui.label(marked(
                                    ui,
                                    &format!("Note: {note}"),
                                    body_font(ui),
                                    p.muted,
                                ));
                            }
                        },
                    )
                    .on_hover_text("Edit this answer");
                    if response.clicked() {
                        self.desk.go_to(i);
                    }
                    ui.add_space(SPACE_XS);
                }
            });
    }

    fn submit(&mut self, round: &RoundView) {
        if round.unanswered().is_empty() {
            self.desk.submit();
        } else {
            self.dialog = Some(Dialog::SubmitUnanswered);
        }
    }

    // ---- Keyboard -------------------------------------------------------------------------

    fn shortcuts(&mut self, ctx: &egui::Context, round: &RoundView) {
        if self.modal_open() || ctx.memory(|m| m.has_focus(filter_id())) {
            return;
        }
        let note_focused = match round.step {
            Step::Question(i) => ctx.memory(|m| m.has_focus(note_id(&round.ticket, i))),
            Step::Review => false,
        };
        let back = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::Enter);
        let next = KeyboardShortcut::new(Modifiers::COMMAND, Key::Enter);
        if ctx.input_mut(|i| i.consume_shortcut(&back)) {
            self.desk.back();
            return;
        }
        if ctx.input_mut(|i| i.consume_shortcut(&next)) {
            match round.step {
                Step::Question(_) => self.desk.next(),
                Step::Review => self.submit(round),
            }
            return;
        }
        let Step::Question(index) = round.step else {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.dialog = Some(Dialog::Cancel);
            }
            return;
        };
        let note = note_id(&round.ticket, index);
        match self.note_focus.take() {
            Some(NoteFocus::Enter) => ctx.memory_mut(|m| m.request_focus(note)),
            Some(NoteFocus::Leave) => ctx.memory_mut(|m| m.surrender_focus(note)),
            None => {}
        }
        if note_focused {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.dialog = Some(Dialog::Cancel);
            return;
        }
        // Enter accepts the Recommendation only while nothing is selected or noted.
        let question = &round.questions[index];
        let accepts = question.answer.is_none()
            && (question.recommendation_text.is_some()
                || question.options.iter().any(|o| o.recommended));
        if accepts && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            self.desk.accept_recommendation();
            return;
        }
        const DIGITS: [Key; 9] = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
            Key::Num9,
        ];
        for (i, key) in DIGITS.into_iter().enumerate() {
            if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key)) {
                self.desk.toggle_option(i);
            }
        }
    }

    /// Tab moves into the Note and Esc leaves it. egui would otherwise move focus to
    /// the next widget on Tab, and clear focus on Esc before `shortcuts` can tell that
    /// Esc was meant for the Note rather than for cancelling the round.
    fn take_note_keys(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if self.modal_open() || ctx.memory(|m| m.has_focus(filter_id())) {
            return;
        }
        let Some(round) = self.desk.current().filter(|r| r.finished.is_none()) else {
            return;
        };
        let Step::Question(index) = round.step else {
            return;
        };
        let note_focused = ctx.memory(|m| m.has_focus(note_id(&round.ticket, index)));
        let (key, focus) = if note_focused {
            (Key::Escape, NoteFocus::Leave)
        } else {
            (Key::Tab, NoteFocus::Enter)
        };
        let is_key = |event: &egui::Event| matches!(event, egui::Event::Key { key: k, modifiers, .. } if *k == key && modifiers.is_none());
        if raw_input.events.iter().any(is_key) {
            raw_input.events.retain(|e| !is_key(e));
            self.note_focus = Some(focus);
        }
    }

    // ---- Dialogs --------------------------------------------------------------------------

    fn dialogs(&mut self, ctx: &egui::Context, round: Option<&RoundView>) {
        let Some(dialog) = self.dialog.clone() else {
            return;
        };
        let (title, text, confirm) = match &dialog {
            Dialog::Cancel => (
                "Cancel this round?".to_owned(),
                "The Agent receives the answers you gave so far, marked as cancelled.".to_owned(),
                "Cancel round",
            ),
            Dialog::SubmitUnanswered => (
                "Submit with unanswered questions?".to_owned(),
                format!(
                    "{} question(s) have no answer. The Agent is told which ones.",
                    round.map_or(0, |r| r.unanswered().len())
                ),
                "Submit anyway",
            ),
            Dialog::CloseUnsaved(failed) => (
                "Quit without saving?".to_owned(),
                format!(
                    "The latest changes to {failed} round(s) could not be written to disk, \
                     e.g. because it is full; they are lost when you quit. Free up space \
                     and close again to retry."
                ),
                "Quit anyway",
            ),
            Dialog::Close => (
                "Close the Question Desk?".to_owned(),
                "All open rounds are cancelled; their Agents receive the answers given so far."
                    .to_owned(),
                "Cancel rounds and quit",
            ),
            Dialog::DeleteRound(id) => {
                let round = self.desk.export(id);
                let name = round
                    .as_ref()
                    .and_then(|r| r.title.clone())
                    .map_or_else(|| "The round".to_owned(), |t| format!("“{t}”"));
                let open = round.is_some_and(|r| r.status == crate::store::Status::Open);
                (
                    "Delete this round?".to_owned(),
                    format!(
                        "{name} is removed from this list and from disk.{}",
                        if open {
                            " It is still open: its Agent receives it as cancelled."
                        } else {
                            ""
                        }
                    ),
                    "Delete round",
                )
            }
            Dialog::DeleteSession(label) => (
                "Delete this Agent Session?".to_owned(),
                format!(
                    "All rounds of “{label}”, open and finished, are removed from this list \
                     and from disk. Open ones are cancelled first."
                ),
                "Delete all its rounds",
            ),
            Dialog::ClearHistory => (
                "Clear all History?".to_owned(),
                format!(
                    "All {} finished round(s) are removed from this list and from disk. Open \
                     rounds stay.",
                    self.desk.finished_count()
                ),
                "Clear History",
            ),
            Dialog::SavePruning(days) => {
                let count = self.desk.prunable(*days);
                (
                    format!("Delete {count} finished round(s)?"),
                    format!(
                        "They finished more than {days} day(s) ago, so the new retention \
                         removes them from History and from disk when the settings are saved. \
                         This cannot be undone."
                    ),
                    "Delete",
                )
            }
        };
        let dismiss = match &dialog {
            Dialog::Cancel | Dialog::SubmitUnanswered | Dialog::Close => "Keep answering",
            Dialog::CloseUnsaved(_) => "Keep open",
            _ => "Cancel",
        };
        let mut decision = None;
        let confirm_class = match dialog {
            Dialog::SubmitUnanswered => theme::PRIMARY,
            _ => theme::DANGER,
        };
        let style = ctx.global_style();
        let frame = Frame::window(&style).inner_margin(theme::SPACE_L + theme::SPACE_S);
        let modal = egui::Modal::new(egui::Id::unique("dialog"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.heading(title);
                ui.add_space(SPACE_XS);
                ui.label(RichText::new(text).color(theme::of(ui).muted));
                ui.add_space(SPACE_L);
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new(confirm).with_class(confirm_class))
                        .clicked()
                    {
                        decision = Some(true);
                    }
                    if ui.button(dismiss).clicked() {
                        decision = Some(false);
                    }
                });
                // Enter confirms only the harmless dialog; cancelling needs a click.
                if dialog == Dialog::SubmitUnanswered && ui.input(|i| i.key_pressed(Key::Enter)) {
                    decision = Some(true);
                }
            });
        if modal.should_close() && decision.is_none() {
            decision = Some(false);
        }
        match decision {
            Some(true) => {
                self.dialog = None;
                match dialog {
                    Dialog::Cancel => self.desk.cancel(),
                    Dialog::SubmitUnanswered => self.desk.submit(),
                    Dialog::CloseUnsaved(_) => {
                        self.closing = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Dialog::Close => {
                        self.desk.cancel_all();
                        self.closing = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Dialog::DeleteRound(id) => self.desk.delete(&id),
                    Dialog::DeleteSession(label) => self.desk.delete_session(&label),
                    Dialog::ClearHistory => self.desk.clear_history(),
                    Dialog::SavePruning(days) => self.save_settings_confirmed(days),
                }
            }
            Some(false) => self.dialog = None,
            None => {}
        }
    }

    // ---- Settings -------------------------------------------------------------------------

    fn open_settings(&mut self) {
        self.settings = Some(SettingsForm::new(&self.config));
    }

    fn settings_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.settings.take() else {
            return;
        };
        let mut decision = None;
        let mut clear_history = false;
        // A confirmation on top of the settings gets the keys.
        let confirming = self.dialog.is_some();
        let style = ctx.global_style();
        let frame = Frame::window(&style).inner_margin(theme::SPACE_L + theme::SPACE_S);
        let modal = egui::Modal::new(egui::Id::unique("settings"))
            .frame(frame)
            .show(ctx, |ui| {
                let p = theme::of(ui);
                ui.set_width(440.0);
                ui.heading("Settings");
                ui.add_space(SPACE_XS);
                ui.label(
                    RichText::new(
                        "Where Agents reach the MCP server. Changing it restarts the server; \
                         Agents already waiting for answers stay connected.",
                    )
                    .color(p.muted),
                );
                ui.add_space(SPACE_L);
                egui::Grid::new("settings-fields")
                    .num_columns(2)
                    .spacing([SPACE_M, SPACE_S])
                    .show(ui, |ui| {
                        ui.label("Host");
                        ui.add(
                            TextEdit::singleline(&mut form.host)
                                .hint_text(DEFAULT_HOST)
                                .desired_width(f32::INFINITY),
                        );
                        ui.end_row();
                        ui.label("Port");
                        ui.add(
                            TextEdit::singleline(&mut form.port)
                                .hint_text(DEFAULT_PORT.to_string())
                                .desired_width(96.0),
                        );
                        ui.end_row();
                        ui.label("Access token");
                        ui.add(
                            TextEdit::singleline(&mut form.token)
                                .password(!form.show_token)
                                .hint_text("None: every local client may connect")
                                .desired_width(f32::INFINITY),
                        );
                        ui.end_row();
                        ui.label("");
                        ui.checkbox(&mut form.show_token, "Show token");
                        ui.end_row();
                    });
                ui.add_space(SPACE_L);
                ui.label(
                    RichText::new("STORED ROUNDS")
                        .font(theme::semibold(theme::TEXT_SMALL))
                        .color(p.muted),
                );
                ui.add_space(SPACE_XS);
                ui.checkbox(
                    &mut form.persistence,
                    "Keep rounds on disk, so they survive a quit and form the History",
                );
                ui.add_space(SPACE_XS);
                egui::Grid::new("storage-fields")
                    .num_columns(2)
                    .spacing([SPACE_M, SPACE_S])
                    .show(ui, |ui| {
                        ui.label("Keep for");
                        ui.horizontal(|ui| {
                            ui.add_enabled(
                                form.persistence,
                                TextEdit::singleline(&mut form.retention_days)
                                    .hint_text(config::DEFAULT_RETENTION_DAYS.to_string())
                                    .desired_width(56.0),
                            );
                            ui.label(
                                RichText::new("days after finishing (0 = forever)").color(p.muted),
                            );
                        });
                        ui.end_row();
                        ui.label("Folder");
                        let default = crate::store::default_data_dir()
                            .map(|d| home_relative(&d))
                            .unwrap_or_default();
                        ui.add_enabled(
                            form.persistence,
                            TextEdit::singleline(&mut form.data_dir)
                                .hint_text(default)
                                .desired_width(f32::INFINITY),
                        );
                        ui.end_row();
                    });
                ui.add_space(SPACE_S);
                if ui
                    .add(egui::Button::new("Clear all History…").with_class(theme::DANGER))
                    .clicked()
                {
                    clear_history = true;
                }
                let mut warnings = Vec::new();
                if !is_loopback(&form.host) {
                    let mut warning = "Other machines can reach this address.".to_owned();
                    if form.token.trim().is_empty() {
                        warning.push_str(" Set an access token.");
                    }
                    warnings.push(warning);
                }
                if form
                    .config()
                    .is_ok_and(|config| config.storage() != self.storage)
                {
                    warnings.push(
                        "Stored rounds: restart Question Desk to use the changed settings."
                            .to_owned(),
                    );
                }
                warnings.extend(form.error.clone());
                for warning in warnings {
                    ui.add_space(SPACE_S);
                    ui.horizontal_wrapped(|ui| {
                        ui.add(icon(icons::WARN, 16.0, p.warn));
                        ui.label(RichText::new(warning).color(p.warn));
                    });
                }
                ui.add_space(SPACE_L);
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new("Save").with_class(theme::PRIMARY))
                        .clicked()
                    {
                        decision = Some(true);
                    }
                    if ui.button("Cancel").clicked() {
                        decision = Some(false);
                    }
                });
                ui.add_space(SPACE_S);
                if let Some(path) = config::path() {
                    ui.label(
                        RichText::new(format!("Saved in {}", home_relative(&path)))
                            .size(theme::TEXT_SMALL)
                            .color(p.muted),
                    );
                }
                ui.label(
                    RichText::new(format!("Question Desk {}", env!("CARGO_PKG_VERSION")))
                        .size(theme::TEXT_SMALL)
                        .color(p.muted),
                );
                if !confirming && ui.input(|i| i.key_pressed(Key::Enter)) {
                    decision = Some(true);
                }
            });
        if clear_history {
            self.dialog = Some(Dialog::ClearHistory);
        }
        if modal.should_close() && decision.is_none() && !confirming {
            decision = Some(false);
        }
        let close = match decision {
            Some(true) => self.save_settings(&mut form),
            Some(false) => true,
            None => false,
        };
        if !close {
            self.settings = Some(form);
        }
    }

    /// Saves the settings form once the user confirmed that its retention deletes
    /// `retention_days`' worth of finished rounds; closes it if that worked.
    fn save_settings_confirmed(&mut self, retention_days: u32) {
        let Some(mut form) = self.settings.take() else {
            return;
        };
        let close = match form.config() {
            // The form cannot change under the confirmation; this guards against it anyway.
            Ok(config) if config.retention_days == retention_days => {
                self.apply_settings(&mut form, config)
            }
            _ => false,
        };
        if !close {
            self.settings = Some(form);
        }
    }

    /// Saves the form's settings, after asking first if its retention deletes finished
    /// rounds. Returns whether the dialog may close; otherwise `form.error` says why not,
    /// or a confirmation is up.
    fn save_settings(&mut self, form: &mut SettingsForm) -> bool {
        let config = match form.config() {
            Ok(config) => config,
            Err(e) => {
                form.error = Some(e);
                return false;
            }
        };
        if self.desk.prunable(config.retention_days) > 0 {
            self.dialog = Some(Dialog::SavePruning(config.retention_days));
            return false;
        }
        self.apply_settings(form, config)
    }

    /// Restarts the server with `config`, writes it to the config file and, once saved,
    /// prunes by its retention. Returns whether the dialog may close.
    fn apply_settings(&mut self, form: &mut SettingsForm, config: Config) -> bool {
        let server_changed = (&config.host, config.port, &config.bearer_token)
            != (
                &self.config.host,
                self.config.port,
                &self.config.bearer_token,
            );
        if server_changed || !self.server.is_running() {
            let result = self.server.restart(config.server_settings());
            if let Err(e) = result {
                form.error = Some(e.clone());
                if !self.server.is_running() {
                    self.status = server_status(Err(e));
                }
                return false;
            }
            self.status = server_status(result);
        }
        self.config = config.clone();
        match config::save(&config) {
            Ok(path) => {
                log::info!("saved settings to {}", path.display());
                // Storage settings wait for the restart; the retention applies at once,
                // but only once saved: a failed save deletes nothing.
                self.desk.prune(config.retention_days);
                true
            }
            Err(e) => {
                form.error = Some(format!(
                    "The server runs with these settings, but saving failed: {e}"
                ));
                false
            }
        }
    }
}

/// The settings dialog's fields, as typed.
struct SettingsForm {
    host: String,
    port: String,
    token: String,
    show_token: bool,
    persistence: bool,
    retention_days: String,
    /// Empty for the default data dir.
    data_dir: String,
    /// Why the last save failed.
    error: Option<String>,
}

impl SettingsForm {
    fn new(config: &Config) -> Self {
        Self {
            host: config.host.clone(),
            port: config.port.to_string(),
            token: config.bearer_token.clone().unwrap_or_default(),
            show_token: false,
            persistence: config.persistence,
            retention_days: config.retention_days.to_string(),
            data_dir: config
                .data_dir
                .as_ref()
                .map(|d| d.display().to_string())
                .unwrap_or_default(),
            error: None,
        }
    }

    /// The config the fields describe, or what is wrong with them.
    fn config(&self) -> Result<Config, String> {
        let port = self
            .port
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|&p| p != 0)
            .ok_or("The port must be a number between 1 and 65535.")?;
        let token = self.token.trim();
        let retention_days = match self.retention_days.trim() {
            "" => config::DEFAULT_RETENTION_DAYS,
            days => days
                .parse::<u32>()
                .map_err(|_| "Keep for: the days must be a whole number, 0 for forever.")?,
        };
        let data_dir = self.data_dir.trim();
        let config = Config {
            host: self.host.trim().to_owned(),
            port,
            bearer_token: (!token.is_empty()).then(|| token.to_owned()),
            retention_days,
            data_dir: (!data_dir.is_empty()).then(|| data_dir.into()),
            persistence: self.persistence,
        };
        config::validate(&config)?;
        Ok(config)
    }
}

/// The empty state's line for the outcome of starting the server.
fn server_status(started: Result<String, String>) -> String {
    match started {
        Ok(url) => {
            log::info!("listening on {url}");
            format!("Agents connect to {url}")
        }
        Err(e) => {
            log::error!("{e}");
            format!("The MCP server did not start: {e}")
        }
    }
}

/// Whether `host` is reachable from this machine only.
fn is_loopback(host: &str) -> bool {
    let host = host.trim();
    host.eq_ignore_ascii_case("localhost")
        || host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// `path` with the home directory shown as `~`.
fn home_relative(path: &std::path::Path) -> String {
    directories::BaseDirs::new()
        .and_then(|d| {
            path.strip_prefix(d.home_dir())
                .ok()
                .map(|p| format!("~/{}", p.display()))
        })
        .unwrap_or_else(|| path.display().to_string())
}

/// The page content: centered and at most `PAGE_WIDTH` wide, so long lines stay readable.
fn page_column(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    let side = ((ui.available_width() - PAGE_WIDTH) / 2.0).max(SPACE_L * 2.0);
    let rect = ui
        .available_rect_before_wrap()
        .shrink2(egui::vec2(side, 0.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), add_contents);
}

fn card_frame(ui: &egui::Ui, fill: Color32, stroke: Stroke) -> Frame {
    theme::card(theme::of(ui), fill, stroke)
}

/// A full-width card that reacts to the mouse; `style` maps "hovered" to fill and border.
fn clickable_card(
    ui: &mut egui::Ui,
    style: impl Fn(bool) -> (Color32, Stroke),
    add_contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let (fill, stroke) = style(false);
    let mut prepared = card_frame(ui, fill, stroke).begin(ui);
    prepared
        .content_ui
        .set_width(prepared.content_ui.available_width());
    add_contents(&mut prepared.content_ui);
    let response = prepared.allocate_space(ui).interact(Sense::click());
    (prepared.frame.fill, prepared.frame.stroke) = style(response.hovered());
    prepared.paint(ui);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn option_card(
    ui: &mut egui::Ui,
    option: &OptionView,
    index: usize,
    multi_select: bool,
) -> egui::Response {
    let p = theme::of(ui);
    let selected = option.selected;
    clickable_card(
        ui,
        |hovered| match (selected, hovered) {
            (true, _) => (theme::tint(p.accent, 0.12), Stroke::new(1.5, p.accent)),
            (false, true) => (p.hover, Stroke::new(1.0, p.border_strong)),
            (false, false) => (p.surface, Stroke::new(1.0, p.sheen)),
        },
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_M;
                selection_mark(ui, multi_select, selected);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = SPACE_XS;
                    ui.horizontal_wrapped(|ui| {
                        if index < 9 {
                            key_badge(ui, &(index + 1).to_string());
                        }
                        ui.label(marked(
                            ui,
                            &option.label,
                            theme::semibold(theme::TEXT_BODY),
                            p.text_strong,
                        ));
                        if option.recommended {
                            theme::accent_chip(ui, "Recommended");
                        }
                    });
                    if !option.description.is_empty() {
                        ui.label(marked(ui, &option.description, body_font(ui), p.text));
                    }
                });
            });
        },
    )
}

/// A radio dot or checkbox, painted in the accent when selected.
fn selection_mark(ui: &mut egui::Ui, multi_select: bool, selected: bool) {
    let p = theme::of(ui);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::hover());
    let painter = ui.painter();
    let (fill, stroke) = if selected {
        (p.accent, Stroke::new(1.5, p.accent))
    } else {
        (p.surface, Stroke::new(1.5, p.border_strong))
    };
    if multi_select {
        painter.rect(rect, 5.0, fill, stroke, egui::StrokeKind::Inside);
        if selected {
            icon(icons::CHECK, 14.0, p.on_accent).paint_at(ui, rect.shrink(3.0));
        }
    } else {
        painter.circle(rect.center(), 9.25, fill, stroke);
        if selected {
            painter.circle_filled(rect.center(), 4.0, p.on_accent);
        }
    }
}

/// A key, e.g. the digit that selects an Option, styled as a key cap.
fn key_badge(ui: &mut egui::Ui, key: &str) {
    let p = theme::of(ui);
    Frame::new()
        .fill(p.sunken)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(5)
        .inner_margin(Margin::symmetric(6, 0))
        .show(ui, |ui| {
            ui.label(
                RichText::new(key)
                    .font(FontId::proportional(theme::TEXT_SMALL))
                    .color(p.muted),
            )
        });
}

/// The keyboard shortcuts of the current step: key caps with a short label, wrapping in narrow
/// windows.
fn shortcut_hints(ui: &mut egui::Ui, step: Step) {
    let cmd = cmd_symbol();
    let hints: &[(&str, &str)] = match step {
        Step::Question(_) => &[
            ("1–9", "select"),
            ("Tab", "note"),
            ("↩", "accept recommendation"),
            ("⌘↩", "next"),
            ("⌘⇧↩", "back"),
            ("Esc", "leave note / cancel"),
        ],
        Step::Review => &[("⌘↩", "submit"), ("⌘⇧↩", "back"), ("Esc", "cancel")],
    };
    let p = theme::of(ui);
    ui.horizontal_wrapped(|ui| {
        for (key, label) in hints {
            ui.spacing_mut().item_spacing.x = SPACE_XS;
            key_badge(ui, &key.replace('⌘', cmd));
            ui.label(RichText::new(*label).size(theme::TEXT_SMALL).color(p.muted));
            ui.add_space(SPACE_M - SPACE_XS);
        }
    });
}

fn preview_panel(ui: &mut egui::Ui, preview: Option<&str>) {
    let p = theme::of(ui);
    // Inset rather than lifted: no shadow.
    card_frame(ui, p.sunken, Stroke::new(1.0, p.border))
        .shadow(egui::Shadow::NONE)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(icon(icons::EYE, 14.0, p.muted));
                ui.label(
                    RichText::new("PREVIEW")
                        .font(theme::semibold(theme::TEXT_SMALL))
                        .color(p.muted),
                );
            });
            ScrollArea::both()
                .id_salt("preview")
                .max_height(420.0)
                .show(ui, |ui| match preview {
                    Some(preview) => {
                        ui.label(
                            RichText::new(preview)
                                .font(FontId::monospace(theme::TEXT_MONO))
                                .color(p.text),
                        );
                    }
                    None => {
                        ui.label(
                            RichText::new("Hover an option to see its preview.").color(p.muted),
                        );
                    }
                });
        });
}

/// A sidebar entry: title, progress and age, flag for disconnected rounds.
fn round_entry(ui: &egui::Ui, round: &RoundSummary, selected: bool) -> egui::text::LayoutJob {
    use egui::text::{LayoutJob, TextFormat};
    let p = theme::of(ui);
    let mut job = LayoutJob::default();
    let title_color = if selected { p.text_strong } else { p.text };
    let name = round.title.as_deref().unwrap_or(&round.ticket);
    job.append(
        name,
        0.0,
        TextFormat::simple(theme::semibold(theme::TEXT_BUTTON), title_color),
    );
    let mut meta = format!(
        "\n{}/{} answered · {}",
        round.answered,
        round.total,
        age(round.opened_at)
    );
    if !round.connected {
        meta.push_str(" · ⚠ disconnected");
    }
    let meta_color = if round.connected { p.muted } else { p.warn };
    job.append(
        &meta,
        0.0,
        TextFormat::simple(FontId::proportional(theme::TEXT_SMALL), meta_color),
    );
    job
}

/// The "New" badge of a round the user has not looked at, laid out inside its sidebar entry.
fn new_badge(ui: &egui::Ui) -> egui::Atom<'static> {
    badge(ui, "New", theme::of(ui).accent)
}

/// A filled badge with `text`, laid out inside a sidebar entry.
fn badge(ui: &egui::Ui, text: &str, fill: Color32) -> egui::Atom<'static> {
    let p = theme::of(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        theme::semibold(theme::TEXT_SMALL),
        p.on_accent,
    );
    let padding = egui::vec2(SPACE_S, 2.0);
    egui::Atom::paint(galley.size() + 2.0 * padding, move |ui, args| {
        let painter = ui.painter();
        painter.rect_filled(args.rect, theme::RADIUS_PILL, fill);
        painter.galley(args.rect.min + padding, galley.clone(), p.on_accent);
    })
}

/// A History entry: title, Agent Session, and when the round finished.
fn history_entry(ui: &egui::Ui, entry: &HistoryEntry, selected: bool) -> egui::text::LayoutJob {
    use egui::text::{LayoutJob, TextFormat};
    let p = theme::of(ui);
    let mut job = LayoutJob::default();
    let title_color = if selected { p.text_strong } else { p.text };
    job.append(
        entry.title.as_deref().unwrap_or(&entry.ticket),
        0.0,
        TextFormat::simple(theme::semibold(theme::TEXT_BUTTON), title_color),
    );
    job.append(
        &format!(
            "\n{}\n{} {} · {}/{} answered",
            entry.session,
            outcome_verb(entry.outcome),
            time::clock(entry.finished_at),
            entry.answered,
            entry.total
        ),
        0.0,
        TextFormat::simple(FontId::proportional(theme::TEXT_SMALL), p.muted),
    );
    job
}

/// "answered" or "cancelled", as in "answered 14:50".
fn outcome_verb(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Submitted => "answered",
        Outcome::Cancelled => "cancelled",
    }
}

fn outcome_label(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Submitted => "Answered",
        Outcome::Cancelled => "Cancelled",
    }
}

fn note_id(ticket: &str, index: usize) -> egui::Id {
    egui::Id::unique(("note", ticket, index))
}

fn cmd_symbol() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl+"
    }
}

/// "just now", "5 min ago", "2 h ago".
fn age(since: SystemTime) -> String {
    let secs = since.elapsed().map(|d| d.as_secs()).unwrap_or(0);
    match secs {
        0..60 => "just now".to_owned(),
        60..3600 => format!("{} min ago", secs / 60),
        _ => format!("{} h ago", secs / 3600),
    }
}

fn filter_id() -> egui::Id {
    egui::Id::unique("filter")
}

/// Where the frame's filter terms are kept for [`marked`].
fn filter_terms_id() -> egui::Id {
    egui::Id::unique("filter-terms")
}

fn body_font(ui: &egui::Ui) -> FontId {
    egui::TextStyle::Body.resolve(ui.style())
}

/// `text` in `font` and `color`, with the hits of the filter terms highlighted.
fn marked(ui: &egui::Ui, text: &str, font: FontId, color: Color32) -> egui::text::LayoutJob {
    use egui::text::{LayoutJob, TextFormat};
    let terms: Vec<String> = ui
        .ctx()
        .data(|d| d.get_temp(filter_terms_id()))
        .unwrap_or_default();
    let plain = TextFormat::simple(font.clone(), color);
    let mut job = LayoutJob::default();
    let mut at = 0;
    for hit in crate::search::highlights(text, &terms) {
        job.append(&text[at..hit.start], 0.0, plain.clone());
        job.append(
            &text[hit.clone()],
            0.0,
            TextFormat {
                background: theme::tint(theme::of(ui).accent, 0.35),
                ..plain.clone()
            },
        );
        at = hit.end;
    }
    job.append(&text[at..], 0.0, plain);
    job
}

/// The theme switcher: System, Dark, Light (laid out right to left).
/// A one-line label that takes at most `width`, shortened with "…" (full text on hover).
fn truncated_label(ui: &mut egui::Ui, text: RichText, width: f32) {
    ui.allocate_ui_with_layout(
        egui::vec2(width.max(0.0), ui.available_height()),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| ui.add(egui::Label::new(text).truncate()),
    );
}

fn theme_buttons(ui: &mut egui::Ui) {
    let current = ui.ctx().options(|o| o.theme_preference);
    for (preference, image, hint) in [
        (egui::ThemePreference::Light, icons::THEME_LIGHT, "Light"),
        (egui::ThemePreference::Dark, icons::THEME_DARK, "Dark"),
        (
            egui::ThemePreference::System,
            icons::THEME_SYSTEM,
            "Follow the system",
        ),
    ] {
        let selected = current == preference;
        let response = ui
            .add(
                egui::Button::image(button_icon(image))
                    .image_tint_follows_text_color(true)
                    .selected(selected)
                    .with_class(theme::SEGMENT),
            )
            .on_hover_text(hint);
        // The button has no text, so name it for screen readers; the tooltip doesn't.
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, hint)
        });
        if response.clicked() {
            ui.ctx().set_theme(preference);
        }
    }
}
