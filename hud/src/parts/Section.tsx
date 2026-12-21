// A section has a heading, optional fact and actions, and a body.
import { createContext } from "preact";
import type { ComponentChildren } from "preact";
import { useContext, useEffect, useRef, useState } from "preact/hooks";
import { InDetailsRail } from "../frame/detailContext";
import "./section.css";

/** The previous page must not handle fragments meant for the page being loaded. */
export const Settled = createContext<boolean>(true);

const Asked = createContext<number>(0);

// The record's state and urgent actions stay visible. Supporting evidence
// and long documents open in place, including when a link targets the body.
const supporting = new Set([
  "feature-progress", "feature-checks", "feature-document", "feature-passes",
  "release-budget", "release-velocity", "release-document", "outcome-document",
  "product-work", "product-delete",
]);

/** Let a form respond when its section was reached through a deep link. */
export function useAskedFor(asked: () => void): void {
  const count = useContext(Asked);
  useEffect(() => {
    if (count > 0) asked();
  }, [count]);
}

export function Section(props: {
  page: string;
  name: string;
  title: string;
  fact?: ComponentChildren;
  loud?: boolean;
  bare?: boolean;
  id?: string;
  inside?: string[];
  right?: ComponentChildren;
  children: ComponentChildren | (() => ComponentChildren);
}) {
  const settled = useContext(Settled);
  const fold = useContext(InDetailsRail) && supporting.has(props.page + "-" + props.name);
  const disclosure = useRef<HTMLDetailsElement>(null);
  const [asked, setAsked] = useState(0);
  const [target, setTarget] = useState<string | null>(null);
  const box = useRef<HTMLElement>(null);
  // Consume the fragment so the same link works again, including on the current page.
  useEffect(() => {
    if (!settled) return;
    const hash = window.location.hash.slice(1);
    if (!hash || (hash !== props.id && !props.inside?.includes(hash))) return;
    if (disclosure.current) disclosure.current.open = true;
    setAsked((n) => n + 1);
    setTarget(hash);
    window.history.replaceState(window.history.state, "", window.location.pathname + window.location.search);
  });
  useEffect(() => {
    if (!target) return;
    const child = target !== props.id && Array.from(box.current?.querySelectorAll("[id]") ?? []).find((element) => element.id === target);
    if (child) child.scrollIntoView?.({ block: "center" });
    else box.current?.scrollIntoView?.();
    setTarget(null);
  }, [target]);

  const base = "sec-" + props.page + "-" + props.name;
  const title = (
    <h2 class="sech secw" id={base + "-h"}>
      <span class="t">{props.title}</span>{" "}
      {props.fact != null && props.fact !== "" && (
        <span class={props.loud ? "f loud" : "f"}>
          <span class="dot" aria-hidden="true">&middot;</span>{" "}
          {props.fact}
        </span>
      )}
    </h2>
  );
  const right = props.right != null && <span class="secr">{props.right}</span>;
  const body = (
    <div class="secb" id={base + "-b"} role="group" aria-labelledby={base + "-h"}>
      <Asked.Provider value={asked}>{typeof props.children === "function" ? props.children() : props.children}</Asked.Provider>
    </div>
  );
  return (
    <section ref={box} class={props.bare ? "sec bare" : "sec"} id={props.id} data-section={props.name}>
      {fold ? (
        <details class="detailSection" ref={disclosure} open={props.loud}>
          <summary class="sechr">{title}</summary>
          {right}{body}
        </details>
      ) : (
        <><div class="sechr">{title}{right}</div>{body}</>
      )}
    </section>
  );
}
