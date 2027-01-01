use std::{
    io::Cursor,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio_rustls::rustls;

use super::*;
use crate::ui::{
    images::{QuestionKey, TEXTURE_NAME, Web, decode},
    visible_source::unambiguous_source,
};

const LOAD: &str = "Load image";
const DEADLINE: Duration = Duration::from_secs(20);

fn encoded(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
    let image = RgbImage::from_pixel(width, height, Rgb([200, 30, 30]));
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::from(image)
        .write_to(&mut bytes, format)
        .unwrap();
    bytes.into_inner()
}

pub(super) fn png(width: u32, height: u32) -> Vec<u8> {
    encoded(width, height, ImageFormat::Png)
}

pub(super) struct Files(tempfile::TempDir);

impl Files {
    pub(super) fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    /// With slashes on Windows too: Markdown drops a backslash before a dot.
    fn source(&self, name: &str) -> String {
        let source = self.path(name).into_os_string().into_string().unwrap();
        if cfg!(windows) {
            source.replace('\\', "/")
        } else {
            source
        }
    }

    pub(super) fn write(&self, name: &str, bytes: &[u8]) -> String {
        std::fs::write(self.path(name), bytes).unwrap();
        self.source(name)
    }
}

fn file_url(source: &str) -> String {
    url::Url::from_file_path(source).unwrap().into()
}

impl Window {
    fn image_sizes(&self) -> Vec<egui::Vec2> {
        let textures = self.ctx.tex_manager();
        let textures = textures.read();
        self.pictures
            .iter()
            .filter(|(id, _)| textures.meta(*id).is_some_and(|m| m.name == TEXTURE_NAME))
            .map(|(_, rect)| rect.size())
            .collect()
    }

    fn textures(&self) -> Vec<[usize; 2]> {
        self.ctx
            .tex_manager()
            .read()
            .allocated()
            .filter(|(_, meta)| meta.name == TEXTURE_NAME)
            .map(|(_, meta)| meta.resolution)
            .collect()
    }

    fn count(&self, text: &str) -> usize {
        self.texts.iter().filter(|(t, _)| t == text).count()
    }

    fn wait_while_loading(&mut self) {
        let start = Instant::now();
        while self.shows("Loading image…") {
            assert!(start.elapsed() < DEADLINE, "still loading");
            std::thread::sleep(Duration::from_millis(2));
            self.frame(vec![], false);
        }
        self.settle();
    }

    pub(super) fn load(&mut self) {
        self.time += 1.0;
        self.click(LOAD);
        self.wait_while_loading();
    }

    fn load_buttons(&self) -> Vec<egui::Pos2> {
        self.texts
            .iter()
            .filter(|(text, _)| text == LOAD)
            .map(|(_, rect)| rect.center())
            .collect()
    }

    fn tap(&mut self, pos: egui::Pos2) {
        self.click_at(pos, egui::PointerButton::Primary);
    }

    pub(super) fn hover(&mut self, pos: egui::Pos2) {
        self.frame(vec![egui::Event::PointerMoved(pos)], false);
        for _ in 0..60 {
            self.frame(vec![], false);
        }
    }
}

enum Answer {
    Bytes(Vec<u8>),
    Endless,
    Silence,
}

struct TlsServer {
    port: u16,
    connections: Arc<std::sync::atomic::AtomicUsize>,
    requests: Arc<Mutex<Vec<String>>>,
    runtime: Option<tokio::runtime::Runtime>,
}

const CERTIFICATE: &[u8] = include_bytes!("tls-cert.der");

impl TlsServer {
    fn new(answer: Answer) -> Self {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let key = rustls::pki_types::PrivatePkcs8KeyDer::from(&include_bytes!("tls-key.der")[..]);
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![CERTIFICATE.into()], key.into())
            .unwrap();
        let tls = tokio_rustls::TlsAcceptor::from(Arc::new(config));
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let listener = runtime
            .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::<Mutex<Vec<String>>>::default();
        let connections = Arc::<std::sync::atomic::AtomicUsize>::default();
        let answer = Arc::new(answer);
        let (seen, connected) = (requests.clone(), connections.clone());
        runtime.spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                connected.fetch_add(1, Ordering::SeqCst);
                let (tls, answer, seen) = (tls.clone(), answer.clone(), seen.clone());
                tokio::spawn(async move {
                    let mut stream = tls.accept(stream).await.ok()?;
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") {
                        request.push(stream.read_u8().await.ok()?);
                    }
                    seen.lock()
                        .unwrap()
                        .push(String::from_utf8(request).unwrap());
                    match &*answer {
                        Answer::Bytes(bytes) => stream.write_all(bytes).await.ok()?,
                        Answer::Endless => {
                            let head = b"HTTP/1.1 200 OK\r\n\r\n";
                            stream.write_all(head).await.ok()?;
                            loop {
                                stream.write_all(&[0; 64 * 1024]).await.ok()?;
                            }
                        }
                        Answer::Silence => std::future::pending().await,
                    }
                    stream.shutdown().await.ok()
                });
            }
        });
        Self {
            port,
            connections,
            requests,
            runtime: Some(runtime),
        }
    }

    fn with_response(head: &str, body: &[u8]) -> Self {
        let head = format!("HTTP/1.1 {head}\r\nConnection: close\r\n\r\n");
        Self::new(Answer::Bytes([head.as_bytes(), body].concat()))
    }

    fn url(&self, path: &str) -> String {
        format!("https://127.0.0.1:{}{path}", self.port)
    }

    fn trusted_by(&self, window: &mut Window) {
        window.app.images.web = Web {
            timeout: DEADLINE,
            only_trusted: Some(reqwest::Certificate::from_der(CERTIFICATE).unwrap()),
        };
    }

    fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }

    fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

