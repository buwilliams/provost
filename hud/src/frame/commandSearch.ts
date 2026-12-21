/** The same matcher covers pages, record actions and open agent sessions. */
export interface Choice {
  title: string;
  detail?: string;
  keywords?: string;
  quick?: boolean;
  run(): void;
  status?: string;
  session?: string;
  local?: boolean;
  product?: string;
  href?: string;
}

export function normalize(text: string): string {
  return text.toLowerCase().normalize("NFKD").replace(/\p{M}/gu, "").replace(/[^\p{L}\p{N}]+/gu, " ").trim();
}

/** One insertion, deletion, replacement, or transposed pair. */
function nearWord(a: string, b: string) {
  if (Math.abs(a.length - b.length) > 1) return false;
  let i = 0;
  while (i < a.length && a[i] === b[i]) i++;
  if (a.length !== b.length) return a.length > b.length
    ? a.slice(i + 1) === b.slice(i) : a.slice(i) === b.slice(i + 1);
  return a.slice(i + 1) === b.slice(i + 1) ||
    (a[i] === b[i + 1] && a[i + 1] === b[i] && a.slice(i + 2) === b.slice(i + 2));
}

function field(text = "") {
  const name = normalize(text);
  const words = name.split(" ");
  const initials = words.map(word => word[0]).join("");
  const short = words.filter(word => word.length > 1).map(word => word[0]).join("");
  return { name, words, initials, short };
}

/** Reward nearby letters and word boundaries. Never stitch unrelated hidden keywords together. */
function match(term: string, { name, words, initials, short }: ReturnType<typeof field>, visible = true) {
  if (name === term) return 100;
  if (/\d/.test(term)) {
    const compact = name.replace(/\b(run|fea|rel|out|tsk|ask|src|pln) (\d+)\b/g, "$1$2");
    return words.includes(term) || compact.split(" ").includes(term) ? 74 : 0;
  }
  if (name.startsWith(term)) return 90;
  if (name.includes(" " + term)) return 82;
  if (term.length < 2) return 0;
  if (visible) {
    if (initials === term) return 102;
    if (initials.startsWith(term) || short === term) return 92;
    if (name.includes(term)) return 74;
  }
  if (term.length >= 4 && words.some(word => nearWord(term, word))) return words.length === 1 ? 78 : 70;
  if (!visible) return 0;
  let next = 0, gaps = 0, starts = 0;
  for (const letter of term) {
    const pos = name.indexOf(letter, next);
    if (pos < 0) return 0;
    if (!pos || name[pos - 1] === " ") starts++;
    if (next || name[pos - 1] !== " ") gaps += pos - next;
    next = pos + letter.length;
  }
  return gaps > term.length * 3 ? 0 : 50 + Math.min(12, starts * 4) - Math.min(45, gaps * 2);
}

type Indexed = { item: Choice; title: ReturnType<typeof field>; keywords: ReturnType<typeof field>; details: ReturnType<typeof field>[] };

/** Product names qualify a search without listing every descendant when searching for the Product itself. */
function score({ item, title, keywords, details }: Indexed, query: string, terms: string[]) {
  let total = 0, direct = false;
  for (const term of terms) {
    const name = match(term, title);
    const alias = match(term, keywords, false);
    let detail = 0;
    for (const part of details) detail = Math.max(detail, match(term, part));
    if (name || alias || (detail && !item.product)) direct = true;
    const best = Math.max(name && name + 24, alias, detail);
    if (!best) return 0;
    total += best;
  }
  if (!direct) return 0;
  const sessions = item.status && ["open sessions", "sessions", "session", "agents", "ready", "working"].includes(query);
  const phrase = sessions ? 160 : title.name === query ? 100 : title.name.startsWith(query) ? Math.min(40, query.length * 4) : 0;
  return total / terms.length + phrase + (item.local ? 4 : 0) + (item.status || item.quick ? 8 : 0);
}

export function searchChoices(choices: Choice[]) {
  // Record actions share most of their titles and parent names in a large Product.
  const fields = new Map<string, ReturnType<typeof field>>();
  const indexField = (text = "") => {
    const known = fields.get(text);
    if (known) return known;
    const entry = field(text);
    fields.set(text, entry);
    return entry;
  };
  const index = choices.map(item => ({ item, title: indexField(item.title), keywords: indexField(item.keywords),
    details: (item.detail ?? "").split(" · ").map(indexField) }));
  return (text: string): Choice[] => {
    const query = normalize(text);
    if (!query) return choices.filter(item => item.status || item.quick);
    const terms = query.replace(/\b(run|fea|rel|out|tsk|ask|src|pln) (\d+)\b/g, "$1$2").split(" ");
    return index.map(row => ({ item: row.item, score: score(row, query, terms) }))
      .filter(entry => entry.score > 0)
      .sort((a, b) => b.score - a.score).map(entry => entry.item);
  };
}
