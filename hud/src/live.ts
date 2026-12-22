// The live stream: a page changes when a fact changes, without a reload.
// The page gives its own read to do again; this file only decides when.

import type { Since, StreamChange, StreamHello, StreamRecord, StreamRun } from "./api";

/** What is in view, asked afresh at every event. */
export interface LiveView {
  /** The Product in view; null where no one Product is. */
  product: string | null;
  /** True at the glance: a change to any Product is drawn. */
  every: boolean;
  /** True where a Product made or deleted, or a token changed, is drawn (the glance, the tokens page). */
  products: boolean;
  /** True where run rows of the Product in view are drawn: it is read again when a run's state, command in flight or end moves. */
  runs?: boolean;
  /** True where machines are drawn. */
  machines?: boolean;
}

// What the page in view hears beside its own read: each `run` event (a run's page adds the new events of its
// own run in place and reads nothing else), each `change` event (the workspace), and whether the stream is live.
type RunListener = (event: StreamRun) => void;
type ChangeListener = (event: StreamChange) => void;
type LiveListener = (on: boolean) => void;
const productsListeners = new Set<() => void>();
const runListeners = new Set<RunListener>();
const changeListeners = new Set<ChangeListener>();
const liveListeners = new Set<LiveListener>();
let liveNow = true;

/** Installation changes include chat Runs that have no Product yet. */
export function hearProducts(listener: () => void): () => void {
  productsListeners.add(listener);
  return () => void productsListeners.delete(listener);
}

/** Hear every `run` event of the stream. Returns the way to stop hearing. */
export function hearRuns(listener: RunListener): () => void {
  runListeners.add(listener);
  return () => void runListeners.delete(listener);
}

/** Hear every `change` event of the stream, of any Product. Returns the way to stop hearing. */
export function hearChanges(listener: ChangeListener): () => void {
  changeListeners.add(listener);
  return () => void changeListeners.delete(listener);
}

/** Hear whether the stream is live, told at once as it stands. Returns the way to stop hearing. */
export function hearLive(listener: LiveListener): () => void {
  liveListeners.add(listener);
  listener(liveNow);
  return () => void liveListeners.delete(listener);
}

function tellLive(on: boolean): void {
  liveNow = on;
  for (const listener of liveListeners) listener(on);
}

/** The part of EventSource this file uses, so a test can stand in for it. */
export interface Source {
  addEventListener(type: string, listener: (event: MessageEvent) => void): void;
  onopen: ((event: Event) => void) | null;
  onerror: ((event: Event) => void) | null;
  readyState: number;
  close(): void;
}

export interface LiveOptions {
  open: () => Source;
  view: () => LiveView;
  /** Do the page's own read again and draw the answer in place. */
  again: () => void;
  /** GET /api/since for a Product. */
  since: (product: string, after: number) => Promise<Since>;
  /** Told true when the stream is live and false when it has dropped. */
  live: (on: boolean) => void;
}

// A change can arrive before the response to the command that deleted this page.
// Keep the stream running for other views while the caller navigates away or retries.
const leaving = new Set<{ href: string }>();
export function holdPageRefresh() {
  const page = { href: location.href };
  leaving.add(page);
  return () => leaving.delete(page);
}
const SPACING_MS = 250;
const REOPEN_MS = 3000;
const CLOSED = 2;

export interface Live {
  stop(): void;
  /** The page is hidden or left: the stream is closed, so a page nobody looks at holds no connection. */
  rest(): void;
  /** The page is shown again: the stream is opened, and what was missed is caught up with. */
  wake(): void;
}

