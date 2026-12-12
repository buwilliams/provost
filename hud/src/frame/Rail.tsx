import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import type { Crumb, Frame, Stop, WindowOpenBody } from "../api";
import { devUp, notUpWords, openOnDev } from "../parts/changes";
import { parse, withLine } from "../router";
import { useWordsAt } from "./about";
import { crumbLine, variationInView } from "./page";
import type { Below } from "./zoom";

const STOPS: { stop: Stop | "screen"; label: string }[] = [
  { stop: "products", label: "Products" },
  { stop: "product", label: "Product" },
  { stop: "outcome", label: "Outcome" },
  { stop: "release", label: "Release" },
  { stop: "feature", label: "Feature" },
  { stop: "task", label: "Task" },
  { stop: "screen", label: "Screen on DEV" },
];

/** Where the scale is drawn, measured from the stops as they are laid out: whole pixels from the rail's top. */
interface Scale {
  /** The pixel row of each stop's long tick. */
  ys: number[];
  /** The height of the box that holds each stop's words. */
  hs: number[];
  /** The right edge of each stop's box, from the rail's left: the rail is narrower in a narrow window. */
  rs: number[];
}

/** The scale's line stands at this x; the ticks hang left of it and the marker points at it from the right. */
const AXIS = 24;
/** A stop's tick is this far under the top of the box that holds its words: through the middle of a label and one line. */
const TICK = 20;
/** The left edge of a stop's box, and so of the marker's plate. */
const PLATE = 37.5;

/** The marker's plate: a box around the words of the stop he stands at, pointed at the scale's line. `h`: the box's height; `right`: its right edge. */
function plate(h: number, right: number): string {
  const l = PLATE;
  const r = right - 0.5;
  const top = 0.5 - TICK;
  const bottom = top + h - 1;
  return `M${l + 2},${top}H${r - 2}a2,2 0 0 1 2,2V${bottom - 2}a2,2 0 0 1 -2,2H${l + 2}a2,2 0 0 1 -2,-2V7.5L${AXIS + 3.5},0.5L${l},-6.5V${top + 2}a2,2 0 0 1 2,-2Z`;
}

/** What stands under a stop's label: "All Products", the Product's name, or the thing's number; then the variation in view at it. */
function under(crumb: Crumb, frame: Frame | null): string {
  if (crumb.stop === "products") return "All Products";
  const line = crumbLine(frame, crumb);
  return (crumb.stop === "product" ? crumb.name : (crumb.id ?? crumb.name)) + (line !== null ? " · " + line : "");
}

/**
 * The left rail: the seven stops, Zoom out above them and Zoom in below.
 * It is drawn as a scale (item 141): one fine line with a long tick at each stop and finer ticks the further in,
 * lit down to where he stands, and one marker, a needle across the line joined to a plate around that stop's
 * words, that slides there when his place changes. The scale is placed by measuring the stops, and is measured
 * again when the rail changes size and when the words under a stop change.
 * A stop on his path is a link with its thing under the label; the one he is at carries the marker. A stop below him is a
 * link too, to the thing he last opened there (its number under the label) or the first one down. The stop he picked
 * in "About", when it is not the one he stands at, carries the mark "your words"; one press puts it back.
 * "Screen on DEV" is the product's own page with Provost's window over it: where the line has a DEV address the
 * stop opens it, as "See it on DEV" does, and so does Zoom in from a Task, the last stop above it. With no DEV
 * address it is dim and says where the address is given. With a variation in view that is not on DEV it opens
 * nothing: it says "not on DEV" and leads to the confirm that puts it there.
 */
