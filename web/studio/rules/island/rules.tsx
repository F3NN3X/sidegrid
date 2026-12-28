import { useLayoutEffect, useRef } from "react";
import type { Condition, IslandRule, WireRules } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dot } from "../../../ui/dot.tsx";
import { Switch } from "../../../ui/switch.tsx";
import type { How } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { useFormAround } from "../../form/around.tsx";
import { go } from "../../frame/address.ts";
import { say } from "../../frame/messages.tsx";
import { useTell } from "../../pick/condition/condition.tsx";
import { first, inWords } from "../../pick/condition/sentence.ts";
import { ValueButton } from "../../pick/value/button.tsx";
import { useWritten } from "../../pick/value/written.ts";
import { NotOfDisplay } from "./asked.tsx";
import { addRule, addWithOther, MOST_RULES, onRule, removeRule, settled, stepRule } from "./changes.ts";
import styles from "./island.module.css";
import type { Fields } from "./island.tsx";
import type { Looked } from "./preview.tsx";
import { useIsRead } from "./read.ts";
import { READY } from "./ready.ts";
import { RuleEditor } from "./rule.tsx";
import { wordOf } from "./word.ts";

interface Props extends Fields {
  stands: WireRules | undefined;
  /** How the document stands. */
  is: string;
  /** Such as `mine/desk`. */
  name: string;
  /** The rule that is open, by its id. */
  open: string | undefined;
  onOpen: (id: string | undefined) => void;
  onLooked: (looked: Partial<Looked>) => void;
  /** The displays whose own settings have no island. */
  without: readonly string[];
  /** Has it in the picture, and the picture in the window. */
  onShow: (id: string) => void;
}

/** What can stand in a text, by its type. */
const IN_TEXT = ["number", "text", "word", "bool", "time"];
type Part = "open" | "use" | "up" | "down";

/** What it shows by itself: the rules it has, in order, and under them those that are ready. */
export function RulesPart(props: Props) {
  const { island, onIsland, stands, is, name, open, onOpen, onLooked, without, onShow } = props;
  const { rules = [] } = island;
  const { names } = useFormAround();
  const tell = useTell();
  const box = useRef<HTMLDivElement>(null);
  /** Where the focus goes after the next drawing. Without a rule it is what makes a new one. */
  const next = useRef<{ rule?: string; part: Part }>(undefined);
  useLayoutEffect(() => {
    const to = next.current;
    next.current = undefined;
    if (!to) return;
    const row = to.rule && box.current?.querySelector(`[data-rule="${CSS.escape(to.rule)}"]`);
    if (!row) return box.current?.querySelector<HTMLElement>("[data-new] button")?.focus();
    const part = row.querySelector<HTMLButtonElement>(`[data-part="${to.part}"]`);
    // At an end it can't go on that way.
    (part && !part.disabled ? part : row.querySelector<HTMLElement>('[data-part="open"]'))?.focus();
  });
  const isFull = rules.length >= MOST_RULES;
  const others = READY.filter(({ rule }) => !rules.some(({ id }) => id === rule.id));
  const look = (id: string) => onLooked({ at: "rule", rule: id });
  const remove = (rule: IslandRule) => {
    const at = rules.indexOf(rule);
    next.current = { rule: (rules[at + 1] ?? rules[at - 1])?.id, part: "open" };
    onOpen(undefined);
    onIsland(removeRule(rule.id));
    say("The rule is deleted. Ctrl+Z takes it back.");
  };
  const make = (value: string) => {
    const title = tell.name(value).slice(0, 60);
    const canBeRead = IN_TEXT.includes(names.info(value).type ?? "number");
    const when: Condition = first(value, tell.sort(value), tell.over(value));
    // Off until somebody has looked at it: half a rule would be on a display at once.
    const rule = settled({ id: "", title, when, show: canBeRead ? `{${value}}` : title, off: true } as IslandRule);
    let made: string | undefined;
    onIsland((now) => {
      const after = addRule(rule)(now);
      made = after?.rules?.at(-1)?.id;
      return after;
    });
    if (made === undefined) return;
    next.current = { rule: made, part: "open" };
    onOpen(made);
    look(made);
  };
  return (
    <div ref={box} className={styles.fields}>
      {rules.length > 0 && (
        <ol className={styles.rules} aria-label="Rules of the island">
          {rules.map((rule, i) => (
            <Row
              key={rule.id}
              {...{ rule, stands, is, name, island, without }}
              place={i + 1}
              count={rules.length}
              isOpen={open === rule.id}
              onRule={(change, how) =>
                onIsland(onRule(rule.id, change), { ...how, as: how?.as && `${rule.id} ${how.as}` })
              }
              onOpen={() => {
                onOpen(open === rule.id ? undefined : rule.id);
                look(rule.id);
              }}
              onShow={() => onShow(rule.id)}
              onUsed={() => look(rule.id)}
              onLooked={onLooked}
              onStep={(by) => {
                next.current = { rule: rule.id, part: by < 0 ? "up" : "down" };
                onIsland(stepRule(rule.id, by));
              }}
              onRemove={() => remove(rule)}
            />
          ))}
        </ol>
      )}
      {others.length > 0 && (
        <>
          <h4 className={styles.sub}>Ready to switch on</h4>
          <ul className={styles.ready} aria-label="Rules that are ready">
            {others.map(({ rule, about, also }) => (
              <li key={rule.id}>
                <span>
                  <b>{rule.title}</b>
                  <small>{about}</small>
                </span>
                <Switch
                  aria-label={rule.title}
                  checked={false}
                  disabled={isFull}
                  onChange={() => {
                    next.current = { rule: rule.id, part: "use" };
                    onIsland(addWithOther({ rule, about, also }));
                    onLooked({ at: "rule", rule: rule.id, isOpen: rule.open !== undefined });
                    say(`${rule.title} is on the island now.`);
                  }}
                />
              </li>
            ))}
          </ul>
        </>
      )}
      <div data-new className={styles.new}>
        {isFull ? (
          <small>{`An island has ${MOST_RULES} rules at most.`}</small>
        ) : (
          <>
            <NotOfDisplay>
              <ValueButton label="A rule of your own" chosen="" onChoose={make} />
            </NotOfDisplay>
            <small>Choose the value it is about. It is off until you switch it on.</small>
          </>
        )}
      </div>
    </div>
  );
}

