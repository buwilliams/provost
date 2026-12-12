/** For lists only. Leave original wording, Markdown and context on the linked record. */
export function oneLine(text: string, limit: number): string {
  const clean = text
    .trim()
    .replace(/^#{1,6}\s+/, "")
    .replace(/\*\*([^*]+)\*\*/g, "$1")
    .replace(/\s+/g, " ");
  if (clean.length <= limit) return clean;
  const prefix = Array.from(clean.slice(0, limit * 2))
    .slice(0, limit - 1)
    .join("");
  const space = prefix.lastIndexOf(" ");
  return (space > limit / 2 ? prefix.slice(0, space) : prefix) + "…";
}

export function questionPreview(text: string, limit = 110): string {
  // A heading on its own rarely tells the reader what decision to make.
  const body = text.trim().replace(/^(?:#{1,6}\s+)?(?:\*\*)?(?:question(?=:|\*|\n)|decision needed|decision required):?(?:\*\*)?\s+(?=\S)/i, "");
  const first = body.split(/\n\s*\n/, 1)[0]!;
  const question = first.match(/^[\s\S]*?[?？](?:\*\*)?(?=\s|$)/u)?.[0] ?? first;
  return oneLine(question, limit);
}
