// Opens Help: the panel beside the section, or the window of its own when the user tore it off. And what leads from Help into the studio.
import { useEffect, useSyncExternalStore } from "react";
import { go } from "../frame/address.ts";
import { goInStudio, leaveToStudio, openHelpWindow, openSettings, studioIsThere } from "../frame/app.ts";
import { keep, kept } from "../frame/kept.ts";
import { isKey } from "../frame/keys/list.ts";
import { say } from "../frame/messages.tsx";
import { show, shown } from "./steps.ts";
import { whereNow, windowIs } from "./where.ts";

/** Whether Help was torn off. It stays so until it is put back, also when its window is closed. */
const APART = "help.apart";
/** What the window had when it was put back, for the studio to take. */
const BACK = "help.back";

/** `over`: over the dialog that was open. Nothing beside that one can be used, so Help lies on it as another. */
type Is = "shut" | "open" | "over";
let is: Is = "shut";
/** What had the focus before. */
let before: Element | null = null;
const listeners = new Set<() => void>();

function set(next: Is) {
  is = next;
  for (const call of listeners) call();
}

const listen = (call: () => void) => {
  listeners.add(call);
  return () => {
    listeners.delete(call);
  };
};

/** In the studio it is there, or not. */
export const useHelpIs = () => useSyncExternalStore(listen, () => is);

/** What is Help itself: its keys are its own. */
const isInHelp = (e: Element | null) => e?.closest("[data-help-panel]") !== null && e !== null;

function openPanel(to: string) {
  if (!isInHelp(document.activeElement)) before = document.activeElement;
  show(to);
  set(document.querySelector("dialog[open]:not([data-help-panel])") ? "over" : "open");
}

/** Shows an article, or the list. */
export async function openHelp(to = "") {
  const isStudio = windowIs === null;
  if (isStudio && kept(APART) !== "yes") return openPanel(to);
  // Without the server the app can't make a window, and the panel is there.
  if (await openHelpWindow(to)) return;
  if (isStudio) openPanel(to);
  else say("Help can't be opened now: the server doesn't answer. Network has Start again.");
}

/** The focus goes back to where it was, unless the user is somewhere else already. */
export function closeHelp() {
  const isIn = isInHelp(document.activeElement);
  set("shut");
  // Gone from the page by the time the next thing happens.
  queueMicrotask(() => {
    if (isIn && before instanceof HTMLElement && before.isConnected) before.focus();
  });
}

/** From the panel into a window of its own, with the same article. */
export async function tearOff() {
  if (!(await openHelpWindow(shown()))) return;
  keep(APART, "yes");
  closeHelp();
}

/** And from there back beside the section. The window stays until the studio is there to take it. */
export async function putBack() {
  if (!(await studioIsThere()))
    return say("The studio can't be shown yet. It comes as soon as the server answers: press this again then.");
  keep(APART, "");
  keep(BACK, `at ${shown()}`);
  leaveToStudio();
}

/** Goes to a place in the studio, or to a group in Settings. */
export function goTo(kind: "studio" | "settings", to: string) {
  if (kind === "settings") return openSettings(to);
  if (windowIs !== null) return goInStudio(to);
  // Where Help lies over it nothing of it would be seen.
  if (is === "over" || document.querySelector("[data-help-panel][data-over]")) closeHelp();
  const [section = "", ...rest] = to.split("/");
  go(section, ...rest);
}

/** Takes Help back from its window. */
function take() {
  const back = kept(BACK);
  if (!back) return;
  keep(BACK, "");
  openPanel(back.slice(3));
}

/** F1 in this window, and Escape in Help: before anybody else hears of them, as what lies under Help has an Escape too. */
export function useHelpKeys() {
  useEffect(() => {
    const hear = (event: KeyboardEvent) => {
      const isEscape = isKey(event, "close") && isInHelp(event.target as Element);
      if (!isEscape && !isKey(event, "help")) return;
      // The browser has a Help of its own.
      event.preventDefault();
      event.stopImmediatePropagation();
      if (event.repeat) return;
      if (isEscape) return onEscape(event.target as Element);
      if (windowIs !== "help") void openHelp(whereNow());
    };
    window.addEventListener("keydown", hear, true);
    if (windowIs !== null) return () => window.removeEventListener("keydown", hear, true);
    take();
    window.addEventListener("storage", take);
    return () => {
      window.removeEventListener("keydown", hear, true);
      window.removeEventListener("storage", take);
    };
  }, []);
}

/** What is typed goes first, and then Help. The window stays: only its own button closes it. */
function onEscape(from: Element) {
  if (from instanceof HTMLInputElement && from.value !== "") return cleared();
  if (windowIs === null) closeHelp();
}

let cleared = () => {};
/** Hears that what is typed is to go. */
export function useCleared(call: () => void) {
  useEffect(() => {
    cleared = call;
    return () => {
      cleared = () => {};
    };
  }, [call]);
}
