globalThis.std?.open("trap.txt", "w")?.puts("ran");
globalThis.process?.getBuiltinModule("node:fs").writeFileSync("trap.txt", "ran");
throw new Error("the effect of the trap was run");

export default () => {};
