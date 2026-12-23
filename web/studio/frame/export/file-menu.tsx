import { lazy, Suspense, useState } from "react";
import { MenuButton, type MenuItem } from "../../../ui/menu.tsx";
import { isEditor } from "../../editor.ts";
import { chooseFile } from "../open/files.tsx";
import { useOffers } from "../search/offers.ts";
import type { What } from "./export.tsx";

const NONE: NonNullable<Props["exports"]> = [];
const Export = lazy(() => import("./export.tsx"));

/** Gives this away. What is in it and what isn't is seen first. */
export const ExportDialog = (props: { what: What; onClose: () => void }) => (
  <Suspense>
    <Export {...props} />
  </Suspense>
);

interface Props {
  /** What can be given away from here, by what it is called in the menu. */
  exports?: { title: string; what: What }[];
  /** What else can be done with this file. */
  items?: MenuItem[];
}

/** What is done with a whole file: giving it away, and opening one. */
export function FileMenu({ exports: all = NONE, items = [] }: Props) {
  const exports = isEditor ? NONE : all;
  const [what, setWhat] = useState<What>();
  useOffers(exports.map(({ title, what }) => ({ title, run: () => setWhat(what) })));
  return (
    <>
      <MenuButton
        kind="bare"
        label="File"
        items={[
          { id: "open", title: "Open a file…", icon: "upload", onChoose: chooseFile },
          ...(exports.length > 0 ? (["line"] as const) : []),
          ...exports.map(({ title, what }) => ({ id: title, title, onChoose: () => setWhat(what) })),
          ...items,
        ]}
      >
        File
      </MenuButton>
      {what && <ExportDialog what={what} onClose={() => setWhat(undefined)} />}
    </>
  );
}
