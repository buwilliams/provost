import { useState } from "preact/hooks";
import type { AttemptCounts, AttemptReview, FeatureRow } from "../api";

type Period = keyof AttemptCounts;
type Counted = { attempts?: AttemptCounts };
const windows: Record<Period, string> = { day: "24h", week: "7d", month: "30d" };

export function useAttempts() {
  const [period, setPeriod] = useState<Period>("week");
  const [order, setOrder] = useState<"none" | "ascending" | "descending">("none");
  const value = (row: Counted) => row.attempts?.[period] ?? "—";
  const sortValue = (row: Counted) => row.attempts?.[period] ?? -1;
  const sortNote = (row: Counted) => row.attempts ? attemptWords(row.attempts[period], windows[period]) : "";
  const control = (
    <select class="attemptPeriod" aria-label="Attempt window" value={period} onChange={(e) => setPeriod(e.currentTarget.value as Period)}>
      <option value="day">24h</option>
      <option value="week">7d</option>
      <option value="month">30d</option>
    </select>
  );
  // The Release and grouped Outcome tables retain their existing groups.
  const heading = (
    <th aria-sort={order} class="attemptHeader">
      <button type="button" onClick={() => setOrder(order === "descending" ? "ascending" : "descending")}>
        Attempts <span aria-hidden="true">{order === "none" ? "↕" : order === "descending" ? "↓" : "↑"}</span>
      </button>
      {control}
    </th>
  );
  function sorted(rows: FeatureRow[]) {
    if (order === "none") return rows;
    return [...rows].sort((a, b) => (order === "descending" ? -1 : 1) * (sortValue(a) - sortValue(b)));
  }
  return { column: { title: "Attempts", value, sortValue, sortNote, control }, value, heading, sorted, order, setOrder };
}

function attemptWords(count: number, window: string) {
  return count + (count === 1 ? " attempt" : " attempts") + " in " + window;
}

export function weeklyAttempts(count: number) {
  return attemptWords(count, "7d");
}

export function reviewSummary(review: AttemptReview) {
  return "At review · " + weeklyAttempts(review.counts.week) + " · " + review.tasks_open + (review.tasks_open === 1 ? " Task open" : " Tasks open");
}
