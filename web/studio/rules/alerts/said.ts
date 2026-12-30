import { useCallback, useMemo } from "react";
import { wordsOf } from "../../../engine/over/words.ts";
import { Known } from "../../../engine/values/known.ts";
import type { Names } from "../../../engine/values/names.ts";
import type { Look } from "../../../engine/values/readers.ts";
import type { Info } from "../../../engine/values/reading.ts";
import type { Alert, WireText, WireValue } from "../../../formats/types.ts";
import { useAround } from "../../draw/around.ts";
import { useFormAround, useRead } from "../../form/around.tsx";
import { namesIn } from "../../pick/braces.ts";
import { type Called, sayOf } from "./cause.ts";

/** What a text of the server's says, as people read it. `at`: when it was said, where that isn't now. */
export function useWords(): (text: WireText, at?: number) => string {
  const { known, units } = useAround() ?? {};
  return useMemo(() => {
    const infos = new Known(new Map(known?.map((one) => [one.id, one as Info])), []);
    return (text, at) => (units ? wordsOf(text, infos, units, Date.now(), at) : "");
  }, [known, units]);
}

/** What can stand in the text of an alert beside the values there are. */
export const OWN_WORDS = ["alert.value", "alert.cause", "alert.title"];
export const NOTICE_WORDS = ["notice.app", "notice.title", "notice.text"];

/** What people call a value now. One in a list has the name of its row where there is little room, as the server has it. */
function calledNow(names: Names, name: string, look: Look): Called {
  const { label } = names.called(name, look);
  const { given, short, icon, unit } = names.info(name) as Partial<WireValue>;
  if (names.isLive(name)) return { label, short: given === undefined ? short : undefined, icon, unit };
  const [list, key] = [name.split(".").slice(0, -2).join("."), name.split(".").at(-2)];
  const row = names.get(`${list}.${key}.name`, look);
  return {
    label,
    short: typeof row === "string" && row !== "" ? row : undefined,
    icon: icon ?? names.info(list).icon,
    unit,
  };
}

export interface Example {
  /** Under its title. */
  text: WireText;
  /** Where its title isn't: on the island. */
  brief: WireText;
  icon?: string;
}

/** What it would say now, as the server says it. Of a notification it is a made-up one: none is read for this. */
export function useExample(alert: Alert): Example {
  const { names } = useFormAround();
  const { title, text, when, notice } = alert;
  const read = useCallback(
    (look: Look): Example => {
      const get = (name: string) => names.get(name, look);
      const filled = (template: string) => {
        const read = namesIn(template) ?? [];
        // What is left of one is told from what it goes to.
        const tops = read.map((name) => names.info(name).max).filter((max) => typeof max === "string");
        const values = [...new Set([...read, ...tops])].map((name) => ({ name, value: get(name) ?? null }));
        return { template, values } as WireText;
      };
      const all = (said: string) => ({ text: filled(said), brief: filled(said) });
      if (when !== undefined) {
        try {
          const said = sayOf({ title, text, when }, get, (name) => calledNow(names, name, look));
          return { text: filled(said.text), brief: filled(said.brief), icon: said.icon };
        } catch {
          // Of a newer version, in a form that can't be looked through.
          return all(text ?? title);
        }
      }
      const app = notice?.apps?.[0] ?? "Mail";
      const own: Record<string, string> = {
        ...{ "alert.title": title, "alert.value": "", "alert.cause": "" },
        ...{ "notice.app": app, "notice.title": "A title", "notice.text": "and what it says" },
      };
      const usual = notice ? "{notice.app}: {notice.title}" : title;
      return all((text ?? usual).replace(/\{([\w.]+)(?::[^{}]*)?\}/g, (one, name: string) => own[name] ?? one));
    },
    [names, title, text, when, notice],
  );
  return useRead(read);
}
