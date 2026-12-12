import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { sections } from "./draw_support";
import { factOf, titles } from "./open_support";
import type { PlaceAt } from "../src/api";
import { page as tokensPage } from "../src/pages/Tokens";
import { parse } from "../src/router";
import { glance, productsRow } from "./frame_made_up";
import { taking, token } from "./figures_made_up";
import { kernel } from "./pages_made_up";

let root: HTMLElement;
beforeEach(() => {

  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  vi.restoreAllMocks();
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => clean(e.textContent));
const tick = () => new Promise((done) => setTimeout(done, 0));
const nothing = () => {};
const Tokens = tokensPage.View;
const at = parse("/tokens", "");

const TWO: PlaceAt<"products"> = glance([productsRow(), productsRow({ id: "quill", name: "Quill", href: "/p/quill" })], 0);
const ROWS = [
  token(1, { name: "builder on the main line", last_used_ms: Date.UTC(2026, 2, 20, 14, 0) }),
  token(2, { name: "checker", product: "quill", line: 2, struck_ms: Date.UTC(2026, 2, 19, 12, 30) }),
];

/** Press "+ Make a token" at the head of the list: the form opens in place. */
async function open() {
  root.querySelector<HTMLButtonElement>(".overviewHead button.make")!.click();
  await tick();
}

async function submit() {
  root.querySelector<HTMLFormElement>("form.tk")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
  await tick();
  await tick();
}

function typeName(value: string) {
  const box = root.querySelector<HTMLInputElement>("form.tk input.in")!;
  box.value = value;
  box.dispatchEvent(new Event("input", { bubbles: true }));
}

describe("tokens", () => {
  it("reads the tokens, and the glance for its frame and the Products a token may name", async () => {
    const k = kernel((address) => (address === "/api/tokens" ? { tokens: ROWS } : TWO));
    vi.stubGlobal("fetch", k.fetch);
    const data = await tokensPage.read(at);
    expect([...k.asked].sort()).toEqual(["/api/place", "/api/tokens"]);
    expect(tokensPage.frame(data)).toEqual(TWO.frame);
    expect(data.tokens).toEqual(ROWS);
  });

  it("lists each token: its name, Product, line, when it was made, last used and struck; Strike only on a live one", () => {
    render(<Tokens data={{ tokens: ROWS, glance: TWO }} route={at} again={nothing} />, root);
    expect(text("table.toks thead th").map(title => title.replace(/ [↕↑↓]$/, ""))).toEqual(["Name", "Product", "Line", "Made", "Last used", "Struck"]);
    expect([...root.querySelectorAll("table.toks tbody tr")].map((tr) => [...tr.querySelectorAll("td")].map((td) => clean(td.textContent)))).toEqual([
      ["builder on the main line", "Lantern", "1", "03-16 09:00", "03-20 14:00", "live Strike"],
      ["checker", "Quill", "2", "03-16 09:00", "never", "03-19 12:30"],
    ]);
    expect(titles(root)).toEqual(["Agent access"]);
    expect(factOf(root, "tokens")).toBe("2 · 1 live");
    expect(root.querySelectorAll("button.strike").length).toBe(1);
  });

  it("sorts and paginates without losing the action for each token", async () => {
    const tokens = Array.from({ length: 26 }, (_, i) => token(i + 1, { name: "Agent " + (26 - i) }));
    render(<Tokens data={{ tokens, glance: TWO }} route={at} again={nothing} />, root);
    expect(text("table.toks tbody tr")).toHaveLength(25);
    root.querySelector<HTMLButtonElement>("table.toks th button")!.click();
    await tick();
    expect(text("td.nm")[0]).toBe("Agent 1");
    root.querySelector<HTMLButtonElement>(".turn button:last-child")!.click();
    await tick();
    expect(text("td.nm")).toEqual(["Agent 26"]);
    expect(text("button.strike")).toEqual(["Strike"]);
  });

  it("is the list first: the form that makes one opens in place from the head of the list, and closes again", async () => {
    render(<Tokens data={{ tokens: ROWS, glance: TWO }} route={at} again={nothing} />, root);
    expect(sections(root)).toEqual(["tokens"]);
    expect(root.querySelector(".ph")).toBeNull();
    expect(root.querySelector("form.tk")).toBeNull();
    const button = root.querySelector<HTMLButtonElement>(".overviewHead button.make")!;
    expect(clean(button.textContent)).toBe("+ Make a token");
    expect(button.getAttribute("aria-expanded")).toBe("false");
    await open();
    // In place: inside the list's card, under its head and above its rows.
    expect([...root.querySelector(".card.toks")!.children].map((e) => e.tagName.toLowerCase() + "." + e.className)).toEqual(["p.fine first what", "form.nf tk", "div.collection"]);
    expect(text("form.tk h3")).toEqual(["Make a token"]);
    expect(clean(button.textContent)).toBe("Close");
    expect(button.getAttribute("aria-expanded")).toBe("true");
    await open();
    expect(root.querySelector("form.tk")).toBeNull();
  });

  it("puts the setup links last, after the list", () => {
    const setup_links = [{ made_ms: Date.UTC(2026, 2, 18, 9, 0), used_ms: null, good_until_ms: Date.UTC(2026, 2, 18, 10, 0) }];
    render(<Tokens data={{ tokens: ROWS, glance: TWO, setup_links }} route={at} again={nothing} />, root);
    expect(sections(root)).toEqual(["tokens", "setup-links"]);
    expect(factOf(root, "setup-links")).toBe("1");
    expect(root.querySelector('section.sec[data-section="setup-links"] .f.loud')).toBeNull();
  });

  it("makes a token by posting the contract's body, and shows the secret once with how the CLI takes it", async () => {
    const made = { token: token(3, { name: "builder two", product: "quill" }), secret: "made-up-secret-123" };
    const k = taking(() => ({ status: 200, body: made }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    render(<Tokens data={{ tokens: ROWS, glance: TWO }} route={at} again={again} />, root);
    await open();
    expect(text("form.tk select option")).toEqual(["Lantern", "Quill"]);

    const pick = root.querySelector<HTMLSelectElement>("form.tk select")!;
    pick.value = "quill";
    pick.dispatchEvent(new Event("change", { bubbles: true }));
    await tick();
    typeName("  builder two ");
    await tick();
    await submit();

    expect(k.calls.length).toBe(1);
    expect(k.calls[0]!.url).toBe("/api/token");
    expect(k.calls[0]!.method).toBe("POST");
    expect(k.calls[0]!.headers["Idempotency-Key"]).toBeTruthy();
    expect(k.calls[0]!.body).toEqual({ act: "make", kind: "agent", product: "quill", name: "builder two" });
    expect(text("code.secret")).toEqual(["made-up-secret-123"]);
    expect(text(".made")[0]).toContain("It is shown this once and never again.");
    expect(text(".made")[0]).toContain("PROVOST_TOKEN");
    expect(again).toHaveBeenCalledTimes(1);

    // The page is drawn again from the kernel's list; the list never carries a secret, and the form stays open while
    // the secret shows: the button at the list's head cannot close it away.
    render(<Tokens data={{ tokens: [...ROWS, made.token], glance: TWO }} route={at} again={again} />, root);
    expect(root.querySelector("table.toks")!.textContent).not.toContain("made-up-secret-123");
    expect(text("code.secret")).toEqual(["made-up-secret-123"]);
    const button = root.querySelector<HTMLButtonElement>(".overviewHead button.make")!;
    expect(button.disabled).toBe(true);
    button.click();
    await tick();
    expect(text("code.secret")).toEqual(["made-up-secret-123"]);
    // He takes it off the page: the form closes, and the list is the page again.
    root.querySelector<HTMLButtonElement>(".made button")!.click();
    await tick();
    expect(root.textContent).not.toContain("made-up-secret-123");
    expect(root.querySelector("form.tk")).toBeNull();
    expect(root.querySelector<HTMLButtonElement>(".overviewHead button.make")!.disabled).toBe(false);
    expect(clean(root.querySelector(".overviewHead button.make")!.textContent)).toBe("+ Make a token");
  });

  it("asks for a name before it posts, and says the kernel's refusal", async () => {
    const k = taking(() => ({ status: 400, body: { error: { code: "invalid", message: "A token needs a name.", detail: { field: "name" } } } }));
    vi.stubGlobal("fetch", k.fetch);
    render(<Tokens data={{ tokens: [], glance: TWO }} route={at} again={nothing} />, root);
    await open();
    await submit();
    expect(k.calls).toEqual([]);
    expect(text("form.tk .err")).toEqual(["Give the token a name, so you know later whose it is."]);
    typeName("x");
    await tick();
    await submit();
    expect(k.calls.length).toBe(1);
    expect(text("form.tk .err")).toEqual(["A token needs a name."]);
    expect(root.querySelector("code.secret")).toBeNull();
    expect(text(".card.toks > .fine:not(.what)")).toEqual(["No token has been made."]);
  });

  it("strikes a token by its id and reads the list again; a refusal is said", async () => {
    let fail = false;
    const k = taking(() => (fail ? { status: 404, body: { error: { code: "not_found", message: "There is no such token." } } } : { status: 200, body: { token: { ...ROWS[0]!, struck_ms: 1 } } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    render(<Tokens data={{ tokens: ROWS, glance: TWO }} route={at} again={again} />, root);
    root.querySelector<HTMLButtonElement>("button.strike")!.click();
    await tick();
    await tick();
    expect(k.calls[0]!.url).toBe("/api/token");
    expect(k.calls[0]!.body).toEqual({ act: "strike", id: "tok-1" });
    expect(again).toHaveBeenCalledTimes(1);

    fail = true;
    root.querySelector<HTMLButtonElement>("button.strike")!.click();
    await tick();
    await tick();
    expect(text(".card.toks .err")).toEqual(["The token builder on the main line was not struck. There is no such token."]);
    expect(again).toHaveBeenCalledTimes(1);
  });

  it("says a Product is needed first when there is none", async () => {
    render(<Tokens data={{ tokens: [], glance: glance([], 0) }} route={at} again={nothing} />, root);
    await open();
    expect(root.querySelector("form.tk")).toBeNull();
    expect(text(".fine:not(.what)")[0]).toContain("there is no Product yet");
  });
});
