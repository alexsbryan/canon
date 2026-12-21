// SPDX-License-Identifier: AGPL-3.0-or-later
//! One read of one verified group alternative at a stated time: what the group decided, with the evidence that explains
//! it. Every room is read here, the main room included. Nothing here issues permission: what a decision lets happen
//! is its consumer's. The edition is fixed by the consuming contract; no caller-selected rule overrides it.
use crate::{interpret, temporal::effect, temporal::targets, waits, AdmissionState, Arrangements};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    string::{String, ToString},
    vec::Vec,
};
use canon_core::{
    Act, ActId, ActKind as K, Canon, Decides, Effect, Log, Person, Projection, Pull, Ratify, Scope,
    Stated, Status, Verdict,
};

/// The reading a consuming contract pins: which answers count, and whether room terms and waits are rechecked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edition {
    /// Answers in the filing second do not count.
    BeforeSameSecond,
    /// Answers count from the filing second.
    AtFiling,
    /// As `AtFiling`, and a grant's term end and a waiting room change's wait end are rechecks.
    WithTerms,
}

/// What the caller's decoder says a setting's text declares. It never supplies a winner, a filing time, an electorate
/// or a rule: those are canon's to derive.
pub struct Declaration {
    /// The room the text names; `None` is the main room.
    pub scope: Option<Scope>,
    pub kind: Kind,
}

/// The facts a setting's text carries that change how canon files it.
pub enum Kind {
    /// Placement, admission and the deciding room are derived from the scope alone.
    Ordinary,
    /// A seat for `member`: whether they were away at filing, or have been since it was agreed, is read.
    Track { member: String },
    /// Only `issuer` may file it, placed in `required`; it is filed when placed there, if later than written.
    Placed { issuer: String, required: String },
    /// About `member`, who must belong at filing, and filed no earlier than `earliest`.
    Requires { member: String, earliest: i64 },
}

/// Why an act was not handed to canon's reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Excluded {
    /// Written after the reading's time.
    Ahead,
    /// An answer in or before its proposal's filing second, under `Edition::BeforeSameSecond`.
    Early,
    /// Undoes or replaces a procedure: a procedure changes only by adopting another.
    UndoesProcedure,
    /// Its author placed it in a room other than the one it names, or in two rooms at once.
    PlacedElsewhere,
}

/// A tracked member's absence. A return never undoes an earlier one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Absence {
    AtFiling,
    SinceAgreement,
}

/// What one alternative decided at a time. Only `read` constructs one.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Reading<'a> {
    /// Each act not read, by id, and why.
    pub excluded: BTreeMap<String, Excluded>,
    /// Each filing in filing order: a removal of two settings is two filings, one per target.
    pub filings: Vec<Filed<'a>>,
    /// Procedure proposals and undecoded prose, each with its own decision.
    pub others: Vec<(Act, Decision)>,
    /// The procedure in force in each room that has adopted one.
    pub procedures: Vec<(Option<Scope>, Ratify)>,
    /// Who was given, took back or left a room, and changes still asked or turned down.
    pub rooms: Vec<Change>,
    /// The earliest later moment the same record can read differently.
    pub next: Option<i64>,
    /// Some part of the record could not be interpreted: the reading is incomplete.
    pub unread: bool,
}

/// One filing of a setting, or of its removal.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Filed<'a> {
    pub act: &'a Act,
    /// The room the setting names, even where a room above decides it.
    pub scope: Option<Scope>,
    pub filed: i64,
    /// The setting this filing removes, if it is a removal.
    pub removes: Option<String>,
    pub decision: Decision,
    /// Set only for an agreed `Kind::Track`.
    pub absence: Option<Absence>,
}

/// How a filing stands, who decides it and every answer to it that survives, in time order.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Decision {
    pub outcome: Outcome,
    pub electorate: Vec<String>,
    /// A person's every answer, not only their last.
    pub answers: Vec<Stated>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Nobody held the room it was filed in.
    Outside,
    /// Its author did not hold the room.
    NotHolder,
    /// Its `Kind::Requires` member did not belong at filing.
    NotMember,
    /// Filed before its `Kind::Requires` earliest time.
    TooEarly,
    /// The deciding room had no procedure.
    NoProcedure,
    /// Its author filed the same words while their earlier filing was still open.
    Repeated,
    Waiting(Pending),
    /// Agreed, from the time where known.
    Agreed(Option<i64>),
    Refused(Refusal),
    Withdrawn,
    Superseded,
}

/// What a waiting filing still needs, in the round canon counts now.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Pending {
    /// A second round's electorate, when it differs from the first.
    pub second: Option<Vec<String>>,
    pub unanswered: Vec<String>,
    pub needs: Option<Needs>,
    pub deadline: Option<i64>,
}

/// The fewest more votes that decide something, and whose could.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Needs {
    pub yeses: u32,
    pub from: Vec<String>,
}

/// Both ways a waiting room change can be stopped. Unknown and none are distinct: `None` is not zero.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Stops {
    /// The nos on which canon would refuse it now.
    pub refused: Option<Needs>,
    /// The nos after which it cannot pass whatever the rest say.
    pub cannot_pass: Option<Needs>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turned {
    Objection,
    NobodyDecides,
    CantCarry,
}

/// Who turned something down, why and when.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Refusal {
    pub why: Turned,
    pub by: Vec<String>,
    pub at: i64,
}

/// A change of who holds a room.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Change {
    pub source: ActId,
    pub scope: Scope,
    pub actor: String,
    pub at: i64,
    pub kind: ChangeKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeKind {
    /// Given, until the term's end where it has one.
    Given(Option<i64>),
    TakenBack,
    /// Its holder left the group.
    Left,
    Asked(Option<Stops>),
    TurnedDown(Refusal),
}

