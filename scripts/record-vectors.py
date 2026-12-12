#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Record the vectors a draft run's rules embed to, for fixtures/judge/fake-embed.

    python3 scripts/record-vectors.py <run.json> <out.json>

Embeds the run's kept rule texts through contrib/embed-openai (EMBED_ENDPOINT),
stores each as int8 scaled to its largest component, base64, keyed by text, and
prints how many top-10 neighbours the int8 vectors keep against the floats.
"""
import base64, json, subprocess, sys
from pathlib import Path

run = json.load(open(sys.argv[1]))
texts = sorted({run["candidates"][i]["text"] for i in run["kept"]
                if run["candidates"][i]["kind"] == "rule"})
adapter = Path(__file__).resolve().parent.parent / "contrib" / "embed-openai"
ask = json.dumps({"texts": [{"id": str(i), "text": t} for i, t in enumerate(texts)]})
out = subprocess.run([sys.executable, str(adapter)], input=ask, capture_output=True, text=True, check=True)
floats = {int(l["id"]): l["vector"] for l in map(json.loads, out.stdout.splitlines())}
assert len(floats) == len(texts), f"{len(floats)} of {len(texts)} embedded"

# Whole vectors: a 256-component prefix kept 311 of 420 top-10 neighbours on founding-qwen-27b.
def q(v):
    m = max(abs(x) for x in v) or 1.0
    return [round(x / m * 127) for x in v]

ints = {i: q(v) for i, v in floats.items()}

def top(vs, i, k=10):
    def cos(a, b):
        return sum(x * y for x, y in zip(a, b)) / (sum(x * x for x in a) * sum(y * y for y in b)) ** 0.5
    return set(sorted((j for j in vs if j != i), key=lambda j: -cos(vs[i], vs[j]))[:k])

sample = list(floats)[:: max(1, len(floats) // 40)]
kept = sum(len(top(floats, i) & top(ints, i)) for i in sample)
print(f"{len(texts)} texts; int8 keeps {kept} of {10 * len(sample)} top-10 neighbours")
vectors = {texts[i]: base64.b64encode(bytes(x & 0xFF for x in v)).decode() for i, v in ints.items()}
json.dump({"about": f"int8 vectors of {sys.argv[1]}'s kept rules (scripts/record-vectors.py)",
           "vectors": vectors}, open(sys.argv[2], "w"), indent=0, ensure_ascii=False)
