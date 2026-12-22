# The Product workspace

**Design proposal** · [Try the interactive study in Chrome](product-workspace.html) · [Desktop](product-workspace-start.png) · [Phone](product-workspace-start-mobile.png) · [Current HUD guide](README.md)

Choose a **Product, Outcome, Release or Feature** in the rail to work with its agent. With **Linked** on, the workspace shows the attached terminal for that record and Variation, or offers **Start agent session**. Choose **Specification**, **Sources**, **Activity** or **Runs** when you want that view in a tab. **Ctrl+K** offers the same destinations and actions.

Provost opens with **Products** expanded and no tabs open. Each Product shows its Velocity and Pace. Choose **Start agent session** to open the Provost Agent terminal without choosing a Product first. On a phone the button sits below the rail. From here **Ctrl+K** searches across all Products and identifies the Product for each match.

![Opening Provost with the Product list, Velocity, Pace and Start agent session visible together.](product-workspace-start.png)

## A walk through Ratio PAS

![The same Feature in two Variations. Each pane has one tab strip and a breadcrumb. The rail follows the focused copy.](product-workspace.png)

To try this comparison, choose **Ratio PAS ›**, **Features ›**, then **Quote a policy**. Open **Variations** in the rail and choose **Compare** on **Conversational quoting**. Select either document and watch the rail follow it.

1. Choose **Ratio PAS ›**. You can start a Product session here. Choose **Features ›** and **Quote a policy** to open the Feature’s attached terminal in an **FEA-1** tab. Neither selection opens a document or starts work.
2. Choose **Specification** in the rail. Scroll down to **Tasks** and **Verification**. Choose **Validate limits** to open that Task in its own tab. Choose **Sources** in the rail to see the Task’s Sources. Select the Feature tab again to return to your place.
3. Choose **Variations** in the rail. In its tab, select **Create Variation**, name the copy and choose **Create and switch**. The form identifies which saved Contract will be copied. You return to the same Feature in the new copy.
4. Choose **Specification**, edit the Markdown and save it. Open **Variations** again and choose **Compare** on **main**. You can see both copies side by side. A change to one stays in that copy.
5. Select **Velocity** from either side. The same Product budget includes work on both approaches. **Pace** also covers both. Choose **Switch** in Variations to return to another workspace with its own tabs and drafts.

The study runs locally with invented records and measures. Its simulated terminal echoes input like Provost’s stand-in agent. No commands run and no input leaves the browser. Import, shutdown and sign out are simulations. Only the explicit GitHub link leaves the study. Reloading resets the example work. When storage is available the browser remembers the theme and rail width. The following rules describe the proposal, including behavior that needs kernel support.

## Start an agent session in context

Choose **Start agent session** in the left rail to open a terminal for the level you’re browsing. **Ctrl+K** offers the same command and names its target. Both follow the rail even when another tab is active or the agent is **Unlinked**. The terminal opens in the focused pane and the rail stays where you were.

| In the left rail | Context for the session |
| --- | --- |
| Top-level Products list or Settings menu | Provost |
| Product or its list of Outcomes, Releases or Features | The Product in the selected Variation |
| Selected Outcome, Release, Feature or Task | That record in the selected Variation |

For example, at **Ratio PAS › Features**, **Start agent session** targets the Product. Select **Quote a policy** and the action moves under the Feature name, above **Specification**. It now targets **FEA-1**. Open a Task from the Feature’s specification to work at the Task level. Browsing alone never starts a session.

With **Linked** on, selecting a record brings its attached terminal into focus and preserves any unsent input. The rail action remains available to start another session. Existing tabs and drafts stay available.

![The attached FEA-1 terminal is open. Start agent session appears under Quote a policy in the rail.](product-workspace-attached.png)

When there is no attached session, the workspace names the target above **Start agent session**. For example, switch **Quote a policy** to **Conversational quoting**. This copy has no session yet. Browsing here leaves the agent on main untouched.

![The same Feature in Conversational quoting, ready to start a session without opening any tabs.](product-workspace-context.png)

The session breadcrumb shows what the agent is working on. Switching tabs, navigating the rail or changing Variations keeps the session bound to that target.

Some tabs offer **Start agent session for this view** in the breadcrumb and Ctrl+K. Delivery and decisions include the specific view or question. Velocity, Pace and Variations cover the whole Product across all copies. Settings pages include the selected page in the Provost session.

![The first tab is the agent terminal. The breadcrumb includes the Product, Variation and Feature.](product-workspace-context-session.png)

