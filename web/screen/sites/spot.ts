// Which card a site is on, as the server and the app know it. No React.

/** Without a page it is pinned, and on every page. */
export interface Spot {
  page?: string;
  card: string;
}

/** What a site lies behind, in the element of its card. It is open while the site can be seen there. */
export const SITE = "site";
export const isOpenSite = (one: EventTarget | null | undefined): one is HTMLElement =>
  one instanceof HTMLElement && one.matches(`.${SITE}[data-open]`);

export function spotOf(node: Element): Spot | undefined {
  const card = node.closest<HTMLElement>(".card");
  const page = node.closest<HTMLElement>(".stage")?.dataset.page;
  const id = card?.dataset.card;
  if (!card || !id) return undefined;
  if (card.dataset.pinned !== undefined) return { card: id };
  return page === undefined ? undefined : { page, card: id };
}
