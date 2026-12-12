// SPDX-License-Identifier: AGPL-3.0-or-later
//! The judge: a program the person names, asked how a rule relates to the
//! rules near it. canon decides which pairs to ask about and what to show
//! (`similar::relate`); the judge only answers, and never writes an act.
//!
//! The wire, so any language can answer: canon runs the command once per
//! check, writes `{"pairs": [{"new_id", "new", "old_id", "old", "area"}]}` to
//! its stdin and reads JSON lines `{"new_id", "old_id", "relation", "p"}` from
//! its stdout, each as its pair is done. A nonzero exit, a silence longer
//! than [`model::READ_TIMEOUT_SECS`], or a line that does not parse makes the
//! pairs left without an answer could-not-judge, reported, never a pass. `contrib/judge-decision` speaks it for any
//! decision model.

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Write as _};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use canon_core::{ActId, Canon};
use serde::de::DeserializeOwned;

use crate::cmds::or_fail;
use crate::config::{Config, Key};
use crate::model;
use crate::similar::{self, Answered, JudgeError, Pair, Report, Rule};

/// What is printed instead of a verdict when nobody can answer. Never "no
/// conflicts": that is said only when a judge did answer.
pub const UNSET: &str = "not checked: no judge configured (canon config set judge \"<command>\")";

/// Why a shortlist is by words alone, said every time it is.
const UNMEANT: &str = "no embed command configured (canon config set embed \"<command>\")";

/// The command configured for `key`, its environment variable first.
fn configured(dir: &Path, key: Key) -> Option<String> {
    let cfg = Config::load(dir).ok()?;
    cfg.get(key)
        .filter(|c| !c.trim().is_empty())
        .map(str::to_string)
}

/// Run `who`'s `command` once over `input` and parse its stdout lines as they
/// come, counting them against `m` as `what`; and why it stopped short, if it
/// did. The command is split on whitespace and run directly, no shell, as
/// `$PAGER` is in review.rs. It may take as long as it likes while it keeps
/// answering: only `silence` without a line stops it.
fn call<T: DeserializeOwned>(
    (who, what): (&str, &str),
    command: &str,
    input: serde_json::Value,
    m: usize,
    silence: Duration,
) -> (Vec<T>, Option<JudgeError>) {
    let input = input.to_string();
    let fail = |e: String| Some(JudgeError(format!("{who} `{command}` {e}")));
    let mut words = command.split_whitespace();
    let spawned = Command::new(words.next().unwrap_or_default())
        .args(words)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn();
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => return (Vec::new(), fail(format!("did not start: {e}"))),
    };
    // Written and read on their own threads, so a command that answers before
    // it has read everything cannot deadlock against canon.
    let mut stdin = child.stdin.take();
    std::thread::spawn(move || stdin.as_mut().map(|s| s.write_all(input.as_bytes())));
    let (tx, lines) = std::sync::mpsc::channel();
    let stdout = child.stdout.take();
    std::thread::spawn(move || {
        let lines = stdout.into_iter().flat_map(|o| BufReader::new(o).lines());
        lines.map_while(Result::ok).try_for_each(|l| tx.send(l))
    });
    let mut got = Vec::new();
    let mut quiet = Quiet::new(Instant::now(), silence);
    crate::term::progress(&format!("0 of {m} {what}…"));
    loop {
        match lines.recv_timeout(Duration::from_secs(1)) {
            Ok(line) => {
                got.extend(serde_json::from_str::<T>(&line).ok());
                // At most a line a second, so a log of a long sweep stays readable.
                if quiet.since(Instant::now()) >= 1 || got.len() == m {
                    crate::term::progress(&format!("{} of {m} {what}…", got.len()));
                }
                quiet.heard(Instant::now());
            }
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {
                let now = Instant::now();
                let (secs, n) = (quiet.since(now), got.len());
                if quiet.over(now) {
                    let _ = child.kill();
                    return (got, fail(format!("went silent for {secs}s")));
                }
                // A line every five seconds of quiet, so a wait is seen.
                if secs > 0 && secs.is_multiple_of(5) {
                    crate::term::progress(&format!("{n} of {m} {what}, {secs}s since the last…"));
                }
            }
        }
    }
    match child.wait() {
        Ok(status) if status.success() => (got, None),
        Ok(status) => (got, fail(format!("exited with {status}"))),
        Err(e) => (got, fail(format!("could not be waited on: {e}"))),
    }
}

