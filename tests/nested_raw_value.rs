//! RUSTSEC-2026-0650. Alone in this file because a stack overflow aborts the whole test binary.

mod common;

use common::*;

fn nested_raw_value(layers: usize) -> String {
    let mut nested = "1".to_owned();
    for _ in 0..layers {
        let text = format!("{}{nested}{}", "[".repeat(120), "]".repeat(120))
            .replace('\\', "\\u005c")
            .replace('"', "\\u0022");
        nested = format!(r#"{{"$serde_json::private::RawValue":"{text}"}}"#);
    }
    nested
}

async fn post(h: &Harness, body: String) -> (u16, String) {
    let response = reqwest::Client::new()
        .post(h.url())
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .body(body)
        .send()
        .await
        .expect("request is answered");
    let status = response.status().as_u16();
    (status, response.text().await.expect("response has a body"))
}

#[tokio::test]
async fn a_deeply_nested_raw_value_does_not_crash_the_server() {
    let h = start().await;

    // rmcp reads `arguments` itself as a map, so only a value below it reaches the affected code.
    let nested = nested_raw_value(400);
    let (status, body) = post(
        &h,
        format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"ask_user_question","arguments":{{"x":{nested}}}}}}}"#
        ),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert!(body.contains(r#""id":1,"error""#), "{body}");

    let (status, body) = post(&h, r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#.to_owned()).await;
    assert_eq!(status, 200, "{body}");
    assert!(body.contains(r#""id":2,"result""#), "{body}");
}
