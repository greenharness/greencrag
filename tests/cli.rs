use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_greencrag"))
        .args(args)
        .output()
        .unwrap()
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

fn assert_help(output: &Output) {
    assert_eq!(output.status.code(), Some(0));
    let stdout = stdout_of(output);
    for needle in [
        "check",
        "for <path>",
        "show <id>",
        "EXIT CODES",
        "unknown id",
        "NO_COLOR",
        "output could not be written",
    ] {
        assert!(stdout.contains(needle), "help lacks {needle}");
    }
}

#[test]
fn no_arguments_is_a_usage_error() {
    let output = run(&[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(stderr_of(&output).contains("USAGE"));
}

#[test]
fn short_and_long_help() {
    assert_help(&run(&["-h"]));
    assert_help(&run(&["--help"]));
}

#[test]
fn help_after_a_command_or_after_a_bad_flag() {
    assert_help(&run(&["check", "--help"]));
    assert_help(&run(&["--bogus", "--help"]));
}

#[test]
fn help_subcommand() {
    assert_help(&run(&["help", "check"]));
    assert_help(&run(&["help"]));
    assert_eq!(run(&["help", "nope"]).status.code(), Some(2));
}

#[test]
fn short_and_long_version() {
    for flag in ["-V", "--version"] {
        let output = run(&[flag]);
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(
            stdout_of(&output).trim(),
            format!("greencrag {}", env!("CARGO_PKG_VERSION"))
        );
    }
}

#[test]
fn help_after_double_dash_is_an_operand() {
    let output = run(&["for", "--", "--help"]);
    // `--help` is a path here: the crate root has no `features/`, so the
    // answer is empty and the exit is 0.
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
}

#[test]
fn unknown_flag_is_usage_and_named() {
    let output = run(&["check", "--bogus"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(stderr_of(&output).contains("--bogus"));
}

#[test]
fn unknown_command_is_usage() {
    let output = run(&["frobnicate"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}

#[cfg(unix)]
#[test]
fn non_utf8_argument_is_usage_and_named() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let output = Command::new(env!("CARGO_BIN_EXE_greencrag"))
        .arg(OsStr::from_bytes(b"caf\xe9"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr_of(&output).contains("not valid UTF-8"));
}

/// The read end of the pipe is closed BEFORE the child is spawned, so the
/// child's first write fails with EPIPE deterministically; there is no race
/// between the reader closing and the writer writing. (`std::io::pipe` needs
/// Rust 1.87; tests build with the pinned toolchain, not the MSRV.)
#[cfg(unix)]
#[test]
fn closed_stdout_exits_141() {
    use std::process::Stdio;
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let status = Command::new(env!("CARGO_BIN_EXE_greencrag"))
        .arg("--help")
        .stdout(Stdio::from(writer))
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(141));
}

#[test]
fn for_and_show_without_a_root_value_are_usage_errors() {
    for args in [&["for", "-C"][..], &["show", "-C"], &["for", "a.rs", "-C"]] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
    }
}

#[test]
fn for_maps_an_absolute_path_under_the_root_and_a_dot_slash_path() {
    let root = std::env::temp_dir().join(format!("greencrag-cli-root-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root); // absent on a first run
    std::fs::create_dir_all(root.join("features")).unwrap();
    std::fs::write(
        root.join("features/a.md"),
        "---\nid: a\ncode:\n  - src/a.rs\n  - src/b.rs\n---\n# A\n\n## Scenarios\n\n### s\n\n**Trigger.** t.\n**Outcome.** o.\n\n## Rules\n\n- r.\n",
    )
    .unwrap();
    let absolute = root.join("src/a.rs");
    let output = run(&[
        "for",
        "-C",
        root.to_str().unwrap(),
        absolute.to_str().unwrap(),
        "./src/b.rs",
        "--json",
    ]);
    let _ = std::fs::remove_dir_all(&root); // best-effort cleanup of a temp dir
    assert_eq!(output.status.code(), Some(0), "{}", stderr_of(&output));
    let text = stdout_of(&output);
    assert!(
        text.contains("\"paths\":[\"src/a.rs\",\"src/b.rs\"]"),
        "{text}"
    );
    assert!(text.contains("\"matched_total\":1"), "{text}");
    assert!(
        text.contains("\"matched_code\":[\"src/a.rs\",\"src/b.rs\"]"),
        "{text}"
    );
    assert!(text.contains("\"unmatched_paths\":[]"), "{text}");
}
