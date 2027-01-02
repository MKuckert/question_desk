# Question Desk

A desktop app that replaces Claude Code's built-in `AskUserQuestion` with a large, focused window. Agents call `ask_user_question` over MCP with the same fields they already know, without the limits: any number of Questions, any number of Options (or none), a Markdown `body` and a Recommendation per Question. You answer one Question at a time, review, and Submit; the Agent gets the familiar `Your questions have been answered: "Q"="A". …` result.

You start the app yourself, outside any sandbox. It hosts a Streamable HTTP MCP server on `127.0.0.1` (by default), so sandboxed Agents only need localhost network access. Several Agents can wait at the same time; the sidebar lets you answer their rounds in any order.

Terms used here are defined in [GLOSSARY.md](GLOSSARY.md); design decisions are in [docs/adr/](docs/adr/).

![The Question Desk showing a round with Option cards, a Recommended badge and a preview panel, while rounds from four projects wait in the sidebar](docs/screenshot.png)

## Why it's nice

The built-in `AskUserQuestion` is a cramped terminal widget: four Questions, four Options, no room to explain a trade-off. The Question Desk gives the conversation the space it deserves:

- **Room to think.** Every Question can carry a Markdown `body` with context, tables and code, Options can show a `preview`, and the Agent's Recommendation is badged but never pre-selected, so you still decide.
- **Keyboard first.** `1`–`9` picks, `Enter` accepts the Recommendation, `⌘↩` moves on. A ten-Question grilling round takes a minute, not ten.
- **Many Agents, one desk.** Rounds from different Agents and projects line up in the sidebar; answer them in any order while the Agents wait.
- **Nothing gets lost.** Heartbeats keep long calls alive, and if a call drops anyway, the Ticket lets the Agent pick up your answers later.
- **Drop-in.** Same fields Agents already know, same result format they already parse. Disable the built-in tool and your Agents switch over without a prompt change.
- **Small and local.** One native Rust binary (egui, color emoji included), an MCP server on localhost, protected by an access token from the first start, and no web page can reach the port.

## Install

With Homebrew (macOS on Apple silicon or Intel, Linux x86_64):

```sh
brew trust --formula mkuckert/tap/question-desk
brew install mkuckert/tap/question-desk
```

