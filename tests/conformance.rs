//! `greencrag for` and `greencrag show` against relais's sixteen feature files:
//! every field of `greencrag.for/1` and `greencrag.show/1` (t15 and the P4
//! decisions of the build plan), typed, plus the exit codes of each outcome.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::Value;

struct Repo(PathBuf);

impl Repo {
    /// A repository whose `features/` holds relais's sixteen files.
    fn relais(name: &str) -> Repo {
        let repo = Repo::empty(name);
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/relais-features");
        for entry in fs::read_dir(fixtures).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) == Some("md") {
                fs::copy(
                    &path,
                    repo.0.join("features").join(path.file_name().unwrap()),
                )
                .unwrap();
            }
        }
        repo
    }

    fn empty(name: &str) -> Repo {
        let dir = std::env::temp_dir().join(format!("greencrag-q-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir); // absent on a first run
        fs::create_dir_all(dir.join("features")).unwrap();
        Repo(dir)
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_greencrag"));
        command.args(args).arg("-C").arg(&self.0);
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn run_with_stdin(&self, args: &[&str], input: &[u8]) -> Output {
        let mut child = self
            .command(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input).unwrap();
        child.wait_with_output().unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0); // best-effort cleanup of a temp dir
    }
}

fn json(output: &Output) -> Value {
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

fn snapshot(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(name);
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn strings(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect()
}

const ENGINE: &str = "crates/relais/src/runner/engine.rs";

#[test]
fn for_matches_its_snapshot_and_names_the_feature() {
    let repo = Repo::relais("for-snapshot");
    let answer = json(&repo.run(&["for", ENGINE, "--json"]));
    assert_eq!(answer, snapshot("for-runner-engine.json"));
    assert_eq!(answer["features"][0]["id"], "run-a-task-verified");
}

#[test]
fn for_has_every_field_typed() {
    let repo = Repo::relais("for-fields");
    // Two paths of one feature (one written with `./`, one repeated) and one
    // path no feature owns.
    let answer = json(&repo.run(&[
        "for",
        ENGINE,
        "./crates/relais/src/runner/mod.rs",
        "nowhere/x.rs",
        ENGINE,
        "--json",
    ]));
    assert_eq!(answer["schema"], "greencrag.for/1");
    assert_eq!(
        strings(&answer["paths"]),
        [ENGINE, "crates/relais/src/runner/mod.rs", "nowhere/x.rs"]
    );
    let features = answer["features"].as_array().unwrap();
    assert_eq!(
        answer["matched_total"].as_u64(),
        Some(features.len() as u64)
    );
    let ids: Vec<&str> = features.iter().map(|f| f["id"].as_str().unwrap()).collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    assert_eq!(ids, sorted, "features are sorted by id");
    for feature in features {
        assert!(feature["title"].is_string());
        assert!(feature["file"].as_str().unwrap().starts_with("features/"));
        assert!(!strings(&feature["matched_code"]).is_empty());
    }
    assert_eq!(strings(&answer["unmatched_paths"]), ["nowhere/x.rs"]);
}

#[test]
fn for_maps_a_path_below_a_directory_entry() {
    let repo = Repo::relais("for-dir");
    let answer = json(&repo.run(&["for", "crates/relais/src/workspace/deep/file.rs", "--json"]));
    let entries = &answer["features"][0]["matched_code"];
    assert_eq!(strings(entries), ["crates/relais/src/workspace/"]);
}

#[test]
fn for_with_no_match_exits_0_with_empty_features() {
    let repo = Repo::relais("for-none");
    let answer = json(&repo.run(&["for", "no/such/file.rs", "--json"]));
    assert_eq!(answer["features"], serde_json::json!([]));
    assert_eq!(answer["matched_total"], 0);
    let human = repo.run(&["for", "no/such/file.rs"]);
    assert_eq!(human.status.code(), Some(0));
    assert!(human.stdout.is_empty());
}

#[test]
fn for_human_output_lists_the_feature_then_its_entries() {
    let repo = Repo::relais("for-human");
    let output = repo.run(&["for", ENGINE]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "run-a-task-verified  Run a task in its own workspace and accept it only when the checks pass  (features/run-a-task-verified.md)\n  {ENGINE}\n"
        )
    );
}

#[test]
fn for_reads_paths_from_stdin_by_line_and_by_nul() {
    let repo = Repo::relais("for-stdin");
    let by_line = json(&repo.run_with_stdin(
        &["for", "--stdin", "--json"],
        format!("{ENGINE}\n\nnowhere/x.rs\n").as_bytes(),
    ));
    assert_eq!(strings(&by_line["paths"]), [ENGINE, "nowhere/x.rs"]);
    let by_nul = json(&repo.run_with_stdin(
        &["for", "--stdin", "-z", "--json"],
        format!("{ENGINE}\0a path\nwith newline.rs\0").as_bytes(),
    ));
    assert_eq!(
        strings(&by_nul["paths"]),
        [ENGINE, "a path\nwith newline.rs"]
    );
    assert_eq!(by_nul["matched_total"], 1);
}

#[test]
fn for_stdin_that_is_not_utf8_is_exit_3_with_empty_stdout() {
    let repo = Repo::relais("for-stdin-bad");
    let output = repo.run_with_stdin(&["for", "--stdin"], &[0xff, b'\n']);
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
}

#[test]
fn for_with_no_features_directory_is_exit_0_and_a_note() {
    let repo = Repo::empty("for-no-features");
    fs::remove_dir(repo.0.join("features")).unwrap();
    let output = repo.run(&["for", "a.rs", "--json"]);
    let answer = json(&output);
    assert_eq!(answer["features"], serde_json::json!([]));
    assert!(String::from_utf8_lossy(&output.stderr).contains("no features/"));
}

#[test]
fn show_matches_its_snapshot() {
    let repo = Repo::relais("show-snapshot");
    let answer = json(&repo.run(&["show", "run-a-task-verified", "--json"]));
    assert_eq!(answer, snapshot("show-run-a-task-verified.json"));
}

#[test]
fn show_has_every_field_typed_on_every_fixture() {
    let repo = Repo::relais("show-fields");
    let mut count = 0;
    for entry in fs::read_dir(repo.0.join("features")).unwrap() {
        let id = entry.unwrap().file_name().into_string().unwrap();
        let id = id.trim_end_matches(".md");
        count += 1;
        let answer = json(&repo.run(&["show", id, "--json"]));
        assert_eq!(answer["schema"], "greencrag.show/1");
        assert_eq!(answer["id"], id);
        assert!(answer["title"].as_str().is_some_and(|t| !t.is_empty()));
        assert_eq!(answer["file"], format!("features/{id}.md"));
        assert!(!strings(&answer["code"]).is_empty());
        strings(&answer["governed_by"]);
        let depends_on = strings(&answer["depends_on"]);
        let mut sorted = depends_on.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(depends_on, sorted);
        assert!(answer.get("part_of").is_none());
        let scenarios = answer["scenarios"].as_array().unwrap();
        assert!(!scenarios.is_empty());
        let mut scenario_ids: Vec<&str> = Vec::new();
        for scenario in scenarios {
            for key in ["id", "name", "trigger", "outcome"] {
                assert!(
                    scenario[key].as_str().is_some_and(|s| !s.is_empty()),
                    "{id}: {key}"
                );
            }
            strings(&scenario["after"]);
            let sid = scenario["id"].as_str().unwrap();
            let slug = sid
                .strip_prefix(&format!("{id}/"))
                .unwrap_or_else(|| panic!("{id}: scenario id `{sid}` lacks the `{id}/` prefix"));
            assert!(
                !slug.is_empty()
                    && slug
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{id}: scenario slug `{slug}`"
            );
            scenario_ids.push(scenario["id"].as_str().unwrap());
        }
        let total = scenario_ids.len();
        scenario_ids.sort_unstable();
        scenario_ids.dedup();
        assert_eq!(scenario_ids.len(), total, "{id}: scenario ids are unique");
        let rules = answer["rules"].as_array().unwrap();
        assert!(!rules.is_empty());
        for (index, rule) in rules.iter().enumerate() {
            assert_eq!(rule["n"].as_u64(), Some(index as u64 + 1));
            assert_eq!(rule["id"], format!("{id}/rule-{}", index + 1));
            assert!(rule["text"].as_str().is_some_and(|t| !t.is_empty()));
        }
        assert!(answer["notes"].is_null() || answer["notes"].is_string());
    }
    assert_eq!(count, 16);
}

#[test]
fn show_derives_depends_on_from_after_and_slugs_repeats() {
    let repo = Repo::empty("show-derived");
    fs::write(
        repo.0.join("features/a.md"),
        "---\nid: a\ncode:\n  - src/a.rs\ngoverned_by:\n  - ADR-0001\n---\n# A\n\n## Scenarios\n\n### cli:x run\n\n**Trigger.** t1.\n**Outcome.** o1.\n\n### cli:x-run\n\n**Trigger.** t2.\n**Outcome.** o2.\n\n## Rules\n\n- r.\n\n## Notes\n\nSome prose.\n\nAfter, per Scenario (the source of `depends_on`):\n\n- `cli:x run`: zeta, beta\n- `cli:x-run`: beta\n\nMore prose.\n",
    )
    .unwrap();
    let answer = json(&repo.run(&["show", "a", "--json"]));
    assert_eq!(strings(&answer["depends_on"]), ["beta", "zeta"]);
    assert_eq!(strings(&answer["governed_by"]), ["ADR-0001"]);
    let scenarios = answer["scenarios"].as_array().unwrap();
    assert_eq!(scenarios[0]["id"], "a/cli-x-run");
    assert_eq!(scenarios[1]["id"], "a/cli-x-run-2");
    assert_eq!(strings(&scenarios[0]["after"]), ["zeta", "beta"]);
    assert_eq!(answer["notes"], "Some prose.\n\nMore prose.");
}

#[test]
fn show_human_output_names_the_parts() {
    let repo = Repo::relais("show-human");
    let output = repo.run(&["show", "run-a-task-verified"]);
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.starts_with("Run a task in its own workspace"));
    for needle in [
        "\nid: run-a-task-verified\n",
        "\nfile: features/run-a-task-verified.md\n",
        "\ncode: crates/relais/src/runner/approval.rs, ",
        "\ngoverned_by: -\n",
        "\ndepends_on: -\n",
        "\n- run-a-task-verified/cli-relais-plan: cli:relais plan\n  trigger: A person or script",
        "\n  outcome: The contract is validated",
        "\n  after: -\n",
        "\n1. A run is reported accepted only after",
    ] {
        assert!(text.contains(needle), "lacks {needle:?}");
    }
}

#[test]
fn show_of_an_unknown_id_is_exit_4_with_empty_stdout() {
    let repo = Repo::relais("show-unknown");
    for args in [&["show", "no-such"][..], &["show", "no-such", "--json"]] {
        let output = repo.run(args);
        assert_eq!(output.status.code(), Some(4), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("no-such"));
    }
}

#[test]
fn show_with_no_features_directory_is_exit_4() {
    let repo = Repo::empty("show-no-features");
    fs::remove_dir(repo.0.join("features")).unwrap();
    let output = repo.run(&["show", "a", "--json"]);
    assert_eq!(output.status.code(), Some(4));
    assert!(output.stdout.is_empty());
    // The reason the id is unknown reaches the person on exit 4 too.
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("no features/ directory"), "{stderr}");
    assert!(stderr.contains("no feature with id `a`"), "{stderr}");
}

