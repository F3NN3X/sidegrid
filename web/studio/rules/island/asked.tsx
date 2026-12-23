import { type ReactNode, useMemo } from "react";
import { Offered, useValues } from "../../pick/value/now.ts";

/** What a rule can ask for: all but what a display does itself, such as its page. The server takes no rule about that. */
export function NotOfDisplay({ children }: { children: ReactNode }) {
  const all = useValues();
  const offered = useMemo(() => all.filter(({ id }) => !id.startsWith("screen.")), [all]);
  return <Offered value={offered}>{children}</Offered>;
}
