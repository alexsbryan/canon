// Cases from the one-reader study that are canon's: no permission, no use of anything a group decided.
use super::*;
use alloc::{borrow::ToOwned, format};
use canon_core::{Between, Pull};

const HOUSE: &str = "house";
const DAY: i64 = 86_400;

fn person(name: &str) -> String {
    format!("human:{name}")
}
fn room(path: &str) -> Scope {
    Scope::new(path).unwrap()
}
fn at(kind: K, t: i64, by: &str) -> Act {
    Act::new(kind, t, person(by))
}

/// A setting's text: `@room ` names its room, then a first word `seat:<who>`, `fine:<who>:<earliest>`,
/// `cmd:<issuer>:<room>`, or any other. Text starting `prose` is prose.
fn decode(text: &str) -> Option<Declaration> {
    if text.starts_with("prose") {
        return None;
    }
    let (scope, rest) = match text.strip_prefix('@') {
        Some(t) => {
            let (s, rest) = t.split_once(' ').unwrap_or((t, ""));
            (Some(room(s)), rest)
        }
        None => (None, text),
    };
    let word = rest.split(' ').next().unwrap_or_default();
    let parts: Vec<&str> = word.split(':').collect();
    let kind = match parts.as_slice() {
        ["seat", who] => Kind::Track {
            member: person(who),
        },
        ["fine", who, t] => Kind::Requires {
            member: person(who),
            earliest: t.parse().unwrap(),
        },
        ["cmd", issuer, required] => Kind::Placed {
            issuer: person(issuer),
            required: (*required).to_owned(),
        },
        _ => Kind::Ordinary,
    };
    Some(Declaration { scope, kind })
}

/// A group whose carrier keeps who belongs to `house`, deciding in its main room by `rule` from 1000.
struct Group {
    people: Vec<&'static str>,
    members: Vec<Act>,
    acts: Vec<Act>,
}

impl Group {
    fn new(people: &[&'static str], rule: Ratify) -> Self {
        let carrier = "group:g1";
        let mut members = vec![Act::new(grant_kind(carrier, HOUSE, None), 0, carrier)];
        let joins = people.iter().map(|p| grant_kind(&person(p), HOUSE, None));
        members.extend(joins.map(|k| Act::new(k, 1, carrier)));
        let mut g = Group {
            people: people.to_vec(),
            members,
            acts: Vec::new(),
        };
        g.ratify(None, rule, 1000, people[0]);
        g
    }
    fn put(&mut self, kind: K, t: i64, by: &str) -> ActId {
        let a = at(kind, t, by);
        let id = a.id.clone();
        self.acts.push(a);
        id
    }
    fn ratify(&mut self, scope: Option<&str>, rule: Ratify, t: i64, by: &str) -> ActId {
        let text = "How we decide.".into();
        let kind = K::Ratification {
            text,
            rule,
            scope: scope.map(room),
            governs: None,
            personal: None,
        };
        self.put(kind, t, by)
    }
    /// A procedure for `scope` adopted by everyone's yes a second after `by` puts it.
    fn adopt(&mut self, scope: &str, rule: Ratify, t: i64, by: &str) -> ActId {
        let id = self.ratify(Some(scope), rule, t, by);
        let rest: Vec<&str> = self.people.iter().copied().filter(|p| *p != by).collect();
        self.yeses(&id, t + 1, &rest);
        id
    }
    fn propose(&mut self, text: &str, t: i64, by: &str) -> ActId {
        let kind = K::Assert {
            text: text.into(),
            from: None,
            source: None,
        };
        self.put(kind, t, by)
    }
    fn answer(&mut self, id: &ActId, pull: Pull, t: i64, by: &str) -> ActId {
        let because = if pull == Pull::Toward {
            ""
        } else {
            "I object."
        };
        let kind = K::Position {
            about: id.to_string(),
            citing: None,
            pull,
            because: because.into(),
        };
        self.put(kind, t, by)
    }
    fn yeses(&mut self, id: &ActId, t: i64, who: &[&str]) {
        for w in who {
            self.answer(id, Pull::Toward, t, w);
        }
    }
    fn place(&mut self, id: &ActId, scope: &str, t: i64, by: &str) -> ActId {
        let kind = K::Scoped {
            commitment: id.clone(),
            scope: room(scope),
        };
        self.put(kind, t, by)
    }
    fn revert(&mut self, targets: &[&ActId], t: i64, by: &str) -> ActId {
        let kind = K::Revert {
            targets: targets.iter().map(|t| (*t).clone()).collect(),
            rationale: String::new(),
        };
        self.put(kind, t, by)
    }
    /// The carrier's record that `who` left, and optionally came back at `back`.
    fn leaves(&mut self, who: &str, t: i64, back: Option<i64>) {
        let carrier = "group:g1";
        let left = K::Withdraw {
            holder: person(who),
            scope: room(HOUSE),
            rationale: String::new(),
        };
        self.members.push(Act::new(left, t, carrier));
        if let Some(b) = back {
            let kind = grant_kind(&person(who), HOUSE, None);
            self.members.push(Act::new(kind, b, carrier));
        }
    }
    fn all(&self) -> Vec<Act> {
        self.members.iter().chain(&self.acts).cloned().collect()
    }
}

fn grant_kind(holder: &str, scope: &str, horizon: Option<i64>) -> K {
    K::Grant {
        holder: holder.into(),
        scope: room(scope),
        horizon,
        rationale: String::new(),
    }
}

fn reading<'a>(g: &Group, all: &'a [Act], edition: Edition, t: i64) -> Reading<'a> {
    read(edition, &room(HOUSE), &g.members, all, t, decode)
}

