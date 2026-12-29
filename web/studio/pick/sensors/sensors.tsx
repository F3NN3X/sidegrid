import { type KeyboardEvent, type ReactNode, useEffect, useId, useState } from "react";
import type { WireConnection } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dot } from "../../../ui/dot.tsx";
import { Note } from "../../../ui/note.tsx";
import { Row, Rows } from "../../../ui/rows.tsx";
import { troubleOf } from "../../files/trouble.ts";
import { isPlain } from "../../frame/keys/list.ts";
import { say } from "../../frame/messages.tsx";
import { leave } from "../../frame/unsaved.tsx";
import { theLive } from "../../live.ts";
import { send, whyNot } from "../../server.ts";
import type { OpenForm } from "./form.tsx";
import { type How, howIs, PAIR, readOf, TITLES, type Which, whichOf } from "./how.ts";
import { addressFor, choose, usePick } from "./programs.ts";
import styles from "./sensors.module.css";

/** Whether there is a list of batteries. Undefined: nobody has said. */
function useBatteries(): boolean | undefined {
  const [has, setHas] = useState<boolean>();
  useEffect(() => theLive().listen("batteries", (_, value) => setHas(value !== null)), []);
  return has;
}

/** One that can be chosen, with how it is doing beside it. */
function One(props: {
  title: string;
  how: Partial<How>;
  isChosen: boolean;
  isOff: boolean;
  onChoose: () => void;
  action?: ReactNode;
  children?: ReactNode;
}) {
  const { title, how, isChosen, isOff, onChoose, action, children } = props;
  const id = useId();
  return (
    <div className={styles.one}>
      <label>
        <input
          type="radio"
          name="sensors-from"
          aria-label={title}
          aria-describedby={id}
          checked={isChosen}
          disabled={isOff}
          onChange={onChoose}
        />
        <span>
          <b>
            {how.state && <Dot state={how.state} />}
            {title}
          </b>
          <span id={id} className={styles.about}>
            {how.words}
          </span>
        </span>
      </label>
      {action}
      {children}
    </div>
  );
}

const STEPS: Readonly<Record<string, number>> = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 };

/** What is chosen is used at once, so the arrows only move the focus. Space and Enter choose. */
function onKeyDown(event: KeyboardEvent<HTMLElement>) {
  const { target, currentTarget, key } = event;
  // With another key held it is somebody else's: Alt and the arrow to the left go back.
  if (!isPlain(event) || !(target instanceof HTMLInputElement)) return;
  const step = STEPS[key];
  if (!step && key !== "Enter") return;
  event.preventDefault();
  if (!step) return target.click();
  const all = [...currentTarget.querySelectorAll<HTMLInputElement>("input:enabled")];
  all[(all.indexOf(target) + step + all.length) % all.length]?.focus();
}

interface Props {
  /** What is saved for InfoPanel 2. */
  infopanel?: WireConnection;
  /** Nobody can say now whether it is connected. */
  isUnknown?: boolean;
  /** How many readings there are. Undefined until somebody knows. */
  count?: number;
  /** What is left to do for a connection that was changed. */
  said?: string;
  open?: OpenForm;
  /** Undefined: the form that is open goes. */
  onOpen: (form?: OpenForm) => void;
}