impl Drop for TlsServer {
    fn drop(&mut self) {
        self.runtime.take().unwrap().shutdown_background();
    }
}

fn reason_for(source: &str) -> String {
    let [mut window, _] = question_page_and_history_with_body(&format!("![Mock](<{source}>)"));
    window.load();
    reason_shown(&window, source)
}

fn reason_shown(window: &Window, source: &str) -> String {
    window.rect_of("Image not loaded");
    let below = window.rect_of(&unambiguous_source(source)).bottom() - 1.0;
    let button = window.rect_of(LOAD).top();
    let reasons: Vec<_> = window
        .texts
        .iter()
        .filter(|(_, rect)| rect.top() > below && rect.bottom() < button)
        .map(|(text, _)| text.clone())
        .collect();
    assert_eq!(reasons.len(), 1, "{:?}", window.texts);
    assert!(window.textures().is_empty());
    reasons[0].clone()
}

#[test]
fn a_png_and_a_jpeg_load_from_a_path_and_a_file_url() {
    let files = Files::new();
    let png_named_jpg = files.write("a b.jpg", &png(60, 40));
    let jpeg_named_png = files.write("b.png", &encoded(60, 40, ImageFormat::Jpeg));
    let localhost = file_url(&png_named_jpg).replace("file://", "file://localhost");
    for source in [
        &png_named_jpg,
        &jpeg_named_png,
        &file_url(&png_named_jpg),
        &file_url(&jpeg_named_png),
        &localhost,
    ] {
        for mut window in question_page_and_history_with_body(&format!("![Mock](<{source}>)")) {
            window.load();
            assert_eq!(window.image_sizes(), [egui::vec2(60.0, 40.0)], "{source}");
            assert_eq!(window.textures(), [[60, 40]]);
            assert!(!window.shows("Image not loaded"));
        }
    }
}

#[test]
fn a_png_and_a_jpeg_load_from_https() {
    for bytes in [png(60, 40), encoded(60, 40, ImageFormat::Jpeg)] {
        let server = TlsServer::with_response("200 OK", &bytes);
        let source = server.url("/a%20b.txt?c=d#e");
        for mut window in question_page_and_history_with_body(&format!("![Mock]({source})")) {
            server.trusted_by(&mut window);
            window.load();
            assert_eq!(window.image_sizes(), [egui::vec2(60.0, 40.0)]);
        }
        let requests = server.requests();
        assert_eq!(requests.len(), 2);
        for request in requests {
            assert!(request.starts_with("GET /a%20b.txt?c=d HTTP/1.1\r\n"));
            let request = request.to_lowercase();
            for header in ["cookie:", "referer:", "authorization:", "origin:"] {
                assert!(!request.contains(header), "{request}");
            }
            assert!(
                request.contains("user-agent: question-desk\r\n"),
                "{request}"
            );
        }
    }
}

