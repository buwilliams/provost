import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { crumbsOf } from "../src/frame/crumbs";
import { Shell } from "../src/frame/Shell";
import { parse } from "../src/router";
import { banner, FEA8, frame, LANTERN, OUT2, PRODUCTS, REL2, velocity } from "./frame_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(async () => {
  render(null, root);
  root.remove();
  // What the frame's parts tidy away when they are taken down is done a moment after: the next test starts clean.
  await new Promise((done) => setTimeout(done, 0));
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());

function draw(f: ReturnType<typeof frame> | null, live = true, out: string | null = null, into: string | null = null) {
  render(
    <Shell frame={f} live={live} out={out} into={into}>
      <p id="the-page">the page</p>
    </Shell>,
    root,
  );
}

describe("the frame, drawn from a Frame", () => {
  it("draws the breadcrumb from the path: the Product by name, what is below by number, the last one as where he is", () => {
    draw(frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8]));
    expect(text(".crumbs a")).toEqual(["Products", "Lantern", "OUT-2", "REL-2", "FEA-8"]);
    const links = [...root.querySelectorAll<HTMLAnchorElement>(".crumbs a")];
    expect(links.map((a) => a.getAttribute("href"))).toEqual(["/", "/p/lantern", "/p/lantern/o/OUT-2", "/p/lantern/r/REL-2", "/p/lantern/f/FEA-8"]);
    expect(links.map((a) => a.className)).toEqual(["", "", "", "", "here"]);
  });

  it("names a page that is not a stop of the rail as the last part, with nothing after a bar; the rail keeps his place", () => {
    const f = frame([PRODUCTS, LANTERN, REL2, FEA8]);
    render(
      <Shell frame={f} live={true} out={FEA8.href} into={null} route={parse("/p/lantern/cost", "")} crumbs={crumbsOf(f, parse("/p/lantern/cost", ""))}>
        <p>the page</p>
      </Shell>,
      root,
    );
    expect(text(".crumbs a")).toEqual(["Products", "Lantern", "Cost figure"]);
    expect(root.querySelector(".crumbs a.here")?.getAttribute("title")).toBe("Your cost figure");
    expect(root.querySelector(".crumbs a.here")?.getAttribute("aria-current")).toBe("page");
    expect(root.querySelector(".crumbs .tail")).toBeNull();
    expect(root.querySelector("#stops li.here b")?.textContent).toBe("Feature");
  });

  it("is in its order: the mark, 'You are at', the breadcrumb, the notices, 'Provost Agent', and the Menu last; no clock", () => {
    draw(frame([PRODUCTS, LANTERN], { stand_in: true }), false);
    const bar = root.querySelector("#where")!;
    expect([...bar.children].map((e) => e.tagName + "." + e.className)).toEqual(["A.mark", "SPAN.lbl", "NAV.crumbs", "SPAN.right"]);
    expect([...bar.querySelector(".right")!.children].map((e) => e.className)).toEqual(["standin", "notlive", "t-fold", "t-live", "menuw"]);
    expect(root.querySelector(".clock")).toBeNull();
    expect(root.querySelector("#where .mark")?.getAttribute("href")).toBe("/");
    // The toggle of the rail is here and nowhere else.
    expect(root.querySelectorAll(".t-fold").length).toBe(1);
    expect(root.querySelector("#talk .t-fold")).toBeNull();
  });

  it("draws the seven stops: those on his path linked with their thing under the label, the one he is at marked as where he is, Screen on DEV no link", () => {
    draw(frame([PRODUCTS, LANTERN, REL2, FEA8]));
    const stops = [...root.querySelectorAll("#stops li")];
    expect(stops.map((li) => li.querySelector("b")?.textContent)).toEqual(["Products", "Product", "Outcome", "Release", "Feature", "Task", "Screen on DEV"]);
    expect(stops.map((li) => li.className)).toEqual(["passed", "passed", "passed", "passed", "here", "", ""]);
    expect(stops.map((li) => li.getAttribute("aria-current"))).toEqual([null, null, null, null, "step", null, null]);
    // Each stop is one box of words, a link or plain: the scale is drawn beside the list, not in it.
    expect(stops.map((li) => li.firstElementChild?.tagName + "." + li.firstElementChild?.className)).toEqual(["A.s", "A.s", "A.s", "A.s", "A.s", "SPAN.s", "SPAN.s"]);
    expect(root.querySelector("#stops svg")).toBeNull();
    expect(stops.map((li) => li.querySelector("em")?.textContent ?? null)).toEqual(["All Products", "Lantern", "All Outcomes", "REL-2", "FEA-8", null, null]);
    expect(stops.map((li) => li.querySelector("a")?.getAttribute("href") ?? null)).toEqual(["/", "/p/lantern", "/p/lantern", "/p/lantern/r/REL-2", "/p/lantern/f/FEA-8", null, null]);
  });

  it("makes the stops below him links: to what he last opened there with its number under the label, or the first one down with none", () => {
    const below = [
      { href: "/p/lantern/o/OUT-2", opened: true },
      { href: "/p/lantern/r/REL-2", opened: true },
      { href: "/p/lantern/f/FEA-8?v=3", opened: true },
    ];
    render(
      <Shell frame={frame([PRODUCTS, LANTERN])} live={true} out="/" into="/p/lantern/o/OUT-2" below={below}>
        <p>the page</p>
      </Shell>,
      root,
    );
    const stops = [...root.querySelectorAll("#stops li")];
    expect(stops.map((li) => li.className)).toEqual(["passed", "here", "", "", "", "", ""]);
    expect(stops.map((li) => li.querySelector("a")?.getAttribute("href") ?? null)).toEqual(["/", "/p/lantern", "/p/lantern/o/OUT-2", "/p/lantern/r/REL-2", "/p/lantern/f/FEA-8?v=3", null, null]);
    expect(stops.map((li) => li.querySelector("em")?.textContent ?? null)).toEqual(["All Products", "Lantern", "OUT-2", "REL-2", "FEA-8", null, null]);
    expect(stops.slice(2, 5).map((li) => li.querySelector("a")?.getAttribute("title"))).toEqual(["Zoom in to OUT-2", "Zoom in to REL-2", "Zoom in to FEA-8"]);

    // The first row down, which he has not opened: a link, with no number claimed as his.
    render(
      <Shell frame={frame([PRODUCTS, LANTERN])} live={true} out="/" into="/p/lantern/o/OUT-1" below={[{ href: "/p/lantern/o/OUT-1", opened: false }]}>
        <p>the page</p>
      </Shell>,
      root,
    );
    const first = root.querySelectorAll("#stops li")[2]!;
    expect(first.querySelector("a")?.getAttribute("href")).toBe("/p/lantern/o/OUT-1");
    expect(first.querySelector("em")).toBeNull();
  });

  it("gives Zoom out and Zoom in the addresses it is handed, and none when there is nowhere to go", () => {
    draw(frame([PRODUCTS, LANTERN]), true, "/", "/p/lantern/o/OUT-2");
    expect(root.querySelector("#zout")?.getAttribute("href")).toBe("/");
    expect(root.querySelector("#zin")?.getAttribute("href")).toBe("/p/lantern/o/OUT-2");
    draw(frame([PRODUCTS]), true, null, null);
    expect(root.querySelector("#zout")?.hasAttribute("href")).toBe(false);
    expect(root.querySelector("#zin")?.hasAttribute("href")).toBe(false);
  });

  it("draws the banner from frame.banner: the five places, each opening a tab of the Product (item 273): the Product, Velocity, Pace, Estimate, Needs you", () => {
    draw(frame([PRODUCTS, LANTERN]));
    expect(text("#banner .strip > * > .mh")).toEqual(["Product", "Velocity", "Pace", "Estimate for completion", "Needs you ›"]);
    expect(text("#banner .name")).toEqual(["Lantern"]);
    expect(text("#banner .mv")).toEqual(["+0.116 ~", "55 min", "03-26 ~", "2"]);
    expect(text("#banner .m .mw")).toEqual(["behind", "standard 60 min", "due 04-10", "1 pauses work"]);
    const cells = [...root.querySelectorAll<HTMLAnchorElement>("#banner .strip > a")];
    expect(cells.map((a) => a.getAttribute("href"))).toEqual(["/p/lantern", "/p/lantern?tab=velocity", "/p/lantern?tab=pace", "/p/lantern?tab=estimate"]);
    // The last cell is no one link: its heading, its count and its words each open the list; nothing else is in it while the work goes.
    expect([...root.querySelectorAll("#banner .strip > .m.need a")].map((a) => [a.className, a.getAttribute("href")])).toEqual([["nl", "/p/lantern?tab=needs"], ["mv", "/p/lantern?tab=needs"], ["asks", "/p/lantern?tab=needs"]]);
    expect(root.querySelector("#banner .stopmark")).toBeNull();
    // With a variation in view, each cell keeps the line: the Product's address carries it.
    const f = frame([PRODUCTS, LANTERN]);
    f.banner = { ...f.banner!, product: { ...f.banner!.product, href: "/p/lantern?v=2" } };
    draw(f);
    expect([...root.querySelectorAll<HTMLAnchorElement>("#banner .strip > a")].map((a) => a.getAttribute("href"))).toEqual(["/p/lantern?v=2", "/p/lantern?v=2&tab=velocity", "/p/lantern?v=2&tab=pace", "/p/lantern?v=2&tab=estimate"]);
    expect(new Set([...root.querySelectorAll("#banner .strip > .m.need a")].map((a) => a.getAttribute("href")))).toEqual(new Set(["/p/lantern?v=2&tab=needs"]));
    draw(frame([PRODUCTS, LANTERN]));
    // What "~" means is on the mark itself, for the pointer and for a screen reader.
    expect([...root.querySelectorAll("#banner abbr.approx")].map((a) => [a.getAttribute("title"), a.getAttribute("aria-label")])).toEqual([["about: an estimate", "about: an estimate"], ["about: an estimate", "about: an estimate"]]);
    expect(root.querySelector("#the-page")?.textContent).toBe("the page");
  });

  it("names the Release when the Velocity in the banner is a Release's, and says when it is frozen", () => {
    const of = { kind: "release" as const, id: "REL-1", name: "First light" };
    draw(frame([PRODUCTS, LANTERN, REL2], { banner: banner({ velocity: velocity({ of, value: 0.075, approx: false, frozen: true }) }) }));
    expect(text("#banner .strip > *:nth-child(2) .mh")).toEqual(["Velocity"]);
    expect(text("#banner .strip > *:nth-child(2) .mv")).toEqual(["+0.075"]);
    expect(text("#banner .strip > *:nth-child(2) .mw")).toEqual(["behind · as it stood when met"]);
  });

  it("says 'no figures yet', 'not measured' and 'no date at this rate' in those words", () => {
    const b = banner();
    draw(
      frame([PRODUCTS, LANTERN], {
        banner: banner({
          velocity: velocity({ value: null, standing: "none" }),
          pace: { ...b.pace, last: null, loops: [] },
          estimate: { ...b.estimate, date: null, reason: "no_rate" },
          needs: { open: 0, holding: 0, href: "/p/lantern/needs" },
        }),
      }),
    );
    expect(text("#banner .mv")).toEqual(["no figures yet", "no figures yet", "no date at this rate", "0"]);
    expect(text("#banner .need .mw")).toEqual(["nothing needs you"]);

    const unmeasured = velocity();
    unmeasured.quality = { ...unmeasured.quality, measured: false };
    draw(frame([PRODUCTS, LANTERN], { banner: banner({ velocity: unmeasured }) }));
    expect(text("#banner .strip > *:nth-child(2) .mw")).toEqual(["quality not measured · behind"]);
  });

  it("has no line under the banner; where the record is kept is at the foot of the Menu, and trouble with it is the banner's mark", async () => {
    const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();
    const foot = async () => {
      root.querySelector<HTMLButtonElement>(".menub")?.click();
      await new Promise((done) => setTimeout(done, 0));
      return [...root.querySelectorAll("#menu p.zone.record")].map((p) => [p.className, clean(p.textContent)]);
    };
    draw(frame([PRODUCTS, LANTERN]));
    // The line that stood under the banner on every page is gone (item 263).
    expect(root.querySelector("#banner .rec, .rec")).toBeNull();
    expect(root.querySelector("#banner")!.children.length).toBe(1);
    expect(root.querySelector("#banner .stopmark")).toBeNull();
    expect(await foot()).toEqual([["zone record", "Record stored on the remote up to change 142, 11:58."]]);
    render(null, root);

    const waiting = { ...banner().record, state: "waiting" as const, waiting: 3, waiting_since_ms: Date.UTC(2026, 2, 21, 11, 59) };
    draw(frame([PRODUCTS, LANTERN], { banner: banner({ record: waiting }) }));
    expect(root.querySelector("#banner .stopmark")).toBeNull();
    expect(await foot()).toEqual([["zone record", "Record stored on the remote up to change 142, 11:58. 3 changes on this machine only since 11:59."]]);
    render(null, root);

    // A record that cannot be stored is trouble: said in the Needs you cell, loud, with its whole words and the way to history.
    const lost = { ...waiting, state: "cannot_reach" as const, reason: "fatal: unable to access the remote" };
    draw(frame([PRODUCTS, LANTERN], { banner: banner({ record: lost }) }));
    const mark = root.querySelector<HTMLAnchorElement>("#banner .m.need .stopmark")!;
    expect([clean(mark.textContent), mark.getAttribute("href"), mark.parentElement!.getAttribute("role")]).toEqual(["record: unreachable", "/p/lantern/history", "alert"]);
    expect(mark.getAttribute("title")).toContain("The remote cannot be reached. 3 changes on this machine only since 11:59.");
    expect((await foot())[0]![0]).toBe("zone record loud");
    render(null, root);

    // No remote is one quiet line there: it is in no count, asks nothing of him, and is no mark.
    const none = { ...banner().record, state: "no_remote" as const, pushed_change: null, pushed_ms: null };
    draw(frame([PRODUCTS, LANTERN], { banner: banner({ record: none }) }));
    expect(root.querySelector("#banner .stopmark")).toBeNull();
    expect(await foot()).toEqual([["zone record", "On this machine only: no remote is attached."]]);
  });

  it("draws no banner at the glance, and says the kernel's zone once, at the Menu's foot", async () => {
    draw(frame([PRODUCTS], { zone: "America/New_York" }));
    expect(root.querySelector("#banner")).toBeNull();
    expect(root.querySelector(".clock")).toBeNull();
    root.querySelector<HTMLButtonElement>(".menub")?.click();
    await new Promise((done) => setTimeout(done, 0));
    expect(text("#menu .zone")).toEqual(["Times are in America/New_York (EDT)."]);
    expect(root.querySelector("#menu")?.lastElementChild?.lastElementChild?.className).toBe("zone");
    draw(frame([PRODUCTS]));
    expect(text("#menu .zone")).toEqual(["Times are in UTC."]);
  });

  it("says 'not live' when the stream has dropped, and not otherwise", () => {
    draw(frame([PRODUCTS]), true);
    expect(root.querySelector(".notlive")).toBeNull();
    draw(frame([PRODUCTS]), false);
    expect(text(".notlive")).toEqual(["not live"]);
  });

  it("holds 'Provost Agent' in its place: About filled from the path with his stop selected, a many-line box that is no form", () => {
    draw(frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8]));
    expect(text("#talk .t-h")).toEqual(["Provost Agent"]);
    expect(text("#talk .lvb .l1")).toEqual(["AboutFEA-8"]);
    expect(text("#talk .lvb .l2")).toEqual(["the Feature · selected for you"]);
    expect(text("#talk .lvm button b")).toEqual(["All Products", "Lantern", "OUT-2", "REL-2", "FEA-8"]);
    expect(root.querySelector("#talk .lvm button.on b")?.textContent).toBe("FEA-8");
    const box = root.querySelector<HTMLTextAreaElement>("#talk textarea");
    expect(box).not.toBeNull();
    expect(box?.closest("form")).toBeNull();
  });

  it("lets him pick another level in About, and says it is his pick", async () => {
    draw(frame([PRODUCTS, LANTERN, OUT2]));
    root.querySelector<HTMLButtonElement>("#talk .lvb")?.click();
    await Promise.resolve();
    root.querySelectorAll<HTMLButtonElement>("#talk .lvm button")[1]?.click();
    await new Promise((done) => setTimeout(done, 0));
    expect(text("#talk .lvb .l1")).toEqual(["AboutLantern"]);
    expect(text("#talk .lvb .l2")).toEqual(["the Product · picked by you"]);
  });

  it("marks on the rail the stop his words are about when he picked another than where he stands, and one press puts it back", async () => {
    draw(frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8]));
    expect(root.querySelector("#stops .words")).toBeNull();
    root.querySelector<HTMLButtonElement>("#talk .lvb")?.click();
    await Promise.resolve();
    root.querySelectorAll<HTMLButtonElement>("#talk .lvm button")[2]?.click();
    await new Promise((done) => setTimeout(done, 0));
    expect(text("#talk .lvb .l1")).toEqual(["AboutOUT-2"]);
    const marked = [...root.querySelectorAll("#stops li")].map((li) => li.querySelector(".words")?.textContent ?? null);
    expect(marked).toEqual([null, null, "your words", null, null, null, null]);
    // The mark stands beside the stop's link, not inside it.
    expect(root.querySelector("#stops a .words")).toBeNull();

    root.querySelector<HTMLButtonElement>("#stops button.words")!.click();
    await new Promise((done) => setTimeout(done, 0));
    expect(root.querySelector("#stops .words")).toBeNull();
    expect(text("#talk .lvb .l1")).toEqual(["AboutFEA-8"]);
    expect(text("#talk .lvb .l2")).toEqual(["the Feature · selected for you"]);
  });

  it("opens the Menu: the Product in view under its name, what belongs to no Product under Provost, Sign out as a form", async () => {
    draw(frame([PRODUCTS, LANTERN]));
    root.querySelector<HTMLButtonElement>(".menub")?.click();
    await new Promise((done) => setTimeout(done, 0));
    // The frame alone was given no page: there is no "Here".
    expect(text("#menu .gh")).toEqual(["Lantern", "Provost"]);
    const links = [...root.querySelectorAll<HTMLAnchorElement>("#menu a")];
    expect(links.map((a) => [a.querySelector("b")?.textContent, a.getAttribute("href")])).toEqual([
      ["What needs you", "/p/lantern?tab=needs"],
      ["What changed", "/p/lantern/changed"],
      ["Budget and dates", "/p/lantern#budget"],
      ["Configure", "/p/lantern/configure"],
      ["Limits", "/p/lantern/limits"],
      ["The measures", "/p/lantern?tab=velocity"],
      ["Cost figure", "/p/lantern/cost"],
      ["The report", "/p/lantern/report"],
      ["From outside", "/p/lantern/outside"],
      ["Variations, side by side", "/p/lantern/variations"],
      ["History", "/p/lantern/history"],
      ["Leaving", "/p/lantern/leaving"],
      ["Coding agent sessions", "/terminals"],
      ["Machines", "/machines"],
      ["Tokens", "/tokens"],
    ]);
    // Each entry is one line; what it is, is said on hover.
    expect(links.every((a) => a.children.length === 1 && (a.getAttribute("title") ?? "") !== "")).toBe(true);
    expect(root.querySelector("#menu .later")).toBeNull();
    const form = root.querySelector<HTMLFormElement>("#menu form");
    expect(form?.getAttribute("method")).toBe("post");
    expect(form?.getAttribute("action")).toBe("/signout");
    expect(form?.querySelector("button")?.textContent).toBe("Sign out");
  });

  it("holds its parts before any read has answered", () => {
    draw(null);
    expect(root.querySelector("#where .mark")?.textContent).toBe("Provost");
    expect(root.querySelectorAll("#stops li").length).toBe(7);
    expect(root.querySelector("#talk textarea")).not.toBeNull();
  });
});
