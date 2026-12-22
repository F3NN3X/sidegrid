// How an element that sends a command stands. It is only drawn so far: the touch that sends one, and says how it is doing, comes here.
import { mark } from "../write";

/** Waiting for its command to be done, or not to be had. */
export type Doing = "waiting" | "unavailable";

/** Writes it on a key or a slider, for the theme on the element it is part of and for a screen reader on itself. */
export function doing(control: HTMLButtonElement | HTMLInputElement, how: Doing | undefined) {
  control.disabled = how === "unavailable";
  mark(control, "aria-busy", how === "waiting" ? "true" : undefined);
  mark(control.closest("[data-part]") ?? control, "data-doing", how);
}
