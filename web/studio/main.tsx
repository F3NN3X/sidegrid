import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { version } from "../../package.json";
import type { WireFiles } from "../formats/types.ts";
import "../ui/base.css";
import { Agents } from "./agents.tsx";
import { Connections } from "./connections.tsx";
import { Displays } from "./displays.tsx";
import { Packages } from "./packages.tsx";
import { ask, onServer } from "./server.ts";
import "./studio.css";
import { Values } from "./values.tsx";

/** How many screens the user has: as long as there is nothing else, it shows that the studio and the server know each other. */
function useScreens() {
  const [said, setSaid] = useState("Open it from the Sidegrid app.");
  useEffect(() => {
    const look = async () => {
      try {
        const answer = await ask("/api/files/screens");
        if (!answer.ok) throw new Error(answer.statusText);
        const { files } = (await answer.json()) as WireFiles;
        setSaid(`Connected. Screens of your own: ${files.length}.`);
      } catch {
        setSaid("The server doesn't answer.");
      }
    };
    return onServer(look);
  }, []);
  return said;
}

function Studio() {
  return (
    <main>
      <h1>Sidegrid Preview</h1>
      <p>Version {version}. Only displays, data sources, coding agents, packages and values can be seen yet.</p>
      <p>{useScreens()}</p>
      <Displays />
      <Connections />
      <Agents />
      <Packages />
      <Values />
    </main>
  );
}

createRoot(document.getElementById("app") as HTMLElement).render(<Studio />);
