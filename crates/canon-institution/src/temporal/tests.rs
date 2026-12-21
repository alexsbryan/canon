use super::*;
use crate::AdmissionState as State;
use canon_core::{ActKind, Canon, Governs, Pull};
const A: &str = "human:ada";
const B: &str = "human:ben";
const AGENT: &str = "agent:scribe";

// Fixture preparation only. The shipped interpreter requires explicit initial
// arrangements; it does not guess a community's migration or founding policy.
fn legacy_arrangements(basis: &Log, at: i64) -> Result<Arrangements, String> {
    let native = basis.derive_at(at);
    let mut effects = Vec::new();
    for a in basis.acts() {
        if native.ungoverned().iter().any(|(id, _)| id == &a.id) {
            continue;
        }
        let since = match &a.kind {
            ActKind::Assert { .. } | ActKind::Supersede { .. } => {
                native.get(&a.id).and_then(|c| match native.ratify(c, at) {
                    Verdict::Ratified { since, .. } => Some(since),
                    _ => None,
                })
            }
            ActKind::Ratification { .. } => native
                .ratifications()
                .iter()
                .find(|r| r.act == a.id)
                .and_then(|r| match r.verdict {
                    Verdict::Ratified { since, .. } => Some(since),
                    _ => None,
                }),
            _ => Some(a.ts_unix),
        };
        if let Some(effective_at) = since {
            effects.push(Effect {
                source: a.id.clone(),
                effective_at,
            });
        }
    }
    let pending = basis
        .acts()
        .iter()
        .filter(|a| {
            is_birth(a)
                && !effects.iter().any(|e| e.source == a.id)
                && native
                    .get(&a.id)
                    .is_some_and(|c| matches!(c.status(), Status::Proposed { .. }))
        })
        .map(|a| a.id.clone())
        .collect();
    Ok(Arrangements {
        boundary: at,
        effects,
        pending,
    })
}
fn act(kind: ActKind, at: i64, actor: &str) -> Act {
    Act::new(kind, at, actor)
}
fn scope() -> Scope {
    Scope::new("club").unwrap()
}
fn vote(id: &ActId, who: &str, at: i64) -> Act {
    act(
        ActKind::Position {
            about: id.to_string(),
            citing: None,
            pull: Pull::Toward,
            because: "I agree".into(),
        },
        at,
        who,
    )
}
fn seat(who: &str, at: i64, actor: &str) -> Act {
    act(
        ActKind::Grant {
            holder: who.into(),
            scope: scope(),
            horizon: None,
            rationale: String::new(),
        },
        at,
        actor,
    )
}
fn basis(adopted: bool, rule: Ratify) -> (Log, Act) {
    let proposal = act(
        ActKind::Assert {
            text: "A rule for another commons".into(),
            from: None,
            source: None,
        },
        2,
        AGENT,
    );
    let mut acts = vec![
        seat(A, 0, "human:founder"),
        seat(B, 0, "human:founder"),
        act(
            ActKind::Ratification {
                scope: Some(scope()),
                rule,
                text: "Our procedure".into(),
                governs: Some(Governs::All),
                personal: None,
            },
            1,
            A,
        ),
        proposal.clone(),
        act(
            ActKind::Scoped {
                commitment: proposal.id.clone(),
                scope: scope(),
            },
            2,
            AGENT,
        ),
    ];
    if adopted {
        acts.extend([vote(&proposal.id, A, 3), vote(&proposal.id, B, 4)]);
    }
    (Log::from_acts(acts), proposal)
}
fn joint() -> Ratify {
    Ratify::Joint {
        holders: vec![A.into(), B.into()],
    }
}
fn run(basis: &Log, extra: Vec<Act>, at: i64) -> Institution {
    let start = basis.acts().iter().map(|a| a.ts_unix).max().unwrap();
    let arrangements = legacy_arrangements(basis, start).unwrap();
    let mut source = basis.acts().to_vec();
    source.extend(extra);
    interpret(&Log::from_acts(source), &arrangements, at).unwrap()
}
fn receipt<'a>(result: &'a Institution, id: &ActId) -> &'a Decision {
    result.admissions.iter().find(|r| r.source == *id).unwrap()
}

#[test]
fn a_human_authorized_agent_grant_applies_at_assent_not_at_submission() {
    let (basis, _) = basis(true, joint());
    let request = seat("human:cy", 10, AGENT);
    let result = run(
        &basis,
        vec![
            request.clone(),
            vote(&request.id, A, 20),
            vote(&request.id, B, 30),
        ],
        40,
    );
    let grant = result
        .projection()
        .grants()
        .iter()
        .find(|g| g.actor == "human:cy")
        .unwrap();
    assert!(!grant.held_at(29));
    assert!(grant.held_at(30));
    assert_eq!(receipt(&result, &request.id).effective_at, Some(30));
}

#[test]
fn adoption_then_cancellation_in_one_history_does_not_restore_authorship_power() {
    let (basis, proposal) = basis(false, joint());
    let repeal = act(
        ActKind::Retract {
            target: proposal.id.clone(),
            rationale: "mine?".into(),
        },
        12,
        AGENT,
    );
    let result = run(
        &basis,
        vec![
            vote(&proposal.id, A, 10),
            vote(&proposal.id, B, 11),
            repeal.clone(),
        ],
        20,
    );
    assert!(result.projection().get(&proposal.id).is_some());
    assert_eq!(
        receipt(&result, &repeal.id).status(),
        crate::AdmissionState::Proposed
    );
    assert_eq!(receipt(&result, &proposal.id).effective_at, Some(11));
}

#[test]
fn an_amendment_takes_old_assent_and_does_not_lower_already_pending_requirements() {
    let (basis, _) = basis(true, joint());
    let amendment = act(
        ActKind::Ratification {
            scope: Some(scope()),
            rule: Ratify::Standing,
            text: "Delegate decisions".into(),
            governs: Some(Governs::All),
            personal: None,
        },
        10,
        A,
    );
    let old = seat("human:cy", 11, A);
    let new = seat("human:dee", 21, A);
    let result = run(
        &basis,
        vec![
            amendment.clone(),
            old.clone(),
            vote(&amendment.id, B, 20),
            new.clone(),
        ],
        25,
    );
    assert_eq!(receipt(&result, &amendment.id).effective_at, Some(20));
    assert_eq!(
        receipt(&result, &old.id).status(),
        crate::AdmissionState::Proposed
    );
    assert_eq!(
        receipt(&result, &new.id).status(),
        crate::AdmissionState::Admitted
    );
}

#[test]
fn first_refusal_preserves_requirement_order_and_the_objectors_words() {
    let (basis, p) = basis(false, Ratify::Consent { days: 1 });
    let no = |who, at, reason: &str| {
        let objection = act(
            ActKind::Position {
                about: p.id.to_string(),
                citing: None,
                pull: Pull::Against,
                because: reason.into(),
            },
            at,
            who,
        );
        let mut reading = run(&basis, vec![objection], 10);
        reading.admissions.remove(0)
    };
    let mut decision = no(B, 7, "make it reversible");
    decision.requirements.extend(no(A, 4, "wait").requirements);
    assert_eq!(
        decision.first_refusal(),
        Some((7, B.into(), "make it reversible".into()))
    );
    assert_eq!(
        receipt(&run(&basis, vec![], 10), &p.id).first_refusal(),
        None
    );
}

#[test]
fn consent_can_complete_without_another_record_and_late_objections_do_not_unmake_it() {
    let (basis, proposal) = basis(false, Ratify::Consent { days: 1 });
    let mut no = vote(&proposal.id, A, 90_000);
    no.kind = ActKind::Position {
        about: proposal.id.to_string(),
        citing: None,
        pull: Pull::Against,
        because: "late".into(),
    };
    no = Act::new(no.kind, no.ts_unix, &no.actor);
    let result = run(&basis, vec![no], 100_000);
    assert_eq!(receipt(&result, &proposal.id).effective_at, Some(86_402));
    assert!(result.projection().get(&proposal.id).is_some());
}

