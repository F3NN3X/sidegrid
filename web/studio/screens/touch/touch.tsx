import { useEffect, useMemo, useRef, useState } from "react";
import type { Display, Displays } from "../../../formats/types.ts";
import { Ask } from "../../../ui/ask.tsx";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Group } from "../../../ui/details.tsx";
import { Dot } from "../../../ui/dot.tsx";
import { Note } from "../../../ui/note.tsx";
import { useWhen } from "../../draw/when.ts";
import type { Doc } from "../../files/document.ts";
import { replace } from "../../frame/address.ts";
import { openSettings } from "../../frame/app.ts";
import { look } from "../../frame/displays.ts";
import { kept } from "../../frame/kept.ts";
import { nameOf } from "../../pick/touch/driver.tsx";
import { GiveBack } from "../../pick/touch/give-back.tsx";
import { howOf } from "../../pick/touch/how.ts";
import { give, goes, type Touchscreens } from "../../pick/touch/server.ts";
import { hadPlace, isAt, isReplaced, isStopped, movedTo, type Touchscreen } from "../../pick/touch/steps.ts";
import styles from "../../pick/touch/touch.module.css";
import { set } from "../changes.ts";
import { InProgram } from "../window/address.tsx";
import { OnMonitor } from "../window/monitor.tsx";
import { ByHand } from "./by-hand.tsx";
import { SetUp } from "./set-up.tsx";

interface Props {
  own: Display;
  file: Doc<Displays>;
  /** Its page has a key. */
  isPaired: boolean;
  /** A page of it is there, wherever that is. */
  isOpen: boolean;
  touchscreens: Touchscreens;
  /** What the address asks for: "touch" shows this, "set-up" begins it too, and "anew" as if nothing were set up yet. */
  asked?: string;
}

/** How fingers on a display get to Sidegrid: how that is now, and the way to set it up. */
export function Touch({ own, file, isPaired, isOpen, touchscreens: { now, why }, asked }: Props) {
  const [opens, setOpens] = useState<"set-up" | "anew" | "four" | "monitor" | "program" | Touchscreen>();
  const [notSaved, setNotSaved] = useState("");
  const [takesOff, setTakesOff] = useState(false);
  const by = useRef<HTMLButtonElement>(null);
  const group = useRef<HTMLElement>(null);
  const when = useWhen();
  const all = now?.touchscreens;
  const displays = file.state().doc?.displays;
  const free = useMemo(() => {
    const others = displays?.filter((one) => one.id !== own.id);
    return all?.filter((one) => !others?.some(({ panel }) => isAt(panel, one)));
  }, [all, displays, own.id]);
  useEffect(() => {
    if (asked !== "touch" && asked !== "set-up" && asked !== "anew") return;
    group.current?.scrollIntoView({ block: "start" });
    if (asked !== "touch") setOpens(asked);
    // So that it can be asked for again.
    replace("screens", "display", own.id);
  }, [asked, own.id]);
  const { panel } = own;
  const its = all?.find((one) => isAt(panel, one));
  const moved = all && free && movedTo(panel, free, all);
  const movedOver = moved && hadPlace(displays, own.id, moved);
  const how = howOf(own, now, when, isOpen);
  const close = () => setOpens(undefined);
  /** The display was opened from the set-up, which goes on. */
  const goOn = () => setOpens("set-up");
  return (
    <Group title="Touch" help="touch" ref={group}>
      {!panel && <span className={styles.lead}>When a finger on it does nothing, Sidegrid can find out why.</span>}
      {panel && (
        <span className={styles.lead}>
          {its ? `Sidegrid reads “${nameOf(its)}” over USB itself. ` : "Sidegrid reads a touchscreen over USB itself. "}
          This is experimental.
        </span>
      )}
      {how && (
        <span role="status" className={styles.how}>
          <Dot state={how.state} />
          <span>{how.words}</span>
        </span>
      )}
      {now?.off && (
        <Buttons>
          <Button onClick={() => openSettings("touch")}>Open the settings</Button>
        </Buttons>
      )}
      {moved && panel && (
        <Note>
          <span>
            “{nameOf(moved)}” is plugged in somewhere else now. Is it the one of this display?
            {movedOver && ` ${goes(movedOver.title)}`}
          </span>
          <Button onClick={() => void give(file, own.id, { ...panel, port: moved.port }, false).then(setNotSaved)}>
            It is this one
          </Button>
        </Note>
      )}
      {notSaved && <Note kind="alert">{notSaved}</Note>}
      {why && <Note kind="alert">{why}</Note>}
      {panel && takesOff ? (
        <Ask
          by={by}
          yes="Take it off"
          onYes={() => {
            setTakesOff(false);
            file.change(set(own.id, { panel: undefined }));
          }}
          onNo={() => setTakesOff(false)}
        >
          {its?.ready || its?.part
            ? "What was set up for it goes. The touchscreen keeps its driver, so Windows still hears no touch on it. If Windows is to have it, press “Give it back to Windows” instead."
            : "What was set up for it goes."}
        </Ask>
      ) : (
        <Buttons>
          <Button disabled={!free} onClick={() => setOpens("set-up")}>
            {!panel || isReplaced(panel, all ?? [])
              ? "Set up touch"
              : isStopped(kept(`touch.${own.id}`), panel)
                ? "Go on with the set-up"
                : "Set it right again"}
          </Button>
          {(its?.ready || its?.part) && <Button onClick={() => setOpens(its)}>Give it back to Windows</Button>}
          {panel && (
            <Button ref={by} onClick={() => setTakesOff(true)}>
              Take it off this display
            </Button>
          )}
        </Buttons>
      )}
      {panel && !isReplaced(panel, all ?? []) && (
        <ByHand own={own} panel={panel} its={its} file={file} onFour={free && (() => setOpens("four"))} />
      )}
      {(opens === "set-up" || opens === "anew" || opens === "four") && all && free && (
        <SetUp
          own={own}
          file={file}
          touchscreens={all}
          free={free}
          from={opens === "set-up" ? undefined : opens}
          onGiveBack={setOpens}
          onOpen={() => setOpens(own.kind === "window" ? "monitor" : "program")}
          onClose={close}
        />
      )}
      {opens === "monitor" && (
        <OnMonitor
          file={file}
          own={own}
          onClose={goOn}
          onDone={() => {
            goOn();
            void look();
          }}
        />
      )}
      {opens === "program" && (
        <InProgram file={file} own={own} isPaired={isPaired} onClose={goOn} onMade={() => void look()} />
      )}
      {typeof opens === "object" && <GiveBack display={own.id} touchscreen={opens} file={file} onClose={close} />}
    </Group>
  );
}
