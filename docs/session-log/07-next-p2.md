# SESSION LOG ARCHIVE 07: next, part 2 of 2

Moved word for word from docs/SESSION_STATE.md on 2026-12-13; nothing was cut. This is history: where it disagrees with docs/SESSION_STATE.md or docs/boot/, those win.

Previous: 07-next-p1.md | Next: none | Index: README.md

---
2. **R0 layer 3, continued (the substrate crates, in the order of `CLAUDE.md`).** Cut 1 (where `manifest` and `trust/*` live), cut 2 (the quarantine's sealing), cut 3 (`sul-watchdog`, D-157; Windows CI green, run 45942630461), cut 3b (live-code attestation, D-158, D-159; green, run 46090494777), cut 4 (`sul-crash` with the share-safe bundles, D-160, decision 0016), cut 5 (`sul-compat`, D-161, decision 0017; green, run 46791137263) cut 6 (`sul-toggle`, D-162, decision 0018; green, run 47036253579) and cut 7 (`sul-ipc`, D-163, decision 0019) are done, which finishes the substrate crates `CLAUDE.md` lists for layer 3. Remaining: (b) The substrate pass over the old-spec comments left in `sul-core`'s `templates`, `storage`, `updater` and `portability`. Then layer 4, Auth and Vault (`sul-auth-app`, `sul-vault-core`, `sul-face-auth`, `sul-voice-auth`). Stop and report after each cut.

Next command (superseded 2026-12-05: the Rust build is frozen, see item 0 above; this is the record of the Rust plan): `cargo check --workspace --locked` to confirm the baseline (the Windows result of cut 7 is recorded: run 47493402752; `gh auth status` says the token is invalid but `gh run list`, `gh api repos/<owner>/<repo>/actions/jobs/<id>/logs` (job logs; `gh run view --log` only works once the whole run is done) and `git push` all work through the proxy), then, **only when the owner says go after the cut-7 report**, the next item (read its chapter first). Stop and report after it. A "go" that arrives while a cut's records are being written resumes that cut; it does not start the next one. A background job from an earlier part of a session may still be running when a session resumes: check the process list before running anything on the tree.

