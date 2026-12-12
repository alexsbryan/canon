# Getting started

For a shared house, coliving community, or any group that already has
rules scattered across chat, documents and memory, and has never seen
them in one place.

About an hour. Most of it is the conversation, not the tool.

## What you'll need

- **A terminal**, and the `canon` binary (below).
- **The documents you already have**, gathered loosely into one folder.
  A handbook in whatever state it's in, meeting notes, a Slack export,
  the onboarding email you send new housemates. Don't tidy them.
- **A language model**, for the reading step only. One person in the
  house needs this. Everything from step 6 works without one.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/alexsbryan/canon/main/install.sh | sh
```

That puts one `canon` binary in `~/.local/bin` and tells you if that
directory isn't on your `PATH` yet. macOS and Linux; on Windows, take the
zip from the [releases page](https://github.com/alexsbryan/canon/releases/latest).

Or build it yourself. If you don't have Rust, `rustup.rs` is a one-line
installer:

```sh
git clone https://github.com/alexsbryan/canon && cd canon
cargo build --release      # binary at target/release/canon
```

### Start in your browser

In the folder where you keep the group's record:

```sh
canon ui
```

The page opens the record canon finds, or offers setup when none is found.
Setup shows the destination and acting name; choose **house** and submit.
Creation gives the same starting authority as `canon init --profile house`.
You can then identify with an offered key, propose rules, review
decisions, and follow their history. This needs no model.

canon looks in this folder, its parents, and your home folder. To start a new
record here even if you have another elsewhere, choose the target at launch:

```sh
CANON_DIR="$PWD/.canon" canon ui
```

The browser cannot change the launch target or acting name. It displays both
on task pages. Keep the terminal running while you use the page; Ctrl-C closes
the server. The document-reading and model setup steps below still use the
terminal.

### Pointing it at a model

The reference setup is
**[Commonwealth](https://github.com/alexsbryan/commonwealth-ai)**. Every
accuracy measurement in this repo was taken against it, and each one names
the model that served it rather than the alias it was called with: the
`primary` below answered as a 27B through 2026-08-30 and as a 35B
mixture-of-experts after, so the alias on its own would not tell you what
you were reading.

```sh
canon config set endpoint http://localhost:9741/v1
canon config set model primary
```

Commonwealth is worth a look for a house specifically. The model that's
good at this doesn't fit on one laptop, and Commonwealth pools machines —
yours and ones belonging to people you trust — splitting a model's layers
across them so you talk to it as if it were local. You join a mesh
because someone invited you; there's no token and no central registry.
A house that already pools a kitchen can pool GPUs. Start with
[Run a model bigger than your machine](https://github.com/alexsbryan/commonwealth-ai/blob/main/docs/RUN_A_BIGGER_MODEL.md).

Any OpenAI-compatible server will also run it — canon sends plain chat
completions and carries no vendor anything:

```sh
canon config set endpoint http://localhost:8080/v1   # llama.cpp, vllm, …
canon config set model <the name that server expects>
```

A hosted endpoint wants a key. canon reads it from the environment, never
from the config file, and sends it as a bearer token:

```sh
canon config set endpoint https://<provider>/v1
canon config set model <the provider's model name>
export CANON_API_KEY=<your key>
```

`canon config show` says whether a key is set and never prints it. A hosted
endpoint isn't on this machine, so every command that sends your documents
needs `--allow-remote`. For Claude, use `https://api.anthropic.com/v1`: canon
recognises that host and speaks Anthropic's own API there, which enforces
the schema. Claude won't take a pinned temperature, so two runs over the
same text can come back differently.

Two things before you assume that's equivalent. canon asks the server to
enforce a JSON schema; if yours can't, it retries once in plain JSON mode
with the schema in the prompt and tells you it did. It never parses
prose. And model size is what actually moves quality — a small model on a
laptop proposes worse rules and misses more contradictions than the
numbers here suggest. That's a different quality regime, not a fallback
with the same batteries. `./scripts/draft-bar.sh 3` tells you where yours
lands.

## Set it up

**1. Start a canon.**

```sh
canon init --profile house
```

```text
canon initialised at /home/mira/house/.canon (house)
  human:mira is in charge of this canon (house): what you write is in force.
  give the others a say: canon give human:<them> house
  sign it: canon identify <your key.pub> — so only your key can decide as you
  whoever is in charge decides at once; to need everyone: canon ratification set unanimous
  a change to the rulings waits like a rule does, and human:mira.… is yours alone

  canon add "<a rule you already have>"      write one down
  canon check "<something you want to do>"   may I? It names who to ask
  canon why <id>                             what replaced what, and why

that is the whole thing. `canon help all` when you want the rest —
who decides what, how you decide, what has gone stale, drawing lots.
Profile or area? `canon help profile` and `canon help areas`.
```

