---
name: relay-runner
description: "Prepare and run Relay legs as Claude Code cloud sessions: keep the goal, baton, and log on the relay branch, then hand off to one fresh session or stop visibly. Use with relay for /relay, or a handoff naming relay-runner. Supplies continuity and a bounded fresh-context final review without prescribing the development route."
---

# Relay runner

This skill binds the `relay` method to Claude Code cloud sessions and a small file packet; call the Skill tool with `relay` first if it is not loaded. It supplies continuity and one completion gate: a fresh-context final review. The development route remains adaptive. Each agent discovers applicable project instructions and skills through the repository and harness; do not copy them into the packet or preselect them for future legs.

Every leg runs in its own container with a fresh clone. The **relay branch on GitHub** is the only thing legs share: whatever is not pushed there is lost to the successor.

## Packet

Use `.relay/<name>/` on the relay branch, committed separately from the delivery changes. The repository is public, so keep secrets and private data out of the packet. Start with three files:

- **`charter.md` — goal.** The agreed outcome and recognizable finish line, relay-specific scope boundaries and clarifications, and any explicit human requirements. Reference an existing specification or issue when useful. Do not add project rules, implementation plans, or generic quality or delivery procedures; include such details only when the human explicitly asks.
- **`status.md` — baton.** State (`Active`, `Complete`, or `Needs help`), last completed leg and next leg number, relay branch, starting commit and pull request, current progress, remaining gaps to the goal, relevant checks, current review state, targeted pointers, and blockers. Include only what is useful now. Avoid suggesting the next slice; record remaining gaps and concrete dependencies instead.
- **`log.md` — history.** Append a short entry per leg: what changed or was learned, important decisions and why, artifact or commit references, checks and actual results, and the next leg or stop. Record human approval and scope changes here too.

Charter = agreement; status = position; decisions = durable reasoning; log = history. Status, decisions, and the log cannot silently change the agreement. The packet is not a second home for project policy or this skill's instructions.

Add **`decisions.md` only when useful**: a compact, living record of consequential decisions and their reasons, including rejected approaches or review concerns worth remembering. Keep current conclusions there and record revisions in the log. Link it from status rather than duplicating the reasoning in the baton. Human changes to the goal or scope still belong in the charter.

## Preparation and dispatch

