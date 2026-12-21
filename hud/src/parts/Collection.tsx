import { Fragment, type ComponentChildren } from "preact";
import { useContext, useId, useLayoutEffect, useState } from "preact/hooks";
import { InDetailsRail } from "../frame/detailContext";
import { DetailRow } from "../frame/DetailRow";
import "./record-lists.css";

const size = 25;
const compare = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

/** A parent can retain its list while it opens a detail in place. */
export interface CollectionState {
  filters?: Record<number, string>;
  sort?: { index: number; reverse: boolean };
  offset?: number;
}

export interface Column<T> {
  title: string;
  /** A record list in the rail leads with a title and a short line of context. */
  preview?: "title" | "note";
  sortNote?: (item: T) => string;
  control?: ComponentChildren;
  value: (item: T) => string | number;
  display?: (item: T) => ComponentChildren;
  standalone?: boolean;
  action?: (item: T) => ComponentChildren;
  filter?: boolean | "search" | "select";
  /** Known select values, optionally grouped with counts across the other active filters. */
  filterOptions?: string[] | Record<string, string[]>;
  /** A filter for a grouping that doesn't need its own table column. */
  filterOnly?: boolean;
  initialFilter?: string;
  sortValue?: (item: T) => string | number;
  filterLabel?: string;
}

