//! How a text from an Agent is shown in the window and in the Markdown export. What is stored
//! and returned stays as it was sent, because the question text keys the Answers.

/// For a text of one line: line breaks and tabs become spaces, so that it cannot push other
/// parts away or imitate a line of the desk.
pub fn one_line(text: &str) -> String {
    shown(&text.replace("\r\n", "\n"), |_| ' ')
}

pub fn multi_line(text: &str) -> String {
    shown(text, |line_break_or_tab| line_break_or_tab)
}

fn shown(text: &str, show_line_break_or_tab: fn(char) -> char) -> String {
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        if is_line_break_or_tab(c) {
            shown.push(show_line_break_or_tab(c));
        } else if c.is_control() || is_direction_control(c) {
            shown.extend(c.escape_unicode());
        } else {
            shown.push(c);
        }
    }
    shown
}

pub fn without_invisible(text: &str) -> String {
    text.chars().filter(|&c| !is_invisible(c)).collect()
}

fn is_line_break_or_tab(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

fn is_direction_control(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Control characters, line and paragraph separators, and Unicode's `Default_Ignorable_Code_Point`
/// and invisible format characters, which include the direction controls.
pub fn is_invisible(c: char) -> bool {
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
