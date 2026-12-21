declare module "virtual:icons" {
  /** The shapes of each icon by its name: a tag, and its attributes. */
  const icons: Record<string, [tag: string, attributes: Record<string, string>][]>;
  export default icons;
}
