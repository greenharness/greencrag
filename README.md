# greencrag

Lint and query a repository's `features/*.md` feature map (ADR-0093,
`harness.feature-map`).

Status: `check`, `for` and `show` work.

```
greencrag check            lint features/*.md
greencrag for <path>...    which feature owns each path
greencrag show <id>        one feature, in full
```

## check

`greencrag check [-C <dir>] [--surfaces <file>] [--no-governed-by] [--json] [-q]`
reads `features/*.md` under the repository root and prints one line per finding:

```
features/set-up-relais.md:7: error code-glob-empty: `src/gone/` matched no file in the repository
1 errors, 0 warnings, 0 info
```

A clean run prints `ok`. `-q` prints findings only. `--json` prints one
`greencrag.check/1` document. Colour is off under `NO_COLOR`, off a terminal
and with `--json`.

Front matter keys are `id`, `code` and `governed_by`; `depends_on` is derived
from the `After, per Scenario` list in Notes and a written one is `key-unknown`.
A `code` entry is a glob, a directory (`dir/`), or `path:symbol`.

`governed_by` ids are looked up with `greentopo show <id>` in the repository
root, once per distinct id, with no stdin and a 10 s limit. When greentopo is
absent, slow, answers with another error or non-UTF-8, `check` prints one
`governed-by: not checked (...)` line on stderr and carries on; it is never
exit 3. `--no-governed-by` skips the lookup.

`--surfaces <file>` takes one surface key per line (`cli:relais doctor`,
`tool:onboard`, `slash:`, `hook:`, `plugin:`); every key then needs a Scenario
named by it, and every surface Scenario must be a key. A key followed by
` | infra…` or ` | unmapped…` (`cli:relais native hello | infra`) is a surface
no feature owns: it needs no Scenario. The separator is exactly ` | ` (a bare
`|` belongs to the key, as in `plugin:tool.check Write|Edit`), and any other
label is ignored. `spec:` keys need no Scenario either. Without the file, only
duplicate surface Scenarios are reported.

## for and show

`greencrag for [-C <dir>] [--json] [--stdin [-z]] [--] <path>...` names the
features that own the paths, sorted by `id`; a path no feature owns is listed
as unmatched, and no match at all is exit 0 with nothing on stdout (`features`
empty under `--json`). Paths are compared as strings, so a deleted file still
maps. `--stdin` reads one path per line (empty lines ignored), `-z` with it
reads NUL-separated paths; `--stdin` takes no path operands, `-z` needs
`--stdin`. `--json` prints one `greencrag.for/1` document.

`greencrag show [-C <dir>] [--json] <id>` prints one feature in full: title,
file, `code`, `governed_by`, derived `depends_on`, Scenarios, Rules and Notes.
`--json` prints one `greencrag.show/1` document. An unknown id, or a
repository with no `features/`, is exit 4 with nothing on stdout.

A feature file with no valid `id` is skipped, and of two files with one `id`
the first in name order wins; both are said on stderr. The answer is built
whole before the first write, so an error leaves stdout empty.

## Exit codes

| code | meaning |
|---|---|
| 0 | clean: no findings, or the answer was printed |
| 1 | error findings were reported (`check`); warnings and info alone exit 0 |
| 2 | usage error |
| 3 | repository unreadable, or output could not be written |
| 4 | unknown id (`show`) |
| 130 | interrupted (SIGINT) |
| 141 | the reader of stdout went away (SIGPIPE) |

greencrag writes no files and reads no configuration. The only environment
variable is `NO_COLOR`. Data goes to stdout, diagnostics to stderr.

## Install

Once released: `brew install fredericrous/tap/greencrag` or `cargo install greencrag`.

## Development

`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`.
The minimum supported Rust version is the `rust-version` in `Cargo.toml`.

MIT licensed.
