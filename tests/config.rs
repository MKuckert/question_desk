use std::{
    io::{Read as _, Write as _},
    net::TcpStream,
};

use question_desk::{
    config::{self, Config},
    desk::Desk,
    server::{ServerControl, ServerSettings},
};

#[test]
fn an_empty_file_gives_the_defaults() {
    let config = config::parse("").unwrap();
    assert_eq!(config, Config::default());
    assert_eq!(config.host, "127.0.0.1");
    assert_eq!(config.port, 7457);
}

#[test]
fn host_port_and_token_are_read() {
    let config = config::parse(
        r#"
        host = "0.0.0.0"
        port = 8000
        bearer_token = "s3cret"
        "#,
    )
    .unwrap();
    assert_eq!(
        config,
        Config {
            host: "0.0.0.0".into(),
            port: 8000,
            bearer_token: Some("s3cret".into()),
            ..Config::default()
        }
    );
}

#[test]
fn storage_settings_default_to_90_days_in_the_xdg_data_dir() {
    let config = config::parse("").unwrap();
    assert_eq!(config.retention_days, 90);
    assert_eq!(config.data_dir, None);
    assert!(config.persistence);
    assert_eq!(config.data_dir(), question_desk::store::default_data_dir());
}

/// An absolute path on this platform: Windows paths need a drive.
const ABSOLUTE: &str = if cfg!(windows) {
    r"C:\srv\desk"
} else {
    "/srv/desk"
};

#[test]
fn storage_settings_are_read() {
    let config = config::parse(&format!(
        "retention_days = 0\ndata_dir = '{ABSOLUTE}'\npersistence = false\n"
    ))
    .unwrap();
    assert_eq!(config.retention_days, 0);
    assert_eq!(config.data_dir(), Some(ABSOLUTE.into()));
    assert!(!config.persistence);
}

#[test]
fn a_data_dir_under_home_may_start_with_a_tilde() {
    let config = config::parse(r#"data_dir = "~/rounds""#).unwrap();
    let home = directories::BaseDirs::new().unwrap().home_dir().to_owned();
    assert_eq!(config.data_dir(), Some(home.join("rounds")));
}

#[test]
fn a_file_is_read_from_a_given_path() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    assert_eq!(config::load_from(&path).unwrap(), Config::default());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    std::fs::write(&path, "retention_days = 7").unwrap();
    assert_eq!(config::load_from(&path).unwrap().retention_days, 7);
    std::fs::write(&path, "retention_days = -1").unwrap();
    assert!(config::load_from(&path).is_err());
}

#[test]
fn invalid_settings_are_rejected() {
    for text in [
        r#"host = " ""#,
        "port = 0",
        r#"bearer_token = """#,
        r#"bearer_token = "two words""#,
        "unknown = 1",
        r#"data_dir = """#,
        r#"data_dir = "relative/dir""#,
        "retention_days = -5",
    ] {
        assert!(config::parse(text).is_err(), "accepted {text}");
    }
}

#[test]
fn an_error_in_the_token_line_never_shows_the_token() {
    for token_line in [
        r#"bearer_token = "271828"#,
        r#"bearer_token = 271828""#,
        "bearer_token = 271828x",
        "bearer_token = s271828",
        r#"bearer_token = "271828" 271828"#,
        r#"bearer_token = "271828\q""#,
        "bearer_token = 271828",
        "bearer_token = 271828.5",
        "bearer_token = 271828271828271828271828",
        "bearer_token = ['271828']",
        "bearer_token = { value = '271828' }",
        "bearer_token.x = '271828'",
        "bearer_token '271828'",
        "'bearer_token' = 271828",
        "  bearer_token=271828",
        "bearer_token = 'first'\nbearer_token = '271828'",
    ] {
        let text = format!("port = 8000\n{token_line}\nretention_days = 7\n");
        let line = 1 + token_line.lines().count();
        assert_eq!(
            config::parse(&text).unwrap_err(),
            format!("line {line}: `bearer_token` must be set once, as a string in quotes"),
            "{token_line}"
        );
    }
}

