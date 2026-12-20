// The glance's two boxes: a new Product from his words or a spec, and bringing an existing Product in. Each is one
// box and nothing else is asked; what is posted is exactly the contract's body.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ProductsRow } from "../src/api";
import { page as productsPage } from "../src/pages/Products";
import { BRING_EXAMPLE, bringWords } from "../src/parts/bring";
import { parse } from "../src/router";
import { bring, WORDS } from "./bring_made_up";
import { banner, glance, productsRow, T0 } from "./frame_made_up";
import { kernelOf, until } from "./speak_made_up";
import type { Called } from "./speak_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  window.history.replaceState(null, "", "/");
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const Glance = productsPage.View;
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const button = (label: string) => [...root.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === label)!;
const tick = () => new Promise((done) => setTimeout(done, 0));
const sent = (calls: Called[]) => calls.map((call) => [call.path, call.body]);
const SPEC = "Pebble: a tide table for one beach.\nShow today's two high tides and two low tides.";
const made = (id: string, name: string, over: object = {}) => ({ change: 1, product: { id, name, href: "/p/" + id }, restored: false, record: banner().record, say: "SAY-1", bring: bring({ state: "studying" }), ...over });

async function open(label: string, again: () => void = () => {}): Promise<void> {
  render(<Glance data={glance([productsRow()], 1)} route={parse("/", "")} again={again} />, root);
  button(label === "+ New Product" ? "Plan from a specification" : "Plan from a repository").click();
  await tick();
}

async function say(words: string): Promise<void> {
  const box = root.querySelector<HTMLTextAreaElement>("form.newp textarea")!;
  box.value = words;
  box.dispatchEvent(new Event("input", { bubbles: true }));
  await tick();
}