#[test]
fn only_the_tapped_image_is_loaded() {
    let server = TlsServer::with_response("200 OK", &png(60, 40));
    let (first, second) = (server.url("/first.png"), server.url("/second.png"));
    let body = format!("![First]({first})\n\n![Second]({second})");
    let [_, mut window] = question_page_and_history_with_body(&body);
    server.trusted_by(&mut window);
    window.settle();
    assert_eq!(server.connections(), 0, "showing the body connects nowhere");

    let below_first = window.rect_of(&first).bottom();
    let button = window
        .texts
        .iter()
        .filter(|(text, rect)| text == LOAD && rect.top() > below_first)
        .map(|(_, rect)| rect.center())
        .max_by(|a, b| a.y.total_cmp(&b.y))
        .unwrap();
    window.click_at(button, egui::PointerButton::Primary);
    window.wait_while_loading();

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].starts_with("GET /second.png "));
    window.rect_of(&first);
    assert_eq!(window.image_sizes().len(), 1);
}

fn two_images_on_page_and_in_history(files: &Files) -> [Window; 2] {
    let first = files.write("first.png", &png(60, 40));
    let second = files.write("second.png", &png(60, 40));
    question_page_and_history_with_body(&format!("![First](<{first}>)\n\n![Second](<{second}>)"))
}

#[test]
fn a_tap_loads_only_that_local_image() {
    let files = Files::new();
    for mut window in two_images_on_page_and_in_history(&files) {
        window.tap(window.load_buttons()[1]);
        window.wait_while_loading();
        assert_eq!(window.image_sizes().len(), 1);
        assert_eq!(window.textures().len(), 1);
        assert_eq!(window.load_buttons().len(), 1);
        window.rect_of("Image not loaded");
        window.rect_of(&files.source("first.png"));
        assert!(!window.shows(&files.source("second.png")));
    }
}

#[test]
fn a_tap_right_after_another_one_does_nothing() {
    let files = Files::new();
    for mut window in two_images_on_page_and_in_history(&files) {
        window.tap(window.load_buttons()[0]);
        window.tap(*window.load_buttons().last().unwrap());
        window.wait_while_loading();
        assert_eq!(window.textures().len(), 1);
        window.rect_of(&files.source("second.png"));
    }
}

#[test]
fn a_tap_right_after_an_image_appeared_does_nothing() {
    let files = Files::new();
    for mut window in two_images_on_page_and_in_history(&files) {
        window.time += 10.0;
        let round = window.app.desk.current().unwrap();
        let key = QuestionKey::new(&round, 0);
        let (release, hang) = mpsc::channel::<()>();
        let load = move || {
            let _ = hang.recv();
            decode(&png(60, 40))
        };
        let first = files.source("first.png");
        window.app.images.load_with(&window.ctx, key, first, load);
        window.settle();
        window.time += 10.0;
        drop(release);
        window.wait_while_loading();
        assert_eq!(window.textures().len(), 1);

        window.click(LOAD);
        assert_eq!(window.count("Image not loaded"), 1);

        window.load();
        assert_eq!(window.textures().len(), 2);
    }
}

#[test]
fn a_tap_right_after_a_banner_moved_the_page_loads_nothing() {
    let files = Files::new();
    let source = files.write("a.png", &png(60, 40));
    let (_dir, desk) = desk_with_delivered_rounds(&["Caching", "Database"]);
    ask_with_body(&desk, &format!("![Mock](<{source}>)"));
    let mut window = Window::new(desk.clone());
    window.collapse_sidebar();
    let tap_does_nothing = |window: &mut Window, change: &str| {
        window.settle();
        window.click(LOAD);
        assert_eq!(window.count("Image not loaded"), 1, "{change}");
        window.time += 1.0;
    };

    let _first = desk.pickup("Caching", None).unwrap();
    tap_does_nothing(&mut window, "the banner appeared");
    let _second = desk.pickup("Database", None).unwrap();
    tap_does_nothing(&mut window, "it got a button for more requests");
    window.click("Decline");
    tap_does_nothing(&mut window, "the next request moved up");
    window.click("Decline");
    tap_does_nothing(&mut window, "the banner went away");

    window.load();
    assert_eq!(window.textures().len(), 1);
}

