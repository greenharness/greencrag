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
fn repo_files(root: &Path) -> Vec<String> {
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
    if let Ok(o) = listed {
        if o.status.success() {
            let mut files: Vec<String> = o
                .stdout
                .split(|b| *b == 0)
                .filter(|s| !s.is_empty())
                .filter_map(|s| std::str::from_utf8(s).ok())
                .filter(|p| root.join(p).exists())
                .map(str::to_string)
                .collect();
            files.sort();
            return files;
        }
    }
    let mut files = Vec::new();
    walk(root, root, &mut files);
    files.sort();
    files
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if name != ".git" && name != "target" && name != "node_modules" {
                walk(root, &path, out);
            }
        } else if let Ok(rel) = path.strip_prefix(root) {
            let parts: Vec<&str> = rel.iter().filter_map(|c| c.to_str()).collect();
            if parts.len() == rel.iter().count() {
                out.push(parts.join("/"));
            }
        }
    }
}

/// Run the check.
pub(crate) fn run(opts: &Options, colour: bool) -> Result<Report, Unreadable> {
    let root = match &opts.root {
        Some(r) => r.clone(),
        None => {
            std::env::current_dir().map_err(|e| Unreadable(format!("no working directory: {e}")))?
        }
    };
    let dir = root.join("features");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .map_err(|e| unreadable("the features directory", &dir, &e))?
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".md") && n.len() > 3)
        .collect();
    names.sort();

    let mut findings: Vec<Finding> = Vec::new();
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

    let surfaces = match &opts.surfaces {
        Some(p) => {
            let text =
                std::fs::read_to_string(p).map_err(|e| unreadable("the surface list", p, &e))?;
            Some(lint::read_surfaces(&p.display().to_string(), &text))
        }
        None => None,
    };
    let files = repo_files(&root);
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

fn render(findings: &[Finding], governed: &GovernedBy, opts: &Options, colour: bool) -> Report {
    let (errors, warnings, info) = (
        count(findings, Severity::Error),
        count(findings, Severity::Warning),
        count(findings, Severity::Info),
    );
    let note = governed
        .not_checked
        .as_ref()
        .map(|why| format!("governed-by: not checked ({why})"));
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
        let sev = if colour {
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
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// `greencrag.check/1`. `ok` is true when `check` exits 0: no error findings.
fn json(findings: &[Finding], governed: &GovernedBy, n: (usize, usize, usize)) -> String {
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
    let gb = match (&governed.not_checked, governed.skipped) {
        (_, true) => "\"skipped\"".to_string(),
        (Some(why), _) => format!("{{\"not_checked\":{}}}", esc(why)),
        (None, false) => "\"checked\"".to_string(),
    };
    format!(
        "{{\"schema\":\"greencrag.check/1\",\"ok\":{},\"errors\":{},\"warnings\":{},\"info\":{},\"governed_by\":{},\"findings\":[{}]}}\n",
        n.0 == 0,
        n.0,
        n.1,
        n.2,
        gb,
        items.join(",")
    )
}
