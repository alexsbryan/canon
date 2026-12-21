//! Source-linked temporal admission. The fixed-basis v1 reader remains available.
use crate::{decision::asked, AdmissionState as State};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    string::{String, ToString},
    vec::Vec,
};
use canon_core::{
    ratify::personal_owner, Act, ActId, ActKind as K, AdoptedRatify, Between, Commitment, Decides,
    Effect, Grant, Log, Projection, Ratify, Scope, Status, Verdict,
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
    status: State,
    effective_at: Option<i64>,
    requirements: Vec<Requirement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unsupported: Option<String>,
    /// When it was put to its rooms: its author's first placement, or its writing; its procedure and electorate are
    /// those of this moment.
    #[serde(skip)]
    pub filed: i64,
}
impl Decision {
    /// Why this profile could not place the request, if that refused it.
    pub fn unsupported(&self) -> Option<&str> {
        self.unsupported.as_deref()
    }
    /// The first refused requirement in decision order. An unsupported request can have none.
    pub fn first_refusal(&self) -> Option<(i64, String, String)> {
        self.requirements.iter().find_map(|r| match &r.verdict {
            Verdict::Refused { at, by, why, .. } => Some((*at, by.clone(), why.clone())),
            _ => None,
        })
    }
    pub fn source(&self) -> &ActId {
        &self.source
    }
    pub fn status(&self) -> State {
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
    /// Every grant of the standing it would end, by holder and room: left out of who decides it (see `motion`).
    ended: Vec<Grant>,
    decision: Decision,
    /// The evidence last read, and how many effects there were then.
    seen: Option<(usize, Projection)>,
}
/// This interpretation's name: what a reading says produced it, and who refused what it couldn't place.
const V2: &str = "shared-assent-v2";
type Ids<'a> = BTreeMap<&'a ActId, &'a Act>;
type Reading<T> = Result<T, String>;
pub(crate) fn effect(source: &ActId, effective_at: i64) -> Effect {
    Effect {
        source: source.clone(),
        effective_at,
    }
}
fn is_birth(a: &Act) -> bool {
    matches!(a.kind, K::Assert { .. } | K::Supersede { .. })
}
fn is_evidence(a: &Act) -> bool {
    matches!(
        a.kind,
        K::Position { .. } | K::Question { .. } | K::Annotation { .. } | K::Key { .. }
    )
}
pub(crate) fn targets(a: &Act) -> &[ActId] {
    match &a.kind {
        K::Retract { target, .. } => core::slice::from_ref(target),
        K::Revert { targets, .. } => targets,
        _ => &[],
    }
}
/// A missing filing is unplaced. Two distinct rooms at the first instant leave the filing without a unique room.
pub(crate) type Filings<'a> = BTreeMap<&'a ActId, (i64, Option<&'a Scope>)>;
/// An author's placement qualifies at writing, or later until anyone speaks to the motion.
fn placed_by<'a>(log: &'a Log, s: &'a Act) -> Option<(&'a ActId, &'a Scope)> {
    let K::Scoped { commitment, scope } = &s.kind else {
        return None;
    };
    let id = commitment;
    let spoke = |c: &Act| match &c.kind {
        K::Position { about, .. } => about == id.as_str(),
        K::Supersede { old, .. } => old.contains(id),
        _ => targets(c).contains(id),
    };
    let quiet = !(log.acts().iter()).any(|c| c.ts_unix <= s.ts_unix && spoke(c));
    let mine =
        |b: &&Act| b.id == *id && (is_birth(b) || !targets(b).is_empty()) && b.actor == s.actor;
    let then = |b: &&Act| b.ts_unix == s.ts_unix || (quiet && b.ts_unix < s.ts_unix);
    log.acts().iter().find(mine).filter(then)?;
    Some((id, scope))
}
/// Whether `a` undoes or replaces any of `ids`.
pub(crate) fn undoes(a: &Act, ids: &BTreeSet<&ActId>) -> bool {
    match &a.kind {
        K::Revert { targets: t, .. } | K::Supersede { old: t, .. } => {
            t.iter().any(|t| ids.contains(t))
        }
        _ => false,
    }
}
/// Each proposal's filing, and each placement made at its first instant (by placement id, of which proposal). The
/// one decider of where and when a proposal was put: interpret, and the group reader.
pub(crate) fn filings(log: &Log) -> (Filings<'_>, BTreeMap<&ActId, &ActId>) {
    let (mut filings, mut first) = (Filings::new(), BTreeMap::new());
    // Log::from_acts orders by timestamp. Keep ties at the first instant. Later moves stay separate requests.
    let candidates = |s| Some((s, placed_by(log, s)?));
    for (s, (id, room)) in log.acts().iter().filter_map(candidates) {
        let (at, scope) = filings.entry(id).or_insert((s.ts_unix, Some(room)));
        if *at == s.ts_unix {
            first.insert(&s.id, id);
            *scope = scope.filter(|r| *r == room);
        }
    }
    (filings, first)
}
fn view(log: &Log, effects: &[Effect], at: i64) -> Result<Projection, String> {
    Projection::from_effects(log, effects, at).map_err(|e| e.to_string())
}

// Describe the actual changed objects. Repeal, undo, placement and electorate
// changes all feed this same requirement calculation, without per-verb powers.
fn changed<'a, T: PartialEq>(before: &'a [T], after: &'a [T]) -> impl Iterator<Item = &'a T> {
    (before.iter().chain(after)).filter(move |v| !before.contains(v) || !after.contains(v))
}

fn jurisdictions(before: &Projection, after: &Projection) -> BTreeSet<Option<Scope>> {
    let scope = |c: &Commitment| before.scope_of(c.id()).or(after.scope_of(c.id())).cloned();
    let commitments = changed(before.commitments(), after.commitments());
    let mut scopes: BTreeSet<_> = commitments.map(scope).collect();
    scopes.extend(changed(before.bindings(), after.bindings()).map(|(_, s)| Some(s.clone())));
    // Who holds a room is for the room that made it: the room above, or a top room itself (Scope::given_by).
    scopes.extend(changed(before.grants(), after.grants()).map(|g| Some(g.scope.given_by())));
    scopes.extend(changed(before.ratifications(), after.ratifications()).map(|r| r.scope.clone()));
    scopes.extend(changed(before.policies(), after.policies()).map(|p| p.scope.clone()));
    scopes
}

fn cancellation<'a>(log: &'a Log, a: &Act, effects: &[Effect]) -> Vec<&'a Act> {
    let born = |id: &ActId| log.acts().iter().find(|b| b.id == *id && is_birth(b));
    let open = |b: &&Act| !effects.iter().any(|e| e.source == b.id);
    targets(a).iter().filter_map(born).filter(open).collect()
}

