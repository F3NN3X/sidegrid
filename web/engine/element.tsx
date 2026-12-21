// One element of a widget: which one it is, and whether it is there now.
import { type ComponentType, memo, type ReactNode, useLayoutEffect, useMemo, useState } from "react";
import type { Condition, ElementCommon, Element as Spec } from "../formats/types";
import { BarElement } from "./elements/bar/bar";
import { Col, Row } from "./elements/box/box";
import { common } from "./elements/common";
import { DividerElement } from "./elements/divider/divider";
import { GaugeElement } from "./elements/gauge/gauge";
import { HeadingElement } from "./elements/heading/heading";
import { NumberElement } from "./elements/number/number";
import { StatElement } from "./elements/stat/stat";
import { SymbolElement } from "./elements/symbol/symbol";
import { TextElement } from "./elements/text/text";
import { TrendElement } from "./elements/trend/trend";
import { own } from "./own";
import type { Scope } from "./scope";

/** What went wrong with a card, in words for whoever looks at it. */
export class CardError extends Error {}

type Kind = ComponentType<{ spec: never; scope: Scope }>;

const KINDS: Record<string, Kind> = {
  row: Row,
  col: Col,
  text: TextElement,
  heading: HeadingElement,
  number: NumberElement,
  stat: StatElement,
  divider: DividerElement,
  bar: BarElement,
  gauge: GaugeElement,
  trend: TrendElement,
  symbol: SymbolElement,
};

/** Elements there are, and that aren't drawn yet. */
const LATER =
  `art blocks button chart clock draw fader heat image lamp meter range repeat rings share spectrum swatch table timeline
toggle video web`.split(/\s+/);
const said = new Set<string>();

/** The place of an element that isn't drawn yet. */
function Later({ spec, name }: { spec: ElementCommon; name: string }) {
  if (!said.has(name)) {
    said.add(name);
    console.info(`The element ${name} isn't drawn yet: its place stays empty.`);
  }
  return <div data-later={name} {...common(spec)} />;
}

/** Its parts are there only while a condition holds. */
function While({ when, scope, children }: { when: Condition; scope: Scope; children: ReactNode }) {
  const read = useMemo(() => scope.condition(when), [scope, when]);
  // Known before anything is drawn, so nothing comes in later that was there from the start.
  const [holds, setHolds] = useState(() => scope.now(read));
  useLayoutEffect(() => scope.add((look) => setHolds(read(look))), [scope, read]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the card has other parts each time it turns.
  useLayoutEffect(scope.reshaped, [holds, scope]);
  return holds ? children : null;
}

export const Element = memo(function Element({ spec, scope }: { spec: Spec; scope: Scope }) {
  if (spec.id && scope.card.hide?.includes(spec.id)) return null;
  const name = Object.keys(spec).find((key) => Object.hasOwn(KINDS, key) || LATER.includes(key));
  if (!name) {
    const first = Object.keys(spec)[0];
    throw new CardError(`This widget has something that Sidegrid doesn't know: ${first ?? "an empty element"}.`);
  }
  const Kind = own(KINDS, name);
  const node = Kind ? <Kind spec={spec as never} scope={scope} /> : <Later spec={spec} name={name} />;
  if (spec.if === undefined) return node;
  return (
    <While when={spec.if} scope={scope}>
      {node}
    </While>
  );
});
