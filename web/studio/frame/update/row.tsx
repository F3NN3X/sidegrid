import { useState } from "react";
import { Button } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { Row, Rows } from "../../../ui/rows.tsx";
import { useWhen, type When } from "../../draw/when.ts";
import { UpdateQuestion } from "./question.tsx";
import { lookForUpdate, type Update, useUpdate } from "./state.ts";

function about({ installed, doing, found, looked, silence, channel, percent }: Update, when: When): string {
  if (!installed) return "This copy of Sidegrid can't update automatically. Use the installer to get updates.";
  if (doing === "looking") return "Checking for updates…";
  if (found) {
    const is = `Version ${found.version} is available`;
    if (doing === "fetching") return `${is}. Downloading${typeof percent === "number" ? ` ${percent}%` : "…"}`;
    return found.ready ? `${is} and ready to install.` : `${is}.`;
  }
  if (silence === "no-list") return `No ${channel === "beta" ? "beta" : "stable"} releases listed. Check again later.`;
  const at = looked && when(looked);
  if (silence)
    return at
      ? `Couldn't check for updates. Last successful check ${at}. Try again.`
      : "Couldn't reach the update server. Try again.";
  return at ? `You're up to date. Last checked ${at}.` : "No checks yet.";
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
        Check now
      </Button>
      {found && (
        <Button kind="main" onClick={() => setAsking(true)}>
          What's new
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
