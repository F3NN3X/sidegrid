// The address of the program that the sensors come from, as it is in the settings.
import type { Settings } from "../../formats/types.ts";
import { orNone, put } from "./fields.ts";

export const NO_ADDRESS = "Write where the program is, such as 192.168.1.20:39210, and nothing else.";

export const addressIn = (doc: Settings | undefined) => doc?.network?.data?.address;
/** Without one Sidegrid looks for a program on this PC by itself. */
export const withAddress = (doc: Settings, address: string | undefined): Settings =>
  put(doc, "network", orNone(put(doc.network ?? {}, "data", address ? { address } : undefined)));

/** What the server calls InfoPanel 2, whose port is another one each time. It is always on this PC. */
export const INFOPANEL = "http://infopanel-2.localhost";

/** As it is shown: without what every address begins with. */
export const short = (address: string) => (address === INFOPANEL ? "this PC" : address.replace(/^http:\/\//, ""));

/** What was typed as an address. Undefined when it is none, or has something in it that is no part of where a program is. */
export function addressOf(typed: string): string | undefined {
  const text = typed.trim();
  const whole = /^[a-z][a-z0-9+.-]*:\/\//i.test(text) ? text : `http://${text}`;
  const url = URL.canParse(whole) ? new URL(whole) : undefined;
  if (!url || !/^https?:$/.test(url.protocol) || /[\s@?#]/.test(text)) return undefined;
  return `${url.origin}${url.pathname.replace(/(\/api(\/sensors)?)?\/*$/, "")}`;
}
