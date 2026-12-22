import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { OFFERED, Say, offerDoes } from "../src/parts/says";
import { current } from "../src/router";
import { frame, LANTERN, OUT2, PRODUCTS, REL2 } from "./frame_made_up";
import { kernelOf, reply, say, until } from "./speak_made_up";
import { FEA9_CRUMB, devOf, feaA } from "./variations_made_up";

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
describe("an offer of a DEV in a reply of Provost", () => {
  const acts = { takeBack: vi.fn(), press: vi.fn() };
  const offered = (input: Record<string, unknown>) => say(1, { replies: [reply(1, { text: "A small one is about $24 a month.", offers: [{ label: "Put A on DEV", command: "dev", input, spends: true }] })] });

  it("is in the list of what may be offered, in step with the kernel's", () => {
    expect(OFFERED).toEqual(["decide", "park", "resume", "pause", "give", "dev"]);
    expect(offerDoes({ label: "x", command: "dev", input: { product: "lantern", variation: 4 }, spends: true })).toBe("opens the prices; nothing is deployed until you press there");
  });

  it("opens the variation’s DEV confirmation in the Variations table and posts nothing", async () => {
    acts.press.mockClear();
    const a = { ...feaA({ dev: devOf("not_on_dev") }), in_view: true };
    const calls = kernelOf({ "GET /api/place": () => ({ frame: frame([PRODUCTS, LANTERN, OUT2, REL2, FEA9_CRUMB], { line: 4, in_view: a }), stop: "feature", page: {} }) });
    window.history.replaceState(null, "", "/p/lantern");
    render(<Say say={offered({ product: "lantern", variation: 4 })} zone="UTC" inAsk={false} acts={acts} />, root);
    expect(text(".offer button")).toEqual(["Put A on DEV"]);
    expect(text(".offer span")).toEqual(["yours alone · it opens the prices; nothing is deployed until you press there"]);
    root.querySelector<HTMLButtonElement>(".offer button")!.click();
    await until("he is at the confirm", () => current().put === 4);
    expect(current()).toMatchObject({ name: "variations", product: "lantern", thing: null, line: 4, put: 4 });
    expect(calls.map((c) => c.method + " " + c.path)).toEqual(["GET /api/place"]);
    expect(Object.fromEntries(calls[0]!.query)).toEqual({ product: "lantern", line: "4" });
    expect(acts.press).not.toHaveBeenCalled();
    expect(root.querySelector(".placed")).toBeNull();
  });

  it("opens only a deletion review on the specified line, with the record ID in the label", () => {
    acts.press.mockClear();
    const row = say(1, { replies: [reply(1, { offers: [{ label: "Continue", command: "delete",
      input: { product: "lantern", thing: "REL-2", line: 4, preview: true }, spends: false }] })] });
    render(<Say say={row} zone="UTC" inAsk={false} acts={acts} />, root);
    expect(text(".offer a")).toEqual(["Delete REL-2…"]);
    expect(root.querySelector(".offer a")?.getAttribute("href")).toBe("/p/lantern/configure?v=4&tab=releases&record=REL-2&review=delete");
    expect(root.querySelector(".offer button")).toBeNull();
    expect(acts.press).not.toHaveBeenCalled();
  });

  it("an offer of a command that is not offered is not drawn as a button", () => {
    const row = say(1, { replies: [reply(1, { offers: [{ label: "Delete it", command: "delete", input: { product: "lantern", name: "Lantern" }, spends: false }, { label: "Choose A", command: "main", input: { product: "lantern", variation: 4 }, spends: false }] })] });
    render(<Say say={row} zone="UTC" inAsk={false} acts={acts} />, root);
    expect(root.querySelector(".offer")).toBeNull();
  });
});
