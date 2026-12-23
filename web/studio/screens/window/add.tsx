import { useState } from "react";
import type { Displays } from "../../../formats/types.ts";
import { MenuButton } from "../../../ui/menu.tsx";
import type { Doc } from "../../files/document.ts";
import { go } from "../../frame/address.ts";
import { look } from "../../frame/displays.ts";
import { InProgram } from "./address.tsx";
import { OnMonitor } from "./monitor.tsx";

/** Adds a display: where it is comes first. `onCode` lets one in by the code it shows. */
export function Add({ file, onCode }: { file: Doc<Displays>; onCode: () => void }) {
  const [adds, setAdds] = useState<"monitor" | "program">();
  const close = () => setAdds(undefined);
  const show = (id: string) => {
    void look();
    go("screens", "display", id);
  };
  return (
    <>
      <MenuButton
        icon="monitor"
        label="Add a display"
        items={[
          { id: "monitor", title: "On a monitor of this PC", icon: "monitor", onChoose: () => setAdds("monitor") },
          { id: "program", title: "In InfoPanel or Rust Panel", icon: "copy", onChoose: () => setAdds("program") },
          { id: "code", title: "A browser or another device", icon: "network", onChoose: onCode },
        ]}
      >
        Add a display
      </MenuButton>
      {adds === "monitor" && (
        <OnMonitor
          file={file}
          onClose={close}
          onDone={(id) => {
            close();
            show(id);
          }}
        />
      )}
      {adds === "program" && <InProgram file={file} onClose={close} onMade={show} />}
    </>
  );
}