fn filings<'a, 'b>(r: &'b Reading<'a>, id: &ActId) -> Vec<&'b Filed<'a>> {
    r.filings.iter().filter(|f| f.act.id == *id).collect()
}

fn outcome<'b>(r: &'b Reading, id: &ActId) -> &'b Outcome {
    let found = filings(r, id);
    assert_eq!(found.len(), 1, "one filing of {id}");
    &found[0].decision.outcome
}

fn agreed(o: &Outcome) -> bool {
    matches!(o, Outcome::Agreed(_))
}

fn names(who: &[&str]) -> Vec<String> {
    who.iter().map(|w| person(w)).collect()
}

/// One undo of two settings is two filings. Each keeps its target and its own room's decision: collapsing them by act
/// id would leave the second setting agreed.
#[test]
fn one_removal_of_two_settings_is_two_filings_each_decided_by_its_own_room() {
    let mut g = Group::new(&["ana", "bo", "kim", "mo"], Ratify::Majority);
    let disputes = "house.disputes";
    g.adopt(disputes, Ratify::Standing, 1500, "ana");
    let a = g.propose("no guests", 2000, "ana");
    g.yeses(&a, 2001, &["bo", "kim"]);
    let b = g.propose("@house.disputes no guests", 2100, "ana");
    let before = g.all();
    let r = reading(&g, &before, Edition::WithTerms, 2200);
    assert!(agreed(outcome(&r, &a)) && agreed(outcome(&r, &b)));
    let undo = g.revert(&[&a, &b], 3000, "bo");
    let after = g.all();
    let r = reading(&g, &after, Edition::WithTerms, 3100);
    let undos = filings(&r, &undo);
    let targets: Vec<_> = undos.iter().map(|f| f.removes.as_deref()).collect();
    assert_eq!(targets, [Some(a.as_str()), Some(b.as_str())]);
    assert!(matches!(undos[0].decision.outcome, Outcome::Waiting(_)));
    assert_eq!(undos[1].decision.outcome, Outcome::Agreed(Some(3000)));
    assert_eq!(undos[1].scope, Some(room(disputes)));
}

