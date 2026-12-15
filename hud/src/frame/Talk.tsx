import type { RefObject } from "preact";
import { useCallback, useContext, useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { ApiError, change, read } from "../api";
import type { Conversation, Crumb, Frame, Id, Offer, PlaceAt, ProductsPage, Said, SayBody, SayRow, Spent, TakenBack, ThingLink } from "../api";
import { hearChanges, hearLive, hearRuns } from "../live";
import { NewProduct, BringIn } from "../parts/bring";
import { Say } from "../parts/says";
import { questionPreview } from "../parts/question";
import { sourceHref } from "../parts/sourceData";
import { Sources } from "../parts/Sources";
import type { SayActs } from "../parts/says";
import { agentActivity, agentRunsHref, go, pageUnder, productTab, reviewingRuns, withLine } from "../router";
import type { Route } from "../router";
import { tellWordsAt, useOpenRow } from "./about";
import type { OpenRow } from "./about";
import { thingHref } from "./crumbs";
import { crumbLine, lineShort, variationInView } from "./page";
import { SPEECH_NOTICE, useSpeech } from "./speak";
import { budgetHref } from "../parts/Budget";
import { DeliveryContext, ProfileEditor, useFileDrop, useSourceDropHold } from "./Drafts";
import { HomeConversation, useLegacyConversation } from "./HomeConversation";
import { HomeRuns } from "./HomeRuns";
import { Grip, useFresh } from "./TalkEdge";
import type { Edge, Waits } from "./TalkEdge";

const KIND: Record<Crumb["stop"], string> = {
  products: "every Product",
  product: "the Product",
  outcome: "the Outcome",
  release: "the Release",
  feature: "the Feature",
  task: "the Task",
};

/** One line of "About": a level his words can be about. */
export interface Level {
  key: string;
  /** The Product his words are kept with. */
  product: string;
  /** What `say` is given as `about`. */
  about: Id;
  label: string;
  kind: string;
  /** The thing's name, under its number. */
  name: string | null;
  /** Said after the kind when he picks it, where the level is wider than one Product. */
  note: string | null;
}

/** The commands whose `change` event means the conversation moved. */
const SPOKEN = new Set(["say", "reply", "stand", "standing", "take back"]);
const PAGE = 30;

function numberOf(id: Id): number {
  return Number(id.split("-")[1]);
}

/** The levels of a path inside a Product, and the one thing of an ask's page after them. */
function levelsOf(frame: Frame | null, path: Crumb[], product: Crumb, ask: Id | null, question: string | null): Level[] {
  const id = product.id ?? "";
  // "About" names the variation only when one is in view: after the thing it is a variation of, and on every level below it.
  const view = variationInView(frame);
  const viewOf = view === null ? null : view.of === null || view.of.kind === "product" ? product.name : view.of.id;
  const viewAt =
    view === null
      ? -1
      : path.findIndex((crumb) => (view.of === null || view.of.kind === "product" ? crumb.stop === "product" : crumb.stop === view.of.kind && crumb.id === view.of.id));
  const levels: Level[] = path.map((crumb, i) => ({
    key: crumb.href,
    product: id,
    about: crumb.stop === "products" || crumb.stop === "product" ? id : (crumb.id ?? id),
    label:
      (crumb.stop === "products" ? "All Products" : crumb.stop === "product" ? crumb.name : (crumb.id ?? crumb.name)) +
      (crumbLine(frame, crumb) !== null ? " · " + crumbLine(frame, crumb) : ""),
    kind: KIND[crumb.stop] + (view !== null && viewAt >= 0 && i > viewAt ? " · in " + viewOf + " " + lineShort(view) : ""),
    name: crumb.stop === "products" || crumb.stop === "product" ? null : crumb.name,
    note: crumb.stop === "products" ? "chat kept with " + product.name : null,
  }));
  if (ask !== null) {
    const own = path[path.length - 1];
    levels.push({
      key: "ask:" + ask,
      product: id,
      about: own?.stop === "products" ? id : (own?.id ?? id),
      label: question ? questionPreview(question, 64) : ask,
      kind: "this one thing",
      name: question !== null ? ask : null,
      note: null,
    });
  }
  return levels;
}

const ROW_KIND: Record<string, string> = { OUT: "the Outcome", REL: "the Release", FEA: "the Feature", TSK: "the Task" };

/** The row he has open on Configure, as a level: it is selected for him while it is open. */
function rowLevel(product: Crumb, row: OpenRow): Level {
  return {
    key: "row:" + row.id,
    product: product.id ?? "",
    about: row.id,
    label: row.id,
    kind: ROW_KIND[row.id.split("-")[0] ?? ""] ?? "this row",
    name: row.name,
    note: "the row you opened",
  };
}

/**
 * "About": the level his words are about. It is filled from his path, the stop he is at is selected for him,
 * and he can pick another; it selects again when he moves. At the glance it lists his Products.
 */
export function About(props: { levels: Level[]; at: number; own: number; none: string; cap: string; pick(key: string | null): void; opened(): void }) {
  const [open, setOpen] = useState(false);
  const level = props.levels[props.at];
  return (
    <div class={open ? "lvc open" : "lvc"}>
      <button
        class="lvb"
        type="button"
        aria-haspopup="listbox"
        aria-expanded={open}
        title="The level your words are about. Selected for you; open it to pick another."
        onClick={() => {
          if (!open) props.opened();
          setOpen(!open);
        }}
      >
        <span class="l1">
          <em>About</em>
          <b>{level ? level.label : "Products"}</b>
        </span>
        <span class="l2">
          {level ? level.kind + " · " + (props.at === props.own ? "selected for you" : "picked by you") + (level.note !== null ? ", " + level.note : "") : props.none}
        </span>
        <i>&#9662;</i>
      </button>
      <div class="lvm" role="listbox">
        <div class="cap">{props.cap}</div>
        {props.own === -1 && (
          <button
            type="button"
            role="option"
            aria-selected={props.at === -1}
            onClick={() => {
              props.pick(null);
              setOpen(false);
            }}
          >
            Products
          </button>
        )}
        {props.levels.map((entry, i) => (
          <button
            key={entry.key}
            type="button"
            role="option"
            aria-selected={i === props.at}
            class={i === props.at ? "on" : undefined}
            onClick={() => {
              props.pick(i === props.own ? null : entry.key);
              setOpen(false);
            }}
          >
            <b>{entry.label}</b>
            <em>{entry.kind}</em>
            {entry.name !== null && <span class="au">{entry.name}</span>}
          </button>
        ))}
      </div>
    </div>
  );
}

/** The Product's own budget as a frame's banner gave it, with the Product's name. */
interface OwnCap {
  name: string;
  room_cents: number;
  nearest: boolean;
}

function ownCapOf(banner: Frame["banner"] | null | undefined): OwnCap | null {
  const cap = banner?.product_cap ?? null;
  return banner && cap !== null ? { name: banner.product.name, room_cents: cap.room_cents, nearest: cap.nearest } : null;
}

interface Kept {
  key: string;
  /** Oldest first. */
  says: SayRow[];
  more: boolean;
  about: ThingLink | null;
  /** The budget nearest its end in the Product the conversation is of, as its read's frame gave it. */
  cap: Spent["nearest_cap"];
  /** The Product's own budget, by the same frame, with the Product's name; null: it has none of its own. */
  own: OwnCap | null;
  /** The Product's work is halted, by the same frame: a turn on his words is not started then. */
  halted: boolean;
}

/** Rows already held, with the rows of a newer answer put over and among them, oldest first. */
function merged(held: SayRow[], fresh: SayRow[]): SayRow[] {
  const byId = new Map(held.map((say) => [say.id, say]));
  for (const say of fresh) byId.set(say.id, say);
  return [...byId.values()].sort((a, b) => numberOf(a.id) - numberOf(b.id));
}

function wordsOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** A Release's page under a Product's address, the line in view kept ("/p/lantern?v=4" and "REL-2" give "/p/lantern/r/REL-2?v=4"). */
function releaseHref(productHref: string, release: string): string {
  const v = new URLSearchParams(productHref.split("?")[1] ?? "").get("v");
  const href = productHref.split("?")[0] + "/r/" + encodeURIComponent(release);
  return v !== null && /^[0-9]+$/.test(v) ? withLine(href, { v: Number(v) }) : href;
}

/** The most a file given with words may hold, as the kernel has it. */
export const FILE_MOST = 200000;

/** Read the file he picked as text. One that is not text, is empty or is too long is refused here, in a sentence, and nothing is sent. */
export async function takeFile(
  picked: { name: string; text(): Promise<string> },
  keep: (file: { name: string; text: string }) => void,
  refuse: (words: string) => void,
): Promise<void> {
  const text = await picked.text();
  if (text.includes("\u0000") || text.includes("\ufffd")) return refuse(picked.name + " is not a text file. A file given with your words is text; nothing was taken.");
  if (text.length === 0) return refuse(picked.name + " is empty; nothing was taken.");
  if (text.length > FILE_MOST)
    return refuse(picked.name + " is longer than " + FILE_MOST.toLocaleString("en-US") + " characters, the most a file given with words may hold; nothing was taken.");
  if (picked.name.length > 120) return refuse("The file's name is longer than 120 characters; nothing was taken.");
  keep({ name: picked.name, text });
}

/** Keep a Task's parent and the current variation when dropping onto the record itself. */
function sourceAddress(route: Route | null | undefined, product?: { id: string; href: string }, thing?: string | null) {
  if (!product) return sourceHref("/", "add");
  const base = withLine(product.href, { v: route?.line });
  if (!thing || thing === product.id) return sourceHref(productTab(base, "sources"), "add");
  const address = route?.thing === thing && ["outcome", "feature", "release", "task"].includes(route.name)
    ? route.address : thingHref(base, thing);
  return address ? sourceHref(address, "add") : null;
}

/**
 * The right rail, "Provost Agent". It holds its place at every page: the conversation about what is in view,
 * "About" with the level chosen for him, and the box his words are sent from, kept word for word.
 * Its width and fold are the frame's (`edge`, on `aside`); what waits while it is folded is told up (`waits`),
 * for the toggle in the top bar to say.
 */
export function Talk(props: { frame: Frame | null; portfolio?: ProductsPage; again?: () => void; route?: Route | null; edge: Edge; aside: RefObject<HTMLElement | null>; waits?: (waits: Waits) => void }) {
  const frame = props.frame;
  // On Configure his words are about the Product, or about the row he has open there: not about the stop he came from.
  const configuring = props.route?.name === "configure";
  const review = reviewingRuns(props.route);
  const run = props.route?.name === "run" ? props.route.thing : null;
  const focus = useContext(DeliveryContext)?.focus;
  const delivery = focus && props.route?.name === "product" && props.route.product === focus.product ? focus : null;
  const row = useOpenRow();
  const whole = frame?.path ?? [];
  const productAt = whole.findIndex((crumb) => crumb.stop === "product");
  const path = (configuring || delivery || review || run) && productAt >= 0 ? whole.slice(0, productAt + 1) : whole;
  const zone = frame?.zone ?? "UTC";
  const own = path[path.length - 1] ?? null;
  const product = path.find((crumb) => crumb.stop === "product") ?? null;
  const profiles = useContext(ProfileEditor);
  const editor = props.route?.name === "agents" || props.route?.name === "profile-runs" ? profiles : null;
  const glance = frame !== null && product === null && !editor;
  const routeThing = props.route?.thing ?? null;
  const ask = product !== null && routeThing !== null && /^ASK-\d+$/.test(routeThing) ? routeThing : null;
  const line = props.route?.line ?? null;
  const where = (props.route?.address ?? "") + "|" + (own?.href ?? "") + "|" + (ask ?? "") + "|" + (configuring ? "configure:" + (row?.id ?? "") : "");

  const [productWords, setProductWords] = useState("");
  const [profileWords, setProfileWords] = useState("");
  const [homeWords, setHomeWords] = useState("");
  // Keep a planning attachment out of a selected Product's permanent conversation.
  const [productFile, setProductFile] = useState<{ name: string; text: string } | null>(null);
  const [homeFile, setHomeFile] = useState<{ name: string; text: string } | null>(null);
  const [sending, setSending] = useState(false);
  const flying = useRef(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  // His pick in About holds for the place it was made at; when he moves, the stop he is at is selected again.
  const [pick, setPick] = useState<{ where: string; key: string } | null>(null);
  const picked = pick !== null && pick.where === where ? pick.key : null;
  const [draft, setDraft] = useState<string | null>(null);
  const [bringing, setBringing] = useState(false);
  const [mine, setMine] = useState<ProductsPage | null>(null);
  // Use the same live read for both creation forms, including profile removals in another tab.
  const portfolio = props.portfolio ?? mine;
  const [kept, setKept] = useState<Kept | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [earlier, setEarlier] = useState(false);

  /** At the glance and on the pages of no one Product: his Products, from the glance's read. */
  const readMine = useCallback(async (): Promise<void> => {
    try {
      const place = await read<PlaceAt<"products">>("place");
      setMine(place.page);
      setFailure(null);
    } catch (error) {
      if (!(error instanceof ApiError && error.code === "not_signed_in")) setFailure(wordsOf(error));
    }
  }, []);
  useEffect(() => {
    if (glance && !props.portfolio) void readMine();
    else setMine(null);
  }, [glance, where, readMine, !!props.portfolio]);

  const question = kept !== null && kept.about !== null && kept.about.kind === "ask" ? kept.about.name : null;
  const levels: Level[] =
    product !== null
      ? [...levelsOf(frame, path, product, ask, question), ...(configuring && row !== null ? [rowLevel(product, row)] : [])]
      : (portfolio?.products ?? []).map((row) => ({ key: row.id, product: row.id, about: row.id, label: row.name, kind: "the Product", name: null, note: null }));
  if (product?.id && (review || delivery || run)) {
    const target = delivery?.selected;
    levels.push({
      key: run ?? (review ? "repeated" : "delivery"),
      product: product.id, about: product.id, name: null, note: null,
      label: product.name + " · " + (run ?? (review ? "Repeated work" : "Delivery")),
      kind: run ? "the Run" : review ? "Runs without progress" : target ? target.name || "New destination" : "Production destinations",
    });
  }
  const ownAt = product !== null ? levels.length - 1 : -1;
  const pickedAt = picked !== null ? levels.findIndex((level) => level.key === picked) : -1;
  const at = pickedAt >= 0 ? pickedAt : ownAt;
  const level = levels[at] ?? null;
  const scope = editor ? "profiles" : glance && !level ? "products" : null;
  const saved = frame?.home_runs ? scope : null;
  const home = useLegacyConversation(saved ? null : scope);
  const history = useContext(HomeRuns)!;
  const homeMark = saved ? [history.turns.at(-1)?.run, ...history.turns.filter(turn => turn.ended_ms == null).map(turn => turn.run + turn.state)].join(" ") : home.pending;
  const file = scope ? homeFile : productFile;
  const setFile = scope ? setHomeFile : setProductFile;
  const words = editor ? profileWords : scope ? homeWords : productWords;
  const setWords = editor ? setProfileWords : scope ? setHomeWords : setProductWords;

  // The rail marks the stop he picked "your words", where it is a stop of his path other than the one he stands at.
  const pickedStop = product !== null && pickedAt >= 0 && pickedAt !== ownAt && pickedAt < path.length && path[pickedAt]!.href !== own?.href ? path[pickedAt]!.stop : null;
  useEffect(() => {
    tellWordsAt(pickedStop !== null ? { stop: pickedStop, back: () => setPick(null) } : null);
    return () => tellWordsAt(null);
  }, [pickedStop, where]);

  // The conversation in view: the stop's own, an ask's with its row open, the whole Product's at the Product.
  const of = editor ? null : product?.id ?? level?.product ?? null;
  const thing = product !== null && own !== null && own.stop !== "product" && own.stop !== "products" ? own.id : null;
  const key = of === null ? "" : [of, thing ?? "", ask ?? "", line ?? ""].join("|");
  const view = useRef({ key, of, thing, ask, line });
  view.current = { key, of, thing, ask, line };
  const asked = useRef(0);
  const says = kept !== null && kept.key === key ? kept.says : null;
  const waitsOn = useRef(new Set<string>());
  waitsOn.current = new Set((says ?? []).filter((say) => say.turn.run !== null && (say.turn.state === "waiting" || say.turn.state === "working")).map((say) => say.turn.run!));

  const readNow = useCallback(async (before: number | null = null): Promise<void> => {
    const now = view.current;
    if (now.of === null) return;
    // Reading older messages must never cancel an in-flight reply.
    const turn = before === null ? ++asked.current : null;
    const superseded = () => now.key !== view.current.key || (turn !== null && turn !== asked.current);
    try {
      const answer = await read<Conversation>("conversation", { product: now.of, thing: now.thing, ask: now.ask, line: now.line, before, limit: PAGE });
      if (superseded()) return;
      setKept((held) => {
        const cap = answer.frame?.banner?.spent.nearest_cap ?? null;
        const halted = answer.frame?.banner?.product.halted ?? false;
        const own = ownCapOf(answer.frame?.banner);
        if (held === null || held.key !== now.key) return { key: now.key, says: answer.says, more: answer.more, about: answer.about, cap, own, halted };
        // A newer answer is put over what is held; only the read of an earlier page says whether more lies before.
        return { key: now.key, says: merged(held.says, answer.says), more: before !== null ? answer.more : held.more, about: answer.about, cap, own, halted };
      });
      setFailure(null);
    } catch (error) {
      if (superseded()) return;
      if (!(error instanceof ApiError && error.code === "not_signed_in")) setFailure(wordsOf(error));
    }
  }, []);

  const edge = props.edge;
  const folded = edge.folded;
  // Before a Product is selected, intake and review belong to the Agent panel.
  const sourceRoute = props.route?.name === "products" && new URLSearchParams(props.route.address.split("?")[1]).get("sources")
    ? props.route : null;
  const wasInSources = useRef(false);
  useLayoutEffect(() => {
    if (sourceRoute && folded) edge.fold(false);
    if (!sourceRoute && wasInSources.current && props.route?.product && edge.window <= 960) edge.fold(true);
    wasInSources.current = !!sourceRoute;
  }, [sourceRoute?.address]);
  // On narrow screens the panel covers the destination of its own links.
  useLayoutEffect(() => {
    if (agentActivity(props.route?.name) && !folded && edge.window <= 960) edge.fold(true);
  }, [props.route?.address]);
  const wasFolded = useRef(folded);
  useLayoutEffect(() => {
    setFailure(null);
    setRefusal(null);
  }, [key, props.route?.address]);
  useEffect(() => {
    if (key !== "") void readNow();
  }, [key, props.route?.address, readNow]);

  // The same conversation can stay mounted across screens and while the panel is hidden.
  useEffect(() => {
    if (wasFolded.current && !folded && key !== "") void readNow();
    wasFolded.current = folded;
  }, [folded, key, readNow]);

  // It stays current from the stream: his words and Provost's replies as they are written, a turn as it moves.
  useEffect(() => {
    const changes = hearChanges((event) => {
      if (event.product === view.current.of && SPOKEN.has(event.command)) void readNow();
    });
    const runs = hearRuns((event) => {
      if (event.moved && event.product === view.current.of && waitsOn.current.has(event.run)) void readNow();
    });
    let was: boolean | null = null;
    const live = hearLive((on) => {
      if (on && was === false) void readNow();
      was = on;
    });
    return () => {
      changes();
      runs();
      live();
    };
  }, [readNow]);

  // The newest words stay in sight.
  const conv = useRef<HTMLDivElement>(null);
  const newest = says !== null && says.length > 0 ? says[says.length - 1]! : null;
  const mark = newest === null ? "" : [key, newest.id, newest.replies.length, newest.turn.state, newest.taken_back_ms ?? ""].join("|");
  // Folded away, the rail stays drawn: his words in the box and the conversation are as he left them when it comes back.
  useLayoutEffect(() => {
    if (conv.current !== null) conv.current.scrollTop = conv.current.scrollHeight;
  }, [mark, folded, scope, home.turns.length, homeMark, !!sourceRoute]);
  // What arrives while it is folded is said on the toggle that brings it back.
  const replies = saved ? history.loading ? null : history.turns.filter(row => row.ended_ms != null).map(row => saved + row.run)
    : says === null || of === null ? null : says.flatMap((say) => say.replies.map((reply) => of + " " + reply.id));
  const fresh = useFresh(folded, saved ?? key, replies);
  const answering = (!!saved && history.pending) || !!home.pending || (says ?? []).some((say) => say.taken_back_ms === null && (say.turn.state === "waiting" || say.turn.state === "working"));
  const tell = props.waits;
  useEffect(() => {
    tell?.({ fresh, answering });
  }, [tell, fresh, answering]);

  // A spent budget stops the agents' work and not a turn on his words: he is told so here, once, while it is spent.
  const cap = product !== null ? (frame?.banner?.spent.nearest_cap ?? null) : kept !== null && kept.key === key ? kept.cap : null;
  const ownCap = product !== null ? ownCapOf(frame?.banner) : kept !== null && kept.key === key ? kept.own : null;
  // It is raised where the kernel's own words send him: "Budget and dates", on the Release's page; or, where the
  // budget reached is the Product's own (the nearer of the two), "Budget", on the Product's page.
  const productHref = of !== null ? (product?.href ?? "/p/" + encodeURIComponent(of)) : "";
  const spent =
    of !== null && ownCap !== null && ownCap.nearest && ownCap.room_cents <= 0
      ? { release: ownCap.name, own: true, href: budgetHref(productHref) }
      : of !== null && cap !== null && cap.room_cents <= 0
        ? { release: cap.release, own: false, href: budgetHref(releaseHref(productHref, cap.release)) }
        : null;
  // Under a halt a turn is not started either, so the line does not say that Provost answers.
  const halted = product !== null ? (frame?.banner?.product.halted ?? false) : kept !== null && kept.key === key && kept.halted;

  const composer = useRef<HTMLTextAreaElement>(null);
  const wordsNow = useRef(words);
  wordsNow.current = words;
  const speech = useSpeech(() => wordsNow.current, setWords);
  useSourceDropHold(speech.listening);

  // The Agent follows About. The rest of the browser follows the record on screen.
  const selected = glance && level ? portfolio?.products.find(row => row.id === level.product) : undefined;
  const locked = !frame || frame.banner?.record.read_only;
  const shown = props.route && ["outcome", "feature", "release", "task"].includes(props.route.name)
    ? props.route.thing : configuring ? row?.id : null;
  const page = locked ? null : sourceAddress(props.route, frame.banner?.product, shown);
  const all = product && path[at]?.stop === "products";
  const intake = locked || selected?.banner.record.read_only ? null
    : sourceAddress(props.route, all ? undefined : selected ?? frame.banner?.product, level?.about);
  const accept = useFileDrop();
  useLayoutEffect(() => {
    const files = (event: DragEvent) => {
      const panel = event.target instanceof Element && event.target.closest("#talk");
      const destination = panel ? intake : page;
      accept(event, destination);
    };
    window.addEventListener("dragover", files);
    window.addEventListener("drop", files);
    return () => {
      window.removeEventListener("dragover", files);
      window.removeEventListener("drop", files);
    };
  }, [accept, page, intake]);

  /** Send what the box holds, as it is. */
  async function send(text: string): Promise<void> {
    if (flying.current || editor?.busy || text.trim() === "") return;
    // The mic left on would bring the words just sent back into the box at the next word heard.
    speech.end();
    setWords(text);
    if (saved) {
      // Wait only for the local receipt. The Agent runs independently of this form.
      flying.current = true;
      setSending(true);
      setRefusal(null);
      try {
        await history.send(text, editor?.draft ?? null, editor ? null : file);
        if (!editor) setFile(null);
        setWords("");
      } catch (error) {
        setRefusal(wordsOf(error));
      } finally {
        flying.current = false;
        setSending(false);
      }
      return;
    }
    if (scope) {
      flying.current = true;
      setSending(true);
      editor?.setBusy(true);
      setRefusal(null);
      try {
        const profile = await home.send(text, editor?.draft ?? null, editor ? null : file);
        if (profile && editor) {
          // Preserve the selected form. From the list the owner can request an edit by name.
          editor.setDraft({ id: editor.draft ? editor.draft.id : profile.id, name: profile.name, command: profile.command });
        }
        if (!editor) setFile(null);
        setWords("");
      } catch (error) {
        setRefusal(wordsOf(error));
      } finally {
        flying.current = false;
        editor?.setBusy(false);
        setSending(false);
      }
      return;
    }
    if (level === null) return;
    const body: SayBody = { product: level.product, text, about: level.about, at: product !== null && own !== null && own.id !== null ? own.id : level.product };
    if (at === ownAt && delivery) body.delivery = delivery.selected ?? {};
    if (at === ownAt && review) body.thrashing = true;
    if (at === ownAt && run) body.view_run = run;
    if (line !== null) body.line = line;
    if (ask !== null) body.ask = ask;
    if (file !== null) {
      body.file_name = file.name;
      body.file_text = file.text;
    }
    flying.current = true;
    setSending(true);
    setRefusal(null);
    try {
      const said = await change<Said>("say", body);
      setWords("");
      setFile(null);
      const sentFor = view.current.key;
      setKept((held) => (held !== null && held.key === sentFor ? { ...held, says: merged(held.says, [said.thing]) } : held));
      void readNow();
    } catch (error) {
      // A refusal leaves his words in the box.
      if (!(error instanceof ApiError && error.code === "not_signed_in")) setRefusal(wordsOf(error));
    } finally {
      flying.current = false;
      setSending(false);
    }
  }

  const acts: SayActs = {
    async takeBack(say: SayRow): Promise<TakenBack> {
      const result = await change<TakenBack>("take/back", { product: view.current.of, say: say.id });
      const tookFor = view.current.key;
      setKept((held) => (held !== null && held.key === tookFor ? { ...held, says: merged(held.says, [result.thing]) } : held));
      return result;
    },
    async press(offer: Offer): Promise<void> {
      await change<unknown>(offer.command.trim().split(/\s+/).join("/"), offer.input);
      void readNow();
    },
  };

  async function loadEarlier(): Promise<void> {
    const oldest = says?.[0];
    if (oldest === undefined || earlier) return;
    setEarlier(true);
    try {
      await readNow(numberOf(oldest.id));
    } finally {
      setEarlier(false);
    }
  }

  const subject = ask !== null ? "this one thing" : own !== null && product !== null ? (own.stop === "product" ? own.name : (own.id ?? own.name)) : (level?.label ?? "");
  const suggestions = at === ownAt && run ? ["What did this Run do?", "What’s left to do?"]
    : at === ownAt && review ? ["Why is this repeating?", "What would help?"]
    : at === ownAt && delivery ? ["What’s running in Production?", "How do we check its health?"]
    : [ask ? "What decision do you need from me?" : "What changed?", "What’s still unfinished?"];
  const lines = Math.min(12, words.split("\n").length);
  const Creation = bringing ? BringIn : NewProduct;
  return (
    <aside id="talk" class={folded ? "folded" : undefined} aria-label="Provost Agent" ref={props.aside}>
      <Grip edge={edge} />
      <div id="talk-body" hidden={folded}>
        <div class="t-h">
          <b>Provost Agent</b>
          {saved && !sourceRoute && <a class="go" href={agentRunsHref(saved)}>Runs</a>}
        </div>
        {sourceRoute && frame && portfolio ? (
          <Sources data={{ stop: "products", frame, page: portfolio }} route={sourceRoute} again={props.again ?? readMine} />
        ) : <>
        <div class="t-c" id="conv" ref={conv}>
          {!editor && failure !== null && (
            <p class="err" role="alert">
              {failure}{" "}
              <button class="go" type="button" onClick={() => void (key !== "" ? readNow() : readMine())}>
                Read it again
              </button>
            </p>
          )}
          {scope ? (
            <>
              {saved && history.error}
              {saved && history.older && <p class="earlier">{history.older}</p>}
              {saved && history.loading ? <p class="hint">Reading…</p> :
                <HomeConversation scope={scope} turns={saved ? history.turns : home.turns} pending={home.pending}
                  review={({ words, bring }) => { setDraft(words); setBringing(bring); }}
                  reviewProfile={editor && !editor.busy && (saved || (editor.draft && edge.window <= 960)) ? (profile, selection) => {
                    const active = editor.draft;
                    if (profile && active && (active.id !== (selection?.id ?? undefined) ||
                        active.name !== selection?.name || active.command !== selection?.command)) {
                      setRefusal("Save or cancel your current profile edits before reviewing this draft.");
                      return;
                    }
                    setRefusal(null);
                    if (profile) editor.setDraft(profile);
                    if (props.route?.name === "profile-runs") go("/agents");
                    if (edge.window <= 960) edge.fold(true);
                  } : undefined}
                />}
            </>
          ) : frame === null || key === "" ? null : says === null ? (
            failure === null && <p class="hint">Reading&hellip;</p>
          ) : says.length === 0 ? (
            <div class="hint">
              {at === ownAt && review ? "Ask what happened in these Runs or describe what should change."
                : at === ownAt && delivery ? "Ask about delivery or tell Provost which destination to add or change. Leave out secrets."
                : <>Ask about {subject} or describe what you want changed.</>}
              {!words && !sending && (
                <div class="suggestions">
                  {suggestions.map((prompt) => (
                    <button
                      key={prompt}
                      class="btn sm"
                      type="button"
                      onClick={() => {
                        setWords(prompt);
                        composer.current?.focus();
                      }}
                    >
                      {prompt}
                    </button>
                  ))}
                </div>
              )}
            </div>
          ) : (
            <>
              {kept !== null && kept.more && (
                <p class="earlier">
                  <button class="go" type="button" disabled={earlier} onClick={() => void loadEarlier()}>
                    Earlier
                  </button>
                </p>
              )}
              {says.map((say) => (
                <Say
                  key={say.id}
                  say={say}
                  zone={zone}
                  inAsk={ask !== null}
                  acts={acts}
                  history={of !== null ? pageUnder(product?.href ?? "/p/" + encodeURIComponent(of), "history") : null}
                />
              ))}
            </>
          )}
        </div>
        {glance && draft !== null ? (
          <div class="agentCreation">
            <div class="tools">
              {["New Product", "Bring in a Product"].map((label, index) => (
                <button class="btn" type="button" aria-pressed={bringing === !!index} onClick={() => setBringing(!!index)}>
                  {label}
                </button>
              ))}
            </div>
            <Creation
              draft={draft}
              onDraft={setDraft}
              profiles={portfolio ? portfolio.profiles : null}
              again={() => void readMine()}
              close={() => setDraft(null)}
              made={(made, paused) => {
                setDraft(null);
                setWords("");
                setFile(null);
                void readMine();
                go(made.product.href + (paused || made.restored || made.bring === null ? "" : "/brought"));
              }}
            />
          </div>
        ) : (
          <div class="t-f">
            {spent !== null && (
              <p class="fine said spent" role="status">
                The budget of {spent.release} is spent.{" "}
                {halted
                  ? "Work is also stopped. Choose Start on Overview to get a reply."
                  : "The agents' work has stopped; Provost still answers you here, and what each answer costs is counted."}{" "}
                Raise {halted ? "the budget" : "it"} on the {spent.own ? "Product's" : "Release's"} page, under{" "}
                <a class="go" href={spent.href}>
                  {spent.own ? "Budget" : "Budget and dates"}
                </a>
                .
              </p>
            )}
            {editor ? (
              <div class="lvc">
                <div class="lvb profileContext">
                  <span class="l1"><em>About</em><b>Agent profiles</b></span>
                  <span class="l2">{editor.draft ? editor.draft.name || "New profile" : "All profiles"} · selected for you</span>
                </div>
              </div>
            ) : (
              <About
                levels={levels}
                at={at}
                own={ownAt}
                none={glance ? "All Products · selected for you" : ""}
                cap="Your words are about"
                pick={(to) => {
                  setPick(to !== null ? { where, key: to } : null);
                  setRefusal(null);
                }}
                opened={() => {
                  if (glance && !props.portfolio) void readMine();
                }}
              />
            )}
            <div class="sayrow">
              {speech.there && (
                <button
                  class={speech.listening ? "mic on" : "mic"}
                  type="button"
                  aria-pressed={speech.listening}
                  aria-label={speech.listening ? "Stop listening" : "Speak"}
                  title={
                    speech.listening
                      ? "Listening. Press to stop; your words stay in the box for you to send."
                      : "Speak instead of typing: press, say it, press again. Your words fill the box for you to send."
                  }
                  disabled={sending}
                  onClick={() => speech.press()}
                >
                  <svg viewBox="0 0 16 16">
                    <rect x="5.5" y="1.5" width="5" height="8" rx="2.5" />
                    <path d="M3 7.5a5 5 0 0 0 10 0M8 12.5v2" />
                  </svg>
                </button>
              )}
              <textarea
                ref={composer}
                rows={lines}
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
              <button class="mic send" type="button" aria-label="Send" disabled={sending || editor?.busy || !frame || !words.trim()} onClick={() => void send(words)}>
                ↑
              </button>
            </div>
            {scope && <p class="fine said">Requests can use your default agent’s subscription or API credits.{!saved && " This server keeps chat in this tab only."}</p>}
            {!editor && frame && (
              <p class="fine said givefile">
                {file === null ? (
                  <label class="go" title={scope ? "A text file for this request. It is sent with your words." : "A text file kept with your words and sent when you send them."}>
                    Give a file with your words
                    <input
                      type="file"
                      aria-label="A text file to give with your words"
                      hidden
                      onChange={(event) => {
                        const picked = event.currentTarget.files?.[0] ?? null;
                        event.currentTarget.value = "";
                        if (picked !== null) void takeFile(picked, setFile, setRefusal);
                      }}
                    />
                  </label>
                ) : (
                  <>
                    With the file <b>{file.name}</b> ({file.text.length.toLocaleString("en-US")} characters); it goes when you send your words.{" "}
                    <button class="go" type="button" onClick={() => setFile(null)}>
                      Leave it out
                    </button>
                  </>
                )}
                {intake && <> · <a class="go" href={intake} onClick={() => {
                  if (edge.window <= 960 && intake !== sourceHref("/", "add")) edge.fold(true);
                  document.querySelector<HTMLTextAreaElement>(".srcComposer textarea")?.focus();
                }}>Add Sources</a></>}
              </p>
            )}
            {speech.asking && (
              <p class="fine said speech" role="status">
                {SPEECH_NOTICE}{" "}
                <button class="go" type="button" onClick={() => speech.agree()}>
                  Start listening
                </button>{" "}
                <button class="go" type="button" onClick={() => speech.notNow()}>
                  Not now
                </button>
              </p>
            )}
            {speech.listening && (
              <p class="fine said speech" role="status">
                Listening. Chrome sends the sound to Google to be turned into words. Press the mic to stop.
              </p>
            )}
            {speech.refusal !== null && (
              <p class="err said" role="alert">
                {speech.refusal}
              </p>
            )}
            {refusal !== null && (
              <p class="err said" role="alert">
                {refusal}
              </p>
            )}
          </div>
        )}
        </>}
      </div>
    </aside>
  );
}
