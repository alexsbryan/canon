// SPDX-License-Identifier: AGPL-3.0-or-later
//! What canon already says about a new rule: one ranking by shared content
//! words, read two ways.
//!
//! **The duplicate warning** is the top match above a conservative bar. The
//! group's two guest rules were the same decision written twice, one approval
//! short each, and nothing said so. `add` must warn with no model, so this is
//! a deterministic floor: content words, a trailing `s`, and containment —
//! three shared words and four-fifths of the shorter text, because a false
//! warning costs a line and a missed one costs a duplicate rule.
//!
//! **The shortlist** is the top [`K`] of the same ranking, kept to the new
//! rule's area and the areas above it, and [`relate`] asks a judge about all
//! of them at once. The judge is a program the person names (`judge.rs`);
//! what comes back is a proposal, never an act. A pair is ruled on only by a
//! person's `accept`, `dismiss` or `amend`, and a ruled pair is never asked
//! about again ([`Canon::is_settled`]).

use std::collections::BTreeSet;

use canon_core::{ActId, Canon, Commitment, Status};
use serde::{Deserialize, Serialize};

/// How many nearby rules one rule is judged against. Replaying svrngs's 19
/// supersedes, the replaced rule was in this top 5 19 times of 19
/// (svrn-docs canon-conflict-check/README.md).
pub const K: usize = 5;

/// The least probability a judge's answer needs before it is shown. Even odds:
/// below it the judge itself thinks it more likely wrong than right.
pub const THRESHOLD: f64 = 0.5;

/// One live or proposed rule, and how many content words it shares.
pub struct Near<'a> {
    pub rule: &'a Commitment,
    /// `live` or `proposed`.
    pub status: &'static str,
    shared: usize,
    /// Whether it clears the duplicate bar.
    same: bool,
}

/// Every live or proposed rule sharing a content word, most shared first; a
/// tie keeps the canon's order.
fn ranked<'a>(canon: &'a Canon, text: &str) -> Vec<Near<'a>> {
    let new = content(text);
    let mut out: Vec<Near<'a>> = Vec::new();
    for rule in canon.commitments() {
        let status = match rule.status() {
            Status::Active => "live",
            Status::Proposed { .. } => "proposed",
            _ => continue,
        };
        let old = content(rule.text());
        let shared = new.intersection(&old).count();
        if shared == 0 {
            continue;
        }
        let smaller = new.len().min(old.len());
        let same = smaller >= 3 && shared >= 3 && shared * 5 >= smaller * 4;
        out.push(Near {
            rule,
            status,
            shared,
            same,
        });
    }
    out.sort_by_key(|n| std::cmp::Reverse(n.shared));
    out
}

/// The closest live or proposed commitment, when the new text contains most
/// of it (or it contains most of the new text).
pub fn nearest<'a>(canon: &'a Canon, text: &str) -> Option<Near<'a>> {
    ranked(canon, text).into_iter().find(|n| n.same)
}

/// How a new rule bears on an old one: the judge's answer, parsed. A label
/// outside this set is could-not-judge for its pair, never a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Relation {
    Changes,
    Conflicts,
    Repeats,
    Unrelated,
}

impl Relation {
    /// What the new rule does to the old one, in words.
    pub fn gloss(self) -> &'static str {
        match self {
            Relation::Changes => "changes it",
            Relation::Conflicts => "conflicts with it",
            Relation::Repeats => "repeats it",
            Relation::Unrelated => "is unrelated to it",
        }
    }
}

/// One rule the judge is asked about, as it goes to the judge.
#[derive(Debug, Serialize)]
pub struct Pair<'a> {
    pub id: &'a str,
    pub text: &'a str,
    pub area: Option<&'a str>,
}

/// One line of the judge's answer, before it is parsed.
#[derive(Debug, Clone, Deserialize)]
pub struct Answer {
    pub id: String,
    pub relation: String,
    pub p: f64,
}

/// Why the judge gave no answer at all: every pair it was asked is
/// could-not-judge, with this as the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgeError(pub String);

/// An old rule the judge says the new one bears on, at or above [`THRESHOLD`].
pub struct Flag<'a> {
    pub old: &'a Commitment,
    pub relation: Relation,
    pub p: f64,
}

/// What the judge said about one new rule's shortlist.
#[derive(Default)]
pub struct Report<'a> {
    /// The shortlist, every rule the judge was asked about.
    pub asked: Vec<&'a Commitment>,
    pub flags: Vec<Flag<'a>>,
    /// Rules on the shortlist the judge gave no usable answer for, and why.
    pub unjudged: Vec<(&'a Commitment, String)>,
    /// Near rules left off because the pair was already ruled on.
    pub settled: usize,
}

