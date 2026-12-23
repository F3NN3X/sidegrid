// The user's account on Themely, as the server tells it: whether they are signed in, and what they bought.
import { useCallback, useEffect, useRef, useState } from "react";
import type { WireMarketAccount, WireMarketPackage } from "../../../formats/types.ts";
import { say } from "../../frame/messages.tsx";
import { whyNot } from "../../frame/open/offer.ts";
import { ask, onServer } from "../../server.ts";

/** While the user is at a sign-in the server is asked this often. That asks nothing of Themely. */
const WAITS = 2000;
/** After "Buy" Themely is asked this often what is bought, for so long. After that only when the user comes back to this window. */
const EVERY = 10_000;
const LASTS = 5 * 60_000;

/** What the user went to Themely to buy, and when. It stays while they are somewhere else in the studio. */
let went: { id: string; title: string; at: number } | undefined;
/** When Themely was asked last. */
let last = 0;

export interface Account {
  /** Undefined until it is known. */
  now?: WireMarketAccount;
  /** Why the server didn't do what was pressed last. */
  said?: string;
  isBusy: boolean;
  /** What is being bought on Themely now, by its id. */
  buying?: string;
  /** `isNow`: Themely is asked what was bought. */
  look: (isNow?: boolean) => Promise<void>;
  signIn: () => Promise<boolean>;
  signOut: () => Promise<boolean>;
  /** Opens its page on Themely, and looks from then on whether it was bought. */
  buy: (one: WireMarketPackage) => void;
}

export function useAccount(): Account {
  const [now, setNow] = useState<WireMarketAccount>();
  const [said, setSaid] = useState<string>();
  const [isBusy, setBusy] = useState(false);
  const [buying, setBuying] = useState(went?.id);
  const count = useRef(0);

  const get = useCallback(async (path: string, method = "GET") => {
    const mine = ++count.current;
    let why = "The server doesn't answer.";
    try {
      const answer = await ask(`/api/market-account${path}`, { method });
      if (answer.ok) {
        const told = (await answer.json()) as WireMarketAccount;
        // Asked for again since: what comes then is newer than this.
        if (mine === count.current) setNow(told);
        return undefined;
      }
      why = (await whyNot(answer)).say;
    } catch {
      // What was known stays.
    }
    return why;
  }, []);

  const press = useCallback(
    async (path: string, method?: string) => {
      setBusy(true);
      setSaid(undefined);
      const why = await get(path, method);
      setSaid(why);
      setBusy(false);
      return why === undefined;
    },
    [get],
  );
  const look = useCallback(
    async (isNow = false) => {
      if (!isNow) return void (await get(""));
      last = Date.now();
      await press("?now=true");
    },
    [get, press],
  );
  useEffect(() => onServer(() => void look()), [look]);

  const isWaiting =
    now !== undefined && (now.signIn !== undefined || (now.state === "in" && now.asked === undefined && !now.say));
  useEffect(() => {
    if (!isWaiting) return;
    const timer = setInterval(() => void get(""), WAITS);
    return () => clearInterval(timer);
  }, [isWaiting, get]);

  const isIn = now?.state === "in";
  useEffect(() => {
    if (buying === undefined || !isIn) return;
    let later: ReturnType<typeof setTimeout> | undefined;
    const askSoon = () => {
      clearTimeout(later);
      const left = last + EVERY - Date.now();
      if (left > 0) later = setTimeout(askSoon, left);
      else {
        last = Date.now();
        void get("?now=true");
      }
    };
    const timer = setInterval(() => {
      if (went && Date.now() - went.at < LASTS) askSoon();
    }, EVERY);
    window.addEventListener("focus", askSoon);
    return () => {
      clearTimeout(later);
      clearInterval(timer);
      window.removeEventListener("focus", askSoon);
    };
  }, [buying, isIn, get]);

  const isBought = buying !== undefined && isIn && now.packages.includes(buying);
  useEffect(() => {
    if (!isBought) return;
    if (went) say(`${went.title} is bought. You can install it now.`);
    went = undefined;
    setBuying(undefined);
  }, [isBought]);

  const buy = ({ id, title, shown }: WireMarketPackage) => {
    if (!shown?.url) return;
    window.open(shown.url, "_blank", "noopener");
    went = { id, title, at: Date.now() };
    setBuying(id);
  };
  return {
    now,
    said,
    isBusy,
    buying,
    look,
    signIn: () => press("/sign-in", "POST"),
    signOut: () => press("", "DELETE"),
    buy,
  };
}