type Asked<'a> = (&'a Act, Option<&'a Scope>, i64);
type Facts<'a> = Vec<(&'a Act, i64)>;
enum Settled {
    Waiting,
    Agreed(i64),
    Refused(i64, String),
}
enum ResultAt {
    Live,
    Waiting,
    Refused(i64, String, BTreeSet<String>),
}
struct Reader<'a> {
    edition: Edition,
    root: String,
    at: i64,
    stated: Vec<Effect>,
    answers: BTreeMap<&'a str, Vec<&'a Act>>,
    changes: BTreeMap<ActId, (Ratify, Settled)>,
    rooms: Vec<(&'a Act, i64, ResultAt)>,
    view: Option<Projection>,
    unread: bool,
    members: &'a [Act],
    rights: Facts<'a>,
    enacted: Facts<'a>,
    undo: BTreeMap<&'a str, Vec<&'a Act>>,
}
fn procedure(a: &Act) -> (Option<&Scope>, &Ratify) {
    let K::Ratification { scope, rule, .. } = &a.kind else {
        unreachable!("procedure index")
    };
    (scope.as_ref(), rule)
}
impl<'a> Reader<'a> {
    fn read(
        events: &'a [Act],
        members: &'a [Act],
        at: i64,
        root: &str,
        base: &Canon,
        edition: Edition,
    ) -> Self {
        let mut plan = Self {
            edition,
            root: root.to_string(),
            at,
            members,
            stated: members.iter().map(|a| effect(&a.id, a.ts_unix)).collect(),
            changes: BTreeMap::new(),
            answers: BTreeMap::new(),
            undo: BTreeMap::new(),
            rooms: Vec::new(),
            view: None,
            unread: false,
            rights: Vec::new(),
            enacted: Vec::new(),
        };
        let mut depths = BTreeMap::<usize, BTreeMap<&Scope, Vec<&Act>>>::new();
        let mut methods = Vec::new();
        for a in events {
            match &a.kind {
                K::Position { about, .. } => plan.answers.entry(about).or_default().push(a),
                K::Revert { targets, .. } => {
                    for t in targets {
                        plan.undo.entry(t.as_str()).or_default().push(a);
                    }
                }
                K::Ratification { .. } if a.ts_unix <= at => methods.push(a),
                K::Withdraw { scope, .. } if scope.as_str() == root => {}
                K::Grant { scope, .. } | K::Withdraw { scope, .. } if !members.contains(a) => {
                    depths
                        .entry(scope.depth())
                        .or_default()
                        .entry(scope)
                        .or_default()
                        .push(a);
                }
                _ => {}
            }
        }
        methods.sort_by_key(|a| (a.ts_unix, &a.id));
        let log = (!depths.is_empty()).then(|| Log::from_acts(events.to_vec()));
        // A level reads one snapshot. Its outputs enter the next snapshot together.
        for layer in depths.values().map(Some).chain([None]) {
            if let Some(log) = &log {
                let mut facts: Vec<_> = plan
                    .stated
                    .iter()
                    .filter(|e| e.effective_at <= at)
                    .cloned()
                    .collect();
                facts.extend(plan.rights.iter().map(|(a, t)| effect(&a.id, *t)));
                plan.view = Projection::from_effects(log, &facts, at).ok();
                plan.unread |= plan.view.is_none();
            }
            plan.replay(&methods, base);
            let Some(level) = layer else { break };
            let active = plan
                .enacted
                .iter()
                .filter(|(a, t)| plan.valid(a, *t, at.saturating_add(1)));
            let fixed: Facts = active.chain(&plan.rights).copied().collect();
            let mut effects: Vec<_> = plan.stated.clone();
            effects.extend(fixed.iter().map(|(a, t)| effect(&a.id, *t)));
            let mut sources: Vec<_> = members.to_vec();
            sources.extend(fixed.iter().map(|(a, _)| (*a).clone()));
            for (room, requests) in level {
                let ids: BTreeSet<_> = requests.iter().map(|a| &a.id).collect();
                let words: BTreeSet<_> = requests
                    .iter()
                    .flat_map(|a| plan.answers.get(a.id.as_str()).into_iter().flatten())
                    .map(|a| &a.id)
                    .collect();
                let needed = |a: &&Act| {
                    ids.contains(&a.id)
                        || words.contains(&a.id)
                        || matches!(&a.kind, K::Revert { targets, .. } if targets.iter().any(|t| words.contains(t)))
                };
                let log = Log::from_acts(
                    sources
                        .iter()
                        .chain(events.iter().filter(needed))
                        .cloned()
                        .collect(),
                );
                let initial = Arrangements {
                    boundary: 0,
                    effects: effects.clone(),
                    pending: Vec::new(),
                };
                let Ok(result) = interpret(&log, &initial, at) else {
                    plan.unread = true;
                    continue;
                };
                for d in result.decisions() {
                    let Some(&a) = requests.iter().find(|r| r.id == *d.source()) else {
                        continue;
                    };
                    let (t, outcome) = match d.status() {
                        AdmissionState::Proposed => (d.filed, ResultAt::Waiting),
                        AdmissionState::Admitted => {
                            let t = d.effective_at().expect("admission has time");
                            if room.as_str() != root {
                                plan.rights.push((a, t));
                            }
                            (t, ResultAt::Live)
                        }
                        AdmissionState::Refused => {
                            let Some((when, by, _)) = d.first_refusal() else {
                                continue;
                            };
                            let who = result.projection().holders_at(Some(&room.given_by()), at);
                            let people = who.into_iter().map(String::from).collect();
                            (when, ResultAt::Refused(d.filed, by, people))
                        }
                    };
                    plan.rooms.push((a, t, outcome));
                }
            }
        }
        plan
    }
    fn holders<'b>(&'b self, base: &'b Canon, s: Option<&Scope>, t: i64) -> BTreeSet<&'b str> {
        match &self.view {
            Some(v) => v.holders_at(s, t),
            None => base.holders_at(s, t),
        }
    }
    fn granted(&self, id: &ActId) -> bool {
        self.rights.iter().any(|(a, _)| a.id == *id)
    }
    fn replay(&mut self, methods: &[&'a Act], base: &Canon) {
        self.enacted.clear();
        self.changes.clear();
        for &a in methods {
            let (scope, _) = procedure(a);
            if !self
                .holders(base, scope, a.ts_unix)
                .contains(a.actor.as_str())
            {
                continue;
            }
            let under = self
                .select(scope, a.ts_unix, true)
                .cloned()
                .unwrap_or(Ratify::Standing);
            let result = self.settled((a, scope, a.ts_unix), &under, self.at);
            if let Settled::Agreed(t) = result {
                self.enacted.push((a, t));
            }
            self.changes.insert(a.id.clone(), (under, result));
        }
    }
    fn last_empty(&self, s: Option<&Scope>, before: i64) -> Option<i64> {
        let s = s?;
        let grants = self.view.as_ref()?.grants();
        grants
            .iter()
            .filter(|g| &g.scope == s)
            .flat_map(|g| g.withdrawn_at.into_iter().chain(g.horizon.map(|t| t + 1)))
            .filter(|t| *t < before && !grants.iter().any(|g| &g.scope == s && g.held_at(*t)))
            .max()
    }
    fn valid(&self, a: &Act, since: i64, t: i64) -> bool {
        self.last_empty(procedure(a).0, t)
            .is_none_or(|end| since > end)
    }
    fn select(&self, scope: Option<&Scope>, t: i64, cover: bool) -> Option<&'a Ratify> {
        self.enacted
            .iter()
            .filter_map(|&(a, since)| {
                let (s, rule) = procedure(a);
                let fits =
                    s == scope || cover && s.is_none_or(|r| scope.is_some_and(|q| r.covers(q)));
                (fits && since < t && self.valid(a, since, t))
                    .then_some(((s.map_or(0, Scope::depth), since, a.ts_unix, &a.id), rule))
            })
            .max_by_key(|(rank, _)| *rank)
            .map(|(_, rule)| rule)
    }
    fn rule(&self, s: Option<&Scope>, t: i64) -> Option<&'a Ratify> {
        self.select(s, t, self.last_empty(s, t).is_some())
    }
    fn scopes(&self) -> BTreeSet<Option<&'a Scope>> {
        self.enacted.iter().map(|(a, _)| procedure(a).0).collect()
    }
    fn asked<'p>((a, s, t): Asked<'p>) -> canon_core::Proposal<'p> {
        crate::asked(a, s, t)
    }
    fn own(&self, (p, _, filed): Asked) -> Vec<&'a Act> {
        let mut basis: Vec<_> = self.members.iter().collect();
        basis.extend(
            self.rights
                .iter()
                .filter_map(|(a, t)| (*t <= filed).then_some(*a)),
        );
        if let Some(answers) = self.answers.get(p.id.as_str()) {
            basis.extend(answers);
            for a in answers {
                if let Some(edits) = self.undo.get(a.id.as_str()) {
                    basis.extend(edits);
                }
            }
        }
        basis
    }
    fn settled(&self, q: Asked, rule: &Ratify, until: i64) -> Settled {
        let input = self.own(q);
        let mut cuts: BTreeSet<_> = waits(rule, q.2, &self.stated).into_iter().collect();
        cuts.extend(input.iter().map(|a| a.ts_unix));
        cuts.insert(until);
        for cut in cuts.into_iter().filter(|t| *t >= q.2 && *t <= until) {
            let then = input
                .iter()
                .copied()
                .filter(|a| a.ts_unix <= cut || self.members.contains(a));
            let snapshot = Log::from_acts(then.chain([q.0]).cloned().collect()).derive_at(cut);
            match snapshot.ratify_under(rule, &Self::asked(q), cut) {
                Verdict::Ratified { since, .. } if since <= cut => return Settled::Agreed(since),
                Verdict::Refused { at, by, .. } if at <= cut => return Settled::Refused(at, by),
                _ => {}
            }
        }
        Settled::Waiting
    }
}
fn content(a: &Act) -> Option<(&str, &[ActId])> {
    match &a.kind {
        K::Assert { text, .. } => Some((text, &[])),
        K::Supersede { text, old, .. } => Some((text, old)),
        _ => None,
    }
}

