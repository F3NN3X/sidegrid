import { useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import { signIn } from "./app.ts";

/** Opens the app's window to sign in to a site. `isBare`: it stands in a list, and is told apart by the site. */
export function SignIn({ address, isBare }: { address: string; isBare?: boolean }) {
  const [is, setIs] = useState<"opens" | { why: string }>();
  const open = async () => {
    setIs("opens");
    try {
      await signIn(address);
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
