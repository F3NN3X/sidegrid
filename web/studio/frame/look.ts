import { useEffect } from "react";
import type { LookSettings, Settings } from "../../formats/types.ts";
import { isEditor } from "../editor.ts";
import { ask, onServer } from "../server.ts";
import { keep, kept } from "./kept.ts";

type Mode = LookSettings["mode"];

const windows = matchMedia("(prefers-color-scheme: light)");
let mode: Mode;

function wear() {
  const isLight = mode === "light" || (mode === "windows" && windows.matches);
  document.documentElement.dataset.look = isLight ? "light" : "dark";
}

/** What was chosen is worn at once, here and in the other windows. */
export function wearLook(chosen: Mode) {
  mode = chosen ?? "dark";
  keep("look", mode);
  wear();
}

/** It was chosen in another window. */
function follow({ key }: StorageEvent) {
  if (key !== "studio.look") return;
  mode = kept("look") as Mode;
  wear();
}

/** Dark, until the settings say something else. What they said last is worn before the server is there, so nothing flashes. */
export function useLook() {
  useEffect(() => {
    // What was chosen is about the PC that runs Sidegrid. Another one looks as its own programs do.
    mode = isEditor ? "windows" : ((kept("look") as Mode) ?? "dark");
    wear();
    windows.addEventListener("change", wear);
    if (isEditor) return () => windows.removeEventListener("change", wear);
    window.addEventListener("storage", follow);
    const stop = onServer(async () => {
      try {
        const answer = await ask("/api/files/settings");
        // Without a file nobody has chosen anything.
        if (!answer.ok && answer.status !== 404) return;
        wearLook((answer.ok && ((await answer.json()) as Settings).look?.mode) || "dark");
      } catch {
        // It stays as it is.
      }
    });
    return () => {
      stop();
      windows.removeEventListener("change", wear);
      window.removeEventListener("storage", follow);
    };
  }, []);
}
