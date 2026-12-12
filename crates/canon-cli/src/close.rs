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

use canon_core::{ActId, ActKind, Canon, Commitment, Log, Scope, Silence, Status};

use crate::cmds::{fail, flag, governed, or_fail, positionals, write};
use crate::explain::person;
use crate::store;

/// The area a close's silence closed, or `None` for any other silence.
fn area_of(about: &str) -> Option<Scope> {
    Scope::new(about.strip_prefix("area ")?)
}

/// The close in force over `scope`, on it or an area above, and that area.
/// A silence the fold no longer holds — undone, or replaced — closes nothing.
pub fn closing<'a>(canon: &'a Canon, scope: &Scope) -> Option<(Scope, &'a Silence)> {
    (canon.silences().iter())
        .filter_map(|s| Some((area_of(&s.about)?, s)))
        .find(|(area, _)| area.covers(scope))
}

/// Refuse a write into a closed area: who closed it, why, and the two ways
/// on. Nothing is appended.
pub fn refuse_closed(canon: &Canon, scope: &Scope) -> Result<(), String> {
    let Some((area, m)) = closing(canon, scope) else {
        return Ok(());
    };
    Err(format!(
        "area {scope} is closed, so nothing new goes in it — {} closed {area} on {}: {}\n  \
         put it in another area with --area <area>, or reopen {area} first: canon undo {}",
        person(&m.actor),
        store::ymd(m.at),
        m.rationale,
        m.act
    ))
}

/// The marker a close's retract names in its rationale, read back.
fn names(rationale: &str) -> Option<ActId> {
    let (_, rest) = rationale.strip_prefix("closed area ")?.split_once(" (")?;
    Some(ActId::from_raw(rest.split_once("): ")?.0))
}

/// Rules and proposals still live in `area` or below it.
fn live_in<'a>(canon: &'a Canon, area: &Scope) -> Vec<&'a Commitment> {
    (canon.commitments().iter())
        .filter(|c| matches!(c.status(), Status::Active | Status::Proposed { .. }))
        .filter(|c| canon.scope_of(c.id()).is_some_and(|s| area.covers(s)))
        .collect()
}

pub fn run(args: &[String]) -> i32 {
    let (Some(raw), Some(why)) = (
        positionals(args).first().copied(),
        flag(args, "-m").filter(|r| !r.trim().is_empty()),
    ) else {
        return fail(
            "usage: canon close <area> -m \"<why the work is over>\" — the reason is required",
        );
    };
    let area = or_fail!(crate::cmds::parse_area(raw));
    let (d, _, st) = or_fail!(crate::cmds::load());
    let (actor, now) = (store::actor(), store::now());
    let targets = live_in(&st, &area);
    // All or nothing, by repeal's own gate: a close that left some rules as
    // proposals would be an area half closed.
    let lacking = canon_core::ratify::Seat::Lacking;
    let blocked: Vec<String> = (targets.iter())
        .filter(|c| c.actor() != actor && st.seat(&actor, st.scope_of(c.id()), now) == lacking)
        .map(|c| c.id().to_string())
        .collect();
    if !blocked.is_empty() {
        // Nobody holds the area itself: the people seated in the canon may.
        let mut who: Vec<&str> = (st.who_decides(&area, now).iter())
            .map(|g| person(&g.actor))
            .collect();
        if who.is_empty() {
            who = st.holders_at(None, now).into_iter().map(person).collect();
        }
        return fail(format!(
            "nothing written: {} are not yours and you are not in charge of their area, so \
             repealing them would only propose it.\n  {} can close {area}: ask them to run \
             canon close {area} -m \"<why>\"",
            blocked.join(", "),
            who.join(", ")
        ));
    }
    // Closed already: retract only what reached it since, under the marker
    // that stands, and write no second silence.
    let existing = closing(&st, &area).map(|(a, m)| (m.act.clone(), a));
    let again = existing.is_some();
    let (marker, marked) = match existing {
        Some(m) => m,
        None => {
            let about = format!("area {area}");
            let rationale = why.to_string();
            (
                or_fail!(write(&d, ActKind::Silence { about, rationale })).id,
                area.clone(),
            )
        }
    };
    for (n, c) in targets.iter().enumerate() {
        let rationale = format!("closed area {marked} ({marker}): {why}");
        if let Err(e) = write(
            &d,
            ActKind::Retract {
                target: c.id().clone(),
                rationale,
            },
        ) {
            return fail(format!(
                "{e}; {n} retracted under {marker} — close again to finish"
            ));
        }
    }
    governed(&d, &marker, || {
        match again {
            true => println!(
                "{marked} was already closed by {marker}; retracted {} that reached it since",
                targets.len()
            ),
            false => println!(
                "{marker}  closed {area}: {} rule(s) and proposal(s) retracted\n  {why}",
                targets.len()
            ),
        }
        println!("  reopen it: canon undo {marker}");
    })
}

/// What `undo` reverts for this act: a close's marker brings every retract
/// written under it, so one revert reopens the area.
pub fn undo_targets(log: &Log, target: &ActId) -> Vec<ActId> {
    let marker = (log.acts().iter()).any(|a| {
        a.id == *target
            && matches!(&a.kind, ActKind::Silence { about, .. } if area_of(about).is_some())
    });
    let named = (log.acts().iter()).filter(|a| match &a.kind {
        ActKind::Retract { rationale, .. } => marker && names(rationale).as_ref() == Some(target),
        _ => false,
    });
    std::iter::once(target.clone())
        .chain(named.map(|a| a.id.clone()))
        .collect()
}

/// `why` on a rule a close retracted: which area, which marker, when, who,
/// and the reason. Empty for any other retract.
pub fn lapse_lines(log: &Log, id: &ActId) -> Vec<String> {
    let marker = log.acts().iter().find_map(|a| match &a.kind {
        ActKind::Retract { target, rationale } if target == id => names(rationale),
        _ => None,
    });
    let Some(marker) = marker else {
        return Vec::new();
    };
    let Some((m, ActKind::Silence { about, rationale })) = (log.acts().iter())
        .find(|a| a.id == marker)
        .map(|a| (a, &a.kind))
    else {
        return vec![format!(
            "lapsed: its area was closed by {marker}, not in this log"
        )];
    };
    let when = store::ymd(m.ts_unix);
    vec![
        format!(
            "lapsed: {about} was closed by {marker}, {when}, by {}",
            person(&m.actor)
        ),
        format!("reason the area was closed: {rationale}"),
        format!("reopen the area: canon undo {marker}"),
    ]
}

/// Rules that reached a closed area after it closed — a merge of acts
/// written elsewhere — for `list`: what is there, and the command that
/// closes it, on a line of its own so it never wraps.
pub fn stragglers(canon: &Canon) -> Vec<(String, String)> {
    let closes = canon
        .silences()
        .iter()
        .filter_map(|s| Some((area_of(&s.about)?, s)));
    closes
        .filter_map(|(area, m)| {
            let live: Vec<String> = live_in(canon, &area)
                .iter()
                .map(|c| c.id().to_string())
                .collect();
            (!live.is_empty()).then(|| {
                let what = format!(
                    "{} live in closed area {area} ({}): {}",
                    live.len(),
                    m.act,
                    live.join(", ")
                );
                (what, format!("canon close {area} -m \"<why>\""))
            })
        })
        .collect()
}
