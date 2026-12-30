# 0008 — UI and Tauri commands for Module 1 and items 2.1 to 2.4: the plan

Status: plan, written before the code; slice A built 2026-11-04, slice B built 2026-11-06 and slice C1 built 2026-11-07 (see the end of this file). Owner go-ahead 2026-11-04: "Proceed with building the UI components and Tauri IPC commands for
Modules 1.1 through 2.4", in the order that "gives us a complete, testable interface slice before tackling Module 2.5+".
Work is on branch `feature/ui-modules-1-and-2-1-to-2-4`. **Nothing here merges into `main` without the owner's go-ahead.**

## What exists to build on

The backend for these modules is library code in `sul-core` (decision 0007) that no command calls. The app already has the pattern to
follow: rules live in `sul-core` and are tested without a window; `src-tauri/src/commands.rs` has thin commands over a shared
`AppState`; the UI has a wrapper per backend (`ui/src/lib/library.ts`: an `Api` interface, a `Controller`, a real `tauri…Api()` that is
`null` in a plain browser) and views that take an `api` prop so tests can pass a fake.

## The design

1. **One service in `sul-core` (`manager.rs`).** It owns the pieces every operation needs (library roots, protected roots, journal,
   disk-space reader, build registry, and later the mod store, profiles, tool registry, catalogue and runtime manager) behind one
   lock, and exposes methods that return plain serialisable views. Rules stay in the modules built in 0007; the service only wires them
   and checks arguments. It is tested with temporary folders and a fake disk, like the modules.
2. **Thin Tauri commands** over that service, run on the blocking thread pool (a copy of a whole game can take minutes), registered in
   the one `handlers()` list so the IPC tests can reach every command. Errors reach the UI as plain text, as now.
3. **No new Tauri plugin and no new permission.** Folders are typed in as paths for now rather than picked in a dialog, because a
   folder picker needs the dialog plugin and a new capability grant (least privilege, `CLAUDE.md`). That is an owner decision; until
   then a typed path is checked by the core exactly as any other path.
4. **Protected roots come from the library.** An "original install" is whatever the library lists as a game's install folder. The
   service is told those folders at start-up and after every scan, and an import or a register-in-place always takes the game from the
   library (never a typed source path), so the original install is protected before anything reads or writes near it.
5. **Destructive or long actions are previewed and confirmed.** Import (copies a whole game), deploy, purge and undo show what will
   happen first (the core already produces a dry run for deploy and purge) and ask for confirmation. A confirmation is not a safety
   check: the core refuses unsafe actions whatever the UI does.
6. **Honest labels.** Every panel shows the capability label (all *Experimental*, because they have only been tested on made-up
   folders), says that no real game adapter exists, and shows the core's own explanation when something is refused.
7. **Where it goes.** Module 1 lives on the Game Library page (a Folders panel and a Builds panel below the games). Module 2 replaces
   the placeholder behind "Mods & Mod Builder" in the sidebar, with tabs.

## Slices (each tested and pushed on its own; the report says exactly which exist)

| Slice | Core service | Commands | UI |
|---|---|---|---|
| A | roots and builds: add, forget and relink folders; import a library game as a managed build; register an install in place; verify, make active, roll back | yes | Folders and Builds panels on the Game Library page |
| B | mod store, profiles, deploy/purge preview, Purge, Purge & Deploy, undo | yes | Mods tab |
| C | recipes (plan and run), byte patches, external tools and their run records | yes | Builder and Tools tabs |
| D | launch and runtime, catalogue (categories, artwork reference, search) and the game detail view | yes | Play for a managed build, game detail |

Each slice gets: Rust tests for the service, IPC tests that send real messages to the commands in the mock runtime, UI tests with a
fake backend (including that nothing destructive is sent before confirmation), deliberate-bug checks on the new rules, a repeat of the
whole check suite, and Windows CI.

## Not part of this plan

