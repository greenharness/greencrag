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

**P3 — Format and lint** (`src/format.rs`, `src/lint.rs`, `tests/`). Parse via greentopo-core. Keys `id`, `code` (globs or `path:symbol`), `governed_by`; no `part_of`; a written `depends_on` is `key-unknown`; `depends_on` derives from Scenario `after` (ADR-0093 wins over t03). The t03 checks with file and line, plus `code-overlap` and the surface-Scenario check (per `t04-evidence/mapcheck.py`). First read `greentopo show` on an unknown ADR (t08 leaves its exit open): unknown → `governed-by-unknown`; absent, timed-out (null stdin, argv, bounded), non-zero, non-UTF8 → one summary line `governed-by: not checked (...)`, never exit 3; one lookup per distinct ADR; `--no-governed-by` skips. Human output `file:line: severity check-id: message`, final `N errors, M warnings, K info` or `ok`; colour off under `NO_COLOR`, non-TTY or `--json`; `-q` findings only. Tests: real line numbers (`split_frontmatter` hard-codes line 2), CRLF fails cleanly, exit-code classification of `greentopo show` (recorded answers in a test comment) with stub-script tests, one manual run against the real binary (see the P3 record), relais's 16 files.

**P4 — Queries** (`src/query.rs`, `tests/conformance.rs`). `for <path>...` and `show <id>` per t15, with `--stdin`, `-z`, `--`; stdout data, stderr diagnostics, nothing prompts. Full-JSON snapshots on relais fixtures: id order, empty match exit 0, unknown id exit 4 with empty stdout, `for … | head -c1` exits 141.

**P5 — Release 0.1.0** (`CHANGELOG.md`, `.github/workflows/release.yaml`, grh catalog). After P6 passes: `tag-release`; guard job, 4 targets, `SHA256SUMS`, brew tap, crates.io (ADR-0093), each behind `PUBLISH_*`; a partial publish is resumed by re-running the workflow on the tag ("already uploaded" counts as success), a bad formula reverted in the tap, and only bad bytes yanked. grh `[[pinned]]`, experimental.

**P6 — Prove on relais** (git-pinned build, before P5). `greencrag check` on a pinned copy of relais `features/*.md` is `ok`, and `check --surfaces <the recorded old list>` yields exactly the stale surface list findings; the 3 unestablished Rules of t17 are review's, not lint's. Any other finding fails. Update the map Handoff; file the greenbelay drift-block plan.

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

