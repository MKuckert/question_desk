mod common;

use common::*;
use question_desk::{
    schema::{Question, parse_ask},
    store::{Status, Store, StoredRound},
};
use serde_json::{Value, json};

fn full_round() -> Value {
    json!({
        "ticket": "t1",
        "title": "T",
        "source": "S",
        "questions": [
            { "question": "First?", "header": "H" },
            {
                "question": "Second?",
                "header": "H",
                "body": "B",
                "recommended": "R",
                "options": [
                    { "label": "L", "description": "D" },
                    { "label": "M", "description": "D", "preview": "P" }
                ]
            }
        ]
    })
}

fn with_text(pointer: &str, text: String) -> Value {
    let mut round = full_round();
    *round.pointer_mut(pointer).expect("the field exists") = text.into();
    round
}

#[test]
fn each_text_is_accepted_at_its_limit_and_rejected_above_it() {
    let cases = [
        ("/title", "title", 200, "201", "200"),
        ("/source", "source", 200, "201", "200"),
        (
            "/questions/1/header",
            "questions[1].header",
            200,
            "201",
            "200",
        ),
        (
            "/questions/1/options/1/label",
            "questions[1].options[1].label",
            200,
            "201",
            "200",
        ),
        (
            "/questions/1/question",
            "questions[1].question",
            10_000,
            "10,001",
            "10,000",
        ),
        (
            "/questions/1/options/1/description",
            "questions[1].options[1].description",
            10_000,
            "10,001",
            "10,000",
        ),
        (
            "/questions/1/recommended",
            "questions[1].recommended",
            10_000,
            "10,001",
            "10,000",
        ),
        (
            "/questions/1/body",
            "questions[1].body",
            20_000,
            "20,001",
            "20,000",
        ),
        (
            "/questions/1/options/1/preview",
            "questions[1].options[1].preview",
            20_000,
            "20,001",
            "20,000",
        ),
    ];
    for (pointer, path, limit, above, shown_limit) in cases {
        for char in ["x", "ä", "🦀"] {
            parse_ask(with_text(pointer, char.repeat(limit)))
                .unwrap_or_else(|e| panic!("{path} at the limit: {e}"));
            assert_eq!(
                parse_ask(with_text(pointer, char.repeat(limit + 1))).unwrap_err(),
                format!(
                    "`{path}` has {above} characters; at most {shown_limit} are allowed; shorten the text"
                )
            );
        }
    }
}

fn round_filled_to_the_total() -> Value {
    let mut round = full_round();
    let questions = round["questions"].as_array_mut().unwrap();
    for (i, chars) in [20_000, 20_000, 20_000, 20_000, 19_926].iter().enumerate() {
        questions.push(json!({
            "question": format!("Filler {i}?"),
            "header": "H",
            "body": "ä".repeat(*chars)
        }));
    }
    round
}

#[test]
fn all_texts_of_a_round_together_are_limited_too() {
    parse_ask(round_filled_to_the_total()).unwrap();
    for pointer in [
        "/title",
        "/source",
        "/questions/1/question",
        "/questions/1/header",
        "/questions/1/body",
        "/questions/1/recommended",
        "/questions/1/options/1/label",
        "/questions/1/options/1/description",
        "/questions/1/options/1/preview",
    ] {
        let mut round = round_filled_to_the_total();
        let field = round.pointer_mut(pointer).expect("the field exists");
        *field = format!("{}x", field.as_str().unwrap()).into();
        assert_eq!(
            parse_ask(round).unwrap_err(),
            "the texts of the round have 100,001 characters together; at most 100,000 are allowed; shorten the texts or split the round",
            "{pointer}"
        );
    }
}

#[tokio::test]
async fn a_text_above_its_limit_is_a_tool_error_and_never_reaches_the_user() {
    let h = start().await;
    let agent = h.agent().await;
    let args = with_text("/questions/1/body", "x".repeat(31_204));
    let result = call(&agent, "ask_user_question", args).await;
    assert_eq!(result.is_error, Some(true));
    assert_eq!(
        text(&result),
        "`questions[1].body` has 31,204 characters; at most 20,000 are allowed; shorten the text"
    );
    assert!(h.desk.sessions().is_empty());
}

fn stored_above_every_limit(ticket: &str, status: Status) -> StoredRound {
    let long = "x".repeat(100_001);
    let question: Question = serde_json::from_value(json!({
        "question": long,
        "header": long,
        "body": long,
        "recommended": long,
        "options": [{ "label": long, "description": long, "preview": long }]
    }))
    .unwrap();
    StoredRound {
        id: ticket.into(),
        ticket: ticket.to_owned(),
        session: long.clone(),
        title: Some(long),
        questions: vec![question],
        answers: vec![Default::default()],
        step: None,
        status,
        opened_at: "2026-11-23T10:00:00Z".parse().unwrap(),
        finished_at: (status != Status::Open).then(|| "2026-11-23T10:05:00Z".parse().unwrap()),
        delivered_at: None,
    }
}

#[tokio::test]
async fn stored_rounds_above_every_limit_still_load_and_are_picked_up() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    store
        .save(&stored_above_every_limit("open-1", Status::Open))
        .unwrap();
    store
        .save(&stored_above_every_limit("finished-1", Status::Answered))
        .unwrap();

    let h = start_in(dir.path()).await;
    h.select("open-1").await;
    h.desk.set_note("Go");
    h.desk.submit();

    let agent = h.agent().await;
    for ticket in ["open-1", "finished-1"] {
        let result = call(&agent, "wait_for_answers", json!({ "ticket": ticket })).await;
        assert_eq!(result.is_error, Some(false), "{ticket}");
        let output = result.structured_content.unwrap();
        assert_eq!(output["status"], json!("answered"), "{ticket}");
    }
}

#[tokio::test]
async fn a_long_client_name_or_title_is_shortened_and_the_call_accepted() {
    let long = "ä".repeat(201);
    for (ticket, agent) in [
        ("name-1", agent_named(&long, None)),
        ("title-1", agent_named("codex", Some(&long))),
    ] {
        let h = start().await;
        let agent = h.agent_as(agent).await;
        let ask =
            tokio::spawn(async move { call(&agent, "ask_user_question", db_round(ticket)).await });
        h.select(ticket).await;
        assert_eq!(h.desk.sessions()[0].label, "ä".repeat(200));
        h.desk.submit();
        assert_eq!(ask.await.unwrap().is_error, Some(false));
    }
}
