// SPDX-License-Identifier: AGPL-3.0-or-later
use alloc::{
    collections::{BTreeMap, BTreeSet},
    string::{String, ToString},
    vec::Vec,
};

use crate::AdmissionState as State;
use canon_core::{Act, ActId, ActKind as K, Canon, Grant, Log, Scope, Status, Verdict};
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Debug, Serialize)]
struct Requirement {
    scope: Scope,
    verdict: Verdict,
}

#[derive(Debug, Serialize)]
struct Admission {
    act: ActId,
    status: State,
    because: &'static str,
    requirements: Vec<Requirement>,
}

fn scope_of(canon: &Canon, target: &ActId) -> Result<Scope, String> {
    let unscoped = || format!("unscoped target {target}");
    canon.scope_of(target).cloned().ok_or_else(unscoped)
}

// Operation dispatch describes effects. It does not decide quorum or permissions.
fn effects(
    act: &Act,
    target: &Act,
    basis: &Canon,
    original: &BTreeMap<ActId, &Act>,
    walking: &mut BTreeSet<ActId>,
    inverse: bool,
) -> Result<BTreeSet<Scope>, String> {
    let known = |id, what| (original.get(id)).ok_or_else(|| format!("unknown {what} target {id}"));
    let mut scopes = BTreeSet::new();
    match &target.kind {
        K::Assert { .. } | K::Supersede { .. } => {
            let unknown = || format!("unknown commitment {}", target.id);
            let c = basis.get(&target.id).ok_or_else(unknown)?;
            if !(c.actor() == act.actor && matches!(c.status(), Status::Proposed { .. })) {
                scopes.insert(scope_of(basis, &target.id)?);
            }
        }
        K::Retract { target: id, .. } => {
            if act.id == target.id && !inverse {
                let source = known(id, "removal")?;
                return effects(act, source, basis, original, walking, false);
            }
            scopes.insert(scope_of(basis, id)?);
        }
        K::Revert { targets, .. } => {
            if !walking.insert(target.id.clone()) {
                return Err("cyclic reversal targets".into());
            }
            for id in targets {
                let t = known(id, "reversal")?;
                scopes.extend(effects(act, t, basis, original, walking, !inverse)?);
            }
            walking.remove(&target.id);
        }
        K::Grant { holder, scope, .. } | K::Withdraw { holder, scope, .. } => {
            let withdrawal = matches!(target.kind, K::Withdraw { .. });
            if !((withdrawal != inverse) && holder == &act.actor) {
                scopes.insert(scope.clone());
                let held = |g: &&Grant| withdrawal && g.actor == *holder && scope.covers(&g.scope);
                scopes.extend(basis.grants().iter().filter(held).map(|g| g.scope.clone()));
            }
        }
        K::Scoped { commitment, scope } => {
            if inverse {
                return Err("undo of a placement needs its pre-act jurisdiction; unsupported in this fixed-basis round".into());
            }
            scopes.insert(scope_of(basis, commitment)?);
            scopes.insert(scope.clone());
        }
        _ => return Err(format!("unsupported effect {}", target.id)),
    }
    Ok(scopes)
}

fn admit(
    act: &Act,
    scopes: BTreeSet<Scope>,
    basis: &Canon,
    evidence: &Canon,
    at: i64,
) -> Admission {
    let judged = |scope: Scope| {
        let rule = basis.ratification_for_at(Some(&scope), act.ts_unix);
        let asked = crate::decision::asked(act, Some(&scope), act.ts_unix);
        let verdict = evidence.ratify_under(rule, &asked, at);
        Requirement { scope, verdict }
    };
    let requirements: Vec<_> = scopes.into_iter().map(judged).collect();
    let status = crate::decision::resolve(requirements.iter().map(|r| &r.verdict), act.ts_unix).0;
    Admission {
        act: act.id.clone(),
        status,
        because: if requirements.is_empty() {
            "own pending proposal or own resignation"
        } else {
            "assent under every affected jurisdiction's established procedure"
        },
        requirements,
    }
}

