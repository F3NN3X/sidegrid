/** The two programs by their own names, whichever is the main one. Each is a source that is read by itself. */
export const OWN = { "rust-panel": "sensors-rust-panel", infopanel: "sensors-infopanel" } as const;
export const isOwn = (source: string) => (Object.values(OWN) as string[]).includes(source);