/// Ask `judge` once how `new` relates to its shortlist, leaving out the rules
/// in `skip` (the one an amend replaces, or the later rules of a sweep).
pub fn relate<'a>(
    canon: &'a Canon,
    new: &Commitment,
    skip: &[&ActId],
    judge: impl FnOnce(&[Pair]) -> Result<Vec<Answer>, JudgeError>,
) -> Report<'a> {
    let area = canon.scope_of(new.id());
    let mut report = Report::default();
    for near in ranked(canon, new.text()) {
        let id = near.rule.id();
        // Its own area or one above it; a rule with no area sits above all.
        let above = canon
            .scope_of(id)
            .is_none_or(|a| area.is_some_and(|x| a.covers(x)));
        if id == new.id() || skip.contains(&id) || !above {
            continue;
        }
        if canon.is_settled(new.id(), id) {
            report.settled += 1;
            continue;
        }
        report.asked.push(near.rule);
        if report.asked.len() == K {
            break;
        }
    }
    if report.asked.is_empty() {
        return report;
    }
    let pairs: Vec<Pair> = report
        .asked
        .iter()
        .map(|c| Pair {
            id: c.id().as_str(),
            text: c.text(),
            area: canon.scope_of(c.id()).map(|a| a.as_str()),
        })
        .collect();
    let answers = judge(&pairs);
    for old in report.asked.clone() {
        match answers
            .as_ref()
            .map_err(|e| e.0.clone())
            .and_then(|all| verdict(all, old.id()))
        {
            Err(why) => report.unjudged.push((old, why)),
            Ok((relation, p)) if relation != Relation::Unrelated && p >= THRESHOLD => {
                report.flags.push(Flag { old, relation, p });
            }
            Ok(_) => {}
        }
    }
    report
}

/// The judge's answer for one rule, parsed, or why there is none.
fn verdict(all: &[Answer], id: &ActId) -> Result<(Relation, f64), String> {
    let a = all
        .iter()
        .find(|a| a.id == id.as_str())
        .ok_or("the judge gave no answer for it")?;
    let relation = serde_json::from_value(a.relation.clone().into()).map_err(|_| {
        format!(
            "the judge answered `{}`, not changes, conflicts, repeats or unrelated",
            a.relation
        )
    })?;
    if !(0.0..=1.0).contains(&a.p) {
        return Err(format!("the judge gave p = {}, not a probability", a.p));
    }
    Ok((relation, a.p))
}

/// The words a rule is about: lowercased, a trailing `s` dropped, and the
/// words that only hold a sentence together removed. `guests`/`guest` and
/// `stays`/`stay` are one word here; `no` and `not` are not, because they
/// turn a duplicate into its opposite.
fn content(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let w = w.to_lowercase();
            if w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") {
                w[..w.len() - 1].to_string()
            } else {
                w
            }
        })
        .filter(|w| !STOP.contains(&w.as_str()))
        .collect()
}

const STOP: &[&str] = &[
    "a", "an", "the", "and", "or", "but", "if", "then", "than", "that", "this", "these", "those",
    "is", "are", "was", "were", "be", "been", "being", "of", "to", "in", "on", "at", "by", "for",
    "with", "from", "as", "it", "its", "we", "us", "our", "you", "your", "they", "them", "their",
    "he", "she", "his", "her", "i", "my", "me", "do", "does", "did", "done", "have", "has", "had",
    "can", "could", "may", "might", "must", "shall", "should", "will", "would", "about", "after",
    "before", "over", "under", "between", "into", "out", "up", "down", "off", "again", "once",
    "here", "there", "when", "where", "why", "how", "all", "any", "both", "each", "few", "more",
    "other", "some", "such", "only", "own", "same", "so", "too", "very", "just",
];

#[cfg(test)]
mod tests {
    use super::*;
    use canon_core::{Act, ActKind, Log, Scope};

    fn assert(text: &str, at: i64) -> Act {
        let kind = ActKind::Assert {
            text: text.into(),
            from: None,
            source: None,
        };
        Act::new(kind, at, "human:alex")
    }

    fn scoped(act: &Act, area: &str, at: i64) -> Act {
        let kind = ActKind::Scoped {
            commitment: act.id.clone(),
            scope: Scope::new(area).unwrap(),
        };
        Act::new(kind, at, "human:alex")
    }

    /// Three guest rules near each other, and the new one last.
    fn guests() -> Vec<Act> {
        vec![
            assert("Guests stay at most three nights.", 100),
            assert("Guests sign the book when they arrive.", 101),
            assert("Guests leave the spare room as they found it.", 102),
            assert("Guests stay at most two nights in winter.", 103),
        ]
    }

    fn answer(id: &str, relation: &str, p: f64) -> Answer {
        let (id, relation) = (id.into(), relation.into());
        Answer { id, relation, p }
    }

    /// Asked, flagged, unjudged, and how many were settled.
    type Seen = (Vec<String>, Vec<(String, Relation)>, Vec<String>, usize);

