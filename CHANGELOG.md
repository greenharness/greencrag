# Changelog

## Unreleased

- Scaffold: command line, exit codes, release pipeline.
- `check`: lints `features/*.md` (format, `code` globs and overlap, derived `depends_on`, `governed_by` through greentopo, surface Scenarios); `--json`, `-q`, `--surfaces`, `--no-governed-by`.
- `for <path>...` and `show <id>`: which feature owns each path, and one feature in full; `--json` is `greencrag.for/1` and `greencrag.show/1`; `for` takes `--stdin` and `-z`; `show` of an unknown id exits 4.