`--profile house` makes the tool say **rule** instead of *commitment*,
and phrase its answers as which conversation this needs rather than as a
verdict.

Don't set `CANON_ACTOR`. Left alone, canon records acts as
`human:<your git name>`. Set it to a bare name and your decisions get
marked machine-written, with a warning to match — a guard that exists so
automation can't quietly write your house's rules.

**2. Point it at everything you already have.**

```sh
canon draft --from ~/house-stuff
```

There's no format list. Anything under there that's text gets read,
whatever it's called. Don't convert anything.

Chat is read as chat, not as prose. Messages get rendered with who said
them and cut into bursts on a time gap, so a rule found in a channel
cites the exchange it was decided in:

```text
RULE      Recycling goes out Sunday night.
          slack-export/general/2026-08-01.json:1-12

  > sam: reminder the recycling goes out sunday night not monday
  > mira: ^ this has bitten us three times now, can we make it a rule
  > sam: yes. recycling out sunday night.
```

Other ways in, same reviewer:

```sh
canon draft --from-git --since 1y                        # commit messages
cat transcript.txt | canon draft --from - --as '#house'  # anything, via stdin
canon draft --max-chunks 20                              # just try a bit first
```

`--as` names the source, so a citation reads `#house:3-4` rather than
`stdin:3-4`. Worth it on a chat feed, where the passage has scrolled away
by the time anyone reads the proposal.

**3. Review together.**

This is the governance conversation, and it's the point of the whole
step. Proposals come one at a time and you accept, skip or reject each.
There's no `--accept-all` — going through them together is usually the
first time a house has seen its own rules as a list.

Judge every one. The model misses real rules and proposes things that
aren't rules. Two things make that cheap to catch:

Every proposal quotes the passage it came from, cut out of your own file,
so a citation that isn't in your document can't happen. If a proposed
rule has no source you recognise, reject it.

And it finds three kinds, not one. A rule is a rule. *"Nobody's ever said
who looks after the allotment"* is a **question**. *"We decided not to
make a rotation — it'd turn a kindness into a duty"* is a **silence**,
something you decided not to have. Silences are the ones houses lose.

Skip means *not now* and records nothing. Only reject means no, and a
rejected proposal doesn't come back.

Long review? `canon draft --resume` picks it up later with no second
model run.

**4. Check what it didn't read.**

```text
3 file(s) were not read:
  2 x ignored by .gitignore
  1 x not text
  Naming a file directly reads it whatever it is; --include-ignored reads what .gitignore covers.
```

Three cases: your own `.gitignore` calls it generated, it's structured
data holding no conversation, or it's too big to be writing. Point at a
file directly and it gets read regardless.

**5. Look at what you've got.**

```sh
canon list
```

```text
can-0bc00855477c  Quiet hours are 10pm to 7am.
can-3664f149e633  Whoever cooks does not wash up.
can-ffc1e6e30686  Anyone can invite a guest for up to three nights.

3 rules live
```

Those `can-…` ids are how you refer to a rule later. You only need enough
of one to be unambiguous.

**6. Now the everyday half.**

Nothing from here calls a model.

```sh
canon add "<the rule you thought of afterwards>"
```

Changing a rule keeps the reason. Don't edit — supersede:

```sh
canon amend can-ffc1e6e30686 \
  "Anyone can invite a guest for up to three nights; longer needs a house chat." \
  -m "Sam's cousin stayed two weeks in June and nobody knew how to raise it."
```

```text
can-e7ab38908043  Anyone can invite a guest for up to three nights; longer needs a house chat.
  replaces can-ffc1e6e30686
```

```sh
canon why can-e7ab38908043
```

```text
can-e7ab38908043  Anyone can invite a guest for up to three nights; longer needs a house chat.
  written 2026-08-29 by mira
  reason for the change: Sam's cousin stayed two weeks in June and nobody knew how to raise it.
  replaced "Anyone can invite a guest for up to three nights."  can-ffc1e6e30686
  in force
```

A year later, *why do we have this rule about guests?* has an answer and
nobody had to remember it. The `-m` reason isn't politeness. A rule with
no reason can't be revisited well, because you can't tell whether the
thing it protected against still exists.

Record the other two shapes by hand as they come up:

```sh
canon question "Who looks after the plants when everyone travels at once?"
canon silence "a chore rotation" -m "We decided in March not to have one — it would turn a kindness into a duty."
```

