/** What Tauri gives each page in a window of the app. */
interface Internals {
  invoke: (command: string, given?: object) => Promise<unknown>;
}

const app = (window as { __TAURI_INTERNALS__?: Internals }).__TAURI_INTERNALS__;

/** Whether this page is in a window of the app. In a browser nothing below does anything. */
export const inApp = app !== undefined;

/** What each window may ask for is in desktop/capabilities. */
const call = (command: string, given?: object) => app?.invoke(command, given);

export const minimise = () => call("plugin:window|minimize");
/** Or back to the size it had. */
export const maximise = () => call("plugin:window|toggle_maximize");
export const isMaximised = async () => (await call("plugin:window|is_maximized")) === true;
export const close = () => call("plugin:window|close");
/** Shows the folder of one of the user's own widgets in Windows. */
export const openWidget = (id: string) => call("open_widget", { id });
/** How far this window is with closing, when the app asked. */
export const closing = (how: "asks" | "saves" | "done") => call("closing", { how });