fn open(plan: &Reader, jobs: &[Put], past: &[Decision], i: usize, t: i64) -> bool {
    let p = &jobs[i];
    if plan.rule(p.room.as_ref(), p.filed).is_none() {
        return false;
    }
    let decided = match past.get(i).map(|d| &d.outcome) {
        Some(Outcome::Agreed(Some(s))) => *s <= t,
        Some(Outcome::Refused(r)) => r.at <= t,
        _ => false,
    };
    !decided
        && !jobs.iter().zip(past).any(|(r, d)| {
            r.removes.as_deref() == Some(p.act.id.as_str())
                && matches!(d.outcome,Outcome::Agreed(Some(s)) if s<=t)
        })
}

fn key(actor: &str) -> Option<String> {
    Person::of(actor).map(|p| p.actor().to_string())
}

struct Batch<'a> {
    plan: Reader<'a>,
    base: Canon,
    roster: Scope,
    counted: BTreeSet<ActId>,
    shown: BTreeMap<String, Vec<Stated>>,
}
impl Batch<'_> {
    fn answers(&self, a: &Act, since: i64) -> Vec<Stated> {
        self.shown
            .get(a.id.as_str())
            .into_iter()
            .flatten()
            .filter(|s| s.at >= since)
            .cloned()
            .collect()
    }
    fn screened(&self, p: &Put, all: &[Put], past: &[Decision]) -> Result<Settled, Outcome> {
        let (a, t) = (p.act, p.filed);
        let who = self.plan.holders(&self.base, p.scope.as_ref(), t);
        if !who.contains(a.actor.as_str()) {
            return Err(if who.is_empty() {
                Outcome::Outside
            } else {
                Outcome::NotHolder
            });
        }
        if let Kind::Requires { member, earliest } = &p.kind {
            if !self
                .plan
                .holders(&self.base, Some(&self.roster), t)
                .contains(member.as_str())
            {
                return Err(Outcome::NotMember);
            }
            if *earliest > t {
                return Err(Outcome::TooEarly);
            }
        }
        let rule = self
            .plan
            .rule(p.room.as_ref(), t)
            .ok_or(Outcome::NoProcedure)?;
        if let Some(target) = p.removes.as_deref() {
            if all
                .iter()
                .position(|q| q.removes.is_none() && q.act.id.as_str() == target)
                .is_some_and(|j| all[j].act.actor == a.actor && open(&self.plan, all, past, j, t))
            {
                return Ok(Settled::Agreed(t));
            }
        } else {
            for (j, (q, d)) in all.iter().zip(past).enumerate() {
                if matches!(
                    d.outcome,
                    Outcome::Waiting(_) | Outcome::Agreed(_) | Outcome::Refused(_)
                ) && q.removes.is_none()
                    && q.filed < t
                    && q.act.actor == a.actor
                    && content(q.act) == content(a)
                    && open(&self.plan, all, past, j, t)
                {
                    return Err(Outcome::Repeated);
                }
            }
        }
        Ok(self
            .plan
            .settled((a, p.room.as_ref(), t), rule, self.plan.at))
    }
    fn explain(
        &self,
        q: Asked,
        result: Result<&Settled, Outcome>,
        rule: Option<&Ratify>,
    ) -> Decision {
        let (a, s, t) = q;
        let since = self.plan.floor(t);
        let electorate = self.plan.holders(&self.base, s, t);
        let words: Vec<_> = self
            .plan
            .answers
            .get(a.id.as_str())
            .into_iter()
            .flatten()
            .copied()
            .filter(|w| self.counted.contains(&w.id) && w.ts_unix >= since)
            .collect();
        let outcome = match result {
            Ok(Settled::Agreed(t)) => Outcome::Agreed(Some(*t)),
            Ok(Settled::Refused(at, by)) => Outcome::Refused(refusal(
                &(*at, by.clone()),
                &electorate,
                (&a.id, since),
                &words,
            )),
            Ok(Settled::Waiting) => {
                let mut wait = Pending {
                    second: None,
                    unanswered: Vec::new(),
                    needs: None,
                    deadline: None,
                };
                self.plan.pending(
                    &mut wait,
                    q,
                    rule.expect("the rule of a waiting question"),
                    &electorate,
                    &words,
                );
                Outcome::Waiting(wait)
            }
            Err(other) => other,
        };
        Decision {
            outcome,
            electorate: keys(&electorate),
            answers: self.answers(a, since),
        }
    }
    fn extra(&self, a: &Act) -> Option<Decision> {
        let t = a.ts_unix;
        match &a.kind {
            K::Ratification { scope, .. } => {
                let (rule, result) = self.plan.changes.get(&a.id)?;
                Some(self.explain((a, scope.as_ref(), t), Ok(result), Some(rule)))
            }
            K::Assert { .. } | K::Supersede { .. } => {
                let c = self.base.get(&a.id)?;
                let s = self.base.scope_of(&a.id);
                let rule = self.base.ratification_for_at(s, t);
                let q = (a, s, t);
                let outcome = match c.status() {
                    Status::Active => Outcome::Agreed(match self.base.ratify(c, self.plan.at) {
                        Verdict::Ratified { since, .. } => Some(since),
                        _ => None,
                    }),
                    Status::Proposed { .. } => {
                        return Some(self.explain(q, Ok(&Settled::Waiting), Some(rule)))
                    }
                    Status::Refused { at, by, .. } => {
                        return Some(self.explain(q, Ok(&Settled::Refused(*at, by.clone())), None))
                    }
                    Status::Superseded { .. } => Outcome::Superseded,
                    Status::Retracted { .. } => Outcome::Withdrawn,
                };
                Some(self.explain(q, Err(outcome), None))
            }
            _ => None,
        }
    }
}

