---
status: active
plan-id: p-f493-surface-list-pin
ticket: decisions:follow-ups/f493-greencrag-surface-list-drift-unmapped
repos: [greencrag]
---
# Move the P6 surface list's pin to relais f51297b7c8

## Goal
`greencrag check --surfaces` on the pinned P6 list reports seven findings at relais `81714901f`. Move the pin to the last commit still named relais, `f51297b7c8` (the next, `022f7463ec`, renames the binary and every key to `greenlift`), so the list reports no unknown or unmapped key, or names what stays unmapped and why.

## Phases
1. Regenerate the `cli:` keys with `surfaces_cli.py` at the pin (100 keys), keep the labels, add `plugin:session.attach`, and label the 14 keys no feature owns `| unmapped:…` (decided-by: agent (ADR-0080): labelling them `infra` would be a mapping choice; `unmapped` records the gap and relais files the Scenarios).
2. Run `greencrag check --surfaces <list> -C <relais at f51297b7c8>`; expect 0 errors.

## Verification
The command above exits 0. A plan-only change to a text list: no code, no test.
