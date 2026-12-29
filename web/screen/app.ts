// What a display's page can ask of the desktop app, in a window of that. Nothing in a browser.

export type Ask = (command: string, given: object) => Promise<unknown>;

/** What Tauri gives each page in a window of the app. */
export function appHere(): Ask | undefined {
  const app = (window as { __TAURI_INTERNALS__?: { invoke: Ask } }).__TAURI_INTERNALS__;
  return app && ((command, given) => app.invoke(command, given));
}
