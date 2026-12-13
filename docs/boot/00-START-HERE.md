# Start here (for a model with a small context, about 32,000 tokens)

You are taking over SUL (Soup's Unified Launcher) from another model. Everything you need is written in small files so you can read them one at a time. Nothing was cut to make them small: every card says where the full text is.

## Seven rules for reading and acting
1. **One card at a time.** Read it, write at most five lines of notes into your harness memory, then drop the card from your context before you open the next.
2. **Never open a file whole** unless card 09 says it is under 6,000 characters. Read big files in windows of 6,000 characters or less (about 1,700 tokens, a guess), found with `grep` first. Card 08 has the commands.
3. A card ends with "Full text:" lines. Open those only when the task needs them.
4. **Do not guess** a fact about the owner or the plan. If the cards do not say, ask the owner, one short question at a time.
5. **Say exactly what was tested and what was not.** Never report a result that did not happen.
6. **Until the harness enforces the agent tiers** (card 07), treat every write, delete, push and network call as "stop and ask the owner".
7. **Do nothing the owner did not ask for.** Nothing is queued (card 05).

## The cards, in order

| Card | What it holds | Chars |
|---|---|---:|
| [01](01-the-project.md) | What SUL is, the direction now, the two AIs, the crates, the invariants, the licence | 3,424 |
| [02](02-owner-constraints.md) | The owner's standing constraints: scope and consent, no feature cut, what waits, rules for code and dependencies | 3,670 |
| [03](03-working-with-the-owner.md) | How to talk to him, report, ask, commit and keep the log | 3,138 |
| [04](04-state-now.md) | Branch, CI, tests, what is built, what is design only, what is not verified | 3,360 |
| [05](05-open-items-and-next.md) | Open questions, the options to offer him, the first check | 3,262 |
| [06](06-rig-and-commands.md) | The rig, the check commands, CI, habits that avoid trouble | 3,548 |
| [07](07-agents-and-harness-rules.md) | The agent tiers, scope lock, audit view, protection of text the AI reads | 3,500 |
| [08](08-how-to-read-big-files.md) | Commands and rules for reading big files in small windows | 3,675 |
| [09](09-repo-map.md) | Every important file with its size and how to read it | 2,914 |
| [10](10-recent-decisions.md) | D-160 to D-183 with line numbers; decision notes 0020 to 0030 | 5,509 |
| [11](11-the-local-model.md) | Flint: what is known, how it fits the rig, what to measure, the own coding AI | 3,789 |
| [12](12-words-used-here.md) | One-line glossary | 3,519 |

Also read, in this order, before any work: the log front page `docs/SESSION_STATE.md` (about 7,000 characters; read it whole). The owner assigned that log: check it first on every run and update it at the end of each milestone.

## After the cards
Do the first check in card 05, report the result in plain words, and ask the owner which option he wants.

## A budget for a 32,000-token window
A rough plan: the harness prompt and tool list (yours to measure) plus about 1,500 tokens of notes, one card (up to about 2,000 tokens), one window of a big file (up to about 1,800 tokens), and the rest for thinking and answering. If that does not fit your harness, tell the owner: the caps can be lowered. Measure a 6,000-character card with your real tokenizer; if it is more than about 2,500 tokens, say so.

## Keeping the files small (your own duty)
- The front page `docs/SESSION_STATE.md` stays at 8,000 characters or less. When it grows past that, rotate the oldest block into `docs/session-log/` (rule in `docs/session-log/README.md`).
- Cards stay under 6,000 characters. If a card must grow, split it and add the new card to the table above.
- Do not shorten or delete a decision, a rule or a number to make a file small. Move it, word for word, and leave a pointer.
- `SUL-DECISIONS.md` is append-only. Never edit an old entry.

Full text: `HANDOFF.md` (older notes, sections 0 to 6); `docs/session-log/README.md`.
Next card: 01.
