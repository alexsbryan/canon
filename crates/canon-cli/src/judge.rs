// SPDX-License-Identifier: AGPL-3.0-or-later
//! The judge: a program the person names, asked how a rule relates to the
//! rules near it. canon decides which pairs to ask about and what to show
//! (`similar::relate`); the judge only answers, and never writes an act.
//!
//! The wire, so any language can answer: canon runs the command once, writes
//! `{"new": "...", "candidates": [{"id", "text", "area"}]}` to its stdin and
//! reads JSON lines `{"id", "relation", "p"}` from its stdout. A nonzero exit,
//! no answer within [`model::READ_TIMEOUT_SECS`], or a line that does not
//! parse makes the pairs it covers could-not-judge, reported, never a pass.
//! `contrib/judge-decision` speaks it for any decision model.

use std::io::{Read as _, Write as _};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use canon_core::{ActId, Canon, Commitment};

use crate::cmds::or_fail;
use crate::config::Config;
use crate::model;
use crate::similar::{self, Answer, JudgeError, Pair, Report};

/// What is printed instead of a verdict when nobody can answer. Never "no
/// conflicts": that is said only when a judge did answer.
const UNSET: &str = "not checked: no judge configured (canon config set judge \"<command>\")";

/// The configured command, `CANON_JUDGE` first.
pub fn configured(dir: &Path) -> Option<String> {
    Config::load(dir)
        .ok()?
        .judge
        .filter(|j| !j.trim().is_empty())
}

/// Run the judge once over `pairs`. The command is split on whitespace and
/// run directly, no shell, as `$PAGER` is in review.rs.
pub fn ask(command: &str, new: &str, pairs: &[Pair]) -> Result<Vec<Answer>, JudgeError> {
    let fail = |e: String| JudgeError(format!("the judge `{command}` {e}"));
    let mut words = command.split_whitespace();
    let mut child = Command::new(words.next().unwrap_or_default())
        .args(words)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| fail(format!("did not start: {e}")))?;
    let input = serde_json::json!({ "new": new, "candidates": pairs }).to_string();
    // Written and read on their own threads, so a judge that answers before
    // it has read everything cannot deadlock against canon.
    let mut stdin = child.stdin.take();
    std::thread::spawn(move || stdin.as_mut().map(|s| s.write_all(input.as_bytes())));
    let mut stdout = child.stdout.take();
    let read = std::thread::spawn(move || {
        let mut s = String::new();
        stdout.as_mut().map(|o| o.read_to_string(&mut s));
        s
    });
    let start = Instant::now();
    let mut shown = 0;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(e) => return Err(fail(format!("could not be waited on: {e}"))),
        }
        let waited = start.elapsed().as_secs();
        if waited >= model::READ_TIMEOUT_SECS {
            let _ = child.kill();
            return Err(fail(format!("gave no answer in {waited}s")));
        }
        // A line every five seconds, so a slow judge is seen to be waited on.
        if waited >= shown + 5 {
            shown = waited;
            crate::term::progress(&format!("still waiting on the judge ({waited}s)…"));
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if !status.success() {
        return Err(fail(format!("exited with {status}")));
    }
    let out = read.join().unwrap_or_default();
    Ok(out
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect())
}

/// What the judge said about `new`, for a person: each flag with the ways
/// out, then what could not be judged. Empty when there is nothing to say.
pub fn render(new: &ActId, report: &Report) -> String {
    let mut out = String::new();
    for f in &report.flags {
        let old = f.old.id();
        out.push_str(&format!(
            "{}\n    {new} {} (p {:.2})\n    amend it:    canon amend {old} \"<text>\" -m \"<why>\"\n    \
             carry both:  canon accept {new} {old} -m \"<what this protects>\"\n    \
             not so:      canon dismiss {new} {old}\n",
            crate::wrap::hang(&format!("  {old}  "), f.old.text()),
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
    for (old, why) in &report.unjudged {
        out.push_str(&format!(
            "  could not judge {new} against {}: {why}\n",
            old.id()
        ));
    }
    out
}

/// After `add` or `amend` wrote `id`: what canon already says about it, on
/// stderr so stdout stays the write's. `skip` is the rule an amend replaces.
pub fn after_write(dir: &Path, id: &ActId, skip: &[&ActId]) {
    let Some(command) = configured(dir) else {
        return eprintln!("{UNSET}");
    };
    let Ok(canon) = crate::store::read(dir).map(|l| l.derive_at(crate::store::now())) else {
        return;
    };
    let Some(new) = canon.get(id) else { return };
    let report = similar::relate(&canon, new, skip, |pairs| {
        crate::term::progress(&format!(
            "asking the judge about {} near rule(s)…",
            pairs.len()
        ));
        ask(&command, new.text(), pairs)
    });
    let judged = report.asked.len() - report.unjudged.len();
    crate::term::done(&match (report.asked.len(), report.flags.len()) {
        (0, _) => "checked: no near rule to ask the judge about".to_string(),
        (n, 0) => format!("checked against {n} near rule(s): {judged} judged, none flagged"),
        (n, f) => {
            format!("checked against {n} near rule(s): canon already says {f} thing(s) about this")
        }
    });
    eprint!("{}", render(id, &report));
}

/// Judge every rule in `rules` against its shortlist, each pair once, asked
/// of the later rule as at its `add`: the flags as `(new, flag)`, the rendered
/// text, and whether any pair went unjudged.
pub fn sweep<'a>(
    canon: &'a Canon,
    rules: &[&'a Commitment],
    command: &str,
) -> (Vec<(&'a ActId, similar::Flag<'a>)>, String, bool) {
    let (mut flags, mut text, mut asked, mut unjudged) = (Vec::new(), String::new(), 0, false);
    for (i, new) in rules.iter().enumerate() {
        crate::term::progress(&format!("judging {}/{}…", i + 1, rules.len()));
        let later: Vec<&ActId> = rules[i + 1..].iter().map(|c| c.id()).collect();
        let report = similar::relate(canon, new, &later, |p| ask(command, new.text(), p));
        asked += report.asked.len();
        unjudged |= !report.unjudged.is_empty();
        text.push_str(&render(new.id(), &report));
        flags.extend(report.flags.into_iter().map(|f| (new.id(), f)));
    }
    crate::term::done(&format!(
        "judged {} rule(s) over {asked} pair(s): {} flagged",
        rules.len(),
        flags.len()
    ));
    (flags, text, unjudged)
}

/// `canon conflicts`: every live rule against its shortlist. Exit 3 when any
/// pair could not be judged, so a partial answer never reads as a whole one.
pub fn conflicts(args: &[String]) -> i32 {
    let (dir, _, canon) = or_fail!(crate::cmds::load());
    let live: Vec<&Commitment> = canon.active().collect();
    let json = crate::cmds::has(args, "--json");
    let Some(command) = configured(&dir) else {
        eprintln!("{UNSET}");
        return 3;
    };
    let (flags, text, unjudged) = sweep(&canon, &live, &command);
    if json {
        let rows: Vec<_> = flags
            .iter()
            .map(|(a, f)| serde_json::json!({ "a": a, "b": f.old.id(), "relation": f.relation, "p": f.p }))
            .collect();
        crate::cmds::print_json(&rows);
        eprint!("{text}");
    } else {
        print!("{text}");
    }
    if unjudged {
        3
    } else {
        0
    }
}