Spec 2.5 and later, Module 3 onward, any real game adapter, acquisition of builds, and anything that needs a decision still open in
0006 and 0007. If a slice cannot be finished it is reported as not finished, not shown as working.

## Slice A, built 2026-11-04 (library folders and managed builds)

What was built, as planned: `sul-core::manager::ManagerService` (now `sul_app::manager::ManagerService`, decision 0010); nine commands (`manager_view`, `manager_add_root`, `manager_relink_root`,
`manager_forget_root`, `manager_import_build`, `manager_register_in_place`, `manager_verify_build`, `manager_activate_build`,
`manager_rollback_slot`); and the Folders and Builds panels on the Game Library page.

Calls made while building it (all inside the plan; say so if any should change):

- **A game's folder always comes from the library.** The page sends a game id; the command looks the game up and refuses an unknown game, or a
  game the last scan did not find ("scan again before using its folder"). A typed source path is never accepted.
- **Protection after a scan.** The library's install folders are protected at start-up and again after every scan, so a game found later is
  protected before anything is built near it. To test this without Windows the scan command was split: `scan` finds the system scanner and
  `scan_with` takes any scanner.
- **One operation at a time on the page.** A second click while one runs is ignored (the backend would make it wait anyway), every button
  is off while one runs, and the page says a copy cannot be cancelled once started and shows no progress.
- **The question is not the check.** Copy, record in place and stop listing ask first. The core refuses unsafe requests whatever the page sends.
- **A new line in the write-site list.** `crates/sul-core/tests/write_sites.rs` flagged the new IPC test file because it makes made-up folders in
  a temporary folder; it is listed with that reason. No production file gained a way to change files.

