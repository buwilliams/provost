import { shapes } from "./DetailRow";
const paths = {
  ...shapes,
  settings:
    "M10 3h4l.6 2.1 2 .9 2-1 2 3-1.4 1.8.3 2.2 1.8 1.5-1.2 3.5-2.4-.1-1.7 1.5-.1 2.1-3.9.8L11 19.4l-2-.5-2 1-2.7-2.7 1-2-1-2L2 12.6V9l2.4-.6L6 6.7l-.2-2.1L9 3.3z M9 12a3 3 0 1 0 6 0 3 3 0 1 0-6 0",
  agent: "M4 6l6 6-6 6m9 0h7",
  gauge: "M3 18a10 10 0 1 1 18 0 M12 15l5-6 M11 16a1 1 0 1 0 2 0 1 1 0 1 0-2 0",
  runs: "M6 4l13 8-13 8z",
  spec: "M5 3h9l5 5v13H5z M14 3v5h5 M9 12h6m-6 4h5",
  variation: "M6 4v12m1-4c7 0 10-1 10-5 M4 18a2 2 0 1 0 4 0 2 2 0 1 0-4 0 M15 5a2 2 0 1 0 4 0 2 2 0 1 0-4 0",
  collapse: "M5 3h14q2 0 2 2v14q0 2-2 2H5q-2 0-2-2V5q0-2 2-2 M8 12h8",
  expand: "M5 3h14q2 0 2 2v14q0 2-2 2H5q-2 0-2-2V5q0-2 2-2 M8 12h8 M12 8v8",
  right: "M3 4h18v16H3z M12 4v16",
  below: "M3 4h18v16H3z M3 12h18",
  merge: "M3 4h18v16H3z",

  left: "M3 5h18v14H3z M9 5v14",
  more: "M9 6l6 6-6 6",
  back: "M15 6l-6 6 6 6",
  up: "M6 15l6-6 6 6",
  grow: "M4 10V4h6 M20 14v6h-6 M4 4l6 6 M20 20l-6-6",
  shrink: "M10 4v6H4 M14 20v-6h6 M4 4l6 6 M20 20l-6-6",
  search: "M17 10a7 7 0 1 1-14 0 7 7 0 0 1 14 0 M15 15l6 6",
  add: "M5 12h14M12 5v14",
  jump: "M5 19L19 5M7 5h12v12",
  link: "M10 7l2-2a5 5 0 0 1 7 7l-2 2 M14 17l-2 2a5 5 0 0 1-7-7l2-2 M9 15l6-6",
  unlink: "M10 7l2-2a5 5 0 0 1 7 7l-2 2 M14 17l-2 2a5 5 0 0 1-7-7l2-2 M4 3l2 2m12 14l2 2",
};
export function Icon({ name }: { name: keyof typeof paths }) {
  return (
    <svg class="wsIcon" viewBox="0 0 24 24" aria-hidden="true">
      <path d={paths[name]} />
    </svg>
  );
}
