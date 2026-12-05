use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_greencrag"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn help_lists_commands_and_exit_codes() {
    let o = run(&["--help"]);
    assert_eq!(o.status.code(), Some(0));
    let t = String::from_utf8(o.stdout).unwrap();
    for needle in [
        "check",
        "for <path>",
        "show <id>",
        "EXIT CODES",
        "unknown id",
        "NO_COLOR",
    ] {
        assert!(t.contains(needle), "help lacks {needle}");
    }
}

#[test]
fn version_names_the_crate_version() {
    let o = run(&["--version"]);
    assert_eq!(o.status.code(), Some(0));
    let t = String::from_utf8(o.stdout).unwrap();
    assert_eq!(t.trim(), format!("greencrag {}", env!("CARGO_PKG_VERSION")));
}

#[test]
fn stubs_exit_2_with_nothing_on_stdout() {
    for cmd in ["check", "for", "show"] {
        let o = run(&[cmd]);
        assert_eq!(o.status.code(), Some(2), "{cmd}");
        assert!(o.stdout.is_empty(), "{cmd}");
        assert!(String::from_utf8(o.stderr)
            .unwrap()
            .contains("not implemented yet"));
    }
}

#[test]
fn unknown_command_is_usage() {
    let o = run(&["frobnicate"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty());
}
