mod dialogs;
mod grapheme;
mod header;
mod icons;
mod image_card;
mod image_source;
mod images;
#[cfg(target_os = "linux")]
mod linux_emoji_font;
#[cfg(target_os = "macos")]
mod macos_text_input;
mod settings;
#[cfg(test)]
mod tests;
mod theme;
mod time;
mod visible_source;

use std::{
    collections::HashSet,
    path::PathBuf,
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
use egui_commonmark::{CommonMarkCache, CommonMarkViewer, SearchOptions};

use crate::{
    config::{self, Config},
    desk::{
        Desk, DeskEvent, FinishedView, HistoryEntry, OptionView, QuestionState, QuestionView,
        RedeliveryView, RoundSummary, RoundView, SessionView, Step, StorageSettings,
    },
    format::Outcome,
    server::ServerControl,
    store::{RoundId, SkippedFile, for_log},
};
use dialogs::Dialog;
use grapheme::GraphemeText;
use icons::{button_icon, icon};
use image_card::{draw_image, show_and_take_tapped_source};
use images::{Images, QuestionKey};
use settings::SettingsForm;
use theme::{SPACE_L, SPACE_M, SPACE_S, SPACE_XS, SPACE_XXS};
use visible_source::visible_source;

const ZOOM_KEY: &str = "zoom_factor";
const HISTORY_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);
const FILTER_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::F);
const MAX_LINK_CHARS_IN_NOTICE: usize = 200;
const MAX_TITLE_CHARS_ON_PAGE: usize = 80;
const MAX_AGENT_CHARS_ON_PAGE: usize = 40;
const MAX_AGENTS_ON_PAGE: usize = 2;
const SECONDS_UNTIL_A_DECISION_IS_MEANT: f64 = 0.5;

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
            .with_inner_size(theme::WINDOW)
            .with_min_inner_size(theme::WINDOW_MIN)
            .with_title("Question Desk")
            .with_icon(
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
            #[cfg(target_os = "linux")]
            linux_emoji_font::install(&cc.egui_ctx);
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
            Ok(Box::new(App::new(desk, server, config, status, attention)))
        }),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct HoveredOption {
    round: RoundId,
    question: usize,
    option: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoteFocus {
    Enter,
    Leave,
}

struct PageBanner {
    request: RedeliveryView,
    more_requests: bool,
    shown_since: f64,
}

const MAX_HITS_IN_BODY: usize = 1000;

struct App {
    desk: Desk,
    server: ServerControl,
    config: Config,
    config_path: Option<PathBuf>,
    storage: StorageSettings,
    status: String,
    attention: Arc<AtomicBool>,
    restore_window_level: bool,
    sidebar_open: bool,
    page_banner: Option<PageBanner>,
    history_open: bool,
    history_header_height: f32,
    filter: String,
    export: Option<RoundId>,
    notice: Option<String>,
    dialog: Option<Dialog>,
    settings: Option<SettingsForm>,
    closing: bool,
    hovered_option: Option<HoveredOption>,
    note_focus: Option<NoteFocus>,
    markdown: CommonMarkCache,
    searched_bodies: HashSet<(QuestionKey, egui::Id)>,
    shown_question: Option<QuestionKey>,
    scroll_to_first_hit: bool,
    images: Images,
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
        if let Some(zoom) = self.zoom {
            storage.set_string(ZOOM_KEY, zoom.to_string());
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

impl App {
    fn new(
        desk: Desk,
        server: ServerControl,
        config: Config,
        status: String,
        attention: Arc<AtomicBool>,
    ) -> Self {
        Self {
            desk,
            server,
            storage: config.storage(),
            config,
            config_path: config::path(),
            status,
            attention,
            restore_window_level: false,
            sidebar_open: true,
            page_banner: None,
            history_open: false,
            history_header_height: theme::HISTORY_HEADER,
            filter: String::new(),
            export: None,
            notice: None,
            dialog: None,
            settings: None,
            closing: false,
            hovered_option: None,
            note_focus: None,
            markdown: CommonMarkCache::default(),
            searched_bodies: HashSet::new(),
            shown_question: None,
            scroll_to_first_hit: false,
            images: Images::default(),
            zoom: None,
        }
    }

    fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.zoom = Some(ctx.zoom_factor());
        self.request_attention(&ctx);
        self.handle_close_request(&ctx);

        self.images
            .retain(|key| self.desk.has_round(&key.round, key.round_opened_at));
        self.searched_bodies.retain(|(key, id)| {
            let exists = self.desk.has_round(&key.round, key.round_opened_at);
            if !exists {
                self.markdown.clear_viewer(id);
            }
            exists
        });

        let terms = self.desk.filter_terms();
        self.scroll_to_first_hit |= terms != filter_terms(&ctx);
        ctx.data_mut(|d| d.insert_temp(filter_terms_id(), terms));
        let sessions = self.desk.sessions();
        let open_count = self.desk.open_count();
        let redeliveries = self.desk.redeliveries();
        let history = self.desk.history();
        let round = self.desk.current();
        let open_round = round.as_ref().filter(|r| r.finished.is_none());
        let shown_question = open_round.and_then(|r| match r.step {
            Step::Question(i) => Some(QuestionKey::new(r, i)),
            Step::Review => None,
        });
        self.scroll_to_first_hit |= shown_question != self.shown_question;
        self.shown_question = shown_question;

        let p = theme::of(ui);
        let bar = Frame::new()
            .fill(p.panel)
            .inner_margin(Margin::symmetric(SPACE_L as i8, SPACE_S as i8));
        egui::Panel::top("top").frame(bar).show(ui, |ui| {
            self.top_bar(ui, round.as_ref(), waiting_count(open_count, &redeliveries))
        });
        if let Some(round) = open_round {
            egui::Panel::bottom("footer")
                .frame(bar.inner_margin(Margin::symmetric(SPACE_L as i8, SPACE_M as i8)))
                .show(ui, |ui| self.footer(ui, round));
        }
        let mut sidebar_open = self.sidebar_open;
        egui::Panel::left("sidebar")
            .resizable(true)
            .default_size(theme::SIDEBAR)
            .min_size(theme::SIDEBAR_MIN)
            .frame(Frame::new().fill(p.panel).inner_margin(SPACE_M))
            .show_collapsible(ui, &mut sidebar_open, |ui| {
                self.sidebar(
                    ui,
                    &sessions,
                    open_count,
                    &redeliveries,
                    &history,
                    round.as_ref(),
                )
            });
        self.sidebar_open = sidebar_open;
        let on_page = redeliveries.split_first().filter(|_| !self.sidebar_open);
        let drawn = self
            .page_banner
            .as_ref()
            .map(|b| (&b.request, b.more_requests));
        if drawn != on_page.map(|(oldest, others)| (oldest, !others.is_empty())) {
            self.images.ignore_taps_for_a_moment(&ctx);
        }
        match on_page {
            Some((oldest, others)) => {
                self.page_redelivery_banner(ui, oldest, others.len());
            }
            // The page's widgets would get new ids when the banner comes or goes, and lose the focus.
            None => {
                self.page_banner = None;
                ui.skip_ahead_auto_ids(1);
            }
        }
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(p.bg)
                    .inner_margin(Margin::symmetric(0, SPACE_L as i8)),
            )
            .show(ui, |ui| {
                page_column(ui, |ui| match &round {
                    None => self.empty_state(ui, open_count, &redeliveries),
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
        if self.notice.is_none() {
            self.notice = skipped_notice(&self.desk.take_skipped());
        }
        self.settings_dialog(&ctx);
        self.dialogs(&ctx, round.as_ref());
        self.notice_dialog(&ctx);
        if let Some(id) = self.export.take() {
            self.export_round(&id);
        }
        if let Some(target) = take_last_link_not_to_open(&ctx) {
            self.copy_link_instead_of_opening(&ctx, target);
        }
    }

    fn copy_link_instead_of_opening(&mut self, ctx: &egui::Context, target: String) {
        let copied = format!(
            "Only web links open from here. Copied: {}",
            escaped_and_shortened(&target, visible_source)
        );
        self.notice = Some(match self.notice.take() {
            Some(notice) => format!("{notice}\n\n{copied}"),
            None => copied,
        });
        ctx.copy_text(visible_source(&target));
    }

    fn export_round(&mut self, id: &RoundId) {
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
            log::error!("cannot export question round {}: {e}", for_log(id.as_str()));
            self.notice = Some(format!(
                "The round could not be exported to {}: {e}",
                path.display()
            ));
        }
    }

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

    fn top_bar(&mut self, ui: &mut egui::Ui, round: Option<&RoundView>, waiting: usize) {
        ui.horizontal(|ui| {
            let compact = ui.available_width() < header::COMPACT_BELOW;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.top_bar_actions(ui, round, compact);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    self.top_bar_details(ui, round, waiting);
                });
            });
        });
    }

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
        theme_buttons(ui);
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
                header_chip(ui, &round.questions[i].header);
            }
            Step::Review => theme::neutral_chip(ui, "Review"),
        }
    }

    fn top_bar_details(&mut self, ui: &mut egui::Ui, round: Option<&RoundView>, waiting: usize) {
        let p = theme::of(ui);
        let waiting_unseen = !self.sidebar_open && waiting > 0;
        let (toggle, tip) = if self.sidebar_open {
            (icons::PANEL_CLOSE, "Hide open rounds".to_owned())
        } else if waiting_unseen {
            (
                icons::PANEL_OPEN,
                format!("Show open rounds ({waiting} waiting)"),
            )
        } else {
            (icons::PANEL_OPEN, "Show open rounds".to_owned())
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
        if waiting_unseen {
            theme::neutral_chip(ui, &waiting.to_string());
        }
        ui.add(icon(icons::LOGO, theme::ICON_LOGO, p.accent));
        let wordmark = RichText::new("Question Desk")
            .font(theme::semibold(theme::TEXT_BODY))
            .color(p.text_strong);
        let Some(round) = round else {
            ui.label(wordmark);
            return;
        };

        let gap = ui.spacing().item_spacing.x;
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
            separator: text_width(ui, "/", body.clone()),
            wordmark: text_width(ui, "Question Desk", semibold.clone()),
            session: text_width(ui, &round.session_label, body.clone()),
            title: round
                .title
                .as_deref()
                .map_or(0.0, |t| text_width(ui, t, semibold.clone())),
            times: text_width(ui, &times, FontId::proportional(theme::TEXT_SMALL)),
            warning_icon: if disconnected { theme::ICON } else { 0.0 },
            warning_text: if disconnected {
                text_width(ui, WARNING, body.clone())
            } else {
                0.0
            },
        };
        let plan = header::plan(ui.available_width(), gap, widths);

        if plan.wordmark {
            ui.label(wordmark);
        }
        if plan.session.is_some() || plan.title.is_some() {
            ui.label(RichText::new("/").color(p.border_strong));
        }
        if let Some(budget) = plan.session {
            truncated_label(
                ui,
                RichText::new(&round.session_label).color(p.muted),
                budget,
            );
        }
        if let (Some(title), Some(budget)) = (&round.title, plan.title) {
            truncated_label(
                ui,
                RichText::new(title).font(semibold).color(p.text),
                budget,
            );
        }
        if plan.times {
            ui.label(RichText::new(times).size(theme::TEXT_SMALL).color(p.muted));
        }
        if disconnected {
            const TIP: &str = "No Agent call is waiting for this round. Your answers are kept; \
                               the Agent can pick them up with its ticket.";
            let icon = ui.add(icon(icons::WARN, theme::ICON, p.warn));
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
        open_count: usize,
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
            let waiting = waiting_count(open_count, redeliveries);
            if waiting > 0 {
                theme::neutral_chip(ui, &waiting.to_string());
            }
        });
        ui.add_space(SPACE_XS);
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
                if open_count == 0 && redeliveries.is_empty() {
                    let button = egui::Button::new(RichText::new("Nothing waiting").color(p.muted))
                        .selected(current.is_none())
                        .with_class(theme::NAV)
                        .min_size(egui::vec2(ui.available_width(), 0.0));
                    if ui.add(button).clicked() {
                        self.desk.deselect();
                    }
                }
                for request in redeliveries {
                    let text = redelivery_text(
                        &request.requesters.join(", "),
                        &request.title,
                        request.delivered_at,
                    );
                    self.redelivery_banner(ui, request, &text, true);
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
                        self.round_menu(&response, &round.id, &session.session);
                    }
                }
                let listed = sessions.iter().map(|s| s.rounds.len()).sum();
                let hidden = open_count.saturating_sub(listed);
                if hidden > 0 {
                    self.hidden_rounds_hint(ui, hidden, listed > 0);
                }
            });
        self.history_section(ui, history, current);
    }

    fn hidden_rounds_hint(&mut self, ui: &mut egui::Ui, hidden: usize, others_listed: bool) {
        let rounds = match hidden {
            _ if others_listed => "more",
            1 => "open round",
            _ => "open rounds",
        };
        let text = format!("{hidden} {rounds} hidden by the filter");
        ui.add_space(SPACE_S);
        ui.label(
            RichText::new(text)
                .size(theme::TEXT_SMALL)
                .color(theme::of(ui).muted),
        );
        if ui.button("Show all").clicked() {
            self.filter.clear();
        }
    }

    fn filter_field(&mut self, ui: &mut egui::Ui) {
        let response = ui.add(
            TextEdit::singleline(&mut self.filter)
                .id(filter_id())
                .hint_text(format!("Filter rounds ({}F)", cmd_symbol()))
                .desired_width(f32::INFINITY),
        );
        // egui drops the focus on Esc itself, so check the frame it was lost in too.
        if (response.has_focus() || response.lost_focus())
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.filter.clear();
            response.surrender_focus();
        }
        self.desk.set_filter(&self.filter);
    }

    fn round_menu(&mut self, response: &egui::Response, id: &RoundId, session: &str) {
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

    fn page_redelivery_banner(
        &mut self,
        ui: &mut egui::Ui,
        oldest: &RedeliveryView,
        others: usize,
    ) {
        let now = ui.input(|i| i.time);
        let shown_since = match &self.page_banner {
            Some(banner) if banner.request == *oldest => banner.shown_since,
            _ => now,
        };
        self.page_banner = Some(PageBanner {
            request: oldest.clone(),
            more_requests: others > 0,
            shown_since,
        });
        let takes_clicks = now - shown_since >= SECONDS_UNTIL_A_DECISION_IS_MEANT;
        let full = redelivery_text(
            &oldest.requesters.join(", "),
            &oldest.title,
            oldest.delivered_at,
        );
        let short = redelivery_text(
            &shortened_agents(&oldest.requesters),
            &shortened_line(&oldest.title, MAX_TITLE_CHARS_ON_PAGE),
            oldest.delivered_at,
        );
        let frame = Frame::new().fill(theme::of(ui).bg).inner_margin(Margin {
            top: SPACE_L as i8,
            ..Margin::ZERO
        });
        egui::Panel::top("redelivery")
            .frame(frame)
            .show_separator_line(false)
            .show(ui, |ui| {
                page_column(ui, |ui| {
                    ui.push_id(&oldest.id, |ui| {
                        let text = self.redelivery_banner(ui, oldest, &short, takes_clicks);
                        if short != full {
                            text.on_hover_text(&full);
                        }
                    });
                    if others == 0 {
                        return;
                    }
                    let requests = if others == 1 { "request" } else { "requests" };
                    ui.add_space(SPACE_XS);
                    if ui.button(format!("{others} more {requests}")).clicked() {
                        self.sidebar_open = true;
                    }
                });
            });
    }

    fn redelivery_banner(
        &mut self,
        ui: &mut egui::Ui,
        request: &RedeliveryView,
        text: &str,
        takes_clicks: bool,
    ) -> egui::Response {
        let p = theme::of(ui);
        card_frame(
            theme::tint(p.warn, 0.12),
            Stroke::new(theme::BORDER, p.warn),
        )
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let text = ui
                .horizontal_wrapped(|ui| {
                    ui.add(icon(icons::WARN, theme::ICON, p.warn));
                    ui.label(RichText::new(text).color(p.text_strong))
                })
                .inner;
            ui.add_space(SPACE_XS);
            ui.horizontal(|ui| {
                let deliver = egui::Button::new("Deliver again").with_class(theme::PRIMARY);
                if ui.add(deliver).clicked() && takes_clicks {
                    self.desk.deliver_again(&request.id);
                }
                if ui.button("Decline").clicked() && takes_clicks {
                    self.desk.decline_redelivery(&request.id);
                }
            });
            text
        })
        .inner
    }

    fn empty_state(
        &mut self,
        ui: &mut egui::Ui,
        open_count: usize,
        redeliveries: &[RedeliveryView],
    ) {
        let p = theme::of(ui);
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() / 3.0);
            ui.add(icon(icons::INBOX, theme::ICON_EMPTY, p.muted));
            ui.add_space(SPACE_M);
            if open_count == 0 && redeliveries.is_empty() {
                ui.heading("No open questions");
            } else {
                if open_count > 0 {
                    let rounds = if open_count == 1 {
                        "round is"
                    } else {
                        "rounds are"
                    };
                    ui.heading(format!("{open_count} open {rounds} waiting"));
                }
                let agents: HashSet<&String> =
                    redeliveries.iter().flat_map(|r| &r.requesters).collect();
                let agents = agents.len();
                if agents > 0 {
                    let want = if agents == 1 {
                        "Agent wants"
                    } else {
                        "Agents want"
                    };
                    ui.heading(format!("{agents} {want} an earlier answer again"));
                }
                ui.add_space(SPACE_S);
                let show = egui::Button::new("Show open rounds").with_class(theme::PRIMARY);
                if ui.add(show).clicked() {
                    self.sidebar_open = true;
                    self.filter.clear();
                }
            }
            ui.add_space(SPACE_S);
            ui.label(RichText::new(&self.status).color(p.muted));
            if let Some(token) = &self.config.bearer_token {
                ui.label(RichText::new("Agents need the access token.").color(p.muted));
                ui.add_space(SPACE_XS);
                if ui.button("Copy token").clicked() {
                    ui.ctx().copy_text(token.clone());
                }
            }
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
                    .min_size(theme::FOOTER_BUTTON_MIN);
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
            ui.spacing_mut().item_spacing.x = SPACE_XS + SPACE_XXS;
            for (i, question) in round.questions.iter().enumerate() {
                let class = match question.state {
                    QuestionState::Current => Some(theme::STEP_CURRENT),
                    QuestionState::Answered => Some(theme::STEP_DONE),
                    QuestionState::Unanswered => None,
                };
                let button = egui::Button::new((i + 1).to_string())
                    .with_class(theme::STEP)
                    .with_class_if(class.unwrap_or_default(), class.is_some())
                    .min_size(theme::STEP_MIN);
                let response = ui.add(button).on_hover_text(&question.question);
                if question.has_filter_hit {
                    mark_step(ui, response.rect);
                }
                if response.clicked() {
                    self.desk.go_to(i);
                }
            }
            let review = round.step == Step::Review;
            let button = egui::Button::new("Review")
                .with_class(theme::STEP)
                .with_class_if(theme::STEP_CURRENT, review)
                .min_size(theme::STEP_MIN);
            if ui.add(button).clicked() {
                self.desk.review();
            }
        });
    }

    fn question_page(&mut self, ui: &mut egui::Ui, round: &RoundView, index: usize) {
        let p = theme::of(ui);
        let question = &round.questions[index];
        self.step_bar(ui, round);
        ui.add_space(SPACE_L);
        ScrollArea::vertical()
            .id_salt(("page", &round.id, index))
            .show(ui, |ui| {
                ui.label(marked(
                    ui,
                    &question.question,
                    theme::semibold(theme::TEXT_TITLE),
                    p.text_strong,
                ));
                ui.add_space(SPACE_S);
                if let Some(body) = &question.body {
                    card_frame(p.surface, Stroke::new(theme::BORDER, p.border)).show(ui, |ui| {
                        ScrollArea::vertical()
                            .id_salt(("body", &round.id, index))
                            .max_height(
                                (ui.ctx().content_rect().height() * 0.35)
                                    .max(theme::BODY_MIN_HEIGHT),
                            )
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                self.markdown_body(ui, round, index, body);
                            });
                    });
                    ui.add_space(SPACE_M);
                }
                if let Some(recommendation) = &question.recommendation_text {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(icon(icons::SPARKLES, theme::ICON, p.accent));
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
        let wide = ui.available_width() >= theme::WIDE_LAYOUT;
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

    fn preview(&self, round: &RoundView, question: &QuestionView, index: usize) -> Option<String> {
        let hovered = self
            .hovered_option
            .as_ref()
            .filter(|h| h.round == round.id && h.question == index)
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
        let on_this_question = |h: &HoveredOption| h.round == round.id && h.question == index;
        if hovered.is_some() || self.hovered_option.as_ref().is_some_and(on_this_question) {
            self.hovered_option = hovered.map(|option| HoveredOption {
                round: round.id.clone(),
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
            .id(note_id(&round.id, index))
            .hint_text(hint)
            .desired_rows(3)
            .margin(Margin::same(SPACE_M as i8))
            .desired_width(f32::INFINITY);
        let response = grapheme::show(ui, edit);
        if response.changed() {
            self.desk.set_note(&note);
        }
    }

    fn finished_page(&mut self, ui: &mut egui::Ui, round: &RoundView, finished: &FinishedView) {
        let p = theme::of(ui);
        ui.horizontal_wrapped(|ui| {
            let (mark, color) = match finished.outcome {
                Outcome::Submitted => (icons::DONE, p.success),
                Outcome::Cancelled => (icons::CLOSE, p.muted),
            };
            ui.add(icon(mark, theme::ICON_OUTCOME, color));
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
                    card_frame(p.surface, Stroke::new(theme::BORDER, p.border)).show(ui, |ui| {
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
            header_chip(ui, &question.header);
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
                self.markdown_body(ui, round, index, body);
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

    fn markdown_body(&mut self, ui: &mut egui::Ui, round: &RoundView, question: usize, body: &str) {
        let key = QuestionKey::new(round, question);
        let id = body_id(round, question);
        self.searched_bodies.insert((key.clone(), id));
        self.search_body(ui.ctx(), id, body);
        if round.finished.is_none() && std::mem::take(&mut self.scroll_to_first_hit) {
            self.scroll_body_to_first_hit(ui.ctx(), id);
        }
        self.markdown.image_fn = Some(draw_image);
        let states = self.images.states(ui.ctx(), &key);
        let hit = theme::filter_hit(theme::of(ui));
        let tapped = show_and_take_tapped_source(ui, states, |ui| {
            CommonMarkViewer::new()
                .explicit_image_uri_scheme(true)
                .search_match_color(hit)
                .search_active_match_color(hit)
                .show_with_id(id, ui, &mut self.markdown, body);
        });
        if let Some(source) = tapped {
            self.images
                .load_unless_tapped_too_soon(ui.ctx(), key, source);
        }
    }

    fn search_body(&mut self, ctx: &egui::Context, id: egui::Id, body: &str) {
        let pattern = crate::search::pattern(&filter_terms(ctx));
        let search = self.markdown.search_cache_mut(&id);
        if search.search_query == pattern {
            return;
        }
        search.search_query = pattern;
        search.search_options = SearchOptions::REGEX;
        self.markdown.update_search_matches(&id, body);
        let search = self.markdown.search_cache_mut(&id);
        search.search_ranges.dedup_by(|next, last| {
            let touches = (last.start..=last.end).contains(&next.start);
            if touches {
                last.end = last.end.max(next.end);
            }
            touches
        });
        search.search_ranges.truncate(MAX_HITS_IN_BODY);
        search.take_pending_scroll_to_active_match();
    }

    fn scroll_body_to_first_hit(&mut self, ctx: &egui::Context, id: egui::Id) {
        let search = self.markdown.search_cache_mut(&id);
        if search.search_ranges.is_empty() {
            return;
        }
        search.active_match = Some(0);
        search.sync_active_search_range();
        search.scroll_to_active_search_match();
        self.images.ignore_taps_for_a_moment(ctx);
    }

    fn review_page(&mut self, ui: &mut egui::Ui, round: &RoundView) {
        let p = theme::of(ui);
        self.step_bar(ui, round);
        ui.add_space(SPACE_L);
        ui.heading("Review your answers");
        let unanswered = round.unanswered().len();
        if unanswered > 0 {
            ui.horizontal(|ui| {
                ui.add(icon(icons::WARN, theme::ICON, p.warn));
                ui.label(
                    RichText::new(format!("{unanswered} question(s) unanswered")).color(p.warn),
                );
            });
        }
        ui.add_space(SPACE_S);
        ScrollArea::vertical()
            .id_salt(("review", &round.id))
            .show(ui, |ui| {
                for (i, question) in round.questions.iter().enumerate() {
                    let answered = question.answer.is_some();
                    let response = clickable_card(
                        ui,
                        |hovered| {
                            let border = match (answered, hovered) {
                                (false, _) => p.warn,
                                (true, true) => p.border_strong,
                                (true, false) => p.border,
                            };
                            let fill = if hovered { p.hover } else { p.surface };
                            (fill, Stroke::new(theme::BORDER, border))
                        },
                        |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let (mark, color) = if answered {
                                    (icons::DONE, p.success)
                                } else {
                                    (icons::WARN, p.warn)
                                };
                                ui.add(icon(mark, theme::ICON, color));
                                ui.label(RichText::new(format!("{}.", i + 1)).color(p.muted));
                                header_chip(ui, &question.header);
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

    fn shortcuts(&mut self, ctx: &egui::Context, round: &RoundView) {
        if self.modal_open() || ctx.memory(|m| m.has_focus(filter_id())) {
            return;
        }
        let note_focused = match round.step {
            Step::Question(i) => ctx.memory(|m| m.has_focus(note_id(&round.id, i))),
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
        let note = note_id(&round.id, index);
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

    /// egui would otherwise move focus to the next widget on Tab, and clear focus on Esc
    /// before `shortcuts` can tell that Esc was meant for the Note rather than for
    /// cancelling the round.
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
        let note_focused = ctx.memory(|m| m.has_focus(note_id(&round.id, index)));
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
}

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

fn skipped_notice(skipped: &[SkippedFile]) -> Option<String> {
    if skipped.is_empty() {
        return None;
    }
    let files: String = skipped
        .iter()
        .map(|file| format!("\n\n{}: {}", home_relative(&file.path), file.reason))
        .collect();
    Some(format!(
        "Some stored question rounds could not be loaded. Their files are left as they are:{files}"
    ))
}

fn home_relative(path: &std::path::Path) -> String {
    directories::BaseDirs::new()
        .and_then(|d| {
            path.strip_prefix(d.home_dir())
                .ok()
                .map(|p| format!("~/{}", p.display()))
        })
        .unwrap_or_else(|| path.display().to_string())
}

fn page_column(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    let side = ((ui.available_width() - theme::PAGE_WIDTH) / 2.0).max(SPACE_L * 2.0);
    let rect = ui
        .available_rect_before_wrap()
        .shrink2(egui::vec2(side, 0.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), add_contents);
}

/// egui hands every link that is still in the output after the frame to the system.
fn take_last_link_not_to_open(ctx: &egui::Context) -> Option<String> {
    ctx.output_mut(|o| {
        o.commands
            .extract_if(
                ..,
                |command| matches!(command, egui::OutputCommand::OpenUrl(open) if !is_web_link(&open.url)),
            )
            .filter_map(|command| match command {
                egui::OutputCommand::OpenUrl(open) => Some(open.url),
                _ => None,
            })
            .last()
    })
}

/// The crate that opens links takes one that does not parse for a file path. The parser skips
/// line breaks and extra slashes, but in egui's tooltip they, or a long user name, can push the
/// real host out of sight.
fn is_web_link(url: &str) -> bool {
    url.split_once("://").is_some_and(|(scheme, rest)| {
        ["http", "https"]
            .iter()
            .any(|web| scheme.eq_ignore_ascii_case(web))
            && !rest.starts_with(['/', '\\'])
    }) && url::Url::parse(url)
        .is_ok_and(|parsed| parsed.username().is_empty() && parsed.password().is_none())
        && visible_source(url) == url
}

fn escaped_and_shortened(text: &str, escape: fn(&str) -> String) -> String {
    let cheap_to_escape = shortened(text, MAX_LINK_CHARS_IN_NOTICE);
    shortened(&escape(&cheap_to_escape), MAX_LINK_CHARS_IN_NOTICE)
}

fn shortened(text: &str, max_chars: usize) -> String {
    match text.char_indices().nth(max_chars) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

fn shortened_line(text: &str, max_chars: usize) -> String {
    let line: Vec<_> = text.split_whitespace().collect();
    shortened(&line.join(" "), max_chars)
}

fn shortened_agents(agents: &[String]) -> String {
    let mut shown: Vec<_> = agents
        .iter()
        .take(MAX_AGENTS_ON_PAGE)
        .map(|agent| shortened_line(agent, MAX_AGENT_CHARS_ON_PAGE))
        .collect();
    if agents.len() > MAX_AGENTS_ON_PAGE {
        shown.push(format!("{} more", agents.len() - MAX_AGENTS_ON_PAGE));
    }
    shown.join(", ")
}

fn redelivery_text(agents: &str, title: &str, delivered_at: SystemTime) -> String {
    format!(
        "{agents} wants to receive answers for “{title}”, already delivered {}.",
        time::when(delivered_at)
    )
}

fn waiting_count(open_rounds: usize, redeliveries: &[RedeliveryView]) -> usize {
    open_rounds + redeliveries.len()
}

fn card_frame(fill: Color32, stroke: Stroke) -> Frame {
    Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(theme::RADIUS)
        .inner_margin(SPACE_M)
}

fn clickable_card(
    ui: &mut egui::Ui,
    style: impl Fn(bool) -> (Color32, Stroke),
    add_contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let (fill, stroke) = style(false);
    let mut prepared = card_frame(fill, stroke).begin(ui);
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
            (true, _) => (
                theme::tint(p.accent, 0.12),
                Stroke::new(theme::BORDER_THICK, p.accent),
            ),
            (false, true) => (p.hover, Stroke::new(theme::BORDER, p.border_strong)),
            (false, false) => (p.surface, Stroke::new(theme::BORDER, p.border)),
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

fn selection_mark(ui: &mut egui::Ui, multi_select: bool, selected: bool) {
    let p = theme::of(ui);
    let (rect, _) =
        ui.allocate_exact_size(egui::Vec2::splat(theme::SELECTION_MARK), Sense::hover());
    let painter = ui.painter();
    let (fill, stroke) = if selected {
        (p.accent, Stroke::new(theme::BORDER_THICK, p.accent))
    } else {
        (p.surface, Stroke::new(theme::BORDER_THICK, p.border_strong))
    };
    if multi_select {
        painter.rect(
            rect,
            theme::RADIUS_MARK,
            fill,
            stroke,
            egui::StrokeKind::Inside,
        );
        if selected {
            let inset = (theme::SELECTION_MARK - theme::ICON_SMALL) / 2.0;
            icon(icons::CHECK, theme::ICON_SMALL, p.on_accent).paint_at(ui, rect.shrink(inset));
        }
    } else {
        let radius = (theme::SELECTION_MARK - theme::BORDER_THICK) / 2.0;
        painter.circle(rect.center(), radius, fill, stroke);
        if selected {
            painter.circle_filled(rect.center(), theme::SELECTION_DOT_RADIUS, p.on_accent);
        }
    }
}

fn text_width(ui: &egui::Ui, text: &str, font: FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER)
        .size()
        .x
}

fn key_badge_frame(ui: &egui::Ui) -> Frame {
    let p = theme::of(ui);
    Frame::new()
        .fill(p.sunken)
        .stroke(Stroke::new(theme::BORDER, p.border))
        .corner_radius(theme::RADIUS_MARK)
        .inner_margin(Margin::symmetric(theme::KEY_BADGE_PADDING, 0))
}

fn key_badge(ui: &mut egui::Ui, key: &str) {
    let font = FontId::proportional(theme::TEXT_SMALL);
    let color = theme::of(ui).muted;
    key_badge_frame(ui).show(ui, |ui| {
        ui.label(RichText::new(key).font(font).color(color));
    });
}

fn unbreakable_key_hint(ui: &mut egui::Ui, key: &str, label: &str) {
    let font = FontId::proportional(theme::TEXT_SMALL);
    let color = theme::of(ui).muted;
    let badge_width =
        text_width(ui, key, font.clone()) + key_badge_frame(ui).total_margin().sum().x;
    let label_width = text_width(ui, label, font.clone());
    let spacing = ui.spacing();
    let size = egui::vec2(
        badge_width + spacing.item_spacing.x + label_width,
        spacing.interact_size.y,
    );
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(size, layout, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        key_badge(ui, key);
        ui.label(RichText::new(label).font(font).color(color));
    });
}

fn shortcut_hints(ui: &mut egui::Ui, step: Step) {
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
    ui.horizontal_wrapped(|ui| {
        for (key, label) in hints {
            ui.spacing_mut().item_spacing.x = SPACE_XS;
            unbreakable_key_hint(ui, &key_names(key), label);
            ui.add_space(SPACE_M - SPACE_XS);
        }
    });
}

fn preview_panel(ui: &mut egui::Ui, preview: Option<&str>) {
    let p = theme::of(ui);
    card_frame(p.sunken, Stroke::new(theme::BORDER, p.border)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.add(icon(icons::EYE, theme::ICON_SMALL, p.muted));
            ui.label(
                RichText::new("PREVIEW")
                    .font(theme::semibold(theme::TEXT_SMALL))
                    .color(p.muted),
            );
        });
        ScrollArea::both()
            .id_salt("preview")
            .max_height(theme::PREVIEW_MAX_HEIGHT)
            .show(ui, |ui| match preview {
                Some(preview) => {
                    ui.label(
                        RichText::new(preview)
                            .font(FontId::monospace(theme::TEXT_MONO))
                            .color(p.text),
                    );
                }
                None => {
                    ui.label(RichText::new("Hover an option to see its preview.").color(p.muted));
                }
            });
    });
}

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

fn new_badge(ui: &egui::Ui) -> egui::Atom<'static> {
    badge(ui, "New", theme::of(ui).accent)
}

fn badge(ui: &egui::Ui, text: &str, fill: Color32) -> egui::Atom<'static> {
    let p = theme::of(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        theme::semibold(theme::TEXT_SMALL),
        p.on_accent,
    );
    let padding = egui::vec2(SPACE_S, SPACE_XXS);
    egui::Atom::paint(galley.size() + 2.0 * padding, move |ui, args| {
        let painter = ui.painter();
        painter.rect_filled(args.rect, theme::RADIUS, fill);
        painter.galley(args.rect.min + padding, galley.clone(), p.on_accent);
    })
}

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
            entry.session_label,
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

fn note_id(round: &RoundId, index: usize) -> egui::Id {
    egui::Id::unique(("note", round, index))
}

fn key_names(symbols: &str) -> String {
    if cfg!(target_os = "macos") {
        symbols.to_owned()
    } else {
        symbols
            .replace('⌘', cmd_symbol())
            .replace('⇧', "Shift+")
            .replace('↩', "Enter")
    }
}

fn cmd_symbol() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl+"
    }
}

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

fn filter_terms_id() -> egui::Id {
    egui::Id::unique("filter-terms")
}

fn body_id(round: &RoundView, question: usize) -> egui::Id {
    let key = QuestionKey::new(round, question);
    egui::Id::unique(("body", round.finished.is_some(), key))
}

fn filter_terms(ctx: &egui::Context) -> Vec<String> {
    ctx.data(|d| d.get_temp(filter_terms_id()))
        .unwrap_or_default()
}

fn header_chip(ui: &mut egui::Ui, header: &str) {
    let p = theme::of(ui);
    let text = marked(ui, header, theme::semibold(theme::TEXT_SMALL), p.text);
    theme::chip_with(ui, text, p.press);
}

fn mark_step(ui: &egui::Ui, step: egui::Rect) {
    let mark = egui::Rect::from_min_size(
        step.left_bottom() + egui::vec2(0.0, SPACE_XXS),
        egui::vec2(step.width(), theme::STEP_HIT_HEIGHT),
    );
    ui.painter()
        .rect_filled(mark, theme::RADIUS, theme::of(ui).accent);
}

fn body_font(ui: &egui::Ui) -> FontId {
    egui::TextStyle::Body.resolve(ui.style())
}

fn marked(ui: &egui::Ui, text: &str, font: FontId, color: Color32) -> egui::text::LayoutJob {
    use egui::text::{LayoutJob, TextFormat};
    let terms = filter_terms(ui.ctx());
    let p = theme::of(ui);
    let plain = TextFormat::simple(font.clone(), color);
    let hit_color = if color == p.muted { p.text } else { color };
    let mut job = LayoutJob::default();
    let mut at = 0;
    for hit in crate::search::highlights(text, &terms) {
        job.append(&text[at..hit.start], 0.0, plain.clone());
        job.append(
            &text[hit.clone()],
            0.0,
            TextFormat {
                color: hit_color,
                background: theme::filter_hit(p),
                ..plain.clone()
            },
        );
        at = hit.end;
    }
    job.append(&text[at..], 0.0, plain);
    job
}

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
                    .with_class(theme::NAV),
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
