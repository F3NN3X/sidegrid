import { useEffect } from "react";
import type { LookSettings, Settings } from "../../formats/types.ts";
import { ask, onServer } from "../server.ts";
import { keep, kept } from "./kept.ts";

type Mode = LookSettings["mode"];

const windows = matchMedia("(prefers-color-scheme: light)");
let mode: Mode;

function wear() {
  const isLight = mode === "light" || (mode === "windows" && windows.matches);
  document.documentElement.dataset.look = isLight ? "light" : "dark";
}

/** Dark, until the settings say something else. What they said last is worn before the server is there, so nothing flashes. */
export function useLook() {
  useEffect(() => {
    mode = (kept("look") as Mode) ?? "dark";
    wear();
    windows.addEventListener("change", wear);
    const stop = onServer(async () => {
      try {
        const answer = await ask("/api/files/settings");
        // Without a file nobody has chosen anything.
        if (!answer.ok && answer.status !== 404) return;
        mode = (answer.ok && ((await answer.json()) as Settings).look?.mode) || "dark";
        keep("look", mode);
        wear();
      } catch {
        // It stays as it is.
      }
    });
    return () => {
      stop();
      windows.removeEventListener("change", wear);
    };
  }, []);
}
