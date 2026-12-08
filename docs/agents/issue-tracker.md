# Issue tracker: GitHub Issues

Issues and specs for this repo live as GitHub Issues in `MKuckert/question_desk`. Use the `gh` CLI for all operations (`gh issue create|view|edit|comment|close|list`). The repo is **public**: never put secrets, tokens or private data into issues or comments.

## Conventions

- A **spec** is one issue, labelled `spec`, titled `Spec: <feature>`. Its body holds the full spec text.
- **Implementation issues** are one issue per ticket, never a single combined tickets issue. Link each one to its spec as a GitHub sub-issue (`gh issue edit <child> --add-parent <spec>` or the API below), and start the body with `Spec: #<spec-number>`.
- Order within a feature: sub-issue order on the spec. Title each ticket plainly (no `NN —` prefix); GitHub numbers are the IDs.
- **Triage state** is a label (see `triage-labels.md`). An issue carries exactly one triage label at a time; swap it with `gh issue edit <n> --remove-label <old> --add-label <new>`.
- **Done** = issue closed (`gh issue close <n> --reason completed`, or `Closes #<n>` in the PR). `wontfix` → label `wontfix` and close as `not planned`.
- **Comments and conversation history** go into issue comments (`gh issue comment <n> --body-file -`), not into edits of the body.
- Reference issues in commits, PRs and code comments as `#<n>`.

## When a skill says "publish to the issue tracker"

Create an issue: `gh issue create --title "…" --body-file - --label <triage-label>` (add `--label spec` for a spec). For a ticket belonging to a spec, attach it as a sub-issue afterwards.

## When a skill says "fetch the relevant ticket"

`gh issue view <n> --comments`. The user will normally pass the issue number or URL. For a spec, also list its sub-issues (below).

## Sub-issues

If `gh issue edit --add-parent` is not available in the installed `gh`, use the REST API (it needs the child's numeric `id`, not its number):

```sh
child_id=$(gh api repos/MKuckert/question_desk/issues/<child> --jq .id)
gh api -X POST repos/MKuckert/question_desk/issues/<parent>/sub_issues -F sub_issue_id="$child_id"
gh api repos/MKuckert/question_desk/issues/<parent>/sub_issues --jq '.[] | "#\(.number) \(.state) \(.title)"'
```

## Wayfinding operations

Used by `/wayfinder`. The **map** is a parent issue with one **child** sub-issue per ticket.

- **Map**: an issue labelled `map`, titled `Map: <effort>`; its body holds the Notes / Decisions-so-far / Fog sections.
- **Child ticket**: a sub-issue of the map, with the question in the body. The ticket type is a label `type:research` / `type:prototype` / `type:grilling` / `type:task`.
- **Blocking**: a `Blocked by: #N, #N` line at the top of the body. A ticket is unblocked when every issue it lists is closed.
- **Frontier**: list the map's open sub-issues; take those that are unblocked and not assigned/labelled `claimed`; first in sub-issue order wins.
- **Claim**: add label `claimed` (and assign yourself if useful) before any work.
- **Resolve**: post the answer as a comment starting with `## Answer`, close the issue, then edit the map body to append a context pointer (gist + `#N`) to Decisions-so-far.
