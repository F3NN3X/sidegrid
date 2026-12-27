import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Drawn } from "../../../engine/source.ts";
import type { Island, Screen, Widget, WireDisplay } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Entry } from "../../../ui/list.tsx";
import { Empty, Note } from "../../../ui/note.tsx";
import { Switch } from "../../../ui/switch.tsx";
import { useAround } from "../../draw/around.ts";
import { type AsDisplay, useDrawn } from "../../draw/drawn.ts";
import { lastOpen, type OwnScreen, ownOf } from "../../draw/own.ts";
import { Saved } from "../../draw/saved.tsx";
import { At, Old } from "../../draw/where.tsx";
import type { Doc, How, State } from "../../files/document.ts";
import { MINE } from "../../files/names.ts";
import { troubleOf } from "../../files/trouble.ts";
import { useFile } from "../../files/use.ts";
import { FormProvider } from "../../form/around.tsx";
import { go, replace } from "../../frame/address.ts";
import { lookUntil, useDisplays } from "../../frame/displays.ts";
import { Layout } from "../../frame/layout.tsx";
import type { SectionProps } from "../../frame/sections.ts";
import { InTop, Top } from "../../frame/top.tsx";
import { Waiting } from "../../frame/waiting.tsx";
import { useStands } from "../../pick/rules/stands.ts";
import { NONE } from "../alerts/changes.ts";
import { Tabs } from "../tabs.tsx";
import { UndoButtons, useUndo } from "../undo.tsx";
import { AlertsPart, comeTo } from "./alerts.tsx";
import { type OnIsland, onIsland, setOn } from "./changes.ts";
import { IdlePart } from "./idle.tsx";
import styles from "./island.module.css";
import { LookPart } from "./look.tsx";
import { PlacePart } from "./place.tsx";
import { type Looked, Preview } from "./preview.tsx";
import { RulesPart } from "./rules.tsx";

export interface Fields {
  island: Island;
  onIsland: (change: OnIsland, how?: How) => void;
}

const USUAL: AsDisplay = {};
/** It stands on no card. */
const [NO_CARD, NO_WIDGET] = [{ id: "", widget: "" }, {} as Widget];
const NO_ISLAND: Island = { off: true };

/** The island of each screen. The address names the screen: `#rules/island/desk`. */
export function IslandTab({ rest: [id] }: SectionProps) {
  const around = useAround();
  const screens = useMemo(() => around && ownOf(around), [around]);
  useEffect(() => {
    const last = id ? undefined : screens && lastOpen(screens);
    if (last) replace("rules", "island", last[0]);
  }, [id, screens]);
  if (screens && id) return <Opened key={id} id={id} screens={screens} />;
  if (screens?.length !== 0) return <Instead />;
  return (
    <Instead title="You have no screen yet">
      <p>The island is a small sign on a screen that says what happens. Make a screen first.</p>
      <Button onClick={() => go("screens")}>Go to Screens</Button>
    </Instead>
  );
}

/** Instead of the island, with a title. Without one it is on its way. */
function Instead({ title, children }: { title?: string; children?: ReactNode }) {
  return (
    <>
      <Top title="Rules" />
      <Layout list={<Tabs on="island" />}>
        {title ? (
          <Empty icon="dock" title={title}>
            {children}
          </Empty>
        ) : (
          <Waiting />
        )}
      </Layout>
    </>
  );
}

function Opened({ id, screens }: { id: string; screens: OwnScreen[] }) {
  const { file, ...state } = useFile("screens", id);
  const { doc: screen, is, why } = state;
  const drawn = useDrawn(screen, USUAL);
  useUndo(file, state);
  if (is === "missing") return <Instead title="This screen isn't there any more" />;
  if (is === "broken") return <Instead title="This screen can't be opened">{why && <p>{why}</p>}</Instead>;
  if (!screen || !drawn) return <Instead />;
  const trouble = troubleOf(state);
  return (
    <>
      <Line {...{ id, state, file, screen, screens }} />
      <Layout
        list={
          <>
            <Tabs on="island" />
            <h2 className={styles.screens}>On which screen</h2>
            {screens.map((one) => (
              <Entry
                key={one.id}
                title={one.id === id ? screen.title : one.title}
                on={one.id === id}
                onChoose={() => go("rules", "island", one.id)}
              />
            ))}
          </>
        }
      >
        <FormProvider card={NO_CARD} widget={NO_WIDGET} drawn={drawn} pages={screen.pages}>
          <Middle {...{ id, file, screen, is, drawn }}>{trouble && <Note kind="alert">{trouble}</Note>}</Middle>
        </FormProvider>
      </Layout>
    </>
  );
}

