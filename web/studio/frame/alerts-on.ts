// How many alerts hold now that nobody has seen. The server says it on the connection the window has anyway: nothing asks again and again.
import { useEffect, useState } from "react";
import { theLive } from "../live.ts";
import { useDisplays } from "./displays.ts";

export function useAlertsOn(): number {
  const [count, setCount] = useState(0);
  useEffect(() => theLive().listen("alerts", (_, rows) => setCount(Array.isArray(rows) ? rows.length : 0)), []);
  // While the server doesn't answer, nobody knows. Once it is there again, it says all of it anew.
  return useDisplays() === "gone" ? 0 : count;
}
