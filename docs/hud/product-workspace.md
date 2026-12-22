# The Product workspace

**Design proposal** · [Try the interactive study in Chrome](product-workspace.html) · [Current HUD guide](README.md)

The rail answers **Where do I want to go?** A tab holds what I am reading, changing or discussing. The Product owns the measures. Each Variation holds a complete Contract and the work that realizes it.

![Two versions of the same Ratio PAS Feature side by side. The rail shows the selected Product Variation and one pair of Product measures.](product-workspace.png)

For a quick comparison in the study, choose **Features → Quote a policy**. Open **•••** beside Ratio PAS, choose **Compare Variations**, then **Compare** under Conversational quoting.

## A walk through Ratio PAS

1. Select **Ratio PAS**. Its Product tab opens on **Specification**. The upper rail shows Velocity and Pace, then the Product menu. There is no Variation row on main.
2. Choose **Features ›**. Open **Quote a policy**, then **Issue a policy**. The rail stays on the same list with the same scroll position. Both Features have tabs. Open Tasks inside the first Feature to read a Task and its specification.
3. In the Product menu beside **Ratio PAS**, choose **Create Variation**. Give it a name. The confirmation names the source and makes clear that this copies the whole saved Contract. Return to the same Feature inside the new Variation. The name now appears below Ratio PAS.
4. Edit the quoting specification in Markdown. Save it, then choose **Compare with main**. Read the same Feature in two panes. Either pane can also hold an agent session. Each tab keeps its own destination. No edit crosses between copies.
5. Select **Velocity** from either side. The same Product budget includes work on both approaches. **Pace** also covers both. Close the comparison and return to main. The Variation row disappears.

The study uses invented records and measures. It runs locally, simulates work and discards changes on reload. It makes no requests. The following rules describe the proposed product, including behavior that needs kernel support.

## One rail

Keep the Provost logo, Ctrl+K and Expand in the header. The logo returns to the Product list without closing tabs or changing the agent. **Provost ›** opens installation navigation. The Product list keeps its Velocity and Pace columns.

Products and Open sessions share the usable rail equally. Each scrolls and collapses independently. On short terminals preserve enough rows for a usable menu. A chevron opens another list. A destination opens or focuses a tab.

| In a Product | Selecting it |
| --- | --- |
| Product name and menu | Open its Product tab, or use the adjacent menu for Variation actions, work controls and settings. |
| Variation name, only off main | Switch, compare or return to main. The same actions are available through the Product menu and Ctrl+K. |
| Velocity · Pace | Open either Product measure. Time, **budget and cost**, scope and quality belong to Velocity. Loop time and convergence belong to Pace. |
| Needs you, when relevant | Open the decisions that need attention. Link directly to the affected work. |
| Outcomes › · Releases › · Features › | Show a searchable list in place with sorting and filters. Open a record in a tab. Back restores the previous list. |
| Specification · Sources · Activity · Runs | Open the selected Product's corresponding view in a tab. |
| Delivery | Open build evidence, environments and deployment controls. |

**Open sessions** always lists live, attached sessions across Products and Variations. Keep Product names, non-main names, status and the separate unread count. Search includes saved and detached sessions. Closing a session tab detaches it without stopping its agent. Browsing, comparing, resizing or restoring tabs never starts or resumes work.

## Consistent tabs

Every Contract record starts with its name, status, relationships and **Specification**. The same controls lead to **Sources**, **Activity** and **Runs** in that order. Each opens a tab scoped to that record. Activity answers what changed and why. Runs show periods of agent work, including what an agent received, did and reported. A conversation can span several Runs. **View Runs** filters to that session.

| Record | Also available in its tab |
| --- | --- |
| Product | Work state, start or pause, settings and delivery |
| Outcome | Intent, acceptance, evidence and contributing Features |
| Release | Dates, included Features, readiness and links to the Product measures |
| Feature | Tasks, progress, verification and attempts |
| Task | Requirements, result and links to all related Features |

There is no Product-level Tasks list. A shared Task opens the same record from each Feature. Operational jobs without a Feature remain accessible from the work or delivery action that created them and through search.

**Remove intermediate screens.** Replace Manage Product with the Product menu and direct destinations. Move Product vision to Specification and working documents to Sources. Open measures directly, with estimates, summaries and reports available from their detail views. Put edit and other record actions on the record, sorting and filtering in the list, and Requests in the session menu. Keep consequential confirmations at the action they protect.

### Working side by side

- A tab belongs to a Product, stable Variation identity, record and view, or to a specific session. Product measures omit the Variation. Opening the same destination again focuses it. Selecting another Variation restores its tabs and the corresponding record where possible. Explain a missing record and open the Product instead.
- **Split right** or **Split below** creates a group. Drag tabs to reorder them or move them between groups. Right-click a tab or use Ctrl+K for the same actions. Closing the last tab in a group returns the space to the other group. Preserve scroll, navigation history and drafts. Confirm before discarding unsaved edits.
- **Compare** opens the corresponding record in the other group. Label the scopes explicitly during comparison. Focus determines the rail context. Save, file drops and new sessions use the visibly identified target. Keep pending drafts, uploads and live sessions bound to their original identities even if main changes.
- **Linked** follows the focused record and its existing agent. **Unlinked** keeps the page and session independent. Jump explicitly to the session's record. When a session is pinned in a split, leave it in place. Never redirect typing to another agent.
- On a phone, show one group at a time with a group selector. Keep both groups when returning to a wider screen. In the terminal keep Ctrl+K for search and split commands, F3 for live agents, F9 for linking and F10 for jumping. When space is tight switch between groups without losing them.

## Only Products have Variations

Every Product has exactly one **main**. It is a role held by a Variation, independent of its permanent identity. People who use only main have no extra navigation. Creating, switching, comparing, pausing, resuming, promoting or deleting a Variation happens at the Product level. Remove creation, selection and badges from Outcome, Release, Feature and Task menus.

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

- An ordinary Product opens with no extra Variation navigation. Creating a copy from an alternate copies that alternate's whole saved Contract. Editing a Task in the copy leaves its source intact.
- Identical record numbers in two copies open independent editors. Switching or promoting while a draft is open cannot redirect a save. Deleting an open target never silently routes an edit to main.
- Two panes can show a Feature and an agent, or two versions of a Feature. Reordering, restoring and closing panes preserves the remaining tabs, drafts and session identities.
- Opening a session from another Product works in both linking modes. Opening a saved Run, navigating lists and comparing copies generate no work requests.
- Across creation, promotion and deletion, the same Product ledger remains in force. A copied pass, charge or completed Feature never counts twice. Verify with both HUDs and the agent package for the selected copy.
