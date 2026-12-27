import type { Displays } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Change } from "../../files/document.ts";
import { useFile } from "../../files/use.ts";
import { useDisplays } from "../../frame/displays.ts";
import type { Editing } from "../editing.ts";
import { isStuck } from "./way.ts";

const listed = new Intl.ListFormat("en", { type: "conjunction" });

const withDots =
  (ids: readonly string[]): Change<Displays> =>
  (doc) => ({ ...doc, displays: doc.displays.map((one) => (ids.includes(one.id) ? { ...one, dots: true } : one)) });

/** Says that nobody at a display gets to all pages with one finger, and switches on what leads there. */
export function NoWay({ edit: { id, screen, drawn } }: { edit: Editing }) {
  const shown = useDisplays();
  const { file, doc } = useFile("displays");
  if (screen.pages.length < 2 || !doc || !Array.isArray(shown)) return null;
  const its = new Set(shown.filter((one) => one.screen === `mine/${id}`).map((one) => one.id));
  const stuck = doc.displays.filter((one) => its.has(one.id) && isStuck(one, screen, drawn.own.widgets));
  if (stuck.length === 0) return null;
  return (
    <Note>
      <p>
        {`Not every page is reached with one finger on ${listed.format(stuck.map(({ title }) => title))}: no rail, key or rule leads there, and page dots are off.`}
      </p>
      <Button onClick={() => file.change(withDots(stuck.map((one) => one.id)))}>Turn on page dots and swiping</Button>
    </Note>
  );
}
