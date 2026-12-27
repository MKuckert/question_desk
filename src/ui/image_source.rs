//! Which image sources from a `body` the user may load (ADR 0009).

#[cfg(test)]
mod tests;

use std::path::PathBuf;

use egui_commonmark_backend::misc::visible_source;
use percent_encoding::percent_decode_str;
use url::Url;

use super::is_web_link;
use crate::schema::is_windows_device_name;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageSource {
    File(PathBuf),
    Web(Url),
}

impl ImageSource {
    pub fn parse(source: &str) -> Option<Self> {
        Self::parse_on(source, cfg!(windows))
    }

    fn parse_on(source: &str, windows: bool) -> Option<Self> {
        if visible_source(source) != source || source.trim() != source {
            return None;
        }
        if let Some(rest) = strip_scheme(source, "https://") {
            return web_url(source, rest).map(Self::Web);
        }
        let path = match strip_scheme(source, "file://") {
            Some(rest) => path_in_file_url(rest, windows)?,
            None => source.to_owned(),
        };
        is_absolute_local_path(&path, windows).then(|| Self::File(path.into()))
    }
}

pub fn is_loadable(source: &str) -> bool {
    ImageSource::parse(source).is_some()
}

fn strip_scheme<'a>(source: &'a str, scheme: &str) -> Option<&'a str> {
    let (start, rest) = source.split_at_checked(scheme.len())?;
    start.eq_ignore_ascii_case(scheme).then_some(rest)
}

/// The URL parser rewrites a host such as `0x7f.1` or one with letters of other alphabets, and
/// takes `\` for `/`.
fn web_url(source: &str, rest: &str) -> Option<Url> {
    if !is_web_link(source) || source.contains('\\') {
        return None;
    }
    let url = Url::parse(source).ok()?;
    let after_host = strip_scheme(rest, url.host_str()?)?;
    let path = after_host.split(['?', '#']).next()?.to_ascii_lowercase();
    let evident = (after_host.is_empty() || after_host.starts_with([':', '/', '?', '#']))
        && !has_dot_segment(&path.replace("%2e", "."), &['/']);
    evident.then_some(url)
}

fn path_in_file_url(rest: &str, windows: bool) -> Option<String> {
    let path = strip_scheme(rest, "localhost").unwrap_or(rest);
    let hides_plain_text = path
        .split('%')
        .skip(1)
        .filter_map(|escape| u8::from_str_radix(escape.get(..2)?, 16).ok())
        .any(|byte| byte.is_ascii_alphanumeric() || b"-._/\\".contains(&byte));
    if !path.starts_with('/') || path.contains(['?', '#']) || hides_plain_text {
        return None;
    }
    let path = percent_decode_str(path).decode_utf8().ok()?;
    let path = if windows { &path[1..] } else { &path };
    (visible_source(path) == path).then(|| path.to_owned())
}

fn is_absolute_local_path(path: &str, windows: bool) -> bool {
    if !windows {
        return path.starts_with('/') && !path.starts_with("//") && !has_dot_segment(path, &['/']);
    }
    let separators = ['/', '\\'];
    let mut chars = path.chars();
    chars
        .next()
        .is_some_and(|drive| drive.is_ascii_alphabetic())
        && chars.next() == Some(':')
        && chars.as_str().starts_with(separators)
        && !chars.as_str().contains([':', '*', '?', '"', '<', '>', '|'])
        && !has_dot_segment(path, &separators)
        && !path.split(separators).any(is_renamed_by_windows)
}

fn has_dot_segment(path: &str, separators: &[char]) -> bool {
    path.split(separators).any(|s| matches!(s, "." | ".."))
}

/// Windows drops dots and spaces at the end of a name, and some names are devices in any folder.
fn is_renamed_by_windows(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let stem = stem.replace('¹', "1").replace('²', "2").replace('³', "3");
    name.ends_with(['.', ' '])
        || is_windows_device_name(&stem)
        || ["CONIN$", "CONOUT$"]
            .iter()
            .any(|device| stem.eq_ignore_ascii_case(device))
}
