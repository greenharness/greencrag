---
canonical: decisions:docs/plans/2026-12-26-rust-repos-take-mode-job.md
phases: [3]
ticket: decisions:rnd-ci-rollout/t03-migrate-rust-github
canonical-plan-id: p-01MAQVYP50MFZB444WCP9MMQDE
status: done
---
# The Rust repositories take the mode job (greencrag)

Part of [The Rust repositories take the mode job](https://github.com/fredericrous/decisions/blob/main/docs/plans/2026-12-26-rust-repos-take-mode-job.md).

## Code review

- greencrag: platform (the rest left out: one workflow file, no Python)

The branch also refreshes the vendored decisions pack and the generated
`AGENTS.md` block, both behind when it started: a refresh rides the change at
hand, never a sweep of its own.

## Implementation review

- implementation-review: approve; its one finding fixed (the line above). 99k tokens, 50 s.
- platform: approve, no finding. 61k tokens, 29 s.

## Outcome

- #9 merged as `cd5b77c` on `greensummit/push-gate` `success`, with `rust`, `msrv`, `scripts` and `main-tests` skipped on the pull request.
- Main's run 51905999308 passed every job and posted `greensummit/main-tests` `success`, `main green`.
