import type { Card } from "../../../formats/types.ts";
import { Fold } from "../../form/fold.tsx";
import { Line } from "../../form/line.tsx";
import { GONE } from "../../form/settings.ts";
import { ActionChooser } from "../../pick/action/action.tsx";
import { put } from "./changes.ts";
import type { SetCard } from "./panel.tsx";

const TOUCHES = [
  { key: "tap", label: "When tapped", none: "What the widget does by itself." },
  { key: "hold", label: "When held", none: "Nothing more than the widget does by itself." },
] as const;

/** What the whole card does when a finger touches it. */
export function Touch({ card, setCard }: { card: Card; setCard: SetCard }) {
  return (
    <Fold id="card.touch" title="Tap and hold" changed={TOUCHES.filter(({ key }) => card[key] !== undefined).length}>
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
    </Fold>
  );
}
