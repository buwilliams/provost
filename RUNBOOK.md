# Runbook: set Provost up on this machine

**To the coding agent that was handed this file.** A person gave it to you so that you would set Provost up for them: build it, start it, and bring in or start their first Product. Do the steps in order. Each one ends with what you should see; go on only when you see it. Do the work yourself, and ask the person only the questions written here, each at the step that needs it.

Provost stands between a person and the AI agents that build their software ([README.md](README.md) says why). It runs on the person's own machine and uses the tools that machine already has, signed in as they are: git, the GitHub tool, a host's tool. There is nothing to set up for them and nothing to give Provost. New Products use the system default agent unless you choose another.

**There is a shorter way:** one line installs a prebuilt Provost: `curl -fsSL https://raw.githubusercontent.com/buwilliams/provost/main/install.sh | sh`. This runbook builds it from source, which you want on a Linux with an older C library, to change Provost, or to look first with the stand-in agent.

To run it on a host that stays up when this machine is off, do this runbook's step 1 and then follow [RUNBOOK-CLOUD.md](RUNBOOK-CLOUD.md) instead.

If the person gave you a port, a home folder or another setting, "Settings" at the foot says where each goes.

**The person does not manage a daemon.** You build Provost in steps 1 to 3. The person runs `./provost` in the clone to start Provost, serve the browser UI and open the terminal HUD signed in. They can leave work running when they exit the terminal. Steps 4 to 6 cover what to tell them and what they do next. For a server or an unattended setup, see [With no terminal to sit at](#with-no-terminal-to-sit-at).

## 1. Get the code

Skip this if you are reading the file inside a clone of the repository: use that clone.

    git clone https://github.com/buwilliams/provost.git provost
    cd provost

You should see `RUNBOOK.md`, `kernel/` and `hud/` in the folder. Every command below is run from this folder.

## 2. Check what the machine has

    git --version; cargo --version; node --version; npm --version; curl --version | head -n 1; openssl version

Check the tool the person wants to use. Only that tool needs to be installed and signed in.

    codex --version && codex login status
    claude --version && claude auth status
    agy --version

You should see a version from each, with cargo 1.89 or newer and Node 22.12 or newer, and a signed-in account for the chosen agent. Install or update whatever is missing, in the way that is usual on this machine. This was proven on Linux; macOS has not been tried.

For Codex, have the person run `codex login` if needed. If they chose Claude Code and it is not signed in, that is the person's to do. Ask: **"Claude Code is not signed in on this machine. Please run `claude` in a terminal, sign in, and tell me when it is done."** Then check again.

## 3. Build

    (cd kernel && cargo build --release)
    (cd hud && npm ci && npm run build)

You should see `Finished` from the first (a first build takes a few minutes) and `built in` from the second. A warning about chunks larger than 500 kB is harmless.

### Upgrading an existing home

On the next normal startup, Provost upgrades each Product held by this installation. Starting Provost can resume eligible agent work. To upgrade without starting a server or any agents, stop Provost and use the new binary with the existing home. From the repository root, run the following command with the actual home path.

    PROVOST_HOME=/absolute/path/to/home kernel/target/release/provost migrate

The command takes the home lock and checks each registered Product under `repos/`. It reports the Variation count, document count and latest verified change for each Product. It makes local commits and leaves the normal push for later. Running it again skips completed migrations. A missing or conflicting record is reported by Product. Restore the missing data or resolve the conflict and rerun the command. For a read-only copy, migrate on the machine that holds the Product.

The upgrade preserves earlier entries and Run packages. It moves each record’s specification, keeps both versions when the discovery draft and Product vision differ, and creates Task specifications from saved Task text. Older Outcome and Feature alternatives become paused Product Variations. Review those copies before resuming work.

Use the upgraded binary with migrated records. Each Variation has a root `spec.md`. Every Outcome, Release, Feature and Task has its own `spec.md` under its record ID, such as `features/FEA-1/spec.md` and `tasks/TSK-1/spec.md`. A Task shared by several Features has one specification in that Variation.

## 4. Before the person starts it: one question

Before handing over, explain that they can start with their material or an existing repository. Provost saves files locally and automatically asks the default agent to organize them. This may cost money. Direct Product creation can start paid work immediately. They can set a spending limit before starting.

**“What would you like to accomplish, and what do you already have that could help Provost understand it?”**

What real agents cost, honestly: it has not been measured since agents came to work a whole Feature at a time. In an earlier trial, where each run did one small piece, a run took 20 to 70 seconds and cost 6 to 32 cents. Now one session works the Product: it starts an agent for each Feature, several at once, and Provost keeps it going by itself until the work is done, needs the person, or reaches a limit. No agent is given a sum or a time of its own. What stops the work is the person's own: a limit for a stretch away, or a Release's budget or due date. When one is reached the agents are stopped where they are and the person is told once, with where to raise it. **Leaving** says at any time what is spent and whether anything is set.

## 5. The person starts it

Tell the person to open a terminal in the clone and type:

    ./provost

They should see, within a few seconds, the `Products` screen, with the web address on it (`Web http://127.0.0.1:8790`) and, the first time, "The browser has no password yet: w". Nothing is typed to sign in. If instead the command prints the last lines of a log and stops, Provost did not start: read what it says (a port that cannot be listened on is settled with `PROVOST_PORT`, see "Settings") and have them type it again.

If they will run it inside tmux, do "In a terminal, and from a phone" first: without its one line for `~/.tmux.conf`, Esc takes half a second there.

## 6. What the person does there

Tell them these, in a few lines. Every one is a key on the screen in front of them.

- **Start in conversation.** On **Products**, choose **Start agent session** in Chrome or press **Ctrl+]** in the terminal. Ask it to create a Product and describe what you want. Open the new Product from the list or its saved Run. It starts paused.
- **Start with Sources.** Press **s** to give the Agent notes, recordings, documents or links before choosing a Product. See [Working with Sources](#working-with-sources).
- **Start directly.** In Chrome, choose the settings cog beside **Products**, then **New Product → Start with an idea**. In the terminal, press **a**. Open **Sources** to gather material and **Specification** to write the goal. No plan or implementation starts from opening it. Choose **Bring in a Product** (**b**) for a Git folder or address. The Agent studies the repository and saves `spec.md` and `study.md` in Sources. This can use credits. A restored Product keeps its existing work and controls.
- **Start with a plan.** In Chrome choose **New Product → Start with a plan** or in the terminal open **More**. Choose **Plan from a specification** or **Plan from a repository** for the original setup options. **Start paused** waits even before planning. **Plan with Agent** prepares a plan for review. Starting directly from these forms can begin paid production work.
- **A spending limit,** if they want one before they look away: the Product, then **7** Cost and limits, **3** Limits, **1** A stretch away.
- **The browser.** The web address on the first screen opens the UI in Google Chrome (Ctrl+click it where the terminal makes links; `w` then **1** copies it). The first time the browser has no password: `w`, then **2** "Make the link that sets the password", and open that link within fifteen minutes to choose a password of ten characters or more. From then on the browser asks for it. If it is lost, `./provost setup` in the clone prints a new link.
- **The keys.** In the terminal menus, a digit opens an item. Esc or `0` goes back one level. Tab opens a request about the current record. Press Enter to queue it.
- **Leaving.** Press **Ctrl+]** if you're in the agent, then `q` from a menu. If asked, choose **2** to keep Provost running in the background. Run `./provost` when you return.
- **Where it is kept:** a Product brought in keeps its record on its own remote. A new one is on this machine only until a remote is given: the Product's screen says so, and **9** More, **9** attaches one.
- **How it fits together.** The browser and terminal show the same work. Open the [Provost Agent](#using-the-provost-agent) to discuss the record in view. Provost gives the agent your instructions, the state of the work and the tools to act on your request. If a Run offers **Enter session**, you can join the worker directly.
- **It runs while they keep it running.** To have it start with the machine, see "On your own PC" in [deploy/README.md](deploy/README.md). To run it on a host, [RUNBOOK-CLOUD.md](RUNBOOK-CLOUD.md).
- Anything in the steps that did not show what it should.

### Working with Sources

To start before choosing a Product, choose the Provost logo in Chrome, then press **Ctrl+K** and select **Add Sources**. In the terminal, press **s** on **Products**. In Chrome, choose **Select Sources** under **Awaiting a Product** to organize saved material together. Use **Back** to return to the previous view. In the terminal, choose **Select saved Sources**.

In Chrome, drop files on the left rail or choose **Add files** in its footer. Check the destination before choosing **Save and organize**. Files go to the selected record and Variation, even when a different agent is pinned. You can remove files before saving. Unsent messages stay private. Inside **Add Sources**, review pasted files and recordings before choosing **Organize with Agent**.

On **Products**, the Agent treats a drop as one batch and looks for a matching Product. When it identifies a new Product, Provost creates it with the system default agent and pauses work. Research, prototypes and implementation requirements for the same goal belong together. When the material describes work to do, the Agent writes a Product specification, Outcomes and Features. Each Feature links to its Outcome and Release. If no Release was named, Provost groups the Features into an initial Release and leaves dates and budget open. If the material spans several independent Products, **Uploads** shows each destination separately. Open **Uploads → Review** for proposed changes to existing Products. Each Product keeps the originals assigned to it in **Sources**, including background files the Agent didn’t cite.

A Source can express what you want, provide one useful finding or illustrate something you want to avoid. You can say why you included it. There is no need to classify every file. [Agents judge what matters](design-process.md#where-judgment-belongs) and can revisit the original when planning, building or checking the result. An agent’s specification records its current understanding. Later agents can question it and change course within your limits.

Each Product’s **Sources** tab lists its originals, working documents, specs and proposals together, newest first. When several Products use an original, each shows its own links to the work. Search by name or linked work, then open **Filter and sort** to narrow the list by category, type or status and change its order. **Type** shows every supported type and the number of matches under your other filters. Open a row to see the original, edit a document or review a proposal. Select originals to organize them together.

In the terminal press **s** on a Product, then **a** to add, **f** to filter or **s** to sort. Press **d** to show only documents or **r** to show only proposals. Press the same key again to clear that filter.

1. In Chrome, drop files or choose **+ Add Sources** on a Product to paste your goal, add web references or record audio. Recording needs browser permission and localhost or HTTPS. In the terminal, open the form to add Sources and press **1** for notes, **2** for local file paths or **3** for links. You can mix inputs. A link keeps the address. Paste the contents to have the Agent read them.
2. Adding files or finishing a recording saves the originals and automatically sends available readings, visual samples and relevant work context to the [system default agent](#agent-profiles). In the terminal this happens when you submit the file paths. For notes and links alone, choose **Save only** or **Organize with Agent**. Provider charges can apply even when work is paused. Check [media support and transcription](docs/sources-media.md) if a reading is incomplete.
3. Open **Uploads** from the left rail or **Provost settings**. In the terminal press **u** from **Sources** or **Add Sources**. Keep the tab open while files are transferring. Once all files are saved, you can close the tab. Leave Provost running to read and organize them in the background.
4. In **Uploads**, choose **Open Product** to see the new Product and edit its work, or **Open Sources** to see the originals, Product summary and citations. A quote matches the extracted text, which can contain transcription errors. Choose **Start** on the Product when you want work to begin.
5. For an existing Product, choose **Review**. You can request changes, dismiss the proposal and keep its Sources, or choose **Apply**. Work, specifications, cited excerpts and notes enter the Product’s history and can travel with its record. Existing specifications and controls stay in place. Eligible work may start immediately. If work has changed since review, revise the proposal first.
6. Follow a link to the work. Under a Feature’s **Specification**, **Tasks** shows what happens next. **Needs You** shows where you need to act. Open an Outcome for the latest acceptance evidence. A Source labeled **evidence** still requires verification. Approval grants no new permission to publish.

If **Uploads** says **Needs a Product**, tell the Agent which Product you mean or suggest a new name, then choose **Retry organization**. Provost retries only the unmatched files. Earlier proposals stay available. If the Agent can identify the Product but has no work to propose, you can approve keeping the files there. A file the Agent couldn't read can be filed by name with your guidance. Add a transcript or text export for the Agent to use its contents.

If a batch fails, open **Uploads** to see what was saved and what went wrong. In Chrome, use **Retry upload** while the sending tab is open. If you closed the tab too soon, drop only the unfinished files again. You can use **Organize saved files** for the rest.

If the Agent failed, check **Agent profiles** and choose **Retry organization** in **Uploads**. A retry uses the current system default and can use credits. Dismissing the status keeps the Sources and proposals. After a restart, queued work resumes. A batch interrupted while reading or organizing waits for you to retry.

**Who can read the files?** Agents with a Product token can read the originals filed on their line, including direct uploads, saved notes, links and uncited references. A variation starts with the Sources available when it branched. Later additions stay on the line that received them. **Save only** skips the organizing turn. Saving to a Product still makes the material available to its agents. To keep an unassigned note in the local library, save it from **Products**.

To add feedback later, open Sources at the affected record. You can also link a saved Source directly with a location and a note. A Source can serve several records or Products. Deleting a Product releases its Sources. Originals used nowhere else return to **Awaiting a Product**. Reusing a name starts a fresh record. Back up the private Provost home to retain originals. Restoring a Product from Git alone brings back its approved citations and work. Original files and unapproved proposals stay with the installation.

### Leave feedback on DEV

In the browser HUD, open **Specification → Product settings → Standing instructions** on the Product. Set **Its DEV address** to the development app’s address. Expand **Install the Provost Overlay** and choose **Copy tag**. In the terminal, open **Standing instructions → Your standard, its DEV, secrets → Copy Overlay script tag**. Put the tag once in the shared HTML layout on DEV, before scripts that might replace the URL fragment. For a local Provost it looks like this.

```html
<script defer src="http://127.0.0.1:8790/dev/provost.js"></script>
```

No framework package, API key or element annotations are required. Use the Provost origin the reviewer can reach. An HTTPS app should load an HTTPS Provost. If the app restricts scripts or frames, allow that origin in its `script-src` and `frame-src` policies. The tag loads a script from Provost on every page that includes it. Only include it on trusted DEV pages. Opening the app normally in a fresh tab leaves the Overlay inactive.

Choose **Show on DEV** in Provost. The Overlay opens in **Feedback**. Type a comment or question and press **Enter** to save. **Shift+Enter** inserts a line. Use **Point** to select an element without clicking through to its normal action. Escape cancels pointing. The button at the right of the page name moves the panel to the other side. **Fold** keeps it out of the way.

![One proposal for two notes in the Overlay on a sample reading app](docs/readme/overlay-feedback.png)

- Select the page or element name to see what accompanies your note. Feedback records the time, Product, line, page path and title, known DEV commit, work IDs on the page and any selected element’s label or visible text and selector. It drops the URL query and fragment. Keep private information out of titles, paths, labels and notes. Use sample data for demos.
- Optionally add `data-provost="FEA-9"` or `data-provost="TSK-3"` to connect elements to work, and `data-provost-label="Share book"` for a readable label. Mark a sensitive region with `data-provost-private` to omit its selection details. The script skips form values and editable text. It takes no screenshots or audio.
- Keep going while notes save. If a save fails, **Retry** resumes the queue in order. Wait for **Saved to Sources** before closing the tab. With session storage available, the walkthrough follows full page loads in the same tab and origin. The script must be present on each page.
- Open the note count to revisit a note, follow its link into **Sources**, or start a **New walkthrough**. Notes accumulate in one Product Source. Provost continues in another Source when a variation branches from this line or the text approaches 2 MiB. Earlier notes stay available.
- **Discuss with Agent** prepares a message about one note. **Review with Agent** prepares a request to read the walkthrough, answer questions and suggest changes to Outcomes, Features and Tasks. Edit the draft and press Enter to send. Switch back to **Feedback** to keep going. **Agent** retains the existing conversation, comparison, Seen and Vetted controls.

### Set feedback permissions for a Product

Point and type. Each note saves immediately. The small link beside the note count shows what happens next and opens **Settings → Standing instructions → Overlay feedback**. In the terminal, open **Standing instructions → Your standard, its DEV, secrets**.

- **Analyze feedback automatically** is on for new Products. Existing Products start with analysis off. When off, notes stay in Sources for manual review and automatic implementation is disabled.
- **Implement clear requests automatically** starts off. Enable it to let Provost create work on the current line and wake the normal coordinator. Pauses, limits and holds still apply. Unresolved questions, missing quotations or stale plans leave the decision with you.

Analysis uses the default Sources agent and can use credits. Implementation can use additional credits. Provost waits three seconds for follow-up notes and groups up to fifteen seconds of continuous input into one analysis. Later turns get recent walkthrough context and can revise the previous open proposal. Separate walkthroughs stay separate. Enabling analysis leaves earlier save-only notes alone. Turning it off prevents queued analysis from starting. It does not cancel a turn or work already underway.

For example, in Calculator, say “Add a history list.” Follow up with “Actually, put it on the left and let me click a result to reuse it.” Keep using the app. Look under your notes for an answer, a **Review** link or a link to the work. Check **Uploads** if analysis stops. Retrying a failed turn there produces a review only.

Open the note count to follow earlier work. **Try it** appears when completed work has matching commits confirmed on DEV. It reloads your current page when you click it, so finish any unsaved form edits first. Without commit information the Overlay can show completed work while DEV remains unconfirmed. Closing the Overlay or starting another walkthrough leaves queued work in place.

To review several notes together, open the Source and choose **Select for Agent → Use selected → Organize with Agent**.

### Using the Provost Agent

**In Chrome**, choose a Product in the left rail, then open **Outcomes**, **Releases** or **Features**. Choose a record to see its attached agent or **Start agent session**. Browsing never starts or resumes an agent. At a list, **Start agent session** targets the Product. On a selected record, it targets that record in the current Variation. On the Product list it targets Provost. Use **Start agent session for this view** where offered to discuss a particular Run, decision, measure or settings page.

**Specification**, **Sources**, **Activity** and **Runs** each open a tab. Choose **Specification** to edit the Markdown or start a missing specification. If someone saves while you edit, compare both versions before choosing **Save mine again**. The original remains in history. A dot marks unsaved edits. Switching tabs keeps your place and draft in this window.

Use **Split right** or **Split below** to keep two views open. Select a pane before opening the next tab. Drag tabs to reorder them or move one to the other pane. **Merge panes** brings them together. With a tab focused, the arrow keys switch tabs, Home and End go to the ends and Delete closes the tab. On a phone, switch between **Navigation** and **Workspace**, or choose **Pane 1** and **Pane 2** when split.

The rail heading changes from **Products** to the current Product, list or record name. A record’s type and ID appear below its name. Switching views on that record keeps the heading in place. Click anywhere on the name to go up one level. For example, click a Release’s name in Lantern to return to its Release list.

The Provost logo returns to the Product list, where the settings cog appears beside **Products**. It opens installation settings, including **Uploads**, **Agent profiles** and **Shutdown**. The Product’s own **Specification** links to **Product settings**, **Run limits** and **Work details**. Choose **Delivery** from the Product menu for branch and environment controls.

Use the separate control beside each heading to expand or collapse that section. The Product list starts expanded. **Needs You** shows pending decisions across Products and Variations, with blocking questions first. **Open sessions** shows attached agents across Products. Use the search icon there to include saved and detached sessions. Clear **All Products** to search within the current Product. Try the opening words of the conversation, a record ID or a Run.

The workspace starts **Linked**. Choosing a session opens its record and Variation. Select **Linked** at the foot of the rail to browse without switching agents. Choose **Go to session record** to return to the agent’s work while staying unlinked. Select **Unlinked** to follow the current record again.

Close a session with **×** to detach and leave the agent running. **Ctrl+K** can reconnect you. Use **Start agent session** for a separate conversation. Provost can reuse an untouched prompt for the same work. Unsent typing stays in its own live terminal.

Use the mouse wheel over a session to read earlier output in either workspace. Scroll to the bottom to follow the latest output again. Codex starts in inline mode so its output stays in terminal history. Closing and reopening a tab reconnects to the same process and cannot recover lines it already discarded.

In Chrome, **Ctrl+V** pastes text. **Ctrl+C** copies selected terminal text or interrupts the agent if nothing is selected. **Shift+Enter** adds a line in agents that support multiline input. **Enter** submits.

**Ctrl+K** (**⌘K** in Chrome on a Mac) opens search in either workspace, even while typing in the terminal. Start with the list of open agents or type part of a name, record, destination or action. The search accepts skipped letters. Use the arrow keys and Enter to choose. In Chrome, include a different Product’s name to look up its records. **Ready** means an agent has finished a turn and can take another message. **Needs you** lists decisions and blockers.

**In the terminal**, press **Ctrl+]** to enter the agent and again to return to the menus. **F6** expands the terminal or restores the split. **Shift+Page Up** and **Shift+Page Down** scroll through terminal output. See [menu keys](#in-a-terminal-and-from-a-phone) for session shortcuts.

A new session can show an empty prompt. Provost passes the [Agent package](docs/agent-sessions.md#how-the-agent-gets-its-context) directly to the coding tool without sending a message on your behalf. The package explains Provost and the agent's role. In a Product, it includes the selected record and Variation, your instructions, relevant documents and current work. From **Products**, the installation default agent gets the Product list and instructions for creating a Product. This works without an `AGENTS.md` file.

To inspect the package in Chrome, open a Product Run and select **Package**. Changing pages leaves each conversation’s context intact.

Ask the Agent on **Products** to create a Product. Provost saves your words, creates an editable Product paused and puts the brief in **Sources**. Choose **Specification → Start** when you are ready. Use **Bring in a Product** for a repository.

**Enter session** joins a live worker. It continues the same Run, with the same assignment. Speaking to an idle agent starts a new Run. A correction while it works belongs to the current Run.

In Chrome, choose **Current Run** above a terminal for details. To review the conversation, choose **View Runs** there or beside its title in session search. This opens the Product’s **Runs** tab or, for conversations on **Products**, the local **Agent Runs** screen. You can review a saved conversation without resuming it. Choose **Show all Runs** to clear the filter. In the terminal, press **/**, choose **View Runs** for the conversation and press **f** to clear the filter.

To read replies or queue messages, press **Ctrl+K** and choose **Requests** in Chrome or press **Tab** in the terminal. The number beside **Open sessions** counts open sessions across Products. A separate badge counts unread replies in the current conversation. Use Requests for the contextual forms, including Agent profiles and Delivery. A queued request has its own history. Messages outside Products are processed in queue order. A restart resumes unsent queued requests.

When you close the browser, Provost keeps working. When you stop Provost, it closes the terminals it holds. Eligible background Runs resume on restart. Open a saved conversation to resume it in the coding tool. An interrupted interactive request stays in history. Check what changed before asking again.

**Availability.** A Run offers entry when the runner has a terminal for it. Remote work, queued requests, custom headless commands and jobs requiring the agent’s spending cap use the existing Run history. Claude Code and Antigravity also use that path if the workspace would require a trust decision. Source organization uses a private reader unless the agent can offer equivalent isolation in a live terminal. Check **Uploads** for its progress. [Session design and limits](docs/agent-sessions.md)

Try “Trace how Provost calculated this Feature’s attempt count and show me the evidence.” With a source build, the agent has access to the Provost checkout. You can ask it to edit Provost, run tests and explain what changed. An installed binary uses a working folder in Provost’s home. Selecting a Product supplies context without changing into that Product’s repository.

Treat a message like a request in your coding tool. The agent can run commands and change files with the access available to that tool. Provider charges can apply even while Product work is paused.

### Product Variations

In either workspace, look below the Product or record actions for **Product-wide**. Its **Velocity**, **Pace** and **Variations** apply to the whole Product, even while you’re reading a Feature or Task in one Variation.

**Velocity** uses the scope on main for delivery credit. Copying a completed Feature earns no extra credit. **Velocity → Budget and dates** covers spending across all copies, including past spending on deleted copies. **Pace** includes passes across the Product. To measure convergence, Provost compares successive passes on the same Feature in the same Variation.

1. Open **Variations**, select **Create Variation**, give it a name and choose **Create and switch**. The new copy starts from the selected Variation’s saved specifications, relationships, available Sources and implementation. Save any edits you want copied first. The new copy starts paused.
2. Edit a specification in the copy. Open **Variations** and choose **Compare** beside another copy to see both specifications. Focus either pane to see that copy in the rail. **Switch** changes which copy you work in. Switching and comparing leave agent work alone.
3. **Resume** enables eligible work in the copy and can use credits. Variations share the Product’s budget. Use **Pause** to suspend work in an alternative.
4. To change the Product default, take the candidate off DEV if necessary and choose **Make main**. Review the changed records, missing updates and active work. Choose **Confirm make main** only when ready. If the Product changed, preview again. The previous main remains available. This action leaves Git `main`, DEV and Production under [Delivery](#delivery) controls.
5. To remove a copy, first switch main away from it, pause it, take it off DEV and resolve its open drafts. A copy needed by another Variation cannot be deleted. Choose **Delete**, type the requested name and choose **Delete permanently**. This removes the copy’s specifications and working directory and attempts to remove its remote branch. Its entries and costs remain in history.

### Steering work

Open the Product, Outcome, Release or Feature and choose **Pause** or **Start** on **Specification**. You can also choose **Start paused** during creation. For example, pause a Release while you change its scope. Work on its Features waits, including Features added later. An independent pause on a Feature or its Outcome still holds when you start the Release. If several Features share a running session, that session waits together. Other independent work stays eligible. You can still ask the Provost Agent questions. Remote agents acknowledge a pause on their next heartbeat.

You can give directions in plain language. Try “Finish what you’re doing, then take a break,” “Resume tomorrow at 9,” “Set billing aside for now,” or “Spend at most another $50.” Provost uses its configured time zone. Review the scope if a Run is working on several Features.

**Specification → Work details** on the Product shows why work is waiting. To end one attempt, open that Run and choose **Stop Run**. Its unfinished work can be picked up again. To stop across all Products, choose **Provost settings → Shutdown** in Chrome or search for **Shutdown** with **Ctrl+K** in the terminal. Confirming ends Runs and holds even idle Products. Resume each Product separately. DEV hosting can still cost money.

### Checking an Outcome

Open the Outcome’s **Specification** to compare its goal with the latest acceptance result. To revisit a conversation, select it in **Runs**. Your original message and any saved reply appear above the technical details.

If you maintain a test reporter, record individual jobs as `step` checks. The latest `acceptance` record replaces the assessment of the entire Outcome. Combine the evidence for every requirement. A job can pass on a stand-in while the required live service remains untested. In that case keep the pass, set `complete` to false and count the missing checks in `not_measured`. A Product agent could report that result with

    provost check record --product library --kind acceptance --outcome OUT-1 --name "Stand-in passed. Live connection untested." --by "Integration checks" --complete false --passed 1 --failed 0 --not_measured 1

To correct an unsupported pass, record the updated assessment and fix the reporter that supplied the earlier result. The previous result stays in history.

The Product summary shows Tasks completed in the last hour and 24 hours, and the last 24 hours and seven days for Outcomes achieved, Features completed and Releases met. An Outcome counts when passing acceptance and completion of its linked Features first hold together. Repeating a passing check does not reset that time. In the terminal, Task counts appear beside Measures. These rolling windows include downtime. Each item counts once while complete, using its recorded completion time. Reopened items, dropped work and imports without a completion time are excluded.

### Delete a record

Open **Specification** on an Outcome, Release, Feature or Task and choose **Delete** beside the record ID. In the terminal, press **x** on the record. You can also ask the Provost Agent to delete it and open the review from its reply. Check the ID, name and related work before confirming. A dropped record is still available for deletion. Deleting removes the record from current views and leaves its history. The Agent cannot confirm for you.

### Tasks and who owns them

Open a Feature’s **Specification** and select a Task under **Tasks**. It opens in a separate tab so you can return to your place in the Feature. A shared Task has one specification per Variation, whichever Feature you use to reach it. Use **Ctrl+K** to find a Task by name or ID, including operational work without a Feature.

Use **Add Task** at a Feature or ask the Agent to create a Task at the appropriate level. A Task linked directly to a Product, Outcome or Release can give the coordinator work without creating a Feature. Starting work on an active Product can use credits. Feature completion still depends on the Tasks that serve that Feature. A link to the Release or Outcome alone does not reopen all of its Features.

**Needs you** is the shortcut for your open work. A required Main approval appears there. Earlier decisions and optional reviews remain available below the list. For a history of changes, open **Activity** and search for a record, a change or a reason.

In the terminal, open a Product and press **a** for Tasks or **1** for Needs you. Press **r** in Needs you to include earlier decisions and optional reviews.

The following commands show the Product list of Tasks and create an Outcome-linked Task.

    provost needs --product library --tasks true
    provost make --product library --kind task --outcome OUT-1 --name "Investigate slow sign-in"

The coordinating Run can take several Tasks at the same time. It uses `run start --task TSK-1` for a ready Task, `run start --feature FEA-1` for a Feature pass and `run start --assignment DEV` to claim a technical investigation. An open technical assignment is available to a coordinator. Its presence alone does not launch a paid Run. The agent can raise a decision with `ask raise --assignment DEV` and the usual question fields. The evidence determines whether the investigation remains open after the answer.

### When work keeps repeating

Open a Feature and look under **Specification → Progress** in Chrome or **Attempts → Progress** in the terminal. Compare the latest evidence with the best result the agent reported. Check what remains and what it plans to test next. Open **Attempts** for earlier approaches, their evidence and the Runs. A claimed landing is still waiting for confirmation.

Two landed passes without demonstrated improvement call for an investigation. After four the coordinator must change approach or identify a decision that needs you. After six it should seek independent judgment or compare alternatives. These are starting thresholds. An interrupted attempt counts toward **Attempts** and has no landed result. For older histories Provost can also recognize repeated work from Tasks made or left open.

Look in **Tasks** for the investigation linked to that Feature. The coordinating agent owns it across Runs. It can continue authorized work while waiting for your decision on another Feature. You can ask **Provost Agent** “What have we tried, and what is still holding this up?” or let work continue. An investigation alone never grants permission to spend beyond a limit or change your requirements.

On the Product’s **Features** list, **Recovered** shows how many Features that reached investigation have since reached Done with passing evidence. Dropped Features count in the total investigated. Reopening a Feature starts a fresh comparison.

Two consecutive coordinating Runs without recorded progress also raise a warning. Open **Runs** to check for a common cause, such as both Runs crashing. The [kernel guide](kernel/README.md#runs) explains the reports and how Provost recognizes a stall.

### Delivery

Start with the defaults. Open **Delivery → Main** to see the latest checked version and the working branch. The full release suite must pass on the exact working commit. Approving an update advances `main` to that exact commit. If `main` moved independently, bring those changes into the work and test again. Provost never forces an update. Existing Products that already work directly on `main` keep that arrangement.

**Delivery → Delivery settings** is optional. To ask the Agent about Delivery or **Production**, press **Ctrl+K** and choose **Requests** on that screen or press **Tab** in the terminal. Ask “Which version is running in the west region?” to investigate, or “Add Library West and have it follow verified main” to configure it. The Agent can inspect the Product, update several destinations, read back the saved settings and explain the changes. It asks if a needed detail is missing. You can edit the same settings yourself.

Keep credentials out of the conversation. Supply the exact monitoring address yourself if you want automatic checks. Supply the full Git commit if you need to pin a version. Leave the version blank to follow verified `main`. Enable automatic updates only if you want this installation to advance `main` when checks pass. Review any external automation triggered by a push to `main` first.

The blank **Production** destination is optional. It is excluded from health totals until configured. Rename it or add a destination per service, customer or region when their intended versions or health need separate tracking. Write short verification instructions without credentials. Saving a destination, advancing `main` and marking a Release met do not issue deployment commands. Deployment needs its own authorization.

For automatic monitoring, supply a **Status URL** that answers a GET with a full Git hash and a health result. Use HTTPS or local loopback HTTP. An example response is `{"commit":"0123456789abcdef0123456789abcdef01234567","healthy":true}`. Provost checks about once a minute while the Product is active. Use a dedicated endpoint with no credentials in the address. On a different installation, review and save the address again before monitoring.

Without a URL, a Product agent or the deployment pipeline can report a verified observation. Run the following with a Product-scoped agent token, replacing the example identifiers and hash. Choose the ID returned by `destinations`.

```sh
provost destinations --product library
provost destination report --product library --id production --commit 0123456789abcdef0123456789abcdef01234567 --healthy true
```

A report expires after 24 hours. The time shown is the last saved observation. Provost saves changes as soon as it sees them and refreshes unchanged observations twice a day. An unconfirmed destination can mean no observation, no verified target, or an unreachable status service. Open **Production** for each destination’s intended and observed versions. The [kernel guide](kernel/README.md#from-the-working-branch-to-production) covers command-line controls and exactly which test results count.

## What the one command does

    ./provost

- **Not built yet:** it says "Building Provost, the first time only: a few minutes", runs the two commands of step 3 for whatever is missing (the program, the UI's pages), and goes on. It does not build again because the sources changed: for that, run step 3.
- **Nothing running:** it starts Provost in the background, serving the UI, and opens the TUI. Nothing of the daemon is written on the screen: its log is `serve.log` in the home (`~/.local/share/provost/serve.log`), and it only grows. If Provost does not start, the command prints the log's last lines and stops, with nothing left running.
- **Signed in with nothing typed:** the TUI is given its sign-in by the daemon, over a socket in the home that only the person's own user can open (`own/terminal.sock`). The browser is not: it asks for the password.
- **Provost already running** (started by another `./provost`, or by `provost serve`): the TUI joins it. Leaving a TUI that joined stops nothing, and it says "Provost is still running at <address>."
- **Leaving the terminal that started Provost.** Press `q` or Ctrl+C in a menu. If work is running or an agent session is open, choose **1** to stop Provost and leave, **2** to keep it running in the background or **3** to stay. Otherwise Provost stops when you leave. [See what resumes after a restart](#using-the-provost-agent).
- **Temporary DEV previews.** If agents left local previews marked for cleanup, Provost asks the system default agent once to stop them. This can use credits and adds up to 20 seconds to a normal shutdown. Cleanup is quiet on success. If the agent runs out of credits or cleanup is incomplete, the terminal warns you and Provost still exits. Agents manage persistent and hosted deployments separately.
- **Kept running in the background:** the next `./provost` takes the place of the one that started it, says that Provost was left running, and stops it when left, asking first as above.
- **A terminal that is closed, or a TUI that is killed:** with nothing running, Provost stops itself. With work running it stays, and the next `./provost` takes the starter's place as above.
- **Provost not answering** (stopped from outside under an open TUI): line 2 says `! not live` and the first screen says "Provost is not answering" in place of the leaving verdict. `q` still leaves.
- **Not in a terminal** (a script, a pipe), `provost` with no word prints the command line's usage and starts nothing.

`./provost <words>` runs the program with those words (`./provost setup`, `./provost commands`, `./provost --help`). The settings are the kernel's own ("Settings" below), read from the terminal `./provost` is typed in: a Provost it starts has them. `PROVOST_URL` is not used by it.

## In a terminal, and from a phone

The HUD has two forms: a UI in a browser, and a TUI in a terminal. `./provost` opens the second: the same interface, with the same words, counts and acts, in a keyboard and mouse workspace. Do this part when the person asks for a terminal, or wants to reach Provost from their phone.

**To use it.** In the clone:

    ./provost

It is signed in with nothing typed, and `q` leaves it ("What the one command does" above). Where Provost is on another machine, `kernel/target/release/provost tui` with `PROVOST_URL=<its address>` in front is the TUI as a client of that one: it asks for the password once and keeps the sign-in in a file only they can read.

**The terminal workspace** opens on **Products**. Browsing a Product, opening a record or reading a Specification starts no agent. Choose **Start agent session** to start one. To discuss a view such as Delivery, open it and use **Ctrl+K** to start an agent there.

- **Choose a Product** with Up or Down, then Enter. Click the name in the rail heading or press **Esc** to go back. Use **Home** for the current Product menu or the **Provost** logo for the Product list and its settings gear. **Ctrl+K** finds records, commands and open tabs. Ctrl+P, F2 and right click also open search from menus.
- **Work in tabs.** Open Specification, Sources, Activity or Runs alongside agent sessions. A tab stays with its Product, Variation and record while you browse. Use **[** and **]** to cycle through tabs, or click a tab to return to a draft. Press **Ctrl+]** to return to navigation.
- **Compare two views.** Open both tabs, then use **Ctrl+K → Split right** or **Split below**. Search for **Focus other group**, **Move tab** or **Close tab** to rearrange them. If there is too little room to show both groups, switch between them with **Focus other group**. Closing an agent tab detaches it. Work continues.
- **Try a Variation.** Select **Variations** from a Product or record. **Create and switch** copies the saved Contract with work paused. **Compare** opens both Specifications. Switching, resuming work and making a copy main are separate actions. All copies share Velocity, budget and Pace.
- **Adjust the rail.** Click the control beside a heading to collapse or expand that section. You can also search for **Collapse** or **Expand**. Press Left to select a session, Up or Down to move, Enter to watch, or Right or Esc to return to the menu. At 82 columns by 14 rows or larger the rail and tabs fit side by side. In smaller windows, **Ctrl+]** switches between views. The minimum size is 40 columns by 10 rows.
- **Pick a theme** with F4. Move through the list to preview, Enter to save or Esc to cancel. The saved choice is in `$XDG_STATE_HOME/provost/tui-theme` (by default `~/.local/state/provost/tui-theme`). The theme supplies defaults for the terminal. Explicit agent colors still apply.
- **See live agents across Products** with F3. Choose a session to watch it, then press Ctrl+] to type. Use **/** for conversations and Run history on the current record. F9 links or unlinks browsing and F10 opens the selected session’s record.

For the original numbered layout and native terminal mouse selection, run `PROVOST_TUI=classic ./provost`. In the workspace you can also use the number of a visible row. Many terminals also let you hold Shift to select text with the mouse.

**Optional Herdr plugin.** From this checkout, run `herdr plugin link "$PWD/plugins/herdr" --enabled` once. Use **Open Provost** in Herdr or run `herdr plugin action invoke open --plugin provost` in a workspace. The overlay runs the same launcher and can resume work just like `./provost`. [Plugin setup and removal](plugins/herdr/README.md)

**Menu keys.** When the agent has focus, it receives your keystrokes, including Tab, Esc and Ctrl+C. Press **Ctrl+]** to return to the menus or **Ctrl+K** for workspace commands.

| Key | Does |
| --- | --- |
| `1` to `9` | Opens that item at once. |
| Esc, or `0` | Back exactly one level. On the first screen it does nothing. `0` is the same key for where Esc is slow or hard to reach (tmux without the line below; a phone's keyboard). |
| Up / Down | Select a row. In classic mode, change pages. |
| Page Up / Page Down or `p` / `n` | Previous or next page. |
| Ctrl+K, Ctrl+P or F2 | Find a command or destination. |
| F3 | Find a live session across Products. |
| F4 | Preview and save a theme. |
| F5 | Expand the record to the full screen or restore it. |
| F7 / F8 | Widen or narrow the left rail while the HUD has focus. |
| F9 / F10 | Link or unlink the session / jump to its record. |
| Ctrl+] | Return to the rail from a view or agent. From the rail, focus the agent. |
| / | Opens Sessions and Run history for the work in view. |
| + | Starts a new conversation about the current record. On a Run, this leaves the worker alone. |
| - | Detaches without stopping work. |
| [ and ] | Switch tabs in the active group. |
| F6 | Expand the session or restore the workspace. |
| Tab | Opens a request about the current record. Press Tab again to change **About**, Enter to queue the message or Esc to return. |
| a letter of the acts line | Opens that act. A letter opens a field or screen, or asks `1 Yes` / `2 No` first. |
| Enter | Opens the selected row. In a field, keeps or sends what was typed. In a form of several fields it keeps the field and opens the next one; the keys line says so. |
| `q` or Ctrl+C | Leaves the terminal HUD. |

**Colours.** Both workspaces offer Walnut, Paper, Pine, Dusk, Catppuccin Mocha, Tokyo Night, Nord, Dracula, Gruvbox, Rosé Pine, Solarized Light and Catppuccin Latte. The TUI reverses selected rows. Walnut uses your terminal’s colours for plain text and adjusts headings to suit the background. If headings and attention marks look faint, run `PROVOST_TUI_MODE=light ./provost` or `PROVOST_TUI_MODE=dark ./provost`. Set `NO_COLOR=1` to keep bold and underline with no colour.

**To keep it running, and come back to it,** start it inside tmux. First, once, so that Esc acts at once there (tmux otherwise holds a lone Esc for half a second before the TUI sees it), add one line to `~/.tmux.conf` and take it in. The file is the person's: say what the line does and add it when they agree. Until it is there, `0` goes back at once.

    grep -qs 'escape-time' ~/.tmux.conf || echo 'set -s escape-time 10' >> ~/.tmux.conf
    tmux source-file ~/.tmux.conf 2>/dev/null || true

Then:

    tmux new -A -s provost
    ./provost

Ctrl+b then `d` detaches. The same first line attaches again, from this terminal or any other. The TUI runs on with nobody attached and through a dropped connection: the page, the place on it and words typed and not sent are kept, and the screen is current at the next attach. With two terminals attached at once the window takes the size of the one last typed in, for both: the other then shows a corner of a larger window, or a small window with dots around it. The first key pressed there takes the size back, and is also acted on as a key. To avoid it, detach the terminal that is not in use.

**From a phone.** The route in is the person's own: an SSH app on the phone, to this machine, over their private network. Then the `tmux new -A -s provost` line. Provost opens nothing to the network for this. See whether the route is there:

    ss -ltn | grep -E ':22\b' || echo "nothing listens for SSH here"

If nothing listens, do not install anything. Where the machine is Windows with WSL there are two ways, and which one is the person's choice. Ask: **"To reach Provost from your phone, the phone has to SSH to this machine over your private network. Nothing listens for SSH here. Either (1) Windows takes the SSH: OpenSSH Server and your private network on Windows, and you type `wsl` once signed in; or (2) WSL takes it: an SSH server and your private network installed inside WSL. Which do you want, or is one already set up? I will install nothing until you say."** On a machine that is Linux or a Mac itself, ask the same with its own SSH server as the one way. Neither way has been run from these steps.

**Two more lines for `~/.tmux.conf`, each optional.** Everything works without them. Say what each buys and add only what the person asks for.

| Line | What it buys |
| --- | --- |
| `set -s set-clipboard on` | **Copy** on a screen reaches the clipboard of the terminal they sit at. Without it tmux may drop it; what was to be copied is always on the screen to select, and under tmux the screen says it was sent to the terminal, not that it was copied. |
| `set -as terminal-features ',xterm*:hyperlinks'` | Addresses arrive as links that can be pressed. Without it they are plain text. |

`tmux source-file ~/.tmux.conf` takes the first in at once; the line for links takes effect when a terminal next attaches (detach and attach again). The Esc line also matters for interrupting Claude Code in a session. Each was measured with a terminal that names itself `xterm-256color`, not with a phone's app. Set nothing for colour: under tmux the TUI uses the 256 colours whatever is set.

**Not proven on a phone:** `scripts/tui-walk.sh` walks every screen in a tmux server of its own at 45 by 20, 80 by 24 and 160 by 45, dark and light, and the one command from first start to leaving. A real phone's terminal app has not been tried: what it answers when asked its colour, whether an address can be pressed there, its clipboard and its dictation. If one of them does not do what this says, tell the person plainly. Under tmux with the mouse on, tmux takes a Ctrl+click itself: "Copy the address" on the **Web** screen is the way round.

## With no terminal to sit at

Use this only where nobody types `./provost`: a host ([RUNBOOK-CLOUD.md](RUNBOOK-CLOUD.md)), or when the person asked you to start Provost and make the first Product yourself, so that it works while your session and their terminal are both gone. A Provost started this way is the one kept in the background: every `./provost` joins it, `q` there stops nothing, and it is stopped by hand, as below. Tell the person so in plain words.

**Start it:**

    nohup sh -c 'echo $$ > serve.pid; exec kernel/target/release/provost serve' > serve.log 2>&1 &
    sleep 2; cat serve.log; curl -s -o /dev/null -w '%{http_code}\n' http://127.0.0.1:8790/health

You should see `provost: serving at http://127.0.0.1:8790 ...` in the log, and `200`. `serve.pid` holds its process number. If the log says `another Provost is running`, one already is: use that one.

**Sign in,** with a password made here that nobody needs to keep:

    O=http://127.0.0.1:8790
    CODE=$(kernel/target/release/provost setup | sed -n 's/.*code=//p')
    PW=$(openssl rand -hex 16)
    curl -s -o /dev/null -w '%{http_code}\n' -c provost.jar -H "Origin: $O" --data-urlencode "code=$CODE" --data-urlencode "password=$PW" --data-urlencode "again=$PW" $O/setup

You should see `303`.

If they want to start from material, use the signed-in [Sources commands](kernel/README.md#sources). Show them the new Product and leave it paused until they choose Start. Show proposed changes to existing Products for review.

**For direct Product creation**, use their own words. For a new Product use the following request.

    curl -s -b provost.jar -H "Origin: $O" -H 'Content-Type: application/json' -H "Idempotency-Key: $(openssl rand -hex 16)" \
      --data '{"kind":"product","words":"<their words>"}' $O/api/make

A repository they already have (add `"main_branch":"<that branch>"` if they named another branch for the work):

    curl -s -b provost.jar -H "Origin: $O" -H 'Content-Type: application/json' -H "Idempotency-Key: $(openssl rand -hex 16)" \
      --data '{"kind":"product","bring_in":true,"remote":"<its git address or folder>","words":"<what they said about it>"}' $O/api/make

You should see JSON that holds `"product":{"href":"/p/<id>","id":"<id>",...}`. An answer that holds `"error"` has a `message` in plain words: act on what it says and send the call again. If they named a dollar figure, set it (in whole cents; this is $20):

    curl -s -b provost.jar -H "Origin: $O" -H 'Content-Type: application/json' -H "Idempotency-Key: $(openssl rand -hex 16)" \
      --data '{"product":"<id>","cents":2000}' $O/api/limit

Then see that the work has begun: `sleep 20; curl -s -b provost.jar "$O/api/runs?product=<id>" | grep -o '"RUN-[0-9]*"' | sort -u` shows `"RUN-1"` at least.

**Hand it over.** Make the person a link of their own, and remove your sign-in:

    kernel/target/release/provost setup
    rm provost.jar

Give them the link (open it in Google Chrome within fifteen minutes; it works once; `provost setup` makes another), the address http://127.0.0.1:8790, and step 6's lines. Say that `./provost` in a terminal joins this Provost and does not stop it.

**To stop it:** `kill $(cat serve.pid)` in the clone; some seconds later the log ends `provost: stopped`. After that, `./provost` in a terminal starts it and stops it with the TUI, as in step 5.

## Settings

Each goes in front of the command, as `NAME=value`: in front of `./provost`, or of `provost serve` where that is how it is started.

| Setting | What it does |
| --- | --- |
| `PROVOST_PORT` | The port, 8790 unless set. Use the port in every address. |
| `PROVOST_HOME` | The folder Provost keeps everything in, `~/.local/share/provost` unless set. The same each time, and in front of every `provost setup`. |
| `PROVOST_TZ` | The zone the pages count days in (`America/New_York`). This machine's own unless set. |
| `PROVOST_WHISPER_MODEL` | Optional local model file for [Source audio transcription](docs/sources-media.md#local-speech-transcription). |
| `PROVOST_BILLING` | Default for new Products. Use `subscription` or `metered` (pay as you go, the default). |
| `PROVOST_AGENT` | Overrides the saved system default. Use `codex`, `claude` or `agy`, or their paths. Other executable names keep the Claude protocol. With no profile or configuration the default is `claude`. |
| `PROVOST_TUI_MODE` | `dark` or `light`: the TUI's colours, where the terminal does not say which it is or says it wrong. |
| `PROVOST_UPDATE` | `off`: an installed Provost does not look for a newer release when it starts. A Provost built from source never updates itself; set this only on one new enough to know it (an older one refuses a setting it does not know). |

**An installed Provost updates itself; one built by this runbook does not.** One installed by the one line looks for a newer release each time it starts, downloads it beside itself, and says in both forms of the HUD (the UI and the TUI): "Provost 0.2.0 is ready. Quit and start provost again to use it." The next start uses it. Nothing is replaced while Provost runs. One built here is updated by `git pull` and step 3 again. After an update, a runner on another machine is refused until it is updated too, and the Machines page says so: update Provost there the same way.

## Choosing an agent and model

The interactive installer offers a default on a fresh install and saves the program name in `settings.json` in Provost’s home. It leaves existing settings alone. A saved system default profile takes precedence over that file. If you set `PROVOST_AGENT` in the environment, remove the override and restart Provost to choose a default profile.

### Agent profiles

Open **Provost settings → Agent profiles** in Chrome or use **Ctrl+K** to find **Agent profiles** in either workspace. You can add several profiles for the same tool.

Choose **Make system default** beside a saved profile. In the terminal, open the profile first. This sets the agent and optional model for Sources, the Provost Agent outside a Product and new Products unless you choose another profile. Existing Products keep their settings. The choice survives restarts. Choose **Use configured agent** to return to the installation setting.

1. Choose **Add profile** or **Edit**. Give the profile a **Name** and a **Command**, such as `claude --model sonnet`, `codex` or `agy`. Use a supported executable, its absolute path or your configured wrapper. Quote paths containing spaces. The only optional argument is a model. Keep passwords and API keys out of the command.
2. You can also press **Ctrl+K** and choose **Requests** on this screen or press **Tab** in the terminal. Try “Call it Writing and use Claude with Sonnet.” Ask follow-up questions or request a change. The default agent can see the profiles and current form. It can use subscription or API credits. Review the proposed command and press **Save** to apply it.
3. New Products use the system default. The optional planning forms also let you pick a profile before creation. Editing a profile later leaves existing Products alone. A restored Product retains its recorded choice.
4. For an existing Product, open **Specification → Product settings → Agent profiles** in Chrome or **Configure → Agent profiles** in the terminal. Select the saved profile and apply it. To change the model, choose a profile with the model in its command. A command without a model uses the tool’s default.

A Product keeps its previous command until you apply a profile. If no saved profile matches it, you can keep using it. Switching profiles leaves payment unchanged. New sessions, including Provost Agent conversations and remote Runs, take the change. Resuming an existing session keeps its original settings. Install the same version of Provost and the selected tool on every runner.

### How you pay

New Products use the payment default you chose during installation. Change **Payment** for an existing Product on the Product’s **Agent profiles** screen. The terminal cycles through the choices. An existing Product keeps its setting when you upgrade or restore it. Older records use **Pay as you go** until you change it. Each Run keeps the mode it had when it was created, including while it waits.

- **Subscription** uses the coding tool's signed-in plan. When the tool reports a recognized usage limit, Provost saves the Run and shows the next retry in the HUD. You can leave it running. A restart preserves the wait. Provost uses a reset time it can read, or tries again after 15 minutes. A clock time without a date uses the runner's local time. The HUD shows the retry in Provost's time zone. Other subscriptions on the same machine using the same agent command and model wait too. Unrelated work can continue. A sign-in failure still needs you.
- **Pay as you go** records reported or estimated usage costs and applies your spending limits. With either choice, actual expenses such as hosting, past charges, budgets you set, pauses and due dates still count. Velocity uses a cost term only where a budget applies. Provost does not convert subscription tokens into a bill or try to predict your remaining allowance.

**Check the coding tool's own account before starting work.** The payment choice controls how Provost runs and accounts for work. It cannot change your provider's plan. In subscription mode Provost removes the selected tool's known API key variables from the child environment and never switches to metered mode on a retry. Check saved credentials, custom wrappers and any automatic paid overage settings separately.

After signing in with `provost tui`, use the owner commands in a shell without an agent token. Run `provost agents` to find the profile ID. For example, if the Product is Pebble and the profile ID is `codex`, run

    provost agents
    provost agent pebble
    provost agent pebble --profile codex
    provost agent pebble --billing subscription

The signed-in owner can read `/api/agents` and pass a profile ID as `agent_profile` to `/api/make` or `/api/change`. When changing a Product, supply its ID as both `product` and `thing`, with the current `rev` from `/api/configure`. Existing integrations that set the individual tool, command and model fields still work. Agent tokens including MCP clients cannot change who runs the Product.

**Use trusted machines and repositories.** Unattended Codex and Antigravity sessions run without approvals or a sandbox and inherit the machine’s environment. Codex reports usage at the end of a turn. Helpers and interrupted turns can be missing. Provost estimates using the selected model’s rate when known. Without an explicit model it assumes `gpt-6.2-astra`. An unpriced model has unknown cost, so a Provost budget alone cannot reliably limit spending. Check limits with the provider.

**To look first and spend nothing,** the person starts it with a stand-in for the agent and a home of its own:

    PROVOST_HOME=/tmp/provost-look PROVOST_AGENT=$PWD/kernel/fixtures/fake-agent.sh ./provost

The first screen says "A stand-in agent is playing". No model is called, every cost shown is made up, and Claude Code need not be signed in. A new Product from words is made and planned with canned replies; a repository of the person's own cannot be studied by the stand-in. Use another home for real work: Provost refuses to serve a stand-in's home with the real agent.

## To remove it

Stop it, then:

    rm -rf ~/.local/share/provost
    rm -f ~/.local/bin/provost ~/.local/bin/provost.new

and remove the clone. The second line is for a Provost that the one line installed; it does nothing where there is none. What the agents pushed to the Products' remotes stays there.
