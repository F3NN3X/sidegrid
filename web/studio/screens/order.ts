// How the user's screens are laid out. It is of this PC, and nothing of it is saved with the screens.
import { useState } from "react";
import { keep, kept } from "../frame/kept.ts";

export type Order = "own" | "name";
export type View = "grid" | "list";

function ids(): string[] {
  try {
    const found = JSON.parse(kept("screens.ids") ?? "[]");
    return Array.isArray(found) ? found : [];
  } catch {
    return [];
  }
}

/** In the user's order. One that isn't in it yet comes last. */
export function inOrder<T extends { id: string; title: string }>(screens: T[], order: Order, own: string[]): T[] {
  const byName = screens.toSorted((a, b) => a.title.localeCompare(b.title, undefined, { numeric: true }));
  if (order === "name") return byName;
  const place = ({ id }: T) => (own.includes(id) ? own.indexOf(id) : own.length);
  return byName.sort((a, b) => place(a) - place(b));
}

/** `id` in the place of `to`. */
export function moved(all: string[], id: string, to: string): string[] {
  const at = all.indexOf(to);
  return at < 0 || !all.includes(id) ? all : all.filter((one) => one !== id).toSpliced(at, 0, id);
}

export function useOrder() {
  const [order, setOrder] = useState<Order>(kept("screens.order") === "name" ? "name" : "own");
  const [view, setView] = useState<View>(kept("screens.view") === "list" ? "list" : "grid");
  const [own, setOwn] = useState(ids);
  return {
    order,
    view,
    own,
    setOrder: (next: Order) => {
      setOrder(next);
      keep("screens.order", next);
    },
    setView: (next: View) => {
      setView(next);
      keep("screens.view", next);
    },
    setOwn: (next: string[]) => {
      setOwn(next);
      keep("screens.ids", JSON.stringify(next));
    },
  };
}
