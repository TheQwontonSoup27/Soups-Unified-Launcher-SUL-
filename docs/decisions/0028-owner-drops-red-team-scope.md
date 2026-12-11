# 0028 — The owner drops red-team, pentest and person-finding tooling from the plan (D-179)

Date: 2026-12-10 (evening). Documents only; no change to the frozen Rust workspace.

## 1. What the owner said

In his message of 2026-12-10, 21:49 Toronto, asking Claude to pick the project up from where the last session left off, the owner wrote that he is not working with red-team or penetration-testing exploit code, malware samples, or anything designed to test against malicious programs; that an earlier assistant and he had discussed it; and that he is dropping it from the plan entirely. He does not want to break any terms of service. If anything discussed turns out to need that kind of content, Claude is to flag it and the item is skipped.

## 2. What changes

- D-177 and D-178 (decisions 0026 and 0027) are superseded by D-179. They recorded a disagreement; there is none now. Their text stays, because the ledger is append-only.
- The 24 links in `docs/investigations/owner-links-2026-12-08.md` section 6 stay in `docs/references.md` section 12 (the owner asked for every link to be kept) with the reason "out of scope by the owner's choice". Nothing is built, wired or adapted from them. That includes the person-finding tools and the Wi-Fi tools.
- The owner's terms-of-service rule is now standing: when a link, source or feature would break a provider's terms, Claude documents the link and does nothing with it, and says so.
- `CLAUDE.md`, `docs/SESSION_STATE.md`, the proposals document and Ch. 16 §16.20 carry the new wording.

## 3. What does not change, and one question for the owner

Ch. 16 §16.20 ("How SUL finds its own bugs") stays. It names `cargo audit`, `cargo deny`, `cargo fuzz` on SUL's own parsers, `cargo clippy`, `cargo geiger` and sniffnet's view of SUL's own network use. Those check SUL's own code and dependencies and contain no attack code, so Claude reads them as outside what the owner dropped. They remain a proposal (item 29 of the Stage 3 sweep): the `xtask` and CI wiring is not built.

**Question for the owner:** keep §16.20 and its planned wiring, or remove it too. Claude's recommendation is to keep it: it is ordinary development hygiene and it is what finds SUL's own crashes before release.

## 4. Where things stand after this entry

Stage 2 (Ch. 19) is written; Stage 3 is a list of 33 proposals waiting for the owner to choose and order them; Stages 4 to 6 are not started. See `docs/SESSION_STATE.md`, "Next".
