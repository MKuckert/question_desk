mod agent_texts;
mod filter_hits;
mod images;

use std::{collections::HashMap, path::Path, sync::Mutex};

use egui::load::{BytesLoadResult, BytesLoader, LoadError};

use super::*;
use crate::{
    desk::Attachment,
    schema::Question,
    store::{DraftAnswer, Status, Store, StoredRound},
};

const TOP_BAR: f32 = 40.0;

struct Window {
    ctx: egui::Context,
    app: App,
    texts: Vec<(String, egui::Rect)>,
    galleys: Vec<Arc<egui::Galley>>,
    pictures: Vec<(egui::TextureId, egui::Rect)>,
    fills: Vec<(Color32, egui::Rect)>,
    copied: Vec<String>,
    opened: Vec<egui::OpenUrl>,
    time: f64,
    size: [f32; 2],
}

impl Window {
    fn new(desk: Desk) -> Self {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut app = App::new(
            desk.clone(),
            ServerControl::new(desk),
            Config::default(),
            String::new(),
            Arc::default(),
        );
        app.config_path = None;
        let mut window = Self {
            ctx,
            app,
            texts: Vec::new(),
            galleys: Vec::new(),
            pictures: Vec::new(),
            fills: Vec::new(),
            copied: Vec::new(),
            opened: Vec::new(),
            time: 0.0,
            size: theme::WINDOW,
        };
        window.settle();
        window
    }

    fn frame(
        &mut self,
        events: Vec<egui::Event>,
        close_requested: bool,
    ) -> Vec<egui::ViewportCommand> {
        let root = egui::ViewportInfo {
            events: close_requested
                .then_some(egui::ViewportEvent::Close)
                .into_iter()
                .collect(),
            ..Default::default()
        };
        self.time += 1.0 / 60.0;
        let mut input = egui::RawInput {
            time: Some(self.time),
            events,
            viewports: [(egui::ViewportId::ROOT, root)].into_iter().collect(),
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                self.size.into(),
            )),
            ..Default::default()
        };
        eframe::App::raw_input_hook(&mut self.app, &self.ctx, &mut input);
        let mut output = self.ctx.run_ui(input, |ui| self.app.show(ui));
        output.textures_delta.clear();
        self.texts = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => {
                    let drawn = text.visual_bounding_rect();
                    // No system fonts here: a text like the macOS key "↩" may draw nothing.
                    let rect = if drawn.is_finite() {
                        drawn
                    } else {
                        text.galley.rect.translate(text.pos.to_vec2())
                    };
                    Some((text.galley.text().to_owned(), rect))
                }
                _ => None,
            })
            .collect();
        self.galleys = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.clone()),
                _ => None,
            })
            .collect();
        self.pictures = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) => {
                    let brush = rect.brush.as_ref()?;
                    Some((brush.fill_texture_id, rect.rect))
                }
                _ => None,
            })
            .collect();
        self.fills = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) => Some((rect.fill, rect.rect)),
                _ => None,
            })
            .collect();
        for command in output.platform_output.commands {
            match command {
                egui::OutputCommand::CopyText(text) => self.copied.push(text),
                egui::OutputCommand::OpenUrl(url) => self.opened.push(url),
                _ => {}
            }
        }
        output
            .viewport_output
            .remove(&egui::ViewportId::ROOT)
            .map(|viewport| viewport.commands)
            .unwrap_or_default()
    }

    fn settle(&mut self) {
        for _ in 0..3 {
            self.frame(vec![], false);
        }
    }

    fn press(&mut self, key: Key) {
        let event = egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![event], false);
        self.settle();
    }

    fn shows(&self, text: &str) -> bool {
        self.texts.iter().any(|(shown, _)| shown.contains(text))
    }

    fn sidebar_texts(&self) -> Vec<&str> {
        self.texts
            .iter()
            .filter(|(_, rect)| rect.right() < theme::SIDEBAR)
            .map(|(text, _)| text.as_str())
            .collect()
    }

    fn sidebar_shows(&self, text: &str) -> bool {
        self.sidebar_texts()
            .iter()
            .any(|shown| shown.contains(text))
    }

    fn open_rounds_chip(&self) -> &str {
        let texts = self.sidebar_texts();
        let heading = texts.iter().position(|t| *t == "OPEN ROUNDS").unwrap();
        texts[heading + 1]
    }

    fn collapse_sidebar(&mut self) {
        self.app.sidebar_open = false;
        self.finish_animations();
    }

    fn finish_animations(&mut self) {
        self.settle();
        self.time += 1.0;
        self.settle();
    }

    fn top_bar_texts(&self) -> Vec<&(String, egui::Rect)> {
        self.texts
            .iter()
            .filter(|(_, rect)| rect.top() < TOP_BAR)
            .collect()
    }

    fn count_beside_the_toggle(&self) -> Option<&str> {
        self.top_bar_texts()
            .into_iter()
            .map(|(text, _)| text.as_str())
            .find(|text| text.parse::<usize>().is_ok())
    }

    fn times_shown(&self, text: &str) -> usize {
        self.texts.iter().filter(|(t, _)| t.contains(text)).count()
    }

    fn filter(&mut self, text: &str) {
        self.focus(filter_id());
        self.type_text(text);
    }

    fn rect_of(&self, text: &str) -> egui::Rect {
        let rects: Vec<_> = self
            .texts
            .iter()
            .filter(|(shown, _)| shown == text)
            .map(|(_, rect)| *rect)
            .collect();
        assert_eq!(rects.len(), 1, "{text:?} in {:?}", self.texts);
        rects[0]
    }

    fn open_url(&mut self, url: &str) {
        self.ctx.open_url(egui::OpenUrl::same_tab(url));
        self.settle();
    }

    fn click(&mut self, text: &str) {
        self.click_with(text, egui::PointerButton::Primary);
    }

    fn click_with(&mut self, text: &str, button: egui::PointerButton) {
        self.click_at(self.rect_of(text).center(), button);
    }

    fn click_at(&mut self, pos: egui::Pos2, button: egui::PointerButton) {
        self.frame(vec![egui::Event::PointerMoved(pos)], false);
        for pressed in [true, false] {
            self.pointer_button(pos, button, pressed);
        }
        self.settle();
    }

    fn pointer_button(&mut self, pos: egui::Pos2, button: egui::PointerButton, pressed: bool) {
        let event = egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![event], false);
    }

    fn drag(&mut self, from: egui::Pos2, to: egui::Pos2) {
        self.frame(vec![egui::Event::PointerMoved(from)], false);
        for (pos, pressed) in [(from, true), (to, false)] {
            self.frame(vec![egui::Event::PointerMoved(pos)], false);
            self.pointer_button(pos, egui::PointerButton::Primary, pressed);
        }
        self.settle();
    }

    fn type_text(&mut self, text: &str) {
        self.frame(vec![egui::Event::Text(text.to_owned())], false);
        self.settle();
    }

    fn show_dialog(&mut self, dialog: Dialog) {
        self.app.dialog = Some(dialog);
        self.settle();
    }

    fn note(&self) -> String {
        self.app.desk.current().unwrap().questions[0].note.clone()
    }

    fn focus(&mut self, id: egui::Id) {
        self.ctx.memory_mut(|m| m.request_focus(id));
        self.settle();
    }
}

