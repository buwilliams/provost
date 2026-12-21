// Tokens: what an agent signs in with. Each names its Product and its line; he makes them and strikes them.
// A runner's token belongs to a machine and no Product: it is shown as that kind, with a link to Machines, where it is made.
// A token's secret is shown once, in the answer to making it, and is never kept by this page.

import { useContext, useState } from "preact/hooks";
import { ApiError, change, read } from "../api";
import type { PlaceAt, TokenMade, TokenRow, Tokens, TokenStruck } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { InDetailsRail } from "../frame/detailContext";
import { DetailRow } from "../frame/DetailRow";
import { stampOf } from "../format";
import { Section } from "../parts/Section";
import "./figures.css";
import "./sections-c.css";
import { Collection } from "../parts/Collection";
import "./detailPages.css";
import "./installation.css";

const PAGE = "tokens";

interface TokensRead {
  tokens: TokenRow[];
  /** The glance's read: its frame, and the Products a token may be made for. */
  glance: PlaceAt<"products">;
  /** Each Product's live lines, the main line first: what a token may be made for. */
  lines?: LineChoice[];
  /** Setup links made since a password existed, newest first. */
  setup_links?: NonNullable<Tokens["setup_links"]>;
}

/** A live line of a Product. The main line's address carries no ?v=. */
export interface LineChoice {
  product: string;
  line: number;
  main: boolean;
  /** "variation B of FEA-9": what he knows the line by. */
  named: string;
}

/** Every live line of every Product, as the `tokens` read gives them: the main line of each first. */
export function lineChoices(tokens: Tokens): LineChoice[] {
  return (tokens.lines ?? []).flatMap((of) =>
    of.lines.map((row) => ({
      product: of.product,
      line: row.n,
      main: row.main,
      named: row.main ? "the main line" : "variation" + (row.letter !== null ? " " + row.letter : "") + (row.of !== null && row.of.kind !== "product" ? " of " + row.of.id : "") + " (line " + row.n + ")",
    })),
  );
}

