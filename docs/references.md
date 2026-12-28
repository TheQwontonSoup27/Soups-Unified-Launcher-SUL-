# References: moved to the shared list

Since 2026-12-28 the one list of links and sources for all of the owner's projects is `REFERENCES.md` in the shared repository:
https://github.com/TheQwontonSoup27/AI-Information-Handoff-Repository

This repository keeps no copy (D-199). Search that file for a source and add new links there. Where an older document says
"`docs/references.md` section 14", read that section of the shared file: the section numbers are the same.

To run the link check, clone the shared repository beside this one, then run `cargo test -p sul-core --test references`.
It fails when a document here carries a web address that the shared list does not contain. Without the clone the check is skipped
and says so.