fn ask(desk: &Desk) -> Attachment {
    ask_question(
        desk,
        serde_json::json!({
            "question": "Which database?",
            "header": "Database",
            "options": [{ "label": "Postgres", "description": "" }, { "label": "SQLite", "description": "" }],
            "recommended": "Postgres"
        }),
    )
}

fn ask_question(desk: &Desk, question: serde_json::Value) -> Attachment {
    ask_round(
        desk,
        serde_json::json!({ "ticket": "db-1", "questions": [question] }),
    )
}

fn ask_titled(desk: &Desk, title: &str) -> Attachment {
    ask_round(
        desk,
        serde_json::json!({
            "ticket": title,
            "title": title,
            "questions": [{ "question": "Which one?", "header": "Choice" }]
        }),
    )
}

fn ask_round(desk: &Desk, round: serde_json::Value) -> Attachment {
    let input = crate::schema::parse_ask(round).unwrap();
    desk.ask(input, None).unwrap()
}

fn store_finished_round(data_dir: &Path, ticket: &str, days_ago: i64) {
    let finished = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(24 * days_ago);
    let round = StoredRound {
        id: ticket.into(),
        ticket: ticket.to_owned(),
        session: "Agent".to_owned(),
        title: Some(ticket.to_owned()),
        questions: vec![Question {
            question: "Q?".to_owned(),
            header: "H".to_owned(),
            body: None,
            options: vec![],
            multi_select: false,
            recommended: None,
        }],
        answers: vec![DraftAnswer::default()],
        step: Some(0),
        status: Status::Answered,
        opened_at: finished,
        finished_at: Some(finished),
        delivered_at: Some(finished),
    };
    Store::new(data_dir).save(&round).unwrap();
}

#[test]
fn esc_in_the_filter_clears_it_and_does_not_cancel_the_round() {
    let desk = Desk::default();
    let _agent = ask(&desk);
    let mut window = Window::new(desk);
    window.focus(filter_id());
    window.type_text("data");
    assert_eq!(window.app.filter, "data");

    window.press(Key::Escape);
    assert_eq!(window.app.filter, "");
    assert_eq!(window.app.dialog, None);

    window.press(Key::Escape);
    assert_eq!(window.app.dialog, Some(Dialog::Cancel));
}

#[test]
fn tab_enters_the_note_and_esc_leaves_it_without_cancelling_the_round() {
    let desk = Desk::default();
    let _agent = ask(&desk);
    let mut window = Window::new(desk);
    window.press(Key::Tab);
    window.type_text("small");
    assert_eq!(window.note(), "small");

    window.press(Key::Escape);
    window.type_text(" team");
    assert_eq!(window.note(), "small", "the Note lost the focus");
    assert_eq!(window.app.dialog, None);
}

#[test]
fn enter_accepts_the_recommendation_only_without_an_answer() {
    let desk = Desk::default();
    let _agent = ask(&desk);
    let mut window = Window::new(desk.clone());
    let selected = || -> Vec<bool> {
        let round = desk.current().unwrap();
        round.questions[0]
            .options
            .iter()
            .map(|o| o.selected)
            .collect()
    };
    desk.set_note("SQLite, we are small");
    window.press(Key::Enter);
    assert_eq!(selected(), [false, false]);

    desk.set_note("");
    window.press(Key::Enter);
    assert_eq!(selected(), [true, false]);
}

#[test]
fn enter_confirms_no_destructive_dialog() {
    let desk = Desk::default();
    let _agent = ask(&desk);
    let mut window = Window::new(desk.clone());
    let id = desk.current().unwrap().id;
    for dialog in [
        Dialog::Cancel,
        Dialog::Close,
        Dialog::CloseUnsaved(1),
        Dialog::DeleteRound(id),
        Dialog::DeleteSession("Agent".to_owned()),
        Dialog::ClearHistory,
        Dialog::SavePruning(Config::default()),
    ] {
        window.show_dialog(dialog.clone());
        window.press(Key::Enter);
        assert_eq!(window.app.dialog, Some(dialog));
        assert!(desk.has_open());
        window.press(Key::Escape);
        assert_eq!(window.app.dialog, None);
    }

    window.show_dialog(Dialog::SubmitUnanswered);
    window.press(Key::Enter);
    assert!(!desk.has_open());
}

#[test]
fn a_confirmation_over_the_settings_gets_the_keys() {
    let mut window = Window::new(Desk::default());
    window.app.open_settings();
    window.settle();
    window.show_dialog(Dialog::ClearHistory);

    window.press(Key::Enter);
    let form = window.app.settings.as_ref().expect("settings stay open");
    assert_eq!(form.error, None, "Enter did not try to save");
    assert_eq!(window.app.dialog, Some(Dialog::ClearHistory));

    window.press(Key::Escape);
    assert_eq!(window.app.dialog, None);
    assert!(window.app.settings.is_some());

    window.press(Key::Escape);
    assert!(window.app.settings.is_none());
}

#[test]
fn a_new_retention_deletes_rounds_only_once_the_settings_are_saved() {
    let data = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    store_finished_round(data.path(), "old", 100);
    let desk = Desk::with_store(Store::new(data.path()));
    let mut window = Window::new(desk.clone());
    let config = Config {
        port: 0,
        retention_days: 30,
        data_dir: Some(elsewhere.path().to_owned()),
        ..Config::default()
    };
    window.app.open_settings();

    let blocker = data.path().join("not-a-dir");
    std::fs::write(&blocker, "").unwrap();
    window.app.config_path = Some(blocker.join("config.toml"));
    window.app.apply_settings(config.clone());
    let form = window.app.settings.as_ref().expect("settings stay open");
    assert!(form.error.as_ref().unwrap().contains("saving failed"));
    assert_eq!(desk.history().len(), 1);

    window.app.config_path = Some(data.path().join("config.toml"));
    window.app.apply_settings(config);
    assert!(window.app.settings.is_none());
    assert!(desk.history().is_empty());

    let _agent = ask(&desk);
    desk.flush();
    assert!(
        data.path().join("rounds/db-1.json").exists(),
        "the new folder waits for the restart"
    );
}

