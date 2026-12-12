<p align="center"><img src="docs/readme/mark.svg" width="64" alt="The Provost mark: a pale disc in a dark rounded square"></p>

<h1 align="center">Provost</h1>

<p align="center"><b>You + Provost + Agents.</b><br><i>For the one-man software army. Get your life back.</i></p>

<p align="center">
  <a href="RUNBOOK.md"><b>Get going: the runbook</b></a> &nbsp;·&nbsp;
  <a href="RUNBOOK-CLOUD.md">In the cloud</a> &nbsp;·&nbsp;
  <a href="#the-story">The story</a> &nbsp;·&nbsp;
  <a href="#the-contract">The contract</a> &nbsp;·&nbsp;
  <a href="jobs.md">The jobs</a> &nbsp;·&nbsp;
  <a href="#further-reading">Further reading</a>
</p>

<p align="center"><img src="docs/readme/rink.jpg" alt="Two people on roller skates, hand in hand, under strings of bulbs at a roller rink" width="100%"></p>

**Install:** `curl -fsSL https://raw.githubusercontent.com/buwilliams/provost/main/install.sh | sh`, then type `provost`. Or hand [RUNBOOK.md](RUNBOOK.md) to your coding agent to build it from source.

**You + Provost + Agents.** You decide what is worth building and how much time and money to commit. Agents interpret your intent, plan and coordinate the work, build and run the software, and check whether it does what you wanted. Provost keeps your instructions, decisions and evidence together. Its heads-up display (HUD) lets you see how each Product is going and steer the work, from a whole Outcome down to one button.

> As artificial intelligence becomes more capable, humans should be able to accomplish more with less effort while retaining their understanding and authority over the work.

Understanding comes first. The **contract** organizes the work around what you want. The **metrics** condense many events into a few signals about progress. The **HUD** shows what needs attention and lets you follow a signal down to the evidence before you decide what to do.

<p align="center"><img src="docs/readme/house.jpg" alt="A lamplit house in cross-section: dinner waits on the table in one room while a developer swats at paper-dart agents in the next" width="100%"><br><sub><i>"Dinner's ready." &nbsp;·&nbsp; "One sec, honey, agents are misbehaving."</i></sub></p>

The name is from Latin *praepositus*, "placed in charge": in a university the president faces those who fund it, and the provost runs everything inside.

## Choose a coding agent

On first install in a terminal, pick Codex, Claude Code or Antigravity. Install and sign in to the tool you choose. For Codex, check with `codex login status`. You can also start from source with `PROVOST_AGENT=codex ./provost`.

In the browser or TUI, choose the agent and optional model when making or bringing in a Product. To change either later, open **Configure → Coding agent**. Leave Model blank to use the tool’s own default. New sessions use the new choice. Resumed sessions keep their original choice.

