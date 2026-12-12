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
//! **The shortlist** is the top [`K_ADD`] (or [`K_SWEEP`]) of the same ranking, kept to the new
//! rule's area and the areas above it, and [`relate`] asks a judge about all
//! of them at once. The judge is a program the person names (`judge.rs`);
//! what comes back is a proposal, never an act. A pair is ruled on only by a
//! person's `accept`, `dismiss` or `amend`, and a ruled pair is never asked
//! about again ([`Canon::is_settled`]).

use std::collections::BTreeSet;

use canon_core::{Canon, Scope, Status};
use serde::{Deserialize, Serialize};

/// How many nearby rules a rule just added or amended is judged against.
/// Replaying svrngs's 19 supersedes, the replaced rule was in this top 5 19
/// times of 19 (svrn-docs canon-conflict-check/README.md).
pub const K_ADD: usize = 5;

/// How many nearby rules each rule of a sweep (`conflicts`, `draft`) is judged
/// against, by words and again by meaning. Of the batched model's tensions in
/// the fixture runs, reached by words / meaning / both, at the pairs both send
/// (draft::tests::the_shortlist_reaches_what_the_recall_table_says):
///   K   maple-house, 46 rules     founding pod-27b, 324      founding qwen-27b, 330
///   5    6/10/11 of 12 at 248      67/86/101 of 283 at 1991   11/12/15 of 79 at 2030
///  10    9/11/11 of 12 at 442      93/112/130 of 283 at 3997  15/18/21 of 79 at 4112
///  20   10/11/11 of 12 at 724     134/152/180 of 283 at 7845  21/32/36 of 79 at 7993
/// 10 keeps the house's reach by words alone, when no embed command is set; with
/// one, about 12 pairs per rule, 8 minutes per 100 rules at 2.5 pairs/s. The
/// founding pairs left are mostly that model's noise; the real ones are broad
/// principles against clauses, which `principle` rank reaches instead.
pub const K_SWEEP: usize = 10;

/// The least probability a judge's answer needs before it is shown. A live
/// Clef-Flash sweep of svrngs's canon gave 61 flags at p 0.50-0.92: those
/// sampled above about 0.75 were real, those under 0.65 only shared a topic
/// (svrn-docs canon-conflict-check, live sweep 2026-12-12).
pub const THRESHOLD: f64 = 0.75;

/// A rule as this module reads it: a canon's commitment, or a draft's
/// candidate that has no id yet beyond its position.
#[derive(Debug, Clone, Copy)]
pub struct Rule<'a> {
    pub id: &'a str,
    pub text: &'a str,
    pub area: Option<&'a Scope>,
    /// `live` or `proposed`.
    pub status: &'static str,
    /// Ranked `principle` (`canon rank`): judged against every rule.
    pub principle: bool,
}

/// Every live or proposed commitment in `canon`, in its order.
pub fn rules(canon: &Canon) -> Vec<Rule<'_>> {
    let status = |s: &Status| match s {
        Status::Active => Some("live"),
        Status::Proposed { .. } => Some("proposed"),
        _ => None,
    };
    canon
        .commitments()
        .iter()
        .filter_map(|c| {
            Some(Rule {
                id: c.id().as_str(),
                text: c.text(),
                area: canon.scope_of(c.id()),
                status: status(c.status())?,
                principle: canon.rank_of(c.id()) == Some("principle"),
            })
        })
        .collect()
}

/// The positions in `words` sharing a content word with `new`, most shared
/// first; a tie keeps the given order.
fn by_words(words: &[BTreeSet<String>], new: &BTreeSet<String>) -> Vec<usize> {
    let shared = |i: &usize| new.intersection(&words[*i]).count();
    let mut out: Vec<usize> = (0..words.len()).filter(|i| shared(i) > 0).collect();
    out.sort_by_cached_key(|i| std::cmp::Reverse(shared(i)));
    out
}

/// Whether one rule's words are most of the other's: the duplicate bar.
fn same(a: &BTreeSet<String>, b: &BTreeSet<String>) -> bool {
    let (shared, smaller) = (a.intersection(b).count(), a.len().min(b.len()));
    smaller >= 3 && shared >= 3 && shared * 5 >= smaller * 4
}

/// The closest live or proposed commitment, when the new text contains most
/// of it (or it contains most of the new text).
pub fn nearest<'a>(canon: &'a Canon, text: &str) -> Option<Rule<'a>> {
    let (rules, new) = (rules(canon), content(text));
    let words: Vec<_> = rules.iter().map(|r| content(r.text)).collect();
    let i = by_words(&words, &new)
        .into_iter()
        .find(|i| same(&new, &words[*i]))?;
    Some(rules[i])
}

