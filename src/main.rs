//! `greencrag` — lint and query a repository's `features/*.md` feature map.
//!
//! `check` lints the feature files; `for` and `show` query them.
//!
//! Writes no files. The only environment variable read is `NO_COLOR`. SIGINT
//! is not handled: the default disposition ends the process by signal, which a
//! shell reports as 130.

mod adr;
mod check;
mod format;
mod lint;
mod query;

use std::ffi::OsString;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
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
        (Exit::Findings, "error findings were reported (check)"),
        (Exit::Usage, "usage error"),
        (
            Exit::Unreadable,
            "repository unreadable, or output could not be written",
        ),
        (Exit::UnknownId, "unknown id (show)"),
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

/// The commands. Every `match` over one is exhaustive, so a new command fails
/// to compile until each place that knows commands handles it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Check,
    For,
    Show,
}

impl Command {
    fn named(name: &str) -> Option<Command> {
        match name {
            "check" => Some(Command::Check),
            "for" => Some(Command::For),
            "show" => Some(Command::Show),
            _ => None,
        }
    }

    fn allowed_flags(self) -> &'static [&'static str] {
        match self {
            Command::Check => &CHECK_FLAGS,
            Command::For => &FOR_FLAGS,
            Command::Show => &SHOW_FLAGS,
        }
    }
}

