import type { LineRow } from "../api";
import { compareHref, type Route } from "../router";
import { lineHref, variationName } from "./crumbs";
import { DetailRow as Row } from "./DetailRow";
import { railHref, railView } from "./detailLinks";
import { triesWords } from "./page";

export function LineMenu({ lines, route, of }: { lines: LineRow[]; route: Route; of: string | null }) {
  if (!route.product) return null;
  const rows = lines.filter((row, i) => !i || row.state === "live" || row.in_view);
  const selected = rows.find(row => row.in_view) ?? rows[0];
  const compare = <Row label="Variations" icon="layers" href={compareHref(route.product, of, route.line)} />;
  if (railView(route) !== "lines") {
    if (!selected || rows.length < 2) return of ? compare : null;
    return <Row label="Switch line" icon="layers" note={variationName(selected, of)} href={railHref(route.address, "lines")} />;
  }
  return <nav aria-label="Switch line">
    <h1>Switch line</h1>
    <div class="detailGroup">
      {rows.map(row => <Row key={row.n} current={row.n === selected?.n} label={variationName(row, of)}
        href={lineHref(row, of)} note={row.words ? triesWords(row.words) : undefined} />)}
    </div>
    <div class="detailGroup">{compare}</div>
  </nav>;
}
