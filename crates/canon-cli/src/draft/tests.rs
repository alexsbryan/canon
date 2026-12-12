// SPDX-License-Identifier: AGPL-3.0-or-later
//! `draft` tests. The two that matter most are the invariants the phase
//! exists to make structural: a citation is cut from the passage rather than
//! retyped by the model, and the reduce step never mints text.

use serde_json::json;

use super::*;
use crate::testing::{completion, Mock};

const DOC: &str = "\
# Article II — Quiet Hours

Quiet hours run from 11:00 PM until 7:00 AM. During quiet hours, music must
be played through headphones.

# Article III — Kitchen Cleanup

The kitchen must be cleaned by whoever used it, immediately after that
person finishes cooking.
";

#[test]
fn chunking_never_merges_across_a_heading() {
    // Two short articles are each well under the chunk target, so a
    // size-driven chunker would glue them together and every candidate from
    // the pair would cite the wrong article.
    let chunks = chunk_text("house.md", DOC);
    assert_eq!(chunks.len(), 2, "{chunks:#?}");
    assert!(chunks[0].text.contains("Quiet hours"));
    assert!(!chunks[0].text.contains("kitchen"));
    assert_eq!(
        chunks[0].heading.as_deref(),
        Some("Article II — Quiet Hours")
    );
    assert_eq!(
        chunks[1].heading.as_deref(),
        Some("Article III — Kitchen Cleanup")
    );
}

#[test]
fn a_chunk_cites_the_lines_it_came_from() {
    let chunks = chunk_text("house.md", DOC);
    assert_eq!(chunks[0].source, "house.md:3-4");
    assert_eq!(chunks[1].source, "house.md:8-9");
}

#[test]
fn review_context_is_the_recorded_passage_only_when_the_quote_still_fits() {
    let passage = "# Arm A\n\nFAITHBENCH COROLLARY — the recalibration hypothesis failed. \
                   Do not re-open it as a threshold question.\n";
    let chunks = chunk_text("source.md", passage);
    let mut candidate = candidate_citing(
        "Do not re-open it as a threshold question.",
        "Do not re-open it as a threshold question.",
    );
    candidate.chunk = chunks[0].id;
    candidate.source = chunks[0].source.clone();
    let context = render_recorded_context(&candidate, &chunks);
    assert!(context.contains("FAITHBENCH COROLLARY"), "{context}");
    assert!(
        context.contains("title, for context only: Arm A"),
        "{context}"
    );
    assert!(context.contains(&candidate.source), "{context}");

    candidate.source = "another.md:3-3".into();
    assert!(render_recorded_context(&candidate, &chunks).contains("unavailable"));
    candidate.source = chunks[0].source.clone();
    // A quote its passage does not have cannot be a `Candidate` at all: the
    // run file it came from is refused when it is read.
    let misquoted = DraftRun::<String> {
        chunks: chunks.clone(),
        candidates: vec![Candidate {
            text: candidate.text.clone(),
            quote: "a quote the recorded passage does not have".into(),
            chunk: candidate.chunk,
            source: candidate.source.clone(),
            kind: candidate.kind,
            because: String::new(),
        }],
        ..Default::default()
    };
    let refused = misquoted.bound().unwrap_err();
    assert!(
        refused.contains("candidate 0's quote is not in its passage"),
        "{refused}"
    );
}

#[test]
fn a_chat_passage_keeps_its_source_clock_in_the_run_not_the_quote() {
    let chat = format!(
        r#"[{{"text":"{}","ts":1772232000}},{{"text":"This rule was revised later and applies now.","ts":1772240000}}]"#,
        "A long meeting explanation. ".repeat(65)
    );
    let (text, line_times) = sources::render_chat_timed(&chat).unwrap();
    let mut source = Source::unplaced("chat", text);
    source.line_times = line_times;
    let chunks = chunks_from_source(&source);
    assert_eq!(chunks.len(), 2, "a chat burst after a time gap is split");
    assert_eq!(
        chunks[0].said_at,
        Some(SourceTime {
            from: 1772232000,
            to: 1772232000
        })
    );
    assert_eq!(
        chunks[1].said_at,
        Some(SourceTime {
            from: 1772240000,
            to: 1772240000
        })
    );
    assert!(
        !chunks[0].text.contains("1772232000"),
        "the date is not part of the quoted passage"
    );
    assert_eq!(chunk_text("ordinary.md", DOC)[0].said_at, None);
}

#[test]
fn one_git_commit_time_marks_its_passage_but_does_not_backdate_an_act() {
    let mut source = Source::unplaced(
        "git:abc",
        "A commitment is made in this commit, and the source dates when it was said.",
    );
    source.said_at = Some(1772232000);
    let chunk = &chunks_from_source(&source)[0];
    assert_eq!(
        chunk.said_at,
        Some(SourceTime {
            from: 1772232000,
            to: 1772232000
        })
    );
    assert_eq!(chunk.source, "git:abc:1-1");
    let encoded = serde_json::to_value(chunk).unwrap();
    assert_eq!(encoded["said_at"]["from"], 1772232000);
    assert_eq!(encoded["said_at"]["to"], 1772232000);
}

#[test]
fn unstructured_prose_still_chunks_and_still_cites() {
    // Journals have no headings. The heading rule must cost nothing there.
    let text = "a\n\nb\n\nc\n";
    let chunks = chunk_text("journal.md", &format!("{}{}", "x".repeat(60), text));
    assert!(!chunks.is_empty());
    assert!(chunks.iter().all(|c| c.heading.is_none()));
    assert!(chunks[0].source.starts_with("journal.md:"));
}

/// One scripted extraction: `(first marker, last marker, rule text)`. The
/// model answers with a POSITION, so a test cannot hand it a quote — which is
/// the property under test.
fn extracted(items: &[(usize, usize, &str)]) -> String {
    completion(
        &json!({
            "commitments": items
                .iter()
                .map(|(f, l, t)| json!({ "kind": "rule", "first": f, "last": l, "text": t }))
                .collect::<Vec<_>>()
        })
        .to_string(),
    )
}

/// The same, with a kind and an optional reason — for the two act kinds
/// beyond a commitment.
fn extracted_kinds(items: &[(&str, usize, usize, &str, &str)]) -> String {
    completion(
        &json!({
            "commitments": items
                .iter()
                .map(|(k, f, l, t, because)| json!({
                    "kind": k, "first": f, "last": l, "text": t, "because": because
                }))
                .collect::<Vec<_>>()
        })
        .to_string(),
    )
}

/// A chunk whose first sentence is too small to evidence anything.
const SHORT: &str = "# House\n\nBe quiet. Quiet hours run from 11:00 PM until 7:00 AM.\n";

#[test]
fn the_citation_is_cut_from_the_passage_not_taken_from_the_reply() {
    // Cite-or-abstain, enforced in code rather than asked of the model
    // (§7.6) — and now by construction rather than by check. The model says
    // WHERE; the quote is a slice of the chunk, so it carries the passage's
    // own wording ("until 7:00 AM") and not the rule's ("to 7 AM").
    let chunks = chunk_text("house.md", DOC);
    let mock = Mock::spawn(vec![(
        200,
        extracted(&[(1, 1, "Quiet hours run from 11 PM to 7 AM.")]),
    )]);
    let (kept, dropped) = extract(&mock.client(), &chunks[0], Profile::House).unwrap();
    assert_eq!(kept.len(), 1, "{dropped:#?}");
    assert_eq!(kept[0].source, "house.md:3-4");
    assert_eq!(
        kept[0].quote,
        "Quiet hours run from 11:00 PM until 7:00 AM."
    );
    assert!(chunks[0].text.contains(kept[0].quote.as_str()));
}

#[test]
fn a_citation_keeps_the_line_breaks_the_passage_had() {
    // The passage wraps mid-sentence. A model asked to retype it reflows;
    // copying cannot, so the citation is byte-for-byte the source.
    let chunks = chunk_text("house.md", DOC);
    let mock = Mock::spawn(vec![(
        200,
        extracted(&[(
            2,
            2,
            "Music is played through headphones during quiet hours.",
        )]),
    )]);
    let (kept, dropped) = extract(&mock.client(), &chunks[0], Profile::House).unwrap();
    assert_eq!(kept.len(), 1, "dropped: {dropped:#?}");
    assert_eq!(
        kept[0].quote,
        "During quiet hours, music must\nbe played through headphones."
    );
}

#[test]
fn a_rule_spanning_two_sentences_cites_both() {
    let chunks = chunk_text("house.md", DOC);
    let mock = Mock::spawn(vec![(
        200,
        extracted(&[(1, 2, "Quiet hours run 11 PM to 7 AM, headphones only.")]),
    )]);
    let (kept, dropped) = extract(&mock.client(), &chunks[0], Profile::House).unwrap();
    assert_eq!(kept.len(), 1, "dropped: {dropped:#?}");
    assert_eq!(kept[0].quote, chunks[0].text);
}

