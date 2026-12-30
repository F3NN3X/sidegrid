// Shared parts in the builder: what differs in one place, how one is made of a part, and what may differ in one that is changed.
import { useEffect, useMemo, useState } from "react";
import { isShared } from "../../engine/piece.ts";
import type { IconName, Piece, Widget } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Group } from "../../ui/details.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Field, Text } from "../../ui/field.tsx";
import list from "../../ui/list.module.css";
import { Note } from "../../ui/note.tsx";
import { Tick } from "../../ui/switch.tsx";
import { type Around, useAround } from "../draw/around.ts";
import { put } from "../files/fields.ts";
import { awayWith, useOnItsWay } from "../files/on-its-way.ts";
import { idOf, makeShared } from "../files/own.ts";
import { LONGEST, pathOf } from "../files/whole.ts";
import { useFormAround } from "../form/around.tsx";
import { Draft } from "../form/draft.tsx";
import { Line } from "../form/line.tsx";
import { say } from "../frame/messages.tsx";
import { OneValue, type SetSpec, TextWithValues } from "../pick/part/controls.tsx";
import type { Spec } from "../pick/part/parts.ts";
import {
  type Differs,
  differing,
  keyOf,
  MOST_TAKES,
  onlyOf,
  sharedFrom,
  takesOf,
  withoutTake,
} from "../pick/part/shared.ts";
import type { Fields } from "../pick/part/words.ts";
import { useNameOf } from "../pick/value/now.ts";
import { ask } from "../server.ts";
import { mistakesOf } from "./panel.tsx";
import styles from "./shared.module.css";
import type { Work } from "./work.ts";

interface TakesProps {
  spec: Spec;
  fields: Fields;
  written: (id: string) => string;
  setSpec: SetSpec;
}

/** What is said in this place, for all that may differ. Nothing for a part of the widget's own. */
export function Takes({ spec, ...rest }: TakesProps) {
  const pieces = useAround()?.pieces;
  if (!isShared(spec)) return null;
  const piece = pieces?.get(spec.piece)?.doc;
  // It was just made, and is on its way.
  if (!piece) return null;
  const { title, takes = [] } = piece;
  return (
    <Group title={title}>
      {takes.length === 0 && <small className={styles.about}>It is the same in every widget.</small>}
      {takes.map((take) => (
        <OneTake key={take.id} {...rest} {...{ take, piece }} given={spec.with?.[take.id]} />
      ))}
    </Group>
  );
}

interface TakeProps extends Omit<TakesProps, "spec"> {
  piece: Piece;
  take: NonNullable<Piece["takes"]>[number];
  given: string | undefined;
}

function OneTake({ piece, take, given, fields, written, setSpec }: TakeProps) {
  const { id, title, type, default: usual } = take;
  const now = given ?? usual;
  const only = useMemo(() => onlyOf(piece, id), [piece, id]);
  const set = (next: string | undefined, isTyped?: boolean) =>
    setSpec(
      (spec) => {
        const all = put((spec.with ?? {}) as Record<string, unknown>, id, next);
        return put(spec as Record<string, unknown>, "with", Object.keys(all).length > 0 ? all : undefined) as Spec;
      },
      isTyped ? { as: `with ${id}`, isTyped } : undefined,
    );
  return (
    <Line label={title} isTall onReset={given === undefined || usual === undefined ? undefined : () => set(undefined)}>
      <div className={styles.control}>
        {type === "value" ? (
          <OneValue value={now} {...{ fields, only }} onValue={(next) => set(next === now ? next : written(next))} />
        ) : (
          <TextWithValues value={now} isNeeded {...{ fields, written }} onValue={(next) => set(next ?? "", true)} />
        )}
      </div>
    </Line>
  );
}

interface MakeProps {
  part: Spec;
  /** What it is called to begin with. */
  called: string;
  icon: IconName | undefined;
  around: Around;
  /** It is there. What stands in the place of the part now. */
  onMade: (id: string, piece: Piece, element: Spec) => void;
  onClose: () => void;
}