impl<'a> Reader<'a> {
    fn floor(&self, t: i64) -> i64 {
        if self.edition == Edition::BeforeSameSecond {
            i64::MIN
        } else {
            t
        }
    }
    fn report_rooms(&self) -> (Vec<Change>, Option<i64>) {
        let mut next = None;
        let mut rows = Vec::new();
        for &(a, at, ref status) in &self.rooms {
            let (actor, scope, kind) = match &a.kind {
                K::Grant {
                    holder,
                    scope,
                    horizon,
                    ..
                } => (holder, scope, ChangeKind::Given(*horizon)),
                K::Withdraw { holder, scope, .. } => (holder, scope, ChangeKind::TakenBack),
                _ => unreachable!("room index"),
            };
            let kind = match status {
                ResultAt::Live => kind,
                ResultAt::Waiting => {
                    if self.edition == Edition::WithTerms {
                        next = self
                            .waits(a, at)
                            .into_iter()
                            .chain(next)
                            .filter(|t| *t > self.at)
                            .min();
                    }
                    ChangeKind::Asked(self.stops(a, at))
                }
                ResultAt::Refused(filed, by, who) => {
                    let deciding = who.iter().map(String::as_str).collect();
                    let answers = self
                        .answers
                        .get(a.id.as_str())
                        .map_or(&[][..], Vec::as_slice);
                    ChangeKind::TurnedDown(refusal(
                        &(at, by.clone()),
                        &deciding,
                        (&a.id, self.floor(*filed)),
                        answers,
                    ))
                }
            };
            rows.push(Change {
                source: a.id.clone(),
                scope: scope.clone(),
                actor: actor.clone(),
                at,
                kind,
            });
        }
        for g in self
            .view
            .iter()
            .flat_map(|v| v.grants())
            .filter(|g| self.granted(&g.act))
        {
            let Some(at) = g.withdrawn_at else { continue };
            if let Some(a) = self.members.iter().find(|a| {
                a.ts_unix == at
                    && matches!(&a.kind, K::Withdraw { holder, scope, .. }
                    if *holder == g.actor && scope.as_str() == self.root)
            }) {
                rows.push(Change {
                    source: a.id.clone(),
                    scope: g.scope.clone(),
                    actor: g.actor.clone(),
                    at,
                    kind: ChangeKind::Left,
                });
            }
        }
        rows.sort_by(|a, b| (a.at, &a.source).cmp(&(b.at, &b.source)));
        (rows, next)
    }
}

fn removal_room(root: &Scope, placed: &Scope, target: Option<&Scope>) -> Option<Option<Scope>> {
    if placed == root {
        return Some(None);
    }
    match placed.over(target, true) {
        Ok(Decides::Placed) => Some(Some(placed.clone())),
        Ok(Decides::Target | Decides::Each) => Some(target.cloned()),
        Err(_) => None,
    }
}