export function startLive(options: LiveOptions): Live {
  const newest = new Map<string, number>();
  let source: Source | null = null;
  let dropped = false;
  let stopped = false;
  let update: string | undefined;
  let lastRead = Number.NEGATIVE_INFINITY;
  let waiting: ReturnType<typeof setTimeout> | null = null;
  let reopening: ReturnType<typeof setTimeout> | null = null;

  function refresh() {
    for (const page of leaving) if (page.href === location.href) return;
    options.again();
  }

  /** The page's read, at most once every 250 ms. */
  function readAgain(): void {
    if (waiting !== null) return;
    const wait = lastRead + SPACING_MS - Date.now();
    if (wait <= 0) {
      lastRead = Date.now();
      refresh();
      return;
    }
    waiting = setTimeout(() => {
      waiting = null;
      lastRead = Date.now();
      refresh();
    }, wait);
  }

  function setLive(on: boolean): void {
    tellLive(on);
    options.live(on);
  }

  function inView(product: string): boolean {
    const view = options.view();
    return view.every || view.product === product;
  }

  function parsed<T>(event: MessageEvent): T | null {
    try {
      return JSON.parse(String(event.data)) as T;
    } catch {
      // An event that cannot be read may have been a change: treat it as one and read again.
      readAgain();
      return null;
    }
  }

  async function catchUp(hello: StreamHello): Promise<void> {
    const view = options.view();
    const moved = Object.entries(hello.products).filter(([product, n]) => newest.get(product) !== n);
    const gone = [...newest.keys()].filter((product) => !(product in hello.products));
    for (const product of gone) newest.delete(product);
    const held = view.product !== null ? newest.get(view.product) : undefined;
    for (const [product, n] of moved) newest.set(product, n);

    if ((view.every || view.products) && (moved.length > 0 || gone.length > 0)) {
      readAgain();
      return;
    }
    if (view.product === null || !moved.some(([product]) => product === view.product)) return;
    if (held === undefined) {
      readAgain();
      return;
    }
    try {
      const since = await options.since(view.product, held);
      if (since.gap || since.changes.length > 0) readAgain();
    } catch {
      // What was missed could not be learned, so everything is read again; that read reports its own failure.
      readAgain();
    }
  }

  function onHello(event: MessageEvent): void {
    const hello = parsed<StreamHello>(event);
    if (hello === null) return;
    // A newer Provost is ready, and this stream opened after the news of it: the frame is read again, once.
    if (hello.update !== undefined && hello.update !== update) {
      update = hello.update;
      readAgain();
    }
    if (!dropped) {
      for (const [product, n] of Object.entries(hello.products)) newest.set(product, n);
      setLive(true);
      return;
    }
    dropped = false;
    const opened = source;
    void catchUp(hello).then(() => {
      // The tab may have gone away again while we were reading missed changes.
      if (!stopped && !dropped && source === opened) setLive(true);
    });
  }

  function onChange(event: MessageEvent): void {
    const change = parsed<StreamChange>(event);
    if (change === null) return;
    const held = newest.get(change.product);
    if (held === undefined || change.n > held) newest.set(change.product, change.n);
    for (const listener of changeListeners) listener(change);
    if (inView(change.product)) readAgain();
  }

  function onRecord(event: MessageEvent): void {
    const record = parsed<StreamRecord>(event);
    if (record !== null && inView(record.product)) readAgain();
  }

  function onProducts(): void {
    for (const listener of productsListeners) listener();
    if (options.view().products) readAgain();
  }

  function onRun(event: MessageEvent): void {
    const run = parsed<StreamRun>(event);
    if (run === null) return;
    for (const listener of runListeners) listener(run);
    const view = options.view();
    if (run.moved && view.runs === true && view.product === run.product) readAgain();
  }

  function onMachines(): void {
    if (options.view().machines === true) readAgain();
  }

  function open(): void {
    const opened = options.open();
    source = opened;
    opened.addEventListener("hello", (event) => {
      if (!stopped && source === opened) onHello(event);
    });
    opened.addEventListener("change", onChange);
    opened.addEventListener("record", onRecord);
    opened.addEventListener("products", onProducts);
    opened.addEventListener("run", onRun);
    opened.addEventListener("machines", onMachines);
    opened.onerror = () => {
      if (stopped || source !== opened) return;
      dropped = true;
      setLive(false);
      // EventSource connects again by itself unless the kernel refused it outright. Then it is closed for good:
      // the page's read is done again (it sends him to sign in if that is why) and a new stream is opened.
      if (opened.readyState === CLOSED && reopening === null) {
        readAgain();
        reopening = setTimeout(() => {
          reopening = null;
          if (!stopped && source === opened) open();
        }, REOPEN_MS);
      }
    };
  }

  open();

  return {
    stop(): void {
      stopped = true;
      // A new session starts with its own page read, not a reconnect to this one.
      liveNow = true;
      if (waiting !== null) clearTimeout(waiting);
      if (reopening !== null) clearTimeout(reopening);
      source?.close();
    },
    rest(): void {
      if (stopped || source === null) return;
      if (reopening !== null) clearTimeout(reopening);
      reopening = null;
      source.onerror = null;
      source.close();
      source = null;
      // The conversation needs to catch up on the next hello, too. Notify
      // subscribers without showing a connection error for a hidden tab.
      dropped = true;
      tellLive(false);
    },
    wake(): void {
      if (stopped || source !== null) return;
      open();
    },
  };
}
