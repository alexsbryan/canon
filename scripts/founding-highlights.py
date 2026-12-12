#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""The founding run's flags that act 14 of scripts/demo.sh plays, read from the run.

    founding-highlights.py <run.json>

Prints four lines: how many tensions the run's judge flagged; the Articles' rule
that Congress meets in November; the Constitution's, in December, which the
judge flagged against it; and another rule the judge flagged against December,
the wrong one the act dismisses. Exits 1, saying which, when the run lacks one.
"""
import json
import sys

run = json.load(open(sys.argv[1]))
text = lambda p: run["candidates"][run["kept"][p]]["text"]
pairs = [(text(t["a"]), text(t["b"])) for t in run["tensions"]]


def find(test, what):
    for a, b in pairs:
        for x, y in ((a, b), (b, a)):
            if test(x, y):
                return x, y
    sys.exit(f"{sys.argv[1]}: no tension {what}; re-record it (draft::tests::rerecord_judged_runs)")


december, november = find(
    lambda x, y: "first Monday in December" in x and "first Monday in November" in y,
    "between the Congress of December and that of November",
)
_, wrong = find(lambda x, y: x == december and y != november, "against December but November's")
print(len(pairs), november, december, wrong, sep="\n")
