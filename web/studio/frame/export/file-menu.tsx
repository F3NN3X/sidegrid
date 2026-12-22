import { lazy, Suspense, useState } from "react";
import { MenuButton, type MenuItem } from "../../../ui/menu.tsx";
import { chooseFile } from "../open/files.tsx";
import { useOffers } from "../search/offers.ts";
import type { What } from "./export.tsx";

const Export = lazy(() => import("./export.tsx"));

interface Props {
  /** What can be given away from here, by what it is called in the menu. */
  exports: { title: string; what: What }[];
  /** What else can be done with this file. */
  items?: MenuItem[];
}

/** What is done with a whole file: giving it away, and opening one. */
export function FileMenu({ exports, items = [] }: Props) {
  const [what, setWhat] = useState<What>();
  useOffers(exports.map(({ title, what }) => ({ title, run: () => setWhat(what) })));
  return (
    <>
      <MenuButton
        kind="bare"
        label="File"
        items={[
          { id: "open", title: "Open a file…", icon: "upload", onChoose: chooseFile },
          "line",
          ...exports.map(({ title, what }) => ({ id: title, title, onChoose: () => setWhat(what) })),
          ...items,
        ]}
      >
        File
      </MenuButton>
      {what && (
        <Suspense>
          <Export what={what} onClose={() => setWhat(undefined)} />
        </Suspense>
      )}
    </>
  );
}