/// A person's yes and later no both survive: a tally of last words cannot show what was said.
#[test]
fn every_answer_survives_not_only_each_persons_last() {
    let mut g = Group::new(&["ana", "bo", "cy", "dee"], Ratify::Unanimous);
    let p = g.propose("quiet after ten", 2000, "ana");
    g.answer(&p, Pull::Toward, 2100, "dee");
    g.answer(&p, Pull::Toward, 2200, "bo");
    g.answer(&p, Pull::Against, 2300, "dee");
    let all = g.all();
    let r = reading(&g, &all, Edition::WithTerms, 2400);
    let d = &filings(&r, &p)[0].decision;
    let said: Vec<_> = d.answers.iter().map(|s| (s.by.as_str(), s.at)).collect();
    let (dee, bo) = (person("dee"), person("bo"));
    assert_eq!(said, [(&*dee, 2100), (&*bo, 2200), (&*dee, 2300)]);
    let Outcome::Refused(no) = &d.outcome else {
        panic!("{:?}", d.outcome)
    };
    assert_eq!(
        (no.why, no.by.clone(), no.at),
        (Turned::Objection, names(&["dee"]), 2300)
    );
    assert_eq!(d.electorate, names(&["ana", "bo", "cy", "dee"]));
}

/// A grant of a room is put to the room above. Who could stop it is said both ways, and unknown stays distinct from
/// none: where three of three must agree and two nos refuse, one no already leaves it unable to pass.
#[test]
fn who_could_stop_a_room_change_is_said_both_ways() {
    let four = ["ana", "bo", "kim", "mo"];
    let need = |n, who: &[&str]| {
        Some(Needs {
            yeses: n,
            from: names(who),
        })
    };
    let twice = Ratify::Twice {
        each: alloc::boxed::Box::new(Ratify::Majority),
        between: Between::Days { days: 1 },
    };
    let cases = [
        (&four[..], Ratify::Unanimous, need(1, &four), need(1, &four)),
        (
            &four[..],
            Ratify::Consent { days: 1 },
            need(1, &four),
            need(1, &four),
        ),
        (
            &four[..3],
            Ratify::Threshold {
                approve: 3,
                block: 2,
            },
            need(2, &four[..3]),
            need(1, &four[..3]),
        ),
        (&four[..], twice, need(2, &four), None),
    ];
    for (people, rule, refused, cannot_pass) in cases {
        let mut g = Group::new(people, rule.clone());
        let grant = g.put(
            grant_kind(&person("kim"), "house.kitchen", None),
            2000,
            "ana",
        );
        let all = g.all();
        let r = reading(&g, &all, Edition::WithTerms, 2000);
        let row = r.rooms.iter().find(|c| c.source == grant).unwrap();
        let stops = Stops {
            refused,
            cannot_pass,
        };
        assert_eq!(row.kind, ChangeKind::Asked(Some(stops)), "{rule:?}");
    }
}

/// A waiting filing says whom it waits on, how many more yeses carry it and whose, and when its wait ends.
#[test]
fn a_waiting_filing_says_who_it_waits_on_what_carries_it_and_when() {
    let mut g = Group::new(&["ana", "bo", "cy", "dee"], Ratify::Majority);
    let p = g.propose("bins on monday", 2000, "ana");
    g.answer(&p, Pull::Toward, 2100, "bo");
    let all = g.all();
    let r = reading(&g, &all, Edition::WithTerms, 2200);
    let Outcome::Waiting(w) = outcome(&r, &p) else {
        panic!("{:?}", outcome(&r, &p))
    };
    assert_eq!(w.unanswered, names(&["cy", "dee"]));
    assert_eq!(
        w.needs,
        Some(Needs {
            yeses: 1,
            from: names(&["cy", "dee"])
        })
    );
    assert_eq!((w.deadline, w.second.clone()), (None, None));

    let mut g = Group::new(&["ana", "bo"], Ratify::Consent { days: 2 });
    let p = g.propose("bins on tuesday", 2000, "ana");
    let all = g.all();
    let r = reading(&g, &all, Edition::WithTerms, 2200);
    let Outcome::Waiting(w) = outcome(&r, &p) else {
        panic!("{:?}", outcome(&r, &p))
    };
    assert_eq!(w.deadline, Some(2000 + 2 * DAY));
    let later = reading(&g, &all, Edition::WithTerms, 2000 + 2 * DAY);
    assert_eq!(outcome(&later, &p), &Outcome::Agreed(Some(2000 + 2 * DAY)));
}

