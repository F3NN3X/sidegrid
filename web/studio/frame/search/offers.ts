// What can be done where the user is: whoever can do it says so while they are there, and search offers it.
import { useEffect, useRef } from "react";

export interface Offer {
  title: string;
  run: () => void;
}

const offering = new Set<() => readonly Offer[]>();

export function useOffers(offers: readonly Offer[]) {
  const now = useRef(offers);
  now.current = offers;
  useEffect(() => {
    const mine = () => now.current;
    offering.add(mine);
    return () => {
      offering.delete(mine);
    };
  }, []);
}

const covering = new Set<() => void>();

/** For what lies over the page: it goes when search leads to a page, also to the one under it. */
export function useUncover(uncover: () => void) {
  useEffect(() => {
    covering.add(uncover);
    return () => {
      covering.delete(uncover);
    };
  }, [uncover]);
}

export function uncovered() {
  for (const uncover of covering) uncover();
}

export const offersNow = () => [...offering].flatMap((offers) => offers());