/** A shared, keyboard-accessible list. The address comes from the kernel. */
export function Collection<T>({
  rows,
  columns: fields,
  href,
  rowKey = href,
  initialKey,
  name,
  renderRow,
  railRow,
  controls,
  tableClass,
  state,
  empty,
  initial = 0,
  newest = false,
}: {
  rows: T[];
  columns: Column<T>[];
  href: (row: T) => string;
  rowKey?: (row: T) => string;
  /** Open a deep link on the page containing its row. */
  initialKey?: string;
  name: string;
  newest?: boolean;
  initial?: number;
  renderRow?: (row: T) => ComponentChildren;
  /** A custom rail row replaces the table row, including its actions. */
  railRow?: (row: T) => ComponentChildren;
  controls?: ComponentChildren;
  tableClass?: string;
  state?: CollectionState;
  empty?: string;
}) {
  const id = useId();
  const rail = useContext(InDetailsRail);
  const columns = fields.filter(col => !col.filterOnly);
  const title = columns.find(col => col.preview === "title");
  const [filters, setFilters] = useState<Record<number, string>>(() => state?.filters ?? Object.fromEntries(fields.map((col, index) => [index, col.initialFilter ?? ""])));
  const [sort, setSort] = useState(state?.sort ?? { index: initial, reverse: newest });
  const column = columns[sort.index];
  function matches(row: T, except?: number) {
    return fields.every((col, n) => {
      if (n === except) return true;
      const query = filters[n]?.trim().toLowerCase();
      if (!query) return true;
      const text = String(col.value(row)).toLowerCase();
      if (col.filter === "select") return text === query;
      // A complete key must not also match e.g. REL-10 when filtering for REL-1.
      if (/^[a-z]+-\d+$/.test(query)) return text.split(/[,\s]+/).includes(query);
      return text.includes(query);
    });
  }
  const values = rows.filter(row => matches(row));
  if (column)
    values.sort((a, b) => {
      const value = column.sortValue ?? column.value;
      const left = value(a),
        right = value(b);
      return (sort.reverse ? -1 : 1) * (typeof left === "number" && typeof right === "number" ? left - right : compare.compare(String(left), String(right)));
    });
  const start = initialKey ? Math.max(0, values.findIndex(row => rowKey(row) === initialKey)) : 0;
  const { visible, pager, reset, offset } = usePagination(values, state?.offset ?? Math.floor(start / size) * size);
  useLayoutEffect(() => {
    if (state) Object.assign(state, { filters, sort, offset });
  }, [state, filters, sort, offset]);
  function filter(n: number, value: string) {
    setFilters({ ...filters, [n]: value });
    reset();
  }
  function options(col: Column<T>, n: number) {
    const known = col.filterOptions;
    const choices = new Set([filters[n] ?? "", ...rows.map(row => String(col.value(row)))]);
    choices.delete("");
    if (!known || Array.isArray(known)) {
      const items = known ? [...new Set([...known, ...choices])] : [...choices].sort();
      return <>
        <option value="">All {col.filterLabel}</option>
        {items.map(value => <option key={value} value={value}>{value}</option>)}
      </>;
    }

    const matching = filters[n] ? rows.filter(row => matches(row, n)) : values;
    const counts = new Map<string, number>();
    for (const row of matching) {
      const value = String(col.value(row));
      counts.set(value, (counts.get(value) ?? 0) + 1);
    }
    function option(value: string) {
      const count = counts.get(value) ?? 0;
      return <option key={value} value={value} disabled={!count}>{value} ({count})</option>;
    }
    // Keep any new values from the kernel and a prior selection available after a refresh.
    for (const value of Object.values(known).flat()) choices.delete(value);
    return <>
      <option value="">All {col.filterLabel} ({matching.length})</option>
      {Object.entries(known).map(([label, group]) => <optgroup key={label} label={label}>{group.map(option)}</optgroup>)}
      {[...choices].sort().map(option)}
    </>;
  }
  const finders = fields.some(col => col.filter) && (
    <div class="finders">
      {fields
        .map((col, n) => ({ col, n }))
        .sort(
          (a, b) =>
            Number(b.col.title === "Release" || b.col.title === "Impact" || b.col.title === "State") -
            Number(a.col.title === "Release" || a.col.title === "Impact" || a.col.title === "State"),
        )
        .map(
          ({ col, n }) =>
            col.filter === "select" ? (
              <label key={n}>
                <select aria-label={"Filter by " + col.title} value={filters[n] || ""} onChange={e => filter(n, e.currentTarget.value)}>
                  {options(col, n)}
                </select>
              </label>
            ) : col.filter && (
              <label key={n}>
                <span class="sr">Filter by {col.title}</span>
                <input
                  type="search"
                  aria-label={"Filter by " + col.title}
                  placeholder={col.filter === "search" ? "Search " + col.filterLabel : "All " + (col.filterLabel ?? (col.title.endsWith("s") ? col.title : col.title + "s"))}
                  list={col.filter === "search" ? undefined : id + n}
                  value={filters[n] || ""}
                  onInput={(e) => filter(n, e.currentTarget.value)}
                />
                {col.filter !== "search" && (
                  <datalist id={id + n}>
                    {[...new Set(rows.map((row) => col.value(row)))].map((value) => (
                      <option key={value} value={value} />
                    ))}
                  </datalist>
                )}
              </label>
            ),
        )}
      {Object.values(filters).some(Boolean) && (
        <button
          class="btn sm"
          onClick={() => {
            setFilters({});
            reset();
          }}
        >
          Clear
        </button>
      )}
    </div>
  );

  const end = <>
    {!values.length && <p role="status">{!rows.length && empty ? empty : "No matching records."}</p>}
    {pager}
  </>;
  if (rail && (title || railRow)) {
    const filtered = Object.values(filters).filter(Boolean).length;
    const notes = columns.filter(col => col.preview === "note");
    function entry(row: T) {
      if (railRow) return railRow(row);
      if (!title) return null;
      const text = (col: Column<T>) => col.display?.(row) ?? col.value(row);
      const note = [...notes.map(text), column?.sortNote?.(row)].filter(value => value != null && value !== "");
      return <DetailRow href={href(row)} label={text(title)}
        note={note.length ? note.map((value, i) => <Fragment key={i}>{i > 0 && " · "}{value}</Fragment>) : undefined} />;
    }
    return (
      <div class="collection">
        {(rows.length > 1 || !!controls || filtered > 0) && <details class="detailFilters">
          <summary>Filter and sort{filtered > 0 && " · " + values.length + " of " + rows.length}</summary>
          {controls && <div class="detailFilterControls">{controls}</div>}
          {finders}
          <div class="detailSort">
            <label>Sort by <select value={sort.index} onChange={e => {
              setSort({ index: Number(e.currentTarget.value), reverse: false });
              reset();
            }}>
              {initial === -1 && <option value="-1">Default</option>}
              {columns.map((col, i) => <option key={i} value={i}>{col.title}</option>)}
            </select></label>
            {sort.index >= 0 && <button class="btn sm" type="button" onClick={() => {
              setSort({ ...sort, reverse: !sort.reverse });
              reset();
            }}>{sort.reverse ? "Descending ↓" : "Ascending ↑"}</button>}
            {column?.control}
          </div>
        </details>}
        <div class={"detailItems detailGroup" + (tableClass ? " " + tableClass : "")} role="group" aria-label={name}>
          {visible.map(row => <Fragment key={rowKey(row)}>{entry(row)}</Fragment>)}
        </div>
        {end}
      </div>
    );
  }
  return (
    <div class="collection">
      {controls}
      {finders}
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
                      reset();
                    }}
                  >
                    {col.title} <span aria-hidden="true">{sort.index === n ? (sort.reverse ? "↓" : "↑") : "↕"}</span>
                  </button>
                  {col.control}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {visible.map((row) =>
              renderRow ? (
                renderRow(row)
              ) : (
                <tr key={rowKey(row)}>
                  {columns.map((col, n) => (
                    <td key={n} data-name={col.title}>
                      {col.standalone ? col.display?.(row) : (
                        <a href={href(row)} tabIndex={n === 0 ? 0 : -1}>
                          {["Status", "Result", "State", "Impact"].includes(col.title) ? (
                            <span class="badge" data-value={col.value(row)}>
                              {col.display?.(row) ?? col.value(row)}
                            </span>
                          ) : (
                            (col.display?.(row) ?? col.value(row))
                          )}
                        </a>
                      )}
                      {col.action?.(row)}
                    </td>
                  ))}
                </tr>
              ),
            )}
          </tbody>
        </table>
      </div>
      {end}
    </div>
  );
}

/** Apply the same page size and controls to tables and grouped lists. */
export function usePagination<T>(rows: T[], initialOffset = 0) {
  const [offset, setOffset] = useState(initialOffset);
  const start = Math.min(offset, Math.max(0, Math.floor((rows.length - 1) / size) * size));
  const pager =
    rows.length > size ? (
      <div class="turn">
        <button class="btn sm" disabled={!start} onClick={() => setOffset(start - size)}>
          Previous
        </button>
        <span>
          {start + 1}–{Math.min(rows.length, start + size)} of {rows.length}
        </span>
        <button class="btn sm" disabled={start + size >= rows.length} onClick={() => setOffset(start + size)}>
          Next
        </button>
      </div>
    ) : null;
  return { visible: rows.slice(start, start + size), pager, offset, reset: () => setOffset(0) };
}
