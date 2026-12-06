//! `greencrag for` and `greencrag show`: which feature owns a path, and one
//! feature in full. Human text or `--json` (`greencrag.for/1`,
//! `greencrag.show/1`). The answer is built whole before anything is written,
//! so an error leaves stdout empty.

use std::collections::{BTreeSet, HashSet};
use std::fmt::Write as _;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::check::{self, Loaded};
use crate::format::{printable, Feature, Scenario};
use crate::lint;

/// How an answer is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Text,
    Json,
}

/// What separates the paths read from stdin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Separator {
    Newline,
    Nul,
}

/// Where `greencrag for` gets its paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PathSource {
    Operands(Vec<String>),
    Stdin(Separator),
}

/// What `greencrag for` was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ForOptions {
    pub(crate) root: Option<PathBuf>,
    pub(crate) format: Format,
    pub(crate) source: PathSource,
}

/// What `greencrag show` was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShowOptions {
    pub(crate) root: Option<PathBuf>,
    pub(crate) format: Format,
    pub(crate) id: String,
}

/// A finished query: what to print, and what to say on stderr.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Answer {
    pub(crate) stdout: String,
    pub(crate) notes: Vec<String>,
}

/// Why a query has no answer.
#[derive(Debug)]
pub(crate) enum QueryError {
    /// Stdin could not be read (exit 3).
    Stdin(std::io::Error),
    /// Stdin held bytes that are not UTF-8 (exit 3).
    StdinNotUtf8,
    /// The repository could not be read (exit 3).
    Repo(check::Unreadable),
    /// `show` of an id no feature has (exit 4). `notes` are the stderr lines
    /// of reading the features (a skipped file, no `features/`), so the
    /// person learns why the id may be missing.
    UnknownId { id: String, notes: Vec<String> },
}

impl From<check::Unreadable> for QueryError {
    fn from(e: check::Unreadable) -> Self {
        QueryError::Repo(e)
    }
}

/// A feature file a query left out, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Skipped {
    pub(crate) file: String,
    pub(crate) reason: String,
}

/// The features a query can see, with what was left out of them.
struct Usable {
    root: PathBuf,
    /// `None` when the repository has no `features/` directory.
    features: Option<Vec<Feature>>,
    skipped: Vec<Skipped>,
}

impl Usable {
    /// The stderr lines of reading the features.
    fn notes(&self) -> Vec<String> {
        let mut notes = Vec::new();
        if self.features.is_none() {
            notes.push("no features/ directory: nothing to query".to_string());
        }
        for skipped in &self.skipped {
            notes.push(printable(&format!(
                "{}: skipped, {}",
                skipped.file, skipped.reason
            )));
        }
        notes
    }

    fn features(&self) -> &[Feature] {
        self.features.as_deref().unwrap_or_default()
    }
}

/// The features a query can see, by id. A file with no valid `id` is skipped;
/// of two files with one `id` the first in name order wins. Parse findings do
/// not block a query.
fn usable(loaded: Loaded) -> Usable {
    let Some(features) = loaded.features else {
        return Usable {
            root: loaded.root,
            features: None,
            skipped: Vec::new(),
        };
    };
    let mut skipped = Vec::new();
    let mut kept: Vec<Feature> = Vec::new();
    for feature in features {
        let Some(id) = feature.id.as_ref().map(|i| i.text.clone()) else {
            skipped.push(Skipped {
                file: feature.file,
                reason: "no valid `id` in the front matter".to_string(),
            });
            continue;
        };
        if let Some(first) = kept.iter().find(|k| feature_id(k) == id) {
            skipped.push(Skipped {
                file: feature.file,
                reason: format!("`id` {id} is already {}'s", first.file),
            });
            continue;
        }
        kept.push(feature);
    }
    kept.sort_by(|a, b| feature_id(a).cmp(feature_id(b)));
    Usable {
        root: loaded.root,
        features: Some(kept),
        skipped,
    }
}

fn feature_id(feature: &Feature) -> &str {
    feature.id.as_ref().map_or("", |i| i.text.as_str())
}

