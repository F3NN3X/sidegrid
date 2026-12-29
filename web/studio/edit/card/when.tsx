import type { Card } from "../../../formats/types.ts";
import { Segments } from "../../../ui/segments.tsx";
import { Fold } from "../../form/fold.tsx";
import { Line } from "../../form/line.tsx";
import { GONE } from "../../form/settings.ts";
import { ConditionChooser } from "../../pick/condition/condition.tsx";
import { put } from "./changes.ts";
import type { SetCard } from "./panel.tsx";

const PLACE = [
  { value: "keep", title: "Keep space" },
  { value: "close", title: "Fill space" },
] as const;

/** When a display shows the card at all. Here it is always seen. */
export function When({ card, setCard }: { card: Card; setCard: SetCard }) {
  const { when, closes = false } = card;
  return (
    <Fold id="card.when" title="Show only when" help="edit/show-only-when" changed={when === undefined ? 0 : 1}>
      <Line isTall label="Condition" hint={when && "Always visible here. Open Preview to see it as on a display."}>
        <ConditionChooser
          value={when}
          none="Always shown."
          onChange={(change, how) =>
            setCard(
              (now) => {
                const next = change(now.when);
                if (next === GONE) return undefined;
                const changed = put(now, "when", next);
                return next === undefined ? put(changed, "closes", undefined) : changed;
              },
              { ...how, as: how?.as && `when ${how.as}` },
            )
          }
        />
      </Line>
      {when !== undefined && (
        <Line
          label="While hidden"
          hint={closes ? "Widgets beside it grow, if together they are exactly as long as its side." : undefined}
        >
          <Segments
            options={PLACE}
            value={closes ? "close" : "keep"}
            onValue={(value) => setCard((now) => put(now, "closes", value === "close" || undefined))}
          />
        </Line>
      )}
    </Fold>
  );
}
