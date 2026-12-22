// The page that helps when the studio can't be shown (desktop/src/rescue.rs). It is in the app itself: it asks no server, and loads nothing.
import { createRoot } from "react-dom/client";
import "../ui/base.css";
import { Rescue } from "./rescue.tsx";

createRoot(document.getElementById("app") as HTMLElement).render(<Rescue />);
