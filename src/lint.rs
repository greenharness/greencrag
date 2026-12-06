//! The checks that need more than one file or the repository around them:
//! duplicate ids, `code` globs against the file list, overlap, the derived
//! `depends_on` graph, ADR ids, and the one-Scenario-per-surface rule.

use std::collections::{BTreeMap, BTreeSet};

use greentopo_core::glob;

use crate::adr::{self, Lookup};
use crate::format::{Feature, Finding, Severity};

/// A surface list: its file name and its keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Surfaces {
    pub(crate) file: String,
    pub(crate) keys: Vec<SurfaceKey>,
}

/// One line of a surface list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SurfaceKey {
    /// `cli:relais doctor`.
    pub(crate) key: String,
    pub(crate) line: usize,
    pub(crate) owner: Owner,
}

/// Whether a feature owns a surface key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Owner {
    /// A feature owns it: it needs a Scenario named by it.
    Feature,
    /// No feature owns it (its `infra…` or `unmapped…` label, kept for
    /// reading the list): it needs no Scenario.
    Nobody(String),
}

/// Parse a surface list: one key per line, `#` comments and blank lines
/// skipped. A key may be followed by ` | <label>`, the separator written
/// exactly so (keys hold a bare `|`: `plugin:tool.check Write|Edit`). A label
/// starting with `infra` or `unmapped` marks a surface no feature owns, as
/// the t04 maps do; any other label is ignored.
pub(crate) fn read_surfaces(file: &str, text: &str) -> Surfaces {
    let keys = text
        .lines()
        .enumerate()
        .filter(|(_, raw)| !raw.trim().is_empty() && !raw.trim_start().starts_with('#'))
        .map(|(index, raw)| {
            let (key, label) = match raw.split_once(" | ") {
                Some((key, rest)) => (key, Some(rest.trim())),
                None => (raw, None),
            };
            let owner = match label {
                Some(label) if label.starts_with("infra") || label.starts_with("unmapped") => {
                    Owner::Nobody(label.to_string())
                }
                _ => Owner::Feature,
            };
            SurfaceKey {
                key: key.trim().to_string(),
                line: index + 1,
                owner,
            }
        })
        .collect();
    Surfaces {
        file: file.to_string(),
        keys,
    }
}

const SURFACE_KINDS: [&str; 5] = ["cli:", "tool:", "slash:", "hook:", "plugin:"];
/// Kinds whose one event may feed several features.
const FAN_OUT: [&str; 2] = ["hook:", "plugin:"];

/// What `governed_by` resolution found about the run as a whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GovernedBy {
    Checked,
    /// `--no-governed-by`.
    Skipped,
    /// greentopo could not be asked; `unasked` entries were left unlooked-up.
    NotChecked {
        reason: String,
        unasked: usize,
    },
}

/// Everything the cross-file checks read.
pub(crate) struct Context<'a> {
    /// Repository-relative paths of every file, `/`-separated.
    pub(crate) files: &'a [String],
    pub(crate) surfaces: Option<&'a Surfaces>,
    /// Asks greentopo about one ADR id; `None` when `--no-governed-by`.
    pub(crate) adr: Option<&'a mut dyn FnMut(&str) -> Lookup>,
}

/// Run every cross-file check over the parsed features.
pub(crate) fn run(features: &[Feature], mut cx: Context<'_>) -> (Vec<Finding>, GovernedBy) {
    let mut out = ids(features);
    let (owned, empty) = code(features, cx.files);
    out.extend(empty);
    out.extend(overlap(features, &owned));
    out.extend(depends(features));
    if let Some(s) = cx.surfaces {
        out.extend(surface_list(features, s));
    }
    out.extend(surface_names(features));
    let (governed, unknown) = governed_by(features, cx.adr.take());
    out.extend(unknown);
    (out, governed)
}

fn ids(features: &[Feature]) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut first: BTreeMap<&str, &Feature> = BTreeMap::new();
    for f in features {
        let Some(id) = &f.id else { continue };
        match first.get(id.text.as_str()) {
            Some(prev) => out.push(Finding::new(
                &f.file,
                id.line,
                Severity::Error,
                "id-duplicate",
                format!("`{}` is also declared by {}", id.text, prev.file),
            )),
            None => {
                first.insert(id.text.as_str(), f);
            }
        }
    }
    out
}

