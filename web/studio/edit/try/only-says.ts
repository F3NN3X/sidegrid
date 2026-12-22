// Preview's own way to the server: there is none. Everything a finger can do ends here, and is only said.
import type { Source, Went } from "../../../engine/source.ts";
import type { Page, WireDo } from "../../../formats/types.ts";
import type { Around } from "../../draw/around.ts";

const DONE: Went = { isDone: true };

interface Given {
  around: () => Pick<Around, "commands" | "screens">;
  pages: () => readonly Page[];
  /** Shows another page, here. */
  open: (page: string) => void;
  say: (words: string) => void;
}

/** What a command is called. One of a connection has a star in the place of that. */
function titleOf(name: string, { commands }: Pick<Around, "commands">): string {
  if (Object.hasOwn(commands, name)) return commands[name]?.title ?? name;
  const parts = name.split(".");
  const isIt = (open: string[]) =>
    open.length === parts.length && open.every((one, i) => one === "*" || one === parts[i]);
  return Object.entries(commands).find(([open]) => isIt(open.split(".")))?.[1].title ?? name;
}

function wordsOf({ do: name, with: more = {} }: WireDo, around: Pick<Around, "commands">): string {
  const about = Object.entries(more).map(([key, value]) => {
    const word = typeof value === "boolean" ? (value ? "on" : "off") : value;
    return key === "value" ? String(word) : `${key} ${word}`;
  });
  return about.length > 0 ? `${titleOf(name, around)} (${about.join(", ")})` : titleOf(name, around);
}

/** The same source, but that nothing it is told goes anywhere. A page that is on the screen is opened, as a display would. */
export const onlySays = (base: Source, { around, pages, open, say }: Given): Source => ({
  ...base,
  // As if it was done, so a slider follows the finger and more keys close. Then it is again as it really is.
  run: async (command) => {
    say(`On a display: ${wordsOf(command, around())}. Nothing was sent.`);
    return DONE;
  },
  touch: async ({ page, screen }) => {
    if (screen !== undefined)
      say(`On a display: open the screen ${around().screens.get(screen)?.doc?.title ?? screen}`);
    if (page === undefined) return DONE;
    if (!pages().some(({ id }) => id === page)) return { isDone: false, why: "This page isn't there." };
    open(page);
    return DONE;
  },
  answer: async ({ answer }) => {
    say(`On a display: ${answer === "allow" ? "allow it" : "deny it"}`);
    return DONE;
  },
  seen: async () => true,
  // A key that is held is told to whoever has a connection.
  connection: () => undefined,
});
