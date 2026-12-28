import { type ReactNode, useMemo } from "react";
import { Offered, useValues } from "../../pick/value/now.ts";

/** What a rule can ask for: all but what a display does itself, such as its page. The server takes no rule about that. */
export const NotOfDisplay = ({ children }: { children: ReactNode }) => <Without front="screen.">{children}</Without>;

/** What an alert can ask for: each screen has countdowns of its own, and an alert is of none. */
export const NotOfScreen = ({ children }: { children: ReactNode }) => <Without front="countdown.">{children}</Without>;

function Without({ front, children }: { front: string; children: ReactNode }) {
  const all = useValues();
  const offered = useMemo(() => all.filter(({ id }) => !id.startsWith(front)), [all, front]);
  return <Offered value={offered}>{children}</Offered>;
}
