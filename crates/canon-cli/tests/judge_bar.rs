// SPDX-License-Identifier: AGPL-3.0-or-later
//! The judge at `add`, `amend` and `conflicts`, through the real binary, with
//! a recorded judge (fixtures/judge/fake-judge) and no model.
//!
//! The replay is four supersedes from svrngs's ruling record: each replaced
//! rule sits among twelve other live rules, and adding the text that replaced
//! it must reach the judge with the replaced rule on the shortlist and come
//! back as one flag naming it.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn fixture() -> PathBuf {
    canon_contract::root().join("fixtures/judge")
}

/// The judge command: the recorded table, or `crash`.
fn judge(mode: &str) -> String {
    let script = fixture().join("fake-judge");
    let arg = match mode {
        "crash" => "crash".to_string(),
        _ => fixture().join("supersedes.json").display().to_string(),
    };
    format!("python3 {} {arg}", script.display())
}

fn fresh(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("canon-judge-bar-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let at = dir.join(".canon");
    let (code, out) = canon(&at, None, &["init", "--profile", "house"]);
    assert_eq!(code, 0, "{out}");
    at
}

/// Run one verb; `judge` is CANON_JUDGE, or none at all.
fn canon(dir: &Path, judge: Option<&str>, args: &[&str]) -> (i32, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_canon"));
    cmd.args(args)
        .env("CANON_DIR", dir)
        .env("CANON_ACTOR", "human:mira")
        .env_remove("CANON_JUDGE");
    if let Some(j) = judge {
        cmd.env("CANON_JUDGE", j);
    }
    let out = cmd.output().expect("canon runs");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code().unwrap_or(-1), text)
}

fn added(dir: &Path, judge: Option<&str>, text: &str) -> (String, String) {
    let (code, out) = canon(dir, judge, &["add", text]);
    assert_eq!(code, 0, "add wrote nothing:\n{out}");
    let id = out.split_whitespace().next().unwrap().to_string();
    (id, out)
}

fn table() -> Value {
    let raw = std::fs::read_to_string(fixture().join("supersedes.json")).unwrap();
    serde_json::from_str(&raw).unwrap()
}

#[test]
fn each_replaced_rule_is_on_the_shortlist_and_comes_back_flagged() {
    let dir = fresh("replay");
    let table = table();
    let mut ids = std::collections::BTreeMap::new();
    for rule in table["rules"].as_array().unwrap() {
        let text = rule.as_str().unwrap();
        ids.insert(text.to_string(), added(&dir, None, text).0);
    }
    let j = judge("table");
    for pair in table["supersedes"].as_array().unwrap() {
        let old = &ids[pair["old"].as_str().unwrap()];
        let (new, out) = added(&dir, Some(&j), pair["new"].as_str().unwrap());
        assert_eq!(
            out.matches(" changes it (p 0.90)").count(),
            1,
            "one flag:\n{out}"
        );
        assert!(
            out.contains(&format!("  {old}  ")),
            "the flag names {old}:\n{out}"
        );
        for way_out in [
            format!("canon amend {old} "),
            format!("canon accept {new} {old} -m"),
            format!("canon dismiss {new} {old}"),
        ] {
            assert!(out.contains(&way_out), "no `{way_out}`:\n{out}");
        }
        assert!(!out.contains("could not judge"), "{out}");
    }
}

#[test]
fn with_no_judge_add_says_it_did_not_check_and_never_that_nothing_conflicts() {
    let dir = fresh("unset");
    added(&dir, None, "Guests stay at most three nights.");
    let (_, out) = added(&dir, None, "Guests stay at most two nights in winter.");
    assert!(
        out.contains("not checked: no judge configured (canon config set judge"),
        "{out}"
    );
    assert!(!out.contains("none flagged"), "{out}");

    let (code, out) = canon(&dir, None, &["conflicts"]);
    assert_eq!(code, 3, "unjudged is not a pass:\n{out}");
    assert!(out.contains("not checked: no judge configured"), "{out}");
}

#[test]
fn a_crashing_judge_is_could_not_judge_and_the_rule_is_still_written() {
    let dir = fresh("crash");
    let (old, _) = added(&dir, None, "Guests stay at most three nights.");
    let (new, out) = added(
        &dir,
        Some(&judge("crash")),
        "Guests stay at most two nights.",
    );
    assert!(
        out.contains(&format!("could not judge {new} against {old}: the judge")),
        "{out}"
    );
    assert!(out.contains("exited with"), "{out}");
    let (_, list) = canon(&dir, None, &["list"]);
    assert!(
        list.contains("two nights"),
        "the rule was not written:\n{list}"
    );
}

#[test]
fn conflicts_judges_each_live_pair_once() {
    let dir = fresh("conflicts");
    let table = table();
    let pair = &table["supersedes"][0];
    let (old, _) = added(&dir, None, pair["old"].as_str().unwrap());
    let (new, _) = added(&dir, None, pair["new"].as_str().unwrap());
    added(&dir, None, table["rules"][5].as_str().unwrap());

    let (code, out) = canon(&dir, Some(&judge("table")), &["conflicts", "--json"]);
    assert_eq!(code, 0, "{out}");
    let json = &out[out.find('[').unwrap()..=out.find(']').unwrap()];
    let rows: Vec<Value> = serde_json::from_str(json).unwrap();
    // Asked once, of whichever rule the log holds later.
    assert_eq!(rows.len(), 1, "{out}");
    let mut pair = [
        rows[0]["a"].as_str().unwrap(),
        rows[0]["b"].as_str().unwrap(),
    ];
    pair.sort();
    let mut want = [old.as_str(), new.as_str()];
    want.sort();
    assert_eq!(pair, want, "{out}");
}
