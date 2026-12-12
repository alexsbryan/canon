// SPDX-License-Identifier: AGPL-3.0-or-later
//! The governance bar — does standalone `draft` actually find planted
//! tensions, and can it tell a decoy from a conflict?
//!
//! Two corpora, never blended: `fixtures/maple-house` (a hand-written house
//! charter, train-contaminated) and `fixtures/des-moines-noise` (municipal
//! ordinances, labels the council wrote). `CANON_BAR_TRUTH` and
//! `CANON_BAR_ANCHORS` choose which; a mean over both would be about
//! neither.
//!
//! **This scores by REPLAY, never by re-running the model.** It reads the
//! artifacts `canon draft --dry-run` persists to `.canon/draft-runs/*.json`
//! and scores them against `fixtures/maple-house/truth.json`. A run that
//! cannot be re-scored without a second inference call is not instrumented
//! (§18.4), and scoring against different evidence than the tool consumed
//! measures the wrong thing.
//!
//! `#[ignore]` by default: it needs artifacts, which need an endpoint.
//!
//! ```sh
//! ./scripts/draft-bar.sh 3                       # produce three runs
//! cargo test --test draft_bar -- --ignored --nocapture
//! ```
//!
//! **A single run is not a measurement** (§18.5). Fewer than
//! [`MIN_RUNS`] artifacts is a hard failure rather than a number, because the
//! spread between repeat runs against the same document is the noise floor
//! every published figure has to clear.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

// ── the bars, pre-registered ────────────────────────────────
//
// Written before the first run existed, which is the only order in which a
// bar means anything. The spec's claim is narrow — "standalone degrades on
// precision; it does not fail" — so precision is REPORTED and not gated,
// while the two ways the claim could be false are gated.

/// Below this, `draft` finds almost nothing that was planted, and the cold
/// start it exists for does not happen.
const KILL_RECALL_FLOOR: f64 = 0.30;

/// Of the seven labeled compatible pairs, flagging this many means it cannot
/// tell a decoy from a conflict — the failure the spec calls "collapses on
/// the decoys", where `draft` ships daemon-only or not at all.
const KILL_DECOY_CEILING: usize = 5;

/// One run is an anecdote.
const MIN_RUNS: usize = 3;

/// How many of the pairs the judge was asked about a run must have an answer
/// for before its tension counts mean anything.
///
/// Not 100%: discarding a long run over one unanswered pair would be its own
/// kind of waste. Well clear of the 15% that prompted this bar, and a run
/// landing near it should be re-run rather than argued about.
const MIN_COVERAGE: f64 = 0.95;

/// A run whose comparison stage never got through its passes.
///
/// **The fourth way a run fails to be a measurement, and the only one that
/// leaves no marker on the artifact.** Every stage ran, nothing errored, the
/// exit code was zero. On 2026-08-26 a founding run met a daemon shedding
/// load — `host busy`, instantly, 588 times — and finished with 102 of 690
/// passes weighed. It carried no `failed`, no `stopped_after` and no
/// `checkpoint`, so it read exactly like a completed run, and the only
/// contrary signal was a warning printed after the number.
///
/// Deciding it here rather than in `draft` follows the same rule as the
/// other three: the run keeps its partial work on purpose, so refusing to
/// SCORE it is the scorer's job (§18.3).
fn thin_comparison(v: &Value) -> Option<String> {
    let passes = v["tension_pairs"].as_u64()?;
    // A corpus with nothing near anything has nothing to be thin about.
    if passes == 0 {
        return None;
    }
    let unread = v["tension_unjudged"]
        .as_array()
        .map_or(0, |a| a.len() as u64);
    let read = passes.saturating_sub(unread);
    let coverage = read as f64 / passes as f64;
    (coverage < MIN_COVERAGE).then(|| {
        format!(
            "the judge answered {read} of {passes} pairs ({:.0}%), under the {:.0}% a \
             measurement needs",
            100.0 * coverage,
            100.0 * MIN_COVERAGE
        )
    })
}

// ── scoring ─────────────────────────────────────────────────

/// A section of the source document: `article:II`, `date:2026-02-10`,
/// `sec:42-258(6)`, or `ord:16064/42-258(6)`.
///
/// `truth.json` keys every labeled pair by one of these, and they are unique
/// within the document. The last two forms exist because a corpus built from
/// municipal ordinances is keyed by the code section a document amends and by
/// the ordinance that amends it — a charter article numeral cannot say which
/// of two readings of the same section it means.
/// `U.S. Constitution, Article I, Section 8` -> `constitution:I.8`.
///
/// The fifth key form, and the only one whose vocabulary is not in this file:
/// a corpus that interleaves several enacting INSTRUMENTS declares them in its
/// own manifest, because "Article II" names a different rule in the Articles
/// of Confederation than it does in the Constitution and no amount of parsing
/// can tell them apart. Two levels, like `ord:<n>/<sec>`, and for the same
/// reason — the outer level is which instrument is speaking.
fn instrument_key(heading: &str, instruments: &Map<String, Value>) -> Option<String> {
    let (doc, rest) = heading.split_once(", ")?;
    let slug = instruments.get(doc.trim())?.as_str()?;
    let roman = |s: &str| -> String {
        s.chars()
            .take_while(|c| matches!(c, 'I' | 'V' | 'X' | 'L' | 'C'))
            .collect()
    };
    let section = |s: &str| -> Option<String> {
        let n: String = s
            .split(", Section ")
            .nth(1)?
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        (!n.is_empty()).then_some(n)
    };
    let numbered = |prefix: &str, mark: &str| -> Option<String> {
        let after = rest.strip_prefix(prefix)?;
        let num = roman(after);
        if num.is_empty() {
            return None;
        }
        let mut key = format!("{slug}:{mark}{num}");
        if let Some(sec) = section(rest) {
            key.push('.');
            key.push_str(&sec);
        }
        Some(key)
    };
    numbered("Article ", "")
        .or_else(|| numbered("Amendment ", "amend."))
        .or_else(|| {
            // A named part rather than a numbered one: the Declaration's
            // self-evident truths, a preamble. Lowercased and hyphenated so the
            // manifest and the heading cannot drift on spacing alone.
            Some(format!(
                "{slug}:{}",
                rest.trim().to_lowercase().replace(' ', "-")
            ))
        })
}

