import { useId } from "preact/hooks";
import type { AgentProfile } from "../api";
import { go } from "../router";

/** Products keep their own settings. Only the caller decides whether to select a default. */
export function ProfilePicker(props: {
  profiles: AgentProfile[] | null;
  value: string;
  onChange: (id: string) => void;
  disabled: boolean;
  manage?: string;
}) {
  const id = useId();
  const { profiles, value, manage } = props;
  const selected = profiles?.some((item) => item.id === value);
  const missing = value !== "" && !selected;
  return (
    <div class="agentField profilePicker">
      {profiles?.length ? (
        <>
          <label for={id}>Agent profile</label>
          <select class="in" id={id} value={selected ? value : ""} disabled={props.disabled}
            onChange={(event) => {
              const select = event.currentTarget;
              if (select.value) props.onChange(select.value);
              else if (selected && !manage) {
                select.value = value;
                go("/agents");
              }
            }}
          >
            {!selected && <option value="" disabled>{missing ? "Choose another profile" : "Choose a profile"}</option>}
            {profiles.map((item) => <option key={item.id} value={item.id}>{item.name}</option>)}
            {selected && !manage && <option value="">Agent profiles…</option>}
          </select>
          {missing && <span role="alert">Your selected profile was deleted. Choose another to continue.</span>}
        </>
      ) : (
        <span>{profiles === null ? "Loading Agent profiles…" : manage ? "No saved profiles." : "Add an Agent profile to start."}</span>
      )}
      {manage ? <a class="btn sm" href={manage}>Manage profiles</a>
        : !selected && profiles !== null && <a class="btn sm" href="/agents">Agent profiles</a>}
    </div>
  );
}
