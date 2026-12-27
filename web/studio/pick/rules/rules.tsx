import { type PointerEvent, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Drawn } from "../../../engine/source.ts";
import type { Condition, Rule, Screen, Widget, WireRulesDisplay } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { useRested } from "../../draw/rested.ts";
import type { Doc, State } from "../../files/document.ts";
import { FormProvider } from "../../form/around.tsx";
import { Line } from "../../form/line.tsx";
import { Pictures } from "../../form/pictures.tsx";
import { GONE } from "../../form/settings.ts";
import { follow } from "../../frame/follow.ts";
import { say } from "../../frame/messages.tsx";
import { useUnsaved } from "../../frame/unsaved.tsx";
import { ConditionChooser } from "../condition/condition.tsx";
import { addRule, MOST_RULES, orderRule, removeRule, stepRule } from "./changes.ts";
import { RuleCard } from "./rule.tsx";
import styles from "./rules.module.css";
import { useStands } from "./stands.ts";
import { TriedNotes, tryOut } from "./try.tsx";

/** So near an end of what is scrolled it goes on, by so many px each time it is drawn. */
const [NEAR, STEP] = [60, 12];
/** Rules stand on no card. */
const [NO_CARD, NO_WIDGET] = [{ id: "", widget: "" }, {} as Widget];

const FULL = <small>{`A screen has ${MOST_RULES} rules at most.`}</small>;

interface Props {
  /** Of `mine/desk` it is `desk`. */
  id: string;
  file: Doc<Screen>;
  screen: Screen;
  is: State<Screen>["is"];
  drawn: Drawn;
  /** Only the rules of this page. Left out: all of them. */
  only?: string;
}

/** The rules of a screen, or those of one page with their places in the whole list: made, changed, put in order and tried out. */
export function Rules(props: Props) {
  const { drawn, screen } = props;
  return (
    <FormProvider card={NO_CARD} widget={NO_WIDGET} drawn={drawn} pages={screen.pages}>
      <List {...props} />
    </FormProvider>
  );
}

/** Each page by itself, to be drawn. A rule that changes draws none of them again. */
function usePages(screen: Screen) {
  const { rules: _, ...look } = screen;
  const rested = useRested(look);
  return useMemo(
    () =>
      rested.pages.map((page) => ({ id: page.id, title: page.title, screen: { ...rested, pages: [page] } as Screen })),
    [rested],
  );
}