interface MiddleProps {
  id: string;
  file: Doc<Screen>;
  screen: Screen;
  is: State<Screen>["is"];
  drawn: Drawn;
  children: ReactNode;
}

function Middle({ id, file, screen, is, drawn, children }: MiddleProps) {
  const name = `${MINE}${id}`;
  const { island = NO_ISLAND } = screen;
  const displays = useDisplays();
  const its = Array.isArray(displays) ? (displays as WireDisplay[]).filter((one) => one.screen === name) : undefined;
  const now = its?.find(({ connections }) => connections > 0)?.page;
  const page = screen.pages.find((one) => one.id === now) ?? screen.pages[0];
  const { doc: settings } = useFile("displays");
  const without = settings?.displays.filter(({ island }) => island === false).map(({ id }) => id) ?? [];
  const picture = useRef<HTMLElement>(null);
  const { doc: alerts } = useFile("alerts", undefined, NONE);
  const come = useMemo(() => alerts && comeTo(alerts, name), [alerts, name]);
  const [stands] = useStands(name, island.rules ?? [], is);
  const [looked, setLooked] = useState<Looked>({ at: "idle", turn: 1 });
  const [open, setOpen] = useState<string>();
  const onLooked = useCallback((next: Partial<Looked>) => {
    const isAgain = next.at === "alert";
    setLooked((before) => ({ ...before, ...next, turn: before.turn + (isAgain ? 1 : 0) }));
  }, []);
  /** Changes it, and shows above what that is seen in. */
  const changing = (at?: Looked["at"]) => (change: OnIsland, how?: How) => {
    file.change(onIsland(change), how);
    if (at) onLooked({ at });
  };
  const change = changing();
  /** It was just switched on: whether a display shows it is only known once that is saved and the display has it. */
  const [isNew, setNew] = useState(false);
  const [wasOff, setWasOff] = useState(island.off === true);
  if (wasOff !== (island.off === true)) {
    setWasOff(!wasOff);
    setNew(wasOff);
  }
  useEffect(() => {
    if (!isNew || is !== "saved") return;
    let isOver = false;
    const all = lookUntil((all) => all.every((one) => one.screen !== name || one.island));
    void all.finally(() => isOver || setNew(false));
    return () => {
      isOver = true;
    };
  }, [isNew, is, name]);
  const bare = screen.pages.filter((one) => one.island === false);
  /** In a low window the picture has gone up with the rest. */
  const show = (rule: string) => {
    onLooked({ at: "rule", rule });
    picture.current?.scrollIntoView({ block: "nearest" });
  };
  const isTrue = (rule: string) => stands?.island.some((one) => one.rule.id === rule && one.holds) === true;
  return (
    <div className={styles.middle} data-help="island">
      <header className={styles.head}>
        <div>
          <h2>{`Island of ${screen.title}`}</h2>
          <Whose {...{ its, without, isNew }} isOff={island.off === true} />
          {bare.length > 0 && <p>{`It isn't on ${bare.map(({ title }) => `“${title}”`).join(", ")}.`}</p>}
        </div>
        <div className={styles.on}>
          <span aria-hidden="true">Show the island</span>
          <Switch
            aria-label="Show the island"
            checked={!island.off}
            onChange={({ target }) => change(setOn(target.checked))}
          />
        </div>
      </header>
      {children}
      {island.off && (
        <Note>
          <p>
            The island is off on this screen, so no display has it. <b>Show the island</b> switches it on, and so does a
            rule that is ready.
          </p>
        </Note>
      )}
      {page && (
        <Preview
          {...{ name, screen, page, island, looked, onLooked, isTrue, picture }}
          alert={come?.find((one) => !one.off)}
        />
      )}
      <Part title="Where it is">
        <PlacePart {...{ island }} onIsland={change} />
      </Part>
      <Part
        title="What it shows by itself"
        about="The first one that is true is there. An alert comes before all of them."
      >
        <RulesPart
          {...{ island, stands, is, name, open, without, onLooked }}
          onIsland={change}
          onOpen={setOpen}
          onShow={show}
        />
      </Part>
      <Part title="When nothing happens">
        <IdlePart {...{ island }} onIsland={changing("idle")} />
      </Part>
      <Part title="How it looks">
        {page && <LookPart {...{ name, screen, page, drawn, island }} onIsland={change} />}
      </Part>
      <Part title="Alerts">
        <AlertsPart {...{ island }} alerts={come} isAllOff={alerts?.off === true} onIsland={changing("alert")} />
      </Part>
    </div>
  );
}