#[test]
fn a_reading_names_when_a_wait_alone_can_change_it() {
    const DAY: i64 = 86_400;
    let (once, _) = basis(false, Ratify::Consent { days: 1 });
    let due = |at| run(&once, vec![], at).next;
    assert_eq!((due(3), due(DAY + 1)), (Some(DAY + 2), Some(DAY + 2)));
    assert_eq!(due(DAY + 2), None, "decided: nothing waits");
    let twice = Ratify::Twice {
        each: alloc::boxed::Box::new(Ratify::Consent { days: 1 }),
        between: canon_core::Between::Days { days: 1 },
    };
    let (twice, _) = basis(false, twice);
    let due = |at| run(&twice, vec![], at).next;
    assert_eq!(due(3), Some(DAY + 2));
    assert_eq!(
        due(DAY + 2),
        Some(3 * DAY + 2),
        "the second wait, after the gap"
    );
    assert_eq!(due(3 * DAY + 2), None);
    // Nothing a wait decides under a vote: only a new record changes it.
    let (vote, _) = basis(false, joint());
    assert_eq!(run(&vote, vec![], 3).next, None);
}

#[test]
fn an_unadmitted_grant_cannot_supply_its_own_voter() {
    let (basis, _) = basis(
        true,
        Ratify::Threshold {
            approve: 2,
            block: 1,
        },
    );
    let request = seat("human:cy", 10, A);
    let result = run(
        &basis,
        vec![request.clone(), vote(&request.id, "human:cy", 11)],
        20,
    );
    assert_eq!(
        receipt(&result, &request.id).status(),
        crate::AdmissionState::Proposed
    );
    assert!(!result
        .projection()
        .grants()
        .iter()
        .any(|g| g.actor == "human:cy"));
}

#[test]
fn restoring_authority_does_not_backdate_a_previously_unpassable_decision() {
    let (base, _) = basis(
        true,
        Ratify::Threshold {
            approve: 2,
            block: 1,
        },
    );
    let resigned = act(
        ActKind::Withdraw {
            holder: B.into(),
            scope: scope(),
            rationale: "leaving".into(),
        },
        5,
        B,
    );
    let mut records = base.acts().to_vec();
    records.extend([seat("human:cy", 0, "human:founder"), resigned.clone()]);
    let initial = Log::from_acts(records);
    let request = seat("human:dee", 10, AGENT);
    let restore = act(
        ActKind::Revert {
            targets: vec![resigned.id],
            rationale: "restore membership".into(),
        },
        20,
        A,
    );
    let result = run(
        &initial,
        vec![
            request.clone(),
            vote(&request.id, A, 11),
            vote(&request.id, B, 12),
            restore.clone(),
            vote(&restore.id, "human:cy", 21),
        ],
        30,
    );
    assert_eq!(receipt(&result, &restore.id).effective_at, Some(21));
    assert_eq!(receipt(&result, &request.id).effective_at, Some(21));
}

#[test]
fn unknown_or_already_selected_pending_arrangements_are_rejected() {
    let (basis, _) = basis(true, joint());
    let mut roots = legacy_arrangements(&basis, 4).unwrap();
    roots.pending.push(ActId::from_raw("unknown"));
    assert!(interpret(&basis, &roots, 10).is_err());
}

#[test]
fn strict_manifests_and_pending_serialization_do_not_silently_drop_meaning() {
    assert!(serde_json::from_value::<Arrangements>(
        json!({"boundary":0,"effects":[],"pending":[],"extra_authority":true})
    )
    .is_err());
    let (basis, proposal) = basis(false, joint());
    let result = run(&basis, Vec::new(), 5);
    let serialized = serde_json::to_value(&result).unwrap();
    assert_eq!(serialized, result.to_json());
    assert!(serialized["pending"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["id"] == proposal.id.as_str()));
    assert!(result.projection().get(&proposal.id).is_none());
}

#[test]
fn an_author_cannot_undo_a_transfer_without_assent_from_both_domains() {
    let (base, proposal) = basis(true, joint());
    let gallery = Scope::new("gallery").unwrap();
    let mut records = base.acts().to_vec();
    for who in [A, "human:cy"] {
        records.push(act(
            ActKind::Grant {
                holder: who.into(),
                scope: gallery.clone(),
                horizon: None,
                rationale: String::new(),
            },
            0,
            "human:founder",
        ));
    }
    records.push(act(
        ActKind::Ratification {
            scope: Some(gallery.clone()),
            rule: Ratify::Joint {
                holders: vec![A.into(), "human:cy".into()],
            },
            text: "Gallery procedure".into(),
            governs: None,
            personal: None,
        },
        1,
        A,
    ));
    let initial = Log::from_acts(records);
    let transfer = act(
        ActKind::Scoped {
            commitment: proposal.id.clone(),
            scope: gallery,
        },
        10,
        A,
    );
    let undo = act(
        ActKind::Revert {
            targets: vec![transfer.id.clone()],
            rationale: "reverse my transfer".into(),
        },
        20,
        A,
    );
    let prefix = vec![
        transfer.clone(),
        vote(&transfer.id, B, 11),
        vote(&transfer.id, "human:cy", 12),
        undo.clone(),
        vote(&undo.id, B, 21),
    ];
    let one = run(&initial, prefix.clone(), 22);
    assert_eq!(
        receipt(&one, &undo.id).status(),
        crate::AdmissionState::Proposed
    );
    assert_eq!(
        one.projection().scope_of(&proposal.id).unwrap().as_str(),
        "gallery"
    );
    let mut both = prefix;
    both.push(vote(&undo.id, "human:cy", 23));
    let both = run(&initial, both, 24);
    assert_eq!(
        both.projection().scope_of(&proposal.id).unwrap().as_str(),
        "club"
    );
    assert_eq!(receipt(&both, &undo.id).effective_at, Some(23));
}

