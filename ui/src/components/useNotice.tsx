import { useState, type ReactNode } from "react";
import { messageOf } from "../lib/library";

/** One line that says how the last thing went that was asked for. `tell` waits for it, and then says `done`, or why it failed. */
export function useNotice(): [notice: ReactNode, tell: (asked: Promise<void>, done: string) => void] {
  const [said, setSaid] = useState<{ wrong: boolean; text: string } | null>(null);
  const tell = (asked: Promise<void>, done: string) =>
    void asked.then(
      () => setSaid({ wrong: false, text: done }),
      (e) => setSaid({ wrong: true, text: messageOf(e) }),
    );
  const notice = said && (
    <p className={said.wrong ? "matrix-error" : undefined} role={said.wrong ? "alert" : "status"}>
      {said.text}
    </p>
  );
  return [notice, tell];
}
