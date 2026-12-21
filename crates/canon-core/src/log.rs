// SPDX-License-Identifier: AGPL-3.0-or-later
//! Parsing and rendering the log — over strings, never files.
//!
//! `canon-core` compiles with `no_std` + `alloc`. The CLI owns IO; this module
//! owns the format.

use alloc::{
    string::{String, ToString},
    vec::Vec,
};

use crate::act::{Act, FORMAT_VERSION, SIGNED_VERSION, UNSIGNED_VERSION};

#[derive(Debug)]
pub enum ParseError {
    /// A line declares a format version this build does not understand.
    /// REFUSED rather than guessed at — a reader that misinterprets an act it
    /// does not understand corrupts the fold silently.
    UnknownVersion {
        line: usize,
        found: u32,
    },
    Malformed {
        line: usize,
        detail: String,
    },
}

impl core::fmt::Display for ParseError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::UnknownVersion { line, found } => write!(
                f,
                "line {line}: format version {found} is newer than this build understands (v{FORMAT_VERSION}) — upgrade canon rather than reading it partially"
            ),
            Self::Malformed { line, detail } => write!(f, "line {line}: {detail}"),
        }
    }
}

impl core::error::Error for ParseError {}

/// An ordered set of acts, and the only way into the fold from outside this
/// crate.
///
/// Its constructors sort by `(ts_unix, id)` and dedupe by id, and the fold
/// over a bare slice is private, so arrival order cannot reach what is in
/// force:
///
/// ```compile_fail,E0603
/// let canon = canon_core::fold::derive(&[]);
/// ```
#[derive(Debug, Clone, Default)]
pub struct Log {
    acts: Vec<Act>,
}

impl Log {
    pub fn acts(&self) -> &[Act] {
        &self.acts
    }

    pub fn is_empty(&self) -> bool {
        self.acts.is_empty()
    }

    pub fn len(&self) -> usize {
        self.acts.len()
    }

    /// Parse JSONL. Blank lines are skipped; unknown versions are refused.
    ///
    /// Acts are deduplicated by id and sorted by `(ts_unix, id)`, which is what
    /// makes a git union-merge of two branches fold identically to either side
    /// having been appended in sequence.
    pub fn parse(s: &str) -> Result<Self, ParseError> {
        let mut acts: Vec<Act> = Vec::new();
        for (i, raw) in s.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            let malformed = |e: serde_json::Error| ParseError::Malformed {
                line: i + 1,
                detail: e.to_string(),
            };
            let probe: serde_json::Value = serde_json::from_str(line).map_err(malformed)?;
            let Some(v) = probe.get("v").and_then(|v| v.as_u64()) else {
                return Err(ParseError::Malformed {
                    line: i + 1,
                    detail: "missing `v` (format version)".into(),
                });
            };
            if v as u32 > FORMAT_VERSION {
                return Err(ParseError::UnknownVersion {
                    line: i + 1,
                    found: v as u32,
                });
            }
            let act: Act = serde_json::from_str(line).map_err(malformed)?;
            acts.push(act);
        }
        Ok(Self::from_acts(acts))
    }

    /// Build from acts, applying the same dedupe-and-sort discipline as
    /// [`Log::parse`]. This is the merge rule: union, dedupe by
    /// content-addressed id, sort by time.
    ///
    /// The `id` tiebreak matters and is user-visible: several acts routinely
    /// land in the same second, and within that second the canonical order is
    /// by id — deterministic, and arbitrary to a reader. It is chosen over
    /// preserving file order because two machines must render byte-identical
    /// files after a merge. **The fold reads acts in this order**, so within
    /// one second an act that sorts first is applied first: a grant and an
    /// act it would authorize, written in the same second, can read either
    /// way round. `same_second_ordering_does_not_change_the_result` covers
    /// the cases that do not depend on it, not every case.
    ///
    /// One act per id, and which one does not depend on arrival: the
    /// earliest, then the least by its own bytes. Ids are content-addressed,
    /// so two acts share one only in a forged or damaged record, and the
    /// answer there has to be the same on every machine too.
    pub fn from_acts(mut acts: Vec<Act>) -> Self {
        let bytes = |a: &Act| serde_json::to_string(a).unwrap_or_default();
        acts.sort_by_cached_key(|a| (a.ts_unix, a.id.clone(), bytes(a)));
        let mut seen = alloc::collections::BTreeSet::new();
        acts.retain(|a| seen.insert(a.id.clone()));
        Self { acts }
    }

    /// Whether `acts` are each as canon writes them, one content and signature per id: what a reader checks before
    /// counting any, since [`Log::from_acts`] keeps one act per id and a parsed line need not match its id. A plain
    /// line may say v1, as canon wrote them before v2; a v3 or v4 body must say so, or older readers misread it.
    pub fn sound(acts: &[Act]) -> bool {
        let mut seen = alloc::collections::BTreeMap::new();
        acts.iter().all(|a| {
            let content = (crate::sign::digest(a), &a.sig);
            a.v <= FORMAT_VERSION
                && a.kind.min_version() <= a.v.max(UNSIGNED_VERSION)
                && (a.v >= SIGNED_VERSION || (a.sig.is_none() && a.refs.is_empty()))
                && Act::new(a.kind.clone(), a.ts_unix, a.actor.clone()).id == a.id
                && *seen.entry(&a.id).or_insert(content.clone()) == content
        })
    }

    /// Append one act, preserving order and ignoring an exact duplicate.
    pub fn push(&mut self, act: Act) {
        let mut acts = core::mem::take(&mut self.acts);
        acts.push(act);
        *self = Self::from_acts(acts);
    }

    /// Render as JSONL, one act per line, newline-terminated.
    pub fn render(&self) -> String {
        let mut out = String::new();
        for act in &self.acts {
            out.push_str(&serde_json::to_string(act).expect("act serializes"));
            out.push('\n');
        }
        out
    }

    /// Fold at the moment of the last act. Deterministic, so a replay of the
    /// same file folds the same way on every machine.
    pub fn derive(&self) -> crate::fold::Canon {
        crate::fold::derive(&self.acts)
    }

    /// Fold as of `now`. A consent window that has run out, or standing
    /// that has lapsed, reads differently today than it did when the last
    /// act was written; the CLI folds at the wall clock and a replay at the
    /// scenario's clock.
    pub fn derive_at(&self, now: i64) -> crate::fold::Canon {
        crate::fold::derive_at(&self.acts, now)
    }
}
