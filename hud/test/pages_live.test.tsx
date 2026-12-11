import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PlaceAt } from "../src/api";
import { startLive } from "../src/live";
import type { Source } from "../src/live";
import { page as featurePage } from "../src/pages/Feature";
import { parse } from "../src/router";
import { feature, featurePlace, kernel } from "./pages_made_up";

/** A stream the test drives by hand. */
class FakeSource implements Source {
  onopen: ((event: Event) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  readyState = 1;
  private heard = new Map<string, (event: MessageEvent) => void>();
  addEventListener(type: string, listener: (event: MessageEvent) => void): void {
    this.heard.set(type, listener);
  }
  close(): void {}
  say(type: string, data: unknown): void {
    this.heard.get(type)?.({ data: JSON.stringify(data) } as MessageEvent);
  }
}

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const tick = () => new Promise((done) => setTimeout(done, 0));

describe("a page down the rail, kept current by the live stream", () => {
  it("reads its own place again when its Product changes, and draws the answer in place", async () => {
    // The kernel as it stands: FEA-9 is building; after the change it is done.
    let status: "building" | "done" = "building";
    const k = kernel(() => featurePlace({ thing: feature(9, { status, check: "none" }) }));
    vi.stubGlobal("fetch", k.fetch);

    const route = parse("/p/lantern/f/FEA-9", "");
    const View = featurePage.View;
    const draw = async () => {
      const data: PlaceAt<"feature"> = await featurePage.read(route);
      render(<View data={data} route={route} again={() => void draw()} />, root);
    };
    await draw();
    expect(root.querySelector(".hd .one")?.textContent).toContain("Building");
    expect(k.asked).toEqual(["/api/place?product=lantern&thing=FEA-9"]);
    const drawnInto = root.querySelector(".hd");

    const source = new FakeSource();
    const live = startLive({
      open: () => source,
      view: () => ({ product: route.product, every: false, products: false }),
      again: () => void draw(),
      since: async () => ({ product: "lantern", change: 0, gap: false, changes: [] }),
      live: () => {},
    });
    source.say("hello", { provost: "provost-dev", products: { lantern: 142, quill: 3 } });

    // Another Product's change is not this page's: nothing is read.
    source.say("change", { product: "quill", n: 4, line: 1, command: "feature status", things: ["FEA-1"] });
    await tick();
    expect(k.asked.length).toBe(1);

    // Its own Product's change: the page's read is done again and the answer is drawn in the same place.
    status = "done";
    source.say("change", { product: "lantern", n: 143, line: 1, command: "feature status", things: ["FEA-9"] });
    await tick();
    await tick();
    expect(k.asked).toEqual(["/api/place?product=lantern&thing=FEA-9", "/api/place?product=lantern&thing=FEA-9"]);
    expect(root.querySelector(".hd .one")?.textContent).toContain("Done");
    expect(root.querySelector(".hd")).toBe(drawnInto);
    live.stop();
  });
});
