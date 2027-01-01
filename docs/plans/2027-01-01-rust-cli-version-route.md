---
canonical: decisions:docs/plans/2027-01-01-rust-cli-version-route.md
phases: [1, 2]
ticket: decisions:follow-ups/f542-rust-cli-family-version-route
canonical-plan-id: p-01MB80X49E6QJGQ1X0TWT43ZBZ
status: active
---
Part of [Rust CLI version route](https://github.com/fredericrous/decisions/blob/main/docs/plans/2027-01-01-rust-cli-version-route.md).

## Code review

- greencrag: platform (backend, lang:rust, unix, tui left out: only CI YAML, a signer line, a spec file and a version bump)

## Implementation review
- implementation-review (opus): approve after two deltas. Fixed: version test kept out of the exempt gate, its step logged and guarded.
- platform (sonnet): approve after two deltas. Deliberate: the signing key is a plain repository secret, as grh's; filed as a follow-up.
