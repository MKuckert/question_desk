# 01 — Swap in OpenBridge's ai-message and ai-star icons

Status: ready-for-agent
Due: 2027-03-01 (not before; until then these icons are AGPL-3.0-only)

## What

Replace the two Material Symbols stand-ins with the OpenBridge originals:

- `LOGO`: `assets/icons/chat.svg` → OpenBridge `ai-message`
- `SPARKLES` (Recommended): `assets/icons/auto_awesome.svg` → OpenBridge `ai-star`

Both were first published in openbridge-webcomponents on 2026-09-02, so they become Apache-2.0
on 2027-03-01 (180 days, see `assets/icons/LICENSE-openbridge.txt`).

## How

- Take them from a commit on `develop` that is at least 180 days old on the day of the swap, and
  that contains `packages/openbridge-webcomponents/src/icons/icon-ai-message.ts` and
  `icon-ai-star.ts`. Ideally the same commit for both, and bump the other 15 icons to it too.
- Extract the `<svg>` from the `.ts`, drop `style="fill: var(...)"`, set `fill="#FFFFFF"`.
- Point `src/ui/icons.rs` at them, delete `chat.svg` and `auto_awesome.svg`, and drop
  `LICENSE-material-symbols.txt` if nothing else uses it.
- Update the commit SHA in `assets/icons/README.md` and the README's Licenses section.

## Done when

- Both icons render in the top bar and next to Recommended, in light and dark.
- `assets/icons/README.md` and `README.md` name the commit used, and that commit is ≥ 180 days old.