Or download an archive for macOS, Linux (x86_64) or Windows (x86_64) from the [releases page](https://github.com/MKuckert/question_desk/releases). For releases after v0.5.0, the [GitHub CLI](https://cli.github.com/) can check that a downloaded file comes from a GitHub Actions workflow of this repository:

```sh
gh attestation verify <file> --repo MKuckert/question_desk
```

Or build it from source with `cargo install --path .`.

## Run

```sh
question-desk            # or, from a checkout: cargo run --release
```

The window shows the MCP URL while no questions are open (default `http://127.0.0.1:7457/mcp`), and a **Copy token** button for the access token your Agents need. The app needs a GPU, so start it from a normal terminal, not from inside the nono sandbox.

## Configure

Open **Settings** with the gear in the top bar (or `⌘,` / `Ctrl+,`) to set the host, port and access token. Saving restarts the MCP server right away; Agents already waiting for answers stay connected, new calls need the new URL and token.

The settings live in `config.toml`:

- macOS and Linux: `~/.config/question-desk/config.toml` (`$XDG_CONFIG_HOME/question-desk/` if set)
- Windows: `%APPDATA%\question-desk\config\config.toml`

```toml
host = "127.0.0.1"                      # default; other addresses expose the port to your network
port = 7457
bearer_token = "a-long-random-string"   # clients must send it; without this line, none is needed
```

If there is no `config.toml` when Question Desk starts, it creates one with a random `bearer_token`. To get the token, use **Copy token** in the window while no questions are open or **Copy** in Settings, or read it in `config.toml`. If the file cannot be written, the token changes with every start.

To turn the token off, clear the field in Settings, or delete the `bearer_token` line but keep the file: without the file, the next start creates a new token. An existing `config.toml` without `bearer_token` stays as it is.

With `bearer_token` set, requests without `Authorization: Bearer <token>` get `401`. Requests carrying an `Origin` header always get `403`, so web pages cannot reach the port. If you listen on anything other than localhost, keep the token on.

**Updating from v0.5.0 or earlier:** these versions did not create a token. If you never saved the settings, there is no `config.toml` yet, so the first start after the update creates one with a token, and Agents that do not send it get `401`. Copy the token and add the header as shown in [Connect Claude Code](#connect-claude-code). If you have a `config.toml` without `bearer_token`, nothing changes and the server stays open to every local process until you set a token in Settings.

### Stored rounds and History

Every question round, open or finished, is stored as one JSON file in `<data_dir>/rounds/` (owner-only permissions). Open rounds, your draft answers and results no Agent has picked up yet survive a quit or crash. Finished rounds form the **History** below the open rounds (`⌘Y` / `Ctrl+Y`): read-only, filterable (`⌘F` / `Ctrl+F`), exportable as Markdown or JSON, and deletable from the context menu of a round.

```toml
persistence = true          # default; false keeps rounds in memory only
retention_days = 90         # default; finished rounds are deleted this long after finishing, 0 = forever
data_dir = "~/rounds"       # default: ~/.local/share/question-desk ($XDG_DATA_HOME), Windows: the app data dir
```

`persistence` and `data_dir` take effect when Question Desk starts; after changing them, restart it (open rounds survive the restart when stored). `retention_days` applies at once: pruning runs at startup, every hour, and when you save Settings, re-reading `config.toml` first. Changing `data_dir` starts with the rounds stored in the new folder; the old one is left as it is. Only one Question Desk uses a `data_dir` at a time: a second one keeps its rounds in memory only and tells you so.

### Logging

Question Desk logs to the terminal you start it from (stderr). The environment variable `RUST_LOG` sets what is logged and replaces the default, `info,rmcp=warn`. For debug output without whole rounds in it, use:

```sh
RUST_LOG=debug,rmcp=warn,webbrowser=info question-desk
```

- `rmcp=warn` matters most: with `RUST_LOG=trace`, and up to v0.6.0 also with `RUST_LOG=debug`, the MCP library `rmcp` logs whole requests and results, so the log contains Tickets, Questions, Answers and Notes.
- `webbrowser=info` leaves out the links you open from a Question.

Read any log before you share it: parts of a Question or an Answer can still be in it.

## Connect Claude Code

1. Copy the access token (**Copy token** in the window while no questions are open) and add the server with it (here for your user):

   ```sh
   claude mcp add --transport http --scope user question-desk http://127.0.0.1:7457/mcp \
     --header "Authorization: Bearer a-long-random-string"
   ```

   Or, to share the server with a project, in its `.mcp.json`. The token stays out of the file: it comes from the environment variable `QUESTION_DESK_TOKEN`, which you set yourself:

   ```json
   {
     "mcpServers": {
       "question-desk": {
         "type": "http",
         "url": "http://127.0.0.1:7457/mcp",
         "headers": { "Authorization": "Bearer ${QUESTION_DESK_TOKEN}" }
       }
     }
   }
   ```

2. Disable the built-in tool. Otherwise Claude Code keeps using `AskUserQuestion`. In `~/.claude/settings.json` or `.claude/settings.json`:

   ```json
   { "permissions": { "deny": ["AskUserQuestion"] } }
   ```

   `claude --disallowedTools AskUserQuestion` works too.

3. Timeouts. The server sends a progress notification (Heartbeat) every 15 s while you answer, which keeps the call alive. The relevant Claude Code environment variables:

   | Variable | Default | Effect |
   |---|---|---|
   | `MCP_TOOL_TIMEOUT` | ~28 h | Hard limit for one tool call. |
   | `CLAUDE_CODE_MCP_TOOL_IDLE_TIMEOUT` | 5 min (HTTP) | Aborts a call without activity; the Heartbeat counts as activity. |
   | `CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS` | 2 min | Moves a long call to a background task; the answer still arrives. |

   The defaults work. If a call is dropped anyway (Esc, client timeout, a new session), your answers are not lost: the round stays in the window, and the Agent picks them up with `wait_for_answers(ticket)` or by repeating the same call.

### From inside the nono sandbox

Run only the Agent in the sandbox. Its profile needs network access to `127.0.0.1:7457`; the Question Desk runs outside. If `.mcp.json` reads the token from `QUESTION_DESK_TOKEN`, the profile must also let that variable through (`environment.allow_vars`).

### Grilling skill

[`.claude/skills/grill-with-desk`](.claude/skills/grill-with-desk/SKILL.md) is a variant of Matt Pocock's [`grilling`](https://github.com/mattpocock/skills) skill that asks each round of the interview as one Question Round in the desk: every open decision becomes a Question with its trade-offs in the `body` and a Recommendation, and your Notes feed into the next round. It is active in this repo; copy the folder to `~/.claude/skills/` to use it everywhere. Invoke it with `/grill-with-desk`, or ask Claude to grill you with the Question Desk.

## The tools

**`ask_user_question`** takes the AskUserQuestion fields plus a few more:

| Field | Required | Meaning |
|---|---|---|
| `ticket` | yes | Agent-chosen id, `[A-Za-z0-9._-]`, not a Windows device name (`con`, `nul.x`, `com1`, …), ideally a readable name and 8 random characters from `a-z 0-9` that the Agent picks itself, e.g. `db-choice-7f3k9q2m`. Reuse it to pick up the answers after a dropped call. |
| `questions[]` | yes | `question` (unique), `header`, optional `body` (Markdown), `options[]` (`label`, unique in its Question, `description`, optional `preview`), `multiSelect`, optional `recommended`. Texts that differ only in invisible characters, or look the same in the window, are not unique. |
| `title` | no | What the round is about. |
| `source` | no | Project or working directory, to tell Agents apart. |

It blocks until you Submit or Cancel. The text result uses one line for short Answers and Markdown sections once an Answer or Note is long or multi-line. `structuredContent` has `status` (`answered` / `cancelled`), `ticket`, `answers`, `annotations` (your Notes) and `unanswered`.

**`wait_for_answers(ticket)`** blocks up to ~50 s and returns the result, or `status: pending` with the round's `title` and question texts.

A repeated `ask_user_question` with the same Ticket and the same Questions reattaches to the round. With different Questions it is an error until the round is Delivered, i.e. its result was sent to an Agent; after that, it opens a new round. Asking for a Delivered result again needs your confirmation in the window.

## Answering

- Options are cards: click or press `1`–`9`. Single-select behaves like radio buttons, `multiSelect` like checkboxes.
- The Recommended Option is badged, never pre-selected. A Recommendation that matches no Option is shown above the Options.
- The Note field is always there. Without a selected Option, the Note is your Answer.
- `Tab` focuses the Note and `Esc` leaves it. `Enter` outside the Note, with nothing selected or noted yet, accepts the Recommendation and moves on. `⌘↩` / `Ctrl+Enter` goes to the next Question (Submit on the Review Page), `⌘⇧↩` goes back, and `Esc` outside the Note cancels the round after confirmation.
- An image in a `body` shows as a card with its source. **Load image** loads that one PNG or JPEG, from an absolute path or `file://` URL on this computer or an `https://` URL; the desk opens no file and no connection for it before you click, and asks again after a restart.
- Control characters and direction embeddings, overrides and isolates in an Agent's texts show as `\u{…}`, and a line break in a title, label or other text of one line as a space, here and in the Markdown export. A `body` and a `preview` show as sent, and the Agent gets its texts back unchanged. The Note field shows its text as it will be sent, also an accepted Recommendation.
- The step bar and the Review Page jump to any Question. Submitting with Unanswered Questions asks first.
- `⌘+` / `⌘-` zoom; zoom and window size are remembered.
- Emoji: Edit → Emoji & Symbols or `Ctrl+⌘+Space` on macOS.

## Try it with the demo client

With the Question Desk running, copy its access token and:

```sh
export QUESTION_DESK_TOKEN=a-long-random-string
cargo run --bin demo-client                 # menu of sample rounds
cargo run --bin demo-client -- all          # every round at once, from different sources
cargo run --bin demo-client -- grilling emoji
cargo run --bin demo-client -- --pickup grilling-4t8w1zc6   # poll wait_for_answers
```

Instead of setting `QUESTION_DESK_TOKEN`, you can pass `--token`; if you turned the token off, leave both out. Pass `--url` for another port. The client prints each result exactly as the Agent receives it.

## Develop

```sh
cargo test     # headless desk over real MCP/HTTP, plus format snapshots
cargo clippy --all-targets
```

## Licenses

The Question Desk is MIT-licensed (`LICENSE`). It bundles third-party assets under their own licenses:

- [Noto Sans](https://notofonts.github.io/) — SIL Open Font License 1.1 (`assets/fonts/OFL-NotoSans.txt`).
- [OpenBridge](https://www.openbridge.no/) icons — Apache License 2.0, from openbridge-webcomponents commit `e77c5c0` (`assets/icons/LICENSE-openbridge-APACHE.txt`; provenance in `assets/icons/README.md`).
- [Material Symbols](https://fonts.google.com/icons) `chat` and `auto_awesome` — Apache License 2.0 (`assets/icons/LICENSE-material-symbols.txt`).

The agent skills in `.claude/` are not part of the app. Most come from other projects under the MIT License; `.claude/LICENSES.md` lists their sources and copyright holders.
