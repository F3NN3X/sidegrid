// What a scene that begins by itself may do: nobody is there then. The server refuses the rest (foreign.rs), and both are held to
// tests/cases/by-itself.json.
import { createContext } from "react";
import type { Action } from "../../../formats/types.ts";

const COMMANDS =
  /^(audio\.(level|mute|use)|wavelink\.(level|mute|input\.gain|input\.mute|send\.level|send\.mute)|openrgb\..+|wallpaper\.set)$/;

/** Whether it is of the right kind: sound, lights or the wallpaper. */
export const isFit = (command: string) => COMMANDS.test(command);

/** Why this can't be a step of one. `microphone`: it can only mute, as this can be one. */
export function notByItself(action: Action): "kind" | "microphone" | undefined {
  if (!("do" in action) || !isFit(action.do)) return "kind";
  const { channel, on } = (action.with ?? {}) as Record<string, unknown>;
  const isSound = action.do === "audio.mute" && /^(output|app):/.test(String(channel ?? ""));
  return action.do.endsWith(".mute") && !isSound && on !== true ? "microphone" : undefined;
}

/** The scene that is being changed begins by itself, so only what fits is offered. */
export const ByItself = createContext(false);