#[test]
fn a_position_the_passage_does_not_have_drops_the_candidate() {
    // The one citation failure still reachable, and the reason names both
    // what was asked for and what was on offer.
    let chunks = chunk_text("house.md", DOC);
    let mock = Mock::spawn(vec![(
        200,
        extracted(&[(9, 9, "Quiet hours run from 11 PM to 7 AM.")]),
    )]);
    let (kept, dropped) = extract(&mock.client(), &chunks[0], Profile::House).unwrap();
    assert!(kept.is_empty(), "{kept:#?}");
    assert_eq!(dropped[0].reason, "cited sentence 9, but the passage has 2");
    // Nothing to quote, and nothing invented to stand in for one.
    assert!(dropped[0].quote.is_empty());
}

#[test]
fn a_cited_sentence_too_short_to_be_evidence_is_refused() {
    let chunks = chunk_text("house.md", SHORT);
    let mock = Mock::spawn(vec![(200, extracted(&[(1, 1, "Be quiet.")]))]);
    let (kept, dropped) = extract(&mock.client(), &chunks[0], Profile::House).unwrap();
    assert!(kept.is_empty());
    assert!(dropped[0].reason.contains("too short"), "{dropped:#?}");
}

/// What the reading pass answers for a batch of rules, 1-based.
/// One scripted reading: `(rule number, [(value, unit, of, canonical)])`.
type Reading<'a> = (usize, &'a [(&'a str, &'a str, &'a str, &'a str)]);

fn read_as(rules: &[Reading]) -> String {
    completion(
        &json!({
            "rules": rules.iter().map(|(n, qs)| json!({
                "n": n,
                "quantities": qs.iter()
                    .map(|(v, u, o, c)| json!({ "value": v, "unit": u, "of": o, "canonical": c }))
                    .collect::<Vec<_>>(),
            })).collect::<Vec<_>>()
        })
        .to_string(),
    )
}

/// Rule readings as `support` hands them on: one list per candidate, in the
/// same order. The fold guard indexes straight into this, so a test supplies
/// one entry per candidate whether or not that rule states anything.
fn quantified(rules: &[&[(&str, &str, &str, &str)]]) -> Vec<Vec<quantify::Quantity>> {
    rules
        .iter()
        .map(|qs| {
            qs.iter()
                .map(|(v, u, o, c)| quantify::Quantity {
                    value: (*v).into(),
                    unit: (*u).into(),
                    of: (*o).into(),
                    canonical: (*c).into(),
                })
                .collect()
        })
        .collect()
}

/// A quote that is its own passage, for a candidate with no chunk behind it.
fn quote(text: &str) -> Quote {
    Quote::within(text, text).expect("a quote is in itself")
}

/// A candidate quoting a chunk it was read from, for a test that writes the
/// run and reads it back: a run file's quotes must be in their passages.
fn cited(chunks: &[Chunk], text: &str, quoted: &str) -> Candidate {
    let chunk = chunks
        .iter()
        .find(|c| c.text.contains(quoted))
        .expect("the quote is in one of the chunks");
    Candidate {
        text: text.into(),
        quote: Quote::within(&chunk.text, quoted).unwrap(),
        chunk: chunk.id,
        source: chunk.source.clone(),
        ..candidate(text)
    }
}

fn candidate(text: &str) -> Candidate {
    Candidate {
        text: text.into(),
        quote: quote(&format!("verbatim: {text}")),
        chunk: 0,
        source: "house.md:1-2".into(),
        kind: Kind::Rule,
        because: String::new(),
    }
}

/// A candidate whose citation says something the rule does not.
///
/// `candidate` makes the quote a copy of the rule text, which is right for
/// most fixtures and wrong for every test about the two DISAGREEING: the
/// mocked reading would say the citation states `three days` while the
/// citation string beside it said `three hours`. The guard reads both, so a
/// fixture that contradicts its own reading tests nothing it claims to.
fn candidate_citing(text: &str, quote: &str) -> Candidate {
    Candidate {
        quote: self::quote(quote),
        ..candidate(text)
    }
}

/// One scripted partition of a proposed group: for each member, the member
/// it governs the same thing as. `dedupe` asks this before it folds anything,
/// so every test that reaches the fold scripts a second response per group.
fn named(same_as: &[usize]) -> String {
    completion(
        &json!({
            "rules": same_as
                .iter()
                .enumerate()
                .map(|(i, s)| json!({ "n": i + 1, "same_as": s }))
                .collect::<Vec<_>>()
        })
        .to_string(),
    )
}

#[test]
fn the_reduce_step_keeps_the_first_of_each_group_with_its_citation() {
    // The model returns POSITIONS, never text. A reduce allowed to rewrite
    // would produce a tidier list whose quotations no longer match anything.
    let cands = vec![
        candidate("Quiet hours start at 11 PM."),
        candidate("Kitchen is cleaned by whoever used it."),
        candidate("Quiet time begins at eleven at night."),
    ];
    let mock = Mock::spawn(vec![
        (200, completion(&json!({ "groups": [[1, 3]] }).to_string())),
        (200, named(&[1, 1])),
    ]);
    // Both state the same hour, so nothing keeps them apart.
    let read = quantified(&[
        &[("11", "PM", "quiet hours start", "23:00")],
        &[],
        &[("eleven", "at night", "quiet hours start", "23:00")],
    ]);
    let (groups, kept) = dedupe(&mock.client(), &cands, &read).unwrap();
    assert_eq!(groups, vec![vec![0, 2]]);
    assert_eq!(kept, vec![0, 1]);
    // The survivor is the ORIGINAL candidate, citation intact.
    assert_eq!(
        cands[kept[0]].quote,
        "verbatim: Quiet hours start at 11 PM."
    );
}

#[test]
fn a_group_naming_a_position_that_does_not_exist_is_dropped_not_wrapped() {
    let cands = vec![candidate("a"), candidate("b")];
    let mock = Mock::spawn(vec![(
        200,
        completion(&json!({ "groups": [[1, 99]] }).to_string()),
    )]);
    let (groups, kept) = dedupe(&mock.client(), &cands, &quantified(&[&[], &[]])).unwrap();
    // Only one valid member survives the filter, so it is not a group at all.
    assert!(groups.is_empty(), "{groups:?}");
    assert_eq!(kept, vec![0, 1]);
}

