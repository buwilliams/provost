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

11. [The conceptual model comes first](#11-the-conceptual-model-comes-first)
12. [Explore UX with non-functional UIs](#12-explore-ux-with-non-functional-uis)
13. [Ask for outlandish outcomes](#13-ask-for-outlandish-outcomes)
14. [Verify where it can refute something](#14-verify-where-it-can-refute-something)
15. [Running many agents](#15-running-many-agents)

**Part IV. The gap**

16. [The same jobs, with Provost](#16-the-same-jobs-with-provost)
17. [The contract](#17-the-contract)
18. [The metrics: Velocity and Pace](#18-the-metrics-velocity-and-pace)
19. [Demo: Provost](#19-demo-provost)

**Part V. Conclusion**

20. [Conclusion](#20-conclusion)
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

- Your work is far more than prompting and coordinating agents. Without a tool, all 22 of these jobs are yours. The goal: intervene without being obligated to supervise.
- **Answer to the outside:** answer to those who fund the work; set the product, releases, budget and dates (50 entries); bring in what only you have (107 entries); decide what is yours alone (279 choices put to one owner in a month).
- **Direct the work:** start work; prompt and coordinate the agents, which is what most people think the job is (16 of 19 hand-overs carried by hand); redirect; correct (96 entries); try variations and choose; shape the way of working (18 rewrites, 34% of everything typed).
- **Know where it stands:** check and monitor (179 entries, 15%, the most frequent act); look closer (62 entries); vet by using the product (69 entries); measure progress; know it is safe to leave; debug and dive into the detail.
- **Keep it all going:** remember, and say it again (88 prompts); carry the state between sessions (154 prompts, a third of everything typed); keep the record; give each agent the right context; restart it and say “go on” (124 entries, 11%; one night, 354 idle minutes); hold the limits.
- And away from the sessions: use the product, read, think, meet.
- The figures come from one month of one owner's work with agents and no such tool, 1,173 entries.

## 10. Know the frames in play

Sources: [More Better: Modeling and the Frame Problem](https://buddy-williams.com/writings/frame-problem); Growth School, Tool Literacy.

- Every mind works inside a frame. Frame failures have high reputation and financial cost, while implementation and calculation errors are cheap.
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

## 14. Verify where it can refute something

Source: The AI-Native Software Company.

- People check the big picture: is this the right product, and does the model match the business?
- AIs check the details, and now do it better than people.
- Tests are written by agents that never read the builders' code, so they test what was asked for.
- Beyond that, extra layers of review are ceremony.
- Write the method down, and check it daily. Agents, like people, drift from a method without anyone deciding they should.

## 15. Running many agents

- Claude, Codex and Antigravity each have an ultra mode that runs many agents in parallel.
- Parallel work multiplies the managing jobs. That is where the gap shows.
- Many agents building at once will exhaust a laptop. Build machines on fly.io take that load.
- Most of a loop's time is spent inside build and check commands.

# Part IV. The gap

## 16. The same jobs, with Provost

Source: [jobs.md](../../jobs.md).

- Today's agents leave a gap: they forget, drift and keep no record of their own. Provost is a patch that fills it.
- A tool is not required. Provost can take 9 of the 22 jobs off your plate, and the other 13 get lighter. It either removes or lightens the effort of managing a large software product.
- **Off your plate, to Provost:** shape the way of working (one contract that holds still); measure progress (Velocity and Pace, from the record); remember (you say a thing once); carry the state between sessions; keep the record; give each agent the right context; restart it and say “go on”; hold the limits (you set them, Provost enforces them).
- **Off your plate, to agents:** prompt and coordinate the agents. A coordinating agent picks what starts next.
- **Lighter, answering to the outside:** Provost supplies the figures in real time, so you do not have to invent a system to track them. Answer to those who fund the work (live figures); set the product, releases, budget and dates (tracked against the plan as work lands); bring in what only you have (kept as Sources, linked to the work); decide what is yours alone (Needs you brings each one, with the evidence).
- **Lighter, knowing where it stands:** check and monitor (the HUD shows it at a glance); look closer (one structure to move through); vet by using the product (the Provost overlay lets you leave feedback right in your product's web UI); know it is safe to leave (your limits are enforced); debug and dive into the detail (enter the agent's session).
- **Lighter, directing the work:** Provost offers these as built-in capabilities, so you do not have to invent them. Start work from Sources; redirect and correct at any level; try variations and choose.
- You set direction and limits. Provost keeps the record and enforces limits. Agents exercise judgment and do the work.
- What stays with people the longest: deciding what is worth doing, and answering for it.
- Every job here can be done by hand, and was. This is what Provost is designed to carry. It is not yet measured.

## 17. The contract

Source: [background.md](../../background.md#the-contract).

- **The gap it fills:** big software is hard to follow. A person can do everything in a coding agent session, but it is very effortful in large projects.
- The contract is for the human. It organizes the work around your intent and gives you a predictable structure you can understand and navigate: Product > Outcomes > Releases > Features > Tasks.
- Agents report in the same terms, even when they change how they organize the work.
- Any Task traces back to the reason it matters.
- Checks produce findings, which become the next Tasks.
- A Feature being done and an Outcome being achieved are separate questions. Both Features passed, and sharing still took 75 seconds against a one-minute goal.
- Specs alone failed: the AI lost track of them, and new sessions did not have them.

## 18. The metrics: Velocity and Pace

Sources: [background.md](../../background.md#the-metrics); [The Metrics That Contain Their Causes](https://buddy-williams.com/writings/scm-methodology).

- **The gap it fills:** nothing shows where the work stands, so you have to ask.
- Bound creation by outcomes, not rules.
- **Velocity** is the outer loop: the larger of time and cost used, less scope done times quality. 0 is on plan. Lantern reads +0.260, behind.
- **Pace** is the inner loop: loop time against your standard, and convergence. Is the remaining work shrinking to nothing?
- Velocity is one number whose value certifies that many things went right.
- A count of finished features cannot tell you that you are building the wrong thing.

## 19. Demo: Provost

- Provost has a long way to go. The demo illustrates the lessons above.
- Start with `scripts/demo.sh`, which uses a made-up Product.
- Show: Sources into a Product, the contract's levels, Velocity and Pace on the HUD, Needs you, and a stalled Feature.

# Part V. Conclusion

## 20. Conclusion

The talk in four lines, from the biggest picture down to the gap.

1. **The line is moving.** AI takes on more of the work each year. Think in rates, not states.
2. **Building is cheap.** Knowing what to build is the expensive part. Agents still drift, forget and stay inside the frame.
3. **Your part is large.** Twenty-two jobs, far more than prompting agents. Own the frame and the model, ask for a lot, and verify where it can refute.
4. **Agents leave a gap.** They forget and drift, and big work gets hard to follow. A tool can fill that for now. It is a patch, and it is not required.

What stays with you the longest: deciding what is worth doing, and answering for it.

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