struct Put<'a> {
    act: &'a Act,
    scope: Option<Scope>,
    room: Option<Scope>,
    filed: i64,
    replaces: Vec<String>,
    removes: Option<String>,
    kind: Kind,
}

/// What the group whose members are those of `root` decided, read at `at` from `all`, the acts that passed the
/// caller's verification for one alternative (`members` among them, and acts dated after `at`). `members` are the
/// carrier's own membership facts, each applied at its time with nobody's assent. `decode` reads a setting's text;
/// text it returns `None` for is prose.
pub fn read<'a>(
    edition: Edition,
    root: &Scope,
    members: &[Act],
    all: &'a [Act],
    at: i64,
    decode: impl Fn(&str) -> Option<Declaration>,
) -> Reading<'a> {
    let held: Vec<&Act> = all
        .iter()
        .filter(|a| a.ts_unix <= at && !members.contains(a))
        .collect();
    let placing: Vec<_> = held
        .iter()
        .filter(|a| matches!(a.kind, K::Scoped { .. }))
        .map(|a| (*a).clone())
        .collect();
    let placed = (!placing.is_empty()).then(|| Log::from_acts(placing).derive_at(at));
    let mut puts = Vec::new();
    for &a in &held {
        let Some((text, old)) = content(a) else {
            continue;
        };
        let Some(Declaration { scope, kind }) = decode(text) else {
            continue;
        };
        let filed = if let Kind::Placed { issuer, required } = &kind {
            let assigned = placed.as_ref().and_then(|l| l.scope_of(&a.id));
            if assigned.map(Scope::as_str) != Some(required.as_str()) || a.actor != *issuer {
                continue;
            }
            held.iter()
                .filter(|p| matches!(&p.kind,K::Scoped{commitment,..} if *commitment==a.id))
                .map(|p| p.ts_unix)
                .fold(a.ts_unix, i64::max)
        } else {
            a.ts_unix
        };
        puts.push(Put {
            act: a,
            room: scope.clone(),
            scope,
            kind,
            removes: None,
            replaces: old.iter().map(ToString::to_string).collect(),
            filed,
        });
    }
    let mut excluded = BTreeMap::new();
    let placings_of = |a: &Act| -> Vec<(&ActId, &Scope)> {
        (held.iter())
            .filter(|s| s.ts_unix == a.ts_unix && s.actor == a.actor)
            .filter_map(|s| match &s.kind {
                K::Scoped { commitment, scope } if *commitment == a.id => Some((&s.id, scope)),
                _ => None,
            })
            .collect()
    };
    let placings = |p: &Put| placings_of(p.act);
    let command = |p: &Put| matches!(p.kind, Kind::Placed { .. });
    let placed: Vec<(&Put, Vec<(&ActId, &Scope)>)> = (puts.iter())
        .filter(|p| !command(p))
        .map(|p| (p, placings(p)))
        .collect();
    let agrees = |(p, at): &(&Put, Vec<(&ActId, &Scope)>)| {
        !at.is_empty() && at.iter().all(|(_, s)| p.scope.as_ref() == Some(*s))
    };
    let mut misplaced: BTreeMap<String, Excluded> = BTreeMap::new();
    for x @ (p, at) in &placed {
        if at.is_empty() || agrees(x) {
            continue;
        }
        misplaced.insert(p.act.id.to_string(), Excluded::PlacedElsewhere);
        misplaced.extend(
            at.iter()
                .map(|(id, _)| (id.to_string(), Excluded::PlacedElsewhere)),
        );
    }
    puts.retain(|p| !misplaced.contains_key(p.act.id.as_str()));
    let ids: BTreeSet<String> = puts.iter().map(|p| p.act.id.to_string()).collect();
    for a in &held {
        // Placed by its author in the same second, it is put to the room canon's nested rooms say decides it.
        let at = placings_of(a);
        for t in targets(a)
            .iter()
            .map(ToString::to_string)
            .filter(|t| ids.contains(t))
        {
            let target = puts
                .iter()
                .find(|p| p.act.id.as_str() == t)
                .and_then(|p| p.scope.clone());
            let rooms: BTreeSet<Option<Option<Scope>>> = (at.iter())
                .map(|(_, placed)| removal_room(root, placed, target.as_ref()))
                .collect();
            let scope = match rooms.into_iter().collect::<Vec<_>>().as_slice() {
                [] => target,
                [Some(room)] => room.clone(),
                _ => {
                    misplaced.insert(a.id.to_string(), Excluded::PlacedElsewhere);
                    let placing = at
                        .iter()
                        .map(|(id, _)| (id.to_string(), Excluded::PlacedElsewhere));
                    misplaced.extend(placing);
                    continue;
                }
            };
            puts.push(Put {
                act: a,
                kind: Kind::Ordinary,
                room: scope.clone(),
                scope,
                replaces: Vec::new(),
                removes: Some(t),
                filed: a.ts_unix,
            });
        }
    }
    puts.retain(|p| !misplaced.contains_key(p.act.id.as_str()));
    // A replacement put below a setting it replaces is that setting's room's to decide, the highest such room's.
    let below: Vec<Option<Option<Scope>>> = (puts.iter())
        .map(|p| {
            let room = p.scope.as_ref()?;
            let theirs = |o: &String| {
                puts.iter()
                    .find(|q| q.removes.is_none() && q.act.id.as_str() == o)
            };
            let above = |q: &&Put| room.over(q.scope.as_ref(), false) == Ok(Decides::Target);
            let highest = (p.replaces.iter().filter_map(theirs).filter(above))
                .min_by_key(|q| q.scope.as_ref().map_or(0, Scope::depth));
            highest.map(|q| q.scope.clone())
        })
        .collect();
    for (p, room) in puts.iter_mut().zip(below) {
        if let Some(room) = room {
            p.room = room;
        }
    }
    puts.sort_by(|x, y| (x.filed, &x.act.id).cmp(&(y.filed, &y.act.id)));
    // Only the earlier reader discarded answers in the filing second.
    let changes = (held.iter()).filter(|a| matches!(a.kind, K::Ratification { .. }));
    let when: BTreeMap<String, i64> = (puts.iter().map(|p| (p.act.id.to_string(), p.filed)))
        .chain(changes.map(|a| (a.id.to_string(), a.ts_unix)))
        .collect();
    let early = |a: &Act| match &a.kind {
        K::Position { about, .. } => when.get(about.as_str()).is_some_and(|t| a.ts_unix <= *t),
        _ => false,
    };
    let now = |a: &&Act| a.ts_unix <= at || members.contains(a);
    // A procedure changes only by adopting another: canon's older reading lets one person undo it alone, its
    // institution reader never does (canon-institution `adopted`), so neither does this.
    let procedures: BTreeSet<&ActId> = (all.iter())
        .filter(|a| matches!(a.kind, K::Ratification { .. }))
        .map(|a| &a.id)
        .collect();
    let undoes_procedure = |a: &Act| match &a.kind {
        K::Revert { targets: t, .. } | K::Supersede { old: t, .. } => {
            t.iter().any(|t| procedures.contains(t))
        }
        _ => false,
    };
    // Each act not handed to canon, and why; the rest are.
    for a in all {
        let why = match () {
            _ if !now(&a) => Excluded::Ahead,
            _ if edition == Edition::BeforeSameSecond && early(a) => Excluded::Early,
            _ if undoes_procedure(a) => Excluded::UndoesProcedure,
            _ if let Some(why) = misplaced.get(a.id.as_str()) => *why,
            _ => continue,
        };
        excluded.insert(a.id.to_string(), why);
    }
    let kept: Vec<Act> = (all.iter())
        .filter(|a| !excluded.contains_key(a.id.as_str()))
        .cloned()
        .collect();

    let events = kept.as_slice();
    let base = Log::from_acts(events.to_vec()).derive_at(at);
    let plan = Reader::read(events, members, at, root.as_str(), &base, edition);
    let mut shown = BTreeMap::<String, Vec<Stated>>::new();
    let mut counted = BTreeSet::new();
    for s in base.positions() {
        counted.insert(s.act.clone());
        shown.entry(s.about.clone()).or_default().push(s.clone());
    }
    let batch = Batch {
        base,
        plan,
        roster: root.clone(),
        counted,
        shown,
    };
    let mut filings = Vec::new();
    for p in &puts {
        let result = batch.screened(p, &puts, &filings);
        let decision = match result {
            Ok(ref settled) => batch.explain(
                (p.act, p.room.as_ref(), p.filed),
                Ok(settled),
                batch.plan.rule(p.room.as_ref(), p.filed),
            ),
            Err(why) => Decision {
                outcome: why,
                electorate: Vec::new(),
                answers: batch.answers(p.act, batch.plan.floor(p.filed)),
            },
        };
        filings.push(decision);
    }
    let others = events
        .iter()
        .filter(|a| {
            a.ts_unix <= at
                && !members.contains(a)
                && !puts.iter().any(|p| p.removes.is_none() && p.act.id == a.id)
        })
        .filter_map(|a| Some((a.clone(), batch.extra(a)?)))
        .collect();
    let plan = batch.plan;
    let procedures = plan
        .scopes()
        .into_iter()
        .filter_map(|s| Some((s.cloned(), plan.rule(s, at.saturating_add(1))?.clone())))
        .collect();
    let (rooms, next_room) = plan.report_rooms();

    let absence = |p: &Put, d: &Decision| {
        let (Kind::Track { member }, Outcome::Agreed(Some(since))) = (&p.kind, &d.outcome) else {
            return None;
        };
        let away = |t| {
            !plan
                .holders(&batch.base, Some(root), t)
                .contains(member.as_str())
        };
        if away(p.filed) {
            return Some(Absence::AtFiling);
        }
        let since = at.min(*since);
        let changes = members.iter().flat_map(|a| match &a.kind {
            K::Grant { horizon, .. } => [Some(a.ts_unix), horizon.and_then(|h| h.checked_add(1))],
            _ => [Some(a.ts_unix), None],
        });
        let mut moments = changes.flatten().filter(|t| (since..=at).contains(t));
        (away(since) || away(at) || moments.any(away)).then_some(Absence::SinceAgreement)
    };

    let filings = puts
        .into_iter()
        .zip(filings)
        .map(|(p, decision)| Filed {
            absence: absence(&p, &decision),
            act: p.act,
            scope: p.scope,
            filed: p.filed,
            removes: p.removes,
            decision,
        })
        .collect();
    let terms = all.iter().filter_map(|a| match &a.kind {
        K::Grant { horizon, .. } if edition == Edition::WithTerms => {
            horizon.and_then(|h| h.checked_add(1))
        }
        _ => None,
    });
    let next = all
        .iter()
        .map(|a| a.ts_unix)
        .chain(terms)
        .chain(next_room)
        .filter(|t| *t > at)
        .min();
    Reading {
        filings,
        others,
        procedures,
        rooms,
        next,
        unread: plan.unread,
        excluded,
    }
}