#[test]
fn the_second_click_of_a_double_click_loads_nothing() {
    let files = Files::new();
    let source = files.write("a.png", &png(60, 40));
    let body = format!("![Mock](<{source}>)");
    let [window, _] = question_page_and_history_with_body(&body);
    let button = window.load_buttons()[0];

    let desk = Desk::default();
    let mut window = Window::new(desk.clone());
    window.time += 10.0;
    window.tap(button);
    ask_with_body(&desk, &body);
    window.settle();
    assert_eq!(window.load_buttons(), [button]);
    window.tap(button);
    window.rect_of("Image not loaded");
}

#[test]
fn the_alt_text_cannot_look_like_the_source() {
    let files = Files::new();
    let source = files.write("a.png", &png(200, 100));
    let body = format!("![`/safe/b.png` ***now***](<{source}>)");
    let looks_right = |window: &Window| {
        let alt: Vec<_> = window
            .galleys
            .iter()
            .filter(|galley| galley.text() == "/safe/b.png now")
            .collect();
        assert_eq!(alt.len(), 1, "{:?}", window.texts);
        for section in &alt[0].job.sections {
            assert_eq!(
                section.format.font_id,
                FontId::proportional(theme::TEXT_BODY)
            );
            assert_eq!(section.format.background, Color32::TRANSPARENT);
            assert!(!section.format.italics);
        }
        let monospace: Vec<_> = window
            .galleys
            .iter()
            .filter(|galley| {
                let mut sections = galley.job.sections.iter();
                sections.any(|s| s.format.font_id.family == egui::FontFamily::Monospace)
            })
            .map(|galley| galley.text())
            .collect();
        assert_eq!(monospace, [&source]);
    };
    for mut window in question_page_and_history_with_body(&body) {
        looks_right(&window);
        window.load();
        let (_, rect) = window
            .pictures
            .iter()
            .find(|(_, rect)| rect.width() == 200.0)
            .unwrap();
        window.hover(rect.center());
        looks_right(&window);
    }
}

#[test]
fn every_question_needs_its_own_tap() {
    let files = Files::new();
    let source = files.write("a.png", &png(60, 40));
    let body = format!("![Mock](<{source}>)");
    let desk = Desk::default();
    let questions = ["One?", "Two?"].map(
        |question| serde_json::json!({ "question": question, "header": "Mock", "body": body }),
    );
    let input = serde_json::json!({ "ticket": "db-1", "questions": questions });
    let _agent = desk
        .ask(crate::schema::parse_ask(input).unwrap(), None)
        .unwrap();
    let mut window = Window::new(desk.clone());
    window.load();
    assert_eq!(window.image_sizes().len(), 1);

    desk.next();
    window.settle();
    window.rect_of(LOAD);
    assert!(window.image_sizes().is_empty());

    desk.submit();
    desk.select(&desk.history()[0].id);
    window.settle();
    assert_eq!(
        window.image_sizes().len(),
        1,
        "a finished round keeps its image"
    );
    window.rect_of(LOAD);
}

#[test]
fn a_source_that_is_there_twice_loads_with_one_tap() {
    let files = Files::new();
    let image = format!("![Mock](<{}>)", files.write("a.png", &png(60, 40)));
    let body = format!("| A | B |\n|-|-|\n| {image} | {image} |");
    for mut window in question_page_and_history_with_body(&body) {
        assert_eq!(window.count(LOAD), 2);
        let button = window.texts.iter().find(|(text, _)| text == LOAD).unwrap();
        window.click_at(button.1.center(), egui::PointerButton::Primary);
        window.wait_while_loading();
        assert_eq!(window.image_sizes().len(), 2);
        assert_eq!(window.textures().len(), 1);
        assert!(!window.shows(" use of "), "{:?}", window.texts);
    }
}

#[test]
fn after_a_restart_every_image_is_a_placeholder_again() {
    let files = Files::new();
    let source = files.write("a.png", &png(60, 40));
    let data = tempfile::tempdir().unwrap();
    let desk = Desk::with_store(Store::new(data.path()));
    ask_with_body(&desk, &format!("![Mock](<{source}>)"));
    let mut window = Window::new(desk.clone());
    window.load();
    assert_eq!(window.image_sizes().len(), 1);
    desk.close();
    drop((window, desk));

    let mut window = Window::new(Desk::with_store(Store::new(data.path())));
    window.rect_of("Image not loaded");
    window.load();
    assert_eq!(window.image_sizes().len(), 1);
}

