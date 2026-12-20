---
status: active
plan-id: p-f307-session-state-label
ticket: decisions:follow-ups/f307-greencrag-session-state-surface-label
repos: [greencrag]
---
# Label `cli:relais native session-state` in the P6 surface list

## Goal
t24 found `cli:relais native session-state` (hook plumbing, relais t26) as a surface with no label. Add it to the pinned P6 list as `| infra:work-programme-tickets`.

## Phases
1. Add the line after the other `cli:relais native` keys in `docs/plans/2026-12-05-greencrag-build-plan.p6-surfaces.txt`; run `greencrag check --surfaces` on that list against relais.

## Verification
Observed 2026-12-20: `greencrag check -C <relais at 81714901f>` prints `ok`. `check --surfaces docs/plans/2026-12-05-greencrag-build-plan.p6-surfaces.txt` gives the same 7 findings before and after the line (`surface-unknown` `programme adopt`; `surface-unmapped` `programme launch`, `launches`, `wait`, `watch`, `capacity`, `plugin:classic.UserPromptSubmit`), none for `cli:relais native session-state`.
