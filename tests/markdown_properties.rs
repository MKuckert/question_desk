use jiff::tz::TimeZone;
use proptest::prelude::*;
use pulldown_cmark::{Event, HeadingLevel, Parser, Tag};
use question_desk::{
    export,
    format::{self, Outcome, QuestionResult, RoundResult},
    schema::{Question, QuestionOption},
    store::{DraftAnswer, Status, StoredRound},
};

fn text() -> impl Strategy<Value = String> {
    const PIECES: &[&str] = &[
        "a", "Word", " ", "  ", "\t", "\n", "\n\n", "\r", "\r\n", "*", "**", "_", "`", "```", "~",
        "#", "## ", ">", "- ", "+ ", "1. ", "[", "]", "(", ")", "!", "|", "<", ">", "&", "\\", "=",
        "---", "[ ] ", "ä", "😀",
    ];
    prop::collection::vec(prop::sample::select(PIECES), 0..10).prop_map(|pieces| pieces.concat())
}

fn option() -> impl Strategy<Value = QuestionOption> {
    (text(), text()).prop_map(|(label, description)| QuestionOption {
        label,
        description,
        preview: None,
    })
}

fn answered_question() -> impl Strategy<Value = (Question, DraftAnswer)> {
    (
        text(),
        text(),
        prop::option::of(text()),
        prop::collection::vec((option(), any::<bool>()), 0..4),
        any::<bool>(),
        text(),
    )
        .prop_map(|(question, header, body, options, recommend_first, note)| {
            let selected = options
                .iter()
                .filter(|(_, selected)| *selected)
                .map(|(o, _)| o.label.clone())
                .collect();
            let options: Vec<_> = options.into_iter().map(|(o, _)| o).collect();
            let recommended = options
                .first()
                .filter(|_| recommend_first)
                .map(|o| o.label.clone());
            let question = Question {
                question,
                header,
                body,
                options,
                multi_select: true,
                recommended,
            };
            (question, DraftAnswer { selected, note })
        })
}

fn stored_round() -> impl Strategy<Value = StoredRound> {
    (
        prop::option::of(text()),
        text(),
        prop::sample::select(vec![Status::Open, Status::Answered, Status::Cancelled]),
        prop::collection::vec(answered_question(), 1..4),
    )
        .prop_map(|(title, session, status, questions)| {
            let (questions, answers) = questions.into_iter().unzip();
            StoredRound {
                id: "round-1".to_owned(),
                ticket: "round-1".to_owned(),
                session,
                title,
                questions,
                answers,
                step: None,
                status,
                opened_at: "2026-11-23T10:00:00Z".parse().unwrap(),
                finished_at: (status != Status::Open)
                    .then(|| "2026-11-23T10:05:00Z".parse().unwrap()),
                delivered_at: None,
            }
        })
}

fn round_result() -> impl Strategy<Value = RoundResult> {
    (
        prop::sample::select(vec![Outcome::Submitted, Outcome::Cancelled]),
        prop::collection::vec(
            (text(), prop::option::of(text()), prop::option::of(text())),
            1..4,
        ),
    )
        .prop_map(|(outcome, questions)| RoundResult {
            ticket: "round-1".to_owned(),
            outcome,
            questions: questions
                .into_iter()
                .map(|(question, answer, note)| QuestionResult {
                    question,
                    answer,
                    note,
                })
                .collect(),
        })
}

fn top_level_headings(markdown: &str) -> Vec<HeadingLevel> {
    let mut depth = 0;
    let mut levels = Vec::new();
    for event in Parser::new(markdown) {
        match event {
            Event::Start(Tag::BlockQuote(_) | Tag::List(_)) => depth += 1,
            Event::End(pulldown_cmark::TagEnd::BlockQuote(_) | pulldown_cmark::TagEnd::List(_)) => {
                depth -= 1
            }
            Event::Start(Tag::Heading { level, .. }) if depth == 0 => levels.push(level),
            _ => {}
        }
    }
    levels
}

proptest! {
    #[test]
    fn the_export_has_one_section_per_question(round in stored_round()) {
        let markdown = export::markdown(&round, &TimeZone::UTC);
        let mut expected = vec![HeadingLevel::H1];
        expected.extend(round.questions.iter().map(|_| HeadingLevel::H2));
        prop_assert_eq!(top_level_headings(&markdown), expected, "{}", markdown);
    }

    #[test]
    fn the_agent_text_can_always_be_written(result in round_result()) {
        format::text(&result);
    }

    #[test]
    fn the_agent_text_in_blocks_has_one_section_per_question(mut result in round_result()) {
        result.questions[0].note = Some("line\nline".to_owned());
        let markdown = format::text(&result);
        let expected = vec![HeadingLevel::H2; result.questions.len()];
        prop_assert_eq!(top_level_headings(&markdown), expected, "{}", markdown);
    }
}
