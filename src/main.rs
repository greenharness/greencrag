//! `greencrag` — lint and query a repository's `features/*.md` feature map.
//!
//! P2 scaffold: the command line, the exit codes and the output discipline are
//! in place; `check`, `for` and `show` are stubs that exit 2 until P3/P4.
//!
//! Writes no files. The only environment variable read is `NO_COLOR`, and
//! flags win. SIGINT is not handled: the default disposition ends the process
//! by signal, which a shell reports as 130.

use std::io::Write;
use std::process::ExitCode;

/// Clean: nothing to report.
const E_OK: u8 = 0;
/// Usage error: unknown command or flag, missing argument.
const E_USAGE: u8 = 2;

/// Write to stdout, and end quietly when nobody is reading.
///
/// Rust starts a program with SIGPIPE ignored, so a write to a closed pipe
/// returns EPIPE and `println!` would panic. Restoring the default disposition
/// needs `unsafe`, which is forbidden here, so the cure is at the write: every
/// print goes through here, and a closed pipe ends the process with the status
/// a shell would report had the kernel done it (128 + SIGPIPE = 141). Any other
/// write failure is a tool failure and exits 3.
fn emit(text: &str) {
    let mut out = std::io::stdout().lock();
    if let Err(e) = out.write_all(text.as_bytes()) {
        if e.kind() == std::io::ErrorKind::BrokenPipe {
            std::process::exit(141);
        }
        eprintln!("greencrag: cannot write to stdout: {e}");
        std::process::exit(3);
    }
}

const USAGE: &str = "\
greencrag - lint and query a repository's feature map (features/*.md)

USAGE
    greencrag <command> [options]

COMMANDS
    check            lint features/*.md and report findings
    for <path>...    which feature owns each path
    show <id>        one feature, in full

OPTIONS
    -h, --help       print this help and exit 0
    -V, --version    print the version and exit 0

EXIT CODES
    0    clean: no findings, or the answer was printed
    1    findings were reported (check)
    2    usage error (also: a command not implemented yet)
    3    the repository could not be read
    4    unknown id (for, show)
    130  interrupted (SIGINT)
    141  the reader of stdout went away (SIGPIPE)

ENVIRONMENT
    NO_COLOR    set to disable colour; the only variable read. Flags win.

greencrag writes no files.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => {
            eprint!("{USAGE}");
            ExitCode::from(E_USAGE)
        }
        Some("-h" | "--help") => {
            emit(USAGE);
            ExitCode::from(E_OK)
        }
        Some("-V" | "--version") => {
            emit(&format!("greencrag {}\n", env!("CARGO_PKG_VERSION")));
            ExitCode::from(E_OK)
        }
        Some(cmd @ ("check" | "for" | "show")) => {
            eprintln!("greencrag: {cmd}: not implemented yet");
            ExitCode::from(E_USAGE)
        }
        Some(other) => {
            eprintln!("greencrag: unknown command or option `{other}` (see --help)");
            ExitCode::from(E_USAGE)
        }
    }
}