/// A filing ended while it waited, by its author's withdrawal or by a removal its room agreed, reads as withdrawn: it
/// waits on nobody, and its wait's end is no longer when the reading can next change.
#[test]
fn a_filing_withdrawn_while_it_waits_waits_no_more() {
    let mut g = Group::new(&["ana", "bo"], Ratify::Consent { days: 2 });
    let p = g.propose("bins on tuesday", 2000, "ana");
    let all = g.all();
    let waiting = reading(&g, &all, Edition::WithTerms, 2050);
    assert_eq!(waiting.next, Some(2000 + 2 * DAY));
    let back = g.revert(&[&p], 2100, "ana");
    let all = g.all();
    let r = reading(&g, &all, Edition::WithTerms, 2200);
    assert_eq!(outcome(&r, &back), &Outcome::Agreed(Some(2100)));
    assert_eq!(outcome(&r, &p), &Outcome::Withdrawn);
    assert_eq!(r.next, None);

    let mut g = Group::new(&["ana", "bo", "cy"], Ratify::Unanimous);
    let p = g.propose("quiet after nine", 2000, "ana");
    let undo = g.revert(&[&p], 2100, "bo");
    let all = g.all();
    let asked = reading(&g, &all, Edition::WithTerms, 2150);
    assert!(
        matches!(outcome(&asked, &p), Outcome::Waiting(_)),
        "a removal still asked ends nothing"
    );
    g.yeses(&undo, 2200, &["ana", "cy"]);
    let all = g.all();
    let r = reading(&g, &all, Edition::WithTerms, 2300);
    assert_eq!(outcome(&r, &undo), &Outcome::Agreed(Some(2200)));
    assert_eq!(outcome(&r, &p), &Outcome::Withdrawn);
}

/// Only the later reader counts an answer in its proposal's filing second; the earlier sets it aside.
#[test]
fn whether_a_same_second_answer_counts_is_the_editions() {
    let mut g = Group::new(&["ana", "bo", "cy"], Ratify::Majority);
    let p = g.propose("lights out at eleven", 2000, "ana");
    let yes = g.answer(&p, Pull::Toward, 2000, "bo");
    let all = g.all();
    let now = reading(&g, &all, Edition::AtFiling, 2100);
    assert_eq!(outcome(&now, &p), &Outcome::Agreed(Some(2000)));
    assert!(now.excluded.is_empty());
    let then = reading(&g, &all, Edition::BeforeSameSecond, 2100);
    assert!(matches!(outcome(&then, &p), Outcome::Waiting(_)));
    assert_eq!(then.excluded.get(yes.as_str()), Some(&Excluded::Early));
}

/// Each act not read is named with why, and a later act is when the reading can next change.
#[test]
fn an_act_not_read_is_named_with_why() {
    let mut g = Group::new(&["ana", "bo", "cy"], Ratify::Majority);
    let most = g.acts[0].id.clone();
    let undo = g.revert(&[&most], 1500, "ana");
    let p = g.propose("@house.a paint the door", 2000, "ana");
    let placed = g.place(&p, "house.b", 2000, "ana");
    let ahead = g.propose("later words", 9000, "bo");
    let all = g.all();
    let r = reading(&g, &all, Edition::WithTerms, 2100);
    let why = |id: &ActId| r.excluded.get(id.as_str()).copied();
    assert_eq!(why(&undo), Some(Excluded::UndoesProcedure));
    assert_eq!(why(&p), Some(Excluded::PlacedElsewhere));
    assert_eq!(why(&placed), Some(Excluded::PlacedElsewhere));
    assert_eq!(why(&ahead), Some(Excluded::Ahead));
    assert!(filings(&r, &p).is_empty() && filings(&r, &ahead).is_empty());
    assert_eq!(r.next, Some(9000));
    assert_eq!(r.procedures, [(None, Ratify::Majority)]);
}

