// What the actions of a file come to on one card: each done after the other, with its names filled in. The first that fails ends the rest.
import type { Action, Actions } from "../../formats/types";
import type { To } from "../over/wide";
import { own } from "../own";
import type { Scope } from "../scope";
import type { Search, Went } from "../source";
import { pieces } from "../values/names";
import { isPersonal } from "../values/personal";
import type { Deed } from "./key";
import { rememberIn } from "./late";
import { plain } from "./plain";

export const DONE: Went = { isDone: true };
const not = (why: string): Went => ({ isDone: false, why });

type Word = string | number | boolean;
type Kind = "text" | "number" | "bool";
const [START_GAME, RUN_SCENE] = ["games.start", "scenes.run"];
/** It is sent to nobody: the page opens its search. Only a widget that is made for Spotify can name it (`is_bound` in foreign.rs). */
const SEARCH = "spotify.search";
/** The server holds these to the card they come from (`is_ours_only` in sidegrid-formats), and all of Twitch, Discord and Streamer.bot. */
const OF_CARD = [START_GAME, RUN_SCENE, "scenes.stop", "scenes.back"];
/** What acts before the audience of the user's channel (`is_for_audience` there): not even our own widgets do on the screen of a package. */
const isForAudience = (name: string) => name.startsWith("twitch.") || name.startsWith("streamerbot.");
const isOfCard = (name: string) => OF_CARD.includes(name) || isForAudience(name) || isPersonal(name);
/** What makes something of its own each time, or can. */
const STARTS = [START_GAME, "programs.start", RUN_SCENE, "twitch.clip", "twitch.marker", "streamerbot.run"];
/** The longest text a widget remembers or sends, as template.schema.json has it: one made of itself would be longer with every touch. */
const LONGEST = 400;

/** A word with its names filled in. One that is a whole name brings that value as it is. Undefined: nobody knows it now. */
export function fill(word: Word, scope: Scope): Word | undefined {
  if (typeof word !== "string" || !word.includes("{")) return word;
  const [first, ...more] = pieces(word);
  const name = more.length === 0 && typeof first !== "string" ? first.name : undefined;
  if (name && !name.includes(":") && !name.includes(" of ")) {
    const { value } = scope.now(scope.raw(name));
    return typeof value === "string" || typeof value === "number" || typeof value === "boolean" ? value : undefined;
  }
  let text = "";
  for (const piece of [first, ...more]) {
    const said = typeof piece === "string" ? piece : inText(piece.name, scope);
    if (said === undefined) return undefined;
    text += said;
  }
  return text.slice(0, LONGEST);
}

/** A name in a longer text. One that is known to be empty is drawn as if nobody knew it, and here it is just empty. */
function inText(name: string, scope: Scope): string | undefined {
  if (!name.includes(":") && !name.includes(" of ") && scope.now(scope.raw(name)).value === "") return "";
  const { text, isWhole } = scope.now(scope.text(`{${name}}`));
  return isWhole ? text : undefined;
}

/** As the command takes it. */
function as(word: Word, kind: Kind | undefined): Word {
  if (kind === "text") return String(word);
  if (kind === "number" && typeof word === "string" && word.trim() !== "" && Number.isFinite(Number(word)))
    return Number(word);
  if (kind === "bool" && typeof word === "string") return word === "true" || word === "on";
  return word;
}

/** The actions there are: those that stand there, or that a setting or a row holds. */
function listed(given: Actions | Action[] | undefined, scope: Scope): Action[] {
  const found = typeof given === "string" ? scope.now(scope.raw(given)).value : given;
  const all = found === undefined || found === null ? [] : [found].flat();
  return all
    .filter((one): one is Action => one !== null && typeof one === "object")
    .map((one) => ("remember" in one ? { remember: settled(one.remember, scope) } : one));
}

/** What a script says there now: it can say something else before this is done, and that isn't what was touched. */
const settled = (words: Record<string, Word>, scope: Scope): Record<string, Word> =>
  Object.fromEntries(
    Object.entries(words).map(([id, word]) => [id, typeof word === "string" ? scope.said(word) : word]),
  );

