// What a file is by its first bytes, never by what it is called.
const HEAD = 512;

/** The most the server takes for the library, in bytes. Of one that is larger it only says so when all of it was sent. */
export const LARGEST = 70 * 1024 * 1024;

/** A letter for each byte. */
const text = (bytes: Uint8Array) => String.fromCharCode(...bytes);

/** `package`: a package, or a screen, a theme or a widget by itself. Everything else can only be something for the library. */
export async function kindOf(file: Blob): Promise<{ is: "package" | "media"; word: string }> {
  const head = text(new Uint8Array(await file.slice(0, HEAD).arrayBuffer()));
  const plain = head.replace(/^\u00ef\u00bb\u00bf/, "").trimStart();
  if (head.startsWith("PK") || plain.startsWith("{")) return { is: "package", word: "" };
  const media = (word: string) => ({ is: "media" as const, word });
  if (head.startsWith("\u0089PNG") || head.startsWith("\u00ff\u00d8\u00ff")) return media("a picture");
  if (head.startsWith("RIFF") && head.slice(8, 12) === "WEBP") return media("a picture");
  if (["wOF2", "OTTO", "\0\u0001\0\0"].some((start) => head.startsWith(start))) return media("a font");
  if (head.slice(4, 8) === "ftyp" || head.startsWith("\u001aE\u00df\u00a3")) return media("a video");
  if (plain.startsWith("<")) return media("an SVG picture");
  return media("");
}
