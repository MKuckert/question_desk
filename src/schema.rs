//! Tool input and output types, and strict validation of the input.
//!
//! The input is a superset of the built-in AskUserQuestion schema (ADR 0004): same field
//! names, no count limits, plus `body`, `recommended`, `title`, `source` and the required
//! Agent-chosen `ticket` (ADR 0003).

use std::collections::{BTreeMap, HashSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::descriptions::{ask, output, wait};

/// Longest Ticket we accept. Tickets are short ids, not text.
pub const MAX_TICKET_LEN: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AskInput {
    #[schemars(description = ask::TICKET)]
    pub ticket: String,
    #[schemars(description = ask::QUESTIONS)]
    pub questions: Vec<Question>,
    #[serde(default)]
    #[schemars(description = ask::TITLE)]
    pub title: Option<String>,
    #[serde(default)]
    #[schemars(description = ask::SOURCE)]
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Question {
    #[schemars(description = ask::question::QUESTION)]
    pub question: String,
    #[schemars(description = ask::question::HEADER)]
    pub header: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = ask::question::BODY)]
    pub body: Option<String>,
    #[serde(default)]
    #[schemars(description = ask::question::OPTIONS)]
    pub options: Vec<QuestionOption>,
    #[serde(default, rename = "multiSelect")]
    #[schemars(description = ask::question::MULTI_SELECT)]
    pub multi_select: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = ask::question::RECOMMENDED)]
    pub recommended: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuestionOption {
    #[schemars(description = ask::option::LABEL)]
    pub label: String,
    #[schemars(description = ask::option::DESCRIPTION)]
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = ask::option::PREVIEW)]
    pub preview: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaitInput {
    #[schemars(description = wait::TICKET)]
    pub ticket: String,
}

/// Parses tool arguments into `T`, with the JSON path of the offending field in the error.
pub fn parse<T: serde::de::DeserializeOwned>(arguments: serde_json::Value) -> Result<T, String> {
    serde_path_to_error::deserialize(arguments).map_err(|e| {
        let path = e.path().to_string();
        if path == "." {
            format!("invalid arguments: {}", e.inner())
        } else {
            format!("invalid arguments at `{path}`: {}", e.inner())
        }
    })
}

/// Parses and validates `ask_user_question` arguments. A call written exactly like the
/// built-in AskUserQuestion lacks `ticket`; the error says how to add one.
pub fn parse_ask(arguments: serde_json::Value) -> Result<AskInput, String> {
    if arguments.get("ticket").is_none() {
        return Err(MISSING_TICKET.into());
    }
    let input: AskInput = parse(arguments)?;
    input.validate()?;
    Ok(input)
}

const MISSING_TICKET: &str = "`ticket` is required: choose a short unique id for this round, \
     e.g. `db-choice-7f3`, and reuse it to pick up the answers if the call is dropped";

impl AskInput {
    /// Checks everything serde cannot; the message tells the Agent what to fix.
    pub fn validate(&self) -> Result<(), String> {
        validate_ticket(&self.ticket)?;
        validate_questions(&self.questions)
    }
}

/// Checks a round's Questions: at least one, with unique non-empty texts and unique
/// non-empty Option labels. Stored rounds must pass this too: the desk relies on it.
pub fn validate_questions(questions: &[Question]) -> Result<(), String> {
    if questions.is_empty() {
        return Err("`questions` must contain at least one question".into());
    }
    let mut texts = HashSet::new();
    for (i, q) in questions.iter().enumerate() {
        let at = format!("questions[{i}]");
        if q.question.trim().is_empty() {
            return Err(format!("`{at}.question` must not be empty"));
        }
        if !texts.insert(q.question.as_str()) {
            return Err(format!(
                "`{at}.question` duplicates an earlier question ({:?}); question texts must be unique within a round because they key the answers",
                q.question
            ));
        }
        if q.multi_select && q.options.is_empty() {
            return Err(format!(
                "`{at}.multiSelect` is true but the question has no options; add options or drop `multiSelect`"
            ));
        }
        if q.recommended
            .as_deref()
            .is_some_and(|r| r.trim().is_empty())
        {
            return Err(format!(
                "`{at}.recommended` must not be empty; omit it instead"
            ));
        }
        let mut labels = HashSet::new();
        for (j, o) in q.options.iter().enumerate() {
            if o.label.trim().is_empty() {
                return Err(format!("`{at}.options[{j}].label` must not be empty"));
            }
            if !labels.insert(o.label.as_str()) {
                return Err(format!(
                    "`{at}.options[{j}].label` duplicates an earlier option ({:?}); option labels must be unique within a question",
                    o.label
                ));
            }
        }
    }
    Ok(())
}

pub fn validate_ticket(ticket: &str) -> Result<(), String> {
    if ticket.is_empty() {
        return Err(MISSING_TICKET.into());
    }
    if ticket.len() > MAX_TICKET_LEN {
        return Err(format!(
            "`ticket` must be at most {MAX_TICKET_LEN} characters"
        ));
    }
    if let Some(c) = ticket
        .chars()
        .find(|c| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')))
    {
        return Err(format!(
            "`ticket` contains {c:?}; only A-Z, a-z, 0-9, `.`, `_` and `-` are allowed"
        ));
    }
    if is_windows_device_name(ticket) {
        return Err(format!(
            "`ticket` {ticket:?} is a reserved device name on Windows; choose another id, e.g. with a random suffix"
        ));
    }
    Ok(())
}

/// Whether Windows reserves `ticket` as a device name (`CON`, `NUL`, `COM1`, …), any
/// case and with any extension: it cannot be a file name there, and the Ticket names
/// the round's file.
fn is_windows_device_name(ticket: &str) -> bool {
    let stem = ticket
        .split('.')
        .next()
        .unwrap_or(ticket)
        .to_ascii_uppercase();
    match stem.as_bytes() {
        [a, b, c] => matches!(&[*a, *b, *c], b"CON" | b"PRN" | b"AUX" | b"NUL"),
        [a, b, c, digit] => matches!(&[*a, *b, *c], b"COM" | b"LPT") && digit.is_ascii_digit(),
        _ => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Answered,
    Cancelled,
    Pending,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(description = output::OUTPUT)]
pub struct Output {
    #[schemars(description = output::STATUS)]
    pub status: Status,
    pub ticket: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[schemars(description = output::ANSWERS)]
    pub answers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[schemars(description = output::ANNOTATIONS)]
    pub annotations: BTreeMap<String, Annotation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(description = output::UNANSWERED)]
    pub unanswered: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = output::TITLE)]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(description = output::QUESTIONS)]
    pub questions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Annotation {
    pub notes: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_device_names_are_reserved_in_any_case_and_with_any_extension() {
        for ticket in [
            "CON",
            "con",
            "Aux.backup",
            "nul.x.y",
            "COM1",
            "lpt9",
            "COM0.log",
        ] {
            assert!(is_windows_device_name(ticket), "{ticket}");
            assert!(validate_ticket(ticket).is_err(), "{ticket}");
        }
        for ticket in [
            "db-1", "con-1", "CONX", "COM", "COM10", "LPTx", ".con", "x.con",
        ] {
            assert!(!is_windows_device_name(ticket), "{ticket}");
            assert!(validate_ticket(ticket).is_ok(), "{ticket}");
        }
    }
}
