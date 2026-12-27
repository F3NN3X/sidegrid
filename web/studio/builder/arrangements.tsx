import { useMemo, useState } from "react";
import type { Pick, Widget } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Group } from "../../ui/details.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Field, Text } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import { NumberField } from "../../ui/number.tsx";
import { orNone, put } from "../files/fields.ts";
import { LONGEST } from "../files/names.ts";
import { useFormAround } from "../form/around.tsx";
import { Line } from "../form/line.tsx";
import { Ordered } from "../form/ordered.tsx";
import { changeItem, GONE, type ListChange } from "../form/settings.ts";
import { useUnsaved } from "../frame/unsaved.tsx";
import { ConditionChooser, useTell } from "../pick/condition/condition.tsx";
import { inWords } from "../pick/condition/sentence.ts";
import { Offered } from "../pick/value/now.ts";
import type { Arranged, Which } from "./canvas.tsx";
import {
  addArrangement,
  arrangementsOf,
  belowInWords,
  calledOf,
  railInWords,
  removeArrangement,
  settingsForPick,
  VIEW,
  whyFull,
  withPicks,
} from "./layouts.ts";
import { Full } from "./own-settings.tsx";
import styles from "./panel.module.css";
import type { Work } from "./work.ts";

interface Props {
  work: Work;
  arranged: Arranged;
  isOnPage: boolean;
  /** The one that every size shows now, as the user asked for it. */
  shown: string | undefined;
  onShow: (id: string | undefined) => void;
}

/** Which arrangements there are, and when each is used. The first that fits is the one. */
export function Arrangements({ work, arranged, isOnPage, shown, onShow }: Props) {
  const { widget, change } = work;
  const [isAdding, setAdding] = useState(false);
  const tell = useTell();
  const all = arrangementsOf(widget);
  const { pick = [] } = widget;
  const onPicks = (to: ListChange) =>
    change((now) => {
      const next = to(now.pick ?? []);
      return next === GONE ? undefined : withPicks(now, next as Pick[]);
    });
  const full = whyFull(widget);
  const usedBy = (id: string) =>
    Object.entries({ small: "smallest", page: isOnPage ? "on your page" : "usual", large: "large" }).flatMap(
      ([which, title]) => (arranged.by[which as Which] === id ? [title] : []),
    );
  const whenOf = (one: Pick) => {
    const parts = [
      railInWords(one),
      belowInWords(one) && `on a card ${belowInWords(one)}`,
      one.if && `while ${inWords(one.if, tell)}`,
    ];
    return parts.filter(Boolean).join(", and ");
  };
  return (
    <Group title="Arrangements">
      <small className={styles.about}>
        How its parts lie, for cards of another size. A change to one of them doesn't reach the others.
      </small>
      <ul className={styles.arrangements}>
        {all.map((id) => {
          const by = usedBy(id);
          const isPicked = id === VIEW || pick.some(({ use }) => use === id);
          return (
            <li key={id}>
              <span>
                <b>{calledOf(id)}</b>
                <small>
                  {shown === id
                    ? "Every size shows it now"
                    : by.length > 0
                      ? `Used now by: ${by.join(", ")}`
                      : isPicked
                        ? "No size here uses it now"
                        : "Only on a card that chose it"}
                </small>
              </span>
              <Button aria-pressed={shown === id} onClick={() => onShow(shown === id ? undefined : id)}>
                {shown === id ? "Stop" : "Show"}
              </Button>
              {id !== VIEW && (
                <Button
                  kind="bare"
                  icon="trash"
                  tip={`Delete ${calledOf(id)}`}
                  onClick={() => change((now) => removeArrangement(now, id), { isWhole: true })}
                />
              )}
            </li>
          );
        })}
      </ul>
      {pick.length > 0 && (
        <>
          <small className={styles.about}>
            When each is used. The first that fits counts, and otherwise the usual one:
          </small>
          <Ordered
            label="When each is used"
            items={pick}
            say={(one) => ({ title: calledOf((one as Pick).use), about: whenOf(one as Pick) })}
            isChanged={(a, b) => (a as Pick).use === (b as Pick).use}
            onChange={onPicks}
            inside={(one, at) => (
              <When
                widget={widget}
                pick={one as Pick}
                // One that says nothing of when can't be in the file.
                onChange={(next) => (next.below || next.if || next.rail) && onPicks(changeItem(one, at, next))}
              />
            )}
          />
        </>
      )}
      <Buttons>
        <Button icon="plus" disabled={full !== undefined} onClick={() => setAdding(true)}>
          Add an arrangement
        </Button>
      </Buttons>
      {full && <Full>{full}</Full>}
      {isAdding && (
        <NewArrangement
          work={work}
          from={shown ?? arranged.now ?? VIEW}
          onMade={(id) => {
            setAdding(false);
            onShow(id);
          }}
          onClose={() => setAdding(false)}
        />
      )}
    </Group>
  );
}

