//! `greencrag` — lint and query a repository's `features/*.md` feature map.
//!
//! P2 scaffold: the command line, the exit codes and the output discipline are
//! in place; `check`, `for` and `show` are stubs that exit 2 until P3/P4.
//!
//! Writes no files. The only environment variable read is `NO_COLOR`. SIGINT
//! is not handled: the default disposition ends the process by signal, which a
//! shell reports as 130.

use std::ffi::OsString;
use std::io::Write;
use std::process::ExitCode;

/// The exit codes, which are the contract. Every one is named in `--help`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Exit {
    Ok = 0,
    Findings = 1,
    Usage = 2,
    Unreadable = 3,
    UnknownId = 4,
    BrokenPipe = 141,
}

impl Exit {
    /// Every code with its meaning, so `--help` cannot drift from the enum.
    const ALL: [(Exit, &'static str); 6] = [
        (Exit::Ok, "clean: no findings, or the answer was printed"),
        (Exit::Findings, "findings were reported (check)"),
        (
            Exit::Usage,
            "usage error (also: a command not implemented yet)",
        ),
        (
            Exit::Unreadable,
            "repository unreadable, or output could not be written",
        ),
        (Exit::UnknownId, "unknown id (for, show)"),
        (Exit::BrokenPipe, "the reader of stdout went away (SIGPIPE)"),
    ];
}

impl From<Exit> for ExitCode {
    fn from(exit: Exit) -> ExitCode {
        ExitCode::from(exit as u8)
    }
}

/// Write a diagnostic to stderr. A failing stderr has nowhere to report to, so
/// the error is ignored rather than turned into a panic.
fn diag(message: &str) {
    let _ = writeln!(std::io::stderr().lock(), "greencrag: {message}"); // stderr is closed: nowhere left to report it
}

/// Write to stdout, and end quietly when nobody is reading.
///
/// Rust starts a program with SIGPIPE ignored, so a write to a closed pipe
/// returns EPIPE and `println!` would panic. Restoring the default disposition
/// needs `unsafe`, which is forbidden here, so the cure is at the write: every
/// print goes through here, and a closed pipe ends the process with the status
/// a shell would report had the kernel done it (128 + SIGPIPE = 141). Any other
/// write failure is exit 3.
fn emit(text: &str) {
    let mut out = std::io::stdout().lock();
    if let Err(e) = out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        if e.kind() == std::io::ErrorKind::BrokenPipe {
            std::process::exit(i32::from(Exit::BrokenPipe as u8));
        }
        diag(&format!("cannot write to stdout: {e}"));
        std::process::exit(i32::from(Exit::Unreadable as u8));
    }
}

const COMMANDS: [&str; 3] = ["check", "for", "show"];

fn help_text() -> String {
    let mut text = String::from(
        "\
greencrag - lint and query a repository's feature map (features/*.md)

USAGE
    greencrag <command> [options]
    greencrag help <command>

COMMANDS
    check            lint features/*.md and report findings
    for <path>...    which feature owns each path
    show <id>        one feature, in full

OPTIONS
    -h, --help       print this help and exit 0 (anywhere before `--`)
    -V, --version    print the version and exit 0 (anywhere before `--`)
    --               end of options; what follows is an operand

EXIT CODES
",
    );
    for (exit, meaning) in Exit::ALL {
        text.push_str(&format!("    {:<4} {meaning}\n", exit as u8));
    }
    text.push_str(
        "    130  interrupted (SIGINT)

ENVIRONMENT
    NO_COLOR    set to disable colour; the only variable read

greencrag writes no files.
",
    );
    text
}

/// What the command line asked for.
enum Request {
    Help,
    Version,
    Command(String),
}

/// Read the arguments. Help and version win over everything else before `--`,
/// including a flag that would otherwise be an error.
fn parse(args: Vec<OsString>) -> Result<Request, String> {
    let mut operands: Vec<String> = Vec::new();
    let mut unknown: Option<String> = None;
    let mut options_ended = false;
    for arg in args {
        let Some(arg) = arg.to_str() else {
            return Err(format!(
                "argument is not valid UTF-8: {}",
                arg.to_string_lossy()
            ));
        };
        if options_ended {
            operands.push(arg.to_string());
        } else if arg == "--" {
            options_ended = true;
        } else if arg == "-h" || arg == "--help" {
            return Ok(Request::Help);
        } else if arg == "-V" || arg == "--version" {
            return Ok(Request::Version);
        } else if arg.starts_with('-') && arg != "-" {
            unknown.get_or_insert_with(|| arg.to_string());
        } else {
            operands.push(arg.to_string());
        }
    }
    if let Some(flag) = unknown {
        return Err(format!("unknown option `{flag}` (see --help)"));
    }
    match operands.first().map(String::as_str) {
        None => Err("no command given (see --help)".to_string()),
        Some("help") => match operands.get(1).map(String::as_str) {
            None => Ok(Request::Help),
            Some(cmd) if COMMANDS.contains(&cmd) => Ok(Request::Help),
            Some(cmd) => Err(format!("help: unknown command `{cmd}` (see --help)")),
        },
        Some(cmd) if COMMANDS.contains(&cmd) => Ok(Request::Command(cmd.to_string())),
        Some(other) => Err(format!("unknown command `{other}` (see --help)")),
    }
}

fn run(args: Vec<OsString>) -> Exit {
    match parse(args) {
        Ok(Request::Help) => {
            emit(&help_text());
            Exit::Ok
        }
        Ok(Request::Version) => {
            emit(&format!("greencrag {}\n", env!("CARGO_PKG_VERSION")));
            Exit::Ok
        }
        Ok(Request::Command(cmd)) => {
            diag(&format!("{cmd}: not implemented yet"));
            Exit::Usage
        }
        Err(message) => {
            diag(&message);
            // The usage goes to stderr with the error: stdout stays data only.
            let _ = write!(std::io::stderr().lock(), "{}", help_text()); // stderr is closed: nowhere left to report it
            Exit::Usage
        }
    }
}

fn main() -> ExitCode {
    run(std::env::args_os().skip(1).collect()).into()
}
