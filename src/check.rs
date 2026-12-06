//! `greencrag check`: read `features/*.md`, run the checks, render the report.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::adr::{self, Lookup};
use crate::format::{self, Feature, Finding, Severity};
use crate::lint::{self, Context, GovernedBy};

/// What `greencrag check` was asked.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Options {
    pub(crate) root: Option<PathBuf>,
    pub(crate) surfaces: Option<PathBuf>,
    pub(crate) no_governed_by: bool,
    pub(crate) json: bool,
    pub(crate) quiet: bool,
}

/// Whether severities are drawn in colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Colour {
    On,
    Off,
}

/// The finished run: what to print, and what to say on stderr.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Report {
    pub(crate) stdout: String,
    pub(crate) stderr: Option<String>,
    pub(crate) errors: usize,
}

/// The repository could not be read (exit 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unreadable(pub(crate) String);

fn unreadable(what: &str, path: &Path, e: &std::io::Error) -> Unreadable {
    Unreadable(format!("cannot read {what} {}: {e}", path.display()))
}

/// Every file of the repository, `/`-separated and relative: what git lists
/// (tracked and untracked, ignored files left out), else a walk.
fn repo_files(root: &Path) -> Result<Vec<String>, Unreadable> {
    let listed = Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .current_dir(root)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    if let Ok(listing) = listed {
        if listing.status.success() {
            let mut files: Vec<String> = listing
                .stdout
                .split(|b| *b == 0)
                .filter(|s| !s.is_empty())
                // A path that is not UTF-8 cannot be written in a `code` glob.
                .filter_map(|s| std::str::from_utf8(s).ok())
                .filter(|p| root.join(p).exists())
                .map(str::to_string)
                .collect();
            files.sort();
            return Ok(files);
        }
    }
    let mut files = walk(root, root)?;
    files.sort();
    Ok(files)
}

fn walk(root: &Path, dir: &Path) -> Result<Vec<String>, Unreadable> {
    let mut found = Vec::new();
    let entries = std::fs::read_dir(dir).map_err(|e| unreadable("the directory", dir, &e))?;
    for entry in entries {
        let entry = entry.map_err(|e| unreadable("an entry of", dir, &e))?;
        let path = entry.path();
        let name = entry.file_name();
        let kind = entry
            .file_type()
            .map_err(|e| unreadable("the file type of", &path, &e))?;
        if kind.is_dir() {
            if name != ".git" && name != "target" && name != "node_modules" {
                found.extend(walk(root, &path)?);
            }
        } else if let Ok(rel) = path.strip_prefix(root) {
            let parts: Vec<&str> = rel.iter().filter_map(|c| c.to_str()).collect();
            // A path that is not UTF-8 cannot be written in a `code` glob.
            if parts.len() == rel.iter().count() {
                found.push(parts.join("/"));
            }
        }
    }
    Ok(found)
}

/// What the `features/` directory held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Loaded {
    pub(crate) root: PathBuf,
    /// `None` when the repository has no `features/` directory.
    pub(crate) features: Option<Vec<Feature>>,
    /// The per-file findings of reading them.
    pub(crate) findings: Vec<Finding>,
}

/// The one loader of `check`, `for` and `show`: the root (the working
/// directory unless given), then every `features/*.md` in name order.
pub(crate) fn load(root: Option<&Path>) -> Result<Loaded, Unreadable> {
    let root = match root {
        Some(r) => r.to_path_buf(),
        None => {
            std::env::current_dir().map_err(|e| Unreadable(format!("no working directory: {e}")))?
        }
    };
    if !root.is_dir() {
        return Err(Unreadable(format!("{} is not a directory", root.display())));
    }
    let dir = root.join("features");
    // ADR-0093: with no `features/` nothing runs.
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Loaded {
                root,
                features: None,
                findings: Vec::new(),
            });
        }
        Err(e) => return Err(unreadable("the features directory", &dir, &e)),
    };
    let mut findings: Vec<Finding> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| unreadable("an entry of", &dir, &e))?;
        match entry.file_name().into_string() {
            Ok(name) if name.ends_with(".md") && name.len() > 3 => names.push(name),
            Ok(_) => {}
            Err(raw) => {
                let shown = raw.to_string_lossy().into_owned();
                if shown.ends_with(".md") {
                    findings.push(Finding::new(
                        &format!("features/{shown}"),
                        1,
                        Severity::Error,
                        "frontmatter-parse",
                        "the file name is not valid UTF-8",
                    ));
                }
            }
        }
    }
    names.sort();

    let mut features: Vec<Feature> = Vec::new();
    for name in &names {
        let path = dir.join(name);
        let rel = format!("features/{name}");
        let stem = name.trim_end_matches(".md");
        let bytes = std::fs::read(&path).map_err(|e| unreadable("feature file", &path, &e))?;
        match String::from_utf8(bytes) {
            Ok(src) => {
                let (feature, found) = format::parse(&rel, stem, &src);
                findings.extend(found);
                features.push(feature);
            }
            Err(_) => findings.push(Finding::new(
                &rel,
                1,
                Severity::Error,
                "frontmatter-parse",
                "the file is not valid UTF-8",
            )),
        }
    }
    Ok(Loaded {
        root,
        features: Some(features),
        findings,
    })
}