function words(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** The form that makes a token, opened in place at the head of the list. `secret` is told whether a secret is on the page: the form stays until he has it. */
function Make(props: { products: { id: string; name: string }[]; lines: LineChoice[]; again: () => void; secret: (shown: boolean) => void; done: () => void }) {
  const [product, setProduct] = useState(props.products[0]?.id ?? "");
  const [name, setName] = useState("");
  // The line he picked, by number; null is the main line, which is what a token is for unless he says otherwise.
  const [line, setLine] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<string | null>(null);
  const [made, setMade] = useState<TokenMade | null>(null);

  if (props.products.length === 0) {
    return <p class="fine">A token names its Product, and there is no Product yet. Make one at Products first.</p>;
  }
  // A Product deleted while the page is open leaves the choice on one that is still there.
  const chosen = props.products.some((p) => p.id === product) ? product : props.products[0]!.id;
  const others = props.lines.filter((row) => row.product === chosen && !row.main);
  // A line that is gone, or another Product's, falls back to the main line.
  const onLine = line !== null && others.some((row) => row.line === line) ? line : null;

  const make = async (event: Event) => {
    event.preventDefault();
    if (busy) return;
    if (name.trim() === "") {
      setRefused("Give the token a name, so you know later whose it is.");
      return;
    }
    setBusy(true);
    setRefused(null);
    try {
      setMade(await change<TokenMade>("token", { act: "make", kind: "agent", product: chosen, ...(onLine !== null ? { line: onLine } : {}), name: name.trim() }));
      props.secret(true);
      setName("");
      props.again();
    } catch (error) {
      if (error instanceof ApiError && error.code === "not_signed_in") return;
      setRefused(words(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form class="nf tk" onSubmit={make} noValidate>
      <h3>Make a token</h3>
      <p class="h">For one agent, at one Product, on one line: its main line unless you pick another.</p>
      <dl class="form">
        <dt>Product</dt>
        <dd>
          <select
            aria-label="Product"
            value={chosen}
            onChange={(e) => {
              setProduct(e.currentTarget.value);
              setLine(null);
            }}
          >
            {props.products.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
        </dd>
        <dt>Line</dt>
        <dd>
          {others.length === 0 ? (
            <span class="q">the main line; it has no variation now</span>
          ) : (
            <>
              <select aria-label="Line" value={onLine === null ? "" : String(onLine)} onChange={(e) => setLine(e.currentTarget.value === "" ? null : Number(e.currentTarget.value))}>
                <option value="">the main line</option>
                {others.map((row) => (
                  <option key={row.line} value={String(row.line)}>
                    {row.named}
                  </option>
                ))}
              </select>
            </>
          )}
        </dd>
        <dt>Name</dt>
        <dd>
          <input class="in" type="text" aria-label="Name" placeholder="builder on the main line" value={name} onInput={(e) => setName(e.currentTarget.value)} />
        </dd>
      </dl>
      <div class="btns">
        <button class="btn p" type="submit" disabled={busy}>
          Make it
        </button>
      </div>
      {refused !== null && (
        <p class="err" role="alert">
          {refused}
        </p>
      )}
      {made !== null && (
        <div class="made" role="status">
          <p class="then">
            The token <b>{made.token.name}</b> is made. This is its secret:
          </p>
          <code class="secret">{made.secret}</code>
          <p class="then">
            <b>It is shown this once and never again.</b> Copy it now. The CLI takes it from the setting PROVOST_TOKEN, as in: PROVOST_TOKEN=&lt;the secret&gt; provost &lt;command&gt;
          </p>
          <button
            class="go btn sm"
            type="button"
            onClick={() => {
              setMade(null);
              props.secret(false);
              props.done();
            }}
          >
            I have it; take it off the page
          </button>
        </div>
      )}
    </form>
  );
}

function View(props: PageProps<TokensRead>) {
  const rail = useContext(InDetailsRail);
  const { tokens, glance, lines } = props.data;
  const id = new URLSearchParams(props.route.address.split("?")[1]).get("token");
  const selected = rail ? tokens.find(row => row.id === id) : undefined;
  const links = props.data.setup_links ?? [];
  const zone = glance.frame.zone;
  const products = glance.page.products.map((p) => ({ id: p.id, name: p.name }));
  const nameOf = (id: string) => products.find((p) => p.id === id)?.name ?? id;
  const [refused, setRefused] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  // The form that makes one is opened from the head of the list, and stays while a secret it made is on the page.
  const [making, setMaking] = useState(false);
  const [secret, setSecret] = useState(false);

  const strike = async (row: TokenRow) => {
    if (busy !== null) return;
    setBusy(row.id);
    setRefused(null);
    try {
      await change<TokenStruck>("token", { act: "strike", id: row.id });
      props.again();
    } catch (error) {
      if (error instanceof ApiError && error.code === "not_signed_in") return;
      setRefused("The token " + row.name + " was not struck. " + words(error));
    } finally {
      setBusy(null);
    }
  };

  const live = tokens.filter((t) => t.struck_ms === null).length;
  const usedLinks = links.filter((link) => link.used_ms !== null).length;
  function strikeButton(row: TokenRow) {
    return row.struck_ms === null && (
      <button class="btn sm strike" type="button" disabled={busy !== null} onClick={() => void strike(row)}>
        Strike
      </button>
    );
  }
  const href = (row: TokenRow) => "/tokens?token=" + encodeURIComponent(row.id);
  const make = <button class="btn sm make" type="button" aria-expanded={making} disabled={secret} title={secret ? "Hide the current secret first." : undefined} onClick={() => setMaking(!making)}>
    {making ? "Close" : "+ Make a token"}
  </button>;
  const form = making && <Make products={products} lines={lines ?? []} again={props.again} secret={setSecret} done={() => setMaking(false)} />;
  const list = tokens.length === 0 ? (
    <p class="fine">No token has been made.</p>
  ) : (
    <Collection
      name="Tokens"
      tableClass="toks num"
      rows={tokens}
      initial={-1}
      href={href}
      railRow={row => <DetailRow href={href(row)} label={row.name} value={row.struck_ms !== null ? "Struck" : "Live"}
        note={row.kind === "runner" ? "Runner" : nameOf(row.product) + " · Line " + row.line} />}
      columns={[
        { title: "Name", value: row => row.name },
        { title: "Product", value: row => row.kind === "runner" ? "Runner" : nameOf(row.product) },
        { title: "Line", value: row => row.kind === "runner" ? "" : row.line },
        { title: "Made", value: row => row.made_ms },
        { title: "Last used", value: row => row.last_used_ms ?? 0 },
        { title: "Struck", value: row => row.struck_ms ?? 0 },
      ]}
      renderRow={(row) => (
        <tr key={row.id} class={row.struck_ms !== null ? "gone" : undefined}>
          <td class="nm" data-name="Name">{row.name}</td>
          <td data-name="Product">{row.kind === "runner" ? <a href="/machines">a machine's runner</a> : nameOf(row.product)}</td>
          <td class="n" data-name="Line">{row.kind === "runner" ? "" : row.line}</td>
          <td class="q" data-name="Made">{stampOf(row.made_ms, zone)}</td>
          <td class="q" data-name="Last used">{row.last_used_ms !== null ? stampOf(row.last_used_ms, zone) : "never"}</td>
          <td class="q" data-name="Struck">
            <span class="tokenState">
              {row.struck_ms !== null ? stampOf(row.struck_ms, zone) : "live "}
              {strikeButton(row)}
            </span>
          </td>
        </tr>
      )}
    />
  );
  const setup = links.length > 0 && (
    <Section page={PAGE} name="setup-links" title="Setup links made since you set a password" fact={usedLinks > 0 ? links.length + " \u00b7 " + usedLinks + " used" : String(links.length)} loud={usedLinks > 0}>
    <div class="card setuplinks">
      <p class="fine first what">Made on the kernel's own machine with "provost setup"; using one replaces your password and ends every session.</p>
      <ul>
        {links.map((link, i) => (
          <li key={i} class={link.used_ms !== null ? "loud" : undefined}>
            Made {stampOf(link.made_ms, zone)}:{" "}
            {link.used_ms !== null ? "used " + stampOf(link.used_ms, zone) + "; the password was replaced then." : link.good_until_ms !== null ? "not used; good until " + stampOf(link.good_until_ms, zone) + "." : "not used; no longer good."}
          </li>
        ))}
      </ul>
    </div>
    </Section>
  );

  if (rail) return <>
    <h1>{selected?.name ?? "Tokens"}</h1>
    {form}
    {refused && <p class="err" role="alert">{refused}</p>}
    {selected ? <>
      <dl class="installFacts">
        <dt>Access</dt><dd>{selected.kind === "runner" ? "Machine runner" : nameOf(selected.product) + " · Line " + selected.line}</dd>
        <dt>Made</dt><dd>{stampOf(selected.made_ms, zone)}</dd>
        <dt>Last used</dt><dd>{selected.last_used_ms !== null ? stampOf(selected.last_used_ms, zone) : "Never"}</dd>
        <dt>Status</dt><dd>{selected.struck_ms !== null ? "Struck " + stampOf(selected.struck_ms, zone) : "Live"}</dd>
      </dl>
      {selected.kind === "runner" && <div class="detailGroup"><DetailRow label="Machines" href="/machines" /></div>}
      {selected.struck_ms === null && <div class="detailActions">{strikeButton(selected)}</div>}
    </> : <>
      <p class="fine">{live} live · Each agent token grants access to one Product line.</p>
      {list}
      {setup}
      <div class="detailGroup"><DetailRow label="Machines" note="Create runner tokens" href="/machines" /></div>
      <div class="detailActions">{make}</div>
    </>}
  </>;
  return (
    <>
      <div class="overviewHead">
        <h1>Tokens</h1>
        <div class="tools">
          <a class="btn sm" href="/machines">Machines</a>
          {make}
        </div>
      </div>
      <Section page={PAGE} name="tokens" title="Agent access" fact={tokens.length + " · " + live + " live"}>
      <div class="card toks">
        <p class="fine first what">Each agent token grants access to one Product line. Create runner tokens on Machines.</p>
        {form}
        {list}
        {refused !== null && (
          <p class="err" role="alert">
            {refused}
          </p>
        )}
      </div>
      </Section>
      {setup}
    </>
  );
}

export const page: PageDef<TokensRead> = {
  read: async () => {
    const [list, glance] = await Promise.all([read<Tokens>("tokens"), read<PlaceAt<"products">>("place")]);
    return { tokens: list.tokens, glance, lines: lineChoices(list), setup_links: list.setup_links ?? [] };
  },
  frame: (data) => data.glance.frame,
  View,
};
