/** The two programs by their own names, whichever is the main one. Each is a source that is read by itself. */
export const OWN = { "rust-panel": "sensors-rust-panel", infopanel: "sensors-infopanel" } as const;
/** Rust Panel on other PCs: each is a source by the id of its connection, such as `sensors-pc.gaming-pc`. */
export const OTHER_PCS = "sensors-pc";
export const isOtherPc = (source: string) => source.startsWith(`${OTHER_PCS}.`);
export const isOwn = (source: string) => (Object.values(OWN) as string[]).includes(source);