/// Who writes it, who it is about and when it is filed are checked before any vote is counted.
#[test]
fn standing_membership_and_time_are_checked_at_filing() {
    let mut g = Group::new(&["ana", "bo", "cy"], Ratify::Majority);
    let outsider = g.propose("let me in", 2000, "zed");
    let stranger = g.propose("fine:zed:1500", 2000, "ana");
    let early = g.propose("fine:bo:2500", 2000, "ana");
    let fine = g.propose("fine:cy:1500", 2000, "bo");
    let again = g.propose("fine:cy:1500", 2050, "bo");
    let all = g.all();
    let r = reading(&g, &all, Edition::WithTerms, 2100);
    assert_eq!(outcome(&r, &outsider), &Outcome::NotHolder);
    assert_eq!(outcome(&r, &stranger), &Outcome::NotMember);
    assert_eq!(outcome(&r, &early), &Outcome::TooEarly);
    assert!(matches!(outcome(&r, &fine), Outcome::Waiting(_)));
    assert_eq!(outcome(&r, &again), &Outcome::Repeated);

    let mut g = Group::new(&["ana", "bo", "cy"], Ratify::Majority);
    let nobody = g.propose("@club fish on friday", 2000, "ana");
    let none = g.propose("@house.garden dig", 2000, "ana");
    let all = g.all();
    let r = reading(&g, &all, Edition::WithTerms, 2100);
    assert_eq!(outcome(&r, &nobody), &Outcome::Outside);
    assert_eq!(outcome(&r, &none), &Outcome::NoProcedure);
}

/// A command files only from its issuer placed in its required room, from that placement.
#[test]
fn a_placed_setting_files_from_its_issuers_placement() {
    let mut g = Group::new(&["ana", "bo", "cy"], Ratify::Majority);
    g.adopt("house.ops", Ratify::Standing, 1500, "ana");
    let by_other = g.propose("@house.ops cmd:ana:house.ops", 2000, "bo");
    g.place(&by_other, "house.ops", 2000, "bo");
    let unplaced = g.propose("@house.ops cmd:ana:house.ops", 2000, "ana");
    let late = g.propose("@house.ops cmd:ana:house.ops run", 2000, "ana");
    g.place(&late, "house.ops", 2050, "ana");
    let all = g.all();
    let r = reading(&g, &all, Edition::WithTerms, 2100);
    assert!(filings(&r, &by_other).is_empty() && filings(&r, &unplaced).is_empty());
    let f = filings(&r, &late);
    assert_eq!((f.len(), f[0].filed), (1, 2050));
    assert_eq!(f[0].decision.outcome, Outcome::Agreed(Some(2050)));
}

/// A tracked member away at filing, or away for a while since agreement, is said so even after they return.
#[test]
fn a_tracked_members_absence_survives_their_return() {
    let mut g = Group::new(&["ana", "bo", "cy", "dee"], Ratify::Majority);
    g.leaves("dee", 1500, None);
    let away = g.propose("seat:dee", 2000, "ana");
    g.yeses(&away, 2001, &["bo"]);
    let seat = g.propose("seat:bo", 2000, "ana");
    g.yeses(&seat, 2001, &["cy"]);
    let all = g.all();
    let r = reading(&g, &all, Edition::WithTerms, 2100);
    assert_eq!(filings(&r, &away)[0].absence, Some(Absence::AtFiling));
    assert_eq!(outcome(&r, &seat), &Outcome::Agreed(Some(2001)));
    assert_eq!(filings(&r, &seat)[0].absence, None);
    g.leaves("bo", 3000, Some(3500));
    let all = g.all();
    let r = reading(&g, &all, Edition::WithTerms, 4000);
    assert_eq!(filings(&r, &seat)[0].absence, Some(Absence::SinceAgreement));
}

