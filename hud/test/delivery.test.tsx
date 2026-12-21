import { render } from "preact";
import { Shell } from "../src/frame/Shell";
import { conversation, enter, kernelOf, LANTERN_LINK, reply, say, type, until } from "./speak_made_up";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Delivery } from "../src/api";
import { crumbsOf } from "../src/frame/crumbs";
import { InDetailsRail } from "../src/frame/detailContext";
import { page as product } from "../src/pages/Product";
import { deliverySummary } from "../src/pages/Delivery";
import { DeliverySettings } from "../src/pages/DeliverySettings";
import { parse } from "../src/router";
import { Whole } from "./draw_support";
import { bring } from "./bring_made_up";
import { productPlace } from "./pages_made_up";
import { T0 } from "./frame_made_up";

const d: Delivery = {
  main: "Verified", main_tip:"888888888888", verified_main:"888888888888", primary:true, automatic:false, can_promote:false, reason:"Current main passed its checks.",
  destinations:[{ id:"production", name:"Production", instructions:"", status_url:"", version:"", desired:"888888888888", commit:null, healthy:null, at_ms:null, note:null, state:"unconfirmed" }],
  working: "1 Feature in progress", committed: "3 commits ahead of main", dev: "Version unconfirmed", production: "Deployment unconfirmed",
  active: [{ id: "FEA-8", name: "Read together", href: "/p/lantern/f/FEA-8?v=3", runs: ["RUN-4"] }],
  branch: "variation-3", tip: "abc123456789", base: "main", base_tip: "888888888888", ahead: 3, behind: 0, last_seen: false,
  compare_url: "https://github.com/owner/project/compare/888888888888...abc123456789", changes_href: "/p/lantern/changed?v=3",
  commits: [{commit:"abc123456789", at_ms:T0, subject:"Share <b>one</b> list"}],
  workspaces: [{ path:"/work/lantern/line-3", run:null, head:"abc123456789", branch:"variation-3", modified:3, untracked:1, unpushed:0, unmerged:[{name:"parked-task",tip:"77ffaa00"}] }],
  dev_version: {state:"not_known", address:"https://example.test", commit:null, short:null, said:"DEV did not name a commit.", asked_ms:T0},
  not_on_dev:null,
  production_check: {standing:"pass", at_ms:T0, commit:"999999999999"},
};

let root: HTMLElement;
beforeEach(() => { root = document.body.appendChild(document.createElement("div")); });
afterEach(() => { render(null, root); root.remove(); vi.unstubAllGlobals(); window.history.replaceState(null, "", "/"); });

function draw(tab: string, delivery: Delivery | undefined = d) {
  const search = "?v=3" + (tab ? "&tab=" + tab : "");
  window.history.replaceState(null, "", "/p/lantern" + search);
  const data = productPlace({ delivery });
  const route = parse("/p/lantern", search);
  render(<Whole def={product} data={data} route={route} />, root);
  return crumbsOf(data.frame, route).at(-1)?.label;
}