/// Ask the judge once about `pairs`.
pub fn ask(command: &str, pairs: &[Pair], silence: Duration) -> Answered {
    let input = serde_json::json!({ "pairs": pairs });
    call(
        ("the judge", "pairs judged"),
        command,
        input,
        pairs.len(),
        silence,
    )
}

/// Unit vectors for `rules`, in their order, from the embed command: one
/// `{"id", "vector"}` line per `{"id", "text"}` it was given, or why not.
pub fn embed(command: &str, rules: &[Rule], silence: Duration) -> Result<Vec<Vec<f32>>, String> {
    #[derive(serde::Deserialize)]
    struct Line {
        id: String,
        vector: Vec<f32>,
    }
    let texts: Vec<_> = (rules.iter())
        .map(|r| serde_json::json!({ "id": r.id, "text": r.text }))
        .collect();
    let input = serde_json::json!({ "texts": texts });
    let who = ("the embed command", "texts embedded");
    let (lines, stopped): (Vec<Line>, _) = call(who, command, input, rules.len(), silence);
    let mut got: BTreeMap<_, _> = lines.into_iter().map(|l| (l.id, l.vector)).collect();
    let why = |id: &str| {
        stopped
            .clone()
            .map_or(format!("no vector for {id}"), |e| e.0)
    };
    (rules.iter())
        .map(|r| got.remove(r.id).map(similar::unit).ok_or_else(|| why(r.id)))
        .collect()
}

/// How long the judge has been quiet, against the longest silence allowed.
/// Pure over the instants it is given, so the reset is tested without a clock.
struct Quiet {
    last: Instant,
    limit: Duration,
}

impl Quiet {
    fn new(start: Instant, limit: Duration) -> Self {
        Self { last: start, limit }
    }

    /// A line arrived: the silence starts again.
    fn heard(&mut self, now: Instant) {
        self.last = now;
    }

    fn since(&self, now: Instant) -> u64 {
        now.saturating_duration_since(self.last).as_secs()
    }

    fn over(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.last) >= self.limit
    }
}

/// What the judge said, for a person: each flag with the ways out, then what
/// could not be judged. Empty when there is nothing to say.
pub fn render(report: &Report) -> String {
    let mut out = String::new();
    for f in &report.flags {
        let (new, old) = (f.new.id, f.old.id);
        out.push_str(&format!(
            "{}\n    {new} {} it (p {:.2})\n    amend it:    canon amend {old} \"<text>\" -m \"<why>\"\n    \
             carry both:  canon accept {new} {old} -m \"<what this protects>\"\n    \
             not so:      canon dismiss {new} {old}\n",
            crate::wrap::hang(&format!("  {old}  "), f.old.text),
            f.relation.gloss(),
            f.p,
        ));
    }
    if report.settled > 0 {
        let n = report.settled;
        out.push_str(&format!(
            "  {n} near pair(s) already ruled on, not asked again\n"
        ));
    }
    for (new, old, why) in &report.unjudged {
        let (new, old) = (new.id, old.id);
        out.push_str(&format!("  could not judge {new} against {old}: {why}\n"));
    }
    out
}

/// Judge every rule in `news` against its shortlist among `rules`, in one
/// spawn of the judge configured in `dir`, by words and, when an embed
/// command is configured too, by meaning; and say how far it got. `None`
/// when no judge is configured.
pub fn sweep<'a>(
    dir: &Path,
    rules: &[Rule<'a>],
    news: &[Rule<'a>],
    k: usize,
    skip: &[&str],
    settled: impl Fn(&str, &str) -> bool,
) -> Option<Report<'a>> {
    let judge = configured(dir, Key::Judge)?;
    let silence = Duration::from_secs(model::READ_TIMEOUT_SECS);
    let meaning = match configured(dir, Key::Embed) {
        Some(command) => embed(&command, rules, silence),
        None => Err(UNMEANT.to_string()),
    };
    if let Err(why) = &meaning {
        eprintln!("meaning not used: {why}");
    }
    let meaning = meaning.as_deref().ok();
    let report = similar::relate(rules, news, k, skip, settled, meaning, |p| {
        ask(&judge, p, silence)
    });
    let (asked, flags) = (report.asked.len(), report.flags.len());
    let unjudged = report.unjudged.len();
    crate::term::done(&match asked {
        0 => "checked: no near rule to ask the judge about".to_string(),
        n => format!(
            "judged {} of {n} near pair(s): {flags} flagged",
            n - unjudged
        ),
    });
    Some(report)
}

