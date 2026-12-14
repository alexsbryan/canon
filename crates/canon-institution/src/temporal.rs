//! Source-linked temporal admission. The fixed-basis v1 reader remains available.
use crate::AdmissionState as State;
use alloc::{
    collections::{BTreeMap, BTreeSet},
    string::{String, ToString},
    vec::Vec,
};
use canon_core::{
    Act, ActId, ActKind, Between, Commitment, Effect, Log, Projection, Proposal, Ratify, Scope,
    Status, Verdict,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Explicit initial arrangements, not authority inferred from an empty record.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Arrangements {
    pub boundary: i64,
    pub effects: Vec<Effect>,
    pub pending: Vec<ActId>,
}

#[derive(Debug, Serialize)]
pub struct Decision {
    source: ActId,
    status: crate::AdmissionState,
    effective_at: Option<i64>,
    requirements: Vec<Requirement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unsupported: Option<String>,
}
impl Decision {
    /// Why this profile could not place the request, if that refused it.
    pub fn unsupported(&self) -> Option<&str> {
        self.unsupported.as_deref()
    }
    pub fn source(&self) -> &ActId {
        &self.source
    }
    pub fn status(&self) -> crate::AdmissionState {
        self.status
    }
    pub fn effective_at(&self) -> Option<i64> {
        self.effective_at
    }
}
#[derive(Debug, Serialize)]
struct Requirement {
    scope: Option<Scope>,
    rule: Ratify,
    verdict: Verdict,
}

/// Only the interpreter constructs an institutional result. Core projection is
/// mechanical data; admission and pending decisions belong to this type.
#[derive(Debug, Serialize)]
pub struct Institution {
    interpretation: &'static str,
    at: i64,
    source_sha256: String,
    arrangements_sha256: String,
    effects: Vec<Effect>,
    admissions: Vec<Decision>,
    state: Projection,
    pending: Vec<Value>,
    /// The earliest moment after `at` a consent wait ends for a proposal still pending: with no new record, the
    /// reading can change then.
    #[serde(skip)]
    pub next: Option<i64>,
}
impl Institution {
    pub fn projection(&self) -> &Projection {
        &self.state
    }
    pub fn effects(&self) -> &[Effect] {
        &self.effects
    }
    pub fn decisions(&self) -> &[Decision] {
        &self.admissions
    }
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).expect("institution serializes")
    }
}

struct Motion<'a> {
    act: &'a Act,
    ready_after: i64,
    rules: Vec<(Option<Scope>, Ratify)>,
    context: Vec<Effect>,
    decision: Decision,
}
fn is_birth(a: &Act) -> bool {
    matches!(a.kind, ActKind::Assert { .. } | ActKind::Supersede { .. })
}
fn source<'a>(log: &'a Log, id: &ActId) -> &'a Act {
    (log.acts().iter().find(|a| a.id == *id)).expect("validated effect source")
}
fn is_evidence(a: &Act) -> bool {
    matches!(
        a.kind,
        ActKind::Position { .. }
            | ActKind::Question { .. }
            | ActKind::Annotation { .. }
            | ActKind::Key { .. }
    )
}
fn targets(a: &Act) -> &[ActId] {
    match &a.kind {
        ActKind::Retract { target, .. } => core::slice::from_ref(target),
        ActKind::Revert { targets, .. } => targets,
        _ => &[],
    }
}
/// The proposal `s` places, when it is its author's own placement: written with it, or later before anyone spoke
/// to it (a carrier dates each entry after the newest it holds, and a placement names the proposal's id).
fn placing<'a>(log: &'a Log, s: &Act) -> Option<&'a Act> {
    let ActKind::Scoped { commitment: id, .. } = &s.kind else {
        return None;
    };
    let spoke = |c: &Act| match &c.kind {
        ActKind::Position { about, .. } => about == id.as_str(),
        ActKind::Supersede { old, .. } => old.contains(id),
        _ => targets(c).contains(id),
    };
    let quiet = !(log.acts().iter()).any(|c| c.ts_unix <= s.ts_unix && spoke(c));
    let mine = |b: &&Act| b.id == *id && is_birth(b) && b.actor == s.actor;
    let then = |b: &&Act| b.ts_unix == s.ts_unix || (quiet && b.ts_unix < s.ts_unix);
    (log.acts().iter()).find(mine).filter(then)
}
/// The one jurisdiction a proposal was placed in by its author's placement, if any; `None` when it was placed in two.
fn birth_scope(log: &Log, a: &Act) -> Option<Option<Scope>> {
    let found: BTreeSet<_> = (log.acts().iter())
        .filter(|s| placing(log, s).is_some_and(|b| b.id == a.id))
        .filter_map(|s| match &s.kind {
            ActKind::Scoped { scope, .. } => Some(scope.clone()),
            _ => None,
        })
        .collect();
    (found.len() <= 1).then(|| found.into_iter().next())
}
fn view(log: &Log, effects: &[Effect], at: i64) -> Result<Projection, String> {
    Projection::from_effects(log, effects, at).map_err(|e| e.to_string())
}

