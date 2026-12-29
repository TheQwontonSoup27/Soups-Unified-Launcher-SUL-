# TASKS: the board

Only the owner moves a task to Now. Cards are in `docs/handoff/tasks/` (template: `TEMPLATE.md`). Keep this file under 4,000 characters: when Done passes five lines, drop the oldest line (its card stays, status done).

Line format: `T-NNN | title | assigned: flint, inkling or either | status | card path`

## Now (at most one per model)
(none)

## Next
The queue is `docs/BUILD-ORDER.md` (D-202). Write a card only when work is given to another model.

## Backlog (ideas, not cards yet)
lutcore, ways to use it, B-1 to B-9: `docs/decisions/0038-lutcore-ternary-cpu-engine-backlog.md`
kimi-k3-in-c, ways to use its ideas, K-1 to K-11: `docs/decisions/0039-kimi-k3-in-c-streaming-backlog.md`

## Blocked (waiting on the owner or on a result)
(none)

## Done (last five)
T-001 to T-036 except T-010 (replaced by T-023) | the tested rules, now in SUL's crates | Claude | done 2026-12-29 | docs/handoff/tasks/
