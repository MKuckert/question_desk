mod common;

use common::*;
use question_desk::{
    schema::{Question, parse_ask},
    store::{Status, Store, StoredRound},
};
use serde_json::{Value, json};

#[tokio::test]
async fn an_answer_comes_back_under_the_question_exactly_as_sent() {
    let question = "Delete\u{1b}[2K \u{202e}all\u{2028}files?";
    let label = "Yes\n\u{1b}\u{202e}now";
    let h = start().await;
    let agent = h.agent().await;
    let args = json!({
        "ticket": "t-1",
        "questions": [
            {
                "question": question,
                "header": "H",
                "options": [{ "label": label, "description": "" }]
            },
            { "question": "\u{7f}More?", "header": "H" }
        ]
    });
    let ask = tokio::spawn(async move { call(&agent, "ask_user_question", args).await });
    h.select("t-1").await;
    h.desk.toggle_option(0);
    h.desk.submit();

    let output = ask.await.unwrap().structured_content.unwrap();
    assert_eq!(output["answers"], json!({ question: label }));
    assert_eq!(output["unanswered"], json!(["\u{7f}More?"]));
}

fn round_with(questions: [&str; 2], labels: [&str; 2]) -> Value {
    json!({
        "ticket": "t-1",
        "questions": [
            { "question": questions[0], "header": "H" },
            {
                "question": questions[1],
                "header": "H",
                "options": labels.map(|label| json!({ "label": label, "description": "" }))
            }
        ]
    })
}

#[test]
fn texts_that_differ_only_in_invisible_characters_are_duplicates() {
    for invisible in [
        "\u{200b}", "\u{200d}", "\u{fe0f}", "\u{202e}", "\u{1b}", "\u{3164}",
    ] {
        let lookalike = format!("A{invisible}B");
        assert_eq!(
            parse_ask(round_with(["AB", &lookalike], ["X", "Y"])).unwrap_err(),
            "`questions[1].question` differs from `questions[0].question` only in invisible characters, so the user cannot tell them apart; remove the invisible characters or change the wording"
        );
        assert_eq!(
            parse_ask(round_with(["X", "Y"], ["AB", &lookalike])).unwrap_err(),
            "`questions[1].options[1].label` differs from `questions[1].options[0].label` only in invisible characters, so the user cannot tell them apart; remove the invisible characters or change the wording"
        );
    }
}

#[test]
fn texts_that_are_shown_alike_are_duplicates() {
    for lookalike in ["A\n\u{200b}B", "A\nB", "A\tB", "A\r\nB", "A\u{2028}B"] {
        assert_eq!(
            parse_ask(round_with(["X", "Y"], ["A B", lookalike])).unwrap_err(),
            "`questions[1].options[1].label` is shown exactly like `questions[1].options[0].label`, so the user cannot tell them apart; change the wording"
        );
    }
    let lookalikes = ["a\u{202e}", r"a\u{202e}"];
    for round in [
        round_with(lookalikes, ["X", "Y"]),
        round_with(["X", "Y"], lookalikes),
    ] {
        let error = parse_ask(round).unwrap_err();
        assert!(error.contains("is shown exactly like"), "{error}");
    }
    parse_ask(round_with(["A B", "A\nB"], ["X", "Y"])).unwrap();
}

#[test]
fn identical_texts_are_still_reported_as_plain_duplicates() {
    for round in [
        round_with(["A", "A"], ["X", "Y"]),
        round_with(["X", "Y"], ["A", "A"]),
    ] {
        let error = parse_ask(round).unwrap_err();
        assert!(error.contains("duplicates an earlier"), "{error}");
    }
}

#[test]
fn texts_that_differ_visibly_are_no_duplicates() {
    parse_ask(round_with(["❤️ A?", "👨‍👩‍👧 A?"], ["می\u{200c}خواهم", "A"])).unwrap();
    parse_ask(round_with(["A", "B"], ["A", "B"])).unwrap();
}

#[tokio::test]
async fn a_stored_round_whose_texts_differ_only_in_an_invisible_character_still_loads() {
    let dir = tempfile::tempdir().unwrap();
    let round = round_with(["Q?", "Q\u{200b}?"], ["A", "A\u{200b}"]);
    let questions: Vec<Question> = serde_json::from_value(round["questions"].clone()).unwrap();
    Store::new(dir.path())
        .save(&StoredRound {
            id: "t-1".into(),
            ticket: "t-1".to_owned(),
            session: "Agent".to_owned(),
            title: None,
            answers: vec![Default::default(); questions.len()],
            questions,
            step: Some(1),
            status: Status::Open,
            opened_at: "2026-11-23T10:00:00Z".parse().unwrap(),
            finished_at: None,
            delivered_at: None,
        })
        .unwrap();

    let h = start_in(dir.path()).await;
    h.select("t-1").await;
    h.desk.toggle_option(1);
    h.desk.submit();

    let agent = h.agent().await;
    let result = call(&agent, "wait_for_answers", json!({ "ticket": "t-1" })).await;
    let output = result.structured_content.unwrap();
    assert_eq!(output["answers"], json!({ "Q\u{200b}?": "A\u{200b}" }));
}
