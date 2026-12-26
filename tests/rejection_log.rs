//! Alone in its file: the logger is global to the test process.

mod common;

use std::sync::Mutex;

use common::*;
use question_desk::server::ServerSettings;

static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Recorder;

impl log::Log for Recorder {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        if record.level() == log::Level::Warn && record.target().starts_with("question_desk") {
            LINES.lock().unwrap().push(record.args().to_string());
        }
    }

    fn flush(&self) {}
}

#[tokio::test]
async fn each_kind_of_rejection_is_logged_once_with_the_address_and_without_header_values() {
    log::set_logger(&Recorder).unwrap();
    log::set_max_level(log::LevelFilter::Warn);
    let h = start_with(ServerSettings {
        bearer_token: Some("s3cret".into()),
        ..ServerSettings::default()
    })
    .await;
    let send = async |headers: &[(&str, &str)]| {
        let mut request = reqwest::Client::new().post(h.url());
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        request.send().await.unwrap().status().as_u16()
    };

    for _ in 0..3 {
        assert_eq!(send(&[]).await, 401);
        assert_eq!(send(&[("authorization", "Bearer guess")]).await, 401);
        let from_a_page = [
            ("origin", "https://evil.example"),
            ("authorization", "Bearer s3cret"),
        ];
        assert_eq!(send(&from_a_page).await, 403);
    }
    assert_ne!(send(&[("authorization", "Bearer s3cret")]).await, 401);

    assert_eq!(
        *LINES.lock().unwrap(),
        [
            "rejected a request from 127.0.0.1: token missing",
            "rejected a request from 127.0.0.1: token wrong",
            "rejected a request from 127.0.0.1: Origin header present",
        ]
    );
}