#[test]
fn closing_asks_only_if_open_rounds_would_be_lost() {
    let data = tempfile::tempdir().unwrap();
    for (desk, expected) in [
        (Desk::default(), Some(Dialog::Close)),
        (Desk::with_store(Store::new(data.path())), None),
    ] {
        let _agent = ask(&desk);
        let mut window = Window::new(desk);
        let commands = window.frame(vec![], true);
        assert_eq!(window.app.dialog, expected);
        assert_eq!(
            commands.contains(&egui::ViewportCommand::CancelClose),
            expected.is_some()
        );
    }
}

#[test]
fn a_new_round_raises_the_window_without_taking_the_focus() {
    use egui::{ViewportCommand, WindowLevel};
    let mut window = Window::new(Desk::default());
    window.app.attention.store(true, Ordering::Relaxed);
    let raised = window.frame(vec![], false);
    assert!(raised.contains(&ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop)));
    assert!(!raised.contains(&ViewportCommand::Focus));

    let next = window.frame(vec![], false);
    assert!(next.contains(&ViewportCommand::WindowLevel(WindowLevel::Normal)));
}

#[test]
fn a_filter_that_hides_some_open_rounds_says_how_many() {
    let desk = Desk::default();
    let _agents = ["Caching", "Database"].map(|title| ask_titled(&desk, title));
    let mut window = Window::new(desk);
    assert!(!window.shows("hidden by the filter"));

    window.filter("cach");

    assert_eq!(window.open_rounds_chip(), "2");
    assert!(window.sidebar_shows("Caching"));
    assert!(window.sidebar_shows("1 more hidden by the filter"));
}

#[test]
fn a_filter_that_hides_every_open_round_does_not_say_nothing_waits() {
    let desk = Desk::default();
    let _first = ask_titled(&desk, "Caching");
    let mut window = Window::new(desk.clone());
    window.filter("nomatch");
    assert!(window.sidebar_shows("1 open round hidden by the filter"));

    let _second = ask_titled(&desk, "Database");
    window.settle();

    assert_eq!(window.open_rounds_chip(), "2");
    assert!(window.sidebar_shows("2 open rounds hidden by the filter"));
    assert!(!window.shows("Nothing waiting"));
}

#[test]
fn a_new_round_hidden_by_the_filter_is_counted_and_leaves_the_filter_alone() {
    let desk = Desk::default();
    let _first = ask_titled(&desk, "Caching");
    let mut window = Window::new(desk.clone());
    window.filter("cach");
    assert_eq!(window.open_rounds_chip(), "1");

    let _agents = ["Database", "Logging"].map(|title| ask_titled(&desk, title));
    window.settle();

    assert_eq!(window.open_rounds_chip(), "3");
    assert!(window.sidebar_shows("2 more hidden by the filter"));
    assert_eq!(window.app.filter, "cach");
}

#[test]
fn show_all_clears_the_filter_without_focusing_it() {
    let desk = Desk::default();
    let _agents = ["Caching", "Database"].map(|title| ask_titled(&desk, title));
    let mut window = Window::new(desk);
    window.filter("nomatch");

    window.click("Show all");

    assert_eq!(window.app.filter, "");
    assert!(window.sidebar_shows("Caching") && window.sidebar_shows("Database"));
    assert!(!window.shows("hidden by the filter"));
    assert!(!window.ctx.memory(|m| m.has_focus(filter_id())));
}

#[test]
fn the_empty_page_brings_a_hidden_open_round_into_view() {
    let desk = Desk::default();
    let _agent = ask_titled(&desk, "Caching");
    let mut window = Window::new(desk.clone());
    window.filter("nomatch");
    window.app.sidebar_open = false;
    desk.deselect();
    window.settle();
    assert!(!window.shows("No open questions"));
    assert!(window.shows("1 open round is waiting"));

    window.click("Show open rounds");
    window.time += 1.0;
    window.settle();

    assert_eq!(window.app.filter, "");
    assert!(window.app.sidebar_open);
    assert!(window.sidebar_shows("Caching"));
}

#[test]
fn the_empty_page_names_the_agents_that_want_an_earlier_answer_again() {
    let dir = tempfile::tempdir().unwrap();
    store_finished_round(dir.path(), "old", 0);
    let desk = Desk::with_store(Store::new(dir.path()));
    let _again = desk.pickup("old", None).unwrap();
    let mut window = Window::new(desk.clone());
    assert_eq!(window.open_rounds_chip(), "1");
    assert!(!window.shows("No open questions"));
    assert!(!window.shows("Nothing waiting"));
    assert!(!window.shows("waiting"));
    assert!(window.shows("1 Agent wants an earlier answer again"));

    let _agents = ["Database", "Logging"].map(|title| ask_titled(&desk, title));
    desk.deselect();
    window.settle();
    assert_eq!(window.open_rounds_chip(), "3");
    assert!(window.shows("2 open rounds are waiting"));
    assert!(window.shows("1 Agent wants an earlier answer again"));
}

#[test]
fn nothing_open_and_nothing_pending_says_so_with_and_without_a_filter() {
    let mut window = Window::new(Desk::default());
    for filter in ["", "nomatch"] {
        window.filter(filter);
        assert!(window.sidebar_shows("Nothing waiting"), "{filter:?}");
        assert!(window.shows("No open questions"), "{filter:?}");
        assert!(!window.shows("hidden by the filter"), "{filter:?}");
        assert!(!window.shows("Show open rounds"), "{filter:?}");
    }
}

#[test]
fn the_hint_about_hidden_rounds_fits_the_narrowest_sidebar_in_both_themes() {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let desk = Desk::default();
        let _agents: Vec<_> = (0..12)
            .map(|n| ask_titled(&desk, &format!("Round-{n}")))
            .collect();
        let mut window = Window::new(desk);
        window.ctx.set_theme(theme);
        window.filter("nomatch");
        window.drag(
            egui::pos2(theme::SIDEBAR, 400.0),
            egui::pos2(theme::SIDEBAR_MIN, 400.0),
        );

        let edge = theme::SIDEBAR_MIN - SPACE_M + 1.0;
        let history_count = window.rect_of("0");
        assert!(history_count.right() <= edge, "the sidebar is narrow");
        for text in ["12 open rounds hidden by the filter", "Show all"] {
            let rect = window.rect_of(text);
            assert!(rect.left() >= SPACE_M && rect.right() <= edge, "{rect:?}");
        }
    }
}

fn desk_with_delivered_rounds(tickets: &[&str]) -> (tempfile::TempDir, Desk) {
    let dir = tempfile::tempdir().unwrap();
    for ticket in tickets {
        store_finished_round(dir.path(), ticket, 0);
    }
    let desk = Desk::with_store(Store::new(dir.path()));
    (dir, desk)
}

