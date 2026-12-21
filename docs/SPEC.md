# The canon act log — format specification

**This specification is released into the public domain (CC0 1.0).**
Implement it freely, on either side, with no obligation to this project.
The reference implementation (`canon-core`) is AGPL-3.0-or-later; the
format is not.

The point of that split: adopting this format must not be a lock-in
decision. A record you cannot leave is not a record you own.

Version: **4**. Status: draft, pre-1.0. Breaking changes bump `v`.

v2 split the `op` namespace so that a community can add a governance move
without every other implementation having to change. See "The acts" below —
the two halves have deliberately opposite rules.

v3 added signed acts: the `refs` and `sig` envelope fields and the `key`
act. Only a line that carries one of them is written as `v: 3`; every other
line is still written as `v: 2`, so a canon in which nobody binds a key stays
readable by v2 readers. See "Signed acts".

v4 added the fields a group sets to say how its own governance binds:
`governs` and `personal` on `ratification`, `key` and `repair` on a
`graduated` policy rule (at any depth of nesting), and `citing` on
`decided`. Only a line that sets one of them is written as `v: 4`, signed or
not. Every other line keeps the version it had: `v: 3` if it is signed or is
a `key` act, `v: 2` otherwise. An absent field means what the act meant
before v4, so every earlier canon derives exactly as it did. A v3 reader
refuses a v4 line rather than fold it under the old meaning, which for these
fields would be a different decision with nothing to say so.

## The file

One file, `.canon/acts.jsonl`. Append-only. One JSON object per line,
UTF-8, newline-terminated. Blank lines are skipped.

## The envelope

Every line carries four envelope fields plus a **flattened** act body, so
`op` sits beside `actor` rather than nested under it.

| Field | Type | Meaning |
|---|---|---|
| `id` | string | Content-addressed act id (below) |
| `v` | integer | Format version. Always written |
| `ts_unix` | integer | When the act happened, Unix **seconds** |
| `actor` | string | Who performed it. `human:<name>` for a person |
| `op` | string | Discriminates the act body |
| `refs` | object, optional | Act id → full SHA-256 of that act's canonical bytes. Signed acts only |
| `sig` | string, optional | An SSHSIG blob, base64. Signed acts only |

```json
{"id":"can-4c1a9f0e2b71","v":1,"ts_unix":1787341438,"actor":"human:dana","op":"assert","text":"Quiet hours run 11pm to 7am."}
```

A reader encountering a `v` **greater** than it understands MUST refuse
that line rather than interpreting it partially. Silent partial reads
corrupt the derived state in ways nothing downstream can detect.

## Ids

`can-` followed by the first 12 hex characters of
`SHA-256("can" | "|" | ts_unix | "|" | actor | "|" | body)`, where `body`
is the act body serialized as JSON in field-declaration order.

Two consequences the format depends on:

- **Union merge is exact.** The same act written on two machines yields
  the same id, so deduplication is equality rather than heuristics.
- **Replay is stable.** Ids do not encode position, so appending,
  sorting and merging never renumber anything.

Two byte-identical acts by the same actor in the same second collide by
design. Appending happens in real time, so this does not arise in
practice; it is a documented bound, not an accident.

## The acts

A **commitment** is introduced by `assert` or `supersede`. Its identity is
the id of the act that introduced it.

### Structural ops — closed, and strict

These four change what is **live**. The set is closed. A reader that meets
an unknown or malformed structural op MUST refuse that line.

| `op` | Fields | Meaning |
|---|---|---|
| `assert` | `text`, `from?`, `source?` | A commitment enters the canon |
| `supersede` | `text`, `old[]`, `rationale?` | Replaces one or more commitments |
| `retract` | `target`, `rationale?` | Withdraws one, no replacement |
| `revert` | `targets[]`, `rationale?` | Tomb-stones prior acts |

Strictness here is not pedantry. A peer that silently skipped a `retract`
it could not parse would fold a commitment back into a canon its holder
had withdrawn, and nothing downstream could detect that.

### Annotations — open, and carried

Everything else is an annotation: a typed statement **about** a commitment
or a pair of them. A reader that meets an annotation `op` it does not
recognise MUST carry the line unchanged and MUST NOT interpret it.

