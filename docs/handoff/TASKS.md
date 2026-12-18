# TASKS: the board

Only the owner moves a task to Now. Cards are in `docs/handoff/tasks/` (template: `tasks/TEMPLATE.md`). Keep this file under 4,000 characters: when Done passes five lines, drop the oldest line (its card stays in `tasks/` with status done).

Line format: `T-NNN | title | assigned: flint, inkling or either | status | card path`

## Now (at most one per model)
(none)

## Next (in order; written by Claude on the owner's request)
T-001 | segment file names (pure functions, crash-safe clips) | assigned: either | next | docs/handoff/tasks/T-001.md
T-002 | segment folder scanner (new crate `sul-clip-fs`; after T-001) | assigned: either | next | docs/handoff/tasks/T-002.md
T-003 | which codecs to offer (AV1 only where the GPU can encode it) | assigned: either | next | docs/handoff/tasks/T-003.md
T-004 | timeline markers | assigned: either | next | docs/handoff/tasks/T-004.md
T-005 | overlay layout rules (new crate `sul-overlay`; the AI cannot hide the safety lights) | assigned: either | next | docs/handoff/tasks/T-005.md
T-006 | OCR template file: read and check (after T-005) | assigned: either | next | docs/handoff/tasks/T-006.md
T-007 | OCR permissions and the reading light (after T-005) | assigned: either | next | docs/handoff/tasks/T-007.md
T-008 | who may do what by voice (new crate `sul-voice`; locked actions are never delegated) | assigned: either | next | docs/handoff/tasks/T-008.md
T-009 | emergency help rules (after T-008) | assigned: either | next | docs/handoff/tasks/T-009.md
T-010 | the learning governor: live or after the session (after T-008) | assigned: either | next | docs/handoff/tasks/T-010.md
T-011 | match profile file (after T-005 and T-006) | assigned: either | next | docs/handoff/tasks/T-011.md
T-012 | match tracker (after T-011) | assigned: either | next | docs/handoff/tasks/T-012.md
T-013 | the message for one Discord post (new crate `sul-post`) | assigned: either | next | docs/handoff/tasks/T-013.md
T-014 | when a Discord channel may be tried (after T-013) | assigned: either | next | docs/handoff/tasks/T-014.md
T-015 | read Steam's owned-games answer (new crate `sul-stats`) | assigned: either | next | docs/handoff/tasks/T-015.md
T-016 | read Steam's achievements answer (after T-015) | assigned: either | next | docs/handoff/tasks/T-016.md
T-017 | join Steam's files with the web service (after T-015) | assigned: either | next | docs/handoff/tasks/T-017.md
T-018 | days, hours per game and per month (after T-015) | assigned: either | next | docs/handoff/tasks/T-018.md
T-019 | keep a Steam key out of the logs (`sul-trust`, `sul-core`) | assigned: either | next | docs/handoff/tasks/T-019.md

## Blocked (waiting on the owner or on a result)
(none)

## Done (last five)
(none)