#[test]
fn a_request_shows_above_every_page_only_while_the_sidebar_is_collapsed() {
    let (_dir, desk) = desk_with_delivered_rounds(&["Caching"]);
    let _again = desk.pickup("Caching", None).unwrap();
    let mut window = Window::new(desk.clone());
    window.collapse_sidebar();
    assert!(window.shows("1 Agent wants an earlier answer again"));
    assert_eq!(window.times_shown("wants to receive answers"), 1);

    let _agent = ask(&desk);
    window.settle();
    assert!(window.shows("Which database?"));
    assert_eq!(window.times_shown("wants to receive answers"), 1);

    desk.review();
    window.settle();
    assert!(window.shows("Review your answers"));
    assert_eq!(window.times_shown("wants to receive answers"), 1);

    let round = desk.current().unwrap().id;
    desk.submit();
    desk.select(&round);
    window.settle();
    assert!(window.shows("Reopen and change answers"));
    assert_eq!(window.times_shown("wants to receive answers"), 1);

    window.app.sidebar_open = true;
    window.finish_animations();
    assert_eq!(window.times_shown("wants to receive answers"), 1);
    assert!(window.rect_of("Deliver again").right() < theme::SIDEBAR);
}

#[test]
fn both_decisions_on_the_page_answer_the_request() {
    for (button, delivers) in [("Deliver again", true), ("Decline", false)] {
        let (_dir, desk) = desk_with_delivered_rounds(&["Caching"]);
        let mut again = desk.pickup("Caching", None).unwrap();
        let mut window = Window::new(desk);
        window.collapse_sidebar();

        window.click(button);

        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let answer = runtime.block_on(again.finished());
        assert_eq!(answer.is_ok(), delivers, "{button}");
        assert!(!window.shows("wants to receive answers"), "{button}");
        assert!(!window.app.sidebar_open, "{button}");
    }
}

#[test]
fn the_page_shows_the_oldest_request_and_the_next_one_after_a_decision() {
    let (_dir, desk) = desk_with_delivered_rounds(&["Caching", "Database", "Logging"]);
    let mut window = Window::new(desk.clone());
    window.collapse_sidebar();
    let _agents = ["Logging", "Caching", "Database"].map(|ticket| {
        let again = desk.pickup(ticket, None).unwrap();
        window.settle();
        assert!(window.shows("“Logging”"), "a later request takes its place");
        again
    });
    assert!(window.shows("2 more requests"));

    window.time += 1.0;
    window.click("Decline");
    assert!(window.shows("“Caching”") && !window.shows("“Logging”"));

    window.click("1 more request");
    window.finish_animations();
    assert!(window.app.sidebar_open);
    assert!(window.sidebar_shows("“Caching”") && window.sidebar_shows("“Database”"));

    window.collapse_sidebar();
    window.click("Deliver again");
    assert!(window.shows("“Database”") && !window.shows("more request"));
}

#[test]
fn the_collapsed_sidebar_counts_what_waits_whatever_the_filter() {
    let (_dir, desk) = desk_with_delivered_rounds(&["Caching"]);
    let mut window = Window::new(desk.clone());
    window.collapse_sidebar();
    assert_eq!(window.count_beside_the_toggle(), None);

    let _agents = ["Database", "Logging"].map(|title| ask_titled(&desk, title));
    let _again = desk.pickup("Caching", None).unwrap();
    window.settle();
    assert_eq!(window.count_beside_the_toggle(), Some("3"));

    window.app.sidebar_open = true;
    window.finish_animations();
    assert_eq!(window.count_beside_the_toggle(), None);

    window.filter("nomatch");
    window.collapse_sidebar();
    assert_eq!(window.count_beside_the_toggle(), Some("3"));
}

#[test]
fn an_arriving_request_leaves_the_keyboard_alone() {
    let (_dir, desk) = desk_with_delivered_rounds(&["Caching", "Database"]);
    let _agent = ask(&desk);
    let mut window = Window::new(desk.clone());
    window.collapse_sidebar();
    window.press(Key::Tab);
    window.type_text("small");

    let _first = desk.pickup("Caching", None).unwrap();
    window.settle();
    assert!(window.shows("wants to receive answers"));
    window.type_text(" team");
    assert_eq!(window.note(), "small team");

    window.press(Key::Escape);
    window.press(Key::Num2);
    assert!(desk.current().unwrap().questions[0].options[1].selected);
    assert_eq!(desk.redeliveries().len(), 1);
}

#[test]
fn an_arriving_request_keeps_the_focus_on_any_widget_of_the_page() {
    let (_dir, desk) = desk_with_delivered_rounds(&["Caching"]);
    let _agent = ask(&desk);
    desk.review();
    let mut window = Window::new(desk.clone());
    window.collapse_sidebar();
    let focusable = |window: &mut Window| -> HashSet<egui::Id> {
        (0..30)
            .filter_map(|_| {
                window.press(Key::Tab);
                window.ctx.memory(|m| m.focused())
            })
            .collect()
    };
    let before = focusable(&mut window);

    let _again = desk.pickup("Caching", None).unwrap();
    window.settle();

    let after = focusable(&mut window);
    assert!(after.len() > before.len(), "the banner's buttons are new");
    assert!(before.is_subset(&after));
}

#[test]
fn enter_accepts_the_recommendation_below_a_request() {
    let (_dir, desk) = desk_with_delivered_rounds(&["Caching"]);
    let _agent = ask(&desk);
    let mut window = Window::new(desk.clone());
    window.collapse_sidebar();
    let _again = desk.pickup("Caching", None).unwrap();
    window.finish_animations();

    window.press(Key::Enter);

    let round = desk.sessions().remove(0).rounds.remove(0);
    assert_eq!(round.answered, 1);
    assert_eq!(desk.redeliveries().len(), 1);
}

#[test]
fn a_click_on_a_banner_that_just_appeared_decides_nothing() {
    let (_dir, desk) = desk_with_delivered_rounds(&["Caching", "Database"]);
    let mut window = Window::new(desk.clone());
    window.collapse_sidebar();
    let _agents = ["Caching", "Database"].map(|ticket| {
        let again = desk.pickup(ticket, None).unwrap();
        window.settle();
        again
    });
    window.click("Deliver again");
    assert_eq!(desk.redeliveries().len(), 2, "it just arrived");

    window.time += 1.0;
    window.click("Deliver again");
    window.click("Deliver again");
    assert_eq!(desk.redeliveries().len(), 1, "the next one just moved up");

    window.time += 1.0;
    window.click("Deliver again");
    assert!(desk.redeliveries().is_empty());
}

