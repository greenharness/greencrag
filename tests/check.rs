//! `greencrag check` against small repositories built in a temp directory.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

struct Repo(PathBuf);

impl Repo {
    fn new(name: &str) -> Repo {
        let dir =
            std::env::temp_dir().join(format!("greencrag-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir); // absent on a first run
        fs::create_dir_all(dir.join("features")).unwrap();
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(dir.join("src/a.rs"), "").unwrap();
        fs::write(dir.join("src/b.rs"), "").unwrap();
        Repo(dir)
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.0.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn check(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_greencrag"))
            .arg("check")
            .arg("-C")
            .arg(&self.0)
            .args(args)
            .env_remove("NO_COLOR")
            .output()
            .unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0); // best effort: a temp directory
    }
}

fn feature(id: &str, code: &str, scenario: &str, after: &str) -> String {
    format!(
        "---\nid: {id}\ncode:\n  - {code}\n---\n# Title of {id}\n\n## Scenarios\n\n### {scenario}\n\n**Trigger.** A person asks.\n**Outcome.** It answers.\n\n## Rules\n\n- It answers.\n\n## Notes\n\nAfter, per Scenario:\n\n- `{scenario}`: {after}\n"
    )
}

fn out(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn err(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}

#[test]
fn a_clean_repository_says_ok_and_exits_0() {
    let r = Repo::new("clean");
    r.write(
        "features/one.md",
        &feature("one", "src/a.rs", "cli:one", "-"),
    );
    r.write(
        "features/two.md",
        &feature("two", "src/b.rs", "cli:two", "one"),
    );
    let o = r.check(&[]);
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(out(&o), "ok\n");
    assert!(err(&o).is_empty());
}

#[test]
fn findings_print_file_line_severity_check_and_exit_1() {
    let r = Repo::new("findings");
    let bad = feature("one", "src/a.rs", "cli:one", "-").replace("id: one", "id: other");
    r.write("features/one.md", &bad);
    let o = r.check(&[]);
    assert_eq!(o.status.code(), Some(1));
    let text = out(&o);
    assert!(
        text.starts_with("features/one.md:2: error id-mismatch: "),
        "{text}"
    );
    assert!(text.ends_with("1 errors, 0 warnings, 0 info\n"), "{text}");
    assert!(!text.contains('\x1b'), "no colour off a terminal");
}

#[test]
fn quiet_prints_findings_only() {
    let r = Repo::new("quiet");
    r.write(
        "features/one.md",
        &feature("one", "src/a.rs", "cli:one", "-"),
    );
    let o = r.check(&["-q"]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(out(&o), "");
    r.write(
        "features/two.md",
        &feature("two", "nowhere/", "cli:two", "-"),
    );
    let o = r.check(&["--quiet"]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        out(&o),
        "features/two.md:4: error code-glob-empty: `nowhere` matched no file in the repository\n"
    );
}

#[test]
fn derived_depends_on_checks() {
    let r = Repo::new("depends");
    r.write(
        "features/one.md",
        &feature("one", "src/a.rs", "cli:one", "two, ghost"),
    );
    r.write(
        "features/two.md",
        &feature("two", "src/b.rs", "cli:two", "one"),
    );
    let text = out(&r.check(&[]));
    assert!(text.contains("depends-on-unknown"), "{text}");
    assert!(text.contains("depends-on-cycle"), "{text}");
    assert!(text.contains("one -> two -> one"), "{text}");
}

#[test]
fn a_written_depends_on_is_key_unknown() {
    let r = Repo::new("written");
    let f = feature("one", "src/a.rs", "cli:one", "-").replace("code:", "depends_on: [two]\ncode:");
    r.write("features/one.md", &f);
    let text = out(&r.check(&[]));
    assert!(
        text.contains("features/one.md:3: error key-unknown"),
        "{text}"
    );
}

#[test]
fn overlap_is_split_by_symbol() {
    let r = Repo::new("overlap");
    r.write(
        "features/one.md",
        &feature("one", "src/a.rs", "cli:one", "-"),
    );
    r.write("features/two.md", &feature("two", "src", "cli:two", "-"));
    let text = out(&r.check(&[]));
    assert!(text.contains("code-overlap"), "{text}");
    r.write(
        "features/two.md",
        &feature("two", "src/a.rs:thing", "cli:two", "-"),
    );
    let text = out(&r.check(&[]));
    assert!(!text.contains("code-overlap"), "{text}");
}

#[test]
fn json_is_one_document_without_colour() {
    let r = Repo::new("json");
    r.write(
        "features/one.md",
        &feature("one", "src/a.rs", "cli:one", "-"),
    );
    let o = r.check(&["--json"]);
    assert_eq!(o.status.code(), Some(0));
    let text = out(&o);
    assert!(
        text.starts_with("{\"schema\":\"greencrag.check/1\",\"ok\":true"),
        "{text}"
    );
    assert_eq!(text.matches('\n').count(), 1);
    r.write(
        "features/two.md",
        &feature("two", "nowhere", "cli:two", "-"),
    );
    let text = out(&r.check(&["--json"]));
    assert!(text.contains("\"check\":\"code-glob-empty\""), "{text}");
    assert!(text.contains("\"line\":4"), "{text}");
}

#[test]
fn crlf_fails_cleanly_with_a_finding_not_a_crash() {
    let r = Repo::new("crlf");
    r.write(
        "features/one.md",
        &feature("one", "src/a.rs", "cli:one", "-").replace('\n', "\r\n"),
    );
    let o = r.check(&[]);
    assert_eq!(o.status.code(), Some(1));
    assert!(out(&o).contains("features/one.md:1: error frontmatter-parse: CRLF"));
}

#[test]
fn surface_list_maps_each_surface() {
    let r = Repo::new("surfaces");
    r.write(
        "features/one.md",
        &feature("one", "src/a.rs", "cli:one", "-"),
    );
    r.write("surfaces.txt", "# keys\ncli:one\ncli:missing\n");
    let o = r.check(&[
        "--surfaces",
        &r.0.join("surfaces.txt").display().to_string(),
    ]);
    assert_eq!(o.status.code(), Some(1));
    let text = out(&o);
    assert!(text.contains(":3: error surface-unmapped"), "{text}");
}

#[test]
fn governed_by_unchecked_is_one_summary_never_exit_3() {
    let r = Repo::new("governed");
    let f = feature("one", "src/a.rs", "cli:one", "-")
        .replace("code:", "governed_by: [ADR-1, ADR-2]\ncode:");
    r.write("features/one.md", &f);
    // The temp directory has no .adr.yaml above it, so greentopo cannot answer
    // (or is absent): either way the lookup is unchecked.
    let o = r.check(&[]);
    assert_eq!(o.status.code(), Some(0), "{} {}", out(&o), err(&o));
    assert_eq!(
        err(&o).matches("governed-by: not checked (").count(),
        1,
        "{}",
        err(&o)
    );
    assert_eq!(out(&o), "ok\n");
    let o = r.check(&["--no-governed-by"]);
    assert!(err(&o).is_empty());
}

#[test]
fn no_features_directory_means_nothing_runs() {
    let r = Repo::new("nofeatures");
    fs::remove_dir_all(r.0.join("features")).unwrap();
    let o = r.check(&[]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(out(&o), "ok\n");
    assert!(err(&o).contains("no features/ directory"));
}

#[test]
fn an_unreadable_features_directory_is_exit_3() {
    let r = Repo::new("notadir");
    fs::remove_dir_all(r.0.join("features")).unwrap();
    fs::write(r.0.join("features"), "a file, not a directory").unwrap();
    let o = r.check(&[]);
    assert_eq!(o.status.code(), Some(3));
    assert!(o.stdout.is_empty());
    assert!(err(&o).contains("features directory"));
}

#[test]
fn check_takes_no_operands() {
    let o = Command::new(env!("CARGO_BIN_EXE_greencrag"))
        .args(["check", "extra"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn short_options_bundle_as_in_posix() {
    let r = Repo::new("bundle");
    r.write(
        "features/one.md",
        &feature("one", "src/a.rs", "cli:one", "-"),
    );
    let root = r.0.display().to_string();
    for args in [
        vec!["-qC", root.as_str()],
        vec![format!("-qC{root}").leak() as &str],
    ] {
        let o = Command::new(env!("CARGO_BIN_EXE_greencrag"))
            .arg("check")
            .args(&args)
            .output()
            .unwrap();
        assert_eq!(o.status.code(), Some(0), "{args:?} {}", err(&o));
        assert_eq!(out(&o), "");
    }
}

#[test]
fn a_flag_without_a_value_refuses_one() {
    let o = Command::new(env!("CARGO_BIN_EXE_greencrag"))
        .args(["check", "--json=false"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("takes no value"));
}

/// relais's sixteen feature files are the format's reference: they lint clean.
/// The files they name are made as empty stubs, so the `code` globs match.
#[test]
fn relais_features_lint_clean() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/relais-features");
    let r = Repo::new("relais");
    let mut count = 0;
    for entry in fs::read_dir(&fixtures).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        count += 1;
        let text = fs::read_to_string(&path).unwrap();
        let name = path.file_name().unwrap().to_str().unwrap();
        r.write(&format!("features/{name}"), &text);
        let front = text.split("\n---\n").next().unwrap();
        for line in front.lines().filter_map(|l| l.strip_prefix("  - ")) {
            let file = line.split(':').next().unwrap().replace('*', "x");
            let file = if file.ends_with('/') {
                format!("{file}stub.rs")
            } else {
                file
            };
            r.write(&file, "");
        }
    }
    assert_eq!(count, 16);
    let o = r.check(&["--no-governed-by"]);
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(out(&o), "ok\n");
}
