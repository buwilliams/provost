import type { ComponentChildren } from "preact";
import { useId, useState } from "preact/hooks";

const size = 25;
const compare = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

export interface Column<T> {
  title: string;
  value: (item: T) => string | number;
  display?: (item: T) => ComponentChildren;
  action?: (item: T) => ComponentChildren;
  filter?: boolean;
  filterLabel?: string;
}

/** A shared, keyboard-accessible list. The address comes from the kernel. */
export function Collection<T>({
  rows,
  columns,
  href,
  name,
  renderRow,
  tableClass,
  initial = 0,
  newest = false,
}: {
  rows: T[];
  columns: Column<T>[];
  href: (row: T) => string;
  name: string;
  newest?: boolean;
  initial?: number;
  renderRow?: (row: T) => ComponentChildren;
  tableClass?: string;
}) {
  const id = useId();
  const [filters, setFilters] = useState<Record<number, string>>({});
  const [sort, setSort] = useState({ index: initial, reverse: newest });
  const [offset, setOffset] = useState(0);
  const column = columns[sort.index];
  const values = rows.filter((row) =>
    columns.every((col, n) => {
      const query = filters[n]?.trim().toLowerCase();
      if (!query) return true;
      const text = String(col.value(row)).toLowerCase();
      // A complete key must not also match e.g. REL-10 when filtering for REL-1.
      if (/^[a-z]+-\d+$/.test(query)) return text.split(/[,\s]+/).includes(query);
      return text.includes(query);
    }),
  );
  if (column)
    values.sort((a, b) => {
      const left = column.value(a),
        right = column.value(b);
      return (sort.reverse ? -1 : 1) * (typeof left === "number" && typeof right === "number" ? left - right : compare.compare(String(left), String(right)));
    });
  const start = Math.min(offset, Math.max(0, Math.floor((values.length - 1) / size) * size));
  return (
    <div class="collection">
      {columns.some((col) => col.filter) && (
        <div class="finders">
          {columns
            .map((col, n) => ({ col, n }))
            .sort(
              (a, b) =>
                Number(b.col.title === "Release" || b.col.title === "Impact" || b.col.title === "State") -
                Number(a.col.title === "Release" || a.col.title === "Impact" || a.col.title === "State"),
            )
            .map(
              ({ col, n }) =>
                col.filter && (
                  <label key={n}>
                    <span class="sr">Filter by {col.title}</span>
                    <input
                      type="search"
                      aria-label={"Filter by " + col.title}
                      placeholder={"All " + (col.filterLabel ?? (col.title.endsWith("s") ? col.title : col.title + "s"))}
                      list={id + n}
                      value={filters[n] || ""}
                      onInput={(e) => {
                        setFilters({ ...filters, [n]: e.currentTarget.value });
                        setOffset(0);
                      }}
                    />
                    <datalist id={id + n}>
                      {[...new Set(rows.map((row) => col.value(row)))].map((value) => (
                        <option key={value} value={value} />
                      ))}
                    </datalist>
                  </label>
                ),
            )}
          {Object.values(filters).some(Boolean) && (
            <button
              class="btn sm"
              onClick={() => {
                setFilters({});
                setOffset(0);
              }}
            >
              Clear
            </button>
          )}
        </div>
      )}
      <div class="tablebox">
        <table class={tableClass} aria-label={name}>
          <thead>
            <tr>
              {columns.map((col, n) => (
                <th key={n} aria-sort={sort.index === n ? (sort.reverse ? "descending" : "ascending") : "none"}>
                  <button
                    type="button"
                    onClick={() => {
                      setSort({ index: n, reverse: n === sort.index && !sort.reverse });
                      setOffset(0);
                    }}
                  >
                    {col.title} <span aria-hidden="true">{sort.index === n ? (sort.reverse ? "↓" : "↑") : "↕"}</span>
                  </button>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {values.slice(start, start + size).map((row) =>
              renderRow ? (
                renderRow(row)
              ) : (
                <tr key={href(row)}>
                  {columns.map((col, n) => (
                    <td key={n} data-name={col.title}>
                      <a href={href(row)} tabIndex={n === 0 ? 0 : -1}>
                        {["Status", "Result", "State", "Impact"].includes(col.title) ? (
                          <span class="badge" data-value={col.value(row)}>
                            {col.display?.(row) ?? col.value(row)}
                          </span>
                        ) : (
                          (col.display?.(row) ?? col.value(row))
                        )}
                      </a>
                      {col.action?.(row)}
                    </td>
                  ))}
                </tr>
              ),
            )}
          </tbody>
        </table>
      </div>
      {!values.length && <p role="status">No matching records.</p>}
      {values.length > size && (
        <div class="turn">
          <button class="btn sm" disabled={!start} onClick={() => setOffset(start - size)}>
            Previous
          </button>
          <span>
            {start + 1}–{Math.min(values.length, start + size)} of {values.length}
          </span>
          <button class="btn sm" disabled={start + size >= values.length} onClick={() => setOffset(start + size)}>
            Next
          </button>
        </div>
      )}
    </div>
  );
}