describe("the glance's two buttons", () => {
  it.each([["+ New Product", "Start"], ["Bring in a Product", "Bring it in"]] as const)("chooses one specific profile before the first run from %s", async (label, submit) => {
    const calls = kernelOf({ "POST /api/make": () => made("pebble", "Pebble") });
    const data = glance([], 0);
    data.page.profiles = [
      { id: "first", name: "Careful", command: "codex --model gpt-a" },
      { id: "quick", name: "Quick", command: "codex --model gpt-b" },
    ];
    render(<Glance data={data} route={parse("/", "")} again={() => {}} />, root);
    button(label === "+ New Product" ? "Plan from a specification" : "Plan from a repository").click();
    await tick();
    await say(SPEC);
    const select = root.querySelector<HTMLSelectElement>(".profilePicker select")!;
    expect(select.value).toBe("first");
    expect(root.querySelector(".lede")).toBeNull();
    expect(root.querySelector(".newp .h2r .specFile")).not.toBeNull();
    expect(root.querySelector(".profilePicker a")).toBeNull();
    expect(text(".profilePicker option")).toEqual(["Careful", "Quick", "Agent profiles…"]);
    expect(root.querySelector("#make-agent,#make-model,#make-billing")).toBeNull();
    select.value = "quick";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await tick();
    button(submit).click();
    await until("make", () => calls.length === 1);
    expect(calls[0]!.body).toEqual({ kind: "product", words: SPEC, agent_profile: "quick", ...(submit === "Start" ? {} : { bring_in: true }) });
  });

  it("opens an empty Product with the Agent and no setup questions", async () => {
    const calls = kernelOf({ "POST /api/make": () => made("untitled-product", "Untitled Product", { bring: null }) });
    render(<Glance data={glance([], 0)} route={parse("/", "")} again={() => {}} />, root);
    button("+ New Product").click();
    await until("destination", () => location.pathname === "/p/untitled-product");
    expect(location.pathname).toBe("/p/untitled-product");
    expect(sent(calls)).toEqual([["/api/make", {kind: "product", discover: true}]]);
    expect(root.querySelector("form.newp")).toBeNull();
  });

  it("asks only for the repository and opens the Product while it is studied", async () => {
    const calls = kernelOf({ "POST /api/make": () => made("tides", "Tides") });
    render(<Glance data={glance([], 0)} route={parse("/", "")} again={() => {}} />, root);
    button("Bring in a Product").click();
    await tick();
    const input = root.querySelector<HTMLInputElement>("form.newp input")!;
    input.value = "/home/me/My Tides";
    input.dispatchEvent(new Event("input", { bubbles: true }));
    await tick();
    button("Open Product").click();
    await until("destination", () => location.pathname === "/p/tides");
    expect(location.pathname).toBe("/p/tides");
    expect(sent(calls)).toEqual([["/api/make", {kind:"product", discover:true, bring_in:true, remote: input.value}]]);
  });

  it("stand side by side, and each opens one box in place with nothing else asked", async () => {
    render(<Glance data={glance([productsRow()], 1)} route={parse("/", "")} again={() => {}} />, root);
    expect(text('.portfolio button.btn')).toEqual(["+ New Product", "Bring in a Product"]);
    expect(root.querySelector("form.newp")).toBeNull();

    button("Plan from a specification").click();
    await tick();
    expect(text("form.newp .h2r h2")).toEqual(["New Product"]);
    // Starting paused requires no planning session.
    expect(root.querySelectorAll("form.newp > textarea, form.newp > input, form.newp > select, form.newp > label:not(.btn)").length).toBe(1);
    expect(root.querySelector("form.newp details")).toBeNull();
    expect(root.querySelector<HTMLInputElement>("form.newp input[type=checkbox]")?.checked).toBe(false);
    expect(button("Plan with Agent").getAttribute("aria-pressed")).toBe("false");
    expect(root.querySelector("form.newp textarea")?.getAttribute("placeholder")).toBe("Your words, or a spec you paste");
    expect(text("form.newp .btns button")).toEqual(["Start", "Cancel"]);

    button("Cancel").click();
    await tick();
    button("Plan from a repository").click();
    await tick();
    expect(root.querySelectorAll("form.newp").length).toBe(1);
    expect(text("form.newp .h2r h2")).toEqual(["Bring in a Product"]);
    // The kernel chooses the work branch.
    expect(root.querySelectorAll("form.newp > textarea, form.newp > input, form.newp > select").length).toBe(1);
    expect(root.querySelector("form.newp details")).toBeNull();
    expect(root.querySelector("form.newp textarea")?.getAttribute("placeholder")).toBe("Where it is, and what you want of it, in your words.");
    expect(text("form.newp .eg")).toEqual(["For example: “" + BRING_EXAMPLE + "”"]);
    expect(text("form.newp .btns button")).toEqual(["Bring it in", "Cancel"]);
    expect(text("form.newp .btns span")).toEqual(["Starting or planning can use your subscription or API credits."]);
    expect(root.querySelectorAll("form.newp [style]").length).toBe(0);

    button("Cancel").click();
    await tick();
    expect(root.querySelector("form.newp")).toBeNull();
  });
});

describe("+ New Product", () => {
  it.each(["+ New Product", "Bring in a Product"])("can save %s paused without requesting a plan", async (entry) => {
    const words = entry === "+ New Product" ? SPEC : WORDS;
    const calls = kernelOf({ "POST /api/make": () => made("pebble", "Pebble") });
    await open(entry);
    await say(words);
    const checkbox = root.querySelector<HTMLInputElement>(".startPaused input")!;
    checkbox.click();
    await tick();
    button("Plan with Agent").click();
    await tick();
    expect(checkbox.checked).toBe(false);
    checkbox.click();
    await tick();
    expect(button("Plan with Agent").getAttribute("aria-pressed")).toBe("false");
    expect(calls).toHaveLength(0);
    button("Save paused").click();
    await until("Overview opens", () => window.location.pathname === "/p/pebble");
    expect(sent(calls)).toEqual([["/api/make", { kind: "product", words, paused: true, ...(entry === "+ New Product" ? {} : { bring_in: true }) }]]);
  });


  it("planning creates a paused Product only after explicit submission",async()=>{
    const calls=kernelOf({"POST /api/make":()=>made("pebble","Pebble")});
    await open("+ New Product");
    await say(SPEC);
    button("Plan with Agent").click();
    await tick();
    expect(calls).toEqual([]);
    button("Prepare plan for review").click();
    await until("the plan opens",()=>window.location.pathname==="/p/pebble/brought");
    expect(sent(calls)).toEqual([["/api/make",{kind:"product",words:SPEC,halted:true}]]);
  });
  it("refuses an empty box in the page, and posts nothing", async () => {
    const calls = kernelOf({});
    await open("+ New Product");
    button("Start").click();
    await tick();
    expect(text("form.newp .err")).toEqual(["Say what it is first: a line is enough."]);
    await say("   \n ");
    button("Start").click();
    await tick();
    expect(calls).toEqual([]);
  });

  it("posts his words alone, kept as typed, and takes him to what Provost is doing with it", async () => {
    const calls = kernelOf({ "POST /api/make": () => made("pebble", "Pebble", { bring: bring({ from: "spec", state: "formalizing" }) }) });
    await open("+ New Product");
    await say(SPEC);
    button("Start").click();
    await until("he is at what Provost is doing with it", () => window.location.pathname === "/p/pebble/brought");
    expect(sent(calls)).toEqual([["/api/make", { kind: "product", words: SPEC }]]);
    expect(calls[0]!.key).not.toBeNull();
  });

});