/// Run the check.
pub(crate) fn run(opts: &Options, colour: Colour) -> Result<Report, Unreadable> {
    let Loaded {
        root,
        features,
        mut findings,
    } = load(opts.root.as_deref())?;
    let Some(features) = features else {
        let governed = if opts.no_governed_by {
            GovernedBy::Skipped
        } else {
            GovernedBy::Checked
        };
        let mut report = render(&[], &governed, opts, colour);
        report.stderr = Some("no features/ directory: nothing to check".to_string());
        return Ok(report);
    };

    let surfaces = match &opts.surfaces {
        Some(p) => {
            let text =
                std::fs::read_to_string(p).map_err(|e| unreadable("the surface list", p, &e))?;
            Some(lint::read_surfaces(&p.display().to_string(), &text))
        }
        None => None,
    };
    let files = repo_files(&root)?;
    let mut ask = |id: &str| adr::show(&root, id);
    let adr: Option<&mut dyn FnMut(&str) -> Lookup> = if opts.no_governed_by {
        None
    } else {
        Some(&mut ask)
    };
    let (cross, governed) = lint::run(
        &features,
        Context {
            files: &files,
            surfaces: surfaces.as_ref(),
            adr,
        },
    );
    findings.extend(cross);
    findings.sort_by(|a, b| {
        (&a.file, a.line, a.severity, a.check, &a.message)
            .cmp(&(&b.file, b.line, b.severity, b.check, &b.message))
    });
    findings.dedup();
    Ok(render(&findings, &governed, opts, colour))
}

fn count(findings: &[Finding], s: Severity) -> usize {
    findings.iter().filter(|f| f.severity == s).count()
}

fn render(findings: &[Finding], governed: &GovernedBy, opts: &Options, colour: Colour) -> Report {
    let (errors, warnings, info) = (
        count(findings, Severity::Error),
        count(findings, Severity::Warning),
        count(findings, Severity::Info),
    );
    let note = match governed {
        GovernedBy::NotChecked { reason, unasked: 0 } => {
            Some(format!("governed-by: not checked ({reason})"))
        }
        GovernedBy::NotChecked { reason, unasked } => Some(format!(
            "governed-by: not checked ({reason}; {unasked} more entries not looked up)"
        )),
        GovernedBy::Checked | GovernedBy::Skipped => None,
    };
    if opts.json {
        return Report {
            stdout: json(findings, governed, (errors, warnings, info)),
            stderr: note,
            errors,
        };
    }
    let mut out = String::new();
    for f in findings {
        let sev = f.severity.as_str();
        let sev = if colour == Colour::On {
            let code = match f.severity {
                Severity::Error => "31",
                Severity::Warning => "33",
                Severity::Info => "36",
            };
            format!("\x1b[{code}m{sev}\x1b[0m")
        } else {
            sev.to_string()
        };
        out.push_str(&format!(
            "{}:{}: {sev} {}: {}\n",
            f.file, f.line, f.check, f.message
        ));
    }
    if !opts.quiet {
        if findings.is_empty() {
            out.push_str("ok\n");
        } else {
            out.push_str(&format!(
                "{errors} errors, {warnings} warnings, {info} info\n"
            ));
        }
    }
    Report {
        stdout: out,
        stderr: note,
        errors,
    }
}

fn esc(s: &str) -> String {
    let mut quoted = String::with_capacity(s.len() + 2);
    quoted.push('"');
    for c in s.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            c if (c as u32) < 0x20 => quoted.push_str(&format!("\\u{:04x}", c as u32)),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// `greencrag.check/1`. `ok` is true when `check` exits 0: no error findings.
fn json(findings: &[Finding], governed: &GovernedBy, counts: (usize, usize, usize)) -> String {
    let items: Vec<String> = findings
        .iter()
        .map(|f| {
            format!(
                "{{\"file\":{},\"line\":{},\"severity\":\"{}\",\"check\":\"{}\",\"message\":{}}}",
                esc(&f.file),
                f.line,
                f.severity.as_str(),
                f.check,
                esc(&f.message)
            )
        })
        .collect();
    let gb = match governed {
        GovernedBy::Skipped => "\"skipped\"".to_string(),
        GovernedBy::NotChecked { reason, .. } => format!("{{\"not_checked\":{}}}", esc(reason)),
        GovernedBy::Checked => "\"checked\"".to_string(),
    };
    format!(
        "{{\"schema\":\"greencrag.check/1\",\"ok\":{},\"errors\":{},\"warnings\":{},\"info\":{},\"governed_by\":{},\"findings\":[{}]}}\n",
        counts.0 == 0,
        counts.0,
        counts.1,
        counts.2,
        gb,
        items.join(",")
    )
}
