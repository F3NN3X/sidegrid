declare module "virtual:worn" {
  import type { WireTheme } from "../formats/types";

  /** Themes by their names, each by its palettes. The standard one has no name. */
  const worn: Record<string, Record<string, WireTheme>>;
  export default worn;
  /** Where each font and picture of them is, by the theme and its name there. */
  export const files: Record<string, string>;
}