/// Whether two commitments of `canon` were already ruled on.
fn settled_in(canon: &Canon) -> impl Fn(&str, &str) -> bool + '_ {
    |a, b| canon.is_settled(&ActId::from_raw(a), &ActId::from_raw(b))
}

/// After `add` or `amend` wrote `id`: what canon already says about it, on
/// stderr so stdout stays the write's. `skip` is the rule an amend replaces.
pub fn after_write(dir: &Path, id: &ActId, skip: &[&str]) {
    let Ok(canon) = crate::store::read(dir).map(|l| l.derive_at(crate::store::now())) else {
        return;
    };
    let rules = similar::rules(&canon);
    let Some(new) = rules.iter().find(|r| r.id == id.as_str()) else {
        return;
    };
    match sweep(
        dir,
        &rules,
        &[*new],
        similar::K_ADD,
        skip,
        settled_in(&canon),
    ) {
        Some(report) => eprint!("{}", render(&report)),
        None => eprintln!("{UNSET}"),
    }
}

/// Judge the live rules of `canon` among `ids` (all of them when `None`)
/// against their shortlists, for `conflicts` and the end of `draft`. Exit 3
/// when any pair could not be judged, so a partial answer never reads whole.
pub fn check(dir: &Path, canon: &Canon, ids: Option<&[&ActId]>, json: bool) -> i32 {
    let rules = similar::rules(canon);
    let news: Vec<Rule> = rules
        .iter()
        .filter(|r| r.status == "live")
        .filter(|r| ids.is_none_or(|ids| ids.iter().any(|i| i.as_str() == r.id)))
        .copied()
        .collect();
    let Some(report) = sweep(dir, &rules, &news, similar::K_SWEEP, &[], settled_in(canon)) else {
        eprintln!("{UNSET}");
        return 3;
    };
    if json {
        let rows: Vec<_> = (report.flags.iter())
            .map(|f| serde_json::json!({ "a": f.new.id, "b": f.old.id, "relation": f.relation, "p": f.p }))
            .collect();
        crate::cmds::print_json(&rows);
        eprint!("{}", render(&report));
    } else {
        print!("{}", render(&report));
    }
    if report.unjudged.is_empty() {
        0
    } else {
        3
    }
}

/// `canon conflicts`: every live rule against its shortlist.
pub fn conflicts(args: &[String]) -> i32 {
    let (dir, _, canon) = or_fail!(crate::cmds::load());
    check(&dir, &canon, None, crate::cmds::has(args, "--json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_starts_the_silence_again() {
        // Lines every 2 s for 10 s against a 3 s limit: never over while they
        // come, over once 3 s pass without one. Instants, not a clock.
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let mut quiet = Quiet::new(t0, Duration::from_secs(3));
        for s in [2, 4, 6, 8, 10] {
            assert!(!quiet.over(at(s)), "over at {s}s with a line 2 s before");
            quiet.heard(at(s));
        }
        assert!(!quiet.over(at(12)));
        assert!(quiet.over(at(13)));
        assert_eq!(quiet.since(at(13)), 3);
    }

    #[test]
    fn a_judge_that_goes_silent_is_stopped() {
        // `silent` answers at most once and then sleeps a minute, so any limit
        // proves it is stopped; zero means the first quiet tick stops it.
        let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/judge/fake-judge");
        let olds = ["a", "b", "c", "d"];
        let pairs: Vec<Pair> = (olds.iter())
            .map(|old| Pair {
                new_id: "n",
                new: "N",
                old_id: old,
                old,
                area: None,
            })
            .collect();
        let command = format!("python3 {} silent", fake.display());
        let (got, stopped) = ask(&command, &pairs, Duration::ZERO);
        let why = stopped.expect("a silent judge is stopped").0;
        assert!(why.contains("went silent"), "{why}");
        assert!(got.len() <= 1, "{got:?}");
    }
}