fn motion<'a>(
    (log, ids, filings): (&'a Log, &Ids, &Filings),
    (a, filed): (&'a Act, i64),
    effects: &[Effect],
    at: i64,
) -> Result<Motion<'a>, String> {
    // A request this profile cannot place is refused as unsupported: it never
    // takes effect, and it never stops the reading of anyone else's.
    let placed = |rules: Result<_, &str>| Motion {
        act: a,
        ready_after: at,
        rules: rules.clone().unwrap_or_default(),
        context: effects.to_vec(),
        ended: Vec::new(),
        seen: None,
        decision: Decision {
            source: a.id.clone(),
            status: (rules.as_ref()).map_or(State::Refused, |_| State::Proposed),
            effective_at: None,
            requirements: Vec::new(),
            unsupported: rules.err().map(Into::into),
            filed,
        },
    };
    let refused = |why| Ok(placed(Err(why)));
    let origin = |a: &Act| filings.get(&a.id).map_or(Some(None), |(_, s)| s.map(Some));
    let conflict = "a proposal has conflicting initial jurisdictions";
    if origin(a).is_none() {
        return refused(conflict);
    }
    let before = view(log, effects, at)?;
    let mut preview = effects.to_vec();
    preview.push(effect(&a.id, at));
    let after = view(log, &preview, at)?;
    let old = serde_json::to_value(&before).expect("projection serializes");
    let new = serde_json::to_value(&after).expect("projection serializes");
    let known = "commitments grants scopes ratifications policies";
    let unknown = |k: &String| !known.split(' ').any(|n| n == k) && old[k] != new[k];
    // Taking back your own word is yours, as in canon's fold: no longer live, it counts toward nothing.
    let mine = |w: &Act| w.actor == a.actor && matches!(w.kind, K::Position { .. });
    let takes_back = matches!(a.kind, K::Revert { .. })
        && (targets(a).iter()).all(|t| log.acts().iter().any(|w| w.id == *t && mine(w)));
    if !takes_back && (old.as_object().expect("projection object").keys()).any(unknown) {
        return refused("effect changes an institutional object this profile cannot yet classify");
    }
    let personal_exit = matches!(&a.kind, K::Withdraw { holder, .. } if holder == &a.actor);
    let cancelled = cancellation(log, a, effects);
    let personal_cancel = !cancelled.is_empty()
        && cancelled.len() == targets(a).len()
        && cancelled.iter().all(|b| b.actor == a.actor);
    let personal = personal_exit || personal_cancel || takes_back;
    let mut scopes = BTreeSet::new();
    if !personal {
        scopes = jurisdictions(&before, &after);
        for b in cancelled {
            let Some(born) = origin(b) else {
                return refused(conflict);
            };
            scopes.insert(before.scope_of(&b.id).or(born).cloned());
        }
        // Of the room it was placed in and a room it changes, the higher decides alone (canon-core's Scope::over).
        if let Some(room) = before.scope_of(&a.id) {
            let over = |s: &Option<Scope>| room.over(s.as_ref(), !targets(a).is_empty());
            if let Some(Err(why)) = scopes.iter().map(over).find(Result::is_err) {
                return refused(&why);
            }
            let above = scopes.iter().any(|s| over(s) == Ok(Decides::Target));
            scopes
                .retain(|s| over(s) != Ok(Decides::Placed) && (s.as_ref() != Some(room) || !above));
            scopes.extend((!above).then(|| Some(room.clone())));
        }
    }
    // Standing the change would end never decides it: each room is put to those who'd hold it without that
    // standing, so a group takes back a role it gave by its own procedure. A person's own room stays theirs.
    // Every grant of that holder in that room is left out, so a re-grant's older one with it.
    let kept = |g: &Grant| (after.grants().iter()).any(|h| h.act == g.act && h.held_at(at));
    let gone = |g: &Grant| !personal && g.held_at(at) && !kept(g);
    let who = |g: &Grant| (g.actor.clone(), g.scope.clone());
    let pair = |g: &&Grant| before.grants().iter().any(|e| gone(e) && who(e) == who(g));
    let mut m = placed(Ok(Vec::new()));
    m.ended = before.grants().iter().filter(pair).cloned().collect();
    if (m.ended.iter()).any(|g| personal_owner(&g.scope) == Some(g.actor.as_str())) {
        return refused("a person's own room is theirs: only they can step down from it");
    }
    // A room's procedure never reads a grant, so it is read from who holds it without that standing too.
    let before = if m.ended.is_empty() {
        before
    } else {
        context(log, ids, &m, effects, at)?
    };
    let unheld = |s: &Option<Scope>| s.is_none() || before.holders_at(s.as_ref(), at).is_empty();
    if scopes.iter().any(unheld) && m.ended.is_empty() {
        return refused("jurisdiction has no established electorate; supply initial arrangements");
    } else if scopes.iter().any(unheld) {
        return refused("only those it would remove hold a room it changes: they can step down");
    }
    let rule = |s: Option<Scope>| {
        let rule = before.procedure_at(s.as_ref(), filed).cloned();
        (s, rule.unwrap_or(Ratify::Standing))
    };
    m.rules = scopes.into_iter().map(rule).collect();
    // Its evidence until anything more is admitted is what it was placed against.
    m.seen = Some((effects.len(), before));
    Ok(m)
}

