// The user's account on Themely, as the server tells it: whether they are signed in, and what they bought.
import { useCallback, useEffect, useRef, useState } from "react";
import type { WireMarketAccount, WireMarketPackage } from "../../../formats/types.ts";
import { say } from "../../frame/messages.tsx";
import { whyNot } from "../../frame/open/offer.ts";
import { ask, NOT_THERE, onServer } from "../../server.ts";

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
  /** What was pressed is on its way. Nothing else is asked then, or its answer would count as an old one. */
  const isPressed = useRef(false);
  /** Goes up with each press. The newest one says what is on its way: signing out waits for no look that goes on. */
  const presses = useRef(0);

  const get = useCallback(async (path: string, method = "GET") => {
    const mine = ++count.current;
    let why = NOT_THERE;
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
      const mine = ++presses.current;
      isPressed.current = true;
      setBusy(true);
      setSaid(undefined);
      const why = await get(path, method);
      // Something of it can be done all the same.
      if (why !== undefined && mine === presses.current) await get("");
      if (mine !== presses.current) return why === undefined;
      isPressed.current = false;
      setSaid(why);
      setBusy(false);
      return why === undefined;
    },
    [get],
  );
  const poll = useCallback(async (path: string) => void (isPressed.current || (await get(path))), [get]);
  const look = useCallback(
    async (isNow = false) => {
      if (!isNow) return poll("");
      last = Date.now();
      await press("?now=true");
    },
    [poll, press],
  );
  useEffect(() => onServer(() => void look()), [look]);

  const isWaiting = now?.signIn !== undefined;
  useEffect(() => {
    if (!isWaiting || isBusy) return;
    // biome-ignore lint/style/noRestrictedGlobals: only until the sign-in on another page is done, while this one is covered.
    const timer = setInterval(() => void poll(""), WAITS);
    return () => clearInterval(timer);
  }, [isWaiting, isBusy, poll]);

  const isIn = now?.state === "in";
  /** Nobody knows what was bought, nor why not: just signed in, or that was cut off. */
  const isUnasked = isIn && now.asked === undefined && !now.say && !isWaiting;
  useEffect(() => {
    if (isUnasked) void look(true);
  }, [isUnasked, look]);

  useEffect(() => {
    if (buying === undefined || !isIn || isBusy) return;
    let later: ReturnType<typeof setTimeout> | undefined;
    const askSoon = () => {
      clearTimeout(later);
      const left = last + EVERY - Date.now();
      if (left > 0) later = setTimeout(askSoon, left);
      else {
        last = Date.now();
        void poll("?now=true");
      }
    };
    // biome-ignore lint/style/noRestrictedGlobals: only until the purchase on another page is done, while this one is covered.
    const timer = setInterval(() => {
      if (went && Date.now() - went.at < LASTS) askSoon();
    }, EVERY);
    window.addEventListener("focus", askSoon);
    return () => {
      clearTimeout(later);
      clearInterval(timer);
      window.removeEventListener("focus", askSoon);
    };
  }, [buying, isIn, isBusy, poll]);

  const isBought = buying !== undefined && isIn && now.packages.includes(buying);
  useEffect(() => {
    if (!isBought) return;
    if (went) say(`Purchase confirmed. You can now install ${went.title}.`);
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
