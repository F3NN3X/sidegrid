// Which steps of a scene can go back. The server does it (http/scenes/back.rs), and both are held to tests/cases/goes-back.json.
import type { Action } from "../../../formats/types.ts";

const COMMANDS =
  /^(audio\.(level|mute|use)|wavelink\.(level|mute|input\.gain|input\.mute|send\.level|send\.mute)|(obs|meld)\.mic|discord\.(mute|deafen)|screen\.(next|back)|openrgb\.\w+|wallpaper\.set|monitors\.arrange)$/;

/** Whether what this does is put back when the scene goes back. A package can't say how something was, so nothing of one is. */
export const goesBack = (action: Action) =>
  "page" in action || "screen" in action || ("do" in action && COMMANDS.test(action.do));
