import { render } from "preact";
import { act } from "preact/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AgentProfile, AgentProfiles } from "../src/api";
import { Shell } from "../src/frame/Shell";
import { crumbsOf } from "../src/frame/crumbs";
import { FOLDED_KEY } from "../src/frame/railsize";
import { page as agents } from "../src/pages/Agents";
import { page as runs } from "../src/pages/AgentRuns";
import { page as products } from "../src/pages/Products";
import { parse } from "../src/router";
import { glance } from "./frame_made_up";
import { enter, kernelOf, type, until } from "./speak_made_up";

const first = { id: "one", name: "Quick", command: "codex" };
const second = { id: "two", name: "Careful", command: "codex --model gpt-test" };
const frame = glance([], 0).frame;
const tick = () => new Promise((done) => setTimeout(done, 0));
let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  window.history.replaceState(null, "", "/");
  localStorage.removeItem(FOLDED_KEY);
});
afterEach(() => {
  render(null, root);
  root.remove();
  localStorage.removeItem(FOLDED_KEY);
  vi.unstubAllGlobals();
});

function show(path: string, profiles: AgentProfile[], again = () => {}, default_agent?: AgentProfiles["default_agent"]) {
  const url = new URL(path, "https://provost.test");
  const route = parse(url.pathname, url.search);
  const place = glance([], 0);
  place.page.profiles = profiles;
  render(
    <Shell frame={frame} portfolio={path === "/" ? place.page : undefined} route={route} crumbs={crumbsOf(frame, route)} out={null} into={null} live>
      {path === "/agents" ? <agents.View data={{ frame, profiles, default_agent }} route={route} again={again} />
        : route.name === "agent-runs" ? <runs.View data={place} route={route} again={again} />
        : <products.View data={place} route={route} again={again} />}
    </Shell>, root,
  );
}
const button = (label: string) => [...root.querySelectorAll("button")].find((b) => b.textContent?.trim() === label)!;
const box = () => root.querySelector<HTMLTextAreaElement>("#talk textarea")!;
const fields = () => [...root.querySelectorAll<HTMLInputElement>(".profileForm input")];
const picker = () => root.querySelector<HTMLSelectElement>(".profilePicker select")!;
const put = (input: HTMLInputElement, text: string) => {
  input.value = text;
  input.dispatchEvent(new Event("input", { bubbles: true }));
};

