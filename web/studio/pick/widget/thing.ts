// A widget on its way to a page: with the connection it is for, and from another section to Edit.
import type { Card } from "../../../formats/types.ts";
import type { Around } from "../../draw/around.ts";
import type { Shown } from "./kinds.ts";

export interface Thing extends Pick<Card, "widget" | "settings" | "connection"> {
  title: string;
}

/** What `this` stands for in a widget's file. */
export const sourceOf = ({ widgets }: Pick<Around, "widgets">, name: string): string =>
  widgets.get(name)?.doc?.source ?? `pkg.${name.split("/")[0]}`;

/** A plugin's widget shows nothing before it is said which connection it is for, so it begins with the first. */
export function connectionFor(around: Pick<Around, "widgets" | "connections">, name: string): string | undefined {
  const source = sourceOf(around, name);
  return source.startsWith("pkg.") ? around.connections.find(({ of }) => of === source)?.id : undefined;
}

export const ofWidget = (
  around: Pick<Around, "widgets" | "connections">,
  { name, title }: Pick<Shown, "name" | "title">,
): Thing => ({ widget: name, title, connection: connectionFor(around, name) });

/** What Edit puts on a page when it opens. Without a page it is for a new one. */
export interface Coming {
  /** Of `mine/desk` it is `desk`. */
  screen: string;
  page?: string;
  thing: Thing;
}

let coming: Coming | undefined;
export const bring = (what: Coming) => {
  coming = what;
};
/** It is for the screen that opens next. When that is another one, nobody waits for it any more. */
export function brought(screen: string): Coming | undefined {
  const now = coming;
  coming = undefined;
  return now?.screen === screen ? now : undefined;
}
