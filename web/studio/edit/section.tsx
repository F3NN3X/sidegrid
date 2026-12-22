import { Button } from "../../ui/button.tsx";
import { Empty } from "../../ui/note.tsx";
import { go } from "../frame/address.ts";
import { Layout } from "../frame/layout.tsx";
import { Top } from "../frame/top.tsx";

/** Where a screen will be made. Until then it says so, and where to go meanwhile. */
export default function Edit() {
  return (
    <>
      <Top title="Edit" />
      <Layout>
        <Empty icon="edit" title="Your screens will be made here">
          <p>This preview can't change a screen yet. What your displays show, you choose under Screens.</p>
          <Button onClick={() => go("screens")}>Go to Screens</Button>
        </Empty>
      </Layout>
    </>
  );
}
