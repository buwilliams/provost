// The frame and the DEV page's script speak by window.postMessage and by nothing else. Each message is an object
// with `provost: 1`. What the frame sends goes to the session's DEV origin only; what it hears must come from that
// origin and from the page that holds the frame. What is heard is taken as text of bounded length.

import type { FromDevPage, ToDevPage } from "../api";

const THING = /^(FEA|TSK)-\d+$/;

function text(value: unknown, most: number): string | null {
  return typeof value === "string" ? value.slice(0, most) : null;
}

/** A message as the contract has it, or null for anything else. */
export function understood(data: unknown): FromDevPage | null {
  if (data === null || typeof data !== "object") return null;
  const m = data as Record<string, unknown>;
  if (m.provost !== 1) return null;
  const screen = text(m.screen, 2000);
  if (screen === null) return null;
  if (m.type === "hello" || m.type === "screen") {
    const features = Array.isArray(m.features) ? [...new Set(m.features.filter((id): id is string => typeof id === "string" && THING.test(id)))].slice(0, 200) : [];
    return { provost: 1, type: m.type, screen, title: text(m.title, 200) ?? "", features };
  }
  if (m.type === "pointed") {
    return { provost: 1, type: "pointed", screen, mark: text(m.mark, 100), label: text(m.label, 200), text: text(m.text, 120) ?? "", path: text(m.path, 200) ?? "" };
  }
  return null;
}

/** Say one thing to the DEV page's script. */
export function tell(devOrigin: string, message: ToDevPage): void {
  window.parent.postMessage(message, devOrigin);
}

/** Hear the DEV page's script; returns the way to stop hearing. */
export function hear(devOrigin: string, listener: (message: FromDevPage) => void): () => void {
  const heard = (event: MessageEvent) => {
    if (event.origin !== devOrigin || event.source !== window.parent) return;
    const message = understood(event.data);
    if (message !== null) listener(message);
  };
  window.addEventListener("message", heard);
  return () => window.removeEventListener("message", heard);
}