impl Reader<'_> {
    fn canon_of(&self, asked: Asked) -> Canon {
        let mut acts: Vec<Act> = self.own(asked).into_iter().cloned().collect();
        acts.push(asked.0.clone());
        Log::from_acts(acts).derive_at(self.at)
    }

    /// The vote on `p` canon counts now under `rule`, read from `canon`, the record as it bears on `p`.
    fn vote(&self, canon: &Canon, asked: Asked, rule: &Ratify) -> Vote {
        let (_, scope, filed) = asked;
        let first = Vote::Open {
            since: filed,
            first: true,
        };
        let Ratify::Twice { each, between } = rule else {
            return first;
        };
        // Canon's first vote is `each` alone from the filing, as ratify_under judges it: still open, it is the one.
        let carried = match canon.ratify_under(each, &Self::asked(asked), self.at) {
            Verdict::Ratified { since, .. } if since <= self.at => since,
            _ => return first,
        };
        let opens = canon.second_vote_opens(between, scope, carried);
        match opens {
            Some(since) if since <= self.at => Vote::Open {
                since,
                first: false,
            },
            opens => Vote::Between(opens),
        }
    }

    /// Whether yeses now from `yes` would carry `p`, in `scope`, under `rule`.
    fn carries(&self, asked: Asked, rule: &Ratify, yes: &[&str]) -> bool {
        let words: Vec<_> = yes.iter().map(|w| (*w, Pull::Toward)).collect();
        matches!(
            self.sway(asked, rule, &words, self.at),
            Verdict::Ratified { .. }
        )
    }

    /// The room deciding the grant or withdrawal of a room `a`, put at `filed`, and the procedure it decides by then.
    fn room_rule(&self, a: &Act, filed: i64) -> Option<(Scope, &Ratify)> {
        let (K::Grant { scope, .. } | K::Withdraw { scope, .. }) = &a.kind else {
            return None;
        };
        let by = scope.given_by();
        let rule = self.rule((by.as_str() != self.root).then_some(&by), filed)?;
        Some((by, rule))
    }

    /// When each wait of the grant or withdrawal of a room `a`, put at `filed`, ends: canon may admit it then.
    fn waits(&self, a: &Act, filed: i64) -> Vec<i64> {
        (self.room_rule(a, filed))
            .map(|(_, rule)| waits(rule, filed, &self.stated))
            .unwrap_or_default()
    }

    /// Whether `no` saying no now would stop the room's grant or withdrawal `a`, put at `filed`, under the procedure
    /// of the room that decides it, and who could: how many nos, and whose. None where it isn't open to a vote now.
    fn stops(&self, a: &Act, filed: i64) -> Option<Stops> {
        let (by, rule) = self.room_rule(a, filed)?;
        let asked = (a, Some(&by), filed);
        let canon = self.canon_of(asked);
        let electorate = canon.holders_at(Some(&by), filed);
        // Anyone who decides it: a no again from one who said no adds none, so they are never named.
        let pool: Vec<&str> = electorate
            .iter()
            .filter(|p| key(p).is_some())
            .copied()
            .collect();
        // Each no, and each yes of the rest, as words said now, judged once any wait it has is over. A no already said
        // stands, as canon counts it: the rest are those who haven't said one.
        let own = self.own(asked);
        let words = last_words((&a.id, self.floor(filed)), &own, self.at);
        let undecided = |w: &str| words.get(w) != Some(&Pull::Against);
        let after = waits(rule, filed, &self.stated).into_iter();
        let over = after.chain([self.at]).max().unwrap_or(self.at);
        let said = |no: &[&str], rest: bool| {
            let words: Vec<(&str, Pull)> = (pool.iter().copied())
                .filter_map(|w| match no.contains(&w) {
                    true => Some((w, Pull::Against)),
                    false => (rest && undecided(w)).then_some((w, Pull::Toward)),
                })
                .collect();
            self.sway(asked, rule, &words, if rest { over } else { self.at })
        };
        let refuses = |no: &[&str]| matches!(said(no, false), Verdict::Refused { .. });
        // Unable to pass: not carried with everyone else's yes. Where no nos are needed for that (a second vote still to
        // come), `needs` finds none and it isn't said.
        let passes = |no: &[&str]| matches!(said(no, true), Verdict::Ratified { .. });
        let fails = |no: &[&str]| !passes(no);
        let refused = needs(&pool, refuses);
        let cannot_pass = needs(&pool, fails);
        (refused.is_some() || cannot_pass.is_some()).then_some(Stops {
            refused,
            cannot_pass,
        })
    }

    /// canon's verdict on `p` by `when`, were each of `words` said now, a no with a reason.
    fn sway(
        &self,
        (p, scope, filed): Asked,
        rule: &Ratify,
        words: &[(&str, Pull)],
        when: i64,
    ) -> Verdict {
        let who: Vec<&str> = words.iter().map(|(w, _)| *w).collect();
        // A word asked after is dated now, so its sayer's word in this same second gives way to it: canon would order
        // the two by act id, and a renaming could change who is said to carry it. Earlier words stand.
        let swayed = |a: &Act| {
            matches!(&a.kind, K::Position { about, .. } if *about == p.id.as_str())
                && a.ts_unix >= self.at
                && who.contains(&a.actor.as_str())
        };
        let own = self.own((p, scope, filed));
        let gone: BTreeSet<&str> = own
            .iter()
            .filter(|a| swayed(a))
            .map(|a| a.id.as_str())
            .collect();
        let undoes_gone = |a: &Act| matches!(&a.kind, K::Revert { targets, .. } if targets.iter().all(|t| gone.contains(t.as_str())));
        let kept = own.into_iter().filter(|a| !swayed(a) && !undoes_gone(a));
        let mut acts: Vec<Act> = kept.cloned().collect();
        acts.push(p.clone());
        let said = |(w, pull): &(&str, Pull)| Act::new(position(&p.id, *pull), self.at, *w);
        acts.extend(words.iter().map(said));
        let canon = Log::from_acts(acts).derive_at(when);
        canon.ratify_under(rule, &Self::asked((p, scope, filed)), when)
    }

    /// While `out` waits under `rule`, of the vote canon counts now (`electorate` its first one's people, `answered`
    /// the answers canon counts): whom it still waits on, how many more yeses carry it and whose (anyone whose latest
    /// word in it isn't yes, who said no included), and when its wait ends. Between two votes it waits on nobody.
    fn pending(
        &self,
        out: &mut Pending,
        asked: Asked,
        rule: &Ratify,
        electorate: &BTreeSet<&str>,
        answered: &[&Act],
    ) {
        let p = asked.0;
        let canon = self.canon_of(asked);
        let ends = waits(rule, asked.2, &self.stated);
        let (since, first) = match self.vote(&canon, asked, rule) {
            Vote::Open { since, first } => (since, first),
            Vote::Between(opens) => {
                out.deadline = ends.into_iter().chain(opens).filter(|t| *t > self.at).min();
                return;
            }
        };
        // A second vote is put to whoever holds the scope when it opens, and counts only what is said after then.
        let second;
        let electorate = match first {
            true => electorate,
            false => {
                second = canon.holders_at(asked.1, since);
                out.second = Some(keys(&second));
                &second
            }
        };
        // A second vote counts only what is said after it opens (canon's `judge_twice`); a first, every answer.
        let answered: Vec<&Act> = answered
            .iter()
            .copied()
            .filter(|a| (first && self.edition != Edition::BeforeSameSecond) || a.ts_unix > since)
            .collect();
        let writer = first.then_some(p.actor.as_str());
        out.unanswered = keys(&waiting(electorate, writer, &p.id, &answered));
        let pool = unswayed(electorate, writer, (&p.id, self.floor(asked.2)), &answered);
        out.needs = needs(&pool, |yes| self.carries(asked, rule, yes));
        out.deadline = ends.into_iter().filter(|t| *t > self.at).min();
    }
}

