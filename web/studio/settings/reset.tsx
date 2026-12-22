import type { WireError } from "../../formats/types.ts";
import { files } from "../files/use.ts";
import { say } from "../frame/messages.tsx";
import { type NotDone, ResetEverything } from "../frame/reset-everything.tsx";
import { send } from "../server.ts";
import { Part } from "./part.tsx";
import type { Row } from "./rows.ts";

const UNKNOWN =
  "The server stopped answering, so it isn't known yet whether everything is reset. It is all reset or not at all: look at your screens when the server is there again.";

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
        say("Everything is reset. What was there is in a backup.");
      }}
    />
  </Part>
);
