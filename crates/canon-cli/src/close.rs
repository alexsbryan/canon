// SPDX-License-Identifier: AGPL-3.0-or-later
//! `canon close <area>`: the work an area held is over, so its rules go.
//!
//! **Written in acts every v4 reader already folds.** A close is a `silence`
//! about `area <name>` — nothing more is written there, on purpose — and one
//! `retract` per live rule and proposal in the area or below it, each naming
//! the silence. The silence is the marker: while it stands, `add`, `amend`
//! and `area` refuse the area, and `undo <marker>` reverts it together with
//! every retract that names it, in one act.
//!
//! A silence and not a `decided`: a silence takes no standing in the fold, so
//! whoever may repeal every rule in the area may write it, where a `decided`
//! asks for standing over the whole canon and would refuse a person in
//! charge of only the area.

use std::path::Path;

use canon_core::{Act, ActId, ActKind, Canon, Commitment, Log, Scope, Status};

use crate::cmds::{fail, flag, governed, or_fail, positionals, write};
use crate::store;

/// The subject a close's silence is about. One spelling, read back by
/// [`markers`].
pub fn subject(area: &Scope) -> String {
    format!("area {area}")
}

/// A close in force: its silence, and the area it closed.
pub struct Marker<'a> {
    pub area: Scope,
    pub act: &'a ActId,
    pub actor: &'a str,
    pub at: i64,
    pub rationale: &'a str,
}

/// Every close in force. A silence the fold no longer holds — undone, or
/// replaced by a later word on the same subject — closes nothing.
pub fn markers(canon: &Canon) -> Vec<Marker<'_>> {
    (canon.silences().iter())
        .filter_map(|s| {
            Some(Marker {
                area: Scope::new(s.about.strip_prefix("area ")?)?,
                act: &s.act,
                actor: &s.actor,
                at: s.at,
                rationale: &s.rationale,
            })
        })
        .collect()
}

/// The close in force over `scope`: on it, or on an area above it.
pub fn closing<'a>(canon: &'a Canon, scope: &Scope) -> Option<Marker<'a>> {
    markers(canon).into_iter().find(|m| m.area.covers(scope))
}

/// Refuse a write into a closed area: who closed it, why, and the two ways
/// on. Nothing is appended.
pub fn refuse_closed(canon: &Canon, scope: &Scope) -> Result<(), String> {
    let Some(m) = closing(canon, scope) else {
        return Ok(());
    };
    Err(format!(
        "area {scope} is closed, so nothing new goes in it — {} closed {} on {}: {}\n  \
         put it in another area with --area <area>, or reopen {} first: canon undo {}",
        crate::explain::person(m.actor),
        m.area,
        store::ymd(m.at),
        m.rationale,
        m.area,
        m.act
    ))
}

/// The rationale a close's retract carries. [`names`] reads it back.
fn rationale(marker: &ActId, area: &Scope, why: &str) -> String {
    format!("closed area {area} ({marker}): {why}")
}

/// The marker a retract was written under, if a close wrote it.
pub fn names(rationale: &str) -> Option<ActId> {
    let rest = rationale.strip_prefix("closed area ")?;
    let (_, rest) = rest.split_once(" (")?;
    let (id, _) = rest.split_once("): ")?;
    Some(ActId::from_raw(id))
}

/// The retracts written under this marker, in log order.
pub fn retracts_of<'a>(log: &'a Log, marker: &ActId) -> Vec<&'a Act> {
    (log.acts().iter())
        .filter(|a| match &a.kind {
            ActKind::Retract { rationale, .. } => names(rationale).as_ref() == Some(marker),
            _ => false,
        })
        .collect()
}

/// Rules and proposals still live in `area` or below it.
pub fn live_in<'a>(canon: &'a Canon, area: &Scope) -> Vec<&'a Commitment> {
    (canon.commitments().iter())
        .filter(|c| matches!(c.status(), Status::Active | Status::Proposed { .. }))
        .filter(|c| canon.scope_of(c.id()).is_some_and(|s| area.covers(s)))
        .collect()
}

/// Would this actor's retract of `c` take at once, as repeal's own gate
/// judges it: their own rule, or standing over its area?
fn takes_at_once(canon: &Canon, actor: &str, c: &Commitment, now: i64) -> bool {
    c.actor() == actor
        || canon.seat(actor, canon.scope_of(c.id()), now) != canon_core::ratify::Seat::Lacking
}