Use the [existing HUD session flow](../../RUNBOOK.md#using-the-provost-agent) for every launch. The selected coding agent supplies its own prompt and tools. The browser attaches the existing `AgentTerminal` to the session returned by `session/open`. Type directly in the terminal. Enter submits, and Shift+Enter adds a line where supported. A fresh launch can reuse an untouched prompt for the same context. Once someone has typed into a session, leave that input with its agent. Use **Open Sessions** to go back to it.

## One rail

The header holds the Provost logo, **Ctrl+K** and **Hide rail**. The logo returns to the Product list. When the rail is hidden, **Show rail** appears at the top left of the workspace. The footer holds the agent link control and the theme selector.

Drag the divider to resize the rail. With the divider focused, use the arrow keys to adjust the width or Home and End to reach the limits. Double-click or press Enter to restore the default width. Hiding, showing and resizing the rail preserve tabs and drafts. Phones switch between navigation and the workspace.

| Section, top to bottom | On opening Provost | Contents |
| --- | --- | --- |
| Products | Open at the top-level list | The settings cog sits beside the section toggle. Each Product lists its Velocity and Pace beneath its name. |
| Needs You | Collapsed, pending count visible | Decisions, approvals and blockers across Products and Variations. |
| Open Sessions | Collapsed, session count visible | Attached sessions across Products and Variations. |

Each section scrolls and collapses independently. Keep the shading, label and toggle position consistent. A boxed minus collapses a section and a boxed plus expands it. Reserve **›** for navigating deeper and **‹** for going back. Needs You takes only the space it needs up to about a third of the rail. Products and Open Sessions share the remaining space equally when both are open. On short terminals preserve enough rows for a usable menu.

![The Product list and a session in Walnut. The breadcrumb identifies the session’s Feature while the rail shows all Products.](product-workspace-session.png)

| In a Product | Selecting it |
| --- | --- |
| Velocity · Pace | Open the Product measure. Time, **budget and cost**, scope and quality belong to Velocity. Loop time and convergence belong to Pace. |
| Variations | Open one Product tab for all copies. Show the selected name on the rail row only when it differs from main. |
| Start agent session | Open a terminal for the current rail level in the selected Variation. |
| Outcomes › · Releases › · Features › | Show the list in the rail. Selecting a record shows its menu and its agent session or start action. Back returns to the list. |
| Specification · Sources · Activity · Runs | Open or focus a tab for the record named above these entries. Keep this order at every level. |
| Delivery | Open build evidence, environments and deployment controls. |

### Needs You

Open a question in its own tab to see what depends on the answer. The breadcrumb identifies the Product, Variation and record. Work that is waiting for an answer comes first. A ready agent or an unread reply alone never adds a decision.

Answer in your own words or keep a suggested default. **Later** saves the question and draft for another time. **Dismiss** sets the question aside without answering it. Both leave the pending list and can be reopened from **Settings → Needs you**. Decisions stay with the copy where they arose.

![A question holding up work opens in a tab. The three rail sections are expanded.](product-workspace-decision.png)

### Open Sessions

When the last tab closes, the workspace shows an attached session for the linked record if one exists. Otherwise it offers **Start agent session** and identifies the target. At the Product list the target is Provost itself. Opening Provost or closing a tab never starts work.

List live, attached sessions across Products and Variations. Keep Product names, non-main names, status and the separate unread count. Search includes saved and detached sessions. Closing a session tab detaches it without stopping its agent. Browsing, comparing, resizing or restoring tabs never starts or resumes work.

### Provost settings

The cog in the Products heading opens installation-wide navigation, even when Products is collapsed. **Products** here opens a summary across Products. **Needs you** shows the pending overview and earlier decisions. The other entries cover creating and bringing in a Product, uploads, Agent Runs, agent profiles, machines, tokens, shutdown, the GitHub repository and sign out. Ctrl+K offers the same commands.

![The settings menu and the Products summary.](product-workspace-settings.png)

## One tab strip per pane

The first tab opens a compact tab strip in its pane. Closing the last tab hides the strip and split controls. Content fills the pane without an outer margin. The breadcrumb identifies the Product, record and applicable Variation. During a comparison, each breadcrumb names its copy.

Each tab has one icon and one line of text. For a numbered record, the label is its ID alone, such as **OUT-1**, **REL-1**, **FEA-1** or **TSK-1**. The icon identifies the view. A dot marks unsaved changes. Product and settings tabs use short destination names such as **Specification**, **Velocity** or **Agent profiles**.

![Five OUT-1 tabs use different icons for the terminal, Specification, Sources, Activity and Runs. FEA-1 has separate terminal and specification tabs.](product-workspace-tabs.png)

Hover over a tab to see its full name, view, Product and Variation. Screen readers and close controls use the same description. The rail and page headings keep the descriptive names.

Choose **Specification** to read the record as one continuous page. Its editable specification comes first, followed by supporting work under plain headings. Select a Task in its Feature to open or focus the Task tab. Returning to the Feature’s specification tab restores the reading position and any draft.

**Sources**, **Activity** and **Runs** open in the same top strip from the rail. The selected tab sets the rail’s record and Variation. Use the same rail entries for a Product, Outcome, Release, Feature or Task.

Activity answers what changed and why. Runs show periods of agent work, including what an agent received, did and reported. A conversation can span several Runs. **View Runs** filters to that session.

| Record | Also available in its tab |
| --- | --- |
| Product | Work state and Product settings |
| Outcome | Intent, acceptance, evidence and contributing Features |
| Release | Dates, included Features and readiness |
| Feature | Tasks, progress, verification and attempts |
| Task | Requirements, result and related Features |

There is no Product-level Tasks list. A shared Task opens the same record from each Feature. Operational jobs without a Feature remain accessible from the work or delivery action that created them and through search.

Remove **Manage Product** and the overflow menus. Move Product vision to Specification and working documents to Sources. Put estimates and reports with the measure they explain, work controls with the Variation they affect, and sorting and filtering with the list. Keep consequential confirmations beside the action they protect.

### Working side by side

- A tab belongs to a Product, stable Variation identity, record and view, or to a specific session. Product measures and the Variations tab belong to the whole Product. Opening the same destination again focuses it. Selecting another Variation restores its tabs and the corresponding record where possible. Explain a missing record and open the Product instead.
- **Split right** or **Split below** creates a group. Drag tabs to reorder them or move them between groups. Ctrl+K offers the same actions. Closing the last tab in a group returns the space to the other group. Preserve scroll, navigation history and drafts. Confirm before discarding unsaved edits.
- **Compare** opens the corresponding record in the other group. Label the scopes explicitly during comparison. Focus determines the rail context. Save, file drops and new sessions use the visibly identified target. Keep pending drafts, uploads and live sessions bound to their original identities even if main changes.
- **Linked** follows the focused record and its existing agent. **Unlinked** keeps the page and session independent. **Go to session record** reveals the record’s menu in the rail while keeping the terminal open. When a session is pinned in a split, leave it in place. Never redirect typing to another agent.
- On a phone, show one group at a time with a group selector. Keep both groups when returning to a wider screen. In the terminal keep Ctrl+K for search and split commands, F3 for live agents, F9 for linking and F10 for jumping. When space is tight switch between groups without losing them.

## Only Products have Variations

Every Product has exactly one **main**. It is a role held by a Variation, independent of its permanent identity. The **Variations** row stays in one place below the Product measures throughout the rail. On main the row has no extra label. Switching restores the selected copy’s workspace. Focusing a pane during comparison updates the rail without changing either document.

The **Variations** tab lists saved copies with their work state and differences from the selected copy. Create, switch, compare, pause, resume, make main and delete all happen here. Show the creation form and confirmations in place. **Switch** selects the working copy. **Make main** assigns the default role. Keep the two decisions independent.

![The Variations tab in Pine. Conversational quoting is selected and main is available for comparison.](product-workspace-variations.png)

A new Variation starts with an independent snapshot of the selected Product Variation's saved specifications, relationships, available Sources and starting implementation. It can change any part of the Product. Later edits stay with their own copy. A Build is the implementation agents produce against those specifications. A saved revision can lead to a new Build within the same Variation. There is no automatic combination of alternative specs.

Enabled Variations are eligible for agent work under the existing work controls and shared limits. Agents decide what to reuse, change and verify. Preview effects on paid work before enabling. Switching is a read. **Make main** previews missing changes, affected work, other Variations, running agents and DEV consequences. Confirm against a fresh preview. Preserve the prior main for recovery. Delivery to Git main, DEV and Production has its own controls.

### One set of measures

The rail and the Product list use the same Product values. Switching Variations changes neither figure. Record costs once at their source, including experiments and applicable DEV costs. Creation, promotion, pausing and deletion never reset the Product's budget or erase spending or pass history.

**Proposed counting rule.** Use the accepted Product scope for delivery credit. Copying a Feature earns no additional credit. Include actual work across Variations once, excluding inherited copies of history. For Pace, compare successive passes on the same Feature within the same Variation before summarizing across the Product. Show the underlying passes and spending by Variation for diagnosis. The definition of accepted scope when two alternatives diverge needs confirmation before changing the metric calculation.

## One specification per record

Render Markdown as a readable document. **Edit** opens the Markdown in place. Save checks the revision and shows conflicts without losing the draft. A missing specification can be started from that record. Preserve the author's words, document history and links to evidence.

Within each Product Variation, use `spec.md` at the Product root and `outcomes/OUT-1/spec.md`, `releases/REL-1/spec.md`, `features/FEA-1/spec.md` and `tasks/TSK-1/spec.md` for individual records. A shared Task has one file. Build agent packages from the selected Variation and record revision, including the relevant higher-level references. Opening an old Run shows what the agent received then.

**One-time migration, with no legacy runtime paths.** Inventory every existing Product and line. Preserve stable identities, Sources, historical Runs, costs and references. Convert existing scoped alternatives into full Product Variations and account for outstanding landing or undo work before cutover. Move Product `vision.md` and existing record documents into the new structure. Seed Task specs from Task text. If a discovery `spec.md` and `vision.md` differ, preserve both histories and reconcile the contents before replacing either. Verify every record, revision, relationship and package destination before switching readers and writers together. Remove legacy names and entity-level Variation commands from the kernel, agents, API, CLI and both HUDs. Keep historical evidence intact.

## Acceptance checks

- Start with no tabs and no Product selected. Show the Product list, each Product’s Velocity and Pace, and **Start agent session** together on desktop and phone. Opening Provost leaves the session count unchanged.
- Close the last tab. A matching attached session appears in place or the workspace offers **Start agent session**. No replacement tab opens.
- Select a Product, Outcome, Release and Feature in turn. Each shows its matching agent or the scoped start action. Browsing creates no sessions or document tabs. Select each of the four views explicitly and check that Ctrl+K targets the same record.
- From a fresh workspace choose **Ratio PAS › Features › Quote a policy**. Verify one active **FEA-1** terminal tab and an unchanged session count. Type without submitting, visit **Issue a policy**, then return to **Quote a policy**. The same **FEA-1** tab regains focus with the input intact.
- Unlink a terminal with unsent input. Browse to another Product’s Features list and start an agent from the rail. Verify the new session belongs to that Product and Variation and the list stays open. Select a Feature and use Ctrl+K to start a session for it. Return to the original terminal and verify its input is intact.
- Start a session in each pane, once with the start button and once with Ctrl+K. Verify the terminal, session list and breadcrumb identify the right copy. Type in each terminal, detach and reconnect. Input and scrollback stay with their own session.
- The rail lists all Products independently of the active workspace tab. The heading stays in place when toggled, and the cog and Ctrl+K both open Provost settings.
- Needs You stays above Open Sessions. Counts remain visible when collapsed. Switching Products, Variations and sessions preserves pending questions and drafts.
- Resize, hide and restore the rail. The chosen width returns and all three sections keep their current state.
- The rail is the visible route to each destination. Ctrl+K offers the same commands. Variations opens from the rail even on main and requires no modal dialogs.
- Each tab has a breadcrumb, including an unlinked session whose Product differs from the rail. Changing the theme preserves open work.
- Open several views of one Outcome. Each tab shows only **OUT-1** beside its view icon. Verify the full descriptions distinguish the views and copies, including after reordering or splitting. An unsaved edit keeps the same label.
- Each pane with open tabs has exactly one tab strip. A Feature’s **Specification** tab includes Tasks and verification on the same page. Opening a Task or scoped Activity keeps that tab available.
- Boxed plus and minus change only section visibility. Forward and back chevrons change the navigation level.
- An ordinary Product opens with no extra Variation navigation. Creating a copy from an alternate copies that alternate's whole saved Contract. Editing a Task in the copy leaves its source intact.
- Identical record numbers in two copies open independent editors. Switching or promoting while a draft is open cannot redirect a save. Deleting an open target never silently routes an edit to main.
- Two panes can show a Feature and an agent, or two versions of a Feature. Reordering, restoring and closing panes preserves the remaining tabs, drafts and session identities.
- Opening a session from another Product works in both linking modes. Opening a saved Run, navigating lists and comparing copies generate no work requests.
- Across creation, promotion and deletion, the same Product ledger remains in force. A copied pass, charge or completed Feature never counts twice. Verify with both HUDs and the agent package for the selected copy.