| `op` | Fields | Meaning |
|---|---|---|
| `accept` | `a`, `b`, `rationale`, `revisit?` | A contradiction carried knowingly |
| `dismiss` | `a`, `b`, `rationale?` | Not actually a conflict |
| `question` | `text`, `proposal?` | Something the canon does not cover |
| `adopt` | `lineage`, `generation`, `source?` | Forked from a lineage |
| `position` | `about`, `citing?`, `pull`, `because` | Somebody takes a position |
| `grant` | `holder`, `scope`, `horizon?`, `rationale?` | Standing over a scope |
| `withdraw` | `holder`, `scope`, `rationale?` | Standing given up, or stood down |
| `scoped` | `commitment`, `scope` | A commitment, or its author's `retract` or `revert`, belongs to a scope |
| `policy` | `text`, `rule`, `scope?` | What this canon decides under |
| `ratification` | `text`, `rule`, `scope?`, `governs?`, `personal?` | How a proposal in a scope becomes a rule |
| `decided` | `about`, `outcome`, `authority`, `rationale?`, `citing[]?` | The group decided something |
| `rank` | `commitment`, `rank` | A principle rather than a convention |
| `horizon` | `target`, `at`, `rationale?` | Look at this again by then |
| `draw_commit` | `scope`, `count`, `after_ts`, `rationale?` | A lot is announced |
| `draw_secret` | `commit`, `digest` | A sealed secret, before the boundary |
| `draw_reveal` | `commit`, `secret` | The secret, after it |
| `allot` | `text`, `unit`, `units[]`, `scope` | What a scope has to share |
| `allocation` | `text`, `rule`, `scope` | How that pool goes round |
| `silence` | `about`, `rationale` | Unwritten on purpose, not by neglect |
| `key` | `keys[]`, `prior[]?` | These keys sign for this act's actor |

`accept.rationale` is **required**: a tolerated contradiction must say
what it protects. Every other rationale is optional, and `dismiss` is
deliberately light ceremony — rejecting detector noise is routine.

`adopt` is an **act**, not repository metadata, so ancestry survives a
file that arrives by paste with no version control attached.

`position.pull` is `toward` or `against`, and `because` is required on
both — a position whose reason a reader cannot check is an assertion.
**The actor is the act's own `actor` field and never a field in the
body.** Two places naming who did something is two answers to one
question the first time they disagree. `citing` present means the
position rests on a commitment this canon holds; absent means it is the
actor's own.

`grant.holder` and `withdraw.holder` are **not** named `actor`. The body
is flattened into the same JSON object as the envelope, which already
carries `actor` — the person doing the granting — and the two are
different people. A body field of that name emits a line with two
`actor` keys that no strict reader can parse back.

`scope` is a **dotted path** — `house.kitchen` — with no empty segments.
A scope covers itself and anything under it, and the boundary is the dot:
`house` covers `house.kitchen` and does NOT cover `household`. A reader
MUST refuse a malformed scope rather than repairing it.

`withdraw` removes grants at or below the named scope. Carving a hole out
of a broader grant is deliberately not expressible: a permission system
with both grants and denials is one where nobody can answer "may they?"
by looking. Re-grant narrower instead.

`policy.rule` is a typed object discriminated on its own `rule` field, and
`policy.text` is the same rule in prose. **Both are required and neither
substitutes for the other**: the prose is what a person reads and
contests, the typed rule is what code reads. An implementation MUST NOT
derive its behaviour from the prose, and MUST NOT show only the typed
form. Nesting is by a `base` field, so a rule may wrap another.

`horizon.at` is Unix **seconds**, and it may target any act — a
commitment, a question, a grant, an accepted contradiction. It is one act
for what people call term limits, sunset clauses, trial periods, revisit
dates and rotation, which are the same shape. The last horizon written
for a target governs, so a date can be moved as well as set.

`accept.revisit` remains a **date string**, because it shipped that way
and this format does not rewrite what is already written. A reader MUST
read both through one calendar, and MUST NOT read an unparseable revisit
as a date — reporting it as unreadable and reading it as epoch zero are
not the same thing, and the second makes it permanently overdue.

