//! Text from an Agent, such as a link or an image source, without anything hidden in it.

use unicode_general_category::{GeneralCategory, get_general_category};

/// `source` with every character that cannot be seen, or that changes the order of others,
/// as `\u{…}`.
///
/// Backslashes directly before such an escape, or before a `u{` that `source` itself contains,
/// are doubled, so the two cannot be confused. All other backslashes stay as they are.
pub fn visible_source(source: &str) -> String {
    escaped(source, is_invisible)
}

/// Like [`visible_source`], but also escapes what a font may not draw or what looks like a space,
/// so that two different sources never look the same because of such a character.
pub fn unambiguous_source(source: &str) -> String {
    escaped(source, |c| is_invisible(c) || is_mark_or_blank(c))
}

fn escaped(source: &str, is_escaped: fn(char) -> bool) -> String {
    let mut shown = String::with_capacity(source.len());
    let mut backslashes = 0;
    for (i, c) in source.char_indices() {
        if c == '\\' {
            backslashes += 1;
            shown.push(c);
            continue;
        }
        let escape = is_escaped(c);
        if escape || source[i..].starts_with("u{") {
            shown.extend(std::iter::repeat_n('\\', backslashes));
        }
        backslashes = 0;
        if escape {
            shown.extend(c.escape_unicode());
        } else {
            shown.push(c);
        }
    }
    shown
}

/// Control characters, line and paragraph separators, and Unicode's `Default_Ignorable_Code_Point`
/// and invisible format characters, which include the direction controls.
fn is_invisible(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{ad}'
                | '\u{34f}'
                | '\u{61c}'
                | '\u{115f}'..='\u{1160}'
                | '\u{17b4}'..='\u{17b5}'
                | '\u{180b}'..='\u{180f}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{3164}'
                | '\u{fe00}'..='\u{fe0f}'
                | '\u{feff}'
                | '\u{ffa0}'
                | '\u{fff0}'..='\u{fffb}'
                | '\u{1bca0}'..='\u{1bca3}'
                | '\u{1d173}'..='\u{1d17a}'
                | '\u{e0000}'..='\u{e0fff}'
        )
}

fn is_mark_or_blank(c: char) -> bool {
    let unusual = matches!(
        get_general_category(c),
        GeneralCategory::NonspacingMark
            | GeneralCategory::SpacingMark
            | GeneralCategory::EnclosingMark
            | GeneralCategory::SpaceSeparator
            | GeneralCategory::Format
            | GeneralCategory::PrivateUse
            | GeneralCategory::Unassigned
    );
    let miscategorized = matches!(
        c,
        '\u{2800}' | '\u{ff9e}'..='\u{ff9f}' | '\u{1d159}' | '\u{1f3fb}'..='\u{1f3ff}'
    );
    c != ' ' && (unusual || miscategorized)
}
