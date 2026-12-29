/** Whether a value says who the user speaks with, what they play, or what a streamer has planned. No package gets it, whatever is typed in the settings of its widget. */
export const isPersonal = (name: string) =>
  name.startsWith("discord.") || name.startsWith("streamerbot.") || isBound(name);

/** Whether only a widget that is made for its source has it, as foreign.rs says it. Nothing offers one to choose. */
export const isBound = (name: string) => name.startsWith("spotify.");

/** Whether this is a widget or a screen of Sidegrid or of the user. One without a name is only tried by its user. */
export const isOurs = (widget: string | undefined) => {
  const [from] = (widget ?? "mine").split("/");
  return from === "mine" || from === "sidegrid";
};

/**
 * What a card may have of the user's calls, by how it is written before anything is filled in. On the screen of a package that is only what
 * stands in the file of a widget of Sidegrid: its settings are the package's words there, and so is what a touch on the card does.
 */
export function reaches(name: string | undefined, widget: object, isForeign: boolean): (raw: string) => boolean {
  if (!isForeign) return () => isOurs(name);
  if (name === undefined || !isOurs(name)) return () => false;
  let file: string | undefined;
  return (raw) => {
    file ??= JSON.stringify(widget);
    return (isPersonal(raw) || raw.startsWith("this.")) && file.includes(raw);
  };
}