#[test]
fn a_file_without_an_id_is_skipped_and_the_first_duplicate_wins() {
    let repo = Repo::empty("skips");
    let body =
        "# T\n\n## Scenarios\n\n### s\n\n**Trigger.** t.\n**Outcome.** o.\n\n## Rules\n\n- r.\n";
    for (file, front) in [
        ("a", "id: dup\ncode:\n  - a.rs"),
        ("b", "id: dup\ncode:\n  - b.rs"),
        ("c", "code:\n  - c.rs"),
    ] {
        fs::write(
            repo.0.join(format!("features/{file}.md")),
            format!("---\n{front}\n---\n{body}"),
        )
        .unwrap();
    }
    let output = repo.run(&["show", "dup", "--json"]);
    assert_eq!(json(&output)["file"], "features/a.md");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("features/b.md"), "{stderr}");
    assert!(stderr.contains("features/c.md"), "{stderr}");
}

#[test]
fn skipped_lists_a_file_without_an_id_and_a_duplicate_for_both_queries() {
    let repo = Repo::empty("skipped");
    let body =
        "# T\n\n## Scenarios\n\n### s\n\n**Trigger.** t.\n**Outcome.** o.\n\n## Rules\n\n- r.\n";
    for (file, front) in [
        ("a", "id: dup\ncode:\n  - a.rs"),
        ("b", "id: dup\ncode:\n  - b.rs"),
        ("c", "code:\n  - c.rs"),
    ] {
        fs::write(
            repo.0.join(format!("features/{file}.md")),
            format!("---\n{front}\n---\n{body}"),
        )
        .unwrap();
    }
    for args in [&["for", "a.rs", "--json"][..], &["show", "dup", "--json"]] {
        let answer = json(&repo.run(args));
        let skipped = answer["skipped"].as_array().unwrap();
        assert_eq!(skipped.len(), 2, "{args:?}");
        let reason_of = |file: &str| {
            skipped
                .iter()
                .find(|s| s["file"] == file)
                .unwrap_or_else(|| panic!("{args:?}: {file} not skipped"))["reason"]
                .as_str()
                .unwrap()
        };
        assert!(reason_of("features/c.md").contains("no valid `id`"));
        let duplicate = reason_of("features/b.md");
        assert!(duplicate.contains("dup") && duplicate.contains("features/a.md"));
    }
}

