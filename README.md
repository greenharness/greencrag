# greencrag

Lint and query a repository's `features/*.md` feature map (ADR-0093,
`harness.feature-map`).

Status: scaffold. `check`, `for <path>...` and `show <id>` are stubs that print
`not implemented yet` on stderr and exit 2; the real work lands in later phases.

```
greencrag check            lint features/*.md
greencrag for <path>...    which feature owns each path
greencrag show <id>        one feature, in full
```

## Exit codes

| code | meaning |
|---|---|
| 0 | clean: no findings, or the answer was printed |
| 1 | findings were reported (`check`) |
| 2 | usage error (also: a command not implemented yet) |
| 3 | repository unreadable, or output could not be written |
| 4 | unknown id (`for`, `show`) |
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