Use trusted machines and repositories. Unattended Codex runs disable approvals and sandboxing. Codex costs are estimates and can miss work. See [the runbook](RUNBOOK.md#choosing-an-agent-and-model) for limits and command-line use.

## The story

Provost comes out of the lessons its author learned over the past three years of building software with AI. The words in quotation marks are the author's.

1. **Prompt engineering.** It started here.
2. **Spec-based development.** Plain-language documents that a person and the AI could discuss, "as a sort of contract between us". Forge's README later called spec-driven designs "problematic for various reasons: The AI would lose track of important specs I gave it, new sessions didn't have my previous specs, and it would do a poor job of implementing ambitious goals".
3. **[Forge](https://github.com/buwilliams/forge), a Claude Code plugin.** It kept the specs so they did not have to be explained again, gave each piece of work to an agent with only the context it needed, and ran each task through implement, verify and commit.
4. **[Refine](https://github.com/buwilliams/refine).** The same ideas made formal and used in enterprise production, as a tool that coordinates agents and software delivery. Its principle: "Do not build anything that Agents can do." Its only goals were agent orchestration and infrastructure. It fell short for a solo developer working on a massive software project for an enterprise, here called the Proprietary Project. It "formalized the wrong jobs" and did some of the wrong jobs itself. It made important things too hard, such as having multiple variations of the same product and always experimenting. And it did not present a good HUD for the human.
5. **Provost.** A large Proprietary Project plus all the previous experiences gave birth to Provost. On the Proprietary Project a process was created, kept in a folder of its repository. Its structure changed "many times over". One of the reasons it has the shape of a project management system: "I need good feedback on the agent's work". There the Velocity question "grew over time", and "We didn't have Pace at the beginning and we did eventually". The contract "seems to be the primary lesson learned" from it.

## The contract

The most powerful lesson of the story is the interface. The interface is where a person and AI meet. A person can already do anything in a coding agent, but it is effortful and often unpleasant: "I could can everything I need to right here in this Claude Code session, but it is VERY effortful in large projects."

In Provost the interface is two things, the contract and the HUD:

- **The contract** flows from the Human to Provost to the Agents. It is the unifying structure.
- **The HUD** is what makes the effort low and comprehension easy.

The contract has one purpose: "The goal of the contract is to express human intent." It has levels because intent does: "User intent has levels (zoom in and out) so does the contract have levels." With a well-defined purpose, the one contract can be "human-friendly while also being an effective way to pass intent to agents".

The contract is for the human. Agents use it so you can understand the work in your own terms, however they organize it. The [jobs](jobs.md) show how that works.

The contract sits under the roles and the jobs, "importantly and probably hidden". In software development it has two parts:

| The project management structure | The metrics |
|---|---|
| Product > Outcomes > Releases > Features > Tasks | **Velocity** (the outer loop: time, cost, scope, quality) and **Pace** (the inner loop: loop time, convergence) |

The HUD is "the interface into the contract": where one sees each product in the contract's terms, how it is going, and whether one needs to step in.

<p align="center"><img src="docs/readme/hud.png" alt="The Provost HUD at its highest level: all products, each with Velocity, Pace, the estimate for completion and what needs you" width="100%"><br><sub><i>The HUD, as a UI in a browser, on made-up data: every product, its Velocity and Pace, and what needs you.</i></sub></p>

### The two interfaces

```
Human <- (Human Interface) -> Provost <- (Agent Interface) -> Agent
Human <------- a coding agent, opened from the HUD ---------> the code
```

The two parts in parentheses are the two interfaces. Getting those right is "very important".

- **The human interface** is the HUD and the Contract.
- **The agent interface** is the Contract, the Agent package and the Tools.

The Contract is the same on both sides: it applies "not just between humans and provost, but also provost to agents".

The second line is the direct way, around Provost: a button in the HUD opens your chosen coding agent in the Product's working copy, "so that we can do manual work as needed".

**The Agent package** is everything an agent is handed for its work. In the author's words: "The primary goal of the Agent Package is to transfer three things (situational awareness, user intent, and the current body of work)." Its five parts sit inside those three:

1. **Situational awareness** comes first. It orients the agent to what it is, what it is part of, and why.
   - **The Opening:** the first words the agent reads. A person is building this Product and has handed its running to Provost. Provost holds what the person intends as a contract, at every level, and hands the work to many agents. The agent sees where its Feature fits among the others. It reports back to Provost, so the person does not have to ask.
   - **The View up:** where the Feature sits: its Outcome and Release, and the other Features being worked beside it.
2. **User intent.**
   - **Your words:** what you said that stands at this Feature and above.
   - **The Documents:** that intent written down at each level, by you or by an agent, and marked which: the Feature's document, and the others named with where to read them.
3. **The current body of work.**
   - **The Standing:** where the work stands: open Tasks, earlier passes, what stopped it before, and what keeps going wrong: the errors and findings.

All of it is "so that an agent can work effectively on behalf of the human".

**The Tools** are Provost's own commands (an agent takes a Feature, records a Task, records a check, marks its Feature done: this is how it reports back) and the tools the machine already has (Codex, Claude Code, git, gh, fly, as you set them up).

### What it taught

Three lessons, the most powerful first:

1. **The Interface: the Contract and HUD.** The contract and the metrics come "from all the previous experience" and follow out of formalization: language is the natural interface, "but as math has shown it is inefficient thus a formality was born". The best interface into that formality is a HUD. People are visual; looking and talking are their natural ways. The HUD is designed "so that my life and jobs are easier". The essays on [the frame problem](https://buddy-williams.com/writings/frame-problem) and [the AI-native software company](https://buddy-williams.com/writings/ai-native-software-company) stand behind this, and [The Metrics That Contain Their Causes](https://buddy-williams.com/writings/scm-methodology) is related to the two measures.
2. **The Roles.** There are different roles: the human, the tool, and the agents. Here that is You + Provost + Agents.
3. **The Jobs to be done.** With the roles named, "the jobs to be done illuminates where each job that needs to be done lives". They are listed in [jobs.md](jobs.md), each set beside a month of real work.

### The lesson behind the lessons

This story is a meta-lesson about working with different actors, who are also observers. It is a classic management problem, but confused by the fact that AI agents do not share all the same characteristics as humans and possess properties that humans do not, so the management practices need to be reconsidered. It is further complicated by the fact that AI agents are a moving target as intelligence and capabilities grow.

The [design for coordinating work](design-process.md#how-agents-choose-and-report-work) lets the method change while the human keeps a familiar way to understand the result. In the author's words: "While this tool may eventually be replaced by superior AI, for now it is needed and can do real good."

## The design process

The author has been thinking about the design process for Provost. Perhaps, he says, it can be compressed into six steps:

1. Naming the actors: person, Provost, and agents.
2. Naming the interfaces between actors: the human interface and the agent interface.
3. Determining the jobs to be done, for both actors and interfaces.
4. Designing a contract that works for all actors.
5. Designing the HUD for the person.
6. Leveraging architecture from past systems.

"From this a system logically follows." He gives that kind of system a name: it could be called an "AI HUD", one level of abstraction above an agent and designed to be the interaction level for humans. Why humans need one, and who designs them, are in [design-process.md](design-process.md).

## The metrics

There are two metrics, one for each loop of the work. **Velocity** is the outer loop, "time, cost, scope, quality": is a Release delivering good work for the time and money it uses? **Pace** is the inner loop, "loop time, convergence": is each go of an agent at a Feature quick, and does the work it leaves behind shrink to nothing? The HUD shows one more figure beside them, the estimate for completion. The examples use a made-up Product, Lantern.

### Velocity

Velocity sets the share of time or money used against the share of good work delivered.

```
Velocity = the larger of (time used, cost used) - (scope done x quality)
quality  = correctness x speed
```

- **Time used:** days gone, divided by the days from the start to the due date.
- **Cost used:** what was spent since the Release began, divided by the budget that was left when it began.
- **Scope done:** Features done, divided by the Features in the Release. A Feature is done only when its Tasks are complete.
- **Correctness:** of the done Features, the share that passed their latest full check, the Product's own run of all its tests.
- **Speed:** how fast the product itself runs. Of each kind of speed check the Product has, the share that passed in its newest run, averaged over the kinds.

0 is on plan, below 0 is ahead, above 0 is behind.

Lantern's Release runs from 1 March to 20 March, and it is the end of 8 March: 8 / 20 = 0.400. The budget is $1,000, with $200 spent before the Release began and $600 spent now: 400 / 800 = 0.500. Four of 10 Features are done: 0.400. Three of the 4 passed: 0.750. The speed checks passed 9 of 10 and 7 of 10: 0.800. Quality is 0.750 x 0.800 = 0.600. Velocity is 0.500 - (0.400 x 0.600) = +0.260.

The HUD shows "+0.260 ~" with "behind" under it. A "~" after a figure means part of it is estimated, here the money spent. Until a check has run, quality counts as 1 and the HUD says "quality not measured". With no dates and no budget, it says "no figures yet". A Product's Velocity is the same sum over all its dated Releases together.

Time and budget are tracked at the Product and the Release. No agent is given a budget or a time of its own. Work stops when the time or the budget is reached, and goes on when you raise the budget or move the date.

### Pace

Pace has two parts, loop time and convergence. It is there so you know when to step in.

**Loop time** is how long the last pass took, beside your standard. A pass is one go of an agent at a Feature. It is counted in minutes, from the agent taking the Feature to its commit landing, less the minutes you had the work paused. The standard is yours, 60 minutes unless you change it. Nothing stops at it.

On Lantern, an agent takes a Feature at 09:00 and its commit lands at 10:10, with 15 minutes paused: 70 - 15 = 55. The HUD shows "55 min" over "standard 60 min", and a bar for each of the last ten landed passes with a dashed line at the standard.

**Convergence** is the other half of Pace: whether "findings, rules, errors continue to generate tasks", so you can see "between feature loops if it is continuing to grow or converge to zero". Each pass records its Tasks on its Feature. The figure is the Tasks this pass made, less the Tasks the pass before it made on the same Feature. Below 0, the pass made fewer Tasks than the one before. Above 0, it made more. The Feature has converged when a pass makes no Tasks and none are left open.

Four passes on one Lantern Feature make 5, 3, 1 and 0 Tasks. The first has nothing before it, so it reads +5, which is only its own count. The rest read −2, −2 and −1. The HUD shows the figure of the last landed pass under the Pace bars. After the fourth pass that is "convergence −1". Passes that make 2, then 3, then 3, with Tasks still open, are not converging. The Feature is going round without getting closer, and that is when to step in.

### The estimate for completion

```
estimate = today + Features left / ((Features done - Features regressed) / 3 days)
```

It counts the last three days, in Releases that have both dates. A Feature has regressed when it was done and is not done any more. Lantern has 6 Features left at noon on 9 March. In the last three days 4 were done and 1 went back: (4 - 1) / 3 = 1 a day, so 6 days. The HUD shows "03-15 ~" with "due 03-20" under it: month and day, five days ahead of the due date.

It always carries "~". The date is only the last three days' rate carried forward. It does not know how big each Feature is. With no net progress in three days it says "no date at this rate". With no dated Release it says "no figures yet".

The HUD also shows counts, such as "needs you" and "Features left". They are counts, not metrics.

## Further reading

- [The frame problem](https://buddy-williams.com/writings/frame-problem)
- [The AI-native software company](https://buddy-williams.com/writings/ai-native-software-company)
- [The Metrics That Contain Their Causes](https://buddy-williams.com/writings/scm-methodology), related to Velocity and Pace
- [The Moving Line](https://buddy-williams.com/writings/moving-line)
- [Living Above the Models](https://buddy-williams.com/writings/live-above)

## What the design must respect

- The effort is the problem, not the capability.
- "Do not build anything that Agents can do."
- The HUD holds still: "while an AI can make any HUD, if the HUD changes all the time, it requires too much System 2 thinking for humans to navigate".
- Collect nothing up front; learn it over time. Less is more. No distinction between experimenting and not.
- Velocity and Pace stay.

## In this repository

- [jobs.md](jobs.md): the jobs to be done, of the human, of Provost and of the agents.
- [design-process.md](design-process.md): how Provost was designed, in six steps, and the kind of system that follows.
- [research/architecture.md](research/architecture.md): the architecture Provost is built to.
- [research/variations/7-rail/](research/variations/7-rail/): the pictures its left rail was chosen from.
- [kernel/](kernel/): the kernel and its surfaces, one Rust workspace and one program, `provost`. [kernel/README.md](kernel/README.md) says what is built and how to run it.
- [hud/](hud/): the HUD as a UI, the pages the kernel serves to a browser.
- `provost tui`: the HUD as a TUI, the same pages in a terminal; its code is in the kernel's workspace ([kernel/crates/tui/](kernel/crates/tui/)).
- [RUNBOOK.md](RUNBOOK.md) and [RUNBOOK-CLOUD.md](RUNBOOK-CLOUD.md): the runbooks. Each is written to the coding agent you hand it to: the first sets Provost up on your own machine, the second on a host in the cloud.
- [deploy/](deploy/): what puts Provost on a host. [deploy/README.md](deploy/README.md) has the detail behind the cloud runbook.
- [scripts/](scripts/): `demo.sh` starts Provost on this machine with a made-up Product to look at.

To build and test it: `cd kernel && cargo build --release && cargo test --workspace`, and `cd hud && npm ci && npm run build && npm test` (two of the HUD's tests read the built pages, so build first). A few of the runner's tests are timed and may fail on a busy machine; such a test passes when run again alone (`cargo test -p provost-runner --test <name>`), and `--no-fail-fast` shows every failure, not only the first. To see it running: `scripts/demo.sh`.

The record of decisions and the studies behind the design are kept privately.

Provost is open source under the [MIT licence](LICENSE).
