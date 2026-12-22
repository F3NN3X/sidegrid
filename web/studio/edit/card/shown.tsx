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
import styles from "./shown.module.css";
import { ValueFields } from "./value.tsx";
import { LISTS, type Shown, shownOn } from "./values.ts";

interface Props {
  card: Card;
  widget: Widget | undefined;
  setCard: SetCard;
}

/** Every object in a widget's file. */
function* objects(node: unknown): Generator<Record<string, unknown>> {
  if (!node || typeof node !== "object") return;
  if (!Array.isArray(node)) yield node as Record<string, unknown>;
  for (const one of Object.values(node)) yield* objects(one);
}

/** The parts that can be left out, by id: those the card would have without any left out. */
function partsOf(widget: Widget | undefined): Map<string, string> {
  const all = new Map<string, string>();
  for (const { id, optional } of objects([widget?.view, widget?.layouts, widget?.details]))
    if (typeof id === "string" && typeof optional === "string" && !all.has(id)) all.set(id, optional);
  return all;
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
export function Parts({ card: { hide = [], overflow }, widget, setCard }: Props) {
  const parts = partsOf(widget);
  const hasList = [...objects([widget?.view, widget?.layouts])].some((one) => LISTS.some((kind) => kind in one));
  // One that isn't among them stays left out until the user takes it back.
  const gone = hide.filter((id) => !parts.has(id)).map((id): [string, string] => [id, `${id} isn't there any more`]);
  if (parts.size === 0 && gone.length === 0 && !hasList && overflow === undefined) return null;
  const show = (id: string, isOn: boolean) =>
    setCard((now) => {
      const others = (now.hide ?? []).filter((one) => one !== id);
      return put(now, "hide", isOn ? (others.length > 0 ? others : undefined) : [...others, id]);
    });
  return (
    <Fold id="card.parts" title="What is on it" changed={hide.length + (overflow === undefined ? 0 : 1)}>
      {parts.size + gone.length > 0 && (
        <div className={styles.parts}>
          {[...parts, ...gone].map(([id, title]) => (
            <Tick key={id} checked={!hide.includes(id)} onChange={({ target }) => show(id, target.checked)}>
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
export function Values({ card, widget, setCard, box }: Props & { box: { width: number; height: number } }) {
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