/// A room's history: given with its term, a holder who left the group, a change turned down, and the term's end as
/// the next recheck.
#[test]
fn a_rooms_history_is_read_with_the_group() {
    let mut g = Group::new(&["ana", "bo", "cy"], Ratify::Majority);
    let given = g.put(
        grant_kind(&person("bo"), "house.kitchen", Some(5000)),
        2000,
        "ana",
    );
    g.yeses(&given, 2001, &["cy"]);
    let refused = g.put(grant_kind(&person("cy"), "house.garden", None), 2000, "bo");
    g.answer(&refused, Pull::Against, 2002, "ana");
    g.answer(&refused, Pull::Against, 2002, "cy");
    g.leaves("bo", 3000, None);
    let all = g.all();
    let r = reading(&g, &all, Edition::WithTerms, 3100);
    let kinds: Vec<_> = r
        .rooms
        .iter()
        .map(|c| (c.at, c.scope.as_str(), &c.kind))
        .collect();
    let turned = Refusal {
        why: Turned::CantCarry,
        by: names(&["ana", "cy"]),
        at: 2002,
    };
    let expected = [
        (2001, "house.kitchen", &ChangeKind::Given(Some(5000))),
        (2002, "house.garden", &ChangeKind::TurnedDown(turned)),
        (3000, "house.kitchen", &ChangeKind::Left),
    ];
    assert_eq!(kinds, expected);
    assert_eq!(r.next, Some(5001));
    let earlier = reading(&g, &all, Edition::AtFiling, 3100);
    assert_eq!(earlier.next, None);
}

/// Prose and procedure proposals are read with their own decisions, apart from the filings.
#[test]
fn prose_and_procedures_are_read_apart_from_filings() {
    let mut g = Group::new(&["ana", "bo", "cy"], Ratify::Majority);
    let prose = g.propose("prose: thanks for the soup", 2000, "ana");
    g.yeses(&prose, 2001, &["bo"]);
    let change = g.ratify(Some("house.kitchen"), Ratify::Unanimous, 2000, "bo");
    let all = g.all();
    let r = reading(&g, &all, Edition::WithTerms, 2100);
    assert!(r.filings.is_empty());
    let other = |id: &ActId| {
        &r.others
            .iter()
            .find(|(a, _)| a.id == *id)
            .unwrap()
            .1
            .outcome
    };
    assert!(agreed(other(&prose)));
    assert!(matches!(other(&change), Outcome::Waiting(_)));
    assert_eq!(r.procedures, [(None, Ratify::Majority)]);
    assert!(!r.unread);
}

// From the implementation audit's group receipts.
mod receipts {
    use super::*;
    const A: &str = "human:A";
    const KITCHEN: &str = "house.kitchen";

