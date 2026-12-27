import { type PointerEvent, useState } from "react";
import type { Rule, Screen, WireRules, WireRulesDisplay } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dot } from "../../../ui/dot.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { NumberField } from "../../../ui/number.tsx";
import { Switch } from "../../../ui/switch.tsx";
import { Small } from "../../draw/small.tsx";
import type { Doc, How, State } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { Line } from "../../form/line.tsx";
import { type Drawn, Pictures } from "../../form/pictures.tsx";
import { GONE } from "../../form/settings.ts";
import { type Change, ConditionChooser, useTell } from "../condition/condition.tsx";
import { inWords } from "../condition/sentence.ts";
import { useWritten } from "../value/written.ts";
import { onRule } from "./changes.ts";
import styles from "./rules.module.css";
import { TryButton } from "./try.tsx";
import { HELD, wordOf } from "./word.ts";

/** As long as a rule can have to hold, in seconds. */
const LONGEST = 3600;

interface Props {
  file: Doc<Screen>;
  screen: Screen;
  /** Such as `mine/desk`. */
  name: string;
  rule: Rule;
  /** Its place in the whole list, from 1. */
  place: number;
  stands: WireRules | undefined;
  is: State<Screen>["is"];
  pages: readonly Drawn[];
  /** Only the rules of its page are shown, so which page it is needn't be said. */
  isNarrowed: boolean;
  isOpen: boolean;
  isCarried: boolean;
  /** What is dragged would come here. */
  mark: "before" | "after" | undefined;
  onOpen: () => void;
  onDrag: (event: PointerEvent) => void;
  onStep: (by: 1 | -1) => void;
  onRemove: () => void;
  onTry: (display: WireRulesDisplay) => void;
}

/** One rule as a sentence, with how it stands now. A press on it opens what can be changed. */
export function RuleCard(props: Props) {
  const { file, screen, name, rule, place, stands, is, pages, isNarrowed, isOpen } = props;
  const tell = useTell();
  const { id, when, page } = rule;
  const title = screen.pages.find((one) => one.id === page)?.title;
  // "When a game is running" says it already.
  const isPlain = typeof when === "string" && !when.startsWith("!") && tell.sort(when) === "switch";
  const words = isPlain ? tell.name(when) : inWords(when, tell);
  const written = useWritten();
  const timeOf = (at: number) => written(at, { type: "time" });
  const word = wordOf(rule, { stands, screen, is, nameOf: tell.name, timeOf });
  const picture = pages.find((one) => one.id === page);
  const change = (next: (rule: Rule) => Rule | undefined, how?: How) =>
    file.change(onRule(id, next), { ...how, as: how?.as && `${id} ${how.as}` });
  return (
    <li
      className={styles.rule}
      data-rule={id}
      data-idle={rule.off ? "" : undefined}
      data-shown={word?.isShown ? "" : undefined}
      data-carried={props.isCarried || undefined}
      data-mark={props.mark}
    >
      <div className={styles.row}>
        <button
          type="button"
          data-part="grip"
          className={styles.grip}
          aria-label={`Rule ${place} of ${screen.rules?.length}. The arrow keys move it`}
          data-tip="Pull it to another place, or use the arrow keys"
          onPointerDown={props.onDrag}
          onKeyDown={(event) => {
            const by = { ArrowUp: -1, ArrowDown: 1 }[event.key] as 1 | -1 | undefined;
            if (!by) return;
            event.preventDefault();
            props.onStep(by);
          }}
        >
          <Icon name="grip" />
          <b>{place}</b>
        </button>
        {!isNarrowed && (
          <span className={styles.picture}>
            {picture ? <Small name={name} screen={picture.screen} /> : <Icon name="alert" />}
          </span>
        )}
        <button type="button" data-part="open" className={styles.words} aria-expanded={isOpen} onClick={props.onOpen}>
          <span>
            {"When "}
            <b>{words}</b>
            {!isNarrowed && (
              <>
                {", show "}
                <b>{title ?? page}</b>
              </>
            )}
          </span>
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
          {title !== undefined && <TryButton page={title} stands={stands} onTry={props.onTry} />}
          <Switch
            aria-label={`Use rule ${place}`}
            checked={!rule.off}
            onChange={({ target }) => change((now) => put(now, "off", target.checked ? undefined : true))}
          />
          <Button
            kind="bare"
            icon="trash"
            tip="Delete the rule"
            aria-label={`Delete rule ${place}`}
            onClick={props.onRemove}
          />
        </span>
      </div>
      {isOpen && (
        <div className={styles.inside}>
          <When rule={rule} onChange={change} />
          {!isNarrowed && (
            <Line isTall label="Show">
              <div className={styles.pages}>
                <Pictures
                  isUncut
                  label="Show"
                  name={name}
                  options={pages}
                  value={page}
                  onValue={(next) => change((now) => ({ ...now, page: next }))}
                />
              </div>
            </Line>
          )}
          <Line
            label="Once that has been so for, in seconds"
            onReset={rule.for === undefined ? undefined : () => change((now) => put(now, "for", undefined))}
          >
            <NumberField
              value={rule.for ?? HELD}
              min={0}
              max={LONGEST}
              onValue={(next) => next !== undefined && change((now) => put(now, "for", next), { as: "for" })}
            />
          </Line>
        </div>
      )}
    </li>
  );
}

type OnRule = (next: (rule: Rule) => Rule | undefined, how?: How) => void;

/** A rule always has a condition: taken away, it stays in the file until there is another one. */
function When({ rule, onChange }: { rule: Rule; onChange: OnRule }) {
  const [isAway, setAway] = useState(false);
  const set = (next: Change, how?: How) => {
    if (!isAway && next(rule.when) === undefined) return setAway(true);
    setAway(false);
    onChange(
      (now) => {
        const when = next(isAway ? undefined : now.when);
        return when === GONE || when === undefined ? undefined : { ...now, when };
      },
      how && { ...how, as: how.as && `when ${how.as}` },
    );
  };
  return (
    <Line isTall label="When">
      <ConditionChooser
        value={isAway ? undefined : rule.when}
        none="The rule stays as it is until you choose another value."
        isPart
        onChange={set}
      />
      {isAway && <Button onClick={() => setAway(false)}>Keep it as it is</Button>}
    </Line>
  );
}
