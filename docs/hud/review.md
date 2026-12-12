# Where the HUD still asks too much

This review informed the [current prototype](preview.html). The original tour had 122 destinations. Consolidating costs and limits leaves 118. The questions below predict feedback. They group repeated records and confirmation screens by the job someone is doing.

**Can I understand what happened and get back to my day?** The best test is the sharing example. Both Features passed. Sharing took 75 seconds against a target of under a minute. A decision about guest access is holding up further work. Those are three different facts. The human should be able to tell which one requires an answer without opening three screens.

## What I would test first

1. **Give each decision one home.** Answer the guest question in Needs you or through the Agent. Wherever else it appears, show its impact and take the human to that same request. Once answered, every reference should reflect the answer. A failed check alone creates no obligation to acknowledge it.
2. **Make the first line of a record worth opening.** On OUT-001 show “75 seconds to share a book. Target under 60. Both Features passed.” On RUN-018 explain what the Agent tried and learned. On Activity say when the check happened. Keep one underlying piece of evidence.
3. **Let the Agent do the organizing.** Try a messy spec, a repo URL and one sentence. A useful next screen shows the Agent’s interpretation, assumptions and any decision that changes the plan. The prototype uses scripted questions and a local draft before opening a fixed example. A real conversation should skip questions already answered in the input.

## Predicted feedback by screen

| Screens | Likely question | Proposed treatment |
|---|---|---|
| Welcome, sign in, sign out, unavailable pages | Why am I configuring software before I can describe my idea? | Show the detected agent and payment mode. Let me change them. Explain any missing access and give a route back to my work. |
| Products, Lantern Overview, Quill | Why did you move something I already liked? | Keep the portfolio columns, Overview banner, top tabs and quiet empty state. Keep Show on DEV on Overview. Test whether Copy summary deserves permanent space. |
| New, Bring, study, interpretation, creation reviews | Why am I reviewing the words I just wrote? | Show what Provost inferred and flag assumptions that affect scope, authority or cost. Keep the original source available. |
| Needs you, request details, decisions, rate holds, recovery | What happens if I ignore this? | Show what waits, what continues, the recommended answer and its consequence. Auto-retry a temporary subscription wait. Ask only when the human can resolve it. |
| Outcomes and checks | Does “No” mean it failed or nobody tested it? | Distinguish untested, measured and missed results. Remove routine “Mark reviewed.” Link to the evidence and any actual decision. |
| Releases and schedules | Will we make the date, and what could change that? | Compare estimate with due date in the same row. Explain what remains and which Outcomes are still unproven. |
| Features, Tasks and their records | Why do I have to trace Tasks and Runs to see what this accomplished? | Lead with the result and parent goal. Keep the key once, the Markdown source, associations and corrections within reach. Preserve the current list controls. |
| Runs, Run detail, stop and restart | Why does RUN-018 appear twice? What did the Agent learn? | Use one shared account of the work with individual Feature results. Keep package, commands and logs available on demand. Show what restarts from the last saved point. |
| Coding sessions and end session | Am I stopping work or closing my terminal? | Identify the connected machine and terminal. Explain which work continues before disconnecting. |
| Velocity, Pace and Estimate | Why is a positive number behind? Why is the reading repeated? | Preserve the banner’s visual comparison. Use detail space to explain the unit, direction, baseline, trend and what changed the forecast. |
| Activity, evidence and commits | Why am I being asked to inspect a conflict every time I visit? | Put a conflict on the relevant event and send it to Needs you only when a decision is required. Keep one filterable timeline. |
| Vision, specifications, studies, instructions and Add document | Why do I have to choose where to file this? | Infer the owner from the current record. Show where it will go and let me correct it. Keep source and revision history accessible. |
| Environments, DEV overlay, production and publish checks | What am I looking at, and is it live? | Identify the build, audience and difference from production. Keep publish authority explicit. Return to the originating record. |
| Variations, try, choose, set aside and restore | Which attempt worked better? | Compare the same Outcome against the same target. Explain what changes on selection and how to undo it. |
| Settings, coding agent and standing instructions | What does “What stands” mean? | Use “Standing instructions.” Show inherited settings, overrides and when a model change takes effect. |
| Costs, last figure, spending, budgets, dates and limits | Why are there five places to understand spending? | Put current spend, remaining budget and holds together. For subscriptions show a known retry time when waiting. Keep separately billed costs visible. |
| Product record, remote, conflicts, reconciliation and deletion | Which copy am I changing? | Compare affected versions and identify what will be overwritten or retained. Keep explicit confirmation for loss of data. |
| Pause, halt and stop all work | What stops now, and how do I resume? | Name the scope and distinguish preventing new Runs from interrupting active ones. Show the recovery action. |
| Machines, connection, capacity and disconnect | If I disconnect this machine, what stops? | Show affected Runs and available capacity alongside the action. Keep connection instructions local to setup. |
| Tokens, issuance and revocation | Who has access to what? | Show recipient, scope, last use and the effect of revocation. Keep sensitive actions explicit. |
| Provost Agent, breadcrumbs, menus and terminal | Why would I learn two ways to ask the Agent? | Start planning in the existing context-aware conversation. Preserve the draft, manual override, deep link and Back behavior. Use the same names and actions in both HUDs. |

## Before removing a control

Try the task by direct navigation, by asking the Agent and by reopening a deep link. Check that the human can still find the source, understand the effect of a decision, correct it where possible and return to the same filtered list. Repeat in the terminal and with read-only or offline access. Preserve the direct control where speed, authority or recovery depends on it.
