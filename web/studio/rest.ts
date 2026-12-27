// The app says that this window lies wholly under others, or is seen again (desktop/src/engine.rs).
import { rest } from "../engine/rest.ts";

window.addEventListener("sidegrid-rest", (event) => rest((event as CustomEvent<boolean>).detail));
