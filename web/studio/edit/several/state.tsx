import type { Card } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Group } from "../../../ui/details.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Editing } from "../editing.ts";
import { hide, lock } from "./commands.ts";

/** That a card is hidden or locked, and what ends that. Nothing for one that is neither. */
export function State({ edit, card }: { edit: Editing; card: Card }) {
  if (!card.off && !card.locked) return null;
  return (
    <Group>
      {card.off && (
        <Note>
          <p>It is hidden: it is on no display, and others can have its place.</p>
          <Button onClick={() => hide(edit, [card])}>Show it</Button>
        </Note>
      )}
      {card.locked && (
        <Note>
          <p>It is locked: it isn't moved, sized or removed by accident.</p>
          <Button onClick={() => lock(edit, [card])}>Unlock it</Button>
        </Note>
      )}
    </Group>
  );
}