// Describe the actual changed objects. Repeal, undo, placement and electorate
// changes all feed this same requirement calculation, without per-verb powers.
fn changed<'a, T: PartialEq>(before: &'a [T], after: &'a [T]) -> impl Iterator<Item = &'a T> {
    before
        .iter()
        .chain(after)
        .filter(move |v| !before.contains(v) || !after.contains(v))
}

fn jurisdictions(before: &Projection, after: &Projection) -> BTreeSet<Option<Scope>> {
    let scope = |c: &Commitment| before.scope_of(c.id()).or(after.scope_of(c.id())).cloned();
    let mut scopes: BTreeSet<_> = changed(before.commitments(), after.commitments())
        .map(scope)
        .collect();
    scopes.extend(changed(before.bindings(), after.bindings()).map(|(_, s)| Some(s.clone())));
    scopes.extend(changed(before.grants(), after.grants()).map(|g| Some(g.scope.clone())));
    scopes.extend(changed(before.ratifications(), after.ratifications()).map(|r| r.scope.clone()));
    scopes.extend(changed(before.policies(), after.policies()).map(|p| p.scope.clone()));
    scopes
}

fn cancellation<'a>(log: &'a Log, a: &Act, effects: &[Effect]) -> Vec<&'a Act> {
    targets(a)
        .iter()
        .filter_map(|id| log.acts().iter().find(|b| b.id == *id && is_birth(b)))
        .filter(|b| !effects.iter().any(|e| e.source == b.id))
        .collect()
}

fn motion<'a>(log: &'a Log, a: &'a Act, effects: &[Effect], at: i64) -> Result<Motion<'a>, String> {
    // A request this profile cannot place is refused as unsupported: it never
    // takes effect, and it never stops the reading of anyone else's.
    let placed = |rules: Result<_, &str>| Motion {
        act: a,
        ready_after: at,
        rules: rules.clone().unwrap_or_default(),
        context: effects.to_vec(),
        decision: Decision {
            source: a.id.clone(),
            status: (rules.as_ref()).map_or(State::Refused, |_| State::Proposed),
            effective_at: None,
            requirements: Vec::new(),
            unsupported: rules.err().map(Into::into),
        },
    };
    let before = view(log, effects, at)?;
    let mut preview = effects.to_vec();
    preview.push(Effect {
        source: a.id.clone(),
        effective_at: at,
    });
    let after = view(log, &preview, at)?;
    let old = serde_json::to_value(&before).expect("projection serializes");
    let new = serde_json::to_value(&after).expect("projection serializes");
    let known = "commitments grants scopes ratifications policies";
    let unknown = |k: &String| !known.split(' ').any(|n| n == k) && old[k] != new[k];
    if (old.as_object().expect("projection object").keys()).any(unknown) {
        return Ok(placed(Err(
            "effect changes an institutional object this profile cannot yet classify",
        )));
    }
    let personal_exit = matches!(&a.kind, ActKind::Withdraw { holder, .. } if holder == &a.actor);
    let cancelled = cancellation(log, a, effects);
    let personal_cancel = !cancelled.is_empty()
        && cancelled.len() == targets(a).len()
        && cancelled.iter().all(|b| b.actor == a.actor);
    let mut scopes = if personal_exit || personal_cancel {
        BTreeSet::new()
    } else {
        jurisdictions(&before, &after)
    };
    if !(personal_exit || personal_cancel) {
        for b in cancelled {
            let Some(born) = birth_scope(log, b) else {
                return Ok(placed(Err(
                    "a proposal has conflicting initial jurisdictions",
                )));
            };
            scopes.insert(before.scope_of(&b.id).cloned().or(born));
        }
    }
    if scopes
        .iter()
        .any(|s| s.is_none() || before.holders_at(s.as_ref(), at).is_empty())
    {
        return Ok(placed(Err(
            "jurisdiction has no established electorate; supply initial arrangements",
        )));
    }
    Ok(placed(Ok(scopes
        .into_iter()
        .map(|scope| {
            let rule = before
                .procedure_at(scope.as_ref(), a.ts_unix)
                .cloned()
                .unwrap_or(Ratify::Standing);
            (scope, rule)
        })
        .collect())))
}

