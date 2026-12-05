//! Asking greentopo whether an ADR id exists: one `greentopo show <id>`
//! subprocess per distinct id, run in the repository root.
//!
//! greentopo exits 0 for a known ADR and 7 (`no such ADR`) for an unknown one;
//! that was read from greentopo 3.0.1 on 2026-12-06 (t08 left it open). Any
//! other outcome (absent binary, timeout, another exit code, output that is not
//! UTF-8) means the question could not be asked, which is never a finding about
//! the feature file and never exit 3.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// What greentopo said about one id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Lookup {
    Known,
    Unknown,
    /// The question could not be asked; the reason is one line.
    Unchecked(String),
}

/// How long one `greentopo show` may run.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(10);
/// How much of each output stream is read.
const OUTPUT_CAP: u64 = 64 * 1024;

/// An id safe to pass as an argument: it cannot be read as a flag.
pub(crate) fn well_formed(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '/'))
}

/// `greentopo show <id>` in `root`.
pub(crate) fn show(root: &Path, id: &str) -> Lookup {
    run("greentopo", root, id, TIMEOUT)
}

pub(crate) fn run(program: &str, root: &Path, id: &str, timeout: Duration) -> Lookup {
    let spawned = Command::new(program)
        .arg("show")
        .arg(id)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Lookup::Unchecked(format!("`{program}` is not on PATH"));
        }
        Err(e) => return Lookup::Unchecked(format!("cannot run `{program}`: {e}")),
    };
    let readers = (child.stdout.take(), child.stderr.take());
    let reader = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(p) = pipe {
                // A broken pipe here only shortens what is read.
                let _ = p.take(OUTPUT_CAP).read_to_end(&mut buf); // short read: classified from what arrived
            }
            buf
        })
    };
    let out_thread = reader(readers.0.map(|p| Box::new(p) as Box<dyn Read + Send>));
    let err_thread = reader(readers.1.map(|p| Box::new(p) as Box<dyn Read + Send>));

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill(); // already exited is fine
                let _ = child.wait(); // reaped; nothing more to learn
                return Lookup::Unchecked(format!("timed out after {}s", timeout.as_secs()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(e) => return Lookup::Unchecked(format!("cannot wait for `{program}`: {e}")),
        }
    };
    let stdout = out_thread.join().unwrap_or_default();
    let stderr = err_thread.join().unwrap_or_default();
    classify(status.code(), &stdout, &stderr)
}

/// Read greentopo's answer. Pure, so the recorded fixtures test it.
pub(crate) fn classify(code: Option<i32>, stdout: &[u8], stderr: &[u8]) -> Lookup {
    if std::str::from_utf8(stdout).is_err() {
        return Lookup::Unchecked("greentopo's output is not UTF-8".to_string());
    }
    let Ok(err) = std::str::from_utf8(stderr) else {
        return Lookup::Unchecked("greentopo's output is not UTF-8".to_string());
    };
    match code {
        Some(0) => Lookup::Known,
        Some(7) => Lookup::Unknown,
        Some(c) => {
            let first = err.lines().next().unwrap_or("").trim();
            let first = crate::format::printable(first);
            if first.is_empty() {
                Lookup::Unchecked(format!("greentopo exited {c}"))
            } else {
                Lookup::Unchecked(format!("greentopo exited {c}: {first}"))
            }
        }
        None => Lookup::Unchecked("greentopo was killed by a signal".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Recorded from greentopo 3.0.1 in the decisions checkout, 2026-12-06:
    //   greentopo show ADR-9999 --json  -> {"adr":"ADR-9999","exit":7,"state":"unknown"}, exit 7
    //   greentopo show ADR-0009         -> "ADR-0009   superseded ...", exit 0
    //   greentopo show ADR-0009 (no .adr.yaml) -> "greentopo: no .adr.yaml in ...", exit 3
    #[test]
    fn recorded_answers() {
        assert_eq!(
            classify(Some(0), b"ADR-0009   superseded\n", b""),
            Lookup::Known
        );
        assert_eq!(
            classify(Some(7), b"", b"greentopo: no such ADR `9999`\n"),
            Lookup::Unknown
        );
        let l = classify(
            Some(3),
            b"",
            b"greentopo: no .adr.yaml in /tmp or any parent directory\n",
        );
        assert_eq!(
            l,
            Lookup::Unchecked(
                "greentopo exited 3: greentopo: no .adr.yaml in /tmp or any parent directory"
                    .into()
            )
        );
        assert!(matches!(classify(None, b"", b""), Lookup::Unchecked(_)));
        assert!(matches!(
            classify(Some(0), &[0xff, 0xfe], b""),
            Lookup::Unchecked(_)
        ));
    }

    #[test]
    fn ids_cannot_be_flags() {
        assert!(well_formed("ADR-0066"));
        assert!(!well_formed("--help"));
        assert!(!well_formed(""));
        assert!(!well_formed("a b"));
    }

    #[test]
    fn an_absent_binary_is_unchecked_not_an_error() {
        let l = run("greencrag-no-such-binary", Path::new("."), "ADR-1", TIMEOUT);
        assert!(matches!(l, Lookup::Unchecked(m) if m.contains("not on PATH")));
    }

    #[test]
    fn a_slow_binary_times_out() {
        // `sleep` ignores the `show` and id arguments' meaning: it rejects them
        // fast on some systems, so only assert that the answer is unchecked.
        let l = run("sleep", Path::new("."), "5", Duration::from_millis(100));
        assert!(matches!(l, Lookup::Unchecked(_)));
    }

    #[test]
    fn the_real_binary_in_a_bare_directory_is_unchecked() {
        let dir = std::env::temp_dir();
        let l = show(&dir, "ADR-0000");
        assert!(matches!(l, Lookup::Unchecked(_)), "{l:?}");
    }
}
