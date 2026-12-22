import type { Screen, WireRules, WireRulesDisplay } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { MenuButton, type MenuItem } from "../../../ui/menu.tsx";
import { Note } from "../../../ui/note.tsx";
import { send, whyNot } from "../../server.ts";

/** Shows a page on one display for a moment, or, without one, ends that. Why it can't, in a sentence. */
export async function tryOut(display: string, show?: { screen: string; page: string }): Promise<string | undefined> {
  try {
    const answer = await send("POST", "/api/rules/try", { display, show });
    if (answer.ok) return undefined;
    if (answer.status === 404) return "The display doesn't have this page now. It may show another screen.";
    return await whyNot(answer);
  } catch {
    return "The server doesn't answer.";
  }
}

const connected = (stands: WireRules | undefined) =>
  (stands?.displays ?? []).filter(({ connections }) => connections > 0);

/** Asks on which display, when there are several. */
export function TryButton(props: {
  page: string;
  stands: WireRules | undefined;
  onTry: (display: WireRulesDisplay) => void;
}) {
  const { page, stands, onTry } = props;
  const all = connected(stands);
  const [only] = all;
  const label = `Try ${page} on a display`;
  if (!only || all.length === 1) {
    const no = stands ? "No display shows this screen now" : "The server hasn't answered yet";
    const tip = only ? `Show ${page} on ${only.title} for a moment` : no;
    return (
      <span data-tip={tip}>
        <Button aria-label={label} disabled={!only} onClick={() => only && onTry(only)}>
          Try it
        </Button>
      </span>
    );
  }
  const items = all.map((one): MenuItem => ({ id: one.id, title: one.title, onChoose: () => onTry(one) }));
  return (
    <MenuButton label="On which display" items={items} aria-label={label} tip="Show its page for a moment">
      Try it
    </MenuButton>
  );
}

/** Which displays have a page only for a moment, and the way back. */
export function TriedNotes({
  stands,
  screen,
  onEnd,
}: {
  stands?: WireRules;
  screen: Screen;
  onEnd: (id: string) => void;
}) {
  return connected(stands).flatMap(({ id, title, tried }) => {
    const page = tried && (screen.pages.find((one) => one.id === tried.page)?.title ?? tried.page);
    return page === undefined
      ? []
      : [
          <Note key={id} kind="status">
            <p>{`${title} shows ${page} because you try it out. It goes back by itself after half a minute.`}</p>
            <Button onClick={() => onEnd(id)}>Go back now</Button>
          </Note>,
        ];
  });
}
