use super::*;

fn file(source: &str, windows: bool) -> Option<String> {
    match ImageSource::parse_on(source, windows)? {
        ImageSource::File(path) => Some(path.into_os_string().into_string().unwrap()),
        ImageSource::Web(url) => panic!("{url}"),
    }
}

#[test]
fn an_absolute_path_or_file_url_of_this_machine_is_loadable() {
    for (source, path) in [
        ("/Users/me/mock-b.png", "/Users/me/mock-b.png"),
        ("/dev/zero", "/dev/zero"),
        ("/a/Übersicht 100%25.png", "/a/Übersicht 100%25.png"),
        ("/a/U\u{308}\u{202f}b.png", "/a/U\u{308}\u{202f}b.png"),
        ("/a/..b/c...png", "/a/..b/c...png"),
        ("/a/~/b.png", "/a/~/b.png"),
        (r"/a/b\c.png", r"/a/b\c.png"),
        ("file:///a/b.png", "/a/b.png"),
        ("FILE://LocalHost/a/b.png", "/a/b.png"),
        ("file:///a/b%20c%23%C3%9c%7E.png", "/a/b c#Ü~.png"),
        ("file:///a/Ü b%.png", "/a/Ü b%.png"),
        ("file:///a/100%25.png", "/a/100%.png"),
        ("file:///a/U%CC%88.png", "/a/U\u{308}.png"),
    ] {
        assert_eq!(file(source, false).as_deref(), Some(path), "{source}");
    }
    for (source, path) in [
        (r"C:\Users\me\mock-b.png", r"C:\Users\me\mock-b.png"),
        ("c:/Users/me/mock b.png", "c:/Users/me/mock b.png"),
        (r"C:\\a\\b.png", r"C:\\a\\b.png"),
        (r"C:\console\com.png", r"C:\console\com.png"),
        ("file:///C:/a/b%20c.png", "C:/a/b c.png"),
        ("file:///c%3A/a/b.png", "c:/a/b.png"),
        ("file://localhost/C:/a/b.png", "C:/a/b.png"),
    ] {
        assert_eq!(file(source, true).as_deref(), Some(path), "{source}");
    }
}

#[test]
fn a_path_that_is_relative_remote_or_misleading_is_not_loadable() {
    let anywhere = [
        "",
        " ",
        "a.png",
        "docs/a.png",
        "./a.png",
        "../a.png",
        "~/a.png",
        "~me/a.png",
        "C:a.png",
        "//host/share/a.png",
        "///host/share/a.png",
        r"\\host\share\a.png",
        r"/\host\share\..\..\a.png/..",
        r"\/host/share/a.png",
        r"\\?\C:\a.png",
        r"\\?\UNC\host\share\a.png",
        r"\\.\PhysicalDrive0",
        r"\??\C:\a.png",
        r"\a.png",
        "//?/C:/a.png",
        "//./pipe/a",
        "/a/../b.png",
        "/a/./b.png",
        "/a/..",
        "/a\0.png",
        "/a\n.png",
        "/a/\u{202e}gnp.exe",
        "/a/b\u{200b}.png",
        "/a/b.png ",
        " /a/b.png",
        "/a/b.png\u{a0}",
        "file:/a.png",
        "file:a.png",
        "file://",
        "file://a.png",
        "file://localhost",
        "file://localhost.example.com/a.png",
        "file://localhost:80/a.png",
        "file://127.0.0.1/a.png",
        "file://host/share/a.png",
        "file:////host/share/a.png",
        "file://localhost//host/share/a.png",
        "file:///%2Fhost/share/a.png",
        "file:///%5C%5Chost/share/a.png",
        r"file:///\/host/share/../a.png",
        r"file://\\host\share\a.png",
        "file:///a/../b.png",
        "file:///a/%2e%2e/b.png",
        "file:///a%2Fb.png",
        "file:///a/%73ecret.png",
        "file:///a.png?b",
        "file:///a.png#b",
        "file:///a%00.png",
        "file:///a%E2%80%AEb.png",
        "file:///a%FF.png",
        "file://me@localhost/a.png",
    ];
    let on_unix = [r"C:\a.png", "C:/a.png"];
    let on_windows = [
        "/a.png",
        "/C:/a.png",
        "file:///a.png",
        "file://C:/a.png",
        "file:///C|/a.png",
        "file:///C:a.png",
        "file:///C:/a%5Cb.png",
        "C:",
        "CC:/a.png",
        "1:/a.png",
        r"C:\a\..\b.png",
        r"C:\a/../b.png",
        r"C:\a.png:stream",
        r"C:\a.png::$DATA",
        r"C:\a.png.",
        r"C:\a \b.png",
        r"C:\a?.png",
        r"C:\NUL",
        r"C:\a\con.png",
        r"C:\a\Com1 .png",
        "C:/a/COM¹.png",
        "C:/lpt9/a.png",
        "C:/conin$",
        "file:///C:/aux.png",
    ];
    for source in anywhere.iter().chain(&on_unix) {
        assert_eq!(ImageSource::parse_on(source, false), None, "{source:?}");
    }
    for source in anywhere.iter().chain(&on_windows) {
        assert_eq!(ImageSource::parse_on(source, true), None, "{source:?}");
    }
}

#[test]
fn an_https_url_with_an_evident_host_and_path_is_loadable() {
    for source in [
        "https://example.com",
        "https://example.com/",
        "HTTPS://Example.COM/a.png",
        "https://example.com:8443/a.png",
        "https://example.com:443/a.png",
        "https://example.com?a",
        "https://example.com/a..b/Ü c%20d.png?e=/../f&g=h@i#j",
        "https://xn--bcher-kva.example/a.png",
        "https://127.0.0.1/a.png",
        "https://[::1]:8443/a.png",
    ] {
        let expected = Some(ImageSource::Web(Url::parse(source).unwrap()));
        assert_eq!(ImageSource::parse_on(source, false), expected, "{source}");
        assert_eq!(ImageSource::parse_on(source, true), expected, "{source}");
    }
}

#[test]
fn any_other_url_is_not_loadable() {
    for source in [
        "http://example.com/a.png",
        "ftp://example.com/a.png",
        "data:image/png;base64,iVBORw0KGgo=",
        "bytes://a.png",
        "javascript:alert(1)",
        "https:",
        "https://",
        "https:/example.com/a.png",
        "https:example.com/a.png",
        "https:///example.com/a.png",
        r"https:\\example.com\a.png",
        r"https://\example.com/a.png",
        "https://me@example.com/a.png",
        "https://@example.com/a.png",
        "https://me:secret@example.com/a.png",
        "https://github.com:443@example.com/a.png",
        r"https://github.com\@example.com/a.png",
        r"https://example.com/a\..\b.png",
        "https://example.com/a/../b.png",
        "https://example.com/a/%2E%2e/b.png",
        "https://example.com/.%2e",
        "https://b\u{fc}cher.example/a.png",
        "https://g\u{456}thub.com/a.png",
        "https://example\u{3002}com/a.png",
        "https://ex%61mple.com/a.png",
        "https://2130706433/a.png",
        "https://0x7f.1/a.png",
        "https://127.1/a.png",
        "https://example.com/a\n.png",
        "https://example.com/\u{202e}gnp",
        "https://exa\u{200b}mple.com/a.png",
        "https://exa mple.com/a.png",
        "https://example.com/a.png ",
        "https://example.com:x/a.png",
    ] {
        assert_eq!(ImageSource::parse_on(source, false), None, "{source:?}");
        assert_eq!(ImageSource::parse_on(source, true), None, "{source:?}");
    }
}
