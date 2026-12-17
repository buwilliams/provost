// Provost's window over a Product's own screen on DEV: the same parts as the HUD, drawn small, with no left rail.
// The breadcrumb, the banner, what changed on this screen with "seen" and "vetted", and the same "Provost Agent"
// box with its About drop-down. He points at a thing on the screen and speaks about it.
// It draws what the kernel gives through the window's own session; nothing is worked out here.

import { Fragment } from "preact";
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { ApiError } from "../api";
import type { Banner, ChangeRow, Changed, Conversation, Crumb, LineRow, Marked, Place, Pointed, Said, SayBody, SayRow, Since, WindowOpenBody, WindowOpened, WindowSession } from "../api";
import { lineName, lineShort, triesWords } from "../frame/page";
import { About } from "../frame/Talk";
import type { Level } from "../frame/Talk";
import { VetTick, changeWords, devTag, devUp } from "../parts/changes";
import { withLine } from "../router";
import { Say } from "../parts/says";
import type { SayActs } from "../parts/says";
import { Ended, doorOf, enter, lastDevOrigin, leave } from "./door";
import type { Door } from "./door";
import { Feedback, useFeedback } from "./Feedback";
import { hear, tell } from "./page";

const THING = /^(FEA|TSK)-\d+$/;
const KIND: Record<Crumb["stop"], string> = { products: "every Product", product: "the Product", outcome: "the Outcome", release: "the Release", feature: "the Feature", task: "the Task" };
/** How often the window asks whether the record moved, while it is open. */
export const SINCE_MS = 5000;
/** How many unseen changes of the line are listed on a screen that names no Feature. */
const UNSEEN_MOST = 6;

interface Screen {
  screen: string;
  title: string;
  features: string[];
}

function wordsOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * The top line of the panel: the Product, and whether anything runs. The panel's one focus is the conversation about
 * the screen, so the banner's figures are not repeated here: the panel's "Open HUD" opens the HUD, where the banner is.
 */
export function Strip(props: { banner: Banner }) {
  const b = props.banner;
  const state = b.product.halted || b.product.paused ? "Paused." : b.product.running > 0 ? b.product.running + " running." : "Nothing is running.";
  return (
    <div class="wstrip">
      <a class="sj" href={b.product.href} title="Open the Product in the HUD">
        {b.product.name}
        <span>{state}</span>
      </a>
    </div>
  );
}

/** The mark on the screen a change is tied to: the first of its Tasks, Features or its own thing that the screen names. */
function markOf(row: ChangeRow, screen: Screen): string | null {
  const ids = [...row.tasks.map((t) => t.id), ...row.features.map((f) => f.id), ...(row.thing !== null ? [row.thing.id] : [])];
  return ids.find((id) => screen.features.includes(id)) ?? null;
}

/**
 * The numbered marks of a screen: one for each thing the screen names that a listed change is tied to, numbered in
 * the order the list first names it (newest first). Many changes to one thing share its one dot and its number.
 */
export function marksOf(rows: ChangeRow[], screen: Screen): { marks: { n: number; mark: string }[]; numbers: (number | null)[] } {
  const marks: { n: number; mark: string }[] = [];
  const numbers = rows.map((row) => {
    const mark = markOf(row, screen);
    if (mark === null) return null;
    const known = marks.find((other) => other.mark === mark);
    if (known !== undefined) return known.n;
    marks.push({ n: marks.length + 1, mark });
    return marks.length;
  });
  return { marks, numbers };
}

