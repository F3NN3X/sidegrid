/** What the changelog says of this version and all that came after `from`. The newest is at the top of it. */
export function newsSince(changelog: string, from: string): string {
  const parts = changelog.replaceAll("\r\n", "\n").split(/^(?=## )/m);
  const versions = parts.filter((part) => part.startsWith("## "));
  const at = versions.findIndex((part) => part.slice(3).split(/[\s,]/)[0] === from);
  return versions.slice(0, at > 0 ? at : 1).join("");
}