#[test]
fn all_ten_portable_histories_hold_under_temporal_admission_too() {
    let capture = std::env::var_os("CANON_INSTITUTION_CAPTURE").is_some();
    let frozen: Vec<Value> =
        serde_json::from_str(include_str!("../../tests/fixtures/arrangements.json")).unwrap();
    let (mut manifests, mut reports) = (Vec::new(), Vec::new());
    let cases: Value =
        serde_json::from_str(include_str!("../../tests/fixtures/cases.json")).unwrap();
    let histories: Vec<Value> =
        serde_json::from_str(include_str!("../../tests/fixtures/histories.json")).unwrap();
    for h in histories {
        let basis = Log::parse(h["basis"].as_str().unwrap()).unwrap();
        let start = basis.acts().iter().map(|a| a.ts_unix).max().unwrap();
        let source = Log::parse(&format!(
            "{}{}",
            h["basis"].as_str().unwrap(),
            h["appended"].as_str().unwrap()
        ))
        .unwrap();
        let now = source.acts().iter().map(|a| a.ts_unix).max().unwrap();
        let arrangements = if capture && frozen.is_empty() {
            legacy_arrangements(&basis, start).unwrap()
        } else {
            serde_json::from_value(
                frozen
                    .iter()
                    .find(|r| r["experiment"] == h["experiment"] && r["case"] == h["case"])
                    .expect("frozen initial arrangements")["arrangements"]
                    .clone(),
            )
            .unwrap()
        };
        let result = interpret(&source, &arrangements, now).unwrap().to_json();
        let want = &cases[h["experiment"].as_str().unwrap()]["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == h["case"])
            .unwrap()["expect"];
        let rule = |id: &Value| {
            result["state"]["commitments"]
                .as_array()
                .unwrap()
                .iter()
                .chain(result["pending"].as_array().unwrap())
                .find(|c| c["id"] == *id)
        };
        for (key, expected) in want.as_object().unwrap() {
            let observed =
                match key.as_str() {
                    "status" => rule(&h["target"])
                        .map_or(json!("absent"), |c| c["status"]["status"].clone()),
                    "original_status" => rule(&h["original"])
                        .map_or(json!("absent"), |c| c["status"]["status"].clone()),
                    "scope" => result["state"]["scopes"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|b| b[0] == h["target"])
                        .map_or(Value::Null, |b| b[1].clone()),
                    "sam_holds" => {
                        json!(result["state"]["grants"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|g| g["actor"] == "human:Sam"
                                && g["scope"] == "courtyard"
                                && g["withdrawn_at"].is_null()))
                    }
                    _ => panic!("unassessed expectation"),
                };
            assert_eq!(
                observed, *expected,
                "{} {} {key}",
                h["experiment"], h["case"]
            );
        }
        manifests.push(
            json!({"experiment":h["experiment"], "case":h["case"], "arrangements":arrangements}),
        );
        reports.push(json!({"experiment":h["experiment"], "case":h["case"], "result":result}));
    }
    if capture {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        std::fs::write(
            root.join("arrangements.json"),
            serde_json::to_string_pretty(&manifests).unwrap() + "\n",
        )
        .unwrap();
        std::fs::write(
            root.join("temporal-results.json"),
            serde_json::to_string_pretty(&reports).unwrap() + "\n",
        )
        .unwrap();
    }
}

// A community whose membership is decided outside the record (a carrier that
// admits people to the group) states each later membership fact in its
// arrangements, at the time it took effect. The reader applies it then, with
// no assent asked of anyone, and judges everything else as before.
fn majority_club(later: &[Act]) -> (Vec<Act>, Arrangements) {
    let mut acts = vec![seat(A, 0, "human:founder"), seat(B, 0, "human:founder")];
    acts.push(act(
        ActKind::Ratification {
            scope: Some(scope()),
            rule: Ratify::Majority,
            text: "Most of us agree".into(),
            governs: Some(Governs::All),
            personal: None,
        },
        1,
        A,
    ));
    let mut effects: Vec<_> = acts
        .iter()
        .map(|a| Effect {
            source: a.id.clone(),
            effective_at: a.ts_unix,
        })
        .collect();
    for a in later {
        effects.push(Effect {
            source: a.id.clone(),
            effective_at: a.ts_unix,
        });
        acts.push(a.clone());
    }
    (
        acts,
        Arrangements {
            boundary: 1,
            effects,
            pending: vec![],
        },
    )
}
fn proposal(at: i64, by: &str) -> [Act; 2] {
    let p = act(
        ActKind::Assert {
            text: format!("A rule written at {at}"),
            from: None,
            source: None,
        },
        at,
        by,
    );
    let s = act(
        ActKind::Scoped {
            commitment: p.id.clone(),
            scope: scope(),
        },
        at,
        by,
    );
    [p, s]
}

#[test]
fn a_membership_fact_the_arrangements_state_for_later_takes_effect_then_without_assent() {
    let joined = seat("human:cy", 20, "human:founder");
    let (mut acts, roots) = majority_club(core::slice::from_ref(&joined));
    let [before, b_scope] = proposal(10, A);
    let [after, a_scope] = proposal(30, "human:cy");
    acts.extend([before.clone(), b_scope, after.clone(), a_scope]);
    // Before cy joins, two hold the club: A's own proposal needs B too.
    acts.push(vote(&before.id, A, 11));
    // cy's proposal, with one more yes, is most of three.
    acts.push(vote(&after.id, A, 31));
    let log = Log::from_acts(acts);
    let early = interpret(&log, &roots, 19).unwrap();
    assert!(!early
        .projection()
        .grants()
        .iter()
        .any(|g| g.actor == "human:cy"));
    let late = interpret(&log, &roots, 40).unwrap();
    let grant = late
        .projection()
        .grants()
        .iter()
        .find(|g| g.actor == "human:cy")
        .unwrap();
    assert!(!grant.held_at(19));
    assert!(grant.held_at(20));
    assert!(late.decisions().iter().all(|d| d.source != joined.id));
    assert_eq!(receipt(&late, &after.id).effective_at, Some(31));
    assert_eq!(
        receipt(&late, &before.id).status(),
        crate::AdmissionState::Proposed
    );
    // Read before it took effect, the later fact is not yet there.
    assert!(interpret(&log, &roots, 25)
        .unwrap()
        .projection()
        .get(&after.id)
        .is_none());
}

#[test]
fn a_member_who_left_by_a_stated_fact_no_longer_counts_toward_most_of_the_club() {
    let left = act(
        ActKind::Withdraw {
            holder: B.into(),
            scope: scope(),
            rationale: String::new(),
        },
        20,
        "human:founder",
    );
    let [p, s] = proposal(30, A);
    // Ada proposing is Ada agreeing: alone, she is most of the club.
    let (mut acts, roots) = majority_club(core::slice::from_ref(&left));
    acts.extend([p.clone(), s.clone()]);
    let result = interpret(&Log::from_acts(acts), &roots, 40).unwrap();
    assert_eq!(receipt(&result, &p.id).effective_at, Some(30));
    // With Ben still in, she is half of it.
    let (mut acts, roots) = majority_club(&[]);
    acts.extend([p.clone(), s]);
    let result = interpret(&Log::from_acts(acts), &roots, 40).unwrap();
    assert_eq!(
        receipt(&result, &p.id).status(),
        crate::AdmissionState::Proposed
    );
}

#[test]
fn a_yes_dated_before_its_proposal_is_no_answer_to_it() {
    let [p, s] = proposal(30, AGENT);
    let (mut acts, roots) = majority_club(&[]);
    acts.extend([p.clone(), s, vote(&p.id, A, 20), vote(&p.id, B, 40)]);
    let result = interpret(&Log::from_acts(acts.clone()), &roots, 50).unwrap();
    let decision = receipt(&result, &p.id);
    assert_eq!(decision.status(), crate::AdmissionState::Proposed);
    acts.push(vote(&p.id, A, 45));
    let result = interpret(&Log::from_acts(acts), &roots, 50).unwrap();
    assert_eq!(receipt(&result, &p.id).effective_at(), Some(45));
}

#[test]
fn a_stated_fact_cannot_take_effect_before_it_was_written() {
    let joined = seat("human:cy", 20, "human:founder");
    let (acts, mut roots) = majority_club(core::slice::from_ref(&joined));
    roots.effects.last_mut().unwrap().effective_at = 10;
    assert!(interpret(&Log::from_acts(acts), &roots, 40).is_err());
}

#[test]
fn a_stated_fact_must_name_a_record() {
    let (acts, mut roots) = majority_club(&[]);
    roots.effects.push(Effect {
        source: ActId::from_raw("can-000000000000"),
        effective_at: 20,
    });
    assert!(interpret(&Log::from_acts(acts), &roots, 40).is_err());
}

// One request the profile cannot place is that request's refusal, said as
// unsupported. It never stops the reading of everyone else's decisions.
#[test]
fn a_request_in_no_governed_jurisdiction_is_refused_as_unsupported_and_the_rest_is_read() {
    let (mut acts, roots) = majority_club(&[]);
    let stray = act(
        ActKind::Assert {
            text: "A rule in no room".into(),
            from: None,
            source: None,
        },
        5,
        AGENT,
    );
    let [p, s] = proposal(6, A);
    acts.extend([stray.clone(), p.clone(), s, vote(&p.id, B, 7)]);
    let result = interpret(&Log::from_acts(acts), &roots, 10).unwrap();
    let refused = receipt(&result, &stray.id);
    assert_eq!(refused.status(), crate::AdmissionState::Refused);
    assert!(refused.unsupported().is_some());
    assert_eq!(refused.first_refusal(), None);
    assert!(result.projection().get(&stray.id).is_none());
    assert_eq!(receipt(&result, &p.id).effective_at, Some(7));
    assert!(result.to_json()["pending"]
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x["id"] == stray.id.as_str() && x["status"]["status"] == "refused"));
}

