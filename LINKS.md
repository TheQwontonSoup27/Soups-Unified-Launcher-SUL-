# Links in use

Only what SUL uses now. The full list of links is in the shared repository (`docs/references.md` says where); nothing here is a
copy of it. Read this first: for a library already used it is enough. Open the shared list only for something new.
Add a row when a dependency is added and remove it when it goes. Licence classes and limits: D-174, Ch. 18 section 18.16.
A row is not proof that a thing works or is safe: read its current documentation before writing code with it.

## Rust libraries (direct dependencies; licences from `cargo metadata`, 2026-12-28)
| Library | Used for | Licence |
|---|---|---|
| `tauri`, `tauri-build` | Desktop app shell | Apache-2.0 OR MIT |
| `serde`, `serde_json`, `toml` | Data and config files | MIT OR Apache-2.0 |
| `rkyv` | Zero-copy messages between processes | MIT |
| `sha2`, `blake3`, `hex` | Hashes | MIT OR Apache-2.0 (`blake3` also CC0-1.0) |
| `ed25519-dalek` | Signatures | BSD-3-Clause |
| `blake2`, `base64` | Reading Minisign keys and signatures | MIT OR Apache-2.0 |
| `chacha20poly1305`, `zeroize` | Encryption and wiping secrets | Apache-2.0 OR MIT |
| `notify` | Watching files | CC0-1.0 |
| `winreg` | Windows registry | MIT |
| `webview2-com`, `windows-core` | Letting the page engine rest while SUL is minimised (Windows) | MIT (`windows-core` MIT OR Apache-2.0) |
| `tracing`, `tracing-subscriber` | Logging | MIT |
| `thiserror`, `miette` | Errors | MIT OR Apache-2.0 (`miette` Apache-2.0) |
| `arc-swap`, `parking_lot`, `crossbeam-utils` | Threads and shared state | MIT OR Apache-2.0 |
| `rustc-hash`, `bumpalo` | Fast hashing and memory arenas | MIT OR Apache-2.0 |
| `clap` | `cargo xtask` command line | MIT OR Apache-2.0 |
| `tempfile` | Temporary files | MIT OR Apache-2.0 |

## Interface packages (licences from the npm registry, 2026-12-28)
| Package | Used for | Licence |
|---|---|---|
| `react`, `react-dom` | Interface | MIT |
| `@tauri-apps/api`, `@tauri-apps/cli` | Talking to the app shell and building it | Apache-2.0 OR MIT |
| `vite`, `@vitejs/plugin-react` | Building the interface | MIT |
| `typescript` | Type checking | Apache-2.0 |
| `tsx`, `happy-dom`, `@happy-dom/global-registrator` | Interface tests | MIT |
| `fake-indexeddb` | Interface tests | Apache-2.0 |
| `@types/*` | Type definitions | MIT |

## Services on the internet that SUL asks
| Service | Used for | Terms |
|---|---|---|
| IGDB (`api.igdb.com`, pictures from `images.igdb.com`), signed in to at Twitch (`id.twitch.tv`) | Details and pictures of games, with the owner's own key (D-227, D-228) | Free as long as nothing is earned with it; answers may be kept. Twitch Developer Services Agreement. Read 2026-12-30 |
| SteamGridDB (`www.steamgriddb.com/api/v2`, pictures from `cdn2.steamgriddb.com`) | Fan art for games, with the owner's own key (D-231) | Free for personal use, as long as nothing is earned with it; its API is the way for programs. Terms of 2019-07-31, read 2026-12-30 |
| Steam's Web API, the part with the news of a game (`api.steampowered.com`, `ISteamNews`) | What the makers of a game write about its updates (D-234) | Open to everyone, without a key; at most 100,000 questions a day, given as it is, and SUL must not look as if it came from Valve. Read 2026-12-30 |

## Test runs on GitHub (used there only, nothing of them is in SUL; licences read 2026-12-29)
| Building block | Used for | Licence |
|---|---|---|
| `actions/checkout`, `actions/setup-node` | Getting the code and Node.js | MIT |
| `dtolnay/rust-toolchain` | Getting Rust | MIT |
| `Swatinem/rust-cache` | Keeping compiled libraries between runs | LGPL-3.0 |
| `taiki-e/install-action` | Installing `cargo-deny` | MIT OR Apache-2.0 |

