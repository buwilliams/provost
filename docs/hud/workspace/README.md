# Provost session workspace

[Open the interactive study](index.html). This is the original design study for the [live browser and terminal workspaces](../README.md#using-the-hud). Open the local file in Chrome with its neighboring files in place. The example Products, conversations, results and controls are fictional. No backend, agent, upload or credentials are involved. Reloading clears drafts and simulated changes.

## Try it

1. Start in [Lantern](index.html#/lantern/). The agent reports a 75-second trip against a one-minute goal. Open **Outcomes → Share a book in under a minute → Intent and evidence**. Check why the Goal is still open even though the individual checks passed.
2. Select **Find a friend** above the terminal. The right rail opens that Feature. Open **Evidence**, then **Back**. The session stays in view. Pick another tab with the mouse or use Left and Right while a tab has focus.
3. Select **Linked**, then choose **Grove**. Both rails now describe Grove. The conversation stays on Lantern. Drop a sample file on the right rail and check the destination. Follow the terminal’s jump link to return to Lantern, or select **Unlinked** to follow Grove again.
4. Open **Manage Product → Variations → Compare lines**. Expand the right rail to read the alternatives full screen. Select **Restore workspace** or press **Esc** to return to the session. On a phone, use **Workspace**, **Session** and **Details**.

## Search anywhere

Press **Ctrl+K** (**⌘K** on a Mac) or select the magnifying glass. The menu starts with open sessions across all Products. Each shows its Product and whether it is ready or working. Type part of a name, use **↑** and **↓** to move, then press **Enter**. **Esc** returns you to where you were.

- Try **weekly harvest** to switch to Grove’s session. When unlinked, the record stays put. Search **go to session record** to follow the session.
- Try **Grove compare lines**, **RUN-42** or **agent profiles** to jump to a page. Shortcuts like **faf** for Find a friend and **grv sttngs** for Grove Settings work too.
- Try **pause find a friend** to review that Feature’s pause action. Search keeps the usual forms and confirmations.

## Where things go

Show a Product name, Velocity and Pace in the left rail. Show only that Product’s open sessions below it. The terminal tabs use the same list and the same selection. The left rail explains who is working or ready. The tabs are for switching. **+** opens a new session for the record in view. **Ready** describes a conversation that can take another message. Only **Needs you** asks for a decision.

The agent controls its prompt, input and output. Provost styles the terminal text and gives the session all the space below the tabs. This study shows sample output only.

The right rail shows one level at a time. Its back button names the previous view, including when someone arrived by a related record. The Home icon is always visible and returns to the selected Product’s overview. Keep the terminal, the rail footer and the return path available when the content scrolls. Show supporting explanations, evidence and actions where the reader uses them.

| Starting point | Find there | Show when opened |
| --- | --- | --- |
| [Needs you](index.html#/lantern/needs) | Decisions and earlier answers | Why the decision matters, supporting work, answer, defer and reopen |
| [Outcomes](index.html#/lantern/outcomes) | What the owner wanted | Latest acceptance, missing checks, recording Run, linked Features and additional evidence |
| [Releases](index.html#/lantern/releases) | What is keeping a Release open | Checks on Main, linked Outcomes and delivery status |
| [Features](index.html#/lantern/features) | Work in progress and completed work | Evidence, progress, attempts, investigation, Tasks and Sources |
| [Tasks](index.html#/lantern/tasks) | Work by owner or state | Responsibility, goal, linked record, evidence and current Run |
| Record actions | Changes to the selected record | Edit, documents, create related work, control work and review deletion |
| [Sources](index.html#/lantern/sources) | Original material and proposed changes | Passage, linked work, specification, notes, links, staged files and proposal review |
| [Activity](index.html#/lantern/activity) | What changed and why | Before and after, history, outside work, earlier reports and supporting Runs |
| [Runs](index.html#/lantern/runs) | Live and recorded execution | Progress, inputs, reply, agent package, trace, work details, enter a live session or review stopping one Run |
| Open sessions | Conversations in the current Product | Select a live session, explicitly reopen a saved conversation, start a session, see Runs or queue Requests |
| [Manage Product](index.html#/lantern/manage) | Less frequent Product controls | Pause and resume, Measures, Variations, Delivery, Documents, Requests and Settings |
| Measures | What the two readings mean | Velocity, Pace, estimates, Product summary and reports |
| Variations | Alternative approaches | Compare, create, preview on DEV, choose, undo and remove |
| Delivery | Which version is running where | Working copy, Main, DEV walkthrough, Production, checks, intended versions, health and update rules |
| Settings | How agents and the Product should operate | Instructions, budgets, costs, bills, limits, profile, payment, feedback permissions, environment and Product record |
| [Provost menu](index.html#/lantern/workspace) | Work across Products or before a Product exists | All decisions, new Product, bring in a repository, plan, restore, Uploads, installation Agent Runs, profiles, Machines, Tokens and Shutdown |

## What the study leaves open

The examples exercise navigation and selected interactions. A saved draft, review or simulated confirmation has no effect outside this tab. The study keeps only file names. The live HUD currently organizes uploaded files with the default agent, which can use credits. Real staging would change that workflow. The design would need to explain when processing starts before changing it.

In a production implementation, keep the kernel’s record and Variation identities, access checks, spending controls and confirmations. Preserve existing links and filters. Opening a record should never silently launch or resume paid work. Installation setup and sign-in still precede this workspace. A DEV walkthrough needs the running Product and a separate, full-size preview.

In the terminal, the same choices should be reachable with the keyboard. Preserve native agent input and the existing focus switch. Keep a way to reach the installation controls with both rails hidden. The browser study does not change the installed terminal, its global F3 picker or its Herdr integration.