#[test]
fn a_token_that_spans_lines_is_not_shown_either() {
    for token in [
        "\"\"\"\n271828\n",
        "\"\"\"\n271828\\q\"\"\"",
        "\n271828",
        "[\n271828",
        "[\n271828\n]",
    ] {
        let error = config::parse(&format!("bearer_token = {token}")).unwrap_err();
        assert!(error.starts_with("line "), "{error}");
        assert!(!error.contains("271828"), "{error}");
    }
}

#[test]
fn an_error_in_another_line_says_what_is_wrong_there() {
    for (line, expected) in [
        ("unknown = 1", "unknown field `unknown`"),
        ("bearer_tokens = 271828", "unknown field `bearer_tokens`"),
        ("not_bearer_token = 1", "unknown field `not_bearer_token`"),
        ("port # not the bearer_token", "key with no value"),
        ("port = 'x' # not the bearer_token", "expected u16"),
        ("port = 70000", "expected u16"),
        ("port =", "expected"),
        (r#"host = "::1"#, "invalid basic string, expected `\"`"),
    ] {
        for newline in ["\n", "\r\n"] {
            let text = format!("bearer_token = 's3cret'{newline}{line}{newline}");
            let error = config::parse(&text).unwrap_err();
            assert!(error.starts_with("line 2: "), "{error}");
            assert!(error.contains(expected), "{error}");
            assert_eq!(error.lines().count(), 1, "{error}");
        }
    }
}

#[test]
fn an_unreadable_config_still_stores_rounds_in_the_default_place() {
    let defaults = Config::default().storage();
    assert!(defaults.persistence);
    assert_eq!(config::storage_of(&Err("broken".into())), defaults);
}

#[test]
fn the_written_file_reads_back() {
    let config = Config {
        host: "localhost".into(),
        port: 9000,
        bearer_token: Some("s3cret".into()),
        retention_days: 0,
        data_dir: Some(ABSOLUTE.into()),
        persistence: false,
    };
    let text = toml::to_string(&config).unwrap();
    assert_eq!(config::parse(&text).unwrap(), config);
    let without_token = Config::default();
    let text = toml::to_string(&without_token).unwrap();
    assert!(!text.contains("bearer_token"), "{text}");
}

fn config_with_token() -> Config {
    Config {
        bearer_token: Some("s3cret".into()),
        ..Config::default()
    }
}

#[cfg(unix)]
fn mode(path: &std::path::Path) -> u32 {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[cfg(unix)]
#[test]
fn only_the_owner_may_read_the_saved_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    config::save_to(&path, &config_with_token()).unwrap();
    assert_eq!(mode(&path), 0o600);
    assert_eq!(config::load_from(&path).unwrap(), config_with_token());
}

#[cfg(unix)]
#[test]
fn the_saved_file_does_not_inherit_the_mode_of_a_left_over_temp_file() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let temp = dir.path().join("config.toml.tmp");
    std::fs::write(&temp, "left over").unwrap();
    std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o644)).unwrap();
    config::save_to(&path, &config_with_token()).unwrap();
    assert_eq!(mode(&path), 0o600);
    assert_eq!(config::load_from(&path).unwrap(), config_with_token());
    assert!(!temp.exists());
}

#[test]
fn a_failed_save_leaves_no_temp_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::create_dir(&path).unwrap();
    std::fs::write(path.join("blocker"), "").unwrap();
    let error = config::save_to(&path, &config_with_token()).unwrap_err();
    assert!(error.starts_with(&path.display().to_string()), "{error}");
    assert!(!dir.path().join("config.toml.tmp").exists());
}

