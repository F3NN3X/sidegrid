import { Button } from "../../ui/button.tsx";
import { Empty } from "../../ui/note.tsx";
import { ONLY_HERE } from "../editor.ts";
import { go, useAddress } from "./address.ts";
import { Layout } from "./layout.tsx";
import { SECTIONS } from "./sections.ts";
import { Top } from "./top.tsx";

/** In the place of a section that another PC can't use. */
export function OnlyHere() {
  const { section } = useAddress();
  const title = SECTIONS.find(({ id }) => id === section)?.title ?? "";
  return (
    <>
      <Top title={title} />
      <Layout>
        <Empty icon="monitor" title={ONLY_HERE}>
          <p>From here you can change screens, widgets, themes and the library.</p>
          <Button onClick={() => go("screens")}>Go to Screens</Button>
        </Empty>
      </Layout>
    </>
  );
}