fn ask_with_body(desk: &Desk, body: &str) {
    ask_question(
        desk,
        serde_json::json!({ "question": "Which one?", "header": "Mock", "body": body }),
    );
}

#[test]
fn an_image_is_dropped_with_its_round() {
    let files = Files::new();
    let source = files.write("a.png", &png(60, 40));
    let deletions: [fn(&Desk, &RoundId); 4] = [
        |desk, id| desk.delete(id),
        |desk, _| desk.delete_session("Agent"),
        |desk, _| desk.clear_history(),
        |desk, _| desk.prune(30),
    ];
    for delete in deletions {
        let data = tempfile::tempdir().unwrap();
        store_finished_round(data.path(), "old", 100);
        let stored = data.path().join("rounds/old.json");
        let json = std::fs::read_to_string(&stored).unwrap();
        let mut json: serde_json::Value = serde_json::from_str(&json).unwrap();
        json["questions"][0]["body"] = format!("![Mock](<{source}>)").into();
        std::fs::write(&stored, json.to_string()).unwrap();
        let desk = Desk::with_store(Store::new(data.path()));
        let id = desk.history()[0].id.clone();
        desk.select(&id);
        let mut window = Window::new(desk.clone());
        window.load();
        assert_eq!(window.textures().len(), 1);

        delete(&desk, &id);
        assert!(desk.history().is_empty());
        window.settle();
        assert_eq!(window.textures().len(), 0);
    }
}

#[test]
fn a_new_round_with_a_reused_id_starts_without_images_even_if_no_frame_was_drawn_in_between() {
    let files = Files::new();
    let source = files.write("a.png", &png(60, 40));
    let desk = Desk::default();
    let body = format!("![Mock](<{source}>)");
    ask_with_body(&desk, &body);
    let id = desk.current().unwrap().id;
    let mut window = Window::new(desk.clone());
    window.load();

    desk.delete(&id);
    ask_with_body(&desk, &body);
    assert_eq!(desk.current().unwrap().id, id);
    window.settle();
    window.rect_of(LOAD);
    assert!(window.textures().is_empty());
}

