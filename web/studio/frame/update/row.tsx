import { useState } from "react";
import { Button } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { Row, Rows } from "../../../ui/rows.tsx";
import { useWhen, type When } from "../../draw/when.ts";
import { UpdateQuestion } from "./question.tsx";
import { lookForUpdate, type Update, useUpdate } from "./state.ts";

function about({ installed, doing, found, looked, silence, channel, percent }: Update, when: When): string {
  if (!installed) return "This copy wasn't put here by the installer, so it isn't updated.";
  if (doing === "looking") return "Looking for a newer one…";
  if (found) {
    const is = `Version ${found.version} is here`;
    if (doing === "fetching") return `${is}. Fetching it${typeof percent === "number" ? `: ${percent} %` : "…"}`;
    return found.ready ? `${is} and can be installed.` : `${is}.`;
  }
  if (silence === "no-list")
    return `Nobody names a ${channel === "beta" ? "beta" : "finished version"} now. There may be none yet.`;
  const at = looked && when(looked);
  if (silence) return at ? `It was the newest on ${at}. Nobody has answered since.` : "Nobody has answered yet.";
  return at ? `This is the newest. Looked ${at}.` : "Nobody has looked for a newer one yet.";
}

/** Which version this is and whether there is a newer one, with what leads to it. Nothing in a browser. */
export function UpdateRow({ label }: { label: string }) {
  const update = useUpdate();
  const when = useWhen();
  const [isAsking, setAsking] = useState(false);
  if (!update) return null;
  const { installed, version, found, looked, silence, doing, wrong } = update;
  const isNewest = installed && looked && !silence && !found;
  const actions = installed && (
    <>
      <Button disabled={doing !== "nothing"} onClick={lookForUpdate}>
        Look now
      </Button>
      {found && (
        <Button kind="main" onClick={() => setAsking(true)}>
          What is new
        </Button>
      )}
    </>
  );
  return (
    <>
      <Rows label={label}>
        <Row
          state={isNewest ? "ok" : "none"}
          title={`Version ${version}`}
          about={about(update, when)}
          actions={actions}
        />
      </Rows>
      {wrong && !isAsking && (
        <Note kind="alert">
          <p>{wrong.say}</p>
        </Note>
      )}
      {isAsking && <UpdateQuestion update={update} onClose={() => setAsking(false)} />}
    </>
  );
}
