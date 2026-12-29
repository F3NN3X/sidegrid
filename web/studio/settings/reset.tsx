import type { WireError } from "../../formats/types.ts";
import { files } from "../files/use.ts";
import { clearSites } from "../frame/app.ts";
import { say } from "../frame/messages.tsx";
import { type NotDone, ResetEverything } from "../frame/reset-everything.tsx";
import { send } from "../server.ts";
import { Part } from "./part.tsx";
import type { Row } from "./rows.ts";

const UNKNOWN = "Server disconnected during reset. Check your screens after reconnecting before you retry.";

async function reset(accept: boolean): Promise<NotDone | undefined> {
  try {
    const answer = await send("POST", "/api/reset", { accept });
    if (answer.ok) return undefined;
    const { error } = (await answer.json()) as WireError;
    // It is done, and only the displays haven't heard of it.
    if (error.code === "late") return undefined;
    return { say: error.say, left: error.left ?? [], halfway: error.code === "halfway" };
  } catch {
    return { say: UNKNOWN, left: [], halfway: true };
  }
}

export const Reset = ({ row }: { row: Row }) => (
  <Part row={row}>
    <ResetEverything
      reset={reset}
      onDone={() => {
        files.again();
        say("Reset complete. A backup was created first.");
        // The sign-ins are the app's, which the server doesn't touch.
        clearSites()?.catch((why) => say(String(why)));
      }}
    />
  </Part>
);
