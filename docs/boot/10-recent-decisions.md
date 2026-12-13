# Card 10: recent decisions, with line numbers

`SUL-DECISIONS.md` is append-only, so these line numbers stay valid; new entries go at the end. To read one entry see card 08. The most important now: **D-179** (red-team class dropped by the owner), **D-181** (defence-only replacement map), **D-182** (Rust, Tauri, React live; Soup Code stays), **D-183** (the 2026-12-12 answers and fixes).

## D-160 and later (line in `SUL-DECISIONS.md`: title)

- D-160 (line 1763): `sul-crash`: panics are recorded scrubbed, dumps are confined and rotated, the third panic degrades, and a diagnostic bundle ships only what the own...
- D-161 (line 1770): `sul-compat`: the compatibility validator reads a configuration against the cross-cutting rules, reports what it could not check, and never repeats ...
- D-162 (line 1777): `sul-toggle`: every toggle is classified in the binary and only ever resolved to off, a rejected configuration changes nothing, and the table is a s...
- D-163 (line 1784): `sul-ipc`: the ring between processes is one protocol over a `Region` trait with one producer and one consumer, a message is published after it is w...
- D-164 (line 1791): Soup Code: SUL is written in its own language family, built from the ground up and tailored to each job; Rust is stage 0 only (2026-12-05)
- D-165 (line 1798): Soup Models: SUL's AI is its own, trained from scratch, built for the smallest footprint and the fewest tokens, on free compute first (2026-12-05)
- D-166 (line 1805): The plan is rewritten for Soup Code in stages; the Rust build of R0 is frozen, and the Rust workspace becomes stage 0 and the executable specificati...
- D-167 (line 1812): Rejected and parked ideas: obsolete ones stay declined, structural and licence refusals stay, the rest are re-planned compatibly (2026-12-05)
- D-168 (line 1819): The owner's answers on decision 0020: adopt where existing code is better, share the banner only where it does not hinder, the name .soup, a readabl...
- D-169 (line 1826): Soup Code design (Stage 1): Ch. 18 and the reader's legend (2026-12-06)
- D-170 (line 1833): Amazon Ergo and the open-source survey: adopt, mimic or ignore (2026-12-06)
- D-171 (line 1840): The owner's answers on Ch. 18: approved as Claude sees fit; design for the owner's machine first, then step down; Kaggle's limits measured by a test...
- D-172 (line 1847): The owner's answers of 2026-12-07: the rig is the design target, no licence for now with a contact notice, the go for Stage 2 (2026-12-07)
- D-173 (line 1854): The three-way trial rule: own, original and fastest, built side by side when it is unclear whether to write or adopt (2026-12-08)
- D-174 (line 1861): The licence ledger; "do not force open source"; licence refusals re-applied as trials with a ship gate (2026-12-08)
- D-175 (line 1868): The 298 links of 2026-12-08, Composio, and the missing handoff (2026-12-08)
- D-176 (line 1875): Stage 2: Ch. 19 Soup Models, designed for the owner's rig (2026-12-09)
- D-177 (line 1882): Pentest, red-team and person-finding tools held out of SUL, including a self-test lab; a private, unsold copy recorded (2026-12-09)
- D-178 (line 1891): The pentest/red-team hold renewed against the owner's insistence; Ch. 16 §16.20 written (2026-12-09/10)
- D-179 (line 1899): The owner drops red-team, pentest and person-finding tooling from the plan entirely (2026-12-10)
- D-180 (line 1909): The owner's answers of 2026-12-10 evening; the offensive `sul-security-toolkit` found in the inherited plan and declined under D-179; the defensive ...
- D-181 (line 1921): The owner accepts dropping security features if effectiveness is kept and security improves; the defence-only replacement map (2026-12-11)
- D-182 (line 1932): Rust, Tauri and React are the live build; Soup Code stays as version A of the three-version trial; the compiler, the operating system and the own ba...
- D-183 (line 1941): The owner's answers of 2026-12-12: the dependency fixes applied, MPL-2.0 allowed for five crates, the D-181 questions answered, agents act on instru...

## Decision notes 0020 to 0030 (`docs/decisions/`)

- `0020`: 0020 — Soup Code and Soup Models: SUL in its own language, with its own AI, from the ground up
- `0021`: 0021 — Soup Code design (Stage 1) and what Amazon Ergo and open-source projects change
- `0022`: 0022 — The owner's answers on Ch. 18 (2026-12-06): approval, the machine to design for, Kaggle's limits, the licence options
- `0023`: 0023 — The owner's answers of 2026-12-07: the rig is the target, no licence for now with a contact notice, the go for Stage 2; and how GPU tests ca...
- `0024`: 0024 — The owner's message of 2026-12-08: 298 links, the three-way trial rule, "do not force open source", and re-applying licence refusals
- `0025`: 0025 — Stage 2: Soup Models (Ch. 19), designed for the owner's rig
- `0026`: 0026 — The pentest/red-team tools held out of SUL (D-177); the opening of Stage 3's proposal sweep
- `0027`: 0027 — The pentest/red-team hold renewed (D-178); Ch. 16 §16.20 written
- `0028`: 0028 — The owner drops red-team, pentest and person-finding tooling from the plan (D-179)
- `0029`: 0029 — The owner's answers of 2026-12-10; the offensive toolkit flagged and declined (D-180)
- `0030`: Decision 0030: the owner's answers of 2026-12-12, the dependency fixes, how agents are audited, the text the AI reads, the own coding AI

Full text: the files named. Older decisions: `grep -n "^### D-" SUL-DECISIONS.md` and the older `D-NNN ·` lines (card 08).
Next card: 11.
