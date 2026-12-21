// The studio's way to the server. The app gives this page a token each time it is loaded, and a new one when the server was started
// again. It is only in the page's memory.
let token: string | null = null;
const waiting = new Set<() => void>();

window.addEventListener("sidegrid-token", (event) => {
  token = (event as CustomEvent<string>).detail;
  for (const call of waiting) call();
});

/** Calls this when the server is there for this page: now or soon, and again after it was gone. */
export function onServer(call: () => void): () => void {
  waiting.add(call);
  if (token) call();
  return () => waiting.delete(call);
}

/** Asks the server, as the app. */
export function ask(path: string, options: RequestInit = {}): Promise<Response> {
  const headers = new Headers(options.headers);
  headers.set("Authorization", `Bearer ${token ?? ""}`);
  return fetch(path, { ...options, headers });
}
