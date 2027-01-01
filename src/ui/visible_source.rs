use unicode_general_category::{GeneralCategory, get_general_category};

use crate::shown_text::is_invisible;

pub fn visible_source(source: &str) -> String {
    escaped(source, is_invisible)
}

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
        let looks_like_an_escape = source[i..].starts_with("u{");
        if escape || looks_like_an_escape {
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