/**
 * A command with what it needs to know as that is now, ready to be sent. `value`: what an element that was moved adds, when the command
 * takes one.
 */
export function ready(
  command: string,
  given: Record<string, Word> | undefined,
  scope: Scope,
  { isSure, value }: { isSure?: boolean; value?: number | boolean } = {},
): () => Promise<Went> {
  const not = (why: string) => async (): Promise<Went> => ({ isDone: false, why });
  const name = scope.command(command);
  if (name === undefined) return not("Select one connection for this action.");
  if (isForAudience(name) && scope.isForeign) return not("Make a copy of this screen to use this button.");
  const known = scope.about(name);
  const kinds = known?.with;
  const all: Record<string, Word> = {};
  for (const [key, word] of Object.entries(given ?? {})) {
    const filled = fill(word, scope);
    if (filled === undefined) return not("Required data unavailable. Check Data sources.");
    all[key] = as(filled, kinds && own(kinds, key));
  }
  if (value !== undefined && (!known || (kinds && own(kinds, "value"))))
    all.value = valued(value, kinds && own(kinds, "value"));
  const card = isOfCard(name) ? scope.card.id : undefined;
  const hasAny = Object.keys(all).length > 0;
  return () =>
    scope.source.run({
      do: name,
      ...(hasAny && { with: all }),
      ...(card && { card }),
      ...(isSure && { confirmed: true }),
    });
}

export const send = (...given: Parameters<typeof ready>): Promise<Went> => ready(...given)();

const valued = (value: number | boolean, kind: Kind | undefined): Word => {
  if (kind === "text" && typeof value === "boolean") return value ? "on" : "off";
  return kind === "number" ? Number(value) : as(value, kind);
};

/** The names a command is given, such as the program or the scene it is for, as they are now. */
const meant = ({ with: given }: { with?: Record<string, Word> }, scope: Scope) =>
  Object.entries(given ?? {}).flatMap(([key, word]) => {
    if (typeof word !== "string" || pieces(word).length !== 1 || !word.startsWith("{")) return [];
    const now = fill(word, scope);
    return now === undefined || typeof now === "string" ? [[key, now]] : [];
  });

/** What is asked before the second touch, with what this one gives in it, as it is sent. A part that comes out empty is left out. */
const askedOf = (ask: string, given: Record<string, Word> | undefined, scope: Scope) =>
  ask
    .split(" · ")
    .map((part) =>
      part.replace(/\{([\w-]+)\}/g, (_, key) => plain(String(fill(own(given ?? {}, key) ?? "", scope) ?? ""))),
    )
    .filter((part) => part.trim() !== "")
    .join(" · ");

/** Those of each command. From where the widget remembers something they can be others, and that is meant. */
function meantBy(all: readonly Action[], scope: Scope): string {
  const own = all.findIndex((one) => "remember" in one);
  const before = own < 0 ? all : all.slice(0, own);
  return JSON.stringify(before.map((one) => ("do" in one ? meant(one, scope) : [])));
}

/** The page or screen that was asked for last, and the page that was there when it was touched. */
interface Way {
  from: string;
  to?: To;
}

/** Opens the search. It is loaded for the first touch, as most displays never have one. */
async function search(searches: Search, scope: Scope): Promise<Went> {
  const { opened } = scope;
  const { closed } = opened;
  try {
    const View = await searches.panel();
    if (opened.closed === closed) opened.show({ searches, scope, View });
    return DONE;
  } catch {
    // Such as after an update, when the server has other files by now.
    return not("Search didn't load. Reload this display.");
  }
}