/** Makes a shared part of a part: its name, and what may be another one in each widget. */
export function MakeShared({ part, called, icon, around, onMade, onClose }: MakeProps) {
  const { names } = useFormAround();
  const nameOf = useNameOf();
  const isKnown = useMemo(() => (name: string) => names.about(name) !== undefined, [names]);
  // As it was when this was opened.
  const [found] = useState(() => differing(part, isKnown));
  const all = "all" in found ? found.all : [];
  const [off, setOff] = useState<ReadonlySet<string>>(() => new Set(tooMany(all).map(keyOf)));
  const [title, setTitle] = useState(called.slice(0, LONGEST));
  const [why, setWhy] = useState<string>();
  const { isBusy, isAway, isHeld, isOpen, begin, onAway, end } = useOnItsWay();
  const picked = all.filter((one) => one.isFixed || !off.has(keyOf(one)));
  const name = title.trim();
  const canMake = !("why" in found) && name !== "" && picked.length <= MOST_TAKES;
  const submit = async () => {
    if (!canMake || isBusy) return;
    begin();
    setWhy(undefined);
    const { piece, element } = sharedFrom(part, { title: name, icon, differs: picked, isKnown });
    const made = await makeShared(piece, around, onAway);
    if ("why" in made) {
      if (!isOpen.current) return say(`Couldn't create ${name}. ${made.why}`);
      end();
      return setWhy(`Couldn't create it. ${made.why}`);
    }
    if (!isOpen.current) return say(`Created ${name}. Find it in Widgets.`);
    const id = idOf(made.name);
    onMade(id, piece, element(id));
  };
  const line = (one: Differs) => {
    const key = keyOf(one);
    return (
      <Tick
        key={key}
        checked={one.isFixed || !off.has(key)}
        disabled={one.isFixed}
        onChange={({ target }) =>
          setOff((now) => new Set(target.checked ? [...now].filter((other) => other !== key) : [...now, key]))
        }
      >
        {`${one.title}: ${one.type === "text" ? `“${one.is}”` : nameOf(one.is)}`}
      </Tick>
    );
  };
  const fixed = all.filter((one) => one.isFixed);
  const free = all.filter((one) => !one.isFixed);
  return (
    <Dialog
      help="own-widgets/shared-parts"
      title="Make shared part"
      onClose={() => isHeld || onClose()}
      foot={
        <>
          <Button onClick={onClose} disabled={isHeld}>
            {isAway || "why" in found ? "Close" : "Cancel"}
          </Button>
          {!("why" in found) && (
            <Button kind="main" disabled={!canMake || isBusy} onClick={() => void submit()}>
              {isBusy ? "Creating…" : "Create"}
            </Button>
          )}
        </>
      }
    >
      {"why" in found ? (
        <Note>
          <p>This part can't be shared.</p>
          <p>{found.why}</p>
        </Note>
      ) : (
        <>
          <p>Use it in several widgets and change it in one place. This widget looks the same afterwards.</p>
          <Field label="Name">
            <Text
              value={title}
              maxLength={LONGEST}
              onChange={({ target }) => setTitle(target.value)}
              onKeyDown={(event) => event.key === "Enter" && void submit()}
            />
          </Field>
          {free.length > 0 && (
            <fieldset className={styles.differs}>
              <legend>May differ per widget</legend>
              {free.map(line)}
            </fieldset>
          )}
          {fixed.length > 0 && (
            <fieldset className={styles.differs}>
              <legend>Chosen in each widget, because only this one has it</legend>
              {fixed.map(line)}
            </fieldset>
          )}
          {picked.length > MOST_TAKES && <Note kind="alert">{`At most ${MOST_TAKES} can differ. Clear some.`}</Note>}
        </>
      )}
      {isAway && <Note kind="alert">{awayWith("the shared part")}</Note>}
      {why && <Note kind="alert">{why}</Note>}
    </Dialog>
  );
}

/** Those that are one too many to begin with. */
function tooMany(all: readonly Differs[]): Differs[] {
  const room = MOST_TAKES - all.filter((one) => one.isFixed).length;
  return all.filter((one) => !one.isFixed).slice(room);
}

