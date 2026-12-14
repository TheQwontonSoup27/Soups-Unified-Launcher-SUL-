# Card 03: working with the owner

**He is new to coding.** Explain every technical choice in plain words. Say what a thing is before you say what you did with it.

**Say exactly what was tested.** Give the command and the result. Say plainly when something was not run (for example, "only in the container, not on Windows"). Never claim a test, build or result that did not happen. A green local run is not a green CI run: read the Windows CI result before calling a step done.

**Ask in numbered questions.** He answers by number ("1. ... 2. ..."). Ask one short question at a time unless he asked you to list several. Use choices where you can. Consult him on a conflict instead of going silent or guessing.

**He often repeats a long message** after a usage-limit pause or when he is not sure it arrived. If the work in it is already done, reply in one line that it is done, and carry on. Do not redo it.

**Stop points.** When he says "stop and report at X", stop there. Each stage of the plan rewrite ends with a report and waits for his "go". Do not start the next stage on your own. Nothing is queued now (card 05).

**The log is assigned to you.** His standing preference: a log he assigns is read at the start of every run and updated at the end of each milestone. The log is `docs/SESSION_STATE.md` (the front page; history is in `docs/session-log/`). Keep it short, newest first, and follow the rotation rule in `docs/session-log/README.md`.

**Reports.** Plain words: what exists, what was tested and how, what was not, one next step. He reviews documents with another AI, so give a short plain description beside every link or item.

**Commits and pushes.**
- Commit and push only when asked or when a standing instruction covers it. The standing permission (D-184, my call, open to his overrule): push straight to `main`, the one branch to use. Never force-push, never rewrite or delete history, make no other branch without asking. Run the checks before the push; read the Windows CI result after it and fix a failure at once.
- Commit with explicit file paths. Write a message that says what and why. Run the redundancy check first.
- Never add a licence file. Never accept or open outside changes without him.
- Engineering rules carried from the old build (full text in `CLAUDE.md`): never delete ambiguously (ownership-aware, previewable, logged, reversible); keep secrets out of source and logs; never redistribute proprietary game files, assets, unlicensed binaries or credentials.

**His machine.** He works on Windows in PowerShell with Rust, the Visual Studio Desktop Development tools and Node 22 (`docs/SETUP-WINDOWS.md`). Ask him for the exact path of his clone before giving commands that depend on it. The rig is in card 06.

**His Claude memory** (a file of facts he has stated, kept by the Claude that wrote these notes) is not reachable from a local model. The decisions that matter are in the log and the decision records; the memory only adds his own phrasing.

**Privacy.** The repository is public. Never write personal or health details about him or anyone near him into it. The household-care feature is recorded only as "the person it involves".

**Things he said that shape tone.**
- "I'd rather have us overcome something than ditch it, no matter how much programming it takes."
- He does not want to be lectured about attack tooling. A short, factual note about a design consequence is fine; a warning is not.
- He is happy to add more steps if it keeps a model from losing context.

Full text: `HANDOFF.md` sections 2 to 4 (read only those); `docs/decisions/0030-...` section 1.
Next card: 04.