    fn grant(who: &str, t: i64) -> Act {
        Act::new(grant_kind(who, HOUSE, None), t, A)
    }
    fn place(a: &Act, r: &str, t: i64) -> Act {
        let (commitment, scope) = (a.id.clone(), room(r));
        Act::new(K::Scoped { commitment, scope }, t, A)
    }
    fn vote(a: &Act, by: &str, t: i64) -> Act {
        word(a, by, t, Pull::Toward)
    }
    fn word(a: &Act, by: &str, t: i64, pull: Pull) -> Act {
        let (about, because) = (a.id.to_string(), "recorded reason".into());
        Act::new(
            K::Position {
                about,
                citing: None,
                pull,
                because,
            },
            t,
            by,
        )
    }
    fn roster() -> Vec<Act> {
        ["human:A", "human:B", "human:C"]
            .map(|w| grant(w, 1))
            .to_vec()
    }
    fn answer(all: &[Act], t: i64, placed: bool) -> (Outcome, Option<i64>, Option<Excluded>) {
        let read = read(
            Edition::WithTerms,
            &room(HOUSE),
            &roster(),
            all,
            t,
            |text| {
                let issuer = A.into();
                let kind = if placed {
                    Kind::Placed {
                        issuer,
                        required: KITCHEN.into(),
                    }
                } else {
                    Kind::Ordinary
                };
                (text == "run J").then(|| Declaration {
                    scope: Some(room(KITCHEN)),
                    kind,
                })
            },
        );
        assert!(!read.unread);
        let first = read.filings.first().map(|f| f.decision.outcome.clone());
        let command = all
            .iter()
            .find(|a| matches!(&a.kind, K::Assert { text, .. } if text == "run J"));
        let why = command.and_then(|m| read.excluded.get(m.id.as_str()).copied());
        (first.unwrap_or(Outcome::Outside), read.next, why)
    }
    fn history(rule: &str) -> (Vec<Act>, Act) {
        let mut all = roster();
        let kind = K::Ratification {
            scope: Some(room(KITCHEN)),
            rule: rule.parse().unwrap(),
            text: rule.into(),
            governs: None,
            personal: None,
        };
        let p = Act::new(kind, 10, A);
        let text = "run J".into();
        let m = Act::new(
            K::Assert {
                text,
                source: None,
                from: None,
            },
            20,
            A,
        );
        all.extend([p.clone(), vote(&p, "human:B", 11), m.clone()]);
        (all, m)
    }

    /// A command first placed in two rooms at once has no room: it is set aside as placed elsewhere, as interpret
    /// refuses such a proposal, whatever votes it has. Placed once, it carries.
    #[test]
    fn a_command_first_placed_in_two_rooms_at_once_is_not_filed() {
        let (mut all, m) = history("majority");
        all.extend([place(&m, KITCHEN, 20), vote(&m, "human:B", 21)]);
        assert_eq!(answer(&all, 21, true).0, Outcome::Agreed(Some(21)));
        for r in [
            "house.a", "house.b", "house.c", "house.d", "house.e", "house.f", "house.g", "house.h",
        ] {
            let mut both = all.clone();
            both.push(place(&m, r, 20));
            let (outcome, _, why) = answer(&both, 21, true);
            assert_eq!(
                (outcome, why),
                (Outcome::Outside, Some(Excluded::PlacedElsewhere)),
                "{r}"
            );
        }
    }

    /// With nothing appended, a consent wait's end is when the reading next changes.
    #[test]
    fn a_waiting_consent_is_the_next_recheck() {
        let (all, _) = history("consent:1d");
        let due = 20 + 86_400;
        let (before, next, _) = answer(&all, due - 1, false);
        assert!(
            matches!(before, Outcome::Waiting(ref p) if p.deadline == Some(due)),
            "{before:?}"
        );
        assert_eq!(next, Some(due));
        assert_eq!(answer(&all, due, false).0, Outcome::Agreed(Some(due)));
    }

    /// A moment's motions settle before that moment's acts apply, as interpret reads time: an objection stamped at the
    /// very second a second round ends is too late, as one a second later is.
    #[test]
    fn an_objection_at_a_rounds_end_is_too_late() {
        let (all, m) = history("twice:1d:consent:1d");
        let due = 20 + 3 * 86_400;
        assert!(matches!(
            answer(&all, due - 1, false).0,
            Outcome::Waiting(_)
        ));
        assert_eq!(answer(&all, due, false).0, Outcome::Agreed(Some(due)));
        for late in [due, due + 1] {
            let mut objected = all.clone();
            objected.push(word(&m, "human:B", late, Pull::Against));
            assert_eq!(
                answer(&objected, late, false).0,
                Outcome::Agreed(Some(due)),
                "objection at {late}"
            );
        }
        let mut early = all;
        early.push(word(&m, "human:B", due - 1, Pull::Against));
        assert!(
            matches!(answer(&early, due, false).0, Outcome::Refused(_)),
            "objection a second before"
        );
    }
}
