# Session log 09: HANDOFF.md section 7 as written on 2026-12-12 (part 2 of 2)

Moved word for word from `HANDOFF.md` section 7; nothing was cut. The live, split version is in `docs/boot/` (start at `docs/boot/00-START-HERE.md`). If this text and a card disagree, the card wins.

Previous: `09-handoff-section-7-p1.md`. Next: none (end of the archive). Index: `docs/session-log/README.md`.

---

**Working with the owner.** He is new to coding: explain in plain words, say what was and was not tested, and never claim a result that did not happen. He often sends the same long message twice after a pause; if the work is done, say so in a line and carry on. He answers numbered questions by number, so number yours. Ask before anything that cannot be undone. Commit and push only when asked; with the standing permission to push `rebuild/r0-bootstrap`, never `main`.

**Where the other records are.**
- The design notes are in `docs/investigations/defensive-design-notes-2026-12-12.md`: password health, network posture, the SUL Guard agent, the sandbox, CI self-testing, a preserved-versus-removed table, the roadmap and AI plan, then "Answered on 12 December" and "Still open". It is a public edition: the household-care design (section 1.3) and the legal note on home monitoring (Part 2) are in the owner's private copy and appear here only as the rules that bind every version. The owner also keeps the original as a Claude Doc, which a local model cannot open; ask him if a detail seems to be missing.
- The owner's Claude memory (a file of facts he has stated) is not reachable from a local model. The decisions that matter are in the log and the decision records above; the memory only adds his own phrasing.
- Decisions: `SUL-DECISIONS.md` (append-only, D-001 to D-183) and `docs/decisions/`, newest `0030-owner-answers-2026-12-12-fixes-agents-and-own-coding-ai.md`.

**Environment traps found 2026-12-11/12.**
- The container cannot download the Windows Rust target, so `cfg(windows)` code cannot be compiled or linted here, nor can `sul-tauri`. Run everything else locally (`cargo fmt --all --check`, `cargo clippy --workspace --exclude sul-tauri --locked --all-targets -- -D warnings`, `cargo test --workspace --exclude sul-tauri --locked`, the `cargo xtask` gates), then read the Windows CI result.
- `gh run list` and `gh run view` with `-R TheQwontonSoup27/soups-unified-launcher-sul-` work without a login because the repository is public, even when `gh auth status` reports a bad token. Fetching the repository's web pages through the web tools is rate-limited; the repository was cloned through the session's add-repo tool instead.
- `cargo-deny` is not installed in the container; a prebuilt binary was downloaded for the audit. CI installs version 0.22.3 itself.
- Raising the MSRV switches on new clippy lints (`manual_is_multiple_of`, `collapsible_if` as let-chains). `cargo clippy --fix` repairs them; run `cargo fmt --all` afterwards.
- Claude Doc edits: whole-block replaces and deletes need both the block's hash and the revision; inserts and find-replaces do not. The doc takes suggestions, so reword the owner's own text as a suggestion; Claude's own paragraphs may be edited directly.
- Standing from the earlier sections: `git status --short` and `ls` before every Write, commit with explicit paths, never `git add -A`, no licence file, keep the README visitor notice, docs carry no web addresses.