type Side = "width" | "height";
const withSide = (pick: Omit<Pick, "use">, side: Side, px: number | undefined) =>
  put(pick, "below", orNone(put(pick.below ?? {}, side, px)));

interface WhenProps<T> {
  widget: Widget;
  pick: T;
  onChange: (next: T) => void;
}

/** The sizes and the setting that it is for. */
function When<T extends Omit<Pick, "use">>({ widget, pick, onChange }: WhenProps<T>) {
  const { names } = useFormAround();
  const offered = useMemo(() => settingsForPick(widget, names.settings()), [widget, names]);
  const side = (side: Side, label: string) => (
    <Line label={label}>
      <NumberField
        className={styles.number}
        value={pick.below?.[side]}
        min={1}
        max={10_000}
        onValue={(px) => onChange(withSide(pick, side, px) as T)}
      />
    </Line>
  );
  return (
    <>
      {side("width", "Narrower than, in px")}
      {side("height", "Lower than, in px")}
      <Line label="While a setting says so" isTall hint="Only by a setting: a value that changes would make it jump.">
        <Offered value={offered}>
          {offered.length === 0 && !pick.if ? (
            <small className={styles.about}>It has no setting that can say so.</small>
          ) : (
            <ConditionChooser
              value={pick.if}
              none="Whatever its settings are."
              onChange={(to) => {
                const next = to(pick.if);
                if (next !== GONE) onChange(put(pick, "if", next as T["if"]));
              }}
            />
          )}
        </Offered>
      </Line>
    </>
  );
}

/** A copy of the one that is shown, to change from there. */
function NewArrangement(props: { work: Work; from: string; onMade: (id: string) => void; onClose: () => void }) {
  const { work, from, onMade, onClose } = props;
  const { usual, min } = work.widget.size ?? {};
  const half = Math.round(((min?.width ?? 160) + (usual?.width ?? 320)) / 2);
  const [title, setTitle] = useState("Small");
  const isMade = useUnsaved("arrangement", () => title !== "Small");
  const [when, setWhen] = useState<Omit<Pick, "use">>({ below: { width: half } });
  const isSaid = when.below !== undefined || when.if !== undefined;
  const make = () => {
    if (!title.trim() || !isSaid) return;
    let id: string | undefined;
    work.change(
      (now) => {
        const made = addArrangement(now, from, title.trim(), when);
        id = made?.id;
        return made?.widget;
      },
      { isWhole: true },
    );
    if (!id) return;
    isMade();
    onMade(id);
  };
  return (
    <Dialog
      title="Add an arrangement"
      onClose={onClose}
      foot={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button kind="main" disabled={!title.trim() || !isSaid} onClick={make}>
            Add it
          </Button>
        </>
      }
    >
      <p>{`It begins as a copy of “${calledOf(from)}”. What you change in it then changes only there.`}</p>
      <Field label="Its name">
        <Text value={title} maxLength={LONGEST - 20} onChange={({ target }) => setTitle(target.value)} />
      </Field>
      <When widget={work.widget} pick={when} onChange={setWhen} />
      {!isSaid && <Note kind="alert">Say when it is used: below a size, or by a setting.</Note>}
    </Dialog>
  );
}