## Descriptions that SUL's own code follows (nothing of them is in SUL)
| Description | Used for | Licence |
|---|---|---|
| `xPaw/SteamAppInfo` on GitHub | How Steam lays out its lists of games, for the names of games that are not installed | MIT |
| Steamworks documentation, page "Library Assets" | Which pictures Steam has of a game, and their shapes | Valve's own page, read only |
| `Nonary/Vibepollo` (pull request 555), `King4s/OptiScaler-GUI` (34) and `metalsharp/MetalSharp` (850) on GitHub | In which folder Steam keeps those pictures on a PC | MetalSharp: AGPL-3.0; of the other two not known. Only the folder's shape was read, nothing was copied |
| Steamworks documentation, guide to achievements (`features/achievements/ach_guide`) | How Steam counts achievements that are hidden, taken back or sold apart, now and in its beta (D-215, D-218) | Valve's own page, read only |
| Valve's developer wiki, page "Steam browser protocol" | Which `steam://` addresses open the properties of a game and Steam's news about it (D-220, D-221) | Valve's own page, read only |
| `game-scanner` 1.0.4 on docs.rs | What the number `StateFlags` in Steam's note beside a game means (D-221) | Read only |
| SteamDB's pages "Depots", and the notes on updates in `safwyls/winnow` and `gettakaro/connectors` on GitHub | Which of Steam's two times is the day on which everybody got a version (D-221) | Read only |
| Naughty Dog's notes on patch 1.0.5.0 of The Last of Us Part I, WB Games' help page on mods in Hogwarts Legacy, and Microsoft's post "Introducing Advanced Shader Delivery" | What a player meets after an update: a slow first start, and mods that no longer fit (D-221) | Read only |
| Microsoft's pages on `EvtQuery`, `EvtNext` and `EvtRender`, on `NTSTATUS` and `DXGI_ERROR` values, and "The application or service crashing behavior troubleshooting guidance" | How to read what Windows wrote down about crashes, and what its numbers mean (D-222) | Read only |
| Helge Klein's article "Anatomy of WerFault.exe's Application Crash Error Reporting" | When Windows writes a crash down: before the program has quite ended (D-222) | Read only |
| `pete702/framefault` on GitHub | The idea of "Why did it crash?" (D-222) | MIT, nothing copied |
| On GitHub: `game-collection/categories.md` in `sasalya98/mongodb-game-api`, `data/categories` in `BlueBoxWare/steamdb`, `docs/steam-data.md` in `PeterTh/steamfeatures` and `keyvalues` in `utkarshdalal/GameNative`; Steamworks documentation, page on the Steam Deck (`steamhardware/compat`) | What Steam's numbers for the features of a game mean, and those for how it runs on Valve's devices (D-224) | Read only, nothing copied |
| `tralph3/Steam-Metadata-Editor`, `SteamClientHomebrew/Millennium` and `SteamDeckHomebrew/decky-frontend-lib` on GitHub | In which files Steam keeps the names of its tags and the description of a game (D-224) | Read only, nothing copied |
| `MicrosoftEdge/WebView2Feedback` issue 5640 on GitHub | Why the page engine ignores its environment variable for programs run as administrator, as on GitHub's machine (`look-at-window.ps1`) | Read only |
| Microsoft's page on `DWMWINDOWATTRIBUTE` (`DWMWA_CLOAK`), and Mozilla's bug 1824053, where Firefox does the same | How to leave a window out of the picture until it is painted (D-214) | Read only |
| Microsoft's page on `SHELLEXECUTEINFOW`, and Mozilla's bug 1447080 (CVE-2018-5174) | How a program is opened like with a double-click, and why Windows must stay free to ask first (D-216) | Read only |
| IGDB's description of its API, and Twitch's pages "Getting OAuth Access Tokens" and "Registering Your App" | What SUL asks IGDB, how it signs in, and how the owner makes a key (D-227) | Read only |
| The page "Metadata Providers" of RomM, an article of Tom's Guide on two-factor authentication at Twitch, and a thread on "localhost" in Twitch's forum for developers | The steps on SUL's page for the key (D-227) | Read only |
| Microsoft's pages on WinHTTP (`WinHttpOpen` to `WinHttpReadData`, and its options) and on `CredReadW`, `CredWriteW` and `CredDeleteW` | How SUL goes online and keeps the key with Windows' own functions (D-227) | Read only |