#[test]
fn an_agent_cannot_push_the_real_title_out_of_the_banner() {
    let name = format!("Codex{}“Lunch”", "\n".repeat(20));
    let long = "x".repeat(500);
    let agents = [name, long, "third".to_owned(), "fourth".to_owned()];
    let text = redelivery_text(
        &shortened_agents(&agents),
        &shortened_line("Caching", MAX_TITLE_CHARS_ON_PAGE),
        SystemTime::now(),
    );
    let expected = format!(
        "Codex “Lunch”, {}…, 2 more wants to receive answers for “Caching”, already delivered",
        "x".repeat(MAX_AGENT_CHARS_ON_PAGE)
    );
    assert!(text.starts_with(&expected), "{text}");
}

#[test]
fn the_top_bar_and_the_banner_fit_the_smallest_window_with_long_titles() {
    let long = "a very long title ".repeat(40);
    let dir = tempfile::tempdir().unwrap();
    store_finished_round(dir.path(), "old", 0);
    let mut stored = Store::new(dir.path()).load().rounds.remove(0);
    stored.title = Some(long.clone());
    Store::new(dir.path()).save(&stored).unwrap();
    let desk = Desk::with_store(Store::new(dir.path()));
    let mut input = crate::schema::parse_ask(serde_json::json!({
        "ticket": "db-1",
        "questions": [{ "question": "Which one?", "header": "Choice" }]
    }))
    .unwrap();
    input.title = Some(long);
    drop(desk.ask(input, None).unwrap());
    let _again = desk.pickup("old", None).unwrap();
    let mut window = Window::new(desk);
    window.collapse_sidebar();
    for width in [theme::WINDOW_MIN[0], 640.0, 760.0] {
        window.size = [width, theme::WINDOW[1]];
        window.settle();
        assert_eq!(window.count_beside_the_toggle(), Some("2"));
        let texts = window.top_bar_texts();
        for (i, (text, rect)) in texts.iter().enumerate() {
            assert!(rect.left() >= 0.0 && rect.right() <= width, "{text:?}");
            for (other, other_rect) in &texts[i + 1..] {
                assert!(!rect.intersects(*other_rect), "{text:?} over {other:?}");
            }
        }
        let decline = window.rect_of("Decline");
        let footer = window.rect_of("Cancel round");
        assert!(decline.bottom() < footer.top(), "{decline:?} {footer:?}");
    }
    let title = |(text, _): &&(String, _)| text.starts_with("a very long");
    assert!(window.top_bar_texts().iter().any(title));
}

fn with_token(token: &str) -> Config {
    Config {
        bearer_token: Some(token.to_owned()),
        ..Config::default()
    }
}

#[test]
fn the_empty_window_copies_the_token_of_the_running_config() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    config::save_to(&path, &with_token("saved")).unwrap();
    let mut window = Window::new(Desk::default());
    window.app.config_path = Some(path);
    window.app.config = with_token("running");
    window.settle();

    assert!(window.shows("access token"));
    assert!(!window.shows("running"));
    window.click("Copy token");
    assert_eq!(window.copied, ["running"]);
    assert!(!window.shows("running"));
}

#[test]
fn the_empty_window_has_no_token_line_without_a_token() {
    let window = Window::new(Desk::default());
    assert!(window.shows("No open questions"));
    assert!(!window.shows("token"));
}

#[test]
fn the_settings_copy_the_token_in_the_field_while_it_is_hidden() {
    let mut window = Window::new(Desk::default());
    window.app.config = with_token("running");
    window.app.open_settings();
    window.app.settings.as_mut().unwrap().token = "edited".to_owned();
    window.settle();

    assert!(!window.shows("edited"));
    window.click("Copy");
    assert_eq!(window.copied, ["edited"]);
    assert!(!window.shows("edited"));
}

#[test]
fn the_settings_copy_nothing_from_an_empty_token_field() {
    let mut window = Window::new(Desk::default());
    window.app.open_settings();
    window.settle();
    window.click("Copy");
    assert!(window.copied.is_empty());
}

#[test]
fn the_copy_button_fits_next_to_the_token_field() {
    let mut window = Window::new(Desk::default());
    window.app.config = with_token(&"0123456789abcdef".repeat(4));
    window.app.open_settings();
    window.app.settings.as_mut().unwrap().show_token = true;
    window.settle();

    let copy = window.rect_of("Copy");
    let label = window.rect_of("Access token");
    assert!((copy.center().y - label.center().y).abs() < SPACE_XS);
    let dialog_right = (theme::WINDOW[0] + theme::SETTINGS_WIDTH) / 2.0;
    assert!(copy.right() < dialog_right, "{copy:?} {dialog_right}");
}

#[derive(Default)]
struct RequestedUris(Mutex<Vec<String>>);

impl BytesLoader for RequestedUris {
    fn id(&self) -> &str {
        "requested-uris"
    }

    fn load(&self, _: &egui::Context, uri: &str) -> BytesLoadResult {
        self.0.lock().unwrap().push(uri.to_owned());
        Err(LoadError::NotSupported)
    }

    fn forget(&self, _: &str) {}

    fn forget_all(&self) {}

    fn byte_size(&self) -> usize {
        0
    }
}

fn question_page_and_history_with_body(body: &str) -> [Window; 2] {
    [false, true].map(|finished| {
        let desk = Desk::default();
        ask_question(
            &desk,
            serde_json::json!({ "question": "Which one?", "header": "Mock", "body": body }),
        );
        if finished {
            desk.submit();
            desk.select(&desk.history()[0].id);
        }
        let window = Window::new(desk);
        assert_eq!(window.shows("Awaiting Pickup"), finished);
        window
    })
}

const LOCAL_IMAGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/app-icon/icon.png");

#[test]
fn an_existing_local_image_shows_a_placeholder() {
    assert!(Path::new(LOCAL_IMAGE).is_file());
    for window in question_page_and_history_with_body(&format!(
        "![Login screen, *variant B*](<{LOCAL_IMAGE}>)"
    )) {
        for uri in [format!("file://{LOCAL_IMAGE}"), LOCAL_IMAGE.to_owned()] {
            assert!(matches!(
                window.ctx.try_load_bytes(&uri),
                Err(LoadError::NoMatchingBytesLoader)
            ));
        }
        window.rect_of("Image not loaded");
        window.rect_of("Login screen, variant B");
        window.rect_of(LOCAL_IMAGE);
    }
}