## P3 record
- Phase P3 (format and lint) built on `feat/lint`; P4 to P6 are open, so `status` stays `active`.
- `greentopo show` on an unknown ADR (t08 left it open), read on greentopo 3.0.1 in the decisions checkout: `show ADR-9999` → exit 7, stderr `no such ADR`; `show ADR-0009` → exit 0; no `.adr.yaml` above the directory → exit 3. A bare `0009` is unknown: ids are written `ADR-0009`. So 0 known, 7 unknown, anything else is not checked.
- Checks (22 ids): `frontmatter-parse`, `key-unknown`, `key-required`, `id-mismatch`, `id-duplicate`, `code-glob-invalid`, `code-glob-empty`, `code-overlap`, `depends-on-unknown`, `depends-on-self`, `depends-on-cycle`, `governed-by-unknown`, `section-missing`, `section-unknown`, `scenario-incomplete`, `title-count`, `after-unknown-scenario`, `after-malformed` (warning), `notes-after-missing` (info), `surface-duplicate`, `surface-unmapped`, `surface-unknown`. `part_of` checks are gone with the key.
- Decisions taken: `code` accepts `dir/` as a directory (relais writes it; greentopo's glob rejects a trailing slash, so it is stripped first); only `error` findings exit 1; `--surfaces <file>` carries the surface list (relais has none, t17), without it only duplicate surface Scenarios are reported; no `features/` directory exits 0 with a stderr note (ADR-0093), an unreadable root or directory exits 3; the `governed-by: not checked (...)` line goes to stderr and into `--json`, never exit 3; `--json` is `greencrag.check/1`, hand-written, no new dependency.
- Observed: `check -C ../relais` → `ok`, exit 0 (16 files, 205 `code` entries); a copy with `governed_by: [ADR-0009, ADR-9999, ADR-0009]` against a real `.adr.yaml` → one finding `governed-by-unknown ADR-9999` at line 5, exit 1, one lookup per id; `-C /nonexistent` → exit 3; `-C /tmp` → note and `ok`, exit 0.
- `cargo fmt --check`, `clippy --all-targets --locked -D warnings`, `cargo +1.74.0 build --locked`: clean. `cargo test --locked`: unit tests for every check (`format`, `lint`), `adr` stub-script tests (timeout, a grandchild holding the pipe, 300 KB of output, exit 0/7/3), and `tests/check.rs` (clean, findings with line numbers, `-q`, `--json`, CRLF, derived `depends_on`, overlap and symbol split, surfaces, `governed_by` unchecked, no `features/`, short-option bundles, the 16 relais files).
- The recorded `greentopo show --json` fixture of P3 is dropped for the exit codes: the exit status (0, 7, other) is what decides, the JSON only repeats it, so `classify` takes status and stderr and the recorded answers sit in its test comment. The one real-binary check is the manual run above against a copy of the decisions `.adr.yaml`; no test depends on an installed greentopo.
- P6 reconciliation: `check` on relais is `ok`. The "3 unestablished Rules" of t17 are not lint findings, and the stale surface list shows only when `check --surfaces <list>` is given the old list; P6 runs it that way.
- Not run: the workflows on GitHub.

## Implementation review
- implementation-review: round 1 approve-with-changes; Delta approve-with-changes, 2 same-line `let _ =` reasons and the "Flags win" assertion fixed.
- backend: approve-with-changes, then Delta approve-with-changes; `--clobber` and test-before-release deferred to P5.
- lang:rust: approve-with-changes, then Delta approve-with-changes; MSRV note on `std::io::pipe` kept as is: the msrv job only builds.
- unix: approve-with-changes, then Delta approve.
- platform: approve-with-changes, then Delta approve; pytest pinned to 9.2.0.
- P3 implementation-review: round 1 approve-with-changes, Delta approve-with-changes, Delta 2 approve-with-changes; flag arguments, `&mut` output parameters, swallowed errors, weak names and plan gaps fixed. `deliberate:` two optional tests (`--json` with no `features/`, a cut character in stderr) left out: the paths are one-line and the tree stays reviewed.
- P3 backend: approve-with-changes, then Delta approve; timeout test, bounded joins, exit-3 on walk errors and the skipped count fixed.
- P3 lang:rust: approve-with-changes, then Delta approve-with-changes, then Delta 2 approve; `unwrap_or`, pipe drain, stub tests fixed; `deliberate:` `Unreadable(String)` (one consumer prints a line) and `check: &'static str` (the id is the `--json` contract).
- P3 unix: approve-with-changes, then Delta approve-with-changes; short-option bundling and `--json=false` fixed, no-`features/` is exit 0; `deliberate:` `TERM=dumb`/`--no-color` (the plan fixes `NO_COLOR` as the only variable), `--surfaces -`, full help after a usage error (P2's reviewed behaviour).
- P3 platform: approve (round 1; no platform files in the change).
- P4 implementation-review: round 1 approve-with-changes, Delta approve-with-changes, Delta 2 approve-with-changes; bool flags, `f` names, P4 record, `skipped` in the decisions, exit-4 notes fixed; `deliberate:` `relais.toml` kept as onboarded (trust grant), the stderr order on exit 4 asserted by the recorded run, not the test; 95k+92k+62k tokens.
- P4 backend: approve-with-changes, then Delta approve; `skipped` in both answers, holds-until ceiling, root canonicalised once, absolute and `./` CLI test fixed.
- P4 lang:rust: approve-with-changes, then Delta approve; pure `answer_for`/`answer_show`, typed `QueryError`, `PathSource`, `Command` enum, refused flag values, `lint::matches`, `Usable` fixed.
- P4 unix: approve-with-changes, Delta approve-with-changes, Delta 2 approve; exit-4 notes fixed; `deliberate:` `TERM=dumb`/`--no-color`, lone `-`, `--surfaces -` (P3's reviewed choices).
- P4 platform: approve (round 1); `deliberate:` the 300 s `cargo test` limit in `relais.toml` (a warm run takes 3.7 s).
- P6 implementation-review: approve-with-changes, then Delta approve; help and README labels fixed; `deliberate:` "as in `mapcheck.py`" kept (the typo clause states the difference); 60k+34k tokens.
- P6 backend: approve-with-changes, then Delta approve; `spec:`-only exemption, indented `#`, tests fixed; `deliberate:` strict ` | ` (relais keys hold a bare `|`), other labels ignored silently (the key is still asked a Scenario).
- P6 lang:rust: approve-with-changes, then Delta approve; `Owner` enum, `raw` name, whole-list assert fixed. P6 unix: approve-with-changes, then Delta approve; filter, help fixed.
- P6 platform: approve (round 1; no platform files in the change). Round 3 was re-run on `e9d069f`'s code: same 7 findings.

## P4 decisions
Taken before building P4, where t15 left the shape open; the conformance test states each.
1. `for/1`: `paths` is the normalised input paths (input order, duplicates removed); `features` sorted by `id`, uncapped; `matched_total` is the number of entries in `features` (the uncapped count a consumer that caps at 8 shows as "+N more"); optional `unmatched_paths` lists the input paths no feature owns (the plan's "share of changed files `for` maps"); optional `skipped` (decision 5). Each item: `id`, `title`, `file`, `matched_code` (the raw `code` entries as written, file order, that match at least one path).
2. `show/1`: `code` is the raw entries as written (trailing `/` and `:symbol` kept); `depends_on` is derived from Scenario `after` as lint derives it (sorted, unique); `scenarios[]` carries `id` (`<feature-id>/<slug>`, t15), `name`, `trigger`, `outcome` (text after the bold label, trimmed), `after` (`-` is `[]`); `rules[]` carries `id` (`<feature-id>/rule-<n>`), `n` (1-based), `text`; `notes` is the Notes prose without the `After, per Scenario` list, null when empty; `title` is the first `# ` heading, empty when absent; optional `skipped` (decision 5). No `part_of`.
3. Scenario slug: lowercase, ASCII alphanumerics kept, each run of other characters becomes one `-`, edges trimmed; empty → `scenario-<k>`; a repeat within a feature gets `-2`, `-3`.
4. JSON is hand-written (no serde in the binary; `serde_json` is a dev-dependency for the tests); control characters get `\uXXXX` escapes, never the human output's `?`.
5. One loader for `check`, `for` and `show`: same root, same exit 3, check output unchanged. A file without a valid `id` is skipped by the queries with a stderr line; with a duplicate `id` the first file in name order wins, with a stderr note. Both `--json` answers also carry `skipped: [{file, reason}]`, always present, empty when nothing was skipped (added at review: a stdout-only consumer must see a dropped feature). On exit 4 the same stderr notes print before the unknown-id line. Parse findings do not block a query.
6. `for` matches by string only (a deleted file in a diff still maps), with lint's `code` semantics (glob against the path and its directory prefixes; a plain entry is the file or a directory above it; `path:symbol` matches on its path). Paths lose leading `./`; an absolute path under the root becomes root-relative.
7. Flags: `for` takes `--json`, `-C/--root`, `--stdin` (one path per line, empty lines ignored), `-z` (with `--stdin`, NUL-separated), `--`; `show` takes `--json`, `-C/--root` and exactly one id. Exit 2: `for` with no path and no `--stdin`, `--stdin` with path operands, `-z` without `--stdin`, `show` with zero or several ids, a flag outside the command's set. Exit 3: unreadable repository, or stdin unreadable or not UTF-8. Exit 4: `show` of an unknown id, and `show` with no `features/`; `for` with no `features/` exits 0 with empty `features` and a stderr note. The answer is built whole before the first write, so an error leaves stdout empty.
8. Human output is plain text through `printable`: `for` prints `<id>  <title>  (<file>)` per feature then each matched entry indented two spaces, nothing when no match; `show` prints the title, `id`, `file`, `code`, `governed_by`, `depends_on`, the Scenarios (`- <id>: <name>` with indented `trigger:`, `outcome:`, `after:`), the Rules (`<n>. <text>`) and the Notes prose.

## P4 record
- Phase P4 (queries) built on `feat/queries`: `842e579` (relais run, scenario-id prefix corrected by hand), `caba8c3` (review fixes, relais run), `5488cdf` (notes on exit 4). P5 and P6 are open, so `status` stays `active`. `relais.toml` (`543381c`) came in with relais onboarding of this repository; it is kept as written (its limits are hashed into the person's trust grant).
- `cargo fmt --check`, `clippy --all-targets --locked -D warnings`, `cargo test --locked`, `cargo +1.74.0 build --locked`: clean on `5488cdf`.
- Observed on the relais checkout (`81714901f`, 16 feature files), input → expected → actual:
  - `for --json crates/relais/src/runner/engine.rs` → `run-a-task-verified` → that one feature, `matched_total` 1, exit 0. The plan's `runner/x.rs` maps to nothing: relais lists `runner/` files one by one, so the fixture test uses `engine.rs`.
  - `for` with a repo path, the canonical absolute path and a `./` path of `hook/mod.rs` → both features → `admit-agents-under-limits` and `run-a-task-verified`; an absolute path holding `..` is kept as given and unmatched (string matching, decision 6).
  - `git diff -z --name-only HEAD~5 | for --stdin -z` → the owning feature → `run-a-task-verified` with 4 matched entries, exit 0. Empty stdin → empty answer, exit 0. Stdin `\xff` → exit 3, `stdin is not valid UTF-8`.
  - `show nope` and `show nope --json` → exit 4, empty stdout → as expected; `show -C /tmp nope` → stderr `no features/ directory` then `no feature with id`, exit 4.
  - `for -C` (no value), `show a b`, `for -z x`, `for --stdin a` → exit 2, empty stdout → as expected.
  - `show run-a-task-verified --json` → 16 scenarios, 7 rules, `skipped` empty → as expected, equal to `tests/snapshots/show-run-a-task-verified.json`.
  - `check -C ../relais` with and without `--json --no-governed-by`, `-C /tmp`, `-C /nonexistent` → byte-identical to the `main` build → identical.
  - `for … --json | head -c1` → 141 expected by the plan → a real `head` gives 0: the 1 KB answer fits the pipe buffer before `head` closes. The test `for` into a pipe whose read end is closed before spawn gives 141, which is the deterministic form.
- Tests added: `tests/conformance.rs` (every t15 field typed on the 16 fixtures, scenario ids prefixed and unique, both snapshots, `skipped`, derived `depends_on`, slug repeats, exit 4 and its notes, usage errors, `--stdin` and `-z`, 141), `tests/cli.rs` (absolute and `./` paths, `-C` without a value), unit tests of `answer_for`, `answer_show`, `lint::matches` and the slug.
- Not run: the workflows on GitHub; greenbelay and greenlift do not read `for/1` or `show/1` yet.

## P6 record
- Phase P6 built on `feat/prove`; P5 is open, so `status` stays `active`. Run 2026-12-06, round 1: **fails as written, so P5 is held.** Pins: greencrag `2c22d00` (release build from `git archive`), relais `81714901f` (whole tree from `git archive`; `features/` last changed `8b2cea77e`), surface list `decisions:docs/programmes/feature-map/t04-evidence/surfaces.txt` (relais `a3ac8d277`, 133 keys). Raw output: `attestations/greencrag-p6-2026-12-06`.
- `check -C relais` → `ok` expected → `ok`, exit 0. (On `features/` alone, without the code tree, it gives 205 `code-glob-empty`: the check needs the whole tree.)
- `check -C relais --surfaces surfaces.txt` → only stale-list findings expected → 47 `surface-unmapped`, 0 `surface-unknown`, 0 others, exit 1. **None of the 47 comes from staleness.** Against map-O (the round-8 map relais `features/` was converted from):
  - 31 are `spec:` keys. `mapcheck.py` asks a Scenario only of `cli:`/`tool:`/`slash:`/`hook:`/`plugin:` keys, so `surface_list` reporting `spec:` keys is a greencrag defect: the `surface-unknown` loop filters by `is_surface`, the `surface-unmapped` loop does not.
  - 16 are live surfaces map-O routes to `infra:` (14 `cli:relais native …`, `cli:relais coordinator daemon`, 2 `hook:relais hook …`). The t03 format has no C lines, so greencrag cannot know a key is infra.
- Why the expectation was wrong: relais `features/` came from map-O, which was built on this same list, so checking against it shows only format gaps, never drift. The real drift at the pin (`surfaces_cli.py` run on it): `cli:relais programme adopt` is gone (removed in relais `53f40ce43`) but still has a Scenario (`features/work-programme-tickets.md:46`); `programme capacity`, `launch`, `launches`, `wait` and `watch` are new and have none. The tool/plugin/hook/slash keys have not been regenerated.
- Measures: false positives 47 of 47, above the 1-in-4 hold line; unexpected findings 47, not 0.
- Round 2, same pins, with the fix on `feat/prove` (`surface-unmapped` reads only surface kinds; test `surface_list_asks_no_scenario_of_a_spec_key`):
  - `check -C relais` → `ok` → `ok`, exit 0.
  - `--surfaces` the old list → the 16 infra keys only → 16 `surface-unmapped`, the same 16 keys, exit 1.
  - `--surfaces` the old list with its `cli:` keys regenerated at the pin (`surfaces-pin-cli.txt`) → the drift plus the 16 infra keys → 22 findings: `surface-unknown` `cli:relais programme adopt` at `work-programme-tickets.md:46`, `surface-unmapped` for `programme launch`, `launches`, `wait`, `watch`, `capacity`, and the 16 infra keys. The lint finds the real drift; the infra keys are the open question.
- Round 3, same pins, after the P6 decisions below, against `surfaces-pin.txt` (kept beside this plan as `2026-12-05-greencrag-build-plan.p6-surfaces.txt`; re-run on the review-fix build, same 7 findings): `cli:` keys from `surfaces_cli.py`, `tool:`/`slash:`/`plugin:` from `register.ts`, `hook:` from `install/settings.rs`, all at the pin; `spec:` keys kept from the old list (they ask no Scenario); 24 keys map-O routes to `infra…`/`unmapped…` carry that label. 138 keys.
  - 2026-12-20 (f307): added `cli:relais native session-state | infra:work-programme-tickets`: 139 keys, 25 labelled. The round 3 record above stays as run.
  - `check -C relais` → `ok` → `ok`, exit 0.
  - `check -C relais --surfaces surfaces-pin.txt` → exactly the drift since `a3ac8d277` → 7 findings, exit 1: `surface-unknown` `cli:relais programme adopt` (`work-programme-tickets.md:46`, removed in relais `53f40ce43`); `surface-unmapped` `cli:relais programme launch`, `launches`, `wait`, `watch`, `capacity`, and `plugin:classic.UserPromptSubmit` (added in relais `63b9b2491`). Both commits descend from `a3ac8d277`. `--json` agrees, exit 1.
  - **P6 passes.** Measures: false positives 0 of 7; unexpected findings 0. The 7 are relais's to fix in `features/` (a follow-up there), not greencrag's.

## P6 decisions
Taken 2026-12-06 by the person, after round 1.
1. A surface no feature owns is marked in the surface list, not in `features/`: a key may be followed by ` | <label>`, and a label starting with `infra` or `unmapped` (the t04 map labels) asks no Scenario. The key stays known, so a Scenario named by it is not `surface-unknown`. `spec:` keys ask no Scenario either (as `mapcheck.py`).
2. P6's criterion is restated: `check` on the pinned relais is `ok`, and `check --surfaces <a list regenerated at the pin>` gives exactly the drift since the old list. The old `a3ac8d277` list cannot show drift: relais `features/` was converted from map-O, which was built on it. The phase text above is left as reviewed.

