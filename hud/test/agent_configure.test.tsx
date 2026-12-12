// The coding agent for each Product (items 254 to 258): the "Coding agent" settings page drawn from made-up rows, each
// act of his sent as the contract's change, and the tool named as the frame names it wherever a page names one.
// Lantern is made up; no coding agent is started here.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Whole, sections } from "./draw_support";
import type { AgentChoice, AgentConfigured, Configure } from "../src/api";
import { crumbsOf } from "../src/frame/crumbs";
import { TopBar } from "../src/frame/TopBar";
import { page as configurePage, agentFact, tabOf } from "../src/pages/Configure";
import { sessionsWords } from "../src/pages/Leaving";
import { endedWords } from "../src/pages/Terminal";
import { AgentInView, OpenClaude, SessionRows, SessionsCard, agentName, sessionsOf } from "../src/parts/OpenClaude";
import { costWords, endWords, stateWords } from "../src/parts/runs";
import { parse } from "../src/router";
import { CLAUDE_CODE, CODEX, LANTERN, PRODUCTS, T0, banner, frame } from "./frame_made_up";
import { ended, run } from "./runs_made_up";
import { kernelOf } from "./speak_made_up";
import type { Called } from "./speak_made_up";

let root: HTMLElement;
beforeEach(() => {
  window.localStorage.clear();
  root = document.createElement("div");
  document.body.appendChild(root);
  window.history.replaceState(null, "", "/p/lantern/configure?tab=agent");
});
afterEach(() => {
  vi.restoreAllMocks();
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const text = (selector: string, within: ParentNode = root) => [...within.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const tick = () => new Promise((done) => setTimeout(done, 0));
const sent = (calls: Called[]) => calls.map((call) => [call.path, call.body]);
const OK = { change: 150 };

const DIFFERS = ["Codex reports tokens, not dollars. Cost here is an estimate at the published rate, shown as \"about\"; it is not your bill.", "A terminal session begun fresh is reopened with `codex resume --last` in its folder."];
const CHOICES: AgentChoice[] = [
  { ...CLAUDE_CODE, command: "claude", loads: ["CLAUDE.md"], differs: [] },
  { ...CODEX, command: "codex", loads: ["AGENTS.md"], differs: DIFFERS },
];
const ON_DEFAULT: AgentConfigured = { ...CLAUDE_CODE, command: "claude", default: true, command_default: true, differs: [] };
const ON_CODEX: AgentConfigured = { ...CODEX, command: "codex", default: false, command_default: true, differs: DIFFERS };

function configure(agent: AgentConfigured = ON_DEFAULT, over: Partial<Configure> = {}): Configure {
  return {
    frame: frame([PRODUCTS, LANTERN], { agent: { name: agent.name, shown: agent.shown, cost_about: agent.cost_about } }),
    product: { id: "lantern", name: "Lantern", text: null, remote: null, main_branch: "main", agent: agent.default ? null : agent.name, agent_command: agent.command_default ? null : agent.command, rev: 4 },
    agent,
    agents: CHOICES,
    budget: { cap_cents: null, capped: [], spent: banner().spent, starts: null, due: null },
    releases: [],
    outcomes: [],
    features: [],
    tasks: [],
    stands: [],
    lifted: [],
    standard: { loop_minutes: 60 },
    secrets: [],
    dev: { address: null, commit_at: null },
    ...over,
  };
}

function draw(data: Configure = configure(), again: () => void = () => {}): void {
  render(<Whole def={configurePage} data={data} route={parse("/p/lantern/configure", "?tab=agent")} again={again} />, root);
}
function press(label: string, within: ParentNode = root): void {
  const found = [...within.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === label);
  if (!found) throw new Error("no button says " + label);
  found.click();
}
function put(selector: string, value: string): void {
  const box = root.querySelector<HTMLInputElement>(selector);
  if (!box) throw new Error("no box at " + selector);
  box.value = value;
  box.dispatchEvent(new Event("input", { bubbles: true }));
}
const choice = (name: string) => root.querySelector<HTMLElement>('li.agc[data-agent="' + name + '"]')!;

describe("Configure, the coding agent", () => {
  it("changes payment without changing the selected model", async () => {
    const calls = kernelOf({ "POST /api/change": () => OK });
    const data = configure(ON_CODEX);
    data.product.billing = "subscription";
    draw(data);
    const select = root.querySelector<HTMLSelectElement>("#agent-billing")!;
    expect(select.value).toBe("subscription");
    select.value = "metered";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await tick();
    expect(calls[0]!.body).toEqual({ product: "lantern", thing: "lantern", rev: 4, billing: "metered" });
  });

  it("sets or clears the model for the next session", async () => {
    const calls = kernelOf({ "POST /api/change": () => OK });
    const data = configure(ON_CODEX);
    data.product.agent_model = null;
    draw(data);
    put("#agent-model", " test-model ");
    await tick();
    press("Save model");
    await tick();
    expect(calls[0]!.body).toEqual({ product: "lantern", thing: "lantern", rev: 4, agent_model: "test-model" });
    draw({ ...data, product: { ...data.product, agent_model: "test-model", rev: 5 } });
    put("#agent-model", "");
    await tick();
    press("Save model");
    await tick();
    expect(calls[1]!.body).toEqual({ product: "lantern", thing: "lantern", rev: 5, clear: ["agent_model"] });
  });

  it("has a dedicated page under Settings and handles an older kernel", () => {
    draw();
    expect(root.querySelector("#navbar")).toBeNull();
    expect(text(".overviewHead h1")).toEqual(["Coding agent"]);
    expect(root.querySelector(".overviewHead a")?.getAttribute("href")).toBe("/p/lantern?tab=settings");
    expect(tabOf("/p/lantern/configure?tab=agent")).toBe("agent");
    render(null, root);
    const older = configure();
    delete older.agent;
    delete older.agents;
    draw(older);
    expect(root.textContent).toContain("doesn’t support choosing a coding agent");
    expect(sections(root)).toEqual([]);
  });

  it("is one Section, open, whose fact is the tool and its command, and that it is Provost's default where he set neither", () => {
    draw();
    expect(sections(root)).toEqual(["agent"]);
    expect(sections(root)).toEqual(["agent"]);
    expect(text("section.sec .sech")).toEqual(["Current agent · Claude Code · claude (Provost's default)"]);
    expect(agentFact(ON_CODEX)).toBe("Codex · codex");
    expect(agentFact({ ...ON_DEFAULT, command: "/opt/tools/claude", command_default: false })).toBe("Claude Code · /opt/tools/claude");
    expect(text(".card.agents p.first")).toEqual(["Changes apply to new sessions."]);
    expect(root.querySelectorAll("[style]").length).toBe(0);
  });

  it("says each choice with its name, its command and what differs, all before he picks; the one in use is marked", () => {
    draw();
    expect(text("li.agc .sh b")).toEqual(["Claude Code", "Codex"]);
    expect(choice("claude").classList.contains("on")).toBe(true);
    expect(text(".sh .tag", choice("claude"))).toEqual(["Provost’s default", "in use"]);
    expect(text(".agcmd code", choice("claude"))).toEqual(["claude"]);
    // The first is what the others are compared with: it lists no difference and says nothing of one.
    expect(text("p.from", choice("claude"))).toEqual([]);
    // The one not in use: its command, the lines of what differs in the kernel's words, and the one button that picks it.
    expect(choice("codex").classList.contains("on")).toBe(false);
    expect(text(".sh > code", choice("codex"))).toEqual(["codex"]);
    expect(text("ul.dif li", choice("codex"))).toEqual([DIFFERS[0], "A terminal session begun fresh is reopened with codex resume --last in its folder."]);
    expect(text("ul.dif li code", choice("codex"))).toEqual(["codex resume --last"]);
    expect(text("button.btn")).toEqual(["Change", "Use Codex"]);
    // On Provost's default there is nothing to go back to.
    expect(text("p.acts")).toEqual([]);
  });

  it("picks one: the change names the tool by its word, with the revision read, and the page is read again", async () => {
    const calls = kernelOf({ "POST /api/change": () => OK });
    const again = vi.fn();
    draw(configure(), again);
    press("Use Codex");
    await tick();
    expect(sent(calls)).toEqual([["/api/change", { product: "lantern", thing: "lantern", agent: "codex", rev: 4 }]]);
    expect(again).toHaveBeenCalledTimes(1);
    // Read again with Codex chosen: it is the one in use, and Provost's default can be gone back to.
    render(null, root);
    draw(configure(ON_CODEX));
    expect(text("section.sec .sech")).toEqual(["Current agent · Codex · codex"]);
    expect(text(".sh .tag", choice("codex"))).toEqual(["in use"]);
    expect(text("button.btn")).toEqual(["Use Claude Code", "Change", "Back to Provost’s default"]);
    expect(text("p.acts")).toEqual(["Back to Provost’s default"]);
  });

  it("goes back to Provost's default: the tool is cleared, and its command with it", async () => {
    const calls = kernelOf({ "POST /api/change": () => OK });
    draw(configure(ON_CODEX));
    press("Back to Provost’s default");
    await tick();
    expect(sent(calls)).toEqual([["/api/change", { product: "lantern", thing: "lantern", clear: ["agent"], rev: 4 }]]);
  });

  it("sets the command of the tool in use, and empties it back to the tool's own; a command not changed sends nothing", async () => {
    const calls = kernelOf({ "POST /api/change": () => OK });
    draw(configure(ON_CODEX));
    press("Change", choice("codex"));
    await tick();
    const box = 'input[aria-label="The command Codex is started by"]';
    expect(root.querySelector<HTMLInputElement>(box)!.value).toBe("");
    expect(root.querySelector<HTMLInputElement>(box)!.placeholder).toBe("codex");
    expect(text(".agcmd .nt")).toEqual(["One program’s name or its path. Left empty, it is Codex’s own."]);
    press("Save");
    await tick();
    expect(calls).toEqual([]);
    press("Change", choice("codex"));
    await tick();
    put(box, " /opt/tools/codex ");
    await tick();
    press("Save");
    await tick();
    expect(sent(calls)).toEqual([["/api/change", { product: "lantern", thing: "lantern", agent_command: "/opt/tools/codex", rev: 4 }]]);
    // With a command of his set: it is said as his, and emptying it clears it.
    render(null, root);
    draw(configure({ ...ON_CODEX, command: "/opt/tools/codex", command_default: false }));
    expect(text("section.sec .sech")).toEqual(["Current agent · Codex · /opt/tools/codex"]);
    expect(text(".agcmd")).toEqual(["Its command/opt/tools/codexChangeSet by you."]);
    press("Change", choice("codex"));
    await tick();
    expect(root.querySelector<HTMLInputElement>(box)!.value).toBe("/opt/tools/codex");
    put(box, "");
    await tick();
    press("Save");
    await tick();
    expect(sent(calls).at(-1)).toEqual(["/api/change", { product: "lantern", thing: "lantern", clear: ["agent_command"], rev: 4 }]);
  });

  it("the command's box answers the keyboard: Enter saves and Escape leaves it as it was", async () => {
    const calls = kernelOf({ "POST /api/change": () => OK });
    draw(configure(ON_CODEX));
    const box = 'input[aria-label="The command Codex is started by"]';
    const key = (name: string) => root.querySelector<HTMLInputElement>(box)!.dispatchEvent(new KeyboardEvent("keydown", { key: name, bubbles: true }));
    press("Change", choice("codex"));
    await tick();
    put(box, "/opt/tools/codex");
    await tick();
    key("Escape");
    await tick();
    expect([root.querySelector(box), calls.length]).toEqual([null, 0]);
    press("Change", choice("codex"));
    await tick();
    put(box, "/opt/tools/codex");
    await tick();
    key("Enter");
    await tick();
    expect(sent(calls)).toEqual([["/api/change", { product: "lantern", thing: "lantern", agent_command: "/opt/tools/codex", rev: 4 }]]);
  });

  it("the DEV address box is one press from the Deploy tab: an address ending '#dev' opens its Section and the box", async () => {
    window.history.replaceState(null, "", "/p/lantern/configure?tab=stands#dev");
    render(<Whole def={configurePage} data={configure()} route={parse("/p/lantern/configure", "?tab=stands")} />, root);
    await vi.waitFor(() => expect(root.querySelector('input[aria-label="The address of its DEV"]')).not.toBeNull());
    expect(sections(root)).toContain("ones");
    expect(root.querySelector('section.sec[data-section="ones"]')!.id).toBe("dev");
  });

  it("the default tool with a command of his is not said to be Provost's default, and can be gone back from", () => {
    draw(configure({ ...ON_DEFAULT, command: "/opt/tools/claude", command_default: false }));
    expect(text("section.sec .sech")).toEqual(["Current agent · Claude Code · /opt/tools/claude"]);
    expect(text("p.acts")).toEqual(["Back to Provost’s default"]);
  });

  it("shows a refusal in the kernel's own words, and leaves the box open", async () => {
    kernelOf({ "POST /api/change": () => ({ status: 400, body: { error: { code: "invalid", message: "the command a coding agent is started by is one line: a program's name or its path", detail: { field: "agent_command" } } } }) });
    draw(configure(ON_CODEX));
    press("Change", choice("codex"));
    await tick();
    put('input[aria-label="The command Codex is started by"]', "codex --fast");
    await tick();
    press("Save");
    await tick();
    await tick();
    expect(text("p.err")).toEqual(["Provost did not take it: the command a coding agent is started by is one line: a program's name or its path"]);
    expect(root.querySelector('input[aria-label="The command Codex is started by"]')).not.toBeNull();
  });

  it("where the Product can only be read, says so and offers nothing to press", () => {
    const data = configure(ON_CODEX);
    data.frame = frame([PRODUCTS, LANTERN], { banner: banner({ record: { ...banner().record, read_only: true } }) });
    draw(data);
    expect(text("p.locked")).toEqual(["This Product can only be read here, so nothing on this page can be changed."]);
    expect(text(".card.agents button")).toEqual([]);
    expect(text("li.agc .sh b")).toEqual(["Claude Code", "Codex"]);
  });

  it("the breadcrumb names the tab", () => {
    const parts = crumbsOf(configure().frame, parse("/p/lantern/configure", "?tab=agent"));
    expect(parts.map((part) => part.label)).toEqual(["Products", "Lantern", "Settings", "Coding agent"]);
  });
});

describe("the tool, named as the frame names it", () => {
  const within = (agent: typeof CODEX | null, children: preact.ComponentChildren) => render(<AgentInView.Provider value={agent}>{children}</AgentInView.Provider>, root);

  it("Open … here says the Product's tool, and plain words where none is in view", () => {
    within(CODEX, <OpenClaude product="lantern" line={null} />);
    expect(text("button.openclaude")).toEqual(["Open Codex here"]);
    expect(root.querySelector("button.openclaude")?.getAttribute("title")).toBe("The real Codex, in this page, in the working copy of this line");
    within(CLAUDE_CODE, <OpenClaude product="lantern" line={null} />);
    expect(text("button.openclaude")).toEqual(["Open Claude Code here"]);
    within(null, <OpenClaude product="lantern" line={null} />);
    expect(text("button.openclaude")).toEqual(["Open a coding agent here"]);
    expect(root.textContent).not.toContain("Claude");
    expect([agentName(CODEX), agentName(null), sessionsOf(CODEX), sessionsOf(null)]).toEqual(["Codex", "a coding agent", "Codex sessions", "coding agent sessions"]);
  });

  it("the sessions of a Product are named by its tool; a list over every Product names each row's tool", () => {
    const rows = [run(10, { kind: "terminal", href: "/p/lantern/terminal/RUN-10", task: null, agent: CODEX })];
    within(CODEX, <SessionsCard rows={rows} now={T0} zone="UTC" again={() => {}} />);
    expect(text("h2")).toEqual(["Open Codex sessions"]);
    within(null, <SessionRows rows={rows} now={T0} zone="UTC" again={() => {}} named />);
    expect(text("td.wh small")).toEqual(["Lantern · Codex · line 1"]);
  });

  it("links to all coding agent sessions from the Products breadcrumb", async () => {
    for (const path of [[PRODUCTS], [PRODUCTS, LANTERN]]) {
      render(<TopBar frame={frame(path, { agent: CODEX })} live />, root);
      root.querySelector<HTMLElement>('.jump summary')!.click();
      await vi.waitFor(() => expect(text('.jump a[href="/terminals"]')).toEqual(["Coding agent sessions"]));
      render(null, root);
    }
  });

  it("a session's breadcrumb, Leaving's line and how a session ended say the tool", () => {
    const at = parse("/p/lantern/terminal/RUN-12", "");
    expect(crumbsOf(frame([PRODUCTS, LANTERN], { agent: CODEX }), at).at(-1)?.title).toBe("Codex");
    expect(crumbsOf(frame([PRODUCTS, LANTERN], { agent: null }), at).at(-1)?.title).toBe("A coding agent, your own session");
    expect(sessionsWords(0, 30, "Codex")).toBe("No Codex session of yours is open.");
    expect(sessionsWords(2, 30, "Codex")).toBe("2 open Codex sessions. They are yours: their cost is not counted by run. Each is closed after 30 idle minutes.");
    expect(endedWords("crashed", "Codex")).toBe("Codex crashed.");
    expect(endedWords("not_signed_in", "Codex")).toBe("Codex is not signed in on this machine.");
    expect(endedWords("not_signed_in", "Codex", true)).toBe("Codex said the limit of your plan's use is reached.");
    expect(endedWords("halted", "Codex")).toBe("You ended it.");
  });

  it("not signed in names the run's tool, and an end at the plan's limit is said as that, not as signed out", () => {
    expect(endWords("not_signed_in", null)).toBe("ended: the agent tool is not signed in on this machine");
    const out = ended(5, "not_signed_in", { agent: CODEX });
    expect(stateWords(out, T0, "UTC")).toBe("ended: Codex is not signed in on this machine");
    const limit = ended(6, "not_signed_in", { agent: CODEX, end: { how: "not_signed_in", turn: null, note: null, at_its_limit: true } });
    expect(stateWords(limit, T0, "UTC")).toBe("ended: Codex is at the limit of your plan's use");
  });

  it("a cost that is an estimate reads about; one not known reads not known; a counted one is as it was", () => {
    expect(costWords(ended(5, "finished", { agent: CODEX, cost_cents: 42, cost_counted: true }))).toBe("about $0.42");
    expect(costWords(ended(5, "halted", { agent: CODEX, cost_cents: null }))).toBe("not known");
    expect(costWords(run(5, { agent: CODEX, cost_cents: null }))).toBe("");
    expect(costWords(ended(5, "finished", { agent: CLAUDE_CODE, cost_cents: 42, cost_counted: true }))).toBe("$0.42");
    expect(costWords(ended(5, "halted", { agent: CLAUDE_CODE, cost_cents: null }))).toBe("no cost counted");
    expect(costWords(ended(5, "finished", { cost_cents: 42, cost_counted: true }))).toBe("$0.42");
  });
});
