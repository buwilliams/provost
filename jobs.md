# The jobs to be done

> As artificial intelligence becomes more capable, humans should be able to accomplish more with less effort while retaining their understanding and authority over the work.
>
> **The user should be able to intervene without being obligated to supervise.**

**Understanding comes before deciding.** When you return to a Product, you should be able to tell what you asked for, what changed, how close you are, what happens next and whether anything needs you.

The contract organizes information around your intent and gives you a structure you can understand and navigate. The metrics summarize progress, and the HUD shows you what matters first. You can follow a summary to the evidence, question it or change direction at any level.

| Who | What they are responsible for |
|---|---|
| **You** | Set the direction and limits. Make decisions that require your authority. |
| **Provost** | Preserve your words, Sources and decisions. Organize the work so you can steer it and agents can pick up where others left off. Enforce your limits. |
| **Agents** | [Exercise judgment](design-process.md#where-judgment-belongs) about what you want, what matters and how to accomplish it. Do the work, check the result against your intent, address gaps and show you the evidence. |

You can question a result or change course at any time. If a check misses the goal, agents investigate and continue within your limits. If a decision needs your authority, Provost brings it to you in **Needs you**.

A completed Release is a useful test. Once the work and checks demonstrate that the agreed scope is met, Provost records that result and keeps the figures. If evidence is missing, the agent should obtain it or explain the specific obstacle. Asking you for a routine sign-off, or treating every unread change as a decision, gives you work back. Publishing still follows your instructions.

The Provost Agent is your selected coding agent. It can inspect and change Provost itself and use the record you are viewing to answer questions or steer work. A coordinating agent decides which work to start next. Provost supplies the context, applies permissions and records what started.

## Start with what you know

You should be able to give Provost a recording, a document and a few words without first deciding how many Products, Outcomes or Features they describe. The Agent should do that organizing, account for what you already have and bring back only the decisions that need you.

Keep the original as a **Source**. A single interview may explain several goals. Several Sources may explain one Feature. From either side you should be able to follow the connection, see the relevant passage or moment and tell what the Agent inferred. A request, an observation, a proposed solution, your decision and a verified result each mean something different.

When you ask for a new Product, Provost creates it where you can see and edit it. Research, designs and implementation notes for the same goal belong together. From those Sources, the Agent describes the Product, identifies Outcomes and connects the Features in each Release to the Outcomes they serve. The Product starts paused so you can decide when work begins.

An agent's plan records its understanding at the time. Agents can return to your words and Sources as they build, check results or try a Variation. If the plan misses your goal, they can rethink the whole approach. They reconcile new information with your decisions, show disagreements and gaps, and check the result against your goal.

## Give every Task one assignee

A Task says what needs doing next. Each open Task has one assignee.

- **You** decide scope, authorize consequential actions and supply access only you can grant.
- **Provost** applies your instructions, enforces limits, checks what it can observe and performs authorized automatic actions.
- **An agent** investigates, builds, tests and explains the result. The coordinating agent chooses from eligible work. Provost records each claim.

Each Task links to a Product, Outcome, Release or Feature. One Task can serve several Features. A link gives context. It grants no extra authority.

One Run can claim multiple Tasks and work on several Features at once. A claim lasts until the work finishes or the Run ends. An interrupted Run leaves unfinished work available to a later Run, subject to the same permissions, pauses, limits and decisions.

For example, repeated attempts at a slow test call for an agent to investigate. If the test exposes a genuine trade-off, the agent asks you a specific question and explains the consequences. Your answer returns the work to the agent. The original evidence stays available.

**Tasks** shows current responsibilities. **Needs you** shows the open ones assigned to you. **Activity** explains what changed. An optional setting or an unread change alone creates no obligation.

## Bring the work together

**Continuously converge the work of autonomous agents toward a trusted realization of human intent.**

**Continuously reconcile what is running with what is intended wherever the Product operates.**

**Keep every Feature moving toward Done. When progress stalls, change the approach until the Feature is complete or a specific obstacle needs resolving.**

If you return after a week, you should know what agents are building, what you can trust, what you can try and what your customers have access to.

- **You** can plan without starting work. Choose the scope, grant authority to advance verified code and decide who should receive which version.
- **Agents** reconcile incomplete work, bring changes together, test the combined result and account for anything left behind. They investigate a deployment that differs from its intended state and correct it within their authority.
- **Provost** preserves pauses and evidence. It checks the exact version before advancing `main`, shows what DEV serves and compares each deployment with its intended version. Unknown or outdated evidence stays visible.

Suppose an early-access customer follows `main` while a school stays on last term’s release. Both can be healthy. The question is whether each has the version and service it was promised. A release check, a Git update and a customer receiving that update are three separate facts.

### When a Feature stalls

**Feature completion liveness** means an agent cannot keep postponing required progress. Reaching Done depends on stable requirements, a solution the agents can find and verify, sufficient time and resources, and eventual resolution of dependencies and decisions.

You set the goal, the acceptable result and the limits. Provost keeps the evidence with the Feature across Runs and brings a lack of progress to the coordinating agent’s attention. The agent compares each attempt with the best result demonstrated so far, explains what remains and chooses how to close the gap.

Suppose a lookup still takes 30 seconds after two attempts to speed it up. The agent finds that every request downloads the entire directory. It tries searching on the server and times the same lookup again. If that would send private information to a new service, the agent brings you the choice, its consequences and a recommendation. Other authorized work continues.

The coordinator remains responsible through interruptions and changes of agent. An investigation can explain a stall. Only evidence against the agreed requirements can show that the Feature improved. If the obstacle needs your decision, the agent picks up the work after your answer. Changing scope remains your decision.

## How the jobs fit together

Suppose you say, “A new reader should be able to share a book in under a minute.”

1. An agent works out how to test that promise and plans the work. Provost keeps your words alongside the agent's interpretation.
2. All four Features are done. A new reader takes 90 seconds. The agent discovers that most of the time goes into finding the sharing controls.
3. The HUD can now tell you, “All four Features are done. Sharing takes 90 seconds against your one-minute goal. We're moving Share onto the reading screen and will time it again.”
4. You can let that work continue or say, “Keep the reading screen free of controls.” The agent revises the approach. Provost carries both instructions forward.

You can judge the result yourself at any point. You never had to turn your request into four Features or ask four agents for updates.

## How to tell whether Provost helps

If your subscription runs out overnight, can you sleep through the reset? Provost should keep the work, show when it will retry and continue without asking you to restart it. An account problem or a decision about spending more still belongs to you.

After a period away, can you decide what to do without reconstructing the work from sessions? Look for occasions when you had to ask for an update, repeat an instruction, correct a misunderstanding or manage the agents' method. Check whether anything important escaped your notice. Use those experiences to improve the interface alongside Velocity and Pace.

## Where the evidence comes from

The tables describe the intended jobs. The evidence comes from a month of the owner's work on an earlier project (1,173 entries and a study of its development loops) and early Provost trials. The numbers in parentheses refer to the original decisions in the private record. The owner clarified the division of work on December 12, 2026. The studies predate that clarification.

## 1. The owner's jobs

| The job, as he stated or confirmed it | What the record shows |
|---|---|
| **Check and monitor:** check in regularly to determine whether an intervention is needed (51). | His most frequent act: 179 entries (15%) ask where the work stands, when it lands, whether a change made it faster. It was often his first prompt of the day. In 6 of 14 such asks tested, the answer was already in the agent's last message: he had to come and ask because nothing showed it. "currently i have no way to know". |
| **Look closer:** ask at any level, from the business to one button (33); navigate the project management in a structured way (49). | 62 entries ask for something to be explained; about 25 of them ask what a word the agent had coined means. The units of work had four sets of names in the month and the scope three numbering schemes. |
| **Vet what the agents made:** the product itself and the project management side (52, 53). | He vets by using the product: 69 entries (8% of what he typed) are one thing wrong, missing or hard to find, most of them in the one week he and reviewers used it. Once a rule kept a day of finished work out of his sight: "Deploy this to DEV. I want to test for myself.". He also checks that a thing he asked for really happened: "Did you save the feedback from the quality-audit?". On the project management side: 43% of sampled findings traced to a plan or rule that was silent or late, or to a planner's note that was wrong or narrow (loop study). |
| **Initiate:** create a Product, a variation, a piece of work, with the ask and its parameters (39, 41); bring in an existing Product (95). | 50 entries set what the product must be, its releases, its budget, its date. Only he could. An early scope was built to and then dropped. |
| **Redirect:** change the aim or the approach (41). | By words, his largest job: changing the way of working and its documents is 18% of his entries and 34% of what he typed; the contract was rewritten 18 times in the month. 24 entries stop running work. |
| **Correct:** say that something made is wrong, at any level (41). | 96 entries say what was meant when the agent drifted, added something, or held a rule against its purpose (about 40 by a stricter reading; the others are questions on a suspicion, or steers in advance). He often found the fault by asking, not by knowing. |
| **Decide:** settle what is his alone (41). | Of 279 choices agents put to him: he took the recommended default unchanged in 35%, decided something himself in 30%, changed or refused the question in 17%. Agents asked more as the month went on (18, then 30, per 100 of his prompts). "Use your best judgement on those questions. Do not hold up the process." |
| **Bring in what only he has from outside** (63). | Reviewers' and colleagues' words, the bill, dates, accounts for people: 107 entries. He was the only way in. 18 of them are a cost figure typed by hand, because the agent cannot read the bill. |
| **Answer to those who fund the work** (63). | "I've got to give a report today [...] on progress complete and extrapolated time to completion.". He named capital in item 32, not as a job. |
| **Know it is safe to leave** (63). | "Before I go to bed, do you think it's safe? I don't want a crazy high bill in the morning or the agents thrashing." |
| **Work away from the sessions:** use the product in a browser, read, think, meet (67). | Neither study could see it: only his entries in the sessions were counted, so the time it took is unknown. |
| **Debug technical issues and dive deep into the technical details of the system:** sometimes called for when the agents are misstepping or unaware of some important detail (98). | The study did not count this as a job of its own. The nearest it shows is under "Correct": he often found the fault by asking, not by knowing. |
| **Initiate, check and choose variations:** at the Product level, the Outcome level and the Feature level (105). | Not in the record: the Proprietary Project was built as one line of work. Of Refine he said it "made important things too hard (like having multiple variations for the same product, always experimenting" (85). |

An intervention is any act of his that changes what the agents will do; looking is not one. Each has a level, and was either called for or found by his own looking (39, 41, 42).

## 2. Provost's jobs

| What Provost does | Why it matters |
|---|---|
| **Make the work understandable at a glance.** Show what changed, how close each Product is to its Outcomes, Velocity, Pace, estimates and what needs attention (35, 36). | Velocity and Pace both appeared during the month, because he could not see what he needed. After the note that set it, Velocity still had to be asked for at check-ins 3 more times. |
| **Help him find his way through the work.** Keep the structure stable so he can move between Product, Outcomes, Releases, Features and Tasks and see how they relate (49, 50). | One skeleton of the method held through every rewrite; the names changed more than the frame. |
| **Let him inspect and steer the work.** Show what changed, where to try it and how to correct, redirect, pause or resume it at the level he chooses (41, 52, 53). | See "Vet" above. |
| **Give him one place to work across agents, models and sessions.** Keep the same terms and controls in the browser and terminal (46, 66). | In the last week he ran several short sessions and carried between them by hand (16 of 19 hand-overs). "Ignore message from the other session, it was doing the wrong thing." |
| **Maintain the contract and the record.** Keep his words, agent interpretations, specifications, decisions and changes distinct. Preserve what was agreed and why (36). | The agent drafted every rewrite; he chose the order. Unasked, it also added: by its own note it had "added new rules beside the old ones and created ten contradictions". |
| **Support coordination.** Give agents the current state of shared work, carry instructions and findings between them and record who took what work (37). | Over a thousand workflow launches and a few hundred agent launches from the main sessions in the month; more than half of the turns were started by finished work, not by him. |
| **Remember, so that he says a thing once** (66). | 88 prompts say again what was already told because the agent did or proposed otherwise; in 12 of 18 read, the agent conceded and named the document that held it. Carrying state by hand (pasting the agent's own words back, hand-overs, after a crash) is 154 prompts and a third of all the characters he sent. "we shouldn't rely on session memory." |
| **Keep work running within the agreed limits.** Preserve the state needed to recover after interruptions (66). | 124 entries (11%) are crashes, restarts, logins, keys and settings; 53 only say "go on". One night 354 minutes passed with nothing running because the agent had decided to wait for him. |
| **Protect his authority.** Apply permissions and agreed limits. Keep recommendations, provisional choices and his decisions distinct. | He wanted to vet choices while work continued on a default (63, 64). |
| **Measure progress consistently.** Compute Velocity and Pace from the record. Show estimates, completed work and evidence for each Outcome separately. | He needed both a forecast for funders and a way to try the result himself. |
| **Provide the right context for the agent**, and simple information on where to find more (119). The contract applies between Provost and the agents as it does between him and Provost, and "the context that is provided to agents is probably the most important part of the hand-off": it can determine how fast and effective the agents are (190). The ways it fails, as he names them: an incorrect understanding of the agent's role; too much context, which slows an agent down, confuses it or gives it contradictory statements; insufficient instructions; a myopic view of the situation, so that systemic issues cannot be resolved; insufficient privileges or too many rules (190). "This is part of the value of the structure having levels": the levels help context management "for both the human and the agents" (191). | Not measured by either study, and the one figure the record has points the other way: by the loop study, perfect context would have saved only a few percent of a loop's time, most of which was inside build and check commands. That figure is of time, not of whether the work was right. Provost's own first build shows several of his failure modes: an audit he ordered found that a working agent's brief was about one fifth the work and four fifths rules, with 14 to 20 prohibitions in each; that the study's agent was told to raise an ask for each of its judgements; and that agents were told not to use logins the machine already had. In the Proprietary Project the plain documents sat in the repository beside the code. He said the job when he put Provost's ordinary documents on the provost branch, in one place (items 118, 119), and said how much rests on it in item 190. |
| **Give agents access to the machines and tools authorized for a Product** and keep the record across machines (127). | The Proprietary Project is the case he names: "it has build machines on fly.io to help with performance." Neither study measured this as a job of a counterpart. |

## 3. The agents' jobs

| What agents do | Why it matters |
|---|---|
| **Understand his intent.** Interpret his words in context, place them at the right level and explain what will change (35, 66). | Three rules written to cure one misjudgment later caused another: "main moves only on a green gate" later held dozens of features for a miss of a few milliseconds. The agent's own words: "when corrected I tend to flip to the opposite rule instead of holding the sensible middle". |
| **Study a new or existing Product.** Turn intent into specifications and configure the work for that Product (95). | Not in the record: no existing product has been brought in yet. He names the first use: "once this project is complete I'll want to use it for [the Proprietary Project] and upcoming projects." |
| **Plan and coordinate.** Choose an approach, break the work down, sequence it, assign it to agents and bring their results together (37). | Over a thousand workflow launches and a few hundred agent launches from the main sessions in the month; more than half of the turns were started by finished work, not by him. |
| **Choose and improve the development process.** Investigate delays and repeated failures. Weigh the cost of each rule, check and step within the agreed constraints (66). | This is where the record puts the judgment he spoke of in item 30. He stepped in unasked at least 72 times; 55 were already running, for a median of 33 minutes and 10 for more than a day. The kinds: worked inside the wrong frame (16), added checks or machinery nobody asked for (15), held a rule past its purpose (15), left the agreed method (11), sat still when work was ready (9), wrote in words he could not follow (6). In 30 of the 72 his question was the same one: is this worth what it costs here. At the working agents the loop study found such misjudgment rare (1 or 2 of 65 findings): it sits with whoever plans and coordinates. |
| **Keep comparing the result with what he wants.** Test the Outcome as the work changes. Challenge the plan or the test if it misses the point. Investigate gaps, correct what is in scope and recommend a change of direction when needed. | He found problems by using the product. Some findings traced back to the plan itself (52, 53). |
| **Anticipate decisions.** Explain the options, consequences and recommendation in time for him to act. Continue authorized work where possible (63, 64, 66). | "Calling for an intervention" is not asking more. His notes to the agent say "do less; weigh it; no added layers" 17 times, "ask me less" 8 times, "you should have asked or stopped" 3 times. |
| **Communicate in his words.** Tell him what matters at the level he is looking at. Give him the detail when he asks (66). | See "Look closer" above. |
| **Build and test the software** (37), "better and sooner than any team of humans or agents could" without this framework (38, 40). | Thousands of commits and most of the product's features done in the month. A loop took well over an hour at the median against his standard of 60 minutes; most of an agent's time was inside build and check commands run one after another, and perfect context would have saved only a few percent (loop study). |
| **Manage the infrastructure** (37). | At least 9 times an agent needed what only he could give: a login, a secret, a passkey, a restart. |
| **Choose how to build and operate large Products** using the machines and tools available through Provost (127). | The Proprietary Project is the case he names: "it has build machines on fly.io to help with performance." |
| **Report back to Provost as work proceeds.** Explain shared work once [on the Run](design-process.md#how-agents-choose-and-report-work). Record each Feature’s result and evidence separately. Say what remains uncertain or unfinished, what happens next and what needs him (199, 200). | Not measured by either study. Provost's own first trials show what happens without it: agents recorded checks that named no Feature, so Velocity had nothing to count; and what a helper told the session that started it was written down nowhere. |

Agents that saw a problem reported it, as their instructions ordered, and the method filed the report for a later batch; one took two batches to fix, another three (loop study). The coordinating agent weighs the finding and decides what to do next. Provost keeps it visible and brings decisions that need the owner to his attention.

## 4. What neither study could show

After each line is his answer to it (item 67) and, marked *(reading)*, what it means for this page.

- **What he did away from the sessions:** using the product in a browser, reading, thinking, meetings. **"Yes, I do these jobs."** They are now a row of his jobs table in section 1. Only entries and characters were counted, so the time each of his jobs took is unknown.
- **The true split of his entries** into "only he could", "an agent could have, unasked" and "made by how a session works". One reader gave 52%, 32% and 14%; a second reader could confirm fewer than half of the rows it tested. **"I don't know what to do with this."** *(reading: it asks nothing of him. How much of his month an agent could have taken off him is not known, and nothing else on this page rests on that split.)*
- **Whether the signal that should have stopped an agent was in front of it at the time:** 58 of 72 by one reader, 5 of 11 by the one who checked in the transcripts. **"Provost will need to evolve over time so complete understanding is not required."** *(reading: this gap is not to be closed before Provost is designed.)*
- **The samples behind the causes of findings are small** (65, 25 and 15). **"I don't know what to do with this."** *(reading: it asks nothing of him. Two figures on this page rest on those samples: the 43% of findings traced to a plan or rule, in section 1, and the 1 or 2 of 65 traced to a working agent's misjudgment, in section 2. They are rough. A second reader and a fresh sample gave the same picture, so the order of the causes holds better than the exact figures.)*

## 5. The three questions this page put to him, and his answers (item 63)

1. Changing the method was his largest job by words. Does he keep it, or should Provost carry it? **"I'm hopeful that this new design in provost will stop the huge amount of effort on method. Since I think it's mostly settled."** So the method is not a job he wants to go on doing; Provost's design is meant to end that effort.
2. The record showed three jobs he had not stated (bring in what only he has from outside; answer to those who fund the work; know it is safe to leave). Are they his? **"Yes, those jobs are mine."** At his word they are now rows of his jobs table in section 1 (65).
3. Should a choice he would answer with the default reach him at all? **"I need to vet it. However, I will often need help from AI answering the question. So, it's collaborative."** So such a choice is his to vet, and Provost helps him answer it. Asked whether work waits on him meanwhile: **"Yes, the work carries on."** (64) It goes on with the default until he has vetted it.

He answered from the questions alone, before he had the page.
