import { useCallback, useState } from "react";
import { messageOf } from "./library";

/** For a part of the page that does one thing at a time: whether it is at it, and what went wrong with the last one. */
export function useAttempt() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const attempt = useCallback(async (work: () => Promise<void>): Promise<void> => {
    setBusy(true);
    setError(null);
    await work().catch((e) => setError(messageOf(e)));
    setBusy(false);
  }, []);
  return { busy, error, attempt };
}