`silence.rationale` is **required**, like `accept`'s: something left
unwritten on purpose must say what that protects, or it cannot be told
apart from having been forgotten. A reader MUST match `about` exactly and
MUST NOT match by resemblance — a silence that spread would cover
subjects nobody chose to leave unwritten.

**The draw is a query, not an act.** There is no `draw` op and there must
not be one: given `draw_commit` and the verified secrets, the panel is a
pure function of the log, so every reader computes the same one and nobody
performs it. A reader MUST refuse rather than fall back when the boundary
does not postdate its own `draw_commit`, when no secret verifies, when the
scope has no pool, or when the seats would take the whole pool. The seed
is `sha256` over the commit id and every verified `(actor, secret)` in
sorted order, with `0x1e` between pairs and `0x1f` within one. The
threat model is in `PRIMITIVES.md` under Primitive 9.

`decided` records an **adjudication**, never an observation. It says the
group decided something about a subject; there is no act in this format
that records what a person was seen doing, and adding one would be a
different format. `decided.citing` (v4) lists the commitments the decision
turned on; absent is none. A citation of an id the log does not carry is
reported as dangling, like any other reference.

A `graduated` policy rule escalates through `ladder` as decisions on the
same subject accumulate. Two optional fields (v4) say what counts:

- `key` — `about` (the default when absent) counts decisions whose `about`
  is exactly the proposal's; `cited` counts decisions whose `citing` shares
  a commitment with those cited **against** the proposal. When nothing is
  cited against, a `cited` ladder falls back to `about`, and the reason a
  reader gives MUST say it did.
- `repair` — `false` (the default when absent) counts every such decision.
  `true` counts only decisions with outcome `conflicts` made after the most
  recent one with outcome `supported`: a decision that went for the thing is
  a repair, and it closes the episode.

`key: about` without `repair` is the ladder every pre-v4 canon carries, and
MUST count exactly as before.

A `position` whose actor is `anonymous`, whose `about` is the id of a
question, which cites nothing and pulls `toward`, is a **second**: weight
added to a question without a name. A second gates attention only. A
question is not a proposal, so no ratification rule or policy reads it, and
an implementation MUST NOT count one toward any outcome. Any other position
by `anonymous` — against, citing, or about anything but a question — is not
a second.

An annotation the reader *does* recognise is read strictly, for the same
reason as a structural op: a malformed `accept` is a defect in the writer,
not a version this reader is behind.

**Carried is not ignored.** An implementation that carries an
uninterpreted annotation MUST be able to say so — how many, and of what
op — anywhere its answer could have been different had it understood
them. Silently carrying lets a canon answer as though it had read
everything when it had not.

This is what makes the format extensible without a version bump per
governance move. A community that invents `position`, `grant`, `silence`
or `draw` writes them as annotations; every other implementation keeps
reading the log, keeps merging it, and keeps rendering it byte-identically,
while declining to act on what it does not understand.

#### `question_response`: a reply to a question, read by the tool and not by the fold

canon's own tool writes one annotation the fold does not read. A reply to a
question is carried by `canon-core` like any unknown annotation: it is no
commitment, no proposal, no grant and no ruling, and no fold result depends
on it. `canon why`, `canon open`, the page and the MCP tools read it and show
it beside the question.

```json
{"op": "question_response", "schema": "canon-question-response/1",
 "question": {"id": "can-0123456789ab", "sha256": "<64 hex>"},
 "text": "The copied drawing omitted the label.",
 "attribution": "Engineer, as reported by the meeting clerk",
 "source": "meeting-note:section-2",
 "remaining": "Check the intended inlet location with affected farmers",
 "corrects": {"id": "can-abcdef012345", "sha256": "<64 hex>"}}
```

`schema`, `question` and a non-blank `text` are required. `sha256` is the
signing digest of the act it names, so a reply pins the question's words and
not only its id. The act's `actor` is who entered the reply. `attribution` is
who they say said it, and is a claim, not that person's act. An absent
`attribution`, `source` or `remaining` means nobody said; an absent
`remaining` never means nothing remains. There is no field for complete,
accepted or resolved.