#[test]
fn from_takes_every_path_a_shell_expanded() {
    let args: Vec<String> = ["--from", "a.md", "b.md", "c.md", "--dry-run"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(from_paths(&args), vec!["a.md", "b.md", "c.md"]);
}

#[test]
fn there_is_no_accept_all() {
    // Pinned, because the pressure to add it is real and the reason not to is
    // a product decision rather than an oversight.
    let args: Vec<String> = vec!["--accept-all".into()];
    assert_eq!(run(&args), 2);
}

#[test]
fn a_directory_is_read_in_a_stable_order() {
    // Chunk ids are positions, so a folder read in a different order twice
    // produces two artifacts that cannot be compared. Sorted, always.
    let root = std::env::temp_dir().join("canon-draft-walk");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    for (p, body) in [
        ("b.md", "second".as_bytes()),
        ("a.md", "first".as_bytes()),
        // Bytes that declare nothing. `FF FE` would be a UTF-16 mark,
        // which is a file saying what it is, and so is now read.
        ("notes.bin", &[0xff, 0xd8, 0xff, 0xe0][..]),
        ("sub/c.txt", "third".as_bytes()),
        (".git/config", "not notes".as_bytes()),
    ] {
        std::fs::write(root.join(p), body).unwrap();
    }
    let mut got = crate::sources::Gathered::default();
    crate::sources::gather(&root, &mut got, false).unwrap();
    let names: Vec<String> = got.sources.iter().map(|s| s.name.clone()).collect();
    assert_eq!(names, vec!["a.md", "b.md", "sub/c.txt"], "{names:?}");
    // And the one it passed over is REPORTED. A folder with some readable
    // files used to drop the rest in silence, which is how a Slack export
    // sitting beside three documents was never opened by anyone.
    assert_eq!(got.skipped.get("not text"), Some(&1), "{:?}", got.skipped);
}

#[test]
fn the_extraction_asks_for_the_voice_the_canon_is_written_in() {
    // A house charter extracted without this came back as "I do not leave
    // dirty dishes in the sink" — one member's habit, not a house rule. The
    // profile is already known; using it costs nothing.
    let chunks = chunk_text("house.md", DOC);
    for (profile, expect, reject) in [
        (Profile::House, "household's rules", "one person's own"),
        (Profile::Personal, "one person's own", "household's rules"),
        (Profile::Code, "codebase's standards", "household's rules"),
    ] {
        let mock = Mock::spawn(vec![(200, extracted(&[]))]);
        extract(&mock.client(), &chunks[0], profile).unwrap();
        let system = mock.requests()[0]["messages"][0]["content"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(system.contains(expect), "{profile:?} prompt: {system}");
        assert!(!system.contains(reject), "{profile:?} prompt: {system}");
    }
}

// ── support: the citation has to carry the rule's numbers ───

#[test]
fn a_rule_stating_a_number_its_citation_does_not_is_dropped() {
    // The citation is verbatim by construction now, so this is the failure
    // that remains: the words are the passage's and the RULE is not. Observed
    // against a live endpoint — a candidate reading "at least three hours in
    // advance" over a sentence that said "three days ahead". Worse than a
    // missing rule, because the citation makes it look checked.
    let cands = vec![candidate_citing(
        "Guests are announced at least three hours in advance.",
        "Guests are announced three days ahead.",
    )];
    // ONE call: the rule at 1 and its citation at 2, read together so their
    // canonical forms are agreed against each other rather than by luck.
    let mock = Mock::spawn(vec![(
        200,
        read_as(&[
            (1, &[("three", "hours", "notice", "3 hour")]),
            (2, &[("three", "days", "notice", "3 day")]),
        ]),
    )]);
    let Supported {
        candidates: kept,
        quantities,
        dropped,
        ..
    } = support(&mock.client(), cands).unwrap();
    assert!(kept.is_empty(), "{kept:#?}");
    assert!(quantities.is_empty());
    assert_eq!(dropped.len(), 1);
    assert!(
        dropped[0].reason.contains("which its citation does not"),
        "{:?}",
        dropped[0].reason
    );
}

#[test]
fn a_number_worded_differently_from_its_citation_survives() {
    // "11 PM" against a citation reading "11:00 p.m." is one instant in two
    // spellings. The canonical form makes them one without anyone keeping a
    // table of clock formats — which is the whole reason this stopped being
    // `measure.rs`.
    let cands = vec![candidate("Quiet hours start at 11 PM.")];
    let mock = Mock::spawn(vec![(
        200,
        read_as(&[
            (1, &[("11", "PM", "quiet hours start", "23:00")]),
            (2, &[("11:00", "p.m.", "quiet hours start", "23:00")]),
        ]),
    )]);
    let Supported {
        candidates: kept,
        quantities,
        dropped,
        ..
    } = support(&mock.client(), cands).unwrap();
    assert_eq!(kept.len(), 1, "{dropped:#?}");
    assert_eq!(quantities.len(), 1);
    assert_eq!(quantities[0][0].canonical, "23:00");
}

#[test]
fn a_unit_nobody_listed_is_still_checked_against_the_citation() {
    // dB(A) and dB(C) permit different sound. `measure.rs` read both as
    // stating no measure at all, so a rule could claim either and no guard
    // could tell. Nothing here knows what a decibel is.
    let cands = vec![candidate_citing(
        "Sound equipment may register up to 85 dBCs.",
        "Sound equipment may register up to 85 dBAs.",
    )];
    let mock = Mock::spawn(vec![(
        200,
        read_as(&[
            (1, &[("85", "dBC", "sound level", "85 dBC")]),
            (2, &[("85", "dBA", "sound level", "85 dBA")]),
        ]),
    )]);
    let Supported {
        candidates: kept,
        dropped,
        ..
    } = support(&mock.client(), cands).unwrap();
    assert!(kept.is_empty(), "{kept:#?}");
    assert!(
        dropped[0].reason.contains("85 dBC"),
        "{:?}",
        dropped[0].reason
    );
}

#[test]
fn the_surviving_rules_carry_their_own_reading_forward() {
    // The fold guard indexes straight into what this returns. If a dropped
    // candidate left its reading behind, every later rule would be judged
    // against the quantities of the one before it — a misalignment with no
    // symptom until a fold goes wrong, and nothing downstream could see it.
    let cands = vec![
        candidate("Quiet hours start at 11 PM."),
        candidate_citing(
            "Guests are announced three hours ahead.",
            "Guests are announced three days ahead.",
        ),
        candidate("The kitchen is cleaned after use."),
    ];
    // Three pairs interleaved into one call: rule, citation, rule, citation…
    let mock = Mock::spawn(vec![(
        200,
        read_as(&[
            (1, &[("11", "PM", "quiet hours start", "23:00")]),
            (2, &[("11", "PM", "quiet hours start", "23:00")]),
            (3, &[("three", "hours", "notice", "3 hour")]),
            (4, &[("three", "days", "notice", "3 day")]),
            (5, &[]),
            (6, &[]),
        ]),
    )]);
    let Supported {
        candidates: kept,
        quantities,
        dropped,
        ..
    } = support(&mock.client(), cands).unwrap();
    assert_eq!(dropped.len(), 1, "{dropped:#?}");
    assert_eq!(kept.len(), 2);
    assert_eq!(quantities.len(), kept.len());
    assert_eq!(kept[1].text, "The kitchen is cleaned after use.");
    assert_eq!(quantities[0][0].canonical, "23:00");
    assert!(quantities[1].is_empty(), "that rule states no quantity");
}

#[test]
fn nothing_extracted_asks_the_model_nothing() {
    // An empty document must not spend two completions discovering it is
    // empty. Mock scripted for zero requests: a call would hang the test.
    let mock = Mock::spawn(Vec::new());
    let Supported {
        candidates: kept,
        quantities,
        dropped,
        ..
    } = support(&mock.client(), Vec::new()).unwrap();
    assert!(kept.is_empty() && quantities.is_empty() && dropped.is_empty());
}

#[test]
fn the_section_title_reaches_the_model_as_context_with_no_position_to_cite() {
    // The chunker recorded the heading from the first commit and never sent
    // it. A minute headed "Decision — 2026-02-10 — Weeknight Quiet Hours"
    // opens "the house met and resolved…" and never names its own subject;
    // read cold, its one operative sentence looks like narrative, and it was
    // dropped.
    let chunks = chunk_text("house.md", DOC);
    let mock = Mock::spawn(vec![(200, extracted(&[]))]);
    extract(&mock.client(), &chunks[0], Profile::House).unwrap();
    let user = mock.requests()[0]["messages"][1]["content"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(user.contains("Article II — Quiet Hours"), "{user}");
    assert!(user.contains("cannot be cited"), "{user}");
    // Only the body is numbered, so there is no marker that names the title.
    assert!(user.contains("[1] Quiet hours run"), "{user}");
}

#[test]
fn a_passage_with_no_heading_is_sent_plain() {
    // Journals have no headings, and inventing a title would be inventing
    // context the source does not have.
    let chunks = chunk_text("journal.md", &format!("{}\n", "x".repeat(80)));
    let mock = Mock::spawn(vec![(200, extracted(&[]))]);
    extract(&mock.client(), &chunks[0], Profile::Personal).unwrap();
    let user = mock.requests()[0]["messages"][1]["content"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(user.starts_with("Passage:"), "{user}");
}

// ── dedupe must not eat contradictions ──────────────────────

#[test]
fn two_rules_with_different_times_are_never_duplicates() {
    // Observed in a real run: the reduce step folded the 2026-02-10 decision
    // into the Article II charter rule. Both were extracted correctly; the
    // fold alone destroyed planted tensions T5 and T10 — the entire
    // unmarked-supersession category — before any comparison ran.
    let mut cands = vec![
        candidate("Quiet hours run from 11:00 PM to 7:00 AM every night."),
        candidate("Quiet hours begin at 10:00 PM from Sunday through Thursday."),
    ];
    cands.push(candidate("Members keep the back porch tidy."));
    let mock = Mock::spawn(vec![
        (200, completion(&json!({ "groups": [[1, 2]] }).to_string())),
        (200, named(&[1, 1])),
    ]);
    let read = quantified(&[
        &[("11:00 PM", "", "quiet hours start", "23:00")],
        &[("10:00 PM", "", "quiet hours start", "22:00")],
        &[],
    ]);
    let (groups, kept) = dedupe(&mock.client(), &cands, &read).unwrap();
    assert!(
        groups.is_empty(),
        "a contradiction is not a duplicate: {groups:?}"
    );
    assert_eq!(kept, vec![0, 1, 2], "both rules survive");
}

#[test]
fn a_genuine_reword_still_folds() {
    // The guard must not cost ordinary deduplication, or it trades one
    // failure for another.
    let cands = vec![
        candidate("Smoking is prohibited anywhere inside the house."),
        candidate("No form of smoking occurs indoors."),
    ];
    let mock = Mock::spawn(vec![
        (200, completion(&json!({ "groups": [[1, 2]] }).to_string())),
        (200, named(&[1, 1])),
    ]);
    // Neither states a quantity, so nothing can keep them apart.
    let (groups, kept) = dedupe(&mock.client(), &cands, &quantified(&[&[], &[]])).unwrap();
    assert_eq!(groups, vec![vec![0, 1]]);
    assert_eq!(kept, vec![0]);
}

#[test]
fn the_same_measure_stated_differently_still_folds() {
    let cands = vec![
        candidate("A guest may stay no more than two consecutive nights in any seven-day period."),
        candidate("Guests stay at most 2 nights per 7 days."),
    ];
    let mock = Mock::spawn(vec![
        (200, completion(&json!({ "groups": [[1, 2]] }).to_string())),
        (200, named(&[1, 1])),
    ]);
    // "two consecutive nights" and "2 nights" are one limit, and the reading
    // pass says so without anyone listing number words.
    let same: &[(&str, &str, &str, &str)] = &[
        ("2", "nights", "length of stay", "2 night"),
        ("7", "days", "period", "7 day"),
    ];
    let (groups, _) = dedupe(&mock.client(), &cands, &quantified(&[same, same])).unwrap();
    assert_eq!(groups, vec![vec![0, 1]], "same quantities, one rule");
}

#[test]
fn the_same_limit_about_a_different_permit_is_never_a_duplicate() {
    // The Des Moines failure, verbatim from the corpus. A permit schedule
    // restates one sentence per type, so these differ only in a letter: same
    // level, same distance, same wording. The quantity guard has no grounds
    // to refuse — both state 65 dBAs at 50 feet — and folding them deleted
    // the type "C" commitment and the planted supersession against it. Every
    // run of the bar measured 10 of 11 reachable with extraction missing none.
    let cands = vec![
        candidate(
            "Sound equipment under a type \"B\" permit may emit music or human speech \
             registering not more than 65 dBAs when measured at the real property boundary \
             or at a distance of 50 feet from the sound equipment, whichever is closer.",
        ),
        candidate(
            "Sound equipment under a type \"C\" permit may emit music or human speech \
             registering not more than 65 dBAs when measured at the real property boundary \
             or at a distance of 50 feet from the sound equipment, whichever is closer.",
        ),
    ];
    let mock = Mock::spawn(vec![
        (200, completion(&json!({ "groups": [[1, 2]] }).to_string())),
        (200, named(&[1, 2])),
    ]);
    let same: &[(&str, &str, &str, &str)] = &[
        ("65", "dBAs", "sound level", "65 dBA"),
        ("50", "feet", "measuring distance", "50 foot"),
    ];
    let (groups, kept) = dedupe(&mock.client(), &cands, &quantified(&[same, same])).unwrap();
    assert!(
        groups.is_empty(),
        "same limit, different permit: {groups:?}"
    );
    assert_eq!(kept, vec![0, 1], "both permits survive the fold");
}

#[test]
fn a_subject_the_model_did_not_name_refuses_the_fold() {
    // Uncertainty resolves toward keeping a rule out of a fold. A refused
    // fold costs precision; a wrong fold destroys a commitment outright, and
    // the bar gates on recall (§18.3).
    let cands = vec![
        candidate("Bins go out Tuesday."),
        candidate("Put bins out Tuesdays."),
    ];
    let mock = Mock::spawn(vec![
        (200, completion(&json!({ "groups": [[1, 2]] }).to_string())),
        // Only the first rule comes back named.
        (200, named(&[1])),
    ]);
    let (groups, kept) = dedupe(&mock.client(), &cands, &quantified(&[&[], &[]])).unwrap();
    assert!(groups.is_empty(), "an unread subject is not agreement");
    assert_eq!(kept, vec![0, 1]);
}

// ── what a kind DOES, not what it is about ──────────────────

#[test]
fn only_kinds_that_can_be_breached_are_compared() {
    // The one decider for what enters the all-pairs comparison. A gap, a gap
    // held on purpose, and a statement about the past are three different
    // things and none of them is a commitment a proposal can sit against.
    assert!(Kind::Rule.bears());
    assert!(!Kind::Question.bears());
    assert!(!Kind::Silence.bears());
    assert!(!Kind::Record.bears());
}

#[test]
fn a_record_is_read_as_a_record_and_not_as_a_rule() {
    // The founding defect in miniature: "He has refused his Assent to Laws"
    // is an accusation about one person in the past, and before `record`
    // existed the only shape on offer made it a RULE — which then entered a
    // quadratic comparison it could never contribute to.
    assert_eq!(kind_of("record"), Kind::Record);
    assert_eq!(kind_of(" record "), Kind::Record);
    assert_eq!(kind_of("rule"), Kind::Rule);
    // An unknown word is still a rule, so a typo lands on the kind that has
    // to clear every guard rather than on one that skips them.
    assert_eq!(kind_of("recrod"), Kind::Rule);
}

/// Twelve sentences, so a record's share of the passage (half, six) is wider
/// than a rule's flat three and the two limits can be told apart.
const GRIEVANCES: &str = "\
He has refused his Assent to Laws, the most wholesome and necessary.
He has forbidden his Governors to pass Laws of pressing importance.
He has called together legislative bodies at places unusual and distant.
He has dissolved Representative Houses repeatedly and with firmness.
He has refused for a long time to cause others to be elected.
He has endeavoured to prevent the population of these States.
He has obstructed the Administration of Justice in the colonies.
He has made Judges dependent on his Will alone for their tenure.
He has erected a multitude of New Offices to harass our people.
He has kept among us, in times of peace, Standing Armies.
He has affected to render the Military independent of Civil power.
He has combined with others to subject us to a foreign jurisdiction.
";

#[test]
fn a_recital_may_cite_a_paragraph_where_a_rule_may_not() {
    // **Measured on the founding corpus, 2026-08-26.** `locate::cite` ran
    // BEFORE the kind was resolved, so a rule's three-sentence limit was
    // applied to records too. The Declaration's chunk 5 returned three
    // records; two cited five sentences and were refused, leaving ONE record
    // in 342 candidates — which was banked as "the extractor declines to mint
    // from grievances" when the extractor had in fact minted three.
    //
    // A rule states itself in a sentence or two. A recital is about an
    // occasion, and a passage narrates an occasion across a paragraph.
    let chunks = chunk_text("founding.md", GRIEVANCES);
    let span = 5;
    assert!(
        span > locate::SPAN_MAX,
        "the span must be illegal for a rule"
    );

    let mock = Mock::spawn(vec![(
        200,
        extracted_kinds(&[(
            "record",
            1,
            span,
            "The King has dissolved houses, obstructed justice and kept armies here.",
            "",
        )]),
    )]);
    let (kept, dropped) = extract(&mock.client(), &chunks[0], Profile::House).unwrap();
    assert_eq!(
        kept.len(),
        1,
        "a recital may span its paragraph: {dropped:#?}"
    );
    assert_eq!(kept[0].kind, Kind::Record);

    // The same citation, offered as a rule, is still refused — widening the
    // limit for recitals must not widen it for commitments.
    let mock = Mock::spawn(vec![(
        200,
        extracted_kinds(&[(
            "rule",
            1,
            span,
            "The King has dissolved houses, obstructed justice and kept armies here.",
            "",
        )]),
    )]);
    let (kept, dropped) = extract(&mock.client(), &chunks[0], Profile::House).unwrap();
    assert!(kept.is_empty(), "{kept:#?}");
    assert!(
        dropped[0].reason.contains("evidences the passage"),
        "{:?}",
        dropped[0].reason
    );
}

#[test]
fn a_recital_still_may_not_cite_the_whole_passage() {
    // The limit is a SHARE, not an exemption. Citing the passage entire is
    // what the chunk id already records, and it is the failure the width
    // guard exists for — a recital gets a wider licence, not no licence.
    let chunks = chunk_text("founding.md", GRIEVANCES);
    let all = 12;
    let mock = Mock::spawn(vec![(
        200,
        extracted_kinds(&[("record", 1, all, "The King did many things.", "")]),
    )]);
    let (kept, dropped) = extract(&mock.client(), &chunks[0], Profile::House).unwrap();
    assert!(kept.is_empty(), "{kept:#?}");
    assert!(
        dropped[0].reason.contains("evidences the passage"),
        "{:?}",
        dropped[0].reason
    );
}

// ── a stage that fails keeps the work before it ─────────────

fn in_flight(chunks: Vec<Chunk>, candidates: Vec<Candidate>) -> DraftRun {
    DraftRun {
        schema: RUN_SCHEMA.into(),
        at: 1,
        endpoint: "http://localhost:9741/v1".into(),
        served_model: None,
        model: "primary".into(),
        profile: "house".into(),
        sources: vec!["ordinance.md".into()],
        skipped: Default::default(),
        already_read: 0,
        capped: 0,
        chunks,
        candidates,
        dropped: Vec::new(),
        unread: Vec::new(),
        duplicates: Vec::new(),
        kept: Vec::new(),
        tensions: Vec::new(),
        tension_pairs: 0,
        tension_unjudged: Vec::new(),
        failed: None,
        stopped_after: None,
        checkpoint: None,
        replayed_from: None,
        continued_from: None,
        support_unchecked: Vec::new(),
        tape: Vec::new(),
    }
}

#[test]
fn a_stage_that_fails_writes_what_ran_before_it() {
    // Observed: a Des Moines sweep died in the comparison stage twenty passes
    // in, having already spent thirty-four extraction calls, and wrote
    // nothing at all. The next attempt paid for those calls again and nobody
    // could see what the run had actually extracted.
    let dir = std::env::temp_dir().join("canon-abandon-keeps-work");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let chunks = chunk_text("house.md", DOC);
    let quiet = "Quiet hours run from 11:00 PM until 7:00 AM.";
    let cands = vec![cited(&chunks, quiet, quiet)];
    let mut artifact = in_flight(chunks, cands);
    let code = abandon(
        &dir,
        &mut artifact,
        "tensions",
        ModelError::Refused {
            status: 503,
            detail: "inference deadline exceeded after 300s".into(),
        },
        &crate::model::Client::replaying("http://x/v1", "primary", Vec::new()),
    );
    assert_ne!(code, 0, "an abandoned run is still a failure to the caller");

    let written: Vec<_> = std::fs::read_dir(dir.join(RUNS_DIR))
        .unwrap()
        .filter_map(|e| e.ok())
        .collect();
    assert_eq!(written.len(), 1, "the partial run is on disk");
    let got = read_run(&std::fs::read_to_string(written[0].path()).unwrap()).unwrap();

    // The extraction survives...
    assert_eq!(got.candidates.len(), 1);
    assert_eq!(got.chunks.len(), 2);
    // ...and the artifact says why it is not a measurement, naming the stage
    // and the endpoint's own words.
    let why = got.failed.expect("a partial run must say it is one");
    assert!(why.starts_with("tensions:"), "{why}");
    assert!(why.contains("deadline exceeded"), "{why}");
}

fn taped() -> crate::model::Client {
    crate::model::Client::replaying(
        "http://x/v1",
        "primary",
        vec![crate::model::TapeEntry {
            path: "chat/completions".into(),
            stage: "commitments".into(),
            raw: "{}".into(),
            status: 200,
        }],
    )
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn runs_in(dir: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir.join(RUNS_DIR))
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

#[test]
fn a_recording_with_a_hole_in_it_is_refused_rather_than_replayed() {
    // The founding checkpoint of 2026-08-26 held 103 extraction calls for
    // 104 chunks: chunk 1 had met a backend 503 and left no entry. Replaying
    // it fed every passage the reply meant for the one before — 256
    // candidates instead of 342, 88 dropped for citing somebody else's
    // passage — and the only thing that noticed was a stage label
    // mismatching on the very last call. Had the hole been in the LAST
    // chunk, nothing would have noticed at all.
    let why = tape_hole("ckpt.json", 103, 104).expect("refused");
    assert!(why.contains("103 extraction call(s) where 104"), "{why}");
    assert!(why.contains("hole"), "{why}");

    // A complete recording passes, and one with a call too many is refused
    // too: the extra reply would be read in place of the next stage's.
    assert_eq!(tape_hole("r.json", 104, 104), None);
    assert!(tape_hole("r.json", 105, 104).is_some(), "an extra call too");

    // A recording made before calls carried stage labels cannot be checked
    // this way, and is left alone rather than refused on no evidence.
    assert_eq!(tape_hole("old.json", 0, 104), None);
}

#[test]
fn a_killed_run_leaves_its_work_in_a_checkpoint() {
    // Observed 2026-08-25: a laptop rebooted under a launchd job holding a
    // founding run that had already read all 104 chunks. `abandon` writes a
    // stage that ERRORS; nothing wrote a SIGKILL, so two hours of extraction
    // went with it and have to be paid again.
    let dir = scratch("canon-checkpoint-keeps-work");
    let chunks = chunk_text("house.md", DOC);
    let quiet = "Quiet hours run from 11:00 PM until 7:00 AM.";
    let mut artifact = in_flight(chunks.clone(), vec![cited(&chunks, quiet, quiet)]);
    checkpoint(&dir, &mut artifact, "extract", &taped());

    assert_eq!(runs_in(&dir), vec!["1.partial.json"]);
    let got =
        read_run(&std::fs::read_to_string(dir.join(RUNS_DIR).join("1.partial.json")).unwrap())
            .unwrap();
    assert_eq!(got.candidates.len(), 1, "the extraction survives");
    assert_eq!(got.chunks.len(), 2);
    assert_eq!(
        got.checkpoint.as_deref(),
        Some("extract"),
        "and it says which stage it got through"
    );
    // The replies are kept with the extraction they produced.
    assert_eq!(got.tape.len(), 1, "the replies ride along");
}

#[test]
fn a_second_checkpoint_replaces_the_first() {
    // One run advancing, not two runs colliding — the opposite of the case
    // `persist` refuses to overwrite for. A run that left one file per stage
    // would hand the bar four artifacts for one measurement.
    let dir = scratch("canon-checkpoint-replaces");
    let chunks = chunk_text("house.md", DOC);
    let quiet = "Quiet hours run from 11:00 PM until 7:00 AM.";
    let mut artifact = in_flight(chunks.clone(), vec![cited(&chunks, quiet, quiet)]);
    checkpoint(&dir, &mut artifact, "extract", &taped());
    checkpoint(&dir, &mut artifact, "dedupe", &taped());

    assert_eq!(runs_in(&dir), vec!["1.partial.json"], "one file, not two");
    let got =
        read_run(&std::fs::read_to_string(dir.join(RUNS_DIR).join("1.partial.json")).unwrap())
            .unwrap();
    assert_eq!(got.checkpoint.as_deref(), Some("dedupe"), "the later one");
}

#[test]
fn a_checkpoint_never_leaks_its_marker_into_the_artifact() {
    // The bar refuses to score a run carrying `checkpoint`, so a marker left
    // set after the write would silently un-score every finished run. That
    // guarantee belongs to the function rather than to whoever remembers to
    // clear it at the end.
    let dir = scratch("canon-checkpoint-no-leak");
    let mut artifact = in_flight(chunk_text("house.md", DOC), vec![candidate("Quiet hours.")]);
    checkpoint(&dir, &mut artifact, "extract", &taped());

    assert_eq!(artifact.checkpoint, None);
    let json = serde_json::to_string(&artifact).unwrap();
    assert!(!json.contains("checkpoint"), "{json}");
}

#[test]
fn a_finished_run_removes_its_checkpoint() {
    // A .partial.json on disk means a run that did not finish, and that has
    // to keep meaning it.
    let dir = scratch("canon-checkpoint-cleared");
    let mut artifact = in_flight(chunk_text("house.md", DOC), vec![candidate("Quiet hours.")]);
    checkpoint(&dir, &mut artifact, "extract", &taped());
    assert_eq!(runs_in(&dir), vec!["1.partial.json"]);

    clear_checkpoint(&dir, &artifact);
    assert!(runs_in(&dir).is_empty(), "the checkpoint is gone");
    // Clearing twice is not an error: the finishing write and `abandon` can
    // both reach it, and neither knows what the other did.
    clear_checkpoint(&dir, &artifact);
}

#[test]
fn an_abandoned_run_supersedes_its_checkpoint() {
    // The failure artifact holds everything the checkpoint did, plus the
    // stage that ended the run. Keeping both would enter one run twice in the
    // bar's refusal list.
    let dir = scratch("canon-checkpoint-superseded");
    let mut artifact = in_flight(
        chunk_text("house.md", DOC),
        vec![candidate("Quiet hours start at 11 PM.")],
    );
    let client = taped();
    checkpoint(&dir, &mut artifact, "dedupe", &client);
    abandon(
        &dir,
        &mut artifact,
        "tensions",
        ModelError::Refused {
            status: 503,
            detail: "inference deadline exceeded after 300s".into(),
        },
        &client,
    );

    let written = runs_in(&dir);
    assert_eq!(written.len(), 1, "one artifact for one run: {written:?}");
    assert!(
        !written[0].ends_with(".partial.json"),
        "the survivor is the failure artifact, not the checkpoint: {written:?}"
    );
}

#[test]
fn a_finished_run_carries_no_failure_marker() {
    // `failed` is skipped when absent, so the bar's check is "is the field
    // there", and a complete run can never trip it.
    let json = serde_json::to_string(&in_flight(Vec::new(), Vec::new())).unwrap();
    assert!(!json.contains("failed"), "{json}");
}

// ── three kinds, not one ────────────────────────────────────

const MEETING: &str = "\
House meeting, 3 April 2026

Wednesday cooking. Discussed making a rota. Decided NOT to. It has sorted
itself out every week for two years and a rota would turn a kindness into a
duty. Explicitly leaving this unwritten.

Allotment. Nobody has ever said who looks after the allotment. Left open.

Rent is due on the 1st.
";

#[test]
fn a_passage_yields_the_three_kinds_it_actually_records() {
    // **The gap this closes.** A group's normative content is three shapes,
    // and an extractor that could only mint commitments dropped two of them
    // on the floor — so a meeting note that says "decided NOT to write this
    // down" and "nobody has ever said who looks after the allotment"
    // onboarded as one rule about rent.
    let chunks = chunk_text("meeting.txt", MEETING);
    let mock = Mock::spawn(vec![(
        200,
        extracted_kinds(&[
            (
                "silence",
                4,
                6,
                "who cooks on a wednesday",
                "a rota would turn a kindness into a duty",
            ),
            ("question", 8, 9, "Who looks after the allotment?", ""),
            ("rule", 10, 10, "Rent is due on the 1st.", ""),
        ]),
    )]);
    let (kept, dropped) = extract(&mock.client(), &chunks[0], Profile::House).unwrap();
    assert_eq!(kept.len(), 3, "{dropped:#?}");
    assert_eq!(kept[0].kind, Kind::Silence);
    assert_eq!(kept[0].because, "a rota would turn a kindness into a duty");
    assert_eq!(kept[1].kind, Kind::Question);
    assert_eq!(kept[2].kind, Kind::Rule);
    // Every one still carries the passage it came from.
    assert!(kept.iter().all(|c| !c.quote.is_empty()));
}

#[test]
fn a_silence_with_no_stated_reason_is_refused() {
    // Cite-or-abstain, applied to silence. A deliberate silence with no
    // reason cannot be told apart from having forgotten, which is the entire
    // distinction it exists to make — so it is refused at the door rather
    // than written and discovered later.
    let chunks = chunk_text("meeting.txt", MEETING);
    let mock = Mock::spawn(vec![(
        200,
        extracted_kinds(&[("silence", 4, 6, "who cooks on a wednesday", "  ")]),
    )]);
    let (kept, dropped) = extract(&mock.client(), &chunks[0], Profile::House).unwrap();
    assert!(kept.is_empty());
    assert_eq!(dropped.len(), 1);
    assert!(
        dropped[0].reason.contains("no stated reason"),
        "{dropped:#?}"
    );
}

#[test]
fn an_unreadable_kind_is_a_rule_and_not_a_way_past_the_guards() {
    // A rule is the kind that has to clear the citation and quantity guards.
    // Reading an unknown word as anything else would make a typo a bypass.
    let chunks = chunk_text("meeting.txt", MEETING);
    let mock = Mock::spawn(vec![(
        200,
        extracted_kinds(&[("stanadrd", 10, 10, "Rent is due on the 1st.", "")]),
    )]);
    let (kept, _) = extract(&mock.client(), &chunks[0], Profile::House).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].kind, Kind::Rule);
}

#[test]
fn questions_and_silences_do_not_go_through_the_quantity_guard() {
    // The guard asks whether a rule states a number its citation does not.
    // A question states no number to disagree about, so putting it through
    // would spend a call to compare two empty lists — and would let a stray
    // reading refuse an open question over a limit nobody claimed.
    //
    // Scripted with NO responses at all: if support() called the endpoint,
    // this hangs or errors rather than passing quietly.
    let mock = Mock::spawn(Vec::new());
    let mut q = candidate("Who looks after the allotment?");
    q.kind = Kind::Question;
    let mut sil = candidate("who cooks on a wednesday");
    sil.kind = Kind::Silence;
    sil.because = "it would turn a kindness into a duty".into();

    let got = support(&mock.client(), vec![q, sil]).unwrap();
    assert_eq!(got.candidates.len(), 2);
    assert!(got.dropped.is_empty());
    // Same length and same order as the candidates — the reduce step indexes
    // both, and a mismatch would judge every later rule against the one
    // before it.
    assert_eq!(got.quantities.len(), 2);
    assert!(got.quantities.iter().all(Vec::is_empty));
}

// ── finishing a review later ────────────────────────────────

#[test]
fn resuming_offers_only_what_is_not_already_in_the_canon() {
    // **Why this exists.** There is no `--accept-all` on purpose: accepting
    // one at a time is what makes onboarding the first governance session
    // rather than disengagement at t=0. But a folder of documents yields
    // dozens of candidates, and "finish in one sitting or lose your place" is
    // how somebody quits at candidate nine and never comes back.
    //
    // The run artifact already holds every candidate and every citation, so
    // resuming costs no model call at all.
    use canon_core::{Act, ActKind, Log};

    let mut run = in_flight(Vec::new(), Vec::new());
    let mut q = candidate("Who looks after the allotment?");
    q.kind = Kind::Question;
    let mut sil = candidate("who cooks on a wednesday");
    sil.kind = Kind::Silence;
    sil.because = "it would turn a kindness into a duty".into();
    run.candidates = vec![
        candidate("Quiet hours run 11pm to 7am."),
        candidate("Bikes live in the hall."),
        q,
        sil,
    ];
    run.kept = vec![0, 1, 2, 3];

    let empty = Log::default().derive();
    assert_eq!(
        remaining(&run, &empty, &Seen::default()),
        vec![0, 1, 2, 3],
        "nothing done yet"
    );

    // A session that accepted the first rule, the question and the silence.
    let canon = Log::from_acts(vec![
        Act::new(
            ActKind::Assert {
                text: "Quiet hours run 11pm to 7am.".into(),
                from: None,
                source: None,
            },
            100,
            "human:mira",
        ),
        Act::new(
            ActKind::Question {
                text: "Who looks after the allotment?".into(),
                proposal: None,
            },
            101,
            "human:mira",
        ),
        Act::new(
            ActKind::Silence {
                about: "who cooks on a wednesday".into(),
                rationale: "it would turn a kindness into a duty".into(),
            },
            102,
            "human:mira",
        ),
    ])
    .derive();
    // All three kinds count as done, not just the commitments — otherwise
    // resuming re-offers every question somebody already answered.
    assert_eq!(
        remaining(&run, &canon, &Seen::default()),
        vec![1],
        "only the bikes rule is left"
    );

    // And resuming twice cannot write anything twice.
    let after = Log::from_acts(
        canon
            .active()
            .map(|c| {
                Act::new(
                    ActKind::Assert {
                        text: c.text().to_string(),
                        from: None,
                        source: None,
                    },
                    c.asserted_at(),
                    c.actor().to_string(),
                )
            })
            .chain(std::iter::once(Act::new(
                ActKind::Assert {
                    text: "Bikes live in the hall.".into(),
                    from: None,
                    source: None,
                },
                200,
                "human:mira",
            )))
            .collect::<Vec<_>>(),
    )
    .derive();
    assert!(remaining(&run, &after, &Seen::default())
        .iter()
        .all(|i| *i != 1));
}

#[test]
fn a_candidate_already_declined_is_never_offered_again() {
    // The canon answers for what was ACCEPTED. Without the seen set nothing
    // answers for what was turned down, so re-pointing at the same feed asks
    // again — every morning — about the rule you already said no to.
    let mut run = in_flight(Vec::new(), Vec::new());
    run.candidates = vec![
        candidate("Bikes live in the hall."),
        candidate("Quiet hours begin at 10pm."),
    ];
    run.kept = vec![0, 1];
    let canon = canon_core::Log::default().derive();

    let d = std::env::temp_dir().join("canon-draft-declined");
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let mut seen = Seen::load(&d);
    seen.record("Quiet hours begin at 10pm.", crate::seen::Why::Rejected)
        .unwrap();

    assert_eq!(remaining(&run, &canon, &seen), vec![0]);
    // And it survives the process that recorded it.
    assert_eq!(remaining(&run, &canon, &Seen::load(&d)), vec![0]);
}

#[test]
fn text_with_no_blank_line_still_chunks() {
    // **Measured before the ceiling existed:** 500 CSV rows became ONE chunk
    // of 15,279 characters and 500 log lines one of 18,389, each sent to the
    // model as a single completion — a 2 MB log would have been one prompt.
    // `CHUNK_TARGET` was a flush threshold with nothing above it, and text
    // with no blank line and no heading never reached a boundary at all.
    for (name, text) in [
        (
            "csv",
            (0..500)
                .map(|i| format!("rule-{i},owner-{i},2024,active\n"))
                .collect::<String>(),
        ),
        (
            "log",
            (0..500)
                .map(|i| format!("10:{:02} event {i} policy 3.1 evaluated\n", i % 60))
                .collect::<String>(),
        ),
    ] {
        let chunks = chunk_text("probe", &text);
        let biggest = chunks
            .iter()
            .map(|c| c.text.chars().count())
            .max()
            .unwrap_or(0);
        assert!(chunks.len() > 1, "{name}: {} chunk(s)", chunks.len());
        assert!(
            biggest < CHUNK_TARGET * 2,
            "{name}: biggest chunk is {biggest} chars"
        );
        // Every chunk is a contiguous run of whole lines, so a citation is
        // still a slice of the source.
        for c in &chunks {
            assert!(!c.text.is_empty());
        }
    }
}

#[test]
fn one_line_longer_than_the_target_is_left_whole() {
    // There is no boundary inside it. Cutting anyway would put a citation
    // across two passages, which is the one thing `cite` cannot express.
    let text = format!("{}\n", "word ".repeat(CHUNK_TARGET));
    let chunks = chunk_text("probe", &text);
    assert_eq!(chunks.len(), 1, "{} chunk(s)", chunks.len());
}

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_run_written_with_several_readings_still_reads() {
    // Runs recorded while `--samples` existed carry `samples` and a `sample`
    // on each candidate. Neither is read any more, and neither may refuse the
    // file: `--resume` and `--replay` still open them.
    let old = serde_json::json!({
        "schema": "canon-draft-run/v1",
        "at": 1, "endpoint": "http://x/v1", "model": "primary", "profile": "house",
        "sources": ["house.md"],
        "chunks": [{"id": 0, "source": "house.md:1-1", "text": "Quiet after ten."}],
        "candidates": [{
            "text": "Quiet after ten.", "quote": "Quiet after ten.",
            "chunk": 0, "source": "house.md:1-1", "sample": 2
        }],
        "dropped": [], "duplicates": [], "kept": [0], "tensions": [],
        "samples": 3
    });
    let run = serde_json::from_value::<DraftRun<String>>(old)
        .unwrap()
        .bound()
        .unwrap();
    assert_eq!(run.candidates.len(), 1);
    assert_eq!(run.kept, vec![0]);
}

// ── being pointed somewhere, and coming back empty ──────────

#[test]
fn from_with_no_paths_does_not_answer_with_the_command_just_run() {
    // `canon draft --from --dry-run` used to print "nothing to draft from —
    // `canon draft --from <paths>`", which is the command the person had just
    // run with the mistake still in it.
    let message = read_sources(&args(&["--from", "--dry-run"]))
        .err()
        .expect("no paths given");
    assert!(message.contains("needs at least one path"), "{message}");
}

#[test]
fn an_empty_folder_is_a_different_mistake_from_no_folder() {
    // Three questions used to get one answer. A folder that exists and holds
    // nothing is not the same as never having been pointed anywhere, and
    // telling someone to run `--from <paths>` when they just did is a dead
    // end.
    let d = scratch("draft-empty-folder");
    std::fs::create_dir_all(&d).unwrap();
    let pointed = d.to_string_lossy().to_string();
    let message = read_sources(&args(&["--from", &pointed]))
        .err()
        .expect("nothing in there");
    assert!(message.contains("nothing readable in"), "{message}");
    assert!(message.contains(&pointed), "{message}");

    // And pointed nowhere at all still says how to point.
    let nowhere = read_sources(&args(&["--dry-run"]))
        .err()
        .expect("pointed nowhere");
    assert!(nowhere.contains("nothing to draft from"), "{nowhere}");
}

#[test]
fn a_folder_of_scraps_says_it_was_the_passages_not_the_folder() {
    // A shopping list is readable. It just has nothing in it long enough to
    // check a rule against, and "nothing readable in those sources" sent the
    // person back to a folder that was never the problem.
    let d = scratch("draft-scraps");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("todo.md"), "milk\neggs\n").unwrap();
    let got = read_sources(&args(&["--from", &d.to_string_lossy()])).unwrap();
    assert_eq!(got.sources.len(), 1, "the file itself reads fine");
    assert!(chunk_text("todo.md", &got.sources[0].text).is_empty());

    let said = nothing_long_enough(got.sources.len());
    assert!(said.contains("1 source(s) read"), "{said}");
    assert!(said.contains(&CHUNK_MIN.to_string()), "{said}");
}

#[test]
fn a_prompt_nobody_can_answer_is_never_asked() {
    // The guard exists so a folder is not silently a bill. It must not become
    // a hang: an agent on the MCP surface, a pipeline, and `--from -` (which
    // has already eaten stdin) all arrive with nothing able to type `y`.
    let big = CONFIRM_ABOVE + 1;
    assert!(!needs_asking(&args(&["--dry-run"]), big, false));
    // On a terminal it is asked — unless the person already answered.
    assert!(needs_asking(&args(&["--dry-run"]), big, true));
    assert!(!needs_asking(&args(&["--dry-run", "--yes"]), big, true));
    // And a small run is never worth interrupting anybody for.
    assert!(!needs_asking(&args(&["--dry-run"]), CONFIRM_ABOVE, true));
}

#[test]
fn emphasis_comes_out_of_the_text_and_symbols_stay_whole() {
    // Pilot 2 copied `**build_self_manifest must derive…**` into a rule. The
    // stars are the passage's markup, not the rule's words; the identifier's
    // own underscores are its words.
    assert_eq!(
        strip_emphasis("**build_self_manifest must derive provider.name via size_gb.**"),
        "build_self_manifest must derive provider.name via size_gb."
    );
    assert_eq!(
        strip_emphasis("Quiet hours run __11pm__ to 7am."),
        "Quiet hours run 11pm to 7am."
    );
    assert_eq!(
        strip_emphasis("*Mornings are protected.*"),
        "Mornings are protected."
    );
    // Inside backticks nothing moves: a symbol is quoted as written.
    assert_eq!(
        strip_emphasis("Set `**kwargs` on `__init__`."),
        "Set `**kwargs` on `__init__`."
    );
    // A lone doubled marker is not emphasis, and half of it is not removed.
    assert_eq!(
        strip_emphasis("x ** 2 is the square."),
        "x ** 2 is the square."
    );
    // One inside a word is a word.
    assert_eq!(
        strip_emphasis("size_gb is an alias."),
        "size_gb is an alias."
    );
}

#[test]
fn resume_offers_every_finished_run_oldest_first_and_never_a_checkpoint() {
    // While an eighty-minute import ran, `--resume` opened its half-written
    // `.partial.json` — extension `json`, started later, sorted last — and
    // hid the finished run beside it. And with two finished runs it offered
    // only the newest, stranding the older one's candidates.
    let dir = scratch("canon-draft-resume-runs");
    let runs = dir.join(RUNS_DIR);
    std::fs::create_dir_all(&runs).unwrap();
    for name in ["100.json", "200.json", "300.partial.json"] {
        std::fs::write(runs.join(name), "{}").unwrap();
    }
    let (found, partial) = runs_to_resume(&dir, None).unwrap();
    let names = |v: &[std::path::PathBuf]| -> Vec<String> {
        v.iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    };
    assert_eq!(names(&found), ["100.json", "200.json"]);
    assert_eq!(names(&partial), ["300.partial.json"]);

    // Naming one picks it: by file name, by the timestamp alone, or by any
    // tail of the path.
    let (found, _) = runs_to_resume(&dir, Some("200.json")).unwrap();
    assert_eq!(names(&found), ["200.json"]);
    let (found, _) = runs_to_resume(&dir, Some("100")).unwrap();
    assert_eq!(names(&found), ["100.json"]);
    assert!(runs_to_resume(&dir, Some("999.json")).is_err());
    // A checkpoint cannot be picked by name either.
    assert!(runs_to_resume(&dir, Some("300.partial.json")).is_err());
}

// ── a failed run is finished from its extraction ────────────

#[test]
fn continue_finishes_a_failed_run_without_reading_a_passage_again() {
    // The Commonwealth notes load read 1,168 passages in 3h25m and lost the
    // run to one runaway reading in `support`. Its 1,745 candidates were on
    // disk and nothing could use them: a real run keeps no tape, so `--replay`
    // refused it, and every passage was already marked read.
    let dir = scratch("canon-continue-finishes");
    let chunks = chunk_text("house.md", DOC);
    let mut failed = in_flight(
        chunks.clone(),
        vec![
            cited(
                &chunks,
                "Quiet hours run from 11:00 PM until 7:00 AM.",
                "Quiet hours run from 11:00 PM until 7:00 AM.",
            ),
            cited(
                &chunks,
                "The kitchen must be cleaned by whoever used it.",
                "The kitchen must be cleaned by whoever used it",
            ),
        ],
    );
    failed.failed = Some("support: the endpoint refused (HTTP 503): deadline exceeded".into());
    let reading =
        |v: &str, of: &str, c: &str| json!({"value": v, "unit": "", "of": of, "canonical": c});
    let quiet = json!([
        reading("11:00 PM", "quiet hours start", "23:00"),
        reading("7:00 AM", "quiet hours end", "07:00")
    ]);
    let mock = Mock::spawn(vec![
        (
            200,
            completion(
                &json!({"rules": [
                    {"n": 1, "quantities": quiet},
                    {"n": 2, "quantities": quiet},
                    {"n": 3, "quantities": []},
                    {"n": 4, "quantities": []}
                ]})
                .to_string(),
            ),
        ),
        (200, completion(&json!({"groups": []}).to_string())),
    ]);
    let code = continue_with(
        &dir,
        Profile::House,
        failed,
        "failed.json",
        mock.client(),
        &mut Seen::preview(&dir),
        &[],
    );
    assert_eq!(code, 0);
    let asked = mock.requests();
    assert_eq!(
        asked.len(),
        2,
        "support and dedupe, no extraction call: {asked:#?}"
    );
    let system = asked[0]["messages"][0]["content"]
        .as_str()
        .unwrap_or_default();
    assert!(system.starts_with("You list the quantities"), "{system}");

    let runs = runs_in(&dir);
    assert_eq!(runs.len(), 1, "{runs:?}");
    let got =
        read_run(&std::fs::read_to_string(dir.join(RUNS_DIR).join(&runs[0])).unwrap()).unwrap();
    assert!(got.failed.is_none(), "{:?}", got.failed);
    assert_eq!(got.chunks.len(), 2);
    assert_eq!(got.candidates.len(), 2);
    assert_eq!(got.kept.len(), 2);
    let from = got
        .continued_from
        .expect("a continued run names where its extraction came from");
    assert!(
        from.starts_with("failed.json (failed in `support`"),
        "{from}"
    );
}

#[test]
fn continue_refuses_a_run_that_finished() {
    let dir = scratch("canon-continue-refuses-finished");
    let finished = in_flight(
        chunk_text("house.md", DOC),
        vec![candidate("Quiet hours start at 11 PM.")],
    );
    let mock = Mock::spawn(Vec::new());
    let code = continue_with(
        &dir,
        Profile::House,
        finished,
        "done.json",
        mock.client(),
        &mut Seen::preview(&dir),
        &[],
    );
    assert_ne!(code, 0);
    assert!(mock.requests().is_empty());
}

#[test]
fn every_recorded_run_here_reads_back_with_its_quotes_in_their_passages() {
    // Runs written before 2026-08-26 kept their quotes with line breaks
    // collapsed; binding finds those word for word and keeps the passage's
    // own bytes. A run that will not bind is one whose quotes are not in its
    // passages, and nothing in this repository should be one.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut stack = vec![root];
    let mut read = 0;
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if p.extension().is_none_or(|x| x != "json") {
                continue;
            }
            let raw = std::fs::read_to_string(&p).unwrap();
            if !raw.contains(RUN_SCHEMA) {
                continue;
            }
            let run = read_run(&raw).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            for c in &run.candidates {
                assert!(run.chunks[c.chunk].text.contains(c.quote.as_str()));
            }
            read += 1;
        }
    }
    assert!(read >= 20, "found only {read} runs");
}