pub fn run(args: &[String]) -> i32 {
    let pos = positionals(args);
    let Some(raw) = pos.first() else {
        return fail("usage: canon close <area> -m \"<why the work is over>\"");
    };
    let area = or_fail!(crate::cmds::parse_area(raw));
    let Some(why) = flag(args, "-m").filter(|r| !r.trim().is_empty()) else {
        return fail("close requires -m \"<why>\" — a closed area must say why its rules went");
    };
    let (d, _, st) = or_fail!(crate::cmds::load());
    let actor = store::actor();
    let now = store::now();
    let targets = live_in(&st, &area);
    // All or nothing: a close that left some rules as proposals would be an
    // area half closed, with nothing on the record saying which half.
    let blocked: Vec<&&Commitment> = (targets.iter())
        .filter(|c| !takes_at_once(&st, &actor, c, now))
        .collect();
    if !blocked.is_empty() {
        let who: Vec<&str> = (st.who_decides(&area, now).iter())
            .map(|g| crate::explain::person(&g.actor))
            .collect();
        // Nobody holds the area itself: the people seated in the canon may.
        let who = if who.is_empty() {
            let seated: Vec<&str> = (st.holders_at(None, now).into_iter())
                .map(crate::explain::person)
                .collect();
            format!(
                "nobody holds it yet, so whoever the canon has seated: {}",
                seated.join(", ")
            )
        } else {
            who.join(", ")
        };
        return fail(format!(
            "nothing written: {} of the {} rule(s) in {area} are not yours and you are not in \
             charge of their area, so repealing them would only propose it ({}).\n  \
             whoever is in charge of {area} can close it: {who}. Ask them to run \
             canon close {area} -m \"<why>\"",
            blocked.len(),
            targets.len(),
            blocked
                .iter()
                .map(|c| c.id().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    // Closed already: retract only what reached it since, under the marker
    // that stands, and write no second silence.
    let existing = closing(&st, &area).map(|m| (m.act.clone(), m.area.clone()));
    let again = existing.is_some();
    let (marker, marked) = match existing {
        Some(m) => m,
        None => {
            let act = or_fail!(write(
                &d,
                ActKind::Silence {
                    about: subject(&area),
                    rationale: why.to_string(),
                },
            ));
            (act.id, area.clone())
        }
    };
    let mut written = Vec::new();
    for c in &targets {
        match write(
            &d,
            ActKind::Retract {
                target: c.id().clone(),
                rationale: rationale(&marker, &marked, why),
            },
        ) {
            Ok(a) => written.push(a.id),
            Err(e) => {
                return fail(format!(
                    "{e}; {} of {} retracted under {marker} — run the close again to finish",
                    written.len(),
                    targets.len()
                ))
            }
        }
    }
    governed(&d, &marker, || {
        if again {
            println!(
                "{marked} was already closed by {marker}; retracted {} that reached it since",
                written.len()
            );
        } else {
            println!(
                "{marker}  closed {area}: {} rule(s) and proposal(s) retracted",
                written.len()
            );
            println!("  {why}");
        }
        println!("  reopen it: canon undo {marker}");
    })
}

/// What `undo` reverts for this act: a close's marker brings every retract
/// written under it, so one revert reopens the area.
pub fn undo_targets(log: &Log, target: &ActId) -> Vec<ActId> {
    let is_marker = log.acts().iter().any(|a| {
        a.id == *target
            && matches!(&a.kind, ActKind::Silence { about, .. }
                if about.strip_prefix("area ").and_then(Scope::new).is_some())
    });
    let mut out = vec![target.clone()];
    if is_marker {
        out.extend(retracts_of(log, target).into_iter().map(|a| a.id.clone()));
    }
    out
}

/// `why` on a rule a close retracted: which area, which marker, when, who,
/// and the reason. Empty for any other retract.
pub fn lapse_lines(log: &Log, id: &ActId) -> Vec<String> {
    let Some(marker) = log.acts().iter().find_map(|a| match &a.kind {
        ActKind::Retract { target, rationale } if target == id => names(rationale),
        _ => None,
    }) else {
        return Vec::new();
    };
    let Some(m) = log.acts().iter().find(|a| a.id == marker) else {
        return vec![format!(
            "lapsed: its area was closed by {marker}, which is not in this log"
        )];
    };
    let ActKind::Silence { about, rationale } = &m.kind else {
        return Vec::new();
    };
    vec![
        format!(
            "lapsed: {about} was closed by {marker}, {}, by {}",
            store::ymd(m.ts_unix),
            crate::explain::person(&m.actor)
        ),
        format!("reason the area was closed: {rationale}"),
        format!("reopen the area: canon undo {marker}"),
    ]
}

/// Rules that reached a closed area after it closed — a merge of acts
/// written elsewhere — said under `list`, each followed by the command that
/// closes them, on a line of its own so it never wraps.
pub fn stragglers(canon: &Canon) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for m in markers(canon) {
        let live = live_in(canon, &m.area);
        if live.is_empty() {
            continue;
        }
        let what = format!(
            "{} live in closed area {} ({}): {}",
            live.len(),
            m.area,
            m.act,
            live.iter()
                .map(|c| c.id().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
        out.push((what, format!("canon close {} -m \"<why>\"", m.area)));
    }
    out
}

/// For `add`, `amend` and `area`: refuse a closed area before writing.
pub fn check_open(d: &Path, scope: &Scope) -> Result<(), String> {
    let canon = store::read(d)?.derive_at(store::now());
    refuse_closed(&canon, scope)
}
