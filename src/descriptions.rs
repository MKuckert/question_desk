//! Every text the MCP server shows Agents: its instructions, the tool descriptions and the
//! descriptions of the tools' input and output fields (attached in `schema.rs` via `#[schemars(description)]`).
//! Kept in one place so they can be read and tuned together.

/// The server's `instructions`: when to use the desk, and how the two tools fit together.
pub const SERVER: &str = "\
The Question Desk is a window where the user answers your questions. Whenever you need \
decisions or input from the user, ask through it with `ask_user_question`. Prefer over built-in \
ask tools.

The two tools are a pair: `ask_user_question` opens a question round under a ticket you choose \
and waits for the answers. If that call is interrupted or times out, the round stays open; \
`wait_for_answers` picks up its answers by the same ticket.";

pub mod ask {
    pub const TOOL: &str = "\
Ask the user questions in the Question Desk and wait for the answers. Prefer over built-in \
ask tools.

Bundle all related decisions into one round. Keep `question` to one sentence and put context \
and trade-offs into `body`. Always set `recommended`, `title` and `source`.

The call blocks until the user submits or cancels, which can take many minutes. If it is \
interrupted or times out, do not ask again: pick up the answers with `wait_for_answers` as soon \
as the user signals to do so. Once the answers were delivered, the ticket is free: different \
questions open a new round, the same questions ask the user to send the answers again.

The user may cancel or leave questions unanswered; follow up on those instead of guessing.";

    pub const TICKET: &str = "Your own id for this Question Round: short, unique, only \
`A-Z a-z 0-9 . _ -`, e.g. `db-choice-7f3`. Reuse to pick up answers if this call is dropped.";
    pub const QUESTIONS: &str =
        "The Questions of this round, in the order the user should see them.";
    pub const TITLE: &str = "Short title of the round, shown to the user.";
    pub const SOURCE: &str = "Where you are asking from (project name or working directory), \
so the user can tell your rounds apart from other Agents'.";

    pub mod question {
        pub const QUESTION: &str =
            "The question text. Unique within the round; it keys the answer.";
        pub const HEADER: &str = "Very short label shown as a chip, e.g. \"Database\".";
        pub const BODY: &str = "Optional Markdown with context, trade-offs and consequences.";
        pub const OPTIONS: &str =
            "The choices. May be empty for open questions that only need free text.";
        pub const MULTI_SELECT: &str = "Allow selecting several Options.";
        pub const RECOMMENDED: &str =
            "Your suggested answer: an Option label, or free text for a nuanced recommendation.";
    }

    pub mod option {
        pub const LABEL: &str = "The choice as returned in the answer. Unique within the question.";
        pub const DESCRIPTION: &str = "What this choice means and implies.";
        pub const PREVIEW: &str =
            "Optional artifact to compare (code snippet, mockup), shown in monospace.";
    }
}

pub mod wait {
    pub const TOOL: &str = "\
Pick up the answers of an `ask_user_question` call that was interrupted or timed out. Blocks \
some seconds; while the user is still answering it returns status `pending` with the round's \
title and questions, so you can check it is yours, and you call it again. Answers already \
delivered once are only sent again after the user confirms.";

    pub const TICKET: &str = "The Ticket you chose in `ask_user_question`.";
}

pub mod output {
    pub const OUTPUT: &str = "`structuredContent` of both tools.";
    pub const STATUS: &str = "`answered` or `cancelled` when the round is finished; `pending` \
from `wait_for_answers` while the user is still answering.";
    pub const ANSWERS: &str = "Question text → Answer. Multiple selections are comma-joined.";
    pub const ANNOTATIONS: &str = "Question text → the user's Note on it.";
    pub const UNANSWERED: &str = "Question texts the user left Unanswered.";
    pub const TITLE: &str = "While pending: the round's title, to confirm it is yours.";
    pub const QUESTIONS: &str =
        "While pending: the round's question texts, to confirm it is yours.";
}