/// The draft runs the demo and the bar read, and the table each one's judge
/// answers from.
const JUDGED_RUNS: [(&str, &str); 3] = [
    (
        "maple-house/runs/demo-tape/run.json",
        "maple-house-demo-tape",
    ),
    (
        "founding/runs/pod-27b/sweep/run-1788143950.json",
        "founding-pod-27b-sweep",
    ),
    (
        "founding/runs/qwen-27b/run-1787735501.json",
        "founding-qwen-27b",
    ),
];

/// The recorded judge and embed commands for a fixture run.
fn recorded(name: &str) -> (String, String) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/judge");
    let at = |f: &str| fixtures.join(f).display().to_string();
    (
        format!(
            "python3 {} {}",
            at("fake-judge"),
            at(&format!("draft/{name}.json"))
        ),
        format!(
            "python3 {} {}",
            at("fake-embed"),
            at(&format!("draft/{name}.vectors.json"))
        ),
    )
}

/// A canon directory configured with a fixture run's recorded judge and vectors.
fn configured_for(name: &str) -> std::path::PathBuf {
    let dir = scratch(&format!("canon-recorded-{name}"));
    let (judge, embed) = recorded(name);
    crate::config::Config::write(&dir, crate::config::Key::Judge, &judge).unwrap();
    crate::config::Config::write(&dir, crate::config::Key::Embed, &embed).unwrap();
    dir
}