describe("Bring in a Product", () => {
  it("refuses an empty box in the page, and posts nothing", async () => {
    const calls = kernelOf({});
    await open("Bring in a Product");
    button("Bring it in").click();
    await tick();
    expect(text("form.newp .err")).toEqual(["Say where it is first: a folder or a git address, and what you want of it."]);
    expect(calls).toEqual([]);
  });

  it("posts bring_in and his words alone, and takes him to what Provost is doing with it", async () => {
    const calls = kernelOf({ "POST /api/make": () => made("thimble", "Thimble") });
    await open("Bring in a Product");
    await say(WORDS);
    button("Bring it in").click();
    await until("he is at what Provost is doing with it", () => window.location.pathname === "/p/thimble/brought");
    expect(sent(calls)).toEqual([["/api/make", { kind: "product", bring_in: true, words: WORDS }]]);
  });

  it("can request a plan before working without choosing a branch", async () => {
    const calls = kernelOf({ "POST /api/make": () => made("thimble", "Thimble") });
    await open("Bring in a Product");
    expect(root.querySelector("form.newp .more")).toBeNull();
    await say(WORDS);
    button("Plan with Agent").click();
    await tick();
    button("Prepare plan for review").click();
    await until("he is at what Provost is doing with it", () => window.location.pathname === "/p/thimble/brought");
    expect(sent(calls)).toEqual([["/api/make", { kind: "product", bring_in: true, words: WORDS, halted: true }]]);
  });

  it("shows the kernel's refusal under the box in plain words, and keeps his words in it", async () => {
    const refusals = [
      { status: 400, error: { code: "invalid", message: "No word of them is a path or a git address.", detail: { field: "words", reason: "no_place" } }, says: "Provost found no place in your words: No word of them is a path or a git address." },
      { status: 502, error: { code: "remote_failed", message: "fatal: repository not found" }, says: "Nothing could be fetched from that place. Is it a git repository, and can this machine reach it? git: fatal: repository not found" },
      // A host with no git credential, asked for a private remote: what is missing is said, and git's own line is the fine print.
      {
        status: 502,
        error: { code: "remote_failed", message: "the remote wants a login and this machine holds none. Git said: fatal: could not read Username for 'https://git.example.test': terminal prompts disabled", detail: { reason: "no_login", credential_given: false, git: "fatal: could not read Username for 'https://git.example.test': terminal prompts disabled" } },
        says: "That remote wants a login, and this machine holds none. On a host, give it the secret PROVOST_GIT_CREDENTIAL (deploy/README.md, \"A private remote\"); on your own PC, sign git in to that remote. git: fatal: could not read Username for 'https://git.example.test': terminal prompts disabled",
      },
      { status: 400, error: { code: "invalid", message: "its slug is taken", detail: { field: "name" } }, says: "It has no name Provost can use: its slug is taken" },
    ];
    for (const refusal of refusals) {
      kernelOf({ "POST /api/make": () => ({ status: refusal.status, body: { error: refusal.error } }) });
      await open("Bring in a Product");
      await say("Bring in my recipe box, please.");
      button("Bring it in").click();
      await until("the refusal is shown", () => root.querySelector("form.newp .err") !== null);
      expect(text("form.newp .err")).toEqual([refusal.says]);
      expect(root.querySelector<HTMLTextAreaElement>("form.newp textarea")!.value).toBe("Bring in my recipe box, please.");
      expect(window.location.pathname).toBe("/");
      render(null, root);
    }
  });

  it("a record held by another Provost: the list is read again, and 'Take it over' posts the same words with take_over", async () => {
    let asked = 0;
    const calls = kernelOf({
      "POST /api/make": () => (++asked === 1 ? { status: 409, body: { error: { code: "held_by_another", message: "held", detail: { holder: "provost-other" } } } } : made("quill", "Quill", { restored: true, bring: null })),
    });
    const again = vi.fn();
    await open("Bring in a Product", again);
    await say("It is at /srv/git/quill.git.");
    button("Bring it in").click();
    await until("the refusal is shown", () => root.querySelector("form.newp .err") !== null);
    expect(text("form.newp .err")[0]).toContain("held by another Provost, named provost-other");
    expect(again).toHaveBeenCalledTimes(1);

    button("Take it over").click();
    await until("it says it is made", () => root.querySelector(".made") !== null);
    expect(sent(calls)[1]).toEqual(["/api/make", { kind: "product", bring_in: true, words: "It is at /srv/git/quill.git.", take_over: true }]);
    // Its record was already there: he stays at the glance, which says so and is read again.
    expect(window.location.pathname).toBe("/");
    expect(text(".made")[0]).toContain("Quill is made. Its record was already on the remote");
    expect(root.querySelector(".made a")?.getAttribute("href")).toBe("/p/quill");
    expect(root.querySelector("form.newp")).toBeNull();
    expect(again).toHaveBeenCalledTimes(2);
  });
});

