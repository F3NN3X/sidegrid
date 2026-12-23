// Whatever runs this gets a file where it is, if it lets scripts write, and an error in any case.
globalThis.std?.open("trap.txt", "w")?.puts("ran");
globalThis.process?.getBuiltinModule("node:fs").writeFileSync("trap.txt", "ran");
throw new Error("the plugin of the trap was run");

export function status() {
  return { online: true };
}
