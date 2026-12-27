# Licenses of the agent skills

Most skills in `skills/` and the agent in `agents/` come from other projects, copied by way of [MKuckert/shizo](https://github.com/MKuckert/shizo). All of them are MIT-licensed. Skills not listed here are part of the Question Desk and under its `LICENSE`.

| Skill or agent | Source | Copyright |
|---|---|---|
| `code-review`, `codebase-design`, `diagnosing-bugs`, `domain-modeling`, `handoff`, `improve-codebase-architecture`, `pr`, `prototype`, `research`, `retro`, `tdd`, `wayfinder`, `writing-for-agents` | [mattpocock/skills](https://github.com/mattpocock/skills/tree/9169c92c5e536f285f006f878095963b4afc675e) at `9169c92`, unchanged | Matt Pocock |
| `implement`, `implement-spec` | the same commit; changed to review with `more-code-review` | Matt Pocock |
| `grill-with-desk` | a variant of `grilling` from [mattpocock/skills](https://github.com/mattpocock/skills) | Matt Pocock, Martin Kuckert |
| `pr` (menu of visuals) | [`show-me`](https://github.com/humanlayer/skills/blob/main/plugins/show-me/skills/show-me/SKILL.md) from humanlayer/skills; see `skills/pr/CREDITS.md` | HumanLayer |
| `ponytail` | [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail/blob/b6c04480c03e8db2f035751d7c46289779ec3362/skills/ponytail/SKILL.md), closest to `b6c0448`; changed to drop the intensity levels | DietrichGebert |
| `no-comments`, `agents/comment-sicko.md` | adapted from [open-pstack](https://github.com/ericlitman/open-pstack); see `skills/no-comments/CREDITS.md` | Lauren Tan |
| `more-code-review` | adapted from [MKuckert/skills](https://github.com/MKuckert/skills/tree/7782f555301b8e22b2514235880923a128b0e902/.agents/skills/more-code-review); see `skills/more-code-review/CREDITS.md` | Martin Kuckert; same text as the repo's `LICENSE` |
| `relay` | [jmfederico/pi-web](https://github.com/jmfederico/pi-web/tree/9f0f266b525af23e7c07eb6f085654fce7d39e85/skills/relay) at `9f0f266`, unchanged | Federico Jaramillo Martinez |
| `relay-runner` | [the same commit](https://github.com/jmfederico/pi-web/tree/9f0f266b525af23e7c07eb6f085654fce7d39e85/skills/relay-runner); changed to run legs as Claude Code cloud sessions instead of Pi sessions | Federico Jaramillo Martinez |

## MIT License

```text
MIT License

Copyright (c) 2026 Matt Pocock
Copyright (c) 2026 HumanLayer
Copyright (c) 2026 DietrichGebert
Copyright (c) 2026 Lauren Tan
Copyright (c) 2026 Federico Jaramillo Martinez

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
