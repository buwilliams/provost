# What should the owner have to maintain?

**Design review of the [browser study at b23e6ce](https://github.com/buwilliams/provost/blob/b23e6ce/docs/hud/preview.html)** · Proposed changes only

Start with **Find a friend** in the [audited walkthrough](https://github.com/buwilliams/provost/blob/b23e6ce/docs/hud/preview.html). Screen 49 shows the Feature, 130 shows its specification, and 183 offers a second place to change the name, status and scope. Meanwhile, the question the owner came to answer is whether a reader can share a book in under a minute.

I would make **49 the place to understand and redirect that Feature**. Show the specification there, alongside the latest Feature check. Link to the missed Outcome, the Tasks and the shared Run. The owner can change the specification in Markdown, give direction to the already focused Agent, or use a specific control such as Rename. Docs opens the same specification. If there is no document, show the existing words and offer to start one.

## What the audit found

- **The most important correction is on screen 21.** The owner can overwrite “Latest evidence” while editing the goal. In this example, typing 48 seconds over 75 seconds could make the work look successful. Keep observations read-only. Let the owner dispute the check, attach independent evidence or request another trial. If the target changes, retain the old result with the previous target and show whether a newer check exists.
- **The same maintenance flow repeats 30 times.** Four Outcomes, two Releases, twelve Features and twelve Tasks each have an edit screen and a review screen. Four Manage lists duplicate the existing collections. These 64 entries come from a small number of repeated design choices. Removing those routes still leaves real work to do on their parent screens.
- **A Markdown file covers only part of the record.** A Feature can have a short description, an optional specification, an Outcome and a Release. The prototype's Scope selector only offers Outcomes. The Task selector only offers one Feature. Preserve both Feature relationships and all the Features a Task serves. Agents handle routine assignment. Keep manual corrections available where permitted.
- **Several reviews ask the owner to confirm an ordinary edit twice.** For example, screen 131 edits the lookup specification and 132 repeats it. Put the diff, revision and Save on the editor. Give consequential actions like changing a spending limit, replacing work or revoking access a review that explains the effect.
- **Execution still needs a trail.** Keep Runs accessible from current activity, related records, metric inputs and More. Try removing the primary Runs tab. Keep Deploy visible for the first test so that the effect of changing Runs can be measured separately.

The four jobs below come from the [owner and agent responsibilities](../../jobs.md#1-the-owners-jobs). Each entry gets one primary job and one proposed treatment. **Keep** preserves a destination, **Fold** puts its content or action on another screen, and **Replace** changes what the interaction asks the owner to do. A folded section can keep its own address. The count includes repeated records, confirmation steps and empty states. It does not measure user effort.

## Screen inventory

| Treatment | Entries | Example |
|---|---:|---|
| Keep | 117 | A shared Run report |
| Fold | 67 | The log becomes a section of that Run |
| Replace | 74 | A generic Feature editor becomes specification editing and specific actions |

Use the numbers in the original review strip. The [revised study](README.md) has its own numbering. Ranges include both ends. Grouped records share the same controls and recommendation.

| Screens | View | Job | Treatment | Destination or change |
|---|---|---|---|---|
| 1–3 | Products, Lantern, Quill | Understand | Keep | Keep the portfolio and both populated and empty Product states. |
| 4–5 | First Outcome | Intent | Fold | Start from Quill’s empty state. Enter a goal and how to check it. |
| 6–8 | Welcome and agent setup | Authority | Fold | One setup screen with agent, model, payment and when work may start. |
| 9 | Empty portfolio | Understand | Fold | Use the Products empty state with New and Bring actions. |
| 10–13 | Create or bring in a Product | Intent | Keep | Preserve both paths. Review the source, scope and whether paid work may start. |
| 14–15 | Study and interpretation | Understand | Keep | Show progress followed by the proposed contract and its sources. |
| 16–18 | Accept or correct the plan | Intent | Fold | Confirm or correct specific parts on the interpretation screen. Preserve the original request. |
| 19, 32, 35 | Outcomes, Releases, Features | Understand | Keep | Each collection is also where the owner can initiate work. |
| 20, 23, 26, 29 | Outcomes | Understand | Keep | Put intent, the latest applicable acceptance check and its individual Features together. |
| 21–22, 24–25, 27–28, 30–31 | Outcome edits and reviews | Intent | Replace | Revise the goal or its document. Remove the editable observation. |
| 33–34 | Delivered and open Releases | Understand | Keep | Show the plan and dates. Keep closed figures fixed and link to the common budget controls. |
| 36 | All Tasks | Investigate | Fold | Offer a cross-Feature Task filter from Features. |
| 37, 39, 41, 43, 45, 47, 49, 51, 53, 55, 57, 59 | Features | Understand | Keep | Bring specification, checks and links to related work together on each Feature. |
| 38, 40, 42, 44, 46, 48, 50, 52, 54, 56, 58, 60 | Tasks | Investigate | Keep | Preserve direct links to work, all associated Features and the relevant Runs. |
| 61 | Run history | Investigate | Keep | Move the entry to More. Link directly from activity and records. |
| 62, 66, 70 | Shared Run reports | Investigate | Keep | Explain work once and link each Feature’s individual result. |
| 63–65, 67–69, 71–73 | Packages, commands and logs | Investigate | Fold | Keep addressable sections of the Run. Preserve technical output and its source. |
| 74–75, 78 | Stop, restart, end session | Authority | Keep | Review exactly which Run or session changes and what continues. |
| 76–77 | Session list and terminal | Investigate | Keep | Preserve installation-wide discovery and direct return to the session. |
| 79 | Measures index | Understand | Fold | Let each visible reading open its breakdown directly. |
| 80–82 | Velocity, Pace, Estimate | Investigate | Keep | Explain inputs, uncertainty and standards. Link to contributing work. |
| 83–84 | Needs you and question | Authority | Keep | Prioritize blocked work. Give the recommendation, alternatives and consequence of waiting. |
| 85–86 | Two answer confirmations | Authority | Fold | Show the selected answer and its consequences on the question before submission. |
| 87 | Prior answers | Investigate | Fold | Link decision history from Needs you and the affected record. |
| 88–89 | Unknown rate and interruption | Authority | Keep | Show what is held, saved and required to resume. |
| 90–92 | Changes, management changes and check | Understand | Keep | Keep product behavior distinct from changes to the plan. Preserve links to evidence. |
| 93–94 | Seen and vetted | Authority | Fold | Keep two distinct actions beside the change. Neither changes the check result. |
| 95 | Progress report | Understand | Keep | Preserve a standalone report for funders with sources. |
| 96 | Plain report | Understand | Fold | Copy or preview the same figures on Report. |
| 97, 101 | Deploy and production | Understand | Keep | Show the build actually served, blockers and release requirements. |
| 98–99 | Deployment and main checks | Investigate | Fold | Expand evidence at the relevant deployment stage. |
| 100 | Put on DEV | Authority | Keep | Review line, build, replacement and cost before acting. |
| 102–103 | Compare and inspect variation | Investigate | Keep | Carry the selected Product, Outcome or Feature through comparison and return. |
| 104–105 | New variation | Intent | Fold | Start the alternative where the owner sees the problem. Show inherited scope. |
| 106–108, 110 | Try, choose, set aside, restore | Authority | Keep | Explain the affected line, work and charges before each change. |
| 109 | Past variations | Investigate | Fold | Filter the comparison by active and past work. |
| 111 | Docs | Investigate | Keep | Index the same documents reached from the contract. |
| 112, 115, 118, 121 | Vision, spec, study, way of working | Understand | Keep | Preserve document reading, provenance and revision history. |
| 124, 127, 130 | Sharing brief, Release plan, lookup spec | Understand | Fold | Open the relevant record at its specification, preserving direct document links. |
| 113–114, 116–117, 119–120, 122–123, 125–126, 128–129, 131–134 | Edit, review and add documents | Intent | Fold | One Markdown editing mode with diff, save, cancel and stale revision handling. |
| 135–138 | External evidence | Intent | Fold | Attach original evidence in context. Keep its source, destination and a searchable record in History. |
| 139–141 | History, commit and record | Investigate | Keep | Preserve the path from a summary to the actual change and sync state. |
| 142–143 | Remote | Authority | Keep | Show where the record will be sent and who controls it. |
| 144–145 | Conflict and reconciliation | Authority | Replace | Show both versions and the loss each choice entails. The proposed automatic merge is unsupported. |
| 146 | Delete Product | Authority | Keep | Preview exact scope, dependencies and what survives. |
| 147 | More | Investigate | Keep | Provide access to infrequent tools and all Runs without duplicating the contract. |
| 148 | Configure | Authority | Keep | Reserve for settings and links to their single editors. |
| 149–152 | Budgets, dates, agent and payment | Authority | Keep | Show current and proposed settings, when they apply and active sessions affected. |
| 153 | What stands | Understand | Keep | Show instructions with original words and scope. |
| 154–157 | Edit or add rules | Intent | Replace | Send a scoped instruction or correction to the Agent. Preserve the superseded instruction. |
| 158, 161, 168, 195 | Manage collections | Investigate | Fold | Use the existing collections and context actions. Keep cross-record discovery. |
| 159–160, 162–163, 169–170 | Add Outcome, Release, Feature | Intent | Replace | Start from the parent. Offer plain language, Markdown or direct creation with appropriate relationships. |
| 164–167 | Edit Releases | Authority | Replace | Put plan edits on the Release and dates and caps in the shared budget editor. |
| 171–194 | Edit Features | Intent | Replace | Offer direct specification editing and named actions for rename, reassignment and resuming parked work. |
| 196–197 | Add Task | Intent | Replace | Let agents decompose by default. Keep direct creation under a Feature with multiple associations. |
| 198–221 | Edit Tasks | Intent | Replace | Keep correction, rename and eligible reassignment. Show execution state from work records. |
| 222–223, 226–228 | Cost, last bill, spend, budgets, limits | Understand | Keep | Distinguish recorded bills, estimates and unknown amounts. Preserve access to real costs on subscription. |
| 224–225 | Give a figure | Authority | Fold | Enter an actual bill alongside the last figure. Show date, amount and effect before applying. |
| 229–230 | Change limits | Authority | Keep | Review what will stop and which future work is covered. |
| 231 | Work and holds | Understand | Fold | Explain each hold beside its work and limit. No leaving verdict. |
| 232–234 | Pause, paused state, resume | Authority | Fold | Show current state, affected scope and consequence on the Product with an explicit action. |
| 235–236 | Halt Product or everything | Authority | Keep | Retain separate confirmation screens with the scope spelled out. |
| 237–246 | Machines and runners | Authority | Keep | Preserve machine-specific limits, connection instructions and disconnect review. |
| 247–252 | Tokens | Authority | Keep | Show scope, one-time issuance and revocation separately. |
| 253–254 | Sign out and sign in | Authority | Keep | Make session boundaries and continuing work clear. |
| 255–257 | Read only, offline, missing | Understand | Fold | Render at the requested address with explicit restrictions, freshness and recovery. |
| 258 | DEV overlay | Investigate | Keep | Let the owner point at the running Product and redirect work in context. |

## Engineering checks before removing a control

1. The [kernel view](../../kernel/crates/front/src/commands/place.rs#L318-L373) reads optional documents separately from intent, acceptance checks, relationships and Tasks. [Document writes](../../kernel/crates/front/src/commands/spec_write.rs) replace a particular revision. Preserve short descriptions when no document exists. If prose and the structured summary disagree, show the difference and ask for a correction. Never silently overwrite either.
2. [Change](../../kernel/crates/front/src/commands/change.rs) and [move](../../kernel/crates/front/src/commands/move.rs) have different effects. Preserve the [released restrictions on finished work](../../hud/src/pages/Configure.tsx#L340-L413). Keep set-aside and deletion previews, including affected dependencies. A generic Planned, Ready or Parked selector cannot represent these rules.
3. [Standing instructions](../../kernel/crates/front/src/commands/stand.rs) retain their source. [Remote conflict resolution](../../kernel/crates/front/src/commands/change.rs) offers local or remote replacement. Do not promise a merge that keeps both versions.
4. Keep the same destinations reachable by keyboard and through the terminal HUD. A manual action must remain available when the Agent is unavailable. Check existing links, Back, selected variation, permissions and unsent drafts before retiring an old route.

## First comparison

Try only the sharing path first. Ask an owner to change the threshold from 60 to 45 seconds, find the earlier 75-second observation, and explain whether the new target has been verified. Then ask them to move an eligible unfinished Feature to another Release without changing its Outcome. Repeat with the Agent unavailable. Compare correct answers, wrong-scope changes and time against the current prototype. No usability test has been run.
