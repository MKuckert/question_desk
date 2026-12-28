//! Images in a `body`, loaded only when the user asks for one (ADR 0009).

use std::{
    collections::HashMap,
    fs::File,
    io::{self, Cursor, Read},
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    sync::{
        Mutex, PoisonError,
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, SystemTime},
};

use eframe::egui::{
    self, ColorImage, PointerButton, TextureHandle, TextureOptions, load::SizedTexture,
};
use image::{ImageError, ImageFormat, ImageReader, Limits};
use reqwest::header;
use url::Url;

use super::{
    escaped_and_shortened, image_card::ImageState, image_source::ImageSource,
    visible_source::unambiguous_source,
};
use crate::{desk::RoundView, store::RoundId};

pub const TEXTURE_NAME: &str = "body-image";
const MAX_BYTES: u64 = 20 * 1024 * 1024;
const MAX_TEXTURE_SIDE: u32 = 2048;
const MAX_DECODED_SIDE: u32 = 32 * 1024;
const MAX_DECODED_BYTES: u64 = 160 * 1024 * 1024;

const SECONDS_UNTIL_NOTHING_MOVES: f64 = 0.5;

const TOO_LARGE: &str = "It is larger than 20 MB.";
const NO_FILE: &str = "This is not a file.";
const NO_CONNECTION: &str = "There was no secure connection to the server.";
const NOT_DECODED: &str = "The image is damaged or of an unsupported kind.";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QuestionKey {
    pub round: RoundId,
    pub round_opened_at: SystemTime,
    question: usize,
}

impl QuestionKey {
    pub fn new(round: &RoundView, question: usize) -> Self {
        Self {
            round: round.id.clone(),
            round_opened_at: round.opened_at,
            question,
        }
    }
}

enum State {
    Loading(Receiver<Result<ColorImage, String>>),
    Failed(String),
    Loaded(TextureHandle),
}

#[derive(Default)]
pub struct Images {
    questions: HashMap<QuestionKey, HashMap<String, State>>,
    ignore_taps_until: f64,
    pub web: Web,
}

impl Images {
    pub fn retain(&mut self, exists: impl Fn(&QuestionKey) -> bool) {
        self.questions.retain(|key, _| exists(key));
    }

    pub fn states(
        &mut self,
        ctx: &egui::Context,
        key: &QuestionKey,
    ) -> HashMap<String, ImageState> {
        let Some(states) = self.questions.get_mut(key) else {
            return HashMap::new();
        };
        let mut changed = false;
        let states = states
            .iter_mut()
            .map(|(source, state)| {
                changed |= state.finish_if_loaded(ctx);
                (source.clone(), state.shown())
            })
            .collect();
        if changed {
            self.ignore_taps_for_a_moment(ctx);
        }
        states
    }

    pub fn load_unless_tapped_too_soon(
        &mut self,
        ctx: &egui::Context,
        key: QuestionKey,
        source: String,
    ) {
        let too_soon = ctx.input(|i| {
            i.time < self.ignore_taps_until
                || i.pointer.button_double_clicked(PointerButton::Primary)
                || i.pointer.button_triple_clicked(PointerButton::Primary)
        });
        if !too_soon {
            self.ignore_taps_for_a_moment(ctx);
            self.load(ctx, key, source);
        }
    }

    pub fn ignore_taps_for_a_moment(&mut self, ctx: &egui::Context) {
        self.ignore_taps_until = ctx.input(|i| i.time) + SECONDS_UNTIL_NOTHING_MOVES;
    }

    fn load(&mut self, ctx: &egui::Context, key: QuestionKey, source: String) {
        let Some(parsed) = ImageSource::parse(&source) else {
            return;
        };
        let web = self.web.clone();
        self.load_with(ctx, key, source, move || {
            decode(&match parsed {
                ImageSource::File(path) => read_file(&path)?,
                ImageSource::Web(url) => web.get(url)?,
            })
        });
    }

    /// Runs `load` on a thread of its own: it can hang, on a dead network mount for example, and
    /// a tokio runtime waits for such a task when the app quits.
    pub fn load_with(
        &mut self,
        ctx: &egui::Context,
        key: QuestionKey,
        source: String,
        load: impl FnOnce() -> Result<ColorImage, String> + Send + 'static,
    ) {
        let states = self.questions.entry(key).or_default();
        if let Some(State::Loading(_) | State::Loaded(_)) = states.get(&source) {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        states.insert(source, State::Loading(receiver));
        let ctx = ctx.clone();
        let started = thread::Builder::new()
            .name("load-image".to_owned())
            .spawn(move || {
                let loaded = catch_unwind(AssertUnwindSafe(load))
                    .unwrap_or_else(|_| Err(NOT_DECODED.to_owned()));
                let _ = sender.send(loaded);
                ctx.request_repaint();
            });
        if let Err(e) = started {
            log::error!("cannot start a thread to load an image: {e}");
        }
    }
}

impl State {
    fn finish_if_loaded(&mut self, ctx: &egui::Context) -> bool {
        let Self::Loading(receiver) = self else {
            return false;
        };
        *self = match receiver.try_recv() {
            Ok(Ok(image)) => {
                Self::Loaded(ctx.load_texture(TEXTURE_NAME, image, TextureOptions::LINEAR))
            }
            Ok(Err(reason)) => Self::Failed(reason),
            Err(TryRecvError::Disconnected) => {
                Self::Failed("The image could not be loaded.".to_owned())
            }
            Err(TryRecvError::Empty) => return false,
        };
        true
    }

