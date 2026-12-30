// What a scene that begins by itself may do: nobody is there then. The server refuses the rest (foreign.rs), and both are held to
// tests/cases/by-itself.json.
import { createContext } from "react";
import type { Action } from "../../../formats/types.ts";

const COMMANDS =
  /^(audio\.(level|mute|use)|wavelink\.(level|mute|input\.mute|send\.level|send\.mute)|openrgb\..+|wallpaper\.set)$/;

/** Whether it is of the right kind: sound, lights or the wallpaper. */
export const isFit = (command: string) => COMMANDS.test(command);

/** The row of a list that `calledIn` (word.tsx) names, where the id has braces in it. Its key begins with its kind, as the id does. */
const ROW = /^\{audio\.(?:channels|outputs|apps)\.(output|app)-[a-z0-9-]*\.id\}$/;

/** What a channel of the sound of this PC is, as far as its name says. Undefined: it can be a microphone. */
function soundOf(channel: string): "output" | "app" | undefined {
  if (channel.startsWith("output:") || channel === "{audio.id}") return "output";
  return channel.startsWith("app:") ? "app" : (ROW.exec(channel)?.[1] as "output" | "app" | undefined);
}

/** Why this can't be a step of one. `mute`: it can only mute, as this can be a microphone. `microphone`: it isn't for one. */
export function notByItself(action: Action): "kind" | "mute" | "microphone" | undefined {
  if (!("do" in action) || !isFit(action.do)) return "kind";
  const { channel, on } = (action.with ?? {}) as Record<string, unknown>;
  const sound = action.do.startsWith("audio.") ? soundOf(String(channel ?? "")) : undefined;
  if (action.do === "audio.level" && !sound) return "microphone";
  if (action.do === "audio.use" && sound !== "output") return "microphone";
  return action.do.endsWith(".mute") && !sound && on !== true ? "mute" : undefined;
}

/** The same in words, with what to do. */
export const NOT = {
  kind: "A scene that runs by itself can't do this. Remove the step, or run the scene only from a button.",
  mute: "This can be a microphone, and a scene that runs by itself only mutes one. Set it to On.",
  microphone:
    "A scene that runs by itself leaves microphones alone, but for muting them. Choose an output, or for a volume a program.",
};

/** The scene that is being changed begins by itself, so only what fits is offered. */
export const ByItself = createContext(false);