export function Rail(props: { frame: Frame | null; out: string | null; into: string | null; below?: Below[] }) {
  const frame = props.frame;
  const path = frame?.path ?? [];
  const here = path[path.length - 1]?.stop ?? null;
  const hereAt = STOPS.findIndex((s) => s.stop === here);
  const product = path.find((c) => c.stop === "product") ?? null;
  // What is in view decides: a variation's own DEV, up at his word; on the main line, the line's DEV address.
  const variation = variationInView(frame);
  const hisDev = variation !== null && variation.dev.his;
  const onDev = product !== null && product.id !== null && (hisDev ? devUp(variation) : frame?.dev != null && frame.dev.address !== null);
  const offDev = hisDev && !onDev ? variation : null;
  // The stops below him: each a link, to the thing he last opened there or the first one down.
  const lower = (props.below ?? []).map((entry) => {
    const queryAt = entry.href.indexOf("?");
    const route = queryAt < 0 ? parse(entry.href, "") : parse(entry.href.slice(0, queryAt), entry.href.slice(queryAt));
    return { ...entry, stop: route.name as string, thing: route.thing };
  });
  const words = useWordsAt();
  const [opening, setOpening] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);

  const rail = useRef<HTMLElement>(null);
  const [scale, setScale] = useState<Scale | null>(null);
  const drawn = useRef<Scale | null>(null);
  // The marker slides only when his place changes: once the scale is measured anew (the window's size, the words
  // under a stop) it is put where it belongs at once, and a drawing that changes nothing leaves it be. A move may
  // itself change the words under a stop (a long name that takes two lines): the measuring that belongs to the
  // move (`fresh`, until the move is painted) keeps the slide.
  const moved = useRef<{ at: number; scale: Scale | null; fresh: boolean }>({ at: hereAt, scale, fresh: false });
  if (moved.current.at !== hereAt) moved.current = { at: hereAt, scale, fresh: true };
  const still = moved.current.scale !== scale;
  function measure(): void {
    const el = rail.current;
    if (el === null) return;
    const own = el.getBoundingClientRect();
    const top = own.top + el.clientTop;
    const boxes = [...el.querySelectorAll("#stops > li > .s")].map((s) => s.getBoundingClientRect());
    const ys = boxes.map((box) => Math.round(box.top - top) + TICK);
    const hs = boxes.map((box) => Math.round(box.height));
    const rs = boxes.map((box) => Math.round(box.right - own.left));
    // Nothing is laid out (no stylesheet, no window): there is no scale to draw.
    const next = ys.length === STOPS.length && ys[ys.length - 1]! > ys[0]! ? { ys, hs, rs } : null;
    const was = drawn.current;
    if (next === null ? was === null : was !== null && was.ys.join() === next.ys.join() && was.hs.join() === next.hs.join() && was.rs.join() === next.rs.join()) return;
    drawn.current = next;
    if (moved.current.fresh) moved.current.scale = next;
    setScale(next);
  }
  // After every drawing: the words under a stop may have changed, and a stop's place with them.
  useLayoutEffect(measure);
  useLayoutEffect(() => {
    const el = rail.current;
    if (el === null || typeof ResizeObserver === "undefined") return;
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    return () => watch.disconnect();
  }, []);
  useEffect(() => {
    moved.current.fresh = false;
  });

  async function seeOnDev(): Promise<void> {
    if (opening || product === null || product.id === null || frame === null) return;
    setOpening(true);
    const body: WindowOpenBody = { product: product.id };
    const line = variationInView(frame);
    if (line !== null) body.line = line.n;
    setRefusal(await openOnDev(body));
    setOpening(false);
  }
  // From a Task the next level down is the product's own screen.
  const zoomToDev = props.into === null && here === "task" && onDev;
  const rows = STOPS.map((s, i) => {
    const crumb = path.find((c) => c.stop === s.stop);
    // Below the Outcome stop with no one Outcome on his path, he passed all of them.
    const allOutcomes = s.stop === "outcome" && !crumb && i < hereAt ? path.find((c) => c.stop === "product") : undefined;
    const down = i > hereAt ? lower.find((entry) => entry.stop === s.stop) : undefined;
    const yours = words !== null && words.stop === s.stop && crumb !== undefined && s.stop !== here;
    const state = s.stop === here ? "here" : crumb || allOutcomes ? "passed" : i < hereAt ? "skip" : undefined;
    const putIt = s.stop === "screen" && offDev !== null && offDev.state === "live" && offDev.dev.state === "not_on_dev";
    // A stop with nothing to go to: its tick on the scale is the dimmest.
    const none = !crumb && !allOutcomes && !down && !(s.stop === "screen" && (onDev || putIt));
    return { s, crumb, allOutcomes, down, yours, state, putIt, none };
  });
  return (
    <aside id="rail" ref={rail}>
      {scale !== null && <ScaleMarks scale={scale} at={hereAt} still={still} none={rows.map((row) => row.none)} />}
      <div class="cap">High picture</div>
      <a class="zb" id="zout" href={props.out ?? undefined} title="Zoom out one level. The minus key does the same.">
        <b>&minus;</b>Zoom out
      </a>
      <ol id="stops">
        {rows.map(({ s, crumb, allOutcomes, down, yours, state, putIt }) => {
          return (
            <li key={s.stop} class={state} aria-current={s.stop === here ? "step" : undefined}>
              {crumb ? (
                <a class="s" href={crumb.href} title={crumb.name}>
                  <b>{s.label}</b>
                  <em>{under(crumb, frame)}</em>
                </a>
              ) : allOutcomes ? (
                <a class="s" href={allOutcomes.href} title={"All Outcomes of " + allOutcomes.name}>
                  <b>{s.label}</b>
                  <em>All Outcomes</em>
                </a>
              ) : down ? (
                <a class="s" href={down.href} title={"Zoom in to " + (down.thing ?? "the " + s.label)}>
                  <b>{s.label}</b>
                  {down.opened && down.thing !== null && <em>{down.thing}</em>}
                </a>
              ) : s.stop === "screen" && onDev ? (
                <button class={refusal !== null ? "s dev refused" : "s dev"} type="button" disabled={opening} title="Opens the product on DEV in a new tab, with Provost's window over it." onClick={() => void seeOnDev()}>
                  <b>{s.label}</b>
                  <em>{refusal !== null ? refusal : "open it"}</em>
                </button>
              ) : putIt && offDev !== null ? (
                <a class="s off" href={withLine(offDev.href, { put: offDev.n })} title="This variation is not on DEV. See what it would cost first; nothing is deployed until you press there.">
                  <b>{s.label}</b>
                  <em>{notUpWords(offDev)}</em>
                </a>
              ) : s.stop === "screen" && offDev !== null ? (
                <span class="s" title="This variation is not on DEV.">
                  <b>{s.label}</b>
                  <em>{notUpWords(offDev)}</em>
                </span>
              ) : (
                <span class="s" title={s.stop === "screen" && product !== null ? "Set a DEV address in Settings under Standing instructions." : undefined}>
                  <b>{s.label}</b>
                </span>
              )}
              {yours && (
                <button class="words" type="button" title="Your words are about this stop, picked by you. Press to put it back to where you stand." onClick={() => words?.back()}>
                  your words
                </button>
              )}
            </li>
          );
        })}
      </ol>
      {zoomToDev ? (
        <button class="zb" id="zin" type="button" disabled={opening} title="Zoom in one level: to the product's own screen on DEV, in a new tab, with Provost's window over it." onClick={() => void seeOnDev()}>
          <b>+</b>Zoom in
        </button>
      ) : (
        <a
          class="zb"
          id="zin"
          href={props.into ?? undefined}
          title="Zoom in one level: to the thing you last opened there, or the first one down. The plus key does the same."
        >
          <b>+</b>Zoom in
        </a>
      )}
      <div class="cap">Low level</div>
    </aside>
  );
}

