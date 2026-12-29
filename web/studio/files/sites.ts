import type { Settings } from "../../formats/types.ts";
import { put } from "./fields.ts";

/** The sites a Web page widget may keep the user signed in to: `safety.sites` of settings.json, each as an origin. */

/** The site of an address, as the settings have it. Undefined: it isn't one that anybody can be signed in to. */
export function siteOf(address: unknown): string | undefined {
  const url = typeof address === "string" ? URL.parse(address.trim()) : null;
  const isPlain = (url?.protocol === "https:" || url?.protocol === "http:") && !url.username && !url.password;
  return isPlain ? url.origin : undefined;
}

export const sitesIn = (doc: Settings | undefined): string[] => doc?.safety?.sites ?? [];

export const isAllowed = (doc: Settings | undefined, site: string) => sitesIn(doc).some((one) => siteOf(one) === site);

/** By http it also has to be one of the addresses on the user's own network. */
export const isListed = (doc: Settings | undefined, site: string) =>
  site.startsWith("https:") || (doc?.network?.pages ?? []).some((one) => siteOf(one) === site);

const withSites =
  (change: (all: string[]) => string[]) =>
  (doc: Settings): Settings => {
    const sites = change(sitesIn(doc));
    const safety = put(doc.safety ?? {}, "sites", sites.length > 0 ? sites : undefined);
    return put(doc, "safety", Object.keys(safety).length > 0 ? safety : undefined);
  };

export const allowed = (site: string) =>
  withSites((all) => (all.some((one) => siteOf(one) === site) ? all : [...all, site]));
export const removed = (entry: string) => withSites((all) => all.filter((one) => one !== entry));
