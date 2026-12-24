// Which packages are shown, and in which order. Pure.
import type { WireMarketPackage, WirePackage } from "../../../formats/types.ts";
import { wordsIn } from "../../pick/value/found.ts";
import { toGet } from "../market.ts";

export const SORTS = [
  { value: "recommended", title: "Recommended" },
  { value: "downloads", title: "Most downloaded" },
  { value: "rating", title: "Best rated" },
  { value: "newest", title: "Newest" },
  { value: "name", title: "Name" },
] as const;
/** latest: as the list has them. */
export type Sort = (typeof SORTS)[number]["value"] | "latest";

/** What the package is here, by its id. */
export type Mine = ReadonlyMap<string, WirePackage>;

const downloads = ({ shown }: WireMarketPackage) => shown?.downloads ?? -1;
/** It counts for little until a few people gave stars: as if three more had given three. */
const rating = ({ shown }: WireMarketPackage) =>
  shown?.rating ? (shown.rating.average * shown.rating.count + 9) / (shown.rating.count + 3) : -1;
const released = ({ shown }: WireMarketPackage) => Date.parse(shown?.released ?? "") || -1;
const byName = (a: WireMarketPackage, b: WireMarketPackage) =>
  a.title.localeCompare(b.title) || a.id.localeCompare(b.id);

function inOrder(sort: Sort, mine: Mine, list: readonly string[]) {
  /** First what is here and has something newer, or can't be used. */
  const waits = (one: WireMarketPackage) => {
    const own = mine.get(one.id);
    return own && toGet(own, one) ? 1 : 0;
  };
  const by = {
    recommended: (one: WireMarketPackage) => [waits(one), downloads(one)],
    downloads: (one: WireMarketPackage) => [downloads(one)],
    rating: (one: WireMarketPackage) => [rating(one), downloads(one)],
    newest: (one: WireMarketPackage) => [released(one)],
    name: () => [],
    latest: (one: WireMarketPackage) => [-list.indexOf(one.id)],
  }[sort];
  return (a: WireMarketPackage, b: WireMarketPackage) => {
    const [first, second] = [by(a), by(b)];
    const ways = first.map((value, at) => (second[at] ?? 0) - value);
    return ways.find((way) => way !== 0) ?? byName(a, b);
  };
}

/** Those that have each word somewhere, and first those that have them in their name. `list`: their ids, for "latest". */
export function found(
  all: readonly WireMarketPackage[],
  asked: string,
  sort: Sort,
  mine: Mine,
  list: readonly string[] = [],
): WireMarketPackage[] {
  const words = wordsIn(asked);
  const has = (text: string) => words.every((word) => text.toLowerCase().includes(word));
  const isTitled = ({ title }: WireMarketPackage) => has(title);
  const fits = ({ id, title, publisher, shown }: WireMarketPackage) =>
    has([title, id, publisher, shown?.author, shown?.about, shown?.description, ...(shown?.tags ?? [])].join(" "));
  const some = all.filter(fits).sort(inOrder(sort, mine, list));
  if (words.length === 0) return some;
  return [...some.filter(isTitled), ...some.filter((one) => !isTitled(one))];
}
