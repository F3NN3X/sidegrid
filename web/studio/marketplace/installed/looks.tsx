import { type CSSProperties, useMemo } from "react";
import type { Card, Screen, WirePackage } from "../../../formats/types.ts";
import type { IconName } from "../../../ui/icon.tsx";
import { type Around, useAround } from "../../draw/around.ts";
import { oneCard } from "../../draw/one.ts";
import { Small } from "../../draw/small.tsx";
import { mockUp, readBy } from "../../pick/theme/mock-up.ts";
import { sizeOf } from "../../pick/widget/shelf.tsx";
import { connectionFor } from "../../pick/widget/thing.ts";
import { Picture } from "../browse/picture.tsx";
import styles from "./looks.module.css";

/** So many are shown. What else is in it is said in words. */
const MOST = 4;
const WORN = { theme: "sidegrid/classic" };

/** A widget as it usually is, with the first connection it can show. */
function widgetOf(around: Pick<Around, "widgets" | "connections">, widget: string): Screen {
  const { width, height } = sizeOf(around, widget);
  const connection = connectionFor(around, widget);
  const card: Card = { id: "one", widget, at: [0, 0, 1, 1], ...(connection && { connection }) };
  return oneCard(WORN, card, width, height);
}

interface Look {
  name: string;
  screen: Screen;
  kind: "theme" | "screen" | "widget";
}

/** What of a package can be drawn: a theme on what all themes are shown on, and its screens and widgets. Undefined until that is known. */
function useLooks({ id, inside, state }: WirePackage): Look[] | undefined {
  const { screens, themes, widgets, connections } = useAround() ?? {};
  const hasSource = inside?.plugin === true;
  const isUsed = state === "ok";
  return useMemo(() => {
    if (!isUsed) return [];
    if (!screens || !themes || !widgets || !connections) return undefined;
    const own = (names: ReadonlyMap<string, unknown>) => [...names.keys()].filter((name) => name.startsWith(`${id}/`));
    const canShow = (name: string) => !hasSource || connectionFor({ widgets, connections }, name) !== undefined;
    const all: Look[] = [
      ...own(themes).map((name) => ({ name, screen: mockUp(name), kind: "theme" as const })),
      ...(hasSource ? [] : own(screens)).flatMap((name) => {
        const screen = screens.get(name)?.doc;
        return screen ? { name, screen, kind: "screen" as const } : [];
      }),
      ...own(widgets)
        .filter(canShow)
        .map((name) => ({ name, screen: widgetOf({ widgets, connections }, name), kind: "widget" as const })),
    ];
    return all.slice(0, MOST);
  }, [id, hasSource, isUsed, screens, themes, widgets, connections]);
}

function Drawn({ look: { name, screen, kind } }: { look: Look }) {
  const known = useAround()?.known;
  const read = useMemo(() => known && readBy(known), [known]);
  return (
    <span style={{ "--shape": screen.size.width / screen.size.height } as CSSProperties}>
      <Small name={name} screen={screen} known={kind === "theme" ? read : undefined} />
    </span>
  );
}

interface Props {
  own: WirePackage;
  /** Its pictures on Themely, when it is there. */
  pictures: readonly string[] | undefined;
}

/**
 * How what is in a package looks, with the values of now. One with a source of its own has nothing to show before it is connected: then it
 * is its pictures on Themely, or nothing.
 */
export function Looks({ own, pictures }: Props) {
  const shown = useLooks(own);
  if (!shown || (shown.length === 0 && !pictures?.length)) return null;
  return (
    <div className={styles.looks}>
      {shown.map((look) => (
        <Drawn key={`${look.kind} ${look.name}`} look={look} />
      ))}
      {shown.length === 0 &&
        pictures?.slice(0, MOST).map((address) => (
          <span key={address} className={styles.picture}>
            <Picture kind="cover" address={address} icon="marketplace" />
          </span>
        ))}
    </div>
  );
}

/** The first of that, as the one picture that stands for the package. One that has none, or isn't used, is its icon. */
export function Cover({ own, pictures, icon }: Props & { icon: IconName }) {
  const shown = useLooks(own);
  const [first] = shown ?? [];
  return (
    <span className={styles.cover} data-kind="cover" aria-hidden="true">
      {first && <Drawn look={first} />}
      {shown?.length === 0 && (
        <Picture kind="cover" address={own.state === "ok" ? pictures?.[0] : undefined} icon={icon} />
      )}
    </span>
  );
}
