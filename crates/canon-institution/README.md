# canon-institution

Optional institutional interpretation over canon-core's mechanisms. The library
is pure `no_std + alloc`; the diagnostic runner owns files. One production
`canon` CLI remains. The [boundary plan](../../docs/INSTITUTION_BOUNDARY.md)
records ownership, compatibility and the operator-approved budget.

Start with [the plain-language walkthrough](../../docs/INSTITUTIONS.md):
a house adopts an agent's proposal, then decides whether to remove it. The
[standalone example](../../examples/institution-house/README.md) checks six
historical views using the actual reader, without a model.

## Two explicit interpretations

- `project` / `--basis`: compatible fixed-basis `shared-assent-v1`, including
  its original limitations. Existing calls retain their behavior.
- `interpret` / `--arrangements`: typed temporal `shared-assent-v2`. It selects
  source-linked effects and uses the neutral core projector; there is no
  second native standing gate.

For a recorded proposal, `asked` binds the act's ID and author to the scope and
filing time supplied by its reader. `Decision::first_refusal` returns the first
refused requirement in decision order, with its time, objector and words.
A jurisdiction the reader cannot place has a separate `unsupported` reason.

```sh
cargo test -p canon-institution --offline
target/debug/canon-institution --basis before.jsonl --log after.jsonl --at 1793637169
target/debug/canon-institution --arrangements arrangements.json --log acts.jsonl --at 1793637169
```

The v2 manifest is `Arrangements { boundary, effects, pending }`: explicit
initial facts with source IDs and effective times, plus pending source IDs.
It is an agreed trust root, not authority inferred from an empty record or an
automatic migration from any legacy history. An effect may be stated for after
the boundary: a fact the group decides outside the record, such as who joined
or left, applied at its time without anyone's assent. Retain it with the record. Both
manifest and record are fingerprinted in the result. Unknown manifest/effect
fields are refused rather than silently ignored.

A group whose carrier keeps who belongs can let canon find its starting
agreement: `adopted(acts, stated, scope, at)` reads the group's record with
canon's older fold, takes the first ratification of a procedure for `scope`
as the moment the group adopted this reader for that room, and reads from
there, each `stated` fact (who joined, who left) taking effect at its time.
The fold never sees a reversal or supersession of a procedure for `scope`,
so nobody undoes the adoption alone by the older reading's rules; changing
the room's procedure afterwards is a request this reader judges. Not yet
adopted, it says when the same record can next say otherwise.

Exit 0 returns the interpreted view; pending/refused requests are not errors or
blanket permission. Exit 2 is could-not-judge. Neither input is rewritten.

## One read of a group

`group::read(edition, root, members, all, at, decode)` reads one verified
alternative of a group whose carrier keeps who belongs (`members`, applied at
their times) and returns what it decided, every room included: each filing in
filing order with its target and outcome, every surviving answer (a person's
yes and later no both), who it still waits on and how many more yeses carry
it, who refused it and why, both ways a waiting room change can be stopped,
the rooms' history and procedures in force, each act it did not read and why,
whether any part could not be interpreted, and when the same record can next
read differently. `decode` says only what a setting's text declares (its room,
and a seat, a placed command or a requirement about a member); canon derives
every winner, filing time, electorate and rule, reading time as `interpret` does:
a moment's motions settle before that moment's acts apply, so an objection at
the very second a wait ends is too late. A placed command its author
first placed in two rooms at once has no room, as `interpret` files it: it is
set aside as placed elsewhere, never filed. The `Edition` is the consuming
contract's: whether an answer in the filing second counts, and whether room
terms and every wait's end are rechecks. The result is typed, and only `read` constructs
one. Nothing in it is a permission.

## Temporal admission

V2 compares mechanical before/after facts to identify affected jurisdictions.
Every required scope's procedure must carry the change, except that a change
placed in a scope covering another it affects (a removal is placed like a
birth) is that scope's alone, a replacement placed below a rule it replaces
is the higher scope's alone, and a removal placed below or beside its
target's scope is refused as unsupported; both readings take the rule from
`Scope::over` in canon-core. It captures the
procedure and filing jurisdictions when a motion is submitted (its author's
placement, written with it or later before anyone spoke to it; the motion is
read from that placement, its procedure, electorate and any consent wait
taken at it; only the first placement places, a later one is a request of
its own), then admits
changes at assent time. Later admitted membership changes enter eligibility at
their actual times; proposed grants cannot supply votes for themselves.

Amendments take the old rule's assent and do not lower existing pending bars.
Consent can complete without another append, so a reading says when: an
`Institution`'s `next` is the earliest moment after its time that a consent
wait of a still-pending proposal ends (each wait of a `twice` rule, the second
counted from every moment its gap can end), when the same record read again
can differ. It is not in the JSON view. A settled decision is not undone
by a late objection, and restoring authority cannot backdate a previously
unpassable decision. An adopted agent proposal does not remain the agent's to
repeal. Own pending cancellation, own resignation and taking back your own
position by reverting it are explicit profile choices: a reverted position is
admitted unasked and counts toward nothing still pending, while a decision it
helped settle stands. Who holds a room is decided by the room that made it
(`Scope::given_by` in canon-core, which the fold's grant gate reads too): a
grant or withdrawal in a room inside another is put to the room above, its
procedure and its holders, never to the room's own procedure; a top room was
made by its founding, so its own procedure decides. Standing a change would
end never decides it: each room asked is put to the people who would hold it
without that standing (every grant of that holder in that room), so a group
takes back a role it gave the way it decides anything there. A change that would end someone's standing in their own room (a scope
named for them) is refused as unsupported, as is one touching a room nobody
else holds.

`Institution` has private construction and a typed `AdmissionState`; raw
mechanical facts and its pending queue are separate. Serde and `to_json` have
the same representation, including pending work. Decisions carry source IDs,
effective times and per-jurisdiction requirements. The core projector's facts
are not a certificate of assent.

## Evidence and deliberate scope

The ten original histories and initial arrangements are frozen under
[tests/fixtures](tests/fixtures/histories.json). Both interpretations satisfy
the ten predeclared outcomes, while tests preserve the six successful native
controls and the native reader's original results. The interpreter reads no
case identifiers, expected outcomes, actor names or commitment text. Tests build
without xenia, Python or a model.

Initial-arrangement capture lives only in fixture tooling, not the product.
The v2 engine requires that input explicitly. The
[v2 replay report](tests/fixtures/temporal-results.json) retains source-linked
results; the older [v1 report](../../demo/xenia/authority/results/interpreter.json)
remains a compatibility reference.

V2 is an experimental scoped-institution profile, not a complete rights
catalogue. It requires explicitly scoped changes and an established human
electorate. In a known domain, standing is the default if no procedure was
declared. Authority comes from explicit grants, not legacy personal-name
namespace expansion; legacy `governs` shortcuts do not bypass v2 admission.
A request it cannot place (in no held room, in two rooms at once, or changing
an object it cannot classify) is refused with an `unsupported` reason, not
assigned invented authority, and the rest of the record is still read.
When the author's first placements name different rooms at the same
instant, neither placement applies. The proposal and a third party's
request to cancel it both report the conflict. Transfers do not
automatically reroute already-filed motions.

The production CLI and existing APIs still use the compatible legacy adapter,
with their former clock choices. Adopting v2 for a community is a deliberate
interpretation choice; this work adds no production adoption command and
retires no legacy convenience.
