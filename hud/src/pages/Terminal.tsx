// His own session: the Product's real coding agent, held by the kernel's runner in a pseudo-terminal and drawn here
// by xterm.js. The page keeps nothing: the screen comes from the kernel at every connection, so a reload or
// another browser at this address finds the same session. What he types goes to the session and nowhere else.

import "./detailPages.css";
import { useEffect, useRef, useState } from "preact/hooks";
import { ApiError, change, read } from "../api";
import type { RunHow, RunRead, RunRow, TerminalTop } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { EndButton, FailureLine, failureOf, openTerminal, openedAt } from "../parts/OpenClaude";
import type { Failure } from "../parts/OpenClaude";
import { startKeys } from "../terminal/keys";
import type { Typed } from "../terminal/keys";
import { screens } from "../terminal/screen";
import { startStream, terminalAddress } from "../terminal/stream";

/** How long his window must hold still before its new size is sent. */
const RESIZE_MS = 150;
/** The room kept under the terminal for the line below it and the column's own edge. */
const UNDER = 50;
const LEAST_HEIGHT = 220;
const TITLE_MOST = 120;

/** How a session ended, with its tool named (`tool`: "Claude Code", "Codex"). */
export const endedWords = (how: RunHow, tool: string, atItsLimit = false): string => (how === "not_signed_in" && atItsLimit ? tool + " said the limit of your plan's use is reached." : ENDED[how].replace("%", tool));

const ENDED: Record<RunHow, string> = {
  halted: "You ended it.",
  idle: "It was closed after sitting idle.",
  closed: "% was closed.",
  crashed: "% crashed.",
  would_not_start: "% would not start.",
  machine_lost: "Its machine was lost.",
  not_signed_in: "% is not signed in on this machine.",
  finished: "It ended.",
  parked: "It ended.",
  said_nothing: "It ended.",
  turn: "It ended.",
  dollar_cap: "It ended.",
  time_cap: "It ended.",
  stalled: "It ended.",
};

/** The line above the screen, in plain words, from what the kernel says of the session. */
export function TopLine(props: { top: TerminalTop | null; product: string }) {
  const top = props.top;
  const runHref = (id: string) => "/p/" + encodeURIComponent(props.product) + "/run/" + encodeURIComponent(id);
  return (
    <p class="termtop">
      {top !== null && (
        <>
          <span class="where">
            In <code>{top.working_copy}</code>, line {top.line}, branch <code>{top.branch}</code>.
          </span>{" "}
          {top.of_run !== null && (
            <span class="of">
              This is the session of{" "}
              <a class="go" href={runHref(top.of_run)}>
                {top.of_run}
              </a>
              .{" "}
            </span>
          )}
          {top.runs_at_work.length > 0 && (
            <b class="atwork">
              A run is at work here:{" "}
              {top.runs_at_work.map((id, i) => (
                <>
                  {i > 0 && ", "}
                  <a key={id} class="go" href={runHref(id)}>
                    {id}
                  </a>
                </>
              ))}
              .{" "}
            </b>
          )}
          {top.pushed_only && <b class="pushed">This is a copy of what that line has pushed. </b>}
          {top.deploy_soon && <b class="deploy">Provost is about to be deployed: this session will end then, and can be opened again. </b>}
        </>
      )}
      <span class="only">What you type here reaches this session only. It is not kept as your words; to make it stand, tell Provost.</span>
      {top !== null && <span class="idle"> Ends after {top.idle_minutes} idle minutes.</span>}
    </p>
  );
}

function View(props: PageProps<RunRead>) {
  const run = props.data.run;
  // An address that names a run of another kind: that run has a page of its own, and no terminal.
  if (run.kind !== "terminal") {
    return (
      <p class="fine notterm">
        {run.id} is not a terminal of yours.{" "}
        <a class="go" href={run.href}>
          Open its page
        </a>
      </p>
    );
  }
  return <Session {...props} />;
}

