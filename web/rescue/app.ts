// What this page asks the app for. Which of it the app does is in desktop/capabilities/rescue.json.

/** As desktop/src/rescue.rs tells it. */
export interface Told {
  kind: "port" | "missing" | "folder" | "ends" | "window";
  /** The words of whoever found it. */
  say: string;
  /** How often it was tried. */
  tries: number;
  port: number;
  /** The program that has the port, when Windows says. */
  program: string | null;
  /** A port that nobody has. */
  free: number | null;
  /** Of the sensor program. None: Sidegrid finds it by itself. */
  address: string | null;
  mode: "dark" | "light" | "windows" | null;
  /** The settings that can't be read, and the last ones that could be. */
  lost: { why: string; now: string; good: { file: string; when: string } | null } | null;
  folder: string;
}

/** Why something wasn't done, and what the user has to know before it is. */
export interface No {
  say: string;
  left: string[];
  /** It can have been done, or goes on later, so nobody can say that nothing was changed. */
  halfway?: boolean;
}

interface Internals {
  invoke: (command: string, given?: object) => Promise<unknown>;
}

const app = (window as { __TAURI_INTERNALS__?: Internals }).__TAURI_INTERNALS__;
const call = async (command: string, given?: object) => app?.invoke(command, given);

/** Does it, and says why when it isn't done. */
async function done(command: string, given?: object): Promise<No | undefined> {
  try {
    await call(command, given);
    return undefined;
  } catch (no) {
    const { say, left, halfway } = no as Partial<No>;
    if (say === undefined)
      return { say: "The app isn't responding. Close this window and open Sidegrid again.", left: [], halfway: true };
    return { say, left: left ?? [], halfway };
  }
}

/** Undefined: nothing is wrong any more, and this window goes. */
export const state = async () => ((await call("rescue_state")) as Told | null) ?? undefined;
export const again = () => done("rescue_again");
export const movePort = (port: number) => done("rescue_port", { port });
export const saveAddress = (address: string | undefined) => done("rescue_address", { address: address ?? null });
export const lastSettings = () => done("rescue_settings");
export const reset = (accept: boolean) => done("rescue_reset", { accept });
export const log = async (which: "server" | "app") => (await call("rescue_log", { which })) as string[] | undefined;