/// When a consent wait under `rule` ends for a proposal made at `from`; for `twice`, each wait, the second counted
/// from every moment its gap can end (a turnover's is some effect's moment).
fn waits(rule: &Ratify, from: i64, effects: &[Effect]) -> Vec<i64> {
    let day = |d: u32| i64::from(d) * 86_400;
    match rule {
        Ratify::Consent { days } => vec![from + day(*days)],
        Ratify::Twice { each, between } => {
            let first = waits(each, from, effects);
            let gaps = match between {
                Between::Days { days } => first.iter().map(|t| t + day(*days)).collect(),
                Between::Turnover => effects.iter().map(|e| e.effective_at).collect::<Vec<_>>(),
            };
            let second = gaps.into_iter().flat_map(|b| waits(each, b, effects));
            second.chain(first).collect()
        }
        _ => Vec::new(),
    }
}

fn context(log: &Log, m: &Motion<'_>, effects: &[Effect], at: i64) -> Result<Projection, String> {
    let mut selected = m.context.clone();
    for e in effects {
        if selected.iter().any(|old| old.source == e.source) {
            continue;
        }
        let a = source(log, &e.source);
        // Procedures are pinned at submission. Membership changes count only
        // after their admitted effective times; an unadmitted grant never votes.
        if !matches!(
            a.kind,
            ActKind::Ratification { .. } | ActKind::Policy { .. } | ActKind::Scoped { .. }
        ) {
            selected.push(e.clone());
        }
    }
    view(log, &selected, at)
}