/// Re-record the tension stage of the fixture runs with a recorded judge and
/// recorded vectors, leaving every other stage as it was recorded.
///
/// The judge is `fixtures/judge/fake-judge` over `fixtures/judge/draft/<run>`:
/// `conflicts` for each pair the run's batched model comparison proposed,
/// `unrelated` for any other. The vectors are Qwen3-Embedding-0.6B's, as int8
/// (scripts/record-vectors.py), read by `fixtures/judge/fake-embed`. What the
/// re-recorded run then holds is that model's verdicts on the pairs the
/// shortlist reaches, so the bar scores the shortlist's reach under them.
#[test]
#[ignore = "rewrites fixture runs: cargo test --bin canon rerecord_judged_runs -- --ignored"]
fn rerecord_judged_runs() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    for (run_path, name) in JUDGED_RUNS {
        let path = fixtures.join(run_path);
        let mut run: DraftRun<String> =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let dir = configured_for(name);
        let (found, pairs, unjudged) = judged(&dir, &run.candidates, &run.kept);
        assert!(unjudged.is_empty(), "{name}: {unjudged:?}");
        (run.tensions, run.tension_pairs, run.tension_unjudged) = (found, pairs, unjudged);
        std::fs::write(&path, serde_json::to_string_pretty(&run).unwrap()).unwrap();
    }
}