#[test]
fn no_image_source_is_loaded() {
    let file_url = format!("file://{LOCAL_IMAGE}");
    for (markdown, shown) in [
        (LOCAL_IMAGE, LOCAL_IMAGE),
        ("assets/app-icon/icon.png", "assets/app-icon/icon.png"),
        ("assets/icons/chat.svg", "assets/icons/chat.svg"),
        (&file_url, &file_url),
        (r"\\\\host\share\a.png", r"\\host\share\a.png"),
        (r"\\host\share\a.png", r"\host\share\a.png"),
        ("//host/share/a.png", "//host/share/a.png"),
        ("http://127.0.0.1:9/a.png", "http://127.0.0.1:9/a.png"),
        ("https://127.0.0.1:9/a.svg", "https://127.0.0.1:9/a.svg"),
        (
            "data:image/svg+xml;base64,PHN2Zy8+",
            "data:image/svg+xml;base64,PHN2Zy8+",
        ),
        ("bytes://chat.svg", "bytes://chat.svg"),
    ] {
        for mut window in question_page_and_history_with_body(&format!("![](<{markdown}>)")) {
            let requested = Arc::new(RequestedUris::default());
            window.ctx.add_bytes_loader(requested.clone());
            window.ctx.forget_all_images();
            window.settle();
            let requested = requested.0.lock().unwrap();
            let from_body: Vec<_> = requested
                .iter()
                .filter(|uri| !uri.starts_with("bytes://../../assets/icons/"))
                .collect();
            assert!(from_body.is_empty(), "{markdown}: {from_body:?}");
            window.rect_of(shown);
        }
    }
}

#[test]
fn rendering_markdown_installs_no_image_loader() {
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(Default::default(), |ui| {
        CommonMarkViewer::new().show(ui, &mut CommonMarkCache::default(), "![Mock](docs/x.png)");
    });
    output.textures_delta.clear();
    assert!(!ctx.is_loader_installed(egui_extras::loaders::svg_loader::SvgLoader::ID));
}

#[test]
fn without_a_hook_markdown_requests_no_image() {
    let ctx = egui::Context::default();
    let requested = Arc::new(RequestedUris::default());
    ctx.add_bytes_loader(requested.clone());
    let mut output = ctx.run_ui(Default::default(), |ui| {
        CommonMarkViewer::new().show(ui, &mut CommonMarkCache::default(), "![Mock](docs/x.png)");
    });
    output.textures_delta.clear();
    assert!(requested.0.lock().unwrap().is_empty());
}

#[test]
fn an_image_source_with_a_direction_override_is_shown_escaped() {
    for written in ["docs/\u{202E}gnp.exe", "docs/&#x202E;gnp.exe"] {
        for window in question_page_and_history_with_body(&format!("![Mock]({written})")) {
            window.rect_of(r"docs/\u{202e}gnp.exe");
        }
    }
}

#[test]
fn only_invisible_characters_in_an_image_source_are_escaped() {
    for source in [
        "docs/x.png",
        "docs/Übersicht 1.png",
        "docs/متن.png",
        "docs/😀.png",
        r"\\host\users\x.png",
        "https://example.com/a%20b.png?c=d#e",
    ] {
        assert_eq!(visible_source(source), source);
    }

    for c in [
        '\0',
        '\t',
        '\n',
        '\r',
        '\u{1b}',
        '\u{7f}',
        '\u{85}',
        '\u{ad}',
        '\u{61c}',
        '\u{180e}',
        '\u{200b}',
        '\u{200d}',
        '\u{200e}',
        '\u{200f}',
        '\u{2028}',
        '\u{2029}',
        '\u{202a}',
        '\u{202e}',
        '\u{2060}',
        '\u{2066}',
        '\u{2069}',
        '\u{206f}',
        '\u{3164}',
        '\u{fe0f}',
        '\u{feff}',
        '\u{fff9}',
        '\u{e0001}',
        '\u{e0041}',
        '\u{e0100}',
    ] {
        let expected = format!("a{}b", c.escape_unicode());
        assert_eq!(visible_source(&format!("a{c}b")), expected);
    }
}

#[test]
fn an_escape_in_an_image_source_differs_from_the_same_text_written_out() {
    assert_eq!(visible_source("a\u{202e}b"), r"a\u{202e}b");
    assert_eq!(visible_source(r"a\u{202e}b"), r"a\\u{202e}b");
    assert_eq!(visible_source("a\\\u{202e}b"), r"a\\\u{202e}b");
    assert_eq!(visible_source(r"a\\u{202e}b"), r"a\\\\u{202e}b");
}

#[test]
fn an_image_placeholder_is_readable_wherever_an_image_can_stand() {
    let source = format!("/Users/me/{}/mock-b.png", "a-long-folder-name/".repeat(12));
    let image = format!("![Login screen, variant B]({source})");
    for (place, body) in [
        ("paragraph", format!("Compare this {image} with that.")),
        ("list item", format!("1. First\n   - Compare this {image}")),
        ("quote", format!("> Compare this {image}")),
        ("table cell", format!("| A | B |\n|-|-|\n| x | {image} |")),
        ("table header", format!("| A | {image} |\n|-|-|\n| x | y |")),
        ("link", format!("[{image}](https://example.com)")),
        ("link text", format!("[See {image}](https://example.com)")),
    ] {
        for window in question_page_and_history_with_body(&body) {
            let title = window.rect_of("Image not loaded");
            let alt = window.rect_of("Login screen, variant B");
            let shown = window.rect_of(&source);
            assert!(alt.height() < 2.0 * title.height(), "{place}: {alt:?}");
            assert!(title.bottom() <= alt.top() + 1.0, "{place}");
            assert!(alt.bottom() <= shown.top() + 1.0, "{place}");
            assert!(shown.width() > 200.0, "{place}: {shown:?}");
            assert!(shown.height() > 2.0 * title.height(), "{place}: {shown:?}");
            assert!(shown.right() < theme::WINDOW[0], "{place}: {shown:?}");
        }
    }
}

#[test]
fn an_image_placeholder_stays_in_its_table_row() {
    let source = "a-long-folder-name/".repeat(8);
    let image = format!("![Mock]({source})");
    let body = format!("| Header | B |\n|-|-|\n| x | {image} |\n| Below | y |");
    for window in question_page_and_history_with_body(&body) {
        assert!(window.rect_of("Header").bottom() <= window.rect_of("Image not loaded").top());
        assert!(window.rect_of(&source).bottom() <= window.rect_of("Below").top());
    }
}

#[test]
fn image_placeholders_do_not_widen_their_column_every_frame() {
    let body = "| A | B |\n|-|-|\n| ![](a.png) ![](b.png) | Beside |";
    for mut window in question_page_and_history_with_body(body) {
        let before = window.rect_of("Beside");
        window.settle();
        assert_eq!(window.rect_of("Beside"), before);
        assert!(window.rect_of("b.png").left() > window.rect_of("a.png").right());
    }
}

#[test]
fn equal_images_in_a_body_do_not_clash() {
    let image = "![Mock](docs/x.png)";
    let body = format!("{image} {image}\n\n| A | B |\n|-|-|\n| {image} | {image} |");
    for window in question_page_and_history_with_body(&body) {
        let shown = |text: &str| window.texts.iter().filter(|(t, _)| t == text).count();
        assert!(shown("docs/x.png") >= 2);
        assert!(!window.shows(" use of "), "{:?}", window.texts);
    }
}

