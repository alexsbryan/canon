// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a gated write says, in what order, through the real binary.
//!
//! Every governance verb used to print its success line and only then ask
//! the fold whether the act had applied, so a refused grant read
//! `agent:claude holds repo.defaults` before it read `NOT APPLIED`. An agent
//! or a script reading the headline took the wrong lesson. This pins the
//! order for every gated verb in one table, so a verb added later cannot
//! skip it — and pins the other half: an act that took only because the
//! scope was still open says so on the line that reports it.

use std::path::{Path, PathBuf};
use std::process::Command;

fn fresh(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("canon-refusal-bar-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let canon = dir.join(".canon");
    let (code, out) = canon_as(
        &canon,
        "human:setup",
        &["init", "--profile", "house", "--open"],
    );
    assert_eq!(code, 0, "{out}");
    canon
}

/// Run one verb as one actor. Stdout and stderr, and the exit code.
fn canon_as(dir: &Path, actor: &str, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_canon"))
        .args(args)
        .env("CANON_DIR", dir)
        .env("CANON_ACTOR", actor)
        .output()
        .expect("canon runs");
    (
        out.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// The id on a write's first line, `can-…`.
fn id_of(out: &str) -> String {
    out.split_whitespace()
        .find(|w| w.starts_with("can-"))
        .unwrap_or_else(|| panic!("no id in: {out}"))
        .trim_end_matches(';')
        .to_string()
}

#[test]
fn a_refused_act_leads_with_not_applied_on_every_gated_verb() {
    let dir = fresh("refused");
    // Sam founds the house and writes two rules; a second passes so the
    // gate is shut when Ola, in charge of nothing, tries each verb.
    let (c, out) = canon_as(&dir, "human:sam", &["grant", "human:sam", "house"]);
    assert_eq!(c, 0, "{out}");
    let (_, a) = canon_as(
        &dir,
        "human:sam",
        &["add", "Quiet after eleven.", "--scope", "house"],
    );
    let (_, b) = canon_as(
        &dir,
        "human:sam",
        &["add", "Bikes in the hall.", "--scope", "house"],
    );
    let (a, b) = (id_of(&a), id_of(&b));
    let (_, g) = canon_as(&dir, "human:sam", &["log"]);
    let grant_id = g
        .lines()
        .find(|l| l.starts_with("can-") && l.contains("grant"))
        .map(|l| l.split_whitespace().next().unwrap().to_string())
        .expect("the grant is in the log");
    std::thread::sleep(std::time::Duration::from_millis(1100));

    let verbs: Vec<Vec<&str>> = vec![
        vec!["grant", "human:ola", "house"],
        vec!["withdraw", "human:sam", "house"],
        vec!["policy", "set", "consent", "--scope", "house"],
        vec!["ratification", "set", "consent:7d", "--scope", "house"],
        vec!["accept", &a, &b, "-m", "both"],
        vec!["dismiss", &a, &b],
        vec![
            "decide",
            "the hall",
            "--outcome",
            "supported",
            "--authority",
            "act",
        ],
        vec!["undo", &grant_id, "-m", "no"],
        vec!["allot", "house", "--named", "drill,ladder"],
        vec![
            "allocation",
            "set",
            "rotation",
            "--scope",
            "house",
            "--order",
            "holders",
            "--per",
            "7",
        ],
    ];
    for v in &verbs {
        let (code, out) = canon_as(&dir, "human:ola", v);
        let first = out.lines().next().unwrap_or_default();
        assert_eq!(code, 1, "`canon {}` exit: {out}", v.join(" "));
        assert!(
            first.starts_with("NOT APPLIED: "),
            "`canon {}` led with `{first}`, not with NOT APPLIED:\n{out}",
            v.join(" ")
        );
        assert!(
            out.contains("on the record as can-"),
            "`canon {}` did not name the act:\n{out}",
            v.join(" ")
        );
    }
}

#[test]
fn a_retraction_without_standing_is_a_proposal_the_holder_approves() {
    // An agent may propose a rule but used to be refused a retraction, and
    // `canon approve` on the refused act answered "no commitment matching",
    // so the holder retyped every one and its reason.
    let dir = fresh("retract");
    canon_as(&dir, "human:sam", &["grant", "human:sam", "house"]);
    let (_, a) = canon_as(
        &dir,
        "human:sam",
        &["add", "Quiet after eleven.", "--scope", "house"],
    );
    let a = id_of(&a);
    std::thread::sleep(std::time::Duration::from_millis(1100));

    let (code, out) = canon_as(&dir, "agent:claude", &["retract", &a, "-m", "a duplicate"]);
    assert_eq!(code, 0, "{out}");
    let first = out.lines().next().unwrap_or_default();
    assert!(
        first.starts_with("PROPOSED, not yet applied — needs"),
        "led with `{first}`:\n{out}"
    );
    assert!(!out.contains("retracted can-"), "no success line:\n{out}");
    let proposal = out
        .lines()
        .find(|l| l.contains("canon approve"))
        .and_then(|l| l.split_whitespace().last())
        .expect("names the act to approve")
        .to_string();

    let (_, listed) = canon_as(&dir, "human:sam", &["list"]);
    assert!(listed.contains(&format!("{proposal}  retract")), "{listed}");
    assert!(listed.contains("a duplicate"), "{listed}");

    let (code, out) = canon_as(&dir, "human:sam", &["approve", &proposal]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(&format!("repealed {a} since")), "{out}");
    let (_, why) = canon_as(&dir, "human:sam", &["why", &a]);
    assert!(why.contains("repealed"), "{why}");
    assert!(
        why.contains("agent:claude proposed repealing it: a duplicate"),
        "{why}"
    );
}

#[test]
fn a_change_to_how_a_scope_decides_can_be_approved_by_name() {
    // Its own hint said `canon approve <id>`, and approve resolved only
    // commitments.
    let dir = fresh("ratify");
    canon_as(&dir, "human:sam", &["grant", "human:sam", "house"]);
    canon_as(&dir, "human:sam", &["grant", "human:dana", "house"]);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    canon_as(
        &dir,
        "human:sam",
        &["ratification", "set", "threshold:2/1", "--scope", "house"],
    );
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let (_, out) = canon_as(
        &dir,
        "human:sam",
        &["ratification", "set", "consent:7d", "--scope", "house"],
    );
    let proposal = out
        .lines()
        .find(|l| l.contains("canon approve"))
        .and_then(|l| l.split_whitespace().last())
        .unwrap_or_else(|| panic!("a change under threshold:2/1 waits:\n{out}"))
        .to_string();
    let (code, out) = canon_as(&dir, "human:dana", &["approve", &proposal]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("in force since"), "{out}");
}

#[test]
fn an_act_that_took_while_open_says_so() {
    let dir = fresh("open");
    // The first grant in any canon takes because nothing predates it.
    let (code, out) = canon_as(&dir, "human:sam", &["grant", "human:sam", "house"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("human:sam is in charge of house"), "{out}");
    assert!(
        out.contains("applied while open: no grant over house predates this act"),
        "{out}"
    );
    assert!(out.contains("given by human:sam"), "{out}");

    // A rule written right after says how it came to be in force rather
    // than a bare "in force" — the founding-script case, on the act itself.
    let (code, out) = canon_as(
        &dir,
        "human:sam",
        &["add", "Quiet after eleven.", "--scope", "house"],
    );
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("in force — "), "{out}");
    assert!(
        out.contains("nobody was in charge of house before this was written; it was open")
            || out.contains("sam is in charge of house"),
        "{out}"
    );
}

#[test]
fn a_grant_names_its_granter_and_says_when_it_leaves_you_out() {
    let dir = fresh("granter");
    // The git-name case: the person acts as one label and seats another.
    let (code, out) = canon_as(&dir, "human:Alex Bryan", &["grant", "human:alex", "house"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("given by human:Alex Bryan"), "{out}");
    assert!(
        out.contains("human:Alex Bryan is not in charge of house"),
        "{out}"
    );
    assert!(out.contains("waiting on human:alex"), "{out}");

    // Granting yourself says no such thing.
    let dir = fresh("self");
    let (_, out) = canon_as(&dir, "human:sam", &["grant", "human:sam", "house"]);
    assert!(!out.contains("does not hold"), "{out}");
}

#[test]
fn who_names_both_rules_by_name() {
    let dir = fresh("who");
    canon_as(&dir, "human:sam", &["grant", "human:sam", "house"]);
    let (code, out) = canon_as(
        &dir,
        "human:sam",
        &["ratification", "set", "consent:7d", "--scope", "house"],
    );
    assert_eq!(code, 0, "{out}");
    let (code, out) = canon_as(&dir, "human:sam", &["who", "house.kitchen"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("how rules pass here: `consent:7d` — set "),
        "{out}"
    );
    assert!(
        out.contains("how actions are judged here: `default`"),
        "{out}"
    );
    assert!(!out.contains("decided under:"), "{out}");
}

/// `canon review` decides as a person at a terminal. Run from a pipe (as
/// every test, script and agent shell runs it) or as an agent, it refuses
/// in one line and writes nothing; `--json` still reads.
#[test]
fn review_refuses_without_a_terminal_and_for_an_agent() {
    let dir = fresh("review");
    let (c, out) = canon_as(&dir, "human:sam", &["grant", "human:sam", "house"]);
    assert_eq!(c, 0, "{out}");
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let (c, out) = canon_as(
        &dir,
        "agent:x",
        &["add", "Quiet after eleven.", "--scope", "house"],
    );
    assert_eq!(c, 0, "{out}");
    let before = std::fs::read_to_string(dir.join("acts.jsonl")).unwrap();

    let (code, out) = canon_as(&dir, "human:sam", &["review"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("terminal"), "{out}");
    assert_eq!(out.trim().lines().count(), 1, "one line: {out}");

    let (code, out) = canon_as(&dir, "agent:x", &["review"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("agent:x") && out.contains("not one"), "{out}");

    assert_eq!(
        std::fs::read_to_string(dir.join("acts.jsonl")).unwrap(),
        before
    );
    let (code, out) = canon_as(&dir, "human:sam", &["review", "--json"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Quiet after eleven."), "{out}");
}

#[test]
fn why_explains_a_silence_the_log_names() {
    // The log prints the silence's id; `why` used to answer "no record
    // matching", because it resolved commitments and questions only. A
    // silence is a record too, and the reason is the useful part.
    let dir = fresh("why-silence");
    let (code, out) = canon_as(
        &dir,
        "human:sam",
        &[
            "silence",
            "a chore rota",
            "-m",
            "It would turn a kindness into a duty.",
        ],
    );
    assert_eq!(code, 0, "{out}");
    let id = id_of(&out);
    let (code, out) = canon_as(&dir, "human:sam", &["why", &id]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("unwritten on purpose"), "{out}");
    assert!(
        out.contains("It would turn a kindness into a duty."),
        "{out}"
    );
    assert!(out.contains("written"), "{out}");
}

#[test]
fn a_rule_added_before_anyone_holds_the_canon_says_it_took_while_open() {
    // The second canon set's Sam added a rule to a canon nobody held, and
    // heard a bare "in force" beside the three-nights rule; `canon who` said
    // it was open, and the log's `ratify standing` act explained it. The
    // headline is the act's, and the founding case is the one it exists for.
    let dir = fresh("open-add");
    let (code, out) = canon_as(&dir, "human:sam", &["add", "Quiet after eleven."]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("in force — "), "{out}");
    assert!(out.contains("nobody was in charge of"), "{out}");
    assert!(out.contains("it was open"), "{out}");
}

#[test]
fn check_about_alone_is_the_command_the_silence_prints() {
    // `canon silence` prints `canon check --about "…"` as the way to see it
    // is not a gap; the check demanded a proposal and exited 2 with its
    // usage, so the tool's own advice did not run.
    let dir = fresh("check-about");
    let (code, out) = canon_as(&dir, "human:sam", &["add", "Quiet after eleven."]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = canon_as(
        &dir,
        "human:sam",
        &[
            "silence",
            "a chore rotation",
            "-m",
            "It would turn a kindness into a duty.",
        ],
    );
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("canon check --about \"a chore rotation\""),
        "the silence no longer prints the check: {out}"
    );
    let (code, out) = canon_as(&dir, "human:sam", &["check", "--about", "a chore rotation"]);
    // There is no model endpoint here: a check that runs gets as far as
    // saying so (exit 3), never the usage refusal.
    assert_eq!(code, 3, "{out}");
    assert!(!out.contains("usage: canon check"), "{out}");
}
