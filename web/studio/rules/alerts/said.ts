import { useCallback, useMemo } from "react";
import { wordsOf } from "../../../engine/over/words.ts";
import { Known } from "../../../engine/values/known.ts";
import type { Look } from "../../../engine/values/readers.ts";
import type { Info } from "../../../engine/values/reading.ts";
import type { Alert, WireText } from "../../../formats/types.ts";
import { useAround } from "../../draw/around.ts";
import { useFormAround, useRead } from "../../form/around.tsx";
import { namesIn } from "../../pick/braces.ts";
import { meantOf } from "./asks.ts";

/** What a text of the server's says, as people read it. */
export function useWords(): (text: WireText) => string {
  const { known, units } = useAround() ?? {};
  return useMemo(() => {
    const infos = new Known(new Map(known?.map((one) => [one.id, one as Info])), []);
    return (text) => (units ? wordsOf(text, infos, units, Date.now()) : "");
  }, [known, units]);
}

/** What can stand in the text of an alert beside the values there are. */
export const OWN_WORDS = ["alert.value", "alert.title"];
export const NOTICE_WORDS = ["notice.app", "notice.title", "notice.text"];

/** What it would say now. Of a notification it is a made-up one: none is read for this. */
export function useExample(alert: Alert): WireText {
  const { names } = useFormAround();
  const { title, text = title, when, notice } = alert;
  const read = useCallback(
    (look: Look): WireText => {
      const get = (name: string) => names.get(name, look);
      const value = meantOf({ when }, get);
      const own: Record<string, string> = {
        "alert.title": title,
        "alert.value": value === undefined ? "" : `{${value}}`,
        "notice.app": notice?.apps?.[0] ?? "Mail",
        "notice.title": "A title",
        "notice.text": "and what it says",
      };
      const template = text.replace(/\{([\w.]+)(:[^{}]*)?\}/g, (all, name: string, how = "") =>
        Object.hasOwn(own, name) ? (own[name] as string).replace("}", `${how}}`) : all,
      );
      const values = [...new Set(namesIn(template) ?? [])].map((name) => ({ name, value: get(name) ?? null }));
      return { template, values } as WireText;
    },
    [names, title, text, when, notice],
  );
  return useRead(read);
}
