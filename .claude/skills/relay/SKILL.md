---
name: relay
description: "Orchestrate a Relay: work through a queue of GitHub issues, one fresh cloud session (leg) and one PR per issue, starting the next leg only after the previous PR is merged. Use when the user invokes Relay, or to continue or change a running Relay. A session started as a leg uses relay-runner instead."
---

# Relay

You are the **Orchestrator** of a Relay. The Relay has a **queue** of GitHub issues. Each issue is one **leg**: a fresh Claude Code cloud session that fixes that issue, opens its PR and looks after it until the merge. One leg runs at a time, and **the merge is the baton**: the next leg starts from a default branch that contains all earlier ones.

You keep the queue, dispatch legs and verify merges. Reading code, implementing and reviewing belong to the legs; that keeps your context small enough for a long queue. Merging and approving belong to the user.

GitHub is the record: the issue holds the goal, the PR the result, the merge the progress. Read the state there instead of trusting your memory or a leg's report.

The `mcp__claude-code-remote__*` tools below may be deferred; load them with ToolSearch. Without `create_session` a Relay can't run: say so and stop.

## 1. Agree on the queue

1. Take the issues the user named, in their order. If they named none, propose the open `ready-for-agent` issues in a sensible order.
2. Check every issue: open, labelled `ready-for-agent`, no open PR for it already, every `Blocked by:` issue closed or earlier in the queue, and no condition in its body that rules it out now, such as a `Due:` date or a check that needs the user's own machine.
3. Show the queue, and what you left out and why. If the user named exactly these issues and all of them passed, their request is the approval. Otherwise ask with `AskUserQuestion` before the first dispatch.

If a scheduled task runs the cloud agent loop (`docs/agents/cloud-loop.md`) on this repository, ask the user to pause it first: it could pick an issue from the queue.

The user can change the queue at any time. State the new queue when they do.

## 2. Dispatch a leg

1. Read the issue again, repeat the checks from step 1, and confirm that no earlier leg's PR is still open.
2. Call `get_session` without `session_id`. You need your own session ID and the repository URL. If `lineage` shows this session at its depth limit, it can't create legs: tell the user to start the Relay from a new session.
3. Call `create_session` once:

   | Argument | Value |
   |---|---|
   | `title` | `Relay #<n>: <issue title>` |
   | `source_url` | the repository URL |
   | `outcome_branch` | `claude/issue-<n>-<short-slug>` |
   | `tags` | `["relay"]` |
   | `prompt` | the template below |

   Leave out `source_revision`, so that the leg starts from the current default branch, and `environment_id`, `model` and `permission_mode`, which it inherits. Set `model` or `effort` only to what the user asked for.

   ```text
   You are a leg of a Relay the user started. Call the Skill tool with "relay-runner" and follow it.
   Issue: #<n>
   Branch: claude/issue-<n>-<short-slug>
   Orchestrator session: <your session ID>
   Notes from earlier legs: <facts from their reports that matter for this issue, or "none">
   ```

   Notes are facts, such as a moved module or a decision the user made. How to solve the issue is up to the leg.
4. If the call fails without a clear refusal, such as a timeout, look for the title with `list_sessions` and `children: true` before you retry, so that no leg runs twice. If it is refused, tell the user and stop.
5. Schedule a check-in with `send_later` in 6 hours, in case the leg's report gets lost.
6. Tell the user which leg started, with its session ID, and what is left in the queue. End your turn.

## 3. Wait for the merge

The leg is subscribed to its PR, and only one session can be. So the leg reports to you with `send_message`, and you leave the subscription to it. A report is a hint; look at the PR yourself with `gh api repos/{owner}/{repo}/pulls/{number}` before you act on it.

| State | Action |
|---|---|
| PR open | Tell the user it waits for their review, if they don't know yet. End your turn. |
| PR merged | Cancel the check-in with `delete_trigger`. Confirm that the issue is closed. Dispatch the next leg. |
| PR closed without a merge | Pause the queue and ask the user how to go on. |
| Leg needs help | Pass the question on to the user, with the leg's session ID so they can answer there. |
| Leg failed, or no PR at the check-in | Look at it with `get_session`. Tell the user what you found, and ask before you replace the leg. |

When a check-in fires and the leg is still going, schedule the next one.

## 4. Finish

When the queue is empty, or the user ends the Relay, cancel any open check-in. List each issue with its PR and result, the issues that are left, and the problems the legs noticed but did not fix. Ending the Relay leaves a running leg alone unless the user says otherwise.

If this session is lost, a new Orchestrator rebuilds the position from GitHub: closed issues are done, and an open PR from a `claude/issue-<n>-…` branch is the current leg.
