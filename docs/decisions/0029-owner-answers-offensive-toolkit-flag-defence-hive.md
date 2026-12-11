# 0029 — The owner's answers of 2026-12-10; the offensive toolkit flagged and declined (D-180)

Date: 2026-12-10 to 11. Documents plus one configuration file at most (section 4); the frozen Rust workspace is untouched.

## 1. The owner's answers

1. **Finish the plan rewrite first**, compiler code after. The `soupc` first slice is not started; it joins the Stage 6 plan.
2. **First Stage 3 pick: the self-checks** (proposals 29 and 26).
3. **Keep Ch. 16 section 16.20 and everything with no attack code.** The application was never meant to attack. He will not ask Claude again to break a provider's terms or to write code usable maliciously (his words, paraphrased).
4. **Design a defensive hive** that creates and updates a record of breach types and programs and what to do in response. Written as proposal 34 in the Stage 3 part 2 document, section 3.

## 2. The flag (D-180 item 5)

Reading Ch. 14, Claude found `sul-security-toolkit` in the plan inherited from the supplied spec: Shannon (an autonomous, exploit-driven pentester), wrappers for hashcat, nuclei and mitmproxy, a WiFi audit tool, WASM isolation to contain them, automated remediation of their findings, and the switches around them. 74 mentions in the architecture, gate rows A.141, A.142, A.163, A.184, A.151, release R3. No code, configuration or test exists for it. It is the class D-179 dropped, so it is declined; A.193 (offline spyware indicator scan) is defensive and stays; A.150 and Ghidra MCP are the owner's to decide. The full table is in section 1 of the Stage 3 part 2 document. **No text was deleted**: the ledger is append-only and the chapters are rewritten in Stage 4, the Brief and ledger in Stage 5.

## 3. What this changes for the stages

Stage 4 must remove the declined module from Ch. 1, 8, 12, 14, 15 and 16, and Stage 5 must mark gate rows A.141, A.142, A.163, A.184 and A.151, the matching guards and Tier 1 events superseded, then re-run `cargo xtask release-check` (it reads gate ids from the ledger and the Brief's R3 line). Both are listed in `docs/SESSION_STATE.md`.

## 4. Self-checks status: the first real run of `cargo deny` on SUL's own tree (2026-12-11, in the container)

A `deny.toml` is now in the repository root (Windows target only; permissive licences only, per the licence ledger). `cargo-deny` 0.22.3 was installed in the container and run as `cargo deny --workspace check` against the committed `Cargo.lock` and the public RustSec database as fetched that day. **It exits 7 (fails): the dependency tree has real findings.** Nothing was changed to hide them and **no dependency was updated** (the lockfile belongs to the frozen workspace; updating it is the owner's go).

| Check | Result | What it is |
|---|---|---|
| sources | pass | Only crates.io; no unknown registry or git source |
| advisories | **9 reports** in 6 crates | `time` 0.3.45 (RUSTSEC-2026-0009), `quick-xml` 0.38.4 (0194, 0195), `url` 2.5.8 (0592), `cookie` 0.18.2 (0594), `curve25519-dalek` 4.1.3 (0620, under `ed25519-dalek`, which `sul-trust` uses for signatures), `serde_json` 1.0.154 (0649, 0650, 0659). The tool's own fixes: `time` 0.3.47, `url` 2.5.9, `cookie` 0.18.3, `serde_json` 1.0.156 or 1.0.157; the others were not read out. Whether SUL's own use reaches each flaw was **not assessed**; the `curve25519-dalek` one concerns an AVX-512 code path and whether SUL's build uses it was not checked |
| yanked | **4 crates** | `serde` 1.0.229, `serde_core` 1.0.229, `serde_derive` 1.0.229, `pin-project-lite` 0.2.17: the lockfile pins versions their authors withdrew |
| licences | 5 rejected | `MPL-2.0` (weak, file-level copyleft) in `cssparser`, `cssparser-macros`, `selectors`, `dtoa-short` (through Tauri's `dom_query`) and `option-ext` (through `dirs`). All five come in through Tauri. **Owner decision pending**; the file leaves MPL-2.0 off the allowed list on purpose. `CC0-1.0` and `BSL-1.0` (both permissive) were allowed |
| bans | 5 errors, 16 duplicate-version warnings | The errors, one per crate (9 wildcard dependencies in all): `sul-metrics` (1), `sul-ring` (1), `sul-trust` (2), `sul-wire` (2) and `xtask` (3), reported because no workspace crate is marked `publish = false` |

**Not done, waiting for the owner:** (1) updating the lockfile for the advisories and yanked crates (a `cargo update -p ...` for the named crates, then the full workspace tests and Windows CI as proof); (2) the `MPL-2.0` decision; (3) `publish = false` on the workspace crates (one line each); (4) putting `cargo deny check` into CI, which would be red until (1) to (3) are done. The tool run is not yet an `xtask security-audit` subcommand.