/// For every feature, for every `code` entry, the files it covers.
type Owned<'a> = Vec<Vec<BTreeSet<&'a str>>>;

fn has_wildcard(g: &str) -> bool {
    g.contains(['*', '?'])
}

/// Whether a `code` glob covers a path: the path itself matches, or the glob
/// names a directory (with a trailing `/` or not) and the path is below it.
pub(crate) fn matches(glob: &str, path: &str) -> bool {
    let glob = glob.trim_end_matches('/');
    if has_wildcard(glob) {
        let mut end = 0;
        let mut hit = glob::matches(glob, path);
        while !hit {
            match path[end..].find('/') {
                Some(i) => {
                    end += i;
                    hit = glob::matches(glob, &path[..end]);
                    end += 1;
                }
                None => break,
            }
        }
        hit
    } else {
        path == glob || path.strip_prefix(glob).is_some_and(|r| r.starts_with('/'))
    }
}

/// The files a `code` glob covers.
pub(crate) fn expand<'a>(g: &str, files: &'a [String]) -> BTreeSet<&'a str> {
    files
        .iter()
        .map(String::as_str)
        .filter(|p| matches(g, p))
        .collect()
}

fn code<'a>(features: &[Feature], files: &'a [String]) -> (Owned<'a>, Vec<Finding>) {
    let mut found = Vec::new();
    let owned = features
        .iter()
        .map(|f| {
            f.code
                .iter()
                .map(|e| {
                    let hit = expand(&e.glob, files);
                    if hit.is_empty() {
                        found.push(Finding::new(
                            &f.file,
                            e.line,
                            Severity::Error,
                            "code-glob-empty",
                            format!("`{}` matched no file in the repository", e.glob),
                        ));
                    }
                    hit
                })
                .collect()
        })
        .collect();
    (owned, found)
}

/// A file in two features' `code`, with no `path:symbol` entry splitting it.
fn overlap(features: &[Feature], owned: &Owned<'_>) -> Vec<Finding> {
    let mut out = Vec::new();
    // file -> features that list it plain / by symbol
    let mut plain: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
    let mut by_symbol: BTreeSet<&str> = BTreeSet::new();
    for (fi, f) in features.iter().enumerate() {
        for (ei, e) in f.code.iter().enumerate() {
            for p in &owned[fi][ei] {
                if e.symbol.is_some() {
                    by_symbol.insert(p);
                } else {
                    plain.entry(p).or_default().insert(fi);
                }
            }
        }
    }
    for (fi, f) in features.iter().enumerate() {
        for (ei, e) in f.code.iter().enumerate() {
            if e.symbol.is_some() {
                continue;
            }
            let mut others: BTreeMap<&str, usize> = BTreeMap::new();
            let mut example = "";
            for p in &owned[fi][ei] {
                if by_symbol.contains(p) {
                    continue;
                }
                for &o in plain.get(p).into_iter().flatten().filter(|&&o| o != fi) {
                    *others.entry(features[o].stem.as_str()).or_default() += 1;
                    if example.is_empty() {
                        example = p;
                    }
                }
            }
            if !others.is_empty() {
                let list: Vec<String> = others
                    .iter()
                    .map(|(s, n)| format!("{s} ({n} file{})", if *n == 1 { "" } else { "s" }))
                    .collect();
                out.push(Finding::new(
                    &f.file,
                    e.line,
                    Severity::Error,
                    "code-overlap",
                    format!(
                        "`{}` overlaps the `code` of {}, e.g. {example}; split the file by `path:symbol`",
                        e.glob,
                        list.join(", ")
                    ),
                ));
            }
        }
    }
    out
}