/** Which program the sensors of the PC come from, chosen here, and what helps when there is none. */
export function Sensors({ infopanel, isUnknown = false, count, said, open, onOpen }: Props) {
  const { file, settings, chosen, state, known, main, instead } = usePick(infopanel, count);
  const hasBatteries = useBatteries();
  const now = chosen && whichOf(chosen);
  const isRead = state?.state === "ok";
  /** Nothing was found on this PC: it is most likely not running yet. */
  const isNone = state?.state === "stopped" && state.code === "not-found" && !chosen;
  const isShut = state?.state === "stopped" && state.code === PAIR;
  const trouble = troubleOf(settings);
  const isOff = !settings.doc || settings.is === "broken";

  const show = (form: OpenForm) => {
    // What is typed in it stays. Once its radio is pressed, saving it chooses it too.
    if (open?.of === form.of) return form.chooses && onOpen(form);
    leave(() => onOpen(form));
  };
  /** `isBack`: Rust Panel is where it was the last time, also on another PC. */
  const pick = (which: Which | undefined, isBack = true) => {
    if (which === "infopanel" && (!infopanel || infopanel.state === "key"))
      return show({ of: "infopanel", chooses: true });
    leave(async () => {
      onOpen(undefined);
      if (which === "infopanel" && infopanel?.state === "off") {
        const path = `/api/connections/${infopanel.id}/off`;
        const why = await send("PUT", path, { off: false }).then(
          (answer) => (answer.ok ? undefined : whyNot(answer)),
          () => "Server not responding. Check that Sidegrid is running.",
        );
        if (why) return say(`InfoPanel 2 isn't turned on: ${why}`);
      }
      await choose(
        file,
        which && addressFor(which, known.programs, isBack ? known.kept?.address : undefined),
        known.kept,
      );
    });
  };
  const byItself = (): Partial<How> => {
    const usual = "Uses Rust Panel first, then InfoPanel 2 if Rust Panel is unavailable.";
    if (chosen || state?.state !== "stopped") return { words: usual };
    const isWhole = !["not-found", "not-running", "gone"].includes(state.code ?? "") && state.say;
    return { state: "bad", words: isWhole || "No sensor app detected. Start Rust Panel or connect InfoPanel 2." };
  };
  const isLost = (which: Which) => isUnknown && which === "infopanel";
  const one = (which: Which, action: ReactNode) => (
    <One
      title={TITLES[which]}
      how={isLost(which) ? { state: "none", words: "Status unavailable." } : howIs(which, known)}
      isChosen={now === which}
      isOff={isOff || isLost(which)}
      onChoose={() => pick(which)}
      action={action}
    />
  );
  const other = instead && whichOf(instead.address);
  const isRustPanel = main?.title?.startsWith("Rust Panel") ?? false;
  return (
    <section aria-label="Local PC sensors" className={styles.sensors}>
      <h2>Local PC sensors</h2>
      <p className={styles.lead}>
        Processor, graphics card, memory, drives, fans, games and batteries. Choose which program they come from.
      </p>
      {trouble && <Note kind="alert">{trouble}</Note>}
      {said && <Note kind="alert">{said}</Note>}
      {other && now && (
        <Note kind="alert">
          <div className={styles.instead}>
            <span>
              {TITLES[now]} doesn't answer{other === now && " at its address"}, and {TITLES[other]}
              {other === now && " on this PC"} does.
            </span>
            <Button disabled={isOff} onClick={() => pick(other, other !== now)}>
              {`Use ${TITLES[other]}${other === now ? " on this PC" : ""}`}
            </Button>
          </div>
        </Note>
      )}
      <div className={styles.choice} role="radiogroup" aria-label="Sensor source" onKeyDown={onKeyDown}>
        {one(
          "rust-panel",
          <Button
            aria-label={isShut ? "Enter a code for Rust Panel" : "Change Rust Panel address"}
            onClick={() => show({ of: "rust-panel" })}
          >
            {isShut ? "Enter a code" : "Change"}
          </Button>,
        )}
        {one(
          "infopanel",
          !isUnknown && (
            <Button
              aria-label={infopanel ? "Change InfoPanel 2" : "Connect InfoPanel 2"}
              onClick={() => show({ of: "infopanel" })}
            >
              {infopanel ? "Change" : "Connect"}
            </Button>
          ),
        )}
        <One title="Auto-detect" how={byItself()} isChosen={!chosen} isOff={isOff} onChoose={() => pick(undefined)}>
          {isNone && (
            <ol className={styles.steps}>
              <li>Start Rust Panel on this PC.</li>
              <li>Turn on its Data API, in its settings.</li>
              <li>Sidegrid detects it automatically and displays the values.</li>
            </ol>
          )}
        </One>
      </div>
      {isRead && hasBatteries === false && readOf(known) && (
        <Rows label="Batteries">
          <Row
            state="none"
            title="Batteries"
            about={
              isRustPanel
                ? "How full your mouse, keyboard or headset is comes from Rust Panel's Battery plugin. Install it in Rust Panel."
                : "How full your mouse, keyboard or headset is comes only from Rust Panel, with its Battery plugin."
            }
          />
        </Rows>
      )}
    </section>
  );
}
