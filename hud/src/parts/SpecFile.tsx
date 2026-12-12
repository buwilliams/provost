import { useState } from "preact/hooks";

/** Read locally into the editable draft. Choosing a file never submits the form. */
export function SpecFile({ append }: { append: (text: string) => void }) {
  const [error, setError] = useState("");
  return (
    <>
      <label class="btn sm">
        Load spec
        <input
          class="specFile"
          type="file"
          accept=".txt,.md,.markdown,text/plain,text/markdown"
          onChange={async (e) => {
            const input = e.currentTarget,
              file = input.files?.[0];
            if (!file) return;
            input.value = "";
            try {
              const text = await file.text();
              append(text);
              setError("");
            } catch {
              setError("Could not read this file. Paste the text instead.");
            }
          }}
        />
      </label>
      {error && <span role="alert">{error}</span>}
    </>
  );
}
