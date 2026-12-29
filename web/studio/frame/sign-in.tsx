import { useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import { signIn } from "./app.ts";

interface Props {
  address: string;
  /** It stands in a list, and is told apart by the site. */
  isBare?: boolean;
  /** What the site is told that it is on, as on the card that this is for. */
  client?: { sees?: string; agent?: string };
}

/** Opens the app's window to sign in to a site. */
export function SignIn({ address, isBare, client }: Props) {
  const [is, setIs] = useState<"opens" | { why: string }>();
  const open = async () => {
    setIs("opens");
    try {
      await signIn(address, client);
      setIs(undefined);
    } catch (why) {
      setIs({ why: String(why) });
    }
  };
  return (
    <>
      <Button
        kind={isBare ? "bare" : undefined}
        disabled={is === "opens"}
        aria-label={isBare ? `Sign in to ${address}` : undefined}
        onClick={open}
      >
        {is === "opens" ? "Opening…" : "Sign in…"}
      </Button>
      {typeof is === "object" && <Note kind="alert">{is.why}</Note>}
    </>
  );
}
