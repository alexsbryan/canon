# The primitives — what a governance library must expose, and what it must not

canon keeps a group's agreements as an append-only **ledger** of acts: four
**structural ops** enter, replace, withdraw or undo commitments, and open
**annotations** say things about them; **resolvers** read the group's own text
into typed evidence; **positions** take a side, citing a commitment or speaking
for an actor, and give a reason; **boundaries** say who holds standing over
which scope; **policy** turns all of that into an outcome and an authority for
any proposal, including whether it becomes a rule; and over the same record,
two **standing queries** report what contradicts what and what has gone stale,
a **fair draw** picks people nobody can steer, and **appropriation** says whose
turn it is.

The ten, at a glance. Each has a section below; the argument for why the set stops at ten comes after them.

| # | Primitive | What it is | Status |
|---|---|---|---|
| 1 | [The ledger](#primitive-1--the-ledger) | The append-only record. Nothing is edited or erased; changing your mind is a new act that leaves the old one visible. | `BUILT` |
| 2 | [Four structural ops](#primitive-2--four-structural-ops-closed-and-strict) | The only ways the record changes: something enters, replaces something, is withdrawn, or is undone. | `BUILT` |
| 3 | [Open annotations](#primitive-3--open-annotations-forward-compatible) | Statements *about* commitments — a question, an accepted contradiction, a deliberate silence, a grant. New kinds never break an older reader. | `BUILT` |
| 4 | [Resolvers](#primitive-4--resolvers-text-in-typed-evidence-out-never-a-verdict) | Text in, typed evidence out. A model may help read; code holds every decision. | `BUILT` |
| 5 | [Positions](#primitive-5--positions-cited-evidence-with-a-source-a-direction-and-a-reason) | Support or objection that cites something real and gives a reason. | `BUILT` |
| 6 | [Boundaries](#primitive-6--boundaries-who-holds-standing-over-what) | Who holds standing, over what. Scopes nest; grants expire. | `BUILT` |
| 7 | [Policy](#primitive-7--policy-a-pure-function-from-evidence-to-outcome-and-authority) | A pure function from evidence to outcome and authority — including how a proposal becomes a rule, and who may make one. | `BUILT` |
| 8 | [Two standing queries](#primitive-8--two-standing-queries) | What contradicts what; what has gone stale. | `BUILT` |
| 9 | [A fair draw](#primitive-9--a-fair-draw) | Selection of people by lot that nobody can steer. | `BUILT` |
| 10 | [Appropriation](#primitive-10--appropriation-whose-turn-is-it) | Whose turn is it — a rotation over a shared thing, with no bookkeeping. | `PARTIAL` |

**Status: nine of the ten BUILT; Primitive 10 is PARTIAL.** Each primitive below
is marked `BUILT`, `PARTIAL` or `NOT BUILT`. A document that reads like a
description of working software while describing an intention is the same defect
as a green test that never ran, so the marks are load-bearing and must be kept
honest.

**The acceptance test is Ostrom's eight design principles, and it clears.**
`crates/canon-cli/tests/governance_bar.rs` replays two fixtures — a twelve-person
house and a codebase — asserting one scenario per principle in each, and prints
this:

```
1   clearly defined boundaries             mechanism
2   congruence with local conditions       affordance
3   collective-choice arrangements         mechanism
4   monitors accountable to appropriators  mechanism
5   graduated sanctions                    mechanism
6   rapid low-cost conflict resolution     mechanism
7   rights to organize not undermined      affordance
8   nested enterprises                     mechanism
```

Six mechanisms, two affordances, the same marks in both institutions. It runs
inside `cargo test` in under half a second because the governance layer reaches
no model: `Log -> Canon -> policy -> Decision` is pure, and a fixture that ever
needed an endpoint would mean the split between extraction and decision had
been broken.

Companion to `SPEC.md`, which fixes the wire format. This fixes the *shape* —
which questions the library answers and which it refuses to answer on a
community's behalf.

[The contract](./CONTRACT.md) indexes the guarantees, executable checks, and
assumptions behind that shape.

[The mechanism/interpreter boundary](./INSTITUTION_BOUNDARY.md) records the
costed extraction: primitives stay in core, optional institutional choices
belong to a separate library, and the existing interpretation stays compatible
while the neutral projection seam is established.

## The thesis

A governance tool cannot make people good, brave, or fair. What it can do is
change relative costs. Every primitive here earns its place by making some
prosocial act cheaper — raising a concern, citing a rule, admitting a
contradiction, changing your mind in public — or some antisocial act more
expensive: acting without grounds, deciding quietly, re-litigating a settled
thing, folding your proposal into someone else's approval.

That framing is the acceptance test for anything proposed for this library.
"Does it make the better path easier and the worse path harder?" If a feature
does neither, it belongs in a caller, not here.

The second constraint is that this is a library for **configuring** governance,
not a governance system with settings. The line between the two is the line
between mechanism and policy, and most of what people call governance turns out
to be policy over a very small mechanical core.

## The line

**Mechanism** is what must be true for any policy to be trustworthy: that the
record cannot be quietly rewritten, that a justification names something real,
that absence is reported rather than defaulted. A community may not configure
these away, because configuring them away doesn't produce different governance,
it produces the appearance of governance.

**Policy** is every question with a defensible range of answers: how many
objections make a conflict, who may decide what, whether questions may be
anonymous, what happens when nothing bears on a proposal. These are not our
call. Communities differ, and a library that answers them has become a product.

Everything below is sorted into one or the other, and the sorting is the
substance of this document.

---

## Primitive 1 — The ledger

`BUILT` (`canon-core`: `act.rs`, `log.rs`, `fold.rs`, `id.rs`)

Append-only. Content-addressed ids derived from `(ts_unix, actor, body)`.
Duplicate acts collapse, so union merge is exact rather than heuristic. The
fold is independent of arrival order, so two branches merge identically either
way. Revert tombstones an act *and its effects*, and reverting a revert
reapplies the original. A format version greater than the reader understands is
refused rather than partially interpreted.

**The failure it prevents:** a record whose *semantics* can be edited after the
fact is not a record, it is a claim. (The bytes are a text file anybody with
write access can change, and the fold takes them as given; what defends the
bytes is the substrate, named under Primitive 7.) Every accountability property downstream — that a
decision once made stays made, that you can see who decided, that nobody can
quietly relitigate — rests here and nowhere else.

**It has no opinion about governance and must not acquire one.** This layer is
what makes a house canon and a codebase canon the same object.

## Primitive 2 — Four structural ops, closed and strict

`BUILT` (`ActKind::{Assert, Supersede, Retract, Revert}`)

Something enters, something replaces something, something leaves, something is
undone. These change what is *live*, so an unknown one must be refused rather
than skipped: a peer silently dropping your retraction is a correctness
failure, not a compatibility inconvenience.

Closed set, therefore an enum.

## Primitive 3 — Open annotations, forward-compatible

`BUILT` in format v2 (`act.rs`: `STRUCTURAL`, `KNOWN_ANNOTATIONS`,
`ActKind::Annotation`; `fold.rs`: `Canon::carried`)

**Corrected from "registry".** What this needed was not a registration API but
a namespace split with a carried fallback: known ops are read strictly, and an
op from a build ahead of this one is preserved verbatim and left uninterpreted.
Interpretation is added where a kind is understood, which is the policy layer,
not a table of constructors.

Everything that is not structural is a typed statement *about* a commitment or
a pair of them. Accepting a contradiction. Dismissing a detector's false
positive. Recording a gap. Recording ancestry. Seconding a question without
attribution. Granting scope. Marking a trial period. Declaring that something is
deliberately left unwritten.

Unknown annotation kinds must be **carried but not interpreted** — the opposite
rule from Primitive 2.

**Why this changed:** the note on `Question` in `act.rs` explained it was added
inside v1 "because an unknown `op` is refused rather than skipped, which makes
every new act kind a breaking change." That rule is right for structural ops and
much too strict for annotations. Under it, a community could not add a
governance move without forking the format — which meant the library shipped one
opinion about what moves exist.

**Carried is not ignored**, and that is the §4.3 deviation this repays.
`Canon::carried` records every uninterpreted annotation by op, and `canon log`
and `canon list` report them. Extensibility that answers as though it had read
everything is worse than refusing to read.

## Primitive 4 — Resolvers: text in, typed evidence out, never a verdict

`BUILT` (`canon-cli/src/resolver.rs`: the `Resolver` trait and `Offered`;
implemented by `quantify::Quantities` and `subject::SameThing`, with `locate`
and `check` on the same numbering)

Extracting it found what a convention always hides: **four places wrote the
out-of-range check by hand and one of them wrote it differently.** `locate`
returned a typed `Miscited` and counted it; `quantify` and `subject` printed a
warning and dropped; `check` printed a warning with different wording. Now
`Offered::at` owns it, never clamps, and counts what it refused — because "the
reader cited past the end nine times" is a measurement about the pass, not
noise to swallow.

A resolver reads open text and returns typed structure. Code compares the
structure and decides. `locate` returns a *position* and code cuts the quote.
`quantify` returns quantities and code compares canonical forms. `subject`
returns a *partition* and code compares integers.

Three modules derived this independently, each after a failure that came from
letting a model hold the decision. It should be a trait with one rule, not a
pattern each new module rediscovers at its own cost.

**The failure it prevents:** a model asked to *guarantee* something will
sometimes fail to, plausibly and without saying so. Structure it produces can be
checked; a verdict it produces cannot.

Configurable: which resolvers run, which model, whether any run at all.
Not configurable: that code holds the decision.

## Primitive 5 — Positions: cited evidence with a source, a direction and a reason

`BUILT` (`standing.rs`: `Position { source, pull, because }`,
`Source::{Commitment, Actor}`, `Standing::cited`; `act.rs`: the `position` op)

A position names something real — a commitment the canon holds, or an actor —
says which way it pulls, and says why. `Standing::cited` drops any bearing citing a commitment that does
not exist, and **returns what it refused** rather than silently rendering a
shorter answer.

**The failure it prevents:** an agent — or a person — writing its own permission
slip. "This is supported by our hospitality principle" is an assertion. A
bearing that survives `cited` is a citation. That difference is the whole
distance between a governance system and a rubber stamp.

**Requiring `because` is not decoration.** Forcing reasons into public form
constrains people to arguments framed as group-interested, and that constraint
shapes outcomes even when the reason is insincere — what Elster called the
civilizing force of hypocrisy.

**Two source kinds, and the split earns more than voting.** A bearing runs from
a commitment; a vote, objection, second or delegation runs from an *actor*.
Modelling only the first was what made every voting technology look like new
mechanism.

It also decides, structurally, what an agent may do. Citing a commitment is a
READING — an agent's whole job — and is not an adjudication. Taking your own
position is a STANCE, and under a consent policy one reasoned objection blocks,
so an agent that may object may veto. `fold.rs` therefore flags a
machine-authored `Position { citing: None }` as unattended and a
`Position { citing: Some(_) }` as ordinary work. "Agents draft, ask and cite;
they do not adjudicate" stopped being a sentence to remember and became a
consequence of the type (§7).

The act carries no actor field: for an actor-sourced position the source IS the
act's own `actor`. Two places naming who did something is the duplicated decider
that diverges quietly (§10.6).

## Primitive 6 — Boundaries: who holds standing, over what

`BUILT` (`scope.rs`: `Scope`, `Grant`; `act.rs`: the `grant`, `withdraw`,
`scoped` and `key` ops; `fold.rs`: `Canon::{who_decides, standing_of, scope_of}`;
`sign.rs`: `verify`)

Ostrom's first design principle, from the study of common-pool-resource
institutions that endured for centuries, is clearly defined boundaries: who
holds rights, and over which resource. Not her eighth. Her first.

We initially filed this as a gap to close later. That was wrong. Systems
without it do not endure, and every richer policy — subsidiarity, sortition,
scoped authority, cohort re-ratification — is unstateable without it.

Modelled as annotations (Primitive 3) consumed by policy (Primitive 7), not as
new structural ops. A scope grant is a typed statement in the ledger like any
other, which means it is itself citable, contestable and revertible.

A scope is a dotted path, so `house` covers `house.kitchen` — **nesting is
Ostrom's eighth principle for free**, and a policy preferring the deepest grant
is subsidiarity with no extra machinery. `covers` requires the boundary to be a
dot: `house` does not cover `household`, and a bare prefix test would hand
someone authority over a scope that merely spells similarly.

**A boundary is only as firm as the name it draws around.** Standing attaches
to a name, and the name on a line is whatever its writer typed, so on a shared
file a seat was as strong as an environment variable. A person can bind SSH
keys to their own name with `key`; from then on only what those keys sign, or
what the person vouched for by digest, reaches the fold, and the rest is
carried and not applied. It is opt-in per name, it decides by content rather
than by `ts_unix`, and canon never holds a private key. A grant cannot do this
job: it says what a name may decide, never which writer is the name. The
argument, and what it still cannot stop, is in
[SIGNING_DESIGN.md](./SIGNING_DESIGN.md).

Standing is **held, not remembered**: a lapsed grant stays in the record as a
fact and stops answering `who_decides`. Rotation is therefore the default shape
rather than a reform somebody has to propose against an incumbent.

**Withdrawal removes grants at or below the named scope, and carving a hole out
of a broader grant is deliberately not expressible.** Stepping back from
`house.kitchen` while holding `house` would need a negative grant, and a
permission system with both grants and denials is one where nobody can answer
"may they?" by looking. Re-grant narrower instead.

## Primitive 7 — Policy: a pure function from evidence to outcome and authority

`BUILT` (`policy.rs`: `Rule`, `Authority`, `Attributes`, `Decision`, the
`Policy` trait; `act.rs`: the `policy`, `decided` and `rank` ops;
`fold.rs`: `Canon::{policy_for, prior_decisions, rank_of}`, and `ladder`, the
count `Canon::ladder` reads, free over anything `Counted`: subject, citations
and outcome, so a caller need not build a `Ruling`)

Ships as one enum rather than one struct per policy. The set this library
ships is closed and has to serialize — a policy lives in the ledger, not in a
config file — so it is an enum (§2.1); `Policy` stays a trait so a caller can
add one without forking. `Rule::{Graduated, Entrenched, Cautious}` wrap another
rule rather than replacing it, and the wrapping can only make an answer
stricter: `Authority` is ordered and a modifier takes the max. A wrapper that
could soften what it wraps would make entrenchment a way to weaken a rule.

`Standing::outcome()` delegates to `policy::default_outcome` and does not
re-implement it. That is the §10.6 risk this primitive carried, and it is
pinned by a table test that asserts both callers give the same answer for
every shape of evidence the old inline rule could see.

```
(bearings, proposal attributes, actor standing) -> outcome, authority
```

Today `Outcome` is derived one way: supported when bearings exist and none pull
against, conflicts when any do, unaddressed when none bear at all. That is *a*
policy, and it is currently welded in.

Making it a function turns every governance question we have discussed into
configuration rather than a feature request: two objections to conflict; a
principle outranking a rule; irreversible effects requiring a human act
regardless of outcome; anonymous questions with attributed adjudication; the
kitchen group deciding kitchen rules.

**Authority must be graduated, not binary.** Ostrom's consistent finding is that
durable commons use mild-first escalating responses, and that both zero
enforcement and harsh first-strike enforcement fail. So the output is a ladder —
act; act and notify; ask one person; ask a panel; refuse — not a boolean.

**A single policy per canon is the wrong shape.** Buchanan and Tullock showed
the optimal decision rule minimizes the sum of external costs (decisions imposed
on you) and decision costs (the effort of participating), and that ratio differs
by decision type. Hence *proposal attributes*: a proposal is a string plus
attributes, so a policy can say "irreversible and unaddressed means refuse and
escalate" without the library ever learning what a door is. Effect
classification is the caller's job; the attribute is the interface.

### Ratification — the collective-choice level

`BUILT` (`ratify.rs`: `Ratify`, `Verdict`, `Canon::{ratify, ratification_for,
may_govern}`; `act.rs`: the `ratification` op; `fold.rs`: pass 1a the revert
gate, pass 4, and the `proposed` / `refused` statuses)

Policy as described above judges proposals to *act*. It said nothing about
proposals to *legislate*, and so for its first months this library had a hole
Ostrom would have spotted in a minute: any actor could `assert` a rule over
any scope and it was in force the moment it was written. Everyone had equal
authorship. That is not a governance model with a permissive setting; it is a
shared notebook, and the graduated ladder, the scopes and the standing queries
were all advice about a record anyone could rewrite.

Ostrom's three levels — operational rules, the collective-choice rules that
make them, the constitutional rules that make *those* — are now three layers
here:

```
assert / supersede            a PROPOSAL, scoped
ratification rule (per scope)  standing | joint{holders} | threshold{n/m} | majority | unanimous | consent{days}
   ratify(proposal, positions, standing, now) -> ratified | proposed | refused
grant / policy / ratification  applied only by somebody holding the scope, or the one above
revert of somebody else's act  the same standing it would have taken to write it
```

The ratification function is pure and lives beside `policy`: the same
`(evidence, standing, clock) -> verdict` shape, replayed in the same
milliseconds, subject to the same counterfactual. Approvals and objections are
ordinary `position` acts about the proposal's id, so a vote for a rule and an
objection to a proposal are one primitive. Only holders of the scope at its
narrowest granted level count — the kitchen's cooks for a kitchen rule, even
though the house covers the kitchen — which is subsidiarity applied to
authorship, and the same reading `check` gives it.

**An agent may propose and may object. It may not mint.** Its own write is a
proposal even where it holds standing, and its approvals do not count. That is
Ostrom's fourth principle stated as a type: the monitor is answerable to the
people, never the reverse. A house can change this; the record will show it did.

**The constitutional level is standing, today, and deletion counts.**
Changing how a scope makes rules is gated by holding that scope or the one
above it — and so is tomb-stoning the act that set it. Gating who may *write*
a grant while leaving who may *revert* one open is not a gate: a stranger who
reverts every grant leaves a canon nobody holds, and a canon nobody holds is
open, so the refused self-grant applies after all. That was live here until it
turned up while walking the three tiers with the CLI; `revert` is now judged
exactly like `retract`, and the acceptance test for it is
`a_stranger_cannot_tombstone_the_grants_that_shut_them_out`.

**The rule change is itself a proposal, judged under the rule it is
changing.** An earlier draft of this section named two gaps: a holder could
lower the bar for their own corner, and the change was not itself ratified.
One mechanism closed both. A `ratification` act still takes standing over
the scope or the one above to write at all, and is then judged exactly as a
commitment in that scope would be — under the rule in force when it was
written, by the holders at the narrowest level, with positions `about` its
id. Under `standing` a holder's change lands at once, which is what every
canon did before; under anything stricter it waits for the people the old
rule names. The amendment clause governs its own amendment, and a ratified
change takes effect from the moment it was ratified, not the moment it was
written. Two things follow that are worth stating. **First word wins**: a
reasoned objection refuses a proposal only if it lands before the proposal
completed, because a late objection that could unmake a settled rule would,
through the rule of rules, unmake everything decided under it. And a
`revert` of a ratification act is still gated only by `may_revert` — your
own is yours, the house may undo the kitchen — so the one remaining gap is
that an amendment clause can be tomb-stoned by its author. Named here rather
than closed, because closing it means deciding whether a revert is a
proposal, and no institution has asked yet.

**`twice` is the time lock.** The only mechanism on the constitutional
record that raises the cost of capture without depending on anyone's virtue
is the Nordic one: two votes with a general election between them. It cannot
detect bad intent, so it does not try; it demands a duration that only
durable, broad support survives. `twice:<gap>:<rule>` is that rule as a
ratification rule: carried under `<rule>`, then again after the gap, where the
gap is either days or **turnover** — somebody who did not hold the scope at
the first vote has been granted it. Re-granting yourself is not turnover, a
lapse nobody fills is not turnover, and a member who left and came back is
not turnover; the only way a coalition satisfies it alone is to admit
somebody, on the record, under its own name. It composes with the paragraph
above: a scope whose rule is `twice:turnover:consent:14d` cannot have that
rule loosened except by a change that itself survives a turnover. Cheap over
a decade, near-impossible in a year. And it can be asked about first:
`canon replay --passes twice:turnover:consent:7d --brief`
says what it would have done to the record you already have.

The default is `standing`, which is exactly what every canon did before, made
explicit. A canon that has never granted standing to anyone is ungoverned and
open; the first grant closes it.

### What the fold takes as given

Every gate above reads three things it cannot check: `ts_unix`, `actor`, and
the file itself. All three are strings somebody wrote, and the fold is a
pure function of them on purpose — that purity is what makes replay, union
merge, no server and no accounts possible. So whoever can append to
`acts.jsonl` writes the derived state. Two hand-written lines — a self-grant
dated before the founder's, and a `ratification standing` after it — unseat
a house with every rule above satisfied. Nothing broke. The attacker is a
non-standard model of the rules, and no rule added inside can exclude it.

This is the boundary layer, and the honest thing is to say where it is
rather than to pretend the format closes it. What defends the file is
whoever may append to it: git in a repository, the household on a shared
folder. Neither is canon's. What canon does is, first, tell the truth about
itself — `log` marks every governance act the fold refused and why, and
`list` and `log` note lines that sit after acts they claim to predate — and
second, ship an **opt-in** second-order tool for the git case. `canon
witness` checks the ledger against a witness it does not govern: every
commit that touched it added lines and nothing else, none dated before what
the ledger already held, none from the future. `canon guard git` installs
that as a pre-push hook, prints the CI step and the branch-protection
settings, and applies them through `gh` on request; `canon guard show` says
what is guarding a canon by looking, not by consulting a record. It lives
outside the format, outside the op census and outside the ledger, because a
guard recorded inside the thing it guards is removed by the rewrite it exists
to catch. And every run prints what it cannot see: an act backdated by less
than the slack, a rewrite of git history itself, whoever holds the remote,
and who typed the actor string. A canon with no guard trusts its log, and
`guard show` says so in one line.

## Primitive 8 — Two standing queries

`BUILT` (`tensions`; `horizon.rs`: `Canon::{overdue, unreadable_dates}`, the
`horizon` op, `Due::{Horizon, Revisit, Standing}`)

The generalization held: one query returns a lapsed term limit, a trial period
and a revisit date, and a test asserts all three come back from a single call.
Three queries would have meant three mechanisms.

The clock is passed in, never read. `overdue(now)` is pure, which is what
`canon replay` depends on completely.

**What contradicts what.** Governance by accretion means commitments accumulate
one decision at a time and begin to conflict. Without this the canon silently
becomes incoherent while still reading as authoritative.

**What has gone stale.** Any annotation may carry a horizon, and one query
answers what is overdue. The comment on `Accept.revisit` — "a date that has
passed is not noise; it is the signal" — is exactly right and is currently
applied to one act kind. Generalize it. Systems like this rot because things
accumulate and nothing closes; a closure query is the cheapest available
defense, and it is the difference between deferring and burying.

---

## Primitive 9 — A fair draw

`BUILT` (`draw.rs`: `Canon::draw`, `Drawn`, `DrawError`; the `draw_commit`,
`draw_secret` and `draw_reveal` ops)

**The threat model came first, and it changed the design.** What is written
below was enumerated before any code, and the sketch this document carried —
"a draw act names the pool, the count, and a seed source that already existed
and was authored by someone other than the drawer" — did not survive it.

Selection of people by lot, in a way nobody could steer.

This is the only entry on this list that was not designed in advance. It fell
out of the adequacy test below: every other technology of political economy we
tried decomposed into Primitives 1-8, and sortition did not. It needs randomness,
and randomness is exactly what a content-addressed, replayable ledger cannot
casually have — a draw nobody can reproduce is a draw nobody can audit, and a
draw seeded by whoever calls it is not a draw.

What is required is a seed **nobody chose after seeing the pool**.

Getting this wrong is not a small defect. Sortition is the answer this document
leans on for two separate problems — Freeman's entrenchment, and the minimal
governance ask — and a steerable lottery is worse than no lottery, because it
launders a chosen panel as a fair one.

### The threat model, written before the code

The design under attack, restated so the attacks have something to bite:

1. `draw_commit { scope, count, after_ts }` names the pool by scope, how many
   seats, and a boundary that must be **strictly in the future** when it is
   written.
2. Anyone in the pool writes `draw_secret { commit, digest }` **before** the
   boundary. The digest is `sha256` of a secret they keep.
3. After the boundary, they write `draw_reveal { commit, secret }`.
4. **The draw is a query, not an act.** Seed is `sha256` over the commit id and
   every verified `(actor, secret)` in sorted order; selection is a
   seed-keyed Fisher-Yates over the frozen pool. Anyone replaying the log
   computes the same panel.

Point 4 is what the threat model forced. The original sketch seeded the draw
from **the first act after the boundary not authored by the drawer**, and that
does not survive attack (e) below: an act's id is a hash of its own body, so
whoever writes it can try bodies until the shuffle favours them. Hashing is
cheap and a pool of twenty needs a few hundred attempts. The race to be first
is not a defence — most people write acts rarely, and an attacker writes at
`after_ts + 1`.

| # | Attack | Closed by | Test |
|---|---|---|---|
| a | Grind `after_ts` onto a favourable seed | the boundary must postdate its own commit act, and no secret is revealed when it is chosen — there is nothing yet to grind toward | `a_boundary_in_the_past_is_refused` |
| b | The drawer seeds their own draw | there is no seed act; the drawer's only move is the commit, and a drawer in the pool contributes one secret like anyone else | `the_drawer_has_no_move_after_committing` |
| c | Pool churn between commit and draw | the pool is frozen at `after_ts` — grants live then, not now | `standing_granted_after_the_boundary_does_not_join_the_pool` |
| d | Empty window — nobody revealed | **refuse.** A draw with no verified secret is not a draw with a default seed | `a_draw_with_nothing_revealed_refuses_rather_than_falling_back` |
| e | Grind the secret | a digest is committed before the boundary and checked on reveal; a mismatch excludes that actor | `a_revealed_secret_that_does_not_match_its_digest_is_refused` |
| f | Commit several digests, reveal the flattering one | **first digest per actor wins**; a later one is not read | `a_second_secret_from_the_same_actor_is_ignored` |
| g | Two replayers disagree | the seed and the shuffle are pure functions of the log | `two_replayers_draw_the_same_panel` |
| h | Draw more seats than there are people | **refuse.** A draw that selects everyone is not a draw, and shipping one would launder an unselected group as a chosen one | `drawing_more_seats_than_the_pool_holds_refuses` |

### The residual, named

**The last revealer has one bit.** Whoever reveals last can compute the panel
that results from revealing and compare it with the panel that results from
staying silent, then choose. They cannot grind — their secret is committed —
so the influence is one bit, exercised once, and it costs them their own seat:
an actor who committed and did not reveal is excluded from the pool.

This is the standard result for commit-reveal without an external beacon and it
does not close with a ledger alone. It is bounded, it is visible in the log —
a commit with no reveal is a fact anyone can see — and it is the price of
having no network dependency. A community that wants it closed needs a public
randomness beacon, which is a different tool.

**The draw is only as fair as the pool, and the pool is a scope.** Standing
granted before the boundary counts, which is deliberate: excluding somebody who
legitimately joined last week would be the worse failure. It does mean the
question "who may be drawn" is answered by grants, under whatever policy
governs them — which is where it belongs, and where it is visible.

## Primitive 10 — Appropriation: whose turn is it

`PARTIAL` (`allot.rs`: `Allotment`, `Allocation`, `Order`, `Schedule`,
`Canon::pool_at`; `act.rs`: the `allot` and `allocation` ops. Rotation is
built; shares, booking and first-come are not.)

Policy answers *may I act*, ratification answers *is this a rule yet*, and for
its first year nothing here answered the question every commons Ostrom studied
actually turns on: **whose turn is it.** A canon could record that a huerta
exists and could not say who takes water on Thursday.

**The classical commons did not meter, and that is the design.** Valencia takes
what it needs while its turn lasts and never measures the water. Alanya draws
its named sites in September and rotates one site a day. Törbel caps a
household at the cattle it can winter on its own land. All three allocate turns
and positions; metering is the modern shape — a laser, a build farm — and it is
the special case. Building the metered case first would have produced the wrong
primitive and a great deal of bookkeeping nobody wanted.

That has one large consequence, and it is the one the draw already reached:

**A schedule is a query, not an act.** Given the pool, the holders, the rule
and the clock, whose turn it is is a pure function. A rotation costs **no
per-turn acts at all** — which is what makes it something a community can adopt
rather than something a community has to staff, and it is the difference
between a capability and a thing anyone uses.

It also all but dissolves the surveillance objection that shaped Primitive 5.
These institutions monitor by mutual visibility — you can see whose boat is on
your site — not by ledger. Nothing here records what anybody did.

```
allot        the units a scope has, named and ordered
allocation   how they go round: rotation{order, step, per}
             order: holders | given{actors} | from_draw{commit}
   pool_at(scope, now) -> awards, idle holders, free units
```

**The draw's contribution is its seed, not its seats.** Ordering everybody is a
different question from selecting a few; `from_draw` asks the second of the
same unsteerable number, so Alanya's September lot composes with Primitive 9
and needs no new randomness.

**The sign of `step` is the direction.** Alanya rotates east from September and
west from January — one rule and a sign, not two rules.

**A written roster restricts turns, and the unrostered are reported.** That is
how a community keeps its monitor out of the rotation without taking away the
standing it watches with. They appear as `idle`, because a holder nobody
rostered is exactly the disappearance this project exists to prevent.

**What is not built, and what it waits on.** `claim` (the booked shape — a
laser, CI capacity), `share` (Törbel's derived entitlement, which must be a
governance act because the community verifies your winter capacity rather than
taking your word), and `cede` (turn-swapping, ubiquitous in real irrigation).
None is needed by the rotation cases, and each wants a fixture behind it before
it is typed.

## Does the set actually span? An adequacy test

The claim this document makes is that governance is policy over a small
mechanical core. That claim is falsifiable, and this is the test: **take the
known technologies of political economy and try to express each as a composition
of the primitives.** Anything that requires new mechanism is evidence the set is
incomplete.

The point is not novelty. These techniques are old, studied, and mostly
well-understood; what has been missing is a substrate where adopting one is
configuration rather than a rebuild. A community should be able to layer
sortition onto what it already does the way one adds a dependency.

| Technology | Composition | Verdict |
|---|---|---|
| Consent, not consensus | `op:policy` + `policy:consent` + `op:position` | built |
| Majority, supermajority, unanimity | `op:policy` + `policy:supermajority` + `op:position` | built |
| Objection thresholds | `op:policy` + `policy:threshold` + `op:position` | built |
| Veto and minority protection | `op:policy` + `policy:consent` + `op:position` | built |
| Subsidiarity | `op:grant` + `op:scoped` + `op:policy` + `policy:subsidiarity` | built |
| Term limits, rotation of office | `op:grant` + `op:horizon` + `query:overdue` | built |
| Sunset clauses, trial periods | `op:horizon` + `query:overdue` | built |
| Recall, impeachment | `op:withdraw` | built |
| A name only its holder can write under | `op:key` | built |
| Appeal, escalation | `op:decided` + `op:policy` + `policy:graduated` | built |
| Entrenchment | `op:rank` + `op:policy` + `policy:entrenched` | built |
| Precedent, distinguishing, overruling | `op:assert` + `op:supersede` + `op:retract` + `op:accept` + `op:dismiss` | built |
| Undo, rescission | `op:revert` | built |
| Recording a gap | `op:question` | built |
| Deliberate non-decision | `op:silence` | built |
| Cohort ratification | `op:adopt` + `op:ratification` | built |
| Time-locked amendment, intervening election | `op:ratification` + `op:grant` + `op:position` | built |
| Self-amending amendment clause | `op:ratification` + `op:position` | built |
| Deliberative minipublics | `op:draw_commit` + `op:grant` + `op:horizon` + `op:question` | built |
| Sortition | `op:draw_commit` + `op:draw_secret` + `op:draw_reveal` | built |
| Graduated sanctions | `op:decided` + `op:policy` + `policy:graduated` | built |
| Rotating a shared resource | `op:allot` + `op:allocation` + `query:pool` | built |
| Delegation, liquid democracy | `op:position`, and nothing types the chain | carried |
| Quorum as a share of the eligible | `op:ratification` + `op:grant` + `op:position`: `majority` and `unanimous` count everyone who held the scope when it was proposed; `policy:supermajority` still counts only those who spoke | built |
| Choice among alternatives | no ballot over more than one proposal | absent |
| Per-actor budgets, quadratic voting | no quantity on a position | absent |
| Metered appropriation, booking a span | `op:allot` exists; nothing books part of a period | absent |
| Overlapping jurisdiction, polycentricity | scopes are a tree; `covers` is prefix containment | absent |
| Futarchy, staked prediction | positions carrying transferable stakes | out-of-scope |

**The verdicts are four words, and the distinction between the first two is
the one this table used to lose.** `built` means it composes from typed things
that exist and the fold computes it. `carried` means the format can *record*
it and nothing interprets it — real, and not the same claim. `absent` means it
needs mechanism there is none of. `out-of-scope` means refused on purpose.

An earlier version of this table marked delegation and quadratic voting as
spanning, on the grounds that a community could write them as annotations.
That conflated representational adequacy with executable adequacy, which is
exactly the equivocation a design document is for catching.

Three findings, and they changed the primitives rather than decorating them.

**Positions have two source kinds, and only one exists.** A `Bearing` runs from
a *commitment* to a proposal. A vote, an objection, a second, a delegation all
run from an *actor* to a proposal. Those are different relations, and today only
the first is modelled — which is why the entire voting family looked like it
needed new mechanism. Generalize `Bearing` into a position whose source is
either a commitment or an actor, keep `because` required on anything that pulls
against, and eight rows of that table become policy rather than features. This
is the highest-leverage change on the list and it is small.

**Graduated sanctions collide with the line we do not cross.** Ostrom's fifth
principle needs to know that this is the third occurrence, and counting
occurrences by person is precisely the surveillance file this document forbids.
The resolution is a real distinction rather than a compromise: **the ladder
counts prior decisions, not prior observations.** "The house asked Dana to stop
doing X" is an adjudication, attributed to whoever decided it, and belongs in
the record. "Dana ran the washing machine at 1am" is an observation about a
person and does not. A community that has never decided anything has no ladder
to climb, which is the correct behaviour.

Two refinements keep the ladder honest without crossing that line. **It is
keyed on the rule cited, not the words used**: a ladder that matched the
decision's free-text subject restarted every time somebody described the same
argument differently, so a ladder keyed on `cited` counts the decisions that
cited the same commitment the proposal is argued against, and falls back to the
subject text, saying so, when nothing is cited. **A repair closes an episode**:
with `repair` on, a decision that went *for* the thing — the house bought a
soaking tub — resets the count, so a problem the house solved does not meet its
next occurrence on the top rung. Both still read decisions and nothing else.
`--escalate` on `canon rulings set` turns both on; `--by-about` and
`--no-repair` write the older ladder.

**One generalization pays for five technologies.** Term limits, sunset clauses,
trial periods, revisit dates and rotation are all the same shape: an annotation
carrying a horizon, plus one query for what is overdue. That is the strongest
evidence in this document that Primitive 8 is a primitive and not a feature.

## The stopping rule

A substrate whose primitive count grows with its examples is not a substrate,
it is a catalogue. So the honest question is not *can this express X* — it is
**does the set stop growing**, and the record says it does, for one specific
reason worth writing down.

Fourteen institutions were built on one spine and added **zero** primitives.
Growth has never come from examples. It has come from two places: a missing
tier (appropriation, Primitive 10) and a single failure of the adequacy test
above (sortition, Primitive 9). One failure in eighteen technologies is what
convergence looks like.

**The danger is running the wrong generator.** There are two questions, and
only one of them terminates:

- *What does governance theory contain that this cannot represent?* — Hohfeld's
  incidents, Searle's constitutive rules, deontic conditionals, the social
  choice literature. This generator does not converge, because the theory is
  unbounded, and every item it produces looks principled.
- *Does adopting this technology require new mechanism, or is it policy over
  what already exists?* — the table above. This one converges, and it has.

The first is useful for finding blind spots and useless for deciding what to
build. Confusing them is how a small core becomes a large one while everybody
involved believes they are being disciplined.

**So: no new op without both of these.**

1. **Two institutions, in different domains, that need it.** One institution
   needing something is a feature of that institution. Two domains needing the
   same thing is evidence of a primitive. `allot` qualifies — a laser, a build
   queue and a canal; `slate` and a deontic `modality` do not, because no
   institution has asked.
2. **A written, failed attempt to compose it from what exists.** Not a claim
   that it cannot be composed — the attempt, in the commit message or here.
   Törbel's per-household entitlement looked like a new `share` op until the
   composition was tried: a grant already says *holds this scope*, so *holds
   four units of it* would be a widening of `grant`, the way `horizon` was a
   widening that paid for five technologies at once. That widening is not
   built: `Grant` carries no count, and nothing computes a household's
   entitlement.

`crates/canon-cli/tests/adequacy_bar.rs` enforces the census: every op in the
format is listed there with the primitive it serves and the composition it
was not reachable by, every op is named by at least one technology above, and
a new op fails the suite until somebody writes down why it exists. A table
that ran once and a table that runs on every commit are different objects,
and this document has already been wrong about which one it had.

## The motions people already make

The other reason to prefer a small core: **the primitives should name what
people already do, not ask them to do something new.** Communities already ask
questions, already decide, already object with reasons, already defer things,
already delegate, already withdraw, and already record some of it — in minutes,
a spreadsheet, a chat thread, a lease.

Every primitive here corresponds to a motion that exists organically:

- Asking → `Question`
- Deciding → `Assert`, `Supersede`, `Retract`
- Objecting, with a reason → a position pulling against
- Agreeing to disagree → `Accept`
- Handing something to someone → a scope grant
- Stepping back → a scoped withdrawal
- Changing your mind → `Supersede` with a rationale
- Undoing → `Revert`

Nothing on that list is a new behaviour. The library's contribution is that
these motions become *records with a shape*, so a policy can be written over
them — and so a community that wants sortition, or consent, or subsidiarity, can
adopt it without changing how anyone behaves day to day.

That is the whole design intent: the technologies of political economy are old
and mostly sound, and the barrier to adopting them has never been that nobody
understood them. It is that each one has meant building an institution around
it. If the records people already keep carry enough structure, adopting one
becomes a configuration change.

## What is policy, and therefore not ours

Stated explicitly so that adding any of these to the core is recognizable as a
mistake rather than as progress:

- How many bearings against constitutes a conflict.
- Whether silence is consent. (We ship an opinion — see below — we do not
  enforce one.)
- Who may perform which act, and over what scope.
- Which act kinds may be unattributed.
- What outcome grants what authority.
- Quorum, thresholds, revisit intervals, escalation ladders.
- Whether a class of proposal needs a human regardless of outcome.
- How an answer is phrased.

That last one needs untangling before anything else is built on it. Profiles
today conflate **voice** (how an answer reads) with **policy** (what the answer
is). Split them, or every future policy knob arrives welded to a rendering
concern.

## Defaults are governance

We intend to ship strong opinions, loosely held. The behavioral literature is
unkind to the second half: defaults are extraordinarily sticky, and most
adopters never change them. Whatever ships as default *is* the governance for
nearly everyone, and calling it loosely held describes our intentions rather
than the outcome.

The mitigation is recursive and cheap, because the machinery already exists:
**the default policy is itself commitments in the canon.** Not a config file
beside it. Then how a community governs is subject to `check`, to tension
detection, to `supersede` with a rationale, and to a visible diff against the
lineage it was forked from. A default you can run `canon why` against is
genuinely loosely held. One living in a TOML file is not.

The default policy we intend to ship is **consent, not consensus**: silence is
consent, and one reasoned objection blocks. Taken from sociocratic practice,
where an objection must be argued as harm to the group's aims rather than stated
as a preference — which is close to what `Bearing { pull: Against, because }`
already is. For a group prone to non-confrontation this is the right default:
the passive are not required to act, and one person with an actual reason can
still stop a thing.

## What this makes cheaper, and what it makes dearer

Cheaper:

- **Raising a concern without accusing anyone.** A `Question` records a gap in
  the canon, not a complaint about a person. "Is it okay to run the washing
  machine after midnight" is answerable without anyone having been wrong.
- **Finding out you are offside, in private, before proposing.** Most conflict
  avoided is conflict that never needed to happen.
- **Holding a contradiction knowingly.** `Accept` with a required rationale and
  a revisit date gives a third outcome that is neither winning nor losing, which
  changes the risk calculus of raising anything at all.
- **Changing your mind.** `Supersede` carries a rationale and leaves the old
  commitment visible as superseded rather than erased.

Dearer:

- **Acting without grounds.** `Unaddressed` is not an approval, and the doc
  comment says so. A proposal engineered to cause harm is, almost by
  construction, one no commitment supports — so it lands in the one outcome that
  cannot authorize anything.
- **Deciding quietly.** Adjudication is expected to be human-authored, and
  `unattended` surfaces what was not.
- **Re-litigating a settled thing.** The ledger remembers so that nobody has to
  re-fight, and changing a decision costs a rationale and leaves a trace.
- **Laundering a proposal through someone else's approval.** Near-identical
  proposals fold, which is what keeps the review burden survivable under volume
  — and the fold guards are what stop that from being weaponized.

## Voice must be cheaper than exit

Hirschman's claim is that members respond to decline through exit or voice, and
that available exit reduces investment in voice. A community with high turnover
has cheap exit, and it is tempting to read that as a reason to doubt whether
voice is the operative response at all.

That is the wrong conclusion, and it is not testable the way it sounds: you
cannot learn whether voice would work with better tools by measuring voice under
worse ones. **Voice has to be the response. Making it cheaper than exit is the
design target, and it is the only lever we hold.**

The two are not costly on the same axis, which is what makes the target
tractable. Exit is expensive in logistics — a new place, a deposit, a move — and
**cheap in exposure**: nobody confronts you, you simply go. Voice is nearly free
in logistics and **expensive in exposure**. So convenience is not the binding
constraint and optimizing it moves nothing. Every affordance that works here
reduces *exposure*:

- A `Question` records a gap rather than accusing a person.
- `check` runs privately, so you can discover you are offside before proposing
  and adjust without anyone knowing you considered it.
- Unattributed asking, with attributed adjudication.
- Unattributed seconds, so you learn you are not alone without going first.
  `canon second <question>` writes a `position` toward the question by
  `anonymous`; `canon open` shows the count. A second gates attention and never
  an outcome — a question is not a proposal, so no rule counts it — and only a
  person may write one, because weight from a process that can run a thousand
  times is not a second. The anonymity is thin: the line carries a time, and a
  ledger kept in git carries a commit.
- `Accept` as a real outcome, so raising something is not a bet you can only
  lose.

Three consequences follow that are not obvious from the primitives alone.

**Loyalty is manufacturable, and the ledger is the mechanism.** Hirschman's
third term is less sentiment than the expectation that voice will work. That
expectation is built from evidence, and the log already holds it: a member
should be able to see voice's track record — questions asked, which became
commitments, what changed. Not a vanity metric. It is what makes the next
person's decision to speak rational.

**Exit is silent by default, and the silence is the damage.** The person leaves
and the reason leaves with them. An offboarding that mints an unattributed
`Question` converts a departure into a governance signal, which is the cheapest
available salvage of an exit nobody prevented.

**Exit is gradual before it is total.** People withdraw from the common table,
stop hosting, stop coming to meetings. Those are exits from *scopes*, and once
boundaries (Primitive 6) exist, scoped withdrawal becomes a recordable move
rather than an invisible one — which surfaces the pre-exit signal without
demanding a confrontation from someone already disengaging.

The limit is real and worth stating: we work only on voice's side. Lowering
exit's cost is not ours to do, and raising it — making a community harder to
leave — is not governance. It is a trap, and it produces the compliance that
looks like consent, which is the failure this whole document is written against.

## The line we do not cross

**No person-attributed observations in the canon, ever.** Acts record who
*decided*. The content must never record what a named member *did*. The moment
the log holds "Dana ran the washing machine at 1am" this has become a
surveillance file, and the first time a `why` output appears in an argument as a
gotcha, people stop asking questions and every property above inverts.

Incidents inform which commitments get minted. They are not stored as evidence
against anyone.

## The tensions, and the floor under each

A tool cannot determine how it is used. It can make one direction cheaper than
the other, and it can refuse to supply the thing an abuse would need. That is
the whole of what follows: for each unresolved tension, what the tool cannot do,
and the floor it holds anyway.

None of these are closed. A design that claims to have solved the problems
political theory has argued over for a century is not loosely held.

### Legibility versus métis

Scott's case is that formalizing local practice destroys the tacit, adaptive
knowledge that made it work. High modernism's failure needed three ingredients:
a totalizing map, authority to impose it, and contempt for local knowledge as
unscientific. Michael Polanyi's tacit knowing and Hayek's dispersed local
knowledge describe the same substrate from other directions — and Hayek's point
is the useful one here, that a mechanism can *coordinate* on local knowledge
without *extracting* it.

**What the tool cannot do.** It cannot stop a community from trying to write
everything down, and it cannot supply the judgment that unwritten practice
carries.

**The floor.**

*It does not aim at total coverage.* `Unaddressed` is a healthy state with a
floor rather than a defect with a target, and nothing here should optimize canon
size, coverage, or the number of resolved tensions. A canon that answers
everything has replaced judgment with lookup.

*Standards are first-class, not failed rules.* Kaplow's distinction is the
useful frame: rules are specified in advance and cheap to apply but fit badly;
standards are specified at the point of application and fit well but cost when
applied. Métis lives in standards — "guests are your responsibility", "leave it
better than you found it" — and their underspecification is the point. The
resolvers must never pressure a commitment toward being sharpened into a
measurable rule. A system that quantifies will drift toward the quantifiable
unless told not to.

*Deliberate silence is recordable.* A community can assert that it has decided
**not** to write a rule about something. That converts silence-by-neglect into
silence-by-choice, and it protects the unwritten from being read as a gap
awaiting closure. Costs nothing under Primitive 3, and it is the most direct
thing this document can do for métis.

*The canon is never the sole input.* The authority ladder can return "ask a
person" as an outcome, which keeps human judgment inside the loop by design
rather than by omission.

**What remains human.** Whether the community has the restraint to leave things
unwritten. No mechanism supplies that.

### Minimal structure versus hidden power

Freeman's argument is that groups refusing explicit structure do not become
unstructured — they develop informal, unaccountable elites, and the absence of
written rules protects incumbents. Michels' iron law is the pessimistic baseline:
organizations tend toward oligarchy regardless of intent.

The mechanism of informal power is worth stating precisely, because it is what
determines whether a tool can touch it at all: **informal power runs on private
knowledge of the rules and the process.** Who decides. What was decided before.
What is pending. Why things are done this way. An informal gatekeeper is someone
who knows the process and can dispense that knowledge selectively. Freeman's own
prescriptions — rotation, delegation by explicit procedure, distribution of
authority, and *diffusion of information* — attack exactly that.

**What the tool cannot do.** Power will operate outside any record. Friendships,
side conversations, and who was in the kitchen at the time are not addressable
by software and never will be.

**The floor.**

*Everything that governs is in the ledger and readable by the governed* —
including the policy itself. You cannot be the gatekeeper of "how things work
here" when how things work is queryable.

*"Who decides this?" must be answerable without asking a person.* If finding out
who has authority requires knowing whom to ask, that person is the informal
elite. This is derivable from Primitives 6 and 7 but is called out because it
must exist as a surface, not merely be implied.

*Decisions made by nobody are surfaced.* `unattended` is the drift detector, and
drift is informal power's favourite instrument — the decision that simply
happened, which no one can be asked to justify because no one made it.

*Authority expires.* Scope grants carry horizons, so rotation is the default
shape rather than a reform someone has to propose against an incumbent.

**What remains human.** Whether anyone looks. A readable record that nobody
reads protects no one, and the literature offers no mechanism for curiosity.

### Monitors accountable to whom

Ostrom's fourth principle requires monitors drawn from, or accountable to, the
people governed. An agent fleet paid by hosting fees and judged on task
completion is neither. This is the ordinary principal-agent problem with the
usual asymmetry: the agent has better information and different incentives.

**What the tool cannot do.** It cannot align an agent's incentives with a
community's interests, and it cannot make a community capable of evaluating work
it does not understand.

**The floor.**

*Discretion is bounded structurally, not by instruction.* An agent cannot act on
`Unaddressed`, so its authority is a function of the canon's coverage rather
than of its own confidence. This is the single most important line, because it
is the one an eager agent cannot argue its way past.

*Agents may draft, ask and cite; they may not adjudicate.* Today this is
reported after the fact. It should be gateable: policy must be able to require a
human act for a class of decision, and the shipped default should require one
for adjudication.

*The monitor's record is auditable by the governed.* Every agent action is
attributable and replayable, and an agent cannot quietly rewrite what it did.
That is Ostrom's answer — appropriators monitoring the monitor — and the ledger
already provides it.

*The agent's job is itself a scope grant with a horizon.* This closes the loop
neatly: an agent fleet's authority is granted, scoped, expiring, and renewed by
humans, and its case for renewal is the auditable record of what it decided,
cited and refused. "Keeping the job" stops being a motivation the agent holds
privately and becomes a decision the community makes on evidence.

**What remains human.** Someone has to actually review the record before
renewing. The tool can make the evidence cheap to obtain; it cannot make anyone
weigh it.

### Enforcement

Half decided. The adequacy test showed a graduated ladder is modellable
without a surveillance file, since it counts prior *decisions* rather than prior
*observations*. On *acting*, the library still only advises: `check` returns an
authority and nothing stops a person from ignoring it. On *legislating* and on *ruling*, it
now enforces, because Ostrom's third principle is unstateable otherwise: a rule
is a proposal until the people who live under it ratify it (see Ratification,
under Primitive 7); a governance act by somebody without standing is recorded
and not applied; and so is a ruling on the record — an accept, a dismiss, a
decision — by somebody without standing over what it touches. A retraction of
somebody else's rule by somebody without standing is a proposal, like their
add would be, and takes effect when a person who could have retracted it
approves. A member may speak anywhere. It decides only where it was
given a say. Ostrom found that both zero enforcement and harsh
first-strike enforcement fail; the middle chosen here is that the *record*
enforces who may change the rules, and people enforce the rules.

## What we are borrowing, and from whom

Not a bibliography. Each of these changed something above.

- **Elinor Ostrom**, *Governing the Commons* (1990). The eight design principles
  for enduring common-pool-resource institutions. Promoted boundaries to
  Primitive 6, made authority graduated in Primitive 7, and supplied two of the
  open tensions.
- **Albert Hirschman**, *Exit, Voice, and Loyalty* (1970). The design target:
  voice cheaper than exit, on the exposure axis rather than the convenience one.
  Loyalty as the expectation that voice will work, and therefore as something a
  visible track record can build.
- **Jo Freeman**, "The Tyranny of Structurelessness" (1972). Why "minimal" is
  not automatically good, and why rotation matters.
- **Timur Kuran**, *Private Truths, Public Lies* (1995). Preference
  falsification: why people do not know whether they are alone, and why
  revealing the distribution must gate attention rather than outcome — a
  cascade is not deliberation.
- **James C. Scott**, *Seeing Like a State* (1998). Legibility versus métis; the
  floor under the unaddressed rate, and the reason coverage is never a goal.
- **Michael Polanyi** on tacit knowing, and **Hayek**, "The Use of Knowledge in
  Society" (1945). The same substrate from two directions, and Hayek's useful
  half: a mechanism can coordinate on local knowledge without extracting it.
- **Louis Kaplow**, "Rules versus Standards" (1992). Why an underspecified
  commitment is a standard rather than a failed rule, and why the resolvers must
  not sharpen one into the other.
- **Robert Michels**, the iron law of oligarchy (1911). The pessimistic baseline
  under Freeman: drift toward oligarchy is the default, so rotation has to be
  the default shape rather than a reform proposed against an incumbent.
- **Buchanan and Tullock**, *The Calculus of Consent* (1962). Why one policy per
  canon is the wrong shape, and hence proposal attributes.
- **Chantal Mouffe**, agonistic pluralism. Why `Accept` is a first-class outcome
  rather than a failure to decide.
- **Sociocracy** (Endenburg and successors). Consent rather than consensus, and
  the reasoned objection as the unit of dissent.
- **Jon Elster**, on the civilizing force of hypocrisy. Why `because` is
  required.
- **The common law.** The closest structural relative: cases become holdings,
  holdings become precedent, precedent is distinguished on material facts. Two
  borrowings outstanding — `ratio decidendi` versus `obiter dicta`, so that not
  every word of a recorded decision binds equally; and the recognition that
  `subject.rs` is performing *distinguishing*, which is the same operation
  lawyers have done for centuries and not merely an analogy to it.
- **David Hume**, "Of the Original Contract" (1748). Staying is not consenting
  when leaving is costly — which is why a cohort that inherited a canon it never
  agreed to should get an explicit moment to adopt or contest it.

## Where to start

Two changes, in order, both small.

Generalize `Bearing` so a position may be sourced from an actor as well as from
a commitment. Eight rows of the adequacy table turn from mechanism into policy
the moment this lands.

Then extract the outcome computation out of `standing.rs` into a named policy
with today's behaviour as `Default`. That unlocks Primitives 6 and 7, and with
them everything in the table except the fair draw.

The fair draw wants its own design pass. Do not ship a lottery before it is
auditable.
