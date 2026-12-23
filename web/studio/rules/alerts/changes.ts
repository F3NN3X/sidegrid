// What can be done with the alerts. Each finds its alert by id, also when somebody else changed the others. Pure.
import type { Alert, AlertLook, AlertPage, Alerts, NoticeFilter, QuietHours } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";
import { orNone, put } from "../../files/fields.ts";
import { idFor } from "../../files/names.ts";

/** As many as the file can have. */
export const MOST_ALERTS = 300;
/** What there is before the first one is made. */
export const NONE: Alerts = { format: 1, alerts: [] };

/** A change to one alert. Undefined from it: there is nothing left to change. */
export type OnAlert = (alert: Alert) => Alert | undefined;

/** At the end, with an id of its own. */
export const addAlert =
  (alert: Omit<Alert, "id">): Change<Alerts> =>
  (doc) => {
    if (doc.alerts.length >= MOST_ALERTS) return undefined;
    const id = idFor(alert.title, new Set(doc.alerts.map((one) => one.id)), "alert");
    return { ...doc, alerts: [...doc.alerts, { ...alert, id }] };
  };

export const onAlert =
  (id: string, change: OnAlert): Change<Alerts> =>
  (doc) => {
    const at = doc.alerts.findIndex((one) => one.id === id);
    const next = doc.alerts[at] && change(doc.alerts[at]);
    return next && { ...doc, alerts: doc.alerts.with(at, next) };
  };

export const removeAlert =
  (id: string): Change<Alerts> =>
  (doc) =>
    doc.alerts.some((one) => one.id === id) ? { ...doc, alerts: doc.alerts.filter((one) => one.id !== id) } : undefined;

/** Of one alert, or the usual one of all. */
export const setLook =
  <K extends keyof AlertLook>(key: K, value: AlertLook[K]) =>
  <T extends { look?: AlertLook }>(of: T): T =>
    put(of, "look", orNone(put(of.look ?? {}, key, value)) as T["look"]);

/** An alert for a notification always has a filter, also when nothing is in it: any that is allowed. */
export const setNotice =
  <K extends keyof NoticeFilter>(key: K, value: NoticeFilter[K]): OnAlert =>
  (alert) =>
    alert.notice && { ...alert, notice: put(alert.notice, key, value) };

export const setQuiet =
  (quiet: QuietHours | undefined): Change<Alerts> =>
  (doc) =>
    put(doc, "quiet", quiet);

/** Only these. None at all: on every screen again. */
export const setScreens =
  (names: readonly string[]): OnAlert =>
  (alert) =>
    put(alert, "screens", names.length > 0 ? (names as Alert["screens"]) : undefined);

export const setCards =
  (cards: "auto" | readonly string[] | undefined): OnAlert =>
  (alert) =>
    put(alert, "highlight", cards?.length ? (cards as Alert["highlight"]) : undefined);

/** Another page keeps whether it goes back. */
export const setPage =
  (to: Pick<AlertPage, "page" | "screen"> | undefined): OnAlert =>
  (alert) => {
    if (!to) return put(alert, "go", undefined);
    const { page, screen } = to;
    // Whoever is taken somewhere is brought back, unless somebody says otherwise.
    const { back = alert.go ? undefined : true } = alert.go ?? {};
    return {
      ...alert,
      go: { page, ...(screen !== undefined && { screen }), ...(back !== undefined && { back }) } as AlertPage,
    };
  };

export const setBack =
  (back: boolean): OnAlert =>
  (alert) =>
    alert.go && { ...alert, go: put(alert.go, "back", back || undefined) };

const isSame = (a: string) => (b: string) => a.toLowerCase() === b.toLowerCase();
export const without = (names: readonly string[], name: string) => names.filter((one) => !isSame(name)(one));
export const has = (names: readonly string[] = [], name: string) => names.some(isSame(name));

/** Whether an alert is for this program. With `apps` only those are, and else all but those it is without. */
export const isFor = ({ apps = [], without: never }: NoticeFilter, name: string) =>
  !has(never, name) && (apps.length === 0 || has(apps, name));

/** Whether it is for all that are allowed, those of later too. */
export const isForAny = ({ apps = [] }: NoticeFilter) => apps.length === 0;

/** Whether nobody said yet which programs a new alert is for. Only there: in the file an empty list is any that is allowed. */
export const isUnsaid = ({ apps }: NoticeFilter) => apps?.length === 0;

/** `isNew`: it isn't saved yet, so the first program there is becomes its own. */
export const setFor =
  (name: string, isOn: boolean, isNew = false): OnAlert =>
  (alert) => {
    const { apps = [], without: never = [] } = alert.notice ?? {};
    if (isNew && alert.notice && isUnsaid(alert.notice)) return isOn ? setNotice("apps", [name])(alert) : alert;
    if (!alert.notice || isFor(alert.notice, name) === isOn) return alert;
    // Its filter as it would be, and nothing in the file for a list with nothing in it.
    const listed = apps.length > 0;
    const nextApps = !listed || (isOn && has(apps, name)) ? apps : isOn ? [...apps, name] : without(apps, name);
    const nextNever = isOn ? without(never, name) : listed ? never : [...never, name];
    const next = put(alert.notice, "apps", nextApps.length > 0 ? nextApps : undefined);
    return { ...alert, notice: put(next, "without", nextNever.length > 0 ? nextNever : undefined) };
  };

/** For any that is allowed, or only for these. Of a new alert none is chosen then. */
export const setForAny =
  (isAny: boolean, allowed: readonly string[], isNew = false): OnAlert =>
  (alert) => {
    const { notice } = alert;
    if (!notice || (isForAny(notice) && !(isNew && isUnsaid(notice))) === isAny) return alert;
    const its = isAny ? undefined : isNew ? [] : allowed.filter((name) => isFor(notice, name));
    // With none left it would be any again.
    if (its?.length === 0 && !isNew) return alert;
    return { ...alert, notice: put(put(notice, "without", undefined), "apps", its) };
  };

/** The alerts that show this program too once it is allowed, as they show any. */
export const showingAny = (alerts: readonly Alert[], name: string) =>
  alerts.filter(({ notice }) => notice && isForAny(notice) && !has(notice.without, name));