/// A path as `for` compares it: no leading `./`, and an absolute path under
/// one of the roots made root-relative.
fn normalise(roots: &[&Path], raw: &str) -> String {
    let mut path = raw;
    for base in roots {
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

fn split_paths(bytes: Vec<u8>, separator: Separator) -> Result<Vec<String>, QueryError> {
    let text = String::from_utf8(bytes).map_err(|_| QueryError::StdinNotUtf8)?;
    let separator = match separator {
        Separator::Newline => '\n',
        Separator::Nul => '\0',
    };
    Ok(text
        .split(separator)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect())
}

/// `greencrag for`: the features that own the given paths.
pub(crate) fn run_for(opts: &ForOptions, stdin: &mut dyn Read) -> Result<Answer, QueryError> {
    let raw_paths = match &opts.source {
        PathSource::Operands(paths) => paths.clone(),
        PathSource::Stdin(separator) => {
            let mut bytes = Vec::new();
            stdin.read_to_end(&mut bytes).map_err(QueryError::Stdin)?;
            split_paths(bytes, *separator)?
        }
    };
    let loaded = usable(check::load(opts.root.as_deref())?);
    let canonical_root = loaded.root.canonicalize().ok();
    let mut roots: Vec<&Path> = vec![loaded.root.as_path()];
    roots.extend(canonical_root.as_deref());
    let mut seen: HashSet<String> = HashSet::new();
    let mut paths: Vec<String> = Vec::new();
    for raw in &raw_paths {
        let path = normalise(&roots, raw);
        if !path.is_empty() && seen.insert(path.clone()) {
            paths.push(path);
        }
    }
    let stdout = answer_for(loaded.features(), &paths, &loaded.skipped, opts.format);
    Ok(Answer {
        stdout,
        notes: loaded.notes(),
    })
}

/// The features that own the given (normalised, distinct) paths, in the order
/// the features come.
pub(crate) fn answer_for(
    features: &[Feature],
    paths: &[String],
    skipped: &[Skipped],
    format: Format,
) -> String {
    let mut owned: HashSet<&str> = HashSet::new();
    let mut owners: Vec<(&Feature, Vec<&str>)> = Vec::new();
    // holds-until: ~10^3 paths x ~10^2 features; precompile globs beyond that
    for feature in features {
        let mut entries: Vec<&str> = Vec::new();
        for entry in &feature.code {
            let mut hit = false;
            for path in paths.iter().filter(|p| lint::matches(&entry.glob, p)) {
                owned.insert(path.as_str());
                hit = true;
            }
            if hit {
                entries.push(entry.raw.as_str());
            }
        }
        if !entries.is_empty() {
            owners.push((feature, entries));
        }
    }
    let unmatched: Vec<&str> = paths
        .iter()
        .map(String::as_str)
        .filter(|p| !owned.contains(p))
        .collect();
    match format {
        Format::Json => for_json(paths, &owners, &unmatched, skipped),
        Format::Text => for_text(&owners),
    }
}

fn for_text(owners: &[(&Feature, Vec<&str>)]) -> String {
    let mut out = String::new();
    for (feature, entries) in owners {
        let _ = writeln!(
            out,
            "{}  {}  ({})",
            printable(feature_id(feature)),
            printable(&feature.title),
            printable(&feature.file)
        ); // writing to a String cannot fail
        for entry in entries {
            let _ = writeln!(out, "  {}", printable(entry)); // writing to a String cannot fail
        }
    }
    out
}

fn for_json(
    paths: &[String],
    owners: &[(&Feature, Vec<&str>)],
    unmatched: &[&str],
    skipped: &[Skipped],
) -> String {
    let features: Vec<String> = owners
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
        "{{\"schema\":\"greencrag.for/1\",\"paths\":{},\"matched_total\":{},\"features\":[{}],\"unmatched_paths\":{},\"skipped\":{}}}\n",
        list(paths.iter().map(String::as_str)),
        owners.len(),
        features.join(","),
        list(unmatched.iter().copied()),
        skipped_json(skipped)
    )
}

fn skipped_json(skipped: &[Skipped]) -> String {
    let items: Vec<String> = skipped
        .iter()
        .map(|s| {
            format!(
                "{{\"file\":{},\"reason\":{}}}",
                esc(&s.file),
                esc(&s.reason)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// `greencrag show`: one feature in full.
pub(crate) fn run_show(opts: &ShowOptions) -> Result<Answer, QueryError> {
    let loaded = usable(check::load(opts.root.as_deref())?);
    let stdout = answer_show(loaded.features(), &opts.id, &loaded.skipped, opts.format).map_err(
        |e| match e {
            QueryError::UnknownId { id, .. } => QueryError::UnknownId {
                id,
                notes: loaded.notes(),
            },
            other => other,
        },
    )?;
    Ok(Answer {
        stdout,
        notes: loaded.notes(),
    })
}

/// The feature with this id, in full.
pub(crate) fn answer_show(
    features: &[Feature],
    id: &str,
    skipped: &[Skipped],
    format: Format,
) -> Result<String, QueryError> {
    let Some(feature) = features.iter().find(|f| feature_id(f) == id) else {
        return Err(QueryError::UnknownId {
            id: id.to_string(),
            notes: Vec::new(),
        });
    };
    let view = View::of(feature);
    Ok(match format {
        Format::Json => view.json(skipped),
        Format::Text => view.text(),
    })
}

struct ScenarioView<'a> {
    id: String,
    scenario: &'a Scenario,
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
                scenario,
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

    fn json(&self, skipped: &[Skipped]) -> String {
        let feature = self.feature;
        let scenarios: Vec<String> = self
            .scenarios
            .iter()
            .map(|s| {
                format!(
                    "{{\"id\":{},\"name\":{},\"trigger\":{},\"outcome\":{},\"after\":{}}}",
                    esc(&s.id),
                    esc(&s.scenario.text),
                    esc(&s.scenario.trigger),
                    esc(&s.scenario.outcome),
                    list(s.after.iter().copied())
                )
            })
            .collect();
        let rules: Vec<String> = feature
            .rules
            .iter()
            .enumerate()
            .map(|(i, text)| {
                format!(
                    "{{\"id\":{},\"n\":{},\"text\":{}}}",
                    esc(&format!("{}/rule-{}", feature_id(feature), i + 1)),
                    i + 1,
                    esc(text)
                )
            })
            .collect();
        let notes = self.notes().map_or("null".to_string(), esc);
        format!(
            "{{\"schema\":\"greencrag.show/1\",\"id\":{},\"title\":{},\"file\":{},\"code\":{},\"governed_by\":{},\"depends_on\":{},\"scenarios\":[{}],\"rules\":[{}],\"notes\":{},\"skipped\":{}}}\n",
            esc(feature_id(feature)),
            esc(&feature.title),
            esc(&feature.file),
            list(feature.code.iter().map(|c| c.raw.as_str())),
            list(feature.governed_by.iter().map(|g| g.text.as_str())),
            list(self.depends_on.iter().copied()),
            scenarios.join(","),
            rules.join(","),
            notes,
            skipped_json(skipped)
        )
    }

    fn text(&self) -> String {
        let feature = self.feature;
        let join = |items: Vec<&str>| {
            if items.is_empty() {
                "-".to_string()
            } else {
                printable(&items.join(", "))
            }
        };
        let mut out = format!(
            "{}\nid: {}\nfile: {}\ncode: {}\ngoverned_by: {}\ndepends_on: {}\n",
            printable(&feature.title),
            printable(feature_id(feature)),
            printable(&feature.file),
            join(feature.code.iter().map(|c| c.raw.as_str()).collect()),
            join(
                feature
                    .governed_by
                    .iter()
                    .map(|g| g.text.as_str())
                    .collect()
            ),
            join(self.depends_on.clone()),
        );
        out.push_str("\nScenarios\n");
        for s in &self.scenarios {
            let _ = write!(
                out,
                "- {}: {}\n  trigger: {}\n  outcome: {}\n  after: {}\n",
                printable(&s.id),
                printable(&s.scenario.text),
                printable(&s.scenario.trigger),
                printable(&s.scenario.outcome),
                join(s.after.clone())
            ); // writing to a String cannot fail
        }
        out.push_str("\nRules\n");
        for (i, text) in feature.rules.iter().enumerate() {
            let _ = writeln!(out, "{}. {}", i + 1, printable(text)); // writing to a String cannot fail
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
            c if c.is_control() => {
                let _ = write!(quoted, "\\u{:04x}", c as u32); // writing to a String cannot fail
            }
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

fn list<'a>(items: impl IntoIterator<Item = &'a str>) -> String {
    let items: Vec<String> = items.into_iter().map(esc).collect();
    format!("[{}]", items.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{CodeEntry, Spanned};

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
        let roots = [Path::new("/nonexistent-root")];
        assert_eq!(normalise(&roots, "./a/b.rs"), "a/b.rs");
        assert_eq!(normalise(&roots, "/nonexistent-root/a/b.rs"), "a/b.rs");
        assert_eq!(normalise(&roots, "/elsewhere/a.rs"), "/elsewhere/a.rs");
    }

    #[test]
    fn stdin_splits_on_newline_or_nul() {
        assert_eq!(
            split_paths(b"a\n\nb\n".to_vec(), Separator::Newline).unwrap(),
            vec!["a", "b"]
        );
        assert_eq!(
            split_paths(b"a b\0c\n\0".to_vec(), Separator::Nul).unwrap(),
            vec!["a b", "c\n"]
        );
        assert!(matches!(
            split_paths(vec![0xff], Separator::Newline),
            Err(QueryError::StdinNotUtf8)
        ));
    }

    fn feature(id: &str, code: &[&str]) -> Feature {
        Feature {
            file: format!("features/{id}.md"),
            stem: id.to_string(),
            id: Some(Spanned {
                text: id.to_string(),
                line: 2,
            }),
            code: code
                .iter()
                .map(|raw| CodeEntry {
                    raw: (*raw).to_string(),
                    glob: raw.to_string(),
                    symbol: None,
                    line: 4,
                })
                .collect(),
            title: format!("Title of {id}"),
            ..Feature::default()
        }
    }

    fn owned(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|p| (*p).to_string()).collect()
    }

    #[test]
    fn answer_for_maps_paths_to_features_without_a_repository() {
        let features = [
            feature("a", &["src/a.rs", "lib/"]),
            feature("b", &["src/*.rs"]),
        ];
        let paths = owned(&["src/a.rs", "lib/deep/x.rs", "other.txt"]);
        let json = answer_for(&features, &paths, &[], Format::Json);
        assert_eq!(
            json,
            "{\"schema\":\"greencrag.for/1\",\"paths\":[\"src/a.rs\",\"lib/deep/x.rs\",\"other.txt\"],\"matched_total\":2,\"features\":[{\"id\":\"a\",\"title\":\"Title of a\",\"file\":\"features/a.md\",\"matched_code\":[\"src/a.rs\",\"lib/\"]},{\"id\":\"b\",\"title\":\"Title of b\",\"file\":\"features/b.md\",\"matched_code\":[\"src/*.rs\"]}],\"unmatched_paths\":[\"other.txt\"],\"skipped\":[]}\n"
        );
        let text = answer_for(&features, &paths, &[], Format::Text);
        assert_eq!(
            text,
            "a  Title of a  (features/a.md)\n  src/a.rs\n  lib/\nb  Title of b  (features/b.md)\n  src/*.rs\n"
        );
    }

    #[test]
    fn answer_for_lists_skipped_files() {
        let skipped = [Skipped {
            file: "features/c.md".to_string(),
            reason: "no valid `id` in the front matter".to_string(),
        }];
        let json = answer_for(&[], &owned(&["x"]), &skipped, Format::Json);
        assert!(json.ends_with(
            "\"skipped\":[{\"file\":\"features/c.md\",\"reason\":\"no valid `id` in the front matter\"}]}\n"
        ));
    }

    #[test]
    fn answer_show_finds_a_feature_or_names_the_unknown_id() {
        let features = [feature("a", &["src/a.rs"])];
        let text = answer_show(&features, "a", &[], Format::Text).unwrap();
        assert!(text.starts_with("Title of a\nid: a\n"));
        let json = answer_show(&features, "a", &[], Format::Json).unwrap();
        assert!(json.starts_with("{\"schema\":\"greencrag.show/1\",\"id\":\"a\""));
        assert!(json.ends_with("\"skipped\":[]}\n"));
        match answer_show(&features, "zz", &[], Format::Text) {
            Err(QueryError::UnknownId { id, .. }) => assert_eq!(id, "zz"),
            other => panic!("expected UnknownId, got {other:?}"),
        }
    }

    #[test]
    fn lint_matches_covers_files_directories_and_wildcards() {
        assert!(lint::matches("src/a.rs", "src/a.rs"));
        assert!(lint::matches("src/", "src/deep/a.rs"));
        assert!(lint::matches("src", "src/a.rs"));
        assert!(lint::matches("src/*.rs", "src/a.rs"));
        assert!(lint::matches("src/*", "src/deep/a.rs"));
        assert!(!lint::matches("src/a.rs", "src/b.rs"));
        assert!(!lint::matches("src", "srcs/a.rs"));
    }
}
