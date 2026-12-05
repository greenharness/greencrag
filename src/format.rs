//! The `features/<id>.md` format: front matter, body sections, Notes `After`
//! list. One file in, one [`Feature`] and its per-file findings out.
//!
//! Front matter is read by greentopo-core's YAML dialect (`split_frontmatter`,
//! `parse`, `unknown_fields`); the body is read line by line. Line numbers are
//! file lines, 1-based, so a finding opens the editor on the right line.

use greentopo_core::glob;
use greentopo_core::parse::unknown_fields;
use greentopo_core::yaml::{self, Node};

/// How loudly a finding speaks. Only `Error` makes `check` exit 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

/// One thing `check` reports, at a file and a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Finding {
    pub(crate) file: String,
    pub(crate) line: usize,
    pub(crate) severity: Severity,
    pub(crate) check: &'static str,
    pub(crate) message: String,
}

impl Finding {
    pub(crate) fn new(
        file: &str,
        line: usize,
        severity: Severity,
        check: &'static str,
        message: impl AsRef<str>,
    ) -> Self {
        Finding {
            file: file.to_string(),
            line,
            severity,
            check,
            message: printable(message.as_ref()),
        }
    }
}

/// Text from a file is echoed into a terminal: control characters become `?`
/// so a feature file cannot move the cursor or retitle the window.
pub(crate) fn printable(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

/// One `code:` entry: a glob, optionally narrowed to a symbol (`path:symbol`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CodeEntry {
    pub(crate) glob: String,
    pub(crate) symbol: Option<String>,
    pub(crate) line: usize,
}

/// A value with the line it was written on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Spanned {
    pub(crate) text: String,
    pub(crate) line: usize,
}

/// One line of the Notes `After, per Scenario` list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct After {
    pub(crate) scenario: String,
    pub(crate) ids: Vec<String>,
    pub(crate) line: usize,
}

/// One feature file, as far as it could be read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Feature {
    /// Repository-relative path, as printed.
    pub(crate) file: String,
    /// The file stem: what the feature is called when `id` is wrong or absent.
    pub(crate) stem: String,
    pub(crate) id: Option<Spanned>,
    pub(crate) code: Vec<CodeEntry>,
    pub(crate) governed_by: Vec<Spanned>,
    /// Scenario names with their heading line.
    pub(crate) scenarios: Vec<Spanned>,
    pub(crate) after: Vec<After>,
}

const KEYS: [&str; 3] = ["id", "code", "governed_by"];

/// Read one feature file. `file` is the printed path, `stem` the file stem.
pub(crate) fn parse(file: &str, stem: &str, src: &str) -> (Feature, Vec<Finding>) {
    let mut feature = Feature {
        file: file.to_string(),
        stem: stem.to_string(),
        ..Feature::default()
    };
    let mut out = Vec::new();
    if src.contains('\r') {
        out.push(Finding::new(
            file,
            1,
            Severity::Error,
            "frontmatter-parse",
            "CRLF line endings: convert the file to LF",
        ));
        return (feature, out);
    }
    let Some((fm, start, body)) = yaml::split_frontmatter(src) else {
        out.push(Finding::new(
            file,
            1,
            Severity::Error,
            "frontmatter-parse",
            "no front matter: the file must open with a `---` block",
        ));
        return (feature, out);
    };
    // `start` is the file line the front matter text starts on; the YAML
    // parser counts from 1 inside the slice.
    let offset = start - 1;
    front(file, stem, &fm, offset, &mut feature, &mut out);
    let body_first = offset + fm.matches('\n').count() + 3;
    self::body(file, body, body_first, &mut feature, &mut out);
    (feature, out)
}

