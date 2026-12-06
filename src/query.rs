//! `greencrag for` and `greencrag show`: which feature owns a path, and one
//! feature in full. Human text or `--json` (`greencrag.for/1`,
//! `greencrag.show/1`). The answer is built whole before anything is written,
//! so an error leaves stdout empty.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::check::{self, Loaded};
use crate::format::{printable, Feature};
use crate::lint;

/// What `greencrag for` was asked.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct ForOptions {
    pub(crate) root: Option<PathBuf>,
    pub(crate) json: bool,
    /// Read the paths from stdin, one per line (or NUL-separated with `nul`).
    pub(crate) stdin: bool,
    pub(crate) nul: bool,
    pub(crate) paths: Vec<String>,
}

/// What `greencrag show` was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShowOptions {
    pub(crate) root: Option<PathBuf>,
    pub(crate) json: bool,
    pub(crate) id: String,
}

/// A finished query: what to print, and what to say on stderr.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Answer {
    pub(crate) stdout: String,
    pub(crate) notes: Vec<String>,
}

/// Why a query has no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum QueryError {
    /// The repository or stdin could not be read (exit 3).
    Unreadable(String),
    /// `show` of an id no feature has (exit 4).
    UnknownId(String),
}

impl From<check::Unreadable> for QueryError {
    fn from(e: check::Unreadable) -> Self {
        QueryError::Unreadable(e.0)
    }
}

/// The features a query can see, by id, with the stderr notes of reading them.
/// A file with no valid `id` is skipped; of two files with one `id` the first
/// in name order wins. Parse findings do not block a query.
fn usable(loaded: Loaded) -> (PathBuf, Option<Vec<Feature>>, Vec<String>) {
    let mut notes = Vec::new();
    let Some(features) = loaded.features else {
        notes.push("no features/ directory: nothing to query".to_string());
        return (loaded.root, None, notes);
    };
    let mut kept: Vec<Feature> = Vec::new();
    for feature in features {
        let Some(id) = feature.id.as_ref().map(|i| i.text.clone()) else {
            notes.push(format!(
                "{}: skipped, no valid `id` in the front matter",
                printable(&feature.file)
            ));
            continue;
        };
        if let Some(first) = kept
            .iter()
            .find(|k| k.id.as_ref().is_some_and(|i| i.text == id))
        {
            notes.push(format!(
                "{}: skipped, `id` {} is already {}'s",
                printable(&feature.file),
                printable(&id),
                printable(&first.file)
            ));
            continue;
        }
        kept.push(feature);
    }
    kept.sort_by(|a, b| feature_id(a).cmp(feature_id(b)));
    (loaded.root, Some(kept), notes)
}

fn feature_id(feature: &Feature) -> &str {
    feature.id.as_ref().map_or("", |i| i.text.as_str())
}

/// A path as `for` compares it: no leading `./`, and an absolute path under
/// the root made root-relative.
fn normalise(root: &Path, raw: &str) -> String {
    let canonical_root = root.canonicalize().ok();
    let mut path = raw;
    for base in std::iter::once(root).chain(canonical_root.as_deref()) {
        if let Ok(rest) = Path::new(raw).strip_prefix(base) {
            if let Some(rest) = rest.to_str() {
                path = rest;
                break;
            }
        }
    }
    while let Some(rest) = path.strip_prefix("./") {
        path = rest.trim_start_matches('/');
    }
    path.to_string()
}

fn split_paths(bytes: Vec<u8>, nul: bool) -> Result<Vec<String>, QueryError> {
    let text = String::from_utf8(bytes)
        .map_err(|_| QueryError::Unreadable("stdin is not valid UTF-8".to_string()))?;
    let separator = if nul { '\0' } else { '\n' };
    Ok(text
        .split(separator)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect())
}

/// `greencrag for`: the features that own the given paths.
pub(crate) fn run_for(opts: &ForOptions, stdin: &mut dyn Read) -> Result<Answer, QueryError> {
    let mut raw_paths = opts.paths.clone();
    if opts.stdin {
        let mut bytes = Vec::new();
        stdin
            .read_to_end(&mut bytes)
            .map_err(|e| QueryError::Unreadable(format!("cannot read stdin: {e}")))?;
        raw_paths = split_paths(bytes, opts.nul)?;
    }
    let (root, features, notes) = usable(check::load(opts.root.as_deref())?);
    let mut paths: Vec<String> = Vec::new();
    for raw in &raw_paths {
        let path = normalise(&root, raw);
        if !path.is_empty() && !paths.contains(&path) {
            paths.push(path);
        }
    }

    let mut owned: BTreeSet<&str> = BTreeSet::new();
    let mut matches: Vec<(&Feature, Vec<&str>)> = Vec::new();
    for feature in features.iter().flatten() {
        let mut entries: Vec<&str> = Vec::new();
        for entry in &feature.code {
            let hits: Vec<&String> = paths
                .iter()
                .filter(|p| !lint::expand(&entry.glob, std::slice::from_ref(*p)).is_empty())
                .collect();
            if !hits.is_empty() {
                entries.push(entry.raw.as_str());
                owned.extend(hits.iter().map(|p| p.as_str()));
            }
        }
        if !entries.is_empty() {
            matches.push((feature, entries));
        }
    }
    let unmatched: Vec<&str> = paths
        .iter()
        .map(String::as_str)
        .filter(|p| !owned.contains(p))
        .collect();

    let stdout = if opts.json {
        for_json(&paths, &matches, &unmatched)
    } else {
        for_text(&matches)
    };
    Ok(Answer { stdout, notes })
}

