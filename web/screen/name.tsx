// The display's own name, large and over everything, for whoever wants to know which one it is. Nothing under it hears of it: a touch goes through.
import { useEffect, useState } from "react";
import "./name.css";

/** Milliseconds that it is there. */
const STAYS = 4000;

/** `named`: another object each time somebody asks. */
export function Name({ named }: { named: { title: string } | undefined }) {
  const [over, setOver] = useState<typeof named>();
  useEffect(() => {
    if (!named) return;
    const timer = setTimeout(() => setOver(named), STAYS);
    return () => clearTimeout(timer);
  }, [named]);
  if (!named || over === named) return null;
  return (
    <div className="name" role="status">
      {named.title}
    </div>
  );
}
