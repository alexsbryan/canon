// SPDX-License-Identifier: AGPL-3.0-or-later
//! `canon close`, through the real binary: one silence and one repeal per
//! live rule, all or nothing, refused writes into a closed area, one undo to
//! reopen it, `why` on what lapsed, and stragglers a merge brings in.

use std::path::{Path, PathBuf};
use std::process::Command;

fn fresh(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("canon-close-bar-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let canon = dir.join(".canon");
    let (code, out) = canon_as(&canon, "human:sam", &["init", "--profile", "house"]);
    assert_eq!(code, 0, "{out}");
    // Sam's seat must predate what follows, or every act takes while open.
    tick();
    canon
}

fn tick() {
    std::thread::sleep(std::time::Duration::from_millis(1100));
}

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

fn sam(dir: &Path, args: &[&str]) -> String {
    let (code, out) = canon_as(dir, "human:sam", args);
    assert_eq!(code, 0, "{args:?}: {out}");
    out
}

fn id_of(out: &str) -> String {
    out.split_whitespace()
        .find(|w| w.starts_with("can-"))
        .unwrap_or_else(|| panic!("no id in: {out}"))
        .to_string()
}

fn acts(dir: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(dir.join("acts.jsonl"))
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn status(dir: &Path, id: &str) -> String {
    let out = sam(dir, &["list", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["commitments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id)
        .map(|c| c["status"]["status"].as_str().unwrap().to_string())
        .unwrap_or_else(|| panic!("{id} not in {out}"))
}

#[test]
fn close_writes_one_silence_and_a_repeal_per_live_rule_and_proposal() {
    let dir = fresh("writes");
    let one = id_of(&sam(&dir, &["add", "one", "--area", "house.work"]));
    let two = id_of(&sam(&dir, &["add", "two", "--area", "house.work.deep"]));
    let other = id_of(&sam(&dir, &["add", "other", "--area", "house.kitchen"]));
    // Ola is in charge of nothing: her add waits on Sam.
    let (_, out) = canon_as(
        &dir,
        "human:ola",
        &["add", "pending", "--area", "house.work"],
    );
    let pending = id_of(&out);
    assert_eq!(status(&dir, &pending), "proposed");
    tick();
    let before = acts(&dir).len();

    let out = sam(&dir, &["close", "house.work", "-m", "the branch merged"]);
    assert!(out.contains("3 rule(s) and proposal(s) retracted"), "{out}");
    let written = &acts(&dir)[before..];
    let ops: Vec<&str> = written.iter().map(|a| a["op"].as_str().unwrap()).collect();
    assert_eq!(
        ops,
        ["silence", "retract", "retract", "retract"],
        "{written:?}"
    );
    let marker = written[0]["id"].as_str().unwrap();
    assert_eq!(written[0]["about"], "area house.work");
    for r in &written[1..] {
        let why = r["rationale"].as_str().unwrap();
        assert!(
            why.contains(marker) && why.contains("the branch merged"),
            "{why}"
        );
    }
    // Every act it wrote is one a v4 reader folds.
    assert!(written.iter().all(|a| a["v"].as_u64().unwrap() <= 4));

    for id in [&one, &two, &pending] {
        assert_eq!(status(&dir, id), "retracted", "{id}");
    }
    assert_eq!(status(&dir, &other), "active");
    let list = sam(&dir, &["list"]);
    assert!(!list.contains(&one) && !list.contains(&pending), "{list}");
    assert!(list.contains(&other), "{list}");
}

#[test]
fn close_is_all_or_nothing_and_says_who_can() {
    let dir = fresh("all-or-nothing");
    sam(&dir, &["give", "human:ola", "house.work.mine"]);
    tick();
    let (_, out) = canon_as(
        &dir,
        "human:ola",
        &["add", "hers", "--area", "house.work.mine"],
    );
    let hers = id_of(&out);
    let his = id_of(&sam(&dir, &["add", "his", "--area", "house.work"]));
    tick();
    let before = acts(&dir).len();
    let (code, out) = canon_as(&dir, "human:ola", &["close", "house.work", "-m", "done"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("nothing written"), "{out}");
    assert!(out.contains(&his) && out.contains("sam"), "{out}");
    assert_eq!(acts(&dir).len(), before, "a refused close wrote something");
    assert_eq!(status(&dir, &hers), "active");
    // Her own area she may close.
    let (code, out) = canon_as(
        &dir,
        "human:ola",
        &["close", "house.work.mine", "-m", "done"],
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(status(&dir, &hers), "retracted");
}

#[test]
fn a_closed_area_refuses_add_amend_and_area_and_names_the_fix() {
    let dir = fresh("refuses");
    let out = sam(&dir, &["add", "kept", "--area", "house.kitchen"]);
    let kept = id_of(&out);
    sam(&dir, &["add", "gone", "--area", "house.work"]);
    tick();
    let marker = id_of(&sam(
        &dir,
        &["close", "house.work", "-m", "release shipped"],
    ));
    let before = acts(&dir).len();
    for args in [
        vec!["add", "new", "--area", "house.work.sub"],
        vec![
            "amend",
            kept.as_str(),
            "new words",
            "-m",
            "why",
            "--area",
            "house.work",
        ],
        vec!["area", kept.as_str(), "house.work"],
    ] {
        let (code, out) = canon_as(&dir, "human:sam", &args);
        assert_eq!(code, 2, "{args:?}: {out}");
        assert!(out.contains("is closed"), "{out}");
        assert!(
            out.contains("release shipped") && out.contains("sam"),
            "{out}"
        );
        assert!(
            out.contains("--area") && out.contains(&format!("canon undo {marker}")),
            "{out}"
        );
    }
    assert_eq!(acts(&dir).len(), before);
}

#[test]
fn undo_of_the_marker_reopens_the_area_in_one_act() {
    let dir = fresh("undo");
    let one = id_of(&sam(&dir, &["add", "one", "--area", "house.work"]));
    let two = id_of(&sam(&dir, &["add", "two", "--area", "house.work"]));
    tick();
    let marker = id_of(&sam(&dir, &["close", "house.work", "-m", "done"]));
    let before = acts(&dir).len();
    let out = sam(&dir, &["undo", &marker, "-m", "not done after all"]);
    assert!(out.contains("2 retract(s)"), "{out}");
    let written = &acts(&dir)[before..];
    assert_eq!(written.len(), 1, "{written:?}");
    assert_eq!(written[0]["op"], "revert");
    assert_eq!(written[0]["targets"].as_array().unwrap().len(), 3);
    assert_eq!(status(&dir, &one), "active");
    assert_eq!(status(&dir, &two), "active");
    sam(&dir, &["add", "three", "--area", "house.work"]);
}

#[test]
fn why_says_a_rule_lapsed_because_its_area_closed() {
    let dir = fresh("why");
    let one = id_of(&sam(&dir, &["add", "one", "--area", "house.work"]));
    tick();
    let marker = id_of(&sam(&dir, &["close", "house.work", "-m", "session over"]));
    let out = sam(&dir, &["why", &one]);
    assert!(
        out.contains("lapsed: area house.work was closed by"),
        "{out}"
    );
    assert!(out.contains(&marker) && out.contains("by sam"), "{out}");
    assert!(
        out.contains("reason the area was closed: session over"),
        "{out}"
    );
    assert!(out.contains(&format!("canon undo {marker}")), "{out}");
}

#[test]
fn a_rule_merged_into_a_closed_area_is_flagged_and_a_second_close_takes_only_it() {
    let dir = fresh("straggler");
    sam(&dir, &["add", "one", "--area", "house.work"]);
    // A branch written elsewhere, from the same history.
    let elsewhere = dir.parent().unwrap().join("elsewhere");
    let _ = std::fs::remove_dir_all(&elsewhere);
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::copy(dir.join("acts.jsonl"), elsewhere.join("acts.jsonl")).unwrap();
    std::fs::copy(dir.join("profile"), elsewhere.join("profile")).ok();
    let late = id_of(&sam(
        &elsewhere,
        &["add", "late", "--area", "house.work.sub"],
    ));
    tick();
    let marker = id_of(&sam(&dir, &["close", "house.work", "-m", "done"]));
    // The merge: the other branch's lines, appended.
    let here = std::fs::read_to_string(dir.join("acts.jsonl")).unwrap();
    let there = std::fs::read_to_string(elsewhere.join("acts.jsonl")).unwrap();
    let new: String = there
        .lines()
        .filter(|l| !here.contains(*l))
        .map(|l| format!("{l}\n"))
        .collect();
    std::fs::write(dir.join("acts.jsonl"), format!("{here}{new}")).unwrap();
    assert_eq!(status(&dir, &late), "active");

    let list = sam(&dir, &["list"]);
    assert!(list.contains("closed area house.work"), "{list}");
    assert!(
        list.contains(&late) && list.contains("canon close house.work"),
        "{list}"
    );

    let before = acts(&dir).len();
    let out = sam(&dir, &["close", "house.work", "-m", "again"]);
    assert!(out.contains("already closed"), "{out}");
    let written = &acts(&dir)[before..];
    let ops: Vec<&str> = written.iter().map(|a| a["op"].as_str().unwrap()).collect();
    assert_eq!(ops, ["retract"], "{written:?}");
    assert!(written[0]["rationale"].as_str().unwrap().contains(&marker));
    assert_eq!(status(&dir, &late), "retracted");
    assert!(!sam(&dir, &["list"]).contains("closed area"));
}

#[test]
fn a_canon_without_a_close_lists_as_it_did() {
    let dir = fresh("unchanged");
    sam(&dir, &["add", "one", "--area", "house.work"]);
    sam(&dir, &["silence", "the garden", "-m", "on purpose"]);
    let list = sam(&dir, &["list"]);
    assert!(!list.contains("closed area"), "{list}");
}