A reply counts when the fold carried it (so it is verified and not undone),
when its `question` digest matches the question in the record, and when it is
not dated before the question. `corrects` names an earlier reply to the same
question by the same writer; that reply is then shown as history. A reply
with another schema, an unknown field or a pin that does not match is kept in
the record, named as not counted, and has no effect.

A question is closed by `retract`, as before. Replies do not close it and a
reply written after it closed does not reopen it.

## Deriving current state

Implementations MUST produce identical state for the same set of acts
regardless of the order they arrive in. Three rules:

**1. Liveness resolves by reference, not by position.** An act is dead
iff some *live, in-seat* `revert` targets it; a `revert` cancelled by
another live `revert` has no effect, so reverting a revert re-applies the
originals. Resolving this by walking a sorted list is incorrect — acts
routinely share a second, and an id tiebreak can order a `revert` ahead
of the act it cancels. In-seat is rule 7: a `revert` of somebody else's
act by a person without standing over it is recorded and has no effect.
A dead position still counts toward what it helped settle before it was
reverted (rule 6).

**2. Introduce before applying.** Collect every commitment from `assert`
and `supersede` first; only then apply status effects. Same reason.

**3. Report dangling references.** An act naming a commitment absent from
the log is a hole in the record — a truncated file, a hand edit, a
snapshot adopted without its history. Surface it. Do not treat it as a
no-op.

Resulting commitment statuses: `active`, `superseded{by}`, `retracted{at}`,
`proposed{needs}`, `refused{at, by, why}`. The last two come from rule 6.

**4. A conflict carries its disposition.** `accept` and `dismiss` describe
the same underlying thing — two commitments that may not both be honoured —
and derive to one record with one of three dispositions: `open{reason}`
(proposed, never ruled on), `tolerated{rationale, revisit?}`,
`dismissed{rationale?}`. Conflicts are symmetric: `(a,b)` and `(b,a)` are one
conflict.

`reason` and `rationale` are deliberately different words for different
things. A `reason` says why a pair is in tension and belongs to whatever
proposed it. A `rationale` says why a person ruled the way they did.

Implementations MUST NOT derive `open` from the log. A pair nobody ruled on
left no act by definition; `open` exists for surfaces that *propose*
conflicts, so that a proposed and a settled pair share one type.

**5. A question is a commitment-shaped hole.** A `question` act records
something the canon does not cover. It derives to a record with the SAME
three statuses: `active` is open, `superseded{by}` is answered by that
commitment, `retracted{at}` is withdrawn.

Answering a question is superseding it. Withdrawing one is retracting it.
Implementations MUST NOT add a separate answer or close act: the two that
exist already mean the right thing, and a second vocabulary for the same
two transitions is how a format grows a dialect.

A `question` is not an adjudication. An implementation MUST NOT flag one
authored by a non-human actor — noticing a gap decides nothing. Nor is a
`scoped` act placing its author's own commitment or question in a scope,
which is part of proposing it, or a `retract` put to its scope as a
proposal (§7): the person who approves it is the one deciding.

**6. A commitment is a proposal until its scope ratifies it.** Every
commitment introduced by `assert` or `supersede` derives to `proposed`
until the ratification rule of its scope is met, and to `active` once it
is. The rule is the deepest `ratification` act covering the commitment's
scope, else the canon-wide one, else `standing`. Eight rules ship:

- `standing` — a holder of the scope writes a rule directly; anyone
  else's write takes one holder's approval; a scope nobody holds is open
  to people, and a non-human actor's write there takes any person's
  approval. Agents never mint, open or not.
- `joint{holders}` — every named person must approve; one of them
  objecting refuses it.
- `threshold{approve, block}` — this many holders approving carries it,
  this many objecting refuses it.
- `majority` — more than half of the people who hold the scope when the
  proposal is written approving carries it. They are the only people it
  counts, so somebody granted the scope later never moves it. It is refused
  the moment more than half can no longer approve: enough of them have
  taken a position `against`, or no longer hold the scope, that those left
  are not more than half.
- `unanimous` — every person who holds the scope when the proposal is
  written approving carries it. A reasoned objection from one of them
  refuses it, and so does one of them no longer holding the scope before
  they approved.
