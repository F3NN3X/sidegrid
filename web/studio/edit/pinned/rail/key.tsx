import type { RailKey, RailWidget } from "../../../../formats/types.ts";
import { Switch } from "../../../../ui/switch.tsx";
import { put } from "../../../files/fields.ts";
import { Draft } from "../../../form/draft.tsx";
import { Line } from "../../../form/line.tsx";
import { GONE } from "../../../form/settings.ts";
import { ActionChooser } from "../../../pick/action/action.tsx";
import { ConditionChooser } from "../../../pick/condition/condition.tsx";
import { IconChoice } from "../../../pick/icon/icon.tsx";
import { Look, type SetOne } from "./look.tsx";

const LONGEST = 40;

/** What a tap or a hold on it does. */
export function Does<T extends RailKey | RailWidget>(props: {
  item: T;
  on: "tap" | "hold";
  label: string;
  none?: string;
  setOne: SetOne<T>;
}) {
  const { item, on, label, none, setOne } = props;
  // A key that does nothing when it is tapped isn't one.
  const isNeeded = "title" in item && on === "tap";
  return (
    <Line isTall label={label}>
      <ActionChooser
        label={label}
        value={item[on]}
        none={none}
        isNeeded={isNeeded}
        onChange={(change, how) =>
          setOne(
            (now) => {
              const next = change(now[on]);
              return next === GONE || (isNeeded && next === undefined) ? undefined : put(now, on, next as T[typeof on]);
            },
            { ...how, as: how?.as && `${on} ${how.as}` },
          )
        }
      />
    </Line>
  );
}

/** A key of the rail: how it looks, what it does, and when it has a mark. */
export function KeyFields({ item, setOne }: { item: RailKey; setOne: SetOne<RailKey> }) {
  const { title, icon, tint = false, half = false, badge } = item;
  return (
    <>
      <Line isWide label="Name">
        <Draft
          value={title}
          maxLength={LONGEST}
          wrong={(typed) => (typed.trim() ? undefined : "A key has a name. It can be left off the rail.")}
          onValue={(next) => setOne((now) => ({ ...now, title: next }), { as: "name", isTyped: true })}
        />
      </Line>
      <Line isWide label="Icon">
        <IconChoice
          value={icon}
          letters={title}
          onValue={(next, isTyped) =>
            setOne((now) => (next ? { ...now, icon: next } : undefined), { as: isTyped ? "icon" : undefined, isTyped })
          }
        />
      </Line>
      <Look item={item} setOne={setOne} />
      <Line label="In the theme's colour">
        <Switch
          checked={tint}
          onChange={({ target }) => setOne((now) => put(now, "tint", target.checked || undefined))}
        />
      </Line>
      <Line
        label="Half as wide"
        hint={
          half && "Two of them stand side by side. On a rail narrower than about 100 px they stand under each other."
        }
      >
        <Switch
          checked={half}
          onChange={({ target }) => setOne((now) => put(now, "half", target.checked || undefined))}
        />
      </Line>
      <Does item={item} on="tap" label="When tapped" setOne={setOne} />
      <Does item={item} on="hold" label="When held" none="Nothing more." setOne={setOne} />
      <Line isTall label="A mark while">
        <ConditionChooser
          value={badge}
          none="It has no mark."
          onChange={(change, how) =>
            setOne(
              (now) => {
                const next = change(now.badge);
                return next === GONE ? undefined : put(now, "badge", next);
              },
              { ...how, as: how?.as && `badge ${how.as}` },
            )
          }
        />
      </Line>
    </>
  );
}
