import type { ComponentChildren } from "preact";
import { useRef, useState } from "preact/hooks";
import type { Frame } from "../api";
import { AgentInView } from "../parts/OpenClaude";
import type { Route } from "../router";
import { Banner } from "./Banner";
import { NavBar } from "./NavBar";
import type { NavDef } from "./page";
import type { Part } from "./crumbs";
import { Rail } from "./Rail";
import { Talk } from "./Talk";
import { useEdge } from "./TalkEdge";
import type { Waits } from "./TalkEdge";
import { TopBar } from "./TopBar";
import type { Below } from "./zoom";

/**
 * The frame: the parts that never change place. The breadcrumb on top, the rail on the left, the banner, under it
 * the navigation bar (the tabs of the page in view and the variations of the thing in view), the page, and
 * "You and Provost" on the right.
 * `route` is the address the frame was read for: the right rail takes the line in view and an ask's row from it.
 * `crumbs` are the breadcrumb's parts for that address; `here` gives the page's own entries of the Menu.
 * The frame owns the fold and width of "You and Provost": the rail is drawn by them, and its one toggle is in the top bar.
 */
export function Shell(props: {
  frame: Frame | null;
  live: boolean;
  out: string | null;
  into: string | null;
  below?: Below[];
  route?: Route | null;
  crumbs?: Part[] | null;
  here?: ((close: () => void) => ComponentChildren) | null;
  /** What the navigation bar under the banner holds, from the page in view; none: no bar. */
  nav?: { def: NavDef; route: Route } | null;
  children: ComponentChildren;
}) {
  const frame = props.frame;
  const aside = useRef<HTMLElement>(null);
  const edge = useEdge(aside);
  const [waits, setWaits] = useState<Waits>({ fresh: 0, answering: false });
  return (
    <AgentInView.Provider value={frame?.agent ?? null}>
      <TopBar frame={frame} live={props.live} crumbs={props.crumbs} route={props.route ?? null} here={props.here} rail={{ edge, waits }} />
      <Rail frame={frame} out={props.out} into={props.into} below={props.below} />
      <div id="space">
        {frame?.banner && <Banner banner={frame.banner} zone={frame.zone} />}
        {props.nav != null && <NavBar def={props.nav.def} route={props.nav.route} frame={frame} />}
        <div id="field">
          <div class="main">{props.children}</div>
        </div>
      </div>
      <Talk frame={frame} route={props.route ?? null} edge={edge} aside={aside} waits={setWaits} />
    </AgentInView.Provider>
  );
}
