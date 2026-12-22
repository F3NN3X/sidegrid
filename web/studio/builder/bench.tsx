import { type ReactNode, useCallback, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import type { Card, Widget } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { type State as Color, Dot } from "../../ui/dot.tsx";
import { Icon } from "../../ui/icon.tsx";
import { Segments } from "../../ui/segments.tsx";
import type { Around } from "../draw/around.ts";
import { type AsDisplay, useDrawn } from "../draw/drawn.ts";
import top from "../draw/line.module.css";
import { oneCard } from "../draw/one.ts";
import { lastOpen, ownOf } from "../draw/own.ts";
import { placesOfWidget } from "../draw/used.ts";
import { MINE } from "../files/whole.ts";
import { FormProvider } from "../form/around.tsx";
import type { Chosen } from "../form/settings.ts";
import { go } from "../frame/address.ts";
import { isKey, keysOf } from "../frame/keys/list.ts";
import { TEXTS, useKeys } from "../frame/keys.ts";
import { Layout } from "../frame/layout.tsx";
import { useOffers } from "../frame/search/offers.ts";
import { InTop } from "../frame/top.tsx";
import { CalledHere } from "../pick/value/now.ts";
import { originOf } from "../pick/widget/kinds.ts";
import canvas from "./canvas.module.css";
import { Canvas, type Seen, Trail } from "./canvas.tsx";
import styles from "./list.module.css";
import panel from "./panel.module.css";
import { PartPanel, useWrong, WholePanel } from "./panel.tsx";
import { FROM_SCRIPT, lineOf, listOf, type Part, partAt, pressed, register } from "./parts.ts";
import { sourceFor, writtenAs } from "./put.ts";
import { seatOf } from "./seat.ts";
import { placeNow } from "./still.ts";
import { Tree } from "./tree.tsx";
import { Values } from "./values.tsx";
import { useCalled, useFields } from "./words.ts";
import type { Work } from "./work.ts";

/** The part that is chosen. */
interface Kept {
  /** Where it stands in the widget as it was then. */
  at: string;
  widget: Widget;
  /** The part that was under the press, for the next one at the same place. */
  under?: string;
  /** It stays the same one wherever it goes. */
  id: number;
}

/** The same part in the widget as it is now. It goes when it isn't there any more, or can't be told from another. */
function followed({ at, widget, under, id }: Kept, now: Widget): Kept | undefined {
  const place = placeNow(widget, at, now);
  return place === undefined ? undefined : { at: place, widget: now, id, ...(place === at && { under }) };
}

const PLAIN: AsDisplay = { effects: "none" };
const NOTHING: readonly Seen[] = [];
const VALUES = 'nav input[type="search"]';

export interface BenchProps {
  work: Work;
  around: Around;
  /** The screen and the card that the user came from. */
  from: { screen?: string; card?: string };
  /** How it stands, in the top line. */
  saved: { color: Color; words: string };
  trouble?: string;
  /** What else is in the top line. */
  tools?: ReactNode;
  onSave: () => void;
}

/** The widget in three sizes, its parts on the left, and what can be said of the chosen one on the right. */
export function Bench({ work, around, from, saved, trouble, tools, onSave }: BenchProps) {
  const { name, widget, isMine } = work;
  // Before anything of it is drawn.
  useMemo(() => register(widget), [widget]);
  const places = useMemo(() => placesOfWidget(around, name), [around, name]);
  const screens = useMemo(() => ownOf(around).filter(({ id }) => around.screens.get(MINE + id)?.doc), [around]);
  const [wearer, setWearer] = useState(() => from.screen ?? places[0]?.id ?? lastOpen(screens)?.[0]);
  const on = screens.some(({ id }) => id === wearer) ? wearer : screens[0]?.id;
  const found = seatOf(work, around, on, on === from.screen ? from.card : undefined);
  // The same one as long as nothing of it is another: so nothing is drawn again for a card beside it.
  const last = useRef(found);
  if (JSON.stringify(last.current) !== JSON.stringify(found)) last.current = found;
  const seat = last.current;

  /** What is tried for its settings, beside what the card has. */
  const [tried, setTried] = useState<{ of: Card; chosen: Chosen | undefined }>();
  const chosenSettings =
    tried && tried.of.id === seat.card.id ? tried.chosen : (seat.card.settings as Chosen | undefined);
  const card = useMemo((): Card => {
    const { settings: _, ...rest } = seat.card;
    return { ...rest, ...(chosenSettings && { settings: chosenSettings as Card["settings"] }) };
  }, [seat, chosenSettings]);
  const onChosen = useCallback(
    (to: (now: Chosen | undefined) => Chosen | undefined) =>
      setTried((now) => {
        const had = now && now.of.id === seat.card.id ? now.chosen : (seat.card.settings as Chosen | undefined);
        return { of: seat.card, chosen: to(had) };
      }),
    [seat],
  );

  const wrong = useWrong(work, around.widgets.get(name)?.doc);
  const [kept, setChoice] = useState<Kept>();
  const choice = kept && kept.widget !== widget ? followed(kept, widget) : kept;
  if (choice !== kept) setChoice(choice);
  const count = useRef(0);
  const [tab, setTab] = useState<"parts" | "values">("parts");
  const [target, setTarget] = useState<string>();
  const [seen, setSeen] = useState<readonly Seen[]>(NOTHING);
  const [isTold, setTold] = useState(false);
  const part = widget.script ? undefined : partAt(widget, choice?.at);
  const line = part ? lineOf(widget, part.at) : [];
  const onPress = useCallback(
    (next: string | undefined) => {
      if (next?.startsWith(FROM_SCRIPT)) return;
      const id = ++count.current;
      setChoice((now) => {
        if (next === undefined) return undefined;
        const at = pressed(widget, next, now?.under, now?.at);
        return { at, widget, under: next, id: now?.at === at ? now.id : id };
      });
    },
    [widget],
  );
  const choose = useCallback(
    (at: string) => {
      const id = ++count.current;
      setChoice((now) => ({ at, widget, id: now?.at === at ? now.id : id }));
    },
    [widget],
  );
  const toValues = () => {
    flushSync(() => setTab("values"));
    document.querySelector<HTMLElement>(VALUES)?.focus();
  };
  const toParts = () => {
    flushSync(() => setTab("parts"));
    document.querySelector<HTMLElement>('nav [role="treeitem"][tabindex="0"]')?.focus();
  };
  const leave = () => (from.screen ? go("edit", from.screen) : go("widgets"));
  const save = () => (isMine ? undefined : onSave());

  useOffers([
    ...(work.canUndo ? [{ title: "Undo", run: work.undo }] : []),
    ...(work.canRedo ? [{ title: "Redo", run: work.redo }] : []),
  ]);
  // Also while something is typed.
  useKeys((event) => {
    if (!isKey(event, "save")) return;
    event.preventDefault();
    save();
  }, "dialog");
  useKeys((event) => {
    const does = isKey(event, "redo") ? work.redo : isKey(event, "undo") ? work.undo : undefined;
    if (does) {
      does();
      event.preventDefault();
    } else if (isKey(event, "back")) {
      if (tab === "values") toParts();
      else if (part) setChoice(undefined);
    } else if (isKey(event, "findValue") && !widget.script) {
      event.preventDefault();
      toValues();
    }
  }, TEXTS);

  const { width, height, worn } = seat;
  const screen = useMemo(() => oneCard(worn, card, width, height), [worn, card, width, height]);
  const drawn = useDrawn(screen, PLAIN);
  const whose =
    originOf(name) === "mine"
      ? "Yours"
      : originOf(name) === "sidegrid"
        ? "Of Sidegrid"
        : `From ${around.packages[name.split("/")[0] ?? ""] ?? name}`;
  const pages = places.map(({ title, pages, isEverywhere }) =>
    isEverywhere ? `${title}, on every page` : `${title} (${pages.map((page) => page.title).join(", ")})`,
  );
  const settings = { chosen: chosenSettings, onChosen };
  const source = sourceFor(name, widget);
  const inTop = (
    <InTop>
      <Button kind="bare" className={top.screens} onClick={leave}>
        {from.screen ? "Edit" : "Widgets"}
      </Button>
      <span className={top.next}>
        <Icon name="right" />
      </span>
      <h1 className={top.title}>
        <span className={top.where}>
          <b>{widget.title}</b>
          <small>{whose}</small>
        </span>
      </h1>
      <span className={top.space} />
      {tools}
      <p className={panel.saved} role="status" aria-label="How it is saved">
        <Dot state={saved.color} />
        <span>{saved.words}</span>
      </p>
      {!isMine && (
        <Button
          kind="main"
          disabled={!work.canUndo}
          tip={`A widget of your own with what you changed (${keysOf("save")})`}
          onClick={save}
        >
          Save as your own
        </Button>
      )}
      <Button kind="bare" icon="undo" tip={`Undo (${keysOf("undo")})`} disabled={!work.canUndo} onClick={work.undo} />
      <Button kind="bare" icon="redo" tip={`Redo (${keysOf("redo")})`} disabled={!work.canRedo} onClick={work.redo} />
    </InTop>
  );
  if (!drawn) return inTop;
  return (
    <FormProvider card={card} widget={widget} drawn={drawn}>
      {inTop}
      <Layout
        isCanvas
        list={
          // biome-ignore lint/a11y/noStaticElementInteractions: Escape in the search is heard here.
          <div
            className={styles.side}
            onKeyDown={(event) => {
              if (event.key !== "Escape" || tab !== "values") return;
              event.preventDefault();
              event.stopPropagation();
              toParts();
            }}
          >
            {!widget.script && (
              <Segments
                label="What is listed"
                options={[
                  { value: "parts", title: "Parts" },
                  { value: "values", title: "Values" },
                ]}
                value={tab}
                onValue={setTab}
              />
            )}
            <Listed work={work} part={part}>
              {tab === "values" && !widget.script ? (
                <Values
                  {...{ work, source }}
                  chosen={part}
                  connection={card.connection}
                  onTarget={setTarget}
                  onChoose={choose}
                />
              ) : (
                <Tree
                  {...{ widget, seen }}
                  chosen={part?.at}
                  onChoose={choose}
                  onEnter={() => document.querySelector<HTMLElement>('aside[aria-label="Details"]')?.focus()}
                />
              )}
            </Listed>
          </div>
        }
        details={
          <Listed work={work} part={part}>
            {(fields) =>
              part ? (
                <PartPanel
                  {...{ work, part, fields, ...settings }}
                  written={(id) => writtenAs(id, source, card.connection)}
                  onClose={() => setChoice(undefined)}
                  {...{ wrong, trouble }}
                />
              ) : (
                <WholePanel {...{ work, whose, wrong, trouble, ...settings }} />
              )
            }
          </Listed>
        }
        detailsOf={part ? `part ${choice?.id}` : "widget"}
      >
        <Canvas
          {...{ name, widget, seat, card, target, onPress }}
          on={MINE + (on ?? "none")}
          chosen={part?.at}
          onSeen={setSeen}
          before={
            isMine &&
            !isTold &&
            pages.length > 0 && (
              <div className={panel.note} role="note">
                <Icon name="info" />
                <p>{`It is on ${pages.join(" and ")}. What you change is seen there at once.`}</p>
                <Button onClick={() => setTold(true)}>All right</Button>
              </div>
            )
          }
        >
          {!widget.script && <Trail line={line} onChoose={choose} />}
          {screens.length > 0 && (
            <div className={canvas.wears}>
              <small>In the theme of</small>
              <Choice
                aria-label="In the theme of"
                value={on}
                options={screens.map(({ id, title }) => ({ value: id, title }))}
                onChange={({ target }) => setWearer(target.value)}
              />
            </div>
          )}
        </Canvas>
      </Layout>
    </FormProvider>
  );
}

/** What stands in it knows what the names are called where the chosen part stands. */
function Listed({
  work: { widget },
  part,
  children,
}: {
  work: Work;
  part: Part | undefined;
  children: ReactNode | ((fields: ReturnType<typeof useFields>) => ReactNode);
}) {
  const fields = useFields(part && listOf(widget, part.at));
  const called = useCalled(widget, fields);
  return <CalledHere value={called}>{typeof children === "function" ? children(fields) : children}</CalledHere>;
}
