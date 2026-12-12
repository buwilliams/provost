# Coming back to Provost

**Proposal for the browser and terminal HUDs · Based on [v0.5.0](https://github.com/buwilliams/provost/tree/v0.5.0) · Awaiting review**

Imagine coming back after dinner. You asked for a reader to be able to share a book in under a minute. Every Feature is done. The test took 75 seconds. An agent is trying a faster lookup.

**You should be able to learn all three facts and walk away again.** If you disagree with the next step, you should be able to change it right there.

Open [the interactive proposal](preview.html) locally in Chrome. From a clone, open `docs/hud/preview.html`. On GitHub, download the raw file first. Switch between browser and terminal or change the situation. The example uses invented records and sends nothing. It isolates the Product content, leaving out the surrounding rail and global controls. Only the example paths work. The pictures below show the same Product in each interface.

![Proposed browser Product view with a missed goal and the next step](browser.png)

![Proposed terminal Product view with the same evidence and numbered routes](terminal.png)

## What I would change first

Start with the two places a person returns to, **Products** and **one Product**. Keep the existing detail pages for the first trial.

The [owner research](../../jobs.md#1-the-owners-jobs) counted 179 status inquiries. In six of 14 examples examined, the answer was already in the last agent message. The same study found that people often discovered misunderstandings by asking. That makes a useful test for the HUD. Can the owner spot the misunderstanding without prompting an agent or reading through a session?

### Products

Give each Product one line about the result and one about what happens next. A decision opens the actual question. A missed goal opens its evidence. The Product name always opens the Product. Keep the owner's order stable while the screen updates.

| Product | What you came back to | What happens next |
|---|---|---|
| Bookshelf | Sharing took 75 seconds. Goal under 60. | Trying a faster lookup. |
| Atlas | One decision blocks the release. | **Decide** whether to ship without offline search. |
| Orchard | Last backup restored successfully. | Subscription resets at 3:15 pm. Provost will retry. |

Keep a single **Needs you** link at the top with the number of decisions and how many block work. Show each question in full only when opened. Keep New, Bring in and Halt all accessible here. A lost machine, unpushed work, local-only record, unbounded spending or repeated attempts without progress must remain visible even beside a positive result. Never collapse these into a reassuring overall score.

A missed goal and a decision are different. Bookshelf needs more work. Only Atlas needs the owner.

### One Product

Lead with the owner's Outcome, the latest evidence and the next action. Put an open decision above them when it blocks progress. Keep a visible route to try the software and a way to redirect the agent at the current level. Always show the Product, the variation and the scope of the action.

When several Outcomes compete for space, show the one with a blocking decision first, then a newly failed or unverified result, then the latest meaningful change. Show the count and a link to the others. Never rotate the selection while someone is reading. If there is no evidence, say what has yet to be checked.

**In the browser**, try five Product tabs in place of ten. Keep Overview, Outcomes, Releases, Features and Runs. Group Velocity, Pace and Estimate under Measures. Give Needs you one persistent location. Keep Try on DEV directly visible. Link to Deploy from there and from More, with separate permissions. Leave the level rail, breadcrumbs and variation controls in place for the first trial. Changing all of them at once would make it hard to tell what helped.

**In the terminal**, keep the nine Product digits and the letters people already know. Put the result above them. Group related destinations on compact lines when they fit. Keep the same number for an empty or unavailable action. Preserve room for the current variation and stop controls at 45 columns by 20 rows. Test plain text and keyboard use before relying on color or pointer hints.

## What earns space

| Situation | Show immediately | Open for detail |
|---|---|---|
| Passing | What passed, when and what happens next | Full check, coverage, individual Feature results |
| Missed goal | Target, observed result, what is being tried | Acceptance check, shared Run, linked Features |
| Incomplete or stale check | What is unknown and why. Label an older pass as historical. | Last attempt and last complete result |
| Decision | The question, consequence of waiting and any automatic default | Recommendation, alternatives, answer or change the question |
| Subscription limit | Automatic retry time or next attempt. Show other work that continues. | Provider report, Run and payment setting |
| Metered work | Spending at risk, remaining limit and uncertainty | Cost details, limits and actual charges |
| Interrupted or unsafe | What stopped, what is saved and whether it will resume | Affected scope, recovery action and history |
| No work yet | What Provost understood and how to correct it | Original words, proposed Outcomes and plan |

Velocity, Pace and Estimate still matter. Surface the specific change they reveal, such as “The last three passes left four Tasks open” or “The estimate moved beyond Friday.” Keep all three readings one action away, including their inputs and uncertainty. Preserve an explicit route to a full report for someone answering to a funder.

## Where the controls go

This is a proposed map for a prototype. Preserve existing URLs, anchors, permissions, confirmations, back behavior and keyboard routes. Check each real action before retiring any duplicate.

| Job | Browser | Terminal on a Product |
|---|---|---|
| Answer or review | Needs you · What changed | 1 · 2 |
| Navigate the contract | Outcomes · Releases · Features → Task | 3 Outcomes, including All Features · 4 Releases → Feature → Task |
| Inspect activity | Runs → report, checks, commits, logs or session | 5 Runs and sessions |
| Review progress | Measures → Velocity, Pace, Estimate | 6 Measures |
| Decide whether to leave | Limits → Leaving, spend, budget and dates | 7 Limits → Leaving, budget and dates |
| Change the plan or tool | More → Configure → scope, documents, agent, model, payment | 8 Configure |
| Review history, compare variations, bring evidence, report or manage the record | Product menu with named groups | 9 More, preserving existing digits |
| Try, deploy or investigate | Try on DEV · More → Deploy or Open session | d DEV · 9 More → DEV · c session |
| Give direction | Talk at the selected level | Tab at the selected level |
| Pause, resume or halt | Visible controls with named scope | u pause or resume · h halt with scope confirmation |
| Manage the installation | Global menu → sessions, machines, tokens and sign out | Products → More, plus w for web access |

When there is a real cost, keep its controls available even on subscription. When work is held, show the route to resolve that hold. Preserve read-only reasons, destructive confirmations and the distinction between stopping a single Run, a branch of work and everything.

## What must be true underneath

- The **kernel** selects the result, checks permissions, preserves warnings and supplies links to the records. Both HUDs use the same answer. Use the existing [Products response](../../kernel/crates/front/src/commands/place.rs) and [Run rows](../../kernel/crates/front/src/runs.rs) as starting points.
- The **agent** explains what happened and what it intends to do next. Attribute that explanation. Never treat an optimistic Run report as a passing check. If the next action is unknown, say so.
- The **contract** supplies the structure. The short view must still lead to each Feature and its checks, even when one Run covered several Features. Keep the shared explanation on the Run.
- The **metrics** summarize the records. A target and an observed value in the examples are illustrative. Today an acceptance check may only have a name and counts. Show the actual recorded text when structured values are unavailable. Never manufacture a number, an ETA or a reason for a failure.
- Returning to the HUD should require no model call. A stale snapshot must say when it was last updated. Opening a page must never silently confirm an interpretation or answer a question.

## How to decide

1. **Establish a baseline.** Give the same made-up Products to people using v0.5.0 and a prototype. Alternate which version they see first. Use a different example on the second pass so remembering the answer does not count as understanding.
2. **Test comprehension first.** Before any click, ask what the person wanted, what happened, what happens next and whether they need to intervene. Include a positive Run report paired with a failed Outcome, a newer incomplete check, a quiet success, a plan reset, a paid Run with no known rate and an interrupted Run.
3. **Test control.** Ask them to find the failed check, try DEV, correct one Feature, compare a variation, find the spending boundary, stop only the affected work and resume it. Verify the resulting scope in the records. Repeat in Chrome, with keyboard alone and at 80×24 and 45×20 in the terminal.
4. **Make a decision.** Compare time to a correct answer, wrong answers, extra prompts, backtracking and missed actions. Reject a design that hides a warning, encourages a false success judgment or leads to a wrong-scope action. Prefer the simpler version only if people understand the result sooner and can still act as reliably. No one has run this study yet.

**Recommended first experiment**

Put the Outcome and its evidence above the existing Product controls. Measure what people understand. Then test the smaller navigation separately. This lets us learn whether an improved summary alone gives people enough of their time back.
