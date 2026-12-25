import { type CSSProperties, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Size } from "../../../engine/grid/place.ts";
import type { Source } from "../../../engine/source.ts";
import type { Theme, Widget, WireMarketPackage, WireMarketTry } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { Empty } from "../../../ui/note.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { Tick } from "../../../ui/switch.tsx";
import { type Around, useAround } from "../../draw/around.ts";
import { clashes, colorsOf } from "../../draw/behind.ts";
import { Drawing } from "../../draw/drawing.tsx";
import { type AsDisplay, useDrawn } from "../../draw/drawn.ts";
import { triedSourceOf } from "../../draw/source.ts";
import { isKey } from "../../frame/keys/list.ts";
import { TEXTS, useKeys } from "../../frame/keys.ts";
import { Layout } from "../../frame/layout.tsx";
import { Top } from "../../frame/top.tsx";
import { Waiting } from "../../frame/waiting.tsx";
import { iconOf } from "../words.ts";
import { alone, asTried, dressed, hasBack, type On, pageOf, type Thing, thingsOf } from "./shown.ts";
import styles from "./try.module.css";
import { useTried } from "./use-tried.ts";

/** As a display that nothing was set for draws it. */
const USUAL: AsDisplay = {};

const VALUES = [
  { value: "examples", title: "Example values" },
  { value: "now", title: "Values of now" },
] as const;
type Which = (typeof VALUES)[number]["value"];

interface Props {
  one: WireMarketPackage;
  /** Asks whether it is to be installed, with the version that was tried. */
  onKeep: (version: string) => void;
  onBack: () => void;
}

/** A package that isn't installed, on the user's own page or on a card alone. It is nowhere else, and gone when this is. */
export function TryIt({ one, onKeep, onBack }: Props) {
  const { now, again } = useTried(one.id);
  const around = useAround();
  useKeys((event) => {
    if (isKey(event, "back")) onBack();
  }, TEXTS);
  const back = <Button onClick={onBack}>Back</Button>;
  const body = () => {
    if (now.is === "coming")
      return (
        <Empty icon={iconOf(one)} title={`Getting ${one.title}`}>
          <p role="status">It comes from Themely and is checked first. On a slow line that takes a while.</p>
          <Buttons>
            <Button onClick={onBack}>Cancel</Button>
          </Buttons>
        </Empty>
      );
    if (now.is === "not" || now.is === "over")
      return (
        <Empty
          icon={iconOf(one)}
          title={now.is === "not" ? `${one.title} can't be tried now` : `${one.title} isn't tried any more`}
        >
          <p role="alert">
            {now.is === "not"
              ? now.say
              : "Sidegrid was started again, a day went by, another one was tried, or Themely took it back. Nothing of it is left here."}
          </p>
          <Buttons>
            {back}
            <Button kind="main" onClick={again}>
              Try again
            </Button>
          </Buttons>
        </Empty>
      );
    return around ? <Here {...{ around, onKeep, onBack }} tried={now.tried} /> : <Waiting />;
  };
  const isHere = now.is === "here" && around !== undefined;
  return (
    <>
      <Top title="Marketplace" about={`Trying ${one.title}`} />
      <Layout isCanvas={isHere}>{body()}</Layout>
    </>
  );
}

interface HereProps extends Omit<Props, "one"> {
  tried: WireMarketTry;
  around: Around;
}

