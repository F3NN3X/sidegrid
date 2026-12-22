/** The articles of Help, made from docs/help/ (tools/help.mjs). */
declare module "virtual:help" {
  /** Text, or something in it. */
  export type Run =
    | string
    | { is: "bold" | "soft"; runs: Run[] }
    | { is: "code"; text: string }
    | { is: "keys"; keys: string[] }
    /** To an article or a heading in one, a place in the studio, a group in Settings, or out to the web. */
    | { is: "link"; kind: "help" | "studio" | "settings" | "out"; to: string; runs: Run[] };

  export type Block =
    | { is: "heading"; level: 2 | 3; id: string; text: string }
    | { is: "text"; runs: Run[] }
    | { is: "note"; kind: "info" | "alert"; runs: Run[] }
    | { is: "list"; isNumbered: boolean; items: Run[][] }
    | { is: "table"; head: Run[][]; rows: Run[][][] }
    | { is: "code"; text: string }
    | { is: "picture"; src: string; alt: string };

  export interface Article {
    id: string;
    title: string;
    blocks: Block[];
  }

  export const articles: Article[];
  /** The list of them, by theme. */
  export const themes: { title: string; articles: string[] }[];
  /** Where each built-in widget is described, by its name. */
  export const widgets: Record<string, string>;
  /** The address of each picture. */
  export const pictures: Record<string, string>;
}

/** Only what the articles are called, for who looks for one. */
declare module "virtual:help/list" {
  const list: { id: string; title: string; headings: string[] }[];
  export default list;
}
