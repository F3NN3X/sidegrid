// What is on a rail, and what is done with it. Each thing on it is found by what it is known by, wherever it is by then. Pure.
import type { Page, Pinned, RailItem, RailKey, RailPages, RailWidget, Screen } from "../../../../formats/types.ts";
import { idsOf, newId } from "../../../draw/ids.ts";
import type { Change } from "../../../files/document.ts";
import { put } from "../../../files/fields.ts";
import { GONE, type ListChange } from "../../../form/settings.ts";
import { onItem } from "../changes.ts";

/** As many things as can be on one rail. */
export const MOST = 40;

export const isKey = (item: RailItem): item is RailKey => "title" in item;
export const isPages = (item: RailItem): item is RailPages => "pages" in item;
export const isWidget = (item: RailItem): item is RailWidget => "widget" in item;

/** What one is known by as long as it is there. All spaces are alike. */
export const knownBy = (item: RailItem): string => ("id" in item ? item.id : isPages(item) ? "all pages" : "a space");

/** Another order, or one less. The last one stays: a rail with nothing on it can't be. */
export const onRail = (id: string, change: ListChange): Change<Screen> =>
  onItem(id, (item) => {
    const next = item.rail && change(item.rail);
    return next === undefined || next === GONE || next.length === 0
      ? undefined
      : { ...item, rail: next as Pinned["rail"] };
  });

/** Changes one of them. `change` gives nothing when there is nothing left to change in it. */
export const onOne = <T extends RailItem>(id: string, one: string, change: (now: T) => T | undefined): Change<Screen> =>
  onItem(id, (item) => {
    const was = item.rail?.find((other) => knownBy(other) === one);
    const next = was && change(was as T);
    return next && { ...item, rail: item.rail?.map((other) => (other === was ? next : other)) as Pinned["rail"] };
  });

/** Behind the others, with an id that nobody has. */
export const addTo = (id: string, one: RailItem): Change<Screen> =>
  onItem(id, (item, doc) => {
    if (!item.rail || item.rail.length >= MOST || (isPages(one) && item.rail.some(isPages))) return undefined;
    const taken = idsOf(doc, "cards");
    const own = "id" in one && taken.has(one.id) ? { ...one, id: newId(one.id, taken) } : one;
    return { ...item, rail: [...item.rail, own] as Pinned["rail"] };
  });

/** The mark on the key of a page. */
export const markPage =
  (id: string, change: (now: Page["badge"]) => Page["badge"] | typeof GONE): Change<Screen> =>
  (doc) => {
    const page = doc.pages.find((one) => one.id === id);
    const badge = page && change(page.badge);
    if (!page || badge === GONE) return undefined;
    return {
      ...doc,
      pages: doc.pages.map((one) => (one === page ? put(page, "badge", badge) : one)) as Screen["pages"],
    };
  };