```text
can-66fcda050a09  unwritten on purpose: "a chore rotation"
  We decided in March not to have one — it would turn a kindness into a duty.
  `canon check --about "a chore rotation"` will say so rather than call it a gap
```

**7. Share it.**

```sh
canon share            # a block you paste into your group chat
canon adopt --paste    # a housemate reads it back
canon diff --upstream  # how your copy diverged from what you adopted
```

```text
--- canon housedemo · house · snapshot 2026-08-29 · 20a846
Quiet hours are 10pm to 7am.  (can-0bc00855477c)
Whoever cooks does not wash up.  (can-3664f149e633)
Anyone can invite a guest for up to three nights; longer needs a house chat.  (can-e7ab38908043)
--- 3 live · adopt: canon adopt --paste
```

Pasting is a real answer, not a stopgap. A snapshot carries current rules
and drops the rationales — enough to adopt, not enough to audit, which is
the right trade for a chat thread. A block edited after it was sent is
refused rather than adopted under the sender's name.

If the canon lives in a git repo everyone just pulls it, and
`canon merge-driver` (run it bare for setup) means two people adding
rules on the same day isn't a conflict.

## What to expect

The first pass over your documents is the expensive one. After that,
`.canon/seen` remembers which passages it already pulled from and which
proposals you turned down, so pointing canon at the same channel next
month costs you the new material only. It's ingest hygiene, not
governance — nothing in it is a rule, and deleting it costs a
re-extraction and changes nothing you decided.

Once you have a body of rules, two more model-backed verbs earn their
keep:

```sh
canon check "convert the spare room into a studio"   # what does this run against?
canon conflicts                                       # which of our rules conflict?
```

`conflicts` asks a judge, a program you name with `canon config set judge`
([contrib/](../contrib/README.md)). With one set, `add` and `amend` also say what
the canon already holds about the new rule. `canon config set embed` adds
rules near it in meaning to those near it in words, and a rule you
`canon rank <id> principle` is checked against every rule.

## Later: decide how you decide

Worth doing after a few weeks, not on day one. A rule about the hall is
one thing; who may write it is another; who may change *that* is a third.
Ostrom found those three tiers in every commons that lasted the centuries,
and canon keeps them in the same log as the rules themselves.

| tier | what it settles | the act | who may |
|---|---|---|---|
| **operational** | bikes against the left wall; quiet after eleven | `canon add "…" --area house.hall` | anyone — it's a proposal until the area passes it |
| **collective-choice** | who writes hall rules, and by what count | `canon give`, `canon ratification set` | whoever holds that scope |
| **constitutional** | who may change *that* | the same two acts, aimed one scope up | whoever holds the scope above |

Three commands, in the order a house reaches for them:

```sh
canon give mira house.hall                                # who has a say, and where
canon ratification set threshold:2/1 --area house.hall    # what makes a proposal a rule
canon rulings set consent -m "One reasoned objection stops a thing."
```

Acts written in the same second cannot govern one another, so a script that
grants and then writes in one breath finds its first writes went in while the
scope was still open — each says `applied while open` — and the gate closes
from the next second. Typed by hand, you never notice.