function Part({ title, about, children }: { title: string; about?: string; children: ReactNode }) {
  return (
    <section className={styles.part} aria-label={title}>
      <h3>{title}</h3>
      {about && <p className={styles.dim}>{about}</p>}
      {children}
    </section>
  );
}

interface WhoseProps {
  its: readonly WireDisplay[] | undefined;
  /** The displays whose own settings have no island. */
  without: readonly string[];
  /** It is off on the screen itself. */
  isOff: boolean;
  /** It was just switched on, and the displays haven't said yet whether they show it. */
  isNew: boolean;
}

/** On which displays it is, and what is in the way on the others. */
function Whose({ its, without, isOff, isNew }: WhoseProps) {
  const off = its?.filter(({ id }) => without.includes(id)) ?? [];
  const on = its?.filter(({ id }) => !without.includes(id));
  const hidden = isOff || isNew ? [] : (on ?? []).filter(({ island }) => !island);
  return (
    <>
      {(off.length === 0 || (on && on.length > 0)) && <p>{whoseIs(on)}</p>}
      {off.map(({ id, title }) => (
        <div key={id} className={styles.off}>
          <p>{`${title} shows this screen, but the island is switched off for that display.`}</p>
          <Button onClick={() => go("screens", "display", id)}>{`Settings of ${title}`}</Button>
        </div>
      ))}
      {hidden.map(({ id, title }) => (
        <p key={id}>{`Somebody has hidden it on ${title}. The same key or swipe there shows it again.`}</p>
      ))}
    </>
  );
}

/** On which displays it is, in a sentence. */
function whoseIs(its: readonly WireDisplay[] | undefined): string {
  if (!its) return "Which displays show this screen, nobody can say now.";
  if (its.length === 0) return "No display shows this screen now.";
  const names = its.map(({ title, connections }) => (connections > 0 ? title : `${title} (off now)`));
  return `For ${names.join(", ")}: ${its.length === 1 ? "it shows" : "they show"} this screen.`;
}

interface LineProps {
  id: string;
  state: State<Screen>;
  file: Doc<Screen>;
  screen: Screen;
  screens: OwnScreen[];
}

/** Which screen it is about, whether it is saved, and the way back. */
function Line({ id, state, file, screen, screens }: LineProps) {
  const items = screens.map((one) => ({
    id: one.id,
    title: one.id === id ? screen.title : one.title,
    on: one.id === id,
    onChoose: () => go("rules", "island", one.id),
  }));
  return (
    <InTop>
      <At title={screen.title} about="Island of this screen" items={items} />
      <span className={styles.space} />
      {state.hasOld && <Old onTake={() => file.takeOld()} onDrop={() => file.dropOld()} what="screen" />}
      <Saved
        state={state}
        screen={state.checked ?? screen}
        name={`${MINE}${id}`}
        onGo={(to, card) => go("edit", id, to, ...(card ? [card] : []))}
      />
      <UndoButtons {...{ file, state }} />
    </InTop>
  );
}
