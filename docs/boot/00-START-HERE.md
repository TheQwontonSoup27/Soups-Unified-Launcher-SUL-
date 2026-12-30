# Start here (small context: about 15,000 tokens for the conversation)

You are taking over SUL (Soup's Unified Launcher). The window is about 32,000 tokens, but only about 15,000 are for the conversation; the rest holds the rules (`docs/boot/CORE.md`, pinned) and other information. So everything is in small files, read one at a time. Nothing was cut: every card says where the full text is. Claude, Flint 1.1 and Inkling 2 Mini share this repo and hand work over through it (card 13a).

## Rules for reading and acting
1. **One card at a time.** Read it, write at most five lines of notes into your harness memory, then drop the card.
2. **Never open a file whole** unless it is 3,500 characters or less (card 09 gives sizes). Otherwise read a window of 3,500 characters or less, found with `grep` first (card 08). Cut command output to 3,000 characters (`| head -c 3000`).
3. Open a card's "Full text:" files only when the task needs them.
4. **Do not guess.** If the cards do not say, ask the owner, one short question at a time.
5. **Say what was tested and what was not.** Never report a result that did not happen.
6. **Until the harness enforces the agent tiers** (card 07), every write, delete, push and network call is "stop and ask".
7. **The queue is `docs/BUILD-ORDER.md`** (D-202). Do nothing outside it unasked.

## Budget (a guess: characters divided by 3.5 is tokens; measure with your real tokenizer)
Notes 1,000 tokens; the baton and the log front page 2,000 (read once, then notes); one card up to 1,200 (4,000 characters); one file window up to 1,000 (3,500); command output up to 1,000 (3,000). That leaves about 8,000 for thinking and answering. If it does not fit, tell the owner: the caps can be lowered.

## Read first, then the cards
First `docs/handoff/BATON.md` (2,000 characters or less), then the log front page `docs/SESSION_STATE.md` (5,000 or less). Then:

| Card | What it holds | Chars |
|---|---|---:|
| [01](01-the-project.md) | What SUL is, direction, the two AIs, invariants | 3,738 |
| [02](02-owner-constraints.md) | His standing constraints; what waits | 3,671 |
| [03](03-working-with-the-owner.md) | Talking, reporting, asking, committing | 3,638 |
| [04](04-state-now.md) | Branch, CI, tests, built versus design only | 3,501 |
| [05](05-open-items-and-next.md) | Open questions, options, the first check | 3,524 |
| [06](06-rig-and-commands.md) | The rig, check commands, CI, habits | 3,998 |
| [07](07-agents-and-harness-rules.md) | Agent tiers, scope lock, protecting the text read | 3,500 |
| [08](08-how-to-read-big-files.md) | Reading big files in small windows | 3,834 |
| [09](09-repo-map.md) | Every important file with its size | 3,634 |
| [10a](10a-recent-decisions.md) | D-160 to D-228 with line numbers | 3,980 |
| [10b](10b-decision-notes.md) | Decision notes 0020 to 0043 | 3,595 |
| [11](11-the-local-model.md) | Flint 1.0 research, fit on the rig | 3,867 |
| [11b](11b-the-two-coders.md) | Flint 1.1 and Inkling 2 Mini facts | 2,392 |
| [12](12-words-used-here.md) | One-line glossary | 3,770 |
| [13a](13a-handoff-between-models.md) | The handoff between models: start, commit, stop | 3,883 |
| [13b](13b-claude-planning-and-review.md) | Claude only: planning and review | 2,333 |

After the cards: do the first check in card 05, report it in plain words, and ask the owner which option he wants.

## Keeping files small (your duty)
- Front page 5,000 characters or less; cards 4,000; `CORE.md` 3,000; the baton 2,000. When the front page grows past its cap, move its oldest block word for word into `docs/session-log/` (rule in its `README.md`). Split a card that must grow.
- Never shorten or delete a decision, rule or number to save space: move it word for word and leave a pointer.
- `SUL-DECISIONS.md` is append-only.

Full text: `HANDOFF.md` (older notes, sections 0 to 6); `docs/session-log/README.md`.
Next card: 01.