/// When a consent wait under `rule` ends for a proposal made at `from`; for `twice`, each wait, the second counted
/// from every moment its gap can end (a turnover's is some effect's moment).
pub fn waits(rule: &Ratify, from: i64, effects: &[Effect]) -> Vec<i64> {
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

fn context(log: &Log, ids: &Ids, m: &Motion, effects: &[Effect], at: i64) -> Reading<Projection> {
    // Procedures are pinned at submission. Membership changes count only
    // after their admitted effective times; an unadmitted grant never votes.
    let pinned = |a: &Act| {
        matches!(
            a.kind,
            K::Ratification { .. } | K::Policy { .. } | K::Scoped { .. }
        )
    };
    let mut selected = m.context.clone();
    let mut known: BTreeSet<_> = selected.iter().map(|e| e.source.clone()).collect();
    for e in effects {
        if !pinned(ids[&e.source]) && known.insert(e.source.clone()) {
            selected.push(e.clone());
        }
    }
    selected.retain(|e| !m.ended.iter().any(|g| g.act == e.source));
    view(log, &selected, at)
}

/// Whether `a`, admitted after a motion's evidence was read, can change how the motion `m` stands. A verdict reads
/// the positions about its own proposal, who holds its rooms and the clock; the evidence never takes a procedure or
/// placement admitted later; and only a reversal, retraction or supersession cancels. Anything else can't.
fn bears_on(a: &Act, m: &ActId) -> bool {
    match &a.kind {
        K::Position { about, .. } => about == m.as_str(),
        K::Assert { .. } | K::Annotation { .. } | K::Question { .. } | K::Scoped { .. } => false,
        K::Ratification { .. } | K::Policy { .. } => false,
        _ => true,
    }
}

fn settle(
    (log, ids): (&Log, &Ids),
    motions: &mut [Motion<'_>],
    effects: &mut Vec<Effect>,
    at: i64,
) -> Result<(), String> {
    loop {
        let mut completed = false;
        for m in (motions.iter_mut()).filter(|m| m.decision.status == State::Proposed) {
            // The evidence last read stands while nothing admitted since bears on this motion: a projection is the
            // same whenever it is asked, and `effects` only grows.
            let stale = |(n, _): &(usize, Projection)| {
                (effects[*n..].iter()).any(|e| bears_on(ids[&e.source], &m.act.id))
            };
            if m.seen.as_ref().is_none_or(stale) {
                m.seen = Some((effects.len(), context(log, ids, m, effects, at)?));
            }
            let (read, evidence) = m.seen.as_mut().expect("evidence just read");
            *read = effects.len();
            // A cancellation counts once live; what is live was selected, so is among `effects`.
            let cancels = |a: &&Act| targets(a).contains(&m.act.id) && evidence.is_live(&a.id);
            if ids.values().any(cancels) {
                m.ready_after = at;
                continue;
            }
            let filed = m.decision.filed;
            let judged = |(s, rule): &(Option<Scope>, Ratify)| Requirement {
                scope: s.clone(),
                rule: rule.clone(),
                verdict: evidence.ratify_under(rule, &asked(m.act, s.as_ref(), filed), at),
            };
            m.decision.requirements = m.rules.iter().map(judged).collect();
            let verdicts = m.decision.requirements.iter().map(|r| &r.verdict);
            let (status, since) = crate::decision::resolve(verdicts, m.ready_after);
            m.decision.status = status;
            if let Some(since) = since {
                effects.push(effect(&m.act.id, since));
                m.decision.effective_at = Some(since);
                completed = true;
            } else if status == State::Proposed {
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
    let later = BTreeMap::from_iter(later.into_iter().map(|e| (e.source, e.effective_at)));
    if later.keys().any(unknown) {
        return Err("an initial effect names no source record".into());
    }
    let ids: Ids = log.acts().iter().map(|a| (&a.id, a)).collect();
    let mut motions = Vec::new();
    let roots: BTreeSet<_> = arrangements.effects.iter().map(|e| &e.source).collect();
    if (arrangements.pending.iter()).any(|id| roots.contains(id) || unknown(id)) {
        return Err("pending arrangement must name an unselected source record".into());
    }
    // Unselected births already pending at activation remain proposals under
    // the declared arrangements, rather than silently becoming active.
    // A proposal is read once its author placed it, with that placement.
    let (filings, first) = filings(log);
    let placed = |a: &Act| filings.get(&a.id).map_or(a.ts_unix, |f| f.0);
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
        settle((log, &ids), &mut motions, &mut effects, at)?;
        let end =
            (remaining[i..].iter().position(|a| a.0 != at)).map_or(remaining.len(), |n| i + n);
        let (applied, asked): (Vec<_>, Vec<_>) = (remaining[i..end].iter())
            .partition(|&&(_, a, stated)| stated || is_evidence(a) || first.contains_key(&a.id));
        effects.extend(applied.iter().filter_map(|&&(_, a, stated)| {
            let conflict = first.get(&a.id).is_some_and(|id| filings[id].1.is_none());
            (stated || !conflict).then(|| effect(&a.id, at))
        }));
        let before = effects.clone();
        for &&(_, a, _) in &asked {
            motions.push(motion((log, &ids, &filings), (a, placed(a)), &before, at)?);
        }
        // A still-pending proposal may be withdrawn before same-time assent
        // makes it a rule. Previously settled rules are never reopened here.
        motions.sort_by_key(|m| usize::from(targets(m.act).is_empty()));
        settle((log, &ids), &mut motions, &mut effects, at)?;
        i = end;
    }
    settle((log, &ids), &mut motions, &mut effects, now)?;
    let state = view(log, &effects, now)?;
    let mut pending = Vec::new();
    for m in &motions {
        if !is_birth(m.act) || effects.iter().any(|e| e.source == m.act.id) {
            continue;
        }
        let cancels =
            |(a, _): &(&Act, &Effect)| targets(a).contains(&m.act.id) && state.is_live(&a.id);
        let cancel = effects.iter().map(|e| (ids[&e.source], e)).find(cancels);
        if cancel.is_some_and(|(a, _)| matches!(a.kind, K::Revert { .. })) {
            continue;
        }
        let unsupported = || Some((m.act.ts_unix, V2.into(), m.decision.unsupported.clone()?));
        let status = if let Some((_, e)) = cancel {
            Status::Retracted { at: e.effective_at }
        } else if let Some((at, by, why)) = m.decision.first_refusal().or_else(unsupported) {
            Status::Refused { at, by, why }
        } else {
            Status::Proposed {
                needs: "assent under the proposal's governing procedure".into(),
            }
        };
        let (K::Assert { text, .. } | K::Supersede { text, .. }) = &m.act.kind else {
            unreachable!()
        };
        pending.push(json!({"id":m.act.id, "text":text, "actor":m.act.actor, "status":status, "scope":state.scope_of(&m.act.id), "asserted_at":m.act.ts_unix}));
    }
    let waiting = (motions.iter()).filter(|m| m.decision.status == State::Proposed);
    let asked = waiting.flat_map(|m| m.rules.iter().map(|(_, r)| (r, m.decision.filed)));
    let next = asked.flat_map(|(r, at)| waits(r, at, &effects));
    let next = next.filter(|t| *t > now).min();
    let manifest = serde_json::to_string(arrangements).expect("arrangements serialize");
    Ok(Institution {
        interpretation: V2,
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

/// A group's adoption of this reader for a room, read at a moment.
#[derive(Debug)]
pub enum Adopted {
    /// Not adopted by then; `next` is the earliest later moment the same record can say otherwise.
    Not { next: Option<i64> },
    /// Adopted: the starting agreement, and the reading from it.
    Read(Arrangements, alloc::boxed::Box<Institution>),
}

/// The institution a group adopted for `scope`, read at `at`. `stated` are the facts its carrier keeps outside the
/// record (who joined and who left), each applied at its time with nobody's assent asked; `acts` are what people
/// wrote. The group adopts this reader for `scope` when its older reading (canon's fold) first ratifies a procedure
/// for `scope`: that ratification and the facts stated by then are the starting agreement, and this reader decides
/// everything after, a change to the room's procedure included. So the fold is never shown a reversal or
/// supersession of a procedure for `scope`: under the older reading one member could undo the adoption alone, and
/// the group would have left the reader it agreed to by nobody's agreement. An act whose signature canon does not
/// count is left out of both readings.
pub fn adopted(acts: &[Act], stated: &[Act], scope: &Scope, at: i64) -> Reading<Adopted> {
    let all: Vec<_> = stated.iter().chain(acts).cloned().collect();
    let unverified = canon_core::sign::verify(&all).unverified;
    let room = |a: &&Act| matches!(&a.kind, K::Ratification { scope: Some(s), .. } if s == scope);
    let rooms: BTreeSet<_> = all.iter().filter(room).map(|a| &a.id).collect();
    let counted = |a: &&Act| !unverified.iter().any(|(id, _)| *id == a.id);
    let folded = |a: &&Act| counted(a) && !undoes(a, &rooms);
    let fold = Log::from_acts(all.iter().filter(folded).cloned().collect()).derive_at(at);
    let rooms = (fold.ratifications().iter()).filter(|r| r.scope.as_ref() == Some(scope));
    let since = |r: &AdoptedRatify| match r.verdict {
        Verdict::Ratified { since, .. } => (since <= at).then(|| (since, r.act.clone())),
        _ => None,
    };
    let mut effects: Vec<_> = stated.iter().map(|a| effect(&a.id, a.ts_unix)).collect();
    let Some((boundary, start)) = rooms.clone().filter_map(since).min() else {
        let waits = rooms.flat_map(|r| waits(&r.under, r.at, &effects));
        let next = (all.iter().map(|a| a.ts_unix).chain(waits)).filter(|t| *t > at);
        return Ok(Adopted::Not { next: next.min() });
    };
    effects.push(effect(&start, boundary));
    let arrangements = Arrangements {
        boundary,
        effects,
        pending: Vec::new(),
    };
    let log = Log::from_acts(all.iter().filter(counted).cloned().collect());
    let read = interpret(&log, &arrangements, at)?;
    Ok(Adopted::Read(arrangements, read.into()))
}

#[cfg(test)]
mod tests;
