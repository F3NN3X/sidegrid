import { type CSSProperties, useMemo } from "react";
import type { Card, Screen, WirePackage } from "../../../formats/types.ts";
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

interface Props {
  own: WirePackage;
  /** Its pictures on Themely, when it is there. */
  pictures: readonly string[] | undefined;
}

/**
 * How what is in a package looks: a theme on what all themes are shown on, and its screens and widgets with the values of now. One with a
 * source of its own has nothing to show before it is connected: then it is its pictures on Themely, or nothing.
 */
export function Looks({ own: { id, inside }, pictures }: Props) {
  const around = useAround();
  const { screens, themes, widgets, connections, known } = around ?? {};
  const read = useMemo(() => known && readBy(known), [known]);
  const hasSource = inside?.plugin === true;
  const shown = useMemo(() => {
    if (!screens || !themes || !widgets || !connections) return undefined;
    const own = (names: ReadonlyMap<string, unknown>) => [...names.keys()].filter((name) => name.startsWith(`${id}/`));
    const canShow = (name: string) => !hasSource || connectionFor({ widgets, connections }, name) !== undefined;
    return [
      ...own(themes).map((name) => ({ name, screen: mockUp(name), kind: "theme" })),
      ...(hasSource ? [] : own(screens)).flatMap((name) => {
        const screen = screens.get(name)?.doc;
        return screen ? { name, screen, kind: "screen" } : [];
      }),
      ...own(widgets)
        .filter(canShow)
        .map((name) => ({ name, screen: widgetOf({ widgets, connections }, name), kind: "widget" })),
    ].slice(0, MOST);
  }, [id, hasSource, screens, themes, widgets, connections]);
  if (!shown || (shown.length === 0 && !pictures?.length)) return null;
  return (
    <div className={styles.looks}>
      {shown.map(({ name, screen, kind }) => (
        <span key={`${kind} ${name}`} style={{ "--shape": screen.size.width / screen.size.height } as CSSProperties}>
          <Small name={name} screen={screen} known={kind === "theme" ? read : undefined} />
        </span>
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
