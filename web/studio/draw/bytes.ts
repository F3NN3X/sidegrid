import { useEffect, useState } from "react";

/** The bytes, with an address in this page for them. Undefined: not there yet. None: there is nothing to show. */
export function useBytes(read: ((stop: AbortSignal) => Promise<Blob | undefined>) | undefined, of: string) {
  const [got, setGot] = useState<{ url: string } | null>();
  // biome-ignore lint/correctness/useExhaustiveDependencies: `of` says what is read.
  useEffect(() => {
    setGot(undefined);
    if (!read) return;
    const stop = new AbortController();
    let made: string | undefined;
    read(stop.signal)
      .catch(() => undefined)
      .then((bytes) => {
        if (stop.signal.aborted) return;
        made = bytes && URL.createObjectURL(bytes);
        setGot(made ? { url: made } : null);
      });
    return () => {
      stop.abort();
      if (made) URL.revokeObjectURL(made);
    };
  }, [of]);
  return got;
}
