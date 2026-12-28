// Installing a package: what is chosen is looked at by the server, the user says yes to what it may do, and then it goes in.
import { useEffect, useRef, useState } from "react";
import type { WireError, WireOffer } from "../../../formats/types.ts";
import { ask, send } from "../../server.ts";
import { say } from "../messages.tsx";

const GONE = "Server not responding. Check that Sidegrid is running.";
/** With these the server still has what was chosen, so the user can say yes again. */
const AGAIN = ["busy", "full", "read-only", "halfway", "failed", "gone"];

/** Why it was refused, and what is wrong in the package. */
export interface Said {
  code: string;
  say: string;
  problems: string[];
  /** How many more there are. */
  more: number;
}

export async function whyNot(answer: Response): Promise<Said> {
  const { error } = (await answer.json()) as WireError;
  const problems = (error.findings ?? []).map((finding) => finding.problem);
  return { code: error.code, say: error.say, problems, more: error.more ?? 0 };
}

export const offerFile = (file: Blob) => ask("/api/packages", { method: "POST", body: file });

/** `after`: called each time something was done or refused. `onInstalled`: with what is there now, unless the user has let go of it meanwhile. */
export function useOffer(after?: () => void, onInstalled?: (offer: WireOffer) => void) {
  const [offer, setOffer] = useState<WireOffer>();
  /** The same, for when all of this goes away. */
  const held = useRef<WireOffer>(undefined);
  const put = (one: WireOffer | undefined) => {
    held.current = one;
    setOffer(one);
  };
  /** Which question is the last one: a package can take a while to come, and the user may not want it any more. */
  const last = useRef(0);
  const [said, setSaid] = useState<Said>();
  /** What goes on, in a word. */
  const [busy, setBusy] = useState("");

  /** Does it, and says why when it isn't done. Gives the answer, or that. */
  const act = async (word: string, doing: () => Promise<Response>): Promise<Response | Said> => {
    setBusy(word);
    setSaid(undefined);
    let why: Said = { code: "gone", say: GONE, problems: [], more: 0 };
    try {
      const answer = await doing();
      if (answer.ok) return answer;
      why = await whyNot(answer);
    } catch {
      // The server can be gone for a moment.
    } finally {
      setBusy("");
      after?.();
    }
    // It is there, and the displays get it a little later.
    if (why.code === "late") return new Response();
    setSaid(why);
    return why;
  };

  const install = async (offer: WireOffer, yes: boolean, remove?: boolean) => {
    const mine = last.current;
    const done = await act("Installing…", () =>
      send("POST", `/api/package-offers/${offer.offer}`, { yes, delete: remove }),
    );
    if (done instanceof Response) {
      say(`${offer.title} is installed.`);
    }
    if (mine !== last.current) return;
    if (done instanceof Response || !AGAIN.includes(done.code)) put(undefined);
    if (done instanceof Response) onInstalled?.(offer);
  };

  const letGo = (one: WireOffer) => void ask(`/api/package-offers/${one.offer}`, { method: "DELETE" }).catch(() => {});

  const cancel = () => {
    last.current += 1;
    if (held.current) letGo(held.current);
    put(undefined);
    setSaid(undefined);
  };
  const leave = useRef(cancel);
  leave.current = cancel;
  useEffect(() => () => leave.current(), []);

  /** `tried`: the version the user knows. Another one never goes in without a yes. */
  const choose = async (doing: () => Promise<Response>, tried?: string) => {
    cancel();
    const mine = last.current;
    const answer = await act("Checking file…", doing);
    if (!(answer instanceof Response)) return;
    const chosen = (await answer.json()) as WireOffer;
    if (tried !== undefined && tried !== chosen.version && chosen.ask === "no") chosen.ask = "yes";
    if (mine !== last.current) return letGo(chosen);
    put(chosen);
    // Only a newer one that does nothing more goes in as it is.
    if (chosen.ask === "no") await install(chosen, false);
  };

  return { offer, said, busy, act, install, cancel, choose };
}