pub fn project(basis_text: &str, source_text: &str, at: i64) -> Result<Value, String> {
    let basis = Log::parse(basis_text).map_err(|e| e.to_string())?;
    let source = Log::parse(source_text).map_err(|e| e.to_string())?;
    let original: BTreeMap<_, _> = basis.acts().iter().map(|a| (a.id.clone(), a)).collect();
    let extends = |a: &Act| a.ts_unix <= at && source.acts().contains(a);
    if !basis.acts().iter().all(extends) {
        return Err(
            "source must extend the complete basis, and basis must not be in the future".into(),
        );
    }
    // Verify against the complete source before any institutional filtering.
    let unverified = canon_core::sign::verify(source.acts()).unverified.len();
    let failed = format!("{unverified} act(s) failed the record's signature checks");
    if unverified != 0 {
        return Err(failed);
    }
    let new = |a: &&Act| !original.contains_key(&a.id) && a.ts_unix <= at;
    let requests: Vec<_> = source.acts().iter().filter(new).collect();
    let latest_basis = (basis.acts().iter().map(|a| a.ts_unix)).max();
    if requests.iter().any(|a| Some(a.ts_unix) < latest_basis) {
        return Err("a new request predates the activation basis".into());
    }
    let established = basis.derive_at(at);
    let mut voting = basis.acts().to_vec();
    let said = |a: &&&Act| matches!(a.kind, K::Position { .. });
    voting.extend(requests.iter().filter(said).map(|a| (*a).clone()));
    let evidence = Log::from_acts(voting).derive_at(at);
    if evidence.ratifications() != established.ratifications()
        || evidence.grants() != established.grants()
    {
        return Err("new evidence changes the basis's constitution or electorate; establish a fresh basis first".into());
    }
    let phase = |c: &canon_core::Commitment| core::mem::discriminant(c.status());
    let moved =
        |c: &canon_core::Commitment| evidence.get(c.id()).is_some_and(|e| phase(c) != phase(e));
    let changes_phase = established.commitments().iter().any(moved);
    let mut admitted = basis.acts().to_vec();
    let mut admissions = Vec::new();
    for act in requests {
        if matches!(act.kind, K::Position { .. } | K::Annotation { .. }) {
            admitted.push(act.clone());
            continue;
        }
        if changes_phase {
            return Err("assent changes an existing rule's phase in the same round as a mutation; establish a fresh basis first".into());
        }
        let mut walking = BTreeSet::new();
        let scopes = effects(act, act, &established, &original, &mut walking, false)?;
        let decision = admit(act, scopes, &established, &evidence, at);
        if decision.status == State::Admitted {
            admitted.push(act.clone());
        }
        admissions.push(decision);
    }
    let admitted = Log::from_acts(admitted);
    let projected = admitted.derive_at(at);
    if !projected.unverified().is_empty() {
        return Err("filtering changed signature/reference verification; this needs a lower projection seam".into());
    }
    let accepted = |a: &&Admission| a.status == State::Admitted;
    let accepted: BTreeSet<_> = admissions.iter().filter(accepted).map(|a| &a.act).collect();
    let ungoverned = projected.ungoverned();
    if ungoverned.iter().any(|(id, _)| accepted.contains(id)) {
        return Err("an admitted request was rejected by canon's native fold; this needs a lower projection seam".into());
    }
    let mut state = serde_json::to_value(&projected).map_err(|e| e.to_string())?;
    let entry = |c: &canon_core::Commitment| {
        let scope = projected.scope_of(c.id());
        json!({"id": c.id(), "text": c.text(), "status": c.status(), "actor": c.actor(), "scope": scope})
    };
    state["commitments"] = json!(projected
        .commitments()
        .iter()
        .map(entry)
        .collect::<Vec<_>>());
    Ok(json!({
        "interpretation": "shared-assent-v1", "boundary": "fixed-basis admission round", "at": at,
        "basis_sha256": canon_core::id::digest_hex(basis_text.as_bytes()),
        "source_sha256": canon_core::id::digest_hex(source_text.as_bytes()),
        "admissions": admissions, "state": state, "admitted_log": admitted.render(),
        "future_acts": source.acts().iter().filter(|a| a.ts_unix > at).map(|a| &a.id).collect::<Vec<_>>(),
        "limits": ["fixed electorate and procedures for this round", "current snapshot, not historical activation times", "unsupported request kinds refuse the round"],
    }))
}

#[cfg(test)]
mod tests;