/** What changed on this screen, each numbered as its mark on the page is. */
function ChangedHere(props: { rows: ChangeRow[]; numbers: (number | null)[]; named: boolean; busy: boolean; vet(row: ChangeRow): void; seen(row: ChangeRow): void }) {
  return (
    <div class="ws">
      <h2 class="sec">
        {props.named ? "Changed on this screen" : "Changed, not seen"} <b>{props.rows.length}</b>
      </h2>
      {!props.named && <p class="sub2">This screen names no Feature, so what you have not seen on this line is listed.</p>}
      {props.rows.length === 0 ? (
        <p class="sub2">{props.named ? "Nothing has changed on this screen that is yours to confirm." : "There is nothing you have not seen."}</p>
      ) : (
        <ul class="wl">
          {props.rows.map((row, i) => {
            const dev = devTag(row);
            const things = [...row.features, ...row.tasks];
            return (
              <li key={row.id} data-change={row.id}>
                {props.numbers[i] != null ? <span class="mk">{props.numbers[i]}</span> : <span class="mk none"></span>}
                <span>
                  {changeWords(row)}
                  <small>
                    {things.map((thing, n) => (
                      <span key={thing.id}>
                        {n > 0 && " · "}
                        <a href={thing.href} title={thing.name}>
                          {thing.id}
                        </a>
                      </span>
                    ))}
                    {dev !== null && (things.length > 0 ? " · " : "") + dev}
                    {row.seen_ms === null && (
                      <>
                        {" · "}
                        <button class="ns" type="button" disabled={props.busy} title="Press when you have seen it" onClick={() => props.seen(row)}>
                          not seen
                        </button>
                      </>
                    )}
                  </small>
                </span>
                <VetTick on={row.vetted_ms !== null} busy={props.busy} toggle={() => props.vet(row)} />
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}

/** The lines of one thing on this screen, as the kernel listed them: the live ones, the base line first. */
interface Lines {
  /** What the switch is of: a Feature's or an Outcome's number, or the Product's name. */
  of: string;
  compare: string;
  rows: LineRow[];
}

/** A line as the switch and the lines under it name it. */
function shortName(row: LineRow): string {
  return row.main ? "main" : lineShort(row);
}
function longName(row: LineRow): string {
  return row.main ? "the main line" : row.letter !== null ? row.letter : "the earlier main line";
}
function listed(rows: LineRow[]): string {
  const names = rows.map(longName);
  const said = names.length > 1 ? names.slice(0, -1).join(", ") + " and " + names[names.length - 1] : (names[0] ?? "");
  return said.charAt(0).toUpperCase() + said.slice(1) + (rows.length > 1 ? " are" : " is");
}

/**
 * Which line this screen is, and the same screen in the others: one row. A line that is on DEV is a button
 * that flips to it; a line that is not is dimmed and is no button, and one line under the switch says so and leads
 * to where he can put it there, in the HUD. Nothing is deployed from the window.
 */
function LinesHere(props: { lines: Lines; own: number; busy: number | null; refusal: string | null; flip(row: LineRow): void }) {
  const { lines, own } = props;
  const over = lines.rows.find((row) => row.n === own) ?? null;
  const dimmed = lines.rows.filter((row) => row.n !== own && !devUp(row));
  const putting = dimmed.filter((row) => row.dev.state === "putting");
  const stopping = dimmed.filter((row) => row.dev.state === "stopping");
  const off = dimmed.filter((row) => row.dev.state !== "putting" && row.dev.state !== "stopping");
  // Only a variation is put on DEV by him here; the main line's DEV is the Product's own, set under Configure.
  const canPut = off.filter((row) => row.dev.his && row.state === "live");
  return (
    <div class="wv">
      <div class="r">
        <span>This screen in</span>
        <b>{lines.of}</b>
        <span class="lt" role="group" aria-label={"The lines of " + lines.of}>
          {lines.rows.map((row) => {
            const title = (row.main ? "The main line" : lineName(row)) + (row.words !== null ? ": " + row.words : "");
            if (row.n === own) {
              return (
                <span key={row.n} class="on" aria-current="true" title={title + " (this is its DEV)"}>
                  <b>{shortName(row)}</b>
                </span>
              );
            }
            if (!devUp(row)) {
              return (
                <span key={row.n} class="off" aria-disabled="true" title={title + " (not on DEV)"}>
                  <b>{shortName(row)}</b>
                </span>
              );
            }
            return (
              <button key={row.n} type="button" disabled={props.busy !== null} title={title + ". Press to see this screen on its DEV."} onClick={() => props.flip(row)}>
                <b>{shortName(row)}</b>
              </button>
            );
          })}
        </span>
        <a class="sbs" href={lines.compare} title={"Compare the lines of " + lines.of + " side by side, in the HUD"}>
          Compare &rsaquo;
        </a>
      </div>
      {over !== null && !over.main && over.words !== null && (
        <p class="w2" title={over.words}>
          <b>{lineName(over).charAt(0).toUpperCase() + lineName(over).slice(1)}</b> tries: &ldquo;{triesWords(over.words)}&rdquo;
          {over.state === "live" && over.chosen === null && (
            <>
              {" "}
              <a class="vact choose" href={lines.compare} title="Opens the side-by-side view in the HUD: choosing is done there">
                Choose this one &rsaquo;
              </a>
            </>
          )}
        </p>
      )}
      {off.length > 0 && (
        <p class="nd">
          {listed(off)} not on DEV.
          {canPut.length === 1 ? (
            <>
              {" "}
              <a class="vact" href={withLine(canPut[0]!.href, { put: canPut[0]!.n })} title="Opens its page in the HUD, with what it would cost; nothing is deployed until you press there.">
                Put {off.length > 1 ? longName(canPut[0]!) : "it"} there &rsaquo;
              </a>
            </>
          ) : (
            canPut.length > 1 && (
              <>
                {" "}
                <a class="vact" href={lines.compare} title="Opens the side-by-side view in the HUD">
                  Put one there &rsaquo;
                </a>
              </>
            )
          )}
        </p>
      )}
      {putting.length > 0 && <p class="nd">{listed(putting)} being put on DEV, at your word.</p>}
      {stopping.length > 0 && <p class="nd">{listed(stopping)} coming off DEV.</p>}
      {props.refusal !== null && (
        <p class="err" role="alert">
          {props.refusal}
        </p>
      )}
    </div>
  );
}

/** A conversation's rows as the window may draw them: what is his alone (an offer, "take it back") is done in the HUD. */
function forWindow(say: SayRow): SayRow {
  return { ...say, replies: say.replies.map((reply) => ({ ...reply, offers: [], can_take_back: false })) };
}
const NO_ACTS: SayActs = {
  takeBack: () => Promise.reject(new Error("Take it back in the HUD.")),
  press: () => Promise.reject(new Error("Do this in the HUD.")),
};

function Open(props: { session: WindowSession; door: Door; ended(): void }) {
  const { session, door } = props;
  const product = session.product;
  const line = session.line;
  const dev = session.dev_origin;

  const [closing, setClosing] = useState(false);
  const [left, setLeft] = useState(false);
  const [feedback, setFeedback] = useState(true);
  const book = useFeedback(session, door);
  const panel = useRef<HTMLDivElement>(null);
  const [folded, setFolded] = useState(false);
  const [screen, setScreen] = useState<Screen | null>(null);
  const [pointed, setPointed] = useState<Pointed | null>(null);
  const [pointing, setPointing] = useState(false);
  const [place, setPlace] = useState<Place | null>(null);
  const [changed, setChanged] = useState<Changed | null>(null);
  const [talk, setTalk] = useState<Conversation | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [pick, setPick] = useState<string | null>(null);
  const [words, setWords] = useState("");
  const [sending, setSending] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  const flying = useRef(false);
  const [lines, setLines] = useState<Lines | null>(null);
  const [flipping, setFlipping] = useState<number | null>(null);
  const [notFlipped, setNotFlipped] = useState<string | null>(null);

  // The thing his words are about once he has pointed at something a Feature or a Task made.
  const thing = !feedback && pointed !== null && pointed.mark !== null && THING.test(pointed.mark) ? pointed.mark : null;
  const features = screen?.features.join(",") ?? "";
  const view = useRef({ thing, features, heard: screen !== null });
  view.current = { thing, features, heard: screen !== null };
  const at = useRef<number | null>(null);
  const shown = useRef<Screen | null>(null);

  /** A call's failure: the end of the session ends the window; anything else is said in it. */
  const failed = useCallback(
    (error: unknown): void => {
      if (error instanceof Ended) props.ended();
      else setFailure(wordsOf(error));
    },
    [props.ended],
  );

  const readPlace = useCallback(async (): Promise<void> => {
    const now = view.current;
    try {
      const answer = await door.read<Place>("place", { product, line, thing: now.thing });
      if (now.thing !== view.current.thing) return;
      at.current = answer.frame.change;
      setPlace(answer);
    } catch (error) {
      if (error instanceof ApiError && error.code === "not_found" && now.thing !== null) {
        // What the page marked is not a thing of this Product: his words are about the screen.
        setPointed((was) => (was !== null && was.mark === now.thing ? { ...was, mark: null } : was));
        setFailure("The page marks this as " + now.thing + ", which is not in this Product. Your words are about the screen.");
      } else failed(error);
    }
  }, [door, product, line, failed]);

  const readTalk = useCallback(async (): Promise<void> => {
    const now = view.current;
    try {
      const answer = await door.read<Conversation>("conversation", { product, line, thing: now.thing });
      if (now.thing === view.current.thing) setTalk(answer);
    } catch (error) {
      if (!(error instanceof ApiError && error.code === "not_found")) failed(error);
    }
  }, [door, product, line, failed]);

  const readChanged = useCallback(async (): Promise<void> => {
    const now = view.current;
    if (!now.heard) return;
    try {
      const answer = await door.read<Changed>("changed", { product, line, features: now.features });
      if (now.features === view.current.features) setChanged(answer);
    } catch (error) {
      failed(error);
    }
  }, [door, product, line, failed]);

  /**
   * The lines this screen can be flipped between: those of the first Feature the screen names; with fewer
   * than two there, those of the thing this DEV's own variation is of; then the Product's. With fewer than two
   * anywhere there is nothing to flip between and no switch.
   */
  const readLines = useCallback(async (): Promise<void> => {
    const now = view.current;
    if (!now.heard) return;
    const first = now.features.split(",").find((id) => id.startsWith("FEA-")) ?? null;
    const tried: (string | null)[] = [];
    let found: Lines | null = null;
    try {
      for (let next: string | null | undefined = first; next !== undefined && found === null; ) {
        tried.push(next);
        const answer: Place = await door.read<Place>("place", { product, line, thing: next });
        if (now.features !== view.current.features) return;
        const page = answer.page as { lines?: LineRow[] } | undefined;
        const rows = (page?.lines ?? []).filter((row) => row.state === "live");
        const at = answer.frame.path[answer.frame.path.length - 1] ?? null;
        if (rows.length > 1 && at !== null) {
          found = { of: at.stop === "product" ? at.name : (at.id ?? at.name), compare: rows[0]!.compare_href, rows };
          break;
        }
        const mine: LineRow["of"] = answer.frame.in_view?.of ?? null;
        const mineId: string | null = mine !== null && mine.kind !== "product" ? mine.id : null;
        next = mineId !== null && !tried.includes(mineId) ? mineId : !tried.includes(null) ? null : undefined;
      }
      setLines(found);
    } catch (error) {
      // A Feature the page marks that is not this Product's has no lines to show; anything else is said.
      if (error instanceof ApiError && error.code === "not_found") setLines(null);
      else failed(error);
    }
  }, [door, product, line, failed]);

  const readAll = useCallback((): void => {
    setFailure(null);
    void readPlace();
    if (feedback) return;
    void readTalk();
    void readChanged();
    void readLines();
  }, [feedback, readPlace, readTalk, readChanged, readLines]);

  useEffect(() => {
    void readPlace();
    if (!feedback) void readTalk();
  }, [feedback, thing, readPlace, readTalk]);
  useEffect(() => {
    if (feedback) return;
    void readChanged();
    void readLines();
  }, [feedback, features, screen === null, readChanged, readLines]);

  // The DEV page's script: what screen this is, and what he pointed at.
  useEffect(() => {
    const stop = hear(dev, (message) => {
      if (message.type === "pointed") {
        setPointed({ screen: message.screen, mark: message.mark, label: message.label, text: message.text, path: message.path });
        setPointing(false);
        setPick(null);
        return;
      }
      // "hello" and "screen": the screen as it is now. Pointing, if it was on, has ended; a new screen is pointed at afresh.
      setPointing(false);
      const was = shown.current;
      if (was !== null && was.screen !== message.screen) {
        setPointed(null);
        setPick(null);
      }
      if (was !== null && was.screen === message.screen && was.title === message.title && was.features.join(",") === message.features.join(",")) return;
      shown.current = { screen: message.screen, title: message.title, features: message.features };
      setScreen(shown.current);
    });
    tell(dev, { provost: 1, type: "ready" });
    return stop;
  }, [dev]);

  useEffect(() => {
    const node = panel.current;
    if (folded || !feedback || !node) {
      tell(dev, { provost: 1, type: "size", open: !folded });
      return;
    }
    const resize = () => tell(dev, { provost: 1, type: "size", open: true, height: node.offsetHeight || 190, left });
    resize();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(resize);
    observer.observe(node);
    return () => observer.disconnect();
  }, [dev, folded, feedback, left]);

  // While it is open it asks every few seconds whether the record moved, and reads again when it did.
  useEffect(() => {
    if (folded) return;
    const timer = setInterval(() => {
      if (at.current === null) return;
      door.read<Since>("since", { product, after: at.current }).then((since) => {
        if (since.change !== at.current) {
          at.current = since.change;
          readAll();
        }
      }, failed);
    }, SINCE_MS);
    return () => clearInterval(timer);
  }, [folded, door, product, readAll, failed]);

  // What is listed, and the numbered marks the page draws beside it.
  const named = screen !== null && screen.features.length > 0;
  // On a screen that names its Features, what changed here is the product itself: the commits. What Provost and
  // the agents did to the plan (a Task made, a date moved) changed nothing on the screen, and is vetted in the HUD.
  const all = changed === null ? [] : [...changed.groups[0].changes, ...changed.groups[1].changes].sort((a, b) => b.at_ms - a.at_ms);
  const rows = named ? (changed?.groups[0].changes ?? []) : all.filter((row) => row.seen_ms === null).slice(0, UNSEEN_MOST);
  const { marks, numbers } = named && screen !== null ? marksOf(rows, screen) : { marks: [], numbers: rows.map(() => null) };
  const marksKey = JSON.stringify(feedback ? [] : marks);
  useEffect(() => {
    if (!folded) tell(dev, { provost: 1, type: "marks", marks: JSON.parse(marksKey) as { n: number; mark: string }[] });
  }, [dev, marksKey, folded]);

  async function mark(command: "seen" | "vetted", body: object): Promise<void> {
    if (busy) return;
    setBusy(true);
    setFailure(null);
    try {
      await door.change<Marked>(command, body);
    } catch (error) {
      failed(error);
    } finally {
      setBusy(false);
      void readChanged();
    }
  }

  // About: this screen until he points; then the thing pointed at, with its path above it to pick from.
  // The path read for another thing is not offered: until the read for what he pointed at returns, that thing
  // stands alone as the level, so his words are about it from the moment he points.
  const read = (place?.frame.path ?? []).filter((crumb) => crumb.stop !== "products");
  const placed = thing === null || read[read.length - 1]?.id === thing;
  const path = placed ? read : [];
  const title = screen !== null && screen.title !== "" ? screen.title : (screen?.screen ?? "this screen");
  const pointedWords = pointed !== null ? (pointed.label ?? (pointed.text !== null && pointed.text !== "" ? pointed.text : null)) : null;
  const levels: Level[] = [
    ...(thing !== null
      ? path.map((crumb) => ({
          key: crumb.href,
          product,
          about: crumb.stop === "product" ? product : (crumb.id ?? product),
          label: crumb.stop === "product" ? crumb.name : (crumb.id ?? crumb.name),
          kind: KIND[crumb.stop],
          name: crumb.stop === "product" ? null : crumb.name,
          note: null,
        }))
      : []),
    ...(thing !== null && !placed ? [{ key: "pointed:" + thing, product, about: thing, label: thing, kind: "what you pointed at", name: null, note: null }] : []),
    { key: "screen", product, about: product, label: title, kind: "this screen", name: pointedWords !== null ? "pointing at “" + pointedWords + "”" : null, note: null },
  ];
  const own = thing !== null && levels.length > 1 ? levels.length - 2 : levels.length - 1;
  const pickedAt = pick !== null ? levels.findIndex((level) => level.key === pick) : -1;
  const levelAt = pickedAt >= 0 ? pickedAt : own;
  const level = levels[levelAt]!;

  async function send(text: string): Promise<void> {
    if (flying.current || text.trim() === "") return;
    setWords(text);
    // With nothing picked in About, what he pointed at is the level, whatever has been read of its path so far.
    const body: SayBody = { product, text, about: pickedAt >= 0 ? level.about : (thing ?? product), at: thing ?? product, line };
    if (pointed !== null) body.pointed = pointed;
    else if (screen !== null) body.pointed = { screen: screen.screen, mark: null, label: null, text: null, path: null };
    flying.current = true;
    setSending(true);
    setRefusal(null);
    try {
      await door.change<Said>("say", body);
      setWords("");
      void readTalk();
    } catch (error) {
      // A refusal leaves his words in the box.
      if (error instanceof Ended) props.ended();
      else setRefusal(wordsOf(error));
    } finally {
      flying.current = false;
      setSending(false);
    }
  }

  /**
   * The same screen on another line's DEV: the kernel is asked, as this window's session, for that line's address
   * with a new one-time code, and the page is told to go there. A refusal (it went off DEV meanwhile) is said, and
   * the switch is read again.
   */
  async function flip(row: LineRow): Promise<void> {
    if (flipping !== null || screen === null) return;
    setFlipping(row.n);
    setNotFlipped(null);
    const body: WindowOpenBody = { product, line: row.n, path: screen.screen.startsWith("/") ? screen.screen : "/" };
    try {
      const opened = await door.change<WindowOpened>("window/open", body);
      tell(dev, { provost: 1, type: "go", address: opened.address });
    } catch (error) {
      if (error instanceof Ended) props.ended();
      else {
        setNotFlipped(wordsOf(error));
        void readLines();
      }
    } finally {
      setFlipping(null);
    }
  }

  function point(on: boolean): void {
    setPointing(on);
    tell(dev, { provost: 1, type: "point", on });
  }

  function switchMode(next: boolean) {
    if (pointing) point(false);
    setFeedback(next);
  }

  function end(): void {
    if (!closing && (book.pending || book.draft || words)) {
      setClosing(true);
      if (pointing) point(false);
      return;
    }
    tell(dev, { provost: 1, type: "end" });
    leave();
  }

  // The newest words stay in sight.
  const conv = useRef<HTMLDivElement>(null);
  // Until he points, the window shows what was said on this screen; the whole line's conversation is the HUD's.
  const says = talk === null ? null : thing === null && screen !== null ? talk.says.filter((say) => say.pointed !== null && say.pointed.screen === screen.screen) : talk.says;
  const newest = says !== null && says.length > 0 ? says[says.length - 1]! : null;
  const newestKey = newest === null ? "" : [newest.id, newest.replies.length, newest.turn.state].join("|");
  useLayoutEffect(() => {
    if (conv.current !== null) conv.current.scrollTop = conv.current.scrollHeight;
  }, [newestKey, feedback, folded]);

  const crumbs = place?.frame.path ?? [];
  const here = crumbs[crumbs.length - 1] ?? null;
  const zone = place?.frame.zone ?? "UTC";
  const banner = place?.frame.banner ?? null;
  const subject = thing ?? "this screen";
  // Whose deployment this window is over: the line of this session, as the kernel names it.
  const inView = place?.frame.in_view ?? null;
  const overWords = inView === null ? null : inView.main ? "main line" : lineName(inView) + (inView.of !== null && inView.of.kind !== "product" ? " of " + inView.of.id : "");
  return (
    <div ref={panel} class={folded ? "win folded" : feedback ? "win compact" : "win"}>
      <div class="win-h">
        <div class="r1">
          <a class="mark" href="/" title="Open Provost">
            Provost
          </a>
          {closing ? <>
            <span>Discard unsaved work?</span>
            <button type="button" class="fold" onClick={() => setClosing(false)}>Keep open</button>
            <button type="button" class="fold" onClick={end}>Discard</button>
          </> : !folded && (
            <>
              <div class="w-mode" role="group" aria-label="Overlay mode">
                <button aria-pressed={feedback} onClick={() => switchMode(true)}>Feedback</button>
                <button class="w-agent" aria-pressed={!feedback} onClick={() => switchMode(false)}>Agent</button>
              </div>
              {!feedback && <a class="openHud" href={here?.href ?? "/"} title="Open the HUD at this place, in a new tab">
                Open HUD
              </a>}
              <button class="fold" type="button" title="Take Provost's window off this page" onClick={end}>
                Close
              </button>
            </>
          )}
          {!closing && <button class="fold" type="button" title="Folded, the product works as itself. Open, you can point at a thing on the screen." onClick={() => {
              if (!folded && pointing) point(false);
              setFolded(!folded);
            }}>
            {folded ? "Open" : "Fold"}
          </button>}
        </div>
        {!folded && !feedback && (
          <nav class="crumbs" aria-label="Where you are">
            {crumbs.map((crumb) => (
              <Fragment key={crumb.href}>
                <a href={crumb.href} title={crumb.name}>
                  {crumb.stop === "products" || crumb.stop === "product" ? crumb.name : (crumb.id ?? crumb.name)}
                </a>
                <i>&rsaquo;</i>
              </Fragment>
            ))}
            <span class="here">{title}, on DEV</span>
          </nav>
        )}
        {!folded && !feedback && banner !== null && overWords !== null && (
          <p class="whose" title="The deployment this window is over">
            DEV of <b>{banner.product.name} &middot; {overWords}</b>
          </p>
        )}
      </div>
      {!folded && feedback && <Feedback book={book} session={session} screen={screen} pointed={pointed}
        reload={() => tell(dev, { provost: 1, type: "reload" })}
        left={left} move={() => setLeft(!left)} pointing={pointing} build={place?.frame.dev?.commit ?? undefined} point={point}
        clear={() => { setPointed(null); setPick(null); }}
        discuss={text => {
          setWords(was => [was, text].filter(Boolean).join("\n\n") + "\n");
          setPointed(null);
          setPick(null);
          switchMode(false);
          requestAnimationFrame(() => document.querySelector<HTMLTextAreaElement>(".sayrow textarea")?.focus());
        }} />}
      {!folded && !feedback && (
        <div class="win-b">
          {banner !== null && <Strip banner={banner} />}
          {lines !== null && <LinesHere lines={lines} own={line} busy={flipping} refusal={notFlipped} flip={(row) => void flip(row)} />}
          {screen !== null && changed !== null && (
            <ChangedHere
              rows={rows}
              numbers={numbers}
              named={named}
              busy={busy}
              vet={(row) => void mark("vetted", { product, line, change: row.id, ...(row.vetted_ms !== null ? { undo: true } : {}) })}
              seen={(row) => void mark("seen", { product, line, change: row.id })}
            />
          )}
          <div class="wt" ref={conv}>
            {failure !== null && (
              <p class="err" role="alert">
                {failure}{" "}
                <button class="go" type="button" onClick={readAll}>
                  Read it again
                </button>
              </p>
            )}
            {says === null ? (
              failure === null && <p class="hint">Reading&hellip;</p>
            ) : says.length === 0 ? (
              <p class="hint">Nothing has been said about {subject} yet. Point at a thing on the screen, or say here what is wrong with it.</p>
            ) : (
              says.map((say) => <Say key={say.id} say={forWindow(say)} zone={zone} inAsk={false} acts={NO_ACTS} />)
            )}
          </div>
          <div class="wf">
            <div class="ptrow">
              <button class={pointing ? "go pt on" : "go pt"} type="button" aria-pressed={pointing} onClick={() => point(!pointing)}>
                {pointing ? "Pointing: click a thing on the screen, or press here to stop" : pointed !== null ? "Point at another thing" : "Point at a thing"}
              </button>
              {pointed !== null && !pointing && (
                <button class="go" type="button" onClick={() => { setPointed(null); setPick(null); }}>
                  this screen again
                </button>
              )}
            </div>
            <About levels={levels} at={levelAt} own={own} none="" cap="Your words are about" pick={(key) => { setPick(key); setRefusal(null); }} opened={() => {}} />
            <div class="sayrow">
              <textarea
                rows={Math.min(8, words.split("\n").length)}
                aria-label="Ask or tell Provost"
                aria-busy={sending}
                placeholder="Ask or tell Provost"
                title="Enter sends. Shift and Enter makes a new line. Your words are kept exactly as you write them."
                value={words}
                readOnly={sending}
                onInput={(event) => {
                  setWords(event.currentTarget.value);
                  if (refusal !== null) setRefusal(null);
                }}
                onKeyDown={(event) => {
                  if (event.key !== "Enter" || event.shiftKey || event.isComposing) return;
                  event.preventDefault();
                  void send(event.currentTarget.value);
                }}
              />
            </div>
            {refusal !== null && (
              <p class="err said" role="alert">
                {refusal}
              </p>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

/** The window's session is over: said plainly, with the way to the HUD. */
function Over(props: { devOrigin: string | null }) {
  const dev = props.devOrigin;
  useEffect(() => {
    if (dev !== null) tell(dev, { provost: 1, type: "size", open: true });
  }, [dev]);
  return (
    <div class="win over">
      <div class="win-h">
        <div class="r1">
          <a class="mark" href="/">
            Provost
          </a>
          {dev !== null && (
            <button class="fold" type="button" title="Take Provost's window off this page" onClick={() => tell(dev, { provost: 1, type: "end" })}>
              Close
            </button>
          )}
        </div>
      </div>
      <div class="win-b">
        <p class="ended" role="alert">
          This window's session has ended. <a href="/">Open Provost</a>, and press See it on DEV there to open it again.
        </p>
      </div>
    </div>
  );
}

/** The page that holds the frame, when no session says which it is: the address this frame was opened from. */
function referrerOrigin(): string | null {
  try {
    return document.referrer !== "" ? new URL(document.referrer).origin : null;
  } catch {
    return null;
  }
}

export function Window() {
  const [session, setSession] = useState<WindowSession | null>(null);
  const [over, setOver] = useState<{ dev: string | null } | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const door = useRef<Door | null>(null);

  useEffect(() => {
    const before = lastDevOrigin();
    enter(window.location.hash).then(
      (found) => {
        door.current = doorOf(found);
        setSession(found);
      },
      (error: unknown) => {
        if (error instanceof Ended) setOver({ dev: before ?? referrerOrigin() });
        else setFailure(wordsOf(error));
      },
    );
  }, []);

  const ended = useCallback(() => setOver((was) => was ?? { dev: session?.dev_origin ?? null }), [session]);

  if (over !== null) return <Over devOrigin={over.dev} />;
  if (failure !== null) {
    return (
      <div class="win over">
        <p class="ended" role="alert">
          {failure}
        </p>
      </div>
    );
  }
  if (session === null || door.current === null) return null;
  return <Open session={session} door={door.current} ended={ended} />;
}