- `share{numerator, denominator, more_than}` — at least
  `numerator/denominator` of the people who hold the scope when the proposal
  is written approving carries it, or more than that share when `more_than`
  is true: of `n` people, at least a/b takes ⌈a·n/b⌉ and more than a/b takes
  ⌊a·n/b⌋ + 1, in whole numbers. Counted and refused as `majority` is; when
  the bar is all of them, as `unanimous` is. A reader MUST refuse a line whose
  denominator is 0, whose share is more than all of them, or whose share is at
  least none of them. More than 1/2 is written `majority` and all of them
  `unanimous`, and a reader MUST fold a `share` with either bar exactly as
  that rule.
- `consent{days}` — a rule after this many days unless a holder objects
  with a reason.
- `twice{each, between}` — carried under `each`, then again after
  `between`: `{"between":"days","days":N}` or `{"between":"turnover"}`,
  where turnover means somebody who did not hold the scope at the first
  vote has since been granted it. Nothing said before the gap counts toward
  the second vote, and the writer's own act is never the second vote. Under
  `majority` or `unanimous`, each vote counts the people who hold the scope
  when that vote opens.

Under `majority`, `unanimous` and `share`, a proposal written into a scope nobody
holds is refused, since every share of nobody is reached at once. Neither
rule waits on somebody who has stopped holding the scope, so a group that
has shrunk can still decide, its ratification rule included.

A reader that does not recognise a `rule` value MUST refuse the line, as it
would any malformed known op. A new rule kind is therefore announced in this
list rather than versioned: an older reader refuses the act and says so,
and does not carry it as though it had read it.

**A `ratification` act is itself a proposal.** Writing one takes standing
over its scope or the one above (rule 7); it is then judged under the
ratification rule in force for that scope when it was written, by the same
holders and the same positions as a commitment would be, and takes effect
only from the moment it is ratified. Under `standing` a holder's change
takes effect at once, which is how every earlier canon behaved and how they
MUST keep deriving. A change that is refused or still proposed decides
nothing.

**First word wins.** A reasoned objection refuses a proposal only when it
precedes the moment the proposal completed. One written after a rule was
carried is kept and changes nothing.

Approvals and objections are `position` acts whose `about` is the
commitment's id: `toward` approves, `against` with a non-empty `because`
objects. Only positions from people who hold the scope at its **narrowest
granted level** count; everyone else's are kept and do not count. Positions
from non-human actors never count, and a non-human actor never ratifies its
own write by holding standing. A holder is one whose grant covers the scope
and is held at the time of the position, and who holds it at the deepest
level anyone does — subsidiarity, applied to authorship. A position dated
before the proposal it is about was written answers nothing: it is kept and
does not count.

Each holder counts once, by their latest counted position: `against`
takes back their earlier `toward` (the proposer's own write included, where
it counts as their approval), `toward` takes back their earlier `against`,
and a repeated position counts once, from the first of the run. The
proposal is read as these positions stood after each second somebody spoke,
and settles at the first second it completes or is refused; a position after
that is kept and changes nothing, as above.

A `revert` of a position is a change of word too, and its form does not
change the outcome: the position counts only up to the moment the `revert`
was written, and that moment is read like a second somebody spoke. A
proposal carried or refused before it stays carried or refused, from the
same moment; one still pending no longer counts the position. Undoing a
carried rule is a proposal of its own under the scope's procedure (a
`retract` or a `supersede`), never one holder reverting their word.

A `supersede` retires its targets only once the new commitment is
`active`. A proposed replacement leaves the rule it would replace standing.

A canon with no `grant` act before a commitment was written has no
holders and no gate: a commitment a person wrote is `active` on arrival,
and one a non-human actor wrote waits for any person's approval. Every
canon that predates this rule and whose commitments people wrote MUST keep
deriving the same way.

