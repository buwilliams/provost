# The design process

See also [Coding agents as first-class sessions](docs/agent-sessions.md), which explains how to enter a coding agent’s work from the HUD.

[External sources and management plugins](docs/external-management.md) is a proposal for connecting Provost execution to an organization’s choice of management tool.

The author has been thinking about the design process for Provost. Perhaps, he says, it can be compressed into six steps. This page gives the steps, and then the kind of system he says follows from them. The words in quotation marks are his. See [what Provost does](README.md) and [the story behind it](background.md#the-story).

> As artificial intelligence becomes more capable, humans should be able to accomplish more with less effort while retaining their understanding and authority over the work.

Understanding comes first. The contract organizes information around your intent and gives you a structure you can understand and navigate. Metrics compress many events into a few signals. The HUD shows you what matters at the level you choose, with the evidence close at hand. Together they let you decide whether to act.

## From an idea to working software and back

Sources are the Product’s body of knowledge. Work with the Agent to develop a specification, drawing on originals, research, feedback and evidence. For existing software, the Agent can locate a specification or reconstruct one and identify where the software differs from it.

When you know what you want to accomplish, the Agent translates your intent into the Contract or revises the existing one. You can inspect and intervene at any level. Agents build and verify the work you authorize. What you learn from the result informs the next revision of the specification.

You can delegate the entire loop in one request or spend as long as you need on a single question. Exploring an idea creates no obligation to plan or build it.

## Where judgment belongs

**Provost preserves information, organizes work and maintains continuity. Agents exercise judgment.**

Provost gives agents the information, context and capabilities they need to understand and accomplish what you want. Agents judge what the information means, which parts matter, how they relate and what to do within the authority you give them.

As artificial intelligence becomes more capable, reconsider which responsibilities agents can take on.

> Are we implementing something that requires intelligence? If so, could we instead give the agent the information and capabilities necessary to do it well?

## The six steps

### 1. Naming the actors: person, Provost, and agents

The person sets the direction and limits and can intervene at any time. Agents plan, coordinate and do the work. They check the result against the person's intent, address gaps and show the evidence. Provost preserves the contract and gives the person one place to understand and steer the work without having to supervise it.

### 2. Naming the interfaces between actors: the human interface and the agent interface

An interface is where two actors meet. Three actors in a row give two of them:

```
Human <- (Human Interface) -> Provost <- (Agent Interface) -> Agent
```

The human interface is between the person and Provost. The agent interface is between Provost and the agents. See [The two interfaces](background.md#the-two-interfaces) for what each contains.

### 3. Determining the jobs to be done, for both actors and interfaces

A job to be done is something an actor needs to get done, stated plainly, before anything is built to do it. In the author's words, "the jobs to be done illuminates where each job that needs to be done lives". For Provost they are listed in [jobs.md](jobs.md), for the person, for Provost and for the agents, each set beside a month of real work.

Suppose you share a research paper because one observation helps explain a problem. You may even disagree with the authors' conclusion. Provost keeps the paper and your words together. The agent uses that context to judge what bears on the work. Later agents can return to the paper and reconsider the first agent's interpretation.

### 4. Designing a contract that works for all actors

Design the contract around two questions. Can you see how the work relates to what you asked for? From any point, can you tell where you are, find the details and return to the larger goal?

In Provost, people and agents share the same levels (Product > Outcomes > Releases > Features > Tasks) and two metrics, Velocity and Pace. See [The contract](background.md#the-contract) for how they fit together.

### 5. Designing the HUD for the person

A HUD (heads-up display) is a display that shows what one needs at a glance. In Provost it is "the interface into the contract": each product, how it is going, and whether the person needs to step in. It is there to make the effort low.

### 6. Leveraging architecture from past systems

The architecture was not started from nothing. It comes after the author's earlier tools, [Forge](https://github.com/buwilliams/forge) and [Refine](https://github.com/buwilliams/refine), and a real product built with agents. [research/architecture.md](research/architecture.md) lists what is carried from Refine and from that product, each lesson kept, changed or dropped, with its reason.

## The AI HUD

"From this a system logically follows." Here that system is Provost. The author says it could be called, as a category, an "AI HUD". He sets it against an agent. An agent is a harness around an LLM that supports tool calls. An AI HUD is "one level of abstraction higher", designed to be the interaction level for humans.

## How agents choose and report work

A Run can cover several Features. The agent chooses how to work, while the contract keeps each Feature visible.

**The contract is for the human.** You decide what matters and set the limits. The coordinating agent chooses which eligible Features to take, in what order, which belong together and when to delegate. It can change the method as it learns. Grouping work leaves your scope, priorities, quality requirements, permissions, budget and dates in force.

**Explain shared work once.** A Run is a record of activity. It can touch several Features, and a Feature can span several Runs. Keep Product, Outcome, Release, Feature and Task as the levels you navigate. You should be able to understand any of them without reading a Run.

For example, a coordinating agent picks two Features that share the same invitation flow. The agent's write-up on RUN-42 might read like this.

> New readers can now find Share immediately. Sending an invitation still takes 75 seconds against the one-minute goal. Most of the delay is in address lookup. We’ll try the existing address book next. No decision is needed from you.

| Where you look | What you learn |
|---|---|
| Outcome | Sharing takes 75 seconds. The goal is under a minute. |
| FEA-8 · Find Share | Done. New readers found the control in the usability check. |
| FEA-9 · Send an invitation | Still in progress. Address lookup is slow. The remaining Task and timing check are here. |
| RUN-42 | The shared explanation, with links to both Features and their evidence. |

**Keep the facts at their source.** Each Feature keeps its own status, Tasks, checks and passes. Link it back to the Run. Attach a shared check to each Feature it covers with its individual result. Count the cost of the Run once. Measure Pace for each Feature from when its work begins. If the Run stops early, preserve recorded results and show what remains unverified.

**Compare each pass with the best demonstrated result.** Say what the agent tried, which requirements the evidence supports, what regressed or remains untested and what to try next. Preserve the commit and evidence together. Recheck earlier successes after changing the design. Fewer open Tasks can accompany a worse result.

**Change course when progress stalls.** The coordinating agent owns [the investigation](jobs.md#when-a-feature-stalls) across Runs. It can look for a common cause, challenge a test, simplify the design, seek independent judgment or compare authorized Variations against the same criteria. Choose the approach that makes sense within the limits. If the investigation itself repeats, change how the problem is being investigated. A pause, a new plan or a decision leaves the original requirements in force unless the person changes them.

**Keep checking the Outcome.** As evidence comes in, the agent compares the result with the person's intent. Even a passing check can miss the point. If a timing test starts after address lookup, explain the gap and measure the whole job. Correct what is within scope. When a decision belongs to the person, present the tradeoff and a recommendation where the person is already looking.

**Test the design by returning to the work.** Can you tell what changed, how you know, what comes next and whether you need to act? Can you see a missing measurement or a failure even if the shared summary sounds positive? Try this in both forms of the HUD, then follow the evidence down to a single check.

**Check whether recovery helps.** Compare Features of similar scope under the same acceptance criteria before and after a change. Include unfinished work. Look at typical attempts and elapsed time as well as the slowest tenth. Check [the recovery rate](kernel/README.md#runs), cost where known, owner decisions and occasions when you had to step in. Verify quality against the original requirements. An earlier history without pass reports can show time and repeated work but cannot tell us which strategy would have finished sooner.

**Why count landed passes separately?** In one Product's history, 42 Features had 151 attempts and 73 landings. Thirty-three Features reached two launches. Only 14 reached two landings. Among the 17 that finished, the median was four attempts and the 90th percentile was ten. One unfinished Feature went from 18 open Tasks to seven while a full check still reported a miss for that Feature. Another reached Done after eight landings despite initially adding work.

Replaying the previous Task warning at each landing gave 28 warnings on ten Features. Eight subsequently reached Done with a complete passing result for the Feature. Two remained open. This is a historical comparison. It cannot show how much an investigation helped or whether the trial thresholds of two, four and six passes are optimal.

**Replace a workflow everywhere people use it.** Follow the same job through creation, import, an existing Product and recovery after a restart. Check the browser, terminal, commands and documentation. When Agent profiles replace editing a command and model, a person should choose a saved profile the same way on an existing Product as on a new one. Keep previously saved settings usable.

### Before simplifying the HUD further

[Coming back to Provost](docs/hud/README.md) describes both HUDs and includes the earlier interactive design study.

Start with a person returning after a day away. Give them a Product where all Features are done, the Run report sounds positive, and the latest acceptance check missed the goal. Ask them to find the gap, inspect the evidence, and decide whether to intervene. Repeat with a healthy Product and an interrupted Run.

| What the person needs to do | What must stay easy to find |
|---|---|
| Decide whether to step in | The intended result, current evidence, uncertainty, spending limits and decisions waiting on them |
| Understand a problem | The affected Outcome, individual Feature results, checks and the shared explanation |
| Change course | Correct the work at its level, pause, resume, stop a Run, try a variation or open a session |
| Verify the change | See what the agent understood, what changed and how to try it |

Try the same jobs in the browser and terminal. Note where the person hesitates, misses a warning, goes back or has to ask an agent. Try moving repeated detail behind an existing link first. Before removing a control, demonstrate the remaining route to the action, including on a small screen and with the keyboard. Keep a change only if people can still spot the problem, understand it and act.

## Why humans need one

Humans need specialized HUDs because their characteristics are somewhat different from those of AIs. He names three differences. The third is about frames. A frame is what a model of a situation takes in and what it leaves out; the frame problem is how any reasoner decides which of the unlimited facts about a situation are relevant. It is the subject of his essay [The frame problem](https://buddy-williams.com/writings/frame-problem).

| | Humans | AIs |
|---|---|---|
| **Context window** | Small, "so we create abstractions and shortcuts". | Large, so an AI's abstractions and shortcuts have more resolution than a human's. |
| **Expertise** | A narrower set. | A richer set than a human can maintain. An AI can be a domain expert across many fields. |
| **Frames** | Much better at designing frames, selecting frames and breaking frames, "while never escaping frames". | Do this less well. |

He writes: "All of this is meant to convince me that a HUD will continue to be needed."

## Who designs them

He believes HUDs will eventually originate as a job done by AIs. Currently a human is needed to design them. So designing them to serve people is "a natural job for humans to consider doing for the meantime". Obviously, AI is used through that designing process, as the author was using it when he wrote this down.

## Where the insight comes from

In his words, "design insight (magic!)" occurs when one must declare the jobs to be done for humans, because one can be aspirational.

He agrees with Sam Altman on this point: in the author's paraphrase, we are not being creative enough. Even Provost, he says, is just one step on a path to much more sophisticated solutions and possibilities.
