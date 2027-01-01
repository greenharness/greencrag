# Changelog

## v0.1.2

- Development dependency `serde_json` updated past RUSTSEC-2026-0649, -0650 and -0659. No change to the tool.

## v0.1.1

- Tagged and not published: the release guard refused the advisories fixed in 0.1.2. CI now reuses the test run of main across a version-only release.

## v0.1.0

- Scaffold: command line, exit codes, release pipeline.
- `check`: lints `features/*.md` (format, `code` globs and overlap, derived `depends_on`, `governed_by` through greentopo, surface Scenarios); `--json`, `-q`, `--surfaces`, `--no-governed-by`.
- `for <path>...` and `show <id>`: which feature owns each path, and one feature in full; `--json` is `greencrag.for/1` and `greencrag.show/1`; `for` takes `--stdin` and `-z`; `show` of an unknown id exits 4.
