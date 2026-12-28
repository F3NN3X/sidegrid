// How the touch of a display is, in words: a few on its card, and a sentence in its details.
import { howIs } from "../../../engine/actions/touchscreen.ts";
import type { Display, WireTouchscreens } from "../../../formats/types.ts";
import type { State } from "../../../ui/dot.tsx";
import type { When } from "../../draw/when.ts";
import { kept } from "../../frame/kept.ts";
import { isReplaced, isStopped } from "./steps.ts";

export interface How {
  state: State;
  /** Left out: there is nothing to say of it on a card, as when nothing reads it now. */
  short?: string;
  words: string;
}

/** Undefined: the display has no touchscreen that Sidegrid reads, or nobody knows yet. `isOpen`: a page of it is there, wherever that is. */
export function howOf(
  { id, panel }: Display,
  now: WireTouchscreens | undefined,
  when: When,
  isOpen: boolean,
): How | undefined {
  if (!panel || !now) return undefined;
  // Nobody has to do anything about it, so the card says nothing.
  if (now.off) return { state: "none", words: `${howIs({ state: "off" })}, in the settings.` };
  if (isReplaced(panel, now.touchscreens))
    return {
      state: "bad",
      short: "Different touchscreen detected",
      words: "Another touchscreen is plugged in where the one of this display was. Set up touch again.",
    };
  if (isStopped(kept(`touch.${id}`), panel))
    return { state: "warn", short: "Touch setup incomplete", words: "Finish touch setup." };
  const its = now.touchscreens.find((one) => one.port === panel.port);
  const read = now.displays.find((one) => one.id === id);
  const said = (state: "missing" | "wrong" | "connected") =>
    howIs({ ...read, state }, (since, isToday) => when(since, isToday ? "time" : "moment")) as string;
  if (!its) return { state: "bad", short: "Touchscreen not found", words: said("missing") };
  const driver = { state: "warn", short: "Driver required" } as const;
  if (its.part)
    return {
      ...driver,
      words: "Incomplete WinUSB setup. Check the selected USB device.",
    };
  if (!its.ready) return { ...driver, words: "Windows manages this touchscreen. Sidegrid can't read it directly." };
  if (!read)
    return {
      state: "none",
      words: isOpen
        ? "No page of the display can be seen on the PC that runs Sidegrid, so the touchscreen isn't read."
        : "The display isn't open.",
    };
  if (!read.state) return { state: "none", words: "It isn't read now." };
  if (read.state === "connected") return { state: "ok", short: "Touch works", words: said("connected") };
  const short = read.state === "missing" ? "Touchscreen not found" : "Touchscreen can't be read";
  return { state: "bad", short, words: said(read.state) };
}
