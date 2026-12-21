# Changelog

What changed in each release of canon, newest first. A change you would notice
lands here in the commit that makes it, under Unreleased. Cutting a release
renames that heading to the version, and its section becomes the release notes
([Releasing](./docs/CONTRIBUTING.md#releasing)).

## Unreleased

### Before you upgrade

- The optional institution reader (`interpret` and `--arrangements`)
  now refuses a proposal its author first placed in two different rooms
  at the same instant. Previously record order could let one room decide
  it. Neither placement takes effect. A later move is still a separate
  request. The source record, the fixed-basis reader and the native
  reading are unchanged.

- Who holds a room is decided by the room that made it. A grant of a room
  inside another, a withdrawal of someone else from it, and an undo of
  either now take the room above: holding `house.disputes` no longer lets
  you give it to someone or take it from them, and holding `house` does.
  Before, the room decided for itself, so a room that decided by one
  member's word could be handed on, or a co-holder removed, by that word.
  This holds in canon's own reading (`canon` and canon-core's fold, by
  standing over the room above) and in the optional institution reader (by
  the room above's procedure and members). A top room was made by its
  founding and still decides who holds it by its own procedure, and a
  person's own room is still theirs alone. `canon approve` on a request for
  a seat asks, and names, whoever holds the room above. Every record we
  could check reads as before; two grants in one record that took before
  anyone held anything now name the room above in their "applied while
  open" note.
- The optional institution reader (`canon-institution`, `interpret` and
  `--arrangements`) lets a group take back a role it gave, by the room's own
  procedure. A change that would end someone's standing, such as a
  withdrawal of their grant or an undo of it, is decided in each room it
  touches by the people who would hold that room without that standing.
  Before, the holder alone was a narrow room's electorate: a majority's
  withdrawal of Kim's `house.operator` waited for Kim's own yes, and only
  her step-down or its horizon ended it. Now the house's majority carries
  it, Kim's no counting as one member's. Stepping down yourself is still
  yours alone. Someone's standing in their own room (a scope named for
  them, `human:kim`) is never taken by anyone else: that request is refused
  as unsupported, as is one touching a room nobody but those it removes
  holds. A record with no withdrawal or undo of someone else's grant reads
  as before; every record we could check reads as before. canon's own
  reading (`canon` and canon-core's fold) is unchanged.
- A person who takes more than one position on a proposal now counts once,
  by their latest word while the proposal is still open. A second no is not
  a second objection; a no takes back their earlier yes, and the proposer's
  own write stops counting as their approval once they say no; a yes takes
  back their earlier no. Before, every no counted, and a yes still counted
  after the same person said no, so a threshold or share could be met or
  blocked by one person's changes of mind. First word wins as before: once a
  proposal is carried or refused, nobody's later word moves it. A record in
  which nobody said no twice, changed their position or objected to their
  own proposal reads as before; every record we could check reads as
  before.

- A position dated before the proposal it is about was written no longer
  counts toward it, as a yes or as a no, in every count of it: the fold,
  `ratify_under` and the institution reader alike. Before, a yes or a no
  whose date preceded the proposal (a clock running behind, or a backdated
  entry) counted as if said after it. A record with such a position reads
  differently; none of the records we could check has one.
- Reverting a position no longer undoes a decision it helped settle, in
  canon's own reading (`canon` and canon-core's fold) as in the institution
  reader: both now read it by one rule. Under a joint rule, Dana's yes, then
  Sam's, then Dana's undo of her yes used to send the rule back to proposed,
  as if she had never said yes; now it stays a rule from Sam's yes, as after
  a later no from her. A reverted position still counts toward nothing that
  was pending when it was reverted. Taking back a settled rule is a
  retraction or replacement under the room's procedure, not one member's
  undo. A record in which nobody reverts a position reads as before; no
  record we could check reverts one.
- The institution reader admits a person's reversal of their own position
  on a proposal without asking anyone, as canon's fold does, and the
  position then counts toward nothing still pending. Before, the reversal
  was refused as changing something the profile could not classify, and the
  yes went on counting: a proposal could pass on a yes its author had taken
  back. A decision the yes helped settle before it was taken back stands, as
  it does after a later no. A reversal of somebody else's position is still
  refused. No record we could check reverts a position.
- The optional institution reader (`canon-institution`, `interpret` and
  `--arrangements`) no longer stops at a request it cannot place. A proposal
  in no room anyone holds, one placed in two rooms as it was written, or one
  changing something the profile cannot classify is now that request's
  refusal: its admission reads `refused` with an `unsupported` reason, a
  proposal among them is listed in `pending` as refused, and every other
  decision in the record is read as before. Before, the whole reading ended
  with exit 2. One person able to append a line could stop a group's reading
  that way; now they can only have their own request refused. A record that
  used to exit 2 for this reason now reads; nothing that read before reads
  differently.
- A starting agreement may state an effect for after its boundary: a fact the
  group decides outside the record, such as who joined or left. The reader
  applies it at its `effective_at`, asking nobody's assent, and the
  `effective_at` cannot precede the act it names. A manifest that names no
  later effect reads as before.
- The institution reader takes a proposal's placement in a room (`scoped`)
  from its author written after the proposal, not only in the same second,
  as long as nobody has yet spoken to the proposal (a position on it, or a
  supersession, retraction or reversal naming it, dated no later than the
  placement). The proposal is read from its placement on. A carrier that
  dates each entry after the newest it holds always writes the placement a
  second or more later, since the placement names the proposal's id, and
  each such proposal was refused as placed in no room. A record with such a
  placement now reads that proposal as placed in its room; a placement after
  someone spoke to the proposal, or by anyone but its author, is a request of
  its own, as before.
- A proposal placed after it was written is put to its room when placed, not
  when written: the room's procedure, who holds the room, and the start of a
  consent wait are all read at the placement. Before, a proposal written
  while a club was two and placed after it grew to four was counted against
  the two, and a one-day wait counted from the writing could end the moment
  the proposal was placed. Only the author's first placement places it, and
  only once its time has come: a later one into the same room changes
  nothing, a later move to another room is a request of its own, judged as
  any other, and a placement dated after the reading is not read. Before, a
  repeated placement moved the proposal's reading to the newest one, even one
  dated in the future, so a decided rule could read as undecided and its
  effective time could move. A record whose proposals were each placed once,
  in the second they were written, reads as before.

### Added

- `Log::sound(acts)`: whether acts are each as canon writes them, one content
  and signature per id: no newer than this build, a v3 or v4 body (a key, a
  signature, refs, a knob) saying so, an id that derives from its body, and
  never two contents or signatures under one id. A reader checks it before
  counting a record, since `Log::from_acts` keeps one act per id. Plain v1
  lines, as canon wrote them before v2, are sound.
- canon-core reads its count from outside: `Canon::counted` gives each
  person's counted word on a proposal as the tally reads it at a moment (a
  second vote's round included), and `Canon::ratify_if` gives the verdict
  were some words said at a moment, writing nothing. `group::read` asks
  these rather than keeping a count of its own.
- `canon_institution::group::read`: one read of one verified group alternative
  at a stated time, returning typed decisions with the evidence that explains
  them (filings per target, surviving answers, waiting and refusal evidence,
  room changes and procedures, exclusions, rechecks). It issues no permission.
  A filing ended while it waited, by its author's withdrawal or by a removal
  its room agreed, reads as withdrawn, and its wait's end is no recheck.
- canon-institution's public surface is under contract, as canon-core's is:
  `contract/institution-api.txt` holds every public item, and `cargo test`
  fails when the code and the file part.
- `Institution::next` (a public field of the result `interpret` returns): the
  earliest moment after the reading's time that a consent wait of a pending
  proposal ends, when the same record can read differently with nothing new
  written. A cache of a reading knows when to read again. The JSON view is
  unchanged.
- `canon_institution::adopted(acts, stated, scope, at)`: the institution a
  group adopted for a room, read at a moment. A group whose carrier keeps who
  belongs (`stated`, each fact applied at its time) adopts the reader for
  `scope` when its older reading (canon's fold) first ratifies a procedure for
  `scope`; that ratification and the stated facts are the starting agreement,
  and the result is `Adopted::Read(arrangements, institution)`. Before then it
  is `Adopted::Not { next }`, `next` the earliest later moment the same record
  can say otherwise (an act dated ahead, or the end of a consent wait on the
  adoption), so a cache of "not adopted" knows when to look again. The fold
  is never shown a reversal or supersession of a procedure for `scope`: one
  member cannot take the group back out of the reader by the older reading;
  any later change to the room is the institution reader's to decide. This is
  what a library like eudoxia had stitched together itself.
- `Canon::second_vote_opens(gap, scope, first)`: when the counted (second)
  vote of a `twice` rule opens for a proposal in `scope` whose first vote
  carried at `first`: the named number of days after it, or the first grant
  to a person who did not hold `scope` then (`None` while nobody new is
  granted it). It is the moment `ratify_under` counts the second vote from,
  so a reader that shows when a second vote opened no longer keeps its own
  copy of the rule.

### Changed

- The institution reader (`interpret`) reads a long record faster, with the
  same answers. A proposal still waiting is judged again only when something
  that bears on it is admitted (a position about it, a change of who holds a
  room, a reversal, retraction or supersession), not after every vote on
  anything; its evidence is not read twice from the same record; and a
  mechanical view no longer copies every act it reads. A club of three
  reading 200 proposals with two votes each went from 0.85 s to 0.34 s, and
  with a quarter of them left waiting from 28.9 s to 0.33 s (release build,
  `timing_of_one_reading_by_rules_and_votes`, fastest of three). Each new
  proposal still costs two whole views of the record, so the time still
  grows with the square of its length.

## 0.8.0 — 2026-12-14

### Before you upgrade

- `--allow-remote` on `canon conflicts` is refused: the flag guarded the endpoint
  `conflicts` no longer calls. Drop it from scripts.
- A `draft` run file records `tension_pairs` (pairs the judge was asked) and
  `tension_unjudged` (pairs it gave no answer for, or why it was not asked)
  in place of `tension_passes`, `tension_passes_unread` and
  `tension_schedule`. An older run file still reads; those fields are
  ignored, and its recorded tensions are as they were.

### Added

- A judge: `canon config set judge "<command>"` (or `CANON_JUDGE`) names a
  program canon asks how a rule relates to the rules near it. After `add` and
  `amend` write a rule, canon picks the 5 live or proposed rules nearest it
  in its area and the areas above, by shared words, asks the judge about
  them all at once, and prints each rule it says the new one changes,
  conflicts with or repeats, with `canon amend`, `canon accept` and `canon
  dismiss` to settle it. A pair already accepted or dismissed is not asked
  again. With no judge set, canon says it did not check, never that nothing
  conflicts. A judge that fails, times out or gives no usable answer leaves
  its pairs could-not-judge, and the rule is written all the same.
  `contrib/judge-decision` is a judge for any decision model on llama.cpp's
  `/v1/systemone`.

- Meaning, as well as words: `canon config set embed "<command>"` (or
  `CANON_EMBED`) names a program that turns each rule into a vector. A
  sweep's or a new rule's shortlist is then the rules nearest it by shared
  words and the rules nearest it in meaning, so two rules that say the same
  thing in different words still meet the judge. With no embed command, or
  one that leaves a rule without a vector, the shortlist is by words alone
  and canon says "meaning not used" and why. `contrib/embed-openai` embeds
  through any OpenAI-compatible `/v1/embeddings` server.

- A rule ranked `principle` (`canon rank <id> principle`) is judged against
  every rule, whatever words it shares and whatever its area: at `add`,
  `amend`, `conflicts` and a draft's sweep, every new rule meets every
  principle.

- `canon close <area> -m "<why>"` ends an area's work in one command. It
  writes a `silence` about `area <name>` and one `repeal` for every rule and
  proposal still live in the area or below it, each naming that silence, so
  a proposal there can no longer pass by waiting. It is all or nothing: if
  any of those repeals would only become a proposal, because the rule is
  not yours and you are not in charge of its area, nothing is written and
  canon says who can close it. While the area is closed, `add`, `amend` and
  `area` refuse it and say who closed it, why, and how to go on. `canon
  undo <close-id>` reopens the area in one act. `canon why` on a rule a
  close took away names the close, when, who and the reason. A rule that
  reaches a closed area later, through a merge, is flagged under `canon
  list`, and running the close again takes just those rules. Every act it
  writes is one canon 0.7.0 already reads; no record reads differently.

### Changed

- `canon conflicts` asks the judge instead of the endpoint: each live rule
  against the rules nearest it, each pair once, all in one run of the judge.
  It needs a judge set, and exits 3 when there is none or any pair could not
  be judged. `--json` lists each flag as `a`, `b`, `relation` and `p`. A flag
  is shown at p 0.75 or above. A sweep pairs each rule with its 10 nearest.
- A judge may take as long as it needs while it keeps answering: canon
  counts `n of m pairs judged` as lines arrive, and stops a judge only after
  10 minutes with no line, keeping what it already said.
- `canon draft --dry-run` asks the judge for its tensions too, each kept rule
  against its nearest, in one run of the judge, and so does the check after
  a `draft` review. With no judge set, a dry run says its tensions were not
  checked. The batched model comparison is gone. The fixture runs'
  tensions were re-recorded with a recorded judge (`fixtures/judge/draft/`).
  Every other stage is as recorded.

## 0.7.0 — 2026-11-10

### Before you upgrade

- A Rust caller of `canon-core` that asks whose turn it is, who a draw
  seats, what is past its date, or how a canon has moved from its seed now
  takes those from the new crate `canon-readers`. `Canon::pool_at`,
  `Canon::draw`, `Canon::overdue` and `Canon::unreadable_dates` are the
  traits `Pools`, `Draws` and `Reviews` there (`use canon_readers::{Draws,
  Pools, Reviews};` and the calls are unchanged), and `Schedule`, `Award`,
  `PoolError`, `Drawn`, `DrawError`, `Due`, `Overdue` and the whole `lineage`
  module (`Snapshot`, `Divergence`, `Fate`, `Inherited`, `generation_of`)
  moved with them. They are no longer part of `contract/api.txt`: nothing in
  the fold or in any ratification rule reads them, and they cannot change
  what is in force. The types a record embeds (`Allotment`, `Allocation`,
  `Order`, `Horizon`, the draw's `Committed`, `Sealed` and `Opened`) stay in
  `canon-core`. No command, flag, output or record reads differently.
- `canon why <question>` says more about a question written before this
  release. One that was withdrawn now shows who withdrew it and the reason
  they gave, under the `withdrawn <date>` line it always showed. When two
  withdrawals fit and the record does not say which is in force, both are
  shown and neither is named. The record's own status is unchanged, and
  `--json` keeps `record` as it was and adds `question_view`.
- `canon open` lists a closed question again when something was said about
  it after it closed, marked as needing attention. Its count line reads
  `0 open, 1 more shown` in that case. `--json` rows keep every field they
  had and add `question_view`.
- A question answered by `canon amend` is still answered by that rule. No old
  record is read as a reply.
- A `rank` act now counts only when its writer is in charge of the rule's
  area, or the area was open when it was written. Before, anyone who could
  append could re-rank a protected rule and take away its entrenchment. A
  record where somebody without that standing ranked a rule reads
  differently: that rank is ignored and listed as not applied. `canon rank`
  says so instead of printing the new rank. No fixture in this repository
  changes.
- A record holding two different acts under one id keeps one of them, the
  earliest and then the least by its bytes, on every machine. Before, which
  survived could depend on the order the lines were read, and two dated
  differently were both kept. Ids are content-addressed, so this only
  touches a forged or damaged record.

### Added

- `canon respond <question> "<what you know>"` keeps a reply beside a
  question. It makes no rule and closes nothing. `--attribution`, `--source`,
  `--remaining` and `--corrects` are optional. `canon why`, `canon open`, the
  page and the MCP tools show replies the same way. The page can ask a
  question, reply to one and close one.
- `canon open --all` also lists questions that were answered or closed.
- A reply is written as a `question_response` annotation
  ([SPEC](./docs/SPEC.md#question_response-a-reply-to-a-question-read-by-the-tool-and-not-by-the-fold)).
  An older canon carries it, reports it as not interpreted and makes no rule
  from it.

### Fixed

- A ratification rule written as a `twice` of a `twice` no longer stops the
  reader. `canon ratification set` never wrote one, but a hand-written line
  could, and the first proposal judged under it panicked. The proposal is now
  refused with the reason "its rule asks twice over twice, which canon does
  not read". No record that could be read before reads differently.
- `--step`, `--count`, `--max-chunks` and `--objections` take a negative
  number as their value, spaced or with `=`. `canon allocation set rotation
  --step -1` was refused as an unknown flag `-1`; it now writes the rule. A
  count that cannot be negative is refused by its own verb ("--count takes a
  number above zero") where it used to be refused as a flag. No other flag
  reads a leading `-` as a value.
- The cookbook's rotation recipe says which sign of `--step` moves a holder
  along the list when holders outnumber units, and that the eleven-boat
  example is an illustration. STUDY.md and the fixture provenance say Maple
  House is a fictional benchmark corpus. No fixture, score or record changed.

## 0.6.1 — 2026-11-09

### In the browser

- Approve and Object now sit directly under a rule's words on the home page,
  and on a waiting rule's history page, which could only be read before.
  "Identify yourself" moves below the queue.
- Taking a rule away says, before and after you press the button, that it needs
  nobody's approval if you wrote the rule or are in charge of its area.
- A silence says it is your own note: it does not approve, object to or cancel
  a proposal.
- Propose takes an optional reason, read back as a note on the rule, and says
  that a blank room falls under the whole canon's procedure. "No source passage
  was recorded" is gone.

[GETTING_STARTED](./docs/GETTING_STARTED.md) adds a table of what `unanimous`
does not cover: who can repeal, undo, change an area and put someone in charge.
Records, the command line and `--json` are unchanged.

## 0.6.0 — 2026-11-02

### Before you upgrade

- canon-core adds the opt-in `Effect` / read-only `Projection` API. It applies
  caller-selected mechanical effects and does not certify institutional assent.
  Existing `Log::derive` and `derive_at` behavior and record outcomes are
  unchanged. The optional canon-institution library retains fixed-basis v1 and
  adds explicit-arrangements temporal v2; pending proposals are separate from
  applied mechanical facts in the v2 result. No record is automatically migrated
  and no production CLI default switches interpretation.

- Text output now uses plain words: a rule, an area, who is in charge,
  how rules pass here and how actions are judged here, where it said
  commitment, scope, holds and standing. A script that reads canon's text
  should read `--json`, which is unchanged, keys and values alike, except
  that a decision's `because` and `detail` say "in charge of" where they
  said "holds".
- Every old verb and flag still works and prints the same stdout as its
  new name: `supersede`, `retract`, `grant`, `policy`, `horizon`,
  `tensions`, the `scope` verb, `--scope`, `--horizon`, `--entrench`,
  `--graduated`, `--policy` and `--ratification`.
- The note naming the new spelling prints on stderr only when stderr is a
  terminal, so agents, hooks and the Slack bot never see it.
- `canon withdraw <you> <area>` says what stepping back costs, and on a
  terminal asks first; `--yes` skips the question. Off a terminal it runs
  as before. Given a rule's id, it refuses and names `canon repeal <id>`.
- `canon log` writes a position as `approves` or `objects to`, where it
  wrote `toward` or `against`; `--json` is unchanged.
- `canon ratification show` lists what is in use first, then the rules it
  replaced or refused.
- A `give` from someone not in charge is a request: its refusal names who
  is in charge and the line they run, `list` and `who` show each open one
  as `<who> asks to be put in charge of <area> — canon approve <id>` in
  place of the count, and `canon approve <id>` by someone in charge grants
  it under their name. A refused change of any other kind is still counted
  as before. `who` with one person in charge adds init's "give the others a
  say" line.

### Removed

- `canon rebase --onto <url>@<gen>` is `canon adopt <url>@<gen> --rebase
  --dry-run`: the same reading, printed, nothing written. The move and its
  preview now read one divergence the same way.
- `canon leave <scope> -m "<question>"` is `canon withdraw <you> <scope>
  --ask "<question>"`.
- `draft` no longer takes `--samples`, `--refold`, `--k` or `--live-from`.
  They measured extraction (several readings of each passage, folded by
  agreement) and cut a recording at a stage to re-run only the stages after
  it; neither served drafting a canon. `canon draft --replay <run.json>`
  still replays a whole recorded run, and a run that was killed or failed
  after extraction is finished with `--continue <run.json>`. Run files
  written with `samples` still read. `scripts/converge-sweep.sh` is gone
  with them, and so is `draft --out`, which only `--refold` read.

### Changes

- `canon ui` now opens setup when no record is found. Choose a profile and
  deliberately create the record in the browser, using the same founding
  procedure and seat as `canon init`. Setup never rewrites an existing record
  or publishes a partially founded ledger. You can identify and make signed
  decisions after browser-first setup.
- Browser history opens grants, procedures, silences and other recorded acts;
  pending policy changes appear in the shared review queue. Task pages show
  record and actor context, navigation, and accurately labeled source excerpts.
  Failed forms retain their input, and partial writes or unreadable outcomes
  no longer claim that nothing was written or that a change took effect.
- A bare `canon` inside a canon is a short page for whoever runs it: how
  many rules are in force and which areas you are in charge of, what is
  waiting for your yes or no (`review`'s own list), what is past its review
  date, open questions, and writes waiting for a person, each ending with
  the command that shows it, and exits 0. Outside a canon it is still the
  short help and exit 2, with a line on `canon init`.
- Seven verbs and six flags have plain names: `supersede` is `amend`,
  `retract` is `repeal`, `grant` is `give`, `policy` is `rulings`,
  `horizon` is `revisit`, `tensions` is `conflicts`, the `scope` verb is
  `area`, and `--scope` is `--area` on every verb that takes it. `give
  --horizon` is `--until`; on `rulings` and `replay`, `--entrench` is
  `--constitutional` and `--graduated` is `--escalate`; on `replay`,
  `--policy` is `--rulings` and `--ratification` is `--passes`. The old
  names still work and print the same stdout; on a terminal each says once
  on stderr what to type instead, and help lists only the new ones. The
  record, its op and field names, JSON keys and MCP tool names do not
  change.
- What canon prints is in plain words: a rule, an area, who is in charge,
  how rules pass here (the ratification rule) and how actions are judged
  here (the policy), in `canon help all`, `init`, `who`, `give`,
  `withdraw`, `ratification show`, `rulings show`, `why`, `list` and MCP
  text. `ratification show` and `rulings show` end with the command that
  changes them, and `give` with the one that takes it back. A rule's
  spelling (`standing`, `consent:7d`) is shown as you would type it.
  `ratification set --governs rules` is the plain spelling of
  `--governs commitments`, which still works, and `canon help areas` is
  the topic `canon help scopes` was. JSON output is unchanged.
- `canon help <word>` says what any word canon uses means, in one line:
  every verb, the plain words it prints (`canon help in charge`), the ways
  rules can pass (`canon help consent:14d`), and the record's own names
  met in `canon log` or JSON (`canon help supersede`). Each verb's help
  ends with its line too. The words live in `crates/canon-cli/glossary.txt`.
- `canon log` opens with two lines saying how the record's own names map
  onto the plain ones (supersede is amend, retract is repeal, grant is
  give, scoped is area, policy is rulings). `canon log --json` is
  unchanged.
- `canon adopt <url>` no longer leaves its clone of the lineage where
  `git add .canon` commits it. `canon init` lists `lineages/` in
  `.canon/.gitignore`, and the cache writes a `.gitignore` of its own the
  next time `adopt`, `upgrade` or `rebase` fetches, so a canon founded
  before this is covered without its `.gitignore` being edited. A clone
  already committed stays in git until you `git rm -r --cached
  .canon/lineages`.
- `canon rebase --onto <url>@<gen>` decides in code every change the new base settles
  word for word before it asks a model: a retraction of a rule the base
  holds verbatim carries onto it, one the base withdrew too is already
  there, and an added rule the base already says is already there. Only
  the rest is sent, and a canon whose changes all settle needs no endpoint.
  The proposal no longer cites an unrelated rule as the one an added rule
  lands "onto": the rules and the changes in the model's prompt are
  numbered apart, so a reply naming a change's own number is not read as a
  rule.
  A rule you replaced whose original the new base withdrew (including one
  it excepted on adoption) carries as your own rule there, decided in code,
  with the `canon add` that puts it on the new base.
- A canon forked with `canon share | canon adopt --paste` can take its
  upstream's later generations: pipe a newer `canon share` block of the same
  lineage into `canon upgrade --paste`. It applies the block as `upgrade
  <gen>` applies a fetched generation, and refuses a block from another
  lineage without writing anything. `adopt --paste` now says so on its
  success line. A block carries no history, so a rule upstream reworded
  arrives as a new rule and the withdrawal of the old one.
- `canon adopt <url>@<gen> --rebase` (or `--paste --rebase`) moves a canon
  that already descends from one lineage onto another, keeping its own
  record: its additions, retractions, positions and history stay as they
  are, and `diff --upstream` and `upgrade` then read against the new base.
  It writes one `adopt` act, asserts the base's rules this canon has no
  counterpart of, and retracts inherited rules the base does not hold that
  this canon never changed, as `upgrade` does; it refuses, writing nothing,
  wherever `canon rebase --onto <url>@<gen>` would mark a conflict, so it needs an
  endpoint when a change is not settled word for word. The pairing of the
  base's rules with the ones this canon holds is kept beside the seed, in
  `.canon/upstream/carried.json`; commit it with the rest.
  When the person judges a reported conflict does not hold, `--carry <id>
  -m "<why>"` (repeatable, by the local id the refusal prints) moves the
  canon anyway and records the ruling as an `accept` of the pair they
  author, so `diff --upstream` shows the base rule as carried knowingly.
  Refusal stays the default, and a carry needs its reason.

## 0.5.0 — 2026-10-17

### Before you upgrade

- A canon that adopts `share` at any bar other than more than half or all
  of them needs this release to read it. 0.4.0 refuses the `ratification`
  line and names the rule (`unknown variant \`share\``) rather than fold
  under the wrong one. `share:>1/2` is written as `majority` and
  `share:100%` as `unanimous`, so those two still read in 0.4.0.
- Under `majority`, a refusal no longer names one person. 0.4.0 credited it
  to whoever's no came last ("refused by Kai: …"); it now says how many of
  the house said no or left, and gives each reason with its author. The
  verdict and its moment are unchanged.
- For code built on `canon-core`: `Ratify` has a `Share` variant, so an
  exhaustive `match` on it needs one more arm.

### Changes

- `canon ratification set share:60%` (or `share:2/3`, or `'share:>2/3'`
  for more than) carries a proposal at that share of the people who held the
  scope when it was written, counted as `majority` is: somebody who joins
  later never moves the count, and once the share can no longer be reached
  it is refused. Two-thirds of three is two. An impossible bar (`share:0%`,
  `'share:>100%'`, `share:3/0`) is refused and says why.
- A refusal that nobody made alone reads as one: `refused 2026-10-17: 13 of
  the 30 people who held house when it was proposed said no or no longer
  hold it, so 60% can no longer approve it — Jo: …; Sam: …`, in `why`,
  `list`, `review` and `canon ui`, where it used to read `refused by :`.

## 0.4.0 — 2026-10-17

### Before you upgrade

- A canon that adopts `majority` or `unanimous` needs this release to read
  it. Older canon refuses the `ratification` line and names the rule it
  does not know, rather than fold every later decision under the wrong
  rule. Every canon that doesn't adopt one reads exactly as before. Upgrade
  everyone who reads a canon before anyone in it sets one.
- For code built on `canon-core`: `Ratify` has `Majority` and `Unanimous`
  variants, so an exhaustive `match` on it needs two more arms.

### Changes

- Two ratification rules count a share of the house as it stands when each
  proposal is written: `canon ratification set majority` (more than half of
  whoever holds the scope then) and `canon ratification set unanimous`
  (all of them). Somebody who joins later never moves the count. Once the
  share can no longer be reached, because enough of them said no or no
  longer hold the scope, the proposal is refused and says why, so a house
  that has shrunk can still decide, its rule of rules included. Under
  `threshold:4/1`, a house of four that one person leaves can never carry
  anything again.

- [Self-hosting](./docs/SELF_HOST.md#run-it-your-way) says what the Slack
  bot needs to run without the container (nix, launchd, a tmux pane): the
  pinned canon, Python with `slack_bolt`, the environment it reads, one
  writable directory, outbound HTTPS, and only one running per Slack app.

- `./house post-pending` posts each proposal the channel hasn't seen, with
  Approve / Object, and with the passage a finding was drawn from. The
  import in [Self-hosting](./docs/SELF_HOST.md) is now: review the archive
  with `canon draft` at your terminal, then post what you kept for the
  house to approve. The guide sets the house's rule for the whole canon,
  because a rule set on `house` alone let whatever the import kept in at
  once.

- The Slack bot refuses to start without `CANON_DIR`, and says so. It used
  to fall back to the container's `/data/house/.canon`, so a bot run
  outside the container started with no record and failed on every
  command.

- [Self-hosting](./docs/SELF_HOST.md) covers starting on a Mac or a laptop,
  moving the house to another machine, and `canon ui` on the bot's record
  for whoever runs it.

- The Slack bot tells someone without a say that their approval or
  objection was recorded but doesn't count, and how to get one. It used to
  change nothing and say nothing, and an objection showed in the thread as
  if it counted.

- The Slack bot's git sync (`CANON_GIT_SYNC=1`) works in its container,
  and says when it does not. The image had no ssh and no host key, so
  every pull and push failed; it had no git identity, so a rebase stopped
  halfway; and a housemate's push left conflict markers in the act log,
  after which every `/canon` command failed. The bot now joins the two
  logs with `canon merge-driver`, takes the remote's host key on the
  first push, logs a failed step, and commits `people.json` with the record.

- The Slack image installs the release its `Containerfile` pins (0.3.0)
  instead of "latest". A cached build layer could keep an old canon that
  refuses a record a newer one founded, so a house moved to a second
  machine stopped reading.

## 0.3.0 — 2026-10-16

### Before you upgrade

- Nothing changes for a canon in which nobody runs `canon identify`: it
  keeps writing format version 2 and reads exactly as before. Once someone
  identifies, the file holds version 3 lines, which older canon refuses.
  Upgrade everyone who reads a canon before anyone in it identifies.
- For code built on `canon-core`: `ActKind` has a `Key` variant, so an
  exhaustive `match` on it needs an arm. `Act` carries `refs` and `sig`,
  and `Canon` carries `unverified`: acts under a name that has bound a key
  which its key did not sign, kept and not applied.
- **A canon founded by this release needs this release to read it.**
  `canon init` now writes a first act that turns on two governance knobs,
  and that line is format version 4, which older canon refuses with "upgrade
  canon rather than reading it partially". So does any `ratification set`,
  any `policy set --graduated`, and any `decide --citing`. Every canon
  written before reads exactly as it did. `canon init --plain` founds one an
  older build can still open. Upgrade everyone who reads a canon before
  anyone founds or changes one with this release.
- For code built on `canon-core`: `ActKind::Ratification` gains `governs`
  and `personal`, `ActKind::Decided` gains `citing`, and
  `Rule::Graduated` gains `key` and `repair`, so an exhaustive pattern on
  any of them needs `..` or the new fields. `Canon` carries
  `pending_policies`.

### Changes

- A change of policy can wait for the group. Under a ratification rule with
  `governs: all` — what `ratification set` and `canon init` now write — one
  holder can no longer switch a house that decides by consent to something
  else alone: `policy set` says PROPOSED, and `approve` and `object` take
  the policy's id. `--governs commitments` keeps the old shape.
- A person's own scope is theirs. With `personal: on` on the canon-wide
  rule, `human:phylla.glasses` is Phylla's alone: her rule there is in force
  on her word, anyone else's waits for her, and nobody else can take
  standing over it. A personal corner never counts as a seat in the house.
- A graduated ladder forgets on repair. `decide --citing <rule>` records the
  rule a decision turned on; a ladder keyed on it is not restarted by
  rewording, and a decision that went for closes the episode, so the next
  person does not inherit a resolved one. `policy set --graduated` writes
  both; `--by-about --no-repair` keeps the old ladder.
- `canon second <question>` adds your weight to a question without your
  name. `canon open` shows the count. Seconds decide nothing; only a person
  can second.
- A house can run canon through Slack without anyone installing it:
  `integrations/slack/` is one rootless podman container, and
  [docs/SELF_HOST.md](./docs/SELF_HOST.md) walks through it. Housemates
  propose, approve and object with `/canon` and buttons; acts from Slack
  are not signed yet.

- `canon review` walks you through what's waiting on you, one proposal at
  a time and one room at a time: the words, who proposed them and when, the
  source passage they came from, what they'd replace and why, and who has
  to decide. A long proposal shows its first 20 lines and how many there
  are, and `v` reads all of it in your `$PAGER` (`less` if unset).
  Approve, object with a reason, or skip. It shows what your
  approval or objection would actually change. When nobody holds a room
  yet, it asks once whether you'll take it on: yes is the same grant
  `canon grant <you> <room>` writes, and no skips that room's proposals.
  `--scope <room>` reviews one room and the rooms inside it. It says first
  who you're acting as and where that name came from (`CANON_ACTOR`, or
  your git name). It ends with how many you approved, objected to and
  skipped, and exits 1 if a decision couldn't be written. It's a person's
  verb: without a terminal, or with an actor that isn't `human:`, it
  refuses in one line and writes nothing. `canon review --json` lists
  what's waiting, for anyone.
- `canon ui` is canon as a page in your browser. Decide what's waiting on
  you, propose a rule, change a rule's wording or take it away, leave
  something unwritten on purpose or lift it, and identify yourself, all
  without the command line. A proposed change is shown marked up against
  the wording it replaces. It runs on this machine only, for as long as you
  leave it open, and loads nothing from the internet.
- You can make it so only your key writes as you. `canon identify
  <key.pub>` binds an SSH key to your name; after that, an act under your
  name counts only if your key signed it, and anything else under it, such
  as a line written with `CANON_ACTOR` set to you, is kept and marked as not
  counting in `list` and `log`. Run it again to see who you are. canon finds
  your key in `~/.ssh` or your ssh-agent, so there is nothing to configure,
  and it never holds a private key: `ssh-keygen` signs. A name binds once.
  Nothing changes for anyone who doesn't identify.
- Signed lines and key bindings are format version 3. Older canon refuses a
  file that has any, so upgrade everyone who reads a canon before anyone in
  it binds a key. A canon where nobody binds keeps writing version 2.
- `CANON_API_KEY` is sent as a bearer token, so canon can use a hosted
  endpoint that requires a key. It's read from the environment only; `config
  show` says whether it's set without printing it.
- Claude works: an endpoint at `api.anthropic.com` is spoken to in
  Anthropic's own API, which enforces the schema. Anthropic's "overloaded"
  (529) is waited out like a 429.
- The core compiles with `no_std` + `alloc`. Local and CI gates check its
  isolated runtime dependencies and features, alongside the workspace checks.
- [The contract](./docs/CONTRACT.md) names the guarantees, executable checks,
  and assumptions. Generated replay, merge, and ratification checks shrink
  failures and preserve regression seeds.
- Compatibility is computed against a pinned git baseline using its tests,
  fixtures, expectations, generated old consumers, and old-record comparisons.
  CI runs the evaluator from the PR base branch. Reports distinguish preservation,
  extension, observed breaks, and evidence that is not established; contributors
  link the report rather than choose a classification.

## 0.2.0 — 2026-10-03

### Before you upgrade

Two changes alter what an existing canon says. A canon where only people
wrote rules, and nobody retracted a rule they had no seat over, reads the same
as before.

- An agent's write into a scope nobody holds is a proposal now, not a rule.
  Any person's `canon approve <id>` makes it one. Rules an agent wrote before
  anyone was granted anything will show in `canon list` as proposed.
- A retraction by someone without a seat over the rule is a proposal now,
  where it used to be refused. It waits for approval from someone who could
  have retracted the rule themselves, so retractions refused before will show
  in `canon list` as waiting.

### Founding and governing a canon

- `canon <verb> --help` and `canon help <verb>` say what a verb does and what
  it takes. `canon init --help` says what it writes.
- `canon who` with no scope says who holds the canon as a whole, and a
  proposal waiting on them names the scopes that count: "holds this canon by
  holding arch or procedure". There is no scope named for the canon itself.
- `canon who <scope>` for a scope nothing uses says so and lists the scopes in
  use, rather than only suggesting you grant it.
- `canon adopt --paste --except <id>,… -m "<why>"` leaves rules behind as you
  fork. They are recorded as retracted, with your reason.
- `canon retract`, `canon why` and `canon approve` take the id a rule had
  upstream, as the pasted block printed it.
- `canon approve` works on a proposed change to how a scope decides. It used
  to answer its own hint with "no commitment matching".
- A refused act leads with NOT APPLIED and names the act. An act that took
  only because nobody held the scope yet says `applied while open`.
- `canon grant` names who granted, and says when you seat someone else while
  holding nothing yourself.
- `canon who <scope>` names both rules: how rules are made there, and how
  proposals are judged.
- `canon list` counts acts with no person behind them by kind, instead of
  printing every id on one line, and no longer counts an agent placing its own
  proposal in a scope.
- `canon init` adds `config` to `.canon/.gitignore`, so a new canon does not
  commit one machine's endpoint.

### Reading a canon without canon

- `canon list --markdown` renders what is in force as a document, grouped by
  scope with ranked rules first. `--out <file>` writes it, and `--check` exits
  1 when that file is stale. It carries no date, so a committed copy goes
  stale only when the canon changes.
- `canon list --json` carries `scope` and `rank` on each commitment.
- Over MCP, `canon_list` shows counts by scope first once a canon passes fifty
  rules, and takes `scope`, `query`, `limit` and `offset`.

### Drafting

- `canon draft --continue <run.json>` finishes a run that failed after
  extraction, from its recorded candidates, without reading a passage again.
- The number check can no longer run until the endpoint times out. Schemas go
  to the model in the order they are written; sent sorted, the model could
  fill a field with a copy of the prompt. Each reading is also capped, a block
  that fails is retried one pair at a time, and pairs it could not read are
  listed as `support_unchecked` for review.
- `canon draft --resume` offers every finished run with candidates left,
  oldest first.
- Markdown emphasis comes out of a candidate's text, and code symbols stay
  whole.
- Progress overwrites one line in a terminal and prints plain lines to a log.
- A chat export with timestamps, or a git commit, records in the run when each
  passage was said. Accepting a rule still writes its act at review time.

## 0.1.0 — 2026-09-08

The first release: one `canon` binary for macOS, Linux and Windows, and
`install.sh` to put it on your PATH.
