import { Dialog } from "./Dialog";
import { pendingKey, type LibraryController, type LibraryState } from "../lib/library";

/** Asks which program starts a game. The answer starts it. */
export function WhichProgram({ controller, state }: { controller: LibraryController; state: LibraryState }) {
  if (!state.asking) return null;
  const { game, programs, now } = state.asking;
  const starting = state.pending[pendingKey(game.id, "play")] === true;
  const error = state.gameErrors[game.id];
  return (
    <Dialog
      title={`Which program starts ${game.name}?`}
      onClose={controller.leave}
      actions={
        <button type="button" className="btn btn-ghost" onClick={controller.leave}>
          Cancel
        </button>
      }
    >
      <p role="status">{starting ? "Starting…" : `${now === null ? "SUL cannot tell which one is the game. " : ""}Press one to start it. SUL remembers your choice.`}</p>
      {error && (
        <p className="matrix-error" role="alert">
          {error}
        </p>
      )}
      <ul className="program-list">
        {programs.map((program) => (
          <li key={program}>
            <button type="button" className="btn btn-ghost" onClick={() => controller.pick(program)}>
              {program}
            </button>
            {program === now && " used now"}
          </li>
        ))}
      </ul>
    </Dialog>
  );
}