/// A vector scaled to length one, so a dot product is a cosine.
pub fn unit(v: Vec<f32>) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    v.into_iter()
        .map(|x| if n > 0.0 { x / n } else { 0.0 })
        .collect()
}

/// The positions in `meaning` nearest `new` by cosine, nearest first.
pub fn by_meaning(meaning: &[Vec<f32>], new: usize) -> Vec<usize> {
    let dot = |v: &Vec<f32>| -> f32 { meaning[new].iter().zip(v).map(|(a, b)| a * b).sum() };
    let mut out: Vec<(usize, f32)> = meaning.iter().map(dot).enumerate().collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    out.into_iter().map(|(i, _)| i).collect()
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
            Relation::Changes => "changes",
            Relation::Conflicts => "conflicts with",
            Relation::Repeats => "repeats",
            Relation::Unrelated => "is unrelated to",
        }
    }
}

/// One pair the judge is asked about, as it goes to the judge.
#[derive(Debug, Serialize)]
pub struct Pair<'a> {
    pub new_id: &'a str,
    pub new: &'a str,
    pub old_id: &'a str,
    pub old: &'a str,
    pub area: Option<&'a str>,
}

/// One line of the judge's answer, before it is parsed.
#[derive(Debug, Clone, Deserialize)]
pub struct Answer {
    pub new_id: String,
    pub old_id: String,
    pub relation: String,
    pub p: f64,
}

/// Why the judge stopped short: every pair it gave no answer for is
/// could-not-judge, with this as the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgeError(pub String);

/// What a judge said before it finished, and why it stopped short if it did.
pub type Answered = (Vec<Answer>, Option<JudgeError>);

/// A pair the judge says is related, at or above [`THRESHOLD`].
pub struct Flag<'a> {
    pub new: Rule<'a>,
    pub old: Rule<'a>,
    pub relation: Relation,
    pub p: f64,
}

/// What the judge said about the shortlists of one or more new rules.
#[derive(Default)]
pub struct Report<'a> {
    /// Every pair the judge was asked about, `(new, old)`.
    pub asked: Vec<(Rule<'a>, Rule<'a>)>,
    pub flags: Vec<Flag<'a>>,
    /// Pairs the judge gave no usable answer for, and why.
    pub unjudged: Vec<(Rule<'a>, Rule<'a>, String)>,
    /// Near pairs left off because they were already ruled on.
    pub settled: usize,
}

