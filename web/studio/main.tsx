import { createRoot } from "react-dom/client";
import { version } from "../../package.json";
import "../ui/base.css";
import "./studio.css";

function Studio() {
  return (
    <main>
      <h1>Sidegrid Preview</h1>
      <p>Version {version}. Nothing to see yet.</p>
    </main>
  );
}

createRoot(document.getElementById("app") as HTMLElement).render(<Studio />);
