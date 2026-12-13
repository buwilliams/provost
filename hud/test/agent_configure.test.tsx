// Existing Products choose a saved command. Session details still name the actual tool.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Whole, sections } from "./draw_support";
import type { AgentConfigured, Configure } from "../src/api";
import { crumbsOf } from "../src/frame/crumbs";
import { TopBar } from "../src/frame/TopBar";
import { Drafts } from "../src/frame/Drafts";
import { page as agents } from "../src/pages/Agents";
import { page as configurePage, tabOf } from "../src/pages/Configure";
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

const PROFILES = [
  { id: "quick", name: "Quick", command: "codex" },
  { id: "writing", name: "Writing", command: "claude" },
  { id: "review", name: "Review", command: "codex --model gpt-test" },
];
const ON_DEFAULT: AgentConfigured = { ...CLAUDE_CODE, command: "claude", default: true, command_default: true, differs: [] };
const ON_CODEX: AgentConfigured = { ...CODEX, command: "codex", default: false, command_default: true, differs: [] };

function configure(agent: AgentConfigured = ON_DEFAULT, over: Partial<Configure> = {}): Configure {
  return {
    frame: frame([PRODUCTS, LANTERN], { agent: { name: agent.name, shown: agent.shown, cost_about: agent.cost_about } }),
    product: { id: "lantern", name: "Lantern", text: null, remote: null, main_branch: "main", agent: agent.default ? null : agent.name, agent_command: agent.command_default ? null : agent.command, rev: 4 },
    agent,
    profiles: PROFILES,
    agent_profile: agent.name === "codex" ? "quick" : "writing",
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
  render(<Drafts><Whole def={configurePage} data={data} route={parse("/p/lantern/configure", "?tab=agent")} again={again} /></Drafts>, root);
}
function press(label: string, within: ParentNode = root): void {
  const found = [...within.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === label);
  if (!found) throw new Error("no button says " + label);
  found.click();
}
const picker = () => root.querySelector<HTMLSelectElement>(".profilePicker select")!;
async function choose(value: string) {
  picker().value = value;
  picker().dispatchEvent(new Event("change", { bubbles: true }));
  await tick();
}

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

  it("shows the saved profile for this Product without any manual tool, model or command fields", () => {
    draw();
    expect(root.querySelector("#navbar")).toBeNull();
    expect(text(".overviewHead h1")).toEqual(["Agent profiles"]);
    expect(root.querySelector(".overviewHead a")?.getAttribute("href")).toBe("/p/lantern?tab=settings");
    expect(tabOf("/p/lantern/configure?tab=agent")).toBe("agent");
    expect(sections(root)).toEqual(["agent"]);
    expect(text(".sech")).toEqual(["Current agent · Claude Code"]);
    expect(text(".agentSettings code")).toEqual(["claude"]);
    expect(picker().value).toBe("writing");
    expect(text(".profilePicker option")).toEqual(["Quick", "Writing", "Review"]);
    expect(root.querySelector(".agentSettings input, .agentSettings button")).toBeNull();
    expect(root.textContent).toContain("new sessions for this Product");
    expect(root.textContent).toContain("Resumed sessions keep their original agent");
  });

  it("shows the command before applying a different model of the same tool, changing only this Product", async () => {
    const calls = kernelOf({ "POST /api/change": () => OK });
    const again = vi.fn();
    const data = configure(ON_CODEX);
    data.product.billing = "subscription";
    draw(data, again);
    await choose("review");
    expect(text(".agentSettings code")).toEqual(["codex", "codex --model gpt-test"]);
    expect(calls).toHaveLength(0);
    press("Apply profile");
    await tick();
    expect(sent(calls)).toEqual([["/api/change", { product: "lantern", thing: "lantern", rev: 4, agent_profile: "review" }]]);
    expect(again).toHaveBeenCalledOnce();
    draw({ ...data, agent_profile: "review", product: { ...data.product, agent_model: "gpt-test", rev: 5 } });
    expect(picker().value).toBe("review");
    expect(text(".agentSettings code")).toEqual(["codex --model gpt-test"]);
    expect(root.querySelector(".agentSettings button")).toBeNull();
  });

  it("opens Agent profiles beside the picker and returns to this Product and variation", () => {
    const route = parse("/p/lantern/configure", "?v=3&tab=agent");
    render(<Drafts><Whole def={configurePage} data={configure()} route={route} /></Drafts>, root);
    const link = root.querySelector<HTMLAnchorElement>(".profilePicker a")!;
    expect(link.textContent).toBe("Manage profiles");
    expect(link.getAttribute("href")).toBe("/agents?for=lantern&v=3");
    render(<Drafts><Whole def={agents} data={{ frame: frame([PRODUCTS]), profiles: PROFILES }} route={parse(link.pathname, link.search)} /></Drafts>, root);
    expect(root.querySelector(".agentProfiles a")?.getAttribute("href")).toBe("/p/lantern/configure?v=3&tab=agent");
  });

  it("keeps an unmatched command visible and can copy it to a draft without saving or changing the Product", async () => {
    const calls = kernelOf({});
    const data = configure({ ...ON_CODEX, command: "/tools with spaces/codex", command_default: false }, { agent_profile: null });
    data.product.agent_model = "gpt-test";
    draw(data);
    expect(picker().value).toBe("");
    expect(text(".profilePicker option")[0]).toBe("Choose a profile");
    const command = '"/tools with spaces/codex" --model gpt-test';
    expect(text(".agentSettings code")).toEqual([command]);
    press("Save as profile");
    await tick();
    expect(window.location.pathname).toBe("/agents");
    expect(window.location.search).toBe("?for=lantern");
    render(<Drafts><Whole def={agents} data={{ frame: frame([PRODUCTS]), profiles: PROFILES }} route={parse("/agents", window.location.search)} /></Drafts>, root);
    expect([...root.querySelectorAll<HTMLInputElement>(".profileForm input")].map((field) => field.value)).toEqual(["", command]);
    expect(calls).toHaveLength(0);
  });

  it("does not silently select a different command when a profile disappears", async () => {
    const data = configure();
    draw(data);
    await choose("review");
    draw({ ...data, profiles: PROFILES.slice(0, 2) });
    expect(picker().value).toBe("");
    expect(root.querySelector(".profilePicker [role=alert]")?.textContent).toContain("deleted");
    expect(root.textContent).not.toContain("Apply profile");
    draw({ ...data, profiles: [], agent_profile: null });
    expect(text(".agentSettings code")).toEqual(["claude"]);
    expect(root.querySelector(".profilePicker a")?.getAttribute("href")).toBe("/agents?for=lantern");
  });

  it("keeps the pending choice visible on refusal and distinguishes it from the current command", async () => {
    kernelOf({ "POST /api/change": () => ({ status: 404, body: { error: { code: "not_found", message: "No such profile." } } }) });
    draw();
    await choose("quick");
    press("Apply profile");
    await tick();
    expect(text("p.err")).toEqual(["Provost did not take it: No such profile."]);
    expect(picker().value).toBe("quick");
    expect(text(".agentSettings code")).toEqual(["claude", "codex"]);
    await choose("writing");
    expect(root.querySelector(".agentSettings button, p.err")).toBeNull();
  });

  it("shows the current agent on an older kernel without exposing legacy editors", () => {
    const data = configure(ON_CODEX);
    delete data.agent_profile;
    delete data.profiles;
    data.product.agent_model = "gpt-test";
    draw(data);
    expect(text(".agentSettings code")).toEqual(["codex --model gpt-test"]);
    expect(root.querySelector(".agentSettings input,.agentSettings select")).toBeNull();
    expect(root.textContent).toContain("Update Provost");
    delete data.agent;
    draw(data);
    expect(root.textContent).toContain("doesn’t support choosing a coding agent");
    expect(sections(root)).toEqual([]);
  });

  it("makes read-only settings visible without any writes", () => {
    const data = configure(ON_CODEX);
    data.product.billing = "subscription";
    data.frame = frame([PRODUCTS, LANTERN], { banner: banner({ record: { ...banner().record, read_only: true } }) });
    draw(data);
    expect(root.querySelector(".locked")).not.toBeNull();
    expect(root.querySelector(".agentSettings button")).toBeNull();
    expect(root.querySelectorAll(".agentSettings select:disabled")).toHaveLength(2);
  });

  it("the breadcrumb names the tab", () => {
    const parts = crumbsOf(configure().frame, parse("/p/lantern/configure", "?tab=agent"));
    expect(parts.map((part) => part.label)).toEqual(["Products", "Lantern", "Settings", "Agent profiles"]);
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
    expect(endWords("not_signed_in", null)).toBe("agent tool is not signed in on this machine");
    const out = ended(5, "not_signed_in", { agent: CODEX });
    expect(stateWords(out, T0, "UTC")).toBe("Failed · Codex is not signed in on this machine");
    const limit = ended(6, "not_signed_in", { agent: CODEX, end: { how: "not_signed_in", turn: null, note: null, at_its_limit: true } });
    expect(stateWords(limit, T0, "UTC")).toBe("Stopped · Codex reached your plan's usage limit");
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
