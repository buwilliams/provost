// Speaking instead of typing: the mic beside the box runs Chrome's own speech recognition and fills the box with
// his words, for him to read and send. Nothing is sent to Provost by speaking. Chrome sends the sound to Google,
// its maker, to be turned into words: he is told so in plain words before the first use, and it starts only at his press.

import { useEffect, useRef, useState } from "preact/hooks";

/** The part of Chrome's recognition this file uses. */
interface Recognition {
  continuous: boolean;
  interimResults: boolean;
  lang: string;
  onresult: ((event: { results: ArrayLike<ArrayLike<{ transcript: string }>> }) => void) | null;
  onerror: ((event: { error: string }) => void) | null;
  onend: (() => void) | null;
  start(): void;
  stop(): void;
  abort(): void;
}

/** Chrome's recognition, or null in a browser that has none: the mic is then not drawn. */
function recognitionOf(): (new () => Recognition) | null {
  const w = globalThis as { SpeechRecognition?: new () => Recognition; webkitSpeechRecognition?: new () => Recognition };
  return w.SpeechRecognition ?? w.webkitSpeechRecognition ?? null;
}

const TOLD = "provost.speech.told";

/** Said before the first use, once on this browser. */
export const SPEECH_NOTICE =
  "Speaking uses Chrome's own speech recognition. While the mic is on, Chrome sends the sound to Google, its maker, to be turned into words. The words fill the box; nothing goes to Provost until you send it.";

const REFUSED: Record<string, string> = {
  "not-allowed": "Chrome is not allowed to use the microphone here. Allow it from the address bar, then press the mic again.",
  "service-not-allowed": "Chrome's speech recognition is turned off here.",
  "audio-capture": "Chrome found no microphone.",
  network: "Chrome could not reach its speech service, so nothing was turned into words.",
  "language-not-supported": "Chrome's speech recognition does not take this browser's language.",
};

/** What he said after what the box held: a space between, none at the start or after a new line. */
export function joined(before: string, spoken: string): string {
  const said = spoken.trim();
  if (said === "") return before;
  return before === "" || /\s$/.test(before) ? before + said : before + " " + said;
}

export interface Speech {
  /** False where the browser has no speech recognition. */
  there: boolean;
  listening: boolean;
  /** The notice of first use is open: nothing listens until he presses "Start". */
  asking: boolean;
  refusal: string | null;
  /** The mic's press: asks first on the first use, starts, or stops. */
  press(): void;
  /** Listening ends now and what is still being heard is dropped: his words were sent, and the box starts anew. */
  end(): void;
  /** His yes to the notice: kept for this browser, and listening starts. */
  agree(): void;
  notNow(): void;
}

/**
 * The mic. `words` is what the box holds when listening starts; `fill` is given the box's new text as he speaks.
 */
export function useSpeech(words: () => string, fill: (text: string) => void): Speech {
  const Kind = recognitionOf();
  const [listening, setListening] = useState(false);
  const [asking, setAsking] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  const live = useRef<Recognition | null>(null);
  const filling = useRef(fill);
  filling.current = fill;

  useEffect(() => () => live.current?.abort(), []);

  function start(): void {
    if (Kind === null || live.current !== null) return;
    const before = words();
    const recognition = new Kind();
    recognition.continuous = true;
    recognition.interimResults = true;
    recognition.lang = navigator.language || "en-US";
    // What the box was last filled with, and what it held just before: if it holds neither, he typed in it.
    let filled = before;
    let held = before;
    recognition.onresult = (event) => {
      const now = words();
      if (now !== filled && now !== held) {
        // His own typing is not overwritten by the next word heard: listening ends, and the box is as he left it.
        end();
        return;
      }
      let spoken = "";
      for (let i = 0; i < event.results.length; i++) spoken += event.results[i]![0]!.transcript;
      held = now;
      filled = joined(before, spoken);
      filling.current(filled);
    };
    recognition.onerror = (event) => {
      // Silence and his own stop are not refusals.
      if (event.error !== "no-speech" && event.error !== "aborted") setRefusal(REFUSED[event.error] ?? "Chrome's speech recognition stopped: " + event.error + ".");
    };
    recognition.onend = () => {
      live.current = null;
      setListening(false);
    };
    live.current = recognition;
    setRefusal(null);
    setListening(true);
    try {
      recognition.start();
    } catch (error) {
      live.current = null;
      setListening(false);
      setRefusal(error instanceof Error ? error.message : String(error));
    }
  }

  function end(): void {
    const recognition = live.current;
    if (recognition === null) return;
    // Nothing it still hears reaches the box.
    recognition.onresult = null;
    recognition.abort();
  }

  function told(): boolean {
    try {
      return window.localStorage.getItem(TOLD) !== null;
    } catch {
      return false;
    }
  }

  return {
    there: Kind !== null,
    listening,
    asking,
    refusal,
    press() {
      if (live.current !== null) live.current.stop();
      else if (told()) start();
      else setAsking(true);
    },
    end,
    agree() {
      try {
        window.localStorage.setItem(TOLD, "1");
      } catch {
        // A browser that keeps nothing asks again next time.
      }
      setAsking(false);
      start();
    },
    notNow() {
      setAsking(false);
    },
  };
}
