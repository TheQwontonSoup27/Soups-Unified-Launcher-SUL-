# Decision 0040: Helium (Gemini) joins as planner and light coder

Date: 2026-12-29 (Toronto); the owner's answers are from 2026-12-26. Records D-200 (`SUL-DECISIONS.md`). Documents and one small tool in another repository; no launcher code was written.

## 1. What the owner said

2026-12-26 (spelling tidied): "before you are finished with a file, add it to a handoff to send to me to then send to helium on gemini, you will then give helium skills to update or create or edits based on edits and such you find important to harness with helium while its planning and lightly coding the mod and all of its modules ... as long as we update handoffs and keep consistency in whats changed and whats not, we will be fine working like this."

Claude asked what that left open. His answers: Helium "plans and codes small, Claude reviews" (Flint 1.1 and Inkling 2 Mini keep the big code cards); the handoff is "one file I upload each time"; the skills come both as files and as a short block for a Gemini Gem; and the same method serves SUL and a second, private project of his.

2026-12-28: he set up one shared place for the links and handoffs of all his projects (D-199), and that repository is private.

## 2. The design

- **Where it is.** Everything is in the shared repository `AI-Information-Handoff-Repository`, one copy: `helium/README.md` (how it works), `helium/GEM-BLOCK.md` (Gem text), `helium/MANIFEST.md` (finished work: what changed, what did not, Helium's job, state), `helium/projects/` (one file per project), `helium/returned/` (packets waiting for Claude) and `.agents/skills/` (eight skills). Nothing about it is copied here.
- **The skills:** update-from-changes, create-a-file, edit-from-edits, plan-a-module, light-coding, check-a-change, keep-it-consistent, return-packet. They hold no project facts; those are in the project files.
- **In the Gemini app** Helium sees only one uploaded file. `tools/helium_bundle.py sul` builds it: the task, the project file, the instructions, the skills, the open manifest rows, the core rules with the baton and board, and the files the rows name (whole, or as line ranges).
- **In Google Antigravity** Helium can open the folders and run commands. The skills use the folder and format that Antigravity's documentation names (read 2026-12-29).
- **For SUL Helium never commits**, in either place. It hands back a return packet; Claude checks it, runs the checks, applies it and commits with `Agent: Helium (Gemini), applied by Claude`.

## 3. Claude's calls (the owner can overrule each)

1. One copy in the shared repository. An earlier draft kept a master copy here; it was never pushed.
2. A bundle stops at 150,000 characters. Google's help page gives his plan a window of 1 million tokens (read 2026-12-29), so this is a choice for short, well-read uploads and not a limit of Gemini.
3. The bundle builder is a small Python script, like the other tools in that repository, so he can also run it himself.
4. Helium never deletes: it proposes, Claude and the owner decide.
5. This repository is public, so nothing about his private project is written here.

## 4. Open

- Helium's first job. The project file lists three for SUL: check cards T-001 to T-004 for gaps, turn one backlog idea into cards, or plan the `toml` move (note 0041).
- Whether the skills load as expected in his Antigravity. Not tried: it runs on his PC.
