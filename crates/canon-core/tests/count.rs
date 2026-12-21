// SPDX-License-Identifier: AGPL-3.0-or-later
//! The count read from outside: each person's counted word (`Canon::counted`) and the verdict were some words said
//! (`Canon::ratify_if`). Both are the tally `ratify_under` decides by, so a reader never keeps a second count.

use canon_core::standing::Pull;
use canon_core::{Act, ActKind, Canon, Log, Proposal, Ratify, Scope, Verdict};

const ALEX: &str = "human:alex";
const BO: &str = "human:bo";
const CY: &str = "human:cy";

fn grant(holder: &str, at: i64) -> Act {
    let scope = Scope::new("club").unwrap();
    let (holder, horizon, rationale) = (holder.into(), None, String::new());
    Act::new(
        ActKind::Grant {
            holder,
            scope,
            horizon,
            rationale,
        },
        at,
        ALEX,
    )
}

fn say(about: &Act, pull: Pull, at: i64, by: &str) -> Act {
    let (about, because) = (about.id.to_string(), "said so".into());
    Act::new(
        ActKind::Position {
            about,
            citing: None,
            pull,
            because,
        },
        at,
        by,
    )
}

fn club(now: i64, more: impl Fn(&Act) -> Vec<Act>) -> (Canon, Act) {
    let (text, from, source) = ("Quiet after ten.".into(), None, None);
    let rule = Act::new(ActKind::Assert { text, from, source }, 10, ALEX);
    let mut acts = vec![grant(ALEX, 1), grant(BO, 2), grant(CY, 2), rule.clone()];
    acts.extend(more(&rule));
    (Log::from_acts(acts).derive_at(now), rule)
}

fn asked<'a>(rule: &'a Act, club: &'a Scope) -> Proposal<'a> {
    Proposal {
        id: &rule.id,
        scope: Some(club),
        at: 10,
        actor: ALEX,
    }
}

#[test]
fn each_persons_counted_word_is_their_latest_and_a_second_vote_counts_from_its_opening() {
    let (canon, rule) = club(100, |r| {
        vec![
            say(r, Pull::Toward, 20, BO),
            say(r, Pull::Against, 30, BO),
            say(r, Pull::Toward, 25, CY),
        ]
    });
    let room = Scope::new("club").unwrap();
    let p = asked(&rule, &room);
    let at = |pairs: &[(&'static str, Pull)]| {
        pairs
            .iter()
            .copied()
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    assert_eq!(
        canon.counted(&p, None, 22),
        at(&[(ALEX, Pull::Toward), (BO, Pull::Toward)])
    );
    assert_eq!(
        canon.counted(&p, None, 40),
        at(&[
            (ALEX, Pull::Toward),
            (BO, Pull::Against),
            (CY, Pull::Toward)
        ])
    );
    assert_eq!(canon.counted(&p, Some(26), 40), at(&[(BO, Pull::Against)]));
}

#[test]
fn words_asked_after_are_counted_as_said_and_nothing_is_written() {
    let (canon, rule) = club(100, |r| {
        vec![say(r, Pull::Toward, 20, BO), say(r, Pull::Against, 40, CY)]
    });
    let room = Scope::new("club").unwrap();
    let p = asked(&rule, &room);
    let refused = |v: &Verdict| matches!(v, Verdict::Refused { by, .. } if by == CY);
    assert!(refused(&canon.ratify_under(&Ratify::Unanimous, &p, 50)));
    // Cy's own word from the moment asked gives way to the one asked after.
    let yes = canon.ratify_if(&Ratify::Unanimous, &p, &[(CY, Pull::Toward)], 40, 50);
    assert!(
        matches!(yes, Verdict::Ratified { since: 40, .. }),
        "{yes:?}"
    );
    let earlier = canon.ratify_if(&Ratify::Unanimous, &p, &[(CY, Pull::Toward)], 41, 50);
    assert!(refused(&earlier), "{earlier:?}");
    assert!(refused(&canon.ratify_under(&Ratify::Unanimous, &p, 50)));
}

#[test]
fn a_sayers_later_word_gives_way_to_the_one_asked_after() {
    let (wait, end) = (Ratify::Consent { days: 1 }, 10 + 86_400);
    let (canon, rule) = club(end + 1, |r| vec![say(r, Pull::Against, 45, CY)]);
    let room = Scope::new("club").unwrap();
    let p = asked(&rule, &room);
    assert!(matches!(
        canon.ratify_under(&wait, &p, end + 1),
        Verdict::Refused { .. }
    ));
    let yes = canon.ratify_if(&wait, &p, &[(CY, Pull::Toward)], 40, end + 1);
    assert!(
        matches!(yes, Verdict::Ratified { since, .. } if since == end),
        "{yes:?}"
    );
}
