import { useState } from "react";
import { Menu, type MenuItem } from "../../../ui/menu.tsx";
import type { Place } from "../../../ui/pop.tsx";
import { keysOf } from "../../frame/keys/list.ts";
import type { Editing } from "../editing.ts";
import { chooseAll, isHeld, paste } from "./commands.ts";

/** What can be done where no card is, as a menu. */
export function useGroundMenu(edit: Editing, { add, list }: { add: () => void; list: () => void }) {
  const [by, open] = useState<Element | Place>();
  const { cards, isLayer } = edit;
  const items: MenuItem[] = [
    { id: "add", title: "Add widgets and values", icon: "plus", keys: keysOf("add"), onChoose: add },
    { id: "paste", title: "Paste", keys: keysOf("paste"), off: !isHeld(), onChoose: () => paste(edit) },
    "line",
    {
      id: "all",
      title: "Choose all",
      icon: "several",
      keys: keysOf("selectAll"),
      off: cards.length === 0,
      onChoose: () => chooseAll(edit),
    },
    { id: "list", title: isLayer ? "What is pinned" : "What is on the page", icon: "list", onChoose: list },
  ];
  return {
    open,
    menu: by && (
      <Menu label={isLayer ? "Pinned" : edit.page.title} by={by} items={items} onClose={() => open(undefined)} />
    ),
  };
}