fn for_text(matches: &[(&Feature, Vec<&str>)]) -> String {
    let mut out = String::new();
    for (feature, entries) in matches {
        out.push_str(&format!(
            "{}  {}  ({})\n",
            printable(feature_id(feature)),
            printable(&feature.title),
            printable(&feature.file)
        ));
        for entry in entries {
            out.push_str(&format!("  {}\n", printable(entry)));
        }
    }
    out
}

fn for_json(paths: &[String], matches: &[(&Feature, Vec<&str>)], unmatched: &[&str]) -> String {
    let features: Vec<String> = matches
        .iter()
        .map(|(feature, entries)| {
            format!(
                "{{\"id\":{},\"title\":{},\"file\":{},\"matched_code\":{}}}",
                esc(feature_id(feature)),
                esc(&feature.title),
                esc(&feature.file),
                list(entries.iter().copied())
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"greencrag.for/1\",\"paths\":{},\"matched_total\":{},\"features\":[{}],\"unmatched_paths\":{}}}\n",
        list(paths.iter().map(String::as_str)),
        matches.len(),
        features.join(","),
        list(unmatched.iter().copied())
    )
}

/// `greencrag show`: one feature in full.
pub(crate) fn run_show(opts: &ShowOptions) -> Result<Answer, QueryError> {
    let (_, features, notes) = usable(check::load(opts.root.as_deref())?);
    let Some(features) = features else {
        return Err(QueryError::UnknownId(format!(
            "no features/ directory, so no feature `{}`",
            printable(&opts.id)
        )));
    };
    let Some(feature) = features.iter().find(|f| feature_id(f) == opts.id) else {
        return Err(QueryError::UnknownId(format!(
            "no feature with id `{}`",
            printable(&opts.id)
        )));
    };
    let view = View::of(feature);
    let stdout = if opts.json { view.json() } else { view.text() };
    Ok(Answer { stdout, notes })
}

struct ScenarioView<'a> {
    id: String,
    feature: &'a crate::format::Scenario,
    after: Vec<&'a str>,
}

/// A feature as `show` prints it: the derived parts computed once.
struct View<'a> {
    feature: &'a Feature,
    scenarios: Vec<ScenarioView<'a>>,
    depends_on: Vec<&'a str>,
}

/// The scenario slug: lowercase ASCII alphanumerics, each other run one `-`,
/// edges trimmed.
fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut pending_dash = false;
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            if pending_dash && !out.is_empty() {
                out.push('-');
            }
            pending_dash = false;
            out.push(c.to_ascii_lowercase());
        } else {
            pending_dash = true;
        }
    }
    out
}

