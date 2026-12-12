// A newer Provost is ready: the one quiet line in the top bar, drawn from the frame's `update` and from nothing else.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { Shell } from "../src/frame/Shell";
import { frame, LANTERN, PRODUCTS } from "./frame_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(async () => {
  render(null, root);
  root.remove();
  await new Promise((done) => setTimeout(done, 0));
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());

function draw(f: ReturnType<typeof frame> | null, live = true) {
  render(
    <Shell frame={f} live={live} out={null} into={null}>
      <p id="the-page">the page</p>
    </Shell>,
    root,
  );
}

const LINE = "Provost 0.2.0 is ready. Quit and start provost again to use it.";

describe("a newer Provost that is ready", () => {
  it("is said in one line of the top bar, with the version the frame carries", () => {
    draw(frame([PRODUCTS, LANTERN], { update: "0.2.0" }));
    expect(text("#where > .update")).toEqual([LINE]);
    expect(root.querySelector("#where .update")?.getAttribute("role")).toBe("status");
    draw(frame([PRODUCTS, LANTERN], { update: "1.14.3" }));
    expect(text("#where .update")).toEqual(["Provost 1.14.3 is ready. Quit and start provost again to use it."]);
  });

  it("is said once in the whole frame, and is nothing to press", () => {
    draw(frame([PRODUCTS, LANTERN], { update: "0.2.0" }));
    expect(root.textContent!.split("is ready.").length - 1).toBe(1);
    const line = root.querySelector("#where .update")!;
    expect(line.tagName).toBe("SPAN");
    expect(line.querySelector("a, button")).toBeNull();
    // Opening the Product dropdown leaves the update in the top bar.
    root.querySelector<HTMLElement>('.jump summary[aria-label="Jump from Lantern"]')!.click();
    return Promise.resolve().then(() => {
      expect(root.querySelector(".jumpPanel")).not.toBeNull();
      expect(root.querySelector(".jumpPanel")!.textContent).not.toContain("is ready");
    });
  });

  it("is not drawn when the frame carries none, where no one Product is in view it is drawn the same, and with no frame there is none", () => {
    draw(frame([PRODUCTS, LANTERN]));
    expect(root.querySelector(".update")).toBeNull();
    draw(frame([PRODUCTS], { update: "0.2.0" }));
    expect(text("#where .update")).toEqual([LINE]);
    draw(null);
    expect(root.querySelector(".update")).toBeNull();
  });

  it("stands between the breadcrumb and the notices, a part of the bar of its own, and moves nothing else in it", () => {
    draw(frame([PRODUCTS, LANTERN], { stand_in: true, update: "0.2.0" }), false);
    const bar = root.querySelector("#where")!;
    expect([...bar.children].map((e) => e.tagName + "." + e.className)).toEqual(["A.mark", "SPAN.lbl", "NAV.crumbs", "SPAN.update", "SPAN.right"]);
    expect([...bar.querySelector(".right")!.children].map((e) => e.className)).toEqual(["when", "standin", "notlive", "t-fold on", "t-live"]);
    // Cut short in a narrow window, the whole line is still its hover.
    expect(bar.querySelector(".update")?.getAttribute("title")).toBe(LINE);
    expect(root.querySelector("#the-page")?.textContent).toBe("the page");
  });
});
