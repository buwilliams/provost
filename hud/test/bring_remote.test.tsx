// A Product on one machine only: the notice on its page, the one box on the ask of kind "remote", and what Provost
// made of a Product under "Yours to confirm".

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Needs } from "../src/api";
import { page as needPage } from "../src/pages/Need";
import { needsPage } from "./draw_support";
import { page as productPage } from "../src/pages/Product";
import { parse } from "../src/router";
import { bring, REMOTE, thimblePlace } from "./bring_made_up";
import { T0 } from "./frame_made_up";
import { needsRead } from "./pages_made_up";
import { kernelOf, until } from "./speak_made_up";
import type { Called } from "./speak_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  window.history.replaceState(null, "", "/p/thimble");
  window.localStorage.clear();
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const button = (label: string) => [...root.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === label)!;
const tick = () => new Promise((done) => setTimeout(done, 0));
const sent = (calls: Called[]) => calls.filter((call) => call.method === "POST").map((call) => [call.path, call.body]);

function needs(over: Partial<Needs["vet"]> = {}): Needs {
  const read = needsRead([REMOTE]);
  return { ...read, frame: thimblePlace(null).frame, vet: { ...read.vet, ...over } };
}

describe("the Product's page", () => {
  const Product = productPage.View;
  const draw = (data: ReturnType<typeof thimblePlace>) => render(<Product data={data} route={parse("/p/thimble", ["studying","could_not"].includes(data.page.bring?.state??"")?"":"?tab=settings")} again={() => {}} />, root);
  /** The Section "Remote", which is there only while the Product has none: opened as he would. */
  const openRemote = async () => {
    expect(text("section.sec[data-section=remote] .sech")).toEqual(["▸Remote · none attached"]);
    root.querySelector<HTMLButtonElement>("section.sec[data-section=remote] .sech button")!.click();
    await tick();
  };

  it("links the ask of kind remote where there is one; that it is his to confirm is no link on the page (item 262)", async () => {
    draw(thimblePlace(bring()));
    // The line under the banner is gone: the Remote Section says it once, with the way to attach one.
    await openRemote();
    expect(text(".onemachine")).toEqual(["On this machine only: no remote is attached. Attach a remote"]);
    expect(root.querySelector(".onemachine a")?.getAttribute("href")).toBe("/p/thimble/needs/ASK-2");
    // "awaiting your vetting ›" beside the tabs duplicated Needs you: the banner says "1 to confirm", and the Menu.
    expect(root.querySelector(".bringline")).toBeNull();
    expect(root.textContent).not.toContain("yours to confirm");
    expect(root.querySelector("section.sec[data-section=bringing]")).toBeNull();
  });

  it("says first, as a Section of its own, that Provost is still bringing it in, or could not finish", () => {
    draw(thimblePlace(bring({ state: "studying" })));
    expect(text("section.sec[data-first=true] .sech")).toEqual(["▾Bringing it in · Provost is studying it"]);
    expect(root.querySelector("section.sec[data-section=bringing] a")?.getAttribute("href")).toBe("/p/thimble/brought");
    // Budget is then not the first, and is closed.
    expect(root.querySelector("section.sec#budget")).toBeNull();
    draw(thimblePlace(bring({ state: "could_not" })));
    expect(text("section.sec[data-section=bringing] .f.loud")).toEqual(["· Provost could not finish it"]);
  });

  it("a Product with no remote says so in one quiet line, and attaches one in place: no ask, no other page", async () => {
    const calls = kernelOf({ "POST /api/change": () => ({ kind: "product", id: "thimble", thing: {}, change: 151 }) });
    draw(thimblePlace(null));
    await openRemote();
    expect(text(".onemachine")).toEqual(["On this machine only: no remote is attached. Attach a remote"]);
    expect(root.querySelector(".onemachine a")).toBeNull();
    expect(root.querySelector(".card.give.remote")).toBeNull();
    button("Attach a remote").click();
    await tick();
    const box = root.querySelector<HTMLInputElement>(".card.give.remote input")!;
    box.value = "/srv/git/thimble.git";
    box.dispatchEvent(new Event("input", { bubbles: true }));
    await tick();
    button("Attach it").click();
    await until("the remote is attached", () => root.querySelector(".attached") !== null);
    expect(sent(calls)).toEqual([["/api/change", { product: "thimble", thing: "thimble", remote: "/srv/git/thimble.git" }]]);
    expect(root.querySelector(".bringline")).toBeNull();
  });

  it("says neither once it has a remote and is vetted", () => {
    draw(thimblePlace(bring({ state: "vetted", vetted_ms: T0, one_machine: false, asks: [] }), true));
    expect(root.querySelector(".onemachine")).toBeNull();
    expect(root.querySelector(".bringline")).toBeNull();
  });
});

