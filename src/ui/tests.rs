use std::path::Path;

use super::*;
use crate::{
    desk::Attachment,
    schema::Question,
    store::{DraftAnswer, Status, Store, StoredRound},
};

struct Window {
    ctx: egui::Context,
    app: App,
    texts: Vec<(String, egui::Rect)>,
    copied: Vec<String>,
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
            copied: Vec::new(),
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
        let mut input = egui::RawInput {
            events,
            viewports: [(egui::ViewportId::ROOT, root)].into_iter().collect(),
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                theme::WINDOW.into(),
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
                    Some((text.galley.text().to_owned(), text.visual_bounding_rect()))
                }
                _ => None,
            })
            .collect();
        self.copied
            .extend(
                output
                    .platform_output
                    .commands
                    .iter()
                    .filter_map(|command| match command {
                        egui::OutputCommand::CopyText(text) => Some(text.clone()),
                        _ => None,
                    }),
            );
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

    fn click(&mut self, text: &str) {
        let pos = self.rect_of(text).center();
        self.frame(vec![egui::Event::PointerMoved(pos)], false);
        for pressed in [true, false] {
            let event = egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![event], false);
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
    let input = crate::schema::parse_ask(serde_json::json!({
        "ticket": "db-1",
        "questions": [{
            "question": "Which database?",
            "header": "Database",
            "options": [{ "label": "Postgres", "description": "" }, { "label": "SQLite", "description": "" }],
            "recommended": "Postgres"
        }]
    }))
    .unwrap();
    desk.ask(input, None).unwrap()
}

fn store_finished_round(data_dir: &Path, days_ago: i64) {
    let finished = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(24 * days_ago);
    let round = StoredRound {
        id: "old".into(),
        ticket: "old".to_owned(),
        session: "Agent".to_owned(),
        title: None,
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
    store_finished_round(data.path(), 100);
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