**Ratification** is how a written proposal becomes a rule: `standing`
(whoever holds the scope writes directly — the default, and what every
canon did before there was a choice), `joint:a,b` (everyone named),
`threshold:2/1` (two approving carries, one objecting stops), `majority`
(more than half of whoever holds the scope when it's proposed), `unanimous`
(all of them), or `consent:7d` (seven days' silence carries it). Set it per scope. The
deepest one wins, so the kitchen can decide differently from the house
and neither has to know about the other.

**What `unanimous` does not cover.** A new rule, a new wording and a change of
the procedure itself all wait for everyone in charge. These other changes do
not, and each stays in the history:

| Change | Who can make it, and when it lands |
|---|---|
| Take a rule away (`canon repeal`) or undo it (`canon undo`) | Its author or anyone in charge: at once |
| Undo the procedure (`canon undo`) | Its author: at once, so the room goes back to what it had before |
| Move a rule to another area (`canon area`) | Its author: at once, and from then on the new area's procedure applies to it. In someone's personal area, that can be them alone |
| Add or remove someone in charge (`canon give`, `canon withdraw`) | Someone in charge: at once. A new person counts only on later proposals |
| Leave while a proposal is waiting on you (`canon withdraw`) | At once, and the proposal is refused rather than passed without you |

If your group needs any of these to take everyone, `unanimous` does not promise
that today, so settle it among yourselves before relying on it.

**Policy** is the other axis — what `canon check` decides under when a
proposal runs into a rule: `default`, `consent`, `threshold`,
`supermajority --of 2/3`, `subsidiarity`. Both are ordinary recorded acts,
so you can question them, amend them and ask `canon why`.

Once a ratification rule is set, a write tells you where it stands, and
`canon approve <id>` / `canon object <id> -m "<why>"` move it:

```text
can-7e3dfab7d635  Bikes go against the left wall of the hall.
  PROPOSED, not yet a rule — needs 1 more approval(s) from people who hold house.hall
```

Five things to know before you lean on it:

- **The narrowest seat counts.** Holding `house` covers the kitchen, but
  a kitchen rule is ratified by whoever holds `house.kitchen`. Wider
  standing asks; it doesn't act.
- **Nothing is judged retroactively.** A proposal is judged under the
  ratification rule that was in force the day it was written, so
  tightening the bar today doesn't unmake last year's rules.
- **An agent may propose and may object; it never ratifies** — not its
  own proposal, not even holding a seat.
- **Out of seat is recorded, not applied.** A grant, a policy, a
  ratification rule, a ruling or an `undo` by somebody without standing
  over what it touches lands in the log marked `NOT APPLIED`, and
  `canon list` says how many are sitting there. A `give` is the exception
  that waits: it is a request to whoever is in charge of the area, `list`
  and `who` name it, and `canon approve <id>` by one of them grants it.
- **Changing how a scope decides is judged under how it decides today.**
  `canon ratification set` is a proposal like any other, put to the same
  people under the rule it is replacing. Under `standing` a holder's
  change lands at once; under `joint` both have to agree to loosen it; and
  `twice:turnover:<rule>` means a change survives only if somebody new has
  joined between the first vote and the second.

### Before you change how you decide, ask what the change would do

```sh
canon replay                                              # your own record, re-decided
canon replay --rulings consent --brief                     # what consent would have done
canon replay --rulings threshold --objections 2 --brief    # or two objections to stop a thing
canon replay --passes twice:turnover:consent:7d --brief   # which rules would still be waiting
```

No setup, no files. The questions come from what your canon already holds —
every subject somebody took a position on, and everything the group
decided — so the answer is about decisions your house really had rather
than ones somebody invented for the exercise:

```text
Under `threshold` instead of the rules this canon adopted, 1 of 3 decisions land somewhere else.
1 would be easier to do.

  EASIER
    Nothing in the fridge unlabelled after Sunday.
        not under this policy → act
```

If the record has nothing in it yet, it says so and names the one act that
fills it in. If you want to ask better questions than the record can know
about — a proposal in your own words, who would be doing it, what can't be
undone — `canon replay --write-scenario questions.jsonl` writes the derived
ones out to edit, and `--scenario questions.jsonl` uses yours instead.

`canon who <area>` answers who may decide something without anyone
having to be asked, and `canon who` on its own says who holds the canon as
a whole — whoever holds its widest scopes; there is no scope named for
it. `canon overdue` lists what's passed a review date set
with `canon revisit` — which is also how you give a seat a term.

## If it gets something wrong

Nothing is destroyed and everything is revertible, including a revert.
Your own acts are always yours to undo; undoing somebody else's takes
standing over it, the same as writing it would have.

```sh
canon undo <act-id> -m "<why>"
canon repeal <id> -m "<why>"      # withdraw a rule, no replacement
canon log                          # the raw acts, oldest first
```

The whole canon is `.canon/acts.jsonl`, one line per decision. It's
yours, it diffs, and it greps. If canon vanished tomorrow the file would
still say what your house decided.

## Common questions

[COOKBOOK.md](./COOKBOOK.md) works through the ones groups actually hit — who
decides this, how to stop one person rewriting the rules, what to do when
nothing you have decided covers a situation, what a different rule would have
done to you, and how an agent fits in. Real commands, real output.

## The short version

| you want to | run |
|---|---|
| read everything you already have | `canon draft --from <folder>` |
| feed it anything else | `… \| canon draft --from - --as '<name>'` |
| finish a review later | `canon draft --resume` |
| see what's live | `canon list` |
| add the one you thought of after | `canon add "<rule>"` |
| change one | `canon amend <id> "<new>" -m "<why>"` |
| find out why | `canon why <id>` |
| note an open question | `canon question "<question>"` |
| note a deliberate gap | `canon silence "<subject>" -m "<why>"` |
| undo anything you wrote | `canon undo <act-id> -m "<why>"` |
| share | `canon share` |
| keep a copy for readers without canon | `canon list --markdown --out RULES.md` |
| everything else | `canon help all` |