describe("the ask for a remote", () => {
  const Need = needPage.View;
  function draw(again: () => void = () => {}, row = REMOTE): void {
    const data = { ...needs(), detail: { ask: row, raised: { by: "provost", at_ms: REMOTE.raised_ms, run_href: null }, touches: [], says: [] } };
    render(<Need data={data} route={parse("/p/thimble/needs/ASK-2", "")} again={again} />, root);
  }
  async function type(value: string): Promise<void> {
    const box = root.querySelector<HTMLInputElement>("#remote-box")!;
    box.value = value;
    box.dispatchEvent(new Event("input", { bubbles: true }));
    await tick();
  }

  it("has one box for it, and refuses an empty one in the page", async () => {
    const calls = kernelOf({});
    draw();
    expect(text(".card.remote label")).toEqual(["Its remote: a git address or a path"]);
    expect(root.querySelectorAll(".card.remote input").length).toBe(1);
    // The remote's box is the one answer box: no words, no default, no "for every time"; "Later" beside it.
    expect(root.querySelector("textarea")).toBeNull();
    expect(text(".dec button:not(.tell-link)")).toEqual(["Later", "Dismiss"]);
    expect(root.querySelector(".dec label.al")).toBeNull();
    expect(text(".dec > span")).toEqual(["Its remote is given in the box above. Anything else about it is said to the Provost Agent."]);
    button("Attach it").click();
    await tick();
    expect(text(".card.remote .err")).toEqual(["Type its remote first: a git address or a path."]);
    expect(calls).toEqual([]);
  });

  it("posts change with the Product as the thing and the remote, then says where the record is now stored", async () => {
    const calls = kernelOf({ "POST /api/change": () => ({ kind: "product", id: "thimble", thing: {}, change: 5 }) });
    const again = vi.fn();
    draw(again);
    await type("  /srv/git/thimble.git ");
    button("Attach it").click();
    await until("it says where the record is stored", () => root.querySelector(".card.remote .attached") !== null);
    expect(sent(calls)).toEqual([["/api/change", { product: "thimble", thing: "thimble", remote: "/srv/git/thimble.git" }]]);
    expect(text(".card.remote .attached")).toEqual(["Attached. Its record and its code are now stored at /srv/git/thimble.git, and pushed there as they change."]);
    expect(again).toHaveBeenCalledTimes(1);
  });

  it("offers no box once the ask is answered", () => {
    draw(() => {}, { ...REMOTE, state: "decided", answer: "/srv/git/thimble.git", decided_ms: T0 });
    expect(root.querySelector(".card.remote")).toBeNull();
  });

  it("shows a remote that failed plainly, and keeps what he typed", async () => {
    kernelOf({ "POST /api/change": () => ({ status: 502, body: { error: { code: "remote_failed", message: "fatal: repository not found" } } }) });
    draw();
    await type("/srv/git/nowhere.git");
    button("Attach it").click();
    await until("the refusal is shown", () => root.querySelector(".card.remote .err") !== null);
    expect(text(".card.remote .err")).toEqual(["That remote could not be reached or used. Is it a git repository that takes pushes? (git: fatal: repository not found)"]);
    expect(root.querySelector<HTMLInputElement>("#remote-box")!.value).toBe("/srv/git/nowhere.git");
  });

  it("says what is missing when the remote wants a login this machine does not hold, or did not take the one it holds", async () => {
    for (const [given, says] of [
      [false, "That remote wants a login, and this machine holds none. On a host, give it the secret PROVOST_GIT_CREDENTIAL (deploy/README.md, \"A private remote\"); on your own PC, sign git in to that remote."],
      [true, "That remote did not take the login this machine holds. PROVOST_GIT_CREDENTIAL answers for its own host only, and its token must reach this repository."],
    ] as const) {
      kernelOf({ "POST /api/change": () => ({ status: 502, body: { error: { code: "remote_failed", message: "made-up words of the kernel", detail: { reason: "no_login", credential_given: given, git: "fatal: Authentication failed" } } } }) });
      draw();
      await type("https://git.example.test/owner/private.git");
      button("Attach it").click();
      await until("the refusal is shown", () => root.querySelector(".card.remote .err") !== null);
      expect(text(".card.remote .err")).toEqual([says]);
      render(null, root);
    }
  });
});

describe("yours to confirm", () => {
  const List = needsPage.View;
  it("lists what Provost made of a Product while it awaits his vetting, once, in the Section 'To confirm' of the Needs you tab, and not otherwise", async () => {
    render(<List data={needs({ brought: { state: "to_vet", href: "/p/thimble/brought", since_ms: T0 } })} route={parse("/p/thimble", "?tab=needs")} again={() => {}} />, root);
    // An ask stands before it, so the Section comes folded: opened as he would, and with it "Yours to confirm", which does not list it again.
    for (const name of ["to-confirm", "yours-to-confirm"]) {
      root.querySelector<HTMLButtonElement>('section.sec[data-section="' + name + '"] button.secw')!.click();
      await until(name + " is open", () => root.querySelector('section.sec.open[data-section="' + name + '"]') !== null);
    }
    expect(root.querySelectorAll("a.vr.brought").length).toBe(1);
    expect(text(".tovet a.vr.brought .qn")).toEqual(["Confirm what Provost made of Thimble"]);
    expect(root.querySelector(".tovet a.vr.brought")?.getAttribute("href")).toBe("/p/thimble/brought");
    expect(root.querySelector(".tovet a.vr.brought")?.closest("section.sec")?.getAttribute("data-section")).toBe("to-confirm");
    render(null, root);
    render(<List data={needs()} route={parse("/p/thimble", "?tab=needs")} again={() => {}} />, root);
    expect(root.querySelector(".tovet a.vr.brought")).toBeNull();
  });
});
