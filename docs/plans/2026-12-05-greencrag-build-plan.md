---
status: active
plan-id: p-01M93Y612A9SFV5A49KFFQNXGR
branch: feat/scaffold
repos: [greentopo, greencrag, decisions]
adrs: [ADR-0093]
---
# greencrag build plan (feature-map programme, first build)

## Review panel
📄 Full reviews: [greencrag build plan reviews](2026-12-05-greencrag-build-plan.reviews.md)
👉 **Decide:** go-ahead to create the `greenharness/greencrag` repo and file the greentopo follow-up (P0); ships GitHub, brew and crates.io per ADR-0093.
📍 greentopo, greencrag, decisions · 7 phases · 3 PRs · next: P0 go-ahead, then P1 and P2. Panel: backend, rust, unix, tui, po, architect, platform (sonnet).
**Changed by review:** P6 now runs before the P5 release; unknown-id exit code 4, SIGPIPE and human output specified; greentopo-core contract widened.
**Verdicts:** 7 approve-with-changes; 17 carried; words 705 → 903 (×1.28); remove 0, merge 0.

## Picture
```
 relais features/*.md --read--> greencrag (new, Rust)
                                 |- check       lint, 16+2 checks
                                 |- for <path>  --json for/1
                                 '- show <id>   --json show/1
 greentopo-core (parse, glob, Finding) <--depends-- greencrag
 greentopo CLI (ADR lookup)            <--queries-- greencrag
 later: greenbelay brief block, greenlift --read--> for/show
```

The picture shows greencrag reading relais's feature files and answering
three commands, with greentopo below it and two later readers above.