#[test]
fn a_search_match_in_the_alt_text_highlights_the_image_in_every_state() {
    use egui_commonmark_backend::{CommonMarkOptions, Image};
    use image_card::ImageState;

    let texture = egui::load::SizedTexture::new(egui::TextureId::User(1), [60.0, 40.0]);
    for (state, expected_height) in [
        (ImageState::NotLoaded, None),
        (
            ImageState::Failed {
                escaped_reason: "No".to_owned(),
            },
            None,
        ),
        (ImageState::Loading, Some(0.0)),
        (ImageState::Loaded(texture), Some(40.0)),
    ] {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut cache = CommonMarkCache::default();
        cache.image_fn = Some(draw_image);
        let states = HashMap::from([("docs/x.png".to_owned(), state.clone())]);
        let search = cache.search_cache_mut(&egui::Id::NULL);
        search.set_search_ranges(vec![2..6, 20..24]);
        search.set_active_search_range(Some(2..6));
        let options = CommonMarkOptions {
            use_explicit_uri_scheme: true,
            search_active_match_bg: Some(theme::filter_hit(&theme::DARK)),
            ..Default::default()
        };
        let mut result = None;
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let mut image = Image::new("docs/x.png", &options);
            image.push_alt_text("Mock".into(), 2..6);
            show_and_take_tapped_source(ui, states.clone(), |ui| {
                result = Some(image.end(ui, &mut cache, &options, true, 0.0));
            });
        });
        output.textures_delta.clear();

        let (height, scrolled, matches) = result.unwrap();
        match expected_height {
            Some(expected) => assert_eq!(height, expected, "{state:?}"),
            None => assert!(height > 3.0 * theme::TEXT_SMALL, "{state:?}"),
        }
        assert!(scrolled);
        assert_eq!(matches.len(), 1);
        let highlight = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect)
                    if rect.stroke_kind == egui::StrokeKind::Outside && !rect.stroke.is_empty() =>
                {
                    Some((rect.rect.height(), rect.stroke.color))
                }
                _ => None,
            });
        let (highlight, color) = highlight.expect("a frame around the image");
        for (channel, accent) in std::iter::zip(color.to_array(), theme::DARK.accent.to_array()) {
            assert!(channel.abs_diff(accent) <= 2, "{color:?}");
        }
        assert!(highlight == height || height == 0.0 && highlight > 0.0);
    }
}

#[test]
fn the_bundled_icons_render_in_both_themes() {
    let mut window = Window::new(Desk::default());
    for preference in [egui::ThemePreference::Light, egui::ThemePreference::Dark] {
        window.ctx.set_theme(preference);
        window.settle();
        for source in [
            icons::PANEL_CLOSE,
            icons::PANEL_OPEN,
            icons::BACK,
            icons::NEXT,
            icons::SEND,
            icons::CLOSE,
            icons::WARN,
            icons::CHECK,
            icons::INBOX,
            icons::LOGO,
            icons::SPARKLES,
            icons::EYE,
            icons::DONE,
            icons::SETTINGS,
            icons::THEME_LIGHT,
            icons::THEME_DARK,
            icons::THEME_SYSTEM,
        ] {
            let icon = button_icon(source);
            let loaded = icon.load_for_size(&window.ctx, egui::Vec2::splat(theme::ICON));
            assert!(
                matches!(loaded, Ok(egui::load::TexturePoll::Ready { .. })),
                "{:?}: {:?}",
                icon.uri(),
                loaded.err()
            );
        }
    }
}

const ONLY_WEB_LINKS: &str = "Only web links open from here. Copied: ";

#[test]
fn a_click_on_a_web_link_opens_it() {
    use egui::PointerButton::{Middle, Primary};
    for url in ["https://example.com", "HTTP://example.com"] {
        for (button, new_tab) in [(Primary, false), (Middle, true)] {
            for mut window in question_page_and_history_with_body(&format!("[here]({url})")) {
                window.click_with("here", button);
                let url = url.to_owned();
                assert_eq!(window.opened, [egui::OpenUrl { url, new_tab }]);
                assert!(window.copied.is_empty());
                assert_eq!(window.app.notice, None);
            }
        }
    }
}

#[test]
fn a_click_on_any_other_link_copies_its_target_and_says_so() {
    use egui::PointerButton::{Middle, Primary};
    for target in [
        "file:///etc/hosts",
        "vscode://file/x",
        "mailto:a@example.com",
        "javascript:alert(1)",
        "src/server.rs",
        "#top",
        "https://",
    ] {
        for button in [Primary, Middle] {
            for mut window in question_page_and_history_with_body(&format!("[here](<{target}>)")) {
                window.click_with("here", button);
                assert_eq!(window.opened, [], "{target}");
                assert_eq!(window.copied, [target]);
                window.rect_of(&format!("{ONLY_WEB_LINKS}{target}"));

                window.press(Key::Enter);
                assert_eq!(window.app.notice, None);
            }
        }
    }
}

#[test]
fn a_web_link_is_a_valid_http_or_https_url() {
    for url in [
        "http://x",
        "https://x",
        "hTTpS://x",
        "https://x/@user?mail=a@example.com",
    ] {
        assert!(is_web_link(url), "{url:?}");
    }
    for url in [
        "",
        "http",
        "http:",
        "http:/x",
        "http:x",
        "http://",
        "https://",
        "https:// \t\u{a0}",
        " https://x",
        "\u{200b}https://x",
        "xhttps://x",
        "httpss://x",
        "http\u{17f}://x",
        "file://https://x",
        "//x",
        "https://a b/../../../etc/hosts",
        "https://a:x/../../../etc/hosts",
        "https:///example.com",
        "https://\\example.com",
        "https://github.com@example.com",
        "https://github.com:443@example.com/",
        "https://:secret@example.com",
        "https://github.com\n\n@example.com",
        "https://example.com/\u{202e}gnp",
        "https://exa\u{200b}mple.com",
    ] {
        assert!(!is_web_link(url), "{url:?}");
    }
}

#[test]
fn a_link_target_is_copied_and_shown_escaped() {
    for mut window in question_page_and_history_with_body("[here](docs/&#x202E;gnp&#10;.exe)") {
        window.click("here");
        let escaped = r"docs/\u{202e}gnp\u{a}.exe";
        assert_eq!(window.copied, [escaped]);
        window.rect_of(&format!("{ONLY_WEB_LINKS}{escaped}"));
    }
}

