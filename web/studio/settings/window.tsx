import { Empty } from "../../ui/note.tsx";
import { Beside } from "../frame/beside.tsx";

export function SettingsWindow() {
  return (
    <Beside title="Settings">
      <Empty icon="info" title="Sidegrid's settings come here">
        <p>How it starts, its look, units and time, the network, updates and backups.</p>
      </Empty>
    </Beside>
  );
}