fn front(file: &str, stem: &str, fm: &str, offset: usize, f: &mut Feature, out: &mut Vec<Finding>) {
    let node = match yaml::parse(fm) {
        Ok(n) => n,
        Err(e) => {
            out.push(Finding::new(
                file,
                e.line + offset,
                Severity::Error,
                "frontmatter-parse",
                format!("outside the front matter dialect: {}", e.message),
            ));
            return;
        }
    };
    let Some(map) = node.as_map() else {
        out.push(Finding::new(
            file,
            1 + offset,
            Severity::Error,
            "frontmatter-parse",
            format!("front matter must be a map of keys, found {}", node.kind()),
        ));
        return;
    };
    for u in unknown_fields(&node, &KEYS, "feature", file) {
        let line = u.line.unwrap_or(1) + offset;
        let key = map
            .iter()
            .find(|(_, n)| n.line == u.line.unwrap_or(0))
            .map_or("", |(k, _)| k.as_str());
        let note = match key {
            "depends_on" => {
                "; `depends_on` is derived from the Notes `After, per Scenario` list, never written"
            }
            "part_of" => "; `part_of` is not part of the format",
            _ => "",
        };
        out.push(Finding::new(
            file,
            line,
            Severity::Error,
            "key-unknown",
            format!("{}{note} (allowed: id, code, governed_by)", u.message),
        ));
    }

    match node.get("id") {
        None => out.push(Finding::new(
            file,
            1 + offset,
            Severity::Error,
            "key-required",
            "`id` is missing",
        )),
        Some(n) => match n.as_str().filter(|s| !s.is_empty()) {
            Some(id) => {
                f.id = Some(Spanned {
                    text: id.to_string(),
                    line: n.line + offset,
                });
                if id != stem {
                    out.push(Finding::new(
                        file,
                        n.line + offset,
                        Severity::Error,
                        "id-mismatch",
                        format!("`id` is `{id}` but the file stem is `{stem}`"),
                    ));
                }
            }
            None => out.push(Finding::new(
                file,
                n.line + offset,
                Severity::Error,
                "key-required",
                format!("`id` must be a non-empty string, found {}", n.kind()),
            )),
        },
    }

    match node.get("code") {
        None => out.push(Finding::new(
            file,
            1 + offset,
            Severity::Error,
            "key-required",
            "`code` is missing",
        )),
        Some(n) => match n.as_seq() {
            Some(items) if !items.is_empty() => code(file, items, offset, f, out),
            Some(_) => out.push(Finding::new(
                file,
                n.line + offset,
                Severity::Error,
                "key-required",
                "`code` is empty: list at least one glob",
            )),
            None => out.push(Finding::new(
                file,
                n.line + offset,
                Severity::Error,
                "key-required",
                format!("`code` must be a list of globs, found {}", n.kind()),
            )),
        },
    }

    if let Some(n) = node.get("governed_by") {
        match n.as_seq() {
            Some(items) => {
                for item in items {
                    match item.as_str().filter(|s| !s.is_empty()) {
                        Some(s) => f.governed_by.push(Spanned {
                            text: s.to_string(),
                            line: item.line + offset,
                        }),
                        None => out.push(Finding::new(
                            file,
                            item.line + offset,
                            Severity::Error,
                            "frontmatter-parse",
                            format!("`governed_by` holds ADR ids, found {}", item.kind()),
                        )),
                    }
                }
            }
            None => out.push(Finding::new(
                file,
                n.line + offset,
                Severity::Error,
                "frontmatter-parse",
                format!("`governed_by` must be a list, found {}", n.kind()),
            )),
        }
    }
}