function Session(props: PageProps<RunRead>) {
  const run: RunRow = props.data.run;
  const product = run.product.id;
  const id = run.id;
  const box = useRef<HTMLDivElement>(null);
  const [top, setTop] = useState<TerminalTop | null>(null);
  const [live, setLive] = useState(false);
  const [ended, setEnded] = useState<RunHow | "unknown" | null>(null);
  const [failure, setFailure] = useState<Failure>(null);
  const [endFailure, setEndFailure] = useState<string | null>(null);
  const [title, setTitle] = useState("");
  const again = useRef(props.again);
  again.current = props.again;

  useEffect(() => {
    const element = box.current;
    if (element === null) return;
    setTop(null);
    setLive(false);
    setEnded(null);
    setFailure(null);
    setTitle("");
    let over = false;
    let left = false;

    const screen = screens.make(element);
    const post = (body: Typed) => change<{ ok: true }>("terminal/type", { product, run: id, ...body });

    /** The session is over: nothing more is typed, and the row is read again to learn whether it can be opened again. */
    function finish(how: RunHow | "unknown"): void {
      if (over) {
        if (how !== "unknown") setEnded(how);
        return;
      }
      over = true;
      keys.stop();
      setEnded(how);
      again.current();
    }

    /** Why a call or the stream was refused. True when the session is still there and it is worth trying again. */
    function refusal(error: unknown): boolean {
      if (error instanceof ApiError && (error.code === "not_found" || (error.code === "invalid" && error.detail.reason === "ended"))) {
        finish("unknown");
        return false;
      }
      if (error instanceof ApiError && error.code === "not_signed_in") return false;
      setFailure({ said: "What you typed did not reach the session: " + (error instanceof Error ? error.message : String(error)) });
      return true;
    }

    const keys = startKeys(async (body) => {
      await post(body);
      setFailure(null);
    }, refusal);
    screen.onKeys((bytes) => keys.type(bytes));
    screen.onTitle((said) => setTitle(said.slice(0, TITLE_MOST)));

    /** The terminal fills what is left of the window under it; its size in characters goes to the session. */
    function fill(): void {
      if (element === null) return;
      // The page's column ends where the frame's foot begins; the window's own height is not the frame's on a phone.
      const column = element.closest(".main");
      const floor = column !== null ? column.getBoundingClientRect().bottom : window.innerHeight;
      const room = floor - element.getBoundingClientRect().top - UNDER;
      element.style.height = Math.max(LEAST_HEIGHT, room) + "px";
      const size = screen.fit();
      if (size !== null && !over) keys.size(size.cols, size.rows);
    }

    function open() {
      return startStream({
        open: () => new EventSource(terminalAddress(product, id)),
        screen: (held) => {
          setTop(held.top);
          screen.reset();
          screen.resize(held.cols, held.rows);
          // Its size is sent once the kernel's screen is drawn, so the program draws itself again for this window.
          screen.write(held.bytes, () => {
            if (left) return;
            if (held.ended) finish("unknown");
            else fill();
          });
        },
        out: (bytes) => screen.write(bytes),
        top: setTop,
        end: finish,
        live: setLive,
        // EventSource cannot say why it was refused: an empty call to the session can.
        refused: async () => {
          try {
            await post({});
            return true;
          } catch (error) {
            return refusal(error);
          }
        },
        unreadable: (what) => setFailure({ said: "The kernel sent a " + what + " that could not be read." }),
      });
    }

    let stream: ReturnType<typeof startStream> | null = open();
    screen.focus();

    let settling: ReturnType<typeof setTimeout> | null = null;
    const resized = () => {
      if (settling !== null) clearTimeout(settling);
      settling = setTimeout(fill, RESIZE_MS);
    };
    // A page that is hidden holds no connection (a browser allows only six to one address); shown again,
    // it connects and the kernel's screen draws it afresh.
    const shown = () => {
      if (document.visibilityState === "hidden") {
        stream?.stop();
        stream = null;
        setLive(false);
      } else if (stream === null && !over) {
        stream = open();
      }
    };
    window.addEventListener("resize", resized);
    document.addEventListener("visibilitychange", shown);
    return () => {
      left = true;
      window.removeEventListener("resize", resized);
      document.removeEventListener("visibilitychange", shown);
      if (settling !== null) clearTimeout(settling);
      stream?.stop();
      keys.stop();
      screen.dispose();
    };
  }, [product, id]);

  const how = ended === "unknown" ? (run.end?.how ?? null) : ended;
  // The session's own tool, as its row names it; else the Product's.
  const tool = run.agent?.shown ?? props.data.frame.agent?.shown ?? "Your coding agent";
  return (
    <div class="termpage">
      <div class="hd">
        <div>
          <div class="kind">{tool} &middot; your own session</div>
          <h1>
            <b>{id}</b>
            {openedAt(run)}
          </h1>
        </div>
        {ended === null && (
          <div class="hd-r tools">
            <EndButton row={run} again={props.again} failed={setEndFailure} />
          </div>
        )}
      </div>
      {endFailure !== null && (
        <p class="err" role="alert">
          {endFailure}
        </p>
      )}
      <TopLine top={top} product={product} />
      <div class="termbox" ref={box}></div>
      <p class="termfoot">
        {ended !== null ? (
          <span class="ended" role="status">
            This session has ended. {how !== null ? endedWords(how, tool, run.end?.at_its_limit === true) : ""} Nothing more is typed into it.{" "}
            {run.can.open_session && <Again run={run} />}
          </span>
        ) : (
          <span class={live ? "lv" : "lv off"} role="status">
            {live ? "live" : "not live"}
          </span>
        )}
        {title !== "" && <span class="title">{title}</span>}
        <FailureLine failure={failure} />
      </p>
    </div>
  );
}

/** The same conversation, opened in a new terminal. */
function Again(props: { run: RunRow }) {
  const [failure, setFailure] = useState<Failure>(null);
  return (
    <>
      <button class="btn sm go openagain" type="button" onClick={() => void openTerminal({ product: props.run.product.id, run: props.run.id }).catch((error: unknown) => setFailure(failureOf(error)))}>
        Open it again
      </button>{" "}
      <FailureLine failure={failure} />
    </>
  );
}

export const page: PageDef<RunRead> = {
  // The row and the frame only: a terminal keeps no stream of events.
  read: (route) => read<RunRead>("run", { product: route.product, run: route.thing, limit: 1 }),
  frame: (data) => data.frame,
  View,
};