fn section_key(heading: &str, instruments: &Map<String, Value>) -> Option<String> {
    if let Some(k) = instrument_key(heading, instruments) {
        return Some(k);
    }
    // `Sec. 42-258(6)` under an `Ordinance 16,064,` heading names the amending
    // reading; the same section number without one names the codified reading.
    if let Some(sec) = code_section(heading) {
        return Some(match ordinance_number(heading) {
            Some(ord) => format!("ord:{ord}/{sec}"),
            None => format!("sec:{sec}"),
        });
    }
    if let Some(date) = heading.split_whitespace().find(|w| {
        let b = w.as_bytes();
        b.len() == 10
            && b[4] == b'-'
            && b[7] == b'-'
            && w.chars().filter(|c| c.is_ascii_digit()).count() == 8
    }) {
        return Some(format!("date:{date}"));
    }
    let after = heading.split("Article ").nth(1)?;
    let numeral: String = after
        .chars()
        .take_while(|c| matches!(c, 'I' | 'V' | 'X' | 'L' | 'C'))
        .collect();
    (!numeral.is_empty()).then(|| format!("article:{numeral}"))
}

/// `Sec. 42-258(6)` -> `42-258(6)`.
fn code_section(heading: &str) -> Option<String> {
    let after = heading.split("Sec. ").nth(1)?;
    let sec: String = after
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '-' | '(' | ')'))
        .collect();
    (sec.contains('-')).then_some(sec)
}

/// `Ordinance 16,064,` -> `16064`. Commas are how a clerk writes it and are
/// not part of the identity.
fn ordinance_number(heading: &str) -> Option<String> {
    let after = heading.split("Ordinance ").nth(1)?;
    let num: String = after
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == ',')
        .filter(|c| c.is_ascii_digit())
        .collect();
    (!num.is_empty()).then_some(num)
}

/// `{"article": "II"}` / `{"date": "2026-02-10"}` from the manifest.
fn truth_key(side: &Value) -> Option<String> {
    // A manifest whose corpus keys directly names the key and nothing else.
    if let Some(k) = side.as_str() {
        return Some(k.to_string());
    }
    if let Some(a) = side.get("article").and_then(Value::as_str) {
        return Some(format!("article:{a}"));
    }
    if let Some(sec) = side.get("section").and_then(Value::as_str) {
        return Some(match side.get("ordinance").and_then(Value::as_str) {
            Some(ord) => format!("ord:{ord}/{sec}"),
            None => format!("sec:{sec}"),
        });
    }
    side.get("date")
        .and_then(Value::as_str)
        .map(|d| format!("date:{d}"))
}

/// Unordered pair, so `(a,b)` and `(b,a)` are one entry.
fn pair(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.into(), b.into())
    } else {
        (b.into(), a.into())
    }
}

/// Where a manifest is complete enough to divide by.
///
/// `exhaustive: true` claims the whole document. `exhaustive_within` claims a
/// named REGION and says nothing about the rest — which is the honest shape
/// for a corpus built from one article of a municipal code, where the permit
/// block can be accounted for pair by pair and the general sections cannot.
///
/// The distinction is load-bearing for precision and irrelevant to recall. A
/// planted tension is found or it is not, wherever it sits; but a proposal the
/// manifest does not name is only a FALSE one where the manifest names
/// everything, and counting it as false anywhere else measures the manifest
/// (§18.3).
enum Region {
    Document,
    Within {
        name: String,
        members: BTreeSet<String>,
    },
    Undeclared,
}

impl Region {
    fn read(truth: &Value) -> Self {
        if truth["exhaustive"].as_bool() == Some(true) {
            return Region::Document;
        }
        let w = &truth["exhaustive_within"];
        match (w["region"].as_str(), w["members"].as_array()) {
            (Some(name), Some(members)) => Region::Within {
                name: name.to_string(),
                members: members
                    .iter()
                    .filter_map(|m| m.as_str().map(str::to_string))
                    .collect(),
            },
            _ => Region::Undeclared,
        }
    }

    /// Is this pair one the manifest promises to have labelled?
    fn holds(&self, p: &(String, String)) -> bool {
        match self {
            Region::Document => true,
            Region::Within { members, .. } => members.contains(&p.0) && members.contains(&p.1),
            Region::Undeclared => false,
        }
    }
}

#[derive(Debug, Default)]
struct Score {
    run: String,
    candidates: usize,
    dropped: usize,
    /// Distinct CROSS-section pairs the run proposed. Pairs inside one
    /// section are excluded and counted separately: `truth.json` labels only
    /// cross-section pairs, so scoring an intra-section pair either way would
    /// be scoring against a label that does not exist.
    proposed: BTreeSet<(String, String)>,
    /// The subset of `proposed` sitting inside the region the manifest calls
    /// complete. This, not `proposed`, is what precision divides by.
    judged: BTreeSet<(String, String)>,
    /// Proposed pairs the manifest makes no promise about. Reported, never
    /// silently folded into either side of the ratio.
    outside: usize,
    intra_section: usize,
    unmapped: usize,
    /// Comparison passes the run attempted, and how many came back unusable.
    /// A tension count from a run with unread passes is a count over a
    /// FRACTION of the pairs, and precision and recall both inherit that.
    passes: usize,
    passes_unread: usize,
    /// What each arrangement of the list contributed: name, passes, distinct
    /// pairs, and how many of those no earlier arrangement had. The last one
    /// is what decides whether the union keeps its second arrangement.
    arrangements: Vec<(String, usize, usize, usize)>,
    hits: BTreeSet<String>,
    /// Planted tensions found INSIDE the region — precision's numerator, so
    /// that it can never exceed its own denominator.
    hits_judged: usize,
    decoys: BTreeSet<String>,
}

