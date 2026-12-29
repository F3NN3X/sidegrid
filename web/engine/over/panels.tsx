// What a stage has over its page beside the details of a card: more keys to choose from, and a request of an agent.
import { memo, useMemo, useSyncExternalStore } from "react";
import type { Key as KeySpec, WireLiveAsk } from "../../formats/types";
import type { Deed } from "../actions/key";
import { deedOf } from "../actions/run";
import { touches } from "../actions/use";
import { Line } from "../elements/text/text";
import { Icon } from "../icons/icon";
import type { Scope } from "../scope";
import type { Went } from "../source";
import type { Opened } from "./opened";
import { Panel } from "./panel";
import { type Reads, useOwnScope } from "./scope";

/** Milliseconds until the keys close after one was done: long enough to see that it was. */
const SEEN = 700;

/** A key of those that a key opens. The keys go when it is done, and stay when it isn't. */
const More = memo(function More({ of, scope, asked }: { of: KeySpec; scope: Scope; asked?: Partial<Deed> }) {
  const ref = useMemo(() => {
    const { opened } = scope;
    const tap = (): Deed | undefined => {
      const own = deedOf(of.tap, scope, of.title);
      const deed = own && { ...own, ...asked };
      const before = opened.panel;
      const close = (went: Went) => {
        const hide = () => opened.panel === before && opened.hide();
        if (went.isDone) setTimeout(hide, deed?.isSent ? SEEN : 0);
        return went;
      };
      return deed && { ...deed, run: async (isSure) => close(await deed.run(isSure)) };
    };
    return touches(scope.fingers, { tap });
  }, [of, scope, asked]);
  return (
    <button type="button" className="button" data-part="button" data-size="L" ref={ref}>
      {of.icon && <Icon name={of.icon} scope={scope} />}
      {of.title && <Line part="text" template={of.title} scope={scope} />}
    </button>
  );
});

function useOpened(opened: Opened) {
  const panel = useSyncExternalStore(opened.listen, () => opened.panel);
  const asks = useSyncExternalStore(opened.listen, () => opened.asks);
  return { panel, asks };
}

export function Panels(reads: Reads) {
  const { opened } = reads.shared;
  const { panel, asks } = useOpened(opened);
  const own = useOwnScope("panels", reads);
  if (!panel) return null;
  if ("keys" in panel) {
    const { keys, scope, title, asked } = panel;
    return (
      <Panel
        name="Buttons"
        title={title && <Line part="title" template={title} scope={scope} />}
        close={opened.hide}
        scope={scope}
      >
        <div className="more-keys">
          {keys.map((one, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: these keys keep their order.
            <More key={i} of={one} scope={scope} asked={asked} />
          ))}
        </div>
      </Panel>
    );
  }
  if ("searches" in panel) {
    const { View, ...given } = panel;
    return <View {...given} />;
  }
  const ask = asks.find(({ id }) => id === panel.ask);
  return ask ? <Ask key={ask.id} of={ask} scope={own} /> : null;
}

/** What an agent asks, all of it, with a key for each answer. To allow it takes a hold. */
function Ask({ of, scope }: { of: WireLiveAsk; scope: Scope }) {
  const { fingers, opened, source } = scope;
  const { id, agent, project, tool, fields } = of;
  const [deny, allow] = useMemo(() => {
    const answer = async (answer: "allow" | "deny", isSure: boolean): Promise<Went> => {
      const went = await source.answer({ id, answer, ...(isSure && { confirmed: true }) });
      if (went.isDone) opened.hide();
      return went;
    };
    const run = (what: "allow" | "deny") => (isSure: boolean) => answer(what, isSure);
    return [
      touches(fingers, { tap: () => ({ isSent: true, run: run("deny") }) }),
      touches(fingers, { tap: () => ({ isSent: true, needs: "hold", run: run("allow") }) }),
    ];
  }, [id, fingers, opened, source]);
  const title = (
    <strong className="panel-title">
      {agent} asks to use {tool}
      {project && <small dir="auto">{project}</small>}
    </strong>
  );
  return (
    <Panel name={`${agent} asks`} title={title} close={opened.hide} scope={scope}>
      <dl className="ask">
        {fields.map(({ name, text }, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: an ask is never another one.
          <div key={i}>
            <dt>{name}</dt>
            <dd dir="auto">{text}</dd>
          </div>
        ))}
      </dl>
      <div className="answers">
        <button type="button" className="button" data-part="button" data-size="L" ref={deny}>
          Deny
        </button>
        <button type="button" className="button" data-part="button" data-size="L" ref={allow}>
          Hold to allow
        </button>
      </div>
    </Panel>
  );
}

/** The first of what agents ask, as a key that opens all of it. */
export function useAsk(scope: Scope) {
  const { opened, fingers } = scope;
  const { asks } = useOpened(opened);
  const [first] = asks;
  const id = first?.id;
  const ref = useMemo(() => {
    const open: Deed = {
      run: async () => {
        if (id !== undefined) opened.show({ ask: id });
        return { isDone: true };
      },
    };
    return touches(fingers, { tap: () => open });
  }, [id, opened, fingers]);
  if (!first) return undefined;
  const more = asks.length > 1 ? ` · ${asks.length - 1} more` : "";
  return { ref, says: `${first.agent} asks: ${first.tool}${more}` };
}

/** On a card that shows agents. */
export function AskOnCard({ scope }: { scope: Scope }) {
  const ask = useAsk(scope);
  if (!ask) return null;
  return (
    <button type="button" className="button ask-on" data-part="button" ref={ask.ref}>
      <Icon name="chat" scope={scope} />
      <span className="says" dir="auto">
        {ask.says}
      </span>
    </button>
  );
}
