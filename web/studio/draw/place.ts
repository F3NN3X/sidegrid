/** The source that this one is a place of: "weather" for "weather.oslo". Undefined for a source by itself and for a connection of a plugin. */
export const withPlaces = (source: string): string | undefined =>
  source.includes(".") && !source.startsWith("pkg.") ? source.split(".")[0] : undefined;
