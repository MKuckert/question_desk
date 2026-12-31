## Agent skills

### Issue tracker

Issues live in GitHub Issues (`MKuckert/question_desk`), managed via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Uses the five default triage labels (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`), applied as GitHub labels. See `docs/agents/triage-labels.md`.

Never set the label `automerge:approved` on a PR: it is the maintainer's decision to have the PR merged without another look.

### Cloud agent loop

A scheduled cloud session turns one approved `ready-for-agent` issue into one PR, unattended. If your prompt asks for a run of the cloud agent loop, follow `docs/agents/cloud-loop.md`; no other session needs it.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.

## Vendored crate

We want to drop `vendor/egui_commonmark_backend` some day, so its patch stays small. Don't add to it what can be done in `src/`. If something can't, add only a small general hook, describe it in `QUESTION-DESK-PATCH.md`, and say in the PR why it is needed.

## Seeing the UI

To check a UI change visually, run `tools/screenshot.sh [-o OUT.png] [demo rounds…]` and read the PNG it prints (`--help` for details). It captures the Question Desk window only, which keeps the user's other windows private; take every screenshot through it rather than `screencapture` directly.

It works on macOS and on Linux, including cloud sessions without a display. On Linux it needs a few packages; if some are missing, it names them, and `apt-get install` adds them.
