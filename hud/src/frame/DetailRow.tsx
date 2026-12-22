import type { ComponentChildren } from "preact";

export const shapes = {
  info: "M12 3a9 9 0 1 0 .01 0 M12 7v6m0 3v.4",
  target: "M12 3a9 9 0 1 0 .01 0 M12 7a5 5 0 1 0 .01 0 M12 12h.01",
  features: "M3 4h7v7H3z M14 4h7v7h-7z M3 15h7v6H3z M14 15h7v6h-7z",
  tasks: "M3 7l2 2 4-5m3 3h9 M3 17l2 2 4-5m3 3h9",
  activity: "M2 12h5l3-8 4 16 3-8h5",
  sources: "M3 6a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z M3 10h18",
  runs: "M4 5h16v14H4z M8 9l3 3-3 3m5 0h3",
  report: "M6 3h8l4 4v14H6z M14 3v5h4 M9 12h6m-6 4h4",
  upload: "M12 16V3M7 8l5-5 5 5 M4 15v5h16v-5",
  clock: "M12 3a9 9 0 1 0 .01 0 M12 7v5l3 2",
  add: "M5 12h14M12 5v14",
  sliders: "M3 6h6m4 0h8 M3 12h11m4 0h3 M3 18h3m4 0h11 M9 4v4h4V4z M14 10v4h4v-4z M6 16v4h4v-4z",
  layers: "M3 8l9-5 9 5-9 5zM3 12l9 5 9-5M3 16l9 5 9-5",
  power: "M12 3v9 M6.3 5.8a9 9 0 1 0 11.4 0",
  next: "M9 6l6 6-6 6",
};

function Icon({ name }: { name: keyof typeof shapes }) {
  return <svg viewBox="0 0 24 24" aria-hidden="true"><path d={shapes[name]} /></svg>;
}

export function DetailRow(props: {
  label: ComponentChildren;
  current?: boolean;
  title?: string;
  icon?: keyof typeof shapes;
  value?: string | number;
  note?: ComponentChildren;
  attention?: boolean;
} & ({ href: string; external?: boolean; download?: string } | { action: () => void })) {
  const content = <>
    {props.icon && <Icon name={props.icon} />}
    <span>{props.label}{props.note && <small>{props.note}</small>}</span>
    {props.value != null && <em>{props.value}</em>}
    <Icon name="next" />
  </>;
  const cls = props.attention ? "detailRow attention" : "detailRow";
  return "action" in props
    ? <button class={cls} aria-current={props.current || undefined} title={props.title} type="button" onClick={props.action}>{content}</button>
    : <a class={cls} aria-current={props.current || undefined} title={props.title} href={props.href} download={props.download} {...(props.external ? { target: "_blank", rel: "noopener" } : {})}>{content}</a>;
}
