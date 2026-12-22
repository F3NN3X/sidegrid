import { Button } from "../../ui/button.tsx";
import { openFirstStart } from "../frame/app.ts";
import { Part } from "./part.tsx";
import type { Row } from "./rows.ts";

export const FirstStart = ({ row }: { row: Row }) => (
  <Part row={row}>
    <Button onClick={openFirstStart}>Go through it again</Button>
  </Part>
);
