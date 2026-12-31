import { useEffect, useMemo, useState, useSyncExternalStore, type FormEvent, type ReactNode } from "react";
import { Dialog } from "../components/Dialog";
import { StatusBadge } from "../components/StatusBadge";
import { ADULT } from "../lib/kinds";
import { OnlineController, describeFound, describeLookUp } from "../lib/online";
import { FanArtPanel } from "./FanArtPanel";

/**
 * Looking games up on the internet: what is sent, the key for it, and what SUL found so far. Below that the same for the fan art and
 * for the version history, which needs no key. `online` is the app's one controller for it.
 */
export function OnlinePanel({ online }: { online?: OnlineController }) {
  const internet = useMemo(() => online ?? new OnlineController(null), [online]);
  const { view, busy, error } = useSyncExternalStore(internet.subscribe, internet.getSnapshot, internet.getSnapshot);
  const [leaving, setLeaving] = useState(false);
  const [forget, setForget] = useState(false);

  useEffect(() => void internet.poll(), [internet]);

  const ask = () => {
    setForget(false);
    setLeaving(true);
  };
  const remove = () => {
    setLeaving(false);
    void internet.removeKey(forget);
  };

  const wrong = error !== null && (
    <p className="matrix-error" role="alert">
      {error}
    </p>
  );

  return (
    <>
      <section className="card online">
        <h3>
          Looking games up online <StatusBadge status="experimental" />
        </h3>
        <p>
          SUL can ask IGDB, a large list of games on the internet, how many can play a game, what kind of game it is, and for a few sentences and pictures. It asks once for every game you have, and
          again after three months.
        </p>
        <p className="muted">
          SUL sends only the number that a game has in Steam, or its name. IGDB belongs to Twitch, and Twitch can see for which games your key asks. Nothing is sent before you give SUL a key.
        </p>
        {!internet.hasBackend && <p className="muted">Browser preview: this needs the desktop app.</p>}
        {view === null && wrong}

        {view !== null && (
          <>
            <label>
              <input type="checkbox" checked={view.adult_too} disabled={busy} onChange={(e) => void internet.adultToo(e.target.checked)} /> Also look up games marked {ADULT}
            </label>
            <p className="muted">
              Twitch can then see for which of those your key asks, too. When you switch this off, SUL forgets what it found out about them. When IGDB calls a game erotic, SUL marks it {ADULT} by itself.
              You can take the mark off in the details of the game.
            </p>
          </>
        )}

        {view?.problem && (
          <>
            <p className="matrix-error" role="alert">
              SUL cannot look for its key: {view.problem}.
            </p>
            {wrong}
          </>
        )}

        {view?.key && (
          <>
            <h4>Your key</h4>
            <p>SUL has your key. Windows keeps it where it keeps passwords: in the Credential Manager.</p>
            <p role="status">{[describeLookUp(view.progress), describeFound(view)].filter(Boolean).join(" ")}</p>
            <div className="row">
              {view.progress.state === "looking" ? (
                <button type="button" className="btn" disabled={busy} onClick={() => void internet.stop()}>
                  Stop
                </button>
              ) : (
                <button type="button" className="btn" disabled={busy} onClick={() => void internet.lookUp(true)}>
                  Look all games up again
                </button>
              )}
              <button type="button" className="btn btn-ghost" disabled={busy} onClick={ask}>
                Remove the key
              </button>
            </div>
            {wrong}
          </>
        )}

        {view !== null && !view.key && view.problem === null && (
          <NewKey busy={busy} onSave={internet.saveKey}>
            {wrong}
          </NewKey>
        )}

        {leaving && (
          <Dialog
            title="Remove the key?"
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
            <p>SUL then looks nothing up any more. At Twitch the key still exists: you can delete it where you made it.</p>
            <label>
              <input type="checkbox" checked={forget} onChange={(e) => setForget(e.target.checked)} /> Also forget what SUL found
            </label>
          </Dialog>
        )}
      </section>
      <FanArtPanel online={internet} view={view} />
      <section className="card online">
        <h3>
          Version history <StatusBadge status="experimental" />
        </h3>
        <p>“Version history” in the details of a game shows what its makers wrote about its updates on Steam. This needs no key.</p>
        <p className="muted">
          SUL asks Steam only when you open that window, and sends only the number that the game has there. To find this number for a game from elsewhere, SUL asks IGDB, with your key. Games marked {ADULT}{" "}
          stay out of this, too, when you leave them out above.
        </p>
      </section>
    </>
  );
}

/** How to get a key, step by step, and where to put it. Under the fields comes what went wrong. */
function NewKey({ busy, onSave, children }: { busy: boolean; onSave: (id: string, proof: string) => Promise<boolean>; children: ReactNode }) {
  const [id, setId] = useState("");
  const [proof, setProof] = useState("");
  const save = (e: FormEvent) => {
    e.preventDefault();
    void onSave(id, proof);
  };
  return (
    <>
      <h4>Get a key</h4>
      <p>IGDB wants a key from everyone who asks. It is free, and you make it yourself, once:</p>
      <ol>
        <li>In your browser, open twitch.tv and sign in, or make an account.</li>
        <li>There, in Settings under “Security and Privacy”, turn on two-factor authentication. Without it Twitch gives nobody a key. It asks for a phone number for that.</li>
        <li>Open dev.twitch.tv/console, sign in with the same account, and press “Register Your Application”.</li>
        <li>
          As name, take one that nobody else has, such as “my games” and a few numbers. As OAuth Redirect URL, type <code>https://localhost</code>: Twitch wants one, and IGDB does not use it. As
          category, take “Application Integration”, and as client type “Confidential”. Press “Create”.
        </li>
        <li>Press “Manage” beside the new application. Copy its Client ID into the first field here.</li>
        <li>Press “New Secret” there, and copy that into the second field.</li>
      </ol>
      <form className="row" aria-label="Your key for IGDB" onSubmit={save}>
        <label className="field">
          Client ID
          <input type="text" value={id} spellCheck={false} autoComplete="off" onChange={(e) => setId(e.target.value)} />
        </label>
        <label className="field">
          Client Secret
          <input type="password" value={proof} spellCheck={false} autoComplete="off" onChange={(e) => setProof(e.target.value)} />
        </label>
        <button type="submit" className="btn" disabled={busy || id.trim() === "" || proof.trim() === ""}>
          {busy ? "Asking Twitch…" : "Save the key"}
        </button>
      </form>
      {children}
      <p className="muted">The secret is like a password: type it only here, and send it to nobody. SUL gives it only to Twitch, and Windows keeps it where it keeps passwords: in the Credential Manager.</p>
    </>
  );
}
