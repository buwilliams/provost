# The design process

The author has been thinking about the design process for Provost. Perhaps, he says, it can be compressed into six steps. This page gives the steps, and then the kind of system he says follows from them. The words in quotation marks are his. What Provost is, and the story behind it, are in the [README](README.md).

## The six steps

### 1. Naming the actors: person, Provost, and agents

An actor is anyone, or anything, that does part of the work. Here there are three: the person who sets the direction and judges the value of the result, the agents that plan, coordinate, build and evaluate the work, and Provost, which preserves the contract and gives the person one place to understand and steer the work. The README writes it as **You + Provost + Agents**.

### 2. Naming the interfaces between actors: the human interface and the agent interface

An interface is where two actors meet. Three actors in a row give two of them:

```
Human <- (Human Interface) -> Provost <- (Agent Interface) -> Agent
```

The human interface is between the person and Provost. The agent interface is between Provost and the agents. What each is made of is in the README, under [The two interfaces](README.md#the-two-interfaces).

### 3. Determining the jobs to be done, for both actors and interfaces

A job to be done is something an actor needs to get done, stated plainly, before anything is built to do it. In the author's words, "the jobs to be done illuminates where each job that needs to be done lives". For Provost they are listed in [jobs.md](jobs.md), for the person, for Provost and for the agents, each set beside a month of real work.

As agents improve, revisit who does each job. An agent can judge how to achieve an Outcome and recommend changing the plan. Provost keeps the original request, the recommendation and the decision available to everyone who needs them. The human can see and change the direction at any level.

### 4. Designing a contract that works for all actors

A contract is the one structure that all the actors work in. Its purpose: "The goal of the contract is to express human intent." In Provost it is the project management structure (Product > Outcomes > Releases > Features > Tasks) and two metrics, Velocity and Pace, the same from the person to Provost and from Provost to the agents. The README has it in full, under [The contract](README.md#the-contract).

### 5. Designing the HUD for the person

A HUD (heads-up display) is a display that shows what one needs at a glance. In Provost it is "the interface into the contract": each product, how it is going, and whether the person needs to step in. It is there to make the effort low.

### 6. Leveraging architecture from past systems

The architecture was not started from nothing. It comes after the author's earlier tools, [Forge](https://github.com/buwilliams/forge) and [Refine](https://github.com/buwilliams/refine), and a real product built with agents. [research/architecture.md](research/architecture.md) lists what is carried from Refine and from that product, each lesson kept, changed or dropped, with its reason.

## The AI HUD

"From this a system logically follows." Here that system is Provost. The author says it could be called, as a category, an "AI HUD". He sets it against an agent. An agent is a harness around an LLM that supports tool calls. An AI HUD is "one level of abstraction higher", designed to be the interaction level for humans.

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
