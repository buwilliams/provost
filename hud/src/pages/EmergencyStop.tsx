import { useState } from "preact/hooks";
import { change, read } from "../api";
import type { Halted, PlaceAt } from "../api";
import type { PageDef, PageProps } from "../frame/page";

type Portfolio = PlaceAt<"products">;

function count(n: number, noun: string) {
  return n + " " + noun + (n === 1 ? "" : "s");
}

/** Opening this page only reads the portfolio. The explicit confirmation is the sole global stop. */
function View({ data }: PageProps<Portfolio>) {
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<Halted | null>(null);
  const [error, setError] = useState("");
  const total = data.page.products.length + data.page.shut.length;
  const scope = total === 1 ? "your Product, even when idle" : (total > 1 ? "all " + total + " Products" : "every Product") + ", including idle ones";

  async function stop() {
    if (busy || result) return;
    setBusy(true);
    setError("");
    try {
      setResult(await change<Halted>("halt", {}));
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div class="emergency">
      <div class="overviewHead"><h1>Emergency stop</h1></div>
      <div class="card">
        {result ? (
          <div role="status">
            <h2>All Products are paused</h2>
            <p>Stopped {count(result.halted.length, "Run")} and closed {count(result.terminals.length, "coding session")}.</p>
            {result.devs_left_up > 0 && <p>{count(result.devs_left_up, "DEV environment")} still running.</p>}
          </div>
        ) : (
          <>
            <h2>Stop work across all Products?</h2>
            <p>This ends all Runs, closes all coding sessions and pauses {scope}.</p>
          </>
        )}
        <p>Resume each Product separately from its Overview. DEV stays up and may still incur costs.</p>
        {error && <p class="err" role="alert">Some work may have stopped. Check your Products before retrying. {error}</p>}
        <div class="tools">
          {result ? (
            <a class="btn" href="/">Back to Products</a>
          ) : (
            <>
              <a class="btn" href="/">Cancel</a>
              <button class="btn stopAll" type="button" disabled={busy} onClick={() => void stop()}>
                {busy ? "Stopping…" : "Stop all work"}
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}

export const page: PageDef<Portfolio> = {
  read: () => read<Portfolio>("place"),
  frame: (data) => data.frame,
  View,
};
