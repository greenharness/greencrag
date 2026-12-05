"""Tests for bump-tap.py.

The script is assertion-driven, and these are the assertions. Each test names a
way the release could ship a formula `brew install` refuses — or, worse, one it
accepts while serving the wrong bytes.

Run as a subprocess rather than imported: the script calls `main()` at import
time, and the contract being tested is "what the release workflow invokes",
which is the command line.
"""

import subprocess
import sys
from pathlib import Path

SCRIPT = Path(__file__).with_name("bump-tap.py")

TARGETS = [
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-gnu",
]


def sha_for(i: int) -> str:
    return f"{i:064x}"


def sums(version: str, targets=TARGETS, extra: str = "") -> str:
    lines = [
        f"{sha_for(i)}  greencrag-{version}-{t}.tar.gz" for i, t in enumerate(targets, 1)
    ]
    if extra:
        lines.append(extra)
    return "\n".join(lines) + "\n"


def formula(version: str, targets=TARGETS) -> str:
    body = [
        "class Greencrag < Formula",
        '  desc "Lint and query a feature map"',
        '  homepage "https://github.com/greenharness/greencrag"',
        f'  version "{version}"',
        '  license "MIT"',
        "",
    ]
    for i, t in enumerate(targets, 1):
        body += [
            "  on_macos do",
            f'    url "https://github.com/greenharness/greencrag/releases/download/'
            f'v{version}/greencrag-{version}-{t}.tar.gz"',
            f'    sha256 "{sha_for(100 + i)}"',
            "  end",
        ]
    body += ["end", ""]
    return "\n".join(body)


def run(tmp_path, version, sums_text, formula_text):
    sums_file = tmp_path / "SHA256SUMS"
    formula_file = tmp_path / "greencrag.rb"
    sums_file.write_text(sums_text)
    formula_file.write_text(formula_text)
    proc = subprocess.run(
        [sys.executable, str(SCRIPT), version, str(sums_file), str(formula_file)],
        capture_output=True,
        text=True,
    )
    return proc, formula_file


def test_rewrites_the_version_and_every_pair(tmp_path):
    proc, formula_file = run(tmp_path, "0.2.0", sums("0.2.0"), formula("0.1.0"))
    assert proc.returncode == 0, proc.stderr
    rewritten = formula_file.read_text()
    assert 'version "0.2.0"' in rewritten
    assert "0.1.0" not in rewritten, "a stale version survived the rewrite"
    for i, t in enumerate(TARGETS, 1):
        assert f"greencrag-0.2.0-{t}.tar.gz" in rewritten
        assert sha_for(i) in rewritten, f"{t} kept its old checksum"


def test_a_leading_v_on_the_version_is_tolerated(tmp_path):
    proc, formula_file = run(tmp_path, "v0.2.0", sums("0.2.0"), formula("0.1.0"))
    assert proc.returncode == 0, proc.stderr
    assert 'version "0.2.0"' in formula_file.read_text()


def test_is_idempotent(tmp_path):
    """The workflow's 'nothing to commit' path is how a resumed run no-ops."""
    proc, formula_file = run(tmp_path, "0.2.0", sums("0.2.0"), formula("0.1.0"))
    assert proc.returncode == 0
    once = formula_file.read_text()
    proc2, formula_file2 = run(tmp_path, "0.2.0", sums("0.2.0"), once)
    assert proc2.returncode == 0
    assert formula_file2.read_text() == once


def test_refuses_checksums_for_a_different_release(tmp_path):
    """The transcription error that ships the wrong bytes under a version."""
    proc, _ = run(tmp_path, "0.2.0", sums("0.3.0"), formula("0.1.0"))
    assert proc.returncode == 2
    assert "wrong release" in proc.stderr


def test_refuses_a_formula_with_no_version_line(tmp_path):
    broken = formula("0.1.0").replace('  version "0.1.0"\n', "")
    proc, _ = run(tmp_path, "0.2.0", sums("0.2.0"), broken)
    assert proc.returncode == 2
    assert "no version line" in proc.stderr


def test_refuses_a_target_the_release_did_not_publish(tmp_path):
    """A formula asking for a platform the build matrix dropped."""
    short = [t for t in TARGETS if t != "x86_64-unknown-linux-gnu"]
    proc, _ = run(tmp_path, "0.2.0", sums("0.2.0", targets=short), formula("0.1.0"))
    assert proc.returncode == 2
    assert "did not publish it" in proc.stderr


def test_refuses_a_formula_that_does_not_carry_four_pairs(tmp_path):
    """A sed-shaped rewrite would silently do three; this counts."""
    three = formula("0.1.0", targets=TARGETS[:3])
    proc, _ = run(tmp_path, "0.2.0", sums("0.2.0"), three)
    assert proc.returncode == 2
    assert "expected 4 url/sha pairs" in proc.stderr


def test_refuses_a_checksum_file_with_nothing_it_recognises(tmp_path):
    proc, _ = run(tmp_path, "0.2.0", "deadbeef  something-else.tar.gz\n", formula("0.1.0"))
    assert proc.returncode == 2
    assert "no greencrag checksums parsed" in proc.stderr


def test_refuses_a_prerelease_version(tmp_path):
    proc, _ = run(tmp_path, "0.2.0-rc1", sums("0.2.0"), formula("0.1.0"))
    assert proc.returncode == 2
    assert "prereleases are refused" in proc.stderr


def test_wrong_argument_count_prints_usage(tmp_path):
    proc = subprocess.run(
        [sys.executable, str(SCRIPT), "0.2.0"], capture_output=True, text=True
    )
    assert proc.returncode == 2
    assert "usage:" in proc.stderr
