# References: moved to the shared list

Since 2026-12-28 the one list of links and sources for all of the owner's projects is `REFERENCES.md` in the shared repository:
https://github.com/TheQwontonSoup27/AI-Information-Handoff-Repository

This repository keeps no copy (D-199). Do not read the whole list: search it when you need a tool, library or licence check
(`python3 tools/find.py <words>` in that repository), and add new links to the section that matches what they do.

The list is sorted by what things do, so it has no numbered sections. Where an older document here says
"`docs/references.md` section 14", find the entry by its name, or read the old layout there with `git show c7e0053:REFERENCES.md`.

To run the link check, clone the shared repository beside this one, then run `cargo test -p sul-core --test references`.
It fails when a document here carries a web address that the shared list does not contain. Without the clone the check is skipped
and says so.
