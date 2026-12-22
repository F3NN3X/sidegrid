import { Empty } from "../../ui/note.tsx";
import { Beside } from "../frame/beside.tsx";

export function HelpWindow() {
  return (
    <Beside title="Help">
      <Empty icon="info" title="Help comes here">
        <p>An article for every part of Sidegrid, with search.</p>
      </Empty>
    </Beside>
  );
}
