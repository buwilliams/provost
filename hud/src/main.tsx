// The HUD: one page, the frame that holds still, and inside it the page of the address he is at.

import { render } from "preact";
import { useCallback, useEffect, useRef, useState } from "preact/hooks";
import { ApiError, read } from "./api";
import type { Frame, Place, Since } from "./api";
import { crumbsOf, onATab } from "./frame/crumbs";
import { crumbLine, lineName, placeKey } from "./frame/page";
import type { PageDef } from "./frame/page";
import { Shell } from "./frame/Shell";
import { Settled } from "./parts/Section";
import { keepPlace, placeAt, recallPlace, remember, stopsBelow, zoomIn, zoomKey, zoomOut } from "./frame/zoom";
import { startLive } from "./live";
import { page as notFound } from "./pages/NotFound";
import { current, follow, go, productTab, hangs, listen, moved, ofAThing, pageFile, replace } from "./router";
import type { Route, RouteName } from "./router";
import "./style.css";
import "./frame/overview.css";

// Every file under src/pages exports its page; the frame finds it by the file's name.
// eslint-disable-next-line @typescript-eslint/no-explicit-any
const files = import.meta.glob<{ page?: PageDef<any> }>("./pages/*.tsx", { eager: true });

// eslint-disable-next-line @typescript-eslint/no-explicit-any
function pageFor(route: Route): PageDef<any> {
  return files["./pages/" + pageFile(route.name) + ".tsx"]?.page ?? notFound;
}

/** The pages that draw run rows of the Product in view, the machines, the open terminals: what the stream reads again for. */
/** The levels down the rail whose pages are tabs. */
const LEVELS: RouteName[] = ["product", "outcome", "release", "feature", "task"];
const SHOWS_RUNS: RouteName[] = ["product", "outcome", "release", "feature", "task", "leaving"];
const SHOWS_MACHINES: RouteName[] = ["product", "machines", "leaving", "limits"];
const SHOWS_TERMINALS: RouteName[] = ["product", "terminals", "leaving"];
/** The pages that belong to no one Product: their frame is the glance's and they keep no place. */
const APART: RouteName[] = ["tokens", "machines", "terminals"];

/** A page that is not a stop of the rail and stands under one: the pages that hang from the Product, a run, a terminal. */
function under(name: RouteName): boolean {
  return hangs(name) || name === "run" || name === "terminal";
}

interface Drawn {
  route: Route;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  def: PageDef<any>;
  data: unknown;
  frame: Frame;
}

