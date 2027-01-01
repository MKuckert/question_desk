# 4. Input schema is a superset of AskUserQuestion; output follows its format

Status: accepted (2026-11-12), revised (2026-12-31): length limits for texts, revised (2027-01-01): special characters

## Context

Agents already know the built-in AskUserQuestion tool (1–4 questions, 2–4 options, `header`, `multiSelect`, option `label`/`description`/`preview`; answers keyed by question text). Its limits are too tight for grilling. Its result text is not officially documented; the observed shape is `Your questions have been answered: "Q"="A". You can now continue with these answers in mind.`

## Decision

Keep every AskUserQuestion field name and meaning, lift the count limits (any number of Questions, 0..n Options), and add optional `body` (Markdown), `recommended` (per Question), and `title` / `source` (per call). One added field is required: the Agent-chosen `ticket` (per call; see ADR 0003, revised after spike 2). Validate strictly; invalid input is rejected as a tool error with a precise, correctable message (duplicate question texts or labels, empty question list, `multiSelect` without Options, …).

The texts of a new round have length limits, counted in Unicode code points:

| Text | Limit |
|---|---|
| `title`, `source`, `header`, Option `label` | 200 |
| `question`, Option `description`, `recommended` | 10,000 |
| `body`, Option `preview` | 20,000 |
| all of these in one round together | 100,000 |

A `body` is laid out as a whole, and the History shows all Questions of a round at once, so very long texts freeze the window and use up memory, again at every start because the round is stored. The limit for the round exists because a limit per text is not enough for the History. The tool descriptions don't mention the limits, so that Agents don't cut their content short to stay below them. A call above a limit is rejected with an error that names it; the client's name and title are shortened to 200 characters instead, because the Agent can't change them. Rounds that are already stored are not checked, so that they still load. Every `ask_user_question` call is checked, a repeated one included: the result of a stored round above a limit is picked up with `wait_for_answers`.

There is still no limit on the number of Questions or Options: a long grilling is a legitimate use, and the limit for the round bounds them indirectly. The number of open rounds has none either: flooding the sidebar needs the access token, and the user notices it right away.

Texts are stored and returned exactly as sent, because the question text keys the answers, but the window and the Markdown export show control characters and direction embeddings, overrides and isolates as `\u{…}`, and line breaks and tabs in texts of one line as a space. `body` and `preview` are shown as sent. Other invisible characters are, too: emoji and some scripts need them. So that the user can tell the choices apart, question texts or labels that differ only in invisible characters, or are shown alike, are rejected as duplicates. As with the length limits, this applies to every `ask_user_question` call and not to rounds that are already stored.

Output: `structuredContent` with `answers` and `annotations` (notes) keyed by question text like the original, plus `status` (`answered` | `cancelled`) and `ticket`. The text content uses the original one-line shape for short answers and switches to a per-question Markdown block format when an answer is multi-line or long. Markdown is generated with a library (`pulldown-cmark-to-cmark`), never by string concatenation.

## Consequences

- Agents that know AskUserQuestion use the tool correctly without extra instruction.
- Question text must be unique within a Question Round.
- A call written exactly like AskUserQuestion fails validation until the Agent adds a `ticket`; the error message says so.
- The text format is ours to define; snapshot tests pin it.
