//! The filter over Question Rounds: case-insensitive substring terms that must all match
//! within one round.

use std::ops::Range;

/// The lowercase, whitespace-separated terms of a filter query.
pub fn terms(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

/// Whether every term occurs in at least one of `texts`.
pub fn matches<'a>(texts: impl Iterator<Item = &'a str> + Clone, terms: &[String]) -> bool {
    terms.iter().all(|term| occurs(texts.clone(), term))
}

/// Whether at least one term occurs in at least one of `texts`.
pub fn has_hit<'a>(texts: impl Iterator<Item = &'a str> + Clone, terms: &[String]) -> bool {
    terms.iter().any(|term| occurs(texts.clone(), term))
}

fn occurs<'a>(mut texts: impl Iterator<Item = &'a str>, term: &str) -> bool {
    texts.any(|text| text.to_lowercase().contains(term))
}

/// A regular expression that finds any of `terms` literally, the longest one first.
pub fn pattern(terms: &[String]) -> String {
    let mut terms: Vec<_> = terms.iter().collect();
    terms.sort_by_key(|t| std::cmp::Reverse(t.len()));
    let patterns: Vec<_> = terms.into_iter().map(|t| term_pattern(t)).collect();
    patterns.join("|")
}

/// `İ` is the only character whose lowercase is several characters (`i` and a combining dot), which
/// a case-insensitive regular expression doesn't know.
fn term_pattern(term: &str) -> String {
    let pattern = fancy_regex::escape(term).replace("i\u{307}", "(?:i\u{307}|İ)");
    match pattern.strip_suffix('i') {
        Some(start) => format!("{start}[iİ]"),
        None => pattern,
    }
}

/// Byte ranges of `text` where any of `terms` occurs, sorted and merged.
pub fn highlights(text: &str, terms: &[String]) -> Vec<Range<usize>> {
    // Lowercasing can change byte lengths, so map each lowercase byte to its source char.
    let mut origin: Vec<Range<usize>> = Vec::with_capacity(text.len());
    for (start, c) in text.char_indices() {
        let lower_len = c.to_lowercase().map(char::len_utf8).sum();
        origin.extend(std::iter::repeat_n(start..start + c.len_utf8(), lower_len));
    }
    // Search the whole-string lowercase, as `terms` and `matches` do. Its context rules
    // (e.g. a final sigma) pick other chars of the same length than lowercasing char by
    // char, so `origin` maps it as well; should that ever not hold, nothing is highlighted.
    let lower = text.to_lowercase();
    if lower.len() != origin.len() {
        return Vec::new();
    }
    let mut ranges: Vec<Range<usize>> = terms
        .iter()
        .filter(|t| !t.is_empty())
        .flat_map(|term| {
            lower
                .match_indices(term.as_str())
                .map(|(at, m)| origin[at].start..origin[at + m.len() - 1].end)
                .collect::<Vec<_>>()
        })
        .collect();
    ranges.sort_by_key(|r| r.start);
    let mut merged: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}
