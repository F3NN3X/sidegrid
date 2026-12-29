// What can be done, as something to choose: what each command is for, and whether that is there now.
import { useMemo, useSyncExternalStore } from "react";
import type { WirePartCommand } from "../../../formats/types.ts";
import { type Around, useAround } from "../../draw/around.ts";
import { inWords } from "../../form/words.ts";
import { theLive } from "../../live.ts";

export interface Offered {
  /** As an action names it. Undefined: the plugin has no connection that it could be for. */
  name?: string;
  about: WirePartCommand;
  /** The source or the connection it is for. */
  of: string;
  /** Why it would do nothing now. */
  lack?: string;
}

const AWAY = "Not connected now";

/** All there are, each for every connection it can be for. `state`: how who answers is doing, by its id. */
export function offered(
  { can, sources, connections, packages }: Pick<Around, "can" | "sources" | "connections" | "packages">,
  state: (id: string) => string | undefined,
): Offered[] {
  const lackOf = (id: string | undefined) => (id === undefined || state(id) === "stopped" ? AWAY : undefined);
  return can.flatMap((about): Offered[] => {
    // For a card that shows either program. A key of the user's own names the one it is for.
    if (about.of === "onair") return [];
    if (!about.name.includes("*")) {
      const source = sources.find(({ id }) => id === about.of);
      return [{ name: about.name, about, of: source?.title ?? inWords(about.of), lack: lackOf(source?.reader) }];
    }
    const from = `pkg.${about.of}`;
    const own = connections.filter(
      (one) => one.of === from && (!about.connection || !one.kind || one.kind === about.connection),
    );
    if (own.length === 0)
      return [{ about, of: packages[about.of] ?? about.of, lack: "Add a connection under Data sources first" }];
    return own.map(({ id, name }) => ({
      name: about.name.replace("*", id),
      about,
      of: name,
      lack: lackOf(`${from}.${id}`),
    }));
  });
}

/** The same with those that are for the same thing after each other, and again when something is there or gone. */
export function useOffered(): readonly Offered[] {
  const around = useAround();
  const live = theLive();
  const states = useSyncExternalStore(live.onStates, () =>
    Object.entries(live.sources())
      .map(([id, { state }]) => `${id} ${state}`)
      .join("\n"),
  );
  return useMemo(() => {
    const byId = new Map(states.split("\n").map((line) => line.split(" ") as [string, string]));
    const all = around ? offered(around, (id) => byId.get(id)) : [];
    const order = [...new Set(all.map(({ of }) => of))];
    return all.sort((a, b) => Number(!a.name) - Number(!b.name) || order.indexOf(a.of) - order.indexOf(b.of));
  }, [around, states]);
}

/** What a finger has to do first, when a command asks for that. */
export const SURE = { hold: "Hold required", twice: "Double-tap required" };

/** The lists that Sidegrid's own commands take a word from. No command says that itself. */
const LISTS: Readonly<Record<string, readonly string[]>> = {
  "audio.level channel": ["audio.channels"],
  "audio.mute channel": ["audio.channels"],
  "audio.solo channel": ["audio.channels"],
  "audio.solo-all channel": ["audio.channels"],
  "audio.use channel": ["audio.outputs", "audio.inputs"],
  "wavelink.level channel": ["wavelink.channels", "wavelink.mixes"],
  "wavelink.mute channel": ["wavelink.channels", "wavelink.mixes"],
  "wavelink.send.level channel": ["wavelink.channels"],
  "wavelink.send.level mix": ["wavelink.mixes"],
  "wavelink.send.mute channel": ["wavelink.channels"],
  "wavelink.send.mute mix": ["wavelink.mixes"],
  "wavelink.input.mute channel": ["wavelink.inputs"],
  "wavelink.input.gain channel": ["wavelink.inputs"],
  "wavelink.solo channel": ["wavelink.channels"],
  "obs.scene scene": ["obs.scenes"],
  "meld.scene scene": ["meld.scenes"],
  "openrgb.profile profile": ["openrgb.profiles"],
  "openrgb.color device": ["openrgb.devices"],
  "openrgb.brightness device": ["openrgb.devices"],
  "openrgb.off device": ["openrgb.devices"],
  "openrgb.back device": ["openrgb.devices"],
  "games.start game": ["games"],
  "streamerbot.run action": ["streamerbot.actions"],
  "scenes.run scene": ["scenes.list"],
  "scenes.stop scene": ["scenes.list"],
  "scenes.back scene": ["scenes.list"],
  "deck.press deck": ["deck.decks"],
  "deck.press key": ["deck.{deck}.keys"],
  "deck.page deck": ["deck.decks"],
};

/** `words`: what else is chosen for it, which can say which list it is. */
export function listsFor(command: string, key: string, words: Readonly<Record<string, unknown>>): readonly string[] {
  return (LISTS[`${command} ${key}`] ?? []).map((list) =>
    list.replace(/\{(\w+)\}/g, (_, other) => String(words[other] ?? "")),
  );
}
