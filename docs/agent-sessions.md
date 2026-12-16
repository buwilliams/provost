# Coding agents as first-class sessions

*This extends [the design behind Provost](../background.md). See [Using the Provost Agent](../RUNBOOK.md#using-the-provost-agent) for the controls.*

**Provost stays what it is. The contract and the HUD remain the interface. Two things change: the Provost Agent becomes a real coding agent session, and background Runs become sessions you can enter.**

## Why

[The design](../background.md#the-contract) starts from one observation. "I could can everything I need to right here in this Claude Code session, but it is VERY effortful in large projects." The contract and the HUD exist to remove that effort. This design keeps them where they are.

Two problems prompted this change.

- **A chat panel limited what you could do.** The Provost Agent is already [your selected coding agent](../jobs.md). You reached it through a chat box that had to imitate what the coding agent's own interface already does.
- **The work was hard to reach.** A Run reported what it did. You had no way to join the agent and speak directly to it during the work.

A recent Product shows the cost. It started from a batch of uploaded Sources. The agent's breakdown of the request was likely wrong. That breakdown became the Product's structure, and the implementation followed it. The breakdown happened out of sight, and the first thing to look at was the finished structure.

The design already has a direct way to an agent. [The two interfaces](../background.md#the-two-interfaces) draws it as a second line, a coding agent opened from the HUD "so that we can do manual work as needed". This design makes that line a permanent part of the screen.

## The picture

```text
┌────────────────────────────────────────────────────────┐
│ Products › Reading app › Share a book › Find a friend  │
│                                                        │
│ The HUD, as it is today                                │
│                                                        │
├────────────────────────────────────────────────────────┤
│ [Provost Agent]  [Find Share]  [Find a friend]  [+]    │
│                                                        │
│ The coding agent's own interface                       │
│                                                        │
└────────────────────────────────────────────────────────┘
```

- **The HUD stays within reach.** You see your Products, or the Product, Outcome, Feature or Run you selected. It is mission control for every agent below it.
- **Each tab is a real coding agent session** in that agent's own interface. You can drop into any tab and take part. Agents start their own subagents and work however they work.
- **The two halves follow each other.** Select a Feature and its sessions come forward. Switch to a tab and the HUD moves to the work that agent is on.
- **Every session starts from the [Agent package](../background.md#the-two-interfaces).** That holds whether the Provost Agent launched it or you opened it to talk about a Feature. The agent begins with the right context.

Provost is the visual and structural part. It draws nothing inside an agent's tab and rewrites nothing you say there. "Do not build anything that Agents can do."

## Where judgment belongs

The Product structure, its contents and what you say directly to the agents are authoritative. Agents can help write Outcomes, Releases and Features. Provost can do that work on your behalf. You can validate or change them at any time. You do not have to approve every step.

An agent has to judge which parts of a research document matter. An example in a paper might be irrelevant to your Product. Your explicit correction to the agent about that example matters. Provost preserves the original, your words and the link to the work. The next agent can read them directly. An earlier agent’s interpretation carries no extra authority.

## A session and its Runs

**Provost Agent** opens your selected coding tool at the record in view. Opening a tab starts no assignment. Selecting **+** starts a separate conversation. The HUD keeps its own navigation while the agent uses its native interface below it. On a small screen you can switch between the two.

A session is the conversation you can return to. A [Run](../kernel/README.md#runs) records one period of work. Send a message to an idle agent and a new Run begins. Speak to it while it works and the correction belongs to that Run. A later request gets its own number. Waiting at the prompt adds no work time. An attempt records an execution of the assignment. Joining, leaving or resizing a tab starts no new attempt.

For unattended work, **Enter session** connects to the agent already doing the work. You can leave that agent to finish. **Pause**, **Start**, limits, the Product record and the evidence required for completion still apply. Agents retain control over their own helpers.

## What you can enter

The local runner holds the terminal. Claude Code and Antigravity report activity through their hooks. Codex runs through its own app-server and terminal client. The kernel uses submitted messages and turn events to update history. A tool may omit usage or cost information. Antigravity can also signal completion without sending the final answer to Run history. The screen buffer lives in memory. The coding tools keep their own native history according to their settings.

An agent must be able to start unattended, respect the same limits and work with the same access in a terminal. When a workspace would block on a trust prompt, a spending limit needs the original command, or a remote runner or custom command has no terminal connection, the Run keeps its normal history. Open a conversation from that Run to discuss it.

**Uploads** shows progress for every batch of Sources. With Claude Code, you can enter **Organizing Sources** when the private workspace is already trusted. Provost leaves your trust settings alone. Codex cannot attach its terminal to the temporary thread used for Sources. Antigravity cannot reliably return the structured plan from a terminal. In those cases the private reader continues in the background.

A new Product starts paused. You can see and edit its structure before choosing **Start**.

## Leaving and returning

Detaching or closing the browser leaves the session with Provost. You can switch between the browser and terminal. Stopping Provost ends the local agent processes it holds. After restart, eligible unattended work can continue under its original Run. Saved conversations reopen when you ask. A request interrupted in the middle stays in history for you to inspect. Provost never submits those words a second time on its own.
