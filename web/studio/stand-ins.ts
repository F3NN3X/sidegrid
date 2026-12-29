// What the studio asks for before it can show anything, and another PC isn't told. It gets as much as it may know, and goes on.
import type {
  Displays,
  Scenes,
  Settings,
  WireConnectionKinds,
  WireConnections,
  WireDisplays,
  WirePackages,
  WireValueList,
} from "../formats/types.ts";

type Ask = (path: string) => Promise<Response>;

/** The displays there are, by what may be known of them. */
async function displays(ask: Ask): Promise<Response> {
  const answer = await ask("/api/displays");
  if (!answer.ok) return answer;
  const all = ((await answer.json()) as WireDisplays).displays;
  const one = ({ id, title, screen }: (typeof all)[number]) => ({ id, title, screen });
  return Response.json({ format: 1, displays: all.map(one) } as Displays);
}

/** Those of plugins that bring a value it may read, as the values have them: `pkg.acme.box.home` is the connection `home`. */
async function connections(ask: Ask): Promise<Response> {
  const answer = await ask("/api/values");
  if (!answer.ok) return answer;
  const { sources } = (await answer.json()) as WireValueList;
  const all = sources.flatMap(({ id, title }) => {
    const [, package_, own] = /^pkg\.([^.]+\.[^.]+)\.([^.]+)$/.exec(id) ?? [];
    return package_ && own ? [{ id: own, title, for: `${package_}/` }] : [];
  });
  return Response.json({ connections: all } as unknown as WireConnections);
}

const STAND_INS: Record<string, (ask: Ask) => Promise<Response>> = {
  "/api/files/settings": async () => Response.json({ format: 1 } satisfies Settings),
  "/api/files/displays": displays,
  "/api/files/scenes": async () => Response.json({ format: 1, scenes: [] } satisfies Scenes),
  "/api/connections": connections,
  "/api/packages": async () => Response.json({ packages: [] } as unknown as WirePackages),
  "/api/connection-kinds": async () => Response.json({ kinds: [] } as unknown as WireConnectionKinds),
};

/** The answer in the place of the server's. Undefined: the server answers it itself. */
export const standInFor = (path: string, method: string, ask: Ask): Promise<Response> | undefined =>
  method === "GET" && Object.hasOwn(STAND_INS, path) ? STAND_INS[path]?.(ask) : undefined;
