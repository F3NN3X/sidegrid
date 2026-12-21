/** What an object has under a name itself. A name from a file or a value can be "constructor", which every object answers to. */
export const own = <T>(all: Readonly<Record<string, T>> | undefined | null, name: string): T | undefined =>
  all && Object.hasOwn(all, name) ? all[name] : undefined;
