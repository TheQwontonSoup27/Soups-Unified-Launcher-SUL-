import { useState, type FormEvent } from "react";
import { Dialog } from "../components/Dialog";
import { StatusBadge } from "../components/StatusBadge";
import { useAttempt } from "../lib/attempt";
import { ADULT } from "../lib/kinds";
import type { OnlineController, OnlineView } from "../lib/online";

/** The key for SteamGridDB, from where the fan art comes. `view` is null while SUL has not said yet whether it has one. */
export function FanArtPanel({ online, view }: { online: OnlineController; view: OnlineView | null }) {
  const { busy, error, attempt } = useAttempt();
  const [key, setKey] = useState("");
  const [leaving, setLeaving] = useState(false);

  const save = (e: FormEvent) => {
    e.preventDefault();
    void attempt(async () => {
      await online.saveFanKey(key);
      setKey("");
    });
  };
  const remove = () => {
    setLeaving(false);
    void attempt(online.removeFanKey);
  };

  const wrong = error !== null && (
    <p className="matrix-error" role="alert">
      {error}
    </p>
  );

  return (
    <section className="card online">
      <h3>
        Fan art <StatusBadge status="experimental" />
      </h3>
      <p>With a key for SteamGridDB, “Change the picture” in the details of a game shows the pictures that people made for it, too: square ones first, as on the cards of your library.</p>
      <p className="muted">
        SUL sends the number that the game has in Steam, or its name, and only when you open that window. Games marked {ADULT} stay out of this, too, when you leave them out above.
      </p>

      {view?.fan_key && (
        <>
          <p>SUL has your key for SteamGridDB. Windows keeps it where it keeps passwords: in the Credential Manager.</p>
          <div className="row">
            <button type="button" className="btn btn-ghost" disabled={busy} onClick={() => setLeaving(true)}>
              Remove the key
            </button>
          </div>
          {wrong}
        </>
      )}

      {view !== null && !view.fan_key && view.problem === null && (
        <>
          <h4>Get a key</h4>
          <p>SteamGridDB wants a key from everyone who asks. It is free, and your Steam account is enough:</p>
          <ol>
            <li>In your browser, open steamgriddb.com, press “Login” at the top right, and sign in with Steam. You type your password only on Steam’s own page.</li>
            <li>Open steamgriddb.com/profile/preferences/api: it is in the menu behind your picture, under “Preferences”, “API”.</li>
            <li>Press “Generate API Key” there, and copy the key into this field.</li>
          </ol>
          <form className="row" aria-label="Your key for SteamGridDB" onSubmit={save}>
            <label className="field">
              API key
              <input type="password" value={key} spellCheck={false} autoComplete="off" onChange={(e) => setKey(e.target.value)} />
            </label>
            <button type="submit" className="btn" disabled={busy || key.trim() === ""}>
              {busy ? "Asking SteamGridDB…" : "Save the key"}
            </button>
          </form>
          {wrong}
          <p className="muted">The key is like a password: type it only here, and send it to nobody. SUL gives it only to SteamGridDB.</p>
        </>
      )}

      {leaving && (
        <Dialog
          title="Remove the key for SteamGridDB?"
          onClose={() => setLeaving(false)}
          actions={
            <>
              <button type="button" className="btn btn-ghost" onClick={() => setLeaving(false)}>
                Cancel
              </button>
              <button type="button" className="btn" onClick={remove}>
                Remove
              </button>
            </>
          }
        >
          <p>The pictures that your games have stay. SUL asks for no fan art any more, and forgets which games you chose there. At SteamGridDB the key still exists: you can delete it where you made it.</p>
        </Dialog>
      )}
    </section>
  );
}