    /// Run `relate` for the last act, recording which ids the judge was asked.
    fn run(
        acts: Vec<Act>,
        new: &ActId,
        judge: impl Fn(&[Pair]) -> Result<Vec<Answer>, JudgeError>,
    ) -> Seen {
        let canon = Log::from_acts(acts).derive();
        let mut asked = Vec::new();
        let report = relate(&canon, canon.get(new).unwrap(), &[], |pairs| {
            asked = pairs.iter().map(|p| p.id.to_string()).collect();
            judge(pairs)
        });
        let flags = report.flags.iter();
        let flags = flags
            .map(|f| (f.old.id().to_string(), f.relation))
            .collect();
        let unjudged = report.unjudged.iter().map(|(c, _)| c.id().to_string());
        (asked, flags, unjudged.collect(), report.settled)
    }

    #[test]
    fn the_judge_is_asked_once_about_the_shortlist_and_its_flags_come_back() {
        let acts = guests();
        let (first, new) = (acts[0].id.clone(), acts[3].id.clone());
        let (asked, flags, unjudged, _) = run(acts, &new, |pairs| {
            Ok(pairs
                .iter()
                .map(|p| match p.id == first.as_str() {
                    true => answer(p.id, "changes", 0.9),
                    false => answer(p.id, "unrelated", 0.8),
                })
                .collect())
        });
        assert_eq!(asked.len(), 3, "{asked:?}");
        assert_eq!(flags, vec![(first.to_string(), Relation::Changes)]);
        assert!(unjudged.is_empty());
    }

    #[test]
    fn a_pair_already_ruled_on_is_never_asked_about_again() {
        let mut acts = guests();
        let (first, new) = (acts[0].id.clone(), acts[3].id.clone());
        let kind = ActKind::Dismiss {
            a: new.clone(),
            b: first.clone(),
            rationale: String::new(),
        };
        acts.push(Act::new(kind, 200, "human:alex"));
        let (asked, flags, _, settled) = run(acts, &new, |pairs| {
            Ok(pairs.iter().map(|p| answer(p.id, "changes", 0.9)).collect())
        });
        assert!(!asked.contains(&first.to_string()), "{asked:?}");
        assert!(flags.iter().all(|(id, _)| *id != first.as_str()));
        assert_eq!(settled, 1);
    }

    #[test]
    fn an_answer_below_the_threshold_is_not_shown() {
        let acts = guests();
        let new = acts[3].id.clone();
        let (_, flags, unjudged, _) = run(acts, &new, |pairs| {
            Ok(pairs
                .iter()
                .map(|p| answer(p.id, "conflicts", THRESHOLD - 0.01))
                .collect())
        });
        assert!(flags.is_empty(), "{flags:?}");
        assert!(unjudged.is_empty());
    }

    #[test]
    fn an_unknown_label_or_a_missing_answer_is_could_not_judge() {
        let acts = guests();
        let (first, second, new) = (acts[0].id.clone(), acts[1].id.clone(), acts[3].id.clone());
        let (asked, flags, mut unjudged, _) = run(acts, &new, |_| {
            let p = 0.99;
            Ok(vec![
                answer(first.as_str(), "contradicts", p),
                answer(second.as_str(), "unrelated", 2.0),
            ])
        });
        assert!(flags.is_empty(), "{flags:?}");
        unjudged.sort();
        let mut want = asked.clone();
        want.sort();
        assert_eq!(unjudged, want, "every pair without a usable answer is said");
    }

    #[test]
    fn a_failing_judge_leaves_every_pair_could_not_judge() {
        let acts = guests();
        let new = acts[3].id.clone();
        let (asked, flags, unjudged, _) =
            run(acts, &new, |_| Err(JudgeError("exited with 1".into())));
        assert!(flags.is_empty());
        assert_eq!(asked.len(), 3);
        assert_eq!(unjudged, asked);
    }

    #[test]
    fn the_shortlist_holds_the_new_rules_area_and_those_above_it_only() {
        let mut acts = guests();
        let new = acts[3].id.clone();
        let (none, up, side) = (acts[0].id.clone(), acts[1].id.clone(), acts[2].id.clone());
        let tags = [(1, "house"), (2, "garden"), (3, "house.rooms")];
        let more: Vec<Act> = tags
            .iter()
            .map(|(i, a)| scoped(&acts[*i], a, 150))
            .collect();
        acts.extend(more);
        let (asked, ..) = run(acts, &new, |_| Ok(Vec::new()));
        assert!(asked.contains(&none.to_string()) && asked.contains(&up.to_string()));
        assert!(!asked.contains(&side.to_string()), "{asked:?}");
    }

    #[test]
    fn the_two_guest_rules_are_the_same_words() {
        let a = content(
            "Guests stay at most three nights, unless the house agrees otherwise in advance.",
        );
        let b = content("A guest stays three nights at most.");
        assert!(b.is_subset(&a), "{b:?} is not within {a:?}");
    }

    #[test]
    fn an_opposite_rule_is_not_a_duplicate() {
        let a = content("No pets in the shared kitchen.");
        let b = content("Pets are allowed in the shared kitchen.");
        assert!(!b.is_subset(&a));
    }

    #[test]
    fn a_different_room_is_not_a_duplicate() {
        let a = content("Guests stay at most three nights.");
        let b = content("No smoking indoors.");
        assert!(a.intersection(&b).count() < 3);
    }
}
