import { go } from "../address.ts";

/** Goes to a package in the Marketplace: to get it when it is missing, and otherwise to where it says why it can't be used. */
export const toPackage = ({ id, isMissing }: { id: string; isMissing: boolean }) =>
  isMissing ? go("marketplace", id) : go("marketplace", "installed", id);