**A change of policy waits when the rule says so (v4).** A `ratification`
act may carry `governs`: `commitments` or `all`. Absent is `commitments`,
and every canon written before v4 has it absent: a `policy` act takes effect
when its writer has standing, as rule 7 says. Under `all`, when the
ratification rule in force for the policy's scope at the moment the policy
was written is anything other than `standing`, the `policy` act is itself a
proposal — judged by that rule, the same holders and the same positions a
commitment would be, `toward` approving and `against` with a reason
objecting — and takes effect only from the moment it is ratified. One policy
is in force per scope: the one that took effect latest, a waiting policy
counting from its ratified moment and not from when it was written. A policy
proposed or refused decides nothing. `governs` resolves like the rule it
sits on, deepest scope first, so a scope's own ratification act can set it
for that scope alone.

**7. Governing takes standing.** A `policy` or `ratification` act whose
actor does not hold standing over the scope it names — or over the scope
above it — is recorded and NOT applied. A `grant`, or a `withdraw` of
somebody else, takes standing over the room that made the scope it names:
the scope above it, or a top scope itself (see "Who holds a room", below).
So is a ruling on the record by somebody without standing over what it
touches: `accept` or `dismiss` over a pair, or `decided` by somebody with
no standing in the canon at all. The act stays in the log, flagged, and
has no effect on the derived state. A `retract` of somebody else's
commitment by somebody without standing over its scope is put to that
scope instead, the way a non-holder's `assert` is: it takes effect from
the first approval (a `position` toward the retract act) by a person who
could have retracted the commitment themselves, and a reasoned objection
from such a person before then refuses it. Withdrawing your own is always
yours. An agent with a seat over the
kitchen that dismisses a pair of hall rules has spoken, and the record
keeps that it did; nothing changed. Implementations MUST surface such acts rather
than drop them. Only grants made strictly before the act count, for and
against: acts written in the same second cannot govern one another, so a
founder's first twelve grants all take. A canon with no earlier grant is
ungoverned and open; the first grant closes it. An implementation MUST be
able to say which acts applied only because no grant predated them, the
same way it surfaces the acts it refused: a founding script writes its
grants and its first rules in one second, and every one of those took while
open. Withdrawing your own standing is always yours to do.

**A person's own scope is theirs (v4).** A scope whose first segment is a
`human:` actor id — `human:phylla.glasses` — is that person's own. While
the canon-wide ratification rule in force has `personal: true` (canon-wide
only; absent is off, and every canon written before v4 has it absent):

- standing over a personal scope is held by its owner and nobody else,
  whatever anyone holds above it, and it is never open. A governance act
  there by anyone else is recorded and NOT applied, like any act without
  standing;
- the owner holds their own root from the moment the knob took effect,
  without a `grant`; implementations attribute that standing to the
  `ratification` act that switched the knob on;
- no ratification rule from outside the personal root applies inside it, so
  with none of the owner's own a commitment the owner writes there is
  `active` on arrival and anyone else's waits for the owner's approval,
  which is `standing` with the owner as the one holder;
- a grant over somebody's personal root never counts toward who holds the
  canon as a whole, from the moment any `ratification` act in the log sets
  `personal: true`. A personal corner is not a seat in the house.

The knob is a proposal like the rule it sits on and is honoured only from
its ratified moment. Actor ids with a `.` in them cannot own a personal
scope, because the first segment of the path is the owner.

**A `revert` is gated the same way, and this one is load-bearing.** A
tomb-stone is as much a governance move as the act it covers: gating who may
*write* a grant while leaving who may *delete* one open is not a gate,
because a stranger who reverts every grant leaves a canon nobody holds, and
a canon nobody holds is open. Reverting your own act is always yours.
Reverting somebody else's takes standing over what it touched — for a
`grant` or `withdraw`, the room that made the scope it named; the scope
another governance act named; the scope of the commitment it introduced;
else the canon — and a `revert` naming several targets applies to all of them or to
none. It is judged against the standing that stood when the revert was
written, so a grant deleted today does not retroactively unseat what was
done under it.