#[test]
fn each_usage_error_exits_2_with_empty_stdout() {
    let repo = Repo::relais("usage");
    for args in [
        &["for"][..],
        &["for", "a.rs", "--stdin"],
        &["for", "a.rs", "-z"],
        &["show"],
        &["show", "a", "b"],
        &["for", "a.rs", "--surfaces", "x"],
        &["for", "a.rs", "--no-governed-by"],
        &["show", "a", "--stdin"],
        &["show", "a", "-z"],
        &["for", "a.rs", "-q"],
    ] {
        let output = repo.run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
    }
}

#[test]
fn double_dash_makes_an_option_looking_path_an_operand() {
    let repo = Repo::relais("dashdash");
    let root = repo.0.to_str().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_greencrag"))
        .args(["for", "--json", "-C", root, "--", "--odd.rs"])
        .output()
        .unwrap();
    let answer = json(&output);
    assert_eq!(strings(&answer["paths"]), ["--odd.rs"]);
}

/// The read end is closed BEFORE the child is spawned, so the first write fails
/// with EPIPE deterministically (the pattern of `closed_stdout_exits_141`).
#[cfg(unix)]
#[test]
fn for_into_a_closed_stdout_exits_141() {
    let repo = Repo::relais("closed");
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let status = repo
        .command(&["for", ENGINE, "--json"])
        .stdout(Stdio::from(writer))
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(141));
}