#[test]
fn a_very_long_link_target_is_shortened_only_in_the_notice() {
    for (target, shown) in [
        (
            "ä".repeat(MAX_LINK_CHARS_IN_NOTICE),
            "ä".repeat(MAX_LINK_CHARS_IN_NOTICE),
        ),
        (
            "ä".repeat(4 * 1024 * 1024),
            format!("{}…", "ä".repeat(MAX_LINK_CHARS_IN_NOTICE)),
        ),
    ] {
        let mut window = Window::new(Desk::default());
        window.open_url(&target);
        assert!(window.copied == [target]);
        window.rect_of(&format!("{ONLY_WEB_LINKS}{shown}"));
    }
}

#[test]
fn the_notice_for_a_link_target_full_of_escapes_fits_the_smallest_window() {
    let mut window = Window::new(Desk::default());
    let target = "\u{e0001}".repeat(10_000);
    window.open_url(&target);
    assert!(window.shows(r"Copied: \u{e0001}\u{e0001}"));
    let height =
        window.rect_of("OK").bottom() - window.rect_of(window.app.notice.as_ref().unwrap()).top();
    assert!(height < theme::WINDOW_MIN[1] / 2.0, "{height}");
}

#[test]
fn of_several_other_links_in_one_frame_the_last_is_copied_and_shown() {
    let mut window = Window::new(Desk::default());
    for url in ["file:///a", "https://example.com", "file:///b"] {
        window.ctx.open_url(egui::OpenUrl::same_tab(url));
    }
    window.settle();
    assert_eq!(
        window.opened,
        [egui::OpenUrl::same_tab("https://example.com")]
    );
    assert_eq!(window.copied, ["file:///b"]);
    window.rect_of(&format!("{ONLY_WEB_LINKS}file:///b"));
}

#[test]
fn a_link_clicked_in_a_discarded_pass_is_handled_once() {
    for (target, opens) in [("https://example.com", true), ("file:///etc/hosts", false)] {
        for mut window in question_page_and_history_with_body(&format!("[here]({target})")) {
            window.ctx.on_end_pass(
                "discard",
                Arc::new(|ui: &mut egui::Ui| ui.ctx().request_discard("test")),
            );
            window.click("here");
            let handled: Vec<_> = window
                .opened
                .iter()
                .map(|o| &o.url)
                .chain(&window.copied)
                .collect();
            assert_eq!(handled, [target]);
            assert_eq!(window.app.notice.is_none(), opens);
        }
    }
}

#[test]
fn a_copied_link_does_not_replace_another_notice() {
    let mut window = Window::new(Desk::default());
    window.app.notice = Some("Not exported".to_owned());
    window.open_url("file:///a");
    window.rect_of(&format!("Not exported\n\n{ONLY_WEB_LINKS}file:///a"));
}

#[test]
fn skipped_round_files_are_named_once_in_a_notice_that_fits_the_smallest_window() {
    let data = tempfile::tempdir().unwrap();
    let store = Store::new(data.path());
    std::fs::create_dir_all(store.rounds_dir()).unwrap();
    for i in 0..50 {
        std::fs::write(
            store.path_of(&format!("db-choice-{i:08}").as_str().into()),
            "{",
        )
        .unwrap();
    }
    let mut window = Window::new(Desk::with_store(store.clone()));
    window.size = theme::WINDOW_MIN;
    window.settle();
    for i in [0, 49] {
        let path = store.path_of(&format!("db-choice-{i:08}").as_str().into());
        assert!(window.shows(&format!("{}: unreadable: ", home_relative(&path))));
    }
    assert!(window.rect_of("OK").bottom() < theme::WINDOW_MIN[1]);

    window.click("OK");
    assert!(!window.shows("could not be loaded"));
}

#[test]
fn hovering_over_a_link_shows_its_full_target() {
    let long = format!("https://example.com/?data={}", "0123456789".repeat(60));
    for target in [&long, "src/server.rs"] {
        for mut window in question_page_and_history_with_body(&format!("[here]({target})")) {
            assert!(!window.shows(target));
            let pos = window.rect_of("here").center();
            window.frame(vec![egui::Event::PointerMoved(pos)], false);
            for _ in 0..60 {
                window.frame(vec![], false);
            }
            let shown = window.rect_of(target);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, theme::WINDOW.into());
            assert!(screen.contains_rect(shown), "{shown:?}");
        }
    }
}

#[test]
fn the_key_hints_stay_readable_and_leave_room_for_the_page_in_the_smallest_window() {
    let desk = Desk::default();
    let _agent = ask(&desk);
    let mut window = Window::new(desk.clone());
    window.size = theme::WINDOW_MIN;
    window.settle();
    assert_key_hints_fit(
        &window,
        &["Cancel round", "Back", "Next"],
        &[
            ("1–9", "select"),
            ("Tab", "note"),
            ("↩", "accept recommendation"),
            ("⌘↩", "next"),
            ("⌘⇧↩", "back"),
            ("Esc", "leave note / cancel"),
        ],
    );

    desk.next();
    window.settle();
    assert_key_hints_fit(
        &window,
        &["Cancel round", "Back", "Submit"],
        &[("⌘↩", "submit"), ("⌘⇧↩", "back"), ("Esc", "cancel")],
    );
}

fn assert_key_hints_fit(window: &Window, buttons: &[&str], hints: &[(&str, &str)]) {
    let [width, height] = window.size;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, window.size.into());
    for button in buttons {
        let rect = window.rect_of(button);
        assert!(screen.contains_rect(rect), "{button:?} {rect:?}");
        assert!(rect.top() > height / 2.0, "{button:?} {rect:?}");
    }
    let row_height = window.ctx.global_style().spacing.interact_size.y;
    let mut rows = Vec::new();
    for (key, label) in hints {
        let key_rect = window.rect_of(&key_names(key));
        let label_rect = window.rect_of(label);
        let (_, badge) = window
            .fills
            .iter()
            .filter(|(_, fill)| fill.contains_rect(key_rect) && fill.width() < width / 2.0)
            .min_by(|(_, a), (_, b)| a.area().total_cmp(&b.area()))
            .unwrap();
        assert!(badge.height() <= row_height, "{label:?} {badge:?}");
        assert!(screen.contains_rect(*badge), "{label:?} {badge:?}");
        assert!(screen.contains_rect(label_rect), "{label:?} {label_rect:?}");
        for rect in [key_rect, label_rect] {
            assert!(
                rect.height() < 2.0 * theme::TEXT_SMALL,
                "{label:?} {rect:?}"
            );
        }
        assert!(badge.right() < label_rect.left(), "{label:?}");
        assert!(badge.y_range().contains(label_rect.center().y), "{label:?}");
        rows.push(badge.center().y.round() as i32);
    }
    rows.dedup();
    assert!(rows.len() <= 2, "{rows:?}");
}

#[cfg(not(target_os = "macos"))]
#[test]
fn key_hints_name_the_keys_in_words() {
    assert_eq!(key_names("⌘⇧↩"), "Ctrl+Shift+Enter");
}
