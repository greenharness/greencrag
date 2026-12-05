#!/usr/bin/env python3
"""Rewrite the homebrew formula for a release, and refuse on any surprise.

Reads the release's own SHA256SUMS, rewrites exactly the url/sha pairs the
formula declares, and exits 2 with a one-line reason on anything unexpected: a
checksum file for the wrong version, a target the formula wants that the
release did not build, a rewrite count other than what the formula carries, a
stale version string surviving.

Idempotent on purpose: re-run against a formula already at the version it
produces byte-identical output, so the workflow's "nothing to commit" path is
how a resumed release run no-ops.

Only plain `MAJOR.MINOR.PATCH` versions are accepted; a prerelease tag is
refused rather than half-matched.

Usage: bump-tap.py <version> <SHA256SUMS> <Formula/greencrag.rb>
"""

import pathlib
import re
import sys

USAGE = "usage: bump-tap.py <version> <SHA256SUMS> <Formula/greencrag.rb>"
EXPECTED_PAIRS = 4
VERSION_RE = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+")


def die(message: str) -> "None":
    """Print one line to stderr and exit 2, the usage/refusal code."""
    print(f"bump-tap: {message}", file=sys.stderr)
    sys.exit(2)


def main() -> None:
    if len(sys.argv) != 4:
        die(USAGE)
    version = sys.argv[1].removeprefix("v")
    sums_file = pathlib.Path(sys.argv[2])
    formula_file = pathlib.Path(sys.argv[3])
    if not VERSION_RE.fullmatch(version):
        die(f"version {version!r} is not MAJOR.MINOR.PATCH (prereleases are refused)")

    sums: dict[str, tuple[str, str]] = {}
    for line in sums_file.read_text().splitlines():
        parts = line.split()
        if len(parts) != 2:
            continue
        sha, name = parts
        match = re.fullmatch(r"greencrag-([0-9.]+)-(.+?)\.tar\.gz", name)
        if not match:
            continue
        if match.group(1) != version:
            die(f"SHA256SUMS is for {match.group(1)}, not {version} — wrong release?")
        sums[match.group(2)] = (sha, name)
    if not sums:
        die(f"no greencrag checksums parsed from {sums_file}")

    text = formula_file.read_text()
    text, versions_rewritten = re.subn(
        r'version "[0-9.]+"', f'version "{version}"', text, count=1
    )
    if versions_rewritten != 1:
        die("the formula carries no version line")

    def rewrite(pair: "re.Match[str]") -> str:
        target = pair.group("target")
        if target not in sums:
            die(f"the formula wants {target} and this release did not publish it")
        sha, name = sums[target]
        return (
            f'url "https://github.com/greenharness/greencrag/releases/'
            f'download/v{version}/{name}"'
            f'{pair.group("mid")}sha256 "{sha}"'
        )

    pair_re = re.compile(
        r'url "https://github\.com/greenharness/greencrag/releases/'
        r'download/v[0-9.]+/greencrag-[0-9.]+-(?P<target>[a-z0-9_-]+)\.tar\.gz"'
        r'(?P<mid>\s+)sha256 "[0-9a-f]{64}"'
    )
    text, pairs_rewritten = pair_re.subn(rewrite, text)
    if pairs_rewritten != EXPECTED_PAIRS:
        die(f"expected {EXPECTED_PAIRS} url/sha pairs in the formula, rewrote {pairs_rewritten}")

    stale = set(re.findall(r"greencrag-([0-9.]+)-", text)) - {version}
    if stale:
        die(f"stale release versions survived the rewrite: {sorted(stale)}")

    formula_file.write_text(text)
    print(f"formula -> {version} ({pairs_rewritten} targets)", file=sys.stderr)


main()
