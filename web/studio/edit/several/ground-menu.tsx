import { useState } from "react";
import { Menu, type MenuItem } from "../../../ui/menu.tsx";
import type { Place } from "../../../ui/pop.tsx";
import type { Editing } from "../editing.ts";
import { chooseAll, isHeld, paste } from "./commands.ts";

/** What can be done where no card is, as a menu. */
export function useGroundMenu(edit: Editing, { add, list }: { add: () => void; list: () => void }) {
  const [by, open] = useState<Element | Place>();
  const { cards } = edit.page;
  const items: MenuItem[] = [
    { id: "add", title: "Add widgets and values", icon: "plus", keys: "/", onChoose: add },
    { id: "paste", title: "Paste", keys: "Ctrl+V", off: !isHeld(), onChoose: () => paste(edit) },
    "line",
    {
      id: "all",
      title: "Choose all",
      icon: "several",
      keys: "Ctrl+A",
      off: cards.length === 0,
      onChoose: () => chooseAll(edit),
    },
    { id: "list", title: "What is on the page", icon: "list", onChoose: list },
  ];
  return { open, menu: by && <Menu label={edit.page.title} by={by} items={items} onClose={() => open(undefined)} /> };
}
