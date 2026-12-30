# Setting up SUL on Windows

Windows 10/11 already ships WebView2, which Tauri uses, so no extra webview install is needed.

1. Install **Rust** from https://rustup.rs (choose the default MSVC toolchain).
2. Install **Visual Studio Build Tools** with the "Desktop development with C++" workload.
3. Install **Node.js 22 LTS**.
4. In the repo root, install the JavaScript dependencies once:
   ```
   npm install
   ```
5. Run the core tests (no UI needed):
   ```
   cargo test -p sul-core -p sul-trust -p sul-quarantine -p sul-launcher -p sul-builds -p sul-mod -p sul-app -p sul-net
   ```
6. Check and test the UI:
   ```
   npm run ui:typecheck
   npm test --workspace ui
   npm run ui:build
   ```
7. Build SUL and open it, in one command:
   ```
   powershell -ExecutionPolicy Bypass -File .\tools\run-sul.ps1
   ```
   While changing the interface, `npm run dev` opens it with live updates instead.
   To try SUL and keep a log of what goes wrong, open it with Python instead: `python .\tools\try-sul.py`. What you type there while
   SUL is open goes into the log too. The logs lie in the folder `logs` and stay on the PC.
   Optional, for Discord presence: set `SUL_DISCORD_CLIENT_ID` first (see `docs/discord.md`).

## Status of these steps
Steps 4 to 7 were run on the owner's Windows 11 PC on 2026-12-29 (session 0010): all tests passed, and SUL opened, found the games and
started them. Step 7 does step 4 by itself when it is still to be done. Close SUL before you run step 7 again; the script says so if you forget.
`cargo test --workspace` also builds the Tauri shell, which needs WebView2 (present on current Windows).
