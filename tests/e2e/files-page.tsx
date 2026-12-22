import { createRoot } from "react-dom/client";
import { files, useFile } from "../../web/studio/files/use.ts";

/** A document of the studio with nothing around it, for files.spec.mjs. */
function Desk() {
  const { doc, is, said, findings, file } = useFile("screens", "desk");
  Object.assign(window, { desk: file, files });
  const titles = doc?.pages.map(({ title }) => title).join(", ");
  return (
    <output data-is={is} data-said={said?.about} data-found={findings.map(({ at }) => at).join()}>
      {titles}
    </output>
  );
}

createRoot(document.body.appendChild(document.createElement("div"))).render(<Desk />);