/// `depends_on` is the union of the Scenarios' `after` ids.
fn depends(features: &[Feature]) -> Vec<Finding> {
    let mut out = Vec::new();
    let stems: BTreeSet<&str> = features.iter().map(|f| f.stem.as_str()).collect();
    // from -> to -> (file, line) of the first `After` line naming the edge
    let mut edges: Edges = BTreeMap::new();
    for f in features {
        for a in &f.after {
            for id in &a.ids {
                if *id == f.stem {
                    out.push(Finding::new(
                        &f.file,
                        a.line,
                        Severity::Error,
                        "depends-on-self",
                        format!(
                            "scenario `{}`: `after` names the feature itself",
                            a.scenario
                        ),
                    ));
                } else if !stems.contains(id.as_str()) {
                    out.push(Finding::new(
                        &f.file,
                        a.line,
                        Severity::Error,
                        "depends-on-unknown",
                        format!(
                            "scenario `{}`: `after` `{id}` is not a feature here",
                            a.scenario
                        ),
                    ));
                } else {
                    edges
                        .entry(f.stem.as_str())
                        .or_default()
                        .entry(id.as_str())
                        .or_insert((f.file.as_str(), a.line));
                }
            }
        }
    }
    out.extend(CycleWalk::new(&edges).run());
    out
}

/// feature -> the features it comes after -> where the edge was written.
type Edges<'a> = BTreeMap<&'a str, BTreeMap<&'a str, (&'a str, usize)>>;

#[derive(Clone, Copy, PartialEq)]
enum Mark {
    Open,
    Done,
}

/// A depth-first walk of the `after` graph that reports each cycle once.
struct CycleWalk<'a> {
    edges: &'a Edges<'a>,
    marks: BTreeMap<&'a str, Mark>,
    path: Vec<&'a str>,
    reported: BTreeSet<Vec<&'a str>>,
    found: Vec<Finding>,
}

impl<'a> CycleWalk<'a> {
    fn new(edges: &'a Edges<'a>) -> Self {
        CycleWalk {
            edges,
            marks: BTreeMap::new(),
            path: Vec::new(),
            reported: BTreeSet::new(),
            found: Vec::new(),
        }
    }

    fn run(mut self) -> Vec<Finding> {
        for &start in self.edges.keys() {
            if !self.marks.contains_key(start) {
                self.visit(start);
            }
        }
        self.found
    }

    fn visit(&mut self, node: &'a str) {
        self.marks.insert(node, Mark::Open);
        self.path.push(node);
        for (&next, &(file, line)) in self.edges.get(node).into_iter().flatten() {
            match self.marks.get(next) {
                Some(Mark::Open) => {
                    // `next` is open, so it is on the path.
                    let Some(at) = self.path.iter().position(|n| *n == next) else {
                        continue;
                    };
                    let cycle: Vec<&str> = self.path[at..].to_vec();
                    let mut key = cycle.clone();
                    key.sort_unstable();
                    if self.reported.insert(key) {
                        let mut shown = cycle;
                        shown.push(next);
                        self.found.push(Finding::new(
                            file,
                            line,
                            Severity::Error,
                            "depends-on-cycle",
                            format!("`after` edges form a cycle: {}", shown.join(" -> ")),
                        ));
                    }
                }
                Some(Mark::Done) => {}
                None => self.visit(next),
            }
        }
        self.path.pop();
        self.marks.insert(node, Mark::Done);
    }
}

fn is_surface(name: &str) -> bool {
    SURFACE_KINDS.iter().any(|k| name.starts_with(k))
}

/// A `cli:`, `tool:` or `slash:` key names one Scenario in one feature; a
/// `hook:` or `plugin:` key may name one per feature, never two in a feature.
fn surface_names(features: &[Feature]) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut seen: BTreeMap<&str, Vec<(usize, usize)>> = BTreeMap::new();
    for (fi, f) in features.iter().enumerate() {
        for s in f.scenarios.iter().filter(|s| is_surface(&s.text)) {
            seen.entry(s.text.as_str()).or_default().push((fi, s.line));
        }
    }
    for (key, at) in seen {
        let fan_out = FAN_OUT.iter().any(|k| key.starts_with(k));
        for (n, &(fi, line)) in at.iter().enumerate().skip(1) {
            let (pfi, pline) = at[n - 1];
            let same = pfi == fi;
            if same || !fan_out {
                let f = &features[fi];
                let p = &features[pfi];
                out.push(Finding::new(
                    &f.file,
                    line,
                    Severity::Error,
                    "surface-duplicate",
                    format!("`{key}` already has a Scenario at {}:{pline}", p.file),
                ));
            }
        }
    }
    out
}

