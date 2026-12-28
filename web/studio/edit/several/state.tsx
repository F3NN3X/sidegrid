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
          <p>Hidden on all displays. Other widgets can use this space.</p>
          <Button onClick={() => hide(edit, [card])}>Show</Button>
        </Note>
      )}
      {card.locked && (
        <Note>
          <p>Locked against moving, resizing and removal.</p>
          <Button onClick={() => lock(edit, [card])}>Unlock</Button>
        </Note>
      )}
    </Group>
  );
}
