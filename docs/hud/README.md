# Coming back to Provost

**Second proposal for the browser and terminal HUDs** · [Released design](../readme/hud.png) · [Interactive example](preview.html)

A reader should be able to share a book in under a minute. Both sharing Features passed. **The reader took 75 seconds.** The agent is trying a faster lookup. You can leave it working.

That’s the whole story a person should be able to pick up in one glance. The first proposal made people open a separate view to see the metrics and showed just one Outcome. This version starts with the [v0.5.0 HUD](https://github.com/buwilliams/provost/tree/v0.5.0) and changes what you see inside it.

Open `docs/hud/preview.html` locally in Chrome. On GitHub, download the raw file first. Switch levels, surfaces and situations using the white strip above the example. All records are invented. The example lets you follow evidence and try navigation. It sends nothing, and configuration, conversation and operational actions stop at previews.

## One Product

![Lantern with four readings, four goals and their results, current work and conversation](browser.png)

The first line gives the purpose in the owner’s words. The Release count tells you how much work is done. The rows show how much of that purpose people can actually achieve. **9 of 12 Features done** and **2 of 4 Outcomes met** answer different questions.

Read across any row to compare the goal with the latest check. Follow sharing to either Feature or the shared Run report. Switch to **Incomplete check**. Two trials out of five leave the result unverified. Switch to **Decision**. Now the same missed goal requires your attention. A failed check alone needn’t interrupt you.

## All Products

![Products with a named next step, comparable metrics and a second Product with no readings](products.png)

Keep the owner’s order and the same four columns for each Product. Name the Product in the headline update. Show the result most likely to affect a decision and link to the rest through the Product name. Leave missing readings blank with a dash. A Product with no work has no measured velocity.

## Terminal

![Terminal at 80 columns by 24 lines](terminal.png)

At 45×20, shorten the labels and drop the charts first. Keep the readings, goal, observation, verdict and next action. Try **Esc** for Products, **2** for Lantern, **5** for the Run and **6** for metric details.

![Compact terminal with four readings and four comparisons](compact.png)

## What gets simpler

| Keep visible | Change | Where the detail goes |
|---|---|---|
| Velocity, Pace, Estimate, Needs you | Remove the four repeated Product tabs | Select a reading for its history, inputs or action list. Terminal keys 6 and 1 stay. |
| Product purpose and Outcome results | Compare intent and evidence on one line | Open the Outcome for checks and individual Features. Keep the shared account on the Run. |
| Current work or hold | Show one next step with its scope | Changes and Runs keep history, sessions and logs. Show every urgent warning even when several apply. |
| Rail, breadcrumb and conversation | Keep navigation and direction in familiar places | Retain the full contract hierarchy, scoped files, voice and session access. |
| Pause, Halt, DEV and cost controls | Group less frequent Product actions under More | Keep Configure, variations, reports and record management distinct from the installation Menu. |

The terminal keeps 2 Changes, 3 Outcomes including Features, 4 Releases, 5 Runs, 7 Limits, 8 Configure and 9 More. Keep Tab for direction, u for pause or resume, h for halt, c for a session and d for DEV. Preserve existing URLs, permissions, confirmations and scope on both surfaces.

## Before changing the live HUD

- **Evidence.** Both views should use the same kernel records. Keep agent explanations attributed. When the contract has only check text or counts, show those. Never infer a numeric target or a pass from a Run summary. Mark stale records and unknown costs. Opening the HUD should require no agent call.
- **Scale.** This example has four Outcomes. Try forty. Keep blocked, missed and unverified results discoverable with counts and a route to the full list. Test long names, multiple holds and a changed goal with older evidence. Never carry a pass over to a changed goal without support.
- **Comprehension.** Compare against the released HUD with matched examples in alternating order. Before any click, ask what the owner wanted, what happened, what happens next and whether they need to act. Time correct answers and count wrong answers, prompts and missed warnings. The [owner research](../../jobs.md#1-the-owners-jobs) makes this worth testing. It doesn’t establish that this design wins.
- **Control.** Test the comparison rows first and removal of duplicate tabs separately. Ask people to find the failed check, correct one Feature, inspect spending and stop only the affected work. Keep the existing route if removing it increases wrong turns or scope errors.

This is a design study. No user comparison has been run.