fn settle(
    log: &Log,
    motions: &mut [Motion<'_>],
    effects: &mut Vec<Effect>,
    at: i64,
) -> Result<(), String> {
    loop {
        let mut completed = false;
        for m in motions
            .iter_mut()
            .filter(|m| m.decision.status == crate::AdmissionState::Proposed)
        {
            let evidence = context(log, m, effects, at)?;
            let cancelled = effects.iter().any(|e| {
                evidence.is_live(&e.source) && targets(source(log, &e.source)).contains(&m.act.id)
            });
            if cancelled {
                m.ready_after = at;
                continue;
            }
            m.decision.requirements = m
                .rules
                .iter()
                .map(|(scope, rule)| Requirement {
                    scope: scope.clone(),
                    rule: rule.clone(),
                    verdict: evidence.ratify_under(
                        rule,
                        &Proposal {
                            id: &m.act.id,
                            scope: scope.as_ref(),
                            at: m.act.ts_unix,
                            actor: &m.act.actor,
                        },
                        at,
                    ),
                })
                .collect();
            let (status, since) = crate::decision::resolve(
                m.decision.requirements.iter().map(|r| &r.verdict),
                m.ready_after,
            );
            m.decision.status = status;
            if let Some(since) = since {
                effects.push(Effect {
                    source: m.act.id.clone(),
                    effective_at: since,
                });
                m.decision.effective_at = Some(since);
                completed = true;
            } else if status == crate::AdmissionState::Proposed {
                // A later authority reversal must not backdate an admission
                // that this interpreter already observed could not pass.
                m.ready_after = at;
            }
        }
        if !completed {
            return Ok(());
        }
    }
}

/// Interpret from explicit initial effects. Raw records remain unchanged.
pub fn interpret(log: &Log, arrangements: &Arrangements, now: i64) -> Result<Institution, String> {
    if now < arrangements.boundary {
        return Err("view predates initial arrangements".into());
    }
    if !canon_core::sign::verify(log.acts()).unverified.is_empty() {
        return Err("source contains unverified acts".into());
    }
    // An effect stated for after the boundary is a fact the group decides
    // outside the record (who belongs, say): applied at its time, unasked.
    let (mut effects, later): (Vec<_>, Vec<_>) = (arrangements.effects.iter().cloned())
        .partition(|e| e.effective_at <= arrangements.boundary);
    view(log, &effects, arrangements.boundary)?;
    let unknown = |id: &ActId| !log.acts().iter().any(|a| a.id == *id);
    let later: BTreeMap<_, _> = later
        .into_iter()
        .map(|e| (e.source, e.effective_at))
        .collect();
    if later.keys().any(unknown) {
        return Err("an initial effect names no source record".into());
    }
    let mut motions = Vec::new();
    let roots: BTreeSet<_> = arrangements.effects.iter().map(|e| &e.source).collect();
    if (arrangements.pending.iter()).any(|id| roots.contains(id) || unknown(id)) {
        return Err("pending arrangement must name an unselected source record".into());
    }
    // Unselected births already pending at activation remain proposals under
    // the declared arrangements, rather than silently becoming active.
    // A proposal is read once its author placed it, with that placement.
    let placings: Vec<_> = (log.acts().iter())
        .filter_map(|s| Some((placing(log, s)?, s.ts_unix)))
        .collect();
    let placed = |a: &Act| {
        (placings.iter())
            .filter(|(b, _)| b.id == a.id)
            .fold(a.ts_unix, |t, (_, at)| t.max(*at))
    };
    let mut remaining: Vec<_> = (log.acts().iter())
        .filter_map(|a| match later.get(&a.id).copied() {
            Some(at) => (at <= now).then_some((at, a, true)),
            None => (!roots.contains(&&a.id)
                && placed(a) <= now
                && (a.ts_unix > arrangements.boundary || arrangements.pending.contains(&a.id)))
            .then_some((placed(a).max(arrangements.boundary), a, false)),
        })
        .collect();
    remaining.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.id.cmp(&b.1.id)));
    let mut i = 0;
    while i < remaining.len() {
        let at = remaining[i].0;
        settle(log, &mut motions, &mut effects, at)?;
        let end =
            (remaining[i..].iter().position(|a| a.0 != at)).map_or(remaining.len(), |n| i + n);
        let (applied, asked): (Vec<_>, Vec<_>) = (remaining[i..end].iter())
            .partition(|&&(_, a, stated)| stated || is_evidence(a) || placing(log, a).is_some());
        let effect = |&&(_, a, _): &&(i64, &Act, bool)| Effect {
            source: a.id.clone(),
            effective_at: at,
        };
        effects.extend(applied.iter().map(effect));
        let before = effects.clone();
        for &&(_, a, _) in &asked {
            motions.push(motion(log, a, &before, at)?);
        }
        // A still-pending proposal may be withdrawn before same-time assent
        // makes it a rule. Previously settled rules are never reopened here.
        motions.sort_by_key(|m| usize::from(targets(m.act).is_empty()));
        settle(log, &mut motions, &mut effects, at)?;
        i = end;
    }
    settle(log, &mut motions, &mut effects, now)?;
    let state = view(log, &effects, now)?;
    let mut pending = Vec::new();
    for m in &motions {
        if !is_birth(m.act) || effects.iter().any(|e| e.source == m.act.id) {
            continue;
        }
        let cancel = effects
            .iter()
            .filter(|e| state.is_live(&e.source))
            .map(|e| (source(log, &e.source), e))
            .find(|(a, _)| targets(a).contains(&m.act.id));
        if cancel.is_some_and(|(a, _)| matches!(a.kind, ActKind::Revert { .. })) {
            continue;
        }
        let status = if let Some((_, e)) = cancel {
            Status::Retracted { at: e.effective_at }
        } else if let Some((at, by, why)) = (m.decision.requirements.iter())
            .find_map(|r| match &r.verdict {
                Verdict::Refused { at, by, why, .. } => Some((*at, by.clone(), why.clone())),
                _ => None,
            })
            .or_else(|| {
                let why = m.decision.unsupported.clone()?;
                Some((m.act.ts_unix, "shared-assent-v2".into(), why))
            })
        {
            Status::Refused { at, by, why }
        } else {
            Status::Proposed {
                needs: "assent under the proposal's governing procedure".into(),
            }
        };
        let text = match &m.act.kind {
            ActKind::Assert { text, .. } | ActKind::Supersede { text, .. } => text,
            _ => unreachable!(),
        };
        pending.push(json!({"id":m.act.id, "text":text, "actor":m.act.actor, "status":status, "scope":state.scope_of(&m.act.id), "asserted_at":m.act.ts_unix}));
    }
    let waiting = (motions.iter()).filter(|m| m.decision.status == State::Proposed);
    let asked = waiting.flat_map(|m| m.rules.iter().map(|(_, r)| (r, m.act.ts_unix)));
    let next = (asked.flat_map(|(r, at)| waits(r, at, &effects)))
        .filter(|t| *t > now)
        .min();
    let manifest = serde_json::to_string(arrangements).expect("arrangements serialize");
    Ok(Institution {
        interpretation: "shared-assent-v2",
        at: now,
        source_sha256: canon_core::id::digest_hex(log.render().as_bytes()),
        arrangements_sha256: canon_core::id::digest_hex(manifest.as_bytes()),
        effects,
        admissions: motions.into_iter().map(|m| m.decision).collect(),
        state,
        pending,
        next,
    })
}

#[cfg(test)]
mod tests;
