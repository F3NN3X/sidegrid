import {
  type ComponentProps,
  type CSSProperties,
  type RefObject,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { Source } from "../../../engine/source.ts";
import type { Alert, Island, IslandRule, Page, Screen, WireText } from "../../../formats/types.ts";
import { Choice } from "../../../ui/choice.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { useAround } from "../../draw/around.ts";
import { Drawing } from "../../draw/drawing.tsx";
import { type AsDisplay, useDrawn } from "../../draw/drawn.ts";
import { sourceOf } from "../../draw/source.ts";
import { put } from "../../files/fields.ts";
import { useFormAround, useRead } from "../../form/around.tsx";
import { namesIn } from "../../pick/braces.ts";
import { type Example, useExample } from "../alerts/said.ts";
import styles from "./island.module.css";

/** What the island is looked at for. */
export interface Looked {
  at: "idle" | "alert" | "rule";
  /** By its id. */
  rule?: string;
  isOpen?: boolean;
  /** Another one each time it is asked for, so an alert begins once more. */
  turn: number;
}

const USUAL: AsDisplay = {};
/** An island in a picture of the whole page would be too small to be judged, so no less than this, and what is far from it is cut off. */
const LEAST = 0.6;
/** Milliseconds after which one that has closed is opened again. */
const AGAIN = 400;
const SAMPLE: Alert = {
  id: "example",
  title: "An alert",
  severity: "warning",
  text: "This is what an alert looks like",
};

/** Whether it reads a countdown: only the display that shows the screen has those. */
const countsDown = ({ when, show, open }: IslandRule) =>
  /\bcountdown\.(next|over)\b/.test(JSON.stringify([when, show, open]));

/** Made-up values, for what isn't there now. Undefined until they are loaded, and when they can't be. */
function useMadeUp(base: Source, isWanted: boolean): Source | undefined {
  const known = useAround()?.known;
  const [made, setMade] = useState<typeof import("../../draw/made-up.ts")>();
  useEffect(() => {
    if (isWanted && !made) void import("../../draw/made-up.ts").then(setMade, () => {});
  }, [isWanted, made]);
  return useMemo(
    () => (isWanted && made && known ? made.madeUp(base, known, "usual") : undefined),
    [isWanted, made, known, base],
  );
}

/** What this text would say: with the values of now, or with those of this source. */
function useText(template: string, from: Source | undefined): WireText {
  const { names } = useFormAround();
  const read = useMemo(
    () => (look: Parameters<Parameters<typeof useRead>[0]>[0]) => {
      const all = [...new Set(namesIn(template) ?? [])];
      return {
        template,
        values: all.map((name) => ({ name, value: (from ? from.values.get(name) : names.get(name, look)) ?? null })),
      } as WireText;
    },
    [names, template, from],
  );
  return useRead(read);
}

/** Keeps open what a finger would open, for as long as somebody looks at it: on a display it closes by itself. */
function useOpened(box: RefObject<HTMLElement | null>, isOpen: boolean) {
  useEffect(() => {
    if (!isOpen) return;
    const touch = () => {
      const island = box.current?.querySelector(".host")?.shadowRoot?.querySelector<HTMLElement>(".island[data-touch]");
      if (!island) return;
      if (island.dataset.mode === "rule") return island.click();
      if (island.dataset.mode !== "open") return;
      // A finger that comes and is taken away again: it does nothing, and the time begins once more.
      const about = { bubbles: true, composed: true, pointerId: 9 };
      island.dispatchEvent(new PointerEvent("pointerdown", { ...about, button: 0 }));
      island.dispatchEvent(new PointerEvent("pointercancel", about));
    };
    touch();
    const timer = setInterval(touch, AGAIN);
    return () => clearInterval(timer);
  }, [box, isOpen]);
}

interface Props {
  /** Such as `mine/desk`. */
  name: string;
  screen: Screen;
  page: Page;
  island: Island;
  looked: Looked;
  onLooked: (looked: Partial<Looked>) => void;
  /** Whether the server says that this rule is true now: then its own values are there. */
  isTrue: (rule: string) => boolean;
  /** The first alert that comes here. */
  alert: Alert | undefined;
  picture: RefObject<HTMLElement | null>;
}

/** The page as a display has it, with the island on it. It can be touched, and nothing of that is sent. */
export function Preview(props: Props) {
  const { name, screen, page, island, looked, onLooked, isTrue, alert = SAMPLE, picture } = props;
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  useLayoutEffect(() => {
    const node = box.current as HTMLDivElement;
    const observer = new ResizeObserver(() => setWidth(node.clientWidth));
    observer.observe(node);
    return () => observer.disconnect();
  }, []);
  const { rules = [] } = island;
  const rule = looked.at === "rule" ? (rules.find(({ id }) => id === looked.rule) ?? rules[0]) : undefined;
  const at = looked.at === "rule" && !rule ? "idle" : looked.at;
  const isCounted = rule !== undefined && countsDown(rule);
  const isMadeUp = rule !== undefined && (isCounted || !isTrue(rule.id));
  const isOpen = rule?.open !== undefined && looked.isOpen === true;
  // One that is off is seen as it would be, also on a page that has none.
  const shown = useMemo(
    () => ({ ...screen, pages: [put(page, "island", undefined)], island: put(island, "off", undefined) }) as Screen,
    [screen, page, island],
  );
  const drawn = useDrawn(shown, USUAL);
  const live = useMemo(() => sourceOf(name), [name]);
  const madeUp = useMadeUp(live, isMadeUp);
  const words = useText(rule?.show ?? "", madeUp);
  const told = useExample(alert);
  const says = useSays({ at, rule, words, told, alert, island, turn: looked.turn });
  useOpened(box, isOpen);

  const { size } = screen;
  const k = Math.min(1, Math.max(LEAST, width / size.width));
  const isCut = width > 0 && size.width * k > width + 1;
  const edge = island.edge ?? "top";
  const style = { width: size.width * k, height: size.height * k, "--k": k } as CSSProperties;
  return (
    <section ref={picture} className={styles.preview} aria-label="The island on your page">
      <div className={styles.choose}>
        <Segments
          label="Look at it when"
          options={[
            { value: "idle", title: "Nothing happens" },
            { value: "alert", title: "An alert" },
            { value: "rule", title: "A rule", off: rules.length === 0 },
          ]}
          value={at}
          onValue={(next) => onLooked({ at: next })}
        />
        {rule && (
          <>
            {rules.length > 1 && (
              <span className={styles.which}>
                <Choice
                  aria-label="Which rule"
                  options={rules.map(({ id, title }) => ({ value: id, title }))}
                  value={rule.id}
                  onChange={({ target }) => onLooked({ rule: target.value })}
                />
              </span>
            )}
            {rule.open && (
              <Segments
                label="Closed or open"
                options={[
                  { value: "closed", title: "Closed" },
                  { value: "open", title: "Open" },
                ]}
                value={isOpen ? "open" : "closed"}
                onValue={(next) => onLooked({ isOpen: next === "open" })}
              />
            )}
          </>
        )}
      </div>
      <div ref={box} className={styles.frame} style={{ "--high": `${size.height * k}px` } as CSSProperties}>
        {width > 0 && drawn && (
          <div className={styles.page} data-edge={edge} style={style}>
            <Drawing
              // What was open or a mark is of the one before.
              key={`${at} ${rule?.id} ${isOpen} ${looked.turn}`}
              {...{ name, drawn, says }}
              page={page.id}
              source={madeUp ?? live}
              isTouched
            />
          </div>
        )}
      </div>
      {isCut && <small className={styles.dim}>Only the part of the page round the island is shown.</small>}
      {island.off && <small className={styles.dim}>The island is off: this is how it would look.</small>}
      {isMadeUp && (
        <small className={styles.dim}>
          {isCounted
            ? "These values are examples: the countdowns of this screen can't be read here."
            : "These values are made up: it isn't true now."}
        </small>
      )}
    </section>
  );
}

interface Told {
  at: Looked["at"];
  rule: IslandRule | undefined;
  words: WireText;
  told: Example;
  alert: Alert;
  island: Island;
  turn: number;
}

/** What the server would tell a display. The same object as long as it says the same. */
function useSays({ at, rule, words, told, alert, island, turn }: Told) {
  const show =
    at === "alert"
      ? {
          ...{ from: "alert", id: "example", severity: alert.severity, text: told.brief, icon: told.icon, since: turn },
          ...(island.group && { count: 3 }),
        }
      : rule && { from: "rule", id: rule.id, text: words, since: 0 };
  const written = JSON.stringify({ island: { hidden: false, show } });
  return useMemo(() => JSON.parse(written) as ComponentProps<typeof Drawing>["says"], [written]);
}
