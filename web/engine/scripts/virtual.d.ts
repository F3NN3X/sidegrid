declare module "virtual:shapes" {
  /** The rules of the format by name: see shape.ts. */
  const shapes: Record<string, import("./shape").Shape>;
  export default shapes;
}
