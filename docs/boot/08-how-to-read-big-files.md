# Card 08: how to read big files in small windows

**The rule.** Never load a big file whole. Find the part with `grep` or a heading search, then read a window of 3,500 characters or less (about 1,000 tokens; a guess, see card 00). Cut every command's output to 3,000 characters or less (`| head -c 3000`). Take notes, then drop it.

**Watch for long lines.** The decision log and the old session log have single lines of 2,000 to 7,000 characters. A request for "40 lines" can be 100,000 characters. Check first: `awk 'length>3000{print NR": "length($0)}' FILE`. Read by character window when lines are long.

**Commands (bash first, PowerShell second).**
- List headings with line numbers: `grep -n "^## " FILE` / `Select-String -Path FILE -Pattern '^## ' | ForEach-Object { "$($_.LineNumber): $($_.Line)" }`
- Read lines A to B: `sed -n 'A,Bp' FILE` / `Get-Content FILE | Select-Object -Skip (A-1) -First (B-A+1)`
- Read 3,500 characters from character START: `tail -c +START FILE | head -c 3500` / `$t = Get-Content -Raw FILE; $t.Substring(START, [Math]::Min(3500, $t.Length-START))`
- Find a word with context: `grep -n -i "word" FILE | cut -c1-200` / `Select-String -Path FILE -Pattern 'word' | Select-Object -First 20`
- File size in characters: `wc -c FILE` / `(Get-Content -Raw FILE).Length`

**`SUL-ARCHITECTURE.md` (about 1.1 million characters, 14,800 lines; never open it whole).** Lines 1 to 26 are the Chapter Index: a table of chapter, start line and end line. Read those 26 lines. Pick one chapter. A chapter can still be over 1,000 lines, so list its headings first: `awk 'NR>=START && NR<=END && /^#{2,3} /{print NR": "substr($0,1,100)}' SUL-ARCHITECTURE.md`. Then read one section at a time. Ch. 18 is Soup Code; Ch. 19 is Soup Models; `SOUP-LEGEND.md` is the reader's legend for Ch. 18.

**`SUL-DECISIONS.md` (about 215,000 characters; append-only).**
- Entries from D-143 onward start with `### D-NNN — title`. Older ones start with `D-NNN · title`.
- Find one: `grep -n "^### D-180" SUL-DECISIONS.md`, then read from that line to the line before the next `### `: `awk -v s=LINE 'NR>=s{ if(NR>s && /^### D-/) exit; print }' SUL-DECISIONS.md | head -c 3500`.
- Card 10a lists D-160 to D-204 with their line numbers. Because the file is append-only, those line numbers stay valid.
- Longer reasoning for most decisions is in a decision note: `docs/decisions/00NN-*.md` (card 10b lists 0020 to 0031). Notes have numbered `## ` sections; read one section.

**`SUL-LEDGER/*.md`.** Five files (`gates`, `baselines`, `failures`, `guards`, `releases`). Use `grep -n "^#" FILE` for their headings and read one entry. A gate id looks like `A.150`; search for it with `grep -n "A.150" SUL-LEDGER/gates.md`.

**`SUL-BRIEF.md` (about 50,000 characters).** Repo map, identity, release ladder, hardware envelope. Read the heading list, then one section.

**Other big files. Search only, never read whole.** the shared `REFERENCES.md` (links with licences, sorted by function; search with its `tools/find.py`; `docs/references.md` says where it is), `docs/capability-matrix/README.md`, `docs/investigations/*.md` (card 09 lists them with sizes).

**The session log.** `docs/SESSION_STATE.md` is the short front page. History is in `docs/session-log/`, in files of about 7,500 characters or less (read them in windows, never whole), with an index in `docs/session-log/README.md`.

**Taking notes as you go.** After each file or window, write at most five lines to your harness memory: what it was, the one or two facts you need, and where to find more. Then drop the text. If you need a fact again, re-open the window; do not carry it.

**If a window cuts a sentence in half.** Read the next window and join them. Do not guess the missing words.

Full text: `CLAUDE.md` ("Source of Truth & Scoped Reading Rules").
Next card: 09.
