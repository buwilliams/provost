import { change, type Made } from "../api";
import { go } from "../router";

// Consume the opening request only in the newly loaded Product. Replaying
// a URL or refreshing an old Product must never launch a terminal.
let openFor: string | undefined;
let creating: Promise<void> | undefined;

export function wantsAgent(id: string) {
  if (openFor !== id) return false;
  openFor = undefined;
  return true;
}

export function discoverProduct(remote?: string): Promise<void> {
  if (creating) return creating;
  creating = change<Made>("make", {
    kind: "product", discover: true, ...(remote ? { remote, bring_in: true } : {}),
  }).then(made => {
    openFor = made.restored ? undefined : made.product.id;
    go(made.product.href);
  }).finally(() => { creating = undefined; });
  return creating;
}
