import { isEditor, ONLY_HERE } from "../editor.ts";
import { say } from "./messages.tsx";

/** What Tauri gives each page in a window of the app. */
interface Internals {
  invoke: (command: string, given?: object) => Promise<unknown>;
}

const app = (window as { __TAURI_INTERNALS__?: Internals }).__TAURI_INTERNALS__;

/** Whether this page is in a window of the app. In a browser nothing below does anything. */
export const inApp = app !== undefined;

/** What each window may ask for is in desktop/capabilities. */
export const call = (command: string, given?: object) => app?.invoke(command, given);

export const minimise = () => call("plugin:window|minimize");
/** Or back to the size it had. */
export const maximise = () => call("plugin:window|toggle_maximize");
export const isMaximised = async () => (await call("plugin:window|is_maximized")) === true;
export const close = () => call("plugin:window|close");
/** In a browser it is a page of its own. At one of its groups, or where it is. */
export const openSettings = (group?: string) =>
  isEditor
    ? say(ONLY_HERE)
    : inApp
      ? call("open_settings", { group })
      : window.open(`?window=settings${group ? `#${group}` : ""}`, "settings");
/** The window for Help, at an article. Whether it is there: the app can't make one while the server is away. */
export async function openHelpWindow(article: string): Promise<boolean> {
  if (inApp) return (await call("open_help", { article })) === true;
  const page = window.open(`?window=help#${article}`, "help");
  // At that address already, it hears nothing of it.
  if (page?.location.hash === `#${article}`) page.dispatchEvent(new Event("hashchange"));
  page?.focus();
  return page !== null;
}

/** The studio's page that opened this one, in a browser. */
function opener(): Window | undefined {
  const from = window.opener as Window | null;
  return from && !from.closed && from.location.search === "" ? from : undefined;
}
/** The studio, at one of its places. The windows for Help and for Settings ask for it. */
export function goInStudio(place: string) {
  if (inApp) return void call("open_place", { place });
  const studio = opener();
  if (!studio) return void window.open(`./#${place}`, "studio");
  studio.location.hash = place;
  studio.focus();
}
/** Shows the studio as it is. Whether it is there: without the server the app shows what helps, and the studio comes after that. */
export const studioIsThere = async () => !inApp || (await call("open_place", {})) === true;
/** The window that asks goes, and the studio is there in its place. */
export function leaveToStudio() {
  if (inApp) return void close();
  const studio = opener();
  if (!studio) return location.assign("./");
  studio.focus();
  window.close();
}
/** The studio, at its first start. */
export const openFirstStart = () => (inApp ? call("open_first_start") : window.open("./#first-run", "studio"));
/** The settings are saved: the app does what they say now. */
export const settingsChanged = () => call("settings_changed");
/** The browser's own tools for the studio. The app opens them only while the settings want more written down. */
export const openTools = () => call("open_tools");
export const openTasks = () => call("open_tasks");
export const restartServer = () => call("restart_server");
/** Whether the `sidegrid` command is in the terminal. Null for a copy that has none to put there. */
export const readTerminal = async () => ((await call("terminal")) ?? null) as boolean | null;
export const setTerminal = (on: boolean) => call("set_terminal", { on });
/** Whether the user switched Sidegrid off in Windows' own list of programs that start with it. */
export const isLoginOff = async () => (await call("login_is_off")) === true;
export const openStartupApps = () => call("open_startup_apps");
/** Opens the window to sign in to a site that the user has allowed. It throws a sentence. */
export const signIn = (address: string, client?: { sees?: string; agent?: string }) =>
  call("site_sign_in", { address, client });
/** All that is allowed with this address, such as google.com. Empty: only the address itself. */
export const wholeSite = async (address: string) => String((await call("site_whole", { address })) ?? "");
/** Signs the user out of all of them. It throws a sentence. */
export const clearSites = () => call("sites_clear");
/** Shows one of Sidegrid's own folders in Windows. */
export const openFolder = (which: "logs" | "data") => call("open_folder", { which });
/** Shows the folder of one of the user's own widgets in Windows. */
export const openWidget = (id: string) => call("open_widget", { id });
/** Gives a touchscreen back to Windows, by its USB numbers. Windows asks first. How it went, or it throws a sentence. */
export const giveBackTouchscreen = (usb: string) =>
  call("give_back_touchscreen", { usb }) as Promise<"done" | "restart" | "left" | "goes-on" | "none" | "no">;
/** How far this window is with closing, when the app asked. */
export const closing = (how: "asks" | "saves" | "done" | "unsaved" | "saved") => call("closing", { how });
