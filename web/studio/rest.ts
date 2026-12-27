// The app says that this window lies wholly under others, or is seen again (desktop/src/engine.rs).
import { rest } from "../engine/rest.ts";

window.addEventListener("sidegrid-rest", (event) => rest((event as CustomEvent<boolean>).detail));
// Whoever uses it sees it, also when the word to go on was lost.
for (const used of ["pointermove", "pointerdown", "keydown", "focus"])
  window.addEventListener(used, () => rest(false), { capture: true, passive: true });
