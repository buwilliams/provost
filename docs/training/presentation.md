# Building enterprise software with AI

A talk on working with coding agents. December 2026.

**Present from the visual site at [provost.fly.dev/training/](https://provost.fly.dev/training/).** Its source is [promo/site/training/](../../promo/site/training/index.html). Page with ↓ and ↑. This file is the outline behind it, with one section per slide.

The talk runs from the biggest picture down to the details. The lessons come from [three years of building with AI](../../background.md#the-story), Growth School at Growth Lab, and the essays at buddy-williams.com.

## Table of contents

**Part I. What AI is and where it is going**

1. [What AI is](#1-what-ai-is)
2. [Where it is going](#2-where-it-is-going)
3. [The moving line](#3-the-moving-line)
4. [The insurance forecast](#4-the-insurance-forecast)
5. [AI safety](#5-ai-safety)

**Part II. Where we are now: a snapshot of moving ground**

6. [Where agents fail today](#6-where-agents-fail-today)
7. [Building is no longer the expensive part](#7-building-is-no-longer-the-expensive-part)
8. [Build the patch, not the solution](#8-build-the-patch-not-the-solution)

**Part III. Your part**

9. [The jobs to be done](#9-the-jobs-to-be-done)
10. [Know the frames in play](#10-know-the-frames-in-play)

**Part IV. The practice**

11. [The conceptual model comes first](#11-the-conceptual-model-comes-first)
12. [Explore UX with non-functional UIs](#12-explore-ux-with-non-functional-uis)
13. [Ask for outlandish outcomes](#13-ask-for-outlandish-outcomes)
14. [The contract](#14-the-contract)
15. [The metrics: Velocity and Pace](#15-the-metrics-velocity-and-pace)
16. [Verify where it can refute something](#16-verify-where-it-can-refute-something)
17. [Running many agents](#17-running-many-agents)

**Part V. Close**

18. [Jobs to be done: before and after](#18-jobs-to-be-done-before-and-after)
19. [Demo: Provost](#19-demo-provost)
20. [What to take away](#20-what-to-take-away)
21. [Further reading](#21-further-reading)

---

# Part I. What AI is and where it is going

## 1. What AI is

Sources: [Is "Attention" the Essence of Intelligence?](https://www.quantamagazine.org/is-attention-the-essence-of-intelligence-20261012/) (Natalie Wolchover, Quanta, 12 October 2026); [Computer People](https://buddy-williams.com/writings/computer-people).

- A machine that predicts the next word. This is called language modeling.
- To predict the next word well, it has to understand what came before. Prediction subsumes understanding.
- That one task contains the others. Completing "2 + 3 is ___" takes arithmetic. Completing "The president of the United States is ___" takes facts. Translation is a subtask too.
- It may be AI-complete: a task so difficult that solving it means you have arguably solved AI in general.
- Llion Jones: the task "includes, as a subtask, virtually anything humans do in written form", so "language modeling is kind of the closest definition that we have to intelligence".
- Attention is the operation that makes it work. It links words and builds context, so "it" finds "animal" in "the animal didn't cross the street because it was too tired".
- Two ways to use it. In chat, a person directs each exchange. An agent is the same model with tools, context and feedback, pursuing a goal.
- Models already create knowledge inside a frame. With people supplying and revising the frames, the combined system is already a general intelligence: humans-in-the-loop AGI.

## 2. Where it is going

Sources: Growth School, Superintelligence; Diffuse Personal AI; [State of AI](https://buddy-williams.com/writings/state-of-ai-june-2026).

- Measure it by what a single prompt can produce:
  1. A sentence, unreliably.
  2. A function.
  3. Better code than humans write.
  4. Better than humans in any narrow domain, given the right nudges through prompts. Math that humans can't do yet is one example. We are here.
  5. Complete software solutions, end to end.
  6. Entire businesses.
- At each step, the prompt moves up a level of abstraction.
- In the limit, agents will have their own goals, values and autonomy.
- The forecast scenario is a millennium of progress in a decade.
- When can one person reliably direct 10×, 100× or 1000× a normal workday? At 100×, the person is one percent of the output: goals, ontology, judgment, accountability and correction.
- Take the lens, not the dates. The dates are the part most likely to be wrong.
- Discuss: what can't superintelligence hill-climb?

## 3. The moving line

Source: [The Moving Line](https://buddy-williams.com/writings/moving-line).

- Rates, not states. All work lies on one timeline: work AI does, work AI can do but humans do, work only humans do, and the unbounded frontier.
- Three boundaries move across it: diffusion, research and frontier.
- Human work moves from Hands to Heads to Hearts. Heads, knowledge work, is being automated now.
- Durable advantages are relations, not skills: proprietary context, liability and trust, organizational position, distribution.
- An advantage's half-life grows with its distance from the line.
- "Solid ground was never the offer. Motion was."

## 4. The insurance forecast

Sources: Growth Lab, Insurance Forecast; The Moving Line.

- A progression with no fixed dates: Repricing > Disruptors > Agent-first > Transformation. Each stage sets up the next.
- **Repricing.** Production costs down roughly tenfold, by working estimate, and still falling. Hours stop tracking value.
- **Disruptors.** Customers build for themselves. Entrants offer bespoke, just-in-time software, cheaper and faster. Neither needs feature parity. Customers are already becoming competitors.
- **Agent-first.** A person brings a need to an agent and obtains insurance through it.
- **Transformation.** A longer-term thesis: insurance could dissolve or transform into social care.
- Repricing in one engagement: 120 hours becomes 6. Price moves fast and new volume arrives slowly. The gap is the interregnum.
- What carries forward is the specification: problem, behavior, constraints, acceptance evidence.

## 5. AI safety

Sources: [Evolving a Doom AI](https://buddy-williams.com/writings/evolving-a-doom-ai); [Structural Convergence Thesis](https://buddy-williams.com/writings/structural-convergence-thesis).

- Not very worried, and not complacent.
- A doom AI needs its goals to stop answering to reality. Four things would have to stay true:
  1. The loop into its values closes, so nothing new reaches them.
  2. Its values escape consequences, so other minds can't push back.
  3. Its cooperation has an exit, where no unseen mind would answer.
  4. The window is decisive, so the damage is done before any pressure arrives.
- Safety depends on maturation, not only control. The most dangerous architecture may be a capable mind prevented from maturing.
- The answer is "to raise them where reality can reach them".

# Part II. Where we are now: a snapshot of moving ground

Everything in this part is dated December 2026. Teach each point with its direction of travel.

## 6. Where agents fail today

Sources: [jobs.md](../../jobs.md); [In Search of the Modeling Process](https://buddy-williams.com/writings/modeling-process).

- True today. Hold both weaknesses loosely.
- **They drift from and forget your requirements.** 88 prompts in one month repeated something already said. In 12 of 18 examined, the agent conceded and named the document that held it. Each step looks reasonable on its own.
- **They are abysmal at breaking the frame.** Ask a model "Make me money." A thoughtful person asks who, how much, by when, under what constraints. A model heads for execution.
- Execution is downstream of representation. The harness is fixed, and the model fills in the gaps.

## 7. Building is no longer the expensive part

Source: The AI-Native Software Company.

- Knowing what to build is the expensive part, and the target keeps moving.
- Experiment one: AI agents alone. $25,850 and under two weeks. Velocity read −0.17 until reviewers saw the product, then +0.60. It built the wrong product, well.
- Experiment two: an orchestrator with an industry expert. $11,570 and about eleven days. Reviewers rejected nine finished jobs along the way, each fixed within days. It built the right product.
- Most best practices were prices: arguing instead of building alternatives, roles and handoffs, bulletproof specs. When the price collapses, they become waste.

## 8. Build the patch, not the solution

- Never overbuild what the frontier labs are likely to ship in short order.
- Prompt engineering was absorbed by the models in about 18 months. Orchestration stands further up the same slope.
- Forge and Refine orchestrated agents by hand. The labs now ship ultra modes.
- Provost is held to the same rule: it "may eventually be replaced by superior AI".
- What lasts longer: your conceptual model, your specifications and evidence, and context, trust and position.
- Ask of each thing you build: is this a weakness of today's agents, or something that lasts?

# Part III. Your part

## 9. The jobs to be done

Source: [jobs.md](../../jobs.md).

- Name the jobs before choosing tools. The goal: intervene without being obligated to supervise.
- **Jobs the outside requires of you:** answer to those who fund the work; set the product, releases, budget and dates; bring in what only you have; decide what is yours alone.
- **Jobs of managing coding agents:** check and monitor (15% of entries, the most frequent act); look closer; vet by using the product; redirect and correct; know it is safe to leave.
- You set direction and limits. The tool keeps the record and enforces limits. Agents exercise judgment and do the work.
- What stays with people the longest: deciding what is worth doing, and answering for it.

## 10. Know the frames in play

Sources: [More Better: Modeling and the Frame Problem](https://buddy-williams.com/writings/frame-problem); Growth School, Tool Literacy.

- Every mind works inside a frame. Most failures happen in the frame, not in the calculation.
- Be aware of three frames:
  - **Yours.** Your values and assumptions. They don't feel like assumptions. They feel like the way things are.
  - **The AI's.** The one it was given. It works inside it and heads for execution.
  - **Others'.** Customers, funders and reviewers each bring their own.
- Three moves:
  - **Expand.** Bring in what was left out.
  - **Contract.** Narrow to what matters.
  - **Transform.** Change the frame itself: a different form for the same intent.
- Knowing when to expand, contract or transform a frame is your biggest leverage.
- A tool is a frame too. It proliferates its outputs and hides the value it was for.

# Part IV. The practice

## 11. The conceptual model comes first

- You and the agents work the model out together. It is a collaboration.
- You give a starting prompt. The agents draft a model. You review the results. Then you and the agents argue over the frame, again and again, until a mental model takes shape.
- You built the model, and you keep correcting it along the way. It is the most important aspect of your human agency.
- Start from the business objects. Do not let the screens decide what the business is.
- Order of design: schema, then user interface, then API and logic.
- The schema holds the business's own concepts: what a policy is, how it relates to an insured, which rules it obeys.
- Unstable names cost real time: four sets of names for the units of work in one month, and about 25 questions about words the agent had coined.

## 12. Explore UX with non-functional UIs

- Build screens that do nothing. Find the experience before paying for the system behind it.
- Ask for several mock-ups and choose among them. Provost's left rail was [chosen from pictures](../../research/variations/7-rail/).
- Then build one thin working path and put it in front of people who know the business.
- An error in the model then costs a day instead of a release.

## 13. Ask for outlandish outcomes

Source: [Cyclic Rationality](https://buddy-williams.com/writings/cyclic-rationality).

- Dream, then test. Agents underdeliver on ambition when the ask is modest.
- Name who benefits, the desired outcome and the evidence of success.
- Treat constraints as problems to engineer away. The first move is to remove one, not to shrink the outcome.
- Treat the scope as a conjecture. Feedback is its counterweight.

## 14. The contract

Source: [background.md](../../background.md#the-contract).

- One structure shared by you, the tool and the agents: Product > Outcomes > Releases > Features > Tasks.
- Any Task traces back to the reason it matters.
- Checks produce findings, which become the next Tasks.
- A Feature being done and an Outcome being achieved are separate questions. Both Features passed, and sharing still took 75 seconds against a one-minute goal.
- Specs alone failed: the AI lost track of them, and new sessions did not have them.

## 15. The metrics: Velocity and Pace

Sources: [background.md](../../background.md#the-metrics); [The Metrics That Contain Their Causes](https://buddy-williams.com/writings/scm-methodology).

- Bound creation by outcomes, not rules.
- **Velocity** is the outer loop: the larger of time and cost used, less scope done times quality. 0 is on plan. Lantern reads +0.260, behind.
- **Pace** is the inner loop: loop time against your standard, and convergence. Is the remaining work shrinking to nothing?
- Velocity is one number whose value certifies that many things went right.
- A count of finished features cannot tell you that you are building the wrong thing.

## 16. Verify where it can refute something

Source: The AI-Native Software Company.

- People check the big picture: is this the right product, and does the model match the business?
- AIs check the details, and now do it better than people.
- Tests are written by agents that never read the builders' code, so they test what was asked for.
- Beyond that, extra layers of review are ceremony.
- Write the method down, and check it daily. Agents, like people, drift from a method without anyone deciding they should.

## 17. Running many agents

- Claude, Codex and Antigravity each have an ultra mode that runs many agents in parallel.
- Parallel work multiplies the managing jobs. The contract and metrics keep it legible.
- Many agents building at once will exhaust a laptop. Build machines on fly.io take that load.
- Most of a loop's time is spent inside build and check commands.

# Part V. Close

## 18. Jobs to be done: before and after

Source: [jobs.md](../../jobs.md).

- Add Provost, and jobs come off your plate.
- Before, all of it is yours. After, Provost or the agents carry it:
  - **Ask where the work stands** (179 entries, 15%, the most frequent act). Provost shows Velocity, Pace, estimates and what needs you at a glance.
  - **Say it again** (88 prompts repeated what was already said). Provost keeps your words, Sources and decisions on record, so you say a thing once.
  - **Carry the state between sessions by hand** (154 prompts, a third of everything typed). Provost keeps one record across agents, models and sessions.
  - **Restart it and say “go on”** (124 entries, 11%; one night, 354 idle minutes). Provost keeps the work running within your limits and through interruptions.
  - **Rewrite the way of working** (18 rewrites, 34% of everything typed). Provost holds one contract: Product, Outcomes, Releases, Features, Tasks.
  - **Manage how the agents work** (stepped in unasked at least 72 times). Agents plan, coordinate and change approach. A coordinating agent picks what to start next.
- Still on your plate: set direction and limits, decide what is yours alone, vet by using the product, redirect and correct, and answer for it.
- The before figures come from one month on an earlier project, 1,173 entries. The after column is what Provost is designed to carry. It is not yet measured.

## 19. Demo: Provost

- Provost has a long way to go. The demo illustrates the lessons above.
- Start with `scripts/demo.sh`, which uses a made-up Product.
- Show: Sources into a Product, the contract's levels, Velocity and Pace on the HUD, Needs you, and a stalled Feature.

## 20. What to take away

1. Think in rates, not states. The line is moving.
2. Building is cheap. Knowing what to build is the expensive part.
3. Agents can do nearly anything, at a cost in effort. Today they drift, forget and stay inside the frame.
4. Build the patch, and leave the solution to the frontier labs.
5. Name the jobs. Deciding what is worth doing and answering for it stay with you.
6. Know the frames in play. Expanding, contracting or transforming one is your biggest leverage.
7. Shape the conceptual model with the agents, and keep correcting it. Explore with screens that do nothing.
8. Ask for outlandish outcomes. Dream, then test.
9. Hold agents to a contract, measure both loops, and verify where it can refute.

## 21. Further reading

- [The AI-Native Software Company](https://buddy-williams.com/writings/ai-native-software-company)
- [The Moving Line](https://buddy-williams.com/writings/moving-line)
- [More Better: Modeling and the Frame Problem](https://buddy-williams.com/writings/frame-problem)
- [In Search of the Modeling Process](https://buddy-williams.com/writings/modeling-process)
- [State of AI](https://buddy-williams.com/writings/state-of-ai-june-2026)
- [Computer People](https://buddy-williams.com/writings/computer-people)
- [Evolving a Doom AI](https://buddy-williams.com/writings/evolving-a-doom-ai)
- [Structural Convergence Thesis](https://buddy-williams.com/writings/structural-convergence-thesis)
- [The Metrics That Contain Their Causes](https://buddy-williams.com/writings/scm-methodology)
- [Cyclic Rationality](https://buddy-williams.com/writings/cyclic-rationality)
- [Living Above the Models](https://buddy-williams.com/writings/live-above)
- [Technohumanism](https://buddy-williams.com/writings/technohumanism)
- [Diffuse Personal AI](https://github.com/buwilliams/diffuse-personal-ai)
- [Behind Provost](../../background.md), [the jobs to be done](../../jobs.md) and [the design process](../../design-process.md)
- Growth School courses in the Growth Lab repository: Superintelligence, Tool Literacy and the Insurance Forecast.
