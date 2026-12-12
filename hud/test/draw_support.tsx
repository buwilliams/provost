import {ProductNav} from "../src/frame/ProductNav";
// A page drawn as the frame draws it: the navigation bar its `nav` gives (frame/NavBar.tsx), then its View.
// And the first-open rule of Sections, as a check any page's test can make.

import { expect } from "vitest";
import type { Frame, LineRow, Measures, Needs } from "../src/api";
import { NavBar } from "../src/frame/NavBar";
import type { PageDef } from "../src/frame/page";
import { MeasureTab, readMeasures } from "../src/pages/Measures";
import { NeedsTab, readNeeds } from "../src/pages/Needs";
import { tabOf } from "../src/parts/head";
import { ThisVariation } from "../src/parts/lines";
import { current } from "../src/router";
import type { Route } from "../src/router";

/** The page with its bar above it, as the frame mounts them: `#navbar` holds the tabs and the variations. */
export function Whole<T>(props: { def: PageDef<T>; data: T; route: Route; again?: () => void }) {
  const { def, data, route } = props;
  const again = props.again ?? (() => {});
  const nav = def.nav?.(data, route) ?? null;
  return (
    <>
      {nav?.linesOnly&&def.frame(data)&&<ProductNav runs={nav?.runs} frame={def.frame(data)!} route={route}/>}
      {nav !== null && <NavBar def={nav} route={route} frame={def.frame(data)} />}
      <def.View data={data} route={route} again={again} />
    </>
  );
}

/** The Sections drawn under `root`, by name, in order. */
export function sections(root: ParentNode): string[] {
  return [...root.querySelectorAll("section.sec")].map((section) => section.getAttribute("data-section") ?? "");
}

/** The Sections that are open. */
export function openSections(root: ParentNode): string[] {
  return [...root.querySelectorAll("section.sec.open")].map((section) => section.getAttribute("data-section") ?? "");
}

/**
 * The first-open rule (item 262): a screen that draws Sections marks exactly one as its first, it is the first one
 * drawn, and with nothing remembered it is the one open among those that fold.
 */
export function expectOneFirst(root: ParentNode): void {
  const all = [...root.querySelectorAll("section.sec")];
  if (all.length === 0) return;
  const first = all.filter((section) => section.getAttribute("data-first") === "true");
  expect(first.map((section) => section.getAttribute("data-section"))).toEqual([all[0]!.getAttribute("data-section")]);
  // Every Section folds: none is a header with no control.
  for (const section of all) expect(section.querySelector("button.secw[aria-expanded]"), section.getAttribute("data-section") ?? "").not.toBeNull();
  const folding = all;
  expect(folding.filter((section) => section.classList.contains("open")).map((section) => section.getAttribute("data-section"))).toEqual(folding.filter((section) => section === all[0]).map((section) => section.getAttribute("data-section")));
}


/**
 * The variations of one thing as a page carries them: the switch, Compare and "+ New variation" in the navigation
 * bar, and the Section "This variation" as the first of the content. `of` null is the Product.
 */
export function Variations(props: { frame: Frame; lines: LineRow[]; of: string | null; locked?: boolean; again?: () => void }) {
  const again = props.again ?? (() => {});
  return (
    <>
      <NavBar def={{ tabs: [{ key: "it", label: "It" }], lines: { lines: props.lines, of: props.of, locked: props.locked === true } }} route={current()} frame={props.frame} />
      <ThisVariation page="made-up" frame={props.frame} lines={props.lines} locked={props.locked} again={again} first />
    </>
  );
}

/** Open (or close) a Section by its name, as he does: its header's button. */
export function fold(root: ParentNode, name: string): void {
  const button = root.querySelector<HTMLButtonElement>('section.sec[data-section="' + name + '"] button.secw');
  if (button === null) throw new Error("no Section named " + name + " that folds");
  button.click();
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
