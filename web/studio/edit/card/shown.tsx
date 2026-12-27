import { useCallback } from "react";
import type { Look } from "../../../engine/values/readers.ts";
import type { Card, Widget } from "../../../formats/types.ts";
import { Choice } from "../../../ui/choice.tsx";
import { Tick } from "../../../ui/switch.tsx";
import { useFormAround, useRead } from "../../form/around.tsx";
import { Fold } from "../../form/fold.tsx";
import { Line } from "../../form/line.tsx";
import { Ordered } from "../../form/ordered.tsx";
import { orNone, put } from "./changes.ts";
import type { SetCard } from "./panel.tsx";
import { partsOn } from "./parts.ts";
import styles from "./shown.module.css";
import { ValueFields } from "./value.tsx";
import { type Shown, shownOn } from "./values.ts";

interface Props {
  card: Card;
  widget: Widget | undefined;
  setCard: SetCard;
}

interface Box {
  width: number;
  height: number;
}

const USUAL = "";
const LONG = [
  { value: USUAL, title: "As the widget has it" },
  { value: "more", title: "Say how many more" },
  { value: "turn", title: "Turn the pages" },
  { value: "scroll", title: "Scroll with a finger" },
  { value: "cut", title: "Leave out the rest" },
];

/** What is on the card and what isn't, and what a long list does. */
export function Parts({ card, widget, setCard, box }: Props & { box: Box }) {
  const { overflow } = card;
  const { names } = useFormAround();
  const { width, height } = box;
  const read = useCallback(
    (look: Look) => partsOn(card, widget, { width, height }, names, look),
    [card, widget, width, height, names],
  );
  const { parts, gone, hasList } = useRead(read);
  if (parts.length === 0 && gone.length === 0 && !hasList && overflow === undefined) return null;
  // One that isn't among them stays left out until the user takes it back.
  const lost = gone.map((id) => ({ title: `${id} isn't there any more`, ids: [id], isShown: false }));
  const show = (ids: readonly string[], isOn: boolean) =>
    setCard((now) => {
      const others = (now.hide ?? []).filter((one) => !ids.includes(one));
      return put(now, "hide", isOn ? (others.length > 0 ? others : undefined) : [...others, ids[0] as string]);
    });
  const all = [...parts, ...lost];
  const changed = all.filter(({ isShown }) => !isShown).length + (overflow === undefined ? 0 : 1);
  return (
    <Fold id="card.parts" title="What is on it" changed={changed}>
      {all.length > 0 && (
        <div className={styles.parts}>
          {all.map(({ title, ids, isShown }) => (
            <Tick key={title} checked={isShown} onChange={({ target }) => show(ids, target.checked)}>
              {title}
            </Tick>
          ))}
        </div>
      )}
      {(hasList || overflow !== undefined) && (
        <Line isWide label="A long list">
          <Choice
            options={LONG}
            value={overflow ?? USUAL}
            onChange={({ target }) =>
              setCard((now) => put(now, "overflow", (target.value || undefined) as Card["overflow"]))
            }
          />
        </Line>
      )}
    </Fold>
  );
}

/** Each number on the card, to be told otherwise there. */
export function Values({ card, widget, setCard, box }: Props & { box: Box }) {
  const changed = Object.keys(card.values ?? {}).length;
  return (
    <Fold id="card.values" title="Units, limits and names of values" changed={changed}>
      <List {...{ card, widget, setCard, box }} />
    </Fold>
  );
}

function List({ card, widget, setCard, box }: Parameters<typeof Values>[0]) {
  const { names } = useFormAround();
  const { width, height } = box;
  const read = useCallback(
    (look: Look) => shownOn(card, widget, { width, height }, names, look),
    [card, widget, width, height, names],
  );
  const all = useRead(read);
  if (all.length === 0) return <small className={styles.none}>There is no number on it now.</small>;
  return (
    <Ordered
      label="Values on the card"
      items={all}
      nameOf={(one) => (one as Shown).name}
      say={(one) => {
        const { name, title, of } = one as Shown;
        const change = card.values?.[name];
        const about = [of, change && "changed"].filter(Boolean).join(", ");
        return { title: change?.label || title, about: about || undefined };
      }}
      inside={(one) => {
        const shown = one as Shown;
        const { name } = shown;
        return (
          <ValueFields
            shown={shown}
            change={card.values?.[name]}
            onChange={(becomes, how) =>
              setCard(
                (now) => {
                  const next = orNone(becomes(now.values?.[name] ?? {}));
                  return put(now, "values", orNone(put(now.values ?? {}, name, next)));
                },
                { ...how, as: how.as && `${name} ${how.as}` },
              )
            }
          />
        );
      }}
    />
  );
}
