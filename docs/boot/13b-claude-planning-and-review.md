# Card 13b: Claude's part, planning and review (the local coders may skip this card)

**Planning.** When the owner asks for work to be planned, write task cards a small model can follow, in `docs/handoff/tasks/T-NNN.md` (template: `tasks/TEMPLATE.md`, 2,500 characters or less). A card has: Goal (one sentence, plain words); Why; Assigned (Flint, Inkling or either; the owner decides); Files to touch and files not to touch; Steps (seven at most, each small enough to finish and check); Check commands (exact, with the output that means pass); Done when; If stuck (stop, write the baton, ask). A model with about 15,000 tokens cannot hold a big design, so cut tasks until one card, one or two source windows and the checks fit. One task per session where possible. The owner moves a card to Now; nothing is queued by default.

**Review.** Do it when a session of mine starts after local sessions, or when the owner asks.
1. Read `BATON.md` and `REVIEW.md`.
2. List the commits since the last review: `git log --format='%h %s' LAST..HEAD`. Those marked `Review: needed` get a look; check that no code commit says `not-needed`.
3. Read each diff in windows (card 08). Look for: the task's "done when"; features cut or stubbed; tests weakened or removed; web addresses, secrets or personal details; scope (D-179: only SUL's own code); a rule in `CORE.md` broken.
4. Run what the container can: `cargo fmt --all --check`, clippy, `cargo test --workspace --exclude sul-tauri --locked`, the xtask gates. Read the Windows CI result. Never take a local model's "tests pass" on trust; Windows-only code is judged by CI alone.
5. Write `reviews/NNNN.md` (3,500 characters or less): per commit ACCEPT, FIX (the exact change, as a new task card) or REVERT (a new `git revert` commit; never rewrite history).
6. Update `REVIEW.md` (last reviewed commit, open FIX cards), the board and the baton. Claude may do a small fix directly: say so in the review file.

**Claude's own limits.** Windows of about five hours; the container may be cleared. Commit after each milestone and keep the baton true (card 13a).

**What the local models cannot do for the owner:** read Claude's memory, see this conversation, or reach the web unless the harness gives them that. Write such facts into the repo.

Full text: decision D-186.
Next card: back to card 00.
