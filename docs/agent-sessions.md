# Coding agents as first-class sessions

*This extends [the design behind Provost](../background.md). See [Using the Provost Agent](../RUNBOOK.md#using-the-provost-agent) for the controls.*

**Provost stays what it is. The contract and the HUD remain the interface. Two things change: the Provost Agent becomes a real coding agent session, and background Runs become sessions you can enter.**

## Why

[The design](../background.md#the-contract) starts from one observation. "I could can everything I need to right here in this Claude Code session, but it is VERY effortful in large projects." The contract and the HUD exist to remove that effort. This design keeps them where they are.

Two problems prompted this change.

- **A chat panel limited what you could do.** The Provost Agent is already [your selected coding agent](../jobs.md). You reached it through a chat box that had to imitate what the coding agent's own interface already does.
- **The work was hard to reach.** A Run reported what it did. You had no way to join the agent and speak directly to it during the work.

A recent Product shows the cost. It started from a batch of uploaded Sources. The agent's breakdown of the request was likely wrong. That breakdown became the Product's structure, and the implementation followed it. The breakdown happened out of sight, and the first thing to look at was the finished structure.

The diagram in [The two interfaces](../background.md#the-two-interfaces) shows a second line to a coding agent, opened from the HUD "so that we can do manual work as needed". The terminal keeps that option within reach.

## The picture

![The Product workspace in Chrome](hud/workspace-browser.png)

- **The left rail has three sections.** **Products** opens first. Expand **Needs You** for decisions or **Open sessions** for attached agents across Products and Variations. Each pane has one tab strip for sessions and documents. [See the workspace guide](hud/README.md#using-the-hud).
- **Each session uses the coding agent's own interface.** You can join the agent and take part. Agents start their own subagents and work however they work.
- **The pane starts linked to the record.** Use **Ctrl+K** in either workspace for live agents across Products. In Chrome, the search icon beside **Open sessions** includes saved conversations. Selecting a session opens its record and Variation. A worker handling several Features can appear on each of them. Unlink the pane to browse and switch agents independently. Use **Go to session record** in Chrome or **F10** in the terminal to return to the session’s record.
- **Closing the last tab for a session detaches it.** Select **×** in the tab or the left rail. The agent keeps running. Use **Ctrl+K** to return to it.
- **Navigation alone never starts or resumes an agent.** Returning to a Feature shows the live session you selected there. If none is live, you can start a conversation or resume a saved one.
- **Every session starts from the [Agent package](../background.md#the-two-interfaces).** Its Opening explains Provost and the agent's role before describing the work.

Provost is the visual and structural part. It draws nothing inside the agent's terminal and rewrites nothing you say there. "Do not build anything that Agents can do."

## How the agent gets its context

Open the Provost Agent on a Feature and you may see an empty prompt. The package explains how the HUD connects your words and Sources to the work and its evidence. It identifies the Feature and Variation, gives the agent your instructions and the current state of the work, and shows how to read the originals. The agent starts in Provost's workspace and waits for your request. To join a worker already building the Feature, choose **Enter session** on its Run.

On **Products**, the Opening explains the same relationship before you have a Product. The agent receives the names and IDs of your Products and how to create one when asked. A worker assigned a Feature gets the assignment and its reporting tools instead.

The kernel builds the package. The runner delivers it separately from what you type. This works without an `AGENTS.md` file.

| Coding agent | How a native session receives the package |
| --- | --- |
| Claude Code | Provost supplies a `SessionStart` hook that returns the package as `additionalContext`. |
| Antigravity | The first `PreInvocation` hook of each launch supplies the package as a system message. Later turns in that process skip it. |
| Codex | Provost appends the package to `developerInstructions` when the thread starts or resumes. |

Switching between live sessions leaves each agent’s context intact. Relaunching a saved conversation builds a fresh package from the current record. Once a Product Run starts, open **Run → Package** to see what Provost supplied.

## Where judgment belongs

The Product structure, its contents and what you say directly to the agents are authoritative. Agents can help write Outcomes, Releases and Features. Provost can do that work on your behalf. You can validate or change them at any time. You do not have to approve every step.

An agent has to judge which parts of a research document matter. An example in a paper might be irrelevant to your Product. Your explicit correction to the agent about that example matters. Provost preserves the original, your words and the link to the work. The next agent can read them directly. An earlier agent’s interpretation carries no extra authority.

## A session and its Runs

Choose **Start agent session** in Chrome or press **+** in the terminal menus to start a separate conversation about the record in view. On a Run in Chrome, **Start agent session for this view** lets you discuss the work without interrupting the worker or repeating the assignment.

An untouched prompt can be reused for the same work. Once you type, the live terminal keeps your draft separate. Provost uses the first nonblank line of your first submitted message for the conversation title, up to 80 characters. It can recover the title of an older conversation from the first recorded message. The title stays with the conversation as new Runs begin.

A session is the conversation you can return to. A [Run](../kernel/README.md#runs) records one period of work. Send a message to an idle agent and a new Run begins. Speak to it while it works and the correction belongs to that Run. A later request gets its own number. Waiting at the prompt adds no work time. An attempt records an execution of the assignment. Joining, leaving or switching sessions starts no new attempt.

Choose **Current Run** above the terminal in Chrome. **View Runs** there or beside a conversation in session search opens the existing **Runs** or **Agent Runs** screen filtered to that conversation. Reading history leaves a saved agent stopped.

For unattended work, **Enter session** connects to the agent already doing the work. You can leave that agent to finish. **Pause**, **Start**, limits, the Product record and the evidence required for completion still apply. Agents retain control over their own helpers.

## What you can enter

The local runner holds the terminal. Claude Code and Antigravity report activity through their hooks. Codex runs through its own app-server and terminal client. The kernel uses submitted messages and turn events to update history. A tool may omit usage or cost information. Antigravity can also signal completion without sending the final answer to Run history. The screen buffer lives in memory. The coding tools keep their own native history according to their settings.

An agent must be able to start unattended, respect the same limits and work with the same access in a terminal. When a workspace would block on a trust prompt, a spending limit needs the original command, or a remote runner or custom command has no terminal connection, the Run keeps its normal history. Open a conversation from that Run to discuss it.

**Uploads** shows progress for every batch of Sources. With Claude Code, you can enter **Organizing Sources** when the private workspace is already trusted. Provost leaves your trust settings alone. Codex cannot attach its terminal to the temporary thread used for Sources. Antigravity cannot reliably return the structured plan from a terminal. In those cases the private reader continues in the background.

A Product created through automatic Source organization starts paused. **New Product → Start with an idea** opens an empty Product where you can start an agent session. Ask it to investigate, save a specification in Sources or organize work when you know what you want. During an active interactive turn, you can also ask it to delete specific Product records, including finished Runs. Autonomous workers have no such permission.

## Leaving and returning

Detaching or closing the browser leaves the session with Provost. You can switch between the browser and terminal. Stopping Provost ends the local agent processes it holds. After restart, eligible unattended work can continue under its original Run. Saved conversations reopen when you ask. A request interrupted in the middle stays in history for you to inspect. Provost never submits those words a second time on its own.