describe("a Product's row on the glance", () => {
  const row = (state: "studying" | "formalizing" | "to_vet" | "could_not" | "vetted", over: Partial<ProductsRow> = {}) =>
    productsRow({ id: "thimble", name: "Thimble", href: "/p/thimble", bring: { state, since_ms: T0, href: "/p/thimble/brought" }, ...over });

  it("says in one line where Provost stands with it while it is at work or could not finish, linking what it made; his to confirm is said in Needs you; confirmed, nothing is said", () => {
    for (const [state, words] of [["studying", "Provost is studying it ›"], ["formalizing", "Provost is formalizing it ›"], ["could_not", "Provost could not finish it ›"]] as const) {
      render(<Glance data={glance([row(state)], 0)} route={parse("/", "")} again={() => {}} />, root);
      expect(text(".project .bringline")).toEqual([words]);
      expect(root.querySelector(".project .bringline a")?.getAttribute("href")).toBe("/p/thimble/brought");
    }
    // Made, and his to confirm: the row's Needs you cell says "1 to confirm" and leads there; no link repeats it (item 262).
    const waits = banner({ needs: { open: 0, holding: 0, href: "/p/thimble/needs", to_vet: "/p/thimble/brought" } });
    render(<Glance data={glance([row("to_vet", { banner: waits })], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(root.querySelector(".bringline")).toBeNull();
    expect(text(".project .need div")).toEqual(["1 to confirm"]);
    expect(root.querySelector(".project a.need")?.getAttribute("href")).toBe("/p/thimble/brought");
    render(<Glance data={glance([row("vetted"), productsRow()], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(root.querySelector(".bringline")).toBeNull();
    expect(bringWords("vetted")).toBe("confirmed by you");
  });

  it("says no line of the record on the row (item 263): a Product with no remote says so in three quiet words that lead to where one is attached", () => {
    const alone = banner({ needs: { open: 1, holding: 0, href: "/p/thimble" }, record: { ...banner().record, state: "no_remote", pushed_change: null, pushed_ms: null } });
    render(<Glance data={glance([row("to_vet", { banner: alone }), productsRow()], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(root.querySelector(".strip .rec, .strip .stopmark")).toBeNull();
    expect(root.querySelector(".project a[href*=remote]")).toBeNull();
    expect(root.querySelector(".project a.need")?.getAttribute("href")).toBe("/p/thimble");
  });
});
