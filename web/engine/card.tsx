// One card: its widget's elements, or why it can't be drawn, said in its own place while the rest of the page goes on.
import {
  Component,
  type CSSProperties,
  memo,
  type ReactNode,
  type RefObject,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { Element as Spec, Widget, WireUnits } from "../formats/types";
import type { Deed } from "./actions/key";
import { useSwiped } from "./actions/swiped";
import { both, useTouched } from "./actions/use";
import { arrange, headingOf } from "./arrange";
import { CardError, Element, While } from "./element";
import { BackdropLayer, OwnBackdrop } from "./elements/backdrop/backdrop";
import { SkyLayer } from "./elements/sky/sky";
import { Line } from "./elements/text/text";
import { TITLE } from "./fit/measure";
import type { Box, Item } from "./grid/place";
import { hiding } from "./hidden";
import { countsOf } from "./logic/count";
import { Decisions } from "./logic/decide";
import { Details, useOpens } from "./over/details";
import { AskOnCard } from "./over/panels";
import { Scope, type Shared, type Told } from "./scope";
import { type Said, Script } from "./scripts/script";
import { canRun } from "./scripts/scripts";
import type { Slots } from "./scripts/slots";
import { Covered } from "./seen";
import { Steady } from "./steady";
import { mostOfTheirs } from "./theme/look";
import type { Known } from "./values/known";
import { Names, type Placed } from "./values/names";
import { shownOn } from "./values/several";
import { mark } from "./write";

/** What a card is made of. Each is another object only when it says something else, and then the card is built again. */
interface Given {
  card: Placed;
  widget?: Widget;
  /** The script its view comes from. */
  code?: string;
  /** Why its widget isn't there. */
  gone?: string;
  units: WireUnits;
  shared: Shared;
  /** It stands on a rail, on one that goes down or across. */
  isOnRail?: Item["isOnRail"];
  /** It fills the display. */
  isWide?: boolean;
  /** Is another one for all cards: a card is built again only when that says something else of a value it reads. */
  known: Known;
}

/** What the values on a card mean, all together: the card is as bad as the worst of them. */
class Meaning {
  readonly #all = new Map<Element, string>();
  readonly #steady = new Steady<string | undefined>(() => this.#show());
  #card: Element | undefined;
  #alarms = true;

  /** Whether any of it colours the card: see `alarms` of a widget. */
  set alarms(alarms: boolean) {
    if (alarms === this.#alarms) return;
    this.#alarms = alarms;
    this.#show();
  }

  /** The card that shows it, or none any more. */
  on(card: Element | undefined) {
    if (this.#card && !card) mark(this.#card, "data-state", undefined);
    this.#card = card;
    this.#show();
  }

  say = (node: Element, words: readonly string[] | undefined) => {
    const word = words && WORST.find((one) => words.includes(one));
    if (word === this.#all.get(node) && words) return;
    if (word) this.#all.set(node, word);
    else if (words) this.#all.delete(node);
    // With a part goes what stood in it.
    else for (const one of this.#all.keys()) if (node.contains(one)) this.#all.delete(one);
    this.#show();
  };

  #show() {
    if (!this.#alarms) {
      if (this.#card) mark(this.#card, "data-state", undefined);
      return;
    }
    const all = new Set(this.#all.values());
    // Several values that each hold still can still turn it more often than one.
    const worst = this.#steady.take(WORST.find((one) => all.has(one)));
    if (this.#card) mark(this.#card, "data-state", worst);
  }
}
const WORST = ["danger", "warning"];

interface Guarded extends Given {
  children: (failed: (error: unknown) => void) => ReactNode;
}
interface Failed {
  error?: unknown;
  /** What it was made of then. With anything else it is tried again. */
  of: unknown[];
}
const madeOf = ({ card, widget, code, gone, units, shared, known }: Given) => [
  card,
  widget,
  code,
  gone,
  units,
  shared,
  known,
];

class Guard extends Component<Guarded, Failed> {
  state: Failed = { of: madeOf(this.props) };
  static getDerivedStateFromError = (error: unknown) => ({ error });
  static getDerivedStateFromProps(props: Guarded, { of }: Failed): Failed | null {
    const now = madeOf(props);
    return now.every((one, i) => one === of[i]) ? null : { error: undefined, of: now };
  }
  failed = (error: unknown) => {
    console.error(`The card ${this.props.card.id} can't be drawn:`, error);
    this.setState({ error });
  };
  render() {
    const { error } = this.state;
    if (error === undefined) return this.props.children(this.failed);
    return (
      <Trouble say={error instanceof CardError ? error.message : "Can't show this card. Check the widget in Studio."} />
    );
  }
}

/**
 * The place of a card. It is still there when its card has gone: what a card throws while it is taken away goes past everything that goes
 * with it, and with nobody there to hold it React would take the whole page along.
 */
export class Place extends Component<{ children: ReactNode }, { gone?: unknown }> {
  state = {};
  static getDerivedStateFromError = (gone: unknown) => ({ gone });
  componentDidCatch(error: unknown) {
    console.error("A card can't be taken away as it should:", error);
  }
  render() {
    return this.props.children;
  }
}

const Trouble = ({ say }: { say: string }) => (
  <div className="trouble">
    <p>{say}</p>
  </div>
);

/** `shape`: what of its look decides how large things on it are, in words. */
type Whole = Given & { widget: Widget; box: Room; shape: string };
type Room = Pick<Box, "width" | "height">;
/** With its names, and what its script gave when it has one. */
type Named = Whole & ReturnType<typeof useNames> & { script?: Script; slots?: Slots; failed: (error: unknown) => void };

interface Remembered {
  names: Names;
  my: Map<string, unknown>;
  decisions: Decisions;
}
/** The names of a card, and what its widget remembers: the same ones until it has to be built again. */
function useNames({ card, widget, known, shared }: Whole): Remembered {
  // What the widget remembers stays as long as the widget is there, also when its settings are others.
  const my = useMemo(() => new Map<string, unknown>(Object.entries(widget.my ?? {})), [widget]);
  const last = useRef<Remembered & { of: unknown[] }>(undefined);
  const { connections, isForeign } = shared.sent;
  const of = [card, widget, shared, my, card.connections && connections, isForeign];
  const before = last.current;
  if (before?.of.every((one, i) => one === of[i]) && before.names.takes(known)) return before;
  const names = Names.of(card, widget, known, my, {
    stats: shared.stats,
    sent: shared.sent,
    several: shownOn(card, connections ?? [], widget.source),
  });
  const decisions = new Decisions(widget, names, my);
  // What it decides is there before anything on it is drawn.
  if (!decisions.isEmpty)
    for (const [id, word] of shared.readers.once((look) => decisions.look(look))) my.set(id, word);
  last.current = { names, my, decisions, of };
  return last.current;
}

/** What stands at the top of a card with a title of its own whose widget has no line for one. What is under it has all the rest: engine.css. */
function titled(view: Spec, card: Placed): Spec {
  return card.title && !headingOf(view) ? { col: [{ heading: card.title, drop: TITLE }, view] } : view;
}

/** Which arrangement it has in this room, and the card as its elements see it. */
function useArranged(whole: Named, told: Told): { scope: Scope; view: Spec; name: string; isTitled: boolean } {
  const { card, widget, units, shared, box, names, my, script, slots } = whole;
  // One that fills the display keeps the arrangement it had: with another one a web page on it would be loaded anew.
  const small = useRef(box);
  if (!whole.isWide) small.current = box;
  const room = { ...small.current, rail: whole.isOnRail };
  const found = shared.readers.once((look) => arrange(widget, card, room, names, look));
  if (!found) throw new CardError("This widget has nothing to show.");
  const { spec, name } = found;
  const view = useMemo(() => titled(spec, card), [spec, card]);
  const shown = useMemo(() => hiding(widget, card), [widget, card]);
  const scope = useMemo(
    () => new Scope({ card: shown, names, my, units, heading: headingOf(view), script, slots }, shared, told),
    [shown, names, my, units, view, script, slots, shared, told],
  );
  return { scope, view, name, isTitled: view !== spec };
}

/** What is said until there is something to show. */
function Idle({ widget: { idle, hint, title }, scope }: { widget: Widget; scope: Scope }) {
  return (
    <div className="idle">
      <Line part="text" template={idle ?? title} lines={3} scope={scope} />
      {hint && <Line part="label" template={hint} lines={3} scope={scope} />}
    </div>
  );
}

function Body({ failed, ...given }: Given & { box: Room; shape: string; failed: (error: unknown) => void }) {
  const { card, widget, gone } = given;
  if (gone || !widget) throw new CardError(gone ?? `Missing widget ${card.widget}. Check Widgets in Studio.`);
  const whole = { ...given, widget };
  const named = { ...whole, ...useNames(whole), failed };
  return widget.script ? <Scripted {...named} /> : <Shown {...named} />;
}

const NOTHING: Spec = { text: "" };

/** A card whose view comes from a script: what that said last, or why it says nothing. */
function Scripted(given: Named) {
  const { card, widget, code = "", names, my, shared, box } = given;
  if (!canRun()) throw new CardError("Update your browser to run this widget's script.");
  const [said, say] = useState<Said>({ isNeeded: true });
  const [script, setScript] = useState<Script>();
  const { width, height } = box;
  const size = useRef({ width, height });
  size.current = { width, height };
  const { scripts, readers } = shared;
  useLayoutEffect(() => {
    const own = { scripts, readers, card, widget, source: code, names, my, size: size.current, say };
    const made = new Script(own);
    setScript(made);
    return () => {
      made.close();
      setScript(undefined);
      say({ isNeeded: true });
    };
  }, [scripts, readers, card, widget, code, names, my]);
  useLayoutEffect(() => script?.size({ width, height }), [script, width, height]);
  const { view, slots, why, isNeeded } = said;
  // One of its layouts can be there before the script says anything, or its view isn't there yet.
  const whole = useMemo(() => ({ ...widget, view: view ?? NOTHING }), [widget, view]);
  const hasView = script && (view || widget.layouts || !isNeeded);
  if (!hasView) return why === undefined ? null : <Trouble say={why} />;
  // What went wrong covers the view, which stays: a drawing that is taken away isn't asked for, and would seem to be right again.
  return (
    <>
      {why !== undefined && <Trouble say={why} />}
      <Shown {...given} widget={whole} script={script} slots={slots} isCovered={why !== undefined} />
    </>
  );
}

function Shown(given: Named & { isCovered?: boolean }) {
  const { card, widget, shared, box, shape, failed, isCovered, decisions } = given;
  const body = useRef<HTMLDivElement>(null);
  const { fitter, loads, lit } = shared;
  const meaning = useMemo(() => new Meaning(), []);
  const told = useMemo<Told>(() => {
    const ask = (what: Parameters<typeof fitter.ask>[1]) => () => {
      if (body.current) fitter.ask(body.current, what);
    };
    return {
      failed,
      reshaped: ask("size"),
      learnt: ask("size"),
      added: ask("again"),
      recount: ask("rows"),
      means: meaning.say,
      loads: (name, share) => loads.read(card.id, name, share),
    };
  }, [failed, fitter, meaning, loads, card.id]);
  const { alarms = true } = widget;
  useLayoutEffect(() => {
    meaning.alarms = alarms;
  }, [meaning, alarms]);
  useLayoutEffect(() => {
    meaning.on(body.current?.parentElement ?? undefined);
    return () => {
      meaning.on(undefined);
      loads.forget(card.id);
    };
  }, [meaning, loads, card.id]);
  const { scope, view, name, isTitled } = useArranged(given, told);
  useLayoutEffect(() => {
    if (decisions.isEmpty) return;
    return scope.add((look) => {
      for (const [id, word] of decisions.look(look)) scope.remember(id, word);
    });
  }, [scope, decisions]);
  useLayoutEffect(() => {
    if (!widget.counts) return;
    const read = countsOf(widget, scope);
    return scope.add((look) => {
      for (const [id, count] of read(look)) scope.remember(id, count);
    });
  }, [scope, widget]);
  // By now everything on it has read its values.
  useLayoutEffect(() => {
    const node = body.current?.parentElement;
    return node ? lit.take(card.id, node, scope.names) : undefined;
  }, [lit, scope, card.id]);
  const { width, height } = box;
  // biome-ignore lint/correctness/useExhaustiveDependencies: another scope is another card.
  useLayoutEffect(() => {
    const of = `${JSON.stringify(card)} ${shape} ${name} ${versionOf(widget)}`;
    const { min } = widget.size ?? {};
    return fitter.take(body.current as HTMLDivElement, { of, width, height, scale: card.scale ?? 1, min });
  }, [scope, width, height, shape, fitter]);
  const isOnRail = given.isOnRail !== undefined;
  const ofScreen = useMemo(() => scope.ofScreen(), [scope]);
  useOwnTouch(body, card, ofScreen, useOpens(widget.details, scope, isOnRail));
  useRest(body, widget, scope);
  const isOfAgents = useMemo(() => JSON.stringify(widget).includes('"agents.'), [widget]);
  // The details are in its place, or what is wrong with its script: what isn't seen can't be touched.
  const [isUnder, covers] = useState(false);
  const isAway = isCovered || isUnder;
  const of = `${JSON.stringify(card)} ${shape} ${versionOf(widget)}`;
  const draw = useCallback(
    (scope: Scope) => (widget.details ? <Element spec={widget.details.view} scope={scope} /> : null),
    [widget],
  );
  // With a title everything is one further in: what was built without it would be taken for something else, with what it was marked with.
  const whole = <Element key={`${name} ${isTitled}`} spec={view} scope={scope} />;
  return (
    <>
      {card.backdrop?.picture ? (
        <OwnBackdrop {...card.backdrop} picture={card.backdrop.picture} scope={ofScreen} />
      ) : (
        widget.backdrop &&
        !isCovered && <BackdropLayer isOfCard spec={widget.backdrop} own={card.backdrop} scope={scope} />
      )}
      {widget.sky && !isCovered && !card.backdrop?.picture && (
        <SkyLayer spec={widget.sky} scope={scope} isCovered={isUnder} />
      )}
      <Covered value={isAway}>
        <div
          className="body"
          ref={body}
          data-titled={isTitled ? "" : undefined}
          data-covered={isAway ? "" : undefined}
          inert={isAway}
        >
          {widget.needs === undefined ? (
            whole
          ) : (
            <While when={widget.needs} scope={scope} instead={<Idle widget={widget} scope={scope} />}>
              {whole}
            </While>
          )}
          <p className="too-small">Too small</p>
        </div>
      </Covered>
      {widget.details && <Details spec={widget.details} {...{ scope, fitter, box, of, isOnRail, covers, draw }} />}
      {isOfAgents && <AskOnCard scope={scope} />}
    </>
  );
}

/** What a touch on the card does, where nothing on it is touched, and a swipe across it. */
function useOwnTouch(body: RefObject<HTMLElement | null>, card: Placed, scope: Scope, opens?: () => Deed) {
  const touched = useTouched(card, scope, card.title, opens);
  useLayoutEffect(() => {
    const node = body.current?.parentElement;
    if (!node || !touched) return;
    const { role, tabIndex } = touched.props;
    mark(node, "role", role);
    mark(node, "tabindex", String(tabIndex));
    const leave = both(touched.ref)(node);
    return () => {
      leave?.();
      mark(node, "role", undefined);
      mark(node, "tabindex", undefined);
    };
  }, [body, touched]);
  const swiped = useSwiped(card.swipe, scope);
  useLayoutEffect(() => swiped?.(body.current?.parentElement ?? null), [body, swiped]);
}

/** Puts what the widget remembers back to its start, so many seconds after the last touch on it. */
function useRest(body: RefObject<HTMLElement | null>, { rest, my, decides }: Widget, scope: Scope) {
  useEffect(() => {
    if (!rest || !my) return;
    const { fingers, card } = scope;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const wait = () => {
      clearTimeout(timer);
      timer = setTimeout(() => {
        if (fingers.isDown) return wait();
        for (const [id, start] of Object.entries(my)) if (!decides?.[id]) scope.remember(id, start);
      }, rest * 1000);
    };
    const isOn = (one: EventTarget) =>
      one === body.current?.parentElement || (one instanceof HTMLElement && one.dataset.of === card.id);
    const deaf = fingers.hear((path) => path.some(isOn) && wait());
    return () => {
      deaf();
      clearTimeout(timer);
    };
  }, [body, rest, my, decides, scope]);
}

const versions = new WeakMap<Widget, number>();
let last = 0;
/** A number for each widget there is. One that was changed is another. */
function versionOf(widget: Widget): number {
  const known = versions.get(widget) ?? ++last;
  versions.set(widget, known);
  return known;
}

/** `dress` is the number of its sheet, when it has something for itself: see cardSheet in theme/sheet.ts. `vary`: its variant in the theme. */
export const Card = memo(function Card({
  floats,
  isPinned,
  isOnRail,
  isWide,
  dress,
  vary,
  surface,
  pad,
  lessWide = 0,
  lessHigh = 0,
  thick,
  ...given
}: CardProps) {
  const { box, card } = given;
  const most = isOnRail ? 0 : mostOfTheirs(Math.min(box.width, box.height));
  // With more room at its edge it is a smaller one for its widget.
  const room = { width: box.width - lessWide, height: box.height - lessHigh };
  const shape = pad || thick ? `${pad} ${thick}` : "";
  return (
    <section
      className="card"
      data-part="card"
      data-card={card.id}
      data-floats={floats ? "" : undefined}
      data-pinned={isPinned ? "" : undefined}
      data-on-rail={isOnRail}
      data-wide={isWide ? "" : undefined}
      data-dress={dress}
      data-vary={vary}
      data-surface={surface}
      style={{ ...box, "--most-pad": `${most}px`, padding: pad } as CSSProperties}
    >
      <Guard {...given}>
        {(failed) => <Body {...given} isOnRail={isOnRail} isWide={isWide} box={room} shape={shape} failed={failed} />}
      </Guard>
    </section>
  );
});
type CardProps = Given & {
  box: Box;
  floats: boolean;
  isPinned: boolean;
  dress?: number;
  vary?: number;
  surface?: "plain" | "none";
  /** What it leaves free at its edge by its own look, as CSS, and how much smaller it is for that, in px. */
  pad?: string;
  lessWide?: number;
  lessHigh?: number;
  /** How thick its bars are against the usual. */
  thick?: number;
};
