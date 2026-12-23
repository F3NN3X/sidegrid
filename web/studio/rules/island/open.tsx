import { useEffect, useMemo, useState } from "react";
import type { Element, Widget } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { useAround } from "../../draw/around.ts";
import { wornOn } from "../../draw/one.ts";
import type { How } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { say } from "../../frame/messages.tsx";
import { AddDialog } from "../../pick/part/add.tsx";
import { FieldLine } from "../../pick/part/controls.tsx";
import { fieldsOf } from "../../pick/part/fields.ts";
import { add, goalOf, isNot, move, type Not, type Placed, remove } from "../../pick/part/move.ts";
import { kindOf, listOf, nameOf, partAt, partsOf } from "../../pick/part/parts.ts";
import { onSeen, placeNow } from "../../pick/part/still.ts";
import { Tree } from "../../pick/part/tree.tsx";
import { useCalled, useFields } from "../../pick/part/words.ts";
import { CalledHere } from "../../pick/value/now.ts";
import styles from "./island.module.css";
import { READY } from "./ready.ts";
import type { RuleProps } from "./rule.tsx";

/** All of it, where the widget builder looks for the usual arrangement. */
const ROOT = "view";
/** The builder's parts are about a widget, so what is open is one, with nothing in it but this. */
const widgetOf = (view: Element) => ({ format: 1, title: "Open", icon: "star", view }) as Widget;
const STARTS = READY.filter(({ rule }) => rule.open);
const NOT_THERE = "It isn't there any more";
const nothing = () => {};
const noTitle = () => undefined;

/** What it looks like when it is open: something to begin with, or its parts. */
export default function OpenFields(props: RuleProps) {
  const { rule, onRule, onLooked } = props;
  const { open, id } = rule;
  const isThere = open !== undefined;
  // What is changed here is seen as soon as it is unfolded.
  useEffect(() => {
    if (isThere) onLooked({ at: "rule", rule: id, isOpen: true });
  }, [isThere, id, onLooked]);
  if (open) return <Parts {...props} open={open} />;
  const begin = (next: Element) => onRule((now) => ({ ...now, open: next }));
  return (
    <div className={styles.fields}>
      <p className={styles.dim}>A tap doesn't open it. Begin with one of these, and change what you like.</p>
      <Buttons>
        <Button onClick={() => begin({ text: rule.show, style: "title", lines: 3 } as Element)}>
          What it says, larger
        </Button>
        {STARTS.map(({ rule: one }) => (
          <Button key={one.id} onClick={() => begin(one.open as Element)}>{`As “${one.title}”`}</Button>
        ))}
      </Buttons>
    </div>
  );
}

function Parts({ rule, name, open, onRule, onLooked }: RuleProps & { open: Element }) {
  const around = useAround();
  const widget = useMemo(() => widgetOf(open), [open]);
  const [kept, setChosen] = useState({ at: ROOT, widget });
  const [isAdding, setAdding] = useState(false);
  // The same part, wherever it stands by now.
  const at = placeNow(kept.widget, kept.at, widget) ?? ROOT;
  if (kept.widget !== widget) setChosen({ at, widget });
  const part = partAt(widget, at);
  const fields = useFields(part && listOf(widget, part.at));
  const called = useCalled(widget, fields);
  const seen = useMemo(() => partsOf(widget).map(({ at, depth }) => ({ at, depth })), [widget]);
  const screen = around?.screens.get(name)?.doc;
  const worn = useMemo(() => (screen ? wornOn({ screen }) : { theme: "sidegrid/classic" }), [screen]);

  const change = (to: (now: Widget) => Widget | undefined, how?: How) => {
    onRule(
      (now) => {
        const next = now.open && to(widgetOf(now.open));
        return next && { ...now, open: next.view as Element };
      },
      how && { ...how, as: how.as && `open ${how.as}` },
    );
    onLooked({ at: "rule", rule: rule.id, isOpen: true });
  };
  /** What comes, goes or moves is chosen then, or what is left where it was. */
  const arrange = (does: (now: Widget, find: (at: string) => string | undefined) => Placed | Not | undefined) => {
    let done: Placed | Not | undefined;
    change((now) => {
      done = does(now, (at) => placeNow(widget, at, now));
      return done && !isNot(done) ? done.widget : undefined;
    });
    if (!done || isNot(done)) say(`${done ? done.why : NOT_THERE}.`);
    else setChosen({ at: done.at ?? ROOT, widget: done.widget });
  };
  const step = (by: "earlier" | "later") => {
    const goal = goalOf(widget, at, by);
    if (isNot(goal)) return say(`${goal.why}.`);
    arrange((now, find) => {
      const [own, to] = [find(at), find(goal.at)];
      return own === undefined || to === undefined ? undefined : move(now, own, { ...goal, at: to });
    });
  };
  return (
    <CalledHere value={called}>
      <div className={styles.tools}>
        <Button icon="plus" onClick={() => setAdding(true)}>
          Add a part
        </Button>
        <Button
          onClick={() => {
            onRule((now) => put(now, "open", undefined));
            onLooked({ isOpen: false });
          }}
        >
          Don't open any more
        </Button>
      </div>
      <div className={styles.parts}>
        <div className={styles.tree}>
          <Tree
            {...{ widget, seen }}
            label="Parts of what is open"
            chosen={at}
            onChoose={(at) => setChosen({ at, widget })}
            onEnter={nothing}
            onHold={nothing}
          />
        </div>
        {part && (
          <section className={styles.fields} aria-label={nameOf(part.spec)}>
            <div className={styles.tools}>
              <b>{nameOf(part.spec)}</b>
              {at !== ROOT && (
                <>
                  <Button kind="bare" icon="up" tip="Earlier" onClick={() => step("earlier")} />
                  <Button kind="bare" icon="down" tip="Later" onClick={() => step("later")} />
                  <Button
                    kind="bare"
                    icon="trash"
                    tip="Delete it, with all that is in it"
                    onClick={() =>
                      arrange((now, find) => {
                        const own = find(at);
                        return own === undefined ? undefined : remove(now, own);
                      })
                    }
                  />
                </>
              )}
            </div>
            {fieldsOf(kindOf(part.spec), part.spec).map((group) => (
              <div key={`${at} ${group.title}`} className={styles.fields}>
                <h4 className={styles.sub}>{group.title}</h4>
                {group.fields.map((field) => (
                  <FieldLine
                    key={field.key}
                    {...{ field, fields }}
                    spec={part.spec}
                    written={(id) => id}
                    setSpec={(to, how) => change(onSeen(widget, at, to), { ...how, as: how?.as && `${at} ${how.as}` })}
                    settingTitle={noTitle}
                    onSetting={nothing}
                    usualOf={noTitle}
                  />
                ))}
              </div>
            ))}
          </section>
        )}
      </div>
      {isAdding && around && (
        <AddDialog
          {...{ widget, around, worn }}
          on={name}
          chosen={at === ROOT ? undefined : part}
          root={ROOT}
          onAdd={(goal, made) => {
            setAdding(false);
            arrange((now, find) => {
              const to = find(goal.at);
              return to === undefined ? undefined : add(now, { ...goal, at: to }, made);
            });
          }}
          onClose={() => setAdding(false)}
        />
      )}
    </CalledHere>
  );
}
