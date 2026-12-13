# SESSION LOG ARCHIVE 06: proposals, part 1 of 1

Moved word for word from docs/SESSION_STATE.md on 2026-12-13; nothing was cut. This is history: where it disagrees with docs/SESSION_STATE.md or docs/boot/, those win.

Previous: 05-known-gaps-p4.md | Next: 07-next-p1.md | Index: README.md

---
## Proposals waiting for the owner

Decision `docs/decisions/0013-nosignups-web-lookup-digest-archive-notation.md` (2026-11-25; **proposal only: no D-number, no code, no spec text changed**). Six proposals, each acceptable or droppable on its own:

- **P1** exact token counts with `kitoken` (already decided, D-146) in the pack-load modal, excerpt budgets and CI budget checks.
- **P2** SDN, a dense notation the model reads (a lossless view of the data, never the stored form; switched on per profile only if SUL's own eval shows it is not worse than JSON).
- **P3** the lookup ladder (session, archive, cache, live, `camofox`) and fetch-side token savers (revalidate with conditional requests, ask for Markdown first, pre-warm patch notes while no game runs).
- **P4** the AI-only archive, working name `.sularc` (signed, append-only, memory-mapped index, `zstd` blocks, "as of" time travel, WARC/WACZ export), reusing the A.186 search engine; A.58 keeps the short-lived verdicts, the archive keeps the long-lived sources.
- **P5** the scoped daily digest, built in CI and delivered through the existing hive fetch (no new network surface); "the whole internet every day" is not possible and the record says why.
- **P6** share-safe diagnostic bundles (a rule table extending `redact_text`; the one proposal I would start now, with `sul-crash`).

**Answered 2026-11-25 (D-156, decision 0013 section 9):** Q1 three layers (P5 planned for R2); Q2 an own client in `sul-net`, declared as a new surface when built; Q3 the notation is measured-only; Q4 continue the R0 order. **Still proposals (not asked):** P1, P3 (a), (d), (e) and P4. **Still open, asked before any R2 work:** the archive container, the daily size budget, release placement of P3 to P5, and the Wikipedia text licence (unconfirmed). P1 comes up again at R0 layer 6.

