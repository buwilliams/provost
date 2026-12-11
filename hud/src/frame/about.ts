// The row he has open on a page that lists many things (Configure). "About", on the right, follows it: words said
// with a row open are about that row's thing, and about the Product again when it closes.

import { useEffect, useState } from "preact/hooks";
import type { Crumb, Id } from "../api";

export interface OpenRow {
  id: Id;
  name: string;
}

let open: OpenRow | null = null;
const listeners = new Set<(row: OpenRow | null) => void>();

/** A page says which row he has open, or null when he closed it or left. */
export function openRow(row: OpenRow | null): void {
  if (open?.id === row?.id && open?.name === row?.name) return;
  open = row;
  for (const listener of listeners) listener(open);
}

/** The row open now, kept current. */
export function useOpenRow(): OpenRow | null {
  const [row, setRow] = useState<OpenRow | null>(open);
  useEffect(() => {
    setRow(open);
    listeners.add(setRow);
    return () => {
      listeners.delete(setRow);
    };
  }, []);
  return row;
}

/** For a page: tells "About" the row that is open, and that none is when the page goes. */
export function useTellOpenRow(row: OpenRow | null): void {
  const id = row?.id ?? null;
  const name = row?.name ?? null;
  useEffect(() => {
    openRow(id !== null ? { id, name: name ?? "" } : null);
    return () => openRow(null);
  }, [id, name]);
}

// The stop his words are about, when he picked one in "About" that is not where he stands. The rail marks it
// "your words"; pressing the mark puts "About" back to the stop he is at.

export interface WordsAt {
  stop: Crumb["stop"];
  /** Put "About" back to the stop he stands at. */
  back(): void;
}

let wordsAt: WordsAt | null = null;
const wordsListeners = new Set<(at: WordsAt | null) => void>();

/** "About" says which stop of his path he picked, or null when the stop he stands at is selected. */
export function tellWordsAt(at: WordsAt | null): void {
  if (wordsAt === null && at === null) return;
  wordsAt = at;
  for (const listener of wordsListeners) listener(wordsAt);
}

/** The stop he picked now, kept current. */
export function useWordsAt(): WordsAt | null {
  const [at, setAt] = useState<WordsAt | null>(wordsAt);
  useEffect(() => {
    setAt(wordsAt);
    wordsListeners.add(setAt);
    return () => {
      wordsListeners.delete(setAt);
    };
  }, []);
  return at;
}