#[test]
fn its_author_may_place_a_proposal_after_writing_it_until_anyone_speaks_to_it() {
    // A carrier that dates each entry after the newest it holds writes the placement a second or more after the
    // proposal, since the placement names the proposal's id.
    let read = |placed_by: &str, placed: i64, spoken: Option<i64>| {
        let (mut acts, roots) = majority_club(&[]);
        let [p, mut s] = proposal(5, A);
        s = act(s.kind, placed, placed_by);
        let late = 5 + 2 * HOUR;
        acts.extend([p.clone(), s, vote(&p.id, B, spoken.unwrap_or(late))]);
        let result = interpret(&Log::from_acts(acts), &roots, late + 1).unwrap();
        receipt(&result, &p.id).effective_at()
    };
    const HOUR: i64 = 3_600;
    for placed in [5, 6, 5 + HOUR] {
        assert_eq!(
            read(A, placed, None),
            Some(5 + 2 * HOUR),
            "placed at {placed}"
        );
    }
    // Once someone has spoken to it, a placement is a request of its own, as before; and only its author places it.
    assert_eq!(read(A, 7, Some(6)), None);
    assert_eq!(read(A, 7, Some(7)), None);
    assert_eq!(read(B, 6, None), None);
    // Read before its placement was written, the proposal is not yet before anyone.
    let (mut acts, roots) = majority_club(&[]);
    let [p, s] = proposal(5, A);
    acts.extend([p.clone(), act(s.kind, 5 + HOUR, A)]);
    let early = interpret(&Log::from_acts(acts), &roots, 10).unwrap();
    assert!(early.decisions().iter().all(|d| d.source() != &p.id));
}

#[test]
fn a_proposal_placed_in_two_rooms_at_once_is_refused_and_the_rest_is_read() {
    let (mut acts, roots) = majority_club(&[hold(A, "elsewhere")]);
    let [p, s] = proposal(5, AGENT);
    let twice = act(
        ActKind::Scoped {
            commitment: p.id.clone(),
            scope: Scope::new("elsewhere").unwrap(),
        },
        5,
        AGENT,
    );
    let undo = act(
        ActKind::Retract {
            target: p.id.clone(),
            rationale: "withdrawn".into(),
        },
        6,
        A,
    );
    let [q, qs] = proposal(7, A);
    acts.extend([
        p.clone(),
        s,
        twice,
        vote(&p.id, A, 5),
        vote(&p.id, B, 5),
        undo.clone(),
        q.clone(),
        qs,
        vote(&q.id, B, 8),
    ]);
    let result = interpret(&Log::from_acts(acts), &roots, 10).unwrap();
    for id in [&p.id, &undo.id] {
        assert_eq!(
            receipt(&result, id).unsupported(),
            Some("a proposal has conflicting initial jurisdictions")
        );
    }
    assert!(result.projection().scope_of(&p.id).is_none());
    assert!(result.projection().get(&p.id).is_none());
    assert_eq!(receipt(&result, &q.id).effective_at, Some(8));
}

const DAY: i64 = 86_400;
// A club that decides by one day without objection. Ada's proposal is written at 5 and first placed in the club at
// `placed`, `again` a second placement there. Read at `at`: when it took effect, and when the reading can next change.
fn consent_read(placed: i64, again: Option<i64>, at: i64) -> (Option<i64>, Option<i64>) {
    let (mut acts, mut roots) = majority_club(&[]);
    let rule = act(
        ActKind::Ratification {
            scope: Some(scope()),
            rule: Ratify::Consent { days: 1 },
            text: "One day to object".into(),
            governs: Some(Governs::All),
            personal: None,
        },
        1,
        A,
    );
    roots.effects[2].source = rule.id.clone();
    acts[2] = rule;
    let [p, s] = proposal(5, A);
    acts.extend([p.clone(), act(s.kind.clone(), placed, A)]);
    acts.extend(again.map(|t| act(s.kind, t, A)));
    let read = interpret(&Log::from_acts(acts), &roots, at).unwrap();
    (receipt(&read, &p.id).effective_at(), read.next)
}

#[test]
fn a_late_placement_starts_its_wait_and_its_electorate_from_the_placement() {
    assert_eq!(consent_read(5, None, DAY + 6).0, Some(DAY + 5));
    let placed = DAY + 6;
    assert_eq!(
        consent_read(placed, None, placed),
        (None, Some(placed + DAY))
    );
    assert_eq!(
        consent_read(placed, None, placed + DAY),
        (Some(placed + DAY), None)
    );
}

#[test]
fn a_decision_says_when_it_was_put_to_its_room_and_its_wait_ends_from_then() {
    // A reader showing a proposal's own deadline and who could answer it needs its filing, not its writing.
    let (mut acts, mut roots) = majority_club(&[]);
    let rule = act(
        ActKind::Ratification {
            scope: Some(scope()),
            rule: Ratify::Consent { days: 1 },
            text: "One day to object".into(),
            governs: Some(Governs::All),
            personal: None,
        },
        1,
        A,
    );
    roots.effects[2].source = rule.id.clone();
    acts[2] = rule;
    let [p, s] = proposal(5, A);
    let placed = DAY + 6;
    acts.extend([p.clone(), act(s.kind, placed, A)]);
    let read = interpret(&Log::from_acts(acts), &roots, placed).unwrap();
    let d = receipt(&read, &p.id);
    assert_eq!(d.filed, placed);
    let procedure = read.projection().procedure_at(Some(&scope()), d.filed);
    let ends = waits(procedure.unwrap(), d.filed, read.effects());
    assert_eq!((ends, read.next), (vec![placed + DAY], Some(placed + DAY)));
}

#[test]
fn a_second_placement_in_the_same_room_changes_nothing_before_or_after_it_is_written() {
    let again = 99_999;
    assert_eq!(consent_read(5, Some(again), DAY + 6).0, Some(DAY + 5));
    assert_eq!(consent_read(5, Some(again), again + 1).0, Some(DAY + 5));
}

#[test]
fn moving_a_placed_proposal_to_another_room_is_a_request_of_its_own() {
    let (mut acts, roots) = majority_club(&[]);
    let [p, s] = proposal(5, A);
    let moved = act(
        ActKind::Scoped {
            commitment: p.id.clone(),
            scope: Scope::new("elsewhere").unwrap(),
        },
        7,
        A,
    );
    acts.extend([p.clone(), s, moved.clone(), vote(&p.id, B, 8)]);
    let read = interpret(&Log::from_acts(acts), &roots, 10).unwrap();
    // Nobody holds the other room, so the move is refused there; the proposal stays in the club, and passes there.
    assert_eq!(
        receipt(&read, &moved.id).unsupported(),
        Some("jurisdiction has no established electorate; supply initial arrangements")
    );
    assert_eq!(receipt(&read, &p.id).effective_at, Some(8));
    assert_eq!(read.projection().scope_of(&p.id), Some(&scope()));
}

// Drafted while the club was two and placed after it grew to four, a proposal is counted against the four.
#[test]
fn a_late_placement_is_counted_against_the_club_as_it_stood_when_placed() {
    let joined = [
        seat("human:cy", 20, "human:founder"),
        seat("human:dee", 20, "human:founder"),
    ];
    let (mut acts, roots) = majority_club(&joined);
    let [p, s] = proposal(5, A);
    acts.extend([p.clone(), act(s.kind, 21, A), vote(&p.id, B, 22)]);
    let read = interpret(&Log::from_acts(acts.clone()), &roots, 23).unwrap();
    assert_eq!(
        receipt(&read, &p.id).effective_at(),
        None,
        "two of four is not most of the club"
    );
    acts.push(vote(&p.id, "human:cy", 24));
    let read = interpret(&Log::from_acts(acts), &roots, 25).unwrap();
    assert_eq!(receipt(&read, &p.id).effective_at(), Some(24));
}

