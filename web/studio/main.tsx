import { createRoot } from "react-dom/client";
import "../ui/base.css";
import { isEditor } from "./editor.ts";
// Here, not only in what is loaded below: the app gives its token as soon as this page is there.
import "./server.ts";
// Before anything looks at what the browser keeps.
import "./moved.ts";
import "./rest.ts";

/** Which of the app's windows this is (desktop/src/windows.rs). Each loads only its own part. */
async function part() {
  switch (new URLSearchParams(location.search).get("window")) {
    case "settings":
      // They are none of another PC.
      if (isEditor) break;
      return (await import("./settings/window.tsx")).SettingsWindow;
    case "help":
      return (await import("./help/window.tsx")).HelpWindow;
  }
  return (await import("./frame/frame.tsx")).Frame;
}

const Part = await part();
createRoot(document.getElementById("app") as HTMLElement).render(<Part />);
