// "Warn me": to Rules, with a new alert about a value. Kept apart from the form, which is loaded only there.
import { go } from "./address.ts";

/** The back button leads to where one was. */
export const warnMe = (value: string) => go("rules", "alerts", "new", value);