// The club changes how it decides between a proposal's writing and its placement: the placement's procedure decides.
#[test]
fn a_late_placement_is_decided_by_the_procedure_the_room_has_when_placed() {
    let (mut acts, roots) = majority_club(&[]);
    let consent = act(
        ActKind::Ratification {
            scope: Some(scope()),
            rule: Ratify::Consent { days: 1 },
            text: "One day to object".into(),
            governs: Some(Governs::All),
            personal: None,
        },
        10,
        A,
    );
    let [p, s] = proposal(5, A);
    let changed = vote(&consent.id, B, 11);
    acts.extend([p.clone(), consent, changed, act(s.kind, 12, A)]);
    let read = interpret(&Log::from_acts(acts), &roots, 12 + DAY).unwrap();
    // Most of two would need Ben; a day without objection needs nobody.
    assert_eq!(receipt(&read, &p.id).effective_at(), Some(12 + DAY));
}

// A house whose carrier keeps who belongs: the house seats itself, then Ada, Ben and Cy, as stated facts. Ada answers
// how the house decides, in the older reading, with `way`. Then `acts` are written.
const HOUSE: &str = "house:g";
const C: &str = "human:cy";
fn house(way: Ratify) -> (Vec<Act>, Vec<Act>) {
    let mut stated = vec![seat(HOUSE, 0, HOUSE)];
    stated.extend([A, B, C].map(|who| seat(who, 1, HOUSE)));
    let rule = ActKind::Ratification {
        scope: None,
        rule: way,
        text: "How the house decides".into(),
        governs: None,
        personal: None,
    };
    (stated, vec![act(rule, 2, A)])
}
fn room(by: &str, at: i64) -> Act {
    let kind = ActKind::Ratification {
        scope: Some(scope()),
        rule: Ratify::Majority,
        text: "How the club's rules are decided".into(),
        governs: Some(Governs::All),
        personal: None,
    };
    act(kind, at, by)
}
fn read(stated: &[Act], acts: &[Act], at: i64) -> Adopted {
    adopted(acts, stated, &scope(), at).unwrap()
}
fn boundary(read: Adopted) -> Option<i64> {
    match read {
        Adopted::Read(arrangements, _) => Some(arrangements.boundary),
        Adopted::Not { .. } => None,
    }
}

#[test]
fn a_house_that_never_adopted_the_reader_for_a_room_reads_as_not_adopted() {
    let (stated, mut acts) = house(Ratify::Majority);
    let [p, s] = proposal(10, A);
    acts.extend([vote(&p.id, B, 11), vote(&p.id, C, 12), p, s]);
    assert!(matches!(
        read(&stated, &acts, 20),
        Adopted::Not { next: None }
    ));
}

#[test]
fn a_house_adopts_the_reader_for_a_room_by_its_own_rule_and_from_that_moment() {
    let (stated, mut acts) = house(Ratify::Majority);
    let r = room(A, 10);
    acts.extend([vote(&r.id, B, 11), r]);
    // Before most of the house agreed, nothing is adopted; the next yes is when to read again.
    assert!(matches!(
        read(&stated, &acts, 10),
        Adopted::Not { next: Some(11) }
    ));
    assert_eq!(boundary(read(&stated, &acts, 11)), Some(11));
    // Adopted, the reader decides the room: Ada's rule there passes with Ben's yes.
    let [p, s] = proposal(20, A);
    acts.extend([vote(&p.id, B, 21), p.clone(), s]);
    let Adopted::Read(_, reading) = read(&stated, &acts, 30) else {
        panic!("adopted")
    };
    assert_eq!(receipt(&reading, &p.id).effective_at(), Some(21));
}

#[test]
fn a_consent_adoption_names_the_moment_its_wait_ends() {
    let (stated, mut acts) = house(Ratify::Consent { days: 1 });
    acts.push(room(A, 10));
    assert!(matches!(read(&stated, &acts, 10), Adopted::Not { next: Some(t) } if t == 10 + DAY));
    assert_eq!(boundary(read(&stated, &acts, 10 + DAY)), Some(10 + DAY));
}

#[test]
fn an_agent_or_an_outsider_cannot_adopt_the_reader_for_the_house() {
    for by in [AGENT, "human:zed"] {
        let (stated, mut acts) = house(Ratify::Majority);
        let r = room(by, 10);
        acts.extend([A, B, C].map(|who| vote(&r.id, who, 11)));
        acts.push(r);
        assert!(
            matches!(read(&stated, &acts, 20), Adopted::Not { .. }),
            "{by}"
        );
    }
}

#[test]
fn one_member_cannot_undo_the_houses_adoption_by_the_older_reading() {
    let (stated, mut acts) = house(Ratify::Majority);
    let r = room(A, 10);
    acts.extend([vote(&r.id, B, 11), r.clone()]);
    let undo = ActKind::Revert {
        targets: vec![r.id.clone()],
        rationale: "out".into(),
    };
    let instead = ActKind::Supersede {
        old: vec![r.id.clone()],
        text: "Each decides alone".into(),
        rationale: "out".into(),
    };
    acts.extend([act(undo, 12, C), act(instead, 13, C)]);
    assert_eq!(boundary(read(&stated, &acts, 20)), Some(11));
    // The older reading alone would have let it go.
    let fold = Log::from_acts([stated, acts].concat()).derive_at(20);
    assert!(fold
        .ratifications()
        .iter()
        .filter(|x| x.act == r.id)
        .all(|x| !matches!(x.verdict, Verdict::Ratified { .. })));
}

fn take_back(word: &Act, at: i64, by: &str) -> Act {
    let targets = vec![word.id.clone()];
    act(
        ActKind::Revert {
            targets,
            rationale: "taken back".into(),
        },
        at,
        by,
    )
}

#[test]
fn a_yes_its_author_takes_back_before_the_proposal_settles_no_longer_counts() {
    use crate::AdmissionState::{Admitted, Proposed, Refused};
    let (basis, proposal) = basis(false, joint());
    let (yes, also) = (vote(&proposal.id, A, 10), vote(&proposal.id, B, 20));
    let back = take_back(&yes, 15, A);
    let result = run(&basis, vec![yes.clone(), back.clone(), also.clone()], 30);
    assert_eq!(receipt(&result, &back.id).status(), Admitted);
    let decision = receipt(&result, &proposal.id);
    assert_eq!(
        (decision.status(), decision.effective_at()),
        (Proposed, None)
    );
    assert!(result.projection().get(&proposal.id).is_none());

    // Once settled, first word wins: the rule stands, as a later no would leave it.
    let back = take_back(&yes, 25, A);
    let result = run(&basis, vec![yes.clone(), also.clone(), back.clone()], 30);
    assert_eq!(receipt(&result, &back.id).status(), Admitted);
    assert_eq!(receipt(&result, &proposal.id).effective_at(), Some(20));
    assert!(result.projection().get(&proposal.id).is_some());

    // Somebody else's yes is not theirs to take back.
    let theirs = take_back(&also, 25, A);
    let result = run(&basis, vec![yes, also, theirs.clone()], 30);
    let decision = receipt(&result, &theirs.id);
    assert_eq!(decision.status(), Refused);
    assert!(decision.unsupported().is_some());
    assert_eq!(receipt(&result, &proposal.id).effective_at(), Some(20));
}