fn code(file: &str, items: &[Node], offset: usize, f: &mut Feature, out: &mut Vec<Finding>) {
    for item in items {
        let line = item.line + offset;
        let Some(raw) = item.as_str() else {
            out.push(Finding::new(
                file,
                line,
                Severity::Error,
                "code-glob-invalid",
                format!("`code` holds globs, found {}", item.kind()),
            ));
            continue;
        };
        let (glob_text, symbol) = match raw.split_once(':') {
            Some((g, s)) => (g, Some(s)),
            None => (raw, None),
        };
        // `dir/` is the shorthand for the directory and everything below it;
        // greentopo's own dialect rejects the trailing slash, so it goes
        // before the glob is judged.
        let glob_text = glob_text
            .strip_suffix('/')
            .filter(|g| !g.is_empty() && !g.ends_with('/'))
            .unwrap_or(glob_text);
        let problem = if let Some(why) = glob::bad(glob_text) {
            Some(why)
        } else if glob_text.split('/').any(|seg| seg == "..") {
            Some("a glob cannot contain `..`".to_string())
        } else if symbol.is_some_and(|s| s.trim().is_empty()) {
            Some("the symbol after `:` is empty".to_string())
        } else {
            None
        };
        match problem {
            Some(why) => out.push(Finding::new(
                file,
                line,
                Severity::Error,
                "code-glob-invalid",
                format!("`{raw}`: {why}"),
            )),
            None => f.code.push(CodeEntry {
                glob: glob_text.to_string(),
                symbol: symbol.map(|s| s.trim().to_string()),
                line,
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    None,
    Scenarios,
    Rules,
    Notes,
    Other,
}

struct Open {
    name: String,
    line: usize,
    trigger: bool,
    outcome: bool,
}

fn close(file: &str, open: &mut Option<Open>, f: &mut Feature, out: &mut Vec<Finding>) {
    let Some(o) = open.take() else { return };
    for (found, label) in [(o.trigger, "**Trigger.**"), (o.outcome, "**Outcome.**")] {
        if !found {
            out.push(Finding::new(
                file,
                o.line,
                Severity::Error,
                "scenario-incomplete",
                format!("scenario `{}` lacks a {label} line", o.name),
            ));
        }
    }
    f.scenarios.push(Spanned {
        text: o.name,
        line: o.line,
    });
}

fn body(file: &str, text: &str, first: usize, f: &mut Feature, out: &mut Vec<Finding>) {
    let mut section = Section::None;
    let mut fenced = false;
    let mut titles = 0usize;
    let mut seen: Vec<&str> = Vec::new();
    let mut open: Option<Open> = None;
    let mut rules = 0usize;
    let mut in_after = false;
    let mut after_found = false;
    let mut scenarios_line = None;
    let mut rules_line = None;

    for (i, line) in text.lines().enumerate() {
        let n = first + i;
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if let Some(title) = line.strip_prefix("# ") {
            titles += 1;
            if titles == 2 {
                out.push(Finding::new(
                    file,
                    n,
                    Severity::Error,
                    "title-count",
                    format!(
                        "a second `# ` heading (`{}`): the file has one title",
                        title.trim()
                    ),
                ));
            }
        } else if let Some(heading) = line.strip_prefix("## ") {
            close(file, &mut open, f, out);
            in_after = false;
            let heading = heading.trim();
            let known = ["Scenarios", "Rules", "Notes"]
                .into_iter()
                .find(|k| *k == heading);
            match known {
                Some(k) if seen.contains(&k) => out.push(Finding::new(
                    file,
                    n,
                    Severity::Error,
                    "section-unknown",
                    format!("`## {k}` appears twice"),
                )),
                Some(k) => {
                    seen.push(k);
                    section = match k {
                        "Scenarios" => {
                            scenarios_line = Some(n);
                            Section::Scenarios
                        }
                        "Rules" => {
                            rules_line = Some(n);
                            Section::Rules
                        }
                        _ => Section::Notes,
                    };
                }
                None => {
                    section = Section::Other;
                    out.push(Finding::new(
                        file,
                        n,
                        Severity::Error,
                        "section-unknown",
                        format!(
                            "`## {heading}` is not a section (allowed: Scenarios, Rules, Notes)"
                        ),
                    ));
                }
            }
        } else if let (Some(name), Section::Scenarios) = (line.strip_prefix("### "), section) {
            close(file, &mut open, f, out);
            open = Some(Open {
                name: name.trim().to_string(),
                line: n,
                trigger: false,
                outcome: false,
            });
        } else {
            match section {
                Section::Scenarios => {
                    if let Some(o) = open.as_mut() {
                        if let Some(rest) = line.strip_prefix("**Trigger.**") {
                            o.trigger = !rest.trim().is_empty();
                        } else if let Some(rest) = line.strip_prefix("**Outcome.**") {
                            o.outcome = !rest.trim().is_empty();
                        }
                    }
                }
                Section::Rules => {
                    let bullet = line.strip_prefix("- ").or_else(|| line.strip_prefix("* "));
                    if bullet.is_some_and(|b| !b.trim().is_empty()) {
                        rules += 1;
                    }
                }
                Section::Notes => notes(file, line, n, &mut in_after, &mut after_found, f, out),
                Section::None | Section::Other => {}
            }
        }
    }
    close(file, &mut open, f, out);

    if titles == 0 {
        out.push(Finding::new(
            file,
            first,
            Severity::Error,
            "title-count",
            "the file has no `# ` title heading",
        ));
    }
    if f.scenarios.is_empty() {
        out.push(Finding::new(
            file,
            scenarios_line.unwrap_or(first),
            Severity::Error,
            "section-missing",
            "`## Scenarios` is absent or has no `### ` scenario",
        ));
    }
    if rules == 0 {
        out.push(Finding::new(
            file,
            rules_line.unwrap_or(first),
            Severity::Error,
            "section-missing",
            "`## Rules` is absent or has no bullet",
        ));
    }
    if !after_found && !f.scenarios.is_empty() {
        out.push(Finding::new(
            file,
            first,
            Severity::Info,
            "notes-after-missing",
            "no `After, per Scenario` list in Notes: this feature depends on nothing",
        ));
    }
    for a in &f.after {
        if !f.scenarios.iter().any(|s| s.text == a.scenario) {
            out.push(Finding::new(
                file,
                a.line,
                Severity::Error,
                "after-unknown-scenario",
                format!(
                    "`After` names scenario `{}`, which this file lacks",
                    a.scenario
                ),
            ));
        }
    }
}

/// One Notes line: the `After, per Scenario` list is `- \`name\`: id, id` or
/// `- \`name\`: -`. Anything else in Notes is prose and never checked.
fn notes(
    file: &str,
    line: &str,
    n: usize,
    in_after: &mut bool,
    after_found: &mut bool,
    f: &mut Feature,
    out: &mut Vec<Finding>,
) {
    if line.starts_with("After, per Scenario") {
        *in_after = true;
        *after_found = true;
        return;
    }
    if !*in_after {
        return;
    }
    if line.trim().is_empty() {
        return;
    }
    let Some(rest) = line.strip_prefix("- ") else {
        *in_after = false;
        return;
    };
    let parsed = rest
        .strip_prefix('`')
        .and_then(|r| r.split_once('`'))
        .and_then(|(name, tail)| tail.strip_prefix(':').map(|t| (name, t.trim())));
    match parsed {
        Some((name, list)) => {
            let ids = if list == "-" || list.is_empty() {
                Vec::new()
            } else {
                list.split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty() && s != "-")
                    .collect()
            };
            f.after.push(After {
                scenario: name.to_string(),
                ids,
                line: n,
            });
        }
        None => out.push(Finding::new(
            file,
            n,
            Severity::Warning,
            "after-malformed",
            "an `After` line reads `- \\`scenario\\`: feature-id, feature-id` or `: -`",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "---\nid: a-feature\ncode:\n  - src/a/\n  - src/b.rs:thing\n---\n# A feature\n\n## Scenarios\n\n### cli:x run\n\n**Trigger.** A person runs it.\n**Outcome.** It runs.\n\n## Rules\n\n- It runs.\n\n## Notes\n\nAfter, per Scenario (the source of `depends_on`):\n\n- `cli:x run`: other-one, -\n";

    fn checks(findings: &[Finding]) -> Vec<&'static str> {
        findings.iter().map(|f| f.check).collect()
    }

    #[test]
    fn a_good_file_has_no_findings_and_reads_back() {
        let (f, found) = parse("features/a-feature.md", "a-feature", GOOD);
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(
            f.id.as_ref().map(|s| (s.text.as_str(), s.line)),
            Some(("a-feature", 2))
        );
        assert_eq!(f.code.len(), 2);
        assert_eq!(f.code[0].line, 4);
        assert_eq!(f.code[1].symbol.as_deref(), Some("thing"));
        assert_eq!(f.scenarios[0].line, 11);
        assert_eq!(f.after[0].ids, vec!["other-one"]);
    }

    #[test]
    fn real_line_numbers_not_the_slice_line() {
        let src = GOOD.replace("id: a-feature", "id: wrong");
        let (_, found) = parse("features/a-feature.md", "a-feature", &src);
        assert_eq!(checks(&found), vec!["id-mismatch"]);
        assert_eq!(found[0].line, 2);
        let src = GOOD.replace("  - src/a/", "  - /abs");
        let (_, found) = parse("features/a-feature.md", "a-feature", &src);
        assert_eq!((found[0].check, found[0].line), ("code-glob-invalid", 4));
    }

    #[test]
    fn crlf_fails_cleanly() {
        let (_, found) = parse("f.md", "f", &GOOD.replace('\n', "\r\n"));
        assert_eq!(checks(&found), vec!["frontmatter-parse"]);
        assert!(found[0].message.contains("CRLF"));
    }

    #[test]
    fn no_front_matter_and_bad_yaml() {
        let (_, found) = parse("f.md", "f", "# T\n");
        assert_eq!(checks(&found), vec!["frontmatter-parse"]);
        let (_, found) = parse("f.md", "f", "---\nid: [a\n---\n# T\n");
        assert_eq!(found[0].check, "frontmatter-parse");
        assert_eq!(found[0].line, 2);
    }

    #[test]
    fn depends_on_written_is_key_unknown_with_the_reason() {
        let src = GOOD.replace("code:\n", "depends_on: [x]\ncode:\n");
        let (_, found) = parse("features/a-feature.md", "a-feature", &src);
        assert_eq!(checks(&found), vec!["key-unknown"]);
        assert_eq!(found[0].line, 3);
        assert!(found[0].message.contains("derived"));
    }

    #[test]
    fn required_keys_and_empty_code() {
        let (_, found) = parse("f.md", "f", "---\ncode: []\n---\n# T\n");
        let c = checks(&found);
        assert!(c.contains(&"key-required"), "{c:?}");
        assert_eq!(c.iter().filter(|c| **c == "key-required").count(), 2);
    }

    #[test]
    fn sections_and_scenarios() {
        let src = GOOD
            .replace("**Outcome.** It runs.\n", "")
            .replace("## Notes", "## Extra");
        let (_, found) = parse("features/a-feature.md", "a-feature", &src);
        let c = checks(&found);
        assert!(c.contains(&"scenario-incomplete"), "{c:?}");
        assert!(c.contains(&"section-unknown"), "{c:?}");
    }

    #[test]
    fn headings_inside_a_fence_are_not_headings() {
        let src = GOOD.replace("- It runs.\n", "- It runs.\n\n```\n## Not a section\n```\n");
        let (_, found) = parse("features/a-feature.md", "a-feature", &src);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn control_characters_are_not_echoed() {
        assert_eq!(printable("a\x1b[31mb"), "a?[31mb");
    }
}