fn help_text() -> String {
    let mut text = String::from(
        "\
greencrag - lint and query a repository's feature map (features/*.md)

USAGE
    greencrag <command> [options]
    greencrag help <command>

COMMANDS
    check            lint features/*.md and report findings
        --no-governed-by   skip the greentopo lookup of `governed_by` ids
        --surfaces <file>  surface keys, one per line: each needs a Scenario,
                           unless marked `<key> | infra…` or `| unmapped…`
        --json             one greencrag.check/1 document on stdout
        -q, --quiet        findings only: no final tally
        -C, --root <dir>   the repository root (default: the working directory)
    for <path>...    which feature owns each path (features sorted by id)
        --stdin            read the paths from stdin, one per line
        -z                 with --stdin: NUL-separated paths
        --json             one greencrag.for/1 document on stdout
        -C, --root <dir>   the repository root (default: the working directory)
    show <id>        one feature, in full
        --json             one greencrag.show/1 document on stdout
        -C, --root <dir>   the repository root (default: the working directory)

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
                (colour is also off when stdout is not a terminal, or with --json)

greencrag writes no files.
",
    );
    text
}

/// What the command line asked for.
enum Request {
    Help,
    Version,
    Check(check::Options),
    For(query::ForOptions),
    Show(query::ShowOptions),
}

/// Flags that take a value, as `--flag value` or `--flag=value`.
const VALUE_FLAGS: [&str; 3] = ["-C", "--root", "--surfaces"];

const FOR_FLAGS: [&str; 5] = ["--json", "-C", "--root", "--stdin", "-z"];

const SHOW_FLAGS: [&str; 3] = ["--json", "-C", "--root"];

const CHECK_FLAGS: [&str; 8] = [
    "--no-governed-by",
    "--json",
    "-q",
    "--quiet",
    "-C",
    "--root",
    "--surfaces",
    "--",
];

/// The value of a flag that takes one: the next word.
fn take_value(name: &str, next: Option<OsString>) -> Result<String, String> {
    match next {
        Some(v) => v
            .into_string()
            .map_err(|v| format!("argument is not valid UTF-8: {}", v.to_string_lossy())),
        None => Err(format!("`{name}` needs a value (see --help)")),
    }
}

/// Read the arguments. Help and version win over everything else before `--`,
/// including a flag that would otherwise be an error.
fn parse(args: Vec<OsString>) -> Result<Request, String> {
    let mut operands: Vec<String> = Vec::new();
    let mut flags: Vec<(String, Option<String>)> = Vec::new();
    let mut options_ended = false;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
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
        } else if let Some(long) = arg.strip_prefix("--") {
            let (name, inline) = match long.split_once('=') {
                Some((n, v)) => (format!("--{n}"), Some(v.to_string())),
                None => (arg.to_string(), None),
            };
            if VALUE_FLAGS.contains(&name.as_str()) {
                let value = match inline {
                    Some(v) => v,
                    None => take_value(&name, args.next())?,
                };
                flags.push((name, Some(value)));
            } else if inline.is_some() {
                return Err(format!("`{name}` takes no value (see --help)"));
            } else {
                flags.push((name, None));
            }
        } else if arg.starts_with('-') && arg != "-" {
            // A bundle of short options: `-qC dir` and `-Cdir` read as in POSIX.
            for (at, c) in arg.char_indices().skip(1) {
                match c {
                    'h' => return Ok(Request::Help),
                    'V' => return Ok(Request::Version),
                    _ => {}
                }
                let name = format!("-{c}");
                if VALUE_FLAGS.contains(&name.as_str()) {
                    let rest = &arg[at + c.len_utf8()..];
                    let value = if rest.is_empty() {
                        take_value(&name, args.next())?
                    } else {
                        rest.to_string()
                    };
                    flags.push((name, Some(value)));
                    break;
                }
                flags.push((name, None));
            }
        } else {
            operands.push(arg.to_string());
        }
    }
    let command = match operands.first().map(String::as_str) {
        None => {
            return match flags.first() {
                Some((f, _)) => Err(format!("unknown option `{f}` (see --help)")),
                None => Err("no command given (see --help)".to_string()),
            }
        }
        Some("help") => {
            if let Some((f, _)) = flags.first() {
                return Err(format!("unknown option `{f}` (see --help)"));
            }
            return match operands.get(1).map(String::as_str) {
                None => Ok(Request::Help),
                Some(cmd) if Command::named(cmd).is_some() => Ok(Request::Help),
                Some(cmd) => Err(format!("help: unknown command `{cmd}` (see --help)")),
            };
        }
        Some(name) => match Command::named(name) {
            Some(command) => command,
            None => return Err(format!("unknown command `{name}` (see --help)")),
        },
    };
    let allowed = command.allowed_flags();
    if let Some((name, _)) = flags.iter().find(|(n, _)| !allowed.contains(&n.as_str())) {
        return Err(format!("unknown option `{name}` (see --help)"));
    }
    match command {
        Command::Check => parse_check(flags, &operands).map(Request::Check),
        Command::For => parse_for(flags, operands).map(Request::For),
        Command::Show => parse_show(flags, operands).map(Request::Show),
    }
}

fn parse_check(flags: Flags, operands: &[String]) -> Result<check::Options, String> {
    let mut opts = check::Options::default();
    for (name, value) in flags {
        match (name.as_str(), value) {
            ("--no-governed-by", _) => opts.no_governed_by = true,
            ("--json", _) => opts.json = true,
            ("-q" | "--quiet", _) => opts.quiet = true,
            ("-C" | "--root", Some(v)) => opts.root = Some(PathBuf::from(v)),
            ("--surfaces", Some(v)) => opts.surfaces = Some(PathBuf::from(v)),
            (other, _) => return Err(format!("unsupported use of `{other}` (see --help)")),
        }
    }
    if operands.len() > 1 {
        return Err("check takes no operands (see --help)".to_string());
    }
    Ok(opts)
}

type Flags = Vec<(String, Option<String>)>;

fn parse_for(flags: Flags, operands: Vec<String>) -> Result<query::ForOptions, String> {
    let mut root = None;
    let mut format = query::Format::Text;
    let mut stdin = false;
    let mut nul = false;
    for (name, value) in flags {
        match (name.as_str(), value) {
            ("--json", None) => format = query::Format::Json,
            ("--stdin", None) => stdin = true,
            ("-z", None) => nul = true,
            ("-C" | "--root", Some(v)) => root = Some(PathBuf::from(v)),
            (other, _) => return Err(format!("unsupported use of `{other}` (see --help)")),
        }
    }
    let paths: Vec<String> = operands.into_iter().skip(1).collect();
    let source = match (stdin, nul) {
        (false, true) => return Err("`-z` needs `--stdin` (see --help)".to_string()),
        (true, _) if !paths.is_empty() => {
            return Err("`--stdin` takes no path operands (see --help)".to_string())
        }
        (true, true) => query::PathSource::Stdin(query::Separator::Nul),
        (true, false) => query::PathSource::Stdin(query::Separator::Newline),
        (false, false) if paths.is_empty() => {
            return Err("for needs a path, or `--stdin` (see --help)".to_string())
        }
        (false, false) => query::PathSource::Operands(paths),
    };
    Ok(query::ForOptions {
        root,
        format,
        source,
    })
}

fn parse_show(flags: Flags, operands: Vec<String>) -> Result<query::ShowOptions, String> {
    let mut root = None;
    let mut format = query::Format::Text;
    for (name, value) in flags {
        match (name.as_str(), value) {
            ("--json", None) => format = query::Format::Json,
            ("-C" | "--root", Some(v)) => root = Some(PathBuf::from(v)),
            (other, _) => return Err(format!("unsupported use of `{other}` (see --help)")),
        }
    }
    let mut ids = operands.into_iter().skip(1);
    match (ids.next(), ids.next()) {
        (Some(id), None) => Ok(query::ShowOptions { root, format, id }),
        (None, _) => Err("show needs one id (see --help)".to_string()),
        (Some(_), Some(_)) => Err("show takes exactly one id (see --help)".to_string()),
    }
}

/// Print a finished query: its notes on stderr, its answer on stdout.
fn finish(answer: Result<query::Answer, query::QueryError>) -> Exit {
    match answer {
        Ok(answer) => {
            for note in &answer.notes {
                diag(note);
            }
            emit(&answer.stdout);
            Exit::Ok
        }
        Err(query::QueryError::Stdin(e)) => {
            diag(&format!("cannot read stdin: {e}"));
            Exit::Unreadable
        }
        Err(query::QueryError::StdinNotUtf8) => {
            diag("stdin is not valid UTF-8");
            Exit::Unreadable
        }
        Err(query::QueryError::Repo(check::Unreadable(message))) => {
            diag(&message);
            Exit::Unreadable
        }
        Err(query::QueryError::UnknownId { id, notes }) => {
            for note in &notes {
                diag(note);
            }
            diag(&format!("no feature with id `{}`", format::printable(&id)));
            Exit::UnknownId
        }
    }
}

/// Colour only on a terminal, never under `NO_COLOR`, never in `--json`.
fn colour_for(opts: &check::Options) -> check::Colour {
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    if opts.json || no_color || !std::io::stdout().is_terminal() {
        check::Colour::Off
    } else {
        check::Colour::On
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
        Ok(Request::Check(opts)) => match check::run(&opts, colour_for(&opts)) {
            Ok(report) => {
                if let Some(note) = &report.stderr {
                    diag(note);
                }
                emit(&report.stdout);
                if report.errors > 0 {
                    Exit::Findings
                } else {
                    Exit::Ok
                }
            }
            Err(check::Unreadable(message)) => {
                diag(&message);
                Exit::Unreadable
            }
        },
        Ok(Request::For(opts)) => finish(query::run_for(&opts, &mut std::io::stdin().lock())),
        Ok(Request::Show(opts)) => finish(query::run_show(&opts)),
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