    fn shown(&self) -> ImageState {
        match self {
            Self::Loading(_) => ImageState::Loading,
            Self::Failed(reason) => ImageState::Failed {
                escaped_reason: reason.clone(),
            },
            Self::Loaded(texture) => ImageState::Loaded(SizedTexture::from_handle(texture)),
        }
    }
}

fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    // Opening some devices already has an effect.
    if !std::fs::metadata(path).map_err(not_read)?.is_file() {
        return Err(NO_FILE.to_owned());
    }
    read_limited(open_regular(path)?)
}

/// Checks the opened file, since the path can lead to another one by then.
pub fn open_regular(path: &Path) -> Result<File, String> {
    let mut options = File::options();
    options.read(true);
    // Opening a named pipe would otherwise wait for a writer.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, libc::O_NONBLOCK);
    let file = options.open(path).map_err(not_read)?;
    if !file.metadata().map_err(not_read)?.is_file() {
        return Err(NO_FILE.to_owned());
    }
    Ok(file)
}

pub fn read_limited(reader: impl Read) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(not_read)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(TOO_LARGE.to_owned());
    }
    Ok(bytes)
}

fn not_read(e: io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => "The file does not exist.".to_owned(),
        io::ErrorKind::PermissionDenied => "Question Desk may not read the file.".to_owned(),
        _ => format!("The file cannot be read: {e}"),
    }
}

pub fn decode(bytes: &[u8]) -> Result<ColorImage, String> {
    static ONE_DECODER_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_DECODER_AT_A_TIME
        .lock()
        .unwrap_or_else(PoisonError::into_inner);

    let format = match image::guess_format(bytes) {
        Ok(format @ (ImageFormat::Png | ImageFormat::Jpeg)) => format,
        _ => return Err("This is neither a PNG nor a JPEG image.".to_owned()),
    };
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DECODED_SIDE);
    limits.max_image_height = Some(MAX_DECODED_SIDE);
    limits.max_alloc = Some(MAX_DECODED_BYTES);
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits);
    let mut image = reader.decode().map_err(|e| match e {
        ImageError::Limits(_) => "The image has too many pixels.".to_owned(),
        _ => NOT_DECODED.to_owned(),
    })?;
    if image.width().max(image.height()) > MAX_TEXTURE_SIDE {
        image = image.thumbnail(MAX_TEXTURE_SIDE, MAX_TEXTURE_SIDE);
    }
    let size = [image.width() as usize, image.height() as usize];
    let pixels = image.into_rgba8();
    Ok(ColorImage::from_rgba_unmultiplied(size, &pixels))
}

#[derive(Clone)]
pub struct Web {
    pub timeout: Duration,
    #[cfg(test)]
    pub only_trusted: Option<reqwest::Certificate>,
}

impl Default for Web {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(15),
            #[cfg(test)]
            only_trusted: None,
        }
    }
}

impl Web {
    fn get(&self, url: Url) -> Result<Vec<u8>, String> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| NO_CONNECTION.to_owned())?;
        let loaded = runtime.block_on(self.request(url));
        // Dropping it would wait for a name lookup that hangs.
        runtime.shutdown_background();
        loaded
    }

    async fn request(&self, url: Url) -> Result<Vec<u8>, String> {
        let client = self.client().map_err(not_loaded)?;
        let mut response = client.get(url).send().await.map_err(not_loaded)?;
        let status = response.status();
        if let Some(target) = response.headers().get(header::LOCATION)
            && status.is_redirection()
        {
            let target = String::from_utf8_lossy(target.as_bytes());
            let target = escaped_and_shortened(&target, unambiguous_source);
            return Err(format!(
                "The server sends you on to {target}, which is not followed."
            ));
        }
        if !status.is_success() {
            let status = status.as_u16();
            return Err(format!("The server answered with status {status}."));
        }
        if response.content_length().is_some_and(|n| n > MAX_BYTES) {
            return Err(TOO_LARGE.to_owned());
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(not_loaded)? {
            if (bytes.len() + chunk.len()) as u64 > MAX_BYTES {
                return Err(TOO_LARGE.to_owned());
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    }

    /// Uses the proxy from the environment (`HTTPS_PROXY`).
    fn client(&self) -> reqwest::Result<reqwest::Client> {
        let builder = reqwest::Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .referer(false)
            // Some servers refuse requests without one.
            .user_agent("question-desk")
            .timeout(self.timeout);
        #[cfg(test)]
        let builder = match &self.only_trusted {
            Some(certificate) => builder.tls_certs_only([certificate.clone()]),
            None => builder,
        }
        .no_proxy();
        builder.build()
    }
}

fn not_loaded(e: reqwest::Error) -> String {
    if e.is_timeout() {
        "The server took too long to send the image."
    } else if e.is_connect() || e.is_builder() {
        NO_CONNECTION
    } else {
        "The connection to the server broke off."
    }
    .to_owned()
}