fn position(id: &ActId, pull: Pull) -> K {
    let because = match pull {
        Pull::Toward => String::new(),
        Pull::Against => String::from("No."),
    };
    K::Position {
        about: id.to_string(),
        citing: None,
        pull,
        because,
    }
}

/// The vote canon counts on a proposal now.
enum Vote {
    /// Open since a moment: an answer after it counts, and in a first vote the proposal is its writer's yes.
    Open { since: i64, first: bool },
    /// Between a twice rule's votes: the second opens then, once anyone knows when.
    Between(Option<i64>),
}

/// Most people whose yeses are asked after: past it, how many more yeses carry something isn't said.
const ASKED: usize = 32;

/// How many more yeses from `pool` carry something, by `carries`, and whose: none if all of theirs wouldn't.
fn needs(pool: &[&str], carries: impl Fn(&[&str]) -> bool) -> Option<Needs> {
    if pool.is_empty() || pool.len() > ASKED || !carries(pool) {
        return None;
    }
    // The fewest that carry it: each left out while the rest still would.
    let mut fewest = pool.to_vec();
    for p in pool {
        let less: Vec<&str> = fewest.iter().copied().filter(|x| x != p).collect();
        if carries(&less) {
            fewest = less;
        }
    }
    if fewest.is_empty() {
        return None;
    }
    // Whose yes can be one of so few: one of them, or anyone who carries it in one's place.
    let swap = |p: &str| {
        let with = |q: &str| -> Vec<&str> {
            fewest
                .iter()
                .map(|x| if *x == q { p } else { *x })
                .collect()
        };
        fewest.iter().any(|q| carries(&with(q)))
    };
    let from = pool.iter().filter(|p| fewest.contains(p) || swap(p));
    Some(Needs {
        yeses: u32::try_from(fewest.len()).unwrap_or(u32::MAX),
        from: from.filter_map(|p| key(p)).collect(),
    })
}

