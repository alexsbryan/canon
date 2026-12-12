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

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use canon_core::{ActId, Canon};

use crate::cmds::or_fail;
use crate::config::Config;
use crate::model;
use crate::similar::{self, Answer, Answered, JudgeError, Pair, Report, Rule};

/// What is printed instead of a verdict when nobody can answer. Never "no
/// conflicts": that is said only when a judge did answer.
pub const UNSET: &str = "not checked: no judge configured (canon config set judge \"<command>\")";

/// The configured command, `CANON_JUDGE` first.
pub fn configured(dir: &Path) -> Option<String> {
    Config::load(dir)
        .ok()?
        .judge
        .filter(|j| !j.trim().is_empty())
}

/// Run the judge once over `pairs`. The command is split on whitespace and
/// run directly, no shell, as `$PAGER` is in review.rs. It may take as long as
/// it likes while it keeps answering: only `silence` without a line stops it.
pub fn ask(command: &str, pairs: &[Pair], silence: Duration) -> Answered {
    let fail = |e: String| Some(JudgeError(format!("the judge `{command}` {e}")));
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
    let input = serde_json::json!({ "pairs": pairs }).to_string();
    // Written and read on their own threads, so a judge that answers before
    // it has read everything cannot deadlock against canon.
    let mut stdin = child.stdin.take();
    std::thread::spawn(move || stdin.as_mut().map(|s| s.write_all(input.as_bytes())));
    let (tx, lines) = std::sync::mpsc::channel();
    let stdout = child.stdout.take();
    std::thread::spawn(move || {
        let lines = stdout.into_iter().flat_map(|o| BufReader::new(o).lines());
        lines.map_while(Result::ok).try_for_each(|l| tx.send(l))
    });
    let (mut got, m) = (Vec::new(), pairs.len());
    let mut heard = Instant::now();
    crate::term::progress(&format!("0 of {m} pairs judged…"));
    loop {
        match lines.recv_timeout(Duration::from_secs(1)) {
            Ok(line) => {
                got.extend(serde_json::from_str::<Answer>(&line).ok());
                // At most a line a second, so a log of a long sweep stays readable.
                if heard.elapsed().as_secs() >= 1 || got.len() == m {
                    crate::term::progress(&format!("{} of {m} pairs judged…", got.len()));
                }
                heard = Instant::now();
            }
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {
                let quiet = heard.elapsed().as_secs();
                if quiet >= silence.as_secs() {
                    let _ = child.kill();
                    return (got, fail(format!("went silent for {quiet}s")));
                }
                // A line every five seconds of quiet, so a wait is seen.
                if quiet > 0 && quiet.is_multiple_of(5) {
                    let n = got.len();
                    crate::term::progress(&format!(
                        "{n} of {m} pairs judged, {quiet}s since the last…"
                    ));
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
/// spawn of `command`, and say how far it got.
pub fn sweep<'a>(
    rules: &[Rule<'a>],
    news: &[Rule<'a>],
    k: usize,
    skip: &[&str],
    settled: impl Fn(&str, &str) -> bool,
    command: &str,
) -> Report<'a> {
    let silence = Duration::from_secs(model::READ_TIMEOUT_SECS);
    let report = similar::relate(rules, news, k, skip, settled, |p| ask(command, p, silence));
    let (asked, flags) = (report.asked.len(), report.flags.len());
    let unjudged = report.unjudged.len();
    crate::term::done(&match asked {
        0 => "checked: no near rule to ask the judge about".to_string(),
        n => format!(
            "judged {} of {n} near pair(s): {flags} flagged",
            n - unjudged
        ),
    });
    report
}

/// Whether two commitments of `canon` were already ruled on.
fn settled_in(canon: &Canon) -> impl Fn(&str, &str) -> bool + '_ {
    |a, b| canon.is_settled(&ActId::from_raw(a), &ActId::from_raw(b))
}

/// After `add` or `amend` wrote `id`: what canon already says about it, on
/// stderr so stdout stays the write's. `skip` is the rule an amend replaces.
pub fn after_write(dir: &Path, id: &ActId, skip: &[&str]) {
    let Some(command) = configured(dir) else {
        return eprintln!("{UNSET}");
    };
    let Ok(canon) = crate::store::read(dir).map(|l| l.derive_at(crate::store::now())) else {
        return;
    };
    let rules = similar::rules(&canon);
    let Some(new) = rules.iter().find(|r| r.id == id.as_str()) else {
        return;
    };
    let report = sweep(
        &rules,
        &[*new],
        similar::K_ADD,
        skip,
        settled_in(&canon),
        &command,
    );
    eprint!("{}", render(&report));
}

/// Judge the live rules of `canon` among `ids` (all of them when `None`)
/// against their shortlists, for `conflicts` and the end of `draft`. Exit 3
/// when any pair could not be judged, so a partial answer never reads whole.
pub fn check(dir: &Path, canon: &Canon, ids: Option<&[&ActId]>, json: bool) -> i32 {
    let Some(command) = configured(dir) else {
        eprintln!("{UNSET}");
        return 3;
    };
    let rules = similar::rules(canon);
    let news: Vec<Rule> = rules
        .iter()
        .filter(|r| r.status == "live")
        .filter(|r| ids.is_none_or(|ids| ids.iter().any(|i| i.as_str() == r.id)))
        .copied()
        .collect();
    let report = sweep(
        &rules,
        &news,
        similar::K_SWEEP,
        &[],
        settled_in(canon),
        &command,
    );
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

    /// fixtures/judge/fake-judge in `mode`, over four pairs, with a three-second
    /// silence limit: wide of the 1.2 s between `slow`'s lines, under load too.
    fn asked(mode: &str) -> Answered {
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
        ask(
            &format!("python3 {} {mode}", fake.display()),
            &pairs,
            Duration::from_secs(3),
        )
    }

    #[test]
    fn a_judge_that_keeps_answering_may_take_longer_than_the_silence_limit() {
        // Four lines 1.2 s apart: 3.6 s in all, past the 3 s silence limit.
        let (got, stopped) = asked("slow");
        assert_eq!(stopped, None);
        assert_eq!(got.len(), 4, "{got:?}");
    }

    #[test]
    fn a_judge_that_goes_silent_is_stopped_and_keeps_what_it_said() {
        let (got, stopped) = asked("silent");
        assert_eq!(got.len(), 1, "{got:?}");
        let why = stopped.expect("a silence stops it").0;
        assert!(why.contains("went silent"), "{why}");
    }
}