function Here({ tried, around, onKeep, onBack }: HereProps) {
  const things = useMemo(() => thingsOf(tried), [tried]);
  const [chosen, choose] = useState(0);
  const [asksBack, setKeepsBack] = useState<boolean>();
  const [values, setValues] = useState<Which>("examples");
  // The one it was when this was opened: another window can go on to another page meanwhile.
  const [on] = useState(() => pageOf(around));
  const thing = things[chosen];
  const isWidget = thing?.kind === "widget";
  const theme = tried.themes.find(({ name }) => name === thing?.name)?.doc as Theme | undefined;
  const back = on?.page.background ?? on?.screen.background;
  const keepsBack = asksBack ?? !(theme && clashes(back, colorsOf(theme, undefined)));
  const where = isWidget
    ? "On a card alone"
    : on?.name.startsWith("mine/")
      ? `On ${on.page.title}`
      : "On a page of ours";
  const keep = useRef<HTMLButtonElement>(null);
  // What was pressed to come here is gone.
  useEffect(() => keep.current?.focus({ preventScroll: true }), []);
  return (
    <div className={styles.trying} data-help="packages/try-one-first">
      <section className={styles.bar} aria-label="Trying a package">
        <p>
          <b>{`Trying ${tried.title} ${tried.version} by ${tried.publisher}`}</b>
          <small>{`${where}. It isn't installed, and no display shows it.`}</small>
        </p>
        {things.length > 1 && (
          <Choice
            aria-label="What of it"
            className={styles.which}
            value={String(chosen)}
            options={things.map(({ kind, title }, i) => ({
              value: String(i),
              title: kind === "theme" ? `Theme ${title}` : `Widget ${title}`,
            }))}
            onChange={({ target }) => choose(Number(target.value))}
          />
        )}
        {isWidget && <Segments label="Values" options={VALUES} value={values} onValue={setValues} />}
        {!isWidget && on && hasBack(on) && (
          <Tick checked={keepsBack} onChange={({ target }) => setKeepsBack(target.checked)}>
            Keep my background
          </Tick>
        )}
        <span>
          <Button onClick={onBack}>Back</Button>
          <Button ref={keep} kind="main" onClick={() => onKeep(tried.version)}>
            Keep it
          </Button>
        </span>
      </section>
      {thing && on && <Seen {...{ tried, thing, on, keepsBack, around }} hasExamples={values === "examples"} />}
    </div>
  );
}

interface SeenProps {
  tried: WireMarketTry;
  thing: Thing;
  on: On;
  keepsBack: boolean;
  around: Around;
  /** Its widget has made-up values. */
  hasExamples: boolean;
}

function Seen({ tried, thing, on, keepsBack, around, hasExamples }: SeenProps) {
  const at = `/api/market-try/${tried.key}`;
  const parts = useMemo(() => asTried(tried, at), [tried, at]);
  const isWidget = thing.kind === "widget";
  const screen = useMemo(() => {
    const widget = isWidget && parts.widgets.get(thing.name)?.doc;
    return widget ? alone(on, thing.name, widget as Widget) : dressed(on, thing.name, keepsBack);
  }, [isWidget, parts, thing, on, keepsBack]);
  const drawn = useDrawn(screen, USUAL, parts);
  const live = useMemo(() => triedSourceOf(on.name, at, (theme) => parts.themes.has(theme)), [on, at, parts]);
  const source = useExamples(live, around, isWidget && hasExamples);
  return (
    <Fitted size={screen.size}>
      {drawn && source && (
        <Drawing name={on.name} drawn={drawn} page={isWidget ? undefined : on.page.id} source={source} />
      )}
    </Fitted>
  );
}

type MadeUp = typeof import("../../draw/made-up.ts");

/** The source with made-up values, when those are wanted. Undefined until they are loaded. */
function useExamples(live: Source, { known }: Around, isWanted: boolean): Source | undefined {
  const [madeUp, setMadeUp] = useState<MadeUp | "none">();
  useEffect(() => {
    if (!isWanted) return;
    let isOver = false;
    import("../../draw/made-up.ts").then(
      (found) => isOver || setMadeUp(found),
      // Then those of now are better than nothing.
      () => isOver || setMadeUp("none"),
    );
    return () => {
      isOver = true;
    };
  }, [isWanted]);
  return useMemo(() => {
    if (!isWanted || madeUp === "none") return live;
    return madeUp?.madeUp(live, known, "usual");
  }, [live, known, isWanted, madeUp]);
}

/** As large as it is, or as there is room for. */
function Fitted({ size: { width, height }, children }: { size: Size; children: React.ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const [room, setRoom] = useState<Size>();
  useLayoutEffect(() => {
    const node = box.current as HTMLDivElement;
    const observer = new ResizeObserver(() => setRoom({ width: node.clientWidth, height: node.clientHeight }));
    observer.observe(node);
    return () => observer.disconnect();
  }, []);
  const k = room && Math.max(0.05, Math.min(1, room.width / width, room.height / height));
  return (
    <div className={styles.stand}>
      <div ref={box} className={styles.room}>
        {k !== undefined && (
          <div className={styles.frame} style={{ width: width * k, height: height * k, "--k": k } as CSSProperties}>
            {children}
          </div>
        )}
      </div>
    </div>
  );
}