/**
 * The scale, drawn over the rail to the whole pixel: the line from the first stop to the last, lit down to where he
 * stands; a long tick at each stop and, between one stop and the next, one more short tick than in the space above;
 * and the marker at his place. Nothing in it can be pressed: the stops under it are what he presses.
 */
function ScaleMarks(props: { scale: Scale; at: number; still: boolean; none: boolean[] }) {
  const { ys, hs, rs } = props.scale;
  const first = ys[0]!;
  const span = ys[ys.length - 1]! - first + 1;
  const at = props.at;
  const still = props.still ? " still" : "";
  const minor: { y: number; on: boolean }[] = [];
  for (let i = 0; i + 1 < ys.length; i++) {
    for (let k = 1; k <= i + 1; k++) minor.push({ y: Math.round(ys[i]! + ((ys[i + 1]! - ys[i]!) * k) / (i + 2)), on: i < at });
  }
  return (
    <svg class="scale" aria-hidden="true">
      <rect class="ax" x={AXIS} y={first} width="1" height={span} />
      {at > 0 && <rect class={"axon" + still} x="0" y="0" width="1" height={span} style={{ transform: `translate(${AXIS}px,${first}px) scaleY(${(ys[at]! - first + 1) / span})` }} />}
      {minor.map((tick) => (
        <rect class={tick.on ? "mn on" : "mn"} x={AXIS - 5} y={tick.y} width="5" height="1" />
      ))}
      {ys.map((y, i) => (
        <rect class={i < at ? "mj on" : props.none[i] ? "mj none" : "mj"} x={AXIS - 10} y={y} width="10" height="1" />
      ))}
      {at >= 0 && (
        <g class={"mk" + still} style={{ transform: `translateY(${ys[at]!}px)` }}>
          <path d={plate(hs[at]!, rs[at]!)} />
          <rect x={AXIS - 15} y="0" width="18" height="1" />
        </g>
      )}
    </svg>
  );
}
