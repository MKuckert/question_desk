## Agent skills

### Issue tracker

Issues live in GitHub Issues (`MKuckert/question_desk`), managed via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Uses the five default triage labels (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`), applied as GitHub labels. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.

## Seeing the UI

To check a UI change visually, run `tools/screenshot.sh [-o OUT.png] [demo rounds…]` and read the PNG it prints (`--help` for details). It captures the Question Desk window only, which keeps the user's other windows private; take every screenshot through it rather than `screencapture` directly.

It works on macOS and on Linux, including cloud sessions without a display. On Linux it needs `xvfb`, `imagemagick`, `libegl1` and `libxkbcommon-x11-0`; if one is missing, the script names it, and `apt-get install` adds it.
