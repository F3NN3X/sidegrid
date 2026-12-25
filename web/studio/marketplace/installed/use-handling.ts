// What can be done with the installed packages: one of them is handled at a time, whether it is chosen among the others or in the details.
import { useRef } from "react";
import type { WireMarket, WireMarketAccount, WireMarketPackage, WirePackage } from "../../../formats/types.ts";
import { address, replace } from "../../frame/address.ts";
import { useOffer } from "../../frame/open/offer.ts";
import { lookNow, useUpdates } from "../../frame/package-updates.ts";
import { ask } from "../../server.ts";
import { canGet, sayStanding, standingOf } from "../account/standing.ts";
import { GET, isPaid, toGet } from "../market.ts";
import type { Here } from "../packages.ts";
import { found, type Item } from "./find.ts";
import type { Shown } from "./use-shown.ts";
import type { WholeProps } from "./whole.tsx";

interface Asked {
  look: Here["look"];
  /** Undefined until it is known. */
  market: WireMarket | undefined;
  /** Undefined until it is known. */
  account: WireMarketAccount | undefined;
  shown: Shown;
  /** Gets one from Themely: the question comes first. */
  onGet: (one: WireMarketPackage) => void;
  onScreens: (own: WirePackage) => void;
}

export function useHandling({ look, market, account, shown, onGet, onScreens }: Asked) {
  /** Where a file is chosen. */
  const file = useRef<HTMLInputElement>(null);
  const updates = useUpdates();
  const offers = useOffer(look, (offer) => {
    // Whoever installs one wants to see it, whatever was looked for before.
    if (found([{ own: offer }], shown.typed, shown.kind, shown.sort).length === 0) shown.setAll();
  });
  const { busy, act, choose } = offers;

  const itemOf = (own: WirePackage): Item => {
    const listed = market?.packages.find(({ id }) => id === own.id);
    const update = updates?.packages.find(({ id }) => id === own.id);
    return { own, listed, update, isBehind: listed && toGet(own, listed) === "update" };
  };

  /** What Themely has of it that can be installed now. */
  const newer = ({ own, listed }: Item) => {
    const get = listed && toGet(own, listed);
    if (!market || !listed) return {};
    const standing = isPaid(listed) ? standingOf(listed, account) : undefined;
    if (standing && standing !== "bought" && (get || standing === "back")) return { paid: sayStanding(standing, true) };
    if (!get || !canGet(listed, market, account)) return {};
    return { newer: GET[get](listed), onNewer: () => onGet(listed) };
  };

  const remove = async (id: string, data: boolean) => {
    const path = `/api/packages/${id}${data ? "?data=true" : ""}`;
    const done = await act("Removing…", () => ask(path, { method: "DELETE" }));
    // The address would ask for one that isn't here. Meanwhile it can be about another one, or about something else.
    const { section, rest } = address();
    const isAsked = section === "marketplace" && rest[0] === "installed" && rest[1] === id;
    if (done instanceof Response && isAsked) replace("marketplace", "installed");
  };

  /** All that is said of one, and what its buttons do. */
  const wholeOf = (item: Item): WholeProps => {
    const { own, listed, update } = item;
    return {
      own,
      update,
      pictures: listed?.shown?.pictures,
      busy: busy !== "",
      ...newer(item),
      onLook: () => void choose(() => ask(`/api/packages/${own.id}/offer`, { method: "POST" })),
      onUpdate: () => file.current?.click(),
      onAgain: updates?.looking ? undefined : () => void lookNow(),
      onScreens: () => onScreens(own),
      onRemove: (data) => remove(own.id, data),
    };
  };
  return { ...offers, file, updates, itemOf, wholeOf };
}
export type Handling = ReturnType<typeof useHandling>;