describe("Work and deployment on Overview", () => {
  it("shows discovery until a Contract exists, including after the last work was removed", () => {
    const route = parse("/p/lantern", "");
    for (const setup of [null, bring({state: "vetted"}), bring({state: "studied", study_only: true})]) {
      const data = productPlace({ bring: setup, outcomes: [], features: [], releases: [], runs: [] });
      render(<Whole def={product} data={data} route={route} />, root);
      expect(root.querySelector(".discovery")?.textContent).toContain("Open Provost Agent");
      expect(root.querySelector(".discovery a")?.getAttribute("href")).toContain("tab=sources");
      expect(root.querySelector(".scoreboard")).toBeNull();
    }
    render(<Whole def={product} data={productPlace()} route={route} />, root);
    expect(root.querySelector(".discovery")).toBeNull();
    expect(root.querySelector(".scoreboard")).not.toBeNull();
  });

  it("shows rolling completions under each progress total and Pace even without a recent loop", () => {
    const data = productPlace({ completions: { tasks_1h: 0, tasks_24h: 32, features_24h: 1, features_7d: 9, outcomes_24h: 0, outcomes_7d: 1, releases_24h: 1, releases_7d: 2 } });
    data.frame.banner!.pace.last = null;
    render(<Whole def={product} data={data} route={parse("/p/lantern", "")} />, root);
    expect(root.querySelector('.scoreboard a[href*="outcomes"] .recent')?.textContent).toBe("0 in 24h · 1 in 7d");
    expect(root.querySelector('.scoreboard a[href*="releases"] .recent')?.textContent).toBe("1 in 24h · 2 in 7d");
    expect(root.querySelector('.scoreboard a[href*="features"] .recent')?.textContent).toBe("1 in 24h · 9 in 7d");
    expect(root.querySelector('.scoreboard a[href*="pace"] .recent')?.textContent).toBe("Tasks completed · 0 in 1h · 32 in 24h");
  });

  it("keeps the metrics visible and links all four summaries to the selected line", () => {
    draw("");
    expect(root.querySelectorAll(".scoreboard .metric").length).toBe(6);
    const links = [...root.querySelectorAll<HTMLAnchorElement>(".deliveryStrip a")];
    expect(links.map((a) => a.search)).toEqual(["working","main","dev","production"].map((key) => "?v=3&tab=" + key));
    expect(links.map((a) => a.querySelector("strong")?.textContent)).toEqual([d.working,d.main,d.dev,d.production]);
    expect(deliverySummary(d)).toContain("Working branch · variation-3");
    expect(deliverySummary(d).join(" ")).not.toContain("/work/");
    draw("", { ...d, last_seen:true });
    expect(root.querySelector(".deliveryStrip")?.textContent).toContain("Last seen · Verified");
  });

  it("keeps uncommitted work separate from the branch comparison and recent commits", () => {
    expect(draw("working")).toBe("Working");
    expect(root.querySelector(".deliveryCopy")?.textContent).toContain("3 modified · 1 untracked");
    expect(root.querySelector(".deliveryCopy")?.textContent).toContain("parked-task · 77ffaa00");
    expect(root.querySelector("td a")?.getAttribute("href")).toBe(d.active[0]!.href);
    expect(draw("committed")).toBe("Main");
    expect(draw("main")).toBe("Main");
    expect(root.querySelector(".deliveryDetail .btn")?.getAttribute("href")).toBe("/p/lantern?v=3");
    expect(root.querySelector(".deliveryCommit span")?.textContent).toBe(d.commits[0]!.subject);
    expect(root.querySelector(".deliveryCommit b")).toBeNull();
    expect(root.querySelector(".deliveryDetail a[target=_blank]")?.getAttribute("href")).toBe(d.compare_url);
    expect(root.querySelector(".deliveryCopy")).toBeNull();
    expect(root.querySelector(".productnav [aria-current]")?.textContent).toBe("Overview");
  });

  it("explains why checks for a saved status URL have yet to start", () => {
    const delivery = { ...d, destinations: [{ ...d.destinations[0]!, status_url: "https://example.test/status" }] };
    const route = parse("/p/lantern", "?tab=production");
    for (const paused of [true, false]) {
      const data = productPlace({ delivery, control: { paused, inherited: null }, bring: bring({ state: "to_vet" }) });
      render(<Whole def={product} data={data} route={route} />, root);
      expect(root.querySelector(".deliveryDetail")?.textContent).toContain(paused ? "Product is paused" : "confirm the Product plan");
    }
  });

  it("distinguishes a silent DEV and a checked commit from the live version", () => {
    expect(draw("dev")).toBe("DEV");
    expect(root.querySelector(".deliveryDetail")?.textContent).toContain(d.dev_version.said);
    expect(draw("production")).toBe("Production");
    expect(root.querySelector(".deliveryDetail h2")?.textContent).toBe("Deployment unconfirmed");
    expect(root.querySelector(".deployments .badge")?.textContent).toBe("Unconfirmed");
    expect(root.querySelector(".deployments [data-name=Observed]")?.textContent).toBe("Unconfirmed");
    draw("main");
    expect(root.querySelector(".deliveryDetail")?.textContent).toContain("Passed");
    expect(root.querySelector(".deliveryDetail")?.textContent).toContain("99999999");
  });
});

const tick = () => new Promise((done) => setTimeout(done, 0));
const button = (label: string) => [...root.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === label)!;
const input = (label: string) => [...root.querySelectorAll<HTMLLabelElement>(".profileFields label")].find((l) => l.textContent?.startsWith(label))!.querySelector("input")!;
const candidate = "a".repeat(40);
const primary: Delivery = { ...d, branch: "working", primary: true, main: "Ready", reason: "The candidate passed its checks.", tip: candidate, can_promote: true };
function settings(delivery = primary, again = () => {}, locked = false, tab = "delivery") {
  const route = parse("/p/lantern", "?tab=" + tab);
  const data = productPlace({ delivery });
  data.frame.banner!.record = { ...data.frame.banner!.record, read_only: locked };
  const crumbs = crumbsOf(data.frame, route);
  render(
    <Shell frame={data.frame} route={route} crumbs={crumbs} out={null} into={null} live>
      <product.View data={data} route={route} again={again} />
    </Shell>, root,
  );
  return crumbs.map((part) => part.label);
}