/// Against a surface list: every owned key has a Scenario, every surface
/// Scenario is a key. `spec:` keys (doc headings) and unowned ones
/// (`| infra`) need no Scenario, as in `mapcheck.py`; a mistyped kind
/// (`clli:x`) still does, so the typo shows.
fn surface_list(features: &[Feature], s: &Surfaces) -> Vec<Finding> {
    let mut out = Vec::new();
    let known: BTreeSet<&str> = s.keys.iter().map(|entry| entry.key.as_str()).collect();
    let named: BTreeSet<&str> = features
        .iter()
        .flat_map(|f| f.scenarios.iter().map(|x| x.text.as_str()))
        .collect();
    let owned = s
        .keys
        .iter()
        .filter(|entry| !entry.key.starts_with("spec:") && entry.owner == Owner::Feature);
    for SurfaceKey { key, line, .. } in owned {
        if !named.contains(key.as_str()) {
            out.push(Finding::new(
                &s.file,
                *line,
                Severity::Error,
                "surface-unmapped",
                format!("surface `{key}` has no Scenario named by it in any feature"),
            ));
        }
    }
    for f in features {
        for sc in f.scenarios.iter().filter(|x| is_surface(&x.text)) {
            if !known.contains(sc.text.as_str()) {
                out.push(Finding::new(
                    &f.file,
                    sc.line,
                    Severity::Error,
                    "surface-unknown",
                    format!("`{}` is not a surface in {}", sc.text, s.file),
                ));
            }
        }
    }
    out
}

