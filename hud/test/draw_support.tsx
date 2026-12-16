// A page with its Product or local navigation, then its View.

import { expect } from "vitest";
import type { Measures, Needs } from "../src/api";
import { NavBar } from "../src/frame/NavBar";
import { ProductNav } from "../src/frame/ProductNav";
import type { PageDef } from "../src/frame/page";
import { MeasureTab, readMeasures } from "../src/pages/Measures";
import { NeedsTab, readNeeds } from "../src/pages/Needs";
import { tabOf } from "../src/parts/head";
import type { Route } from "../src/router";

export function Whole<T>(props: { def: PageDef<T>; data: T; route: Route; again?: () => void }) {
  const { def, data, route } = props;
  const again = props.again ?? (() => {});
  const nav = def.nav?.(data, route) ?? null;
  const frame = def.frame(data);
  const productTab = route.name === "product" || route.name === "variations";
  return (
    <>
      {nav && productTab && frame && <ProductNav runs={nav.runs} frame={frame} route={route} />}
      {nav && !productTab && <NavBar def={nav} route={route} />}
      <def.View data={data} route={route} again={again} />
    </>
  );
}

/** The Sections drawn under `root`, by name, in order. */
export function sections(root: ParentNode): string[] {
  return [...root.querySelectorAll("section.sec")].map((section) => section.getAttribute("data-section") ?? "");
}

/** All content is immediately visible, even if this browser remembers an old folded state. */
export function expectSectionsVisible(root: ParentNode): void {
  for (const section of root.querySelectorAll("section.sec")) {
    expect(section.querySelector("button.secw, .sech [aria-expanded]")).toBeNull();
    expect(section.querySelector(".sech .t")?.textContent).toBeTruthy();
    expect(section.querySelector(":scope > .secb:not([hidden])")?.getAttribute("aria-labelledby")).toBe(section.querySelector(".sech")!.id);
  }
}

/** Find a line independently of the order chosen in the Variations table. */
export function variationRow(root: ParentNode, n: number): HTMLTableRowElement {
  const row = root.querySelector(`[data-line="${n}"]`)?.closest("tr");
  if (!row) throw new Error("No variation row for line " + n);
  return row;
}

/**
 * The Product's Needs you tab alone, as a page a test can draw: its read, and its body with no bar. The tab is
 * drawn by the Product (item 273); the list's own tests draw the body by this.
 */
export const needsPage: PageDef<Needs> = {
  read: readNeeds,
  frame: (data) => data.frame,
  View: (props) => <NeedsTab data={props.data} route={props.route} again={props.again} />,
};

/** The Product's Velocity, Pace and Estimate tabs alone, the one the address names (`?tab=`), as a page a test can draw. */
export const measuresPage: PageDef<Measures> = {
  read: readMeasures,
  frame: (data) => data.frame,
  View: (props) => <MeasureTab data={props.data} tab={tabOf(props.route.address, ["velocity", "pace", "estimate"])} />,
};