describe("Delivery decisions", () => {
  it("keeps editing and deletion on the selected destination in Details", async () => {
    const page = productPlace({ delivery: primary }).page;
    const show = (selection = "") => render(
      <InDetailsRail.Provider value>
        <DeliverySettings page={page} base="/p/lantern" address={"/p/lantern?tab=delivery" + selection} again={() => {}} locked={false} />
      </InDetailsRail.Provider>, root,
    );
    show();
    expect(root.querySelector('.detailRow[href$="&delivery=main"]')).not.toBeNull();
    expect(root.querySelector('.detailRow[href$="&destination=production"]')).not.toBeNull();
    expect(root.querySelector('.detailRow[href$="&delivery=add"]')).not.toBeNull();
    expect(root.querySelector(".detailActions, form")).toBeNull();
    show("&destination=production");
    expect(root.querySelector('.detailActions button[aria-label="Delete Production"]')).not.toBeNull();
    root.querySelector<HTMLButtonElement>('.detailActions button[aria-label="Edit Production"]')!.click();
    await tick();
    expect(input("Name").value).toBe("Production");
    expect(root.querySelector('.detailActions button[type=submit]')).not.toBeNull();
    show("&delivery=add");
    expect(input("Name").value).toBe("");
    expect(root.querySelector(".profileList")).toBeNull();
  });

  it("offers only the exact checked candidate for approval on the current primary line", async () => {
    const calls = kernelOf({ "POST /api/delivery/promote": () => ({ message: "Main updated." }) });
    for (const skipped of [{ primary: false }, { automatic: true }, { last_seen: true }, { can_promote: false }]) {
      draw("main", { ...primary, ...skipped });
      expect(button("Update main to aaaaaaaa")).toBeUndefined();
    }
    draw("main", primary);
    expect(root.querySelector(".deliveryDetail")?.textContent).toContain(primary.reason);
    button("Update main to aaaaaaaa").click();
    await until("main updated", () => !!root.querySelector(".deliveryDetail [role=status]"));
    expect(calls.map(({ path, body }) => [path, body])).toEqual([["/api/delivery/promote", { product: "lantern", commit: candidate }]]);
  });

  it("keeps delivery under Settings and requires a deliberate choice for automatic updates", async () => {
    const again = vi.fn();
    const reads = kernelOf({ "GET /api/conversation": () => conversation([]), "POST /api/delivery/automatic": () => ({ message: "Saved" }) });
    const calls = () => reads.filter((call) => call.method === "POST");
    expect(settings(primary, again)).toEqual(["Products", "Lantern", "Settings", "Delivery"]);
    expect(root.querySelector(".productnav [aria-current]")?.textContent).toBe("Settings");
    button("Enable automatic updates").click();
    await tick();
    expect(calls()).toHaveLength(0);
    button("Enable").click();
    await until("automatic updates enabled", () => again.mock.calls.length === 1);
    expect(calls()[0]?.body).toEqual({ product: "lantern", enabled: true });
    settings({ ...primary, automatic: true }, again);
    button("Require approval").click();
    await until("approval required", () => again.mock.calls.length === 2);
    expect(calls()[1]?.body).toEqual({ product: "lantern", enabled: false });
    settings({ ...primary, branch: "main" });
    expect(button("Enable automatic updates")).toBeUndefined();
    settings(primary, again, true);
    expect(root.querySelector(".deliveryDetail button")).toBeNull();
  });

  it("keeps ordinary Product conversation and sends the selected form separately from the original words", async () => {
    const turns = [say(1, { level: LANTERN_LINK, text: "Earlier question", replies: [reply(1)] })];
    const calls = kernelOf({
      "GET /api/conversation": () => conversation(turns),
      "POST /api/say": ({ body }) => {
        const n = turns.length + 1;
        const thing = say(n, { level: LANTERN_LINK, text: String(body!.text), replies: [reply(n)] });
        turns.push(thing);
        return { thing };
      },
    });
    settings();
    await until("Product conversation", () => !!root.querySelector("#conv")?.textContent?.includes("Earlier question"));
    const send = async (text: string, n: number) => {
      const box = root.querySelector<HTMLTextAreaElement>("#talk textarea")!;
      type(box, text);
      enter(box);
      await until("reply", () => !!root.querySelector("#conv")?.textContent?.includes("Reply " + n + "."));
    };
    const question = "What is deployed?\nWhich checks passed?";
    await send(question, 2);
    expect(root.querySelector(".profileForm")).toBeNull();
    button("Edit").click();
    await tick();
    expect(root.querySelector(".lvb .l1 b")?.textContent).toBe("Lantern · Delivery");
    expect(root.querySelector(".lvb .l2")?.textContent).toContain("Production");
    const field = input("Name");
    field.value = "Europe";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    await tick();
    await send("Go ahead and save that change.", 3);
    expect(input("Name").value).toBe("Europe");
    const base = { product: "lantern", about: "lantern", at: "lantern" };
    expect(calls.filter((c) => c.method === "POST").map(({ path, body }) => [path, body])).toEqual([
      ["/api/say", { ...base, text: question, delivery: {} }],
      ["/api/say", { ...base, text: "Go ahead and save that change.", delivery: { id: "production", name: "Europe", version: "", instructions: "", status_url: "" } }],
    ]);
    settings({ ...primary, destinations: [{ ...primary.destinations[0]!, name: "Europe", version: candidate }] });
    await tick();
    expect(root.querySelector(".profileForm")).toBeNull();
    expect(root.querySelector(".profileList")?.textContent).toContain("Europe");
    expect(root.querySelector("#conv")?.textContent).toContain("Reply 3.");
    settings(primary, undefined, false, "production&destination=production");
    await tick();
    expect(root.querySelector(".lvb .l2")?.textContent).toContain("Production");
    await send("What is running there?", 4);
    expect(calls.filter((c) => c.method === "POST").at(-1)?.body?.delivery).toEqual({
      id: "production", name: "Production", version: "", instructions: "", status_url: "",
    });
    settings(primary, undefined, false, "product");
    await tick();
    await send("What changed?", 5);
    expect(calls.filter((c) => c.method === "POST").at(-1)?.body).not.toHaveProperty("delivery");
  });

  it("preserves unsaved changes during refresh and prevents an old form overwriting a live save", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    settings();
    button("Edit").click();
    await tick();
    const field = input("Name");
    field.value = "My edit";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    await tick();
    const row = primary.destinations[0]!;
    settings({ ...primary, destinations: [{ ...row, version: candidate }] });
    await tick();
    expect(input("Name").value).toBe("My edit");
    expect(input("Pin").value).toBe(candidate);
    settings({ ...primary, destinations: [{ ...row, name: "Saved by Agent" }] });
    await tick();
    expect(input("Name").value).toBe("My edit");
    expect(button("Save").disabled).toBe(true);
    button("Use saved version").click();
    await tick();
    expect(input("Name").value).toBe("Saved by Agent");
  });

  it("lets the owner add and remove a destination manually, with no deployment action", async () => {
    const again = vi.fn();
    const reads = kernelOf({ "GET /api/conversation": () => conversation([]), "POST /api/destination/save": () => ({}), "POST /api/destination/delete": () => ({}) });
    const calls = () => reads.filter((call) => call.method === "POST");
    settings(primary, again);
    button("+ Add destination").click();
    await tick();
    expect(button("Save").disabled).toBe(true);
    const field = input("Name");
    field.value = "New region";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    await tick();
    button("Save").click();
    await until("saved", () => again.mock.calls.length === 1);
    button("Delete").click();
    await tick();
    expect(calls()).toHaveLength(1);
    button("Yes, delete").click();
    await until("deleted", () => again.mock.calls.length === 2);
    expect(calls().map(({ path, body }) => [path, body])).toEqual([
      ["/api/destination/save", { product: "lantern", name: "New region", version: "", instructions: "", status_url: "" }],
      ["/api/destination/delete", { product: "lantern", id: "production" }],
    ]);
  });

  it("paginates destinations, showing only observed facts with direct links to health reports", () => {
    const destinations = Array.from({ length: 27 }, (_, n) => ({ ...primary.destinations[0]!, id: "eu-" + n, name: "Site " + n,
      version: candidate, desired: candidate, commit: candidate, at_ms: T0, note: "Checked the running service", state: "stale" as const, healthy: true }));
    draw("production", { ...primary, destinations, production: "27 stale" });
    expect(root.querySelectorAll(".deployments tbody tr")).toHaveLength(25);
    expect(root.querySelector(".deployments .badge")?.textContent).toBe("Stale");
    expect(root.querySelector(".deployments td a")?.getAttribute("href")).toBe("/p/lantern?v=3&tab=production&destination=eu-0");
    draw("production&destination=eu-0", { ...primary, destinations });
    expect(root.querySelector(".deliveryDetail")?.textContent).toContain("Checked the running service");
    expect(root.querySelector(".deliveryDetail")?.textContent).toContain("Pinned");
  });
});