## Context
ADR-0093 (`harness.feature-map`) makes `features/<id>.md` a fleet format; its owner is
`greencrag`, a Rust crate in a new repo `greenharness/greencrag` (t08). Research is done
(t01–t18, `decisions/docs/programmes/feature-map/map.md` Handoff): relais has 16 feature
files (PR #716) but no tool reads them. The map's "not built, in order": greencrag crate
(this plan), then lint + `for`/`show` (in this plan, as phases), then the greenbelay drift
block (separate plan), then t10 pilot measure (blocked until both).
Goal: a relais maintainer runs `greencrag check` and gets file:line findings, and `for <path> --json` names the owning feature; released as 0.1.0 after P6. Measures: false-positive rate of `check` on relais (hold if above 1 in 4), unexpected P6 findings (0), share of the last 20 merged relais PRs' changed files `for` maps.

## Scope / out of scope
In: greentopo prerequisite, greencrag repo, format parser, 16-check lint + `code-overlap` +
surface-Scenario check, `for`/`show` with `greencrag.for/1`/`show/1`, release pipeline, grh pin.
Out: greenbelay block (t18), greenlift reader, viewer (t12), fleet rollout (t11), npm shim, rubric skill beyond shipping the file.

## Phases (each its own worktree-task PR; P1 and P2 parallel; P3 starts after P1's greentopo-core release is on crates.io; P6 runs before P5)
**P0 — Go-ahead (the person).** Approve filing the greentopo follow-up and creating the `greenharness/greencrag` repo.

**P1 — greentopo prerequisite** (`crates/greentopo-core/src/parse.rs`, `SEMANTICS.md`, `conformance/`). Make `unknown_fields` `pub`; document as the public contract `yaml::{split_frontmatter,parse,Node,Value,YamlError}`, `model::{Finding,Layer}`, `parse::unknown_fields`, `glob::matches`. Conformance test builds a `Finding` from outside the crate (`non_exhaustive`, `check: &'static str`, a `Layer`: state greencrag's mapping, or use its own finding type). Release a minor. Check the unconfirmed `relais.toml` change first.

**P2 — Scaffold** (`Cargo.toml`, `rust-toolchain.toml`, `CHANGELOG.md`, `greengate.conf`, `.adr.yaml`, `.github/workflows/{ci,release,adr}.yaml`, `greenharness.toml`). Copy greentopo's skeleton, `rust-version = "1.74"` plus its `msrv` job, one crate, `greenharness.toml` `experimental = true`. Copy greentopo's `emit` wrapper (BrokenPipe → exit 141; unsafe is forbidden). Exit codes 0 clean, 1 findings, 2 usage, 3 unreadable repo, 4 unknown id (`for`/`show`, t15 1a), shown in `--help` and README. Writes no files; SIGINT ends with 130; no config or env beyond `NO_COLOR`; flags win. Pin greentopo-core by caret on the P1 minor. Also `scripts/bump-tap.py`, a seeded tap formula, and person-set `TAP_DEPLOY_KEY` and `CARGO_REGISTRY_TOKEN`.

**P3 — Format and lint** (`src/format.rs`, `src/lint.rs`, `tests/`). Parse via greentopo-core. Keys `id`, `code` (globs or `path:symbol`), `governed_by`; no `part_of`; a written `depends_on` is `key-unknown`; `depends_on` derives from Scenario `after` (ADR-0093 wins over t03). The t03 checks with file and line, plus `code-overlap` and the surface-Scenario check (per `t04-evidence/mapcheck.py`). First read `greentopo show` on an unknown ADR (t08 leaves its exit open): unknown → `governed-by-unknown`; absent, timed-out (null stdin, argv, bounded), non-zero, non-UTF8 → one summary line `governed-by: not checked (...)`, never exit 3; one lookup per distinct ADR; `--no-governed-by` skips. Human output `file:line: severity check-id: message`, final `N errors, M warnings, K info` or `ok`; colour off under `NO_COLOR`, non-TTY or `--json`; `-q` findings only. Tests: real line numbers (`split_frontmatter` hard-codes line 2), CRLF fails cleanly, recorded `greentopo show --json` fixture plus one real-binary test, relais's 16 files.

**P4 — Queries** (`src/query.rs`, `tests/conformance.rs`). `for <path>...` and `show <id>` per t15, with `--stdin`, `-z`, `--`; stdout data, stderr diagnostics, nothing prompts. Full-JSON snapshots on relais fixtures: id order, empty match exit 0, unknown id exit 4 with empty stdout, `for … | head -c1` exits 141.

**P5 — Release 0.1.0** (`CHANGELOG.md`, `.github/workflows/release.yaml`, grh catalog). After P6 passes: `tag-release`; guard job, 4 targets, `SHA256SUMS`, brew tap, crates.io (ADR-0093), each behind `PUBLISH_*`; a partial publish is resumed by re-running the workflow on the tag ("already uploaded" counts as success), a bad formula reverted in the tap, and only bad bytes yanked. grh `[[pinned]]`, experimental.

**P6 — Prove on relais** (git-pinned build, before P5). `greencrag check` on a pinned copy of relais `features/*.md` yields exactly the recorded expected findings (3 unestablished Rules, stale surface list); any other finding fails. Update the map Handoff; file the greenbelay drift-block plan.

## Decisions I am taking (say if you disagree)
- One plan, phased PRs, not a new programme: the decisions are all statable (t08/t14/t15 closed).
- Greentopo is queried by subprocess (`greentopo show`), parsing by crate dependency, as t08 says.
- The mapping rubric (v8) ships as a file in the repo, not built into the binary.
- Name `greencrag` stands; trademark/domain search dropped (t16).

## Verification
Per PR: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, greengate pre-push, implementation-review.
End to end: `cargo run -- check` in relais's checkout → exactly the P6 expected findings; `for crates/relais/src/runner/x.rs --json`
returns `run-a-task-verified`-style feature; `show <id> --json` validates against the conformance fixture; `brew install fredericrous/tap/greencrag` and `greencrag --version` after release.

## Open
- greentopo `relais.toml` required-integration change since 2026-11-17, unconfirmed (map Handoff); check before P1.
- Repo creation and the first publish are irreversible: confirm at P0 / P5.

## Non-goals
See Scope / out of scope above.

## Code review
- greentopo: backend, lang:rust
- greencrag: backend, lang:rust, unix, platform
- decisions: none — markdown only

<!-- panel: repos=greentopo,greencrag,decisions adds=contract,lang:rust,cli,ops reviewers=backend,language,unix,tui,po,architect,platform body-sha=ce94f41a8f99 -->

## P2 record
- Phase P2 (scaffold) built in `541d1c1` and the review-fix commit after it; P3 to P6 are open, so `status` stays `active`.
- `cargo fmt --check`, `clippy --all-targets --locked -D warnings`, `cargo test --locked` (11 tests), `cargo +1.74.0 build --locked`, `uvx pytest scripts` (10 passed): green.
- `greencrag --version` → `greencrag 0.0.0`, exit 0. `--bogus --help` → help, exit 0. `check --help` → exit 0. `for x` → stderr `not implemented yet`, stdout empty, exit 2. No arguments and `--bogus` → exit 2.
- `closed_stdout_exits_141` (closed stdout read end, `--help`) → 141. It needs Rust 1.87 and runs on the pinned toolchain; the msrv job only builds.
- Not run: the workflows on GitHub, the pinned SSH keys against `api.github.com/meta`, the seeded `Formula/greencrag.rb`, the person's secrets.
- Deferred to P5: `--clobber` on a re-run, a green `cargo test` before the release, the greentopo tarball checksum in `adr.yaml`.

## Implementation review
- implementation-review: round 1 approve-with-changes; Delta approve-with-changes, 2 same-line `let _ =` reasons and the "Flags win" assertion fixed.
- backend: approve-with-changes, then Delta approve-with-changes; `--clobber` and test-before-release deferred to P5.
- lang:rust: approve-with-changes, then Delta approve-with-changes; MSRV note on `std::io::pipe` kept as is: the msrv job only builds.
- unix: approve-with-changes, then Delta approve.
- platform: approve-with-changes, then Delta approve; pytest pinned to 9.2.0.
