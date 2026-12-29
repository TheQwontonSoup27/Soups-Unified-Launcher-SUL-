# Card 06: the rig, the commands, and what CI does

**The owner's rig (confirmed 2026-12-07).** NVIDIA RTX 3060 Ti with 8 GB of video memory, Ryzen 5 5600X, 64 GB DDR4 RAM, 500 GB NVMe M.2 drive. Windows. The application is built around this machine first; weaker machines are a later, measured fallback. The card is shared with games, so long builds and model runs wait for the owner.

**Set up.** `docs/SETUP-WINDOWS.md`: Rust, the Visual Studio Desktop Development tools, Node 22. The Rust toolchain is `stable` (`rust-toolchain.toml`). The minimum supported Rust version is 1.90 (`Cargo.toml`). The build flags (`.cargo/config.toml`) target x86-64-v3 with control-flow guard; a check in `cargo xtask config-check` fails the build if AVX-512 or `target-cpu=native` ever appears.

**The checks. Run them yourself; never ask the owner to.**
- `cargo fmt --all --check`
- `cargo clippy --workspace --locked --all-targets -- -D warnings`
- `cargo test --workspace --locked` (last run 2026-12-29: 1,857 passed, 0 failed)
- `cargo xtask config-check`, `electron-audit`, `ac-regression`, `release-check --release R0`, `ipc-check`, `pipeline --release R0`
- `cargo deny --workspace check` (needs `cargo-deny`; exit 0 since 2026-12-12)
- `cargo test -p sul-core --test references --locked` (no web addresses in documents)
- In `ui/`: `npx tsc --noEmit -p .`, `npm test`, `npm run build`

**CI (`.github/workflows/ci.yml`).** Five Windows jobs on every push: `r0-substrate`, `core`, `ui`, `tauri-shell`, and `dependency-audit` (report-only). A run takes about 4 minutes. `speed.yml` measures the window's cost, copies and the warm-up; start it by hand. Raw logs cannot be downloaded; a failing job writes its cause into annotations (`.github/scripts/surface-failure.ps1`). Useful: `gh run list --branch main` and `gh run view <id> --json jobs`.

**Habits that avoid trouble.**
- A local green is not a CI green. The Windows runner uses the newest `stable` Rust, which can turn a warning into an error. Read the CI result before saying a step is done.
- Raising the minimum Rust version can switch on new clippy lints. `cargo clippy --fix` repairs them; run `cargo fmt --all` after it.
- Run long jobs in the background and poll. Never run two test or mutation jobs at once on the same checkout (they share the build folder).
- A workspace test run can hide a missing dev-dependency feature. Before reporting a change to crates, run `cargo test -p <package> --no-run` for each changed package.
- Deliberate-bug ("mutation") checks: break one production line, run the tests, record CAUGHT or MISSED, restore the file with `git checkout -- <file>`. A MISSED result means a test is added and the check repeated.
- `gh run list` and `gh run view` with `-R TheQwontonSoup27/soups-unified-launcher-sul-` work without a login because the repository is public, even when `gh auth status` reports a bad token.
- `cargo-deny` may not be installed. CI installs version 0.22.3 itself; locally, install it or skip the check and say so.
- A shallow clone makes git refuse a push that is really a fast-forward: run `git fetch --unshallow origin` first, never force. The session's network policy refuses deleting remote branches and GitHub's ref-writing route (HTTP 403): report it, do not retry or work around it.
- In UI tests, always `await` clicks.
- Tauri capabilities are least-privilege. Adding any plugin or permission is the owner's decision.

**The cloud container** can build and test everything, `sul-tauri` and the UI included, and show the window (`MADE_UP=1 tools/cloud-window.sh`: made-up games). It cannot run `cfg(windows)` code: only the rig and CI can (CI's "Speed" writes pictures of the window into its log). It can lint it: `rustup target add x86_64-pc-windows-msvc`, then `CARGO_FEATURE_PURE=1 cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked`.

Full text: `CLAUDE.md` ("Verification Commands"); `HANDOFF.md` sections 4 and 5; `docs/SETUP-WINDOWS.md`.
Next card: 07.