/// Who of `electorate` hasn't answered `id`, whose `writer` (if their proposal is their yes) never waits: people only.
fn waiting<'a>(
    electorate: &BTreeSet<&'a str>,
    writer: Option<&str>,
    id: &ActId,
    acts: &[&Act],
) -> Vec<&'a str> {
    let answered: BTreeSet<&str> = (acts.iter())
        .filter_map(|a| match &a.kind {
            K::Position { about, .. } if about == id.as_str() => Some(a.actor.as_str()),
            _ => None,
        })
        .collect();
    let waits = |a: &&&str| Some(**a) != writer && !answered.contains(**a) && key(a).is_some();
    electorate.iter().filter(waits).copied().collect()
}

/// Who of `electorate` could still add a yes to `id`, put at `filed`: people whose latest word canon counts isn't yes,
/// so who never answered or last said no; `writer`, whose proposal is their yes, only after their own no.
fn unswayed<'a>(
    electorate: &BTreeSet<&'a str>,
    writer: Option<&str>,
    (id, filed): (&ActId, i64),
    acts: &[&Act],
) -> Vec<&'a str> {
    let latest = last_words((id, filed), acts, i64::MAX);
    let open = |a: &&&str| match latest.get(**a) {
        Some(pull) => *pull != Pull::Toward,
        None => Some(**a) != writer,
    };
    let people = electorate.iter().filter(|a| key(a).is_some());
    people.filter(open).copied().collect()
}

/// Whether a word dated `said` answers what was put at `filed`: canon counts none dated before it (canon-core
/// ratify.rs `answers`, which canon keeps private), so what is shown matches what canon counted.
fn answers_at(said: i64, filed: i64) -> bool {
    said >= filed
}

/// Each person's last word on `id`, put at `filed`, at or before `by`, as canon's tally reads them in time order.
fn last_words<'a>(
    (id, filed): (&ActId, i64),
    acts: &[&'a Act],
    by: i64,
) -> BTreeMap<&'a str, Pull> {
    let mut latest: BTreeMap<&str, (i64, Pull)> = BTreeMap::new();
    let answer = |a: &&&Act| a.ts_unix <= by && answers_at(a.ts_unix, filed);
    for a in acts.iter().filter(answer) {
        let K::Position { about, pull, .. } = &a.kind else {
            continue;
        };
        if about == id.as_str()
            && latest
                .get(a.actor.as_str())
                .is_none_or(|(t, _)| *t <= a.ts_unix)
        {
            latest.insert(a.actor.as_str(), (a.ts_unix, *pull));
        }
    }
    latest
        .into_iter()
        .map(|(who, (_, pull))| (who, pull))
        .collect()
}

fn keys<'a>(actors: impl IntoIterator<Item = &'a &'a str>) -> Vec<String> {
    actors.into_iter().filter_map(|a| key(a)).collect()
}

/// Who turned `asked` (its id, and when it was put) down and why, from canon's refusal `(at, by)`: the objector it
/// names, or else those of `electorate` who said no.
fn refusal(
    (at, by): &(i64, String),
    electorate: &BTreeSet<&str>,
    asked: (&ActId, i64),
    acts: &[&Act],
) -> Refusal {
    if let Some(by) = key(by) {
        return Refusal {
            why: Turned::Objection,
            by: vec![by],
            at: *at,
        };
    }
    // Each decider's last word by the refusal: a no said after never rewrites who refused it.
    let stood = last_words(asked, acts, *at);
    let no = |(actor, pull): (&&str, &Pull)| {
        (*pull == Pull::Against && electorate.contains(actor)).then(|| key(actor))
    };
    let mut by: Vec<String> = stood.iter().filter_map(no).flatten().collect();
    by.sort();
    Refusal {
        why: if electorate.is_empty() {
            Turned::NobodyDecides
        } else {
            Turned::CantCarry
        },
        by,
        at: *at,
    }
}

#[cfg(test)]
mod tests;
