import { lazy, Suspense, useState } from "react";
import { MenuButton, type MenuItem } from "../../../ui/menu.tsx";
import { isEditor } from "../../editor.ts";
import { chooseFile } from "../open/files.tsx";
import { useOffers } from "../search/offers.ts";
import type { What } from "./export.tsx";
import type { Thing } from "./send/thing.ts";

const SENDS = "Send to Themely…";
const NONE: NonNullable<Props["exports"]> = [];
const Export = lazy(() => import("./export.tsx"));

/** Gives this away. What is in it and what isn't is seen first. */
export const ExportDialog = (props: { what: What; onClose: () => void }) => (
  <Suspense>
    <Export {...props} />
  </Suspense>
);

const Send = lazy(() => import("./send/send.tsx"));

/** Sends this to Themely. What is in it, and what happens then, is seen first. */
export const SendDialog = (props: { thing: Thing; onClose: () => void }) => (
  <Suspense>
    <Send {...props} />
  </Suspense>
);

/** What of these can go to Themely: a widget, a theme or a whole screen of the user's own, and nothing that somebody else made. */
const thingsOf = (all: NonNullable<Props["exports"]>): Thing[] =>
  all.flatMap(({ what: { kind, name, page } }) =>
    page === undefined && name.startsWith("mine/") ? [{ kind, name }] : [],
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
  const [thing, setThing] = useState<Thing>();
  const sends = thingsOf(exports).map((one) => ({ title: SENDS, run: () => setThing(one) }));
  useOffers([...exports.map(({ title, what }) => ({ title, run: () => setWhat(what) })), ...sends]);
  return (
    <>
      <MenuButton
        kind="bare"
        label="File"
        items={[
          { id: "open", title: "Open a file…", icon: "upload", onChoose: chooseFile },
          ...(exports.length > 0 ? (["line"] as const) : []),
          ...exports.map(({ title, what }) => ({ id: title, title, onChoose: () => setWhat(what) })),
          ...sends.map(({ title, run }) => ({ id: title, title, onChoose: run })),
          ...items,
        ]}
      >
        File
      </MenuButton>
      {thing && <SendDialog thing={thing} onClose={() => setThing(undefined)} />}
      {what && <ExportDialog what={what} onClose={() => setWhat(undefined)} />}
    </>
  );
}
