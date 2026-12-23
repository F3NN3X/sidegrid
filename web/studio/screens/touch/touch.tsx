import { useMemo, useState } from "react";
import { howIs } from "../../../engine/actions/touchscreen.ts";
import type { Display, Displays } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Group } from "../../../ui/details.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Doc } from "../../files/document.ts";
import { nameOf } from "./driver.tsx";
import { GiveBack } from "./give-back.tsx";
import { takeOff, useTouchscreens } from "./server.ts";
import { SetUp } from "./set-up.tsx";
import { isWhole, type Touchscreen } from "./steps.ts";
import styles from "./touch.module.css";

/** How fingers on a display get to Sidegrid: how that is now, and the way to set it up. */
export function Touch({ own, file }: { own: Display; file: Doc<Displays> }) {
  const [opens, setOpens] = useState<"set-up" | Touchscreen>();
  const { now, why } = useTouchscreens();
  const all = now?.touchscreens;
  const displays = file.state().doc?.displays;
  const free = useMemo(() => {
    const taken = displays?.filter((one) => one.id !== own.id).map((one) => one.panel?.port);
    return all?.filter((one) => !taken?.includes(one.port));
  }, [all, displays, own.id]);
  const { panel } = own;
  const its = panel && all?.find((one) => one.port === panel.port);
  const state = now?.displays.find((one) => one.id === own.id);
  const close = () => setOpens(undefined);
  return (
    <Group title="Touch" help="touch">
      {!panel && <span className={styles.lead}>When a finger on it does nothing, Sidegrid can find out why.</span>}
      {panel && (
        <span className={styles.lead}>
          {its ? `Sidegrid reads “${nameOf(its)}” over USB itself. ` : "Sidegrid reads a touchscreen over USB itself. "}
          This is experimental.
        </span>
      )}
      {panel && now && (
        <span role="status">
          {!isWhole(panel)
            ? "The set-up isn't finished."
            : !its
              ? howIs({ state: "missing" })
              : its.part
                ? "Only a part of the touchscreen has the driver WinUSB, so Sidegrid can't read it."
                : !its.ready
                  ? "Windows has the touchscreen, so Sidegrid can't read it."
                  : (howIs(state ?? {}) ?? "The display isn't open.")}
        </span>
      )}
      {why && <Note kind="alert">{why}</Note>}
      <Buttons>
        <Button disabled={!free} onClick={() => setOpens("set-up")}>
          {!panel ? "Set up touch" : isWhole(panel) ? "Set it right again" : "Go on with the set-up"}
        </Button>
        {(its?.ready || its?.part) && <Button onClick={() => setOpens(its)}>Give it back to Windows</Button>}
        {panel && now && !its?.ready && (
          <Button onClick={() => void takeOff(file, panel.port)}>Take it off this display</Button>
        )}
      </Buttons>
      {opens === "set-up" && all && free && (
        <SetUp own={own} file={file} touchscreens={all} free={free} onGiveBack={setOpens} onClose={close} />
      )}
      {typeof opens === "object" && <GiveBack display={own.id} touchscreen={opens} file={file} onClose={close} />}
    </Group>
  );
}
