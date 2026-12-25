# 8. OpenBridge look with Noto Sans and a theme switcher

Status: accepted (2026-12-07), recorded afterwards (2026-12-25). Revises the look of ADR 0006; its choice of our own egui theme over a design-system crate stands.

## Context

ADR 0006 adopted the bespoke prototype with an amber accent in dark, a teal accent in light, Inter and Lucide icons. It also rejected a theme switcher. The branch `prototype/openbridge` (#2) then restyled the app after [OpenBridge](https://github.com/Ocean-Industries-Concept-Lab/openbridge-webcomponents) and was merged.

## Decision

- **Palettes.** Dark follows OpenBridge's "dusk" palette, light its "day" palette: neutral greys with a blue accent. We copy the color values into `src/ui/theme.rs`; OpenBridge's web components are not a dependency.
- **Contrast comes before the original color.** OpenBridge's alarm red and warning orange are too light for our labels and text, so ours are darker and keep a contrast of 4.5:1. A test in `theme.rs` checks this.
- **Fonts.** Noto Sans Regular and SemiBold, bundled under the OFL, replace Inter, because OpenBridge is designed with Noto Sans. SemiBold is still a font family of its own, and the system fonts still follow as fallback for color emoji (ADR 0005).
- **Icons.** OpenBridge icons replace Lucide. OpenBridge code is AGPL-3.0-only for its first 180 days and Apache-2.0 after that, so we take icons only from commits at least 180 days old. Two Material Symbols stand in for icons that are still too new (#4). `assets/icons/README.md` names the sources.
- **Theme switcher.** The header has three buttons: Light, Dark and Follow the system, which is the default.

## Considered options

- **The amber and teal look with Inter and Lucide** (ADR 0006): we shipped this first and replaced it with the OpenBridge look.
- **Following the system theme only** (ADR 0006): dropped, so the user can pick a theme for this app alone. A theme editor stays rejected.

## Consequences

- A new OpenBridge version does not reach the app by itself: colors and icons are updated by hand, and icons only once they are old enough.
- Every palette change has to work in both themes and keep the contrast test passing.