// Timing, not a check: `cargo test --release -p canon-institution --lib -- --ignored --nocapture timing`
// (`TIMING_N=200` for one size). A club of three reads `n` proposals once, at the end: each passes with two yeses,
// or every fourth waits on nobody's yes. The fastest of three readings is printed.
#[test]
#[ignore]
fn timing_of_one_reading_by_rules_and_votes() {
    let only: Option<i64> = std::env::var("TIMING_N").ok().and_then(|n| n.parse().ok());
    let sizes = [10i64, 50, 200, 1000].into_iter();
    for (n, waiting) in sizes
        .filter(|n| only.is_none_or(|o| o == *n))
        .flat_map(|n| [(n, false), (n, true)])
    {
        let c = "human:cy";
        let (mut acts, roots) = majority_club(&[seat(c, 1, "human:founder")]);
        for i in 0..n {
            let at = 10 + 10 * i;
            let [p, s] = proposal(at, A);
            if !(waiting && i % 4 == 0) {
                acts.extend([vote(&p.id, B, at + 1), vote(&p.id, c, at + 2)]);
            }
            acts.extend([p, s]);
        }
        let log = Log::from_acts(acts);
        let runs = if n >= 1000 { 1 } else { 3 };
        let took = (0..runs)
            .map(|_| {
                let start = std::time::Instant::now();
                let read = interpret(&log, &roots, 10 * n + 100).unwrap();
                let kept = if waiting { n - (n + 3) / 4 } else { n };
                assert_eq!(read.projection().commitments().len(), kept as usize);
                start.elapsed()
            })
            .min()
            .unwrap();
        let shape = if waiting {
            "a quarter waiting"
        } else {
            "all passed"
        };
        std::println!("{n:>5} rules, {shape:<17}: {took:?}");
    }
}

// A club of Ada, Ben and Kim deciding by majority, and Kim's other rooms; who holds what is stated at the start.
const K: &str = "human:kim";
fn hold(who: &str, room: &str) -> Act {
    let scope = Scope::new(room).unwrap();
    let kind = ActKind::Grant {
        holder: who.into(),
        scope,
        horizon: None,
        rationale: String::new(),
    };
    act(kind, 1, "human:founder")
}
fn take(holder: &str, room: &str, at: i64, by: &str) -> Act {
    let scope = Scope::new(room).unwrap();
    let kind = ActKind::Withdraw {
        holder: holder.into(),
        scope,
        rationale: "Time for someone else".into(),
    };
    act(kind, at, by)
}
fn object(id: &ActId, who: &str, at: i64) -> Act {
    let kind = ActKind::Position {
        about: id.to_string(),
        citing: None,
        pull: Pull::Against,
        because: "I'm keeping it".into(),
    };
    act(kind, at, who)
}
fn club_with(rooms: &[Act], later: Vec<Act>, at: i64) -> Institution {
    let mut stated = vec![hold(K, "club")];
    stated.extend_from_slice(rooms);
    let (mut acts, roots) = majority_club(&stated);
    acts.extend(later);
    interpret(&Log::from_acts(acts), &roots, at).unwrap()
}
fn holds(read: &Institution, who: &str, room: &str) -> bool {
    let live = |g: &&Grant| g.actor == who && g.scope.as_str() == room && g.held_at(read.at);
    read.projection().grants().iter().any(|g| live(&g))
}

/// Plant: `ended` naming nothing, so Kim alone is the room's electorate and her no refuses it.
#[test]
fn the_club_takes_back_a_role_it_gave_by_its_own_procedure_over_its_holders_no() {
    let operator = [hold(K, "club.operator")];
    let back = take(K, "club.operator", 10, B);
    let said = vec![back.clone(), object(&back.id, K, 11), vote(&back.id, A, 12)];
    let waiting = club_with(&operator, said.clone(), 11);
    assert_eq!(receipt(&waiting, &back.id).status(), State::Proposed);
    let read = club_with(&operator, said, 20);
    assert_eq!(receipt(&read, &back.id).effective_at(), Some(12));
    assert!(!holds(&read, K, "club.operator"));
    assert!(holds(&read, K, "club"), "only the role is taken back");
}

/// Plant: the check that someone besides those it removes holds each room taken out; the outsider's withdrawal of
/// Kim's room nobody else holds then passes as open.
#[test]
fn an_outsider_takes_no_role_and_no_one_takes_a_room_only_its_holder_holds() {
    let rooms = [hold(K, "club.operator"), hold(K, "ops")];
    let role = take(K, "club.operator", 10, "human:zed");
    let only = take(K, "ops", 10, "human:zed");
    let yes = vote(&role.id, "human:zed", 11);
    let read = club_with(&rooms, vec![role.clone(), only.clone(), yes], 20);
    assert_eq!(receipt(&read, &role.id).status(), State::Proposed);
    assert!(receipt(&read, &only.id).unsupported().is_some());
    assert!(holds(&read, K, "club.operator") && holds(&read, K, "ops"));
}

/// Plant: the refusal of a change that ends someone's standing in their own room; Ada, who also holds it, then
/// carries Ben's withdrawal of it alone.
#[test]
fn a_persons_own_room_stays_theirs_and_they_can_step_down_from_it() {
    let own = [hold(K, K), hold(A, K)];
    let back = take(K, K, 10, B);
    let read = club_with(&own, vec![back.clone(), vote(&back.id, A, 11)], 20);
    assert_eq!(receipt(&read, &back.id).status(), State::Refused);
    assert!(holds(&read, K, K));
    let down = take(K, K, 30, K);
    let read = club_with(&own, vec![back, down.clone()], 40);
    assert_eq!(receipt(&read, &down.id).effective_at(), Some(30));
    assert!(!holds(&read, K, K));
}

/// Plants: each room asked itself (Lee's operator room then waits), and `ended` naming nothing (Kim then counts in the
/// club). The rooms under the club were made by it, so the club alone is asked, of Ada and Ben, without Kim.
#[test]
fn taking_back_a_wider_room_asks_the_room_that_made_each_without_its_holder() {
    let rooms = [hold(K, "club.operator"), hold("human:lee", "club.operator")];
    let back = take(K, "club", 10, B);
    let said = vec![back.clone(), object(&back.id, K, 11), vote(&back.id, A, 12)];
    let read = club_with(&rooms, said, 20);
    let asked: Vec<_> = (receipt(&read, &back.id).requirements.iter())
        .map(|r| (r.scope.as_ref().unwrap().as_str(), &r.verdict))
        .collect();
    assert!(
        matches!(asked[..], [("club", Verdict::Ratified { how, .. })] if how.starts_with("2 of the 2 ")),
        "{asked:?}"
    );
    assert_eq!(receipt(&read, &back.id).effective_at(), Some(12));
    assert!(!holds(&read, K, "club") && !holds(&read, K, "club.operator"));
}

/// Plant: only the grant that is live left out; Kim's older grant, closed by her re-grant, then reads as live and she
/// alone decides.
#[test]
fn a_role_given_again_is_taken_back_whole() {
    let again = act(
        ActKind::Grant {
            holder: K.into(),
            scope: Scope::new("club.operator").unwrap(),
            horizon: Some(1_000),
            rationale: "Another term".into(),
        },
        5,
        "human:founder",
    );
    let back = take(K, "club.operator", 10, B);
    let said = vec![back.clone(), object(&back.id, K, 11), vote(&back.id, A, 12)];
    let read = club_with(&[hold(K, "club.operator"), again], said, 20);
    assert_eq!(receipt(&read, &back.id).effective_at(), Some(12));
    assert!(!holds(&read, K, "club.operator"));
}

