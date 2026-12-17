import { render } from "preact";
import { afterEach, expect, it, vi } from "vitest";
import { Fold, type Edge } from "../src/frame/TalkEdge";

const root = document.createElement("div");
const fold = vi.fn();
function draw(folded: boolean, fresh: number, width = 1360, answering = false) {
  const edge: Edge = {
    folded, window: width, width: 480, least: 320, greatest: 560,
    set: false, now: () => 480, setWidth: vi.fn(), fold,
  };
  render(<Fold edge={edge} sessions waits={{ fresh, answering }} />, root);
  return root.querySelector("button")!;
}

afterEach(() => {
  render(null, root);
  fold.mockClear();
});

it("keeps the toggle compact while announcing the exact count and location of new replies", () => {
  const button = draw(true, 8);
  expect(button.querySelector(".t-badge")?.textContent).toBe("8");
  expect(button.textContent).not.toContain("new replies");
  expect(button.getAttribute("aria-label")).toContain("8 new replies in Requests");
  expect(button.title).toContain("8 new replies in Requests");
  button.click();
  expect(fold).toHaveBeenCalledWith(false);
  draw(true, 100);
  expect(button.querySelector(".t-badge")?.textContent).toBe("99+");
  expect(root.querySelector('[role="status"]')?.textContent).toBe("100 new replies in Requests");
  draw(false, 8);
  expect(button.querySelector(".t-badge")).toBeNull();
  button.click();
  expect(fold).toHaveBeenLastCalledWith(true);
});

it("uses no badge or visible label while a request is still being answered", () => {
  const button = draw(true, 0, 1360, true);
  expect(button.querySelector(".t-badge")).toBeNull();
  expect(button.textContent).not.toContain("answering");
  expect(button.getAttribute("aria-label")).toContain("Provost is answering");
});

it("reverses the chevron with the fold and moves the divider below the page on narrow screens", () => {
  const path = (width: number, folded: boolean) => draw(folded, 0, width).querySelector("path")?.getAttribute("d");
  expect(path(1160, true)).toContain("v16");
  expect(path(1160, false)).not.toBe(path(1160, true));
  expect(path(1159, true)).toContain("h18");
  expect(path(1159, false)).not.toBe(path(1159, true));
});
