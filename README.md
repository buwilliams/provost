<p align="center"><img src="docs/readme/mark.svg" width="64" alt="The Provost mark"></p>

<h1 align="center">Provost</h1>

<p align="center">For the one-man software army. <b>Get your life back.</b></p>

**AI agents can work around the clock. You shouldn't have to.**

[Website](https://provost.fly.dev/) · [Watch the film](https://provost.fly.dev/#film) · [Get started](#get-started)

Give Provost everything you know about what you're trying to accomplish. Let it figure out how to organize the work, accomplish it, and demonstrate that you got what you wanted.

Start with a conversation, a screen recording, a pile of documents or a few rough notes. **Sources** keeps the originals together. The Provost Agent organizes the work into a Product you can open and edit. Follow the links from the work back to the passage or moment that prompted it.

Step away. Come back. Understand what's happening at a glance. Stay in control.

**You can intervene without having to supervise.**

<p align="center"><img src="docs/readme/rink.jpg" alt="Two people roller-skating hand in hand under strings of lights" width="100%"></p>

## Go have dinner.

Dinner's ready. One agent has a question. Another says it's finished. You've got six conversations open and you're trying to remember which one has the test results.

Provost keeps track of the work while you're away.

- **You** decide what matters and set limits on time and spending.
- **Provost** keeps your words, Sources, decisions and evidence together so each agent can pick up where the last one left off.
- **Agents** [judge what’s relevant to your goal](design-process.md#where-judgment-belongs), decide how to achieve it, divide the work, build and test.

Open **Tasks** to see the next step, who owns it and the work it relates to. **Needs you** shows your part. **Activity** shows what changed and why.

When a Feature stalls, the coordinating agent investigates and changes approach. Open the [Feature](RUNBOOK.md#when-work-keeps-repeating) to see what worked, what remains and what the agent plans to try next.

## Come back after dinner.

Suppose you're building a reading app. You asked for one thing.

> A reader can share a book with a friend in under a minute.

Both Features passed their individual checks. Did you get what you wanted? **Sharing took 75 seconds.** Finding a friend took 30 of them.

![An example in the browser HUD showing two completed Features and a missed 60-second sharing goal](docs/readme/sharing.png)

In the [browser and terminal workspaces](docs/hud/README.md#using-the-hud), choose a Product in the left rail to open its menu, or choose **Provost** for work across Products. Open a record to see its details and actions.

**Open sessions** lists live agents across all Products. The tabs above the terminal show sessions for the current Product. The menu and session list each start with half the rail. Collapse either section to make room for the other. Select **×** on a tab or session row to detach and leave the agent running. Press **Ctrl+K** to find an agent, jump to a record or look up an action.

With **Linked** on, choosing a session opens its record and browsing selects that record’s live agent. Click **Linked** or press **F9** in the terminal to browse and switch agents independently. Use the jump arrow or **F10** to return to the session’s record.

Choose **View Runs** beside a conversation to see what happened. If a Run offers **Enter session**, you can join the agent doing the work and leave without interrupting it. [How sessions and Runs work](RUNBOOK.md#using-the-provost-agent)

You can inspect the evidence or tell the Provost Agent, “Show recent contacts first and try again.” Once the work and its checks pass, Provost marks the Release met. You can come back when you choose.

**Understanding comes before control.** The [contract](background.md#the-contract) organizes work around your intent. The [heads-up display](docs/hud/README.md#using-the-hud) and [metrics](background.md#the-metrics) condense what agents produce into a familiar structure you can understand and navigate.

## Get started

### Install

On Linux (x86-64 or ARM64) or Windows with WSL, install Git and sign in to Codex, Claude Code or Antigravity. On macOS, [build from source](RUNBOOK.md) (untested).

Run the installer, then choose your agent and how you pay.

```sh
curl -fsSL https://raw.githubusercontent.com/buwilliams/provost/main/install.sh | sh
provost
```

With **Subscription**, Provost waits and retries a Run automatically when your agent hits a usage limit. **Pay as you go** tracks API costs. [Check your account settings](RUNBOOK.md#how-you-pay).

### Start with what you have

Select **+ New Product** (**a** in the terminal) to open an empty Product with the Provost Agent. Start with a question. Drop a brief into the Product, open **Sources** and ask the Agent to work through it with you. You can develop a specification before deciding what to build.

For an existing Git repository, select **Bring in a Product** (**b**) and enter its folder or Git address. The Agent studies the repository and saves a draft specification and findings in Sources. A repository with a Provost record restores its existing work and controls.

### Start with a collection of Sources

1. On **Products**, press **s** for **Sources**. For Chrome, press **w**, then **2** for a browser setup link. In Chrome, choose **Provost**, drop files on the left rail, check the destination and choose **Save and organize**. To write what you want or record a voice note, choose **Open sessions → Add Sources**. You can start before naming a Product.
2. Provost saves files and recordings and asks the Agent to organize them automatically. For notes or links, choose **Save only** or **Organize with Agent**. Keep the tab open until your files are saved. Then you can close it while Provost works.
3. On **Products**, the Agent looks for a matching Product. When the material describes something new, Provost creates a paused Product with the system default agent. The Agent describes the Product, identifies Outcomes and groups the Features that serve them into a first Release. Open **Provost → Uploads** to go straight to it. In the terminal, press **u** from **Sources**. Changes to existing Products wait for you to apply them.
4. Open the Product, make any changes you want and choose **Start** when you want agents to begin work. Return to any Outcome to see how the result compares with your goal. Open **Sources** there to see where it came from or add what you learned.

Open a Product’s **Sources** tab to search its originals, working documents, specs and proposals in one list. Drop files on a record to give the Agent that context. To organize saved Sources together, return to **Add Sources** on **Products** and expand **Awaiting a Product**.

Provost keeps originals locally. Agents working on a Product can read the originals filed with their work, including passages earlier agents left out. Organizing sends available readings, previews and relevant work context to your [system default agent](RUNBOOK.md#agent-profiles) and may use credits. [See what Provost can read](docs/sources-media.md) and [how Provost organizes Sources](RUNBOOK.md#working-with-sources).

### Leave feedback in your running app

[Add one script tag on DEV](RUNBOOK.md#leave-feedback-on-dev) and choose **Show on DEV**. Point at a button or comment on the whole page. Press Enter and keep going. The Overlay saves each note in **Sources**. New Products automatically group nearby notes for AI review, which can use credits. In **Settings → Standing instructions → Overlay feedback**, you can turn analysis off or allow clear requests to start work. Existing Products keep saving only until you enable analysis. Open the note count to review it with the Agent, or switch to **Agent** for the conversation and change review.

### When you know what to build

Ask the Agent to organize the work, set your limits and say when to build. You can also choose **Start with a plan** in Chrome or **More** in the terminal to submit a specification or repository directly for planning. Choose **Plan with Agent** to review before implementation or **Start paused** to wait before planning.

**Repository study, planning and implementation can consume credits.** Use a trusted machine and repository. Unattended Codex and Antigravity sessions run without approval prompts or sandboxing. [Check permissions and spending limits](RUNBOOK.md#choosing-an-agent-and-model).

Press **Ctrl+]** to return from the Agent to the [terminal workspace](RUNBOOK.md#in-a-terminal-and-from-a-phone). Use **Ctrl+K** to search commands, **F3** to see live sessions across Products and **F4** to preview themes. Press **q** and, if asked, choose **2** to keep Provost running in the background. Type `provost` when you return.

## Come back to a version you can trust

Open a Product to see **Working**, **Main**, **DEV** and **Production**. You can tell what agents are building, which version passed its checks, what you can try and what customers are running. **Pause** a Product, Outcome, Release or Feature while you decide. Choose **Start** when you’re ready.

One Production destination follows verified `main` by default. You decide when to update `main`. [Delivery settings](RUNBOOK.md#delivery) let you automate verified updates or keep customers on different versions.

## Learn more

> As artificial intelligence becomes more capable, humans should be able to accomplish more with less effort while retaining their understanding and authority over the work.

**The ultimate measure of Provost's success is how little time you need to spend using it.**

[The story](background.md#the-story) · [The jobs](jobs.md) · [The design](design-process.md) · [The metrics](background.md#the-metrics) · [Build from source](RUNBOOK.md) · [Cloud setup](RUNBOOK-CLOUD.md) · [Repository guide](background.md#in-this-repository) · [MIT license](LICENSE)
