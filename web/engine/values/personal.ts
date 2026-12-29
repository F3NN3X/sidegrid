/** Whether a value says who the user speaks with. No package gets it, whatever is typed in the settings of its widget. */
export const isPersonal = (name: string) => name.startsWith("discord.");

/** Whether this is a widget of Sidegrid or of the user. */
export const isOurs = (widget: string | undefined) => {
  const [from] = (widget ?? "mine").split("/");
  return from === "mine" || from === "sidegrid";
};