#[test]
fn a_hanging_load_blocks_nothing_and_its_result_is_dropped_with_the_round() {
    let files = Files::new();
    let source = files.write("a.png", &png(60, 40));
    let desk = Desk::default();
    let body = format!("![Mock](<{source}>)");
    ask_with_body(&desk, &body);
    let round = desk.current().unwrap();
    let key = QuestionKey::new(&round, 0);
    let mut window = Window::new(desk.clone());
    let (release, hang) = mpsc::channel::<()>();
    let (finished, wait) = mpsc::channel::<()>();
    window
        .app
        .images
        .load_with(&window.ctx, key, source, move || {
            let _finished = finished;
            let _ = hang.recv();
            decode(&png(60, 40))
        });
    window.settle();
    window.rect_of("Loading image…");
    window.click(LOAD);
    window.rect_of("Loading image…");

    desk.delete(&round.id);
    ask_with_body(&desk, &body);
    window.settle();
    window.rect_of("Image not loaded");
    drop(release);
    assert_eq!(
        wait.recv_timeout(DEADLINE),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
    window.settle();
    window.rect_of("Image not loaded");
    assert!(window.textures().is_empty());
}

#[test]
fn a_tap_on_a_source_that_is_loading_does_nothing() {
    let server = TlsServer::new(Answer::Silence);
    let source = server.url("/a.png");
    let [mut window, _] = question_page_and_history_with_body(&format!("![Mock]({source})"));
    server.trusted_by(&mut window);
    for _ in 0..3 {
        window.click(LOAD);
    }
    let start = Instant::now();
    while server.requests().is_empty() && start.elapsed() < DEADLINE {
        std::thread::sleep(Duration::from_millis(2));
    }
    window.click(LOAD);
    window.rect_of("Loading image…");
    assert_eq!(server.connections(), 1);
}

#[test]
fn a_finished_load_repaints_the_window() {
    let files = Files::new();
    let source = files.write("a.png", &png(60, 40));
    let [mut window, _] = question_page_and_history_with_body(&format!("![Mock](<{source}>)"));
    window.settle();
    while window.ctx.has_requested_repaint() {
        window.frame(vec![], false);
    }
    let round = window.app.desk.current().unwrap();
    let key = QuestionKey::new(&round, 1);
    window
        .app
        .images
        .load_with(&window.ctx, key, source, || Err("No".to_owned()));
    let start = Instant::now();
    while !window.ctx.has_requested_repaint() {
        assert!(start.elapsed() < DEADLINE);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_panic_while_decoding_ends_in_a_failed_card() {
    let files = Files::new();
    let source = files.write("a.png", &png(60, 40));
    let [mut window, _] = question_page_and_history_with_body(&format!("![Mock](<{source}>)"));
    let round = window.app.desk.current().unwrap();
    let key = QuestionKey::new(&round, 0);
    window
        .app
        .images
        .load_with(&window.ctx, key, source.clone(), || panic!("a decoder bug"));
    window.settle();
    window.wait_while_loading();
    let reason = reason_shown(&window, &source);
    assert_eq!(reason, "The image is damaged or of an unsupported kind.");

    window.load();
    assert_eq!(window.image_sizes().len(), 1);
}

#[test]
fn a_file_that_cannot_be_shown_ends_in_a_card_with_the_reason() {
    let files = Files::new();
    std::fs::create_dir(files.path("folder")).unwrap();
    std::fs::File::create(files.path("large.png"))
        .unwrap()
        .set_len(20 * 1024 * 1024 + 1)
        .unwrap();
    files.write("text.png", b"<svg xmlns='http://www.w3.org/2000/svg'/>");
    files.write("empty.png", b"");
    files.write("damaged.png", &png(60, 40)[..60]);
    files.write("huge.png", &png_that_claims_30000_by_30000_pixels());
    for (name, reason) in [
        ("folder", "This is not a file."),
        ("missing.png", "The file does not exist."),
        ("large.png", "It is larger than 20 MB."),
        ("text.png", "This is neither a PNG nor a JPEG image."),
        ("empty.png", "This is neither a PNG nor a JPEG image."),
        (
            "damaged.png",
            "The image is damaged or of an unsupported kind.",
        ),
        ("huge.png", "The image has too many pixels."),
    ] {
        assert_eq!(reason_for(&files.source(name)), reason, "{name}");
    }
}

fn png_that_claims_30000_by_30000_pixels() -> Vec<u8> {
    let mut bytes = png(1, 1);
    let header = [30_000_u32.to_be_bytes(), 30_000_u32.to_be_bytes()].concat();
    bytes[16..24].copy_from_slice(&header);
    let crc = crc32(&bytes[12..29]);
    bytes[29..33].copy_from_slice(&crc.to_be_bytes());
    bytes
}

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg())
        })
    })
}

#[cfg(unix)]
#[test]
fn a_device_and_a_named_pipe_are_not_read() {
    use std::os::unix::ffi::OsStrExt as _;

    let files = Files::new();
    let pipe = files.path("pipe.png");
    let name = std::ffi::CString::new(pipe.as_os_str().as_bytes()).unwrap();
    // SAFETY: `name` is a valid C string for the whole call.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    std::os::unix::fs::symlink("/dev/zero", files.path("link.png")).unwrap();
    for source in [
        "/dev/zero",
        &files.source("pipe.png"),
        &files.source("link.png"),
    ] {
        assert_eq!(reason_for(source), "This is not a file.", "{source}");
    }
    let replaced_after_the_first_check = crate::ui::images::open_regular(&pipe);
    assert_eq!(
        replaced_after_the_first_check.unwrap_err(),
        "This is not a file."
    );

    let target = files.write("target.png", &png(60, 40));
    std::os::unix::fs::symlink(target, files.path("fine.png")).unwrap();
    let source = files.source("fine.png");
    let [mut window, _] = question_page_and_history_with_body(&format!("![Mock](<{source}>)"));
    window.load();
    assert_eq!(window.image_sizes().len(), 1);
}

#[test]
fn reading_stops_at_the_limit_whatever_the_size_was_said_to_be() {
    let read = crate::ui::images::read_limited(std::io::repeat(0));
    assert_eq!(read.unwrap_err(), "It is larger than 20 MB.");
}