#[test]
fn a_missing_file_is_created_with_a_token_that_the_next_start_reuses() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("question-desk").join("config.toml");
    let created = config::load_or_create(&path).unwrap();

    let token = created.bearer_token.clone().unwrap();
    assert_eq!(token.len(), 64);
    assert!(token.chars().all(|c| c.is_ascii_hexdigit()));
    config::validate(&created).unwrap();
    assert_eq!(
        Config {
            bearer_token: None,
            ..created.clone()
        },
        Config::default()
    );
    #[cfg(unix)]
    assert_eq!(mode(&path), 0o600);

    assert_eq!(config::load_from(&path).unwrap(), created);
    assert_eq!(config::load_or_create(&path).unwrap(), created);
}

#[test]
fn every_created_token_is_different() {
    let dir = tempfile::tempdir().unwrap();
    let token = |name| {
        config::load_or_create(&dir.path().join(name))
            .unwrap()
            .bearer_token
    };
    assert_ne!(token("a.toml"), token("b.toml"));
}

#[test]
fn an_existing_file_is_never_changed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    for text in [
        "",
        "# mine\r\nport = 8000\n",
        "port = ",
        "bearer_token = ''",
    ] {
        std::fs::write(&path, text).unwrap();
        assert_eq!(config::load_or_create(&path), config::load_from(&path));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }
    std::fs::write(&path, b"\xff").unwrap();
    assert!(config::load_or_create(&path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"\xff");
}

#[test]
fn a_file_without_a_token_keeps_the_server_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "port = 8000\n").unwrap();
    assert_eq!(config::load_or_create(&path).unwrap().bearer_token, None);
}

#[cfg(unix)]
#[test]
fn a_symlink_to_a_missing_file_is_an_error_and_stays() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let target = dir.path().join("not-mounted.toml");
    std::os::unix::fs::symlink(&target, &path).unwrap();
    assert!(config::load_or_create(&path).is_err());
    assert_eq!(std::fs::read_link(&path).unwrap(), target);
    assert!(!target.exists());
}

#[test]
fn a_path_that_cannot_be_written_still_gives_a_token() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let blocker_of_the_temp_file = dir.path().join("config.toml.tmp");
    std::fs::create_dir(blocker_of_the_temp_file).unwrap();
    let config = config::load_or_create(&path).unwrap();
    config::validate(&config).unwrap();
    assert!(config.bearer_token.is_some());
    assert!(!path.exists());
}

#[test]
fn a_created_config_protects_the_server() {
    let dir = tempfile::tempdir().unwrap();
    let config = config::load_or_create(&dir.path().join("config.toml")).unwrap();
    let mut server = ServerControl::new(Desk::default());
    let port = port_of(
        &server
            .restart(ServerSettings {
                port: 0,
                ..config.server_settings()
            })
            .unwrap(),
    );
    assert_eq!(post_status(port, ""), 401);
    assert_ne!(post_status(port, &config.bearer_token.unwrap()), 401);
}

fn post_status(port: u16, token: &str) -> u16 {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        stream,
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response[9..12].parse().unwrap()
}

fn settings(port: u16, token: &str) -> ServerSettings {
    ServerSettings {
        port,
        bearer_token: Some(token.into()),
        ..ServerSettings::default()
    }
}

fn port_of(url: &str) -> u16 {
    url.trim_end_matches("/mcp")
        .rsplit(':')
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

#[test]
fn a_restart_applies_new_settings_on_the_same_port() {
    let mut server = ServerControl::new(Desk::default());
    let port = port_of(&server.restart(settings(0, "old")).unwrap());
    assert_eq!(post_status(port, "wrong"), 401);

    let url = server.restart(settings(port, "new")).unwrap();
    assert_eq!(port_of(&url), port);
    assert_eq!(post_status(port, "old"), 401);
    assert_ne!(post_status(port, "new"), 401);
}

#[test]
fn a_failed_restart_keeps_the_previous_server() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let taken_port = taken.local_addr().unwrap().port();
    let mut server = ServerControl::new(Desk::default());
    let port = port_of(&server.restart(settings(0, "old")).unwrap());

    let error = server.restart(settings(taken_port, "new")).unwrap_err();
    assert!(error.contains(&taken_port.to_string()), "{error}");
    assert!(server.is_running());
    assert_ne!(post_status(port, "old"), 401);
}
