// The one worker of a stage. Every script of a stranger runs in here, those of effects and those of widgets, each in a closed room of its
// own (guest.ts).
//
// The server sends this file with rules of its own: it may reach nobody, and nothing but it runs here.
import variant from "@jitl/quickjs-wasmfile-release-sync";
import { newQuickJSWASMModuleFromVariant, newVariant, type QuickJSWASMModule } from "quickjs-emscripten-core";
import type { OfEffects, ToEffects } from "../effects/messages";
import { Show } from "../effects/show";
import { mistakeIn } from "./guest";
import type { FromWorker, ToWorker } from "./messages";
import { Heart } from "./pulse";
import { Widgets } from "./widgets";

const post = (message: FromWorker, given: Transferable[] = []) =>
  (self as unknown as { postMessage(message: FromWorker, given: Transferable[]): void }).postMessage(message, given);

class Work {
  readonly #quickjs: QuickJSWASMModule;
  readonly #heart: Heart;
  readonly #widgets: Widgets;
  /** The effects that are drawn now. */
  #show: { of: number; is: Show } | undefined;
  heard = 1;

  constructor(quickjs: QuickJSWASMModule, isWatched: boolean) {
    this.#quickjs = quickjs;
    this.#heart = new Heart(post, isWatched, () => this.settle());
    this.#widgets = new Widgets(quickjs, this.#heart, (of, say, given) => post({ is: "said", of, say }, given));
  }

  /** Says that it has nothing to do, when that is so. Whoever is stuck before it gets here is still waited for. */
  settle() {
    if (!(this.#show?.is.isIdle ?? true) || !this.#widgets.isIdle) return;
    this.#heart.rested();
    post({ is: "asleep", heard: this.heard });
  }

  hear(message: Exclude<ToWorker, { is: "start" }>) {
    this.heard++;
    if (message.is === "behind") this.#show?.is.slower();
    else if (message.is === "look") post({ is: "looked", ...mistakeIn(this.#quickjs, message.source) });
    else if (message.is === "effects") this.#effects(message.of, message.say);
    else if (message.is === "widget") this.#widgets.hear(message.of, message.say);
    else if (this.#show?.of === message.of) this.#end();
    else this.#widgets.end(message.of);
    this.settle();
  }

  #end() {
    this.#show?.is.close();
    this.#show = undefined;
  }

  #effects(of: number, say: ToEffects) {
    if (say.is === "start") {
      this.#end();
      const given = { pulse: this.#heart.of(of), say: (say: OfEffects) => post({ is: "said", of, say }) };
      this.#show = { of, is: new Show(this.#quickjs, say, given) };
    } else if (this.#show?.of !== of) return;
    else if (say.is === "image") this.#show.is.image(say.name, say.image);
    else this.#show.is.hear(say);
  }
}

let work: Work | undefined;

async function start({ wasm, isWatched }: Extract<ToWorker, { is: "start" }>) {
  const quickjs = await newQuickJSWASMModuleFromVariant(newVariant(variant, { wasmBinary: wasm }));
  work = new Work(quickjs, isWatched);
  post({ is: "awake" });
  work.settle();
}

self.onmessage = ({ data }: MessageEvent<ToWorker>) => {
  // Nothing else is said until it is awake.
  if (data.is === "start") start(data).catch((error) => post({ is: "failed", why: String(error) }));
  else work?.hear(data);
};