#[test]
fn an_https_answer_that_cannot_be_shown_ends_in_a_card_with_the_reason() {
    let long = "a".repeat(1000);
    let long_target = format!("https://example.com/{long}");
    let shown_long = format!(
        "The server sends you on to {}…, which is not followed.",
        &long_target[..MAX_LINK_CHARS_IN_NOTICE]
    );
    for (server, reason) in [
        (TlsServer::new(Answer::Endless), "It is larger than 20 MB."),
        (
            TlsServer::with_response("200 OK\r\nContent-Length: 20971521", b""),
            "It is larger than 20 MB.",
        ),
        (
            TlsServer::with_response("302 Found\r\nLocation: http://127.0.0.1:1/\u{202e}x", b""),
            r"The server sends you on to http://127.0.0.1:1/\u{202e}x, which is not followed.",
        ),
        (
            TlsServer::with_response(&format!("301 Moved\r\nLocation: {long_target}"), b""),
            &shown_long,
        ),
        (
            TlsServer::with_response("404 <b>Not here</b>", &png(60, 40)),
            "The server answered with status 404.",
        ),
        (
            TlsServer::with_response("200 OK", b"<html>"),
            "This is neither a PNG nor a JPEG image.",
        ),
        (
            TlsServer::with_response("200 OK\r\nContent-Length: 9999", &png(60, 40)),
            "The connection to the server broke off.",
        ),
    ] {
        let source = server.url("/a.png");
        let [mut window, _] = question_page_and_history_with_body(&format!("![Mock]({source})"));
        server.trusted_by(&mut window);
        window.load();
        assert_eq!(reason_shown(&window, &source), reason);
        assert_eq!(server.connections(), 1, "{reason}");
    }
}

#[test]
fn a_server_that_does_not_answer_is_given_up_on() {
    let server = TlsServer::new(Answer::Silence);
    let source = server.url("/a.png");
    let [mut window, _] = question_page_and_history_with_body(&format!("![Mock]({source})"));
    assert_eq!(window.app.images.web.timeout, Duration::from_secs(15));
    server.trusted_by(&mut window);
    window.app.images.web.timeout = Duration::from_millis(200);
    window.load();
    assert_eq!(
        reason_shown(&window, &source),
        "The server took too long to send the image."
    );
}

#[test]
fn a_server_with_an_unknown_certificate_gets_no_request() {
    let server = TlsServer::with_response("200 OK", &png(60, 40));
    assert_eq!(
        reason_for(&server.url("/a.png")),
        "There was no secure connection to the server."
    );
    assert!(server.requests().is_empty());
}

#[test]
fn a_large_image_is_scaled_down_and_a_small_one_never_up() {
    let files = Files::new();
    let large = files.write("large.png", &png(2100, 1050));
    let small = files.write("small.png", &png(20, 10));
    for mut window in question_page_and_history_with_body(&format!("![Mock](<{large}>)")) {
        let card = window.rect_of(&large).left();
        window.load();
        assert_eq!(window.textures(), [[2048, 1024]]);
        let size = window.image_sizes()[0];
        assert!(size.x > 400.0 && card + size.x < theme::WINDOW[0], "{size}");
        assert!((size.x / 2.0 - size.y).abs() < 1.0, "{size}");
    }
    for mut window in question_page_and_history_with_body(&format!("Text ![Mock](<{small}>) text"))
    {
        window.load();
        assert_eq!(window.image_sizes(), [egui::vec2(20.0, 10.0)]);
    }
}

#[test]
fn a_loaded_image_fits_wherever_an_image_can_stand() {
    let files = Files::new();
    let source = files.write("a.png", &png(900, 90));
    let image = format!("![Mock](<{source}>)");
    for (place, body) in [
        ("paragraph", format!("Compare this {image} with that.")),
        ("list item", format!("1. First\n   - Compare this {image}")),
        ("quote", format!("> Compare this {image}")),
        ("table header", format!("| A | {image} |\n|-|-|\n| x | y |")),
        ("link", format!("[{image}](https://example.com)")),
        ("link text", format!("[See {image}](https://example.com)")),
    ] {
        for mut window in question_page_and_history_with_body(&body) {
            let card = window.rect_of(&source);
            window.load();
            assert_eq!(window.opened, [], "{place}");
            let images = window.image_sizes();
            assert_eq!(images.len(), 1, "{place}");
            assert!(images[0].x >= 280.0, "{place}: {images:?}");
            assert!(
                card.left() + images[0].x < theme::WINDOW[0],
                "{place}: {images:?}"
            );
            assert!((images[0].x / 10.0 - images[0].y).abs() < 1.0, "{place}");
        }
    }
}

