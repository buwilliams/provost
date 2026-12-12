<p align="center"><img src="docs/readme/mark.svg" width="64" alt="The Provost mark"></p>

<h1 align="center">Provost</h1>

<p align="center">For the one-man software army. <b>Get your life back.</b></p>

**AI agents can work around the clock. You shouldn't have to.**

Provost lets you step away while AI coding agents build your software. When you come back, you can see what changed, whether it works the way you wanted, what it cost and where you're needed.

<p align="center"><img src="docs/readme/rink.jpg" alt="Two people roller-skating hand in hand under strings of lights" width="100%"></p>

## You + Provost + Agents

Dinner's ready. One agent has a question. Another says it's finished. You've got six conversations open and you're trying to remember which one has the test results.

Go have dinner. Provost keeps track of the work while you're away.

- **You** describe the result you want and set limits on time and spending.
- **Agents** plan the work, divide it up, build the software and test it against your goal.
- **Provost** keeps your instructions, test results and pending decisions together.

**The ultimate measure of Provost's success may be how little time you need to spend using it.**

## Come back after dinner

Suppose you're building a reading app. You asked for one thing.

> A reader can share a book with a friend in under a minute.

The heads-up display (HUD) shows all your projects in your browser or terminal. [Explore the HUD](docs/hud/README.md#using-the-hud-in-060).

![Provost showing example products, progress, completion estimates and decisions waiting for you](docs/readme/hud.png)

Select your reading app. Every planned Feature is done, but the latest test shows that **sharing a book took 75 seconds.**

Open the sharing Outcome. The agent's report says looking up a friend took 30 seconds. You can inspect the test or simply say, “Show recent contacts first and try again.”

The [contract](background.md#the-contract) organizes work around your intent and gives you a familiar path from a project down to a single test. The [metrics](background.md#the-metrics) summarize progress and cost. Agents coordinate their own work. You spend less time supervising them and still understand enough to decide what happens next.

## Get started

On Linux, macOS or Windows with WSL, install Git and sign in to Codex, Claude Code or Antigravity. In a terminal, run the installer and choose your agent and payment mode.

```sh
curl -fsSL https://raw.githubusercontent.com/buwilliams/provost/main/install.sh | sh
provost
```

With **Subscription**, Provost waits and retries automatically when your agent hits a usage limit. **Pay as you go** tracks API costs. [Check your account settings](RUNBOOK.md#how-you-pay).

**Agents can begin paid work as soon as you create a Product.** Use a trusted machine and repository. Unattended Codex and Antigravity sessions run without approval prompts or sandboxing. Cost estimates can miss work. [Check permissions and spending limits](RUNBOOK.md#choosing-an-agent-and-model).

1. On **Products**, press **a** to start from your own words or **b** to bring in a repository.
2. For a new Product, try the reading app example above. Choose **Start it**, then review **What Provost made of it**.
3. When you're ready to step away, press **q**. If work is running, choose **2** to keep it going in the background. Type `provost` when you return.

Change your agent, model or payment mode under **Configure → Coding agent**. New Runs use the new payment mode.

Prefer Google Chrome? Press **w**, then **2** in the terminal to create a browser setup link.

## Learn more

> As artificial intelligence becomes more capable, humans should be able to accomplish more with less effort while retaining their understanding and authority over the work.

[The story](background.md#the-story) · [The jobs](jobs.md) · [The design](design-process.md) · [The metrics](background.md#the-metrics) · [Build from source](RUNBOOK.md) · [Cloud setup](RUNBOOK-CLOUD.md) · [Repository guide](background.md#in-this-repository) · [MIT license](LICENSE)
