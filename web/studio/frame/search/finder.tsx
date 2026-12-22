// Ctrl+K and ?, and the button for the first. What they open is fetched when it is first opened.
import { lazy, Suspense, useCallback, useEffect, useState } from "react";
import { Button } from "../../../ui/button.tsx";
import { isKey, keysOf } from "../keys/list.ts";
import { TEXTS, useKeys } from "../keys.ts";

const Search = lazy(() => import("./dialog.tsx"));
const Shortcuts = lazy(() => import("../keys/shortcuts.tsx"));

let openSearch = () => {};

export const SearchButton = () => (
  <Button kind="bare" icon="search" tip={`Search (${keysOf("search")})`} onClick={() => openSearch()} />
);

export function Finder({ section }: { section: string }) {
  const [open, setOpen] = useState<"search" | "shortcuts">();
  useEffect(() => {
    openSearch = () => setOpen("search");
    return () => {
      openSearch = () => {};
    };
  }, []);
  // Also while something is typed. With a dialog or a menu open it does nothing, and the browser doesn't get it either.
  useEffect(() => {
    const hear = (event: KeyboardEvent) => {
      if (!isKey(event, "search")) return;
      event.preventDefault();
      if (!document.querySelector('dialog[open], [popover="auto"]:popover-open')) setOpen("search");
    };
    window.addEventListener("keydown", hear);
    return () => window.removeEventListener("keydown", hear);
  }, []);
  useKeys((event) => {
    if (isKey(event, "shortcuts")) setOpen("shortcuts");
  }, TEXTS);
  const close = () => setOpen(undefined);
  const showShortcuts = useCallback(() => setOpen("shortcuts"), []);
  return (
    <Suspense>
      {open === "search" && <Search onClose={close} onShortcuts={showShortcuts} />}
      {open === "shortcuts" && <Shortcuts section={section} onClose={close} />}
    </Suspense>
  );
}
