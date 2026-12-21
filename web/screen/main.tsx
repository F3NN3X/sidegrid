import { createRoot } from "react-dom/client";
import "./screen.css";

function Screen() {
  return <main>No screen yet</main>;
}

createRoot(document.getElementById("app") as HTMLElement).render(<Screen />);
