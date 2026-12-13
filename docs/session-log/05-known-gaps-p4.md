# SESSION LOG ARCHIVE 05: known gaps, part 4 of 4

Moved word for word from docs/SESSION_STATE.md on 2026-12-13; nothing was cut. This is history: where it disagrees with docs/SESSION_STATE.md or docs/boot/, those win.

Previous: 05-known-gaps-p3.md | Next: 06-proposals-p1.md | Index: README.md

---
41. **The whole plan still says "Rust", "crate" and "cargo xtask" (284, 146 and 106 times in the architecture alone).** It describes stage 0 until Stage 4 rewrites each chapter; a reader who skips the top of this file or `CLAUDE.md` will misread it.
42. **The free-compute figures are unconfirmed (decision 0020 section 5, references section 10).** They come from two comparison articles and one programme page read through a summarising fetch; the two articles disagree on Lightning AI's credit; the TPU Research Cloud page does not say whether an individual qualifies. Nothing is signed up for or applied for. Colab's own FAQ was read on 2026-12-06 (free sessions at most 12 hours, not guaranteed, free GPU types not listed); **Kaggle's own pages could not be read** (they returned no body, again on 2026-12-07); four 2026 guides now agree on about 30 GPU hours a week, two T4s, 12-hour sessions and a Saturday reset, but all are second-hand (decision 0022 section 3). Whether a notebook can run a custom GPU program is unmeasured: the owner is to run `docs/investigations/free-compute-smoke-test.py` and paste the output back.
43. **The survey's numbers are second-hand (D-170).** All 116 pages in `docs/references.md` section 11 were read through a summarising fetch (a model-written answer about a stored copy dated 2026-09 to 2026-12), not as raw text; Amazon's own announcement page failed to load; Ergo's licence was read as a summary; the Qwen and Kimi licence-file addresses were not recorded. Any figure the plan relies on is re-read on its primary page first. The investigation's section 7 lists ten things that could not be established.
44. **Nothing in Ch. 18 has been compiled, run or benchmarked.** The syntax sketch, the budget rules and the backend choice are designs; the bake-off, the GPU smoke test on free notebooks and the bridge test are the first measurements (Ch. 18 sections 18.8 and 18.11).