// Nested rooms. The club (Ada and Ben, by majority) gave `club.disputes` to Mo, who decides there by his own assent;
// the whole canon decides by Ada's. Mo's ruling R is in force in his room, the club's rule C in the club and Ada's
// canon-wide rule W at the top. Each case is read by this reader and by canon's fold, which must give one answer.
const MO: &str = "human:mo";
const ZED: &str = "human:zed";
fn in_room(id: &ActId, room: &str, at: i64, by: &str) -> Act {
    let scope = Scope::new(room).unwrap();
    act(
        ActKind::Scoped {
            commitment: id.clone(),
            scope,
        },
        at,
        by,
    )
}
fn assert_at(text: &str, by: &str) -> Act {
    let kind = ActKind::Assert {
        text: text.into(),
        from: None,
        source: None,
    };
    act(kind, 2, by)
}
fn rule(text: &str, room: &str, by: &str) -> [Act; 2] {
    let r = assert_at(text, by);
    let s = in_room(&r.id, room, 2, by);
    [r, s]
}
fn objects(id: &ActId, who: &str, at: i64) -> Act {
    let kind = ActKind::Position {
        about: id.to_string(),
        citing: None,
        pull: Pull::Against,
        because: "I ruled on this".into(),
    };
    act(kind, at, who)
}
fn procedure(scope: Option<Scope>, holder: &str, at: i64, by: &str) -> Act {
    let kind = ActKind::Ratification {
        scope,
        rule: Ratify::Joint {
            holders: vec![holder.into()],
        },
        text: format!("{holder} decides"),
        governs: Some(Governs::All),
        personal: None,
    };
    act(kind, at, by)
}
struct Nest {
    r: ActId,
    c: ActId,
    w: ActId,
    read: Institution,
    fold: Canon,
}
/// The three rules and both readings of the record with `later` written after them, at 20.
fn nest(later: &[Act]) -> Nest {
    let room = Scope::new("club.disputes").unwrap();
    let mo = ActKind::Grant {
        holder: MO.into(),
        scope: room.clone(),
        horizon: None,
        rationale: String::new(),
    };
    let [r, rs] = rule("Quiet after ten, as Mo ruled", "club.disputes", MO);
    let [c, cs] = rule("The club meets on Sundays", "club", A);
    let w = assert_at("Every rule is written in plain words", A);
    let mut stated = vec![
        act(mo, 0, "human:founder"),
        procedure(Some(room), MO, 0, "human:founder"),
    ];
    stated.extend([
        procedure(None, A, 2, A),
        r.clone(),
        rs,
        c.clone(),
        cs,
        w.clone(),
    ]);
    let (mut acts, roots) = majority_club(&stated);
    acts.extend([
        vote(&r.id, MO, 3),
        vote(&c.id, A, 3),
        vote(&c.id, B, 3),
        vote(&w.id, A, 3),
    ]);
    acts.extend_from_slice(later);
    let read = interpret(&Log::from_acts(acts.clone()), &roots, 20).unwrap();
    let fold = Log::from_acts(acts).derive_at(20);
    Nest {
        r: r.id,
        c: c.id,
        w: w.id,
        read,
        fold,
    }
}
impl Nest {
    /// In force in this reading, and in the fold.
    fn in_force(&self, id: &ActId) -> (bool, bool) {
        let active =
            |c: Option<&Commitment>| c.is_some_and(|c| matches!(c.status(), Status::Active));
        (
            active(self.read.projection().get(id)),
            active(self.fold.get(id)),
        )
    }
    /// Why each refused it, if it did.
    fn refused(&self, id: &ActId) -> (Option<&str>, Option<&str>) {
        let here = (self.read.admissions.iter())
            .find(|d| d.source == *id)
            .and_then(|d| d.unsupported());
        let ungoverned = (self.fold.ungoverned().iter())
            .find(|(a, _)| a == id)
            .map(|(_, why)| why.as_str());
        let status = self.fold.get(id).and_then(|c| match c.status() {
            Status::Refused { why, .. } => Some(why.as_str()),
            _ => None,
        });
        (here, ungoverned.or(status))
    }
}
fn retract(target: &ActId, at: i64, by: &str) -> Act {
    let kind = ActKind::Retract {
        target: target.clone(),
        rationale: "Appealed".into(),
    };
    act(kind, at, by)
}
fn replace(old: &ActId, at: i64, by: &str) -> Act {
    let kind = ActKind::Supersede {
        old: vec![old.clone()],
        text: format!("A new rule written at {at}"),
        rationale: "Appealed".into(),
    };
    act(kind, at, by)
}

#[test]
fn the_fixture_has_its_three_rules_in_force_in_both_readings() {
    let n = nest(&[]);
    for id in [&n.r, &n.c, &n.w] {
        assert_eq!(n.in_force(id), (true, true));
    }
}

/// Plant: today's readers, which place no removal: this reader puts the retraction to Mo's room, and the fold counts
/// Mo, who covers nothing above, among those whose objection refuses it.
#[test]
fn an_appeal_placed_in_the_room_above_is_decided_there_over_the_covered_rooms_no() {
    let r = nest(&[]).r;
    let appeal = retract(&r, 10, ZED);
    let placed = in_room(&appeal.id, "club", 10, ZED);
    let said = [
        objects(&appeal.id, MO, 11),
        vote(&appeal.id, A, 12),
        vote(&appeal.id, B, 12),
    ];
    let mut later = vec![appeal.clone(), placed];
    later.extend(said.clone());
    assert_eq!(nest(&later).in_force(&r), (false, false));
    // The same appeal left in Mo's room is his to decide, as before.
    let mut later = vec![appeal];
    later.extend(said);
    assert_eq!(nest(&later).in_force(&r), (true, true));
}

/// Plant: this reader putting the revert to Mo's room as well, where his no refuses it.
#[test]
fn a_revert_placed_in_the_room_above_is_that_rooms_alone() {
    let r = nest(&[]).r;
    let undo = act(
        ActKind::Revert {
            targets: vec![r.clone()],
            rationale: "Appealed".into(),
        },
        10,
        B,
    );
    let later = [
        undo.clone(),
        in_room(&undo.id, "club", 10, B),
        objects(&undo.id, MO, 11),
        vote(&undo.id, A, 12),
        vote(&undo.id, B, 12),
    ];
    assert_eq!(nest(&later).in_force(&r), (false, false));
}

/// Plant: this reader asking both rooms of a replacement, where Mo's no refuses it.
#[test]
fn a_replacement_placed_in_the_room_above_ends_the_covered_rooms_rule_by_that_room_alone() {
    let r = nest(&[]).r;
    let new = replace(&r, 10, B);
    let later = [
        new.clone(),
        in_room(&new.id, "club", 10, B),
        objects(&new.id, MO, 11),
        vote(&new.id, A, 12),
        vote(&new.id, B, 12),
    ];
    let n = nest(&later);
    assert_eq!(n.in_force(&r), (false, false));
    assert_eq!(n.in_force(&new.id), (true, true));
}

/// Plant: today's fold, which judges Mo's replacement by his own room and retires the club's rule on his yes alone.
#[test]
fn a_replacement_placed_below_the_rule_it_replaces_is_decided_by_the_room_above() {
    let c = nest(&[]).c;
    let new = replace(&c, 10, MO);
    let mut later = vec![
        new.clone(),
        in_room(&new.id, "club.disputes", 10, MO),
        vote(&new.id, MO, 11),
    ];
    let alone = nest(&later);
    assert_eq!(
        alone.in_force(&c),
        (true, true),
        "Mo alone cannot end the club's rule"
    );
    assert_eq!(alone.in_force(&new.id), (false, false));
    later.extend([vote(&new.id, A, 12), vote(&new.id, B, 12)]);
    let club = nest(&later);
    assert_eq!(club.in_force(&c), (false, false), "the club's yes can");
    assert_eq!(club.in_force(&new.id), (true, true));
}