**Nested rooms: a change placed above is decided there.** A `retract` or
`revert` may be placed in a scope by a `scoped` act of its author's, the way
an `assert` is. Placed in a scope that covers its target's, it is decided in
that scope alone: by standing over it, and, put to it as a proposal, by the
people who could have retracted there; the covered scope's holders have no
separate say. Placed in its target's own scope, or not placed, it is decided
as above. Placed in a scope that neither is nor covers its target's, it is
recorded and NOT applied, and the reason names where to place it. A
`supersede` whose new commitment is placed in a scope covered by the scope of
a commitment it replaces is judged under that higher scope's ratification
rule, the highest such scope's when there are several: a scope never ends a
rule of a scope above it by its own decision, and the scope above may move
its own rule down. The canon as a whole is above every scope, so a canon-wide
rule replaced from a scope is judged by the canon-wide rule, and a removal of
one is not placed. No scope covers a person's own but their own.

**Who holds a room is decided by the room that made it.** A `grant` of a
scope, a `withdraw` of somebody else from it, and a `revert` of either are
decided by the scope directly above it, never by the scope itself: holding
`house.disputes` is not enough to give it to someone or take it from
someone, and holding `house` is. A top scope was made by its founding: its
founding grants and the ratification rule it adopted under them are its
charter, so its own standing and rule decide who holds it, as before. A
person's own scope is unchanged: only its owner. A reader that judges
grants as proposals puts them to that scope's ratification rule and its
holders; the scope a grant names keeps deciding what is placed in it.

**8. A schedule is a query, not an act.** There is no op that records a turn
taken, and there must not be one. Given a scope's `allot`, the grants held at
a moment, the `allocation` rule and a clock, whose turn it is is a pure
function every reader computes identically — the same rule the draw already
follows. A community running a rotation writes **no per-turn acts at all**.

`allot.units` are NAMED and ordered; a bare count is written out as `1 … n`.
The order carries meaning a count cannot — `gate-1 … gate-11` runs down a
canal — and a reader MUST preserve it. Re-allotting a scope replaces its pool;
`allocation` acts are kept rather than replaced, because a rotation counts its
periods from the moment its rule was adopted, snapped down to a whole multiple
of the period. Both are governance acts under rule 7: an `allot` or an
`allocation` by somebody without standing over the scope is recorded and not
applied.

Who may take a turn is **whoever holds standing covering the scope** — the
first design principle doing a second job, since boundaries decide who may
appropriate and not only who may decide. An `allocation` naming a written
order restricts turns to the actors it names, and a holder the order does not
name MUST be reported rather than dropped.

Neither op changes what is live, so both are annotations: a reader that does
not know them carries them and says so, and no version bump is required.

## Canonical ordering

For storage and rendering, sort by `(ts_unix, id)` and deduplicate by
`id`. This makes two machines render byte-identical files after a merge.
Within a single second the resulting order is arbitrary to a reader; that
is accepted, because the derivation above does not depend on it.

## Attribution

Adjudications — everything except `assert` and `adopt` — are expected to
carry an actor beginning `human:`. Implementations MUST surface acts that
do not, rather than dropping or rejecting them. Extraction and drafting
are machine work and are not flagged.

A second — an `anonymous` position toward a question, defined under "The
acts" — is exempt: it decides nothing, and an
unsigned name is the point of it. The exemption is that shape exactly. An
agent's position on a question, or an anonymous position on a proposal, is
still an adjudication and is still surfaced.

This is how *agents propose, humans dispose* becomes a property of the
record rather than a rule someone has to remember.

## Signed acts

Without signatures an `actor` is whatever its writer typed, and anyone who
can append to the file can write as anyone. A name can opt out of that by
binding keys to itself. Names that never bind derive exactly as before.

