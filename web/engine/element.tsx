// One element of a widget: which one it is, and whether it is there now.
import { type ComponentType, memo, type ReactNode, useLayoutEffect, useMemo } from "react";
import type { Condition, ElementCommon, Element as Spec } from "../formats/types";
import { ArtElement } from "./elements/art/art";
import { BarElement } from "./elements/bar/bar";
import { BlocksElement } from "./elements/blocks/blocks";
import { Col, Row } from "./elements/box/box";
import { ButtonElement } from "./elements/button/button";
import { ChartElement } from "./elements/chart/chart";
import { ClockElement } from "./elements/clock/clock";
import { common } from "./elements/common";
import { DividerElement } from "./elements/divider/divider";
import { DrawElement } from "./elements/draw/draw";
import { FaderElement } from "./elements/fader/fader";
import { GaugeElement } from "./elements/gauge/gauge";
import { HeadingElement } from "./elements/heading/heading";
import { HeatElement } from "./elements/heat/heat";
import { ImageElement } from "./elements/image/image";
import { LampElement } from "./elements/lamp/lamp";
import { RepeatElement } from "./elements/list/repeat";
import { TableElement } from "./elements/list/table";
import { MeterElement } from "./elements/meter/meter";
import { NumberElement } from "./elements/number/number";
import { RangeElement } from "./elements/range/range";
import { RingsElement } from "./elements/rings/rings";
import { ShareElement } from "./elements/share/share";
import { SpectrumElement } from "./elements/spectrum/spectrum";
import { StatElement } from "./elements/stat/stat";
import { SwatchElement } from "./elements/swatch/swatch";
import { SymbolElement } from "./elements/symbol/symbol";
import { TextElement } from "./elements/text/text";
import { TimelineElement } from "./elements/timeline/timeline";
import { ToggleElement } from "./elements/toggle/toggle";
import { TrendElement } from "./elements/trend/trend";
import { own } from "./own";
import { useRead } from "./read";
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
  repeat: RepeatElement,
  table: TableElement,
  range: RangeElement,
  heat: HeatElement,
  meter: MeterElement,
  image: ImageElement,
  art: ArtElement,
  lamp: LampElement,
  share: ShareElement,
  swatch: SwatchElement,
  spectrum: SpectrumElement,
  button: ButtonElement,
  fader: FaderElement,
  blocks: BlocksElement,
  chart: ChartElement,
  clock: ClockElement,
  rings: RingsElement,
  timeline: TimelineElement,
  toggle: ToggleElement,
  draw: DrawElement,
};

/** Elements there are, and that aren't drawn yet. */
const LATER = `video web`.split(/\s+/);
const said = new Set<string>();

/** The place of an element that isn't drawn yet. */
function Later({ spec, name }: { spec: ElementCommon; name: string }) {
  if (!said.has(name)) {
    said.add(name);
    console.info(`The element ${name} isn't drawn yet: its place stays empty.`);
  }
  return <div data-later={name} {...common(spec)} />;
}

/** Its parts are there only while a condition holds, and otherwise what is there instead. */
export function While({ when, scope, instead = null, children }: Conditional) {
  const read = useMemo(() => scope.condition(when), [scope, when]);
  const holds = useRead(scope, read);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the card has other parts each time it turns.
  useLayoutEffect(scope.reshaped, [holds, scope]);
  return holds ? children : instead;
}
interface Conditional {
  when: Condition;
  scope: Scope;
  instead?: ReactNode;
  children: ReactNode;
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
