// The one Menu, by place (items 247, 248): "Here" with what the page in view gives, the Product in view under its
// name, and Provost. An entry is there only where it applies; an entry that acts is the page's own part, and the
// Menu stays open on it until it is told to close.

import { render } from "preact";
import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Frame } from "../src/api";
import { crumbsOf } from "../src/frame/crumbs";
import { Menu } from "../src/frame/Menu";
import { TopBar } from "../src/frame/TopBar";
import { HereLinks } from "../src/parts/head";
import { parse } from "../src/router";
import { banner, FEA8, frame, LANTERN, OUT2, PRODUCTS, REL2 } from "./frame_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
});

const tick = () => new Promise((done) => setTimeout(done, 0));
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const entries = (group: string) => text("#menu .grp." + group + " [role=menuitem]");
const menu = () => root.querySelector("#menu");

const AT_FEA8 = frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8], { changed: { total: 6, not_seen: 2, href: "/p/lantern/changed?thing=FEA-8" } });

/** The top bar at an address, with the page's own entries, and the Menu opened. */
async function open(f: Frame | null, address: string, here?: (close: () => void) => ComponentChildren): Promise<void> {
  const route = parse(address.split("?")[0]!, address.includes("?") ? "?" + address.split("?")[1] : "");
  render(<TopBar frame={f} live route={route} crumbs={f !== null ? crumbsOf(f, route) : null} here={here ?? null} />, root);
  if (menu() === null) root.querySelector<HTMLButtonElement>(".menub")!.click();
  await tick();
}

/** An entry that acts, as a page's own part does: pressed, it draws itself again, and it closes the Menu only when it went through. */
function Acts(props: { close: () => void; refuse: boolean }) {
  const [said, setSaid] = useState<string | null>(null);
  const [asked, setAsked] = useState(false);
  if (!asked)
    return (
      <button class="go haltmany" type="button" onClick={() => setAsked(true)}>
        Halt what runs here
      </button>
    );
  return (
    <>
      <button class="go sure" type="button" onClick={() => (props.refuse ? setSaid("The record is read-only, so nothing can be halted from here.") : props.close())}>
        Yes, halt it
      </button>
      {said !== null && (
        <span class="err" role="alert">
          {said}
        </span>
      )}
    </>
  );
}

