import { useCallback } from "react";
import { useAround } from "../../draw/around.ts";
import { useAnswers } from "../../pick/value/now.ts";

/** The sources that read nothing without a connection. They answer all the same. */
const BY_CONNECTION = ["steam", "calendar"];

/** Whether what gives a value is set up and answers. */
export function useIsRead(): (value: string) => boolean {
  const { known, sources, places } = useAround() ?? {};
  const answers = useAnswers();
  return useCallback(
    (value) => {
      const of = known?.find(({ id }) => id === value)?.source;
      const reader = sources?.find(({ id }) => id === of)?.reader;
      if (of === undefined || answers(reader) === false) return false;
      return !BY_CONNECTION.includes(of) || places?.some((one) => one.of === of) === true;
    },
    [known, sources, places, answers],
  );
}