function App() {
  const [route, setRoute] = useState<Route>(current);
  const [drawn, setDrawn] = useState<Drawn | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [live, setLive] = useState(true);
  const asked = useRef(0);
  const routeNow = useRef(route);
  routeNow.current = route;

  /** Do the read of the page at this address and draw its answer; an answer that comes late for an old address is dropped. */
  const load = useCallback(async (to: Route): Promise<void> => {
    const turn = ++asked.current;
    let def = pageFor(to);
    try {
      let data: unknown;
      try {
        data = await def.read(to);
      } catch (error) {
        // A thing the kernel does not have, or a read it refuses, is drawn inside the frame with its words and a way back.
        if (!(error instanceof ApiError) || error.code === "not_signed_in" || def === notFound) throw error;
        def = notFound;
        to = { ...to, name: "notfound" };
        data = { ...(await notFound.read(to)), said: error.message, missing: error.code === "not_found" };
      }
      let frame: Frame = def.frame(data) ?? (await read<Place>("place")).frame;
      if (turn !== asked.current) return;
      if (hangs(to.name)) {
        // A page that hangs from the Product keeps his place: the path he last stood at in it.
        const place = recallPlace(frame.path, window.sessionStorage);
        // A page that lists one thing shows that thing's place, not a stop further down that he came from.
        if (place !== null) frame = { ...frame, path: ofAThing(to.name) ? placeAt(place, to.thing) : place };
      } else {
        remember(frame.path, window.sessionStorage);
        if (to.name !== "notfound" && !APART.includes(to.name)) keepPlace(frame.path, window.sessionStorage);
      }
      setDrawn({ route: to, def, data, frame });
      setFailure(null);
    } catch (error) {
      if (turn !== asked.current) return;
      if (error instanceof ApiError && error.code === "not_signed_in") return;
      setFailure(error instanceof Error ? error.message : String(error));
    }
  }, []);

  const again = useCallback(() => void load(routeNow.current), [load]);

  useEffect(() => listen(setRoute), []);
  useEffect(() => {
    // The measures and what needs him are tabs of the Product: an address of the old kind goes to its tab.
    const anchor=window.location.hash;
    const settings=route.name==="product"&&["#remote","#budget"].includes(anchor)&&new URLSearchParams(route.address.split("?")[1]).get("tab")!=="settings";
    const tab = settings?productTab(route.address,"settings")+anchor:moved(route);
    if (tab !== null) replace(tab);
    else void load(route);
  }, [route, load]);

  useEffect(() => {
    document.addEventListener("click", follow);
    return () => document.removeEventListener("click", follow);
  }, []);

  useEffect(() => {
    const stream = startLive({
      open: () => new EventSource("/stream"),
      view: () => {
        const at = routeNow.current;
        return {
          product: at.product,
          every: at.name === "products",
          products: at.name === "products" || at.name === "tokens" || at.name === "machines",
          runs: SHOWS_RUNS.includes(at.name),
          machines: SHOWS_MACHINES.includes(at.name),
          terminals: SHOWS_TERMINALS.includes(at.name),
        };
      },
      again,
      since: (product, after) => read<Since>("since", { product, after }),
      live: setLive,
    });
    // A page that is hidden or left holds no connection: a browser allows only six to one address.
    const shown = () => (document.visibilityState === "hidden" ? stream.rest() : stream.wake());
    const left = () => stream.rest();
    const back = () => stream.wake();
    document.addEventListener("visibilitychange", shown);
    window.addEventListener("pagehide", left);
    window.addEventListener("pageshow", back);
    return () => {
      document.removeEventListener("visibilitychange", shown);
      window.removeEventListener("pagehide", left);
      window.removeEventListener("pageshow", back);
      stream.stop();
    };
  }, [again]);

  // What is on the page belongs to the address it was read for; while the next one is read the frame stays.
  const frame = drawn?.frame ?? null;
  const settled = drawn !== null && drawn.route.address === route.address ? drawn : null;
  const out = frame ? zoomOut(frame.path, drawn !== null && under(drawn.route.name)) : null;
  // Zoom in follows the tab on view: on a level's first tab it goes to the thing he last opened below, else to the
  // first row; on another tab (a `?tab=` the level has) to that tab's first row. A tab with no row of its own to open
  // goes where the first tab would: Zoom in has somewhere to go wherever it had before.
  const first = drawn !== null ? (drawn.def.first?.(drawn.data, drawn.route) ?? null) : null;
  const onTab = drawn !== null && LEVELS.includes(drawn.route.name) && onATab(drawn.route);
  const firstOfAll = drawn !== null && onTab && first === null ? (drawn.def.first?.(drawn.data) ?? null) : first;
  const into = drawn !== null && frame ? (onTab && first !== null ? first : zoomIn(frame.path, firstOfAll, window.sessionStorage)) : null;

  useEffect(() => {
    const key = (event: KeyboardEvent) => {
      const way = zoomKey(event);
      const to = way === "out" ? out : way === "in" ? into : null;
      if (to === null) return;
      event.preventDefault();
      go(to);
    };
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [out, into]);

  useEffect(() => {
    const last = frame?.path[frame.path.length - 1];
    const line = last ? crumbLine(frame, last) : null;
    const variation = line !== null && frame !== null && frame.in_view !== null ? " · " + (frame.in_view.letter === line ? lineName(frame.in_view) : line) : "";
    document.title = last && last.stop !== "products" ? (last.id ?? last.name) + variation + " · Provost" : "Provost";
  }, [frame]);

  const View = drawn?.def.View;
  const hanging = drawn !== null && under(drawn.route.name);
  // The stops below him are links on a stop of the rail; a page that hangs from one has none, as in the picture.
  const below = frame && !hanging ? stopsBelow(frame.path, into, window.sessionStorage) : [];
  // The breadcrumb's parts are made for the address drawn; what the page says of itself is its last part's hover.
  const crumbs = drawn !== null ? crumbsOf(drawn.frame, drawn.route, drawn.def.tail?.(drawn.data) ?? null) : null;
  // The page's own entries of the Menu, under "Here": an entry that changed something reads the page again.
  const menu = drawn?.def.menu;
  const here = drawn !== null && menu ? (close: () => void) => menu(drawn.data, drawn.route, { again, close }) : null;
  // What the navigation bar holds is the page's to say; while the next page is read, the bar of the page drawn stays.
  const navDef = drawn !== null ? (drawn.def.nav?.(drawn.data, drawn.route) ?? null) : null;
  const nav = drawn !== null && navDef !== null ? { def: navDef, route: drawn.route } : null;
  // A read that failed belongs to the address asked for; once another page is drawn it is not shown over it.
  const failed = failure !== null && settled === null;
  return (
    <Shell frame={frame} live={live} out={out} into={into} below={below} route={drawn?.route ?? null} crumbs={crumbs} here={here} nav={nav}>
      {failure !== null && (
        <div class="err page" role="alert">
          <p>
            {failure}{" "}
            <button class="go" type="button" onClick={again}>
              Read it again
            </button>
          </p>
          <p>
            <a class="go" href="/">
              Back to Products
            </a>
          </p>
        </div>
      )}
      {failed ? null : drawn !== null && View ? (
        <div class={settled ? undefined : "leaving"}>
          <Settled.Provider value={settled !== null}>
            <View key={placeKey(drawn.route)} data={drawn.data} route={drawn.route} again={again} />
          </Settled.Provider>
        </div>
      ) : (
        failure === null && <p class="fine">Reading&hellip;</p>
      )}
    </Shell>
  );
}

const root = document.getElementById("app");
if (root === null) throw new Error("index.html holds no #app to draw in");
render(<App />, root);