**Canonical bytes.** What a signature covers is the act's JSON object
without `sig`: keys sorted by their UTF-8 bytes, no whitespace, strings
escaping only `"`, `\` and U+0000–U+001F (as `\b \f \n \r \t`, otherwise
`\u00xx` lowercase), integers in shortest decimal. The format writes no
other kind of number. A reader MAY compute these bytes from its parsed act
rather than the raw line, because a merge re-renders lines; a field the
reader does not know is then lost and the signature fails, which is the
safe direction.

**`sig`** is an SSHSIG signature (OpenSSH `PROTOCOL.sshsig`) in namespace
`canon`, from an `ssh-ed25519` or `sk-ssh-ed25519@openssh.com` key, with
its armour lines and line breaks removed. A FIDO signature MUST have its
user-presence flag set to verify. To check a line without canon: remove
`sig`, render the rest as above, wrap `sig` at 70 columns between
`-----BEGIN SSH SIGNATURE-----` and `-----END SSH SIGNATURE-----`, write an
`allowed_signers` line `<actor> namespaces="canon" <key>` from the
actor's `key` act, and run
`ssh-keygen -Y verify -n canon -I <actor> -f allowed_signers -s <sig>` with
the canonical bytes on standard input.

**`refs`** pins what a signed act names. An id is 48 bits, short enough to
collide on purpose, so a signature over an approval that named its proposal
by id alone could be moved onto other text. A writer puts in `refs` the
canon's earliest act and every act whose id appears as a string anywhere in
the body, each mapped to the full SHA-256 (hex) of that act's canonical
bytes. A signed act verifies only if every listed act present in the log
has that digest, and — unless it is a `key` act — at least one listed act
is present, so a signed line pasted into an unrelated canon does not verify
there.

**`key`** binds keys to the act's own `actor`; nobody binds a key to
somebody else. `keys` are OpenSSH public keys, `<type> <base64>`. A key act
**binds** when it is signed by one of its own `keys`. Unlike other signed
acts it need not name an act that is present, because it may found the
canon. `prior` lists the full digests of everything written under the name
before binding, which is how that history keeps counting. A name binds
once:

- One binding: an act under the name **counts** if its digest is in the
  binding's `prior` or it verifies under one of the binding's `keys`.
- Two or more bindings: the name is **contested**. No ordering picks a
  winner, because a timestamp is whatever its writer wrote. Only digests in
  every binding's `prior` still count, and nothing signed does.
- `revert` has no effect on a binding.

Validity is decided by content and never by `ts_unix`, because a forgery
can claim any time. Under a bound name, any act that does not count, and any
`key` act that does not bind, is **carried and not applied**: it stays in the
log, is never given to the derivation, and implementations MUST surface it
with the reason rather than drop it. A `key` act has no other effect on the
derivation.

## Merging

Union both sides, deduplicate by `id`, sort canonically. Under git:

```
# .gitattributes
acts.jsonl merge=canon
```

## The snapshot block

A snapshot is what travels when a log does not: readable by a person
scrolling a chat thread, parseable back by a tool.

```
--- canon <lineage> · <profile> · snapshot <YYYY-MM-DD> · <generation>
<text>  (<id>)
<text>  (<id>)
--- <n> live · adopt: canon adopt --paste
```

Each body line is the commitment's text, two spaces, and its id in
parentheses. The id is LAST so the text may contain anything, including
parentheses. Readers MUST tolerate surrounding chatter: a block arrives
with a "here you go" above it and a reply below.

**A snapshot is not a log.** It carries derived current state and drops
supersession history, rationales, and the reasoning behind tolerated
contradictions — the parts that name incidents and people. Enough to
adopt, not enough to audit.

### Generations

The generation is a digest over the snapshot's `(id, text)` pairs, sorted,
joined, hashed with SHA-256, and truncated. Order-independent, so two
people holding the same rules are on the same generation whatever order
their files landed in.

**The text is in the digest and MUST be.** Hashing only the ids looks
sufficient — ids are already content hashes — but the ids in a pasted
block are characters someone can retype. A reader MUST refuse a block
whose declared generation does not match its commitments: it was edited
after it was shared, and adopting it records someone else's name against
words they did not write.

### Adopting

Adopting a snapshot writes one `adopt` act naming lineage, generation and
source, then one `assert` per commitment carrying `from` the upstream id.
That `from` link — not position, and not text matching — is what a later
divergence is computed against. Text matching would call a reworded rule a
different rule, and a canon that arrived by paste has no git history to
fall back on.

## Relationship to the Commonwealth governance oplog

The **envelope is shared** — `id`, `v`, `ts_unix`, `actor`, flattened
body tagged on `op`, content-addressed ids with a tenancy prefix. The
**act vocabulary differs**: a canon commitment carries its text inline,
while a governance rule references an extracted atom in a corpus atlas.

Interoperation is therefore a documented mapping, not identity. Saying so
plainly is better than implying a compatibility that does not hold.
