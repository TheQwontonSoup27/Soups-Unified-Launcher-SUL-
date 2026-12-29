# Card 09: repo map with sizes

Sizes are in characters on 2026-12-13 (tokens are roughly characters divided by 3.5; a guess). **Read whole only files of 3,500 characters or less.** For everything else use card 08.

## Top-level files

| File | About (chars) | How to read it |
|---|---:|---|
| `CLAUDE.md` | about 10,000 | The rules and direction (short form now). Read whole after slimming. |
| `README.md` | about 15,000 | Visitor notice and repo map. Search only. |
| `SUL-BRIEF.md` | about 50,000 | Identity, release ladder, hardware envelope. Headings, then one section. |
| `SOUP-LEGEND.md` | about 11,600 | Reader's legend for Soup Code. Read one part when meeting a Soup term. |
| `HANDOFF.md` | about 24,000 | Old owner and environment notes plus section 7. Read one section (card 08). |
| `SUL-ARCHITECTURE.md` | about 1,120,000 | The whole plan. NEVER whole: Chapter Index at lines 1 to 26, then one section. |
| `SUL-DECISIONS.md` | about 280,000 (grows) | Append-only decision log. Find by line (card 10a), read one entry. |
| `docs/SESSION_STATE.md` | under 5,000 | Front page of the log (5,000 or less). Read whole once at the start. |
| `docs/references.md` | about 1,000 | Pointer to the shared link list (`REFERENCES.md`, another repository). Search that one. |
| `docs/BUILD-ORDER.md` | about 4,000 | The queue: what to build next (D-202). Read whole. |
| `LINKS.md` | about 2,100 | The links and libraries in use here, with licences. Read before adding any. |
| `docs/capability-matrix/README.md` | about 54,000 (grows) | What is labelled how, with evidence. Search only. |
| `docs/SETUP-WINDOWS.md` | 1,257 | Windows setup steps for the rig. |
| `SUL-LEDGER/baselines.md` | 32,978 | Ledger. Headings, then one entry. |
| `SUL-LEDGER/failures.md` | 32,900 | Ledger. Headings, then one entry. |
| `SUL-LEDGER/gates.md` | 119,362 | Ledger. Headings, then one entry. |
| `SUL-LEDGER/guards.md` | 16,794 | Ledger. Headings, then one entry. |
| `SUL-LEDGER/releases.md` | 1,147 | Ledger. Headings, then one entry. |

## Folders

- `docs/boot/` (these cards, each 4,000 characters or less, and `CORE.md` for the harness to pin), `docs/handoff/` (baton, task board, task cards, session journals, Claude's review ledger: card 13a), `docs/session-log/` (history, each file about 7,500 characters or less and read in windows, index in its `README.md`).
- `docs/decisions/`: 43 decision notes `0001` to `0043`; card 10b lists 0020 to 0043. Read one numbered section at a time.
- `docs/` loose notes: `discord.md`, `steam-and-updates.md`, `section-2-wireframes.md`.
- `docs/investigations/`: research and designs (sizes below). `docs/design-references/`: UI images.
- `crates/`: the Rust crates (card 01). `src-tauri/`: the Tauri shell. `ui/`: React. `xtask/`: check commands. `tools/`: `run-sul.ps1` (the owner's PC), `try-sul.py` (opens SUL and logs what goes wrong), `cloud-window.sh` (a picture of the window) and `made-up-steam.mjs` (games to look at). `.github/`: CI. `deny.toml`: the dependency policy.

## `docs/investigations/` (search or read one section)

| File | Chars |
|---|---:|
| `audio-modding-2026-11-01.md` | 4,513 |
| `defensive-design-notes-2026-12-12.md` | 33,234 |
| `improvement-proposals-2026-12-09.md` | 20,350 |
| `owner-links-2026-12-08.md` | 25,916 |
| `security-and-trust-2026-10-31.md` | 15,751 |
| `security-without-offence-replacement-map-2026-12-11.md` | 8,744 |
| `soup-prior-art-2026-12-06.md` | 31,731 |
| `stage3-part2-replans-and-defence-hive-2026-12-10.md` | 12,057 |
| `steamcmd-acquisition-2026-11-03.md` | 3,792 |

Full text: nothing else; this card is only a map.
Next card: 10a.
