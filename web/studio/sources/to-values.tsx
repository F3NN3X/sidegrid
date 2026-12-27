import { Button } from "../../ui/button.tsx";
import { go } from "../frame/address.ts";
import { valuesIn } from "./cards.ts";

/** Leads to the values of one source. */
export const ToValues = ({ of, count }: { of: string; count: number }) =>
  count > 0 && (
    <Button icon="list" onClick={() => go("sources", "values", of)}>
      {`Show its ${valuesIn(count)}`}
    </Button>
  );