fn governed_by(
    features: &[Feature],
    lookup: Option<&mut dyn FnMut(&str) -> Lookup>,
) -> (GovernedBy, Vec<Finding>) {
    let mut out = Vec::new();
    let Some(lookup) = lookup else {
        return (GovernedBy::Skipped, out);
    };
    let mut cache: BTreeMap<String, Lookup> = BTreeMap::new();
    let mut not_checked: Option<String> = None;
    let mut unasked = 0usize;
    for f in features {
        for g in &f.governed_by {
            if !adr::well_formed(&g.text) {
                out.push(Finding::new(
                    &f.file,
                    g.line,
                    Severity::Error,
                    "governed-by-unknown",
                    format!("`{}` is not an ADR id", g.text),
                ));
                continue;
            }
            if not_checked.is_some() {
                unasked += 1;
                continue;
            }
            let answer = cache
                .entry(g.text.clone())
                .or_insert_with(|| lookup(&g.text))
                .clone();
            match answer {
                Lookup::Known => {}
                Lookup::Unknown => out.push(Finding::new(
                    &f.file,
                    g.line,
                    Severity::Error,
                    "governed-by-unknown",
                    format!("greentopo does not know ADR `{}`", g.text),
                )),
                Lookup::Unchecked(why) => not_checked = Some(why),
            }
        }
    }
    let state = match not_checked {
        Some(reason) => GovernedBy::NotChecked { reason, unasked },
        None => GovernedBy::Checked,
    };
    (state, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format;

    fn feat(stem: &str, code: &str, after: &str, extra_scenario: &str) -> Feature {
        let src = format!(
            "---\nid: {stem}\ncode:\n  - {code}\n---\n# T\n\n## Scenarios\n\n### {extra_scenario}\n\n**Trigger.** t.\n**Outcome.** o.\n\n## Rules\n\n- r.\n\n## Notes\n\nAfter, per Scenario:\n\n- `{extra_scenario}`: {after}\n"
        );
        let (f, found) = format::parse(&format!("features/{stem}.md"), stem, &src);
        assert!(found.is_empty(), "{found:?}");
        f
    }

    fn files(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn checks(found: &[Finding]) -> Vec<&'static str> {
        found.iter().map(|f| f.check).collect()
    }

    fn lint(features: &[Feature], files: &[String]) -> Vec<Finding> {
        let cx = Context {
            files,
            surfaces: None,
            adr: None,
        };
        run(features, cx).0
    }

    #[test]
    fn a_directory_glob_covers_the_files_below_it() {
        let fs = files(&["src/a/x.rs", "src/a/deep/y.rs", "src/ab.rs", "README.md"]);
        assert_eq!(expand("src/a/", &fs).len(), 2);
        assert_eq!(expand("src/a", &fs).len(), 2);
        assert_eq!(expand("src/*.rs", &fs).len(), 1);
        assert_eq!(expand("src/**", &fs).len(), 3);
        assert!(expand("nope/", &fs).is_empty());
    }

    #[test]
    fn empty_glob_and_overlap_and_symbol_split() {
        let fs = files(&["src/a.rs", "src/b.rs"]);
        let a = feat("alpha", "src/a.rs", "-", "cli:a");
        let b = feat("beta", "src/a.rs", "-", "cli:b");
        let c = feat("gamma", "missing/", "-", "cli:c");
        let found = lint(&[a.clone(), b.clone(), c], &fs);
        let c = checks(&found);
        assert_eq!(
            c.iter().filter(|x| **x == "code-overlap").count(),
            2,
            "{found:?}"
        );
        assert!(c.contains(&"code-glob-empty"));

        // a symbol entry for the shared file splits it
        let mut b2 = b;
        b2.code[0].symbol = Some("thing".into());
        let found = lint(&[a, b2], &fs);
        assert!(!checks(&found).contains(&"code-overlap"), "{found:?}");
    }

    #[test]
    fn depends_on_unknown_self_and_cycle() {
        let fs = files(&["a", "b", "c"]);
        let a = feat("alpha", "a", "beta", "cli:a");
        let b = feat("beta", "b", "alpha, ghost", "cli:b");
        let c = feat("gamma", "c", "gamma", "cli:c");
        let found = lint(&[a, b, c], &fs);
        let kinds = checks(&found);
        assert_eq!(
            kinds.iter().filter(|k| **k == "depends-on-cycle").count(),
            1,
            "{found:?}"
        );
        assert!(kinds.contains(&"depends-on-unknown"));
        assert!(kinds.contains(&"depends-on-self"));
        let cyc = found
            .iter()
            .find(|f| f.check == "depends-on-cycle")
            .unwrap();
        assert!(
            cyc.message.contains("alpha -> beta -> alpha"),
            "{}",
            cyc.message
        );
    }

    #[test]
    fn duplicate_ids() {
        let fs = files(&["a", "b"]);
        let a = feat("alpha", "a", "-", "cli:a");
        let mut b = feat("beta", "b", "-", "cli:b");
        b.id.as_mut().unwrap().text = "alpha".into();
        assert!(checks(&lint(&[a, b], &fs)).contains(&"id-duplicate"));
    }

    #[test]
    fn surfaces_one_scenario_each() {
        let fs = files(&["a", "b"]);
        let a = feat("alpha", "a", "-", "cli:x");
        let b = feat("beta", "b", "-", "cli:x");
        let found = lint(&[a, b], &fs);
        assert!(checks(&found).contains(&"surface-duplicate"), "{found:?}");

        // hook: may fan out across features
        let a = feat("alpha", "a", "-", "hook:e");
        let b = feat("beta", "b", "-", "hook:e");
        assert!(!checks(&lint(&[a, b], &fs)).contains(&"surface-duplicate"));

        let list = read_surfaces("surfaces.txt", "# c\ncli:x\ncli:gone\n");
        let a = feat("alpha", "a", "-", "cli:x");
        let b = feat("beta", "b", "-", "cli:extra");
        let cx = Context {
            files: &fs,
            surfaces: Some(&list),
            adr: None,
        };
        let (found, _) = run(&[a, b], cx);
        let kinds = checks(&found);
        assert!(kinds.contains(&"surface-unmapped"), "{found:?}");
        assert!(kinds.contains(&"surface-unknown"));
        let um = found
            .iter()
            .find(|f| f.check == "surface-unmapped")
            .unwrap();
        assert_eq!((um.file.as_str(), um.line), ("surfaces.txt", 3));
    }

    #[test]
    fn surface_list_asks_no_scenario_of_a_spec_key() {
        let fs = files(&["a"]);
        let list = read_surfaces("surfaces.txt", "cli:x\nspec:§1 Purpose\n");
        let a = feat("alpha", "a", "-", "cli:x");
        let cx = Context {
            files: &fs,
            surfaces: Some(&list),
            adr: None,
        };
        let (found, _) = run(&[a], cx);
        assert!(!checks(&found).contains(&"surface-unmapped"), "{found:?}");
    }

    #[test]
    fn surface_list_asks_no_scenario_of_an_unowned_key() {
        let fs = files(&["a"]);
        let text = "cli:x\ncli:y | infra:alpha\ncli:z | unmapped: outline only\n\
                    cli:w | alpha\n  # indented comment\nplugin:tool.check Write|Edit\n\
                    cli:v |infra\nclli:typo\n";
        let list = read_surfaces("surfaces.txt", text);
        let parsed: Vec<(&str, usize, &Owner)> = list
            .keys
            .iter()
            .map(|entry| (entry.key.as_str(), entry.line, &entry.owner))
            .collect();
        let nobody = |label: &str| Owner::Nobody(label.to_string());
        assert_eq!(
            parsed,
            vec![
                ("cli:x", 1, &Owner::Feature),
                ("cli:y", 2, &nobody("infra:alpha")),
                ("cli:z", 3, &nobody("unmapped: outline only")),
                // any other label is ignored
                ("cli:w", 4, &Owner::Feature),
                // a bare `|` belongs to the key
                ("plugin:tool.check Write|Edit", 6, &Owner::Feature),
                // the separator is exactly ` | `
                ("cli:v |infra", 7, &Owner::Feature),
                ("clli:typo", 8, &Owner::Feature),
            ]
        );
        // A Scenario named by an unowned key is still a known surface.
        let a = feat("alpha", "a", "-", "cli:x");
        let b = feat("beta", "a", "-", "cli:y");
        let c = feat("gamma", "a", "-", "plugin:tool.check Write|Edit");
        let cx = Context {
            files: &fs,
            surfaces: Some(&list),
            adr: None,
        };
        let (found, _) = run(&[a, b, c], cx);
        let unmapped: Vec<usize> = found
            .iter()
            .filter(|f| f.check == "surface-unmapped")
            .map(|f| f.line)
            .collect();
        // `cli:w`, the mis-separated `cli:v |infra` and the mistyped kind
        assert_eq!(unmapped, vec![4, 7, 8], "{found:?}");
        assert!(!checks(&found).contains(&"surface-unknown"), "{found:?}");
    }

    #[test]
    fn governed_by_one_lookup_per_id_and_unchecked_summary() {
        let fs = files(&["a", "b"]);
        let mut a = feat("alpha", "a", "-", "cli:a");
        let mut b = feat("beta", "b", "-", "cli:b");
        for f in [&mut a, &mut b] {
            f.governed_by = vec![
                crate::format::Spanned {
                    text: "ADR-1".into(),
                    line: 3,
                },
                crate::format::Spanned {
                    text: "ADR-2".into(),
                    line: 4,
                },
            ];
        }
        let mut asked: Vec<String> = Vec::new();
        let mut ask = |id: &str| {
            asked.push(id.to_string());
            if id == "ADR-2" {
                Lookup::Unknown
            } else {
                Lookup::Known
            }
        };
        let cx = Context {
            files: &fs,
            surfaces: None,
            adr: Some(&mut ask),
        };
        let (found, g) = run(&[a.clone(), b.clone()], cx);
        assert_eq!(asked, vec!["ADR-1", "ADR-2"]);
        assert_eq!(
            checks(&found)
                .iter()
                .filter(|c| **c == "governed-by-unknown")
                .count(),
            2
        );
        assert_eq!(g, GovernedBy::Checked);

        // an unanswerable question stops the lookups and is one summary
        let mut calls = 0;
        let mut ask = |_: &str| {
            calls += 1;
            Lookup::Unchecked("greentopo is not on PATH".into())
        };
        let cx = Context {
            files: &fs,
            surfaces: None,
            adr: Some(&mut ask),
        };
        let (found, g) = run(&[a, b], cx);
        assert_eq!(calls, 1);
        assert!(!checks(&found).contains(&"governed-by-unknown"));
        assert_eq!(
            g,
            GovernedBy::NotChecked {
                reason: "greentopo is not on PATH".into(),
                unasked: 3
            }
        );
    }
}
