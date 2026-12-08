# Triage Labels

The skills speak in terms of five canonical triage roles. This file maps those roles to the actual GitHub label strings in `MKuckert/question_desk`. Each issue carries exactly one of them.

| Label in mattpocock/skills | Label in our tracker | Meaning                                  |
| -------------------------- | -------------------- | ---------------------------------------- |
| `needs-triage`             | `needs-triage`       | Maintainer needs to evaluate this issue  |
| `needs-info`               | `needs-info`         | Waiting on reporter for more information |
| `ready-for-agent`          | `ready-for-agent`    | Fully specified, ready for an AFK agent  |
| `ready-for-human`          | `ready-for-human`    | Requires human implementation            |
| `wontfix`                  | `wontfix`            | Will not be actioned                     |

When a skill mentions a role (e.g. "apply the AFK-ready triage label"), use the corresponding label string from this table.

Additional labels used by `issue-tracker.md`: `spec`, `map`, `claimed`, `type:research`, `type:prototype`, `type:grilling`, `type:task`. Create a missing label with `gh label create <name>` before using it.

Edit the "Label in our tracker" column to match whatever vocabulary you actually use.