1. Agree on the goal and boundaries with the human, then show them the full charter, the relay branch, and the fact that each leg is a new cloud session on their account.
2. Ask for an explicit **Approve and dispatch** with `AskUserQuestion`. Drafting is allowed before approval; creating a session is not. If the approved goal, scope, or branch changes materially, obtain fresh approval.
3. Use this session's own development branch as the relay branch unless the human chooses another. It must not be the default branch. Ask about a material ambiguity rather than guessing, and leave unrelated existing work untouched.
4. Write the packet with the approval recorded, status `Active`, and leg 1 next. The first runner chooses its own slice; preparation need not prescribe one.
5. Dispatch leg 1 as described in [Hand off](#hand-off).

## Run a leg

1. Confirm the checkout is the relay branch at its pushed tip, containing the baton commit named in the handoff prompt. Read the charter and status, then inspect relevant project guidance and work. Consult only the history or supporting material needed to understand the current state. Repair small record gaps with targeted inspection; ask for help if the goal or ownership is unclear, including when status names a different next leg than yours.
2. Compare reality with the finish line and completion requirements, including the final review below. If all are satisfied, record completion and stop. Otherwise choose one useful, context-sized slice that closes a remaining gap. Briefly state in the session which slice you chose and how it advances the goal.
3. Do the work and the checks appropriate to it under project conventions. Record failed, skipped, or incomplete checks honestly.
4. Commit and push the leg's changes to the relay branch, including unfinished work the successor needs. The relay has one pull request: reuse the open one, or create a draft if there is none. Finish any subagents and background tasks before handing off.
5. Refresh the compact status and append the log entry. Record progress against the goal, important evidence and decisions, remaining gaps, and any limitations the successor needs to know. Then complete, ask for help, or hand off once.

Other reviews, delivery steps, and gates apply only when the human or project requires them. Keep this skill's review procedure here, not copied into the packet.

## Final review

When a leg finishes substantive work and believes implementation is done, record that final review is pending and hand off to a fresh leg. A fresh runner finding implementation complete with review pending performs the review instead of passing it on again. Leave substantive corrections to another leg so the review stays independent.

Review the whole relay result, not just the last slice, against the charter and applicable project guidance. Approve when no concrete, evidence-backed in-scope blocker remains. Optional improvements, speculative concerns, and unrelated pre-existing shortcomings do not block completion. Record consequential finding dispositions in `decisions.md` when useful.

Allow **at most three review attempts total**: the initial review and up to two post-correction reviews, not three mandatory passes. Keep the attempt count, latest result, and reviewed commit in status; put evidence and findings in the log or link to decisions. Subsequent attempts happen only after concrete corrections and focus on those corrections and changed evidence, carrying supported prior decisions forward rather than restarting an expanding audit.

If the third attempt still has blockers, or a required further review would exceed the budget, mark `Needs help`, record what remains, and stop without dispatching another review or correction leg. A valid approval satisfies the gate; a new context or packet-only update does not reopen it. Material changes to the reviewed result require re-review within the same budget.

## Stop

**Complete:** when no required work remains and final review has passed for the current result, mark `Complete` and push the final packet. Then delete `.relay/<name>/` in a separate commit and push, so the packet stays in the branch history but does not reach the default branch. Report the result and evidence, linking the pull request and the last commit that holds the packet. Keep watching the pull request. Do not spawn a successor to search for extra work.

**Needs help:** when a decision, permission, environment problem, or lack of progress prevents responsible continuation, mark `Needs help`, record the concrete blocker, attempts and evidence, and the smallest question or action needed from the human, and push. Then surface it in the user-facing response; use `AskUserQuestion` when an answer is needed. Once the human resolves it, record the answer, set `Active`, and continue the leg. Do not hand a human-dependent blocker to another context hoping it will disappear.

## Hand off

Before continuing, check that concrete required work remains, including any pending final review; leave slice selection to the successor.

1. Call `mcp__claude-code-remote__get_session` without `session_id`. Its `lineage` reports this session's depth in the chain of sessions creating sessions, and the limit. At the limit, stop with `Needs help` and give the human the prompt below to start the next leg themselves in a new session on the relay branch.
2. Finish all packet writes, commit, and push. The saved `status.md` is the actual baton; do not put missing continuity into the prompt. Verify that the working tree is clean and that `git ls-remote origin refs/heads/<relay branch>` equals `git rev-parse HEAD`: that is the baton commit.
3. If this session is subscribed to the pull request, call `mcp__claude-code-remote__unsubscribe_pr_activity`. Only one session receives its events, and that is now the successor.
4. Call `mcp__claude-code-remote__create_session` once (load it with ToolSearch if it is deferred):

   | Argument | Value |
   |---|---|
   | `title` | `Relay <name>: leg <n>` |
   | `source_url` | the repository URL from `get_session` |
   | `source_revision` | the relay branch |
   | `outcome_branch` | the same relay branch |
   | `tags` | `["relay"]` |
   | `prompt` | the template below, with only the placeholders filled in |

   Omit `environment_id`, `model` and `permission_mode` to inherit them. `effort` is not inherited; set it only when the human asked for a level.

```text
You are leg <n> of the Relay "<name>", approved by the user.
Call the Skill tool with "relay", then with "relay-runner", and run this leg.
Packet: .relay/<name>/ on branch <relay branch>. Baton commit: <full sha>.
Work on and push to <relay branch>, which all legs share. If a pull request is open for it, subscribe to it instead of creating another.
```

Creating the session is the final operational action. After it returns, give only a brief handoff summary with the new session's ID: no further tool use, packet writes, work, or supervision. If a later event reports that the successor failed, tell the human; do not replace or steer it.

If the call fails without a clear refusal, such as a timeout, check `mcp__claude-code-remote__list_sessions` with `children: true` for the title before retrying, so that a leg never runs twice. If dispatch is refused or the tool is unavailable, mark `Needs help`, push, and report the failure with the filled-in prompt rather than claiming the next leg started.