Still open from this slice: folders are typed, not picked (needs the dialog plugin and a permission, the owner's decision); no progress or
cancel for a large copy (needs core changes); no repair or migrate button.

## Slice B, built 2026-11-06 (mods, profiles, deploy, purge, undo)

What was built, as planned: the mod half of `ManagerService` (`manager/modding.rs`); eleven commands (`mods_view`, `mods_import`, `mods_verify`,
`mods_create_profile`, `mods_edit_profile`, `mods_plan_deploy`, `mods_deploy`, `mods_plan_purge`, `mods_purge`, `mods_undo_purge`,
`mods_purge_and_deploy`); and the Mods & Mod Builder page.

Calls made while building it (all inside the plan; say so if any should change):

- **The service owns the adapters.** `AdapterRegistry` now holds `GameAdapter + Send` adapters so it can live behind the service's one lock. A game
  with no adapter has no mod layout, so a preview, a deploy and Purge & Deploy are refused for it; a purge and an undo are ledger-based and need no
  adapter. No adapter for a real game exists, so in the app every deploy is refused today, and the page says so.
- **A previewed deploy is never trusted.** The page shows a preview and asks, but the core plans the deploy again when it runs and refuses anything
  unsafe or changed, whatever the page sends. A blocked plan cannot be confirmed on the page either.
- **Profiles may move builds only while not deployed.** A profile deployed in its build cannot be moved to another build until it is purged there,
  and it can only move to a build of its own game. (Related to the owner's 2026-11-04 answer that a build with mods deployed stays locked against moving until a purge; that answer is about builds, this rule is about profiles, so say if it should work differently.)
- **The "add to profile" picker offers the most recently imported version of each mod**, not the highest version number; the version is shown, and it
  can be changed on the profile afterwards.
- **The notes a person writes about a mod** (source, licence, game versions) are shown as their words and are not checked.
- **Mod layouts are validated at use, not only at registration.** The registry already refuses an invalid layout when an adapter is registered; the
  service checks again before every preview and deploy, so an adapter whose layout changes later is still stopped. A test with an adapter that turns
  invalid after registration covers it.

Still open from this slice: no real adapter (so deploying has never been tried on a real game); no conflict analysis; no way to choose which files
of a mod to deploy; no progress or cancel for a large copy; folders are typed, not picked.


## Slice C1, built 2026-11-07 (recipes and patches)

Slice C was split into C1 (recipes and patches, the builder panel) and C2 (external tools), so each could be tested and pushed on its own. This is C1. What was built, as planned: the builder half of `ManagerService` (`manager/building.rs`) and the saved-recipe list (`builder/book.rs`);
seven commands (`builder_view`, `builder_save_recipe`, `builder_plan_recipe`, `builder_run_recipe`, `builder_read_run`, `builder_verify_run`,
`builder_mod_files`); and the builder panel, which sits under the mods panel on the Mods & Mod Builder page (stacked panels, not tabs, as in slice B).

Calls made while building it (all inside the plan; say so if any should change):

- **A saved recipe has no remove.** Saving writes only the recipe list, atomically. A new recipe needs an unused id; a change must name the SHA-256 of
  the recipe it started from, so a stale window cannot overwrite a newer edit. The id of a saved recipe cannot change, and neither can its game or its
  name on the page (the id is made from the name once). There is no remove, as for profiles: every run keeps its own copy of the recipe it came from.
- **A preview writes nothing and a run is confirmed first.** The page shows what a run would build and asks; the core plans again when it runs. A blocked
  plan cannot be confirmed. A run goes only into the workspace folder of a mod library, never into a game or a build, and deletes nothing.
- **Previews and runs need an adapter.** Without one the core has no mod layout to judge a recipe's output, so both are refused, and a recipe for such a
  game can still be written and saved. No adapter for a real game exists, so in the app every preview and every run is refused today, and the page says so.
- **A runtime-code step is a note.** A recipe with one can be saved and is flagged on the page, but cannot be previewed or run.
- **`builder_mod_files` exists only to write patch steps.** A patch step names its file by path and SHA-256; the lookup lists some of a stored mod's files
  (the first 200 matches, with the number that matched) so the person need not work a hash out by hand.
- **Hunks are typed as text,** one per line: offset (decimal or 0x hexadecimal), old bytes, new bytes. The page checks the shape; the core checks the
  rest (order, overlap, same length, that the file has those bytes).
- **The question dialog scrolls inside itself.** Found when the page was loaded in a browser: a long preview could not be scrolled and its buttons were
  out of reach. The fix is in the shared dialog style, so it also applies to the questions of slices A and B.

Still open from this slice: no real adapter; no remove or rename for a recipe; no way to delete a run's workspace folder; no progress or cancel for a large
run; folders are typed, not picked. Slice C2 (external tools) and slice D (launch, catalogue, game detail) are not built.


## Slice C2, built 2026-11-07 (external tools)

The second half of slice C: the Tools panel, on the Mods & Mod Builder page under the builder panel. What was built, as planned: the tools half of
`ManagerService` (`manager/tooling.rs`); three small additions to the library (`recipe::run_folders`, which finds the two folders of a finished run;
`tools::list_run_records`; and `accept_change` taking the hash the owner was shown); eight commands (`tools_view`, `tools_register`, `tools_check`,
`tools_accept_change`, `tools_plan_run`, `tools_start_run`, `tools_poll_run`, `tools_run_records`); and `ui/src/lib/tools.ts` with
`ui/src/components/ToolsPanel.tsx`.

Calls made while building it (all inside the plan; say so if any should change):

- **SUL never copies, bundles or downloads a tool.** The owner installs a program and types its full path; SUL hashes the file once when it is recorded and
  otherwise leaves it alone. The version, licence and source are the owner's words and are not checked.
- **A tool works in one place only: the `files` folder of a finished recipe run** in a mod library. The page names the recipe, the library folder and the
  run; it never sends a path, and a place that is not a finished run (no record, no `files` folder, another recipe, a builds folder) is refused before
  anything else is asked.
- **A changed tool is not run.** Starting checks the program's file again and refuses if it is not the recorded one. Accepting a change needs a version
  the owner writes and names the hash a check showed them; it is refused if the file is the recorded one, is missing, or is no longer the file they were shown.
- **Nothing starts without two steps.** "Preview the run…" only plans and shows what would start (program, hash, folder, arguments); "Start the tool" asks
  again. The core plans again at the start and refuses a blocked plan whatever the page sends.
- **No environment variables are passed** (the page has no way to send them), so no secret can be put in one. Arguments are recorded as given: the page says
  not to put secrets in them. The "settings" a person types (name = value lines) are written into the record, not given to the program.
- **At most four tools at once, one per workspace.** A started tool is followed only while the app stays open. **SUL cannot cancel or confine a program it
  starts**: it can do anything the owner's Windows account can, including writing outside the workspace, and the preview and the page say so. A program still
  running when the app closes is no longer followed, so its record is never written.
- **A record is kept beside the run** (in a `.sul-tool-runs` folder in the run's folder, outside `files`, so it never looks like a change to the files), is never
  overwritten, and lists what was added, changed and removed inside the workspace. A folder that could not be compared is shown as that, never as "nothing
  changed". A record that could not be saved is still shown, with the reason. The page lists the 50 newest records of a run and says how many there are.
- **A tool that changes the run's files makes "Check files" on that run report them as changed.** That is the check working: the record says what the tool did.
- **The app's own constructor gives the service the real launcher** (`StdLauncher`); every other constructor, including the one tests use, starts nothing.
  So in the app, "Start the tool" really starts the recorded program. **No real tool has ever been run**: every test uses a launcher that starts nothing.
- **The two tools the spec names stay "Not investigated".** They are listed with what was read and what was not established; neither is bundled, set up or run.

Still open from this slice: no cancel, no timeout and no confinement for a started program; no real tool was ever run; nothing removes or renames a recorded
tool or a record; folders and program paths are typed, not picked; a run's workspace folder cannot be deleted from the app. Slice D (launch, catalogue,
game detail) is not built.

## Slice D1, built 2026-11-08 (launch and runtime)

Slice D was split into D1 (launch and runtime) and D2 (catalogue and game detail), so each could be tested and pushed on its own. This is D1. What was built, as
planned: the launch half of `ManagerService` (`manager/playing.rs`: `launch_view`, `launch_start`, `launch_refresh`) over the `RuntimeManager` that already existed;
three commands (`launch_view`, `launch_start`, `launch_refresh`); and `ui/src/lib/playing.ts` with `ui/src/components/PlayPanel.tsx`, shown on the Game Library
page under the managed-builds panel.

Calls made while building it (all inside the plan; say so if any should change):

- **One launcher, shared.** The Tools panel and the Play panel start programs through the same launcher object (`SharedLauncher`, a clone of one
  `Arc<Mutex<Box<dyn ProcessLauncher + Send>>>`). The app's constructor gives it the real launcher; every other constructor, including the tests', starts nothing.
- **The runtime is told about protected locations too.** `protect()` already told the service's own checks; it now also calls `RuntimeManager::set_protected`, so a
  program's output log is never written into a location protected after the manager was made.
- **A refusal is a record, not an error.** The core answers a refused start with a launch record whose outcome is `not_started` and its own sentence. The
  commands pass that record through, the page shows the sentence as the error and keeps the record in the history. The page decides no rule itself; its hold
  on the Play button (no adapter, build not ready, game already running) only saves a press, and the core decides again when it is pressed.
- **No confirmation question.** Play changes no file: it starts only the program the game's adapter names, inside a build that was checked. The question
  dialog is for actions that change or delete files.
- **Following a running game.** While one runs, the page asks every two seconds whether it has ended. A poll is skipped while a start or an earlier poll is
  still open; a failed poll is shown and the view is kept. A launch that ended while the page was open is reported once.
- **Output is opt-in.** The box "Keep the program's output in a log file" is off by default; when ticked the output is capped, passed through the redactor and
  written to the launch-logs folder, and the history row names the file.
- **The history is in memory.** The core keeps the last few dozen launches; the page shows the newest 25 and says how many are older. It does not survive closing
  the app.
- **The Steam Play button on a game card is unchanged** and is a different path (`launch_game_command`).

Still open from this slice: **no adapter exists for any real game, so Play is refused for every real game**; the game-file risk policy (`trust::policy`) is not
connected to launch; SUL cannot stop a program it started; the history is not kept across runs; nothing was run in a real window or with a real program. Slice D2
(catalogue and game detail) was built next, below.

## Slice D2, built 2026-11-09 (catalogue and game detail)

This is the second half of slice D. What was built, as planned: the catalogue half of `ManagerService` (`manager/cataloguing.rs`: `catalogue_view`, `game_detail`,
`catalogue_set_categories`, `catalogue_set_artwork`) over the `Catalogue` rules of spec 1.1 that already existed; four commands with the same names; and
`ui/src/lib/catalogue.ts`, `ui/src/components/GameDetailPanel.tsx` and `ui/src/components/CategoryChips.tsx`, on the Game Library page.

Calls made while building it (all inside the plan; say so if any should change):

- **The library names the games.** The commands take only a game id. They look it up among the games the library lists and pass `(id, display name)` to the
  service; an id the library does not list is refused, so no entry is ever made for a game nobody has seen and a name on the page is never one the page made up.
  A game the last scan did not find can still be labelled, because the library still lists it.
- **Artwork is a reference, not a copy, and it is not shown.** The service checks the path (a normal .png, .jpg, .jpeg or .webp file, not empty, not over 20 MB)
  and remembers it. It never copies, fetches or reads the file. Showing a local image in the app needs the asset protocol, which is a new Tauri permission;
  that is an owner decision (decision 0008's rule: no new plugin or permission without one), so the page says plainly that the image cannot be shown yet.
  *Since 2026-12-29 (D-212) the card shows it: SUL reads the file and hands the picture to the page, so no permission was needed. Since 2026-12-30 (D-228) the owner picks it in a window; the typed path and
  the command `catalogue_set_artwork` are gone, and what is no picture is told by its contents.*
- **An edit is saved before it is shown, and it returns both views.** `catalogue_set_categories` and `catalogue_set_artwork` answer with the game's detail and the
  category view as they are after the change, so the page replaces both together. A change that cannot be saved leaves the file and the screen as they were.
  The page makes one change at a time.
- **No confirmation question.** An edit changes only the owner's own labels in SUL's own state file, and Remove is undone by adding the name again. The question
  dialog is for actions that change or delete files.
- **The filter combines with the sidebar search by AND.** The sidebar's own rule (name, publisher, source) is unchanged; the category filter is applied on top of
  it, and the sentence above the grid says which filters are on. `Catalogue::search` (names, ids and categories) is not used by any page.
- **Only categories that a listed game carries are offered as filters.** A category kept for a game the library no longer lists stays in the saved file but gets
  no button, so a button never shows a count it cannot fill. A chosen category that no game carries any more is dropped, so the grid never goes empty by itself.
- **Categories are the same when they differ only in ASCII case**, as in the core; the first spelling is kept. The page repeats that rule only to save a press
  (a repeat is turned away on the page and nothing is sent); the core decides again.
- **The page asks again when the library's set of games changes** (after a scan), and a late answer for a game whose details were closed or replaced is dropped.
- **Reading never starts or polls anything.** The detail view is gathered from the builds, the adapter registry and the launch state already held; it does not
  ask a program whether it ended.

Still open from this slice (the image itself is shown since D-212): `Catalogue::search` is not connected to a page; a damaged `catalogue.json` stops the manager from opening and leaves the file
untouched (tested at the service level, not in the app); nothing was run in a real window or on a real disk.