/// Of the batched model's tensions (each fixtures/judge/draft table), how many
/// a sweep's shortlist reaches at K, by words, by meaning alone (the recorded
/// vectors), and by both as shipped. Pinned, so the curve `similar::K_SWEEP`
/// is chosen from stays the one the fixtures give.
#[test]
fn the_shortlist_reaches_what_the_recall_table_says() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut table = String::new();
    for (run_path, name) in JUDGED_RUNS {
        let raw = std::fs::read_to_string(fixtures.join(run_path)).unwrap();
        let run: DraftRun<String> = serde_json::from_str(&raw).unwrap();
        let ids: Vec<String> = (0..run.kept.len()).map(|p| p.to_string()).collect();
        let rules: Vec<crate::similar::Rule> = (run.kept.iter().zip(&ids))
            .filter(|(i, _)| run.candidates[**i].kind.bears())
            .map(|(i, id)| crate::similar::Rule {
                id,
                text: &run.candidates[*i].text,
                area: None,
                status: "proposed",
                principle: false,
            })
            .collect();
        let raw = std::fs::read_to_string(fixtures.join(format!("judge/draft/{name}.json")));
        let old: serde_json::Value = serde_json::from_str(&raw.unwrap()).unwrap();
        let old: Vec<(&str, &str)> = (old["pairs"].as_array().unwrap().iter())
            .map(|p| (p["new"].as_str().unwrap(), p["old"].as_str().unwrap()))
            .collect();
        let silence = std::time::Duration::from_secs(60);
        let meaning = crate::judge::embed(&recorded(name).1, &rules, silence).unwrap();
        let reached = |pairs: Vec<(usize, usize)>| {
            let texts: std::collections::BTreeSet<(&str, &str)> = (pairs.into_iter())
                .flat_map(|(a, b)| {
                    [
                        (rules[a].text, rules[b].text),
                        (rules[b].text, rules[a].text),
                    ]
                })
                .collect();
            old.iter().filter(|p| texts.contains(*p)).count()
        };
        let at = |id: &str| rules.iter().position(|r| r.id == id).unwrap();
        for k in [5, 10, 20] {
            let shipped = |m| {
                let (pairs, _) = crate::similar::shortlist(&rules, &rules, k, &[], |_, _| false, m);
                pairs
                    .iter()
                    .map(|(a, b)| (at(a.id), at(b.id)))
                    .collect::<Vec<_>>()
            };
            let meant = (0..rules.len())
                .flat_map(|i| {
                    let near = crate::similar::by_meaning(&meaning, i);
                    near.into_iter()
                        .filter(move |j| *j != i)
                        .take(k)
                        .map(move |j| (i, j))
                })
                .collect();
            let union = shipped(Some(&meaning));
            table.push_str(&format!(
                "{name} K={k}: words {}, meaning {}, both {} of {} at {} pairs\n",
                reached(shipped(None)),
                reached(meant),
                reached(union.clone()),
                old.len(),
                union.len()
            ));
        }
    }
    println!("{table}");
    assert_eq!(table, RECALL_TABLE);
}

const RECALL_TABLE: &str = "\
maple-house-demo-tape K=5: words 6, meaning 10, both 11 of 12 at 248 pairs
maple-house-demo-tape K=10: words 9, meaning 11, both 11 of 12 at 442 pairs
maple-house-demo-tape K=20: words 10, meaning 11, both 11 of 12 at 724 pairs
founding-pod-27b-sweep K=5: words 67, meaning 86, both 101 of 283 at 1991 pairs
founding-pod-27b-sweep K=10: words 93, meaning 112, both 130 of 283 at 3997 pairs
founding-pod-27b-sweep K=20: words 134, meaning 152, both 180 of 283 at 7845 pairs
founding-qwen-27b K=5: words 11, meaning 12, both 15 of 79 at 2030 pairs
founding-qwen-27b K=10: words 15, meaning 18, both 21 of 79 at 4112 pairs
founding-qwen-27b K=20: words 21, meaning 32, both 36 of 79 at 7993 pairs
";
