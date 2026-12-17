# Feedback in the Provost Overlay

*Feature proposal.* [The first version](../RUNBOOK.md#leave-feedback-on-dev) includes continuous text feedback, page and element context, linked Sources and review on request. The [current walkthrough](../RUNBOOK.md#choose-what-happens-after-each-note) also supports opt-in Analyze and Build for individual notes, with Try it on confirmed DEV delivery. Build works on the selected line. Automatic branching, richer recording, page operation and replay remain proposals.

Open **Show on DEV** and use the application. Point at something, ask a question, or think aloud. Keep going. Provost remembers what you said and what you were looking at. Agents can start making sense of it while you're still using the product.

**Feedback** would be the default mode when the Overlay opens. **Agent** would keep the entire experience available today. Switch between them at any time without losing your place, your feedback, or your conversation.

## The potter's wheel

A potter keeps the clay turning and feels the effect of each small adjustment. Often, seeing the result is what tells the potter what to do next.

Imagine you're halfway through issuing a policy in Ratio PAS.

> Why am I entering the business address again? We already have it.

You keep filling out the form. A little later you add a second location.

> Ah, this one *can* be different. Start with the business address and let me change it.

An agent working within the authority you've given it tries the idea on a separate development line. When the change is ready, the Overlay offers **Try it**.

You're back at the same point in the form, with the same sample business and both locations. You switch between versions, change the second address and notice something.

> Good. Now make it clear that editing this location won't change the business address.

That's the experience to aim for. **The application keeps your place while you shape how it works.** You can stay involved for as long as you're discovering what you want, then leave the agents to carry on.

## The first useful version

Keep the Overlay small enough to leave open throughout a review, verification session, demo, or customer interview.

```text
┌──────────────────────────────────────────────────────┐
│ ● Feedback     Agent                    12 notes     │
│ [Point]  What are you thinking?              [Send]  │
└──────────────────────────────────────────────────────┘
```

1. Type a thought. Optionally point at something on the page. You can also comment on the whole experience, including something you expected to find and couldn't.
2. Press Enter. The note count updates, the input clears, and you can give more feedback immediately. Show whether each note is saving, saved, or needs a retry. Never make the next note wait for an agent's reply.
3. Navigate normally. The session follows you across pages. Open the count to revisit a moment, add context, or correct yourself.
4. Switch to **Agent** whenever you want a conversation. Bring a note along so you can ask about it without explaining the situation again. Keep today's pointing, conversation, change review, **Seen**, and **Vetted** controls available. Return to **Feedback** and continue.
5. End the session when you're done. Everything saved so far is already available in **Sources**.

A question can wait for later. A compliment can tell an agent what to preserve. A passing remark during a demo can prompt a discussion. You never have to decide which kind of record to create.

## One walkthrough, one Source

Create a Source with the first note and add to it as the walkthrough unfolds. Give each observation a stable link so an agent can cite the exact moment that informed a decision.

```text
Issuing a policy · Ratio PAS · DEV
  00:14   Effective date      “This should default to today.”
  01:32   Business address    “Why am I entering this again?”
  03:45   Second location     “This one can be different.”
  04:12   Review              “I like this summary. Keep it.”
```

Keep the person's original words in order, including later corrections. Record the Product, line, build when known, page, and any selected element and associated Feature or Task **at the time of the observation**. A new deployment midway through a review shouldn't change what an earlier note refers to.

With live organization enabled, an agent can read new observations immediately and revisit its interpretation as more arrive. In the address example, the second observation changes what a good solution looks like. An agent that acted on the first comment alone might have removed the second address entirely.

Following [where judgment belongs](../design-process.md#where-judgment-belongs), Provost preserves the observations and their links. Agents judge how they fit together. They can answer questions, identify an unmet Outcome, propose Features or Tasks, refine acceptance criteria, or flag evidence worth reviewing. Several comments may describe one problem. Some need no action at all.

Keep **Save only** available. Make it clear when analysis is running and may incur costs. Follow the existing [Sources approval model](sources-media.md) for proposed changes to a Product. Recording feedback grants no additional authority to change the Product, operate the page, or mark work as vetted.

## Remember what led up to the comment

Start with the context the [Overlay already understands](../kernel/README.md#the-window-on-dev). Add richer capture where it helps.

- **Point or mark up.** Select text, circle a region, or attach a screenshot to show a visual problem.
- **Think aloud.** Start a visible voice recording, use the application, and pause or stop whenever you like. Link transcript passages to the page and selection at the time you spoke.
- **Look back.** With capture enabled, keep a short, rolling history of navigation and interactions. Attach the relevant lead-up to a note. If someone spends 40 seconds searching for a button and says “That was ridiculous,” the search is the most useful part of the feedback.

Show what's being captured and what agents can see. Keep field values, credentials, and sensitive page data out of automatic capture. Let people inspect and redact richer material before sharing it. A customer demo should be useful even with recording and screenshots turned off.

## Let the agent drive

Sometimes the best way to evaluate a workflow is to watch someone else perform it. From the Overlay, ask the agent to operate the application while you direct the walkthrough.

> Create a sample plumbing business in Pennsylvania and start a commercial policy.

The agent fills out the forms. You can interrupt, ask why it took a step, or take over.

> Add a second location. Now change the effective date and show me what happens to the premium.

Keep collecting feedback while the agent drives. Distinguish what the agent did from what the person said. Use sample data in an isolated environment by default. Keep **Stop** and **Take over** within reach. Require explicit authority for consequential actions such as issuing a real policy or sending an email.

## Turn a walkthrough into a demonstration

A person can explain what matters while showing how they work.

> An underwriter should be able to issue this policy without entering the same information twice.

An agent can turn that walkthrough into a repeatable scenario, try variations, and compare builds. The intent matters more than the original sequence of clicks. If the new version removes a step, the demonstration should show the improvement.

Use the same scenario to return the person to the moment they were reviewing. Start from reproducible sample data and replay the necessary actions. If the new version makes an exact return impossible, show where the replay stopped and what differs. Let the person compare versions without repeating real transactions.

Eventually, you could open the Overlay and ask, “Show me what's improved about issuing a policy since last Tuesday,” and watch the application demonstrate the answer.

## How to try the idea

| Increment | What to demonstrate |
| --- | --- |
| Continuous feedback | Walk through several pages, leave notes, switch to Agent and back, and find every observation in one Source. |
| Live organization | Correct an earlier comment and see an agent revise its proposal, citing both moments. |
| Richer context | Explain a confusing interaction from a spoken remark and the steps leading up to it. |
| Agent operation | Direct a sample workflow, interrupt it, and take over without losing the feedback session. |
| Replay and comparison | Repeat the workflow on a new build and show whether the intended Outcome improved. |
| Try changes in place | Return to the same decision with the same sample data, compare alternatives, and give the next round of feedback. |

The first test is whether someone can finish a walkthrough without breaking their train of thought, and whether an agent can understand the feedback afterward without asking them to reconstruct it.

The longer-term measure is **how much time passes between noticing an opportunity and experiencing the improvement**. Track elapsed time and the person's active time separately, including the effort to get back to the same situation. Compare cost, scope, quality, and the number of attempts it takes to get there.

## Two follow-up ideas

### Keep Agent as small as Feedback

Start with the same page label, Point control and composer. Keep a separate draft for each mode. Show the latest reply and the next action that needs the person's attention. Expand a thread in place for earlier messages. Put change review, Seen, Vetted and variation comparison behind a single control with a count. Keep pending decisions visible when collapsed.

### Make the Overlay part of every web preview

Provost already gives the building agent the script tag with the correct origin. Ask the agent to install it once in the shared DEV layout and keep it out of production. Verify the result in a browser when bringing up the preview. Open it through Show on DEV, wait for the frame to report the page, then navigate and check that exactly one frame reconnects. A script tag alone cannot establish that a site's security policy allowed it to run.

Report a failed check to the building agent with the URL path and browser error so it can repair the integration and check again. Keep the copyable tag for externally managed apps. A normal visit should remain free of the Overlay. A preview check should never submit a note, spend credits on analysis or modify the app's data.
