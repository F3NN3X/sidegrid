import { type PointerEvent, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { same } from "../files/parts.ts";
import { useFormAround } from "../form/around.tsx";
import { follow } from "../frame/follow.ts";
import { say } from "../frame/messages.tsx";
import { nameOf, type Part, partAt } from "../pick/part/parts.ts";
import { type InfoOf, putInto, typesFor, writtenAs } from "../pick/part/put.ts";
import pointer from "../pick/value/carried.module.css";
import { type Found, find } from "../pick/value/found.ts";
import { Hidden } from "../pick/value/hidden.tsx";
import { ValueList } from "../pick/value/list.tsx";
import { useValues } from "../pick/value/now.ts";
import { Others } from "../pick/value/others.tsx";
import { partUnder } from "./canvas.tsx";
import styles from "./list.module.css";
import { changePart, type Work } from "./work.ts";

interface Props {
  work: Work;
  chosen: Part | undefined;
  /** Whose values are its own, and by which connection it is looked at. */
  source: string;
  connection: string | undefined;
  /** Where the one that is dragged would go. */
  onTarget: (at: string | undefined) => void;
  onChoose: (at: string) => void;
}

/** Every value there is, to put into a part: into the chosen one, or by dragging it onto one. */
export function Values({ work, chosen, source, connection, onTarget, onChoose }: Props) {
  const [asked, ask] = useState("");
  const [carried, setCarried] = useState<string>();
  const tag = useRef<HTMLParagraphElement>(null);
  const types = chosen && typesFor(chosen.spec);
  const all = useValues(types);
  const found = useMemo(() => find(all, asked), [all, asked]);
  /** As it is by the time it is let go. */
  const now = useRef(work);
  now.current = work;

  const { names } = useFormAround();
  const infoOf: InfoOf = (name) => names.info(name);
  const tryIn = (at: string, value: Found) => {
    const part = partAt(now.current.widget, at);
    return part && putInto(part.spec, value, writtenAs(value.id, source, connection), infoOf);
  };
  const put = (at: string, value: Found) => {
    const part = partAt(now.current.widget, at);
    const what = tryIn(at, value);
    if (!part || !what) return;
    if ("why" in what && typeof what.why === "string") return say(`${what.why}.`);
    const name = writtenAs(value.id, source, connection);
    if (same(what, part.spec)) return say("It shows this value already.");
    const isIn = changePart(now.current, at, (spec) => {
      const next = putInto(spec, value, name, infoOf);
      return "why" in next ? undefined : next;
    });
    if (isIn) say(`Assigned ${value.label} to ${nameOf(part.spec)}.`);
  };
  const drag = (value: Found, event: PointerEvent) => {
    if (event.button !== 0) return;
    let at: string | undefined;
    follow(event.nativeEvent, {
      cursor: "grabbing",
      onBegin: () => flushSync(() => setCarried(value.label)),
      onMove({ clientX, clientY }) {
        at = partUnder(clientX, clientY);
        const what = at === undefined ? undefined : tryIn(at, value);
        onTarget(what && !("why" in what) ? at : undefined);
        if (tag.current) tag.current.style.translate = `${clientX + 14}px ${clientY + 12}px`;
      },
      onEnd(isDone) {
        onTarget(undefined);
        flushSync(() => setCarried(undefined));
        if (!isDone || at === undefined) return;
        put(at, value);
        onChoose(at);
      },
    });
  };
  return (
    <>
      <small className={styles.goes}>
        {types
          ? `Choose one for the chosen part: ${nameOf(chosen.spec)}. Or drag it onto another.`
          : "Drag one onto a part, or choose a part that shows a value first."}
      </small>
      <ValueList
        {...{ found, asked }}
        onAsk={ask}
        onChoose={(value) => {
          if (!value) return;
          if (chosen) put(chosen.at, value);
          else say("Select a part or drag the value onto one.");
        }}
        onDrag={drag}
      />
      <Others />
      <Hidden />
      {carried !== undefined && (
        <p ref={tag} className={pointer.carried}>
          {carried}
        </p>
      )}
    </>
  );
}
