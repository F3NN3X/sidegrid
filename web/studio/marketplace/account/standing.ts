// Whether what costs something can be had with the account that is signed in, and what to say of it. Pure.
import type { WireMarket, WireMarketAccount, WireMarketPackage } from "../../../formats/types.ts";
import { isPaid } from "../market.ts";

/**
 * free: it costs nothing. out: nobody is signed in. again: Themely doesn't take the sign-in any more. bought and buy: it is this account's,
 * or isn't. back: it was, and was paid back.
 */
export type Standing = "free" | "out" | "again" | "bought" | "buy" | "back";

/** Undefined: it isn't known yet. */
export function standingOf(one: WireMarketPackage, account: WireMarketAccount | undefined): Standing | undefined {
  if (!isPaid(one)) return "free";
  if (!account) return undefined;
  if (account.state !== "in") return account.state;
  if (account.packages.includes(one.id)) return "bought";
  if (account.back.includes(one.id)) return "back";
  // Until Themely has said what it bought.
  return account.asked === undefined && !account.say ? undefined : "buy";
}

/** Whether pressing for it leads anywhere: what costs something has to be bought, and from an old list nothing is installed. */
export function canGet(one: WireMarketPackage, { old }: WireMarket, account: WireMarketAccount | undefined): boolean {
  const standing = standingOf(one, account);
  return !old && one.sidegrid === undefined && (standing === "free" || standing === "bought");
}

const STAYS = "What is installed stays and works, and gets no newer version.";

/** `isHere`: it is installed. */
export function sayStanding(standing: Standing, isHere: boolean): string | undefined {
  if (standing === "bought") return "You bought it.";
  if (standing === "back")
    return `You were paid back for it. ${isHere ? STAYS : "To install it, buy it again on Themely."}`;
  if (standing === "buy")
    return `This account hasn't bought it. ${isHere ? STAYS : "It is bought on Themely, in your browser."}`;
  if (standing === "again")
    return `Your sign-in to Themely ran out, or was taken back there. ${isHere ? "What is installed stays and works. Sign in again for a newer version." : "Sign in again to install it."}`;
  if (standing === "out")
    return isHere
      ? "Sign in to Themely to get a newer version. What is installed stays and works."
      : "It is bought on Themely, in your browser.";
  return undefined;
}
