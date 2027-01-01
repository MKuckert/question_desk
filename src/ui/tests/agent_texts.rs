use super::*;
use crate::desk::Client;

const ONE_LINE: &str =
    "a\tb\nc\rd\r\ne\u{85}f\u{2028}g\u{2029}h\u{1b}i\0j\u{7f}k\u{9b}l\u{202e}m\u{2066}n";
const ONE_LINE_SHOWN: &str = r"a b c d e f g h\u{1b}i\u{0}j\u{7f}k\u{9b}l\u{202e}m\u{2066}n";
const MULTI_LINE: &str = "a\tb\nc\u{1b}d\u{202a}e\u{2069}f";
const MULTI_LINE_SHOWN: &str = "a\tb\nc\\u{1b}d\\u{202a}e\\u{2069}f";
const EMOJI: &str = "👨‍👩‍👧 and ❤️";

/// A name in front tells apart where a text is shown.
fn one_line(name: &str) -> String {
    format!("{name} {ONE_LINE}")
}

fn one_line_shown(name: &str) -> String {
    format!("{name} {ONE_LINE_SHOWN}")
}

fn multi_line(name: &str) -> String {
    format!("{name} {MULTI_LINE}")
}

fn multi_line_shown(name: &str) -> String {
    format!("{name} {MULTI_LINE_SHOWN}")
}

fn desk_with_special_characters_everywhere() -> Desk {
    let desk = Desk::default();
    let input = crate::schema::parse_ask(serde_json::json!({
        "ticket": "t-1",
        "title": one_line("Title"),
        "source": one_line("Source"),
        "questions": [
            {
                "question": multi_line("Question"),
                "header": one_line("Header"),
                "recommended": multi_line("Recommended"),
                "options": [{
                    "label": one_line("Label"),
                    "description": multi_line("Description")
                }]
            }
        ]
    }))
    .unwrap();
    let client = Client {
        name: "agent".to_owned(),
        title: Some(one_line("Client")),
    };
    desk.ask(input, Some(client)).unwrap();
    desk
}

fn window_of(desk: &Desk) -> Window {
    let mut window = Window::new(desk.clone());
    window.size = [3000.0, 1200.0];
    window.settle();
    window
}

fn assert_shows(window: &Window, texts: &[String]) {
    for text in texts {
        assert!(window.shows(text), "{text:?} in {:?}", window.texts);
    }
    for (shown, _) in &window.texts {
        let raw = |c: char| {
            c.is_control() && !matches!(c, '\n' | '\t')
                || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        };
        assert!(!shown.contains(raw), "{shown:?}");
    }
}

fn session_shown() -> String {
    format!(
        "{} · {}",
        one_line_shown("Client"),
        one_line_shown("Source")
    )
}

#[test]
fn special_characters_are_shown_safely_on_every_page() {
    let desk = desk_with_special_characters_everywhere();
    let round_texts = [
        one_line_shown("Title"),
        session_shown(),
        multi_line_shown("Question"),
        one_line_shown("Header"),
    ];
    let option_texts = [one_line_shown("Label"), multi_line_shown("Description")];

    let window = window_of(&desk);
    assert_shows(&window, &round_texts);
    assert_shows(&window, &option_texts);
    assert_shows(&window, &[multi_line_shown("Recommended")]);

    desk.toggle_option(0);
    desk.set_note(&multi_line("My note"));
    desk.review();
    let window = window_of(&desk);
    assert_shows(&window, &round_texts);
    assert_shows(
        &window,
        &[one_line_shown("Label"), multi_line_shown("Note: My note")],
    );

    desk.submit();
    desk.select(&desk.history()[0].id);
    let mut window = window_of(&desk);
    window.app.toggle_history();
    window.settle();
    assert_shows(&window, &round_texts);
    assert_shows(&window, &option_texts);
    assert_eq!(window.times_shown(&one_line_shown("Title")), 2);
}

#[test]
fn a_note_that_is_the_answer_keeps_its_line_breaks() {
    let desk = desk_with_special_characters_everywhere();
    desk.set_note(&multi_line("My answer"));
    desk.review();
    assert_shows(&window_of(&desk), &[multi_line_shown("My answer")]);
}

#[test]
fn dialogs_show_special_characters_safely_and_still_delete_the_right_session() {
    let desk = desk_with_special_characters_everywhere();
    let id = desk.sessions()[0].rounds[0].id.clone();
    let session = desk.sessions()[0].session.clone();

    let mut window = window_of(&desk);
    window.show_dialog(Dialog::DeleteRound(id));
    assert_shows(&window, &[format!("“{}”", one_line_shown("Title"))]);

    window.show_dialog(Dialog::DeleteSession(session));
    assert_shows(&window, &[format!("“{}”", session_shown())]);
    window.click("Delete all its rounds");
    assert!(!desk.has_open());
    assert!(desk.history().is_empty());
}

#[test]
fn a_redelivery_request_shows_special_characters_safely() {
    let dir = tempfile::tempdir().unwrap();
    store_finished_round(dir.path(), "old", 0);
    let store = Store::new(dir.path());
    let mut round = store.load().rounds.remove(0);
    for (title, shown) in [
        (Some(one_line("Title")), one_line_shown("Title")),
        (None, multi_line_shown("Question")),
    ] {
        round.title = title;
        round.questions[0].question = multi_line("Question");
        store.save(&round).unwrap();
        let desk = Desk::with_store(store.clone());
        let client = Client {
            name: one_line("Client"),
            title: None,
        };
        let _again = desk.pickup("old", Some(client)).unwrap();
        let text = format!(
            "{} wants to receive answers for “{shown}”",
            one_line_shown("Client")
        );
        assert_shows(&window_of(&desk), &[text]);
    }
}

#[test]
fn alt_text_shows_control_and_direction_characters() {
    let files = images::Files::new();
    let source = files.write("a.png", &images::png(200, 100));
    let body = format!("![Lo\u{1b}gin \u{202e}B ❤️](<{source}>)");
    let shown = r"Lo\u{1b}gin \u{202e}B ❤️";
    for mut window in question_page_and_history_with_body(&body) {
        window.rect_of(shown);
        window.load();
        let (_, rect) = window
            .pictures
            .iter()
            .find(|(_, rect)| rect.width() == 200.0)
            .unwrap();
        window.hover(rect.center());
        window.rect_of(shown);
    }
}

#[test]
fn a_body_and_a_preview_are_shown_as_sent() {
    let desk = Desk::default();
    let _agent = ask_question(
        &desk,
        serde_json::json!({
            "question": "Which one?",
            "header": "H",
            "body": "body \u{202e}x",
            "options": [{ "label": "A", "description": "", "preview": "preview \u{1b}\u{202e}x" }]
        }),
    );
    desk.toggle_option(0);
    let window = window_of(&desk);
    assert!(window.shows("body \u{202e}x"));
    assert!(window.shows("preview \u{1b}\u{202e}x"));
}

#[test]
fn emoji_and_other_invisible_characters_are_shown_as_sent() {
    for title in [EMOJI, "می\u{200c}خواهم", "a\u{200b}b\u{feff}c\u{200f}d"] {
        let desk = Desk::default();
        let _agent = ask_round(
            &desk,
            serde_json::json!({
                "ticket": "t-1",
                "title": title,
                "questions": [{ "question": title, "header": title }]
            }),
        );
        assert_eq!(window_of(&desk).times_shown(title), 4, "{title:?}");
    }
}