async function step(
  action: Action,
  scope: Scope,
  isSure: boolean,
  isOnly: boolean,
  way: Way,
  title?: string,
): Promise<Went> {
  const { source } = scope;
  if ("remember" in action) {
    const remember = (words: Record<string, Word>) =>
      Object.entries(words).every(([id, word]) => {
        const now = fill(word, scope);
        if (now !== undefined) scope.remember(id, now);
        return now !== undefined;
      });
    return rememberIn({ words: action.remember, scope, remember }, isOnly)
      ? DONE
      : not("Required data unavailable. Check Data sources.");
  }
  if ("keys" in action) {
    scope.opened.show({ keys: action.keys, scope, title });
    return DONE;
  }
  if ("full" in action) {
    if (way.to && !(await scope.wide.comes(way.to))) return not("The page took too long to open. Try again.");
    return scope.wide.turn(scope.card.id, action.full, way.from);
  }
  if ("do" in action && scope.command(action.do) === SEARCH) {
    if (!source.search) return not("Search works on a display.");
    return search(source.search, scope);
  }
  if ("do" in action) return send(action.do, action.with, scope, { isSure });
  const to = fill("page" in action ? action.page : action.screen, scope);
  if (typeof to !== "string" || to === "") return not("Destination unavailable. Check the action in Studio.");
  way.to = "page" in action ? { ...way.to, page: to } : { screen: to };
  return source.touch({ [Object.keys(action)[0]]: to, key: true });
}

/**
 * What these come to. Undefined: nothing, so there is nothing to touch. `title`: that of what is touched, for what it opens. `touched`: what
 * its commands were for when it was touched, if that isn't now. `begun`: where those before these went, when they are the rest of a touch.
 */
export function deedOf(
  given: Actions | Action[] | undefined,
  scope: Scope,
  title?: string,
  touched?: string,
  begun?: Way,
): Deed | undefined {
  const all = listed(given, scope);
  if (all.length === 0) return undefined;
  const commands = all.flatMap((one) => ("do" in one ? [one] : []));
  const abouts = commands.map((one) => scope.about(scope.command(one.do)));
  const asks = abouts.map((about) => about?.confirm);
  const needs = asks.includes("hold") ? "hold" : asks.includes("twice") ? "twice" : undefined;
  const was = touched ?? meantBy(all, scope);
  const sure = commands.flatMap((one, i) => (abouts[i]?.confirm ? [{ one, about: abouts[i] }] : []));
  // Of several each is named: the second touch, or the hold, is for all of them.
  const asked = sure.flatMap(({ one, about }) => {
    if (about.ask) return [askedOf(about.ask, one.with, scope)];
    return sure.length > 1 ? [`${about.title}?`] : [];
  });
  // What is in a scene only the server knows, and it says so when a scene comes that wasn't asked about yet.
  const isAsked = (one: Action, i: number) =>
    !("do" in one && scope.command(one.do) === RUN_SCENE) || (i === 0 && begun !== undefined);
  const deed: Deed = {
    needs,
    ask: (needs === "twice" || sure.length > 1) && asked.length > 0 ? asked.join("\n") : undefined,
    tells: abouts.find((about) => about?.tells)?.tells,
    of: JSON.stringify(all),
    isSent: commands.some((one) => scope.command(one.do) !== SEARCH),
    isOnce: commands.some((one) => STARTS.includes(scope.command(one.do) ?? "")),
    run: async (isSure) => {
      // While the finger was there, or before the second touch, the card can have gone on to another program. Asked only once: what one
      // of these does can change what the next is given.
      if (meantBy(all, scope) !== was) return not("Target changed. Check it before retrying.");
      const way: Way = begun ?? { from: all.some((one) => "full" in one) ? scope.wide.of : "" };
      for (const [i, one] of all.entries()) {
        const now = i === 0 ? was : meantBy(all.slice(i), scope);
        const went = await step(one, scope, isSure && isAsked(one, i), all.length === 1, way, title);
        if (went.isDone) continue;
        // Those before it were done, and aren't done a second time.
        if (went.asks)
          return {
            ...went,
            again: (isSure) => (deedOf(all.slice(i), scope, title, now, way) as Deed).run(isSure),
          };
        return i < all.length - 1 && went.why ? { ...went, why: `${went.why} Remaining actions skipped.` } : went;
      }
      return DONE;
    },
  };
  const [only] = commands;
  if (all.length === 1 && only?.do === "deck.press" && !needs) {
    const [deck, key] = ["deck", "key"].map((name) => fill(only.with?.[name] ?? "", scope));
    if (deck !== undefined && key !== undefined) {
      const { run, connection } = scope.source;
      deed.deck = { deck: String(deck), key: String(key), send: run, connection: connection() };
    }
  }
  return deed;
}
