import { useEffect, useState } from "preact/hooks";
import { read, type AskRow, type Needs, type ProductsPage } from "../api";
import { productTab, withLine } from "../router";
import { questionPreview } from "../parts/question";
import { Icon } from "./WorkspaceIcon";
import { lineLabel } from "./workspaceTabs";

export function PendingWork({
  portfolio,
  open,
  toggle,
  overview = false,
}: {
  portfolio?: ProductsPage;
  open: boolean;
  toggle(): void;
  overview?: boolean;
}) {
  const [found, set] = useState(new Map<string, AskRow[]>());
  const products = portfolio?.products ?? [];
  const lines = products.flatMap(p =>
    (
      p.variation_needs ?? [
        {
          ...p.banner.of_line,
          line: p.banner.of_line?.n,
          ids: undefined,
          main: true,
          letter: null,
          open: p.banner.needs.open,
          holding: p.banner.needs.holding,
        },
      ]
    )
      .filter(l => l.open > 0 || overview)
      .map(l => ({ p, l, key: p.id + "/" + l.line })),
  );
  const total =
    lines.reduce((n, { l }) => n + l.open, 0) +
    products.reduce((n, p) => n + Number(!!p.banner.needs.to_vet) + (p.banner.needs.actions?.length ?? 0), 0);
  useEffect(() => {
    if (!open) return;
    let active = true;
    for (const { p, l, key } of lines) {
      if (!overview && l.main && p.asks?.filter(a => a.state === "open" && !a.ran_on_default).length === l.open) {
        set(old => new Map(old).set(key, p.asks!));
        continue;
      }
      read<Needs>("needs", { product: p.id, line: l.line }).then(
        result => {
          if (active) set(old => new Map(old).set(key, result.asks));
        },
        () => {
          if (active)
            set(old => {
              const next = new Map(old);
              next.delete(key);
              return next;
            });
        },
      );
    }
    return () => {
      active = false;
    };
  }, [portfolio, open, overview]);
  const rows = lines.flatMap(({ p, l, key }) => {
    const source = found.get(key) ?? (l.main ? p.asks : undefined);
    const label = [p.name, lineLabel(l)].filter(Boolean).join(" · ");
    const asks = (source ?? []).filter(ask =>
      overview
        ? l.line === undefined || ask.line === l.line
        : l.ids
          ? l.ids.includes(ask.id)
          : ask.state === "open" && !ask.ran_on_default,
    );
    const list = asks.map(ask => ({
      label,
      href: withLine(ask.href, { v: ask.line ?? l.line }),
      holding: ask.holds,
      question: questionPreview(ask.question),
      note: ask.state !== "open" ? ask.state : ask.holds ? "Blocking work" : ask.id,
    }));
    if ((!source && l.open) || list.length < l.open)
      list.push({
        label,
        href: productTab(withLine(p.href, { v: l.line }), "needs"),
        holding: !!l.holding,
        question: "Review decisions",
        note: String(l.open),
      });
    return list;
  });
  for (const p of products) {
    const needs = p.banner.needs;
    if (needs.to_vet)
      rows.push({ label: p.name, question: "Review Product", href: needs.to_vet, note: "Approval", holding: true });
    for (const item of needs.actions ?? [])
      rows.push({ label: p.name, question: item.action, href: item.href, note: item.scope, holding: true });
  }
  const label = (open ? "Collapse" : "Expand") + " Needs You";
  return (
    <section class="wsNeeds" data-open={open} aria-label="Needs You">
      {overview ? (
        <h1>Needs You</h1>
      ) : (
        <div class="wsNavBar">
          <span class="wsLabel">
            Needs You <b>{total}</b>
          </span>
          <button aria-label={label} title={label} aria-controls="wsDecisions" aria-expanded={open} onClick={toggle}>
            <Icon name={open ? "collapse" : "expand"} />
          </button>
        </div>
      )}
      {open && (
        <div id={overview ? undefined : "wsDecisions"}>
          {rows
            .sort((a, b) => Number(b.holding) - Number(a.holding))
            .map((row, i) => (
              <a key={row.href + i} href={row.href}>
                {row.question}
                <small>
                  {row.label} · {row.note}
                </small>
              </a>
            ))}
          {!rows.length && <p>{overview ? "No decisions yet." : "No decisions pending."}</p>}
        </div>
      )}
    </section>
  );
}
