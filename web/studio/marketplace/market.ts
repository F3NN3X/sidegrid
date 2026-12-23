// What Themely has, as the server heard it last, and what can be done with each here.
import { useCallback, useEffect, useRef, useState } from "react";
import type { WireMarket, WireMarketPackage, WirePackage } from "../../formats/types.ts";
import { whyNot } from "../frame/open/offer.ts";
import { ask, onServer } from "../server.ts";

const NOTHING: WireMarket = { packages: [], old: false };

export interface Market {
  /** Undefined until something is known. */
  now?: WireMarket;
  isAsking: boolean;
  /** `isNow`: somebody pressed for it, so Themely is asked however it went before. */
  look: (isNow?: boolean) => Promise<void>;
}

export function useMarket(): Market {
  const [now, setNow] = useState<WireMarket>();
  const [isAsking, setAsking] = useState(false);
  const last = useRef(0);
  const look = useCallback(async (isNow = false) => {
    const mine = ++last.current;
    setAsking(true);
    let told: WireMarket | undefined;
    let say = "The server doesn't answer.";
    try {
      const answer = await ask(isNow ? "/api/market?now=true" : "/api/market");
      if (answer.ok) told = (await answer.json()) as WireMarket;
      else say = (await whyNot(answer)).say;
    } catch {
      // What was here stays.
    }
    if (mine !== last.current) return;
    setNow((before) => told ?? { ...(before ?? NOTHING), say });
    setAsking(false);
  }, []);
  useEffect(() => onServer(() => void look()), [look]);
  return { now, isAsking, look };
}

const inOrder = new Intl.Collator("en", { numeric: true });

/** Whether version `a` comes after `b`: three numbers, and perhaps a word after a dash that says it comes before those. */
export function isNewer(a: string, b: string): boolean {
  const [[numbers = "", word], [others = "", other]] = [a, b].map((own) => own.split(/-(.*)/, 2)) as [
    string[],
    string[],
  ];
  const way = inOrder.compare(numbers, others);
  if (way !== 0) return way > 0;
  if (!word || !other) return !word && other !== undefined;
  return inOrder.compare(word, other) > 0;
}

export const isPaid = ({ shown }: WireMarketPackage) => (shown?.price?.amount ?? 0) > 0;

/** What can be got of it: it isn't here, a newer one is there, or the one that is here can't be used and this one can. */
export type Get = "install" | "update" | "again";

/** Undefined: nothing. Whether it costs something, or can't be had for another reason, isn't looked at here. */
export function toGet(own: WirePackage | undefined, { version }: WireMarketPackage): Get | undefined {
  if (!own) return "install";
  if (own.state === "missing" || own.state === "unvouched") return "again";
  if (own.version === "") return undefined;
  if (own.state === "pulled" && own.version !== version) return isNewer(version, own.version) ? "update" : "again";
  return isNewer(version, own.version) ? "update" : undefined;
}

/** Whether pressing for it leads anywhere: a paid one is bought on Themely, and from an old list nothing is installed. */
export const canGet = (listed: WireMarketPackage, { old }: WireMarket) =>
  !old && listed.sidegrid === undefined && !isPaid(listed);

/** What the button for it says. */
export const GET: Record<Get, (listed: WireMarketPackage) => string> = {
  install: () => "Install",
  update: ({ version }) => `Update to ${version}`,
  again: ({ version }) => `Install ${version}`,
};