impl Score {
    fn precision(&self) -> f64 {
        if self.judged.is_empty() {
            return 0.0;
        }
        self.hits_judged as f64 / self.judged.len() as f64
    }
    fn recall(&self, planted: usize) -> f64 {
        if planted == 0 {
            return 0.0;
        }
        self.hits.len() as f64 / planted as f64
    }
}

fn score_run(path: &Path, truth: &Value, region: &Region) -> Score {
    let raw = std::fs::read_to_string(path).expect("read run");
    let run: Value = serde_json::from_str(&raw).expect("run is JSON");
    assert_eq!(
        run["schema"].as_str(),
        Some("canon-draft-run/v1"),
        "{} is not a draft run this bar understands",
        path.display()
    );

    let chunks = run["chunks"].as_array().expect("chunks");
    let candidates = run["candidates"].as_array().expect("candidates");

    // **RULES only, and this is what keeps the numbers comparable.**
    // Extraction also mints `question` and `silence` now. Both are real
    // findings about a corpus, neither is a commitment, and counting them
    // here would move precision and recall for a reason that has nothing to
    // do with whether extraction got better — which is exactly how a bar
    // stops measuring the thing it was pre-registered to measure.
    //
    // A run written before kinds existed has no `kind` field and every
    // candidate in it was a rule, so absent reads as `rule`.
    let is_rule = |ci: usize| -> bool {
        candidates
            .get(ci)
            .map(|c| c["kind"].as_str().unwrap_or("rule") == "rule")
            .unwrap_or(false)
    };
    let kept: Vec<Value> = run["kept"]
        .as_array()
        .expect("kept")
        .iter()
        .filter(|k| k.as_u64().is_some_and(|i| is_rule(i as usize)))
        .cloned()
        .collect();
    let kept = &kept;

    // Which enacting instruments this corpus interleaves, if any. Empty for a
    // single-document corpus, which is every corpus that existed before this
    // one, so their keys are unchanged.
    let empty = Map::new();
    let instruments = truth["instruments"].as_object().unwrap_or(&empty);
    // candidate position (within `kept`) -> section key
    let section_of = |kept_pos: usize| -> Option<String> {
        let ci = kept.get(kept_pos)?.as_u64()? as usize;
        let chunk = chunks.get(candidates.get(ci)?["chunk"].as_u64()? as usize)?;
        section_key(chunk["heading"].as_str()?, instruments)
    };

    let mut s = Score {
        run: path.file_name().unwrap().to_string_lossy().into(),
        candidates: kept.len(),
        dropped: run["dropped"].as_array().map(Vec::len).unwrap_or(0),
        passes: run["tension_pairs"].as_u64().unwrap_or(0) as usize,
        passes_unread: run["tension_unjudged"]
            .as_array()
            .map(Vec::len)
            .unwrap_or(0),
        arrangements: run["tension_arrangements"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|x| {
                        let n = |k: &str| x[k].as_u64().unwrap_or(0) as usize;
                        (
                            x["arrangement"].as_str().unwrap_or("?").to_string(),
                            n("passes"),
                            n("proposed"),
                            n("added"),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default(),
        ..Score::default()
    };
    for t in run["tensions"].as_array().expect("tensions") {
        let (Some(a), Some(b)) = (
            t["a"].as_u64().and_then(|i| section_of(i as usize)),
            t["b"].as_u64().and_then(|i| section_of(i as usize)),
        ) else {
            s.unmapped += 1;
            continue;
        };
        if a == b {
            s.intra_section += 1;
            continue;
        }
        let p = pair(&a, &b);
        if region.holds(&p) {
            s.judged.insert(p.clone());
        } else {
            s.outside += 1;
        }
        s.proposed.insert(p);
    }

    for p in truth["planted_tensions"].as_array().expect("planted") {
        let (Some(a), Some(b)) = (truth_key(&p["a"]), truth_key(&p["b"])) else {
            continue;
        };
        let key = pair(&a, &b);
        if s.proposed.contains(&key) {
            s.hits.insert(p["id"].as_str().unwrap_or("?").to_string());
            if s.judged.contains(&key) {
                s.hits_judged += 1;
            }
        }
    }
    for p in truth["expected_non_tensions"].as_array().expect("non") {
        let (Some(a), Some(b)) = (truth_key(&p["a"]), truth_key(&p["b"])) else {
            continue;
        };
        if s.proposed.contains(&pair(&a, &b)) {
            s.decoys.insert(p["id"].as_str().unwrap_or("?").to_string());
        }
    }
    s
}

fn runs_dir() -> PathBuf {
    match std::env::var("CANON_BAR_RUNS") {
        Ok(d) => PathBuf::from(d),
        Err(_) => PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/maple-house/runs")
            .canonicalize()
            .unwrap_or_else(|_| PathBuf::from("fixtures/maple-house/runs")),
    }
}

/// Runs sitting in subdirectories, named in the failure.
///
/// One directory is one instrument: a model, or a build. So "no runs here" is
/// usually "the runs are in one of these", and a bar that will not say which
/// reads as a broken bar rather than a wrong path — the reader's next move is
/// to re-run the sweep they already ran.
fn runs_one_level_down(dir: &Path) -> String {
    let mut found = String::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        let n = std::fs::read_dir(&p)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|f| f.path().extension().is_some_and(|x| x == "json"))
            .count();
        if n > 0 {
            found.push_str(&format!("\n  CANON_BAR_RUNS={} ({n} run(s))", p.display()));
        }
    }
    if found.is_empty() {
        return String::new();
    }
    format!("\n\nRuns are one level down. Score one instrument, never a mean over two:{found}")
}

fn anchors() -> Value {
    let path = match std::env::var("CANON_BAR_ANCHORS") {
        Ok(p) => PathBuf::from(p),
        Err(_) => PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/maple-house/extraction-anchors.json"),
    };
    serde_json::from_str(&std::fs::read_to_string(&path).expect("extraction-anchors.json"))
        .expect("anchors JSON")
}

fn truth() -> Value {
    let path = match std::env::var("CANON_BAR_TRUTH") {
        Ok(p) => PathBuf::from(p),
        Err(_) => {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/maple-house/truth.json")
        }
    };
    serde_json::from_str(&std::fs::read_to_string(&path).expect("truth.json")).expect("truth JSON")
}

#[test]
#[ignore = "needs draft runs: ./scripts/draft-bar.sh 3"]
fn governance_bar() {
    let truth = truth();
    let planted = truth["planted_tensions"].as_array().unwrap().len();
    let non = truth["expected_non_tensions"].as_array().unwrap().len();

    let dir = runs_dir();
    // BUILD.txt names the commit and model that produced these artifacts.
    // Printed, not parsed: a number that cannot say which build it describes
    // cannot be compared with anything, including itself next month.
    if let Ok(build) = std::fs::read_to_string(dir.join("BUILD.txt")) {
        println!(
            "
{}",
            build.trim()
        );
    }
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| {
            panic!(
                "no runs at {}: {e}\n  produce them: ./scripts/draft-bar.sh 3",
                dir.display()
            )
        })
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    paths.sort();

    // A run that stopped at a stage is evidence, not a measurement: the
    // stages after it never ran. `draft` keeps those artifacts on purpose
    // rather than discarding the work, so the bar has to be the thing that
    // refuses them — silently averaging one in would publish a number over a
    // pipeline that did not finish (§18.3).
    //
    // Four ways to fall short of a measurement, and all of them are refused
    // here. `failed` means a
    // stage errored. `stopped_after` means a run stopped on purpose, so it
    // has no tensions at all; scored as a finished run it would read as
    // recall 0.00 and kill the bar for a measurement that never claimed to
    // make one. `checkpoint` means the process was killed mid-run and this is
    // the .partial.json it left: strictly less than the run would have
    // produced, and the sweep script copies it out with the rest. The fourth
    // is thin comparison coverage, which leaves no marker at all — see
    // [`thin_comparison`].
    let abandoned: Vec<(PathBuf, String)> = paths
        .iter()
        .filter_map(|p| {
            let raw = std::fs::read_to_string(p).ok()?;
            let v: Value = serde_json::from_str(&raw).ok()?;
            let why = v["failed"]
                .as_str()
                .or_else(|| v["stopped_after"].as_str())
                .map(str::to_string)
                .or_else(|| {
                    v["checkpoint"]
                        .as_str()
                        .map(|s| format!("killed mid-run, last stage finished: {s}"))
                })
                .or_else(|| thin_comparison(&v))?;
            Some((p.clone(), why))
        })
        .collect();
    // A replayed run is SCORED, and said so.
    //
    // Its stages are the current build's code over a recording's replies. A
    // reader who cannot see that a number came from a replayed run cannot
    // compare it with one that did not.
    for p in &paths {
        if let Some(from) = std::fs::read_to_string(p)
            .ok()
            .and_then(|r| serde_json::from_str::<Value>(&r).ok())
            .and_then(|v| v["replayed_from"].as_str().map(str::to_string))
        {
            println!(
                "  replayed  {}  <- {from}",
                p.file_name().unwrap().to_string_lossy()
            );
        }
    }

    if !abandoned.is_empty() {
        println!("\nnot scored — these runs stopped before the pipeline finished:");
        for (p, why) in &abandoned {
            println!("  {}  {why}", p.file_name().unwrap().to_string_lossy());
        }
        let keep: BTreeSet<&PathBuf> = abandoned.iter().map(|(p, _)| p).collect();
        paths.retain(|p| !keep.contains(p));
    }

    assert!(
        paths.len() >= MIN_RUNS,
        "{} run(s) at {} — a single run is not a measurement (§18.5). Need {MIN_RUNS}.{}",
        paths.len(),
        dir.display(),
        runs_one_level_down(&dir)
    );

    let region = Region::read(&truth);
    let scores: Vec<Score> = paths
        .iter()
        .map(|p| score_run(p, &truth, &region))
        .collect();

    // Name the corpus the manifest names. A banner that says "Maple House"
    // while scoring an ordinance is a number about the wrong document, and
    // the reader has no way to tell (§18.3).
    let corpus = truth["corpus_id"].as_str().unwrap_or("(unnamed corpus)");
    println!("\n{corpus} bar — {planted} planted tensions, {non} labeled compatible pairs");
    println!("{} run(s) from {}\n", scores.len(), dir.display());
    println!(
        "{:<22} {:>5} {:>5} {:>7} {:>7} {:>9} {:>6} {:>7} {:>6}",
        "run", "cand", "drop", "pairs", "judged", "precision", "recall", "hits", "decoy"
    );
    for s in &scores {
        println!(
            "{:<22} {:>5} {:>5} {:>7} {:>7} {:>9.2} {:>6.2} {:>7} {:>6}",
            s.run,
            s.candidates,
            s.dropped,
            s.proposed.len(),
            s.judged.len(),
            s.precision(),
            s.recall(planted),
            s.hits.len(),
            s.decoys.len(),
        );
    }

    let mean = |f: &dyn Fn(&Score) -> f64| -> f64 {
        scores.iter().map(f).sum::<f64>() / scores.len() as f64
    };
    let spread = |f: &dyn Fn(&Score) -> f64| -> (f64, f64) {
        let v: Vec<f64> = scores.iter().map(f).collect();
        (
            v.iter().cloned().fold(f64::INFINITY, f64::min),
            v.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
        )
    };
    let p = mean(&|s| s.precision());
    let r = mean(&|s| s.recall(planted));
    let (pl, ph) = spread(&|s| s.precision());
    let (rl, rh) = spread(&|s| s.recall(planted));
    let worst_decoys = scores.iter().map(|s| s.decoys.len()).max().unwrap_or(0);

    // Precision counts every proposed pair the manifest does not name as a
    // false positive. That is only a statement about the TOOL when the
    // manifest labels every cross-section pair; where it does not, an
    // unlabelled pair and a wrong one are indistinguishable, and printing a
    // number anyway would be a measurement of the manifest's size (§18.3).
    let outside: usize = scores.iter().map(|s| s.outside).sum();
    match &region {
        Region::Document => {
            println!("\nprecision  {p:.2}   (noise floor across runs: {pl:.2}–{ph:.2})");
        }
        Region::Within { name, members } => {
            println!("\nprecision  {p:.2}   (noise floor across runs: {pl:.2}–{ph:.2})");
            println!(
                "           over {name} — {} sections, every pair of them labelled",
                members.len()
            );
            // Said out loud every time. A ratio taken over part of a document
            // reads exactly like one taken over all of it, and the reader
            // cannot tell which they are holding unless it says so.
            println!(
                "           {outside} proposed pair(s) reached outside that region and are NOT scored"
            );
        }
        Region::Undeclared => println!(
            "\nprecision  not scoreable — this manifest names no region it labels completely, \
             so an unlabelled proposal cannot be told from a false one \
             (raw {p:.2} over {} proposed)",
            scores[0].proposed.len()
        ),
    }
    println!("recall     {r:.2}   (noise floor across runs: {rl:.2}–{rh:.2})");
    println!("decoys flagged, worst run: {worst_decoys} of {non}");

    let hit_ever: BTreeSet<&String> = scores.iter().flat_map(|s| s.hits.iter()).collect();
    let missed: Vec<&str> = truth["planted_tensions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["id"].as_str())
        .filter(|id| !hit_ever.iter().any(|h| h.as_str() == *id))
        .collect();
    println!(
        "never found in any run: {}",
        if missed.is_empty() {
            "(none)".into()
        } else {
            missed.join(", ")
        }
    );
    let intra: usize = scores.iter().map(|s| s.intra_section).sum();
    let unmapped: usize = scores.iter().map(|s| s.unmapped).sum();
    println!("excluded: {intra} intra-section pair(s), {unmapped} unmappable, {outside} outside the labelled region");

    // What each arrangement bought. The comparison runs once per arrangement
    // and folds the results, so every recall number above is a UNION number —
    // and an arrangement whose `added` column is empty across these runs is
    // paying `k(k+1)/2` calls for pairs the run already had.
    let mut by_arrangement: Vec<(String, usize, usize, usize, usize)> = Vec::new();
    for s in &scores {
        for (name, passes, proposed, added) in &s.arrangements {
            match by_arrangement.iter_mut().find(|e| e.0 == *name) {
                Some(e) => {
                    e.1 += 1;
                    e.2 += passes;
                    e.3 += proposed;
                    e.4 += added;
                }
                None => by_arrangement.push((name.clone(), 1, *passes, *proposed, *added)),
            }
        }
    }
    if by_arrangement.len() > 1 {
        println!("arrangements, over {} run(s):", scores.len());
        for (name, runs, passes, proposed, added) in &by_arrangement {
            println!(
                "  {name:<11} {passes:>3} pass(es), {proposed:>3} pair(s), {added:>3} no earlier \
                 arrangement had  ({:.1} added per run)",
                *added as f64 / (*runs).max(1) as f64
            );
        }
        println!();
    }

    // Said before the bars, because it qualifies every number above it. A run
    // that could not weigh some of its pairs did not measure what the reader
    // thinks it measured (§18.3).
    let unread: usize = scores.iter().map(|s| s.passes_unread).sum();
    let attempted: usize = scores.iter().map(|s| s.passes).sum();
    if unread > 0 {
        println!(
            "WARNING: {unread} of {attempted} comparison pass(es) across these runs went unread — \n\
             \x20        every number above is over {:.0}% of the pairs, not all of them",
            100.0 * (attempted - unread) as f64 / attempted.max(1) as f64
        );
    }
    println!();

    // The pre-registered bars, applied last so the numbers print either way.
    assert!(
        r >= KILL_RECALL_FLOOR,
        "KILL: mean recall {r:.2} is below the pre-registered floor {KILL_RECALL_FLOOR:.2} — \
         standalone draft finds almost nothing that was planted"
    );
    assert!(
        worst_decoys < KILL_DECOY_CEILING,
        "KILL: {worst_decoys} of {non} labeled compatible pairs flagged as tensions — \
         standalone draft cannot tell a decoy from a conflict"
    );
}

/// The extraction stage's own bar: is each planted tension FINDABLE AT ALL?
///
/// A tension whose load-bearing clause never made it out of the passage
/// cannot be found by any amount of comparison, and a tensions-step recall
/// number computed over such a candidate set is measuring the wrong stage.
/// This separates the two so a bad number can be attributed.
///
/// Observed at the time this was written: the 2026-02-10 decision exists
/// solely to move quiet hours to 10:00 PM, and extraction kept only the
/// sentence saying what had NOT changed — putting T5 and T10 out of reach
/// before the comparison started.
///
/// **What "reachable" means here, and what it does not (corrected
/// 2026-08-26).** The anchors are phrases lifted VERBATIM from the documents
/// — their own file says so. The extractor is instructed to paraphrase, and
/// writes "one self-contained sentence stating the rule as the holder would
/// write it". Matching a verbatim source phrase against a paraphrase agrees
/// only by luck, and this bar was doing exactly that: it read `c["text"]`
/// alone and reported 9 of 17 founding tensions unreachable. SIX of those
/// eight verdicts were false and were checked by hand — `amend.XIII.1`'s
/// anchor "Neither slavery nor involuntary servitude" was extracted as
/// "Slavery and involuntary servitude shall not exist within the United
/// States"; `amend.XXI.1`'s "is hereby repealed" as "is repealed";
/// `amend.XVII`'s "elected by the people thereof" as "elected by the people
/// of their respective States".
///
/// So the verdict now runs over the candidate's TEXT **or** its CITATION,
/// which is verbatim by construction (`locate::cite` cuts it out of the
/// passage). That answers the question this bar is for — did extraction keep
/// the passage within reach — and it is a CEILING, not a prediction: a
/// section that yields many candidates clears it easily.
///
/// The text-only count is still computed and printed, because comparison
/// sees `c.text` and nothing else (the judge's pairs). The gap between the
/// two is the paraphrase gap, and it is a real fact about the corpus rather
/// than an instrument fault. Neither number alone is the recall ceiling, and
/// both have been read as one.
#[test]
#[ignore = "needs draft runs: ./scripts/draft-bar.sh 3"]
fn extraction_coverage() {
    let anchors = anchors();
    let manifest = truth();
    let empty = Map::new();
    let instruments = manifest["instruments"].as_object().unwrap_or(&empty);
    let dir = runs_dir();
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("no runs at {}: {e}", dir.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no runs at {}", dir.display());

    let mut worst = usize::MAX;
    for path in &paths {
        let run: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let chunks = run["chunks"].as_array().unwrap();
        let candidates = run["candidates"].as_array().unwrap();
        let kept = run["kept"].as_array().unwrap();

        // Everything a section contributed, in two haystacks: what
        // extraction produced, and what survived the reduce step. Scoring
        // only the survivors blames extraction for a dedupe fold — which is
        // exactly what happened here, and it sent me editing the extraction
        // prompt for a defect one stage later.
        let section_of = |c: &Value| -> Option<String> {
            section_key(
                chunks[c["chunk"].as_u64()? as usize]["heading"].as_str()?,
                instruments,
            )
        };
        let kept_idx: std::collections::BTreeSet<usize> = kept
            .iter()
            .filter_map(|k| k.as_u64().map(|v| v as usize))
            .collect();

        let mut extracted: std::collections::BTreeMap<String, String> = Default::default();
        let mut survived: std::collections::BTreeMap<String, String> = Default::default();
        // A THIRD haystack: what a guard refused after extraction produced it.
        //
        // `support` removes what it drops from `artifact.candidates` before the
        // artifact is written, so a rule the model DID find and a guard then
        // refused was indistinguishable here from a rule the model never
        // found. Both read as NEVER EXTRACTED, and the two want opposite
        // fixes — one is a prompt, the other is a guard. Measured 2026-08-24:
        // T1's anchor was reported as never extracted when the model had in
        // fact returned "Overnight guests are not permitted ... for any number
        // of nights" and the quantity guard refused it for stating `any
        // number`, a universal quantifier it read as a numeral. The evidence
        // was in the artifact the whole time; this bar simply was not reading
        // it (§18.3 — absence reported, never defaulted).
        let mut refused: std::collections::BTreeMap<String, Vec<(String, String)>> =
            Default::default();
        for d in run["dropped"]
            .as_array()
            .map(|v| v.as_slice())
            .unwrap_or(&[])
        {
            let Some(sec) = section_of(d) else { continue };
            refused.entry(sec).or_default().push((
                d["text"].as_str().unwrap_or("").to_lowercase(),
                d["reason"].as_str().unwrap_or("unstated").to_string(),
            ));
        }
        let mut stated: std::collections::BTreeMap<String, String> = Default::default();
        for (i, c) in candidates.iter().enumerate() {
            let Some(sec) = section_of(c) else { continue };
            let words = format!(" || {}", c["text"].as_str().unwrap_or("").to_lowercase());
            // The citation is verbatim by construction, so it is where a
            // source-phrase anchor can actually land.
            let evidence = format!(
                "{words} || {}",
                c["quote"].as_str().unwrap_or("").to_lowercase()
            );
            extracted
                .entry(sec.clone())
                .or_default()
                .push_str(&evidence);
            stated.entry(sec.clone()).or_default().push_str(&words);
            if kept_idx.contains(&i) {
                survived.entry(sec).or_default().push_str(&evidence);
            }
        }
        // Any one alternative satisfies an anchor.
        let has = |hay: &str, alts: &Value| -> bool {
            alts.as_array()
                .map(|a| {
                    a.iter()
                        .any(|m| hay.contains(&m.as_str().unwrap_or("").to_lowercase()))
                })
                .unwrap_or(false)
        };

        let mut findable = Vec::new();
        let mut blocked = Vec::new();
        let mut folded_away = Vec::new();
        let mut guarded_away = Vec::new();
        for (tid, sides) in anchors["anchors"].as_object().unwrap() {
            let mut missing = Vec::new();
            let mut lost_to_dedupe = Vec::new();
            let mut lost_to_guard = Vec::new();
            for side in sides.as_array().unwrap() {
                let section = side["section"].as_str().unwrap_or("").to_string();
                let ext = extracted.get(&section).cloned().unwrap_or_default();
                let sur = survived.get(&section).cloned().unwrap_or_default();
                let refs = refused.get(&section).cloned().unwrap_or_default();
                for alts in side["must"].as_array().unwrap() {
                    if !has(&ext, alts) {
                        // Before calling it never found, ask whether a guard
                        // refused it — the two want opposite fixes.
                        match refs.iter().find(|(text, _)| has(text, alts)) {
                            Some((_, why)) => {
                                lost_to_guard.push(format!("{section}: {alts} refused — {why}"))
                            }
                            None => missing.push(format!("{section} never yielded {alts}")),
                        }
                    } else if !has(&sur, alts) {
                        // Extraction did its job and the reduce step undid it.
                        lost_to_dedupe.push(format!("{section}: {alts} folded away"));
                    }
                }
            }
            if !missing.is_empty() {
                blocked.push(format!("{tid}: {}", missing.join("; ")));
            } else if !lost_to_guard.is_empty() {
                guarded_away.push(format!("{tid}: {}", lost_to_guard.join("; ")));
            } else if !lost_to_dedupe.is_empty() {
                folded_away.push(format!("{tid}: {}", lost_to_dedupe.join("; ")));
            } else {
                findable.push(tid.clone());
            }
        }
        // The same anchors against the candidates' OWN sentences, which is
        // all the comparison stage ever sees. Not a verdict — the distance
        // between this and `findable` is the paraphrase gap.
        let in_own_words = anchors["anchors"]
            .as_object()
            .unwrap()
            .values()
            .filter(|sides| {
                sides.as_array().unwrap().iter().all(|side| {
                    let sec = side["section"].as_str().unwrap_or("").to_string();
                    let hay = stated.get(&sec).cloned().unwrap_or_default();
                    side["must"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|a| has(&hay, a))
                })
            })
            .count();

        let total = anchors["anchors"].as_object().unwrap().len();
        println!(
            "\n{}  reachable {}/{total}   (extraction missed {}, a guard refused {}, dedupe folded {})",
            path.file_name().unwrap().to_string_lossy(),
            findable.len(),
            blocked.len(),
            guarded_away.len(),
            folded_away.len()
        );
        println!(
            "  of those, {in_own_words}/{total} carry the anchor in a candidate's own sentence; \
             {} reach comparison only as paraphrase",
            findable.len().saturating_sub(in_own_words)
        );
        for b in &blocked {
            println!("  NEVER EXTRACTED  {b}");
        }
        for g in &guarded_away {
            println!("  REFUSED BY GUARD {g}");
        }
        for f in &folded_away {
            println!("  FOLDED BY DEDUPE {f}");
        }
        worst = worst.min(findable.len());

        // Every surviving candidate carries a verbatim quote from its own
        // chunk. This is the invariant `draft` actually promises, checked
        // end to end against the persisted evidence.
        //
        // Since the citation is cut from the chunk at a position the model
        // pointed to, this can no longer fail on a well-formed run — which is
        // the point of checking it here rather than trusting it. What it
        // still catches is the chunk id and the citation disagreeing, which
        // would misattribute a rule to a section it never came from.
        //
        // What stood here before was a keyword scan — a rule mentioning "day"
        // whose passage did not was a failure — and it was a SECOND opinion
        // about fidelity that disagreed with the shipped one (§10.6). It
        // fired on "at all times" rendered as "throughout the day and night":
        // a paraphrase with no number attached, which the measure guard is
        // documented to allow and which the unit tests pin. A bar must not
        // assert a promise the tool never made.
        for k in kept {
            let c = &candidates[k.as_u64().unwrap() as usize];
            let chunk = &chunks[c["chunk"].as_u64().unwrap() as usize];
            let flat = |s: &str| {
                s.split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase()
            };
            let quote = flat(c["quote"].as_str().unwrap_or(""));
            let src = flat(chunk["text"].as_str().unwrap_or(""));
            assert!(
                !quote.is_empty() && src.contains(&quote),
                "a surviving candidate's quote is not in its own passage:\n  {}\n  {}",
                c["quote"],
                chunk["source"]
            );
        }
    }

    let total = anchors["anchors"].as_object().unwrap().len();
    println!("\nworst run: {worst}/{total} tensions were reachable at all");
    // Extraction must not put the tensions bar out of reach before the
    // comparison starts. Derived from the pre-registered recall floor rather
    // than chosen: a ceiling below it makes that floor unreachable by
    // construction, and a run that fails for THAT reason is not a statement
    // about tension detection.
    let need = (KILL_RECALL_FLOOR * total as f64).ceil() as usize;
    assert!(
        worst >= need,
        "extraction left only {worst}/{total} tensions reachable — the recall floor of \
         {KILL_RECALL_FLOOR:.2} needs at least {need}, so a tensions number here would be \
         measuring extraction"
    );
}

#[test]
fn section_keys_parse_out_of_the_documents_own_headings() {
    // Not ignored: the scorer's own instrument, validated before the result
    // it produces (§18.4). A section_key that silently returned None would
    // report every pair as unmappable and every score as zero.
    assert_eq!(
        section_key("Maple House Charter, Article II — Quiet Hours", &Map::new()).as_deref(),
        Some("article:II")
    );
    assert_eq!(
        section_key(
            "Maple House Charter, Article XI — Quiet Study Hours",
            &Map::new()
        )
        .as_deref(),
        Some("article:XI")
    );
    assert_eq!(
        section_key("Decision — 2026-02-10 — Weeknight Quiet Hours", &Map::new()).as_deref(),
        Some("date:2026-02-10")
    );
    assert_eq!(section_key("Just some prose", &Map::new()), None);
}

#[test]
fn every_labeled_pair_in_the_manifest_maps_to_a_heading_in_the_document() {
    // If truth.json names a section the document does not have, every score
    // computed against it is silently wrong. Validate the instrument first.
    let truth = truth();
    let doc = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/maple-house/maple-house.md"),
    )
    .expect("maple-house.md");
    let present: BTreeSet<String> = doc
        .lines()
        .filter(|l| l.starts_with('#'))
        .filter_map(|l| section_key(l.trim_start_matches('#').trim(), &Map::new()))
        .collect();
    assert_eq!(present.len(), 24, "expected 24 sections, found {present:?}");

    for group in ["planted_tensions", "expected_non_tensions"] {
        for p in truth[group].as_array().unwrap() {
            for side in ["a", "b"] {
                let key = truth_key(&p[side]).expect("a keyed side");
                assert!(
                    present.contains(&key),
                    "{group} {} names {key}, which is not a heading in maple-house.md",
                    p["id"]
                );
            }
        }
    }
}

// ── keys ────────────────────────────────────────────────────

#[test]
fn a_charter_article_and_a_dated_decision_still_key_as_they_did() {
    assert_eq!(
        section_key(
            "# Maple House Charter, Article II — Quiet Hours",
            &Map::new()
        )
        .as_deref(),
        Some("article:II")
    );
    assert_eq!(
        section_key(
            "# Decision — 2026-02-10 — Weeknight Quiet Hours",
            &Map::new()
        )
        .as_deref(),
        Some("date:2026-02-10")
    );
}

#[test]
fn an_ordinance_heading_keys_by_ordinance_not_by_its_date() {
    // Load-bearing ordering. Every section of Ordinance 16,064 carries the
    // same adoption date, so keying on the date would collapse sixteen
    // distinct readings onto one key and score them as one pair.
    assert_eq!(
        section_key(
            r#"# Ordinance 16,064, adopted 2021-10-18 — Sec. 42-258(6), Type "F" permit"#,
            &Map::new(),
        )
        .as_deref(),
        Some("ord:16064/42-258(6)")
    );
    assert_eq!(
        section_key(
            r#"# Ordinance 16,127, adopted 2022-05-23 — Sec. 42-258(17), Type "Q" permit"#,
            &Map::new(),
        )
        .as_deref(),
        Some("ord:16127/42-258(17)")
    );
}

#[test]
fn every_key_the_founding_manifest_names_is_a_heading_in_the_corpus() {
    // The instrument the founding corpus is scored with, validated before any
    // number it produces (§18.4). Its manifest keys passages directly rather
    // than by descriptor, so a key that no heading parses to would report the
    // pair as unmappable and the tension as missed — a scorer defect wearing
    // a model defect's clothes.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/founding");
    let manifest: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("truth.json")).expect("truth.json"),
    )
    .expect("truth JSON");
    let instruments = manifest["instruments"].as_object().expect("instruments");
    let corpus = std::fs::read_to_string(root.join("founding.md")).expect("founding.md");
    let headings: BTreeSet<String> = corpus
        .lines()
        .filter(|l| l.starts_with("# "))
        .filter_map(|l| section_key(l.trim_start_matches('#').trim(), instruments))
        .collect();
    assert_eq!(
        headings.len(),
        91,
        "every heading must key, and key uniquely"
    );

    let sides = manifest["planted_tensions"]
        .as_array()
        .unwrap()
        .iter()
        .chain(manifest["expected_non_tensions"].as_array().unwrap())
        .flat_map(|t| [t["a"].clone(), t["b"].clone()])
        .filter_map(|v| truth_key(&v));
    for key in sides {
        assert!(
            headings.contains(&key),
            "the manifest names `{key}`, which no heading in the corpus parses to"
        );
    }
    // And the two levels really do separate the instruments: Article II names
    // a different rule in each document and must not collapse to one key.
    assert_ne!(
        section_key("Articles of Confederation, Article II", instruments),
        section_key("U.S. Constitution, Article II, Section 1", instruments)
    );
    assert_eq!(
        section_key("U.S. Constitution, Amendment XIV, Section 2", instruments).as_deref(),
        Some("constitution:amend.XIV.2")
    );
}

