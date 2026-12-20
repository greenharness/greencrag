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
`greencrag check -C <relais> --surfaces <list>` shows no finding for the new key.