interface RowProps extends Pick<Props, "stands" | "is" | "name" | "island" | "without" | "onLooked"> {
  rule: IslandRule;
  /** Its place in the list, from 1. */
  place: number;
  count: number;
  isOpen: boolean;
  onRule: (change: (rule: IslandRule) => IslandRule | undefined, how?: How) => void;
  onOpen: () => void;
  onShow: () => void;
  /** It was switched on or off. */
  onUsed: () => void;
  onStep: (by: 1 | -1) => void;
  onRemove: () => void;
}

/** One rule as a sentence, with how it stands now. A press on it opens what can be changed. */
function Row(props: RowProps) {
  const { rule, place, count, isOpen, stands, is, name, island, without, onRule, onLooked } = props;
  const isRead = useIsRead();
  const { id, title, when, show, off } = rule;
  const tell = useTell();
  const written = useWritten();
  const timeOf = (at: number) => written(at, { type: "time" });
  const word = wordOf(rule, { island, stands, is, without, isRead, nameOf: tell.name, timeOf });
  const isPlain = typeof when === "string" && !when.startsWith("!") && tell.sort(when) === "switch";
  const says = show.replace(/\{([^{}:]+)(:[^{}]*)?\}/g, (_, value: string) => tell.name(value));
  return (
    <li
      className={styles.rule}
      data-rule={id}
      data-idle={off ? "" : undefined}
      data-shown={word?.isShown ? "" : undefined}
    >
      <div className={styles.row}>
        <b className={styles.number}>{place}</b>
        <button type="button" data-part="open" className={styles.words} aria-expanded={isOpen} onClick={props.onOpen}>
          <b>{title}</b>
          <span>{`When ${isPlain ? tell.name(when) : inWords(when, tell)}, show “${says}”`}</span>
          <small>
            <Dot state={word?.color ?? "none"} />
            <span>
              {(word?.words ?? ["Asking the server"]).map((line) => (
                <span key={line}>{line}</span>
              ))}
            </span>
          </small>
        </button>
        <span className={styles.does}>
          {word?.lacks && <Button onClick={() => go("sources")}>Go to Data sources</Button>}
          <Button icon="eye" tip="In the picture above" aria-label={`Show ${title}`} onClick={props.onShow}>
            Show it
          </Button>
          <Switch
            data-part="use"
            aria-label={`Use ${title}`}
            checked={!off}
            onChange={({ target }) => {
              onRule((now) => put(now, "off", target.checked ? undefined : true));
              props.onUsed();
            }}
          />
        </span>
      </div>
      {isOpen && (
        <div className={styles.inside}>
          <div className={styles.tools}>
            <Button
              data-part="up"
              icon="up"
              tip="Earlier: it comes before those under it"
              disabled={place === 1}
              onClick={() => props.onStep(-1)}
            >
              Up
            </Button>
            <Button data-part="down" icon="down" disabled={place === count} onClick={() => props.onStep(1)}>
              Down
            </Button>
            <Button icon="trash" onClick={props.onRemove}>
              Delete
            </Button>
          </div>
          <RuleEditor {...{ rule, name, onRule, onLooked }} />
        </div>
      )}
    </li>
  );
}
