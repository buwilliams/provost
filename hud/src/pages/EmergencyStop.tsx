import { InDetailsRail } from "../frame/detailContext";
import { railHref } from "../frame/detailLinks";
import { DetailRow } from "../frame/DetailRow";
import { useContext, useState } from "preact/hooks";
import { change, read } from "../api";
import type { Halted, PlaceAt } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { go } from "../router";

type Portfolio = PlaceAt<"products">;

function count(n: number, noun: string) {
  return n + " " + noun + (n === 1 ? "" : "s");
}

/** Opening this page only reads the portfolio. The explicit confirmation is the sole global stop. */
function View({ data }: PageProps<Portfolio>) {
  const rail = useContext(InDetailsRail);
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
      <div class="overviewHead"><h1>Shutdown</h1></div>
      <div class="card">
        {result ? (
          <div role="status">
            <h2>All Products are paused</h2>
            <p>Stopped {count(result.halted.length, "Run")}.</p>
            {result.devs_left_up > 0 && <p>{count(result.devs_left_up, "DEV environment")} still running.</p>}
          </div>
        ) : (
          <>
            <h2>Stop work across all Products?</h2>
            <p>This ends all Runs and pauses {scope}.</p>
          </>
        )}
        <p>Start each Product separately from Manage Product → Work controls. DEV stays up and may still incur costs.</p>
        {error && <p class="err" role="alert">Some work may have stopped. Check your Products before retrying. {error}</p>}
        {result ? (
          rail ? <div class="detailGroup"><DetailRow href={railHref("/", "summaries")} label="Products" /></div>
            : <div class="tools"><a class="btn" href="/">Back to Products</a></div>
        ) : (
          <div class={rail ? "detailActions" : "tools"}>
            {rail ? <button class="btn" type="button" disabled={busy} onClick={() => go("/")}>Cancel</button>
              : <a class="btn" href="/">Cancel</a>}
            <button class="btn stopAll" type="button" disabled={busy} onClick={() => void stop()}>
              {busy ? "Stopping…" : "Stop all work"}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}

export const page: PageDef<Portfolio> = {
  read: () => read<Portfolio>("place"),
  frame: (data) => data.frame,
  View,
};