function List({ id: of, file, screen, is, only }: Props) {
  const { rules = [] } = screen;
  const name = `mine/${of}`;
  const shown = rules.filter((rule) => only === undefined || rule.page === only);
  const [stands, askAgain] = useStands(name, shown, is);
  const pages = usePages(screen);
  const [open, setOpen] = useState<string>();
  const [isNew, setNew] = useState(false);
  const [failed, setFailed] = useState<string>();
  const [carried, setCarried] = useState<{ id: string; before: string | undefined }>();
  const list = useRef<HTMLOListElement>(null);
  const more = useRef<HTMLDivElement>(null);
  /** Where the focus goes after the next drawing: a part of a rule, or what makes a new one. */
  const next = useRef<{ rule?: string; part: "grip" | "open" }>(undefined);
  useLayoutEffect(() => {
    const to = next.current;
    next.current = undefined;
    if (!to) return;
    const card = to.rule && list.current?.querySelector(`[data-rule="${CSS.escape(to.rule)}"]`);
    const part = card
      ? card.querySelector<HTMLElement>(`[data-part="${to.part}"]`)
      : more.current?.querySelector("button");
    part?.focus();
  });

  const step = (rule: Rule, by: 1 | -1) => {
    next.current = { rule: rule.id, part: "grip" };
    file.change(stepRule(rule.id, by));
  };
  const remove = (rule: Rule) => {
    const at = shown.indexOf(rule);
    next.current = { rule: (shown[at + 1] ?? shown[at - 1])?.id, part: "open" };
    file.change(removeRule(rule.id));
    say("The rule is deleted. Ctrl+Z takes it back.");
  };
  const drag = (rule: Rule, event: PointerEvent) => {
    if (event.button !== 0) return;
    const scrolled = list.current?.closest("main, aside");
    let y = event.clientY;
    let before: string | undefined;
    let frame = 0;
    const look = () => {
      const cards = [...(list.current?.querySelectorAll<HTMLElement>("[data-rule]") ?? [])];
      const under = cards.find((card) => {
        const { top, height } = card.getBoundingClientRect();
        return y < top + height / 2;
      });
      before = under?.dataset.rule;
      setCarried((now) => (now && now.before === before ? now : { id: rule.id, before }));
    };
    const scroll = () => {
      frame = requestAnimationFrame(scroll);
      const box = scrolled?.getBoundingClientRect();
      const by = !box ? 0 : y < box.top + NEAR ? -STEP : y > box.bottom - NEAR ? STEP : 0;
      if (by === 0) return;
      scrolled?.scrollBy(0, by);
      look();
    };
    follow(event.nativeEvent, {
      cursor: "grabbing",
      onBegin: scroll,
      onMove(moved) {
        y = moved.clientY;
        look();
      },
      onEnd(isDone) {
        cancelAnimationFrame(frame);
        setCarried(undefined);
        if (!isDone) return;
        // Behind the last one that is seen: others can come after that.
        const last = shown.at(-1);
        const behind = last && rules[rules.indexOf(last) + 1]?.id;
        file.change(orderRule(rule.id, before ?? behind));
      },
    });
  };
  const tryIt = async (rule: Rule, display: WireRulesDisplay) => {
    // The page can be a new one that the display doesn't have yet.
    await file.flush();
    setFailed(await tryOut(display.id, { screen: name, page: rule.page }));
    askAgain();
  };
  const goBack = async (display: string) => {
    setFailed(await tryOut(display));
    askAgain();
  };
  const isFull = rules.length >= MOST_RULES;
  const close = () => {
    next.current = { part: "open" };
    setNew(false);
  };
  return (
    <div className={styles.all} data-help="sidegrid/rules">
      <div className={styles.notes}>
        {failed && <Note kind="alert">{failed}</Note>}
        <TriedNotes stands={stands} screen={screen} onEnd={goBack} />
      </div>
      {shown.length > 0 && (
        <ol ref={list} className={styles.list} aria-label="Rules">
          {shown.map((rule) => (
            <RuleCard
              key={rule.id}
              {...{ file, screen, name, rule, stands, is, pages }}
              place={rules.indexOf(rule) + 1}
              isNarrowed={only !== undefined}
              isOpen={open === rule.id}
              isCarried={carried?.id === rule.id}
              mark={
                !carried
                  ? undefined
                  : carried.before === rule.id
                    ? "before"
                    : !carried.before && rule === shown.at(-1)
                      ? "after"
                      : undefined
              }
              onOpen={() => setOpen(open === rule.id ? undefined : rule.id)}
              onDrag={(event) => drag(rule, event)}
              onStep={(by) => step(rule, by)}
              onRemove={() => remove(rule)}
              onTry={(display) => tryIt(rule, display)}
            />
          ))}
        </ol>
      )}
      {isNew ? (
        <NewRule
          {...{ name, screen, pages, only }}
          onAdd={(rule) => {
            const before = file.state().doc;
            file.change(addRule(rule));
            const after = file.state().doc;
            // Somebody else has just changed the screen, and the form says by itself what is in the way.
            if (after === before) return;
            next.current = { rule: after?.rules?.at(-1)?.id, part: "open" };
            setNew(false);
          }}
          onClose={close}
        />
      ) : (
        <div ref={more} className={styles.more}>
          <Button icon="plus" disabled={isFull} onClick={() => setNew(true)}>
            New rule
          </Button>
          {isFull && FULL}
        </div>
      )}
    </div>
  );
}

interface NewProps {
  name: string;
  screen: Screen;
  pages: ReturnType<typeof usePages>;
  only: string | undefined;
  onAdd: (rule: Omit<Rule, "id">) => void;
  onClose: () => void;
}

/** It is only here until it is whole: half a rule would change a display that somebody looks at. */
function NewRule({ name, screen, pages, only, onAdd, onClose }: NewProps) {
  const [when, setWhen] = useState<Condition>();
  const [asked = only, setPage] = useState<string>();
  /** Somebody else can have deleted it since. */
  const page = screen.pages.find(({ id }) => id === asked)?.id;
  const isFull = (screen.rules?.length ?? 0) >= MOST_RULES;
  const box = useRef<HTMLElement>(null);
  useUnsaved("rule", () => when !== undefined);
  useLayoutEffect(() => {
    box.current?.scrollIntoView({ block: "nearest" });
    box.current?.querySelector("button")?.focus();
  }, []);
  return (
    <section ref={box} className={styles.new} aria-label="New rule">
      <h3>New rule</h3>
      <Line isTall label="When">
        <ConditionChooser
          value={when}
          onChange={(change) =>
            setWhen((now) => {
              const next = change(now);
              return next === GONE ? now : next;
            })
          }
        />
      </Line>
      {only === undefined && (
        <Line isTall label="Show">
          <div className={styles.pages}>
            <Pictures isUncut label="Show" name={name} options={pages} value={page} onValue={setPage} />
          </div>
        </Line>
      )}
      <Buttons>
        <Button
          kind="main"
          disabled={isFull || when === undefined || page === undefined}
          onClick={() => when !== undefined && page !== undefined && onAdd({ when, page })}
        >
          Add the rule
        </Button>
        <Button onClick={onClose}>Cancel</Button>
      </Buttons>
      {isFull && FULL}
    </section>
  );
}