/** The first thing that is wrong in each widget that uses this shared part, now that it is another one. */
function useUnfit(id: string, { pieces, usedIn, widgets }: Around): { title: string; problem: string }[] {
  const [unfit, setUnfit] = useState<{ title: string; problem: string }[]>([]);
  const used = usedIn[id];
  const versions = [pieces.get(id), ...(used ?? []).map((name) => widgets.get(name))].map((one) => one?.version).join();
  // biome-ignore lint/correctness/useExhaustiveDependencies: each saved version is looked at once.
  useEffect(() => {
    let isOver = false;
    const look = async () => {
      const found: typeof unfit = [];
      for (const name of used ?? []) {
        const answer = await ask(pathOf("widgets", idOf(name)));
        if (isOver) return;
        if (!answer.ok) continue;
        const widget = (await answer.json()) as Widget;
        const [first] = await mistakesOf("widgets", idOf(name), widget);
        if (first) found.push({ title: widget.title, problem: first.problem });
      }
      if (!isOver) setUnfit(found);
    };
    const timer = setTimeout(() => look().catch(() => {}), 500);
    return () => {
      isOver = true;
      clearTimeout(timer);
    };
  }, [id, versions, used]);
  return unfit;
}

/** Said while a shared part is changed, when a widget can't have it like this. */
export function NoLongerFits({ id, around }: { id: string; around: Around }) {
  const unfit = useUnfit(id, around);
  if (unfit.length === 0) return null;
  return (
    <Note kind="alert">
      <p>It no longer fits everywhere. Undo the change, or correct it in these widgets:</p>
      <ul className={list.told}>
        {unfit.map(({ title, problem }) => (
          <li key={title}>{`${title}: ${problem}`}</li>
        ))}
      </ul>
    </Note>
  );
}

interface MayDifferProps {
  work: Work;
  /** The names of the widgets that say their own, for each. */
  given: Readonly<Record<string, readonly string[]>>;
}

/** What may differ in the shared part that is changed, with what it is when nobody says anything. */
export function MayDiffer({ work, given }: MayDifferProps) {
  const { widget, change } = work;
  const [asked, setAsked] = useState<{ id: string; title: string; count: number }>();
  const same = (id: string) => change((now) => withoutTake(now, id), { isWhole: true });
  const nameOf = useNameOf();
  const takes = takesOf(widget);
  return (
    <Group title="May differ per widget">
      {takes.length === 0 && (
        <small className={styles.about}>
          Nothing yet. Select a part, and then “May differ per widget” beside a value or a text.
        </small>
      )}
      <ul className={styles.takes}>
        {takes.map(({ id, title, type, default: usual }) => (
          <li key={id}>
            <Draft
              aria-label={`Name of ${title}`}
              value={title}
              maxLength={LONGEST}
              wrong={(typed) => (typed.trim() ? undefined : "It needs a name.")}
              onValue={(next) =>
                change(
                  (now) =>
                    ({
                      ...now,
                      takes: takesOf(now).map((one) => (one.id === id ? { ...one, title: next } : one)),
                    }) as typeof now,
                  { as: `take ${id}`, isTyped: true },
                )
              }
            />
            <Button
              kind="bare"
              icon="close"
              tip={
                usual === undefined
                  ? "Each widget has its own, so it can't be the same"
                  : `Same in all widgets: ${title}`
              }
              disabled={usual === undefined}
              onClick={() => {
                const count = given[id]?.length ?? 0;
                if (count > 0) setAsked({ id, title, count });
                else same(id);
              }}
            />
            <small>
              {usual === undefined ? "Chosen in each widget" : type === "text" ? `“${usual}”` : nameOf(usual)}
            </small>
          </li>
        ))}
      </ul>
      {asked && (
        <Dialog
          title={`Same “${asked.title}” in all widgets?`}
          onClose={() => setAsked(undefined)}
          foot={
            <>
              <Button onClick={() => setAsked(undefined)}>Cancel</Button>
              <Button
                kind="main"
                onClick={() => {
                  same(asked.id);
                  setAsked(undefined);
                }}
              >
                Same in all
              </Button>
            </>
          }
        >
          <p>
            {asked.count === 1
              ? "1 widget has its own. It will show the same as the others."
              : `${asked.count} widgets have their own. They will show the same as the others.`}
          </p>
          <p>Undo gives them their own again.</p>
        </Dialog>
      )}
    </Group>
  );
}
