import { createRoot } from "react-dom/client";
import "../ui/base.css";
import { Frame } from "./frame/frame.tsx";

createRoot(document.getElementById("app") as HTMLElement).render(<Frame />);
