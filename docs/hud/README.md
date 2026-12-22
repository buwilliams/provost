# Coming back to Provost

[Using the HUD](#using-the-hud) · [Browser screenshot](workspace-browser.png) · [Terminal screenshot](../readme/workspace-terminal.png) · [Product workspace study](product-workspace.md) · [Session workspace study](workspace/README.md) · [Earlier design study and interactive prototype](#earlier-design-study)

Open a Product to see whether you need to act, how much is complete and when the current Release is expected. Open Outcomes to compare what you wanted with what happened.

## Using the HUD

Choose a Product, open **Features** and select a Feature. Its name becomes the rail heading, with the record type and ID underneath. Switching between **Specification** and **Runs** keeps the Feature name in place. Choose **Start agent session** to discuss that Feature in the selected Variation, or return to an attached session. Browsing alone never starts or resumes an agent.

Select **Specification** to read the Feature, its Tasks, verification and attempts. Choose a Task to open its specification in another tab. Select the Feature tab to return to your reading position. At any level, including the Product, the same four choices open a tab for that record.

| View | What you can do |
| --- | --- |
| **Specification** | Read or edit the Markdown and inspect the work behind it. |
| **Sources** | See which originals and working documents informed the record. |
| **Activity** | Inspect changes and their history. |
| **Runs** | Read the work report and the package an agent received. |

![A Product workspace in Chrome with the navigation rail and open tabs](workspace-browser.png)

### The rail

**Products** starts open. **Needs You** and **Open sessions** start collapsed with their counts visible. Use the plus or minus beside a heading to expand or collapse just that section. Each scrolls independently. Pending decisions and attached sessions span Products and Variations.

As you browse, the current Product, list or record name replaces **Products**. Click anywhere on the name to go up one level. For example, in Lantern, click a Release’s name to return to the Release list. Select the Provost logo for the Product list.

The Product list summarizes **Velocity** and **Pace** for each Product. Open a Product or record to see its actions in the selected Variation. Below those actions, **Product-wide** groups **Velocity**, **Pace** and **Variations** for the whole Product.

The settings cog appears only beside **Products** on the Product list. It opens **Provost settings**, even when the section is collapsed. Choose **Products** there for the overview or **Needs you** for earlier decisions. A Product’s own settings are under **Specification → Product settings**.

In Chrome, drag the rail’s right edge or focus it and press Left or Right. Shift makes larger steps. Double-click or press Enter to restore the original width. **Hide rail** gives the workspace more room. **Show rail** brings it back. Select the theme at the foot of the rail. On a phone, use **Navigation** and **Workspace**, or select **Pane 1** and **Pane 2** when split.

**Ctrl+K** opens a fuzzy search in Chrome and the terminal. Use **⌘K** on a Mac in Chrome. The list starts with sessions across Products. Type part of a name, a record ID or an action, use the arrows to move and press Enter. The usual forms and confirmations still apply. In Chrome, include another Product’s name to find its records.

### Adding material

In Chrome, drop files on the left rail or choose **Add files**. Review the destination, remove any files you want to leave out and choose **Save and organize**. Inside a Product this uses the selected record and Variation, including when an agent is pinned elsewhere. To start without a Product, select the Provost logo first. The Agent looks for a matching Product or creates a new one, paused with the system default agent.

Press **Ctrl+K** and select **Add Sources** to start with a prompt, notes or a recording. In the terminal press **s**. Review pasted files and recordings in **Add Sources** before choosing **Organize with Agent**. This can use credits. For notes and links, choose **Save only** or **Organize with Agent**. To organize saved material together, choose **Select Sources** under **Awaiting a Product**.

Open **Uploads** from **Provost settings** or the status in the left rail. Keep the tab open until the files are saved. Then you can close it and leave Provost running. Return to **Uploads** to see the files grouped by Product and review changes. If you see **Needs a Product**, give the Agent more context and retry the unmatched files. In the terminal, press **u** from **Sources** or **Add Sources**.

Each Product’s **Sources** tab lists its own originals, working documents, specs and proposals. Filter by category, type or status. The **Type** menu shows how many items match each type, including types with no matches. Select a row to read an original, edit a document or review a proposal. Follow a Source to its linked work, or open Sources on an Outcome, Release, Feature or Task to trace it back to the original. [Walk through the steps](../../RUNBOOK.md#working-with-sources).

Agents can read the originals filed with their work, including uncited research. **Save only** skips organization. Save a note or link from **Products** to leave it unassigned.

To begin with a blank Product, choose **Provost settings → New Product → Start with an idea**. Choose **Bring in a Product** to study an existing Git repository. You can read the draft in **Specification** and the findings in **Sources**. A restored Product keeps its previous controls.

### Tabs and panes

Each pane has one row of tabs for sessions, documents and other views. The path under the tabs names the Product, any selected alternative and the record. Select a pane to make its record current in the rail. Drag tabs to reorder them or move a tab between panes. With a tab focused, use Left and Right, Home and End, or Delete to close it.

Choose **Split right** or **Split below** to see the current tab in a second pane, then open another view there. For example, read a Run beside the specification it used. Select **Merge panes** to return to a single row of tabs. **Ctrl+K** also offers these actions, **Focus other pane** and **Move tab to other pane**.

Use **Edit** to start a missing specification or change one already there. A dot marks unsaved edits. Switching tabs preserves drafts in this window. Closing the last tab for a draft asks before discarding it. If another save intervened, compare the two texts and revise your draft before choosing **Save mine again**.

### Compare Product Variations

Choose **Variations** under **Product-wide**. A Variation always covers the entire Product. To try a different approach, select **Create Variation**, name it and choose **Create and switch**. The paused copy starts with the selected Variation’s saved work, specifications, Sources and implementation. Unsaved edits stay in their original tabs.

On a Feature or Task, open **Variations** and choose **Compare** beside another copy. Both specifications open side by side. Select either pane to see its Variation in the rail. Your edits stay with that copy. **Switch** restores a copy’s workspace. **Resume** enables eligible work and can use credits from the shared Product budget.

![Specifications from two Variations side by side in Chrome](workspace-compare.png)

**Make main** changes the Product default after you review and confirm the change. The previous main stays available. Publishing to Git `main`, DEV and Production has separate controls under **Delivery**. See [Product Variations](../../RUNBOOK.md#product-variations) for the review and deletion steps and [upgrading an existing home](../../RUNBOOK.md#upgrading-an-existing-home) for older records.

### Agent sessions

Use **Start agent session** at the level you want to discuss. At the Product list it targets Provost. Inside a Product, including its record lists, it targets that Product until you select a record. A selected Outcome, Release, Feature or Task gets its own session in the current Variation. When a Run or decision offers **Start agent session for this view**, use it for a separate conversation about what you are looking at.

Expand **Open sessions** to find attached agents. **Ready** means an agent finished a turn and can take another message. The separate **Needs You** section lists decisions, with blocking questions first. Open one to answer, leave it for **Later** or **Dismiss** it. You can revisit it from **Provost settings → Needs you**.

The search button beside **Open sessions** includes saved and detached sessions. Search for the first words you sent, a Product, a record or a Run. Clear **All Products** to limit the results to the current Product. Choose **×** on a session tab or in the rail to detach. Closing the last tab for a session leaves the agent running.

The workspace starts **Linked**. Choosing a session opens its record and Variation. Select **Linked** in the footer to browse and switch agents independently. Use **Go to session record** to return without relinking. Select **Unlinked** to follow the record again.

In Chrome, use the mouse wheel over a session to read earlier output. New output keeps your place while you read. Scroll back to the bottom to follow the agent again. **Ctrl+V** pastes text and **Shift+Enter** adds a line in a multiline prompt. Press **Enter** to send. **Ctrl+C** copies selected text or interrupts the agent when nothing is selected.

The number beside **Open sessions** counts open sessions across Products. A separate badge counts unread replies in the current conversation. Press **Ctrl+K** and choose **Requests** to read them or queue a message. Check or change **About** before sending.

Select **Current Run** above the terminal to check progress. For history, choose **View Runs** beside a conversation. **Show all Runs** clears the filter. If a Run offers **Enter session**, select it to join the agent doing the work.

In the [terminal workspace](../../RUNBOOK.md#in-a-terminal-and-from-a-phone), press **F3** to find a live agent across Products. Use **/** for sessions and Run history here, **+** for a new conversation, **-** to detach or **Tab** to queue a request. Press **Ctrl+]** to return from the agent to the rail. **F9** links or unlinks browsing and **F10** opens the selected session’s record.

Choose **Provost settings → Agent Runs** for conversations outside Products. **Agent profiles** has its own history. With a Product selected, open **Runs**. See [how Provost saves conversations](../../RUNBOOK.md#using-the-provost-agent).

Open a conversation Run to see your original message and any saved reply. Some [coding tools](../agent-sessions.md#what-you-can-enter) can signal completion without returning the final answer to Provost.

### Review progress and delivery

Without a dated plan, **Velocity** shows the share of active Features completed. **Estimate** uses the net rate of completions over the last three days. If there is no positive rate yet, the HUD shows the remaining work without predicting a date.

Under **Product-wide**, select **Velocity** or **Pace** for the evidence behind the measure. Velocity also links to **Budget and dates**, **Costs**, **Estimate** and **Report**.

Open an Outcome’s **Specification** to compare its goal with the latest evidence. An Outcome can have zero Features. Achievement requires a passing acceptance check covering the whole goal and completion of every linked Feature except those dropped. A required live connection stays **Unverified** if the only passing check used a stand-in.

Open the Product’s **Specification** to see current work, **Run limits** and **Work details**. A subscription wait shows when Provost will retry. To end one attempt, open the Run and choose **Stop Run**. Its unfinished work remains eligible.

Choose **Delivery** on the Product and open a stage for its evidence. In the terminal, use the key beside each summary.

| Summary | Key | What you can see |
| --- | --- | --- |
| **Working** | **w** | Active Features and their Runs, local checkouts, uncommitted files, unmerged branches and commits saved from parked Runs. A Feature shared by two Runs counts once. |
| **Main** | **m** | The working branch, recent commits, differences from the base branch, whether the tested commit can advance `main` and what is holding it back. |
| **DEV** | **v** | The version DEV reported and how far it trails the working branch, when known. Press **d** in the terminal to open DEV. |
| **Production** | **o** | The intended and observed versions at each destination, whether the service is healthy and when it was checked. |

When you bring in a repository, Provost usually works on a separate branch. Your original checkout can stay unchanged while agents work. The **provost** branch holds the Product record and specifications. **Last seen** means the branch comparison uses an earlier observation. The HUD checks again while the Product menu or a delivery detail screen is open.

**Plan before starting.** Choose **Start paused** in a Product planning form or when creating an Outcome, Release or Feature. Open **Specification** on the Product or record to pause or start work. In the terminal use **u** or **r**. A Feature waits while it, its Release, its Outcome or its Product is paused. Starting a parent preserves pauses you applied below it. A shared Run pauses together if it is already working on a held Feature. You can keep editing or ask the Provost Agent for help.

**Where versions go.** Open **Delivery → Delivery settings**. In the terminal press **d** from Settings or Production. The default Production destination follows verified `main`. Use **Add destination** or use **Ctrl+K** and choose **Requests** to describe which destinations to configure. For example, “Keep Production on verified main and add a West region.” The Agent checks the existing settings, saves the requested changes and reports back. Asking a question leaves settings alone. Use **take it back** under the reply to undo the changes while they are still the latest ones. If another update or status check has intervened, edit the destination directly. Saving settings does not deploy anything. Pin a full commit to keep a customer on an earlier version. Read [Delivery](../../RUNBOOK.md#delivery) for service checks and automatic Git updates.

Open a Release to see what is keeping it open. Provost marks it met automatically when the work and checks pass on the main line, including acceptance for linked Outcomes. An unread change or a separate variation can wait. Meeting a Release does not publish it. If you reopen one, Provost waits for fresh evidence.

If a Feature stalls, open its **Specification** and check **Progress** in Chrome or **Attempts → Progress** in the terminal. Compare the latest report with the best result the agent recorded and check the next step. **Tasks** shows the investigation assigned to the coordinating agent. **Needs You** is for decisions that require you. See [When work keeps repeating](../../RUNBOOK.md#when-work-keeps-repeating).

**Attempts** counts each time a Run takes a Feature for a new pass. A restart that resumes the same pass counts once. Active and interrupted attempts count too. In Feature lists and **Working**, select **24h**, **7d** (default) or **30d** and sort by Attempts. In the terminal use **w** to change the window and **s** to cycle through highest first, lowest first and the original order.

See **Attempts** in a Feature’s **Specification** for its Run history. Compare the approaches, evidence and gaps reported on each pass alongside Tasks remaining. Open a review to see why the coordinator continued, changed approach or asked for a decision. A dash means that figure is unavailable. A claimed landing awaits confirmation. Repeated attempts can be productive. If the coordinator needs a decision, **Needs you** shows the count and the open Tasks at review time.

**Activity** shows what changed. Select an entry to inspect the details. **Runs** shows one short update per Run. Open a Run for the full report and the Features it covered.

| Run state | What it means |
| --- | --- |
| Waiting | Provost will start or retry when it can. A subscription reset is one example. |
| Running | The session is underway. Look in Latest update for warnings about silence or an unreachable machine. |
| Paused | A pause, budget, spending limit or due date is holding work. Resume the Product or adjust the limit to continue. |
| Finished | The Run completed its job. A coordinator can finish a turn while Features are still in progress. |
| Stopped | Work ended early or the session was closed. Open the Run to see why. |
| Failed | The Run could not start, crashed, lost its machine or ended without a required result. Open the Run to see what happened. |

### Settings

Open **Provost settings → Agent profiles**. Choose **Make system default** beside a saved profile to use it for Sources, conversations outside a Product and new Products. Existing Products keep their settings.

Press **Ctrl+K** and choose **Requests** to ask about the available profiles or describe the change you want. Review the name and executable command, then choose **Save**. You can also fill in both fields yourself. Choose the saved profile when you start a Product or bring in a repository. For an existing Product, choose **Specification → Product settings → Agent profiles** in Chrome or **Configure → Agent profiles** in the terminal. The new command applies to new sessions. Payment stays separate. See [Agent profiles](../../RUNBOOK.md#agent-profiles) for examples.

The settings cog also leads to **Machines**, **Tokens**, **Provost on GitHub** and **Sign out**. Choose **Provost settings → Shutdown** in Chrome or search for **Shutdown** with **Ctrl+K** in the terminal. Confirm to end Runs. Each Product stays stopped until you resume it. DEV hosting may still incur costs.

In the optional planning forms under **Start with a plan**, **Load spec** reads a text or Markdown file into the draft. **Plan with Agent** starts a planning run and opens the proposed plan for review. Planning can consume subscription usage or API credits. Implementation and chat stay on hold until you resume the Product.

### In the terminal

In the terminal, select a Product with **Up** or **Down** and **Enter**. Open a record, choose **Specification** or another view, or select **Start agent session**. Press **Ctrl+]** to return to the rail. For Provost settings, select the gear on the Product list.

![Catppuccin Mocha with the Feature specification focused beside Velocity and Open sessions in the left rail](../readme/workspace-terminal.png)

The highlighted tab or rail row shows where your keystrokes go. The **▸** marks the selected menu item. In a split, the mouse wheel scrolls the session under the pointer without changing keyboard focus.

Use **[** and **]** to switch tabs. Search **Ctrl+K** for **Split right**, **Split below** or **Focus other group**. Small windows show one group at a time. **F4** previews themes, **F5** expands the menu and **F6** expands the terminal. **F7** widens the rail and **F8** narrows it. See the [full list of terminal controls](../../RUNBOOK.md#in-a-terminal-and-from-a-phone).

In Needs you, press **f** to filter, **s** to sort and **Enter** to open a request.

---

## Earlier design study

The walkthrough and screenshots below document an earlier prototype. Its side panel, **Menu** button and terminal shortcuts differ from the current HUD. For today's controls, see [Using the HUD](#using-the-hud).

The [design review](review.md) explains the choices behind this prototype. The [screen audit](audit.md) covers the [preceding walkthrough](https://github.com/buwilliams/provost/blob/b23e6ce/docs/hud/preview.html).

### Try the browser prototype

Open [preview.html](preview.html) locally in Chrome. On GitHub, use **Download raw file** first. The single file works offline without starting Provost.

The white strip is for reviewing the design. Its list has **118 numbered destinations**, down from 258. This counts sample records separately. It excludes in-page actions like opening a Markdown editor or reading a Run log. Use **←** and **→** to step through them, or navigate normally using the HUD. The situation picker changes the sample evidence. The browser address keeps the selected screen. The separate terminal study covers the main return-to-work paths.

| To explore | Start here |
|---|---|
| A new installation | Choose **Welcome** in the numbered list, then choose an agent and create or bring in a Product. |
| A missed goal | Open **Outcomes** → **Share a book** → **Find a friend** → **Match the recipient by name** → **RUN-018**. Read the package, commands and log. |
| A question that can wait | Choose **Needs you · 3 examples**, open **Needs you** and open **ASK-003**. |
| Comparing approaches | Open **Releases** → **Environments** → **Compare variations** → **Open variation**. Inspect the separate DEV and selection steps. |
| Settings and records | Open **Settings** for budgets, limits and work controls. Open **Activity** for a timeline of changes and decisions. |
| Installation controls | Use **Menu** for sessions, machines, access tokens and sign-out. Each destination opens as a screen. |
| Exceptional states | Switch **Owner** to **Read only** or **Offline** on the page you are inspecting. Choose **Missing** for a lost address. |

The records are fictional. Local edits, drafts, assignments and pause state reset on reload. The browser remembers the panel width and visibility. Agent replies, external evidence, creation forms, deployments and administrative confirmations are illustrative. Nothing contacts a kernel, runs agents or spends money. Use sample text only.

### Try the changes without the Agent

Hide the Agent using the panel icon beside Menu. Both of these paths still work.

1. **Revise a goal.** Open the sharing Outcome and choose **Edit Markdown**. Change both occurrences of 60 to 45. Review the diff and save. The preview treats a revised goal as having no current test result. The old observation still reads 75 seconds against the original 60-second goal. Reopen the Outcome to see the same revision. To test a stale draft, choose **Simulate concurrent edit** while editing.
2. **Move unfinished work.** Open **Features → Cache notes → Record actions → Move Feature**. Change only Release to Release 3 and apply. The Outcome stays Offline notes. Release 2 shows nine of eleven Features complete and the forecast changes to pending. Open the Task and use **Record actions → Change Features** to associate it with a second Feature.

![The sharing specification and its changes before saving](editor.png)

Each specification has a single editor. A record without a Markdown file shows its short description and **Start specification**. Record actions handle structural changes. Finished Features keep their assignments. To see a parked Feature, open **Reconnect**.

### You can step away at any time

The owner should never have to consult the HUD before closing it. Work continues within agreed limits. When a decision is needed, Provost saves progress and pauses the affected work. Independent work can continue. Silence grants no new authority.

Show what is running, what is waiting and what will restart automatically. A subscription reset has a retry time. An unknown API rate leaves paid work paused. A question stays in **Needs you** until the owner returns. Cost and limits still show spending, uncertainty and remaining room.

In the live HUD, the Product Overview shows the immediate status. **Runs → Work details** carries the detail. You can leave without visiting either screen.

### One Product

![Lantern showing Product progress, performance and the Needs you section](browser.png)

**Overview** opens first. When requests are open, a summary below the banner shows how many hold up work and how many can wait. **Review** opens the **Needs you** tab. Its count follows you across the Product. Select **Subscription wait** to see Overview with no requests. Open **Runs** for current activity, including checks the agent can retry without you. Subscription waits also appear under **Cost and limits**. Use **Copy summary** to share the figures from Overview. **Activity** includes decisions and the Product interpretation.

Lantern has achieved **2 of 4 Outcomes**, completed **9 of 12 Features** and met **1 of 3 Releases**. Select any count to open its list. Moving a Feature between Releases changes the scope of the estimate while leaving Product totals intact.

Open **Outcomes** to compare each goal with its latest check. Both sharing Features passed, yet the reader took 75 seconds to share a book against a goal of under a minute. Follow sharing to either Feature or the shared Run report.

Open [RUN-018](preview.html#RUN-018) or [OUT-001](preview.html#Sharing) and choose **Decide guest access**. Answer once, then revisit both records. The answer appears in Activity. The original 75-second check stays unchanged. Deferring leaves sharing paused.

Open [Cost and limits](preview.html#Cost%20and%20limits) and switch between **Subscription wait** and **API cost unknown**. A temporary subscription hold retries automatically. An unknown API rate requires input. Recorded bills, remaining budgets and Run limits share this screen.

### Responding to requests

Open [Overview](preview.html#Product) locally and select **Review (3)** or go straight to [Needs you](preview.html#Needs%20you~requests). The Products screen also opens this tab when you select the Needs you count. The first question holds up sharing. The others can wait. Open a row to respond. **For later**, **Dismissed** and **Answered** start collapsed and appear when they have items. In the terminal study, press **1** to open the list.

![Three requests sorted by impact, with filters for impact and scope](needs.png)

- **ASK-001** asks whether guests can share a book. Choose **Require sign-in** or write your own answer and select **Send answer**.
- **ASK-002** asks for the due date of REL-003. Save the date and look in Releases to see it there.
- **ASK-003** asks which notes to keep offline. Try **Later** to keep the request for review or **Dismiss** to remove it without answering. **Bring it back** reopens either one.

Only open requests count. Answered requests show your response. **Reset examples** clears the sample responses and restores all three. These controls simulate the response locally. They never contact an agent.

### Finding work

Needs you, Outcomes, Releases, Features, Tasks and Runs show their keys in the first column. Select a heading to sort, then select it again to reverse the order. Needs you puts requests that hold work first. Runs starts with the newest key. The other tables start in numeric key order. Lists remember their sort and filters while the tab stays open. Select anywhere on a row to open the record.

Select a filter to browse options or type a key or name. Use the arrow keys and Enter to choose. Escape cancels. Features filters by Release and Outcome, Needs you by impact and scope, and Runs by state and Feature. Both filters apply together. Filtering and sorting happen before pagination. Previous and Next appear only above 25 rows.

![Features with keys, sortable columns, the Tasks switch and Add Feature](features.png)

The Outcomes table shows completed Features, the latest observation and the result. **Missed** means a check failed. **Unverified** means evidence is missing or incomplete. **Features incomplete** means acceptance passed but at least one active Feature remains unfinished. Open an Outcome to see the observation behind its test.

Pace counts time from launch to landing, excluding owner waits and system downtime. A pause that overlaps an interruption counts once as waiting on you. On older records, downtime may be estimated from the last recorded activity before a restart.

The Releases table uses Open, Met and Dropped. The sample keeps the two completed Features from REL-001 as a historical count. Deployment is tracked separately. Feature status uses Planned, Building, Done, Parked and Dropped.

Collection controls sit beside the heading. Switch between **Features** and **Tasks** there. On a record, open **Record actions** in the same place. Controls for editing Markdown and reviewing checks stay with their content. Form actions sit at the bottom right.

| Where to go | What you’ll find |
|---|---|
| Product → Runs | Reports of agent work, including checks, commands and logs. |
| Provost Agent | Use your selected coding agent to investigate records, run commands or work on Provost itself. |
| Provost Agent | The conversation about the current view. Ask a question or redirect work. |

### Moving around

Try **Features → Find a friend**. The main pane changes in place. The tabs and Agent stay put. Select a breadcrumb to go up, or open its arrow to jump sideways. In the picture, the Features menu takes you straight to Send a book. Copy the address, reload or use Back to revisit a record. The standalone study uses URL fragments. A live version would keep the existing HUD addresses.

![Jump between Features using the breadcrumb menu while the Agent stays in place](navigation.png)

This version tries removing the zoom rail. Tabs take you to a collection, breadcrumbs show the path and menus let you jump. A Task still has an address under its Feature. Only Overview shows the Product heading and Show on DEV. The tradeoff is that the full hierarchy is no longer on screen. Test whether someone new can find a Task and get back to the Product.

Open **Product vision** on Overview, **Your spec** and **The study** on the sharing Outcome, and **The way of working** in Settings. Each Release and Feature keeps its own specification. Use **Record actions → Add document** to start a document in context. The header **Menu** drops down beneath its button. Press Escape or click outside to close it. **Menu → Provost guide** opens the public README for help using Provost.

**Provost Agent** automatically selects the current view. On Products, you can ask about all Products. Open Lantern → Features → Find a friend and the context follows you from the Product to its Features list to that specific Feature. The same applies to documents, metrics, breadcrumb jumps, direct links and Back.

Select a sample request in the Agent and press **Send**. The offline examples use scripted replies. Other wording may be unsupported. Try these in the browser or open Talk in the terminal study.

| Where | Try | What happens |
|---|---|---|
| Overview | What changed? | Read a summary or open Activity. |
| Overview | Pause new work on Lantern | The preview pauses new work. Send the resume example to undo it. |
| Needs you | Require sign-in for sharing | The Agent offers a confirmation button. Only confirming changes the pending count. |
| Features | Show only sharing Features | The Outcome filter changes to OUT-001. |
| Find a friend | Delete this Feature | The Agent points to the owner’s deletion screen. Nothing is removed. |

Use **About** to override the selection for this view. Moving to a different view restores automatic selection. Each context keeps its own unsent draft until reload. Asking about all Products grants no authority to change them.

The compact input grows as you type. Enter sends and Shift+Enter adds a line. The microphone sits beside Send. The conversation grows upward from the composer. Use the panel icon beside Menu to hide or show the Agent. Drag the divider or focus it and use the arrow keys. Double-click to reset. The browser remembers the size and visibility when local storage is available. On narrow screens the panel moves below the work.

### Show on DEV

Select **Show on DEV** beside Lantern or press **d** in the terminal study. A new tab opens with the Provost Agent over a sample library. Choose **Point to an element**, then select the search field or Share book. The Agent’s About control follows your selection. Fold the overlay to use the library. The example runs locally and never contacts a DEV server.

![Provost Agent over Lantern with the recipient field selected](dev.png)

### All Products

![Products with a next step on each active Product, comparable metrics and a second Product with no readings](products.png)

[Quill](preview.html#Quill) is an existing Product with no planned work. Open **Add Outcome** to describe its first goal. [New Product](preview.html#New) starts a separate draft. For [Bring in a Product](preview.html#Bring), include the repository path or URL in your notes.

Write a description, paste text or use **Load spec** to read a local text or Markdown file. **Plan with Agent** uses the existing conversation. Scripted questions skip some details already in your notes. Answers join the draft. **See proposed plan** shows a suggested next step, open questions and the original words. **Set details manually** lets you specify constraints. Review the proposed plan before continuing to Lantern’s fictional example. The same drafting controls appear when adding work, documents, evidence and variations.

The Product column shows the purpose and overall progress. Lantern has achieved two of its four Outcomes. Open Lantern → Outcomes to compare the sharing goal with its timed check. Filter **Activity** by who acted, type or related record. Opening an entry leaves the check result and request count untouched.

The prototype predates the current work controls. See [Using the HUD](#using-the-hud) for the live controls in both interfaces.

Select the Product column to open the Product. Velocity, Pace, Estimate and Needs you each open their own detail for that Product. Keep the owner’s order and the same four readings for each Product. Keep the next step on the Product it belongs to. Leave missing readings blank with a dash. A Product with no work has no measured velocity.

### Terminal

![Terminal at 80 columns by 24 lines](terminal.png)

At 45×20, shorten the labels and drop the charts first. Keep the progress counts, readings and next action. Press **f** for the Product vision. Try **Esc** for Products, **2** for Lantern, **5** for Runs and **6** for metric details.

![Compact terminal with three progress counts and three readings](compact.png)

### What gets simpler

| Keep visible | Change | Where the detail goes |
|---|---|---|
| Velocity, Pace, Estimate | Keep the request summary on Overview and the queue in Needs you | Select a reading for its history, inputs or action list. Terminal keys 6 and 1 stay. |
| Product purpose and progress | Summarize Outcomes, Features and Releases | Open the Outcome for checks and individual Features. Keep the shared account on the Run. |
| Decisions and interruptions | Keep routine activity in Runs | Activity and Runs keep history, sessions and logs. Show every urgent warning even when several apply. |
| Breadcrumbs, tabs and conversation | Replace the zoom rail with direct jumps | Retain the full contract hierarchy, scoped files, voice and session access. |
| Work and cost controls | Use Overview to pause, resume or review a limit | Runs holds Work details. Settings holds costs. Overview opens DEV. |

The terminal study proposed **Tab** to give direction, **c** for a coding session and **d** for DEV. In the current HUD, press **Ctrl+]** for the agent.

### Questions for further evaluation

- **Evidence.** Both views should use the same kernel records. Keep agent explanations attributed. When the contract has only check text or counts, show those. Never infer a numeric target or a pass from a Run summary. Mark stale records and unknown costs. Opening the HUD should require no agent call.
- **Scale.** This example has four Outcomes. Try forty. Keep blocked, missed and unverified results discoverable with counts and a route to the full list. Test long names, multiple holds and a changed goal with older evidence. Never carry a pass over to a changed goal without support.
- **Comprehension.** Compare against the released HUD with matched examples in alternating order. Before any click, ask what the owner wanted, what happened, what happens next and whether they need to act. Time correct answers and count wrong answers, prompts and missed warnings. The [owner research](../../jobs.md#1-the-owners-jobs) makes this worth testing. It doesn’t establish that this design wins.
- **Control.** Test the progress counts first and removal of duplicate tabs separately. Ask people to find the failed check, correct one Feature, inspect spending and stop only the affected work. Keep the existing route if removing it increases wrong turns or scope errors.

This is a design study. The browser interactions were checked in Chrome. No user comparison has been run.