/// Plant: the fold judging a replacement of a canon-wide rule by the room it was placed in, where Mo's yes carries it.
/// This reader reads no canon-wide room (it has no established electorate), so there it is refused as unsupported.
#[test]
fn a_replacement_of_a_canon_wide_rule_placed_in_a_room_is_decided_at_the_top() {
    let w = nest(&[]).w;
    let new = replace(&w, 10, MO);
    let mut later = vec![
        new.clone(),
        in_room(&new.id, "club.disputes", 10, MO),
        vote(&new.id, MO, 11),
    ];
    let n = nest(&later);
    assert_eq!(
        n.in_force(&w),
        (true, true),
        "Mo's room cannot end the canon's rule"
    );
    assert!(n
        .read
        .admissions
        .iter()
        .any(|d| d.source == new.id && d.status() == State::Refused));
    later.push(vote(&new.id, A, 12));
    let n = nest(&later);
    assert!(
        !n.in_force(&w).1,
        "the canon's own procedure can, in the fold"
    );
    assert!(n.in_force(&new.id).1);
}

/// Plant: a removal placed below its target's room read as if unplaced; the fold puts it to the club instead.
#[test]
fn a_removal_placed_below_the_rule_it_ends_is_refused() {
    let c = nest(&[]).c;
    let gone = retract(&c, 10, MO);
    let later = [
        gone.clone(),
        in_room(&gone.id, "club.disputes", 10, MO),
        vote(&gone.id, A, 11),
    ];
    let n = nest(&later);
    assert_eq!(n.in_force(&c), (true, true));
    let (here, there) = n.refused(&gone.id);
    assert_eq!(here, there, "one answer");
    assert!(
        here.is_some_and(|w| w.contains("place it in `club`")),
        "{here:?}"
    );
}

/// Plant: a removal placed in a room unrelated to its target's, read as if unplaced.
#[test]
fn a_removal_placed_in_a_room_that_neither_is_nor_covers_its_targets_is_refused() {
    let c = nest(&[]).c;
    let [own, own_s] = rule("Mo's own notes", "human:mo.notes", MO);
    let elsewhere = retract(&c, 10, B);
    let mine = retract(&own.id, 10, B);
    let later = [
        own,
        own_s,
        elsewhere.clone(),
        in_room(&elsewhere.id, "ops", 10, B),
        mine.clone(),
        in_room(&mine.id, "club", 10, B),
    ];
    let n = nest(&later);
    assert_eq!(n.in_force(&c), (true, true));
    for id in [&elsewhere.id, &mine.id] {
        let (here, there) = n.refused(id);
        assert_eq!(here, there, "one answer");
        assert!(
            here.is_some_and(|w| w.contains("neither that room nor above it")),
            "{here:?}"
        );
    }
}

/// Plant: a removal placed in its target's own room refused as if it were placed apart.
#[test]
fn a_removal_placed_in_its_targets_room_reads_as_an_unplaced_one() {
    let r = nest(&[]).r;
    let appeal = retract(&r, 10, ZED);
    let said = [objects(&appeal.id, MO, 11), vote(&appeal.id, A, 12)];
    let unplaced: Vec<_> = [appeal.clone()].into_iter().chain(said).collect();
    let placed: Vec<_> = (unplaced.iter().cloned())
        .chain([in_room(&appeal.id, "club.disputes", 10, ZED)])
        .collect();
    let reading = |n: Nest| {
        (
            n.in_force(&n.r),
            n.refused(&appeal.id).1.map(str::to_string),
        )
    };
    let unplaced = reading(nest(&unplaced));
    assert_eq!(unplaced, reading(nest(&placed)));
    assert_eq!(unplaced.0, (true, true));
}

// Who holds a room is decided by the room that made it. The fixture's `club.disputes` decides by Mo's assent alone; the
// club, which made it, decides by most of Ada and Ben; the club was made by its founding and decides who holds it.
fn give(holder: &str, room: &str, at: i64, by: &str) -> Act {
    let scope = Scope::new(room).unwrap();
    let kind = ActKind::Grant {
        holder: holder.into(),
        scope,
        horizon: None,
        rationale: String::new(),
    };
    act(kind, at, by)
}
impl Nest {
    /// Whether `who` holds `room` at 20 in this reading, and in the fold.
    fn holds(&self, who: &str, room: &str) -> (bool, bool) {
        let live = |g: &Grant| g.actor == who && g.scope.as_str() == room && g.held_at(20);
        (
            self.read.projection().grants().iter().any(live),
            self.fold.grants().iter().any(live),
        )
    }
}

/// Plant: today's readers, which judge a grant of a room by its own procedure (Mo's yes) and by standing in it.
#[test]
fn a_room_is_given_by_the_room_that_covers_it_never_by_its_own_procedure() {
    let mine = give(ZED, "club.disputes", 10, MO);
    let alone = nest(&[mine.clone(), vote(&mine.id, MO, 11)]);
    assert_eq!(
        alone.holds(ZED, "club.disputes"),
        (false, false),
        "Mo alone cannot give his room"
    );
    let club = give(ZED, "club.disputes", 10, A);
    let said = [club.clone(), vote(&club.id, A, 11), vote(&club.id, B, 12)];
    assert_eq!(
        nest(&said).holds(ZED, "club.disputes"),
        (true, true),
        "the club can, without Mo"
    );
}

/// Plant: today's readers, where Mo's room takes Zed back on Mo's word alone.
#[test]
fn a_room_is_taken_back_by_the_room_that_covers_it_never_by_its_own_procedure() {
    let club = give(ZED, "club.disputes", 5, A);
    let given = [club.clone(), vote(&club.id, A, 5), vote(&club.id, B, 5)];
    let mine = take(ZED, "club.disputes", 10, MO);
    let mut later: Vec<_> = given
        .iter()
        .cloned()
        .chain([mine.clone(), vote(&mine.id, MO, 11)])
        .collect();
    assert_eq!(
        nest(&later).holds(ZED, "club.disputes"),
        (true, true),
        "Mo alone cannot take it back"
    );
    let back = take(ZED, "club.disputes", 13, B);
    later.extend([back.clone(), vote(&back.id, A, 14), vote(&back.id, B, 14)]);
    assert_eq!(
        nest(&later).holds(ZED, "club.disputes"),
        (false, false),
        "the club can"
    );
}

/// Plant: a whole-canon reading of who holds a top room, which this reader refuses as unsupported. A top room was made
/// by its founding, so its own procedure, adopted under that founding, decides who holds it, in both readers.
#[test]
fn a_top_room_is_given_by_its_own_founding_procedure() {
    let grant = give(ZED, "club", 10, B);
    let n = nest(&[
        grant.clone(),
        vote(&grant.id, A, 11),
        vote(&grant.id, B, 11),
    ]);
    assert_eq!(n.refused(&grant.id), (None, None));
    assert_eq!(n.holds(ZED, "club"), (true, true));
}

/// Plant: the wider withdrawal judged by each room's own procedure: Kim's own yes in the operator room's then counts.
#[test]
fn taking_back_a_room_and_the_rooms_it_covers_asks_each_covering_room_without_its_holder() {
    let rooms = [
        hold(K, "club.operator"),
        hold(K, "club.operator.night"),
        hold("human:lee", "club.operator"),
    ];
    let back = take(K, "club.operator", 10, B);
    let mut said = vec![back.clone(), object(&back.id, K, 11), vote(&back.id, A, 12)];
    let waiting = club_with(&rooms, said.clone(), 15);
    let asked: Vec<_> = (receipt(&waiting, &back.id).requirements.iter())
        .map(|r| (r.scope.as_ref().unwrap().as_str(), &r.verdict))
        .collect();
    assert!(
        matches!(
            asked[..],
            [
                ("club", Verdict::Ratified { .. }),
                ("club.operator", Verdict::Proposed { .. })
            ]
        ),
        "{asked:?}"
    );
    said.push(vote(&back.id, "human:lee", 16));
    let read = club_with(&rooms, said, 20);
    assert_eq!(receipt(&read, &back.id).effective_at(), Some(16));
    assert!(!holds(&read, K, "club.operator") && !holds(&read, K, "club.operator.night"));
    assert!(holds(&read, K, "club"), "only the role is taken back");
}
