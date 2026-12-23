import type { WireMarketPackage } from "../../formats/types.ts";
import type { IconName } from "../../ui/icon.tsx";

/** The kinds a package is shown under, as the catalog has them. It is under each that lies in it. */
export const KINDS: readonly { id: string; title: string; icon: IconName; inside: string }[] = [
  { id: "plugin", title: "Data sources", icon: "sources", inside: "A data source" },
  { id: "widgets", title: "Widgets", icon: "widgets", inside: "Widgets" },
  { id: "themes", title: "Themes", icon: "palette", inside: "Themes" },
  { id: "screens", title: "Screens", icon: "screens", inside: "Screens" },
];

/** What stands for one without a picture. */
export const iconOf = ({ kinds }: WireMarketPackage): IconName =>
  KINDS.find(({ id }) => kinds.includes(id))?.icon ?? "marketplace";

const short = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });
export const downloadsOf = (count: number) => `${short.format(count)} ${count === 1 ? "download" : "downloads"}`;

/** Undefined: Themely doesn't say. */
export function priceOf({ shown }: WireMarketPackage): string | undefined {
  if (!shown?.price) return undefined;
  const { amount, currency } = shown.price;
  if (amount === 0) return "Free";
  try {
    return new Intl.NumberFormat("en", { style: "currency", currency }).format(amount);
  } catch {
    // It is no currency there is.
    return `${amount} ${currency}`;
  }
}

const day = new Intl.DateTimeFormat(undefined, { dateStyle: "medium" });
const when = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });
export const whenHeard = (asked: number) => when.format(asked);

/** Undefined: it is no time. */
export function dayOf(at: string | undefined): string | undefined {
  const time = Date.parse(at ?? "");
  return Number.isNaN(time) ? undefined : day.format(time);
}
