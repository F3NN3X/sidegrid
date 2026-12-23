import type { Actions, Card, Condition, Swipe } from "../../../formats/types.ts";
import { Note } from "../../../ui/note.tsx";
import type { How } from "../../files/document.ts";
import { useFormAround } from "../../form/around.tsx";
import { Fold } from "../../form/fold.tsx";
import { Line } from "../../form/line.tsx";
import { GONE } from "../../form/settings.ts";
import { ActionChooser } from "../../pick/action/action.tsx";
import { commandOf } from "../../pick/action/steps.ts";
import { ConditionChooser } from "../../pick/condition/condition.tsx";
import type { Editing } from "../editing.ts";
import { put } from "./changes.ts";
import type { SetCard } from "./panel.tsx";

const TOUCHES = [
  { key: "tap", label: "When tapped", none: "What the widget does by itself." },
  { key: "hold", label: "When held", none: "Nothing more than the widget does by itself." },
] as const;
const WAYS = [
  { way: "left", label: "When swiped to the left", none: "What it does on this display anyway: it can turn the page." },
  {
    way: "right",
    label: "When swiped to the right",
    none: "What it does on this display anyway: it can turn the page.",
  },
] as const;

/** Without anything to do it is no swipe of the card's own, and `if` says nothing any more. */
const orNoSwipe = (swipe: Swipe): Swipe | undefined => (swipe.left || swipe.right ? swipe : undefined);

/** What a swipe across the card does. The two ways go together: with one of them, the other doesn't turn the page either. */
function Swiped({ card: { swipe }, setCard }: { card: Card; setCard: SetCard }) {
  const { can, names } = useFormAround();
  const isSure = (actions: Actions | undefined) =>
    typeof actions !== "string" &&
    [actions ?? []]
      .flat()
      .some((one) => "do" in one && commandOf(can, names.command(one.do) ?? one.do)?.command.confirm !== undefined);
  return (
    <>
      {WAYS.map(({ way, label, none }) => (
        <Line key={way} isTall label={label}>
          <ActionChooser
            label={label}
            value={swipe?.[way]}
            none={swipe ? "Nothing. A swipe that begins here doesn't turn the page." : none}
            onChange={(change, how) =>
              setCard(
                (now) => {
                  const next = change(now.swipe?.[way]);
                  return next === GONE ? undefined : put(now, "swipe", orNoSwipe(put(now.swipe ?? {}, way, next)));
                },
                { ...how, as: how?.as && `swipe ${way} ${how.as}` },
              )
            }
          />
        </Line>
      ))}
      {(isSure(swipe?.left) || isSure(swipe?.right)) && (
        <Note>
          <p>What has to be held or touched twice can't be done with a swipe.</p>
        </Note>
      )}
      {swipe && (
        <Line isTall label="Only while">
          <ConditionChooser
            value={swipe.if}
            none="Always."
            onChange={(change: (now: Condition | undefined) => Condition | undefined | typeof GONE, how?: How) =>
              setCard(
                (now) => {
                  const next = now.swipe && change(now.swipe.if);
                  return !now.swipe || next === GONE ? undefined : put(now, "swipe", put(now.swipe, "if", next));
                },
                { ...how, as: how?.as && `swipe if ${how.as}` },
              )
            }
          />
        </Line>
      )}
    </>
  );
}

/** What the whole card does when a finger touches it. What is pinned has no swipe of its own. */
export function Touch({ edit, card, setCard }: { edit: Editing; card: Card; setCard: SetCard }) {
  const { isLayer } = edit;
  const changed = [card.tap, card.hold, isLayer ? undefined : card.swipe].filter((one) => one !== undefined).length;
  return (
    <Fold id="card.touch" title={isLayer ? "Tap and hold" : "Tap, hold and swipe"} changed={changed}>
      {TOUCHES.map(({ key, label, none }) => (
        <Line key={key} isTall label={label}>
          <ActionChooser
            label={label}
            value={card[key]}
            none={none}
            onChange={(change, how) =>
              setCard(
                (now) => {
                  const next = change(now[key]);
                  return next === GONE ? undefined : put(now, key, next);
                },
                { ...how, as: how?.as && `${key} ${how.as}` },
              )
            }
          />
        </Line>
      ))}
      {!isLayer && <Swiped card={card} setCard={setCard} />}
    </Fold>
  );
}