describe("the Menu, by place", () => {
  it("has three groups under small headings: Here with the place, the Product by its name, Provost", async () => {
    await open(AT_FEA8, "/p/lantern/f/FEA-8", (close) => <HereLinks frame={AT_FEA8} needs={3} thing="FEA-8" close={close} />);
    expect(text("#menu .gh")).toEqual(["Here · FEA-8", "Product tools · Lantern", "Provost"]);
    expect([...root.querySelectorAll("#menu .grp")].map((g) => g.getAttribute("aria-label"))).toEqual(["Here: FEA-8", "Lantern", "Provost"]);
    // Needs first, as he chose.
    expect(entries("here")).toEqual(["Needs you here · 3", "Changed here · 6, 2 not seen", "History of FEA-8"]);
    expect(entries("product")).toEqual(["What needs you", "Change details", "Budget and dates", "Configure", "Limits", "The measures", "Cost figure", "From outside", "Variations, side by side", "Activity", "Leaving"]);
    expect(entries("provost")).toEqual(["Products", "New Product", "Bring in a Product", "Coding agent sessions", "Machines", "Tokens", "Provost guide ↗", "Sign out"]);
    // At the foot, quiet: where the record is stored up to, then the zone the times are in.
    expect(text("#menu .grp.provost .zone")).toEqual(["Record stored on the remote up to change 142, 11:58.", "Times are in UTC."]);
  });

  it("the place of a tab is the thing the tab is of", async () => {
    await open(AT_FEA8, "/p/lantern/f/FEA-8?tab=runs", (close) => <HereLinks frame={AT_FEA8} needs={0} thing="FEA-8" close={close} />);
    expect(text(".crumbs a")).toEqual(["Products", "Lantern", "OUT-2", "REL-2", "FEA-8", "Runs"]);
    expect(text("#menu .gh")[0]).toBe("Here · FEA-8");
  });

  it("the Product's entries go to its pages, the whole Product's, with the line in view kept", async () => {
    const lantern = { ...LANTERN, href: "/p/lantern?v=3" };
    const b = banner();
    const f = frame([PRODUCTS, lantern, { ...FEA8, href: "/p/lantern/f/FEA-8?v=3" }], { banner: { ...b, product: { ...b.product, href: "/p/lantern?v=3" } }, changed: { total: 1, not_seen: 0, href: "/p/lantern/changed?thing=FEA-8&v=3" } });
    await open(f, "/p/lantern/f/FEA-8?v=3");
    const hrefs = [...root.querySelectorAll("#menu .grp.product a")].map((a) => a.getAttribute("href"));
    expect(hrefs).toEqual([
      "/p/lantern?v=3&tab=needs",
      "/p/lantern/changed?v=3",
      "/p/lantern?v=3#budget",
      "/p/lantern/configure?v=3",
      "/p/lantern/limits?v=3",
      "/p/lantern?v=3&tab=velocity",
      "/p/lantern/cost?v=3",
      "/p/lantern/outside?v=3",
      "/p/lantern/variations?v=3",
      "/p/lantern/history?v=3",
      "/p/lantern/leaving?v=3",
    ]);
  });

  it("at the Product itself, what Here says is said once, there", async () => {
    const f = frame([PRODUCTS, LANTERN], { changed: { total: 6, not_seen: 2, href: "/p/lantern/changed" } });
    await open(f, "/p/lantern", (close) => <HereLinks frame={f} needs={f.banner!.needs.open} thing={null} close={close} />);
    expect(text("#menu .gh")).toEqual(["Here · Lantern", "Product tools · Lantern", "Provost"]);
    expect(entries("here")).toEqual(["Needs you here · 2", "Changed here · 6, 2 not seen", "History of Lantern"]);
    expect(entries("product")).toEqual(["Budget and dates", "Configure", "Limits", "The measures", "Cost figure", "From outside", "Variations, side by side", "Leaving"]);
  });

  it("at the Product with nothing needing him and nothing changed, the lists are still reached, from the Product's group", async () => {
    const b = banner();
    const f = frame([PRODUCTS, LANTERN], { banner: { ...b, needs: { ...b.needs, open: 0, holding: 0 } }, changed: { total: 0, not_seen: 0, href: "/p/lantern/changed" } });
    await open(f, "/p/lantern", (close) => <HereLinks frame={f} needs={0} thing={null} close={close} />);
    expect(entries("here")).toEqual(["History of Lantern"]);
    expect(entries("product").slice(0, 2)).toEqual(["What needs you", "Change details"]);
    expect(entries("product")).not.toContain("Activity");
  });

  it("leaves out what does not apply: no Product in view, no Product's group, and no dim lines", async () => {
    await open(frame([PRODUCTS]), "/");
    expect(text("#menu .gh")).toEqual(["Provost"]);
    expect(entries("provost")).toEqual(["Products", "New Product", "Bring in a Product", "Coding agent sessions", "Machines", "Tokens", "Provost guide ↗", "Sign out"]);
    expect(root.querySelector("#menu .later, #menu [aria-disabled]")).toBeNull();
    expect(menu()!.textContent).not.toContain("Open a Product first");
    // A page with an entry of its own at the glance: Here is there, headed with the place.
    await open(frame([PRODUCTS]), "/terminals", () => (
      <button class="go haltmany" type="button">
        Stop all work
      </button>
    ));
    expect(text("#menu .gh")).toEqual(["Here · Coding agent sessions", "Provost"]);
    expect(text("#menu .grp.here button")).toEqual(["Stop all work"]);
  });

  it("holds before any read has answered: Provost's own entries, and no zone to say", async () => {
    await open(null, "/");
    expect(text("#menu .gh")).toEqual(["Provost"]);
    expect(root.querySelector("#menu .zone")).toBeNull();
  });

  it("closes when he moves to another address: an entry that took him somewhere has gone through", async () => {
    await open(AT_FEA8, "/p/lantern/f/FEA-8");
    expect(menu()).not.toBeNull();
    const route = parse("/p/lantern/terminal/RUN-12", "");
    render(<TopBar frame={AT_FEA8} live route={route} crumbs={crumbsOf(AT_FEA8, route)} here={null} />, root);
    await tick();
    expect(menu()).toBeNull();
  });

  it("closed by a move, it is not open again by itself when he comes back to the address", async () => {
    await open(AT_FEA8, "/p/lantern/f/FEA-8");
    const there = parse("/p/lantern/f/FEA-8", "");
    const away = parse("/p/lantern/terminal/RUN-12", "");
    render(<TopBar frame={AT_FEA8} live route={away} crumbs={crumbsOf(AT_FEA8, away)} here={null} />, root);
    await tick();
    render(<TopBar frame={AT_FEA8} live route={there} crumbs={crumbsOf(AT_FEA8, there)} here={null} />, root);
    await tick();
    expect(menu()).toBeNull();
    expect(root.querySelector(".menub")!.getAttribute("aria-expanded")).toBe("false");
    // Its button opens it again.
    root.querySelector<HTMLButtonElement>(".menub")!.click();
    await tick();
    expect(menu()).not.toBeNull();
  });

  it("is headed with the variation in view at the place, as the breadcrumb says it", async () => {
    const line = { n: 5, main: false, letter: "B", of: { kind: "feature", id: "FEA-8" }, made_from: null };
    await open({ ...AT_FEA8, in_view: line } as unknown as Frame, "/p/lantern/f/FEA-8?v=5", (close) => <HereLinks frame={AT_FEA8} needs={0} thing="FEA-8" close={close} />);
    expect(text("#menu .grp.here .gh")).toEqual(["Here · FEA-8 · B"]);
  });

  it("closed with Esc from inside, he is back on its button", async () => {
    await open(AT_FEA8, "/p/lantern/f/FEA-8", (close) => <HereLinks frame={AT_FEA8} needs={3} thing="FEA-8" close={close} />);
    root.querySelector<HTMLElement>("#menu .here summary")!.click();
    root.querySelector<HTMLAnchorElement>("#menu a.history")!.focus();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await tick();
    expect(menu()).toBeNull();
    expect(document.activeElement).toBe(root.querySelector(".menub"));
  });

  it("closes on a link, on Esc and on a click outside", async () => {
    await open(AT_FEA8, "/p/lantern/f/FEA-8", (close) => <HereLinks frame={AT_FEA8} needs={3} thing="FEA-8" close={close} />);
    const stay = (event: Event) => event.preventDefault();
    root.addEventListener("click", stay);
    root.querySelector<HTMLAnchorElement>("#menu .grp.here a.history")!.click();
    await tick();
    expect(menu()).toBeNull();

    root.querySelector<HTMLButtonElement>(".menub")!.click();
    await tick();
    root.querySelector<HTMLAnchorElement>("#menu .grp.product a")!.click();
    await tick();
    expect(menu()).toBeNull();

    root.querySelector<HTMLButtonElement>(".menub")!.click();
    await tick();
    expect(menu()).not.toBeNull();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await tick();
    expect(menu()).toBeNull();

    root.querySelector<HTMLButtonElement>(".menub")!.click();
    await tick();
    root.querySelector<HTMLElement>(".crumbs")!.click();
    await tick();
    expect(menu()).toBeNull();
    expect(root.querySelector(".menub")!.getAttribute("aria-expanded")).toBe("false");
    root.removeEventListener("click", stay);
  });

  it("stays open on an entry that acts and draws itself again, and on a refusal, with its words; it closes when the act goes through", async () => {
    await open(AT_FEA8, "/p/lantern/f/FEA-8", (close) => <Acts close={close} refuse />);
    root.querySelector<HTMLButtonElement>("#menu button.haltmany")!.click();
    await tick();
    // The button he pressed is gone from the page; the press was still inside the Menu.
    expect(text("#menu .grp.here button")).toEqual(["Yes, halt it"]);
    root.querySelector<HTMLButtonElement>("#menu button.sure")!.click();
    await tick();
    expect(text("#menu .grp.here .err[role=alert]")).toEqual(["The record is read-only, so nothing can be halted from here."]);
    expect(menu()).not.toBeNull();

    await open(AT_FEA8, "/p/lantern/f/FEA-8", (close) => <Acts close={close} refuse={false} />);
    // The entry is as he left it, asked once already; this time the kernel takes it.
    root.querySelector<HTMLButtonElement>("#menu button.sure")!.click();
    await tick();
    expect(menu()).toBeNull();
  });

  it("hands the page's entries the way to close it, and draws them anew as the page is read again", async () => {
    const close = vi.fn();
    render(<Menu frame={AT_FEA8} route={parse("/p/lantern/f/FEA-8", "")} place="FEA-8" here={<HereLinks frame={AT_FEA8} needs={1} thing="FEA-8" close={close} />} close={close} />, root);
    const stay = (event: Event) => event.preventDefault();
    root.addEventListener("click", stay);
    root.querySelector<HTMLAnchorElement>("#menu a.needs-here")!.click();
    expect(close).toHaveBeenCalledTimes(1);
    root.removeEventListener("click", stay);
    const quiet = frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8], { changed: { total: 0, not_seen: 0, href: "/p/lantern/changed?thing=FEA-8" } });
    render(<Menu frame={quiet} route={parse("/p/lantern/f/FEA-8", "")} place="FEA-8" here={<HereLinks frame={quiet} needs={0} thing="FEA-8" close={close} />} close={close} />, root);
    expect(entries("here")).toEqual(["History of FEA-8"]);
  });
});