#[test]
fn a_codified_section_and_its_amended_reading_are_different_keys() {
    // The whole corpus turns on this: the same section number under two
    // documents is two readings, and a scorer that cannot tell them apart
    // cannot score an unmarked supersession at all.
    let codified = section_key(
        r#"# Des Moines Municipal Code, Sec. 42-258(6) — Type "F" permit"#,
        &Map::new(),
    );
    let amended = section_key(
        r#"# Ordinance 16,064, adopted 2021-10-18 — Sec. 42-258(6), Type "F" permit"#,
        &Map::new(),
    );
    assert_eq!(codified.as_deref(), Some("sec:42-258(6)"));
    assert_ne!(codified, amended);
}

#[test]
fn the_manifest_and_the_document_agree_on_key_shape() {
    use serde_json::json;
    assert_eq!(
        truth_key(&json!({"section": "42-258(6)"})).as_deref(),
        Some("sec:42-258(6)")
    );
    assert_eq!(
        truth_key(&json!({"ordinance": "16064", "section": "42-258(6)"})).as_deref(),
        Some("ord:16064/42-258(6)")
    );
}

#[test]
fn a_run_that_barely_compared_anything_is_not_a_measurement() {
    // Observed 2026-08-26. A founding run met a daemon shedding load and
    // finished with 102 of 690 passes weighed. Nothing errored, every stage
    // ran, the exit code was zero — so `failed`, `stopped_after` and
    // `checkpoint` were all absent and it read as a complete run. The only
    // contrary signal was a warning printed after the number.
    let thin = json!({
        "tension_pairs": 690,
        "tension_unjudged": vec![""; 588],
    });
    let why = thin_comparison(&thin).expect("refused");
    assert!(why.contains("102 of 690"), "{why}");
    assert!(why.contains("15%"), "names the coverage it got: {why}");

    // One lost pass out of 690 costs a single pair one of its two looks.
    // Discarding a six-hour run for that would be its own waste.
    let whole = json!({
        "tension_pairs": 690,
        "tension_unjudged": vec![""; 1],
    });
    assert_eq!(thin_comparison(&whole), None);

    // The bar bites somewhere between, and not before.
    let at_bar = json!({
        "tension_pairs": 100,
        "tension_unjudged": vec![""; 5],
    });
    assert_eq!(
        thin_comparison(&at_bar),
        None,
        "95% is the bar, not under it"
    );
    let under = json!({
        "tension_pairs": 100,
        "tension_unjudged": vec![""; 6],
    });
    assert!(thin_comparison(&under).is_some(), "94% is under it");

    // A corpus small enough to fit one pass has nothing to be thin about,
    // and a run with no comparison stage is judged by the other three
    // markers, not invented into a failure here.
    assert_eq!(thin_comparison(&json!({"tension_pairs": 0})), None);
    assert_eq!(thin_comparison(&json!({})), None);
}

// ── two-up, retired ─────────────────────────────────────────
//
// `two_up_upper_bound` showed the batched comparison stage each planted pair
// ALONE, as an upper bound on what it could see inside a 24-wide window. The
// judge (judge.rs) now reads every pair alone, so there is no window to bound:
// what the shortlist reaches and what the judge says of it is what the bar
// above scores. Its recorded results stay in fixtures/founding/runs/*/two-up*.
