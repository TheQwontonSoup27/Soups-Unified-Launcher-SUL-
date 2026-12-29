# Decision 0041: the repository recheck: what was checked, what was fixed, what was left

Date: 2026-12-26, repeated on 2026-12-29 (Toronto). Records D-201 (`SUL-DECISIONS.md`). The owner asked (2026-12-26): "recheck the repo and make sure things are proper and built correctly (this includes deleting and mergins redundant files and optimizing them respectively without cutting out core details ore features)".

## 1. Build and checks

Run in the cloud on commit 719de0a (2026-12-26), and again on commit 0561952 together with this note's own changes (2026-12-29). Both times:

- `cargo fmt --all --check`: pass.
- `cargo clippy --workspace --exclude sul-tauri --all-targets --locked -- -D warnings`: pass.
- `cargo test --workspace --exclude sul-tauri --locked`: 1,347 passed, 0 failed on 2026-12-26; 1,348 passed, 0 failed on 2026-12-29 (the later run includes the link check against the shared list).
- `cargo xtask config-check`, `electron-audit`, `ac-regression` and `release-check --release R0`: all pass for the checks they list (the same "not implemented yet" lists as before).
- Windows CI: success for D-198 (run 52017236580) and for commit 0561952 (run 52438660269).
- **Not run in the cloud:** the UI tests, the Tauri shell and every Windows-only path. The CI runs the first two and alone judges the last.

## 2. Files: redundant, orphaned, stale

- **Exact duplicates:** two empty `.gitkeep` files (they keep two empty folders) and one image, which is both a Tauri bundle icon and the UI logo that three components load. All are used: kept.
- **Orphan:** `docs/steam-and-updates.md` was named nowhere. It is now indexed in card 09 with `discord.md` and `section-2-wireframes.md`. The other Markdown files that no file names by file name are decision notes (card 10b lists them by number from 0020; `HANDOFF.md` digests 0001 to 0009) and session journals, which are never edited later.
- **Stale paths (fixed):** four code paths still said `sul-core` after the crate was split (decision 0010): two in `docs/steam-and-updates.md` and two in the link list, which has moved to the shared repository (D-199). They now name `sul-launcher` and `sul-mod`. Paths in task cards (files still to be created), dated investigations, decision notes and old journals describe the time they were written and are left.
- **Stale numbers (fixed):** the sizes in the card 09 table. Files that grow now show rounded sizes, so they stop going stale at each edit.
- **Repeated text:** 24 long lines each appear in two files. All are quotations in the append-only `SUL-DECISIONS.md` of lines in the architecture or the brief; the log cannot be edited, so they stay.
- **Code:** no `todo!`, `unimplemented!`, TODO or FIXME marks. 30 crate names appear in more than one version in the Windows dependency graph. Almost all are pulled in by third-party crates such as Tauri. One is our own choice: `toml` 0.8 (used by `sul-compat`, `sul-toggle` and `xtask`) while Tauri's tree uses the 0.9 and 1.x lines. Moving ours to 1.x would drop three or four small duplicates but would change how config files are read (the newer TOML spec accepts a few more forms, and `sul-compat` validates the shipped config), so it was not done; `cargo deny` passes in the CI.

## 3. Claude's calls

No file was deleted or merged: at file level nothing was redundant, and a merge of two files that each hold different detail would risk losing it. The duplicate image stays. Old paths in dated records stay. Nothing was cut.

## 4. Open

- Whether he wants `toml` moved to the 1.x line (a small task card; the `sul-compat` tests would show any change in what is accepted).
- Whether he wants the quoted pairs trimmed in the architecture (that would change the plan text; not done).