#[test]
fn a_loaded_image_fits_its_table_cell() {
    let files = Files::new();
    let source = files.write("a.png", &png(1000, 500));
    let body = format!("| Header | B |\n|-|-|\n| x | ![Mock](<{source}>) |\n| Below | y |");
    for mut window in question_page_and_history_with_body(&body) {
        let card = window.rect_of(LOAD);
        assert!(card.bottom() <= window.rect_of("Below").top());
        window.load();
        assert_eq!(window.image_sizes(), [egui::vec2(280.0, 140.0)]);
        let top = window.rect_of("Header").bottom();
        let bottom = window.rect_of("Below").top();
        let (_, rect) = window
            .pictures
            .iter()
            .find(|(_, rect)| rect.width() == 280.0)
            .unwrap();
        assert!(top <= rect.top() && rect.bottom() <= bottom, "{rect:?}");
        window.settle();
        assert_eq!(window.rect_of("Below").top(), bottom);
    }
}

#[test]
fn hovering_over_a_loaded_image_shows_alt_text_and_source() {
    let files = Files::new();
    let source = files.write("a.png", &png(200, 100));
    for mut window in
        question_page_and_history_with_body(&format!("![Login, *variant B*](<{source}>)"))
    {
        window.load();
        assert!(!window.shows(&source));
        let (_, rect) = window
            .pictures
            .iter()
            .find(|(_, rect)| rect.width() == 200.0)
            .unwrap();
        window.hover(rect.center());
        window.rect_of("Login, variant B");
        window.rect_of(&source);
    }
}

#[test]
fn a_file_name_with_a_lookalike_character_loads_and_is_shown_escaped() {
    let files = Files::new();
    for (name, shown) in [
        ("U\u{308}bersicht.png", r"U\u{308}bersicht.png"),
        (
            "Screenshot 2026-12-27 at 9.41.00\u{202f}AM.png",
            r"Screenshot 2026-12-27 at 9.41.00\u{202f}AM.png",
        ),
    ] {
        let source = files.write(name, &png(60, 40));
        for mut window in question_page_and_history_with_body(&format!("![](<{source}>)")) {
            window.rect_of(&source.replace(name, shown));
            window.load();
            assert_eq!(window.image_sizes().len(), 1);
        }
    }
}

#[test]
fn every_character_in_a_source_can_be_seen() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    ctx.run_ui(Default::default(), |_| {})
        .textures_delta
        .clear();
    let glyphs_drawn = |chars: &[char]| {
        let text = chars.iter().flat_map(|c| ['a', *c]).collect();
        let font = FontId::monospace(theme::TEXT_MONO);
        let galley = ctx.fonts_mut(|f| f.layout_no_wrap(text, font, Color32::WHITE));
        let vertices: usize = galley
            .rows
            .iter()
            .map(|row| row.visuals.mesh.vertices.len())
            .sum();
        vertices / 4
    };
    let shown_as_they_are: Vec<_> = ('\u{80}'..=char::MAX)
        .filter(|c| unambiguous_source(c.encode_utf8(&mut [0; 4])) == c.to_string())
        .collect();
    assert!(shown_as_they_are.len() > 100_000);
    let unseen: Vec<_> = shown_as_they_are
        .chunks(256)
        .filter(|chars| glyphs_drawn(chars) < 2 * chars.len())
        .flatten()
        .filter(|c| glyphs_drawn(&[**c]) < 2)
        .map(|c| c.escape_unicode().to_string())
        .collect();
    assert!(unseen.is_empty(), "{unseen:?}");
}

#[test]
fn a_source_that_the_desk_does_not_load_has_no_button() {
    for source in [
        "docs/a.png",
        "./a.png",
        "~/a.png",
        "http://example.com/a.png",
        "ftp://example.com/a.png",
        "data:image/png;base64,iVBORw0KGgo=",
        "bytes://a.png",
        "https://me@example.com/a.png",
        "https://me:secret@example.com/a.png",
        r"\\\\host\share\a.png",
        "//host/share/a.png",
        "file://host/share/a.png",
        r"\\\\?\C:\a.png",
        r"\\\\.\PhysicalDrive0",
        "/tmp/&#x202E;gnp.a",
    ] {
        for window in question_page_and_history_with_body(&format!("![Mock](<{source}>)")) {
            window.rect_of("Image not loaded");
            assert!(!window.shows(LOAD), "{source}");
        }
    }
}