describe("Agent profiles", () => {
  it("shows and changes the system default without starting a conversation or changing a Product", async () => {
    const again = vi.fn();
    const calls = kernelOf({ "POST /api/agent/default": () => ({ id: second.id }) });
    const current = { id: null, name: "Claude Code", configured: "Claude Code", overridden: false };
    show("/agents", [first, second], again, current);
    expect(root.textContent).toContain("System default · Claude Code");
    root.querySelector<HTMLButtonElement>('[aria-label="Make Careful the system default"]')!.click();
    await until("selected", () => again.mock.calls.length === 1);
    show("/agents", [first, second], again, { ...current, id: second.id, name: second.name });
    expect(root.textContent).toContain("System default · Careful");
    expect(root.querySelector('[aria-label="Delete Careful"]')).toBeNull();
    button("Use configured agent (Claude Code)").click();
    await until("reset", () => again.mock.calls.length === 2);
    expect(calls.map((call) => [call.path, call.body])).toEqual([
      ["/api/agent/default", { id: second.id }],
      ["/api/agent/default", { reset: true }],
    ]);
    show("/agents", [first, second], again, { ...current, overridden: true });
    expect(root.textContent).toContain("PROVOST_AGENT");
    expect(button("Make system default")).toBeUndefined();
  });

  it("has its own address and works without a Product", async () => {
    const calls = kernelOf({ "GET /api/agents": () => ({ frame, profiles: [first, second] }) });
    const route = parse("/agents", "");
    expect(route.name).toBe("agents");
    const data = await agents.read(route);
    show("/agents", data.profiles);
    await tick();
    expect(calls.map((c) => c.path)).toEqual(["/api/agents"]);
    expect(crumbsOf(frame, route).map((part) => part.label)).toEqual(["Products", "Agent profiles"]);
    expect(root.querySelector("h1")?.textContent).toBe("Agent profiles");
    expect([...root.querySelectorAll(".profileList code")].map((item) => item.textContent)).toEqual([first.command, second.command]);
  });

  it("creates, edits and deletes profiles including seeded ones, with a separate delete confirmation", async () => {
    const again = vi.fn();
    const calls = kernelOf({
      "POST /api/agent/save": () => ({ profile: second }),
      "POST /api/agent/delete": () => ({ deleted: first.id }),
    });
    show("/agents", [first], again);
    button("+ Add profile").click();
    await tick();
    expect(fields()).toHaveLength(2);
    expect(button("Save").disabled).toBe(true);
    put(fields()[0]!, second.name);
    await tick();
    put(fields()[1]!, second.command);
    await tick();
    button("Save").click();
    await until("created", () => again.mock.calls.length === 1);
    expect(calls[0]?.body).toEqual({ name: second.name, command: second.command });
    show("/agents", [first, second], again);
    button("Edit").click();
    await tick();
    expect(fields().map((field) => field.value)).toEqual([first.name, first.command]);
    put(fields()[1]!, "/opt/codex");
    await tick();
    button("Save").click();
    await until("edited", () => again.mock.calls.length === 2);
    expect(calls[1]?.body).toEqual({ ...first, command: "/opt/codex" });
    button("Delete").click();
    await tick();
    expect(calls).toHaveLength(2);
    button("Cancel").click();
    await tick();
    expect(calls).toHaveLength(2);
    button("Delete").click();
    await tick();
    button("Yes, delete").click();
    await until("deleted", () => again.mock.calls.length === 3);
    expect(calls[2]?.body).toEqual({ id: first.id });
  });

  it("opens the compact panel on Agent profiles and drafts a new profile for explicit review", async () => {
    vi.stubGlobal("innerWidth", 390);
    const words = "Call it Quick and use codex";
    const question = "Which model?";
    const answer = "Choose the model in the command.";
    const calls = kernelOf({
      "POST /api/say": (call) => call.body?.text === question ? { message: answer } : { profile: { name: first.name, command: first.command }, message: "Review your command." },
      "POST /api/agent/save": () => ({ profile: first }),
    });
    await act(() => show("/agents", []));
    expect(root.querySelector(".profileForm h2")?.textContent).toBe("Create your first profile");
    expect(root.getAttribute("data-talk")).toBe("folded");
    button("Ask Provost Agent").click();
    await until("panel open", () => !root.hasAttribute("data-talk"));
    expect(root.querySelector(".lvb .l1 b")?.textContent).toBe("Agent profiles");
    expect(root.querySelector("#talk")?.textContent).toContain("subscription or API credits");
    type(box(), question);
    enter(box());
    await until("question answered", () => !!root.querySelector("#conv")?.textContent?.includes(answer));
    expect(fields().map((field) => field.value)).toEqual(["", ""]);
    type(box(), words);
    enter(box());
    await until("reviewable draft", () => fields()[0]?.value === first.name);
    expect(calls.map((call) => [call.path, call.body])).toEqual([
      ["/api/say", { text: question, home: { scope: "profiles", history: [] } }],
      ["/api/say", { text: words, home: { scope: "profiles", history: [{ text: question, message: answer }] } }],
    ]);
    expect(root.querySelector("#conv")?.textContent).toContain("Review your command.");
    button("Review draft").click();
    await tick();
    expect(root.getAttribute("data-talk")).toBe("folded");
    expect(fields().map((field) => field.value)).toEqual([first.name, first.command]);
    button("Save").click();
    await until("saved", () => calls.length === 3);
    expect(calls[2]?.body).toEqual({ name: first.name, command: first.command });
  });

  it("can propose editing an existing profile by name from the list, then waits for Save", async () => {
    const edited = { ...first, command: "codex --model gpt-test" };
    const calls = kernelOf({
      "POST /api/say": () => ({ profile: edited, message: "Review your edit." }),
      "POST /api/agent/save": () => ({ profile: edited }),
    });
    show("/agents", [first]);
    expect(fields()).toEqual([]);
    type(box(), "Change the model for Quick");
    enter(box());
    await until("ready", () => fields()[1]?.value === edited.command);
    expect(root.querySelector(".profileForm h2")?.textContent).toBe("Edit profile");
    expect(calls).toHaveLength(1);
    button("Save").click();
    await until("saved", () => calls.length === 2);
    expect(calls[1]?.body).toEqual(edited);
  });

  it("uses the selected profile and unsaved edits, keeping the request and form through a refusal", async () => {
    let tries = 0;
    const words = "Change the model";
    const calls = kernelOf({
      "POST /api/say": () => ++tries === 1
        ? { status: 400, body: { error: { code: "invalid", message: "Try again", detail: {} } } }
        : { profile: second, message: "Ready for review." },
      "POST /api/agent/save": () => ({ profile: second }),
    });
    show("/agents", [first]);
    button("Edit").click();
    await tick();
    put(fields()[0]!, "Careful");
    await tick();
    type(box(), words);
    enter(box());
    await until("refusal", () => !!root.querySelector("#talk .err"));
    expect(box().value).toBe(words);
    expect(fields()[1]!.value).toBe(first.command);
    expect(calls[0]!.body).toEqual({ text: words, home: { scope: "profiles", history: [], profile: { ...first, name: "Careful" } } });
    enter(box());
    await until("form filled", () => fields()[1]!.value === second.command);
    expect(calls).toHaveLength(2);
    button("Save").click();
    await until("saved", () => calls.length === 3);
    expect(calls[2]!.body).toEqual({ ...second, id: first.id });
  });

  it("keeps Product and profile drafts separate across navigation, including when no profiles exist", async () => {
    const place = glance([], 0);
    place.page.profiles = [];
    const calls = kernelOf({ "GET /api/place": () => place });
    show("/", []);
    await tick();
    button("Plan from a specification").click();
    await tick();
    const idea = "A library for friends";
    type(root.querySelector<HTMLTextAreaElement>(".newp textarea")!, idea);
    button("Plan with Agent").click();
    type(box(), "A different Product");
    await tick();
    expect(button("Prepare plan for review").disabled).toBe(true);
    expect(root.querySelector(".profilePicker a")?.getAttribute("href")).toBe("/agents");
    show("/agents", []);
    await tick();
    expect(box().value).toBe("");
    put(fields()[0]!, "Working draft");
    type(box(), "Use a different command");
    await tick();
    show("/", [first]);
    await tick();
    expect(box().value).toBe("A different Product");
    expect(root.querySelector<HTMLTextAreaElement>(".newp textarea")?.value).toBe(idea);
    expect(picker().value).toBe(first.id);
    expect(button("Prepare plan for review").disabled).toBe(false);
    show("/agents", [first]);
    await tick();
    expect(fields()[0]?.value).toBe("Working draft");
    expect(box().value).toBe("Use a different command");
    expect(calls.every((call) => call.method === "GET")).toBe(true);
  });

  it("opens Agent profiles from the picker and returns to the selected profile, spec and Start paused choice", async () => {
    const profiles = [first, second];
    const calls = kernelOf({});
    show("/", profiles);
    button("Plan from a repository").click();
    await tick();
    const spec = "Use /work/bookshop and keep existing titles.";
    type(root.querySelector<HTMLTextAreaElement>(".newp textarea")!, spec);
    root.querySelector<HTMLInputElement>(".newp .startPaused input")!.click();
    picker().value = second.id;
    picker().dispatchEvent(new Event("change", { bubbles: true }));
    await tick();
    picker().value = "";
    picker().dispatchEvent(new Event("change", { bubbles: true }));
    expect(window.location.pathname).toBe("/agents");
    show("/agents", profiles);
    expect(root.querySelector(".agentProfiles a")?.textContent).toBe("Return to Bring in a Product");
    show("/", profiles);
    expect(picker().value).toBe(second.id);
    expect(root.querySelector<HTMLTextAreaElement>(".newp textarea")!.value).toBe(spec);
    expect(root.querySelector<HTMLInputElement>(".newp .startPaused input")!.checked).toBe(true);
    expect(calls).toHaveLength(0);
  });

  it("blocks starting with a deleted profile instead of quietly picking another command", async () => {
    const calls = kernelOf({ "GET /api/place": () => glance([], 0) });
    show("/", [first, second]);
    button("Plan from a specification").click();
    await tick();
    type(root.querySelector<HTMLTextAreaElement>(".newp textarea")!, "Publish a book");
    show("/", [second]);
    await tick();
    expect(button("Start").disabled).toBe(true);
    expect(root.querySelector(".profilePicker [role=alert]")?.textContent).toContain("deleted");
    picker().value = second.id;
    picker().dispatchEvent(new Event("change", { bubbles: true }));
    await tick();
    expect(button("Start").disabled).toBe(false);
    expect(calls.every((call) => call.method === "GET")).toBe(true);
  });

  it("reviews a legacy import on its own page and keeps profile edits in the tab only", async () => {
    const place = glance([], 0);
    place.page.profiles = [first, second];
    const words = "Import /work/library and plan book sharing";
    const calls = kernelOf({
      "GET /api/place": () => place,
      "POST /api/say": () => ({ message: "Review the proposed import.", creation: { words, bring: true } }),
      "POST /api/make": () => ({ product: { href: "/p/library" }, bring: null }),
    });
    show("/", [first, second]);
    await tick();
    type(box(), words);
    enter(box());
    await until("proposal", () => !!root.querySelector("#conv .chatProduct a"));
    const review = root.querySelector("#conv .chatProduct a")!.getAttribute("href")!;
    expect(review).toMatch(/^\/agent-runs\?review=import&local=[\da-f-]+$/);
    show(review, [first, second]);
    await until("profile picker on the page", () => !!root.querySelector("#field .profilePicker"));
    expect(root.querySelector<HTMLTextAreaElement>("#field .newp textarea")!.value).toBe(words);
    expect(root.querySelector("#talk .newp")).toBeNull();
    expect(root.querySelector(".crumbs .here")?.textContent).toBe("Review import");
    expect(root.querySelector('.crumbs a[href="/agent-runs"]')).toBeNull();
    expect(picker().value).toBe(first.id);
    picker().value = second.id;
    picker().dispatchEvent(new Event("change", { bubbles: true }));
    button("Plan with Agent").click();
    await tick();
    show("/agents", [first, second]);
    expect(root.querySelector(".agentProfiles a")?.getAttribute("href")).toBe(review);
    show(review, [first, second]);
    expect(picker().value).toBe(second.id);
    button("Prepare plan for review").click();
    await until("submitted", () => calls.some((call) => call.path === "/api/make"));
    expect(calls.filter((call) => call.method === "POST").map((call) => [call.path, call.body])).toEqual([
      ["/api/say", { text: words, home: { scope: "products", history: [] } }],
      ["/api/make", { kind: "product", words, bring_in: true, halted: true, agent_profile: second.id }],
    ]);
    render(null, root);
    show(review, [first, second]);
    expect(root.querySelector("#field")?.textContent).toContain("original tab");
    expect(root.querySelector("#field .newp")).toBeNull();
  });
});
