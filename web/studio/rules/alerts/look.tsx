import { type ComponentProps, useMemo } from "react";
import type { Alert, AlertLook, Screen } from "../../../formats/types.ts";
import { Choice } from "../../../ui/choice.tsx";
import { NumberField } from "../../../ui/number.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { useAround } from "../../draw/around.ts";
import { lastOpen, ownOf } from "../../draw/own.ts";
import type { Small } from "../../draw/small.tsx";
import type { How } from "../../files/document.ts";
import { Line } from "../../form/line.tsx";
import { Pictures } from "../../form/pictures.tsx";
import { setLook } from "./changes.ts";
import { type Example, useExample } from "./said.ts";

type Whole = Required<AlertLook>;
/** What the server takes where nobody says anything. */
const FIRST: Whole = { style: "auto", at: "t", behind: "nothing", size: "M", seconds: 8 };

const STYLES: Record<Whole["style"], string> = {
  auto: "Island, or else a card",
  island: "Island",
  card: "Card",
  banner: "Banner",
  full: "Full screen",
};
const PLACES: Record<Whole["at"], string> = {
  tl: "Top left",
  t: "Top",
  tr: "Top right",
  l: "Left",
  c: "Middle",
  r: "Right",
  bl: "Bottom left",
  b: "Bottom",
  br: "Bottom right",
};
const BEHIND = [
  { value: "nothing", title: "As it is" },
  { value: "dim", title: "Darker" },
  { value: "blur", title: "Blurred" },
] as const;
const SIZES = [
  { value: "S", title: "Small" },
  { value: "M", title: "Medium" },
  { value: "L", title: "Large" },
] as const;

/** As long as an alert can stay, in seconds. */
const LONGEST = 3600;

/** What the pictures stand on when the user has no screen yet. */
export const BARE: Screen = {
  format: 1,
  title: "A screen",
  size: { width: 1280, height: 720 },
  grid: { columns: 12, rows: 12, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [{ id: "one", title: "Page", cards: [] }],
};

/** The page an alert would be seen on: the one it opens, or else the first of a screen it is for. */
function useShownOn({ screens, go }: Alert): { name: string; screen: Screen } {
  const around = useAround();
  return useMemo(() => {
    const last = around && lastOpen(ownOf(around));
    const names = [go?.screen, ...(screens ?? []), last && `mine/${last[0]}`];
    const name = names.find((one) => one !== undefined && around?.screens.get(one)?.doc);
    const screen = name === undefined ? undefined : around?.screens.get(name)?.doc;
    if (name === undefined || !screen) return { name: "mine/none", screen: BARE };
    const page = screen.pages.find(({ id }) => id === go?.page) ?? screen.pages[0];
    return { name, screen: { ...screen, pages: page ? [page] : screen.pages } as Screen };
  }, [around, screens, go]);
}

/** The alert as the server would send it: on the island where that is what is chosen and the screen has one. */
function saysOf(alert: Alert, look: Whole, { text, brief, icon }: Example, screen: Screen) {
  const { title, severity, highlight } = alert;
  const one = { id: "example", severity, icon, since: 0 };
  const isOnIsland = screen.island !== undefined && (look.style === "auto" || look.style === "island");
  const values = text.values.map(({ name }) => name);
  return {
    ...(isOnIsland
      ? { island: { hidden: false, show: { ...one, text: brief, from: "alert" } } }
      : { alert: { ...one, text, alert: alert.id, title, look, test: false } }),
    ...(highlight && { lit: [{ severity, ...(highlight === "auto" ? { values } : { cards: highlight }) }] }),
  } as ComponentProps<typeof Small>["says"];
}

interface Props {
  /** What is drawn. For all alerts it is one that is made up. */
  alert: Alert;
  /** What is set here, and what is so where nothing is. */
  look: AlertLook | undefined;
  usual?: AlertLook;
  onChange: (change: ReturnType<typeof setLook>, how?: How) => void;
}

/** How an alert looks on a display, as pictures of the user's own page. */
export function LookFields({ alert, look: own = {}, usual, onChange }: Props) {
  const { name, screen } = useShownOn(alert);
  const text = useExample(alert);
  const look: Whole = { ...FIRST, ...usual, ...own };
  const written = JSON.stringify(look);
  const options = useMemo(
    () =>
      (Object.keys(STYLES) as Whole["style"][]).map((style) => ({
        id: style,
        title: STYLES[style],
        screen,
        says: saysOf(alert, { ...(JSON.parse(written) as Whole), style }, text, screen),
      })),
    [screen, alert, written, text],
  );
  const set = <K extends keyof AlertLook>(key: K, value: AlertLook[K], how?: How) => onChange(setLook(key, value), how);
  const reset = (key: keyof AlertLook) => (own[key] === undefined ? undefined : () => set(key, undefined));
  const isOnPage = look.style !== "full";
  return (
    <>
      <Line
        isTall
        label="Looks like"
        onReset={reset("style")}
        hint={screen.island ? undefined : "This screen has no island, so there it comes as a card."}
      >
        <div style={{ width: "100%" }}>
          <Pictures
            isWhole
            isUncut
            label="Looks like"
            name={name}
            options={options}
            value={look.style}
            onValue={(next) => set("style", next as Whole["style"])}
          />
        </div>
      </Line>
      {isOnPage && (
        <Line isWide label="Where a card or a banner stands" onReset={reset("at")}>
          <Choice
            options={Object.entries(PLACES).map(([value, title]) => ({ value, title }))}
            value={look.at}
            onChange={({ target }) => set("at", target.value as Whole["at"])}
          />
        </Line>
      )}
      <Line isTall label="How large" onReset={reset("size")}>
        <Segments options={SIZES} value={look.size} onValue={(next) => set("size", next)} />
      </Line>
      <Line isTall label="The page behind it" onReset={reset("behind")}>
        <Segments options={BEHIND} value={look.behind} onValue={(next) => set("behind", next)} />
      </Line>
      <Line label="Stays for, in seconds" hint="0: until somebody has seen it." onReset={reset("seconds")}>
        <NumberField
          value={look.seconds}
          min={0}
          max={LONGEST}
          onValue={(next) => next !== undefined && set("seconds", next, { as: "seconds" })}
        />
      </Line>
    </>
  );
}
