//! Alone in its file: the logger is global to the test process.

mod common;

use common::*;
use question_desk::store::Store;
use serde_json::json;

#[tokio::test]
async fn the_log_names_rounds_without_giving_their_tickets_away() {
    const TICKET: &str = "db-choice-7f3k9q2m";
    record_log();
    let dir = tempfile::tempdir().unwrap();
    let rounds = Store::new(dir.path()).rounds_dir();
    let blocker = rounds.join(format!(".{TICKET}@2.json.tmp"));
    std::fs::create_dir_all(&blocker).unwrap();
    std::fs::write(rounds.join(format!("{TICKET}.json")), "{").unwrap();
    let other_id = r#"{"version":1,"id":"api-style-x4w8r6t1","ticket":"api-style-x4w8r6t1","session":"x","questions":[{"question":"Q?","header":"H"}],"answers":[{}],"status":"open","opened_at":"2026-01-01T00:00:00Z"}"#;
    std::fs::write(rounds.join(format!("{TICKET}@3.json")), other_id).unwrap();

    let h = start_in(dir.path()).await;
    let skipped = "skipping question round db-c…: unreadable, see the notice in the window";
    assert_eq!(logged(), [skipped, skipped]);

    let agent = h.agent().await;
    let ask =
        tokio::spawn(async move { call(&agent, "ask_user_question", db_round(TICKET)).await });
    let round = h.appeared(TICKET).await;
    assert_eq!(round.id.as_str(), format!("{TICKET}@2"));
    h.desk.flush();
    h.desk.delete(&round.id);
    h.desk.flush();
    ask.await.unwrap();

    let failures = logged().split_off(2);
    for action in ["save", "delete"] {
        let line = format!("cannot {action} question round db-c…, trying again later: ");
        assert!(
            failures.iter().any(|l| l.starts_with(&line)),
            "{failures:?}"
        );
    }

    std::fs::remove_dir(&blocker).unwrap();
    assert_eq!(h.desk.flush(), 0, "nothing is left to retry and log");
    let before = logged().len();
    let agent = h.agent().await;
    for guess in ["db-choice-7f3k9q2n", "db-choice-7f3k9q2", "x"] {
        let result = call(&agent, "wait_for_answers", json!({ "ticket": guess })).await;
        assert_eq!(result.is_error, Some(true));
        assert!(text(&result).contains(guess), "the Agent is told as before");
    }
    let lines = logged();
    assert_eq!(
        lines[before..],
        ["a request from 127.0.0.1 asked for an unknown Ticket"]
    );
    for part in ["7f3k", "9q2m", "x4w8", "api-"] {
        assert!(lines.iter().all(|l| !l.contains(part)), "{lines:?}");
    }
}
