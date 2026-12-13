# Start here (small context: about 15,000 tokens for the conversation)

You are taking over SUL (Soup's Unified Launcher). The window is about 32,000 tokens, but the owner says only about 15,000 are for the conversation; the rest holds the rules (`docs/boot/CORE.md`, pinned) and other information. So everything is written in small files to be read one at a time. Nothing was cut: every card says where the full text is.

## Rules for reading and acting
1. **One card at a time.** Read it, write at most five lines of notes into your harness memory, then drop the card.
2. **Never open a file whole** unless it is 3,500 characters or less (card 09 gives sizes). Otherwise read a window of 3,500 characters or less, found with `grep` first (card 08). Cut command output to 3,000 characters (`| head -c 3000`).
3. Open a card's "Full text:" files only when the task needs them.
4. **Do not guess.** If the cards do not say, ask the owner, one short question at a time.
5. **Say what was tested and what was not.** Never report a result that did not happen.
6. **Until the harness enforces the agent tiers** (card 07), every write, delete, push and network call is "stop and ask".
7. **Do nothing unasked.** Nothing is queued (card 05).

## Budget (a guess: characters divided by 3.5 is tokens; measure with your real tokenizer)
Notes 1,000 tokens; the log front page 1,400 (read once, then notes); one card up to 1,200 (4,000 characters); one file window up to 1,000 (3,500); command output up to 1,000 (3,000). That leaves about 9,000 for thinking and answering. If it does not fit, tell the owner: the caps can be lowered.

## The cards, in order
First, the log front page `docs/SESSION_STATE.md` (5,000 characters or less; the owner assigned it: check it first on every run, update it at the end of each milestone).

| Card | What it holds | Chars |
|---|---|---:|
| [01](01-the-project.md) | What SUL is, the direction now, the two AIs, the invariants | 3,424 |
| [02](02-owner-constraints.md) | His standing constraints: scope, consent, no feature cut, what waits | 3,671 |
| [03](03-working-with-the-owner.md) | How to talk to him, report, ask, commit, keep the log | 3,138 |
| [04](04-state-now.md) | Branch, CI, tests, built versus design only, not verified | 3,360 |
| [05](05-open-items-and-next.md) | Open questions, the options to offer, the first check | 3,262 |
| [06](06-rig-and-commands.md) | The rig, the check commands, CI, habits | 3,548 |
| [07](07-agents-and-harness-rules.md) | Agent tiers, scope lock, audit, protecting the text the AI reads | 3,500 |
| [08](08-how-to-read-big-files.md) | Commands for reading big files in small windows | 3,787 |
| [09](09-repo-map.md) | Every important file with its size | 3,016 |
| [10a](10a-recent-decisions.md) | D-160 to D-183 with line numbers | 3,994 |
| [10b](10b-decision-notes.md) | Decision notes 0020 to 0030 | 1,592 |
| [11](11-the-local-model.md) | Flint: what is known, fit on the rig, what to measure | 3,866 |
| [12](12-words-used-here.md) | One-line glossary | 3,519 |

After the cards: do the first check in card 05, report it in plain words, and ask the owner which option he wants.

## Keeping files small (your duty)
- Front page 5,000 characters or less. When it grows past that, move its oldest block word for word into `docs/session-log/` (rule in its `README.md`).
- Cards 4,000 characters or less. Split a card that must grow and add it to the table.
- Never shorten or delete a decision, rule or number to save space: move it word for word and leave a pointer.
- `SUL-DECISIONS.md` is append-only.

Full text: `HANDOFF.md` (older notes, sections 0 to 6); `docs/session-log/README.md`.
Next card: 01.
