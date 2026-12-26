// What is written of an arranged screen: the copy as it is, with the places that were found.
import type { Card, Page, Pinned, Screen } from "../../../formats/types.ts";

/** The copy with everything where it was found to lie. The rest is the copy's: its own files have another name in it. */
export function lying(copy: Screen, { size, grid, pinned, pages }: Screen): Screen {
  let from: Page = copy.pages[0];
  const own = pages.map((page): Page => {
    const same = copy.pages.find(({ id }) => id === page.id);
    // A new one comes after the one it was split from, and has all of that but what was left out.
    from = same ?? from;
    const like = Object.fromEntries(Object.entries(from).filter(([key]) => key in page)) as Page;
    const cards = page.cards.map(({ id, at }) => ({ ...(from.cards.find((card) => card.id === id) as Card), at }));
    // A page split from one that others belong to comes under it, which that one says nothing of.
    return { ...like, ...(page.under && { under: page.under }), id: page.id, title: page.title, cards };
  });
  const stays = copy.pinned?.map((item, i): Pinned => {
    const { at, pages: on } = pinned?.[i] ?? item;
    return { ...item, ...(at && { at }), ...(on && { pages: on }) };
  });
  return { ...copy, size, grid, ...(stays && { pinned: stays }), pages: own as Screen["pages"] };
}