/// The pairs to ask about: for every rule in `news`, the `k` rules of `rules`
/// sharing most words with it and the `k` nearest in `meaning` (unit vectors
/// in `rules`' order), in its area or above, and every principle wherever it
/// sits. Each pair once, the later rule of `news` as the new one; `skip` (the
/// rule an amend replaces) is never paired, and a pair `settled` already ruled
/// on is counted instead of asked.
pub fn shortlist<'a>(
    rules: &[Rule<'a>],
    news: &[Rule<'a>],
    k: usize,
    skip: &[&str],
    settled: impl Fn(&str, &str) -> bool,
    meaning: Option<&[Vec<f32>]>,
) -> (Vec<(Rule<'a>, Rule<'a>)>, usize) {
    let (mut pairs, mut seen, mut ruled) = (Vec::new(), BTreeSet::new(), 0);
    let words: Vec<_> = rules.iter().map(|r| content(r.text)).collect();
    let later = |id: &str| news.iter().position(|n| n.id == id);
    let principles: Vec<usize> = (0..rules.len()).filter(|i| rules[*i].principle).collect();
    for (i, new) in news.iter().enumerate() {
        let near = by_words(&words, &content(new.text));
        let me = rules.iter().position(|r| r.id == new.id);
        let meant = meaning
            .zip(me)
            .map_or(Vec::new(), |(m, me)| by_meaning(m, me));
        for (list, cap) in [(near, k), (meant, k), (principles.clone(), usize::MAX)] {
            let mut taken = 0;
            for old in list.into_iter().map(|x: usize| rules[x]) {
                // Its own area or one above it; a rule with no area sits above all.
                let above = old
                    .area
                    .is_none_or(|a| new.area.is_some_and(|x| a.covers(x)));
                if old.id == new.id || skip.contains(&old.id) || !(above || old.principle) {
                    continue;
                }
                let pair = (new.id.min(old.id), new.id.max(old.id));
                if settled(new.id, old.id) {
                    ruled += usize::from(seen.insert(pair));
                    continue;
                }
                taken += 1;
                if seen.insert(pair) {
                    pairs.push(match later(old.id) > Some(i) {
                        true => (old, *new),
                        false => (*new, old),
                    });
                }
                if taken == cap {
                    break;
                }
            }
        }
    }
    (pairs, ruled)
}

/// Ask `judge` once about the [`shortlist`] of every rule in `news`.
pub fn relate<'a>(
    rules: &[Rule<'a>],
    news: &[Rule<'a>],
    k: usize,
    skip: &[&str],
    settled: impl Fn(&str, &str) -> bool,
    meaning: Option<&[Vec<f32>]>,
    judge: impl FnOnce(&[Pair]) -> Answered,
) -> Report<'a> {
    let (asked, settled) = shortlist(rules, news, k, skip, settled, meaning);
    let mut report = Report {
        asked,
        settled,
        ..Report::default()
    };
    if report.asked.is_empty() {
        return report;
    }
    let pairs: Vec<Pair> = report
        .asked
        .iter()
        .map(|(n, o)| Pair {
            new_id: n.id,
            new: n.text,
            old_id: o.id,
            old: o.text,
            area: o.area.map(Scope::as_str),
        })
        .collect();
    let (answers, stopped) = judge(&pairs);
    let missing = stopped.map_or("the judge gave no answer for it".into(), |e| e.0);
    for (new, old) in report.asked.clone() {
        match verdict(&answers, new.id, old.id, &missing) {
            Err(why) => report.unjudged.push((new, old, why)),
            Ok((relation, p)) if relation != Relation::Unrelated && p >= THRESHOLD => {
                report.flags.push(Flag {
                    new,
                    old,
                    relation,
                    p,
                });
            }
            Ok(_) => {}
        }
    }
    report
}

/// The judge's answer for one pair, parsed, or why there is none.
fn verdict(all: &[Answer], new: &str, old: &str, missing: &str) -> Result<(Relation, f64), String> {
    let a = all
        .iter()
        .find(|a| a.new_id == new && a.old_id == old)
        .ok_or(missing)?;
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
    use canon_core::{Act, ActId, ActKind, Log, Scope};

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

    /// The judge's answer about one old rule, for the new rule `NEW`.
    fn answer(p: &Pair, relation: &str, prob: f64) -> Answer {
        let (new_id, old_id) = (p.new_id.into(), p.old_id.into());
        let relation = relation.into();
        Answer {
            new_id,
            old_id,
            relation,
            p: prob,
        }
    }

    /// Asked, flagged, unjudged, and how many were settled.
    type Seen = (Vec<String>, Vec<(String, Relation)>, Vec<String>, usize);

    /// Run `relate` for `new`, recording which old ids the judge was asked.
    fn run(acts: Vec<Act>, new: &ActId, judge: impl Fn(&[Pair]) -> Answered) -> Seen {
        let canon = Log::from_acts(acts).derive();
        let rules = rules(&canon);
        let news: Vec<Rule> = rules
            .iter()
            .filter(|r| r.id == new.as_str())
            .copied()
            .collect();
        let settled = |a: &str, b: &str| canon.is_settled(&ActId::from_raw(a), &ActId::from_raw(b));
        let mut asked = Vec::new();
        let report = relate(
            &rules,
            &news,
            K_ADD,
            &[],
            settled,
            None,
            |pairs: &[Pair]| {
                asked = pairs.iter().map(|p| p.old_id.to_string()).collect();
                judge(pairs)
            },
        );
        let flags = report.flags.iter();
        let flags = flags.map(|f| (f.old.id.to_string(), f.relation)).collect();
        let unjudged = report.unjudged.iter().map(|(_, o, _)| o.id.to_string());
        (asked, flags, unjudged.collect(), report.settled)
    }

    #[test]
    fn the_judge_is_asked_once_about_the_shortlist_and_its_flags_come_back() {
        let acts = guests();
        let (first, new) = (acts[0].id.clone(), acts[3].id.clone());
        let (asked, flags, unjudged, _) = run(acts, &new, |pairs| {
            let all = pairs.iter().map(|p| match p.old_id == first.as_str() {
                true => answer(p, "changes", 0.9),
                false => answer(p, "unrelated", 0.8),
            });
            (all.collect(), None)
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
            (
                pairs.iter().map(|p| answer(p, "changes", 0.9)).collect(),
                None,
            )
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
            let all = pairs
                .iter()
                .map(|p| answer(p, "conflicts", THRESHOLD - 0.01));
            (all.collect(), None)
        });
        assert!(flags.is_empty(), "{flags:?}");
        assert!(unjudged.is_empty());
    }

    #[test]
    fn an_unknown_label_or_a_missing_answer_is_could_not_judge() {
        let acts = guests();
        let (first, second, new) = (acts[0].id.clone(), acts[1].id.clone(), acts[3].id.clone());
        let (asked, flags, mut unjudged, _) = run(acts, &new, |pairs| {
            let of = |id: &ActId| pairs.iter().find(|p| p.old_id == id.as_str()).unwrap();
            // An unknown label, a p that is no probability, and no line at all.
            let all = vec![
                answer(of(&first), "contradicts", 0.99),
                answer(of(&second), "unrelated", 2.0),
            ];
            (all, None)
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
        let (asked, flags, unjudged, _) = run(acts, &new, |_| {
            (Vec::new(), Some(JudgeError("exited with 1".into())))
        });
        assert!(flags.is_empty());
        assert_eq!(asked.len(), 3);
        assert_eq!(unjudged, asked);
    }

    #[test]
    fn a_judge_that_stops_short_keeps_what_it_answered() {
        let acts = guests();
        let (first, new) = (acts[0].id.clone(), acts[3].id.clone());
        let (asked, flags, unjudged, _) = run(acts, &new, |pairs| {
            let p = pairs.iter().find(|p| p.old_id == first.as_str()).unwrap();
            let stopped = Some(JudgeError("went silent".into()));
            (vec![answer(p, "changes", 0.9)], stopped)
        });
        assert_eq!(flags, vec![(first.to_string(), Relation::Changes)]);
        assert_eq!(unjudged.len(), asked.len() - 1, "{unjudged:?}");
        assert!(!unjudged.contains(&first.to_string()));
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
        let (asked, ..) = run(acts, &new, |_| (Vec::new(), None));
        assert!(asked.contains(&none.to_string()) && asked.contains(&up.to_string()));
        assert!(!asked.contains(&side.to_string()), "{asked:?}");
    }

    /// Rules by position, each its own id, `principle` where asked.
    fn plain<'a>(texts: &[&'a str], ids: &'a [String], principle: usize) -> Vec<Rule<'a>> {
        let rule = |(i, text): (usize, &&'a str)| Rule {
            id: &ids[i],
            text,
            area: None,
            status: "live",
            principle: i == principle,
        };
        texts.iter().enumerate().map(rule).collect()
    }

    /// Who the last rule of `texts` is asked about, at K 1.
    fn asked_for(texts: &[&str], principle: usize, meaning: Option<&[Vec<f32>]>) -> Vec<String> {
        let ids: Vec<String> = (0..texts.len()).map(|i| i.to_string()).collect();
        let rules = plain(texts, &ids, principle);
        let new = &rules[texts.len() - 1..];
        let (pairs, _) = shortlist(&rules, new, 1, &[], |_, _| false, meaning);
        pairs.iter().map(|(_, old)| old.id.to_string()).collect()
    }

    const NIGHTS: [&str; 4] = [
        "Visitors may remain for up to three evenings.",
        "Guests sign the book.",
        "Guests eat with the house.",
        "Guests stay at most two nights.",
    ];

    #[test]
    fn the_shortlist_takes_the_nearest_by_meaning_as_well_as_by_words() {
        let by_words = asked_for(&NIGHTS, usize::MAX, None);
        assert_eq!(by_words, ["1"], "K 1 by words: the first guest rule");
        let meaning: Vec<Vec<f32>> = [[1.0, 0.0], [0.0, 1.0], [0.0, 1.0], [0.9, 0.1]]
            .map(|v| unit(v.to_vec()))
            .to_vec();
        let both = asked_for(&NIGHTS, usize::MAX, Some(&meaning));
        assert_eq!(
            both,
            ["1", "0"],
            "and the one that means the same, in no shared word"
        );
    }

    #[test]
    fn a_principle_is_on_every_shortlist_past_k_and_area() {
        let mut texts = NIGHTS.to_vec();
        texts.insert(0, "Everyone here is welcome as an equal.");
        assert_eq!(asked_for(&texts, usize::MAX, None), ["2"]);
        assert_eq!(asked_for(&texts, 0, None), ["2", "0"]);
        let ids: Vec<String> = (0..2).map(|i| i.to_string()).collect();
        let mut rules = plain(&texts[..2], &ids, 0);
        let (house, rooms) = (
            Scope::new("house").unwrap(),
            Scope::new("house.rooms").unwrap(),
        );
        (rules[0].area, rules[1].area) = (Some(&rooms), Some(&house));
        let (pairs, _) = shortlist(&rules, &rules[1..], 1, &[], |_, _| false, None);
        assert_eq!(
            pairs.len(),
            1,
            "a principle in a narrower area still meets every rule"
        );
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