impl<'a> View<'a> {
    fn of(feature: &'a Feature) -> View<'a> {
        let mut used: BTreeSet<String> = BTreeSet::new();
        let mut scenarios = Vec::new();
        for (k, scenario) in feature.scenarios.iter().enumerate() {
            let base = match slug(&scenario.text) {
                s if s.is_empty() => format!("scenario-{}", k + 1),
                s => s,
            };
            let mut id = base.clone();
            let mut repeat = 2;
            while used.contains(&id) {
                id = format!("{base}-{repeat}");
                repeat += 1;
            }
            used.insert(id.clone());
            // t15: a scenario id is `<feature-id>/<name-slug>`, unique fleet-wide.
            let id = format!("{}/{id}", feature_id(feature));
            let after: Vec<&str> = feature
                .after
                .iter()
                .filter(|a| a.scenario == scenario.text)
                .flat_map(|a| a.ids.iter().map(String::as_str))
                .collect();
            scenarios.push(ScenarioView {
                id,
                feature: scenario,
                after,
            });
        }
        let depends_on: BTreeSet<&str> = feature
            .after
            .iter()
            .flat_map(|a| a.ids.iter().map(String::as_str))
            .collect();
        View {
            feature,
            scenarios,
            depends_on: depends_on.into_iter().collect(),
        }
    }

    fn notes(&self) -> Option<&str> {
        Some(self.feature.notes.trim()).filter(|n| !n.is_empty())
    }

    fn json(&self) -> String {
        let f = self.feature;
        let scenarios: Vec<String> = self
            .scenarios
            .iter()
            .map(|s| {
                format!(
                    "{{\"id\":{},\"name\":{},\"trigger\":{},\"outcome\":{},\"after\":{}}}",
                    esc(&s.id),
                    esc(&s.feature.text),
                    esc(&s.feature.trigger),
                    esc(&s.feature.outcome),
                    list(s.after.iter().copied())
                )
            })
            .collect();
        let rules: Vec<String> = f
            .rules
            .iter()
            .enumerate()
            .map(|(i, text)| {
                format!(
                    "{{\"id\":{},\"n\":{},\"text\":{}}}",
                    esc(&format!("{}/rule-{}", feature_id(f), i + 1)),
                    i + 1,
                    esc(text)
                )
            })
            .collect();
        let notes = self.notes().map_or("null".to_string(), esc);
        format!(
            "{{\"schema\":\"greencrag.show/1\",\"id\":{},\"title\":{},\"file\":{},\"code\":{},\"governed_by\":{},\"depends_on\":{},\"scenarios\":[{}],\"rules\":[{}],\"notes\":{}}}\n",
            esc(feature_id(f)),
            esc(&f.title),
            esc(&f.file),
            list(f.code.iter().map(|c| c.raw.as_str())),
            list(f.governed_by.iter().map(|g| g.text.as_str())),
            list(self.depends_on.iter().copied()),
            scenarios.join(","),
            rules.join(","),
            notes
        )
    }

    fn text(&self) -> String {
        let f = self.feature;
        let join = |items: Vec<&str>| {
            if items.is_empty() {
                "-".to_string()
            } else {
                printable(&items.join(", "))
            }
        };
        let mut out = format!(
            "{}\nid: {}\nfile: {}\ncode: {}\ngoverned_by: {}\ndepends_on: {}\n",
            printable(&f.title),
            printable(feature_id(f)),
            printable(&f.file),
            join(f.code.iter().map(|c| c.raw.as_str()).collect()),
            join(f.governed_by.iter().map(|g| g.text.as_str()).collect()),
            join(self.depends_on.clone()),
        );
        out.push_str("\nScenarios\n");
        for s in &self.scenarios {
            out.push_str(&format!(
                "- {}: {}\n  trigger: {}\n  outcome: {}\n  after: {}\n",
                printable(&s.id),
                printable(&s.feature.text),
                printable(&s.feature.trigger),
                printable(&s.feature.outcome),
                join(s.after.clone())
            ));
        }
        out.push_str("\nRules\n");
        for (i, text) in f.rules.iter().enumerate() {
            out.push_str(&format!("{}. {}\n", i + 1, printable(text)));
        }
        if let Some(notes) = self.notes() {
            out.push_str("\nNotes\n");
            for line in notes.lines() {
                out.push_str(&printable(line));
                out.push('\n');
            }
        }
        out
    }
}

/// A JSON string. Control characters become `\uXXXX`, never `?`.
fn esc(s: &str) -> String {
    let mut quoted = String::with_capacity(s.len() + 2);
    quoted.push('"');
    for c in s.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            c if c.is_control() => quoted.push_str(&format!("\\u{:04x}", c as u32)),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

fn list<'a>(items: impl Iterator<Item = &'a str>) -> String {
    let items: Vec<String> = items.map(esc).collect();
    format!("[{}]", items.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_follow_the_decision() {
        assert_eq!(slug("cli:relais trust show"), "cli-relais-trust-show");
        assert_eq!(
            slug("plugin:tool.check Write|Edit"),
            "plugin-tool-check-write-edit"
        );
        assert_eq!(slug("  --x--  "), "x");
        assert_eq!(slug("日本"), "");
    }

    #[test]
    fn json_escapes_controls() {
        assert_eq!(esc("a\x1b\"\\\n"), "\"a\\u001b\\\"\\\\\\u000a\"");
    }

    #[test]
    fn paths_lose_dot_slash_and_the_root() {
        let root = Path::new("/nonexistent-root");
        assert_eq!(normalise(root, "./a/b.rs"), "a/b.rs");
        assert_eq!(normalise(root, "/nonexistent-root/a/b.rs"), "a/b.rs");
        assert_eq!(normalise(root, "/elsewhere/a.rs"), "/elsewhere/a.rs");
    }

    #[test]
    fn stdin_splits_on_newline_or_nul() {
        assert_eq!(
            split_paths(b"a\n\nb\n".to_vec(), false).unwrap(),
            vec!["a", "b"]
        );
        assert_eq!(
            split_paths(b"a b\0c\n\0".to_vec(), true).unwrap(),
            vec!["a b", "c\n"]
        );
        assert!(split_paths(vec![0xff], false).is_err());
    }
}
