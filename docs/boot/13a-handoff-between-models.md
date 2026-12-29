# Card 13a: handoff between models (the repo is the shared memory)

**Now (the owner, 2026-12-29, D-202): Claude programs SUL alone; the other models are paused.** Claude's sessions still hand over through these files. **The earlier plan (2026-12-13):** Claude works in windows of about five hours and plans, reviews and can fix; when that window is closed, the local models (Flint 1.1 and Inkling 2 Mini, harnessed, abliterated) write the code. **Helium** (Gemini, D-200) plans and codes small pieces. It never commits here: it hands back a return packet that Claude checks and applies. Its guide and skills are in the shared repository (`helium/README.md`; note 0040). No model remembers another: a model knows only what is in the repository. **Put everything the next model needs into the repo.** A model's own private memory does not count.

**One at a time** (my call; he can overrule). `docs/handoff/BATON.md` names the holder. If it names another model that has not released it, stop and ask the owner. The owner says when a session is over (for example "Claude's limit is up, Flint take over").

**Files** (`docs/handoff/`):
- `BATON.md` (2,000 characters or less): overwritten at each stop. Holder, last session, next step, unverified, gotchas.
- `TASKS.md` (4,000): the board: Now, Next, Blocked, last five Done. Only the owner moves a task to Now.
- `tasks/T-NNN.md` (2,500): task cards. Template: `tasks/TEMPLATE.md`.
- `sessions/NNNN-model-date.md` (2,500): one journal per session, never edited afterwards.
- `REVIEW.md` and `reviews/`: Claude's ledger and review files.
- `wip/`: patch files of unfinished work.

**Start.**
1. `git pull --rebase`. You must be on `main`.
2. Read `BATON.md`, then the log front page `docs/SESSION_STATE.md`, then the cards as card 00 says.
3. Open FIX items in `REVIEW.md` come before everything else.
4. Work on the first unfinished step of `docs/BUILD-ORDER.md`, or what the owner asked for.
5. Write your name in the baton's Holder line in your first commit.

**Commits.** Small, one purpose each, checks run first (card 06). End the message with three lines: `Agent: <model and build>`, `Session: <number>`, `Review: needed` (code, tests, CI or build files changed) or `Review: not-needed` (documents only). A test, `doc_caps.rs` (part of `cargo test`), fails if a card, the baton, a journal, the board, a review file, the front page or an archive file is over its cap, a card lacks its "Next card:" line, card 00's table and `docs/boot/` disagree, or two journals share a number: fix what it names; a cap changes only with a new decision and an edit to the test. Never force-push, never rewrite history, never put code that fails the checks on `main`. `git pull --rebase` before each push; on a conflict, stop and write the baton. For a local model each push is "stop and ask" until the harness enforces the tiers (card 07).

**Stopping.** A session can end without warning: the five-hour limit, a crash, a closed window; unsaved files in a cloud container are lost. So after every milestone, not only at the end: commit, update `BATON.md`, write the journal. Journal fields: done; files; exact commands and their results (and what was not run); not finished; surprises; next step. Work not ready to commit: save it as a patch (`git diff > docs/handoff/wip/NNNN-name.patch`), commit that file alone and say so in the baton. The next session applies it, finishes it and deletes the patch in the same commit. At the end, release the Holder line.

**Disagreements.** A model never edits another model's journal or review. If two disagree, write both views in the baton and let the owner decide.

**Public repository.** No personal or health details, no tokens or secrets, no web addresses in these files.

Full text: decision D-186.
Next card: 13b (Claude's planning and review role; the local coders may skip it) or back to card 00.
